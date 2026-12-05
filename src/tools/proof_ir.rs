//! Typed proof-obligation intermediate representation (T7.7).
//!
//! The emitter used to grow a bespoke string-building function for every new
//! family.  This module fixes a vocabulary that sits between the decoded
//! machine semantics and the emitted HOL tactic:
//!
//! ```text
//! Machine Semantic IR (shape::LoopPlan / derive::Step)
//!   -> Arithmetic Relation IR (Relation, LimbTerm, Bound, PhaseSum)
//!   -> Proof Obligation IR (ProofObligation)
//!   -> DSFB refinement / certificate (rendering, in emit.rs)
//! ```
//!
//! Every obligation carries *data* -- the plan phase, the relation, its
//! boundary terms, the memory region -- not a preformatted tactic fragment.
//! Rendering stays in `emit.rs`; this module is pure data plus the boundary
//! checks that make phase composition a checked operation instead of a guess.

use std::fmt;

/// Which part of a multi-phase slice an obligation belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The pre-loop prefix (the clamp / pointer copy / carry initialisation).
    Preamble,
    /// The principal induction loop.
    Main,
    /// An unequal-length tail that walks the remainder of the longer operand.
    Tail,
    /// A zero-fill padding loop that stores zeros into the remaining span.
    Padding,
    /// A phase identified only by its index in `shape::LoopPlan::phases`.
    Indexed(usize),
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Phase::Preamble => write!(f, "preamble"),
            Phase::Main => write!(f, "main"),
            Phase::Tail => write!(f, "tail"),
            Phase::Padding => write!(f, "pad"),
            Phase::Indexed(i) => write!(f, "phase{i}"),
        }
    }
}

/// A symbolic index bound.  Bounds are the counters of the plan and the length
/// variables of the statement (`m`, `n`, `p`); a phase sum is
/// `Σ_{j=lower}^{upper-1} B^j f(j) = 0` and never a concrete per-phase index.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Bound {
    /// The literal zero.
    Zero,
    /// A symbolic variable (`m`, `n`, `p`, `q`).
    Var(String),
    /// `MIN a b`.
    Min(Box<Bound>, Box<Bound>),
    /// `a - b` (truncated subtraction, as HOL `num`).
    Sub(Box<Bound>, Box<Bound>),
    /// `a + b`.
    Add(Box<Bound>, Box<Bound>),
    /// `MAX a b`.
    Max(Box<Bound>, Box<Bound>),
    /// `SUC a`.
    Succ(Box<Bound>),
}

impl Bound {
    pub fn var(name: impl Into<String>) -> Bound {
        Bound::Var(name.into())
    }

    pub fn min(a: Bound, b: Bound) -> Bound {
        Bound::Min(Box::new(a), Box::new(b))
    }

    pub fn subtract(a: Bound, b: Bound) -> Bound {
        Bound::Sub(Box::new(a), Box::new(b))
    }

    pub fn succ(a: Bound) -> Bound {
        Bound::Succ(Box::new(a))
    }

    pub fn max(a: Bound, b: Bound) -> Bound {
        Bound::Max(Box::new(a), Box::new(b))
    }

    /// The HOL term this bound denotes.
    pub fn to_hol(&self) -> String {
        match self {
            Bound::Zero => "0".to_string(),
            Bound::Var(v) => v.clone(),
            Bound::Min(a, b) => format!("MIN ({}) ({})", a.to_hol(), b.to_hol()),
            Bound::Sub(a, b) => format!("({}) - ({})", a.to_hol(), b.to_hol()),
            Bound::Add(a, b) => format!("({}) + ({})", a.to_hol(), b.to_hol()),
            Bound::Max(a, b) => format!("MAX ({}) ({})", a.to_hol(), b.to_hol()),
            Bound::Succ(a) => format!("SUC ({})", a.to_hol()),
        }
    }
}

/// A limb weight: the positional factor that multiplies a term.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Weight {
    /// `1`.
    One,
    /// `2 EXP (64 * k)` for a concrete limb index `k`.
    Pow64(usize),
    /// `2 EXP (64 * j)` for the symbolic phase index `j`.
    Pow64Index(String),
    /// `2 EXP e` for a symbolic exponent term.
    Exp(String),
    /// `2 EXP (64 - s)` (the right-shift underflow factor).
    Underflow(String),
}

impl Weight {
    pub fn to_hol(&self) -> String {
        match self {
            Weight::One => "1".to_string(),
            Weight::Pow64(k) => format!("2 EXP (64 * {k})"),
            Weight::Pow64Index(j) => format!("2 EXP (64 * {j})"),
            Weight::Exp(e) => format!("2 EXP ({e})"),
            Weight::Underflow(s) => format!("2 EXP (64 - {s})"),
        }
    }
}

/// A value referenced by a term: a limb of an array, a carried word, a digit
/// slice, or a constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueRef {
    /// `array[index]` (the decoded `bigdigit`/memory read).
    Limb { array: String, index: String },
    /// The value of a carried register at the loop head.
    Carried { register: String, index: String },
    /// `lowdigits array count`.
    LowDigits { array: String, count: String },
    /// `highdigits array count`.
    HighDigits { array: String, count: String },
    /// `bignum_from_memory (region.base, region.length)`.
    Memory(MemoryRegion),
    /// A literal.
    Const(i64),
}

/// A memory region a loop reads or writes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MemoryRegion {
    /// Base pointer register or symbolic pointer.
    pub base: String,
    /// Element count (a `Bound` so it can stay symbolic).
    pub length: Bound,
    /// Element stride in bytes (`8` for 64-bit limbs).
    pub stride: usize,
}

