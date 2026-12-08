//! Typed expressions, products, indexed sums, and substitution.
//!
//! These are the symbolic values a derivation manipulates.  The module depends
//! only on [`super::exact_int`] and the proof IR's carry encoding, so the
//! certificate checker can build on it without pulling in the inference engine.

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::proof_ir::CarryEncoding;

use super::exact_int::ExactInt;

/// The limb width: the positional base is `B = 2^64`.
pub const LIMB_BITS: u32 = 64;

/// Which word of a widening product a multiply writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordSlot {
    Low,
    High,
}

impl WordSlot {
    pub fn name(self) -> &'static str {
        match self {
            WordSlot::Low => "low",
            WordSlot::High => "high",
        }
    }
}

/// The signedness of a widening product (T11.22.2).
///
/// The low 64 bits of `x * y` are the same under either interpretation, but the
/// high word is not: for the bit pattern of `-1 * 1` the unsigned high word is
/// `0` and the signed high word is `0xffff_ffff_ffff_ffff`.  `umulh`/`mul`/
/// `mulx` are unsigned, `smulh` and one-operand `imul` are signed.  A signed and
/// an unsigned high word are therefore different quantities even for identical
/// operand bits, and the product atom carries this tag so the two can never
/// unify in the linear system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProductSemantics {
    Unsigned { width: u32 },
    Signed { width: u32 },
}

impl ProductSemantics {
    pub fn unsigned(width: u32) -> ProductSemantics {
        ProductSemantics::Unsigned { width }
    }

    pub fn signed(width: u32) -> ProductSemantics {
        ProductSemantics::Signed { width }
    }

    pub fn width(self) -> u32 {
        match self {
            ProductSemantics::Unsigned { width } | ProductSemantics::Signed { width } => width,
        }
    }

    pub fn is_signed(self) -> bool {
        matches!(self, ProductSemantics::Signed { .. })
    }
}

/// The sign correction `sigma` of a signed widening product (T11.24.3).
///
/// For a signed product the exact identity is
/// `left * right = low + B*high - B^2*sigma`, where `sigma = 1` exactly when the
/// 128-bit two's-complement product is negative.  The high word determines it:
/// `sigma` is the high word's sign bit, so the quantity is a function of the
/// high channel and the width alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignedProductSign {
    high: String,
    width: u32,
}

impl SignedProductSign {
    pub fn new(high: impl Into<String>, width: u32) -> SignedProductSign {
        SignedProductSign {
            high: high.into(),
            width,
        }
    }

    /// The high-word channel the sign is read from.
    pub fn high(&self) -> &str {
        &self.high
    }

    /// The word width.
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn render(&self) -> String {
        format!("sign({})", self.high)
    }
}

/// The value a low/high pair reconstructs under a product interpretation.
/// Unsigned is the exact `low + B*high` (a `u128`); signed is
/// `low + B*high - B^2*sigma` (an `i128`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductReconstruction {
    Unsigned(u128),
    Signed(i128),
}

/// The typed product atom `left * right` with its signedness.
///
/// The product is one quantity in the linear system; the operands are not
/// expanded into cross terms.  Its two machine words are the separate channels
/// [`ProductChannels::low`] and [`ProductChannels::high`], related by
/// `left * right = low + B * high`.  The [`ProductSemantics`] tag is part of the
/// atom's identity, so an unsigned and a signed product over the same operands
/// are distinct quantities.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProductTerm {
    pub left: String,
    pub right: String,
    pub semantics: ProductSemantics,
}

impl ProductTerm {
    /// An unsigned `width`-bit product.  Unsigned is the default because that is
    /// what `ProductTerm::new` historically denoted and what `mul`/`umulh`
    /// produce.
    pub fn new(left: impl Into<String>, right: impl Into<String>) -> ProductTerm {
        ProductTerm::with_semantics(left, right, ProductSemantics::unsigned(LIMB_BITS))
    }

    pub fn with_semantics(
        left: impl Into<String>,
        right: impl Into<String>,
        semantics: ProductSemantics,
    ) -> ProductTerm {
        ProductTerm {
            left: left.into(),
            right: right.into(),
            semantics,
        }
    }

    pub fn render(&self) -> String {
        match self.semantics {
            ProductSemantics::Unsigned { .. } => format!("{}*{}", self.left, self.right),
            ProductSemantics::Signed { .. } => format!("signed({}*{})", self.left, self.right),
        }
    }

    pub fn operands(&self) -> [&str; 2] {
        [&self.left, &self.right]
    }
}

/// A paired widening multiply: the product atom and the two words the decoded
/// instruction pair writes.
///
/// The pairing is established from the operands (the two multiply instructions
/// read the *same* source values) and from the destination pair; it is never
/// inferred from the mnemonic alone.  `low` and `high` are versioned quantity
/// names such as `x13@1` / `x11@1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductChannels {
    pub product: ProductTerm,
    pub low: String,
    pub high: String,
    /// The signedness the pair's high word was decoded with.  It is carried
    /// explicitly as well as inside `product` so the decomposition certificate
    /// records it even if the atom is only inspected structurally.
    pub semantics: ProductSemantics,
}

impl ProductChannels {
    pub fn semantics(&self) -> ProductSemantics {
        self.semantics
    }

    pub fn low_quantity(&self) -> Quantity {
        Quantity::value(self.low.clone())
    }

    pub fn high_quantity(&self) -> Quantity {
        Quantity::value(self.high.clone())
    }

    pub fn product_quantity(&self) -> Quantity {
        Quantity::Product(self.product.clone())
    }

    /// `low + B*high - product = 0` for an unsigned product, i.e.
    /// `product = low + B*high`.  For a signed product the exact identity carries
    /// the sign correction (T11.24.3):
    ///
    /// ```text
    /// product = low + B*high - B^2*sigma,   sigma = sign bit of high
    /// ```
    ///
    /// so the signed relation is
    /// `low + B*high - B^2*sigma - product = 0`.  The correction is a typed
    /// channel, not a rounding: omitting it would reconstruct `B^2 - 1` for
    /// `-1 * 1` instead of `-1`.  The decomposition is linear in the product atom
    /// and the two channels; it never expands the operands.
    pub fn decomposition(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.low_quantity(), BasePoly::constant(1));
        relation.add_term(self.high_quantity(), BasePoly::base_pow(1));
        if self.semantics.is_signed() {
            relation.add_term(
                Quantity::ProductSign(SignedProductSign::new(
                    self.high.clone(),
                    self.semantics.width(),
                )),
                BasePoly::base_pow(2).neg(),
            );
        }
        relation.add_term(self.product_quantity(), BasePoly::constant(-1));
        relation
    }

    /// The same decomposition read as a multi-channel conservation: residual
    /// `product`, channels `low` (weight `B^0`) and `high` (weight `B^1`), plus
    /// the signed sign correction (weight `-B^2`) when the product is signed.
    pub fn invariant(&self) -> MultiChannelInvariant {
        let mut channels = vec![
            (BasePoly::constant(1), self.low_quantity()),
            (BasePoly::base_pow(1), self.high_quantity()),
        ];
        if self.semantics.is_signed() {
            channels.push((
                BasePoly::base_pow(2).neg(),
                Quantity::ProductSign(SignedProductSign::new(
                    self.high.clone(),
                    self.semantics.width(),
                )),
            ));
        }
        MultiChannelInvariant {
            residual: self.product_quantity(),
            channels,
        }
    }

    /// Reconstruct the product value from the two machine words under the
    /// recorded interpretation.  This is the decomposition evaluated at concrete
    /// words: unsigned is `low + B*high`; signed is `low + B*high - B^2*sigma`
    /// with `sigma` the high word's sign bit.
    pub fn reconstruct(&self, low: u128, high: u128) -> ProductReconstruction {
        let width = self.semantics.width();
        debug_assert!(width <= 64, "the limb product is at most 64 bits wide");
        let base = 1u128 << width;
        match self.semantics {
            ProductSemantics::Unsigned { .. } => ProductReconstruction::Unsigned(low + high * base),
            ProductSemantics::Signed { .. } => {
                let sigma = (high >> (width - 1)) & 1;
                let signed_high = if sigma == 1 {
                    high.wrapping_sub(base) as i128
                } else {
                    high as i128
                };
                ProductReconstruction::Signed(low as i128 + signed_high * (base as i128))
            }
        }
    }
}

/// One decoded widening-multiply write, before pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WideningWrite {
    pub mnemonic: String,
    pub slot: WordSlot,
    pub product: ProductTerm,
    pub destination: String,
    pub operands: Vec<String>,
    /// Index of the decoded instruction that produced this write (T11.22.3).
    pub instruction: usize,
}

/// The statement arrays the invariant is stated over.
#[derive(Debug, Clone, Copy)]
pub struct Arrays<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub z: &'a str,
}

/// A bound iteration index: the variable a summation's summand ranges over
/// (`k` in `\k. ...`).  It is a distinct type from [`Expr`] so a state read's
/// index cannot be confused with an arbitrary index-arithmetic term.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IndexVar(String);

impl IndexVar {
    pub fn new(name: impl Into<String>) -> IndexVar {
        IndexVar(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The recorded justification for rendering a state read unindexed (T11.22.7).
///
/// A summand may omit the binder from a state read only when the decoded loop
/// region provably does not write that value.  The fact is stored on the read,
/// so an unindexed read is never a bare assertion: it names the SSA property
/// that licenses it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvarianceFact {
    /// The decoded region writes no version of `base`, so the value the read
    /// denotes is the same on every iteration.
    NotWrittenInRegion { base: String },
}

/// One read of a machine-state value inside an indexed summand.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StateRead {
    quantity: ValueTerm,
    index: Option<IndexVar>,
    invariance: Option<InvarianceFact>,
}

impl StateRead {
    /// The value read.
    pub fn quantity(&self) -> &ValueTerm {
        &self.quantity
    }

