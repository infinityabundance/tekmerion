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

use crate::tools::derive::Step;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Bits per limb.  The limb base is `B = 2^LIMB_BITS`.
pub const LIMB_BITS: usize = 64;

/// A typed polynomial-difference obligation.
///
/// `difference` holds the terms of the difference the goal asks to be zero, in
/// order; `available_relations` holds the hypotheses usable to rewrite it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Polynomial {
    /// The terms of `lhs - rhs`, as readable atoms.
    pub difference: Vec<String>,
    /// The hypotheses (relations) available to close the difference.
    pub available_relations: Vec<String>,
    /// The instruction whose semantics introduced the difference.
    pub instruction: String,
    /// The register the difference is about, when it is about one.
    pub register: String,
    /// The positional weight (`j`, the limb index) the difference is at.
    pub weight: usize,
    /// The originating loop obligation (`init` / `back` / `exit`).
    pub obligation: String,
}

/// A typed carry/borrow dependency: the register written by one step and read
/// by the next iteration, together with the flag that guards it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryDependency {
    /// The instruction that produces the carry word.
    pub producer: String,
    /// The instruction that consumes the carry word on the next iteration.
    pub consumer: String,
    /// The flag register that conditions the carry, or `-` when unconditional.
    pub flag: String,
    /// The register holding the carried word.
    pub register: String,
    /// The limb boundary the carried word crosses.
    pub limb: usize,
    /// The originating loop obligation.
    pub obligation: String,
}

/// A typed range obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range {
    /// The expression whose range is asserted.
    pub expr: String,
    /// The upper bound.
    pub bound: String,
    /// The originating loop obligation.
    pub obligation: String,
}

/// A typed residual: what a decoded development leaves unresolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Residual {
    /// A polynomial difference between an accumulated value and a target.
    Polynomial(Polynomial),
    /// A carried word the naive invariant does not mention.
    Carry(CarryDependency),
    /// A range bound on a carried word.
    Range(Range),
    /// Anything the three typed forms do not yet cover.
    Other {
        /// A short kind tag.
        kind: String,
        /// The residual goal, verbatim where one exists.
        goal: String,
    },
}

impl Residual {
    /// A one-line description for the route log.
    pub fn describe(&self) -> String {
        match self {
            Residual::Polynomial(p) => format!(
                "polynomial difference={:?} relations={} instruction={} register={} weight={} obligation={}",
                p.difference,
                p.available_relations.join("; "),
                p.instruction,
                p.register,
                p.weight,
                p.obligation
            ),
            Residual::Carry(c) => format!(
                "carry producer={} consumer={} flag={} register={} limb={} obligation={}",
                c.producer, c.consumer, c.flag, c.register, c.limb, c.obligation
            ),
            Residual::Range(r) => format!(
                "range {} < {} obligation={}",
                r.expr, r.bound, r.obligation
            ),
            Residual::Other { kind, goal } => format!("{kind}: {goal}"),
        }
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
        recurrences.push((j, if add {
            add_recurrence(j, p.has_a, p.has_b)
        } else {
            sub_recurrence(j, p.has_a, p.has_b)
        }));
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
        let mut only: Vec<PhaseOperands> =
            phases.iter().filter(|p| p.has_a || p.has_b).cloned().collect();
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
                state.equations.push(format!("{d} = {}", describe_sym(&val)));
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
                state.equations.push(format!("{d} = {}", describe_sym(&val)));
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
                state.equations.push(format!("{d} = {}", describe_sym(&val)));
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
                state.equations.push(format!("{d} = {}", describe_sym(&val)));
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
                    state.equations.push(format!("{d} = {}", describe_sym(&val)));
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
    Left {
        carry_in: String,
        carry_out: String,
    },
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
                processed: "high limbs n-1..n-i (counter descending); remainder carried to limb i-1"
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
        CarryForm::HighPart => format!(
            "val(read {reg} t) DIV 2 EXP (64 - {count} MOD 64)"
        ),
        CarryForm::RawLimb => format!("val(read {reg} t) MOD 2 EXP ({count} MOD 64)"),
        CarryForm::LowPart => format!(
            "val(read {reg} t) DIV 2 EXP (64 - {count} MOD 64)"
        ),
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
            residual: Residual::Polynomial(Polynomial {
                difference: vec![format!("2 EXP (s) * lowdigits {} k", input.src_value)],
                available_relations: vec!["the decoded body writes the destination".to_string()],
                instruction: input.producer.clone(),
                register: input.carry_reg.to_string(),
                weight: k,
                obligation: "back".to_string(),
            }),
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

    let residual = Residual::Carry(CarryDependency {
        producer: input.producer.clone(),
        consumer: input.consumer.clone(),
        flag: input.flag.clone(),
        register: input.carry_reg.to_string(),
        limb: k,
        obligation: "back".to_string(),
    });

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

/// Feed a captured residual back into discovery and propose a refinement.
///
/// This is the link the closed loop uses: the residual text says which
/// destination/limb relation is unproved, and discovery proposes the candidate
/// that consumes the surviving boundary.  Returns `None` when the residual does
/// not name a destination/limb relation or discovery finds no boundary — which
/// is the correct behaviour for an unrelated obligation.
///
pub fn refine_from_residual(input: &ShiftInput, residual: &str) -> Option<String> {
    let names_destination = residual.contains("lowdigits")
        || residual.contains("bignum_from_memory")
        || residual.contains("highdigits");
    if !names_destination {
        return None;
    }
    let discovery = discover_shift(input).ok()?;
    if discovery.discovered {
        Some(discovery.invariant)
    } else {
        None
    }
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
            assert!(sum.terms.iter().any(|t| t.atom == format!("2^s*a@{j}")
                && t.weight == j
                && t.coeff == -1));
        }
        // No cross terms: nothing other than z, shifted source and carry.
        for t in &sum.terms {
            assert!(
                t.atom.starts_with("z@") || t.atom.starts_with("2^s*a@") || t.atom.starts_with("c@"),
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
        assert!(rec.iter().any(|(a, w, c)| a == "2^s*z@1" && *w == 1 && *c == 1));
        assert!(rec.iter().any(|(a, w, c)| a == "a@1" && *w == 1 && *c == -1));
        assert!(rec.iter().any(|(a, w, c)| a == "r@1" && *w == 1 && *c == 1));
        assert!(rec.iter().any(|(a, w, c)| a == "r@2" && *w == 2 && *c == -1));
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
        assert!(!base.invariant.contains("val(read X7 t)"), "{}", base.invariant);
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
        assert!(matches!(d.residual, Residual::Carry(_)));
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
        assert!(d.relation.contains("bignum_from_memory (z,k) t"), "{}", d.relation);
        assert!(d.relation.contains("2 EXP (64 * k)"), "{}", d.relation);
        assert!(d.invariant.contains("val(read X7 t) DIV 2 EXP (64 - p MOD 64)"));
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
                    // The captured residual from the ablated candidate: the
                    // post-state destination relation the naive invariant leaves
                    // open (see xcii62 receipt §1).
                    Err("1 [`a < 2 EXP (64 * n)`]\n\
                         2 EXP (c MOD 64) * lowdigits a (i + 1) = \
                         bignum_from_memory (z,i + 1) s"
                        .to_string())
                } else {
                    Ok(())
                }
            }
        }