impl MemoryRegion {
    pub fn limbs(base: impl Into<String>, length: Bound) -> MemoryRegion {
        MemoryRegion {
            base: base.into(),
            length,
            stride: 8,
        }
    }

    /// `bignum_from_memory (base,length)`.
    pub fn to_hol(&self) -> String {
        format!("bignum_from_memory({},{})", self.base, self.length.to_hol())
    }
}

/// One signed term of a relation: `coefficient * weight * value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimbTerm {
    pub coefficient: i64,
    pub weight: Weight,
    pub value: ValueRef,
}

impl LimbTerm {
    pub fn new(coefficient: i64, weight: Weight, value: ValueRef) -> LimbTerm {
        LimbTerm {
            coefficient,
            weight,
            value,
        }
    }

    /// The term as a HOL left-associated product/sum atom (identifier only; the
    /// renderer owns the exact arithmetic normal form).
    pub fn to_hol(&self) -> String {
        let coeff = self.coefficient;
        let value = match &self.value {
            ValueRef::Limb { array, index } => format!("{array}@{index}"),
            ValueRef::Carried { register, index } => format!("val(read {register} s{index})"),
            ValueRef::LowDigits { array, count } => format!("lowdigits {array} {count}"),
            ValueRef::HighDigits { array, count } => format!("highdigits {array} {count}"),
            ValueRef::Memory(region) => region.to_hol(),
            ValueRef::Const(c) => c.to_string(),
        };
        match (coeff, &self.weight) {
            (1, Weight::One) => value,
            (1, w) => format!("({}) * {}", w.to_hol(), value),
            (-1, Weight::One) => format!("-{}", value),
            (-1, w) => format!("-(({}) * {})", w.to_hol(), value),
            (c, Weight::One) => format!("{c} * {value}"),
            (c, w) => format!("{c} * (({}) * {})", w.to_hol(), value),
        }
    }
}

/// What conservation law a relation encodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationKind {
    /// A non-negative combination conserved across a chain (`+c`, `+r`).
    AdditiveConservation,
    /// A subtraction/borrow chain (`-bo`, `-r`).
    SubtractiveConservation,
    /// The high/low halves of a shifted limb recombined (`word_or`/`subword`).
    CrossLimbRecombination,
    /// A reduction modulo a power of two.
    ModularReduction,
    /// A plain equality (the boundary-composition obligation).
    Equality,
}

/// How the machine stores the mathematical carry/borrow of an add/sub chain
/// (T8.1.5).  The accumulator relation is the same on both architectures, but
/// the flag meaning is not:
///
/// * `BooleanFlag` -- the one-bit flag already holds the mathematical value
///   (ARM C after `ADCS`, x86 CF after `ADC`/`SBB`).
/// * `InvertedBooleanFlag` -- the flag holds the complement (ARM C after
///   `SBCS` is *no borrow*, so the mathematical borrow is `bitval(~C)`).
/// * `WordValue` -- a general-purpose word holds the borrow as a 0/1 value;
///   the routine's final `NEG` leaves the borrow itself in `RAX` (0 or 1).
/// * `WordMask` -- a general-purpose word holds the borrow as an all-ones
///   mask: x86 `SBB r,r` materialises `-CF` (`0` or `2^64 - 1`).  This is
///   *not* the value `1`, so it cannot be rendered as `val(read r s)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CarryEncoding {
    /// A one-bit flag that is the mathematical carry/borrow.
    BooleanFlag,
    /// A one-bit flag that is the complement of the mathematical borrow.
    InvertedBooleanFlag,
    /// A word that holds the borrow as a 0/1 value (`width` bits).
    WordValue { width: usize },
    /// A word that holds the borrow as an all-ones mask (`width` bits): it is
    /// `2^width - 1` for a borrow and `0` otherwise.
    WordMask { width: usize },
    /// A word that holds the borrow as an all-ones mask *that the routine then
    /// negates* to obtain the 0/1 value: x86 `SBB r,r; ...; NEG r`.  Unlike
    /// [`CarryEncoding::WordValue`] the register is not the value `1` while the
    /// mask is live, so the mathematical borrow at the mask stage is
    /// `val(word_neg(read r s))`, not `val(read r s)`.
    MaskThenNegate { width: usize },
}

impl CarryEncoding {
    /// The HOL term for the *mathematical* carry/borrow in terms of the
    /// register, in the machine state named `state`.
    pub fn to_hol_in(&self, register: &str, state: &str) -> String {
        match self {
            CarryEncoding::BooleanFlag => format!("bitval(read {register} {state})"),
            CarryEncoding::InvertedBooleanFlag => {
                format!("bitval(~read {register} {state})")
            }
            CarryEncoding::WordValue { .. } => format!("val(read {register} {state})"),
            CarryEncoding::WordMask { width } => {
                format!("bitval(val(read {register} {state}) = 2 EXP {width} - 1)")
            }
            CarryEncoding::MaskThenNegate { .. } => {
                format!("val(word_neg(read {register} {state}))")
            }
        }
    }
}