    /// The iteration variable the value is read at, or `None` when invariant.
    pub fn index(&self) -> Option<&IndexVar> {
        self.index.as_ref()
    }

    /// The justification recorded for an unindexed read.
    pub fn invariance(&self) -> Option<&InvarianceFact> {
        self.invariance.as_ref()
    }

    /// Render the read: `base k` when indexed, the versioned symbol otherwise.
    pub fn render(&self) -> String {
        let name = self.quantity.render();
        match &self.index {
            Some(var) => {
                let base = match split_version(&name) {
                    Some((base, _)) => base.to_string(),
                    None => name,
                };
                format!("{base} {}", var.as_str())
            }
            None => name,
        }
    }

    /// A read indexed by `var` (the value changes per iteration).
    fn indexed(quantity: ValueTerm, var: &IndexVar) -> StateRead {
        StateRead {
            quantity,
            index: Some(var.clone()),
            invariance: None,
        }
    }

    /// An unindexed read, with the invariance fact that licenses it.
    fn invariant(quantity: ValueTerm, base: String) -> StateRead {
        StateRead {
            quantity,
            index: None,
            invariance: Some(InvarianceFact::NotWrittenInRegion { base }),
        }
    }
}

/// The value bases a decoded loop region writes, used to decide whether a state
/// read may stay unindexed (T11.22.7).
///
/// [`RegionWrites::unknown`] is conservative: with no SSA summary every read is
/// indexed, so the summand always depends on `k`.  A known region indexes the
/// bases it writes and leaves the rest unindexed *with a recorded
/// [`InvarianceFact`]*.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct RegionWrites {
    pub(crate) known: bool,
    pub(crate) written: BTreeSet<String>,
}

impl RegionWrites {
    /// No SSA summary: every state read is indexed.
    pub fn unknown() -> RegionWrites {
        RegionWrites::default()
    }

    /// A decoded region that writes exactly `bases`.
    pub fn of_written<I, S>(bases: I) -> RegionWrites
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        RegionWrites {
            known: true,
            written: bases.into_iter().map(Into::into).collect(),
        }
    }

    /// Whether a value base may change per iteration.  An unknown region answers
    /// `true` for every base.
    pub fn writes(&self, base: &str) -> bool {
        !self.known || self.written.contains(base)
    }

    /// Whether the summary is known (as opposed to conservative).
    pub fn is_known(&self) -> bool {
        self.known
    }

    /// The written bases, when known.
    pub fn written(&self) -> &BTreeSet<String> {
        &self.written
    }
}

/// A symbolic index, count, or indexed summand expression.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expr {
    Var(String),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    StateRead(Box<StateRead>),
    /// A binder `\var. body`, the only binding form an indexed summand can
    /// contain.  It exists so substitution is capture-avoiding under a nested
    /// binder as well as under the sum's own binder.
    Bind(IndexVar, Box<Expr>),
}

impl Expr {
    /// A single symbolic variable.
    pub fn var(name: impl Into<String>) -> Expr {
        Expr::Var(name.into())
    }

    /// The symbolic sum of two variables (`n + i`).
    pub fn add(left: impl Into<String>, right: impl Into<String>) -> Expr {
        Expr::Add(Box::new(Expr::var(left)), Box::new(Expr::var(right)))
    }

    /// A binder `\var. body`.
    pub fn bind(var: IndexVar, body: Expr) -> Expr {
        Expr::Bind(var, Box::new(body))
    }

    /// The expression without surrounding parentheses.
    pub fn bare(&self) -> String {
        match self {
            Expr::Var(name) => name.clone(),
            Expr::Add(left, right) => format!("{} + {}", left.bare(), right.bare()),
            other => other.render(),
        }
    }

    /// Render as a `num` term (schematic HOL text, matching the project's
    /// existing invariant renderer).
    pub fn render(&self) -> String {
        match self {
            Expr::Var(name) => name.clone(),
            Expr::Add(left, right) => format!("{} + {}", left.render(), right.render()),
            Expr::Mul(left, right) => format!("({} * {})", left.render(), right.render()),
            Expr::StateRead(read) => read.render(),
            Expr::Bind(var, body) => format!("\\{}. {}", var.as_str(), body.render()),
        }
    }

    /// The free variables of the expression.
    pub fn free_vars(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.collect_free(&mut out);
        out
    }

    fn collect_free(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Var(name) => {
                out.insert(name.clone());
            }
            Expr::Add(left, right) | Expr::Mul(left, right) => {
                left.collect_free(out);
                right.collect_free(out);
            }
            Expr::StateRead(read) => {
                if let Some(var) = &read.index {
                    out.insert(var.as_str().to_string());
                }
            }
            Expr::Bind(binder, body) => {
                let mut inner = BTreeSet::new();
                body.collect_free(&mut inner);
                inner.remove(binder.as_str());
                out.extend(inner);
            }
        }
    }

    fn collect_reads<'a>(&'a self, out: &mut Vec<&'a StateRead>) {
        match self {
            Expr::Var(_) => {}
            Expr::Add(left, right) | Expr::Mul(left, right) => {
                left.collect_reads(out);
                right.collect_reads(out);
            }
            Expr::StateRead(read) => out.push(read),
            Expr::Bind(_, body) => body.collect_reads(out),
        }
    }

    /// Capture-avoiding substitution of `term` for the free variable `var`.
    ///
    /// Substituting under a binder whose name occurs free in `term` renames the
    /// binder (`\k. j + k` substituted with `j := k` becomes `\k'. k + k'`).
    pub fn subst(&self, var: &IndexVar, term: &Expr) -> Expr {
        match self {
            Expr::Var(name) => {
                if name == var.as_str() {
                    term.clone()
                } else {
                    self.clone()
                }
            }
            Expr::Add(left, right) => Expr::Add(
                Box::new(left.subst(var, term)),
                Box::new(right.subst(var, term)),
            ),
            Expr::Mul(left, right) => Expr::Mul(
                Box::new(left.subst(var, term)),
                Box::new(right.subst(var, term)),
            ),
            Expr::StateRead(read) => {
                if read.index.as_ref() == Some(var) {
                    // A state-read index is a variable slot; only a plain
                    // variable term can replace it.
                    if let Expr::Var(name) = term {
                        let mut replaced = (**read).clone();
                        replaced.index = Some(IndexVar::new(name));
                        return Expr::StateRead(Box::new(replaced));
                    }
                }
                self.clone()
            }
            Expr::Bind(binder, body) => {
                if binder == var {
                    // `var` is shadowed here; no free occurrence to replace.
                    return self.clone();
                }
                if term.free_vars().contains(binder.as_str()) {
                    let mut taken = body.free_vars();
                    taken.extend(term.free_vars());
                    taken.insert(var.as_str().to_string());
                    let fresh = fresh_index_var(binder, &taken);
                    let renamed = body.subst(binder, &Expr::Var(fresh.as_str().to_string()));
                    Expr::Bind(fresh, Box::new(renamed.subst(var, term)))
                } else {
                    Expr::Bind(binder.clone(), Box::new(body.subst(var, term)))
                }
            }
        }
    }
}

/// A binder name not occurring in `taken`.
fn fresh_index_var(binder: &IndexVar, taken: &BTreeSet<String>) -> IndexVar {
    let mut suffix = 1usize;
    loop {
        let candidate = format!("{}_f{}", binder.as_str(), suffix);
        if !taken.contains(&candidate) {
            return IndexVar::new(candidate);
        }
        suffix += 1;
    }
}

/// A typed indexed summand: the iteration binder and the expression it ranges
/// over (T11.22.7).  The summand is *not* a rendered string: the state reads it
/// contains are typed, and each one either carries the binder
/// ([`StateRead::index`]) or a recorded invariance fact explaining why it may
/// stay fixed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct IndexedExpr {
    var: IndexVar,
    body: Expr,
}

/// `true` when `name` occurs in `text` as a whole identifier (not a prefix of a
/// longer identifier such as `x9` inside `x90`).
fn contains_ident(text: &str, name: &str) -> bool {
    let bytes = text.as_bytes();
    let target = name.as_bytes();
    if target.is_empty() {
        return false;
    }
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while i + target.len() <= bytes.len() {
        if &bytes[i..i + target.len()] == target
            && (i == 0 || !ident(bytes[i - 1]))
            && (i + target.len() == bytes.len() || !ident(bytes[i + target.len()]))
        {
            return true;
        }
        i += 1;
    }
    false
}

/// A binder name derived from `base` that does not occur in any `avoid` string.
pub fn fresh_binder(base: &str, avoid: &[&str]) -> String {
    let clashes = |candidate: &str| avoid.iter().any(|text| contains_ident(text, candidate));
    if !clashes(base) {
        return base.to_string();
    }
    (1..)
        .map(|i| format!("{base}{i}"))
        .find(|candidate| !clashes(candidate))
        .expect("a fresh binder exists")
}

