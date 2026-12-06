//! Residual-directed discovery (DSFB) for the variable-length arithmetic
//! closes, TODO T6.5.1–T6.5.4.
//!
//! The three pieces are deliberately separate:
//!
//! * [`Residual`] is a **typed** read-out of an unresolved obligation
//!   (polynomial difference, carry/borrow dependency, range).  Every residual
//!   names the machine-semantic dependencies it came from (instruction id,
//!   register, positional weight) and the obligation it belongs to.
//! * [`SparseSum`] is the *discovery* engine.  It forms the weighted sum of the
//!   decoded body's per-iteration relation with weights `B^j` (`B = 2^64`),
//!   cancels the intermediate carry atoms telescopically, and reads off the
//!   surviving boundary term.  The coefficients are computed from the
//!   positional weights; nothing about any particular target is written down.
//! * [`Discovery`] is the *candidate* the untrusted generator proposes.  It is
//!   never trusted: the kernel (`prove`) is the only thing that decides whether
//!   the candidate closes the obligation.
//!
//! Nothing here is on the native verdict path; it is tooling, like the rest of
//! `tools::*`.

use crate::tools::arith_derive::{
    BasePoly, BoundDirection, LoopBound, ProgramIdentity, SemanticContextId,
};
use crate::tools::derive::Step;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Bits per limb.  The limb base is `B = 2^LIMB_BITS`.
pub const LIMB_BITS: usize = 64;

// ---------------------------------------------------------------------------
// Canonical symbolic terms (T7.2.3)
// ---------------------------------------------------------------------------

/// The type of a canonical variable identity.  Two variables with the same
/// name and different types are different symbols; a name alone is never an
/// identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VarType {
    /// A HOL `num`.
    Num,
    /// A HOL `int`.
    Int,
    /// A 64-bit machine word value.
    Int64,
    /// A boolean / flag.
    Bool,
    /// A `word` value.
    Word,
    /// A machine state.
    State,
    /// A byte range in memory.
    Bytes,
    /// A type the analyser does not model.
    Unknown,
}

/// A hash-consed term key.  Interned by [`TermArena`]; equal subterms have
/// equal keys because the interner is structural.
pub type TermKey = u32;

/// One node of the hash-consed expression DAG.  Commutative constructors are
/// normalised (operands ordered by key) so `a + b` and `b + a` intern alike.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TermNode {
    /// A typed variable identity.
    Var(String, VarType),
    /// An exact integer literal.
    Int(i128),
    /// `l + r` (operands canonicalised).
    Add(TermKey, TermKey),
    /// `l - r`.
    Sub(TermKey, TermKey),
    /// `l * r` (operands canonicalised).
    Mul(TermKey, TermKey),
    /// `l DIV r`.
    Div(TermKey, TermKey),
    /// `l MOD r`.
    Mod(TermKey, TermKey),
    /// `l EXP r` (the limb base is `2 EXP 64`).
    Exp(TermKey, TermKey),
    /// `l = r`.
    Eq(TermKey, TermKey),
    /// `l <=> r`.
    Iff(TermKey, TermKey),
    /// `l < r`.
    Lt(TermKey, TermKey),
    /// `l <= r`.
    Le(TermKey, TermKey),
    /// `p /\ q /\ ...` (operands canonicalised and de-duplicated).
    And(Vec<TermKey>),
    /// `~p`.
    Not(TermKey),
    /// `val (read REG s)`.
    Read(String),
    /// `bignum_from_memory (base,index)`.
    Memory(String, TermKey),
    /// `lowdigits value index`.
    LowDigits(String, TermKey),
    /// `highdigits value index`.
    HighDigits(String, TermKey),
    /// `bigdigit value index`.
    BigDigit(String, TermKey),
    /// `if c then t else e`.
    Ite(TermKey, TermKey, TermKey),
    /// An uninterpreted application `head args...`.
    App(String, Vec<TermKey>),
}

/// A structural interner for [`TermNode`]s.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TermArena {
    nodes: Vec<TermNode>,
    intern: BTreeMap<TermNode, TermKey>,
}

impl TermArena {
    /// Intern a node, returning its stable key.
    pub fn intern(&mut self, node: TermNode) -> TermKey {
        if let Some(&key) = self.intern.get(&node) {
            return key;
        }
        let key = self.nodes.len() as TermKey;
        self.nodes.push(node.clone());
        self.intern.insert(node, key);
        key
    }

    /// A typed variable.
    pub fn var(&mut self, name: &str, ty: VarType) -> TermKey {
        self.intern(TermNode::Var(name.to_string(), ty))
    }

    /// An exact integer.
    pub fn int(&mut self, value: i128) -> TermKey {
        self.intern(TermNode::Int(value))
    }

    /// A commutative binary node, operands ordered by key.
    fn commutative(
        &mut self,
        make: fn(TermKey, TermKey) -> TermNode,
        l: TermKey,
        r: TermKey,
    ) -> TermKey {
        let (l, r) = if l <= r { (l, r) } else { (r, l) };
        self.intern(make(l, r))
    }

    /// `l + r`.
    pub fn add(&mut self, l: TermKey, r: TermKey) -> TermKey {
        self.commutative(TermNode::Add, l, r)
    }

    /// `l * r`.
    pub fn mul(&mut self, l: TermKey, r: TermKey) -> TermKey {
        self.commutative(TermNode::Mul, l, r)
    }

    /// A canonical conjunction: operands sorted and de-duplicated.
    pub fn and(&mut self, mut terms: Vec<TermKey>) -> TermKey {
        terms.sort_unstable();
        terms.dedup();
        self.intern(TermNode::And(terms))
    }

    /// The node behind a key.
    pub fn node(&self, key: TermKey) -> &TermNode {
        &self.nodes[key as usize]
    }

    /// Render a term parenthesised.  Rendering is for diagnostics only; the
    /// identity of the term is its structural key, never this string.
    pub fn render(&self, key: TermKey) -> String {
        match self.node(key) {
            TermNode::Var(name, _) => name.clone(),
            TermNode::Int(v) => v.to_string(),
            TermNode::Add(l, r) => format!("({} + {})", self.render(*l), self.render(*r)),
            TermNode::Sub(l, r) => format!("({} - {})", self.render(*l), self.render(*r)),
            TermNode::Mul(l, r) => format!("({} * {})", self.render(*l), self.render(*r)),
            TermNode::Div(l, r) => format!("({} DIV {})", self.render(*l), self.render(*r)),
            TermNode::Mod(l, r) => format!("({} MOD {})", self.render(*l), self.render(*r)),
            TermNode::Exp(l, r) => format!("({} EXP {})", self.render(*l), self.render(*r)),
            TermNode::Eq(l, r) => format!("({} = {})", self.render(*l), self.render(*r)),
            TermNode::Iff(l, r) => format!("({} <=> {})", self.render(*l), self.render(*r)),
            TermNode::Lt(l, r) => format!("({} < {})", self.render(*l), self.render(*r)),
            TermNode::Le(l, r) => format!("({} <= {})", self.render(*l), self.render(*r)),
            TermNode::And(terms) => {
                let parts: Vec<String> = terms.iter().map(|&t| self.render(t)).collect();
                format!("[{}]", parts.join(" /\\ "))
            }
            TermNode::Not(t) => format!("~{}", self.render(*t)),
            TermNode::Read(reg) => format!("val(read {reg} s)"),
            TermNode::Memory(base, index) => {
                format!("bignum_from_memory({},{})", base, self.render(*index))
            }
            TermNode::LowDigits(v, i) => format!("lowdigits {v} {}", self.render(*i)),
            TermNode::HighDigits(v, i) => format!("highdigits {v} {}", self.render(*i)),
            TermNode::BigDigit(v, i) => format!("bigdigit {v} {}", self.render(*i)),
            TermNode::Ite(c, t, e) => format!(
                "(if {} then {} else {})",
                self.render(*c),
                self.render(*t),
                self.render(*e)
            ),
            TermNode::App(head, args) => {
                let parts: Vec<String> = args.iter().map(|&a| self.render(a)).collect();
                format!("{head}({})", parts.join(","))
            }
        }
    }

    /// A structural digest of a term (FNV-1a over the node keys in the reachable
    /// sub-DAG).  Equal terms have equal digests; it is an identity, not a
    /// proof of equality.
    pub fn digest(&self, root: TermKey) -> u64 {
        fn walk(arena: &TermArena, key: TermKey, out: &mut u64) {
            *out ^= key as u64;
            *out = out.wrapping_mul(0x100000001b3);
            match arena.node(key) {
                TermNode::Add(l, r)
                | TermNode::Sub(l, r)
                | TermNode::Mul(l, r)
                | TermNode::Div(l, r)
                | TermNode::Mod(l, r)
                | TermNode::Exp(l, r)
                | TermNode::Eq(l, r)
                | TermNode::Iff(l, r)
                | TermNode::Lt(l, r)
                | TermNode::Le(l, r) => {
                    walk(arena, *l, out);
                    walk(arena, *r, out);
                }
                TermNode::And(terms) => {
                    for &t in terms {
                        walk(arena, t, out);
                    }
                }
                TermNode::Not(t) => walk(arena, *t, out),
                TermNode::Memory(_, i)
                | TermNode::LowDigits(_, i)
                | TermNode::HighDigits(_, i)
                | TermNode::BigDigit(_, i) => walk(arena, *i, out),
                TermNode::Ite(c, t, e) => {
                    walk(arena, *c, out);
                    walk(arena, *t, out);
                    walk(arena, *e, out);
                }
                TermNode::App(_, args) => {
                    for &a in args {
                        walk(arena, a, out);
                    }
                }
                TermNode::Var(..) | TermNode::Int(_) | TermNode::Read(_) => {}
            }
        }
        let mut digest = 0xcbf29ce484222325u64;
        walk(self, root, &mut digest);
        digest
    }
}

/// A canonical expression: a hash-consed term plus its structural digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalExpr {
    /// The arena the root key lives in.
    pub arena: TermArena,
    /// The root term.
    pub root: TermKey,
    /// The structural digest of `root`.
    pub digest: u64,
}

impl CanonicalExpr {
    /// Build an expression from a root key.
    pub fn new(arena: TermArena, root: TermKey) -> CanonicalExpr {
        let digest = arena.digest(root);
        CanonicalExpr {
            arena,
            root,
            digest,
        }
    }

    /// A single uninterpreted atom (used where only the symbol identity is
    /// known, e.g. a diagnostic string from the kernel).
    pub fn atom(name: &str) -> CanonicalExpr {
        let mut arena = TermArena::default();
        let root = arena.var(name, VarType::Unknown);
        CanonicalExpr::new(arena, root)
    }

    /// An exact integer expression.
    pub fn integer(value: i128) -> CanonicalExpr {
        let mut arena = TermArena::default();
        let root = arena.int(value);
        CanonicalExpr::new(arena, root)
    }

    /// An empty expression (`0`), used by residual variants that have no
    /// mathematical expression of their own.
    pub fn zero() -> CanonicalExpr {
        CanonicalExpr::integer(0)
    }

    /// Render for diagnostics.
    pub fn render(&self) -> String {
        self.arena.render(self.root)
    }
}

/// Build a canonical exact expression from a sparse sum:
/// `sum coeff * B^weight * atom`, with `B = 2^64`.  Coefficients and weights
/// are exact integers; the atoms are typed unknown variables.
impl From<&SparseSum> for CanonicalExpr {
    fn from(sum: &SparseSum) -> CanonicalExpr {
        let mut arena = TermArena::default();
        let mut terms = Vec::new();
        for t in &sum.terms {
            if t.coeff == 0 {
                continue;
            }
            let atom = arena.var(&t.atom, VarType::Num);
            let mut term = atom;
            if t.weight > 0 {
                let two = arena.int(2);
                let sixty_four = arena.int(LIMB_BITS as i128);
                let weight = arena.int(t.weight as i128);
                let exponent = arena.mul(sixty_four, weight);
                let exp = arena.intern(TermNode::Exp(two, exponent));
                term = arena.mul(exp, term);
            }
            if t.coeff != 1 {
                let coeff = arena.int(t.coeff as i128);
                term = arena.mul(coeff, term);
            }
            terms.push(term);
        }
        let root = if terms.is_empty() {
            arena.int(0)
        } else if terms.len() == 1 {
            terms[0]
        } else {
            let mut acc = terms[0];
            for t in &terms[1..] {
                acc = arena.add(acc, *t);
            }
            acc
        };
        CanonicalExpr::new(arena, root)
    }
}

// ---------------------------------------------------------------------------
// Typed residual taxonomy (T7.2)
// ---------------------------------------------------------------------------

/// The loop obligation a residual belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObligationPhase {
    /// The loop preamble / initialisation.
    Init,
    /// The inductive body / back edge.
    Back,
    /// A loop exit.
    Exit,
    /// An induction obligation not tied to one phase.
    Inductive,
    /// The obligation is not yet classified.
    Unknown,
}

/// The identity of the originating obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObligationId {
    /// The phase.
    pub phase: ObligationPhase,
    /// A stable identity (e.g. `exit@0x68`).
    pub identity: String,
}

impl ObligationPhase {
    /// A stable lowercase tag for records.
    pub fn tag(self) -> &'static str {
        match self {
            ObligationPhase::Init => "init",
            ObligationPhase::Back => "back",
            ObligationPhase::Exit => "exit",
            ObligationPhase::Inductive => "inductive",
            ObligationPhase::Unknown => "unknown",
        }
    }
}

/// Which induction rule a constructed verification condition is an instance of.
///
/// This is part of the VC's **construction** record, not a label read from the
/// printed goal: it is decided when the obligation is built from the decoded
/// region and the invariant component, so renaming a bound variable cannot
/// change it (T11.40.2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InductionRule {
    /// The base/entry application: the invariant holds before the loop.
    Initialisation,
    /// The inductive step: the body preserves the invariant.
    Preservation,
    /// The exit application: the postcondition follows from the invariant.
    Exit,
    /// The vacuous application when the iteration domain is empty.
    ZeroTrip,
}

impl InductionRule {
    /// A stable lowercase tag for records.
    pub fn tag(self) -> &'static str {
        match self {
            InductionRule::Initialisation => "initialisation",
            InductionRule::Preservation => "preservation",
            InductionRule::Exit => "exit",
            InductionRule::ZeroTrip => "zero-trip",
        }
    }

    /// Parse the rule's tag.  This reads the *construction* record, never a goal.
    pub fn parse(text: &str) -> Option<InductionRule> {
        match text {
            "initialisation" | "initialization" | "init" => Some(InductionRule::Initialisation),
            "preservation" | "preserve" => Some(InductionRule::Preservation),
            "exit" => Some(InductionRule::Exit),
            "zero-trip" | "zero_trip" | "zerotrip" => Some(InductionRule::ZeroTrip),
            _ => None,
        }
    }
}

/// The construction-time identity of a verification condition.
///
/// Every field is decoded or constructed data.  In particular there is no bound
/// variable name, so the identity of a VC over `j` and the identity of the same
/// VC over `k` are equal.  The textual classifier is a diagnostic only; this is
/// the authoritative identity (T11.40.2.2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConstructionIdentity {
    /// The decoded region / program point the VC is stated at (e.g.
    /// `region=0x1000..0x1040@0x1008`).
    pub region: String,
    /// The induction rule applied to build the VC.
    pub rule: InductionRule,
    /// The invariant component the VC establishes or preserves.
    pub invariant_component: String,
    /// The transition tag (the decoded step the VC is about).
    pub transition: String,
}

impl ConstructionIdentity {
    /// Assemble a construction identity from its decoded fields.
    pub fn new(
        region: impl Into<String>,
        rule: InductionRule,
        invariant_component: impl Into<String>,
        transition: impl Into<String>,
    ) -> ConstructionIdentity {
        ConstructionIdentity {
            region: region.into(),
            rule,
            invariant_component: invariant_component.into(),
            transition: transition.into(),
        }
    }

    /// The canonical, length-prefixed encoding of the construction fields.
    pub fn canonical(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for field in [
            self.region.as_str(),
            self.rule.tag(),
            self.invariant_component.as_str(),
            self.transition.as_str(),
        ] {
            bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
            bytes.extend_from_slice(field.as_bytes());
        }
        bytes
    }

    /// `SHA-256(domain || canonical)`, the stable obligation identity string.
    pub fn digest(&self) -> String {
        use sha2::{Digest, Sha256};
        let domain = b"tekmerion.obligation.construction.v1";
        let mut hasher = Sha256::new();
        hasher.update((domain.len() as u64).to_be_bytes());
        hasher.update(domain);
        hasher.update(self.canonical());
        hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

impl ObligationId {
    /// Derive the stable obligation identity from the **constructed** fields.
    ///
    /// This is the authoritative identity path (T11.40.2.2).  It is not read
    /// from the printed goal, so consistent bound-variable renaming leaves it
    /// unchanged.
    pub fn from_construction(identity: &ConstructionIdentity) -> ObligationId {
        let phase = match identity.rule {
            InductionRule::Initialisation => ObligationPhase::Init,
            InductionRule::Preservation => ObligationPhase::Back,
            InductionRule::Exit => ObligationPhase::Exit,
            InductionRule::ZeroTrip => ObligationPhase::Inductive,
        };
        ObligationId {
            phase,
            identity: identity.digest(),
        }
    }
}

impl SemanticContextId {
    /// The semantic context of a VC built from `identity`.
    ///
    /// The context is minted from the construction fields through the existing
    /// canonical bound-context serializer.  It is never parsed from goal text.
    pub fn of_construction(identity: &ConstructionIdentity) -> SemanticContextId {
        SemanticContextId::context_for(identity, identity.rule)
    }

    /// The initialisation-role context of `identity`.
    pub fn of_initialisation_role(identity: &ConstructionIdentity) -> SemanticContextId {
        SemanticContextId::context_for(identity, InductionRule::Initialisation)
    }

    /// The preservation-role context of `identity`.
    pub fn of_preservation_role(identity: &ConstructionIdentity) -> SemanticContextId {
        SemanticContextId::context_for(identity, InductionRule::Preservation)
    }

    /// The exit-role context of `identity`.
    pub fn of_exit_role(identity: &ConstructionIdentity) -> SemanticContextId {
        SemanticContextId::context_for(identity, InductionRule::Exit)
    }

    /// The zero-trip-role context of `identity`.
    pub fn of_zero_trip_role(identity: &ConstructionIdentity) -> SemanticContextId {
        SemanticContextId::context_for(identity, InductionRule::ZeroTrip)
    }

    fn context_for(identity: &ConstructionIdentity, rule: InductionRule) -> SemanticContextId {
        let bound = LoopBound {
            counter: identity.region.clone(),
            direction: BoundDirection::Up,
            extent: identity.invariant_component.clone(),
            region_blocks: 1,
            update_offset: 0,
        };
        let mut program = ProgramIdentity::of_binary(identity.region.clone());
        program.state_mapping = vec![
            ("induction-rule".to_string(), rule.tag().to_string()),
            ("transition".to_string(), identity.transition.clone()),
        ];
        SemanticContextId::of_bound(LIMB_BITS as u32, &bound, &program)
    }
}

/// Whether an exact residual can be aligned for comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResidualStatus {
    /// The residual is expressed in a declared basis; differences are exact.
    Comparable,
    /// The residual cannot be aligned with the basis.  The reason is preserved
    /// and no coefficient vector is fabricated.
    Incomparable(String),
}

/// An exact mathematical residual: one coefficient polynomial per basis symbol.
///
/// There is deliberately no free `R` column and no implicit zero vector.  A term
/// outside the declared basis makes the residual [`ResidualStatus::Incomparable`]
/// rather than silently contributing zero (T11.40.3.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactResidual {
    /// The ordered basis, e.g. `["x","y","z"]`.
    pub basis: Vec<String>,
    /// One coefficient per basis symbol, in the same order.  Empty when the
    /// residual is incomparable.
    pub coefficients: Vec<BasePoly>,
    /// Whether the residual can be compared.
    pub status: ResidualStatus,
}