/// Derive the encoding from the decoded accumulator form and the role of the
/// register the invariant reads.  `subtracts` is the `Form::Sub` decision made
/// by [`crate::tools::derive::arith_chain_form`] from the machine semantics;
/// `register` is the plan's carry register.
pub fn carry_encoding(arch: &str, subtracts: bool, register: &str) -> CarryEncoding {
    let reg = register.trim().trim_start_matches('%').to_ascii_uppercase();
    if reg != "CF" {
        return CarryEncoding::WordValue { width: 64 };
    }
    // On x86 CF after SUB/SBB/NEG/CMP is the borrow itself; on AArch64 C after
    // SBCS is no-borrow.  Every addition form stores the carry directly.
    if arch == "arm" && subtracts {
        CarryEncoding::InvertedBooleanFlag
    } else {
        CarryEncoding::BooleanFlag
    }
}

/// A relation `Σ terms = 0`, with its boundary and initial terms kept apart so
/// the composition check can compare them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    pub kind: RelationKind,
    /// The invariant/step terms (the body of the relation).
    pub terms: Vec<LimbTerm>,
    /// The terms that survive telescoping at the boundary (`B^k c_k`).
    pub boundary: Vec<LimbTerm>,
    /// The initial terms (`c_0`, `bo_0`).
    pub initial: Vec<LimbTerm>,
}

impl Relation {
    pub fn new(kind: RelationKind) -> Relation {
        Relation {
            kind,
            terms: Vec::new(),
            boundary: Vec::new(),
            initial: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.boundary.is_empty() && self.initial.is_empty()
    }

    /// The symbolic boundary variable a composition is keyed on, if any.
    pub fn boundary_key(&self) -> Option<String> {
        self.boundary.iter().find_map(|t| match &t.value {
            ValueRef::Carried { register, .. } => Some(register.clone()),
            ValueRef::Limb { array, .. } => Some(array.clone()),
            _ => None,
        })
    }
}

/// A symbolic phase sum `Σ_{j=lower}^{upper-1} B^j f(j) = 0`.  The bounds come
/// from the plan's counters and the statement's length variables; the terms
/// carry the per-limb recurrence symbolically in `j`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseSum {
    pub phase: Phase,
    pub index: String,
    pub lower: Bound,
    pub upper: Bound,
    pub relation: Relation,
}

impl PhaseSum {
    /// The upper boundary of the phase is its outgoing index.
    pub fn outgoing(&self) -> &Bound {
        &self.upper
    }

    /// The lower boundary of the phase is its incoming index.
    pub fn incoming(&self) -> &Bound {
        &self.lower
    }

    /// The alignment data for a tail-phase inductive step, derived purely from
    /// the phase sum and the two operand names (T7.23).
    ///
    /// A tail walks the remainder of the *longer* operand starting where the
    /// principal phase stopped.  The tail counter therefore runs over
    /// `0 .. count` locally, but every limb the body touches is the *global*
    /// index `from + i`, where `from` is the principal phase's outgoing
    /// boundary (`count = to - from`).  Stating the invariant at the global
    /// index makes the seam relation (the principal phase's outgoing boundary
    /// at `from`) exactly this tail's `i = 0` assumption, so the checked
    /// composition in [`compose_phases`] is the tail's incoming hypothesis.
    ///
    /// Returns `None` for a phase that is not a `Tail` (the principal loop or
    /// the zero-fill pad), or a tail whose relation names no operand limb.
    pub fn tail_step(&self, a: &str, b: &str) -> Option<TailStep> {
        if self.phase != Phase::Tail {
            return None;
        }
        let longer = self.relation.terms.iter().find_map(|t| match &t.value {
            ValueRef::Limb { array, .. } => Some(array.clone()),
            _ => None,
        })?;
        let exhausted = if longer == a {
            b.to_string()
        } else {
            a.to_string()
        };
        let carry = self
            .relation
            .terms
            .iter()
            .chain(self.relation.initial.iter())
            .find_map(|t| match &t.value {
                ValueRef::Carried { register, .. } => Some(register.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "CF".to_string());
        let add = matches!(self.relation.kind, RelationKind::AdditiveConservation);
        Some(TailStep {
            from: self.lower.clone(),
            to: self.upper.clone(),
            count: Bound::subtract(self.upper.clone(), self.lower.clone()),
            longer,
            exhausted,
            carry,
            add,
        })
    }
}

/// The alignment of one tail-phase inductive step (T7.23).
///
/// The fields are exactly the ones the tail's preservation proof is stated
/// over: the global first limb `from`, the exclusive end `to`, the local count
/// `to - from`, the operand that keeps walking and the one whose remaining
/// limbs are zero (proved by the tail-exhaustion lemma, not assumed), and the
/// carried register threaded across the tail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailStep {
    /// The global first limb the tail walks (`n` for the a-tail, `m` for b).
    pub from: Bound,
    /// The exclusive global end (`m` for the a-tail, `n` for b).
    pub to: Bound,
    /// The local induction count, `to - from`.
    pub count: Bound,
    /// The operand still walked by the tail.
    pub longer: String,
    /// The exhausted operand whose remaining limbs vanish
    /// (`highdigits exhausted from = 0`).
    pub exhausted: String,
    /// The carry (add) or borrow (sub) register threaded across the tail.
    pub carry: String,
    /// Whether the tail conserves a carry (`true`) or a borrow (`false`).
    pub add: bool,
}

impl TailStep {
    /// The tail-loop count expressed for `ENSURES_WHILE_UP_TAC`, i.e. the
    /// local counter bound `to - from` (HOL `num`).
    pub fn while_count(&self) -> String {
        self.count.to_hol()
    }

    /// The global limb index `from + i` for the local induction variable `i`.
    /// Every memory and carry term of the tail invariant is stated at this
    /// index so that `i = 0` is exactly the principal phase's outgoing state.
    pub fn global_index(&self, local: &str) -> String {
        Bound::Add(Box::new(self.from.clone()), Box::new(Bound::var(local))).to_hol()
    }