/// Replace every whole-identifier occurrence of `from` with `to`.
pub fn rename_ident(text: &str, from: &str, to: &str) -> String {
    if from == to || from.is_empty() {
        return text.to_string();
    }
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let chars: Vec<char> = text.chars().collect();
    let target: Vec<char> = from.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let hit = i + target.len() <= chars.len()
            && chars[i..i + target.len()] == target[..]
            && (i == 0 || !is_ident(chars[i - 1]))
            && (i + target.len() == chars.len() || !is_ident(chars[i + target.len()]));
        if hit {
            out.push_str(to);
            i += target.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Render a prefix sum on the benchmark's core carrier
/// (`nsum : (A->bool) -> (A->num) -> num`, `iterate.ml`):
///
/// ```text
/// nsum {k | k < bound} (\k. summand)
/// ```
///
/// The project's `seq_sum f bound` is exactly the prefix sum, and core
/// `NSUM_CLAUSES_NUMSEG_LT` gives the same `0`/`SUC` recursion, so the emitted
/// text parses in the benchmark's own HOL Light (which has no `seq_sum`).
pub fn nsum_prefix(binder: &str, summand: &str, bound: &str) -> String {
    format!("nsum {{{binder} | {binder} < {bound}}} (\\{binder}. {summand})")
}

impl IndexedExpr {
    pub fn new(var: IndexVar, body: Expr) -> IndexedExpr {
        IndexedExpr { var, body }
    }

    /// The binder.
    pub fn index(&self) -> &IndexVar {
        &self.var
    }

    /// The body the binder ranges over.
    pub fn body(&self) -> &Expr {
        &self.body
    }

    /// The typed indexed form of a per-iteration contribution.  A state read
    /// whose base the region writes (or whose region is unknown) is indexed by
    /// `var`; an unindexed read records that the region does not write it.
    pub fn of_quantity(quantity: &Quantity, var: &IndexVar, region: &RegionWrites) -> IndexedExpr {
        IndexedExpr {
            var: var.clone(),
            body: indexed_body(quantity, var, region),
        }
    }

    /// Render as the benchmark's core `num`-indexed finite sum
    /// `nsum {k | k < bound} (\k. body)`.
    pub fn render_sum(&self, bound: &str) -> String {
        let binder = fresh_binder(self.var.as_str(), &[bound]);
        let body = rename_ident(&self.body.render(), self.var.as_str(), &binder);
        nsum_prefix(&binder, &body, bound)
    }

    /// Render the weighted (schoolbook positional) sum
    /// `nsum {k | k < bound} (\k. 2 EXP (64 * (outer + k)) * body)`.
    pub fn render_weighted_sum(&self, bound: &str, outer: &str) -> String {
        let binder = fresh_binder(self.var.as_str(), &[bound, outer]);
        let body = rename_ident(&self.body.render(), self.var.as_str(), &binder);
        let summand = format!("2 EXP (64 * ({outer} + {binder})) * {body}");
        format!("nsum {{{binder} | {binder} < {bound}}} (\\{binder}. {summand})")
    }

    /// Render a sum weighted by the positional base at its own binder:
    /// `nsum {k | k < bound} (\k. 2 EXP (64 * k) * body)` (T11.26.1).
    pub fn render_positional_sum(&self, bound: &str) -> String {
        let binder = fresh_binder(self.var.as_str(), &[bound]);
        let body = rename_ident(&self.body.render(), self.var.as_str(), &binder);
        let summand = format!("2 EXP (64 * {binder}) * {body}");
        format!("nsum {{{binder} | {binder} < {bound}}} (\\{binder}. {summand})")
    }

    /// Render the positional sum with one index deleted:
    /// `nsum ({k | k < bound} DELETE deleted) (\k. 2 EXP (64 * k) * body)`.
    ///
    /// This is the *complement* of a partition identity: the whole-array sum
    /// with the term at `deleted` removed (T11.38.4).
    pub fn render_positional_sum_without(&self, bound: &str, deleted: &str) -> String {
        let binder = fresh_binder(self.var.as_str(), &[bound, deleted]);
        let body = rename_ident(&self.body.render(), self.var.as_str(), &binder);
        let summand = format!("2 EXP (64 * {binder}) * {body}");
        format!("nsum ({{{binder} | {binder} < {bound}}} DELETE {deleted}) (\\{binder}. {summand})")
    }

    /// Every state read in the body, in left-to-right order.
    pub fn reads(&self) -> Vec<&StateRead> {
        let mut out = Vec::new();
        self.body.collect_reads(&mut out);
        out
    }
}

/// Build the typed body for a per-iteration contribution.
fn indexed_body(quantity: &Quantity, var: &IndexVar, region: &RegionWrites) -> Expr {
    match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(name.clone()),
            var,
            region,
        ))),
        Quantity::Product(product) => Expr::Mul(
            Box::new(Expr::StateRead(Box::new(state_read(
                ValueTerm::Name(product.left.clone()),
                var,
                region,
            )))),
            Box::new(Expr::StateRead(Box::new(state_read(
                ValueTerm::Name(product.right.clone()),
                var,
                region,
            )))),
        ),
        Quantity::CarryLabel(name) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(name.clone()),
            var,
            region,
        ))),
        Quantity::Overflow(channel) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(channel.label().to_string()),
            var,
            region,
        ))),
        Quantity::ProductSign(sign) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(sign.render()),
            var,
            region,
        ))),
        Quantity::Carry(carry) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(carry.render()),
            var,
            region,
        ))),
        Quantity::Value(other) => Expr::Var(other.render()),
    }
}

/// A state read indexed by `var` when the region writes the read's base, and
/// unindexed with a recorded invariance fact otherwise.
fn state_read(quantity: ValueTerm, var: &IndexVar, region: &RegionWrites) -> StateRead {
    let name = quantity.render();
    let base = match split_version(&name) {
        Some((base, _)) => base.to_string(),
        None => name.clone(),
    };
    if region.writes(&base) {
        StateRead::indexed(quantity, var)
    } else {
        StateRead::invariant(quantity, base)
    }
}

/// A typed invariant equation `lhs = rhs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantTerm {
    pub lhs: Vec<Atom>,
    pub rhs: Vec<Atom>,
}

/// One non-negative atom of the conservation relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atom {
    /// `B^exponent * carry`.
    WeightedCarry { exponent: Expr, carry: CarryValue },
    /// `lowdigits array count`.
    LowDigits { array: String, count: Expr },
    /// `bignum_from_memory(pointer,count) s`.
    BignumFromMemory { pointer: String, count: Expr },
    /// The pre-loop carry `c_0`, retained only when `c_0 = 0` is not
    /// established.  It is a pre-state value, so it is rendered symbolically
    /// (`c_0`) rather than through the current state `s`.
    InitialCarry { carry: CarryValue },
}

/// The value a weighted term multiplies.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CarryValue {
    /// The mathematical carry the machine flag encodes (`bitval(read CF s)`,
    /// `bitval(~read CF s)`).
    Encoded {
        register: String,
        encoding: CarryEncoding,
    },
    /// A ghost boolean introduced by `GHOST_INTRO_TAC` (the pad/fill loops).
    Bool { name: String, negated: bool },
    /// A general-purpose word holding the borrow as a 0/1 value
    /// (`val(read RAX s)`).
    Word { register: String },
}

impl CarryValue {
    fn render(&self) -> String {
        match self {
            CarryValue::Encoded { register, encoding } => encoding.to_hol_in(register, "s"),
            CarryValue::Bool { name, negated } => {
                if *negated {
                    format!("bitval(~{name})")
                } else {
                    format!("bitval {name}")
                }
            }
            CarryValue::Word { register } => format!("val(read {register} s)"),
        }
    }
}

/// How the typed term is laid out as HOL text.
///
/// The three styles differ only in whitespace and the parenthesisation of the
/// index; they preserve the exact text each archived close uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStyle {
    /// Parenthesise the index (`(i)`) rather than leaving it bare (`p`).
    pub paren_index: bool,
    /// Put a space between the memory function name and its argument (`(...)`).
    pub bignum_space: bool,
}

impl RenderStyle {
    /// The loop invariant: `2 EXP (64 * (i)) * …`.
    pub const INVARIANT: RenderStyle = RenderStyle {
        paren_index: true,
        bignum_space: false,
    };
    /// The postcondition boundary: `2 EXP (64 * p) * …`, `bignum_from_memory (…)`.
    pub const POSTCONDITION: RenderStyle = RenderStyle {
        paren_index: false,
        bignum_space: true,
    };
    /// The pad/fill invariant: parenthesised index, spaced memory function.
    pub const GHOST_FILL: RenderStyle = RenderStyle {
        paren_index: true,
        bignum_space: true,
    };
}

impl InvariantTerm {
    /// Render in the canonical loop-invariant style.
    pub fn render(&self) -> String {
        self.render_with(RenderStyle::INVARIANT)
    }

    /// Render in `style`.
    pub fn render_with(&self, style: RenderStyle) -> String {
        format!("{} = {}", self.render_lhs(style), self.render_rhs(style))
    }

    /// Render the left side alone (a template may place the line break itself).
    pub fn render_lhs(&self, style: RenderStyle) -> String {
        render_side(&self.lhs, style)
    }

    /// Render the right side alone.
    pub fn render_rhs(&self, style: RenderStyle) -> String {
        render_side(&self.rhs, style)
    }
}

fn render_side(atoms: &[Atom], style: RenderStyle) -> String {
    atoms
        .iter()
        .map(|atom| atom.render(style))
        .collect::<Vec<_>>()
        .join(" + ")
}