impl ExactResidual {
    /// Build a residual in `basis` from `(atom, coefficient)` terms.
    ///
    /// A term whose atom is not in `basis` makes the result
    /// [`ResidualStatus::Incomparable`] with the offending atom in the reason;
    /// the coefficient vector is left empty rather than filled with zeros.
    pub fn in_basis(basis: &[String], terms: &[(String, BasePoly)]) -> ExactResidual {
        let mut coefficients = vec![BasePoly::zero(); basis.len()];
        for (atom, coefficient) in terms {
            match basis.iter().position(|symbol| symbol == atom) {
                Some(index) => {
                    coefficients[index] = coefficients[index].add(coefficient);
                }
                None => {
                    return ExactResidual {
                        basis: basis.to_vec(),
                        coefficients: Vec::new(),
                        status: ResidualStatus::Incomparable(format!(
                            "term {atom:?} is outside the declared basis"
                        )),
                    };
                }
            }
        }
        ExactResidual {
            basis: basis.to_vec(),
            coefficients,
            status: ResidualStatus::Comparable,
        }
    }

    /// Whether this residual can be compared.
    pub fn is_comparable(&self) -> bool {
        matches!(self.status, ResidualStatus::Comparable)
    }

    fn comparable_with(&self, other: &ExactResidual) -> bool {
        self.is_comparable()
            && other.is_comparable()
            && self.basis == other.basis
            && self.coefficients.len() == other.coefficients.len()
    }

    /// `self - other`, exactly, when both share a basis and are comparable.
    /// Returns `None` on a status or basis mismatch; it never returns a zero
    /// vector to paper over an alignment failure.
    pub fn difference(&self, other: &ExactResidual) -> Option<ExactResidual> {
        if !self.comparable_with(other) {
            return None;
        }
        let coefficients = self
            .coefficients
            .iter()
            .zip(&other.coefficients)
            .map(|(left, right)| left.add(&right.neg()))
            .collect();
        Some(ExactResidual {
            basis: self.basis.clone(),
            coefficients,
            status: ResidualStatus::Comparable,
        })
    }

    /// `self + other`, exactly, when both share a basis and are comparable.
    pub fn sum(&self, other: &ExactResidual) -> Option<ExactResidual> {
        if !self.comparable_with(other) {
            return None;
        }
        let coefficients = self
            .coefficients
            .iter()
            .zip(&other.coefficients)
            .map(|(left, right)| left.add(right))
            .collect();
        Some(ExactResidual {
            basis: self.basis.clone(),
            coefficients,
            status: ResidualStatus::Comparable,
        })
    }

    /// The first differences `d_t = r_t - r_{t-1}` and second differences
    /// `s_t = d_t - d_{t-1}` of a comparable sequence.
    ///
    /// Returns `None` if any residual is incomparable or the bases differ.
    pub fn sequence_differences(sequence: &[ExactResidual]) -> Option<SequenceDifferences> {
        let mut d = Vec::new();
        for window in sequence.windows(2) {
            d.push(window[1].difference(&window[0])?);
        }
        let mut s = Vec::new();
        for window in d.windows(2) {
            s.push(window[1].difference(&window[0])?);
        }
        Some(SequenceDifferences { d, s })
    }
}

/// The first (`d`) and second (`s`) differences of a residual sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceDifferences {
    /// `d_t = r_t - r_{t-1}` for `t = 1..`.
    pub d: Vec<ExactResidual>,
    /// `s_t = d_t - d_{t-1}` for `t = 2..`.
    pub s: Vec<ExactResidual>,
}

/// A typed symbol identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Symbol {
    /// The symbol's name.
    pub name: String,
    /// Its type.
    pub ty: VarType,
}

impl Symbol {
    /// A number-typed symbol.
    pub fn num(name: &str) -> Symbol {
        Symbol {
            name: name.to_string(),
            ty: VarType::Num,
        }
    }

    /// An unknown-typed symbol.
    pub fn unknown(name: &str) -> Symbol {
        Symbol {
            name: name.to_string(),
            ty: VarType::Unknown,
        }
    }
}

/// How a symbol participates in the residual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyRole {
    /// The step that produces the value.
    Producer,
    /// The step that consumes it.
    Consumer,
    /// A boundary/carry term.
    Boundary,
    /// A frame fact the invariant must preserve.
    Frame,
    /// A guard/flag.
    Guard,
    /// A symbol the obligation needs that no hypothesis accounts for.
    Unaccounted,
}

/// A semantic dependency of a residual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticDependency {
    /// The symbol.
    pub symbol: Symbol,
    /// Its role.
    pub role: DependencyRole,
}

/// Where a decoded instruction introduced a residual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionProvenance {
    /// The instruction identity (an address or symbolic id).
    pub instruction: Option<String>,
    /// The register involved.
    pub register: Option<String>,
    /// The positional weight (limb index).
    pub limb: Option<usize>,
}

/// The evidence for the residual's interpretation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceSource {
    /// A real kernel goal stack.
    KernelGoalStack,
    /// The decoded instruction body.
    DecodedBody,
    /// The parsed statement.
    Statement,
    /// Several of the above.
    Combined,
}

/// The evidence for a residual's interpretation.  `detail` is diagnostic only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpretationEvidence {
    /// Where the interpretation came from.
    pub source: EvidenceSource,
    /// A diagnostic note.
    pub detail: String,
}

/// An uncovered control-flow exit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitSite {
    /// The program counter, when known.
    pub pc: Option<usize>,
    /// The phase index, when known.
    pub phase: Option<usize>,
    /// Whether the exit's postcondition is covered by the candidate.
    pub covered: bool,
}

/// The mathematical shape of a residual.  Strings appear only in `Unsupported`
/// / `Semantic` diagnostics, never as the basis of a refinement decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResidualKind {
    /// A difference between an accumulated value and a target.
    Algebraic {
        /// The difference the goal asks to be zero.
        difference: CanonicalExpr,
        /// The relations available to close it.
        relations: Vec<CanonicalExpr>,
    },
    /// A range obligation.
    Range {
        /// The expression whose range is asserted.
        expression: CanonicalExpr,
        /// The required bound.
        required: CanonicalExpr,
        /// The bound the hypotheses provide.
        available: CanonicalExpr,
    },
    /// A conservation/carry boundary obligation.
    Conservation {
        /// The surviving boundary term.
        boundary: CanonicalExpr,
        /// The unresolved part of the recurrence.
        unresolved: CanonicalExpr,
        /// The per-iteration recurrence.
        recurrence: CanonicalExpr,
    },
    /// An induction obligation (invariant not preserved).
    Inductive {
        /// The invariant.
        invariant: CanonicalExpr,
        /// The transition that fails.
        transition: CanonicalExpr,
        /// A concrete counterexample, when one is known.
        counterexample: Option<CanonicalExpr>,
    },
    /// An uncovered exit, branch or phase.
    ControlFlow {
        /// The uncovered sites.
        uncovered: Vec<ExitSite>,
        /// The postcondition expression at the exit.
        expression: CanonicalExpr,
    },
    /// A memory/aliasing/frame obligation.
    Memory {
        /// The aliasing fact.
        aliasing: CanonicalExpr,
        /// The frame fact the invariant must preserve.
        frame: CanonicalExpr,
        /// The representation relation.
        representation: CanonicalExpr,
    },
    /// A relational (two-execution) mismatch.
    Relational {
        /// The left execution's value.
        left: CanonicalExpr,
        /// The right execution's value.
        right: CanonicalExpr,
        /// The mismatch.
        mismatch: CanonicalExpr,
    },
    /// An unsupported meaning / abstraction mismatch.
    Semantic {
        /// The unsupported construct (diagnostic).
        unsupported: String,
        /// The mismatch between the abstraction and the obligation.
        abstraction_mismatch: CanonicalExpr,
    },
    /// A specification obligation.
    Specification {
        /// The inconsistency.
        inconsistency: CanonicalExpr,
        /// The missing precondition.
        missing_precondition: CanonicalExpr,
        /// A counterexample, when one is known.
        counterexample: Option<CanonicalExpr>,
    },
    /// An obligation the analyser does not yet model.
    Unsupported {
        /// The obligation identity (diagnostic).
        obligation: String,
        /// The reason (diagnostic).
        reason: String,
    },
}

/// Everything a residual must carry (T7.2.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualMeta {
    /// The mathematical expression.
    pub expression: CanonicalExpr,
    /// The originating obligation.
    pub obligation: ObligationId,
    /// The machine-semantic dependencies.
    pub dependencies: Vec<SemanticDependency>,
    /// The decoded-instruction provenance.
    pub provenance: Vec<InstructionProvenance>,
    /// The evidence for the interpretation.
    pub evidence: InterpretationEvidence,
}

/// A typed residual: what a decoded development or a kernel attempt leaves
/// unresolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Residual {
    /// The mathematical shape.
    pub kind: ResidualKind,
    /// The mandatory metadata.
    pub meta: ResidualMeta,
}

impl Residual {
    /// Construct a residual with empty provenance/dependencies; callers add
    /// the semantic content that applies.
    pub fn new(kind: ResidualKind, meta: ResidualMeta) -> Residual {
        Residual { kind, meta }
    }