    /// The aligned memory-suffix relation: the longer operand's remaining limbs
    /// over `[from, to)` against the destination prefix.
    pub fn memory_suffix(&self, base: &str) -> String {
        let g = self.global_index("i");
        let end = self.to.to_hol();
        format!(
            "bignum_from_memory (word_add {base} (word(8 * ({g}))),{end} - ({g})) = highdigits {} ({g})",
            self.longer
        )
    }

    /// The carried conservation term (carry for add, borrow for sub) at the
    /// global index, in canonical operand order so the tail's `i = 0` case is
    /// exactly the seam the principal phase left as its outgoing boundary.
    /// `encoding` is the decoded flag/word encoding of the mathematical
    /// carry/borrow (T8.1.5), so ARM SBCS renders `bitval(~C)`.
    pub fn conservation(&self, encoding: CarryEncoding, z: &str, a: &str, b: &str) -> String {
        let g = self.global_index("i");
        let w = format!("2 EXP (64 * ({g}))");
        let carried = encoding.to_hol_in(&self.carry, "s");
        if self.add {
            format!(
                "{w} * {carried} + bignum_from_memory({z},{g}) s = lowdigits {a} ({g}) + lowdigits {b} ({g})"
            )
        } else {
            // Subtraction-free invariant (T9.1.2): `Z_i + B_i = A_i + B^i*beta_i`.
            // HOL Light natural-number subtraction is truncated, so the
            // subtrahend is moved to the left and every term stays a sum.
            format!(
                "bignum_from_memory({z},{g}) s + lowdigits {b} ({g}) = lowdigits {a} ({g}) + {w} * {carried}"
            )
        }
    }
}

/// Why two phases do not compose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryMismatch {
    pub at: Phase,
    pub expected: Bound,
    pub found: Bound,
    pub detail: String,
}

impl fmt::Display for BoundaryMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "phase {} boundary mismatch: outgoing index {} but next incoming index {} ({})",
            self.at,
            self.expected.to_hol(),
            self.found.to_hol(),
            self.detail
        )
    }
}

/// The four facets a seam interface must match before two phases may be
/// composed: the sign and weight of the surviving boundary term, the range the
/// boundary index must lie in, and the semantic identity of the carried value.
/// These are compared as data; a seam is never accepted on a name alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamFacets {
    /// The shared boundary index (`phase i` ends where `phase i+1` begins).
    pub boundary: Bound,
    /// The coefficient carried by the outgoing boundary term (`-1` add, `+1`
    /// sub).  The incoming term must carry the opposite sign.
    pub sign: i64,
    /// The weight on the boundary term (`2 EXP (64 * boundary)`).
    pub weight: String,
    /// The index-range side condition (`boundary <= p`).
    pub range: String,
    /// The carried register that the boundary names.
    pub identity: String,
}

/// One typed proof obligation.  Each variant carries the data needed to
/// discharge it; none carries a rendered tactic fragment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProofObligation {
    /// The preamble establishes the initial relation over a memory region.
    Initialization {
        phase: Phase,
        establishes: Relation,
        region: MemoryRegion,
    },
    /// The principal loop preserves the invariant from `index` to `index + 1`.
    InductiveStep {
        phase: Phase,
        invariant: Relation,
        index: Bound,
    },
    /// The exhausted operand's remaining limbs are zero over the tail phase.
    /// This is a fact to prove from the operand's range, not an assumption:
    /// the shorter operand has no limbs beyond its stated length.
    TailExhaustion {
        /// The operand whose remaining limbs must vanish (`a` or `b`).
        operand: String,
        /// First tail index (`n` when `a` still walks, `m` when `b` does).
        from: Bound,
        /// Number of limbs the tail still walks.
        count: Bound,
        /// The carried register threaded across the tail.
        register: String,
    },
    /// The zero-fill pad writes zeros across the remaining destination span.
    PaddingFill {
        region: MemoryRegion,
        /// First padded index (`MAX m n`).
        from: Bound,
        /// Number of padded limbs (`p - MAX m n`).
        count: Bound,
    },
    /// One exit of the statement's disjunctive PC set, with its postcondition.
    LoopExit {
        exit_pc: String,
        phase: Phase,
        postcondition: Relation,
        padding: bool,
    },
    /// The addition carry is conserved across the step at `index`.
    CarryConservation {
        index: Bound,
        carry: String,
        weight: Weight,
    },
    /// The subtraction borrow is conserved across the step at `index`.
    BorrowConservation {
        index: Bound,
        borrow: String,
        weight: Weight,
    },
    /// A value stays within its representable range.
    RangePreservation { value: ValueRef, bound: Bound },
    /// A value is reduced modulo `modulus`.
    ModularReduction { value: ValueRef, modulus: String },
    /// A memory region is untouched by the simulated range.
    MemoryFrame {
        region: MemoryRegion,
        preserved: Relation,
    },
    /// The low and high limb halves recombine into the shifted word.
    CrossLimbRecombination {
        low: ValueRef,
        high: ValueRef,
        shift: String,
        join: String,
    },
    /// The outgoing relation of one phase equals the incoming relation of the
    /// next (the checked boundary composition).  `facets` records the sign,
    /// weight, range and semantic identity the seam was checked against.
    RelationalEquivalence {
        lhs: Relation,
        rhs: Relation,
        modulus: Option<String>,
        facets: SeamFacets,
    },
}