impl Atom {
    fn render(&self, style: RenderStyle) -> String {
        match self {
            Atom::WeightedCarry { exponent, carry } => {
                let weight = if style.paren_index {
                    format!("2 EXP (64 * ({}))", exponent.bare())
                } else {
                    format!("2 EXP (64 * {})", exponent.bare())
                };
                format!("{weight} * {}", carry.render())
            }
            Atom::LowDigits { array, count } => {
                let count = if style.paren_index {
                    format!("({})", count.bare())
                } else {
                    count.bare()
                };
                format!("lowdigits {array} {count}")
            }
            Atom::BignumFromMemory { pointer, count } => {
                let space = if style.bignum_space { " " } else { "" };
                format!("bignum_from_memory{space}({pointer},{}) s", count.bare())
            }
            Atom::InitialCarry { .. } => "c_0".to_string(),
        }
    }
}

// ---------------------------------------------------------------------------
// Composition and exact elimination (T11.20.3, T11.20.4, T11.6.3)
// ---------------------------------------------------------------------------
//
// A single `InvariantTerm` states one conservation law with non-negative atoms.
// Composing two consecutive writes needs more: the first write's destination
// becomes an intermediate that is *substituted* into the second, and the shared
// carry is folded into a new coefficient.  In a 64-bit limb the shared carry's
// coefficient can be `B - 1`, which is not an integer but a polynomial in the
// positional base `B = 2^64`.
//
// The types below therefore carry a small exact linear system over typed
// quantities with coefficients in `Z[B]`:
//
// ```text
//   t + B*c1 = x + y + c0        (first write)
//   z + B*c2 = t + w + c1        (second write, consumes t and c1)
//   -----------------------------------------------------------
//   z + B*c2 + (B-1)*c1 = x + y + w + c0
// ```
//
// The elimination is exact: the multipliers applied to the two equations are
// polynomials chosen so the eliminated quantity's coefficient cancels.  The
// rendered strings are produced only at the end; the algebra never parses text
// and never uses a fixed template.

/// The positional base as it is printed in a certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// The literal token `B` (synthetic certificates).
    Symbol,
    /// `2 EXP 64` (a decoded 64-bit limb).
    Exp64,
}

impl Base {
    fn render(self) -> &'static str {
        match self {
            Base::Symbol => "B",
            Base::Exp64 => "2 EXP 64",
        }
    }
}

fn trim_terms(mut terms: Vec<ExactInt>) -> Vec<ExactInt> {
    while matches!(terms.last(), Some(c) if c.is_zero()) {
        terms.pop();
    }
    terms
}

fn add_terms(left: &[ExactInt], right: &[ExactInt]) -> Vec<ExactInt> {
    let n = left.len().max(right.len());
    let mut out = vec![ExactInt::zero(); n];
    for (i, c) in left.iter().enumerate() {
        out[i] = out[i].add(c);
    }
    for (i, c) in right.iter().enumerate() {
        out[i] = out[i].add(c);
    }
    trim_terms(out)
}

fn mul_terms(left: &[ExactInt], right: &[ExactInt]) -> Vec<ExactInt> {
    if left.is_empty() || right.is_empty() {
        return Vec::new();
    }
    let mut out = vec![ExactInt::zero(); left.len() + right.len() - 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            out[i + j] = out[i + j].add(&a.mul(b));
        }
    }
    trim_terms(out)
}

/// A monomial in the named coefficient parameters: a sorted multiset of
/// `(label, exponent)` pairs.  Labels are unique within one monomial and the
/// list is sorted, so the representation is canonical and equality is
/// structural.  The empty monomial is the parameter-free part (a plain `Z[B]`
/// term).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
struct ParamMonomial {
    factors: Vec<(String, u32)>,
}

impl ParamMonomial {
    fn empty() -> ParamMonomial {
        ParamMonomial::default()
    }

    fn from_label(label: &str, degree: u32) -> ParamMonomial {
        if degree == 0 {
            ParamMonomial::empty()
        } else {
            ParamMonomial {
                factors: vec![(label.to_string(), degree)],
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.factors.is_empty()
    }

    fn total_degree(&self) -> usize {
        self.factors.iter().map(|(_, e)| *e as usize).sum()
    }

    fn mul(&self, other: &ParamMonomial) -> ParamMonomial {
        let mut factors = self.factors.clone();
        for (label, exponent) in &other.factors {
            match factors.iter_mut().find(|(existing, _)| existing == label) {
                Some(entry) => entry.1 += exponent,
                None => factors.push((label.clone(), *exponent)),
            }
        }
        factors.sort();
        ParamMonomial { factors }
    }

    fn render(&self) -> String {
        self.factors
            .iter()
            .map(|(label, exponent)| {
                if *exponent == 1 {
                    label.clone()
                } else {
                    format!("{label}^{exponent}")
                }
            })
            .collect::<Vec<_>>()
            .join("*")
    }
}

/// Why a `Z[B]` (parameter-free) projection of a coefficient is unavailable.
///
/// A coefficient may be a polynomial in one or more named parameters of the
/// coefficient ring `Z[B][p_1, ..., p_r]`.  The univariate `Z[B]` accessors no
/// longer answer a partial question for such a polynomial: they report this
/// error instead of silently describing a nonzero multivariate coefficient as
/// empty or zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectionError {
    /// The polynomial carries these named coefficient parameters, so it is not
    /// an element of `Z[B]`.
    HasParameters { parameters: Vec<String> },
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectionError::HasParameters { parameters } => write!(
                f,
                "the coefficient carries parameters [{}] and is not in Z[B]",
                parameters.join(", ")
            ),
        }
    }
}

/// A coefficient in the coefficient ring `Z[B][p_1, ..., p_r]`.
///
/// `terms` maps a **parameter monomial** (a multiset of named parameters) to its
/// exact `Z[B]` coefficient.  The empty parameter monomial is the plain `Z[B]`
/// part, so a polynomial with no parameters has at most one entry and behaves
/// exactly as the old `Z[B]` type.  `B` is `2^64`; the coefficient of `B^k`
/// inside an entry records a positional weight.
///
/// The ring is extended (T11.60.4) with the **decoded, loop-invariant
/// coefficient parameters** — the modulus positional sum, a multiplier, a
/// factor `y`, a Montgomery inverse.  Each parameter has a unique identity (its
/// value name plus the site/region that defines it), so two independent
/// invariants do not collapse into one indeterminate: `M_1*d - M_2*d` is
/// `(M_1 - M_2)*d`, not `0`.
///
/// Because a coefficient may be multivariate, the univariate `Z[B]` projections
/// [`BasePoly::coeffs`], [`BasePoly::degree`] and [`BasePoly::coefficient`] are
/// **fallible**: they return a [`ProjectionError`] rather than silently
/// describing a nonzero parameter-bearing coefficient as empty or zero.
///
/// Coefficients are [`ExactInt`]s, so a polynomial such as `B^2 = 2^128` is
/// represented exactly.  Both the inner `Z[B]` vectors and the outer monomial
/// map are canonicalised (trailing zeros trimmed, empty entries dropped), so
/// equality is canonical.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BasePoly {
    terms: BTreeMap<ParamMonomial, Vec<ExactInt>>,
}

impl BasePoly {
    pub fn zero() -> BasePoly {
        BasePoly::default()
    }

    pub fn constant(c: i64) -> BasePoly {
        BasePoly::from_exact_coeffs(vec![ExactInt::from_i64(c)])
    }

    /// `B^degree`.
    pub fn base_pow(degree: usize) -> BasePoly {
        let mut coeffs = vec![ExactInt::zero(); degree + 1];
        coeffs[degree] = ExactInt::one();
        BasePoly::from_exact_coeffs(coeffs)
    }

    /// The canonical modulus parameter `N` of the coefficient ring.  It is the
    /// label the first decoded modulus positional sum receives; further
    /// independent moduli get distinct labels (see [`BasePoly::parameter`]) so
    /// they cannot collapse into this one.
    pub fn modulus() -> BasePoly {
        BasePoly::parameter("N")
    }

    /// The parameter monomial `N^degree` for the canonical modulus label.
    pub fn modulus_pow(degree: usize) -> BasePoly {
        BasePoly::parameter_pow("N", degree)
    }

    /// The named parameter `label` (degree 1) of `Z[B][p_1, ..., p_r]`.
    ///
    /// `label` is the parameter's unique display key; distinct parameters must
    /// have distinct labels (see [`CoefficientParameter`](super::fold::CoefficientParameter)).
    pub fn parameter(label: impl Into<String>) -> BasePoly {
        BasePoly::parameter_pow(label, 1)
    }

    /// The parameter monomial `label^degree`.
    pub fn parameter_pow(label: impl Into<String>, degree: usize) -> BasePoly {
        if degree == 0 {
            return BasePoly::constant(1);
        }
        let label = label.into();
        let mut terms = BTreeMap::new();
        terms.insert(
            ParamMonomial::from_label(&label, degree as u32),
            vec![ExactInt::one()],
        );
        BasePoly::from_terms(terms)
    }

    /// A polynomial with the given single-`N` levels, canonicalised.  Kept for
    /// the callers that still build the modulus by `N` level; `levels[d]` is
    /// the `Z[B]` coefficient of `N^d`.
    pub fn from_levels(levels: Vec<Vec<ExactInt>>) -> BasePoly {
        let mut terms = BTreeMap::new();
        for (degree, level) in levels.into_iter().enumerate() {
            let level = trim_terms(level);
            if level.is_empty() {
                continue;
            }
            terms.insert(ParamMonomial::from_label("N", degree as u32), level);
        }
        BasePoly::from_terms(terms)
    }

    pub fn from_coeffs(coeffs: Vec<i64>) -> BasePoly {
        BasePoly::from_exact_coeffs(coeffs.into_iter().map(ExactInt::from_i64).collect())
    }

