//! Proof-term search that may stop with **typed holes** — an N1 pilot instrument.
//!
//! **Not on the native verdict path.** Nothing here is trusted, and nothing here
//! can make a proposition true. A derivation produced by this module counts only
//! after it has been converted to a [`Certificate`] and accepted by
//! [`crate::native::check`]; that is what [`SearchOutcome::verify`] does, and it
//! is the only way this module reports a result as accepted.
//!
//! ## Why the calculus is the native one
//!
//! N1 asks for the residual state "hole count, hole type complexity, unification
//! failure pair". The old blocker ("HOL Light has no typed holes, so an
//! elaborator is needed") was aimed at the wrong object: what is missing is a
//! *proof-term search that can stop with holes*. That search can be built over
//! the calculus Tekmerion actually checks — the five rules of
//! [`crate::native`] — instead of over a toy logic nothing verifies. This module
//! is that pilot.
//!
//! ## The partial derivation
//!
//! A [`PTerm`] is a derivation tree whose leaves may be [`PTerm::Hole`]. Every
//! node carries the exact proposition (goal) it derives:
//!
//! | node | goal it derives | children |
//! |---|---|---|
//! | [`PTerm::Refl`] | `t = t` | none |
//! | [`PTerm::Bitblast`] | a premise proposition, with the premise's CNF/LRAT | none |
//! | [`PTerm::Sym`] | `b = a` | one: `a = b` |
//! | [`PTerm::Congr`] | `f(..,a,..) = f(..,b,..)` | one: `a = b` |
//! | [`PTerm::Trans`] | `a = c` | two: `a = b`, `b = c` |
//! | [`PTerm::Hole`] | the goal still to prove | none |
//!
//! A hole carries both its goal and the [`Sort`] that goal must have. (For every
//! goal in this fragment the sort is `Bool`, because a rule conclusion must be a
//! Boolean proposition; the field is carried rather than inferred so that a hole
//! is a self-describing residual, not an untyped placeholder.)
//!
//! ## The residual
//!
//! [`Residual`] is a *read-out of the partial derivation*, not a reward:
//!
//! * `holes` — number of [`PTerm::Hole`] nodes, in pre-order.
//! * `hole_type_complexity` — the **total constructor count of the hole goals**:
//!   every [`Term`] variant counts as one node, so `x = y` contributes `3` and
//!   `(x + y) = (y + x)` contributes `7`. A hole over a bigger unproved
//!   proposition is harder to look at, but this is a *size*, not a difficulty
//!   measure.
//! * `failure_pairs` — pairs `(g, p)` of a hole goal and an available premise
//!   proposition whose **unification failed**. Unification (below) treats
//!   `Term::Var` as a metavariable slot, checks sorts, and applies an occurs
//!   check; `Const`, `Add`, `Sub`, `Eq`, `Not` and the Booleans are rigid. This
//!   is the closest analogue this fragment has to an elaborator's "these two
//!   types failed to unify" record. It is a **diagnostic**, never a closure test:
//!   closing a goal requires *syntactic equality* with a premise proposition,
//!   because a `bitblast` step's CNF is tied to that exact conclusion.
//! * `size` — number of [`PTerm`] nodes, holes included.
//!
//! ## The R7 proof-term channel
//!
//! [`PTerm::channel`] reads one [`ChannelSample`] — hole count, hole counts per
//! required sort, proof-term size, certificate progress, and the failure-pair
//! count — without changing the term. [`Search::record_channels`] turns on
//! per-expansion sampling, and [`Search::channel_series`] then holds
//! `expanded + 1` samples: the initial root hole plus the state after each
//! expansion. Channel recording is off by default; with it off the outcome and
//! every printed table are unchanged.
//!
//! ## The search
//!
//! The search is goal-directed backwards over the five rules with a **declared
//! step budget** counted in node expansions. Each expansion replaces one hole by
//! the rule node chosen for it; the children become fresh holes. The search
//! stops when the budget is spent, when no hole remains (complete), or when no
//! hole admits a rule application whose child goals are not already ancestors of
//! that hole (a *stuck* residual; the ancestor guard is what stops `sym` from
//! unfolding `a = b` into `b = a` into `a = b` forever).
//!
//! For a given hole the rule application is fixed by a deterministic order:
//! fewest children first, then rule rank (`refl`, `bitblast`, `congr`, `sym`,
//! `trans`), then the lexicographic rendering of the child goals. `trans` middle
//! terms are drawn from the subterm closure of the goal and of the premise
//! propositions at the goal's width, deduplicated and sorted.
//! Everything is `BTreeMap`/`BTreeSet`/sorted-vector based: no hash iteration,
//! no clock, no randomness, no I/O.
//!
//! Two policies decide *which* hole to expand next:
//!
//! * [`Policy::GoalSize`] — always the hole with the largest goal (constructor
//!   count), ties by path. This is the "prune by goal size" comparison arm.
//! * [`Policy::Residual`] — the hole whose expansion leaves the smallest
//!   `(holes, hole_type_complexity)`, ties by larger goal, then by path. This is
//!   the residual-driven arm: it prefers closing what can be closed now.
//!
//! Both policies run at the same declared budget and their rows are directly
//! comparable.
//!
//! ## Honesty contract
//!
//! A partial derivation is **never** called proved. [`SearchOutcome::verify`]
//! returns [`Verdict::Incomplete`] for any derivation with holes, without
//! constructing a certificate. A complete derivation is converted to a
//! [`Certificate`] and handed to the real checker; [`Verdict::Rejected`] carries
//! the checker's refusal verbatim, and only [`Verdict::Accepted`] means the
//! checker accepted the proposition.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::native::{check, Blob, BlobKind, Certificate, Rule, Sort, Step, Term};
use crate::Digest;