    /// A one-line description for the route log.  Diagnostic only.
    pub fn describe(&self) -> String {
        let kind = match &self.kind {
            ResidualKind::Algebraic {
                difference,
                relations,
            } => format!(
                "algebraic difference={} relations={} obligations={}",
                difference.render(),
                relations.len(),
                self.meta.obligation.identity
            ),
            ResidualKind::Range {
                expression,
                required,
                available,
            } => format!(
                "range {} required={} available={} obligation={}",
                expression.render(),
                required.render(),
                available.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Conservation {
                boundary,
                unresolved,
                recurrence,
            } => format!(
                "conservation boundary={} unresolved={} recurrence={} obligation={}",
                boundary.render(),
                unresolved.render(),
                recurrence.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Inductive {
                invariant,
                transition,
                ..
            } => format!(
                "inductive invariant={} transition={} obligation={}",
                invariant.render(),
                transition.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::ControlFlow {
                uncovered,
                expression,
            } => format!(
                "control-flow uncovered={:?} expression={} obligation={}",
                uncovered,
                expression.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Memory {
                aliasing,
                frame,
                representation,
            } => format!(
                "memory aliasing={} frame={} representation={} obligation={}",
                aliasing.render(),
                frame.render(),
                representation.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Relational {
                left,
                right,
                mismatch,
            } => format!(
                "relational left={} right={} mismatch={} obligation={}",
                left.render(),
                right.render(),
                mismatch.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Semantic {
                unsupported,
                abstraction_mismatch,
            } => format!(
                "semantic unsupported={} mismatch={} obligation={}",
                unsupported,
                abstraction_mismatch.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Specification {
                inconsistency,
                missing_precondition,
                ..
            } => format!(
                "specification inconsistency={} missing_precondition={} obligation={}",
                inconsistency.render(),
                missing_precondition.render(),
                self.meta.obligation.identity
            ),
            ResidualKind::Unsupported { obligation, reason } => {
                format!("unsupported obligation={obligation} reason={reason}")
            }
        };
        format!(
            "{kind} deps={:?} provenance={:?} evidence={:?}",
            self.meta
                .dependencies
                .iter()
                .map(|d| (d.symbol.name.clone(), format!("{:?}", d.role)))
                .collect::<Vec<_>>(),
            self.meta
                .provenance
                .iter()
                .map(|p| (p.instruction.clone(), p.register.clone(), p.limb))
                .collect::<Vec<_>>(),
            self.meta.evidence
        )
    }
}

/// One weighted atom in a sparse sum.  `weight` is the exponent of `B`: the
/// term contributes `B^weight * atom`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparseTerm {
    /// The symbolic atom, e.g. `z@3`, `2^s*a@3`, `c@3`.
    pub atom: String,
    /// The weight exponent of the limb base `B`.
    pub weight: usize,
    /// The integer coefficient.
    pub coeff: i64,
}

/// A sparse sum of weighted atoms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SparseSum {
    /// The non-zero terms.
    pub terms: Vec<SparseTerm>,
}

impl SparseSum {
    /// Add `coeff * B^weight * atom`.
    pub fn add(&mut self, atom: impl Into<String>, weight: usize, coeff: i64) {
        let atom = atom.into();
        if let Some(t) = self
            .terms
            .iter_mut()
            .find(|t| t.atom == atom && t.weight == weight)
        {
            t.coeff += coeff;
            return;
        }
        self.terms.push(SparseTerm {
            atom,
            weight,
            coeff,
        });
    }

    /// Drop zero terms and order deterministically.
    pub fn normalise(&mut self) {
        self.terms.retain(|t| t.coeff != 0);
        self.terms.sort_by(|a, b| {
            a.weight
                .cmp(&b.weight)
                .then_with(|| atom_rank(&a.atom).cmp(&atom_rank(&b.atom)))
                .then_with(|| a.atom.cmp(&b.atom))
        });
    }

    /// The surviving carry/remainder atoms, normalised.  These are the boundary
    /// terms the telescoping sum leaves behind.  A left shift propagates an
    /// overflow `c@k`; a right shift propagates a remainder `r@k`, and a masked
    /// carried word carries a leading `mask*` factor.  An addition/subtraction
    /// chain leaves the initial carry/borrow `c@0`/`bo@0` and the final
    /// `c@k`/`bo@k`.
    fn carry_survivors(&self) -> Vec<SparseTerm> {
        self.terms
            .iter()
            .filter(|t| {
                t.atom.starts_with("c@")
                    || t.atom.starts_with("r@")
                    || t.atom.starts_with("bo@")
                    || t.atom.starts_with("mask*c@")
                    || t.atom.starts_with("mask*r@")
            })
            .cloned()
            .collect()
    }
}

/// Order atoms so that the bulk (`z`, then the shifted source `2^s*a`) precede
/// the carry atoms in a deterministic rendering.
fn atom_rank(atom: &str) -> u8 {
    if atom.starts_with("z@") {
        0
    } else if atom.starts_with("2^s*a@") || atom.starts_with("a@") {
        1
    } else if atom.starts_with("b@") {
        2
    } else if atom.starts_with("c@") || atom.starts_with("bo@") {
        3
    } else {
        4
    }
}

/// Render a sparse sum as a readable relation `... = 0`.
pub fn render_sum(sum: &SparseSum) -> String {
    let mut out = String::new();
    let mut first = true;
    for t in &sum.terms {
        if t.coeff == 0 {
            continue;
        }
        if first {
            if t.coeff < 0 {
                out.push('-');
            }
        } else {
            out.push_str(if t.coeff < 0 { " - " } else { " + " });
        }
        let mag = t.coeff.unsigned_abs();
        if mag != 1 || t.weight == 0 {
            let _ = write!(out, "{mag}*");
        }
        if t.weight > 0 {
            let _ = write!(out, "B^{}*", t.weight);
        }
        out.push_str(&t.atom);
        first = false;
    }
    if out.is_empty() {
        out.push('0');
    }
    let _ = write!(out, " = 0");
    out
}

/// The per-iteration relation of a left-shift body, at limb `j`, in the form
/// `z_j - 2^s*a_j - c_j + B*c_{j+1} = 0`.
///
/// `carry_in_zero` removes the initial carry atom `c@0` from the sum, because a
/// preamble step zeroes the carry register.
pub fn shl_recurrence(j: usize, carry_in_zero: bool) -> Vec<SparseTerm> {
    let mut terms = Vec::new();
    terms.push(SparseTerm {
        atom: format!("z@{j}"),
        weight: j,
        coeff: 1,
    });
    terms.push(SparseTerm {
        atom: format!("2^s*a@{j}"),
        weight: j,
        coeff: -1,
    });
    if j > 0 || !carry_in_zero {
        terms.push(SparseTerm {
            atom: format!("c@{j}"),
            weight: j,
            coeff: -1,
        });
    }
    terms.push(SparseTerm {
        atom: format!("c@{}", j + 1),
        weight: j + 1,
        coeff: 1,
    });
    terms
}

/// Form the weighted sum of a per-iteration relation over the prefix
/// `0..k`, cancelling the intermediate carry atoms telescopically.
///
/// This is the required discovery primitive: the coefficients are the
/// positional weights `B^j`; the cancellation is symbolically combining equal
/// `(atom, weight)` cells.  `ablate` disables the cancellation by dropping the
/// carry atoms entirely, which is the ablation control: the naive relation
/// `2^s A_k = Z_k` with no weighted carry.
pub fn telescope<F>(k: usize, recurrence: F, ablate: bool) -> SparseSum
where
    F: Fn(usize) -> Vec<SparseTerm>,
{
    let mut sum = SparseSum::default();
    for j in 0..k {
        for term in recurrence(j) {
            if ablate && term.atom.starts_with("c@") {
                // Ablation: the weighted-carry constructor is disabled.
                continue;
            }
            sum.add(term.atom, term.weight, term.coeff);
        }
    }
    sum.normalise();
    sum
}

/// The per-limb recurrence of an addition body at limb `j`, derived from the
/// decoded `adcs`/`adc` step: `a_j + b_j + c_j - z_j - B*c_{j+1} = 0`.
///
/// `has_a`/`has_b` say whether this phase loads that operand; a padding or
/// unequal-length tail omits one and the corresponding term is `0`.  The
/// initial carry atom `c@0` is always emitted (defect C: a surviving boundary
/// term is never dropped, even when a preamble `ands` clears the flag).
pub fn add_recurrence(j: usize, has_a: bool, has_b: bool) -> Vec<SparseTerm> {
    let mut terms = Vec::new();
    if has_a {
        terms.push(SparseTerm {
            atom: format!("a@{j}"),
            weight: j,
            coeff: 1,
        });
    }
    if has_b {
        terms.push(SparseTerm {
            atom: format!("b@{j}"),
            weight: j,
            coeff: 1,
        });
    }
    terms.push(SparseTerm {
        atom: format!("z@{j}"),
        weight: j,
        coeff: -1,
    });
    terms.push(SparseTerm {
        atom: format!("c@{j}"),
        weight: j,
        coeff: 1,
    });
    terms.push(SparseTerm {
        atom: format!("c@{}", j + 1),
        weight: j + 1,
        coeff: -1,
    });
    terms
}

/// The per-limb recurrence of a subtraction body at limb `j`, derived from the
/// decoded `sbcs`/`sbc` step: `a_j - b_j - bo_j - z_j + B*bo_{j+1} = 0`, where
/// `bo_j` is the borrow into limb `j`.
pub fn sub_recurrence(j: usize, has_a: bool, has_b: bool) -> Vec<SparseTerm> {
    let mut terms = Vec::new();
    if has_a {
        terms.push(SparseTerm {
            atom: format!("a@{j}"),
            weight: j,
            coeff: 1,
        });
    }
    if has_b {
        terms.push(SparseTerm {
            atom: format!("b@{j}"),
            weight: j,
            coeff: -1,
        });
    }
    terms.push(SparseTerm {
        atom: format!("z@{j}"),
        weight: j,
        coeff: -1,
    });
    terms.push(SparseTerm {
        atom: format!("bo@{j}"),
        weight: j,
        coeff: -1,
    });
    terms.push(SparseTerm {
        atom: format!("bo@{}", j + 1),
        weight: j + 1,
        coeff: 1,
    });
    terms
}

/// Per-phase operand shape of a multi-phase addition/subtraction: which of the
/// two operands the phase actually loads.  The principal loops load both; an
/// unequal-length tail loads the longer operand alone; the zero-fill pad loads
/// neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseOperands {
    pub has_a: bool,
    pub has_b: bool,
}

/// A discovered addition/subtraction relation: the per-phase per-limb
/// recurrences, the telescoped global relation (with the complete boundary,
/// including the initial carry/borrow), and the surviving boundary word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArithDiscovery {
    pub form: String,
    /// The per-phase recurrences rendered with their pad/tail operand shape.
    pub per_iteration: String,
    /// The global relation `A_k [+/-] B_k [+/-] c0 = Z_k [+/-] B^k c_k`.
    pub relation: String,
    /// The final carried word `B^k*c_k` / `B^k*bo_k`.
    pub boundary: String,
    /// The initial carry/borrow term `c_0` / `bo_0`.
    pub initial: String,
    /// The telescoped sparse sum, retained for tests.
    pub sum: SparseSum,
}

/// Discover the addition/subtraction global relation for `k` processed limbs.
///
/// `phases` gives the operand shape of each phase in limb order; the telescope
/// is over the concatenation, so the padding/tail phases contribute their own
/// (zeroed-operand) terms and the surviving initial carry/borrow is kept.  The
/// result for addition is `A_k + B_k + c_0 = Z_k + B^k c_k`; for subtraction
/// `A_k - B_k - bo_0 = Z_k - B^k bo_k`.
pub fn discover_arith(form: &str, phases: &[PhaseOperands]) -> ArithDiscovery {
    let add = form == "add";
    let mut recurrences: Vec<(usize, Vec<SparseTerm>)> = Vec::new();
    let mut j = 0usize;
    for p in phases {
        recurrences.push((
            j,
            if add {
                add_recurrence(j, p.has_a, p.has_b)
            } else {
                sub_recurrence(j, p.has_a, p.has_b)
            },
        ));
        j += 1;
    }
    let k = j;
    let mut sum = SparseSum::default();
    for (_, terms) in &recurrences {
        for t in terms {
            sum.add(t.atom.clone(), t.weight, t.coeff);
        }
    }
    sum.normalise();
    let mut parts = Vec::new();
    for (limb, terms) in &recurrences {
        let mut s = SparseSum::default();
        for t in terms {
            s.add(t.atom.clone(), t.weight, t.coeff);
        }
        s.normalise();
        parts.push(format!("j={limb}: {}", render_sum(&s)));
    }
    let per_iteration = parts.join("; ");
    // The carried word survives at the top weight; its coefficient is -1 for
    // addition (`-B^k c_k`) and +1 for subtraction (`+B^k bo_k`).
    let final_atom = if add { "c@" } else { "bo@" };
    let initial_atom = if add { "c@0" } else { "bo@0" };
    let boundary = sum
        .terms
        .iter()
        .filter(|t| t.atom == format!("{final_atom}{k}"))
        .map(|t| format!("B^{}*{}", t.weight, t.atom))
        .next()
        .unwrap_or_else(|| "-".to_string());
    let initial = sum
        .terms
        .iter()
        .find(|t| t.atom == initial_atom)
        .map(|t| format!("{}{}", if t.coeff < 0 { "-" } else { "+" }, t.atom))
        .unwrap_or_else(|| "+".to_string() + initial_atom);
    let relation = if add {
        format!("A_{k} + B_{k} + c_0 = Z_{k} + B^{k} c_{k}")
    } else {
        format!("A_{k} - B_{k} - bo_0 = Z_{k} - B^{k} bo_{k}")
    };
    ArithDiscovery {
        form: form.to_string(),
        per_iteration,
        relation,
        boundary,
        initial,
        sum,
    }
}

/// Split the plan's phases into the executed *paths*.
///
/// A multi-tail addition/subtraction slice lists the phases of both unequal-
/// length branches.  Each branch start loads both operands; the branch's tail
/// loads the longer operand alone.  The destination zero-fill pad (neither
/// operand) follows every branch, so it is appended to each path.  A flat
/// telescope over all phases would mix the branches and is wrong; each path is
/// a consecutive chain of destination limbs and telescopes on its own.
pub fn split_arith_paths(phases: &[PhaseOperands]) -> Vec<Vec<PhaseOperands>> {
    let mains: Vec<usize> = phases
        .iter()
        .enumerate()
        .filter(|(_, p)| p.has_a && p.has_b)
        .map(|(i, _)| i)
        .collect();
    let pads: Vec<PhaseOperands> = phases
        .iter()
        .filter(|p| !p.has_a && !p.has_b)
        .cloned()
        .collect();
    if mains.is_empty() {
        let mut only: Vec<PhaseOperands> = phases
            .iter()
            .filter(|p| p.has_a || p.has_b)
            .cloned()
            .collect();
        only.extend(pads);
        return vec![only];
    }
    let mut paths = Vec::new();
    for (mi, &m) in mains.iter().enumerate() {
        let end = mains.get(mi + 1).copied().unwrap_or(phases.len());
        let mut path = vec![phases[m]];
        for p in &phases[m + 1..end] {
            if p.has_a || p.has_b {
                path.push(*p);
            }
        }
        path.extend(pads.iter().cloned());
        paths.push(path);
    }
    paths
}

/// Discover every branch path's relation.  Each returned entry is a single
/// consecutive-limb telescope; the boundary and initial terms are complete per
/// path (defect C).
pub fn discover_arith_paths(form: &str, phases: &[PhaseOperands]) -> Vec<ArithDiscovery> {
    split_arith_paths(phases)
        .iter()
        .map(|path| discover_arith(form, path))
        .collect()
}

/// The boundary term of a telescope, direction-aware.
fn telescope_boundary(sum: &SparseSum, direction: ShiftDirection) -> Option<SparseTerm> {
    let survivors = sum.carry_survivors();
    match direction {
        ShiftDirection::Left => survivors
            .into_iter()
            .filter(|t| t.coeff > 0)
            .max_by_key(|t| t.weight),
        // The downward chain leaves its processed boundary at the highest
        // weight with a *negative* coefficient (the remainder it carries in).
        ShiftDirection::Right => survivors
            .into_iter()
            .filter(|t| t.coeff < 0)
            .max_by_key(|t| t.weight),
    }
}

/// Inputs the discovery needs, all derived from the decoded plan and the
/// parsed statement.  Nothing here is target-specific.
#[derive(Debug, Clone)]
pub struct ShiftInput<'a> {
    /// `arm` or `x86`.
    pub arch: &'a str,
    /// `shl` or `shr`.
    pub form: &'a str,
    /// HOL variable name of the destination.
    pub result: &'a str,
    /// HOL variable name of the shift count.
    pub count: &'a str,
    /// HOL variable name of the source value.
    pub src_value: &'a str,
    /// The destination base register (`X1`, `RSI`, ...).
    pub dst_reg: &'a str,
    /// The register that crosses the back edge (`X7`, `RAX`, ...).
    pub carry_reg: &'a str,
    /// The instruction that writes `carry_reg` in the principal body.
    pub carry_writer: &'a str,
    /// Whether the preamble zeroes `carry_reg`.
    pub carry_in_zero: bool,
    /// The instruction id that produces the carry word.
    pub producer: String,
    /// The instruction id that consumes the carry word.
    pub consumer: String,
    /// The flag the carry step reads or writes, or `-`.
    pub flag: String,
    /// Disable the weighted-carry constructor (the ablation control).
    pub ablate: bool,
    /// DSFB-vs-baseline control: keep the same arithmetic relationships and
    /// candidate grammar, but do **not** consume the residual.  The engine
    /// still computes the telescoped relation; the proposed candidate ignores
    /// it and stays naive.  Comparing the two configurations says whether
    /// residual interpretation changes the outcome at all.
    pub baseline: bool,
    /// The decoded principal-loop body.  The per-iteration relation is read
    /// out of these instructions; it is never supplied as a constant.
    pub body: &'a [Step],
}

/// The candidate the mechanism proposes, with its typed residual.
#[derive(Debug, Clone)]
pub struct Discovery {
    /// The discovered loop invariant (HOL term body).
    pub invariant: String,
    /// The telescoped global relation, rendered.
    pub relation: String,
    /// The decoded per-iteration relation, rendered.
    pub per_iteration: String,
    /// The surviving boundary term (for the report).
    pub boundary: String,
    /// The typed residual the discovery rests on.
    pub residual: Residual,
    /// Every candidate considered and its outcome.
    pub trace: Vec<String>,
    /// Whether the telescoping (non-ablated) route produced the candidate.
    pub discovered: bool,
}

/// How the carried register encodes the boundary word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryForm {
    /// The register holds the shifted-out word directly (ARM `lsr`/`lsl`).
    Direct,
    /// The register holds the unshifted limb; the boundary is its high part
    /// (`x86` `shld` source), i.e. `val(reg) DIV 2^(64-s)`.
    HighPart,
    /// The register holds the raw (unshifted, unmasked) limb, from which the
    /// boundary is recovered as `val(reg) MOD 2^s` (the x86 right-shift
    /// `shrd` source).
    RawLimb,
    /// The register holds `2^(64-s)` times the low part of the limb (ARM
    /// `lsl` underflow, used by the right shift).
    LowPart,
}

/// Which way a shift chain traverses the limb array.
///
/// A left shift starts at limb 0 and carries its overflow **upward**; a right
/// shift starts at the top limb and carries its remainder/underflow
/// **downward**.  The two are not the same recurrence with a sign flip: the
/// processed region, the carried word and the boundary conditions all differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShiftDirection {
    /// Low limb to high limb (`shl`); overflow carried to limb `j + 1`.
    Left,
    /// High limb to low limb (`shr`); remainder carried to limb `j - 1`.
    Right,
}

impl ShiftDirection {
    /// Map the parsed form token to its traversal direction.
    pub fn from_form(form: &str) -> Result<Self, String> {
        match form {
            "shl" => Ok(ShiftDirection::Left),
            "shr" => Ok(ShiftDirection::Right),
            other => Err(format!("unknown shift form {other:?}")),
        }
    }

    /// The parsed form token.
    pub fn token(self) -> &'static str {
        match self {
            ShiftDirection::Left => "shl",
            ShiftDirection::Right => "shr",
        }
    }
}

fn canon_reg(op: &str) -> String {
    op.trim().trim_start_matches('%').to_ascii_uppercase()
}

fn is_memory(op: &str) -> bool {
    op.contains('[') || op.contains("PTR")
}

/// A symbolic word value built from a decoded loop body.
///
/// The indices are schematic: `Limb` is the digit loaded in the current
/// iteration and `Carry` is the carried register's value at the loop head.
/// When the recurrence is rendered at iteration `j` those become `a@j` and
/// `c@j`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Sym {
    /// The limb loaded this iteration.
    Limb,
    /// The carried register's value at the loop head.
    Carry,
    /// `(v * 2^s) MOD 2^64` (a left shift by `s`).
    LowLeft(Box<Sym>),
    /// `v DIV 2^(64-s)` (the high part a left shift discards).
    HighLeft(Box<Sym>),
    /// `v DIV 2^s` (a right shift by `s`).
    LowRight(Box<Sym>),
    /// `(v * 2^(64-s)) MOD 2^64` (the low part a right shift promotes).
    HighRight(Box<Sym>),
    /// Disjoint bitwise OR (addition when the operands are disjoint).
    Or(Box<Sym>, Box<Sym>),
    /// A mask applied to a carried word (the `csetm`/`and` guard).
    Masked(Box<Sym>),
    /// A plain register copy.
    Copy(Box<Sym>),
    /// Something the modelled instruction subset does not interpret.
    Unknown(String),
}

fn strip(s: &Sym) -> &Sym {
    match s {
        Sym::Copy(inner) => strip(inner),
        _ => s,
    }
}

fn strip_mask(s: &Sym) -> (&Sym, bool) {
    match s {
        Sym::Copy(inner) => strip_mask(inner),
        Sym::Masked(inner) => {
            let (v, _) = strip_mask(inner);
            (v, true)
        }
        _ => (s, false),
    }
}

fn describe_sym(s: &Sym) -> String {
    match strip(s) {
        Sym::Limb => "a@j".to_string(),
        Sym::Carry => "c@j".to_string(),
        Sym::LowLeft(v) => format!("2^s*({}) MOD 2^64", describe_sym(v)),
        Sym::HighLeft(v) => format!("({}) DIV 2^(64-s)", describe_sym(v)),
        Sym::LowRight(v) => format!("({}) DIV 2^s", describe_sym(v)),
        Sym::HighRight(v) => format!("2^(64-s)*({})", describe_sym(v)),
        Sym::Or(a, b) => format!("({}) OR ({})", describe_sym(a), describe_sym(b)),
        Sym::Masked(v) => format!("mask*({})", describe_sym(v)),
        Sym::Copy(v) => describe_sym(v),
        Sym::Unknown(name) => name.clone(),
    }
}

/// The shift-count register, recovered from the first shift instruction.
fn shift_count_register(steps: &[Step]) -> Option<String> {
    for s in steps {
        if matches!(s.mnemonic.as_str(), "lsl" | "lsr" | "shld" | "shrd") {
            if let Some(cnt) = s.operands.get(2) {
                return Some(canon_reg(cnt));
            }
        }
    }
    None
}

fn negated_registers(steps: &[Step]) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for s in steps {
        if s.mnemonic == "neg" && s.operands.len() == 2 {
            m.insert(canon_reg(&s.operands[0]), canon_reg(&s.operands[1]));
        }
    }
    m
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CountKind {
    ByShift,
    ByComplement,
}

fn count_kind(cnt: &str, shift_reg: &str, negated: &BTreeMap<String, String>) -> CountKind {
    let c = canon_reg(cnt);
    let s = canon_reg(shift_reg);
    if c == s {
        CountKind::ByShift
    } else if negated.get(&c).map(|v| v == &s).unwrap_or(false) {
        CountKind::ByComplement
    } else if matches!(c.as_str(), "CL" | "ECX" | "RCX") {
        // x86 `shld`/`shrd` take the count in `cl` directly.
        CountKind::ByShift
    } else {
        // ARM spells the complementary shift by a second, negated register
        // (`x5 = -x4`), which lives in the preamble.  A different count
        // register in the same body is therefore the `64 - s` form.
        CountKind::ByComplement
    }
}

struct BodyState {
    regs: BTreeMap<String, Sym>,
    stores: Vec<(String, Sym)>,
    /// One readable equation per interpreted instruction that writes a value.
    equations: Vec<String>,
}

/// Symbolise every instruction in a decoded loop body over its registers.
///
/// This is a deliberately small interpreter: it knows the register-transfer
/// semantics of the load/store, move, shift, OR, AND and negate instructions
/// that the shift families use, and it treats the counter/branch/flags steps as
/// opaque.  No recurrence is assumed: the equations are read out of the
/// instructions, and the caller derives the per-iteration relation from them.
fn symbolise_body(
    steps: &[Step],
    carry_reg: &str,
    direction: ShiftDirection,
) -> Result<BodyState, String> {
    let shift_reg = shift_count_register(steps)
        .ok_or_else(|| "body: no shift instruction (lsl/lsr/shld/shrd)".to_string())?;
    let negated = negated_registers(steps);
    let carry = canon_reg(carry_reg);
    let mut state = BodyState {
        regs: BTreeMap::new(),
        stores: Vec::new(),
        equations: Vec::new(),
    };
    state.regs.insert(carry, Sym::Carry);

    let get = |regs: &BTreeMap<String, Sym>, op: &str| -> Sym {
        regs.get(&canon_reg(op))
            .cloned()
            .unwrap_or_else(|| Sym::Unknown(canon_reg(op)))
    };

    for s in steps {
        let ops = &s.operands;
        match s.mnemonic.as_str() {
            "ldr" => {
                if let Some(d) = ops.first() {
                    if !is_memory(d) {
                        let d = canon_reg(d);
                        state.equations.push(format!("{d} = a@j"));
                        state.regs.insert(d, Sym::Limb);
                    }
                }
            }
            "lsl" | "lsr" => {
                let d = match ops.first() {
                    Some(x) => canon_reg(x),
                    None => continue,
                };
                let src = match ops.get(1) {
                    Some(x) => get(&state.regs, x),
                    None => continue,
                };
                let cnt = match ops.get(2) {
                    Some(x) => x.clone(),
                    None => continue,
                };
                let val = match (s.mnemonic.as_str(), count_kind(&cnt, &shift_reg, &negated)) {
                    ("lsl", CountKind::ByShift) => Sym::LowLeft(Box::new(src)),
                    ("lsl", CountKind::ByComplement) => Sym::HighRight(Box::new(src)),
                    ("lsr", CountKind::ByShift) => Sym::LowRight(Box::new(src)),
                    ("lsr", CountKind::ByComplement) => Sym::HighLeft(Box::new(src)),
                    _ => Sym::Unknown(d.clone()),
                };
                state
                    .equations
                    .push(format!("{d} = {}", describe_sym(&val)));
                state.regs.insert(d, val);
            }
            "shld" | "shrd" => {
                let d = match ops.first() {
                    Some(x) => canon_reg(x),
                    None => continue,
                };
                let src = match ops.get(1) {
                    Some(x) => get(&state.regs, x),
                    None => continue,
                };
                let prev = get(&state.regs, &d);
                let val = if s.mnemonic == "shld" {
                    Sym::Or(
                        Box::new(Sym::LowLeft(Box::new(prev))),
                        Box::new(Sym::HighLeft(Box::new(src))),
                    )
                } else {
                    Sym::Or(
                        Box::new(Sym::LowRight(Box::new(prev))),
                        Box::new(Sym::HighRight(Box::new(src))),
                    )
                };
                state
                    .equations
                    .push(format!("{d} = {}", describe_sym(&val)));
                state.regs.insert(d, val);
            }
            "orr" | "or" => {
                let d = match ops.first() {
                    Some(x) => canon_reg(x),
                    None => continue,
                };
                let a = match ops.get(1) {
                    Some(x) => get(&state.regs, x),
                    None => continue,
                };
                let b = match ops.get(2) {
                    Some(x) => get(&state.regs, x),
                    None => continue,
                };
                let val = Sym::Or(Box::new(a), Box::new(b));
                state
                    .equations
                    .push(format!("{d} = {}", describe_sym(&val)));
                state.regs.insert(d, val);
            }
            "and" => {
                let d = match ops.first() {
                    Some(x) => canon_reg(x),
                    None => continue,
                };
                let src = match ops.get(1) {
                    Some(x) => get(&state.regs, x),
                    None => continue,
                };
                let val = Sym::Masked(Box::new(src));
                state
                    .equations
                    .push(format!("{d} = {}", describe_sym(&val)));
                state.regs.insert(d, val);
            }
            "mov" if ops.len() == 2 => {
                if is_memory(&ops[0]) {
                    // x86 destination-in-memory form: a store.
                    let val = get(&state.regs, &ops[1]);
                    state.stores.push((ops[0].clone(), val));
                } else if is_memory(&ops[1]) {
                    // x86 memory-source form: a load of the next limb.
                    let d = canon_reg(&ops[0]);
                    state.equations.push(format!("{d} = a@j"));
                    state.regs.insert(d, Sym::Limb);
                } else {
                    let d = canon_reg(&ops[0]);
                    let val = Sym::Copy(Box::new(get(&state.regs, &ops[1])));
                    state
                        .equations
                        .push(format!("{d} = {}", describe_sym(&val)));
                    state.regs.insert(d, val);
                }
            }
            "str" if ops.len() == 2 => {
                let val = get(&state.regs, &ops[0]);
                state.stores.push((ops[1].clone(), val));
            }
            // Counter, flag and branch steps: they move the induction variable
            // and set flags, but they do not define a limb value.  `neg` is
            // recorded by `negated_registers` and is opaque here.
            _ => {}
        }
    }
    let _ = direction;
    Ok(state)
}