    /// The exact-coefficient constructor for the `Z[B]`-only fragment.
    pub fn from_exact_coeffs(coeffs: Vec<ExactInt>) -> BasePoly {
        let mut terms = BTreeMap::new();
        terms.insert(ParamMonomial::empty(), coeffs);
        BasePoly::from_terms(terms)
    }

    /// Build a canonical polynomial from a monomial map: trim each `Z[B]`
    /// coefficient and drop entries that become zero.
    fn from_terms(terms: BTreeMap<ParamMonomial, Vec<ExactInt>>) -> BasePoly {
        let mut out = BTreeMap::new();
        for (monomial, coeffs) in terms {
            let coeffs = trim_terms(coeffs);
            if !coeffs.is_empty() {
                out.insert(monomial, coeffs);
            }
        }
        BasePoly { terms: out }
    }

    /// The `Z[B]` coefficients of the **parameter-free** part, or
    /// [`ProjectionError::HasParameters`] when the polynomial carries a named
    /// parameter.  The empty slice is the zero polynomial.
    pub fn coeffs(&self) -> Result<&[ExactInt], ProjectionError> {
        match self.terms.len() {
            0 => Ok(&[]),
            1 => {
                let (monomial, coeffs) = self.terms.iter().next().expect("one term");
                if monomial.is_empty() {
                    Ok(coeffs.as_slice())
                } else {
                    Err(ProjectionError::HasParameters {
                        parameters: self.parameters(),
                    })
                }
            }
            _ => Err(ProjectionError::HasParameters {
                parameters: self.parameters(),
            }),
        }
    }

    /// The distinct parameter labels occurring in the polynomial, sorted.  A
    /// parameter-free polynomial returns an empty list.
    pub fn parameters(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for monomial in self.terms.keys() {
            for (label, _) in &monomial.factors {
                set.insert(label.clone());
            }
        }
        set.into_iter().collect()
    }

    /// Whether this polynomial lies in the base ring `Z[B]` (no parameter).
    pub fn is_parameter_free(&self) -> bool {
        self.terms.keys().all(ParamMonomial::is_empty)
    }

    /// The highest total parameter degree, if the polynomial is nonzero.  A
    /// parameter-free nonzero polynomial has degree 0.
    pub fn parameter_degree(&self) -> Option<usize> {
        self.terms.keys().map(ParamMonomial::total_degree).max()
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// The `Z[B]` degree of the parameter-free part.  `Ok(None)` is the zero
    /// polynomial; [`ProjectionError::HasParameters`] means the polynomial is
    /// multivariate and has no single `Z[B]` degree.
    pub fn degree(&self) -> Result<Option<usize>, ProjectionError> {
        let coeffs = self.coeffs()?;
        if coeffs.is_empty() {
            Ok(None)
        } else {
            Ok(Some(coeffs.len() - 1))
        }
    }

    /// The `Z[B]` coefficient of `B^degree` in the parameter-free part, or
    /// [`ProjectionError::HasParameters`] when the polynomial is multivariate.
    pub fn coefficient(&self, degree: usize) -> Result<ExactInt, ProjectionError> {
        Ok(self.coeffs()?.get(degree).cloned().unwrap_or_default())
    }

    /// The constant value, if the polynomial lies in `Z` (parameter-free,
    /// degree zero).  `None` for a multivariate or higher-degree polynomial.
    pub fn as_constant(&self) -> Option<ExactInt> {
        if !self.is_parameter_free() {
            return None;
        }
        match self.coeffs().ok()? {
            [] => Some(ExactInt::zero()),
            [c] => Some(c.clone()),
            _ => None,
        }
    }

    /// Every `Z[B]` coefficient across every parameter monomial.
    pub fn all_coefficients(&self) -> impl Iterator<Item = &ExactInt> {
        self.terms.values().flatten()
    }

    /// Whether every `Z[B]` coefficient is nonnegative (vacuously true for
    /// zero and for a coefficient whose only nonzero levels are positive).
    pub fn all_coefficients_nonnegative(&self) -> bool {
        self.all_coefficients().all(|c| c.sign() >= 0)
    }

    /// Whether any `Z[B]` coefficient is negative.
    pub fn has_negative_coefficient(&self) -> bool {
        self.all_coefficients().any(|c| c.sign() < 0)
    }

    /// The smallest `B`-valuation over every parameter monomial, or `None` for
    /// the zero polynomial.
    pub fn base_valuation(&self) -> Option<usize> {
        let mut valuation = usize::MAX;
        for coeffs in self.terms.values() {
            if let Some(position) = coeffs.iter().position(|c| !c.is_zero()) {
                valuation = valuation.min(position);
            }
        }
        if valuation == usize::MAX {
            None
        } else {
            Some(valuation)
        }
    }

    /// The sign of the highest nonzero term under the `(parameter total degree,
    /// parameter monomial, B degree)` order (0 for zero).  For a `Z[B]`
    /// polynomial this is the old highest-`B`-degree sign.
    pub fn leading_sign(&self) -> i8 {
        self.entries_desc()
            .first()
            .map(|(_, _, coefficient)| coefficient.sign())
            .unwrap_or(0)
    }

    /// Every nonzero `(parameter monomial, B degree, coefficient)` entry, in the
    /// display order used by [`BasePoly::render`]: parameter monomials descending
    /// (total degree, then factors), and within a monomial the `B` degree
    /// descending.
    fn entries_desc(&self) -> Vec<(&ParamMonomial, usize, &ExactInt)> {
        let mut entries = Vec::new();
        for (monomial, coeffs) in &self.terms {
            for (degree, coefficient) in coeffs.iter().enumerate() {
                if !coefficient.is_zero() {
                    entries.push((monomial, degree, coefficient));
                }
            }
        }
        entries.sort_by(|a, b| b.0.cmp(a.0).then(b.1.cmp(&a.1)));
        entries
    }

    pub fn add(&self, other: &BasePoly) -> BasePoly {
        let mut terms = self.terms.clone();
        for (monomial, coeffs) in &other.terms {
            let combined = add_terms(
                terms.get(monomial).map(Vec::as_slice).unwrap_or(&[]),
                coeffs,
            );
            terms.insert(monomial.clone(), combined);
        }
        BasePoly::from_terms(terms)
    }

    pub fn neg(&self) -> BasePoly {
        BasePoly::from_terms(
            self.terms
                .iter()
                .map(|(monomial, coeffs)| {
                    (
                        monomial.clone(),
                        coeffs.iter().map(ExactInt::neg).collect::<Vec<_>>(),
                    )
                })
                .collect(),
        )
    }

    pub fn scale(&self, k: i64) -> BasePoly {
        self.scale_int(&ExactInt::from_i64(k))
    }

    fn scale_int(&self, k: &ExactInt) -> BasePoly {
        if k.is_zero() {
            return BasePoly::zero();
        }
        BasePoly::from_terms(
            self.terms
                .iter()
                .map(|(monomial, coeffs)| {
                    (
                        monomial.clone(),
                        coeffs.iter().map(|c| c.mul(k)).collect::<Vec<_>>(),
                    )
                })
                .collect(),
        )
    }

    pub fn mul(&self, other: &BasePoly) -> BasePoly {
        if self.is_zero() || other.is_zero() {
            return BasePoly::zero();
        }
        let mut terms: BTreeMap<ParamMonomial, Vec<ExactInt>> = BTreeMap::new();
        for (left_monomial, left_coeffs) in &self.terms {
            for (right_monomial, right_coeffs) in &other.terms {
                let monomial = left_monomial.mul(right_monomial);
                let product = mul_terms(left_coeffs, right_coeffs);
                let combined = add_terms(
                    terms.get(&monomial).map(Vec::as_slice).unwrap_or(&[]),
                    &product,
                );
                terms.insert(monomial, combined);
            }
        }
        BasePoly::from_terms(terms)
    }

    /// The positive gcd of every `Z[B]` coefficient (0 for the zero polynomial).
    pub fn content(&self) -> ExactInt {
        self.all_coefficients()
            .fold(ExactInt::zero(), |g, c| g.gcd(c))
    }

    pub(crate) fn divide_exact(&self, divisor: &ExactInt) -> Option<BasePoly> {
        if divisor.is_zero() {
            return None;
        }
        let mut terms = BTreeMap::new();
        for (monomial, coeffs) in &self.terms {
            let mut out = Vec::with_capacity(coeffs.len());
            for c in coeffs {
                out.push(c.div_exact(divisor)?);
            }
            terms.insert(monomial.clone(), out);
        }
        Some(BasePoly::from_terms(terms))
    }

    /// Exact polynomial division: the quotient `q` such that
    /// `self = q * divisor`, or `None` when the division is not exact in `Z[B]`.
    /// Used by the defect operator's correction solver, which must divide by a
    /// positional weight (a monomial such as `B^3`) exactly.
    pub(crate) fn div_exact_poly(&self, divisor: &BasePoly) -> Option<BasePoly> {
        // Division is the univariate `Z[B]` operation.  A parameter-bearing
        // coefficient is not in that class; refuse rather than guess a
        // multivariate quotient.
        if !self.is_parameter_free() || !divisor.is_parameter_free() {
            return None;
        }
        let dividend = self.coeffs().ok()?;
        let divisor_coeffs = divisor.coeffs().ok()?;
        if divisor_coeffs.is_empty() {
            return None;
        }
        let divisor_degree = divisor_coeffs.len() - 1;
        let mut remainder = dividend.to_vec();
        let mut quotient = if remainder.len() > divisor_degree {
            vec![ExactInt::zero(); remainder.len() - divisor_degree]
        } else {
            Vec::new()
        };
        while !remainder.is_empty() {
            let degree = remainder.len() - 1;
            if degree < divisor_degree {
                break;
            }
            let shift = degree - divisor_degree;
            let leading = remainder[degree].div_exact(&divisor_coeffs[divisor_degree])?;
            quotient[shift] = leading.clone();
            for (i, coefficient) in divisor_coeffs.iter().enumerate() {
                let subtract = leading.mul(coefficient);
                remainder[i + shift] = remainder[i + shift].add(&subtract.neg());
            }
            while remainder.last().map(ExactInt::is_zero).unwrap_or(false) {
                remainder.pop();
            }
        }
        if remainder.is_empty() {
            Some(BasePoly::from_exact_coeffs(quotient))
        } else {
            None
        }
    }

    fn is_one(&self) -> bool {
        self.terms.len() == 1
            && self.terms.iter().all(|(monomial, coeffs)| {
                monomial.is_empty() && coeffs.as_slice() == [ExactInt::one()]
            })
    }

    /// `B`, `B-1`, `2*B`, `B^2-1`, `N`, `B*N`, ... (compact, no spaces).
    pub fn render(&self, base: Base) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let b = base.render();
        let mut out = String::new();
        for (monomial, b_degree, coeff) in self.entries_desc() {
            let magnitude = coeff.abs();
            let body = render_parameter_term(b, monomial, b_degree, &magnitude);
            if out.is_empty() {
                if coeff.is_negative() {
                    out.push('-');
                }
                out.push_str(&body);
            } else {
                out.push(if coeff.is_negative() { '-' } else { '+' });
                out.push_str(&body);
            }
        }
        out
    }