/// The header of the machine-parseable pilot table.
pub const TABLE_HEADER: &str =
    "policy goal budget expanded complete holes hole_complexity failure_pairs checker_accept";

// ---------------------------------------------------------------------------
// Terms
// ---------------------------------------------------------------------------

/// Number of constructors in `term`; every [`Term`] variant counts as one node.
pub fn term_size(term: &Term) -> usize {
    match term {
        Term::Bool(_) | Term::Var { .. } | Term::Const { .. } => 1,
        Term::Not(inner) => 1 + term_size(inner),
        Term::Eq { left, right, .. }
        | Term::Add { left, right, .. }
        | Term::Sub { left, right, .. } => 1 + term_size(left) + term_size(right),
    }
}

// ---------------------------------------------------------------------------
// Partial derivations
// ---------------------------------------------------------------------------

/// A position in a [`PTerm`]: child indices from the root.
pub type HolePath = Vec<usize>;

/// A partial derivation over the five native rules.
///
/// Every node carries the exact proposition it derives, so a node can be
/// converted to a [`Step`] without consulting its children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PTerm {
    /// `t = t`.
    Refl { goal: Term },
    /// `b = a` from `a = b`.
    Sym { goal: Term, premise: Box<PTerm> },
    /// `a = c` from `a = b` and `b = c`.
    Trans {
        goal: Term,
        left: Box<PTerm>,
        right: Box<PTerm>,
    },
    /// `f(..,a,..) = f(..,b,..)` from `a = b`, one `add`/`sub` operand.
    Congr { goal: Term, premise: Box<PTerm> },
    /// A Boolean proposition closed by a premise's CNF and LRAT.
    Bitblast {
        goal: Term,
        cnf: Digest,
        lrat: Digest,
    },
    /// The searched-for rule has not been found; the goal is still to prove.
    Hole { goal: Term, sort: Sort },
}

impl PTerm {
    /// A residual hole over `goal`, tagged with the goal's sort.
    pub fn hole(goal: Term) -> Self {
        let sort = goal.sort();
        PTerm::Hole { goal, sort }
    }

    /// The proposition this node derives.
    pub fn goal(&self) -> &Term {
        match self {
            PTerm::Refl { goal }
            | PTerm::Sym { goal, .. }
            | PTerm::Trans { goal, .. }
            | PTerm::Congr { goal, .. }
            | PTerm::Bitblast { goal, .. }
            | PTerm::Hole { goal, .. } => goal,
        }
    }

    /// Number of nodes in the derivation tree, holes included.
    pub fn size(&self) -> usize {
        match self {
            PTerm::Refl { .. } | PTerm::Bitblast { .. } | PTerm::Hole { .. } => 1,
            PTerm::Sym { premise, .. } | PTerm::Congr { premise, .. } => 1 + premise.size(),
            PTerm::Trans { left, right, .. } => 1 + left.size() + right.size(),
        }
    }

    /// Every hole, in pre-order, with its path, goal, and required sort.
    pub fn holes(&self) -> Vec<(HolePath, Term, Sort)> {
        let mut out = Vec::new();
        let mut prefix = Vec::new();
        collect_holes(self, &mut prefix, &mut out);
        out
    }

    /// Number of holes.
    pub fn hole_count(&self) -> usize {
        self.holes().len()
    }

    /// Whether the derivation has no holes left. Completeness here means "the
    /// search produced a derivation shaped like a certificate"; it says nothing
    /// about whether the checker accepts it — use [`SearchOutcome::verify`].
    pub fn is_complete(&self) -> bool {
        self.hole_count() == 0
    }

    /// Read off the residual of this partial derivation.
    ///
    /// See the module documentation for the exact definition of every field.
    pub fn residual(&self, premises: &[Premise]) -> Residual {
        let holes = self.holes();
        let hole_type_complexity = holes.iter().map(|(_, goal, _)| term_size(goal)).sum();
        let mut failure_pairs = Vec::new();
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        for (_, goal, _) in &holes {
            for premise in premises {
                if unify(goal, premise.proposition()).is_none() {
                    let key = (goal.render(), premise.proposition().render());
                    if seen.insert(key) {
                        failure_pairs.push((goal.clone(), premise.proposition().clone()));
                    }
                }
            }
        }
        Residual {
            holes: holes.len(),
            hole_type_complexity,
            failure_pairs,
            size: self.size(),
        }
    }