        let body = arm_shl_body(true);
        let input = shl_input("arm", &body);
        let mut prover = ShiftProver;
        let trajectory = run_loop(
            &mut prover,
            Candidate::new("naive", "naive-tactic"),
            3,
            |residual, _| {
                refine_from_residual(&input, residual)
                    .map(|invariant| Candidate::new("carry", &invariant))
            },
        );
        assert_eq!(trajectory.records.len(), 2);
        assert_eq!(trajectory.records[0].outcome, Outcome::Failed);
        assert!(trajectory.records[0].residual.contains("lowdigits a (i + 1)"));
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
                PhaseOperands { has_a: true, has_b: true },
                PhaseOperands { has_a: true, has_b: true },
                PhaseOperands { has_a: true, has_b: true },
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
                PhaseOperands { has_a: true, has_b: true },
                PhaseOperands { has_a: true, has_b: true },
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
                PhaseOperands { has_a: true, has_b: true },
                PhaseOperands { has_a: true, has_b: false },
                PhaseOperands { has_a: false, has_b: false },
            ],
        );
        assert_eq!(d.relation, "A_3 + B_3 + c_0 = Z_3 + B^3 c_3");
        assert_eq!(d.initial, "+c@0");
        assert!(d.per_iteration.contains("j=1:"), "{}", d.per_iteration);
        assert!(d.per_iteration.contains("j=2:"), "{}", d.per_iteration);
        // The pad limb has no a/b terms at all.
        let pad = d.per_iteration.split("; ").find(|p| p.starts_with("j=2:")).unwrap();
        assert!(!pad.contains("a@"), "{pad}");
        assert!(!pad.contains("b@"), "{pad}");
    }

    #[test]
    fn branches_are_split_into_paths() {
        // The two unequal-length branches (`a,b` then `a`; `a,b` then `b`)
        // followed by the shared zero-fill pad must telescope as two separate
        // paths, not one mixed five-limb chain.
        let phases = [
            PhaseOperands { has_a: true, has_b: true },
            PhaseOperands { has_a: true, has_b: false },
            PhaseOperands { has_a: true, has_b: true },
            PhaseOperands { has_a: false, has_b: true },
            PhaseOperands { has_a: false, has_b: false },
        ];
        let paths = split_arith_paths(&phases);
        assert_eq!(paths.len(), 2);
        assert_eq!(paths[0].len(), 3); // both, a-tail, pad
        assert_eq!(paths[1].len(), 3); // both, b-tail, pad
        let ds = discover_arith_paths("add", &phases);
        assert_eq!(ds.len(), 2);
        assert!(ds.iter().all(|d| d.relation == "A_3 + B_3 + c_0 = Z_3 + B^3 c_3"));
        assert!(ds.iter().all(|d| d.initial == "+c@0"));
    }
}