/// The per-iteration relation read out of a decoded body.
#[derive(Debug, Clone)]
pub struct BodyModel {
    /// The traversal direction.
    pub direction: ShiftDirection,
    /// How the carried register encodes the boundary word.
    pub carry_form: CarryForm,
    /// One readable equation per interpreted instruction.
    pub equations: Vec<String>,
    /// The processed region the traversal covers.
    pub processed: String,
    /// Extra guards (e.g. a masking step) the body imposes.
    pub guards: Vec<String>,
    kind: RecKind,
}

#[derive(Debug, Clone)]
enum RecKind {
    Left { carry_in: String, carry_out: String },
    Right,
}

impl BodyModel {
    /// The per-iteration relation at limb `j`, as sparse weighted terms.
    ///
    /// Left: `z_j - 2^s a_j - <carry-in> + B <carry-out> = 0`.
    /// Right: `2^s z_j - a_j + r_j - B r_(j+1) = 0`, the propagated remainder
    /// `r` replacing the overflow carry.
    pub fn recurrence(&self, j: usize, carry_in_zero: bool) -> Vec<SparseTerm> {
        match &self.kind {
            RecKind::Left {
                carry_in,
                carry_out,
            } => {
                let mut terms = vec![
                    SparseTerm {
                        atom: format!("z@{j}"),
                        weight: j,
                        coeff: 1,
                    },
                    SparseTerm {
                        atom: format!("2^s*a@{j}"),
                        weight: j,
                        coeff: -1,
                    },
                ];
                if j > 0 || !carry_in_zero {
                    terms.push(SparseTerm {
                        atom: carry_in.replace("{j}", &j.to_string()),
                        weight: j,
                        coeff: -1,
                    });
                }
                terms.push(SparseTerm {
                    atom: carry_out.replace("{j}", &(j + 1).to_string()),
                    weight: j + 1,
                    coeff: 1,
                });
                terms
            }
            RecKind::Right => vec![
                SparseTerm {
                    atom: format!("2^s*z@{j}"),
                    weight: j,
                    coeff: 1,
                },
                SparseTerm {
                    atom: format!("a@{j}"),
                    weight: j,
                    coeff: -1,
                },
                SparseTerm {
                    atom: format!("r@{j}"),
                    weight: j,
                    coeff: 1,
                },
                SparseTerm {
                    atom: format!("r@{}", j + 1),
                    weight: j + 1,
                    coeff: -1,
                },
            ],
        }
    }
}

/// Derive the per-iteration relation from the decoded loop body.
///
/// Nothing about the target is supplied: the carry register is the only
/// external name (the shape plan identifies the register that crosses the back
/// edge), and every coefficient and boundary atom is read out of the
/// instruction semantics.
pub fn extract_body(
    steps: &[Step],
    carry_reg: &str,
    direction: ShiftDirection,
) -> Result<BodyModel, String> {
    let state = symbolise_body(steps, carry_reg, direction)?;
    let (_, store) = state
        .stores
        .last()
        .ok_or_else(|| "body: no destination store".to_string())?;
    let carry_out_raw = state
        .regs
        .get(&canon_reg(carry_reg))
        .cloned()
        .unwrap_or_else(|| Sym::Unknown(canon_reg(carry_reg)));
    let (carry_out, masked) = strip_mask(&carry_out_raw);
    let mut guards = Vec::new();
    if masked {
        guards.push("carry word is masked by bitval(~(s MOD 64 = 0))".to_string());
    }
    let store_val = strip(store);
    let (a, b) = match store_val {
        Sym::Or(a, b) => (strip(a), strip(b)),
        _ => {
            return Err(format!(
                "body: destination store is not a disjoint OR ({} )",
                describe_sym(store)
            ))
        }
    };
    match direction {
        ShiftDirection::Left => {
            let (lo, carry_in) = if matches!(a, Sym::LowLeft(_)) {
                (a, b)
            } else if matches!(b, Sym::LowLeft(_)) {
                (b, a)
            } else {
                return Err(format!(
                    "body: left-shift store has no shifted low part ({})",
                    describe_sym(store)
                ));
            };
            match strip(lo) {
                Sym::LowLeft(inner) if matches!(strip(inner), Sym::Limb) => {}
                other => {
                    return Err(format!(
                        "body: left-shift low part is not a shift of the loaded limb ({})",
                        describe_sym(other)
                    ))
                }
            }
            let carry_in = match strip(carry_in) {
                Sym::Carry => "c@{j}".to_string(),
                Sym::HighLeft(inner) if matches!(strip(inner), Sym::Carry) => {
                    "c@{j} DIV 2 EXP (64 - s)".to_string()
                }
                other => {
                    return Err(format!(
                        "body: left-shift carry-in is not the carried register ({})",
                        describe_sym(other)
                    ))
                }
            };
            let (carry_out_atom, form) = match carry_out {
                Sym::HighLeft(inner) if matches!(strip(inner), Sym::Limb) => {
                    ("c@{j}", CarryForm::Direct)
                }
                Sym::Limb => ("c@{j} DIV 2 EXP (64 - s)", CarryForm::HighPart),
                other => {
                    return Err(format!(
                        "body: left-shift carry-out has no recognisable encoding ({})",
                        describe_sym(other)
                    ))
                }
            };
            Ok(BodyModel {
                direction,
                carry_form: form,
                equations: state.equations,
                processed: "low limbs 0..i (counter ascending); overflow carried to limb i+1"
                    .to_string(),
                guards,
                kind: RecKind::Left {
                    carry_in,
                    carry_out: carry_out_atom.to_string(),
                },
            })
        }
        ShiftDirection::Right => {
            let (lo, carry_in) = if matches!(a, Sym::LowRight(_)) {
                (a, b)
            } else if matches!(b, Sym::LowRight(_)) {
                (b, a)
            } else {
                return Err(format!(
                    "body: right-shift store has no shifted high part ({})",
                    describe_sym(store)
                ));
            };
            match strip(lo) {
                Sym::LowRight(inner) if matches!(strip(inner), Sym::Limb) => {}
                other => {
                    return Err(format!(
                        "body: right-shift high part is not a shift of the loaded limb ({})",
                        describe_sym(other)
                    ))
                }
            }
            let carry_in_ok = match strip(carry_in) {
                // ARM: the carried register holds the promoted remainder.
                Sym::Carry => true,
                // x86: `shrd` promotes `carry << (64-s)`.
                Sym::HighRight(inner) if matches!(strip(inner), Sym::Carry) => true,
                _ => false,
            };
            if !carry_in_ok {
                return Err(format!(
                    "body: right-shift carry-in is not the promoted remainder ({})",
                    describe_sym(carry_in)
                ));
            }
            let form = match carry_out {
                Sym::HighRight(inner) if matches!(strip(inner), Sym::Limb) => CarryForm::LowPart,
                Sym::Limb => CarryForm::RawLimb,
                other => {
                    return Err(format!(
                        "body: right-shift carry-out has no recognisable encoding ({})",
                        describe_sym(other)
                    ))
                }
            };
            Ok(BodyModel {
                direction,
                carry_form: form,
                equations: state.equations,
                processed:
                    "high limbs n-1..n-i (counter descending); remainder carried to limb i-1"
                        .to_string(),
                guards,
                kind: RecKind::Right,
            })
        }
    }
}

/// The boundary expression for the carried word, in the plan's HOL spelling.
fn boundary_expr(input: &ShiftInput, form: CarryForm) -> String {
    let reg = input.carry_reg;
    let count = input.count;
    match form {
        CarryForm::Direct => format!("val(read {reg} t)"),
        CarryForm::HighPart => format!("val(read {reg} t) DIV 2 EXP (64 - {count} MOD 64)"),
        CarryForm::RawLimb => format!("val(read {reg} t) MOD 2 EXP ({count} MOD 64)"),
        CarryForm::LowPart => format!("val(read {reg} t) DIV 2 EXP (64 - {count} MOD 64)"),
    }
}

/// Discover the shift invariant by telescoping the decoded recurrence.
///
/// Returns `Err` only when the recurrence does not telescope to a single
/// boundary term, which is a real finding (the body is not a plain carry
/// recurrence and the generic procedure does not apply).
pub fn discover_shift(input: &ShiftInput) -> Result<Discovery, String> {
    let ablate = input.ablate;
    let direction = ShiftDirection::from_form(input.form)?;
    // Defect A/D: the per-iteration relation is read out of the decoded body.
    let model = extract_body(input.body, input.carry_reg, direction)?;
    let mut trace = Vec::new();
    for eq in &model.equations {
        trace.push(format!("equation {eq}"));
    }
    trace.push(format!("processed {}", model.processed));
    for g in &model.guards {
        trace.push(format!("guard {g}"));
    }

    // Derive the survivor pattern from an explicit weighted sum at several
    // prefix lengths.  The coefficients are the positional weights; the
    // cancellation is symbolic.  Reading the same pattern at every length is
    // what makes the result a relation and not a coincidence at one `k`.
    let mut witnesses = Vec::new();
    for k in 1..=5usize {
        let sum = telescope(k, |j| model.recurrence(j, input.carry_in_zero), ablate);
        let survivors = sum.carry_survivors();
        trace.push(format!(
            "telescope k={k} ablate={ablate} survivors={:?}",
            survivors
                .iter()
                .map(|t| (t.atom.clone(), t.weight, t.coeff))
                .collect::<Vec<_>>()
        ));
        witnesses.push((k, sum));
    }

    let (k, sum) = witnesses
        .last()
        .cloned()
        .ok_or_else(|| "discovery: empty witness set".to_string())?;

    let per_iteration = render_sum(&SparseSum {
        terms: model.recurrence(0, input.carry_in_zero),
    });

    if ablate || input.baseline {
        // Ablation drops the carry atoms outright; the baseline keeps them in
        // `relation` but refuses to consume the residual in the candidate.
        // Both therefore propose the naive invariant.
        // With the carry atoms dropped, no boundary survives and the naive
        // candidate is the only proposal.
        let relation = render_sum(&sum);
        let invariant = match direction {
            ShiftDirection::Left => format!(
                "\\j t. 2 EXP ({count} MOD 64) * lowdigits {src} j = bignum_from_memory ({result},j) t",
                count = input.count,
                src = input.src_value,
                result = input.result
            ),
            ShiftDirection::Right => format!(
                "\\j t. 2 EXP ({count} MOD 64) * bignum_from_memory ({result},j) t = lowdigits {src} j",
                count = input.count,
                src = input.src_value,
                result = input.result
            ),
        };
        return Ok(Discovery {
            invariant,
            relation,
            per_iteration,
            boundary: "-".to_string(),
            residual: Residual::new(
                ResidualKind::Algebraic {
                    difference: CanonicalExpr::atom(&format!(
                        "2 EXP (s) * lowdigits {} k",
                        input.src_value
                    )),
                    relations: vec![CanonicalExpr::atom(
                        "the decoded body writes the destination",
                    )],
                },
                ResidualMeta {
                    expression: CanonicalExpr::atom(&format!(
                        "2 EXP (s) * lowdigits {} k",
                        input.src_value
                    )),
                    obligation: ObligationId {
                        phase: ObligationPhase::Back,
                        identity: "back".to_string(),
                    },
                    dependencies: vec![SemanticDependency {
                        symbol: Symbol::unknown("carry"),
                        role: DependencyRole::Boundary,
                    }],
                    provenance: vec![InstructionProvenance {
                        instruction: Some(input.producer.clone()),
                        register: Some(input.carry_reg.to_string()),
                        limb: Some(k),
                    }],
                    evidence: InterpretationEvidence {
                        source: EvidenceSource::DecodedBody,
                        detail: "ablated/baseline candidate".to_string(),
                    },
                },
            ),
            trace,
            discovered: false,
        });
    }

    // Every intermediate carry/remainder must have cancelled; only the two
    // boundary terms are left.  The shape is direction-aware.
    let boundary = telescope_boundary(&sum, direction).ok_or_else(|| {
        format!(
            "discovery: the weighted sum left no boundary term (survivors {:?})",
            sum.carry_survivors()
        )
    })?;
    let survivors = sum.carry_survivors();
    let top_positive = direction == ShiftDirection::Left;
    let top = survivors.iter().find(|t| t.weight == k);
    // Whether the telescope left an initial boundary term.  This is read from
    // the sum, not assumed from the preamble flag: the initial carry/remainder
    // is exactly what survives at weight 0.
    let has_initial = survivors.iter().any(|t| t.weight == 0);
    let expected = match (survivors.len(), has_initial) {
        (1, false) => top
            .map(|t| (t.coeff > 0) == top_positive && t.weight == k)
            .unwrap_or(false),
        (2, true) => top.map(|t| t.atom == boundary.atom).unwrap_or(false),
        _ => false,
    };
    if !expected {
        return Err(format!(
            "discovery: telescope left survivors {:?}; not a single-boundary {direction:?} chain",
            survivors
                .iter()
                .map(|t| (t.atom.clone(), t.weight, t.coeff))
                .collect::<Vec<_>>()
        ));
    }

    let expr = boundary_expr(input, model.carry_form);
    let initial = if !has_initial {
        String::new()
    } else if direction == ShiftDirection::Left {
        // The left boundary survives with coefficient -1 and moves to the
        // right-hand side as `+ c_0`.
        " + c_0".to_string()
    } else {
        // The right boundary survives with coefficient +1 and stays on the
        // left as `+ r_0`.
        " + r_0".to_string()
    };

    // The telescoped relation and the invariant are rendered per direction.
    // Defect C: a nonzero initial carry/remainder is never dropped.
    let (invariant, relation) = match direction {
        ShiftDirection::Left => (
            format!(
                "\\j t. 2 EXP (64 * j) * ({expr}) + bignum_from_memory ({result},j) t = \
                 2 EXP ({count} MOD 64) * lowdigits {src} j{initial}",
                count = input.count,
                src = input.src_value,
                expr = expr,
                result = input.result,
                initial = initial
            ),
            format!(
                "2 EXP ({count} MOD 64) * lowdigits {src} k - bignum_from_memory ({result},k) t = \
                 2 EXP (64 * k) * ({expr}){initial}",
                count = input.count,
                src = input.src_value,
                result = input.result,
                expr = expr,
                initial = if !has_initial {
                    String::new()
                } else {
                    " - c_0".to_string()
                }
            ),
        ),
        ShiftDirection::Right => (
            format!(
                "\\j t. 2 EXP ({count} MOD 64) * bignum_from_memory ({result},j) t{initial} = \
                 lowdigits {src} j + 2 EXP (64 * j) * ({expr})",
                count = input.count,
                src = input.src_value,
                expr = expr,
                result = input.result,
                initial = initial
            ),
            format!(
                "2 EXP ({count} MOD 64) * bignum_from_memory ({result},k) t - lowdigits {src} k = \
                 2 EXP (64 * k) * ({expr}){initial}",
                count = input.count,
                src = input.src_value,
                result = input.result,
                expr = expr,
                initial = if !has_initial {
                    String::new()
                } else {
                    " - r_0".to_string()
                }
            ),
        ),
    };

    let boundary_sum = SparseSum {
        terms: vec![boundary.clone()],
    };
    let residual = Residual::new(
        ResidualKind::Conservation {
            boundary: CanonicalExpr::from(&boundary_sum),
            unresolved: CanonicalExpr::atom(&boundary.atom),
            recurrence: CanonicalExpr::from(&sum),
        },
        ResidualMeta {
            expression: CanonicalExpr::from(&sum),
            obligation: ObligationId {
                phase: ObligationPhase::Back,
                identity: "back".to_string(),
            },
            dependencies: vec![
                SemanticDependency {
                    symbol: Symbol::unknown(&format!("read {}", input.carry_reg)),
                    role: DependencyRole::Producer,
                },
                SemanticDependency {
                    symbol: Symbol::num(&boundary.atom),
                    role: DependencyRole::Boundary,
                },
            ],
            provenance: vec![InstructionProvenance {
                instruction: Some(input.producer.clone()),
                register: Some(input.carry_reg.to_string()),
                limb: Some(boundary.weight),
            }],
            evidence: InterpretationEvidence {
                source: EvidenceSource::DecodedBody,
                detail: "telescoped decoded body".to_string(),
            },
        },
    );

    trace.push(format!(
        "boundary atom={} weight={} coeff={} expr={expr}",
        boundary.atom, boundary.weight, boundary.coeff
    ));

    Ok(Discovery {
        invariant,
        relation,
        per_iteration,
        boundary: format!("B^{}*{}", boundary.weight, expr),
        residual,
        trace,
        discovered: true,
    })
}

// ---------------------------------------------------------------------------
// Lossless goal-stack capture and residual-conditioned refinement (T7.1/T7.3)
// ---------------------------------------------------------------------------

/// The kind of a captured hypothesis, read from its shape rather than its
/// spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HypothesisKind {
    /// A numeric bound (`x < 2 EXP ...`).
    NumericBound,
    /// A register read (`read X3 s = dv`).
    RegisterRead,
    /// A memory read (`read (memory :> bytes ...) s = ...`).
    MemoryRead,
    /// A flag read (`read ZF s <=> ...`).
    FlagRead,
    /// A `MAYCHANGE` frame.
    MayChange,
    /// Anything else.
    Other,
}

/// One captured hypothesis: its index, verbatim term and parsed kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hypothesis {
    /// The ordinal the kernel printed.
    pub index: usize,
    /// The hypothesis term, verbatim.
    pub term: String,
    /// The shape class.
    pub kind: HypothesisKind,
}

/// One captured goal: its hypotheses and conclusion, verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goal {
    /// The hypotheses, in kernel order.
    pub hypotheses: Vec<Hypothesis>,
    /// The conclusion term, verbatim.
    pub conclusion: String,
}