    /// Read off the R7 proof-term channel for this partial derivation.
    ///
    /// Every field is a deterministic function of the term and the premise set;
    /// see [`ChannelSample`] for the definitions. `failure_pairs` is a count, not
    /// the pair list: the residual keeps the list, this channel keeps the size of
    /// that list so a per-step series stays cheap.
    pub fn channel(&self, premises: &[Premise]) -> ChannelSample {
        let holes = self.holes();
        let mut hole_types: BTreeMap<String, usize> = BTreeMap::new();
        for (_, _, sort) in &holes {
            *hole_types.entry(sort_name(*sort)).or_insert(0) += 1;
        }
        let closed_conclusions = self.size() - holes.len();
        let total = closed_conclusions + holes.len();
        ChannelSample {
            holes: holes.len(),
            hole_types,
            proof_term_size: self.size(),
            certificate_progress: (closed_conclusions, total),
            // `total` is never zero: every `PTerm` has at least one node, so the
            // guard only exists to keep the division total.
            progress: if total == 0 {
                0.0
            } else {
                closed_conclusions as f64 / total as f64
            },
            failure_pairs: self.residual(premises).failure_pairs.len(),
        }
    }

    /// Convert a **complete** derivation to a native certificate.
    ///
    /// Children are emitted first, so step ids are dense post-order indices and
    /// every premise reference points at a smaller id. Blobs are attached from
    /// the premise set and deduplicated by digest.
    ///
    /// A partial derivation is refused with [`HolesError::Incomplete`]; there is
    /// no way to turn holes into a certificate here.
    pub fn to_certificate(&self, premises: &[Premise]) -> Result<Certificate, HolesError> {
        if !self.is_complete() {
            return Err(HolesError::Incomplete {
                holes: self.hole_count(),
            });
        }
        let mut steps = Vec::new();
        let mut blobs = Vec::new();
        let mut attached = BTreeSet::new();
        let root = emit(self, premises, &mut steps, &mut blobs, &mut attached)?;
        Certificate::new(root, steps, blobs)
            .map_err(|error| HolesError::Certificate(error.to_string()))
    }
}

fn collect_holes(term: &PTerm, prefix: &mut Vec<usize>, out: &mut Vec<(HolePath, Term, Sort)>) {
    match term {
        PTerm::Hole { goal, sort } => out.push((prefix.clone(), goal.clone(), *sort)),
        PTerm::Refl { .. } | PTerm::Bitblast { .. } => {}
        PTerm::Sym { premise, .. } | PTerm::Congr { premise, .. } => {
            prefix.push(0);
            collect_holes(premise, prefix, out);
            prefix.pop();
        }
        PTerm::Trans { left, right, .. } => {
            prefix.push(0);
            collect_holes(left, prefix, out);
            prefix.pop();
            prefix.push(1);
            collect_holes(right, prefix, out);
            prefix.pop();
        }
    }
}

fn emit(
    term: &PTerm,
    premises: &[Premise],
    steps: &mut Vec<Step>,
    blobs: &mut Vec<Blob>,
    attached: &mut BTreeSet<Digest>,
) -> Result<u32, HolesError> {
    match term {
        PTerm::Hole { .. } => Err(HolesError::Incomplete { holes: 1 }),
        PTerm::Refl { goal } => {
            let id = steps.len() as u32;
            steps.push(Step::refl(id, goal.clone()));
            Ok(id)
        }
        PTerm::Bitblast { goal, cnf, lrat } => {
            attach_blob(premises, *cnf, BlobKind::Cnf, blobs, attached)?;
            attach_blob(premises, *lrat, BlobKind::Lrat, blobs, attached)?;
            let id = steps.len() as u32;
            steps.push(Step::bitblast(id, *cnf, *lrat, goal.clone()));
            Ok(id)
        }
        PTerm::Sym { goal, premise } => {
            let child = emit(premise, premises, steps, blobs, attached)?;
            let id = steps.len() as u32;
            steps.push(Step::sym(id, child, goal.clone()));
            Ok(id)
        }
        PTerm::Congr { goal, premise } => {
            let child = emit(premise, premises, steps, blobs, attached)?;
            let id = steps.len() as u32;
            steps.push(Step::congr(id, child, goal.clone()));
            Ok(id)
        }
        PTerm::Trans { goal, left, right } => {
            let first = emit(left, premises, steps, blobs, attached)?;
            let second = emit(right, premises, steps, blobs, attached)?;
            let id = steps.len() as u32;
            steps.push(Step::trans(id, first, second, goal.clone()));
            Ok(id)
        }
    }
}