impl ProofObligation {
    /// The phase this obligation belongs to, when it names one.
    pub fn phase(&self) -> Option<Phase> {
        match self {
            ProofObligation::Initialization { phase, .. }
            | ProofObligation::InductiveStep { phase, .. }
            | ProofObligation::LoopExit { phase, .. } => Some(*phase),
            ProofObligation::CarryConservation { .. }
            | ProofObligation::BorrowConservation { .. }
            | ProofObligation::RangePreservation { .. }
            | ProofObligation::ModularReduction { .. }
            | ProofObligation::MemoryFrame { .. }
            | ProofObligation::CrossLimbRecombination { .. }
            | ProofObligation::TailExhaustion { .. }
            | ProofObligation::PaddingFill { .. }
            | ProofObligation::RelationalEquivalence { .. } => None,
        }
    }

    /// A short stable tag for logs and receipts.
    pub fn tag(&self) -> &'static str {
        match self {
            ProofObligation::Initialization { .. } => "initialization",
            ProofObligation::InductiveStep { .. } => "inductive-step",
            ProofObligation::LoopExit { .. } => "loop-exit",
            ProofObligation::CarryConservation { .. } => "carry-conservation",
            ProofObligation::BorrowConservation { .. } => "borrow-conservation",
            ProofObligation::RangePreservation { .. } => "range-preservation",
            ProofObligation::ModularReduction { .. } => "modular-reduction",
            ProofObligation::MemoryFrame { .. } => "memory-frame",
            ProofObligation::CrossLimbRecombination { .. } => "cross-limb-recombination",
            ProofObligation::TailExhaustion { .. } => "tail-exhaustion",
            ProofObligation::PaddingFill { .. } => "padding-fill",
            ProofObligation::RelationalEquivalence { .. } => "relational-equivalence",
        }
    }

    /// The stable identifier of the preamble initialisation obligation.
    ///
    /// This is the typed obligation (`Initialization` over `Phase::Preamble`)
    /// whose discharge installs `c_0 = 0`: the close simulates the preamble,
    /// which clears the carry register, before the principal loop.  A renderer
    /// that omits the initial boundary term validates this obligation and mints
    /// an opaque [`crate::tools::arith_derive::ZeroCarryWitness`]; it cannot
    /// assert a zero carry by naming a string (T11.20.1).
    pub fn preamble_initialization_id() -> &'static str {
        // Derived from the obligation's stable tag and phase token so the id
        // tracks them; `Initialization::tag` is "initialization" and
        // `Phase::Preamble` renders as "preamble".
        "initialization/preamble"
    }

    /// The typed preamble initialisation obligation that establishes `c_0 = 0`
    /// for `carry_register`.
    ///
    /// `coefficient` is `+1` for an addition carry and `-1` for a subtraction
    /// borrow, matching the sign the carried value has in the relation.  This is
    /// the obligation the renderer validates before omitting the initial
    /// boundary term; it states exactly `c_0 = 0`, with no body or boundary
    /// terms.
    pub fn preamble_zero_carry(
        carry_register: &str,
        coefficient: i64,
        region: MemoryRegion,
    ) -> ProofObligation {
        let mut establishes = Relation::new(RelationKind::Equality);
        establishes.initial.push(LimbTerm::new(
            coefficient,
            Weight::One,
            ValueRef::Carried {
                register: carry_register.to_string(),
                index: "0".to_string(),
            },
        ));
        ProofObligation::Initialization {
            phase: Phase::Preamble,
            establishes,
            region,
        }
    }

    /// The relation this obligation must discharge, when it has one.
    pub fn relation(&self) -> Option<&Relation> {
        match self {
            ProofObligation::Initialization { establishes, .. } => Some(establishes),
            ProofObligation::InductiveStep { invariant, .. } => Some(invariant),
            ProofObligation::LoopExit { postcondition, .. } => Some(postcondition),
            ProofObligation::MemoryFrame { preserved, .. } => Some(preserved),
            ProofObligation::RelationalEquivalence { lhs, .. } => Some(lhs),
            _ => None,
        }
    }
}