/// The goal stack a real kernel attempt left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalStack {
    /// The goals, in stack order.
    pub goals: Vec<Goal>,
    /// True only when the transcript carried the structured checked verdict.
    /// Closure is never inferred from an empty goal vector (T10.4.5).
    checked_close: bool,
}

impl GoalStack {
    /// Whether the attempt is an independently adjudicated close.
    ///
    /// This is `true` only when a structured
    /// `===VERDICT=== status=checked theorem=…` line was present.  An empty
    /// goal vector produced by an empty residual block, by `No subgoals`, or by
    /// text that did not parse is a **failure**, not a close.
    pub fn closed(&self) -> bool {
        self.checked_close
    }
}

/// Why a transcript did not produce a typed goal stack.  Every variant is
/// distinct from a checked close: a diagnostic parser never determines closure
/// (T10.4.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureFailure {
    /// The transcript has no `===RESIDUAL===` block.
    NoResidualBlock,
    /// The residual block is empty (whitespace only).
    EmptyResidualBlock,
    /// The residual block carries the kernel's `No subgoals` prose.
    NoSubgoalsText,
    /// The block has text but no goal could be parsed from it.
    Unparsable(String),
    /// A `===CLOSED===` marker appeared without a structured checked verdict.
    UnadjudicatedClose,
}

impl std::fmt::Display for CaptureFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaptureFailure::NoResidualBlock => write!(f, "capture has no residual block"),
            CaptureFailure::EmptyResidualBlock => write!(f, "residual block is empty"),
            CaptureFailure::NoSubgoalsText => {
                write!(
                    f,
                    "residual block says `No subgoals` (prose, not a verdict)"
                )
            }
            CaptureFailure::Unparsable(reason) => {
                write!(f, "residual block did not parse: {reason}")
            }
            CaptureFailure::UnadjudicatedClose => {
                write!(f, "`===CLOSED===` without a structured checked verdict")
            }
        }
    }
}

fn classify_hypothesis(term: &str) -> HypothesisKind {
    let t = term.trim();
    if t.contains("MAYCHANGE") {
        HypothesisKind::MayChange
    } else if t.contains("memory :> bytes") || t.contains("memory :> bytes64") {
        HypothesisKind::MemoryRead
    } else if t.starts_with("read ") && t.contains(" = ") {
        HypothesisKind::RegisterRead
    } else if t.starts_with("read ") {
        HypothesisKind::FlagRead
    } else if t.contains(" < ") || t.contains(" <= ") {
        HypothesisKind::NumericBound
    } else {
        HypothesisKind::Other
    }
}

/// Whether the transcript carries an explicit, structured checked verdict.
///
/// This mirrors the syntactic gate in [`crate::tools::verdict::adjudicate`]; it
/// does not replace it.  A tactic exception always disqualifies a close.
fn structured_checked_verdict(transcript: &str) -> bool {
    if transcript.contains(crate::tools::verdict::EXCEPTION_MARKER) {
        return false;
    }
    transcript.lines().any(|line| {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(crate::tools::verdict::VERDICT_MARKER) else {
            return false;
        };
        let mut checked = false;
        let mut named = false;
        for field in rest.split_whitespace() {
            if field == "status=checked" {
                checked = true;
            } else if let Some(name) = field.strip_prefix("theorem=") {
                named = !name.is_empty();
            }
        }
        checked && named
    })
}

/// Extract the goal stack from a `residual_capture` transcript (T10.4.5).
///
/// Closure requires an explicit, structured checked verdict.  `===CLOSED===`,
/// an empty residual block and the `No subgoals` prose are diagnostics only:
/// without the verdict they are a typed [`CaptureFailure`], never a zero
/// residual.  Unparsable text between the delimiters is likewise a failure.
///
/// This is the only place that reads the captured text; every refinement
/// decision downstream consumes the typed [`GoalStack`].
#[allow(clippy::collapsible_if)]
pub fn parse_capture_output(transcript: &str) -> Result<GoalStack, CaptureFailure> {
    let checked = structured_checked_verdict(transcript);
    let Some(start) = transcript.find("===RESIDUAL===") else {
        return if checked {
            Ok(GoalStack {
                goals: Vec::new(),
                checked_close: true,
            })
        } else {
            Err(CaptureFailure::NoResidualBlock)
        };
    };
    let rest = &transcript[start + "===RESIDUAL===".len()..];
    let end = rest.find("===END===").unwrap_or(rest.len());
    let block = &rest[..end];
    if block.contains("===CLOSED===") {
        return if checked {
            Ok(GoalStack {
                goals: Vec::new(),
                checked_close: true,
            })
        } else {
            Err(CaptureFailure::UnadjudicatedClose)
        };
    }
    if block.contains("No subgoals") {
        return if checked {
            Ok(GoalStack {
                goals: Vec::new(),
                checked_close: true,
            })
        } else {
            Err(CaptureFailure::NoSubgoalsText)
        };
    }
    if block.trim().is_empty() {
        return if checked {
            Ok(GoalStack {
                goals: Vec::new(),
                checked_close: true,
            })
        } else {
            Err(CaptureFailure::EmptyResidualBlock)
        };
    }
    let mut goals = Vec::new();
    let mut hypotheses: Vec<Hypothesis> = Vec::new();
    let mut conclusion_lines: Vec<String> = Vec::new();
    let mut in_conclusion = false;
    let flush = |goals: &mut Vec<Goal>,
                 hypotheses: &mut Vec<Hypothesis>,
                 conclusion_lines: &mut Vec<String>| {
        if conclusion_lines.is_empty() {
            return;
        }
        let conclusion = conclusion_lines
            .join(" ")
            .trim_matches('`')
            .trim()
            .to_string();
        if !conclusion.is_empty() {
            goals.push(Goal {
                hypotheses: std::mem::take(hypotheses),
                conclusion,
            });
        }
        conclusion_lines.clear();
    };
    for line in block.lines() {
        let trimmed = line.trim_start();
        // The kernel prints hypotheses as `NN [`term`]`.  A continuation line
        // of a hypothesis is appended until the closing bracket.
        let mut chars = trimmed.chars().peekable();
        let mut digits = String::new();
        while let Some(c) = chars.peek() {
            if c.is_ascii_digit() {
                digits.push(*c);
                chars.next();
            } else {
                break;
            }
        }
        if !digits.is_empty() && chars.peek() == Some(&' ') {
            let after: String = chars.collect();
            let after = after.trim_start();
            if after.starts_with('[') {
                let inner = after.trim_start_matches('[');
                if let Some(close) = inner.rfind(']') {
                    let body = inner[..close].trim();
                    let term = body.trim_matches('`').trim().to_string();
                    hypotheses.push(Hypothesis {
                        index: digits.parse().unwrap_or(0),
                        kind: classify_hypothesis(&term),
                        term,
                    });
                    in_conclusion = false;
                    continue;
                }
            }
        }
        if trimmed.is_empty() || trimmed.starts_with("subgoal") || trimmed.starts_with("goals") {
            continue;
        }
        if trimmed.starts_with('`') {
            if in_conclusion {
                flush(&mut goals, &mut hypotheses, &mut conclusion_lines);
            }
            in_conclusion = true;
            conclusion_lines.push(trimmed.to_string());
        } else if in_conclusion {
            conclusion_lines.push(trimmed.to_string());
        } else if !hypotheses.is_empty() {
            // A continuation of the last hypothesis (multi-line terms).
            if let Some(last) = hypotheses.last_mut() {
                last.term.push(' ');
                last.term.push_str(trimmed);
            }
        }
    }
    flush(&mut goals, &mut hypotheses, &mut conclusion_lines);
    if goals.is_empty() {
        return if checked {
            Ok(GoalStack {
                goals: Vec::new(),
                checked_close: true,
            })
        } else {
            Err(CaptureFailure::Unparsable(
                "no goal parsed from a non-empty residual block".to_string(),
            ))
        };
    }
    Ok(GoalStack {
        goals,
        checked_close: false,
    })
}

/// The semantic facts of the loop the refinement is allowed to use.  Derived
/// from the decoded plan and the statement; it contains no target identity.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResidualContext {
    /// The destination value variable (`z` result).
    pub destination: Option<Symbol>,
    /// The source value variable (`a`).
    pub source: Option<Symbol>,
    /// The count variable (`p` / `n`).
    pub count: Option<Symbol>,
    /// The register holding the memory base.
    pub base_register: Option<String>,
    /// The accumulator register.
    pub accumulator_register: Option<String>,
    /// The counter register.
    pub counter_register: Option<String>,
    /// The carried value register.
    pub carry_register: Option<String>,
    /// The declared exits.
    pub exits: Vec<usize>,
    /// The number of decoded phases.
    pub phases: usize,
}

/// The structural shape of a conclusion, read from the term rather than from a
/// destination substring.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TermShape {
    /// Whether the conclusion is an equality of conditionals (`if ... = if ...`).
    pub conditional_equality: bool,
    /// Whether it mentions `highdigits`.
    pub highdigits: bool,
    /// Whether it mentions `bigdigit`.
    pub bigdigit: bool,
    /// Whether it mentions `lowdigits`.
    pub lowdigits: bool,
    /// Whether it mentions `PC`.
    pub pc: bool,
    /// Whether it is a conditional memory merge (`read (memory ...) = if ...`).
    pub memory_merge: bool,
    /// The largest positional weight mentioned.
    pub weight: Option<usize>,
}

fn ident_tokens(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut current = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            current.push(c);
        } else if !current.is_empty() {
            out.insert(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.insert(current);
    }
    out
}

fn shape_of(conclusion: &str) -> TermShape {
    let mut shape = TermShape::default();
    let toks = ident_tokens(conclusion);
    shape.highdigits = toks.contains("highdigits");
    shape.bigdigit = toks.contains("bigdigit");
    shape.lowdigits = toks.contains("lowdigits");
    shape.pc = toks.contains("PC");
    let ifs = conclusion.matches("if ").count();
    // A conditional memory merge: a memory read equated with a selector
    // conditional.  This is the select/mux exit shape.
    shape.memory_merge =
        conclusion.contains("memory :> bytes") && ifs >= 1 && conclusion.contains('=');
    // A conditional equality has two `if` keywords and a top-level `=`.
    shape.conditional_equality =
        ifs >= 2 && conclusion.contains(" then ") && conclusion.contains('=');
    // The positional weight: the largest integer written after `highdigits` /
    // `bigdigit` / `lowdigits`, or inside `(j + N)`.
    let mut max_weight: Option<usize> = None;
    for (i, _) in conclusion.match_indices('j') {
        let rest = &conclusion[i..];
        if let Some(plus) = rest.find("j + ") {
            let tail = &rest[plus + 4..];
            let num: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = num.parse::<usize>() {
                max_weight = Some(max_weight.unwrap_or(0).max(v));
            }
        }
    }
    shape.weight = max_weight;
    shape
}

fn has_hypothesis_kind(goal: &Goal, kind: HypothesisKind) -> bool {
    goal.hypotheses.iter().any(|h| h.kind == kind)
}

fn hypothesis_symbols(goal: &Goal) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for h in &goal.hypotheses {
        if h.kind == HypothesisKind::MayChange {
            continue;
        }
        out.extend(ident_tokens(&h.term));
    }
    out
}

/// Classify a captured goal into the typed taxonomy.  The decision is on the
/// parsed *shape* (conditional equality, which semantic function is
/// unaccounted for, which register frame is absent, which weight), never on a
/// destination substring.
///
/// The returned residual carries the expression, obligation, semantic
/// dependencies, instruction provenance and interpretation evidence required by
/// T7.2.2.
pub fn classify_goal(goal: &Goal, ctx: &ResidualContext) -> Residual {
    let shape = shape_of(&goal.conclusion);
    let weight = shape.weight.unwrap_or(0);
    let obligation = ObligationId {
        phase: if shape.pc && shape.conditional_equality {
            ObligationPhase::Exit
        } else if shape.bigdigit {
            ObligationPhase::Back
        } else {
            ObligationPhase::Unknown
        },
        identity: format!("captured@{weight}"),
    };
    let mut provenance = Vec::new();
    if let Some(reg) = &ctx.base_register {
        provenance.push(InstructionProvenance {
            instruction: None,
            register: Some(reg.clone()),
            limb: Some(weight),
        });
    }
    if let Some(reg) = &ctx.accumulator_register {
        provenance.push(InstructionProvenance {
            instruction: None,
            register: Some(reg.clone()),
            limb: Some(weight),
        });
    }
    // A loop-level obligation is still an `ensures` predicate, and the residual
    // goal is the conjunction of the loop's obligations, so the classification
    // reads which arithmetic connectors the *invariant* segments mention.
    // `highdigits` is named only by the memory prefix (the postcondition names
    // `lowdigits`), and `bitval`/`carry` only by the weighted boundary.
    if goal.conclusion.contains("ensures ") {
        let has_prefix = goal.conclusion.contains("highdigits");
        let has_boundary = goal.conclusion.contains("bitval") || goal.conclusion.contains("carry");
        let (kind, phase, identity) = if !has_prefix {
            (
                ResidualKind::Specification {
                    inconsistency: CanonicalExpr::atom("loop invariant lacks the memory prefix"),
                    missing_precondition: CanonicalExpr::atom("bignum prefix relation"),
                    counterexample: None,
                },
                ObligationPhase::Inductive,
                "loop-prefix",
            )
        } else if !has_boundary {
            (
                ResidualKind::Conservation {
                    boundary: CanonicalExpr::atom("weighted carry boundary"),
                    unresolved: CanonicalExpr::atom("unresolved prefix sum"),
                    recurrence: CanonicalExpr::atom("per-limb recurrence"),
                },
                ObligationPhase::Inductive,
                "loop-boundary",
            )
        } else {
            let uncovered: Vec<ExitSite> = ctx
                .exits
                .iter()
                .map(|&pc| ExitSite {
                    pc: Some(pc),
                    phase: None,
                    covered: false,
                })
                .collect();
            (
                ResidualKind::ControlFlow {
                    uncovered,
                    expression: CanonicalExpr::atom("exit postcondition"),
                },
                ObligationPhase::Exit,
                "loop-exit",
            )
        };
        let dependencies: Vec<SemanticDependency> = match &kind {
            ResidualKind::Specification { .. } => vec![SemanticDependency {
                symbol: Symbol::unknown("highdigits"),
                role: DependencyRole::Unaccounted,
            }],
            ResidualKind::Conservation { .. } => vec![SemanticDependency {
                symbol: Symbol::unknown("carry"),
                role: DependencyRole::Unaccounted,
            }],
            ResidualKind::ControlFlow { uncovered, .. } => uncovered
                .iter()
                .map(|site| SemanticDependency {
                    symbol: Symbol::unknown(&format!("exit@{:#x}", site.pc.unwrap_or(0))),
                    role: DependencyRole::Unaccounted,
                })
                .collect(),
            _ => Vec::new(),
        };
        return Residual::new(
            kind,
            ResidualMeta {
                expression: CanonicalExpr::atom(identity),
                obligation: ObligationId {
                    phase,
                    identity: identity.to_string(),
                },
                dependencies,
                provenance,
                evidence: InterpretationEvidence {
                    source: EvidenceSource::KernelGoalStack,
                    detail: "loop-level ensures obligation".to_string(),
                },
            },
        );
    }
    let has_frame = ctx
        .base_register
        .as_ref()
        .map(|reg| {
            goal.hypotheses.iter().any(|h| {
                h.kind == HypothesisKind::RegisterRead && h.term.contains(&format!("read {reg} "))
            })
        })
        .unwrap_or(true);
    if shape.conditional_equality
        && !shape.highdigits
        && has_hypothesis_kind(goal, HypothesisKind::RegisterRead)
    {
        // The exit compares a register-derived value against the source value;
        // the only semantic function that connects them at this weight is
        // `highdigits`.  It is unaccounted for by every hypothesis.
        let mut arena = TermArena::default();
        let src = ctx
            .source
            .clone()
            .unwrap_or_else(|| Symbol::unknown("source"));
        let dst = Symbol::unknown("value");
        let zero = arena.int(0);
        let src_var = arena.var(&src.name, src.ty);
        let dst_var = arena.var(&dst.name, dst.ty);
        let src_zero = arena.intern(TermNode::Eq(src_var, zero));
        let dst_zero = arena.intern(TermNode::Eq(dst_var, zero));
        let difference = arena.intern(TermNode::Iff(src_zero, dst_zero));
        let weight_key = arena.int(weight as i128);
        let hi = arena.intern(TermNode::HighDigits(src.name.clone(), weight_key));
        let hi_zero = arena.intern(TermNode::Eq(hi, zero));
        let expr = CanonicalExpr::new(arena.clone(), difference);
        let relation = CanonicalExpr::new(arena, hi_zero);
        return Residual::new(
            ResidualKind::Algebraic {
                difference: expr.clone(),
                relations: vec![relation],
            },
            ResidualMeta {
                expression: expr,
                obligation,
                dependencies: vec![
                    SemanticDependency {
                        symbol: Symbol::unknown(&format!("highdigits {}", src.name)),
                        role: DependencyRole::Unaccounted,
                    },
                    SemanticDependency {
                        symbol: dst,
                        role: DependencyRole::Boundary,
                    },
                    SemanticDependency {
                        symbol: src.clone(),
                        role: DependencyRole::Frame,
                    },
                ],
                provenance,
                evidence: InterpretationEvidence {
                    source: EvidenceSource::KernelGoalStack,
                    detail: format!(
                        "conditional exit equality; hypotheses {:?}",
                        goal.hypotheses.len()
                    ),
                },
            },
        );
    }
    if shape.highdigits && shape.bigdigit {
        // The body obligation at the successor weight: the invariant must
        // carry the base-register frame and the high-digit transition.
        let src_name = ctx
            .source
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "source".to_string());
        let mut arena = TermArena::default();
        let hi_index = arena.int(weight as i128);
        let hi = arena.intern(TermNode::HighDigits(src_name.clone(), hi_index));
        let bd_index = arena.int(weight.saturating_sub(1) as i128);
        let bd = arena.intern(TermNode::BigDigit(src_name, bd_index));
        let transition = arena.intern(TermNode::Eq(hi, bd));
        let expr = CanonicalExpr::new(arena, transition);
        let mut deps = vec![SemanticDependency {
            symbol: Symbol::unknown("highdigits"),
            role: DependencyRole::Boundary,
        }];
        if !has_frame {
            deps.push(SemanticDependency {
                symbol: Symbol::unknown(&format!(
                    "read {}",
                    ctx.base_register.as_deref().unwrap_or("base")
                )),
                role: DependencyRole::Unaccounted,
            });
        }
        return Residual::new(
            ResidualKind::Inductive {
                invariant: expr.clone(),
                transition: expr.clone(),
                counterexample: None,
            },
            ResidualMeta {
                expression: expr,
                obligation: ObligationId {
                    phase: ObligationPhase::Back,
                    identity: format!("body@{weight}"),
                },
                dependencies: deps,
                provenance,
                evidence: InterpretationEvidence {
                    source: EvidenceSource::KernelGoalStack,
                    detail: "successor-weight body goal".to_string(),
                },
            },
        );
    }
    if shape.pc {
        let uncovered: Vec<ExitSite> = ctx
            .exits
            .iter()
            .map(|&pc| ExitSite {
                pc: Some(pc),
                phase: None,
                covered: false,
            })
            .collect();
        return Residual::new(
            ResidualKind::ControlFlow {
                uncovered,
                expression: CanonicalExpr::atom("exit postcondition"),
            },
            ResidualMeta {
                expression: CanonicalExpr::atom("exit postcondition"),
                obligation: ObligationId {
                    phase: ObligationPhase::Exit,
                    identity: "exit".to_string(),
                },
                dependencies: ctx
                    .exits
                    .iter()
                    .map(|&pc| SemanticDependency {
                        symbol: Symbol::unknown(&format!("exit@{pc:#x}")),
                        role: DependencyRole::Unaccounted,
                    })
                    .collect(),
                provenance: Vec::new(),
                evidence: InterpretationEvidence {
                    source: EvidenceSource::KernelGoalStack,
                    detail: "exit postcondition".to_string(),
                },
            },
        );
    }
    if shape.memory_merge && !shape.highdigits {
        // A selector-conditioned memory merge: the exit states
        // `memory = if selector then a else b`, but no hypothesis provides the
        // `highdigits` slice of the merged arrays.  The unaccounted semantic
        // function is the high-digit merge.
        let mut arena = TermArena::default();
        let src_name = ctx
            .source
            .as_ref()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "source".to_string());
        let weight_key = arena.int(weight as i128);
        let hi = arena.intern(TermNode::HighDigits(src_name, weight_key));
        let zero = arena.int(0);
        let hi_zero = arena.intern(TermNode::Eq(hi, zero));
        let expr = CanonicalExpr::new(arena, hi_zero);
        return Residual::new(
            ResidualKind::Specification {
                inconsistency: CanonicalExpr::atom(&goal.conclusion),
                missing_precondition: expr.clone(),
                counterexample: None,
            },
            ResidualMeta {
                expression: expr,
                obligation: ObligationId {
                    phase: ObligationPhase::Exit,
                    identity: format!("merge@{weight}"),
                },
                dependencies: vec![SemanticDependency {
                    symbol: Symbol::unknown("highdigits"),
                    role: DependencyRole::Unaccounted,
                }],
                provenance,
                evidence: InterpretationEvidence {
                    source: EvidenceSource::KernelGoalStack,
                    detail: "selector-conditioned memory merge at the exit".to_string(),
                },
            },
        );
    }
    if ctx.carry_register.is_some()
        && (shape.lowdigits || shape.highdigits)
        && goal.conclusion.contains('=')
    {
        // A weighted destination equality in a loop that carries a value
        // register: the unresolved term is the carried word at the goal's
        // weight.  The boundary is the carried register, read from the plan.
        let carry = ctx
            .carry_register
            .clone()
            .unwrap_or_else(|| "carry".to_string());
        let mut arena = TermArena::default();
        let boundary = arena.intern(TermNode::Read(carry.clone()));
        let expr = CanonicalExpr::new(arena, boundary);
        return Residual::new(
            ResidualKind::Conservation {
                boundary: expr.clone(),
                unresolved: CanonicalExpr::atom(&carry),
                recurrence: CanonicalExpr::atom(&goal.conclusion),
            },
            ResidualMeta {
                expression: expr,
                obligation,
                dependencies: vec![SemanticDependency {
                    symbol: Symbol::unknown(&format!("read {carry}")),
                    role: DependencyRole::Boundary,
                }],
                provenance,
                evidence: InterpretationEvidence {
                    source: EvidenceSource::KernelGoalStack,
                    detail: "weighted destination equality in a carrying loop".to_string(),
                },
            },
        );
    }
    Residual::new(
        ResidualKind::Unsupported {
            obligation: goal.conclusion.clone(),
            reason: "no typed classifier matched the captured goal".to_string(),
        },
        ResidualMeta {
            expression: CanonicalExpr::zero(),
            obligation: ObligationId {
                phase: ObligationPhase::Unknown,
                identity: "unknown".to_string(),
            },
            dependencies: Vec::new(),
            provenance: Vec::new(),
            evidence: InterpretationEvidence {
                source: EvidenceSource::KernelGoalStack,
                detail: "unclassified".to_string(),
            },
        },
    )
}