fn attach_blob(
    premises: &[Premise],
    digest: Digest,
    kind: BlobKind,
    blobs: &mut Vec<Blob>,
    attached: &mut BTreeSet<Digest>,
) -> Result<(), HolesError> {
    let blob = match kind {
        BlobKind::Cnf => premises
            .iter()
            .find(|premise| premise.cnf.digest() == digest)
            .map(|premise| &premise.cnf),
        BlobKind::Lrat => premises
            .iter()
            .find(|premise| premise.lrat.digest() == digest)
            .map(|premise| &premise.lrat),
    }
    .ok_or(HolesError::MissingBlob(digest))?;
    if blob.kind() != kind {
        return Err(HolesError::BlobKind {
            expected: kind.name(),
            found: blob.kind().name(),
        });
    }
    if attached.insert(digest) {
        blobs.push(blob.clone());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Premises
// ---------------------------------------------------------------------------

/// One available fact: a proposition together with a claimed CNF refutation.
///
/// A premise is a *candidate*, not a theorem. The association between the
/// proposition and the CNF/LRAT bytes is **not** checked here; [`check`] does
/// that at verification time (a substituted CNF is refused with
/// `CnfMismatch`). [`Premise::from_certificate`] is the honest way to obtain one
/// from an already-checked fixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Premise {
    proposition: Term,
    cnf: Blob,
    lrat: Blob,
}

impl Premise {
    /// Assemble a premise from a proposition and two blobs.
    ///
    /// Only shapes are checked: the proposition must be a well-sorted Boolean
    /// term and the blobs must carry the right kinds. Whether the CNF refutes
    /// the proposition is decided by the checker, never here.
    pub fn new(proposition: Term, cnf: Blob, lrat: Blob) -> Result<Self, HolesError> {
        if proposition.validate().is_err() || proposition.sort() != Sort::Bool {
            return Err(HolesError::NotProposition);
        }
        if cnf.kind() != BlobKind::Cnf {
            return Err(HolesError::BlobKind {
                expected: BlobKind::Cnf.name(),
                found: cnf.kind().name(),
            });
        }
        if lrat.kind() != BlobKind::Lrat {
            return Err(HolesError::BlobKind {
                expected: BlobKind::Lrat.name(),
                found: lrat.kind().name(),
            });
        }
        Ok(Premise {
            proposition,
            cnf,
            lrat,
        })
    }

    /// Read a premise out of a certificate whose theorem step is `bitblast`.
    pub fn from_certificate(cert: &Certificate) -> Result<Self, HolesError> {
        let step = cert
            .step(cert.theorem_id())
            .ok_or(HolesError::NotBitblast)?;
        let Rule::Bitblast { cnf, lrat } = step.rule() else {
            return Err(HolesError::NotBitblast);
        };
        let cnf_blob = cert
            .blob(*cnf, BlobKind::Cnf)
            .map_err(|_| HolesError::MissingBlob(*cnf))?;
        let lrat_blob = cert
            .blob(*lrat, BlobKind::Lrat)
            .map_err(|_| HolesError::MissingBlob(*lrat))?;
        Ok(Premise {
            proposition: step.conclusion().clone(),
            cnf: cnf_blob.clone(),
            lrat: lrat_blob.clone(),
        })
    }

    /// The proposition this premise claims.
    pub fn proposition(&self) -> &Term {
        &self.proposition
    }
}

/// The premise set of a set of certificates, in the given order.
pub fn premises_from_certificates(certs: &[&Certificate]) -> Result<Vec<Premise>, HolesError> {
    certs
        .iter()
        .map(|cert| Premise::from_certificate(cert))
        .collect()
}

// ---------------------------------------------------------------------------
// Residual and verdicts
// ---------------------------------------------------------------------------

/// The residual state of a partial derivation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Residual {
    /// Number of holes.
    pub holes: usize,
    /// Total constructor count of the hole goals.
    pub hole_type_complexity: usize,
    /// `(goal, premise)` pairs whose unification failed.
    pub failure_pairs: Vec<(Term, Term)>,
    /// Number of derivation nodes, holes included.
    pub size: usize,
}

// ---------------------------------------------------------------------------
// Proof-term channel (R7)
// ---------------------------------------------------------------------------

/// One read-out of the R7 proof-term channel: hole structure, hole types,
/// proof-term size, certificate progress, and the unification-failure count.
///
/// Every field is a deterministic function of the partial derivation and the
/// premise set. The channel is a *description of the search state*; it is not a
/// reward, and it is never fed to a model here.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelSample {
    /// Number of holes, in pre-order.
    pub holes: usize,
    /// Hole count per required sort.
    ///
    /// Keys use the term grammar's own spelling: `Bool` for [`Sort::Bool`], and
    /// `bv{w}` for [`Sort::BitVec`]`(w)` — the token that appears in
    /// [`Term::render`]. In the native fragment every rule conclusion is Boolean,
    /// so in practice the map is `{"Bool": holes}`; the width-carrying spelling
    /// is kept so the channel does not silently collapse a future non-Boolean hole
    /// into `BitVec`.
    pub hole_types: BTreeMap<String, usize>,
    /// Number of derivation nodes, holes included. Equal to
    /// [`Residual::size`] for the same term.
    pub proof_term_size: usize,
    /// `(closed_conclusions, closed_conclusions + holes)`.
    ///
    /// A *closed conclusion* is a node that carries a rule, i.e. a conclusion the
    /// search has committed to. The second component counts every node slot,
    /// holes included. A complete derivation has `(size, size)`; a partial one
    /// has a strictly smaller first component.
    pub certificate_progress: (usize, usize),
    /// `closed_conclusions / (closed_conclusions + holes)`, derived from
    /// [`certificate_progress`](Self::certificate_progress).
    ///
    /// It is exactly `1.0` for a complete derivation and strictly below `1.0` for
    /// a partial one. **It is a progress proxy, not a probability**: there is no
    /// ensemble, no calibration, and no claim that `0.5` means "half likely to be
    /// proved". It only says how much of the derivation tree already carries a
    /// rule rather than a hole.
    pub progress: f64,
    /// Number of `(hole goal, premise)` pairs whose unification failed. This is
    /// the length of [`Residual::failure_pairs`] for the same term and premises.
    pub failure_pairs: usize,
}