    /// The multiplicative factor in front of a quantity, or `None` when the
    /// quantity is written bare (coefficient 1).
    fn render_factor(&self, base: Base) -> Option<String> {
        if self.is_one() {
            return None;
        }
        if let Some(c) = self.as_constant() {
            return Some(c.to_string());
        }
        let mut nonzero = self.entries_desc();
        if nonzero.len() == 1 {
            let (monomial, b_degree, coefficient) = nonzero.pop().expect("one entry");
            if coefficient.is_one() {
                let b = base.render();
                let mut parts: Vec<String> = Vec::new();
                match b_degree {
                    0 => {}
                    1 => parts.push(b.to_string()),
                    d => parts.push(format!("{b}^{d}")),
                }
                if !monomial.is_empty() {
                    parts.push(monomial.render());
                }
                return Some(parts.join("*"));
            }
        }
        Some(format!("({})", self.render(base)))
    }
}

/// An explicit overflow channel beyond the top word of a multi-word
/// accumulator (T11.22.1).
///
/// For a three-word accumulator the exact conservation is
/// `A' + B^3 * q = A + x*y`, with `q` the overflow past the top word.  AArch64
/// `ADC` writes no outgoing carry, but that makes the carry *unobservable*, not
/// nonexistent: `A = B^3 - 1`, `x*y = 1` wraps and a carry leaves the window.  The
/// channel is therefore typed and survives into the relation unless a proved
/// range condition (`A + x*y < B^weight`) eliminates it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OverflowChannel {
    label: String,
    /// The positional exponent of the overflow, i.e. the number of words in the
    /// accumulator (`3` for a three-word window).
    weight: usize,
}

impl OverflowChannel {
    /// A channel named `label` overflowing past `B^weight`.
    pub fn new(label: impl Into<String>, weight: usize) -> OverflowChannel {
        OverflowChannel {
            label: label.into(),
            weight,
        }
    }

    /// The channel's label (its rendered name).
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The positional exponent of the overflow (`3` for a three-word window).
    pub fn weight(&self) -> usize {
        self.weight
    }

    fn render(&self) -> String {
        self.label.clone()
    }
}

/// A positional weight `B^i` whose exponent may be *symbolic* (T11.38.4).
///
/// A weight is deliberately **not** a coefficient in `Z[B]`: the coefficient
/// domain [`BasePoly`] models `B` as a numeral (`2^64`) and represents `B^i`
/// only when `i` is a concrete `usize`.  When the exponent is a decoded index
/// such as the outer pass counter `x9`, `B^i` is not a polynomial in `B` and
/// cannot be folded into [`BasePoly`].  It is carried here as a first-class
/// weight with *syntactic* identity: two symbolic exponents are the same weight
/// exactly when their index text is identical.
///
/// Keeping the weight out of the coefficient is what makes the partition
/// identity `Σ_{j<p} B^j z_j = B^i z_i + Σ_{j<p, j≠i} B^j z_j` expressible and
/// checkable at all: `B^i z_i` is a weighted atom, and the telescope can add it
/// to a sum of terms with the same weight and factor it back out.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SymbolicWeight {
    /// `B^0` — the trivial weight.
    Unit,
    /// `B^c` for a concrete, non-negative exponent.
    Fixed(usize),
    /// `B^i` for a symbolic index, identified syntactically by its text.
    Symbolic(String),
}

impl SymbolicWeight {
    /// `B^0`, the multiplicative identity.
    pub fn unit() -> SymbolicWeight {
        SymbolicWeight::Unit
    }

    /// `B^exponent` for a concrete exponent.
    pub fn fixed(exponent: usize) -> SymbolicWeight {
        if exponent == 0 {
            SymbolicWeight::Unit
        } else {
            SymbolicWeight::Fixed(exponent)
        }
    }

    /// `B^index` for a symbolic exponent, e.g. the outer pass counter `x9`.
    pub fn symbolic(index: impl Into<String>) -> SymbolicWeight {
        SymbolicWeight::Symbolic(index.into())
    }

    /// Whether this is the trivial weight `B^0 = 1`.
    pub fn is_unit(&self) -> bool {
        matches!(self, SymbolicWeight::Unit)
    }

    /// The concrete exponent, when the weight is `B^c`.
    pub fn fixed_exponent(&self) -> Option<usize> {
        match self {
            SymbolicWeight::Unit => Some(0),
            SymbolicWeight::Fixed(exponent) => Some(*exponent),
            SymbolicWeight::Symbolic(_) => None,
        }
    }

    /// The symbolic index, when the weight is `B^i` with symbolic `i`.
    pub fn index(&self) -> Option<&str> {
        match self {
            SymbolicWeight::Symbolic(index) => Some(index),
            _ => None,
        }
    }

    /// Equality of weights up to syntactic identity of the exponent.
    ///
    /// This is the equality the telescope uses when it adds two weighted terms
    /// or factors `B^i` out of a sum: `B^i` and `B^i` are the same weight, while
    /// `B^i` and `B^j` (different index text) are not.
    pub fn same_weight(&self, other: &SymbolicWeight) -> bool {
        self == other
    }

    /// Render the weight, `B^i` / `2 EXP (64 * i)` or the concrete form.
    pub fn render(&self, base: Base) -> String {
        match self {
            SymbolicWeight::Unit => String::new(),
            SymbolicWeight::Fixed(exponent) => match base {
                Base::Symbol => format!("{}^{exponent}", base.render()),
                Base::Exp64 => format!("2 EXP (64 * {exponent})"),
            },
            SymbolicWeight::Symbolic(index) => match base {
                Base::Symbol => format!("{}^{index}", base.render()),
                Base::Exp64 => format!("2 EXP (64 * {index})"),
            },
        }
    }
}

/// A typed quantity in the composed linear system: a named value, a decoded
/// carry, or a symbolic carry label used while composing (the intermediate
/// `c1`, the pre-loop `c0`, the outgoing `c2`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quantity {
    Value(ValueTerm),
    Product(ProductTerm),
    Carry(CarryValue),
    CarryLabel(String),
    /// The overflow beyond the top word of an accumulator window.  It is a free
    /// channel: the transition carries it, and only a proved range condition may
    /// drop it (T11.22.1).
    Overflow(OverflowChannel),
    /// The sign correction of a signed widening product (T11.24.3).  It is a
    /// free channel with positional weight `-B^2`; omitting it reconstructs the
    /// unsigned value.
    ProductSign(SignedProductSign),
}

impl Quantity {
    /// A named value (`t`, `x`, ...).
    pub fn value(name: impl Into<String>) -> Quantity {
        Quantity::Value(ValueTerm::Name(name.into()))
    }

    /// A symbolic carry named by its decoded register.
    pub fn carry_label(name: impl Into<String>) -> Quantity {
        Quantity::CarryLabel(name.into())
    }

    /// Wrap this quantity in a symbolic positional weight `B^i * self` (T11.38.4).
    ///
    /// A [value term](ValueTerm) keeps its typed structure; any other quantity is
    /// promoted to its rendered name.  The weight stays a first-class
    /// [`SymbolicWeight`] atom and is never folded into a `Z[B]` coefficient.
    pub fn weighted(self, weight: SymbolicWeight) -> Quantity {
        let atom = match self {
            Quantity::Value(value) => value,
            other => ValueTerm::Name(other.render()),
        };
        Quantity::Value(ValueTerm::WeightedAtom {
            weight,
            atom: Box::new(atom),
        })
    }

    pub fn render(&self) -> String {
        match self {
            Quantity::Value(value) => value.render(),
            Quantity::Product(product) => product.render(),
            Quantity::Carry(carry) => carry.render(),
            Quantity::CarryLabel(name) => name.clone(),
            Quantity::Overflow(channel) => channel.render(),
            Quantity::ProductSign(sign) => sign.render(),
        }
    }
}