/// A semantic conjunct a refinement may enable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Conjunct {
    /// The memory-prefix invariant (`bignum_from_memory ... = lowdigits ...`).
    MemoryPrefix,
    /// The base-register frame (`read BASE s = base`).
    SourceFrame,
    /// The counter frame (`read COUNTER s = word j`).
    Counter,
    /// The high-digit relation (`read ACC s = word 0 <=> highdigits ...`).
    HighDigits,
    /// The carried-word boundary term.
    CarryWord,
    /// The return postcondition at an exit.
    ReturnPost,
    /// A specific exit's postcondition.
    Exit(usize),
}

impl Conjunct {
    /// The canonical name this conjunct is emitted under.  The residual loop's
    /// `--conjunct-names` list uses these names, so a typed refinement names the
    /// executable candidate directly rather than by substring.
    pub fn canonical_name(&self) -> &'static str {
        match self {
            Conjunct::MemoryPrefix => "memory",
            Conjunct::SourceFrame => "frame",
            Conjunct::Counter => "counter",
            Conjunct::HighDigits => "highdigits",
            Conjunct::CarryWord => "carry",
            Conjunct::ReturnPost => "return",
            Conjunct::Exit(_) => "exit",
        }
    }
}

/// A typed refinement proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refinement {
    /// The semantic conjuncts the proposal enables.
    pub conjuncts: BTreeSet<Conjunct>,
    /// The evidence supporting the choice.
    pub evidence: EvidenceSource,
    /// A diagnostic rationale.
    pub rationale: String,
}

impl Refinement {
    /// The executable conjunct names this proposal enables, in canonical order.
    /// This is the candidate label the residual loop hands to the emitter.
    pub fn candidate_names(&self) -> BTreeSet<String> {
        self.conjuncts
            .iter()
            .map(|c| c.canonical_name().to_string())
            .collect()
    }
}

/// The outcome of a typed refinement.  It is either a candidate (a concrete
/// conjunct set the emitter can act on) or an explicit typed refusal.  There is
/// no `None`: every [`ResidualKind`] is handled and either yields a candidate or
/// a refusal that names the kind and the reason (T7.19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedRefinement {
    /// A candidate refinement the executable path can act on.
    Candidate(Refinement),
    /// A typed refusal: the residual names no refinement this mechanism can make.
    Refusal {
        /// The residual kind tag that was refused.
        kind: &'static str,
        /// Why no candidate exists.
        reason: String,
    },
}

impl TypedRefinement {
    /// The candidate, when one exists.
    pub fn candidate(&self) -> Option<&Refinement> {
        match self {
            TypedRefinement::Candidate(r) => Some(r),
            TypedRefinement::Refusal { .. } => None,
        }
    }

    /// A short tag for the receipt.
    pub fn tag(&self) -> &'static str {
        match self {
            TypedRefinement::Candidate(_) => "candidate",
            TypedRefinement::Refusal { kind, .. } => kind,
        }
    }
}

/// The refinement decision, made from the typed residual.  No residual text is
/// read: the decision is on the [`ResidualKind`] and the typed dependency roles.
///
/// Different residuals produce different candidates: an exit equality whose
/// unaccounted symbol is `highdigits` enables [`Conjunct::HighDigits`]; a
/// successor-weight body goal whose unaccounted symbol is the base-register
/// frame enables [`Conjunct::SourceFrame`]; a conservation residual enables
/// [`Conjunct::CarryWord`].  Every kind is handled: the result is a candidate or
/// an explicit typed refusal, never `None`.
pub fn refine_from_typed_residual(_ctx: &ResidualContext, residual: &Residual) -> TypedRefinement {
    typed_refinement(residual)
}

/// The exhaustive typed decision behind [`refine_from_typed_residual`].
fn typed_refinement(residual: &Residual) -> TypedRefinement {
    let unaccounted: Vec<&Symbol> = residual
        .meta
        .dependencies
        .iter()
        .filter(|d| d.role == DependencyRole::Unaccounted)
        .map(|d| &d.symbol)
        .collect();
    let has_highdigits = unaccounted.iter().any(|s| s.name.starts_with("highdigits"));
    let has_frame = unaccounted.iter().any(|s| s.name.starts_with("read "));
    let cand = |conjuncts: &[Conjunct], evidence, rationale: &str| {
        TypedRefinement::Candidate(Refinement {
            conjuncts: conjuncts.iter().copied().collect(),
            evidence,
            rationale: rationale.to_string(),
        })
    };
    match &residual.kind {
        ResidualKind::Algebraic { .. } => {
            if has_highdigits {
                cand(
                    &[Conjunct::HighDigits],
                    EvidenceSource::KernelGoalStack,
                    "the exit equality has no highdigits connector",
                )
            } else if has_frame {
                cand(
                    &[Conjunct::SourceFrame],
                    EvidenceSource::KernelGoalStack,
                    "the algebraic residual leaves a register frame unaccounted",
                )
            } else {
                cand(
                    &[Conjunct::CarryWord],
                    EvidenceSource::DecodedBody,
                    "the algebraic discrepancy is the missing carry boundary term",
                )
            }
        }
        ResidualKind::Range { .. } => cand(
            &[Conjunct::Counter],
            EvidenceSource::KernelGoalStack,
            "the unresolved range condition is the counter bound",
        ),
        ResidualKind::Conservation { .. } => cand(
            &[Conjunct::CarryWord],
            EvidenceSource::DecodedBody,
            "the recurrence leaves a weighted carry boundary",
        ),
        ResidualKind::Inductive { counterexample, .. } => {
            if has_frame {
                cand(
                    &[Conjunct::SourceFrame],
                    EvidenceSource::KernelGoalStack,
                    "the body goal lacks the base-register frame",
                )
            } else if counterexample.is_some() {
                cand(
                    &[Conjunct::CarryWord],
                    EvidenceSource::DecodedBody,
                    "the failed induction exposes the missing carry recurrence",
                )
            } else {
                cand(
                    &[Conjunct::MemoryPrefix],
                    EvidenceSource::KernelGoalStack,
                    "the inductive step leaves the memory prefix unaccounted",
                )
            }
        }
        ResidualKind::ControlFlow { uncovered, .. } => {
            let mut conjuncts = BTreeSet::new();
            for site in uncovered {
                if !site.covered {
                    conjuncts.insert(Conjunct::Exit(site.pc.unwrap_or(0)));
                }
            }
            if conjuncts.is_empty() {
                TypedRefinement::Refusal {
                    kind: "control-flow",
                    reason: "no uncovered exit site to enable".to_string(),
                }
            } else {
                TypedRefinement::Candidate(Refinement {
                    conjuncts,
                    evidence: EvidenceSource::KernelGoalStack,
                    rationale: "an exit postcondition is uncovered".to_string(),
                })
            }
        }
        ResidualKind::Memory { .. } => cand(
            &[Conjunct::MemoryPrefix],
            EvidenceSource::DecodedBody,
            "the memory obligation is the prefix relation",
        ),
        ResidualKind::Relational { .. } => cand(
            &[Conjunct::MemoryPrefix],
            EvidenceSource::KernelGoalStack,
            "the relational mismatch is the memory prefix equivalence",
        ),
        ResidualKind::Specification { .. } => {
            if has_highdigits {
                cand(
                    &[Conjunct::HighDigits],
                    EvidenceSource::KernelGoalStack,
                    "the selector-conditioned merge is missing its high digits",
                )
            } else {
                cand(
                    &[Conjunct::MemoryPrefix],
                    EvidenceSource::Statement,
                    "the specification merge is missing its memory prefix",
                )
            }
        }
        ResidualKind::Semantic {
            unsupported,
            abstraction_mismatch: _,
        } => TypedRefinement::Refusal {
            kind: "semantic",
            reason: format!("the residual is not expressible as an invariant term: {unsupported}"),
        },
        ResidualKind::Unsupported { obligation, reason } => TypedRefinement::Refusal {
            kind: "unsupported",
            reason: format!("no refinement is registered for obligation {obligation}: {reason}"),
        },
    }
}