/// The type name used by [`ChannelSample::hole_types`].
///
/// [`Sort::Bool`] uses [`Sort::name`]. [`Sort::BitVec`]`(w)` uses the term
/// grammar's own spelling of that sort, `bv{w}` (the token that appears after
/// `eq`, `var`, `add`, and so on in [`Term::render`]), so the width is not lost.
fn sort_name(sort: Sort) -> String {
    match sort {
        Sort::Bool => Sort::Bool.name().to_string(),
        Sort::BitVec(width) => format!("bv{width}"),
    }
}

/// The result of handing a derivation to the real checker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Complete, converted, and accepted by [`check`]. The only positive answer.
    Accepted { proposition: String, digest: String },
    /// Complete, but the checker refused it. The derivation is not a proof.
    Rejected { error: String },
    /// The derivation still has holes; no certificate was built and nothing was
    /// proved.
    Incomplete { holes: usize },
}

/// Every way this instrument can refuse input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HolesError {
    /// The term is not a well-sorted Boolean proposition.
    NotProposition,
    /// The certificate's theorem step is not a `bitblast` step.
    NotBitblast,
    /// No premise carries the named blob.
    MissingBlob(Digest),
    /// A premise blob has the wrong kind.
    BlobKind {
        expected: &'static str,
        found: &'static str,
    },
    /// The derivation still has holes.
    Incomplete { holes: usize },
    /// The native certificate constructor refused a structurally complete derivation.
    Certificate(String),
}

impl fmt::Display for HolesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HolesError::NotProposition => {
                write!(f, "a premise must be a well-sorted Boolean proposition")
            }
            HolesError::NotBitblast => {
                write!(f, "the certificate's theorem step is not a bitblast step")
            }
            HolesError::MissingBlob(digest) => write!(f, "no premise carries blob {digest}"),
            HolesError::BlobKind { expected, found } => {
                write!(f, "blob kind {found} where {expected} was required")
            }
            HolesError::Incomplete { holes } => {
                write!(
                    f,
                    "the derivation still has {holes} hole(s); it is not a proof"
                )
            }
            HolesError::Certificate(message) => write!(
                f,
                "the native certificate constructor refused the derivation: {message}"
            ),
        }
    }
}

impl std::error::Error for HolesError {}

// ---------------------------------------------------------------------------
// Unification (diagnostic only)
// ---------------------------------------------------------------------------

type Subst = BTreeMap<(u32, String), Term>;

/// First-order unification of two terms, treating every `Term::Var` as a
/// metavariable slot of its own width. Used only to read the residual.
fn unify(left: &Term, right: &Term) -> Option<()> {
    let mut subst = Subst::new();
    unify_into(left, right, &mut subst).then_some(())
}

fn unify_into(left: &Term, right: &Term, subst: &mut Subst) -> bool {
    let left = resolve(left, subst);
    let right = resolve(right, subst);
    match (&left, &right) {
        (
            Term::Var {
                width: lw,
                name: ln,
            },
            Term::Var {
                width: rw,
                name: rn,
            },
        ) if lw == rw && ln == rn => true,
        (
            Term::Var {
                width: lw,
                name: ln,
            },
            _,
        ) => {
            if right.width() != Some(*lw) || occurs(*lw, ln, &right) {
                return false;
            }
            subst.insert((*lw, ln.clone()), right);
            true
        }
        (
            _,
            Term::Var {
                width: rw,
                name: rn,
            },
        ) => {
            if left.width() != Some(*rw) || occurs(*rw, rn, &left) {
                return false;
            }
            subst.insert((*rw, rn.clone()), left);
            true
        }
        (Term::Bool(l), Term::Bool(r)) => l == r,
        (Term::Not(l), Term::Not(r)) => unify_into(l, r, subst),
        (
            Term::Const {
                width: lw,
                value: lv,
            },
            Term::Const {
                width: rw,
                value: rv,
            },
        ) => lw == rw && lv == rv,
        (
            Term::Eq {
                width: lw,
                left: ll,
                right: lr,
            },
            Term::Eq {
                width: rw,
                left: rl,
                right: rr,
            },
        )
        | (
            Term::Add {
                width: lw,
                left: ll,
                right: lr,
            },
            Term::Add {
                width: rw,
                left: rl,
                right: rr,
            },
        )
        | (
            Term::Sub {
                width: lw,
                left: ll,
                right: lr,
            },
            Term::Sub {
                width: rw,
                left: rl,
                right: rr,
            },
        ) => lw == rw && unify_into(ll, rl, subst) && unify_into(lr, rr, subst),
        _ => false,
    }
}

fn resolve(term: &Term, subst: &Subst) -> Term {
    match term {
        Term::Var { width, name } => match subst.get(&(*width, name.clone())) {
            Some(bound) => resolve(bound, subst),
            None => term.clone(),
        },
        Term::Bool(value) => Term::Bool(*value),
        Term::Not(inner) => Term::Not(Box::new(resolve(inner, subst))),
        Term::Eq { width, left, right } => Term::Eq {
            width: *width,
            left: Box::new(resolve(left, subst)),
            right: Box::new(resolve(right, subst)),
        },
        Term::Const { width, value } => Term::Const {
            width: *width,
            value: *value,
        },
        Term::Add { width, left, right } => Term::Add {
            width: *width,
            left: Box::new(resolve(left, subst)),
            right: Box::new(resolve(right, subst)),
        },
        Term::Sub { width, left, right } => Term::Sub {
            width: *width,
            left: Box::new(resolve(left, subst)),
            right: Box::new(resolve(right, subst)),
        },
    }
}