/// A value reference in the linear system, kept typed rather than rendered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueTerm {
    Name(String),
    LowDigits {
        array: String,
        count: Expr,
    },
    BignumFromMemory {
        pointer: String,
        count: Expr,
    },
    /// The aggregate `Σ_{k<bound} body` of a per-iteration contribution
    /// summed over a decoded loop bound (T11.21.7).  The summand is a typed
    /// indexed expression, not a rendered string, so it cannot lose its `k`
    /// dependence (T11.22.7).  `outer` is the schoolbook positional exponent
    /// `i`, present only when the caller has established that each pass advances
    /// the contribution by one limb; absent means the register-level sum.
    PartialSum {
        body: Box<IndexedExpr>,
        bound: String,
        outer: Option<String>,
    },
    /// A contribution summed with the positional weight of its own outer index:
    /// `Σ_{k<bound} B^k * body`.  This is the weight an **outer** loop applies
    /// when it walks product diagonals (`madd`): the exponent is the sum's own
    /// binder, not a schoolbook row offset (T11.26.1).
    WeightedPartialSum {
        body: Box<IndexedExpr>,
        bound: String,
    },
    /// The weighted endpoint `B^bound * name` of a weighted telescope.  The
    /// bound is symbolic, so `B^bound` cannot be a constant `Z[B]` coefficient;
    /// it is carried as a typed atom instead of a fabricated polynomial.
    WeightedBoundary {
        name: String,
        bound: String,
    },
    /// One limb of a decoded array: `array[index]`, with `fresh` distinguishing
    /// the value stored by a pass from the value it replaced.
    MemoryElement {
        array: String,
        index: IndexVar,
        fresh: bool,
    },
    /// A term carrying a symbolic positional weight `B^i * atom` (T11.38.4).
    ///
    /// The weight is a [`SymbolicWeight`], not a [`BasePoly`] coefficient: with a
    /// symbolic exponent it is not an element of `Z[B]`.  Two weighted atoms are
    /// equal exactly when the weight and the atom are syntactically equal, so a
    /// `LinearEquation` adds them (same weight) or keeps them apart (different
    /// weight) without ever fabricating a polynomial.
    WeightedAtom {
        weight: SymbolicWeight,
        atom: Box<ValueTerm>,
    },
    /// The complement `Σ_{k<bound, k≠deleted} B^k * body` of a positional sum:
    /// the whole-array sum with one index removed (T11.38.4).
    DeletedSum {
        body: Box<IndexedExpr>,
        bound: String,
        deleted: String,
    },
}

impl ValueTerm {
    fn render(&self) -> String {
        match self {
            ValueTerm::Name(name) => name.clone(),
            ValueTerm::LowDigits { array, count } => {
                format!("lowdigits {array} ({})", count.bare())
            }
            ValueTerm::BignumFromMemory { pointer, count } => {
                format!("bignum_from_memory({pointer},{}) s", count.bare())
            }
            ValueTerm::PartialSum { body, bound, outer } => match outer {
                Some(outer) => body.render_weighted_sum(bound, outer),
                None => body.render_sum(bound),
            },
            ValueTerm::WeightedPartialSum { body, bound } => body.render_positional_sum(bound),
            ValueTerm::WeightedBoundary { name, bound } => {
                format!("2 EXP (64 * {bound}) * {name}")
            }
            ValueTerm::MemoryElement {
                array,
                index,
                fresh,
            } => format!(
                "{array}[{}]{}",
                index.as_str(),
                if *fresh { "'" } else { "" }
            ),
            ValueTerm::WeightedAtom { weight, atom } => {
                let factor = weight.render(Base::Exp64);
                if factor.is_empty() {
                    atom.render()
                } else {
                    format!("{factor} * {}", atom.render())
                }
            }
            ValueTerm::DeletedSum {
                body,
                bound,
                deleted,
            } => body.render_positional_sum_without(bound, deleted),
        }
    }

    /// The typed indexed summand of a sum, if this is one.
    pub fn partial_sum(&self) -> Option<&IndexedExpr> {
        match self {
            ValueTerm::PartialSum { body, .. } | ValueTerm::WeightedPartialSum { body, .. } => {
                Some(body.as_ref())
            }
            _ => None,
        }
    }
}

fn render_parameter_term(
    b: &str,
    monomial: &ParamMonomial,
    b_degree: usize,
    magnitude: &ExactInt,
) -> String {
    let b_part = match b_degree {
        0 => None,
        1 if magnitude.is_one() => Some(b.to_string()),
        1 => Some(format!("{magnitude}*{b}")),
        d if magnitude.is_one() => Some(format!("{b}^{d}")),
        d => Some(format!("{magnitude}*{b}^{d}")),
    };
    let parameter_part = if monomial.is_empty() {
        None
    } else {
        Some(monomial.render())
    };
    if parameter_part.is_none() {
        return match b_part {
            Some(text) => text,
            None => magnitude.to_string(),
        };
    }
    let mut parts: Vec<String> = Vec::new();
    if b_degree == 0 && !magnitude.is_one() {
        parts.push(magnitude.to_string());
    }
    if let Some(text) = b_part {
        parts.push(text);
    }
    if let Some(text) = parameter_part {
        parts.push(text);
    }
    parts.join("*")
}

pub(crate) fn render_weighted(poly: &BasePoly, quantity: &Quantity, base: Base) -> String {
    match poly.render_factor(base) {
        None => quantity.render(),
        Some(factor) => format!("{factor}*{}", quantity.render()),
    }
}

fn render_monomial_weighted(poly: &BasePoly, monomial: &Monomial, base: Base) -> String {
    let body = monomial.render();
    match poly.render_factor(base) {
        None => body,
        Some(factor) => format!("{factor}*{body}"),
    }
}

/// A monomial: a canonically ordered multiset of [`Quantity`] factors.
///
/// The keys of a [`LinearEquation`] are monomials, not bare quantities, so a
/// residual of the form `W*C` can be represented and a pivot `a := L` can be
/// substituted *inside* it (`m*a ↦ m*L`).  The representation is canonical:
/// the factors are sorted by [`Quantity`]'s total order, so two equal monomials
/// are the same key regardless of construction order.
///
/// The admitted derivation class is degree ≤ 2 (`W*C`, `W*P`, ...).  Higher
/// degrees are represented exactly rather than dropped, so a substitution can
/// never silently lose a factor; [`Monomial::is_admitted`] names the class the
/// solver is designed for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Monomial {
    factors: Vec<Quantity>,
}

impl Monomial {
    /// The identity monomial (no factors).  Multiplying by it leaves a monomial
    /// unchanged; it is the "coefficient-only" rest a residual term leaves when
    /// its quantity factors have all been stripped.
    pub fn identity() -> Monomial {
        Monomial {
            factors: Vec::new(),
        }
    }

    /// Whether this is the identity monomial.
    pub fn is_identity(&self) -> bool {
        self.factors.is_empty()
    }

    /// The singleton monomial `q`.
    pub fn of(quantity: Quantity) -> Monomial {
        Monomial {
            factors: vec![quantity],
        }
    }

    /// The product `a*b`, canonically ordered.
    pub fn product(left: &Quantity, right: &Quantity) -> Monomial {
        Monomial::from_factors(vec![left.clone(), right.clone()])
    }

    /// A monomial from its factors, sorted into canonical order.
    pub fn from_factors(mut factors: Vec<Quantity>) -> Monomial {
        factors.sort();
        Monomial { factors }
    }

    /// The number of factors (0 is the multiplicative identity).
    pub fn degree(&self) -> usize {
        self.factors.len()
    }

    /// Whether this monomial is in the admitted degree ≤ 2 class.
    pub fn is_admitted(&self) -> bool {
        !self.factors.is_empty() && self.factors.len() <= 2
    }

    pub fn factors(&self) -> &[Quantity] {
        &self.factors
    }

    /// The quantity, when this is a degree-1 monomial.
    pub fn as_quantity(&self) -> Option<&Quantity> {
        match self.factors.as_slice() {
            [quantity] => Some(quantity),
            _ => None,
        }
    }

    /// Whether `quantity` is a factor.
    pub fn contains(&self, quantity: &Quantity) -> bool {
        self.factors.iter().any(|factor| factor == quantity)
    }

    /// Remove one occurrence of `quantity`.  The result is the identity
    /// monomial (empty) when the removed factor was the only one.
    pub fn without(&self, quantity: &Quantity) -> Monomial {
        let mut factors = self.factors.clone();
        if let Some(position) = factors.iter().position(|factor| factor == quantity) {
            factors.remove(position);
        }
        Monomial { factors }
    }

    /// The product of two monomials (concatenate and canonicalise).
    pub fn mul(&self, other: &Monomial) -> Monomial {
        let mut factors = Vec::with_capacity(self.factors.len() + other.factors.len());
        factors.extend_from_slice(&self.factors);
        factors.extend_from_slice(&other.factors);
        Monomial::from_factors(factors)
    }

    /// Render the factors joined by `*`.  A degree-1 monomial renders exactly as
    /// its quantity, so the monomial representation is invisible to existing
    /// degree-1 consumers.
    pub fn render(&self) -> String {
        self.factors
            .iter()
            .map(Quantity::render)
            .collect::<Vec<_>>()
            .join("*")
    }
}

/// A linear form `Σ coefficient(monomial) * monomial = 0` with coefficients in
/// `Z[B]`, preserving first-insertion order for deterministic rendering.
///
/// The keys are [`Monomial`]s.  Every existing decoded relation is degree 1, so
/// [`LinearEquation::add_term`] and [`LinearEquation::coefficient`] keep their
/// quantity-level meaning; the monomial surface is used when a ghost weight is a
/// factor (`W*C`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinearEquation {
    terms: Vec<(Monomial, BasePoly)>,
}

impl LinearEquation {
    pub fn zero() -> LinearEquation {
        LinearEquation::default()
    }