/// Refine a shift candidate from a typed residual.  The decision is on the
/// residual's kind and dependencies, not on any text the residual contains.
pub fn refine_shift_candidate(input: &ShiftInput, residual: &Residual) -> Option<String> {
    match &residual.kind {
        ResidualKind::Conservation { .. } | ResidualKind::Algebraic { .. } => {
            let discovery = discover_shift(input).ok()?;
            if discovery.discovered {
                Some(discovery.invariant)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Choose the next disabled invariant conjunct to enable from a typed residual.
///
/// `candidates` are the invariant conjuncts in source order; `enabled` is the
/// set currently on.  A candidate is eligible when at least one of its symbols
/// is not accounted for by a hypothesis.  Among eligible candidates, the one
/// sharing the most symbols with the captured goal and hypotheses wins.  This
/// is a content-based choice: two residuals that differ in the missing symbol
/// choose different conjuncts.
pub fn select_conjunct_for_residual(
    goal: &Goal,
    candidates: &[String],
    enabled: &BTreeSet<usize>,
) -> Option<usize> {
    let hyp_syms = hypothesis_symbols(goal);
    let res_syms: BTreeSet<String> = ident_tokens(&goal.conclusion)
        .into_iter()
        .chain(hyp_syms.iter().cloned())
        .collect();
    let mut best: Option<(usize, usize)> = None;
    for (i, cand) in candidates.iter().enumerate() {
        if enabled.contains(&i) {
            continue;
        }
        let cand_syms = ident_tokens(cand);
        let missing = cand_syms.difference(&hyp_syms).count();
        if missing == 0 {
            continue;
        }
        let shared = cand_syms.intersection(&res_syms).count();
        let score = shared * 2 + missing;
        if best.map(|(_, s)| score > s).unwrap_or(true) {
            best = Some((i, score));
        }
    }
    best.map(|(i, _)| i)
}

/// Select the next conjunct index from a **typed** refinement (T7.19).
///
/// The typed decision is primary: only conjuncts whose canonical name is named
/// by the refinement are eligible.  The lexical score (`shared * 2 + missing`)
/// is used **only** to break ties between two eligible conjuncts; it can never
/// choose a conjunct the typed refinement did not name.  Returns `None` when the
/// refinement names no eligible conjunct, so the loop records a typed stop
/// rather than silently falling back to a lexical choice.
pub fn select_typed_conjunct(
    goal: &Goal,
    candidates: &[String],
    names: &[String],
    enabled: &BTreeSet<usize>,
    refinement: &Refinement,
) -> Option<usize> {
    let target = refinement.candidate_names();
    let hyp_syms = hypothesis_symbols(goal);
    let res_syms: BTreeSet<String> = ident_tokens(&goal.conclusion)
        .into_iter()
        .chain(hyp_syms.iter().cloned())
        .collect();
    let mut best: Option<(usize, usize)> = None;
    for (i, cand) in candidates.iter().enumerate() {
        if enabled.contains(&i) {
            continue;
        }
        let Some(name) = names.get(i) else { continue };
        if !target.contains(name) {
            continue;
        }
        let cand_syms = ident_tokens(cand);
        let missing = cand_syms.difference(&hyp_syms).count();
        let shared = cand_syms.intersection(&res_syms).count();
        // The lexical score only orders eligible conjuncts; it never admits a
        // name the typed refinement did not select.
        let score = shared * 2 + missing;
        if best.map(|(_, s)| score > s).unwrap_or(true) {
            best = Some((i, score));
        }
    }
    best.map(|(i, _)| i)
}

/// Split an invariant term into its top-level conjuncts.  Parentheses, brackets
/// and backticks are respected; a conjunct wrapped in an outer pair of
/// parentheses is unwrapped once.
pub fn split_conjuncts(invariant: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let bytes: Vec<(usize, char)> = invariant.char_indices().collect();
    let mut i = 0usize;
    while i < bytes.len() {
        let (idx, c) = bytes[i];
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '/' if depth == 0 && i + 1 < bytes.len() && bytes[i + 1].1 == '\\' => {
                parts.push(trim_outer(&invariant[start..idx]));
                start = bytes[i + 1].0 + 1;
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(trim_outer(&invariant[start..]));
    parts.retain(|p| !p.is_empty());
    parts
}

fn trim_outer(s: &str) -> String {
    let t = s.trim();
    if t.starts_with('(') && t.ends_with(')') {
        let inner = &t[1..t.len() - 1];
        // Only strip when the parentheses actually balance the whole string.
        let mut depth = 0i32;
        let mut balanced = true;
        for c in inner.chars() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth < 0 {
                        balanced = false;
                        break;
                    }
                }
                _ => {}
            }
        }
        if balanced && depth == 0 {
            return inner.trim().to_string();
        }
    }
    t.to_string()
}

/// Rebuild an invariant from the enabled conjuncts.
pub fn rebuild_invariant(conjuncts: &[String], enabled: &BTreeSet<usize>) -> String {
    let kept: Vec<String> = conjuncts
        .iter()
        .enumerate()
        .filter(|(i, _)| enabled.contains(i))
        .map(|(_, c)| c.clone())
        .collect();
    kept.join(" /\\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telescope_cancels_intermediate_carries() {
        for k in 1..=6usize {
            // Zeroed initial carry: one survivor, the final boundary.
            let sum = telescope(k, |j| shl_recurrence(j, true), false);
            let survivors = sum.carry_survivors();
            assert_eq!(survivors.len(), 1, "k={k} survivors={survivors:?}");
            let top = format!("c@{k}");
            assert!(
                survivors
                    .iter()
                    .any(|t| t.atom == top && t.weight == k && t.coeff == 1),
                "k={k} missing {top}: {survivors:?}"
            );
            // Nonzero initial carry: `c@0` survives with the opposite sign.
            let sum = telescope(k, |j| shl_recurrence(j, false), false);
            let survivors = sum.carry_survivors();
            assert_eq!(survivors.len(), 2, "k={k} survivors={survivors:?}");
            assert!(survivors
                .iter()
                .any(|t| t.atom == "c@0" && t.weight == 0 && t.coeff == -1));
            assert!(survivors
                .iter()
                .any(|t| t.atom == top && t.weight == k && t.coeff == 1));
        }
    }

    #[test]
    fn telescope_keeps_one_z_and_one_shifted_source_per_position() {
        let sum = telescope(4, |j| shl_recurrence(j, true), false);
        for j in 0..4usize {
            assert!(sum
                .terms
                .iter()
                .any(|t| t.atom == format!("z@{j}") && t.weight == j && t.coeff == 1));
            assert!(sum
                .terms
                .iter()
                .any(|t| t.atom == format!("2^s*a@{j}") && t.weight == j && t.coeff == -1));
        }
        // No cross terms: nothing other than z, shifted source and carry.
        for t in &sum.terms {
            assert!(
                t.atom.starts_with("z@")
                    || t.atom.starts_with("2^s*a@")
                    || t.atom.starts_with("c@"),
                "unexpected atom {}",
                t.atom
            );
        }
    }

    #[test]
    fn ablation_drops_every_carry_atom() {
        let sum = telescope(4, |j| shl_recurrence(j, true), true);
        assert!(sum.carry_survivors().is_empty());
        assert!(!sum.terms.iter().any(|t| t.atom.starts_with("c@")));
    }

    fn st(mnemonic: &str, ops: &[&str]) -> Step {
        Step::new(0, mnemonic, ops.iter().map(|s| s.to_string()).collect())
    }

    /// ARM `bignum_shl_small` principal loop body (0x20..0x40).
    fn arm_shl_body(masked: bool) -> Vec<Step> {
        let mut body = vec![
            st("ldr", &["x9", "[x3, x10, lsl #3]"]),
            st("lsl", &["x6", "x9", "x4"]),
            st("orr", &["x6", "x6", "x7"]),
            st("lsr", &["x7", "x9", "x5"]),
        ];
        if masked {
            body.push(st("and", &["x7", "x7", "x8"]));
        }
        body.push(st("str", &["x6", "[x1, x10, lsl #3]"]));
        body.push(st("add", &["x10", "x10", "#0x1"]));
        body.push(st("cmp", &["x10", "x2"]));
        body.push(st("b.lo", &["0x20"]));
        body
    }

    /// x86 `bignum_shl_small` principal loop body (0x1c..0x36).
    fn x86_shl_body() -> Vec<Step> {
        vec![
            st("mov", &["r10", "QWORD PTR [r9+r11*8]"]),
            st("mov", &["r8", "r10"]),
            st("shld", &["r10", "rax", "cl"]),
            st("mov", &["QWORD PTR [rsi+r11*8]", "r10"]),
            st("mov", &["rax", "r8"]),
            st("inc", &["r11"]),
            st("cmp", &["r11", "rdx"]),
            st("jb", &["0x1c"]),
        ]
    }

    /// ARM `bignum_shr_small` principal loop body (0x3c..0x58).
    fn arm_shr_body() -> Vec<Step> {
        vec![
            st("sub", &["x0", "x0", "#0x1"]),
            st("ldr", &["x9", "[x3, x0, lsl #3]"]),
            st("lsr", &["x6", "x9", "x4"]),
            st("orr", &["x6", "x6", "x7"]),
            st("lsl", &["x7", "x9", "x5"]),
            st("and", &["x7", "x7", "x8"]),
            st("str", &["x6", "[x1, x0, lsl #3]"]),
            st("cbnz", &["x0"]),
        ]
    }

    /// x86 `bignum_shr_small` principal loop body (0x29..0x40).
    fn x86_shr_body() -> Vec<Step> {
        vec![
            st("mov", &["r10", "QWORD PTR [r9+rdi*8-0x8]"]),
            st("mov", &["r8", "r10"]),
            st("shrd", &["r10", "rax", "cl"]),
            st("mov", &["QWORD PTR [rsi+rdi*8-0x8]", "r10"]),
            st("mov", &["rax", "r8"]),
            st("dec", &["rdi"]),
            st("jne", &["0x29"]),
        ]
    }

    fn shl_input<'a>(arch: &'a str, body: &'a [Step]) -> ShiftInput<'a> {
        if arch == "x86" {
            ShiftInput {
                arch,
                form: "shl",
                result: "z",
                count: "p",
                src_value: "a",
                dst_reg: "RSI",
                carry_reg: "RAX",
                carry_writer: "shld",
                carry_in_zero: true,
                producer: "0x23".to_string(),
                consumer: "0x4e".to_string(),
                flag: "CF".to_string(),
                ablate: false,
                baseline: false,
                body,
            }
        } else {
            ShiftInput {
                arch,
                form: "shl",
                result: "z",
                count: "p",
                src_value: "a",
                dst_reg: "X1",
                carry_reg: "X7",
                carry_writer: "lsr",
                carry_in_zero: true,
                producer: "0x003c".to_string(),
                consumer: "0x0028".to_string(),
                flag: "-".to_string(),
                ablate: false,
                baseline: false,
                body,
            }
        }
    }

    fn shr_input<'a>(arch: &'a str, body: &'a [Step]) -> ShiftInput<'a> {
        let mut input = shl_input(arch, body);
        input.form = "shr";
        input.carry_in_zero = false;
        input
    }

    fn recurrence_terms(terms: &[SparseTerm]) -> Vec<(String, usize, i64)> {
        terms
            .iter()
            .map(|t| (t.atom.clone(), t.weight, t.coeff))
            .collect()
    }

    #[test]
    fn extractor_reproduces_arm_shl_recurrence() {
        let body = arm_shl_body(false);
        let model = extract_body(&body, "X7", ShiftDirection::Left).expect("extract");
        assert_eq!(model.carry_form, CarryForm::Direct);
        // The relation the extractor reads is exactly the reference recurrence,
        // with every coefficient derived from the instruction semantics.
        for j in 0..4usize {
            assert_eq!(
                recurrence_terms(&model.recurrence(j, true)),
                recurrence_terms(&shl_recurrence(j, true)),
                "j={j}"
            );
        }
        // The equations name the loaded limb, the low/high split and the OR.
        assert!(model.equations.iter().any(|e| e.contains("a@j")));
        assert!(model.equations.iter().any(|e| e.contains("DIV 2^(64-s)")));
        assert!(model.equations.iter().any(|e| e.contains("OR")));
    }

    #[test]
    fn extractor_reproduces_x86_shl_recurrence() {
        let body = x86_shl_body();
        let model = extract_body(&body, "RAX", ShiftDirection::Left).expect("extract");
        assert_eq!(model.carry_form, CarryForm::HighPart);
        // The carried register holds the raw limb, so the recurrence's carry
        // atoms are its high part, not the register itself.
        let rec = recurrence_terms(&model.recurrence(2, true));
        assert!(rec
            .iter()
            .any(|(a, w, c)| a == "c@2 DIV 2 EXP (64 - s)" && *w == 2 && *c == -1));
        assert!(rec
            .iter()
            .any(|(a, w, c)| a == "c@3 DIV 2 EXP (64 - s)" && *w == 3 && *c == 1));
        assert!(rec.iter().any(|(a, _, _)| a == "z@2"));
        assert!(rec.iter().any(|(a, _, _)| a == "2^s*a@2"));
    }

    #[test]
    fn masking_step_adds_the_mask_guard() {
        let plain = extract_body(&arm_shl_body(false), "X7", ShiftDirection::Left).unwrap();
        let masked = extract_body(&arm_shl_body(true), "X7", ShiftDirection::Left).unwrap();
        assert!(plain.guards.is_empty());
        assert!(
            masked.guards.iter().any(|g| g.contains("bitval")),
            "guards={:?}",
            masked.guards
        );
        // The extra `and` step appears as an extra read-out equation.
        assert_eq!(masked.equations.len(), plain.equations.len() + 1);
        assert!(masked.equations.iter().any(|e| e.contains("mask*")));
    }

    #[test]
    fn right_shift_has_its_own_recurrence_and_region() {
        let arm = extract_body(&arm_shr_body(), "X7", ShiftDirection::Right).unwrap();
        assert_eq!(arm.direction, ShiftDirection::Right);
        assert_eq!(arm.carry_form, CarryForm::LowPart);
        assert!(arm.processed.contains("descending"));
        let rec = recurrence_terms(&arm.recurrence(1, false));
        // `2^s z - a + r_j - B r_(j+1)`, the propagated remainder, not the
        // left shift's overflow carry.
        assert!(rec
            .iter()
            .any(|(a, w, c)| a == "2^s*z@1" && *w == 1 && *c == 1));
        assert!(rec
            .iter()
            .any(|(a, w, c)| a == "a@1" && *w == 1 && *c == -1));
        assert!(rec.iter().any(|(a, w, c)| a == "r@1" && *w == 1 && *c == 1));
        assert!(rec
            .iter()
            .any(|(a, w, c)| a == "r@2" && *w == 2 && *c == -1));
        // The left shift's carry atom must not appear.
        assert!(!rec.iter().any(|(a, _, _)| a.starts_with("c@")));

        let x86 = extract_body(&x86_shr_body(), "RAX", ShiftDirection::Right).unwrap();
        assert_eq!(x86.carry_form, CarryForm::RawLimb);
    }

    #[test]
    fn direction_is_read_from_the_body_not_a_branch() {
        // The same ARM mnemonic pattern gives a left-shift recurrence for the
        // shl body and a right-shift recurrence for the shr body; the decision
        // is the decoded store's shift half, not the requested form string.
        let l = extract_body(&arm_shl_body(false), "X7", ShiftDirection::Left).unwrap();
        let r = extract_body(&arm_shr_body(), "X7", ShiftDirection::Right).unwrap();
        assert!(l.processed.contains("ascending"));
        assert!(r.processed.contains("descending"));
        // Forcing the wrong direction on a body is refused, not silently
        // rendered as the other direction.
        assert!(extract_body(&arm_shr_body(), "X7", ShiftDirection::Left).is_err());
    }

    #[test]
    fn nonzero_initial_carry_is_rendered() {
        // Defect C: with a nonzero initial carry the telescope leaves `c@0`;
        // the formatter must render it.  The naive rendering `Z_j + B^j c_j =
        // 2^s A_j` evaluates at `j = 0, c_0 = 1` to `1 = 0`, which is false.
        let body = arm_shl_body(true);
        let mut input = shl_input("arm", &body);
        input.carry_in_zero = false;
        let d = discover_shift(&input).expect("discovery");
        assert!(
            d.invariant.contains("+ c_0"),
            "invariant must carry c_0: {}",
            d.invariant
        );
        assert!(
            d.relation.contains("- c_0"),
            "relation must carry c_0: {}",
            d.relation
        );
        // j = 0 with Z_0 = A_0 = 0 and c_0 = 1: the complete boundary gives
        // `0 + 1 = 0 + 1`; the naive form gives `0 + 1 = 0`, i.e. `1 = 0`.
        let z0 = 0u128;
        let a0 = 0u128;
        let c0 = 1u128;
        assert_eq!(z0 + c0, a0 + c0);
        assert_ne!(z0 + c0, a0);
    }

    #[test]
    fn ablation_discovery_omits_the_boundary() {
        let body = arm_shl_body(true);
        let mut input = shl_input("arm", &body);
        input.ablate = true;
        let d = discover_shift(&input).expect("ablated discovery");
        assert!(!d.discovered);
        assert!(!d.invariant.contains("X7 t"), "{}", d.invariant);
        assert!(!d.invariant.contains("2 EXP (64 * j)"), "{}", d.invariant);
        assert_eq!(d.boundary, "-");
    }

    #[test]
    fn baseline_does_not_consume_the_residual() {
        // Defect E: the baseline has the same arithmetic relationships and the
        // same candidate grammar but ignores the residual.  It must propose the
        // naive invariant while the DSFB arm consumes the discovered boundary.
        let body = arm_shl_body(true);
        let mut base = shl_input("arm", &body);
        base.baseline = true;
        let base = discover_shift(&base).expect("baseline");
        let dsfb = discover_shift(&shl_input("arm", &body)).expect("dsfb");
        assert!(!base.discovered);
        assert_eq!(base.boundary, "-");
        assert!(
            !base.invariant.contains("val(read X7 t)"),
            "{}",
            base.invariant
        );
        assert!(!base.invariant.contains("2 EXP (64 * j)"));
        assert!(dsfb.discovered);
        assert!(dsfb.invariant.contains("val(read X7 t)"));
        assert_ne!(base.invariant, dsfb.invariant);
        // The baseline still sees the same telescoped relation (the arithmetic
        // relationships are available); it simply does not consume it.
        assert!(base.relation.contains("z@"));
    }

    #[test]
    fn shl_discovery_carries_the_weighted_boundary() {
        let body = arm_shl_body(true);
        let d = discover_shift(&shl_input("arm", &body)).expect("discovery");
        assert!(d.discovered);
        assert!(d.relation.contains("2 EXP (64 * k)"), "{}", d.relation);
        assert!(d.invariant.contains("val(read X7 t)"), "{}", d.invariant);
        assert!(d.invariant.contains("lowdigits a j"), "{}", d.invariant);
        assert!(d.invariant.contains("bignum_from_memory (z,j) t"));
        assert!(matches!(d.residual.kind, ResidualKind::Conservation { .. }));
    }

    #[test]
    fn shl_discovery_high_part_for_x86_move() {
        let body = x86_shl_body();
        let d = discover_shift(&shl_input("x86", &body)).expect("discovery");
        assert!(
            d.invariant
                .contains("val(read RAX t) DIV 2 EXP (64 - p MOD 64)"),
            "{}",
            d.invariant
        );
    }

    #[test]
    fn shr_discovery_is_direction_aware() {
        let body = arm_shr_body();
        let d = discover_shift(&shr_input("arm", &body)).expect("shr discovery");
        assert!(
            d.relation.contains("bignum_from_memory (z,k) t"),
            "{}",
            d.relation
        );
        assert!(d.relation.contains("2 EXP (64 * k)"), "{}", d.relation);
        assert!(d
            .invariant
            .contains("val(read X7 t) DIV 2 EXP (64 - p MOD 64)"));
        // The trace carries the direction-aware processed region.
        assert!(d.trace.iter().any(|t| t.contains("descending")));
        // The right shift's relation is not the left shift's.
        let l = discover_shift(&shl_input("arm", &arm_shl_body(true))).unwrap();
        assert_ne!(d.relation, l.relation);
    }

    #[test]
    fn closed_loop_refines_from_a_captured_residual() {
        use crate::tools::closed_loop::{run_loop, Candidate, Outcome, Prover};

        struct ShiftProver;
        impl Prover for ShiftProver {
            fn attempt(&mut self, candidate: &Candidate) -> Result<(), String> {
                if candidate.label == "naive" {
                    // A capture-format transcript: the post-state destination
                    // relation the naive invariant leaves open (xcii62 §1).
                    Err("===RESIDUAL===\n1 subgoal (1 total)\n\n\
                         0 [`a < 2 EXP (64 * n)`]\n\
                         `2 EXP (c MOD 64) * lowdigits a (i + 1) = \
                         bignum_from_memory (z,i + 1) s`\n===END==="
                        .to_string())
                } else {
                    Ok(())
                }
            }
        }

        let body = arm_shl_body(true);
        let input = shl_input("arm", &body);
        let ctx = ResidualContext {
            source: Some(Symbol::num("a")),
            carry_register: Some("X7".to_string()),
            ..ResidualContext::default()
        };
        let mut prover = ShiftProver;
        let trajectory = run_loop(
            &mut prover,
            Candidate::new("naive", "naive-tactic"),
            3,
            |residual, _| {
                let stack = parse_capture_output(residual).ok()?;
                let goal = stack.goals.first()?;
                let typed = classify_goal(goal, &ctx);
                refine_shift_candidate(&input, &typed)
                    .map(|invariant| Candidate::new("carry", &invariant))
            },
        );
        assert_eq!(trajectory.records.len(), 2);
        assert_eq!(trajectory.records[0].outcome, Outcome::Failed);
        assert!(trajectory.records[0]
            .residual
            .contains("lowdigits a (i + 1)"));
        assert_eq!(trajectory.records[1].outcome, Outcome::Closed);
        assert!(trajectory.records[1].candidate == "carry");
        assert!(trajectory.closed);
        assert!(trajectory.residual_driven);
    }

    #[test]
    fn naive_invariant_is_not_inductive() {
        // Concrete witness that the ablated relation `2^s A_j = Z_j` holds at
        // `j = 0` but fails at `j = 1`, while the discovered relation with the
        // weighted carry word is preserved.  This is the semantic content of
        // the ablation control.
        let s: u128 = 4;
        let mask: u128 = (1u128 << 64) - 1;
        let a0: u128 = 1u128 << 60; // overflows a 4-bit left shift
                                    // j = 0 holds trivially for the pristine (zero) prefix.
        assert_eq!(0u128, 0u128);
        // j = 1: Z_1 is the low limb of a0 << s; A_1 = a0.
        let z0: u128 = (a0 << s) & mask;
        assert_eq!(z0, 0, "the overflow leaves the low limb empty");
        let naive_lhs: u128 = (1u128 << s) * a0; // 2^s * A_1
        let naive_rhs: u128 = z0; // Z_1
        assert_ne!(
            naive_lhs, naive_rhs,
            "the carry-less relation must fail at j = 1"
        );
        // The discovered relation keeps the boundary word c_1 = a0 >> (64 - s).
        let c1: u128 = a0 >> (64 - s);
        assert_eq!(c1, 1);
        assert_eq!(
            naive_lhs,
            naive_rhs + (c1 << 64),
            "the weighted carry term closes the recurrence"
        );
    }

    #[test]
    fn addition_telescopes_to_global_relation_with_initial_carry() {
        // `a_j + b_j + c_j = z_j + B*c_(j+1)`; the telescope cancels the
        // intermediate carries and keeps `c_0` and `B^k c_k`.
        let d = discover_arith(
            "add",
            &[
                PhaseOperands {
                    has_a: true,
                    has_b: true,
                },
                PhaseOperands {
                    has_a: true,
                    has_b: true,
                },
                PhaseOperands {
                    has_a: true,
                    has_b: true,
                },
            ],
        );
        assert_eq!(d.relation, "A_3 + B_3 + c_0 = Z_3 + B^3 c_3");
        assert_eq!(d.boundary, "B^3*c@3");
        assert_eq!(d.initial, "+c@0");
        assert!(d.sum.terms.iter().any(|t| t.atom == "c@0" && t.coeff == 1));
        assert!(d.sum.terms.iter().any(|t| t.atom == "c@3" && t.coeff == -1));
    }

    #[test]
    fn subtraction_telescopes_with_borrow_boundary() {
        let d = discover_arith(
            "sub",
            &[
                PhaseOperands {
                    has_a: true,
                    has_b: true,
                },
                PhaseOperands {
                    has_a: true,
                    has_b: true,
                },
            ],
        );
        assert_eq!(d.relation, "A_2 - B_2 - bo_0 = Z_2 - B^2 bo_2");
        assert_eq!(d.boundary, "B^2*bo@2");
        assert_eq!(d.initial, "-bo@0");
    }

    #[test]
    fn unequal_length_padding_keeps_the_initial_term() {
        // Principal (both operands), an unequal-length tail (longer operand
        // only), then the zero-fill pad (neither).  The padding contributes its
        // own zero-operand recurrences and the initial carry is never dropped.
        let d = discover_arith(
            "add",
            &[
                PhaseOperands {
                    has_a: true,
                    has_b: true,
                },
                PhaseOperands {
                    has_a: true,
                    has_b: false,
                },
                PhaseOperands {
                    has_a: false,
                    has_b: false,
                },
            ],
        );
        assert_eq!(d.relation, "A_3 + B_3 + c_0 = Z_3 + B^3 c_3");
        assert_eq!(d.initial, "+c@0");
        assert!(d.per_iteration.contains("j=1:"), "{}", d.per_iteration);
        assert!(d.per_iteration.contains("j=2:"), "{}", d.per_iteration);
        // The pad limb has no a/b terms at all.
        let pad = d
            .per_iteration
            .split("; ")
            .find(|p| p.starts_with("j=2:"))
            .unwrap();
        assert!(!pad.contains("a@"), "{pad}");
        assert!(!pad.contains("b@"), "{pad}");
    }

    #[test]
    fn branches_are_split_into_paths() {
        // The two unequal-length branches (`a,b` then `a`; `a,b` then `b`)
        // followed by the shared zero-fill pad must telescope as two separate
        // paths, not one mixed five-limb chain.
        let phases = [
            PhaseOperands {
                has_a: true,
                has_b: true,
            },
            PhaseOperands {
                has_a: true,
                has_b: false,
            },
            PhaseOperands {
                has_a: true,
                has_b: true,
            },
            PhaseOperands {
                has_a: false,
                has_b: true,
            },
            PhaseOperands {
                has_a: false,
                has_b: false,
            },
        ];
        let paths = split_arith_paths(&phases);
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0].len(), 3); // both, a-tail, pad
        assert_eq!(paths[1].len(), 3); // both, b-tail, pad
        let ds = discover_arith_paths("add", &phases);
        assert_eq!(ds.len(), 2);
        assert!(ds
            .iter()
            .all(|d| d.relation == "A_3 + B_3 + c_0 = Z_3 + B^3 c_3"));
        assert!(ds.iter().all(|d| d.initial == "+c@0"));
    }

    // ---- T7.1 / T7.2: typed residuals and residual-conditioned refinement ----

    const CAPTURE_HIGHDIGITS: &str = "===RESIDUAL===\n1 subgoal (1 total)\n\n\
  0 [`k < 2 EXP 64`]\n\
  1 [`x < 2 EXP (64 * k)`]\n\
  2 [`read X3 s3 = dv`]\n\
  3 [`read X1 s3 = a`]\n\
  4 [`read (memory :> bytes (a,8 * 0)) s3 = lowdigits x 0`]\n\
  5 [`read PC s3 = word (pc + 32)`]\n\n\
`(if dv = word 0 then word 1 else word 0) =\n (if x = 0 then word 1 else word 0)`\n===END===";

    const CAPTURE_FRAME: &str = "===RESIDUAL===\n1 subgoal (1 total)\n\n\
  0 [`k < 2 EXP 64`]\n\
  1 [`j < k`]\n\
  2 [`dv = word 0 <=> highdigits x (j + 1) = 0`]\n\
  3 [`read (memory :> bytes (a,8 * j)) s3 = lowdigits x j`]\n\
  4 [`read (memory :> bytes64 (word_add a (word (8 * j)))) s3 = word (bigdigit x j)`]\n\
  5 [`read X0 s3 = word j`]\n\
  6 [`read PC s3 = word (pc + 20)`]\n\n\
`val (read X3 s3) = 0 <=> bigdigit x j = 0 /\\ highdigits x (j + 1) = 0`\n===END===";

    const CAPTURE_MERGE: &str = "===RESIDUAL===\n1 subgoal (1 total)\n\n\
  0 [`read X3 s1 = x`]\n\
  1 [`read X4 s1 = y`]\n\
  2 [`read (memory :> bytes (x,8 * 0)) s1 = lowdigits m 0`]\n\
  3 [`read (memory :> bytes (y,8 * 0)) s1 = lowdigits n 0`]\n\
  4 [`read ZF s1 <=> b = 0`]\n\n\
`read (memory :> bytes (z,8 * k)) s1 = (if b = 0 then n else m)`\n===END===";

    fn context() -> ResidualContext {
        ResidualContext {
            destination: Some(Symbol::num("z")),
            source: Some(Symbol::num("x")),
            count: Some(Symbol::num("k")),
            base_register: Some("X1".to_string()),
            accumulator_register: Some("X3".to_string()),
            counter_register: Some("X0".to_string()),
            carry_register: None,
            exits: vec![0x20],
            phases: 1,
        }
    }

    fn first_goal(transcript: &str) -> Goal {
        let stack = parse_capture_output(transcript).expect("capture parses");
        stack.goals.into_iter().next().expect("one goal")
    }

    #[test]
    fn capture_parser_is_lossless_for_hypotheses_and_conclusion() {
        let goal = first_goal(CAPTURE_HIGHDIGITS);
        assert_eq!(goal.hypotheses.len(), 6);
        assert_eq!(goal.hypotheses[2].term, "read X3 s3 = dv");
        assert_eq!(goal.hypotheses[2].kind, HypothesisKind::RegisterRead);
        assert_eq!(goal.hypotheses[4].kind, HypothesisKind::MemoryRead);
        assert!(goal.conclusion.contains("if dv = word 0"));
    }

    fn capture_is_closed(transcript: &str) -> bool {
        parse_capture_output(transcript)
            .map(|stack| stack.closed())
            .unwrap_or(false)
    }

    #[test]
    fn an_empty_residual_block_is_not_closed() {
        // T10.4.5: an empty block between the delimiters is an unreadable
        // capture, not a checked theorem.  Before the fix this returned an
        // empty `GoalStack` and downstream `Closed`.
        let transcript = "===RESIDUAL===\n\n===END===";
        assert!(
            !capture_is_closed(transcript),
            "an empty residual block is not a close"
        );
        assert_eq!(
            parse_capture_output(transcript),
            Err(CaptureFailure::EmptyResidualBlock)
        );
    }

    #[test]
    fn no_subgoals_text_is_not_closed() {
        // The kernel's `No subgoals` prose is a diagnostic; without the
        // structured checked verdict it cannot authorise closure.
        let transcript = "===RESIDUAL===\nNo subgoals!\n===END===";
        assert!(
            !capture_is_closed(transcript),
            "`No subgoals` prose is not a close"
        );
        assert_eq!(
            parse_capture_output(transcript),
            Err(CaptureFailure::NoSubgoalsText)
        );
    }

    #[test]
    fn unparsable_residual_text_is_not_closed() {
        // Delimiters with the right shape but no parsable goal must fail typed.
        let transcript = "===RESIDUAL===\nthis is not a goal stack\n===END===";
        assert!(
            !capture_is_closed(transcript),
            "unparsable residual text is not a close"
        );
        assert!(matches!(
            parse_capture_output(transcript),
            Err(CaptureFailure::Unparsable(_))
        ));
    }

    #[test]
    fn a_closed_marker_without_a_structured_verdict_is_not_closed() {
        let transcript = "===RESIDUAL===\n===CLOSED===\n===END===";
        assert!(!capture_is_closed(transcript));
        assert_eq!(
            parse_capture_output(transcript),
            Err(CaptureFailure::UnadjudicatedClose)
        );
    }

    #[test]
    fn a_structured_checked_verdict_is_the_only_close() {
        let transcript =
            "===RESIDUAL===\n===CLOSED===\n===VERDICT=== status=checked theorem=T\n===END===";
        let stack = parse_capture_output(transcript).expect("checked verdict parses");
        assert!(stack.closed());
        assert!(stack.goals.is_empty());
    }

    #[test]
    fn exit_equality_classifies_as_algebraic_with_highdigits_unaccounted() {
        let typed = classify_goal(&first_goal(CAPTURE_HIGHDIGITS), &context());
        assert!(matches!(typed.kind, ResidualKind::Algebraic { .. }));
        assert!(typed
            .meta
            .dependencies
            .iter()
            .any(|d| d.role == DependencyRole::Unaccounted
                && d.symbol.name.starts_with("highdigits")));
        assert_eq!(typed.meta.evidence.source, EvidenceSource::KernelGoalStack);
        assert!(!typed.meta.provenance.is_empty());
    }

    #[test]
    fn body_goal_classifies_as_inductive_with_frame_unaccounted() {
        let typed = classify_goal(&first_goal(CAPTURE_FRAME), &context());
        assert!(matches!(typed.kind, ResidualKind::Inductive { .. }));
        assert!(typed
            .meta
            .dependencies
            .iter()
            .any(|d| d.role == DependencyRole::Unaccounted && d.symbol.name.contains("X1")));
    }

    #[test]
    fn selector_merge_classifies_as_specification_and_refines_highdigits() {
        let ctx = context();
        let typed = classify_goal(&first_goal(CAPTURE_MERGE), &ctx);
        assert!(matches!(typed.kind, ResidualKind::Specification { .. }));
        assert!(typed
            .meta
            .dependencies
            .iter()
            .any(|d| d.role == DependencyRole::Unaccounted && d.symbol.name == "highdigits"));
        let r = refine_from_typed_residual(&ctx, &typed)
            .candidate()
            .cloned()
            .expect("highdigits refinement");
        assert!(r.conjuncts.contains(&Conjunct::HighDigits));
    }

    #[test]
    fn two_residuals_mentioning_the_destination_refine_differently() {
        let ctx = context();
        let a = classify_goal(&first_goal(CAPTURE_HIGHDIGITS), &ctx);
        let b = classify_goal(&first_goal(CAPTURE_FRAME), &ctx);
        let ra = refine_from_typed_residual(&ctx, &a)
            .candidate()
            .cloned()
            .expect("highdigits refinement");
        let rb = refine_from_typed_residual(&ctx, &b)
            .candidate()
            .cloned()
            .expect("frame refinement");
        assert!(ra.conjuncts.contains(&Conjunct::HighDigits));
        assert!(!ra.conjuncts.contains(&Conjunct::SourceFrame));
        assert!(rb.conjuncts.contains(&Conjunct::SourceFrame));
        assert!(!rb.conjuncts.contains(&Conjunct::HighDigits));
        assert_ne!(ra.conjuncts, rb.conjuncts);
    }

    #[test]
    fn two_typed_residuals_produce_different_executable_candidates() {
        // The executable candidate is the conjunct-name set the loop feeds to
        // the emitter.  Two residuals that differ only in the typed missing term
        // must produce different label sets.
        let ctx = context();
        let a = classify_goal(&first_goal(CAPTURE_HIGHDIGITS), &ctx);
        let b = classify_goal(&first_goal(CAPTURE_FRAME), &ctx);
        let ra = refine_from_typed_residual(&ctx, &a)
            .candidate()
            .cloned()
            .expect("highdigits candidate");
        let rb = refine_from_typed_residual(&ctx, &b)
            .candidate()
            .cloned()
            .expect("frame candidate");
        let na = ra.candidate_names();
        let nb = rb.candidate_names();
        assert_eq!(na, ["highdigits".to_string()].into_iter().collect());
        assert_eq!(nb, ["frame".to_string()].into_iter().collect());
        assert_ne!(na, nb);
    }

    #[test]
    fn typed_decision_wins_when_lexical_scores_are_equal() {
        // Two identical candidate strings give identical lexical scores.  The
        // typed refinement, not the lexical score, must choose.
        let candidates = vec!["read X9 s = q".to_string(), "read X9 s = q".to_string()];
        let names = vec!["frame".to_string(), "highdigits".to_string()];
        let enabled: BTreeSet<usize> = BTreeSet::new();
        let g = first_goal(CAPTURE_HIGHDIGITS);
        let high = TypedRefinement::Candidate(Refinement {
            conjuncts: [Conjunct::HighDigits].into_iter().collect(),
            evidence: EvidenceSource::KernelGoalStack,
            rationale: "test".to_string(),
        });
        let frame = TypedRefinement::Candidate(Refinement {
            conjuncts: [Conjunct::SourceFrame].into_iter().collect(),
            evidence: EvidenceSource::KernelGoalStack,
            rationale: "test".to_string(),
        });
        assert_eq!(
            select_typed_conjunct(&g, &candidates, &names, &enabled, high.candidate().unwrap()),
            Some(1)
        );
        assert_eq!(
            select_typed_conjunct(
                &g,
                &candidates,
                &names,
                &enabled,
                frame.candidate().unwrap()
            ),
            Some(0)
        );
    }

    #[test]
    fn every_residual_kind_returns_a_candidate_or_a_typed_reason() {
        let meta = ResidualMeta {
            expression: CanonicalExpr::integer(1),
            obligation: ObligationId {
                phase: ObligationPhase::Unknown,
                identity: "test".to_string(),
            },
            dependencies: vec![SemanticDependency {
                symbol: Symbol::num("s"),
                role: DependencyRole::Unaccounted,
            }],
            provenance: vec![InstructionProvenance {
                instruction: Some("0x0".to_string()),
                register: Some("X0".to_string()),
                limb: Some(0),
            }],
            evidence: InterpretationEvidence {
                source: EvidenceSource::DecodedBody,
                detail: "unit".to_string(),
            },
        };
        let e = CanonicalExpr::integer(1);
        let kinds = vec![
            ResidualKind::Algebraic {
                difference: e.clone(),
                relations: vec![e.clone()],
            },
            ResidualKind::Range {
                expression: e.clone(),
                required: e.clone(),
                available: e.clone(),
            },
            ResidualKind::Conservation {
                boundary: e.clone(),
                unresolved: e.clone(),
                recurrence: e.clone(),
            },
            ResidualKind::Inductive {
                invariant: e.clone(),
                transition: e.clone(),
                counterexample: None,
            },
            ResidualKind::ControlFlow {
                uncovered: vec![ExitSite {
                    pc: Some(1),
                    phase: Some(0),
                    covered: false,
                }],
                expression: e.clone(),
            },
            ResidualKind::Memory {
                aliasing: e.clone(),
                frame: e.clone(),
                representation: e.clone(),
            },
            ResidualKind::Relational {
                left: e.clone(),
                right: e.clone(),
                mismatch: e.clone(),
            },
            ResidualKind::Semantic {
                unsupported: "x".to_string(),
                abstraction_mismatch: e.clone(),
            },
            ResidualKind::Specification {
                inconsistency: e.clone(),
                missing_precondition: e.clone(),
                counterexample: None,
            },
            ResidualKind::Unsupported {
                obligation: "o".to_string(),
                reason: "r".to_string(),
            },
        ];
        let ctx = context();
        let mut candidates = 0usize;
        for kind in kinds {
            let r = Residual::new(kind, meta.clone());
            match refine_from_typed_residual(&ctx, &r) {
                TypedRefinement::Candidate(c) => {
                    assert!(!c.conjuncts.is_empty());
                    assert!(!c.candidate_names().is_empty());
                    candidates += 1;
                }
                TypedRefinement::Refusal { kind, reason } => {
                    assert!(!kind.is_empty());
                    assert!(!reason.is_empty());
                }
            }
        }
        // Eight of the ten kinds have a registered term; `Semantic` and
        // `Unsupported` refuse with a typed reason.
        assert_eq!(candidates, 8);
    }

    #[test]
    fn no_refinement_path_reads_residual_text() {
        // The refinement decision takes `&ResidualContext` and `&Residual`.
        // Its body must not name a string type or inspect residual text.
        let source = include_str!("residual.rs");
        let start = source
            .find("pub fn refine_from_typed_residual")
            .expect("function present");
        let rest = &source[start..];
        let end = rest.find("\n}\n").expect("function terminator");
        let body = &rest[..end];
        assert!(!body.contains("&str"), "refinement reads a string: {body}");
        assert!(
            !body.contains(".contains("),
            "refinement inspects text: {body}"
        );
        assert!(
            !body.contains("goal.conclusion"),
            "refinement reads goal text"
        );
    }

    #[test]
    fn conjunct_selection_is_driven_by_the_missing_symbol() {
        let candidates = vec![
            "bignum_from_memory (a,j) s = lowdigits x j".to_string(),
            "read X1 s = a".to_string(),
            "read X0 s = word j".to_string(),
            "(read X3 s = word 0 <=> highdigits x j = 0)".to_string(),
        ];
        let enabled: BTreeSet<usize> = [0usize, 2].into_iter().collect();
        let g1 = first_goal(CAPTURE_HIGHDIGITS);
        assert_eq!(
            select_conjunct_for_residual(&g1, &candidates, &enabled),
            Some(3)
        );
        let g2 = first_goal(CAPTURE_FRAME);
        let enabled2: BTreeSet<usize> = [0usize, 2, 3].into_iter().collect();
        assert_eq!(
            select_conjunct_for_residual(&g2, &candidates, &enabled2),
            Some(1)
        );
    }

    #[test]
    fn invariant_splits_and_rebuilds_from_enabled_conjuncts() {
        let inv = "bignum_from_memory (a,j) s = lowdigits x j /\\\nread X1 s = a /\\\nread X0 s = word j /\\\n(read X3 s = word 0 <=> highdigits x j = 0)";
        let parts = split_conjuncts(inv);
        assert_eq!(parts.len(), 4, "{parts:?}");
        let enabled: BTreeSet<usize> = [0usize, 2].into_iter().collect();
        let rebuilt = rebuild_invariant(&parts, &enabled);
        assert!(rebuilt.contains("bignum_from_memory"));
        assert!(!rebuilt.contains("read X1"));
        assert!(!rebuilt.contains("highdigits"));
    }

    #[test]
    fn every_taxonomy_variant_constructs_with_metadata() {
        let meta = |expr: CanonicalExpr| ResidualMeta {
            expression: expr.clone(),
            obligation: ObligationId {
                phase: ObligationPhase::Unknown,
                identity: "test".to_string(),
            },
            dependencies: vec![SemanticDependency {
                symbol: Symbol::num("s"),
                role: DependencyRole::Unaccounted,
            }],
            provenance: vec![InstructionProvenance {
                instruction: Some("0x0".to_string()),
                register: Some("X0".to_string()),
                limb: Some(0),
            }],
            evidence: InterpretationEvidence {
                source: EvidenceSource::DecodedBody,
                detail: "unit".to_string(),
            },
        };
        let e = CanonicalExpr::integer(1);
        let variants = vec![
            ResidualKind::Algebraic {
                difference: e.clone(),
                relations: vec![e.clone()],
            },
            ResidualKind::Range {
                expression: e.clone(),
                required: e.clone(),
                available: e.clone(),
            },
            ResidualKind::Conservation {
                boundary: e.clone(),
                unresolved: e.clone(),
                recurrence: e.clone(),
            },
            ResidualKind::Inductive {
                invariant: e.clone(),
                transition: e.clone(),
                counterexample: None,
            },
            ResidualKind::ControlFlow {
                uncovered: vec![ExitSite {
                    pc: Some(1),
                    phase: Some(0),
                    covered: false,
                }],
                expression: e.clone(),
            },
            ResidualKind::Memory {
                aliasing: e.clone(),
                frame: e.clone(),
                representation: e.clone(),
            },
            ResidualKind::Relational {
                left: e.clone(),
                right: e.clone(),
                mismatch: e.clone(),
            },
            ResidualKind::Semantic {
                unsupported: "x".to_string(),
                abstraction_mismatch: e.clone(),
            },
            ResidualKind::Specification {
                inconsistency: e.clone(),
                missing_precondition: e.clone(),
                counterexample: None,
            },
            ResidualKind::Unsupported {
                obligation: "o".to_string(),
                reason: "r".to_string(),
            },
        ];
        assert_eq!(variants.len(), 10);
        for kind in variants {
            let r = Residual::new(kind, meta(e.clone()));
            assert!(!r.describe().is_empty());
            assert_eq!(r.meta.obligation.identity, "test");
            assert!(!r.meta.dependencies.is_empty());
            assert!(!r.meta.provenance.is_empty());
        }
    }

    #[test]
    fn canonical_terms_are_hash_consed_and_typed() {
        let mut a = TermArena::default();
        let x = a.var("x", VarType::Num);
        let y = a.int(2);
        let xy = a.add(x, y);
        let yx = a.add(y, x);
        assert_eq!(xy, yx, "commutative operands intern alike");
        let x_int = a.var("x", VarType::Int);
        assert_ne!(x, x_int, "the type is part of the identity");
        assert_eq!(a.render(xy), "(x + 2)");
    }
}