fn occurs(width: u32, name: &str, term: &Term) -> bool {
    match term {
        Term::Var { width: w, name: n } => *w == width && n == name,
        Term::Bool(_) | Term::Const { .. } => false,
        Term::Not(inner) => occurs(width, name, inner),
        Term::Eq { left, right, .. }
        | Term::Add { left, right, .. }
        | Term::Sub { left, right, .. } => occurs(width, name, left) || occurs(width, name, right),
    }
}

// ---------------------------------------------------------------------------
// Rule applications
// ---------------------------------------------------------------------------

/// The rule an [`Application`] applies. The derive order is also the expansion
/// preference: `refl`, `bitblast`, `congr`, `sym`, `trans`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RuleKind {
    Refl,
    Bitblast,
    Congr,
    Sym,
    Trans,
}

/// One way to expand a hole: a rule with the child goals it needs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Application {
    rule: RuleKind,
    children: Vec<Term>,
    blob: Option<(Digest, Digest)>,
}

impl Application {
    fn key(&self) -> (usize, RuleKind, Vec<String>) {
        (
            self.children.len(),
            self.rule,
            self.children.iter().map(Term::render).collect(),
        )
    }

    fn node(&self, goal: Term) -> PTerm {
        match self.rule {
            RuleKind::Refl => PTerm::Refl { goal },
            RuleKind::Bitblast => {
                let (cnf, lrat) = self
                    .blob
                    .expect("a bitblast application always names its premise");
                PTerm::Bitblast { goal, cnf, lrat }
            }
            RuleKind::Congr => PTerm::Congr {
                goal,
                premise: Box::new(PTerm::hole(self.children[0].clone())),
            },
            RuleKind::Sym => PTerm::Sym {
                goal,
                premise: Box::new(PTerm::hole(self.children[0].clone())),
            },
            RuleKind::Trans => PTerm::Trans {
                goal,
                left: Box::new(PTerm::hole(self.children[0].clone())),
                right: Box::new(PTerm::hole(self.children[1].clone())),
            },
        }
    }
}

/// Every rule application that derives `goal`, in deterministic preference order.
fn apply_rules(goal: &Term, premises: &[Premise], middles: &[Term]) -> Vec<Application> {
    let mut applications = Vec::new();

    if let Term::Eq { width, left, right } = goal {
        if left == right {
            applications.push(Application {
                rule: RuleKind::Refl,
                children: Vec::new(),
                blob: None,
            });
        }

        if let Some(child) = congr_child(left, right) {
            applications.push(Application {
                rule: RuleKind::Congr,
                children: vec![child],
                blob: None,
            });
        }

        if left != right {
            if let Ok(mirror) = Term::eq((**right).clone(), (**left).clone()) {
                applications.push(Application {
                    rule: RuleKind::Sym,
                    children: vec![mirror],
                    blob: None,
                });
            }
            for middle in middles {
                if middle.width() != Some(*width) {
                    continue;
                }
                if let (Ok(first), Ok(second)) = (
                    Term::eq((**left).clone(), middle.clone()),
                    Term::eq(middle.clone(), (**right).clone()),
                ) {
                    applications.push(Application {
                        rule: RuleKind::Trans,
                        children: vec![first, second],
                        blob: None,
                    });
                }
            }
        }
    }

    // `bitblast` closes any Boolean proposition for which a premise exists.
    for premise in premises {
        if premise.proposition() == goal {
            applications.push(Application {
                rule: RuleKind::Bitblast,
                children: Vec::new(),
                blob: Some((premise.cnf.digest(), premise.lrat.digest())),
            });
        }
    }

    applications.sort_by_key(Application::key);
    applications.dedup();
    applications
}

/// The single-operand congruence child of `left = right`, or `None`.
///
/// Mirrors the checker's `congruent`: both sides must be the *same* operator at
/// the same width, and exactly one operand may differ.
fn congr_child(left: &Term, right: &Term) -> Option<Term> {
    match (binary(left), binary(right)) {
        (Some((lw, ll, lr)), Some((rw, rl, rr))) if lw == rw => match (ll == rl, lr == rr) {
            (true, false) => Term::eq(lr.clone(), rr.clone()).ok(),
            (false, true) => Term::eq(ll.clone(), rl.clone()).ok(),
            _ => None,
        },
        _ => None,
    }
}

fn binary(term: &Term) -> Option<(u32, &Term, &Term)> {
    match term {
        Term::Add { width, left, right } | Term::Sub { width, left, right } => {
            Some((*width, left, right))
        }
        _ => None,
    }
}

/// Candidate middle terms for `trans`: the subterm closure of the goal and of
/// the premises, at the goal's equation width, deduplicated and render-sorted.
fn middles(goal: &Term, premises: &[Premise]) -> Vec<Term> {
    let Term::Eq { width, .. } = goal else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_subterms(goal, &mut out);
    for premise in premises {
        collect_subterms(premise.proposition(), &mut out);
    }
    out.retain(|term| term.width() == Some(*width));
    out.sort_by_key(Term::render);
    out.dedup();
    out
}