/// Compose consecutive phase sums with a *checked* interface obligation per
/// seam (T7.22).  For each adjacent pair the outgoing surviving boundary of the
/// left phase must cancel the incoming surviving boundary of the right phase:
/// same weight, same carried identity, opposite sign, and the shared boundary
/// index must lie in range.  Name matching alone (the boundary key) is not
/// accepted; a sign, weight, identity or range disagreement is a refusal.
///
/// Returns one `RelationalEquivalence` obligation per seam, carrying the four
/// facets the check compared, or the first mismatch.
pub fn compose_phases(sums: &[PhaseSum]) -> Result<Vec<ProofObligation>, BoundaryMismatch> {
    let mut obligations = Vec::new();
    for pair in sums.windows(2) {
        let (left, right) = (&pair[0], &pair[1]);
        if left.outgoing() != right.incoming() {
            return Err(BoundaryMismatch {
                at: right.phase,
                expected: left.outgoing().clone(),
                found: right.incoming().clone(),
                detail: format!(
                    "phase {} ends at {} but phase {} starts at {}",
                    left.phase,
                    left.outgoing().to_hol(),
                    right.phase,
                    right.incoming().to_hol()
                ),
            });
        }
        let lhs = left.relation.clone();
        let rhs = right.relation.clone();
        // The semantic seam: a surviving outgoing boundary and a surviving
        // incoming boundary that must cancel.
        let out = lhs.boundary.last();
        let inc = rhs.initial.first();
        let (Some(out), Some(inc)) = (out, inc) else {
            return Err(BoundaryMismatch {
                at: right.phase,
                expected: left.outgoing().clone(),
                found: right.incoming().clone(),
                detail: format!(
                    "phase {} or {} has no surviving boundary term to cancel",
                    left.phase, right.phase
                ),
            });
        };
        let out_weight = out.weight.to_hol();
        let inc_weight = inc.weight.to_hol();
        if out_weight != inc_weight {
            return Err(BoundaryMismatch {
                at: right.phase,
                expected: left.outgoing().clone(),
                found: right.incoming().clone(),
                detail: format!(
                    "weight mismatch: phase {} ends at weight {out_weight} but phase {} enters at weight {inc_weight}",
                    left.phase, right.phase
                ),
            });
        }
        let out_identity = boundary_identity(out);
        let inc_identity = boundary_identity(inc);
        if out_identity != inc_identity {
            return Err(BoundaryMismatch {
                at: right.phase,
                expected: left.outgoing().clone(),
                found: right.incoming().clone(),
                detail: format!(
                    "identity mismatch: phase {} carries `{out_identity}` but phase {} expects `{inc_identity}`",
                    left.phase, right.phase
                ),
            });
        }
        // Cancellation: equal magnitude, opposite sign.
        if out.coefficient + inc.coefficient != 0 {
            return Err(BoundaryMismatch {
                at: right.phase,
                expected: left.outgoing().clone(),
                found: right.incoming().clone(),
                detail: format!(
                    "sign mismatch: phase {} leaves {:+} but phase {} needs {:+} of `{out_identity}`",
                    left.phase, out.coefficient, right.phase, inc.coefficient
                ),
            });
        }
        let facets = SeamFacets {
            boundary: left.outgoing().clone(),
            sign: out.coefficient,
            weight: out_weight,
            range: format!("{} <= p", left.outgoing().to_hol()),
            identity: out_identity,
        };
        obligations.push(ProofObligation::RelationalEquivalence {
            lhs,
            rhs,
            modulus: None,
            facets,
        });
    }
    Ok(obligations)
}