    /// Add `coefficient * quantity` (the singleton monomial).
    pub fn add_term(&mut self, quantity: Quantity, coefficient: BasePoly) {
        self.add_monomial(Monomial::of(quantity), coefficient);
    }

    /// Add `coefficient * monomial`.
    pub fn add_monomial(&mut self, monomial: Monomial, coefficient: BasePoly) {
        if coefficient.is_zero() {
            return;
        }
        if monomial.factors.is_empty() {
            // The equations in this module never carry a constant term.
            debug_assert!(false, "a constant monomial cannot be added to a relation");
            return;
        }
        if let Some((_, existing)) = self.terms.iter_mut().find(|(m, _)| *m == monomial) {
            let updated = existing.add(&coefficient);
            *existing = updated;
            if existing.is_zero() {
                self.terms.retain(|(m, _)| *m != monomial);
            }
        } else {
            self.terms.push((monomial, coefficient));
        }
    }

    /// The coefficient of the singleton monomial `quantity`.
    pub fn coefficient(&self, quantity: &Quantity) -> Option<&BasePoly> {
        self.coefficient_of(&Monomial::of(quantity.clone()))
    }

    /// The coefficient of an arbitrary monomial.
    pub fn coefficient_of(&self, monomial: &Monomial) -> Option<&BasePoly> {
        self.terms
            .iter()
            .find(|(m, _)| m == monomial)
            .map(|(_, p)| p)
    }

    /// The full monomial terms, in insertion order.
    pub fn terms(&self) -> &[(Monomial, BasePoly)] {
        &self.terms
    }

    /// The degree-1 terms as `(quantity, coefficient)`.  This is the view every
    /// decode-level consumer uses: those relations never carry a ghost product.
    pub fn quantity_terms(&self) -> impl Iterator<Item = (&Quantity, &BasePoly)> {
        self.terms.iter().filter_map(|(monomial, coefficient)| {
            monomial
                .as_quantity()
                .map(|quantity| (quantity, coefficient))
        })
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Whether `quantity` occurs as a factor of any term (including inside a
    /// degree-2 monomial `W*quantity`).
    pub fn mentions(&self, quantity: &Quantity) -> bool {
        self.terms
            .iter()
            .any(|(monomial, _)| monomial.contains(quantity))
    }

    pub fn add(&self, other: &LinearEquation) -> LinearEquation {
        let mut result = self.clone();
        for (monomial, coefficient) in &other.terms {
            result.add_monomial(monomial.clone(), coefficient.clone());
        }
        result
    }

    pub fn scale(&self, factor: &BasePoly) -> LinearEquation {
        let mut result = LinearEquation::zero();
        for (monomial, coefficient) in &self.terms {
            result.add_monomial(monomial.clone(), coefficient.mul(factor));
        }
        result
    }

    /// Multiply every term by `monomial`: `(Σ c*m) * g = Σ c*(m*g)`.
    pub fn multiply_monomial(&self, monomial: &Monomial) -> LinearEquation {
        let mut result = LinearEquation::zero();
        for (term, coefficient) in &self.terms {
            result.add_monomial(term.mul(monomial), coefficient.clone());
        }
        result
    }

    /// Substitute `pivot := replacement` everywhere the pivot appears,
    /// distributing inside a monomial: `m*pivot ↦ m*replacement`.
    ///
    /// This is the operation that makes a fact usable at `W * fact`: the
    /// equation is linear over monomials, and substituting into a monomial is
    /// exact (no division, no degree cap).
    pub fn substitute(&self, pivot: &Quantity, replacement: &LinearEquation) -> LinearEquation {
        let mut result = LinearEquation::zero();
        for (monomial, coefficient) in &self.terms {
            if monomial.contains(pivot) {
                let rest = monomial.without(pivot);
                for (target, target_coefficient) in replacement.terms() {
                    result.add_monomial(rest.mul(target), coefficient.mul(target_coefficient));
                }
            } else {
                result.add_monomial(monomial.clone(), coefficient.clone());
            }
        }
        result
    }

    /// A canonical degree-1 quantity -> coefficient map, independent of
    /// insertion order.  Degree-2 ghost products are not part of this view; use
    /// [`LinearEquation::canonical_monomials`] when they may occur.
    pub fn canonical(&self) -> BTreeMap<Quantity, BasePoly> {
        let mut map: BTreeMap<Quantity, BasePoly> = BTreeMap::new();
        for (quantity, coefficient) in self.quantity_terms() {
            let entry = map.entry(quantity.clone()).or_default();
            let updated = entry.add(coefficient);
            *entry = updated;
        }
        map.retain(|_, coefficient| !coefficient.is_zero());
        map
    }

    /// A canonical monomial -> coefficient map, independent of insertion order.
    pub fn canonical_monomials(&self) -> BTreeMap<Monomial, BasePoly> {
        let mut map: BTreeMap<Monomial, BasePoly> = BTreeMap::new();
        for (monomial, coefficient) in &self.terms {
            let entry = map.entry(monomial.clone()).or_default();
            let updated = entry.add(coefficient);
            *entry = updated;
        }
        map.retain(|_, coefficient| !coefficient.is_zero());
        map
    }

    pub fn same_as(&self, other: &LinearEquation) -> bool {
        self.canonical_monomials() == other.canonical_monomials()
    }

    /// Render as `lhs = rhs`.  The leading coefficient of each quantity decides
    /// its side; `order` decides the presentation sequence.
    pub fn render_with(&self, base: Base, order: &[Quantity]) -> String {
        let mut lhs = Vec::new();
        let mut rhs = Vec::new();
        for quantity in order {
            let Some(coefficient) = self.coefficient(quantity) else {
                continue;
            };
            match coefficient.leading_sign() {
                1 => lhs.push(render_weighted(coefficient, quantity, base)),
                -1 => rhs.push(render_weighted(&coefficient.neg(), quantity, base)),
                _ => {}
            }
        }
        format!("{} = {}", lhs.join(" + "), rhs.join(" + "))
    }

    /// Render as `lhs = rhs` over a monomial order.  This is the renderer a
    /// ghost-bearing residual uses (`W*C` is a degree-2 key).
    pub fn render_monomials_with(&self, base: Base, order: &[Monomial]) -> String {
        let mut lhs = Vec::new();
        let mut rhs = Vec::new();
        for monomial in order {
            let Some(coefficient) = self.coefficient_of(monomial) else {
                continue;
            };
            match coefficient.leading_sign() {
                1 => lhs.push(render_monomial_weighted(coefficient, monomial, base)),
                -1 => rhs.push(render_monomial_weighted(&coefficient.neg(), monomial, base)),
                _ => {}
            }
        }
        format!("{} = {}", lhs.join(" + "), rhs.join(" + "))
    }
}

/// A multi-channel conservation `R = Σ_k w_k * q_k`, with `m` and the weights
/// read from a composed relation rather than chosen by a routine name
/// (T11.6.3).  The low-word and high-word boundaries of a 64x64->128 accumulate
/// are the `B^0` and `B^1` channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiChannelInvariant {
    pub residual: Quantity,
    pub channels: Vec<(BasePoly, Quantity)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiChannelRefusal {
    ResidualAbsent {
        residual: Quantity,
    },
    ResidualNotUnit {
        residual: Quantity,
        coefficient: BasePoly,
    },
    Empty,
}

impl MultiChannelInvariant {
    /// Read the channel count and weights directly from `relation`.  The
    /// residual's coefficient must be `+1` or `-1`; every other term becomes a
    /// channel whose coefficient is its weight.
    pub fn read_from(
        relation: &LinearEquation,
        residual: &Quantity,
    ) -> Result<MultiChannelInvariant, MultiChannelRefusal> {
        let coefficient = relation.coefficient(residual).cloned().ok_or_else(|| {
            MultiChannelRefusal::ResidualAbsent {
                residual: residual.clone(),
            }
        })?;
        let unit = coefficient
            .as_constant()
            .filter(|c| c.is_one() || c.is_minus_one())
            .ok_or_else(|| MultiChannelRefusal::ResidualNotUnit {
                residual: residual.clone(),
                coefficient: coefficient.clone(),
            })?;
        let unit_negated = unit.neg();
        let channels: Vec<(BasePoly, Quantity)> = relation
            .quantity_terms()
            .filter(|(quantity, _)| *quantity != residual)
            .map(|(quantity, weight)| (weight.scale_int(&unit_negated), quantity.clone()))
            .filter(|(weight, _)| !weight.is_zero())
            .collect();
        if channels.is_empty() {
            return Err(MultiChannelRefusal::Empty);
        }
        Ok(MultiChannelInvariant {
            residual: residual.clone(),
            channels,
        })
    }

    pub fn m(&self) -> usize {
        self.channels.len()
    }

    pub fn weights(&self) -> Vec<BasePoly> {
        self.channels
            .iter()
            .map(|(weight, _)| weight.clone())
            .collect()
    }

    pub fn render_with(&self, base: Base) -> String {
        let rhs: Vec<String> = self
            .channels
            .iter()
            .map(|(weight, quantity)| render_weighted(weight, quantity, base))
            .collect();
        format!("{} = {}", self.residual.render(), rhs.join(" + "))
    }
}

/// Split a value name `base@n` into the base and the version `n`.
pub(crate) fn split_version(name: &str) -> Option<(&str, usize)> {
    let at = name.rfind('@')?;
    let (base, rest) = name.split_at(at);
    if base.is_empty() {
        return None;
    }
    let version = rest[1..].parse::<usize>().ok()?;
    Some((base, version))
}