fn collect_subterms(term: &Term, out: &mut Vec<Term>) {
    out.push(term.clone());
    match term {
        Term::Not(inner) => collect_subterms(inner, out),
        Term::Eq { left, right, .. }
        | Term::Add { left, right, .. }
        | Term::Sub { left, right, .. } => {
            collect_subterms(left, out);
            collect_subterms(right, out);
        }
        Term::Bool(_) | Term::Var { .. } | Term::Const { .. } => {}
    }
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

/// The hole-selection policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    /// Expand the hole with the largest goal first.
    GoalSize,
    /// Expand the hole whose expansion leaves the smallest `(holes, complexity)`.
    Residual,
}

impl Policy {
    pub fn name(self) -> &'static str {
        match self {
            Policy::GoalSize => "GoalSize",
            Policy::Residual => "Residual",
        }
    }
}

/// The outcome of a budgeted search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchOutcome {
    /// The policy that ran.
    pub policy: Policy,
    /// The declared node-expansion budget.
    pub budget: usize,
    /// Node expansions actually performed; never exceeds `budget`.
    pub expanded: usize,
    /// The derivation, complete or partial.
    pub term: PTerm,
    /// The residual read off `term`.
    pub residual: Residual,
    /// Whether `term` has no holes.
    pub complete: bool,
    /// Whether the search stopped because no hole admitted a rule application.
    pub stuck: bool,
}

impl SearchOutcome {
    /// Hand the derivation to the real checker.
    ///
    /// A derivation with holes returns [`Verdict::Incomplete`] and builds no
    /// certificate. A complete one is converted and checked; only a checker
    /// acceptance is reported as [`Verdict::Accepted`].
    pub fn verify(&self, premises: &[Premise]) -> Verdict {
        if !self.complete {
            return Verdict::Incomplete {
                holes: self.residual.holes,
            };
        }
        match self.term.to_certificate(premises) {
            Ok(cert) => match check(&cert) {
                Ok(theorem) => Verdict::Accepted {
                    proposition: theorem.render(),
                    digest: theorem.digest().hex(),
                },
                Err(error) => Verdict::Rejected {
                    error: error.to_string(),
                },
            },
            Err(error) => Verdict::Rejected {
                error: error.to_string(),
            },
        }
    }

    /// One row of the machine-parseable pilot table.
    pub fn table_row(&self, goal: &str, premises: &[Premise]) -> String {
        let accepted = matches!(self.verify(premises), Verdict::Accepted { .. });
        format!(
            "{} {} {} {} {} {} {} {} {}",
            self.policy.name(),
            goal,
            self.budget,
            self.expanded,
            self.complete,
            self.residual.holes,
            self.residual.hole_type_complexity,
            self.residual.failure_pairs.len(),
            accepted,
        )
    }
}

/// A configured search run.
///
/// The free [`search`] function is exactly `Search::new(..).run()`; the struct
/// exists so the same run can also emit the R7 proof-term channel. With the
/// series toggle **off** (the default), the outcome and the printed table are
/// byte-identical to the free function.
///
/// ```ignore
/// let mut run = Search::new(&goal, &premises, Policy::GoalSize, 16).record_channels(true);
/// let outcome = run.run();
/// for (step, sample) in run.channel_series().iter().enumerate() { /* … */ }
/// ```
pub struct Search<'a> {
    goal: &'a Term,
    premises: &'a [Premise],
    policy: Policy,
    budget: usize,
    record_channels: bool,
    samples: Vec<ChannelSample>,
}

impl<'a> Search<'a> {
    /// Configure a search. Channel recording is off.
    pub fn new(goal: &'a Term, premises: &'a [Premise], policy: Policy, budget: usize) -> Self {
        Search {
            goal,
            premises,
            policy,
            budget,
            record_channels: false,
            samples: Vec::new(),
        }
    }

    /// Turn the series toggle on or off. The default is off.
    pub fn record_channels(mut self, on: bool) -> Self {
        self.record_channels = on;
        self
    }

    /// Run the search. Calling it again restarts the run and clears the series.
    ///
    /// The search semantics are unchanged from the free [`search`] function: the
    /// same goal, premise set, policy and budget give the same outcome whether or
    /// not the channel is recorded.
    pub fn run(&mut self) -> SearchOutcome {
        debug_assert_eq!(
            self.goal.sort(),
            Sort::Bool,
            "the search goal must be a Boolean proposition"
        );

        self.samples.clear();
        let mut term = PTerm::hole(self.goal.clone());
        let mut expanded = 0usize;
        let mut stuck = false;

        if self.record_channels {
            self.samples.push(term.channel(self.premises));
        }

        loop {
            if expanded >= self.budget {
                break;
            }
            let holes = term.holes();
            if holes.is_empty() {
                break;
            }

            let mut candidates = Vec::new();
            for (path, hole_goal, _sort) in &holes {
                let ancestors = ancestor_goals(&term, path);
                let goal_middles = middles(hole_goal, self.premises);
                let applications: Vec<Application> =
                    apply_rules(hole_goal, self.premises, &goal_middles)
                        .into_iter()
                        .filter(|application| {
                            application
                                .children
                                .iter()
                                .all(|child| !ancestors.contains(&child.render()))
                        })
                        .collect();
                let Some(application) = applications.into_iter().next() else {
                    continue;
                };
                candidates.push(Candidate {
                    path: path.clone(),
                    goal: hole_goal.clone(),
                    application,
                });
            }

            if candidates.is_empty() {
                stuck = true;
                break;
            }

            let chosen = select(&candidates, &holes, self.policy);
            expand_at(&mut term, &chosen.path, &chosen.application);
            expanded += 1;
            if self.record_channels {
                self.samples.push(term.channel(self.premises));
            }
        }

        let residual = term.residual(self.premises);
        let complete = term.is_complete();
        SearchOutcome {
            policy: self.policy,
            budget: self.budget,
            expanded,
            term,
            residual,
            complete,
            stuck,
        }
    }