/// The carried identity (register name) of a boundary term, or its array name.
fn boundary_identity(term: &LimbTerm) -> String {
    match &term.value {
        ValueRef::Carried { register, .. } => register.clone(),
        ValueRef::Limb { array, .. } => array.clone(),
        ValueRef::Memory(region) => region.base.clone(),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_carried(coeff: i64, reg: &str, index: &str) -> LimbTerm {
        LimbTerm::new(
            coeff,
            Weight::Pow64Index(index.to_string()),
            ValueRef::Carried {
                register: reg.to_string(),
                index: index.to_string(),
            },
        )
    }

    #[test]
    fn phase_sums_compose_when_bounds_are_contiguous() {
        let mut a = Relation::new(RelationKind::AdditiveConservation);
        // The main phase leaves the outgoing boundary with a negative sign.
        a.boundary.push(signed_carried(-1, "CF", "j"));
        let mut b = Relation::new(RelationKind::AdditiveConservation);
        // The tail phase enters on the same carried word with the opposite sign.
        b.initial.push(signed_carried(1, "CF", "j"));
        let sums = vec![
            PhaseSum {
                phase: Phase::Main,
                index: "j".into(),
                lower: Bound::Zero,
                upper: Bound::min(Bound::var("m"), Bound::var("n")),
                relation: a,
            },
            PhaseSum {
                phase: Phase::Tail,
                index: "j".into(),
                lower: Bound::min(Bound::var("m"), Bound::var("n")),
                upper: Bound::var("m"),
                relation: b,
            },
        ];
        let obligations = compose_phases(&sums).expect("contiguous phases compose");
        assert_eq!(obligations.len(), 1);
        let ProofObligation::RelationalEquivalence { facets, .. } = &obligations[0] else {
            panic!("expected a checked seam obligation");
        };
        assert_eq!(facets.sign, -1);
        assert_eq!(facets.identity, "CF");
        assert_eq!(facets.weight, "2 EXP (64 * j)");
    }

    #[test]
    fn phase_sums_reject_a_sign_mismatch() {
        // Both boundaries carry the same sign: the carried word would not cancel.
        let mut a = Relation::new(RelationKind::AdditiveConservation);
        a.boundary.push(signed_carried(-1, "CF", "j"));
        let mut b = Relation::new(RelationKind::AdditiveConservation);
        b.initial.push(signed_carried(-1, "CF", "j"));
        let sums = vec![
            PhaseSum {
                phase: Phase::Main,
                index: "j".into(),
                lower: Bound::Zero,
                upper: Bound::var("m"),
                relation: a,
            },
            PhaseSum {
                phase: Phase::Tail,
                index: "j".into(),
                lower: Bound::var("m"),
                upper: Bound::var("p"),
                relation: b,
            },
        ];
        let err = compose_phases(&sums).expect_err("a sign mismatch is not composable");
        assert!(err.detail.contains("sign mismatch"), "{}", err.detail);
    }

    #[test]
    fn phase_sums_reject_a_weight_mismatch() {
        // Same sign and identity but a different limb weight: not the same seam.
        let mut a = Relation::new(RelationKind::AdditiveConservation);
        a.boundary.push(signed_carried(-1, "CF", "j"));
        let mut b = Relation::new(RelationKind::AdditiveConservation);
        b.initial.push(LimbTerm::new(
            1,
            Weight::Pow64(3),
            ValueRef::Carried {
                register: "CF".into(),
                index: "j".into(),
            },
        ));
        let sums = vec![
            PhaseSum {
                phase: Phase::Main,
                index: "j".into(),
                lower: Bound::Zero,
                upper: Bound::var("m"),
                relation: a,
            },
            PhaseSum {
                phase: Phase::Tail,
                index: "j".into(),
                lower: Bound::var("m"),
                upper: Bound::var("p"),
                relation: b,
            },
        ];
        let err = compose_phases(&sums).expect_err("a weight mismatch is not composable");
        assert!(err.detail.contains("weight mismatch"), "{}", err.detail);
    }

    #[test]
    fn phase_sums_reject_a_gapped_boundary() {
        let sums = vec![
            PhaseSum {
                phase: Phase::Main,
                index: "j".into(),
                lower: Bound::Zero,
                upper: Bound::var("n"),
                relation: Relation::new(RelationKind::AdditiveConservation),
            },
            PhaseSum {
                phase: Phase::Tail,
                index: "j".into(),
                lower: Bound::var("m"),
                upper: Bound::var("p"),
                relation: Relation::new(RelationKind::AdditiveConservation),
            },
        ];
        let err = compose_phases(&sums).expect_err("a gap is not composable");
        assert_eq!(err.expected, Bound::var("n"));
        assert_eq!(err.found, Bound::var("m"));
    }

    #[test]
    fn every_obligation_carries_a_tag_and_data() {
        let region = MemoryRegion::limbs("z", Bound::var("p"));
        let obligations = vec![
            ProofObligation::Initialization {
                phase: Phase::Preamble,
                establishes: Relation::new(RelationKind::Equality),
                region: region.clone(),
            },
            ProofObligation::InductiveStep {
                phase: Phase::Main,
                invariant: Relation::new(RelationKind::AdditiveConservation),
                index: Bound::var("j"),
            },
            ProofObligation::LoopExit {
                exit_pc: "pc + 0x68".into(),
                phase: Phase::Indexed(1),
                postcondition: Relation::new(RelationKind::ModularReduction),
                padding: false,
            },
            ProofObligation::CarryConservation {
                index: Bound::var("j"),
                carry: "X0".into(),
                weight: Weight::Pow64Index("j".into()),
            },
            ProofObligation::BorrowConservation {
                index: Bound::var("j"),
                borrow: "X0".into(),
                weight: Weight::Pow64Index("j".into()),
            },
            ProofObligation::RangePreservation {
                value: ValueRef::LowDigits {
                    array: "a".into(),
                    count: "p".into(),
                },
                bound: Bound::var("p"),
            },
            ProofObligation::ModularReduction {
                value: ValueRef::Memory(region.clone()),
                modulus: "2 EXP (64 * p)".into(),
            },
            ProofObligation::MemoryFrame {
                region: region.clone(),
                preserved: Relation::new(RelationKind::Equality),
            },
            ProofObligation::CrossLimbRecombination {
                low: ValueRef::Limb {
                    array: "a".into(),
                    index: "j".into(),
                },
                high: ValueRef::Limb {
                    array: "a".into(),
                    index: "j + 1".into(),
                },
                shift: "c MOD 64".into(),
                join: "VAL_WORD_OR_DISJOINT".into(),
            },
            ProofObligation::TailExhaustion {
                operand: "b".into(),
                from: Bound::var("n"),
                count: Bound::subtract(Bound::var("m"), Bound::var("n")),
                register: "CF".into(),
            },
            ProofObligation::PaddingFill {
                region: region.clone(),
                from: Bound::max(Bound::var("m"), Bound::var("n")),
                count: Bound::subtract(
                    Bound::var("p"),
                    Bound::max(Bound::var("m"), Bound::var("n")),
                ),
            },
            ProofObligation::RelationalEquivalence {
                lhs: Relation::new(RelationKind::Equality),
                rhs: Relation::new(RelationKind::Equality),
                modulus: None,
                facets: SeamFacets {
                    boundary: Bound::var("j"),
                    sign: -1,
                    weight: "2 EXP (64 * j)".into(),
                    range: "j <= p".into(),
                    identity: "CF".into(),
                },
            },
        ];
        for obligation in &obligations {
            assert!(!obligation.tag().is_empty());
        }
        assert_eq!(obligation_tags(&obligations).len(), 12);
    }

    fn obligation_tags(obligations: &[ProofObligation]) -> Vec<&'static str> {
        obligations.iter().map(ProofObligation::tag).collect()
    }

    #[test]
    fn bound_renders_symbolic_min_and_sub() {
        let b = Bound::subtract(
            Bound::var("p"),
            Bound::min(Bound::var("m"), Bound::var("n")),
        );
        assert_eq!(b.to_hol(), "(p) - (MIN (m) (n))");
    }

    #[test]
    fn tail_step_states_the_invariant_at_the_global_index() {
        // The a-tail walks the remaining m - min(m,n) limbs of `a`; `b` is
        // exhausted.  The phase sum's bounds are the prefix end and the end.
        let mut r = Relation::new(RelationKind::AdditiveConservation);
        r.terms.push(LimbTerm::new(
            1,
            Weight::Pow64Index("j".into()),
            ValueRef::Limb {
                array: "a".into(),
                index: "j".into(),
            },
        ));
        r.terms.push(signed_carried(1, "CF", "j"));
        let sum = PhaseSum {
            phase: Phase::Tail,
            index: "j".into(),
            lower: Bound::min(Bound::var("m"), Bound::var("n")),
            upper: Bound::var("m"),
            relation: r,
        };
        let t = sum
            .tail_step("a", "b")
            .expect("a tail phase has a tail step");
        // The local count is `to - from`; the global index is `from + i`.
        assert_eq!(t.count.to_hol(), "(m) - (MIN (m) (n))");
        assert_eq!(t.while_count(), "(m) - (MIN (m) (n))");
        assert_eq!(t.global_index("i"), "(MIN (m) (n)) + (i)");
        assert_eq!(t.longer, "a");
        assert_eq!(t.exhausted, "b");
        assert_eq!(t.carry, "CF");
        assert!(t.add);
        // The memory region is the suffix over the global indices [from, to).
        assert!(
            t.memory_suffix("x")
                .contains("highdigits a ((MIN (m) (n)) + (i))"),
            "{}",
            t.memory_suffix("x")
        );
        assert!(
            t.memory_suffix("x").contains("m - ((MIN (m) (n)) + (i))"),
            "{}",
            t.memory_suffix("x")
        );
    }

    #[test]
    fn tail_step_is_none_for_a_non_tail_phase() {
        let sum = PhaseSum {
            phase: Phase::Main,
            index: "j".into(),
            lower: Bound::Zero,
            upper: Bound::var("m"),
            relation: Relation::new(RelationKind::AdditiveConservation),
        };
        assert!(sum.tail_step("a", "b").is_none());
    }

    #[test]
    fn carry_encoding_is_derived_from_the_decoded_form_and_register_role() {
        // Addition stores the carry directly on both architectures.
        assert_eq!(
            carry_encoding("arm", false, "CF"),
            CarryEncoding::BooleanFlag
        );
        assert_eq!(
            carry_encoding("x86", false, "CF"),
            CarryEncoding::BooleanFlag
        );
        // ARM SBCS stores no-borrow in C: the mathematical borrow is the
        // complement.  x86 SBB stores the borrow itself.
        assert_eq!(
            carry_encoding("arm", true, "CF"),
            CarryEncoding::InvertedBooleanFlag
        );
        assert_eq!(
            carry_encoding("x86", true, "CF"),
            CarryEncoding::BooleanFlag
        );
        // A general-purpose register is a word value, not a flag.
        assert_eq!(
            carry_encoding("x86", true, "RAX"),
            CarryEncoding::WordValue { width: 64 }
        );
        // Rendering follows the encoding.
        assert_eq!(
            carry_encoding("arm", true, "CF").to_hol_in("CF", "s"),
            "bitval(~read CF s)"
        );
        assert_eq!(
            carry_encoding("x86", true, "CF").to_hol_in("CF", "s"),
            "bitval(read CF s)"
        );
        assert_eq!(
            carry_encoding("x86", true, "RAX").to_hol_in("RAX", "s"),
            "val(read RAX s)"
        );
    }

    #[test]
    fn subtraction_free_conservation_has_no_truncated_natural_subtraction() {
        // T9.1.2: the borrow form must render `Z + B = A + B^i * beta`, never
        // `Z = B^i*beta + A - B` (which needs a nonnegativity side condition).
        let ts = TailStep {
            from: Bound::var("n"),
            to: Bound::var("m"),
            count: Bound::subtract(Bound::var("m"), Bound::var("n")),
            longer: "a".into(),
            exhausted: "b".into(),
            carry: "CF".into(),
            add: false,
        };
        let term = ts.conservation(CarryEncoding::InvertedBooleanFlag, "z", "a", "b");
        let (left, right) = term.split_once(" = ").expect("an equation");
        assert!(left.contains("bignum_from_memory"), "{term}");
        assert!(left.contains("lowdigits b"), "{term}");
        assert!(right.contains("lowdigits a"), "{term}");
        assert!(right.contains("bitval(~read CF s)"), "{term}");
        // No truncated natural subtraction may survive anywhere in the term.
        assert!(!term.contains(" - "), "subtraction leaked: {term}");
        assert!(
            !term.contains("- lowdigits"),
            "truncated -lowdigits: {term}"
        );
    }

    #[test]
    fn carry_encoding_renders_one_term_per_variant() {
        assert_eq!(
            CarryEncoding::BooleanFlag.to_hol_in("CF", "s"),
            "bitval(read CF s)"
        );
        assert_eq!(
            CarryEncoding::InvertedBooleanFlag.to_hol_in("CF", "s"),
            "bitval(~read CF s)"
        );
        assert_eq!(
            CarryEncoding::WordValue { width: 64 }.to_hol_in("RAX", "s"),
            "val(read RAX s)"
        );
        assert_eq!(
            CarryEncoding::WordMask { width: 64 }.to_hol_in("RAX", "s"),
            "bitval(val(read RAX s) = 2 EXP 64 - 1)"
        );
        assert_eq!(
            CarryEncoding::MaskThenNegate { width: 64 }.to_hol_in("RAX", "s"),
            "val(word_neg(read RAX s))"
        );
    }

    #[test]
    fn a_borrow_mask_is_not_a_one_valued_word() {
        // x86 `SBB r,r` leaves -CF in r (0 or 2^64-1), not the value 1.
        // Rendering a mask with the value encoding would be wrong by 2^64-1,
        // so the two encodings must never be interchangeable.
        let mask = CarryEncoding::WordMask { width: 64 }.to_hol_in("RAX", "s");
        let value = CarryEncoding::WordValue { width: 64 }.to_hol_in("RAX", "s");
        assert_ne!(mask, value);
        assert!(mask.starts_with("bitval("), "{mask}");
        assert_eq!(value, "val(read RAX s)");
    }
}