    /// The samples recorded by the last [`run`](Self::run), in order.
    ///
    /// With recording on, the length is `expanded + 1`: sample 0 is the initial
    /// root hole, and sample `k` is the state after `k` expansions. With recording
    /// off, the slice is empty.
    pub fn channel_series(&self) -> &[ChannelSample] {
        &self.samples
    }
}

/// Run the goal-directed search for `policy` with a declared `budget` of node
/// expansions.
///
/// The goal must be a Boolean proposition. The search is deterministic: the same
/// goal, premise set, policy and budget always produce the same outcome.
pub fn search(goal: &Term, premises: &[Premise], policy: Policy, budget: usize) -> SearchOutcome {
    Search::new(goal, premises, policy, budget).run()
}

#[derive(Clone, Debug)]
struct Candidate {
    path: HolePath,
    goal: Term,
    application: Application,
}

fn select(candidates: &[Candidate], holes: &[(HolePath, Term, Sort)], policy: Policy) -> Candidate {
    let hole_count = holes.len();
    let complexity: usize = holes.iter().map(|(_, goal, _)| term_size(goal)).sum();
    let chosen = match policy {
        Policy::GoalSize => candidates
            .iter()
            .min_by_key(|candidate| (Reverse(term_size(&candidate.goal)), candidate.path.clone())),
        Policy::Residual => candidates.iter().min_by_key(|candidate| {
            let holes_after = hole_count - 1 + candidate.application.children.len();
            let complexity_after = complexity - term_size(&candidate.goal)
                + candidate
                    .application
                    .children
                    .iter()
                    .map(term_size)
                    .sum::<usize>();
            (
                holes_after,
                complexity_after,
                Reverse(term_size(&candidate.goal)),
                candidate.path.clone(),
            )
        }),
    };
    chosen.expect("the candidate list is non-empty").clone()
}

/// Goals on the path from the root to the hole at `path`, the hole's own goal
/// included.
fn ancestor_goals(root: &PTerm, path: &[usize]) -> BTreeSet<String> {
    let mut goals = BTreeSet::new();
    let mut node = root;
    goals.insert(node.goal().render());
    for &index in path {
        node = child(node, index).expect("the path names a child");
        goals.insert(node.goal().render());
    }
    goals
}

fn child(node: &PTerm, index: usize) -> Option<&PTerm> {
    match (node, index) {
        (PTerm::Sym { premise, .. } | PTerm::Congr { premise, .. }, 0) => Some(premise),
        (PTerm::Trans { left, .. }, 0) => Some(left),
        (PTerm::Trans { right, .. }, 1) => Some(right),
        _ => None,
    }
}

fn expand_at(node: &mut PTerm, path: &[usize], application: &Application) {
    let Some((&index, rest)) = path.split_first() else {
        let goal = node.goal().clone();
        *node = application.node(goal);
        return;
    };
    let next = match (node, index) {
        (PTerm::Sym { premise, .. } | PTerm::Congr { premise, .. }, 0) => premise.as_mut(),
        (PTerm::Trans { left, .. }, 0) => left.as_mut(),
        (PTerm::Trans { right, .. }, 1) => right.as_mut(),
        _ => panic!("the hole path is inconsistent with the derivation"),
    };
    expand_at(next, rest, application);
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn term_size_counts_every_constructor() {
        let x = Term::var(8, "x").expect("variable");
        let y = Term::var(8, "y").expect("variable");
        let sum = Term::add(x.clone(), y.clone()).expect("same width");
        assert_eq!(term_size(&x), 1);
        assert_eq!(term_size(&sum), 3);
        assert_eq!(term_size(&Term::eq(sum, x).expect("same width")), 5);
    }

    #[test]
    fn partial_derivation_refuses_to_become_a_certificate() {
        let x = Term::var(8, "x").expect("variable");
        let y = Term::var(8, "y").expect("variable");
        let goal = Term::eq(x, y).expect("same width");
        let term = PTerm::hole(goal);
        assert!(!term.is_complete());
        assert!(matches!(
            term.to_certificate(&[]),
            Err(HolesError::Incomplete { holes: 1 })
        ));
    }

    #[test]
    fn unification_rejects_a_cyclic_binding() {
        let x = Term::var(8, "x").expect("variable");
        let y = Term::var(8, "y").expect("variable");
        let sum = Term::add(x.clone(), y).expect("same width");
        assert!(unify(&x, &x).is_some());
        assert!(unify(&x, &sum).is_none());
        assert!(unify(&x, &Term::var(64, "x").expect("variable")).is_none());
    }
}
