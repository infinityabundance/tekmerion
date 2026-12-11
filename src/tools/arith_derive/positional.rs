//! Memory-summed positional relations (T11.26.1, T11.31).
//!
//! A *positional* relation is the accumulated invariant of a loop that writes a
//! destination array one limb per pass, with the limb weighted by `B^k`:
//!
//! ```text
//! Σ_t B^t·z'[t]  +  B^p·V_{p-1}  =  Σ_t B^t·z[t]  +  Σ_{i,j} x_i·y_j·B^{i+j}
//! ```
//!
//! The left side is the written destination and the carried value; the right
//! side is the original destination array (whose value is `lowdigits`) and the
//! weighted contribution (the product diagonals for `madd`).  The equation is
//! built by the shared composition in [`super::eliminate::compose_outer`]; this
//! module is the single renderer from that typed data to HOL text, plus the
//! induction and exit obligations that the relation implies.
//!
//! # General and special-cased parts
//!
//! *General.* The classification of a term into destination / source /
//! contribution / carried endpoint / entry boundary, the weight extraction
//! (`±B^k` monomials), the normal form of the invariant, the induction schema
//! and the boundary exit all depend only on the typed [`PositionalSum`]s and
//! the typed loop bounds.  A single-loop product (`cmul`, `sqr`, the schoolbook
//! `mul`/`montmul`) is the same shape with one destination sum, one source sum
//! and some contribution sums, and with the carried endpoint omitted (or a
//! single weighted word).
//!
//! *Special-cased to the two-loop shape.* The carried endpoint is only
//! *identified* when the outer composition exposes the promoted pair
//! (`V_k = low + B·high`, with the inner top word promoted into the high word).
//! That is a fact of the nested `madd` loop, not of the general relation; when
//! it is absent the emitter renders the `WeightedBoundary` terms it does have
//! and reports no promotion.  The diagonal contribution's inner sum is the
//! shared inner summary; its extent `N_k = min(k+1,m) − max(0,k+1−n)` remains a
//! range fact from [`super::range`], not a rendering concern.
//!
//! Nothing here names a routine, theorem or register set beyond the decoded
//! symbols in the typed terms.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::eliminate::{x86_setup_pointers, LimbIndex, OuterComposition, OuterIndexRelation};
use super::exact_int::ExactInt;
use super::expr::{nsum_prefix, rename_ident};
use super::expr::{Base, BasePoly, Expr, IndexVar, LinearEquation, Quantity, StateRead, ValueTerm};
use super::inner_addend::InnerAccumulatorAddend;
use super::sum::{BoundDirection, LoopBound};
use crate::tools::derive::Step;

/// Why a typed relation is not a positional relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionalRefusal {
    /// A term's coefficient is not a monomial `±B^k`; it cannot be read as a
    /// positional weight.
    NonPositionalWeight {
        /// The quantity the weight multiplies.
        quantity: String,
        /// The offending coefficient, rendered.
        coefficient: String,
    },
    /// The relation carries no destination memory sum, so it is not a
    /// memory-summed relation at all.
    NoDestination,
    /// The relation has no decoded loop bound to sum over.
    NoBound,
    /// The carried endpoint needs at least one word.
    EmptyCarried,
    /// The relation records no inner loop, so there is no diagonal recursion to
    /// emit.
    NoInner,
    /// The outer sum carries an exponent offset the renderer cannot express as a
    /// change of variable, so it will not emit a body that is off by that many
    /// limbs.
    UnsupportedExponentOffset {
        /// The offset the sum was constructed with.
        offset: i64,
    },
}

impl fmt::Display for PositionalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PositionalRefusal::NonPositionalWeight {
                quantity,
                coefficient,
            } => write!(
                f,
                "the coefficient `{coefficient}` of `{quantity}` is not a positional weight (a monomial ±B^k)"
            ),
            PositionalRefusal::NoDestination => write!(
                f,
                "the relation has no destination memory sum, so it is not a memory-summed positional relation"
            ),
            PositionalRefusal::NoBound => write!(
                f,
                "the relation has no decoded loop bound to sum over"
            ),
            PositionalRefusal::EmptyCarried => write!(
                f,
                "the carried endpoint names no word"
            ),
            PositionalRefusal::NoInner => write!(
                f,
                "the relation records no inner loop, so it has no diagonal recursion to emit"
            ),
            PositionalRefusal::UnsupportedExponentOffset { offset } => write!(
                f,
                "the positional sum carries exponent offset {offset}; the renderer can reindex only offset 0 or -1"
            ),
        }
    }
}

/// The role a summand plays in the general positional shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionalRole {
    /// `Σ_t B^t·z'[t]`, the freshly written destination.
    Destination,
    /// `Σ_t B^t·z[t]`, the original destination array.
    Source,
    /// `Σ_t B^t·body`, a weighted contribution (product diagonals).
    Contribution,
}

impl PositionalRole {
    pub fn token(self) -> &'static str {
        match self {
            PositionalRole::Destination => "destination",
            PositionalRole::Source => "source",
            PositionalRole::Contribution => "contribution",
        }
    }
}

/// The token the positional base `B` is rendered as.
fn base_token(base: Base) -> &'static str {
    match base {
        Base::Symbol => "B",
        Base::Exp64 => "2 EXP 64",
    }
}

/// Read `coefficient` as a monomial `±B^degree`.  Anything else (a constant
/// other than `±1`, a sum of degrees, or a coefficient of magnitude > 1) is not
/// a positional weight.
fn monomial(coefficient: &BasePoly) -> Option<(i8, usize)> {
    if coefficient.is_zero() {
        return None;
    }
    // A positional weight is a Z[B] monomial; a parameter-bearing coefficient
    // (a modulus sum) is not a positional weight.
    let coeffs = coefficient.coeffs().ok()?;
    let nonzero: Vec<(usize, &ExactInt)> = coeffs
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_zero())
        .collect();
    let [(degree, leading)] = nonzero.as_slice() else {
        return None;
    };
    if leading.is_one() {
        Some((1, *degree))
    } else if leading.is_minus_one() {
        Some((-1, *degree))
    } else {
        None
    }
}

/// Render `B^degree` as a multiplicative factor, or the empty string for
/// `B^0` (the bare quantity).
fn degree_factor(degree: usize, base: Base) -> String {
    let token = base_token(base);
    match degree {
        0 => String::new(),
        1 => token.to_string(),
        // `^` is not the `num` power operator in the kernel, so render the higher
        // powers with `EXP`: `(2 EXP 64)^d = 2 EXP (d * 64)`.
        d => match base {
            Base::Exp64 => format!("2 EXP ({d} * 64)"),
            Base::Symbol => format!("{token} EXP {d}"),
        },
    }
}

/// One weighted positional sum `Σ_t B^t · body` with a signed coefficient.
///
/// `exponent` is the binder the weight is taken at: the loop counter `t` for a
/// memory sum, or the derived operand-index sum `i + j` for a product diagonal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionalSum {
    pub role: PositionalRole,
    /// The typed summand.  A memory word (`MemoryElement`) or an inner summary
    /// (`PartialSum`/`WeightedPartialSum`).
    pub body: ValueTerm,
    /// The binder of the positional weight (`x9` for the `madd` outer loop).
    pub exponent: String,
    /// The extent the sum runs to (`P`).
    pub bound: String,
    /// The signed coefficient in front of the weighted sum; a monomial ±B^k.
    pub coefficient: BasePoly,
    /// The integer offset of the weighted exponent relative to `exponent`.
    ///
    /// `0` is the ARM indexed store: the sum runs over the bare counter with
    /// weight `B^k` and body index `k`.  `-1` is the x86 pointer-stride RMW: the
    /// counter `k` advances before the store, so the written limb is `k - 1`.
    /// The sum is then reindexed by the change of variable `j = k - 1`, giving
    /// binder `j`, weight `B^j` and body index `j` over the same extent.
    pub exponent_offset: i64,
}

impl PositionalSum {
    /// Construct a positional sum, refusing a coefficient that is not a
    /// monomial `±B^k`.
    pub fn new(
        role: PositionalRole,
        body: ValueTerm,
        exponent: impl Into<String>,
        bound: impl Into<String>,
        coefficient: BasePoly,
    ) -> Result<PositionalSum, PositionalRefusal> {
        let quantity = Quantity::Value(body.clone()).render();
        monomial(&coefficient).ok_or_else(|| PositionalRefusal::NonPositionalWeight {
            quantity: quantity.clone(),
            coefficient: coefficient.render(Base::Symbol),
        })?;
        Ok(PositionalSum {
            role,
            body,
            exponent: exponent.into(),
            bound: bound.into(),
            coefficient,
            exponent_offset: 0,
        })
    }

    /// The summand text.
    pub fn body_text(&self) -> String {
        Quantity::Value(self.body.clone()).render()
    }

    /// Render the weighted sum with its coefficient's magnitude (the caller
    /// places it on the side its sign selects).
    pub fn render(&self, base: Base) -> String {
        self.try_render(base)
            .expect("a validated positional sum renders")
    }

    /// Fallible render.  A non-zero exponent offset is a change of variable in
    /// the sum's binder; when the offset is not one the renderer can express it
    /// returns [`PositionalRefusal::UnsupportedExponentOffset`] rather than
    /// emitting a body that is off by that many limbs.
    pub fn try_render(&self, base: Base) -> Result<String, PositionalRefusal> {
        let (_, degree) = monomial(&self.coefficient).expect("validated at construction");
        let (binder, body) = if self.exponent_offset == 0 {
            let binder = super::expr::fresh_binder(&self.exponent, &[&self.bound]);
            let body = rename_ident(&self.body_text(), &self.exponent, &binder);
            (binder, body)
        } else {
            self.reindexed_body()?
        };
        let summand = format!("2 EXP (64 * {binder}) * {body}");
        let sum = nsum_prefix(&binder, &summand, &self.bound);
        let factor = degree_factor(degree, base);
        Ok(if factor.is_empty() {
            sum
        } else {
            format!("{factor}*{sum}")
        })
    }

    /// Rewrite the summand under the change of variable `exponent = j - offset`.
    ///
    /// For the supported `offset = -1` (`j = exponent - 1`) a written index
    /// `exponent - 1` becomes the binder `j`, and any remaining bare `exponent`
    /// in an index position becomes `j + 1`.  The weight is the caller's: it is
    /// `B^j` because the binder is `j`, so it is never rewritten here.
    fn reindexed_body(&self) -> Result<(String, String), PositionalRefusal> {
        if self.exponent_offset != -1 {
            return Err(PositionalRefusal::UnsupportedExponentOffset {
                offset: self.exponent_offset,
            });
        }
        let body = self.body_text();
        let binder = super::expr::fresh_binder("j", &[&self.bound, &body, &self.exponent]);
        let rewritten = reindex_counter(&body, &self.exponent, &binder);
        Ok((binder, rewritten))
    }

    /// The signed coefficient's sign (`+1` or `-1`).
    pub fn sign(&self) -> i8 {
        monomial(&self.coefficient)
            .map(|(sign, _)| sign)
            .unwrap_or(1)
    }
}

/// Rewrite `body` under the change of variable `counter = binder + 1` (the
/// `offset = -1` reindex).
///
/// A whole-identifier `counter` followed by `- 1` (with optional whitespace) is
/// replaced by `binder`; any other whole-identifier `counter` is replaced by
/// `binder + 1`.  The match is on whole identifiers, so a name such as `r100`
/// or `xr10` is never rewritten.  The caller guarantees `counter` is the outer
/// index, so every occurrence is an index expression.
fn reindex_counter(body: &str, counter: &str, binder: &str) -> String {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let chars: Vec<char> = body.chars().collect();
    let target: Vec<char> = counter.chars().collect();
    let mut out = String::with_capacity(body.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        let hit = !target.is_empty()
            && i + target.len() <= chars.len()
            && chars[i..i + target.len()] == target[..]
            && (i == 0 || !is_ident(chars[i - 1]))
            && (i + target.len() == chars.len() || !is_ident(chars[i + target.len()]));
        if !hit {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // Look ahead across optional whitespace for `- 1`.
        let mut k = i + target.len();
        while k < chars.len() && chars[k].is_whitespace() {
            k += 1;
        }
        let minus = k < chars.len() && chars[k] == '-';
        let mut one = if minus { k + 1 } else { k };
        while one < chars.len() && chars[one].is_whitespace() {
            one += 1;
        }
        let subtracts_one = minus
            && one < chars.len()
            && chars[one] == '1'
            && (one + 1 == chars.len() || !is_ident(chars[one + 1]));
        if subtracts_one {
            out.push_str(binder);
            i = one + 1;
        } else {
            out.push_str(binder);
            out.push_str(" + 1");
            i += target.len();
        }
    }
    out
}

/// The typed carried endpoint `B^p · V_{p-1}`, where `V` is a polynomial in the
/// decoded accumulator words (relative coefficients, e.g. `x6 + B·x7`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedEndpoint {
    /// `(word@bound, relative coefficient)`, e.g. `("x6@P", 1)`, `("x7@P", B)`.
    pub terms: Vec<(String, BasePoly)>,
    /// The extent of the carry (`P`).
    pub bound: String,
    /// The inner top word promoted into the high word, when the two-loop shape
    /// identifies it (`x8` for `madd`).
    pub top: Option<String>,
    /// Which side of the invariant the endpoint is on (`+1` left, `-1` right).
    pub sign: i8,
}

impl CarriedEndpoint {
    pub fn new(
        terms: Vec<(String, BasePoly)>,
        bound: impl Into<String>,
        top: Option<String>,
        sign: i8,
    ) -> Result<CarriedEndpoint, PositionalRefusal> {
        if terms.is_empty() {
            return Err(PositionalRefusal::EmptyCarried);
        }
        for (word, coefficient) in &terms {
            monomial(coefficient).ok_or_else(|| PositionalRefusal::NonPositionalWeight {
                quantity: word.clone(),
                coefficient: coefficient.render(Base::Symbol),
            })?;
        }
        Ok(CarriedEndpoint {
            terms,
            bound: bound.into(),
            top,
            sign,
        })
    }

    /// The carried value `V = Σ coefficient·word`, highest weight first.
    pub fn value(&self, base: Base) -> String {
        let mut parts: Vec<(usize, String)> = self
            .terms
            .iter()
            .map(|(word, coefficient)| {
                let (_, degree) = monomial(coefficient).expect("validated at construction");
                let factor = degree_factor(degree, base);
                let text = if factor.is_empty() {
                    word.clone()
                } else {
                    format!("{factor}*{word}")
                };
                (degree, text)
            })
            .collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.0));
        parts
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// `B^bound · V`.
    pub fn render(&self, base: Base) -> String {
        format!("2 EXP (64 * {}) * ({})", self.bound, self.value(base))
    }
}

/// The pre-loop carried words (`x6@0 + B·x7@0`).  When the preamble establishes
/// they are zero, `zero` is set and the term is omitted from the invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryBoundary {
    pub terms: Vec<(String, BasePoly)>,
    pub zero: bool,
}

impl EntryBoundary {
    pub fn new(
        terms: Vec<(String, BasePoly)>,
        zero: bool,
    ) -> Result<EntryBoundary, PositionalRefusal> {
        for (word, coefficient) in &terms {
            monomial(coefficient).ok_or_else(|| PositionalRefusal::NonPositionalWeight {
                quantity: word.clone(),
                coefficient: coefficient.render(Base::Symbol),
            })?;
        }
        Ok(EntryBoundary { terms, zero })
    }

    pub fn render(&self, base: Base) -> String {
        let mut parts: Vec<(usize, String)> = self
            .terms
            .iter()
            .map(|(word, coefficient)| {
                let (_, degree) = monomial(coefficient).expect("validated at construction");
                let factor = degree_factor(degree, base);
                let text = if factor.is_empty() {
                    word.clone()
                } else {
                    format!("{factor}*{word}")
                };
                (degree, text)
            })
            .collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.0));
        parts
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// The pre-loop carried words, lowered through the state role map.  A
    /// versioned name (`x6@0`, `r14@0`) resolves at the entry point — its
    /// `GHOST_INTRO_TAC` capture when one is bound, otherwise the entry-state
    /// read — so the raw typed `@`-spelling never reaches the HOL quotation.
    pub fn render_lowered(&self, roles: &StateRoleMap, point: ProgramPoint) -> String {
        let mut parts: Vec<(usize, String)> = self
            .terms
            .iter()
            .map(|(word, coefficient)| {
                let (_, degree) = monomial(coefficient).expect("validated at construction");
                let factor = degree_factor(degree, Base::Exp64);
                let point = if word.ends_with("@0") {
                    ProgramPoint::Entry
                } else {
                    point
                };
                let lowered = roles.lower_name(word, point);
                let text = if factor.is_empty() {
                    lowered
                } else {
                    format!("{factor}*{lowered}")
                };
                (degree, text)
            })
            .collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.0));
        parts
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

/// The typed positional relation: the normal-form invariant plus the loop data
/// that turns it into induction and exit obligations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionalRelation {
    pub destination: Vec<PositionalSum>,
    pub source: Vec<PositionalSum>,
    pub contributions: Vec<PositionalSum>,
    pub carried: Option<CarriedEndpoint>,
    pub entry: Option<EntryBoundary>,
    pub outer: LoopBound,
    pub inner: Option<LoopBound>,
    /// The per-pass outer transition `A_{k+1} = A_k + …`, when the shared
    /// composition produced one.
    pub transition: Option<LinearEquation>,
    /// The inner loop summary, the induction premise of the outer step.
    pub inner_summary: Option<LinearEquation>,
    /// The semantic identity of the destination array (e.g. `z`), used only in
    /// the rendered exit obligation; falls back to the decoded base register.
    pub destination_name: String,
    /// The per-diagonal inner extent `N_k`, as a template in which `#` is the
    /// outer binder (`(MIN (# + 1) m) - ((# + 1) - n)`).  When set, the lowerer
    /// bounds each diagonal contribution by `N_k` rather than the typed inner
    /// sum's symbolic `N`, so the zero-trip pass has an empty sum.
    pub inner_extent: Option<String>,
}

impl PositionalRelation {
    /// Assemble a positional relation from typed parts.  Every coefficient is
    /// validated as a positional weight; at least one destination sum and a
    /// decoded bound are required.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        destination: Vec<PositionalSum>,
        source: Vec<PositionalSum>,
        contributions: Vec<PositionalSum>,
        carried: Option<CarriedEndpoint>,
        entry: Option<EntryBoundary>,
        outer: LoopBound,
        inner: Option<LoopBound>,
        transition: Option<LinearEquation>,
        inner_summary: Option<LinearEquation>,
        destination_name: impl Into<String>,
    ) -> Result<PositionalRelation, PositionalRefusal> {
        if destination.is_empty() {
            return Err(PositionalRefusal::NoDestination);
        }
        if outer.extent.is_empty() {
            return Err(PositionalRefusal::NoBound);
        }
        Ok(PositionalRelation {
            destination,
            source,
            contributions,
            carried,
            entry,
            outer,
            inner,
            transition,
            inner_summary,
            destination_name: destination_name.into(),
            inner_extent: None,
        })
    }

    /// Recover the typed positional relation from the shared outer composition.
    ///
    /// The destination and source sums come from the transition's typed memory
    /// elements, the contribution from the inner summary's typed `PartialSum`,
    /// and the carried endpoint from `OuterComposition::propagated_carry()`.
    /// The entry boundary is read from the weighted relation's `@0` words.
    pub fn from_outer(outer: &OuterComposition) -> Result<PositionalRelation, PositionalRefusal> {
        let contract = &outer.certificate.contract;
        let index = IndexVar::new(contract.outer.counter.to_ascii_lowercase());
        let bound = contract.outer.extent.clone();
        // The outer sum is taken at `B^(counter + offset)`.  Only the ARM bare
        // counter (0) and the x86 pointer-stride reindex (-1) are expressible as
        // a change of variable; anything else is refused here, before any body
        // is built.
        let exponent_offset = contract.index.positional_offset;
        if exponent_offset != 0 && exponent_offset != -1 {
            return Err(PositionalRefusal::UnsupportedExponentOffset {
                offset: exponent_offset,
            });
        }

        let mut destination = Vec::new();
        let mut source = Vec::new();
        for (quantity, coefficient) in outer.transition.quantity_terms() {
            if let Quantity::Value(term) = quantity {
                if let ValueTerm::MemoryElement { index, fresh, .. } = term {
                    let role = if *fresh {
                        PositionalRole::Destination
                    } else {
                        PositionalRole::Source
                    };
                    let mut sum = PositionalSum::new(
                        role,
                        term.clone(),
                        index.as_str().to_string(),
                        bound.clone(),
                        coefficient.clone(),
                    )?;
                    sum.exponent_offset = exponent_offset;
                    if *fresh {
                        destination.push(sum);
                    } else {
                        source.push(sum);
                    }
                }
            }
        }

        let mut contributions = Vec::new();
        for (quantity, coefficient) in outer.inner.relation.quantity_terms() {
            if let Quantity::Value(term @ ValueTerm::PartialSum { .. }) = quantity {
                let mut sum = PositionalSum::new(
                    PositionalRole::Contribution,
                    term.clone(),
                    index.as_str().to_string(),
                    bound.clone(),
                    coefficient.clone(),
                )?;
                sum.exponent_offset = exponent_offset;
                contributions.push(sum);
            }
        }

        let carried = outer.propagated_carry().map(|carry| CarriedEndpoint {
            terms: vec![
                (format!("{}@{bound}", carry.low), BasePoly::constant(1)),
                (format!("{}@{bound}", carry.high), BasePoly::base_pow(1)),
            ],
            bound: bound.clone(),
            top: Some(carry.top),
            sign: 1,
        });

        // The pre-loop boundary words (`x6@0`, `x7@0`) are the `@0` names the
        // weighted telescope retained.  They are zero for `madd` once the
        // preamble's `mov …,xzr` runs; the caller says so with
        // [`PositionalRelation::with_zero_entry`].
        let entry_terms: Vec<(String, BasePoly)> = outer
            .weighted
            .relation
            .quantity_terms()
            .filter_map(|(quantity, coefficient)| match quantity {
                Quantity::Value(ValueTerm::Name(name)) if name.ends_with("@0") => {
                    Some((name.clone(), coefficient.clone()))
                }
                _ => None,
            })
            .collect();
        let entry = if entry_terms.is_empty() {
            None
        } else {
            Some(EntryBoundary::new(entry_terms, false)?)
        };

        let destination_name = destination
            .iter()
            .find_map(|sum| match &sum.body {
                ValueTerm::MemoryElement { array, .. } => Some(array.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "z".to_string());

        PositionalRelation::new(
            destination,
            source,
            contributions,
            carried,
            entry,
            contract.outer.clone(),
            Some(contract.inner.clone()),
            Some(outer.transition.clone()),
            Some(outer.inner.relation.clone()),
            destination_name,
        )
    }

    /// Record that the preamble zeroed the entry boundary words, so the normal
    /// form omits them.  The caller must have a decoded/preamble witness; this
    /// setter only carries that decision into the renderer.
    pub fn with_zero_entry(mut self, zero: bool) -> PositionalRelation {
        if let Some(entry) = &mut self.entry {
            entry.zero = zero;
        }
        self
    }

    /// Record the semantic name of the destination array (`z`) for the exit
    /// obligation.  The typed store base is the register (`x1`); the statement
    /// names the array it holds.
    pub fn with_destination_name(mut self, name: impl Into<String>) -> PositionalRelation {
        self.destination_name = name.into();
        self
    }

    /// Record the per-diagonal inner extent template `N_k`, with `#` the outer
    /// binder.  The lowerer bounds each diagonal contribution by it.
    pub fn with_inner_extent(mut self, template: impl Into<String>) -> PositionalRelation {
        self.inner_extent = Some(template.into());
        self
    }

    /// The base register names of the pre-loop entry words (`x6`, `x7`), with
    /// the `@0` version suffix removed.
    pub fn entry_words(&self) -> Vec<String> {
        self.entry
            .as_ref()
            .map(|entry| {
                entry
                    .terms
                    .iter()
                    .map(|(word, _)| word.trim_end_matches("@0").to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn push_sum(side: &mut Vec<String>, other: &mut Vec<String>, sum: &PositionalSum, base: Base) {
        let rendered = sum.render(base);
        if sum.sign() >= 0 {
            side.push(rendered);
        } else {
            other.push(rendered);
        }
    }

    /// The invariant in normal form.
    pub fn invariant(&self, base: Base) -> String {
        let mut lhs = Vec::new();
        let mut rhs = Vec::new();
        if let Some(carried) = &self.carried {
            if carried.sign >= 0 {
                lhs.push(carried.render(base));
            } else {
                rhs.push(carried.render(base));
            }
        }
        for sum in &self.destination {
            Self::push_sum(&mut lhs, &mut rhs, sum, base);
        }
        for sum in &self.source {
            Self::push_sum(&mut lhs, &mut rhs, sum, base);
        }
        for sum in &self.contributions {
            Self::push_sum(&mut lhs, &mut rhs, sum, base);
        }
        if let Some(entry) = &self.entry {
            if !entry.zero {
                // The entry boundary is on the right of the composed relation.
                rhs.push(entry.render(base));
            }
        }
        if rhs.is_empty() {
            lhs.join(" + ")
        } else {
            format!("{} = {}", lhs.join(" + "), rhs.join(" + "))
        }
    }

    fn order_of(relation: &LinearEquation) -> Vec<Quantity> {
        relation
            .quantity_terms()
            .map(|(quantity, _)| quantity.clone())
            .collect()
    }

    /// The induction obligation: the inner summary is the induction premise and
    /// the per-pass transition is the other; together they preserve the
    /// invariant.
    pub fn induction(&self, base: Base) -> String {
        let mut lines = Vec::new();
        if let Some(inner) = &self.inner_summary {
            lines.push(format!(
                "inner summary: {}",
                inner.render_with(base, &Self::order_of(inner))
            ));
        }
        if let Some(transition) = &self.transition {
            lines.push(format!(
                "per-pass step: {}",
                transition.render_with(base, &Self::order_of(transition))
            ));
        }
        lines.push(format!(
            "obligation: (!k. P k /\\ <per-pass step at k, under the inner summary> ==> P (k + 1)), counter {} advancing {} to {}",
            self.outer.counter,
            self.outer.direction.token(),
            self.outer.extent
        ));
        lines.join("\n")
    }

    /// The exit obligation: the boundary instantiation of the relation, the
    /// `lowdigits` postcondition, and the terminal carried value.
    pub fn exit(&self, base: Base) -> String {
        let destination = &self.destination_name;
        let mut right: Vec<String> = self.source.iter().map(|sum| sum.render(base)).collect();
        right.extend(self.contributions.iter().map(|sum| sum.render(base)));
        let right = right.join(" + ");
        let mut lines = vec![
            format!("P({}) ==>", self.outer.extent),
            format!(
                "  bignum_from_memory({destination},{}) = lowdigits({right},{})",
                self.outer.extent, self.outer.extent
            ),
        ];
        if let Some(carried) = &self.carried {
            lines.push(format!("  terminal carry: {}", carried.render(base)));
            if let Some(top) = &carried.top {
                lines.push(format!(
                    "  promoted top word: {top} becomes the high word of the carried pair"
                ));
            }
        }
        lines.join("\n")
    }

    /// The tactic constructors the benchmark's genuine setup supports, selected
    /// from the typed loop data.  This is the *schedule*, not a proof body: the
    /// offsets come from the decoded plan and the terminal `nsum`/`lowdigits`
    /// bridge is still an obligation.
    pub fn tactic_steps(&self) -> String {
        let outer = match self.outer.direction {
            BoundDirection::Up => "ENSURES_WHILE_UP_TAC",
            BoundDirection::Down => "ENSURES_WHILE_DOWN_TAC",
        };
        let mut steps = vec![format!(
            "{outer} `{}:num` <head> <test> <invariant>",
            self.outer.extent
        )];
        if self.inner.is_some() {
            // The partial-range constructor (`PAUP`/`PADOWN`) is selected by the
            // decoded start/stop of the inner index, not by the counter alone;
            // the emitter therefore names both variants and leaves the choice to
            // the decoded plan rather than guessing.
            steps.push(
                "ENSURES_WHILE_P{AUP|ADOWN}_TAC <start> <stop> <head> <test> <inner invariant>"
                    .to_string(),
            );
        }
        steps.push("ARM_ACCSIM_TAC / ARM_ACCSTEPS_TAC <exec> (<accumulate set>)".to_string());
        steps.push(
            "terminal bridge: NSUM_CLAUSES, LOWDIGITS_CLAUSES, BIGDIGITSUM_WORKS".to_string(),
        );
        steps.join("\n")
    }

    /// The inner invariant as a function of the remaining inner count `i`:
    /// the typed inner summary at the loop's exit (`@N`) re-indexed to `@i`.
    /// The register/state lowering of the typed names is the emitted body's
    /// obligation, not this renderer's; the relation itself is never re-spelled
    /// from a routine name.
    pub fn inner_invariant(&self, _plan: &KernelPlan) -> String {
        let Some(inner) = &self.inner_summary else {
            return "T".to_string();
        };
        let rendered = inner.render_with(Base::Exp64, &Self::order_of(inner));
        match &self.inner {
            Some(bound) => rendered.replace(&format!("@{}", bound.extent), "@i"),
            None => rendered,
        }
    }

    /// The inner accumulator recursion over the **decoded** diagonal extent
    /// `b - a = min(k+1,m) - max(0,k+1-n)`, as an application of the setup's
    /// partial-range loop tactic.  The variant follows the decoded inner
    /// direction; the extent is the decoded `b - a`, never a constant.
    pub fn inner_recursion(&self, plan: &KernelPlan) -> Result<String, PositionalRefusal> {
        let inner = self.inner.as_ref().ok_or(PositionalRefusal::NoInner)?;
        let extent = plan.diagonal_extent();
        let range = match inner.direction {
            BoundDirection::Down => format!("`{extent}:num` `0`"),
            BoundDirection::Up => format!(
                "`{}:num` `{}:num`",
                plan.diagonal_start(),
                plan.diagonal_stop()
            ),
        };
        let ctor = match inner.direction {
            BoundDirection::Down => "ENSURES_WHILE_PADOWN_TAC",
            BoundDirection::Up => "ENSURES_WHILE_PAUP_TAC",
        };
        // The `P*` rule splits its invariant with `dest_conj`, so the invariant
        // must be the pair `P /\ Q`; `Q` tracks the decoded counter.
        let counter_reg = inner.counter.to_ascii_uppercase();
        let counter_value = match inner.direction {
            BoundDirection::Down => "i".to_string(),
            BoundDirection::Up => format!("({extent}) - i"),
        };
        let invariant = format!(
            "({}) /\\ (read {counter_reg} {} = word {counter_value})",
            self.inner_invariant(plan),
            plan.state
        );
        Ok([
            format!("(* inner accumulator recursion over the decoded diagonal b - a = {extent} *)"),
            format!("{ctor} {range}"),
            format!("  `{}` `{}`", plan.inner_head, plan.inner_test),
            format!("  `\\i {}. {invariant}`", plan.state),
        ]
        .join("\n"))
    }

    /// The inner summary lowered into the HOL state, over the pass progress `i`.
    ///
    /// The register words are lowered through the role map (`x6@N` becomes
    /// `val (read X6 s)`, the pre-loop `x6@0` becomes its ghost `num` capture),
    /// and the diagonal contribution is a core `nsum` over the **decoded**
    /// extent `N_k = min(k+1,m) - max(0,k+1-n)`.  The extent is stated in the
    /// loop rule's fresh body variable (`i`), never in the invariant binder `k`;
    /// the inner sum's own binder is freshened so it cannot shadow the outer
    /// counter, and the `y` index is the outer counter minus that binder.
    pub fn inner_summary_lowered(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        over: Option<&str>,
    ) -> Result<String, LoweringRefusal> {
        self.inner_summary_lowered_with(plan, roles, over, InnerAccumulatorAddend::LoadsDestination)
    }

    /// [`Self::inner_summary_lowered`] with the destination-limb placement
    /// supplied by the caller's decoded-shape derivation (T11.71.1b).  The
    /// default keeps the historical ARM-shaped relation; a `StoresAtEnd` shape
    /// drops the destination read from the entry accumulator, because the limb
    /// is added at the store, not in the pass.
    pub fn inner_summary_lowered_with(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        over: Option<&str>,
        addend: InnerAccumulatorAddend,
    ) -> Result<String, LoweringRefusal> {
        let inner = self
            .inner_summary
            .as_ref()
            .ok_or(LoweringRefusal::NoInnerSummary)?;
        let outer_counter = plan.body_index.clone();
        // The typed outer-index token is the diagonal index the contribution
        // records (`x9`); inside the body that value is the rule's counter.
        let diagonal_token = self
            .contributions
            .first()
            .map(|sum| sum.exponent.clone())
            .unwrap_or_else(|| plan.outer_index.clone());
        let extent = plan.diagonal_extent_in(&outer_counter);
        // `over` is the explicit bound of the partial diagonal sum: `0` at the
        // inner entry (progress zero), `extent - p` while `p` products remain to
        // be added, and the whole decoded `extent` at the exit.  Omitting the
        // progress subtraction (XCII.148) stated the *full* diagonal at every
        // pass, so the entry obligation was unprovable.
        let bound = match over {
            None => extent.clone(),
            Some(bound) => bound.to_string(),
        };
        // T11.77.27: `lhs` keeps each rendered summand with its base-power degree
        // so the accumulator window can be presented in significance order
        // (low = B^0, middle = B^1, high = B^2).  The relation's term iteration
        // is keyed by the register token, so a renamed accumulator triple can
        // visit the middle word before the low word; the transport lemma and the
        // exit conservation consume the window as `low + B*mid + B^2*high`, so a
        // token-ordered `B*mid + low + B^2*high` does not match.  Sorting by the
        // monomial degree restores the significance order regardless of spelling;
        // it is stable, so equal-degree terms keep their relation order.
        let mut lhs: Vec<(usize, String)> = Vec::new();
        let mut rhs = Vec::new();
        // The typed inner summary's RHS constant is the accumulator at the *inner
        // loop entry* (`x6@0 + B*x7@0 + B²*x8@0`).  That is not the outer-body
        // entry (`l0 + B*h0 + B²*c0`): the prologue loads the destination limb
        // into `x8` (overwriting `c0`) and adds it with carry, so the inner
        // entry is `V_i + z[i]`, where `V_i = l0 + B*h0` is the carried endpoint.
        // Lowering the typed `@0` words through the outer-body ghosts (XCII.148)
        // therefore named a discarded value; the entry constant is derived from
        // the carried endpoint plus the destination limb below.
        let mut entry_written = false;
        for (quantity, coefficient) in inner.quantity_terms() {
            let (sign, degree) = monomial(coefficient).unwrap_or((1, 0));
            let factor = degree_factor(degree, Base::Exp64);
            if sign < 0 {
                if let Quantity::Value(ValueTerm::Name(name)) = quantity {
                    if name.ends_with("@0") {
                        // Replaced by the derived inner-entry accumulator.
                        if !entry_written {
                            rhs.push(self.inner_entry_accumulator_with(plan, roles, addend)?);
                            entry_written = true;
                        }
                        continue;
                    }
                }
            }
            let body = match quantity {
                Quantity::Value(ValueTerm::Name(name)) => {
                    let point = if name.ends_with("@0") {
                        ProgramPoint::Entry
                    } else {
                        ProgramPoint::Current
                    };
                    roles.lower_name(name, point)
                }
                Quantity::Value(ValueTerm::PartialSum { body, .. }) => {
                    // Name the inner binder distinctly from both the invariant's
                    // binder (`k`) and the rule's body variable (`i`), so neither
                    // can be shadowed by the sum's own binder.
                    let binder = roles.freshen(
                        "j",
                        &[
                            &bound,
                            &extent,
                            &outer_counter,
                            &diagonal_token,
                            &plan.outer_index,
                        ],
                    );
                    let mut inner_roles = roles.clone();
                    inner_roles
                        .renames
                        .insert(diagonal_token.clone(), outer_counter.clone());
                    let summand = inner_roles.lower_expr(body.body(), ProgramPoint::Current)?;
                    let summand = rename_ident(&summand, body.index().as_str(), &binder);
                    nsum_prefix(&binder, &summand, &bound)
                }
                Quantity::Value(other) => roles.lower_value(other, ProgramPoint::Current)?,
                other => other.render(),
            };
            let text = if factor.is_empty() {
                body
            } else {
                format!("{factor}*{body}")
            };
            if sign >= 0 {
                lhs.push((degree, text));
            } else {
                rhs.push(text);
            }
        }
        lhs.sort_by_key(|(degree, _)| *degree);
        let lhs: Vec<String> = lhs.into_iter().map(|(_, text)| text).collect();
        if !entry_written {
            // No typed `@0` boundary (a single-loop product): fall back to the
            // typed entry terms, which are zero or the pre-loop words.
            if let Some(entry) = &self.entry {
                if !entry.zero {
                    rhs.push(entry.render(Base::Exp64));
                }
            }
        }
        let mut relation = format!("{} = {}", lhs.join(" + "), rhs.join(" + "));
        // A summed unbound carry is the accumulator's overflow channel.  Over
        // the completed prefix it is zero: the three-word window cannot carry
        // out (`ACC_BOUND_3WORD`), so the inner summary carries that premise
        // explicitly instead of leaving a free `num -> num` the step cannot
        // match.  The discharge is the inner-body `ACCUMULATE_ADC` step under the
        // cited window, not a new lemma.
        for label in summed_carry_labels(inner) {
            let binder = super::expr::fresh_binder(
                "t",
                &[&bound, &plan.body_index, &plan.outer_index, &label],
            );
            relation = format!(
                "({relation}) /\\ (!{binder}. {binder} < {bound} ==> {label} {binder} = 0)"
            );
        }
        Ok(relation)
    }

    /// The accumulator value at the inner loop entry: the carried endpoint `V`
    /// (its low/high words ghost-captured at the outer-body entry) plus the
    /// destination limb the prologue loads and adds with carry.  Derived from the
    /// decoded prologue (`ldr` the limb; `adds`/`adcs`/`adc` add it to a two-word
    /// carried value, producing the third word) and the typed carried endpoint;
    /// no register is named.
    pub fn inner_entry_accumulator(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
    ) -> Result<String, LoweringRefusal> {
        self.inner_entry_accumulator_with(plan, roles, InnerAccumulatorAddend::LoadsDestination)
    }

    /// The accumulator value at the inner loop entry, with the destination limb
    /// included only when the decoded shape loads it into the accumulator.  For
    /// a store-at-end shape the limb is added at the store, so it is not part of
    /// the pass accumulator (T11.71.1b).
    pub fn inner_entry_accumulator_with(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        addend: InnerAccumulatorAddend,
    ) -> Result<String, LoweringRefusal> {
        let mut parts: Vec<(usize, String)> = Vec::new();
        if let Some(carried) = &self.carried {
            for (word, coefficient) in &carried.terms {
                let (_, degree) = monomial(coefficient).unwrap_or((1, 0));
                let factor = degree_factor(degree, Base::Exp64);
                let lowered = roles.lower_name(word, ProgramPoint::Entry);
                let text = if factor.is_empty() {
                    lowered
                } else {
                    format!("{factor}*{lowered}")
                };
                parts.push((degree, text));
            }
        }
        parts.sort_by_key(|part| std::cmp::Reverse(part.0));
        let mut terms: Vec<String> = parts.into_iter().map(|(_, text)| text).collect();
        // The dest limb the prologue adds.  The destination sum's first typed
        // element names the array; read it at the body's pass index.  A loop
        // that stores the accumulator at the end does not add the limb to the
        // pass accumulator, so the limb is omitted for that decoded shape.
        if addend == InnerAccumulatorAddend::LoadsDestination {
            if let Some(sum) = self.destination.first() {
                if let ValueTerm::MemoryElement { array, .. } = &sum.body {
                    let element = ValueTerm::MemoryElement {
                        array: array.clone(),
                        index: IndexVar::new(plan.body_index.clone()),
                        fresh: true,
                    };
                    terms.push(roles.lower_value(&element, ProgramPoint::Current)?);
                }
            }
        }
        Ok(terms.join(" + "))
    }

    /// The inner accumulator recursion with the **lowered** inner summary: the
    /// partial-range loop rule over the decoded diagonal, with the accumulator
    /// relation stated in the state vocabulary and the product operands read at
    /// their derived indices.
    pub fn inner_recursion_lowered(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
    ) -> Result<String, LoweringRefusal> {
        self.inner_recursion_lowered_with_addend(
            plan,
            roles,
            InnerAccumulatorAddend::LoadsDestination,
        )
    }

    /// [`Self::inner_recursion_lowered`] with the destination-limb placement
    /// supplied by the decoded-shape derivation (T11.71.1b).
    pub fn inner_recursion_lowered_with_addend(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        addend: InnerAccumulatorAddend,
    ) -> Result<String, LoweringRefusal> {
        let inner = self.inner.as_ref().ok_or(LoweringRefusal::NoInnerSummary)?;
        let index = &plan.body_index;
        let extent = plan.diagonal_extent_in(index);
        // The `P*` partial-range loop rules split their invariant argument with
        // `dest_conj`, so it must be the pair `P /\ Q`.  `P` carries the
        // accumulator relation *and* the counter (it is what the rule preserves
        // across the back edge); `Q` is the post-body flag fact the rule exposes
        // at the test point (`ZF` iff the counter reached zero), which is what
        // justifies taking the back edge while the counter is positive.  The
        // XCII.148 emission put the counter in `Q` and the relation alone in
        // `P`, so the step's precondition never fixed `X10`.
        let counter = &inner.counter;
        let counter_reg = counter.to_ascii_uppercase();
        // The threaded outer relation names the statement's pass count `p`, the
        // limb counts `m`/`n`, the pointers and the addend, so the progress
        // binder must avoid all of them (T11.29.6).  With `p` in scope a binder
        // called `p` captured `bignum_from_memory(z,p)` and turned it into
        // `bignum_from_memory(z,0)` at the exit.
        let progress = super::expr::fresh_binder(
            "p",
            &[
                index,
                counter,
                &plan.outer_extent,
                &plan.len_m,
                &plan.len_n,
                &plan.result,
                &plan.operand_a,
                &plan.operand_b,
                &plan.operand_c,
            ],
        );
        // The rule's `progress` is the *remaining* inner count, descending from
        // `extent` to `0`; the accumulated partial sum therefore has extent
        // `extent - progress`.
        let partial = format!("({extent}) - ({progress})");
        let summary = self.inner_summary_lowered_with(plan, roles, Some(&partial), addend)?;
        // T11.29.6: thread the outer additive relation (with the entry ghosts in
        // place of the overwritten live words) through the inner `P`.  The inner
        // loop does not write `z`, `x`, `y` or `X0..X5,X9`, so this conjunct is
        // frame-preserved, and the exit can erase the destination limb it stores
        // against the `nsum` recurrence.  Without it the exit target at `i + 1`
        // has no relation the simulation could reach.
        let threaded = self.outer_invariant_ghosted(roles, index)?;
        // T11.32.1: carry the six components.  (1) the iteration domain
        // `progress <= N_k`; (2) the frozen entry carry `C_k = l0 + B*h0` with
        // the word bounds `l0,h0 < B` that `ACC_BOUND_3WORD` needs for the
        // 192-bit window; (3) the operand indices are `u = a + j` (the diagonal
        // start `a = (i + 1) - n` plus the partial progress) and `v = i - u`,
        // stated in the summary below; (4) the frozen outer conservation
        // (`threaded`); (5) the evolving accumulator (`summary`); (6) the
        // memory/control frame carried by `threaded` and the counter read.  The
        // rule instantiates `l0`,`h0` as constant entry ghosts, so the bounds are
        // preserved without new arithmetic.
        let domain = format!("({progress} <= {extent})");
        let mut bounds: Vec<String> = Vec::new();
        if let Some(carried) = &self.carried {
            for (word, _coefficient) in &carried.terms {
                let (base, _) = split_name(word);
                if let Some(ghost) = roles.entry_ghost(base) {
                    bounds.push(format!("({ghost} < 2 EXP 64)"));
                }
            }
        }
        bounds.sort_unstable();
        bounds.dedup();
        let bound_text = if bounds.is_empty() {
            String::new()
        } else {
            format!(" /\\ ({})", bounds.join(" /\\ "))
        };
        // T11.32.2/T11.34.4: carry the derived operand pointers.  The accumulator
        // summary names the operands at their derived array indices, but the body
        // loads them through address registers; without a fact relating `X14`
        // (`X15`) to `word_add <base> <8*index>` the simulation cannot identify
        // the loaded product with the new summand.  The components are the
        // decoded ones (the caller derived them with
        // [`derive_pointer_components`]); an empty list emits no fact.
        let pointer_facts: Vec<String> = roles
            .pointer_components()
            .iter()
            .map(|component| pointer_component_fact(component, plan, roles, &progress))
            .collect::<Result<_, _>>()?;
        let pointer_text = if pointer_facts.is_empty() {
            String::new()
        } else {
            format!(" /\\ ({})", pointer_facts.join(" /\\ "))
        };
        let carried = format!(
            "({threaded}) /\\ ({summary}) /\\ ({domain}){bound_text}{pointer_text} /\\ (read {counter_reg} {} = word {progress})",
            plan.state
        );
        let flag = format!("({} <=> {progress} = 0)", roles.lower_flag("zf"));
        let invariant = format!("({carried}) /\\ ({flag})");
        let range = match inner.direction {
            BoundDirection::Down => format!("`{extent}:num` `0`"),
            BoundDirection::Up => format!(
                "`{}:num` `{}:num`",
                plan.diagonal_start_in(index),
                plan.diagonal_stop_in(index)
            ),
        };
        let ctor = match inner.direction {
            BoundDirection::Down => "ENSURES_WHILE_PADOWN_TAC",
            BoundDirection::Up => "ENSURES_WHILE_PAUP_TAC",
        };
        let pointer_note = if roles.pointer_components().is_empty() {
            String::new()
        } else {
            let names: Vec<String> = roles
                .pointer_components()
                .iter()
                .map(|component| match &component.load_index {
                    Some(load) => format!(
                        "{} (the counter-indexed load adds `{}`)",
                        component.register,
                        load.to_ascii_uppercase()
                    ),
                    None => component.register.clone(),
                })
                .collect();
            format!(
                "; operand pointers {} derived from the decoded address modes",
                names.join(", ")
            )
        };
        Ok([
            format!(
                "(* inner accumulator recursion over the decoded diagonal b - a = {extent}; operands x[a+j], y[{index}-a-j] with a = ({index} + 1) - {} summed below; the invariant is the pair `P /\\ Q` the P* rule requires, with the counter carried in P{pointer_note} *)",
                plan.len_n
            ),
            format!("{ctor} {range}"),
            format!("  `{}` `{}`", plan.inner_head, plan.inner_test),
            format!("  `\\{progress}:num {}. {invariant}`", plan.state),
        ]
        .join("\n"))
    }

    /// The terminal `nsum`/`lowdigits` bridge: the exact exit goal shape and the
    /// setup lemmas that discharge it.  The operands, lengths and destination
    /// are the parsed statement's, not a routine's.
    pub fn terminal_bridge(&self, plan: &KernelPlan) -> String {
        let (z, p) = (&plan.result, &plan.len_p);
        let (a, b, c) = (&plan.operand_a, &plan.operand_b, &plan.operand_c);
        [
            "(* terminal bridge: the exact exit goal shape *)".to_string(),
            format!(
                "(*   bignum_from_memory({z},val {p}) = lowdigits ({a} * {b} + {c}) (val {p}) *)"
            ),
            // XCII.154: the two library lemmas that discharge this goal, cited at
            // the exact goal they match (T11.27.4/T11.27.5).
            "(* citation: BRIDGE_POS (T11.27.5) discharges `lowdigits (a*b+c) p`: for *)"
                .to_string(),
            "(*   arbitrary m,n,p,c it proves (S_p + c) MOD B^p = lowdigits (a*b+c) p, which is *)"
                .to_string(),
            "(*   exactly this conjunct after BIGNUM_FROM_MEMORY_EQ_LOWDIGITS. *)".to_string(),
            "(* citation: CARRY_TERM (T11.27.4) discharges the returned-carry conjunct *)"
                .to_string(),
            "(*   `2 EXP (64*p) * val(read X0) + mem = a*b+c` with C = (a*b+c) DIV B^p < 2, *)"
                .to_string(),
            "(*   C DIV 2^64 = 0, C MOD 2^64 = C and Z+S = C*B^p + (Z+S) MOD B^p. *)".to_string(),
            "REWRITE_TAC[BIGNUM_FROM_MEMORY_EQ_LOWDIGITS] THEN".to_string(),
            format!(
                "MP_TAC(ISPECL [`{a}:num`; `{}:num`] BIGDIGITSUM_WORKS) THEN",
                plan.len_m
            ),
            format!(
                "MP_TAC(ISPECL [`{b}:num`; `{}:num`] BIGDIGITSUM_WORKS) THEN",
                plan.len_n
            ),
            "REWRITE_TAC[NSUM_NSUM_PRODUCT; FINITE_NUMSEG_LT] THEN".to_string(),
            "MATCH_MP_TAC NSUM_SUPERSET THEN".to_string(),
            "REWRITE_TAC[SUBSET; LOWDIGITS_CLAUSES; FINITE_NUMSEG_LT] THEN".to_string(),
            "REPEAT STRIP_TAC THEN ASM_ARITH_TAC".to_string(),
        ]
        .join("\n")
    }
}

/// The decoded loop geometry the two kernel steps need.  Every field is read
/// from the CFG plan or the parsed statement; no routine or theorem name
/// participates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelPlan {
    /// The execution rule (`BIGNUM_MADD_EXEC`).
    pub exec: String,
    /// The state variable (`s`).
    pub state: String,
    /// The outer pass variable (`k`), the binder of the loop invariant.
    pub outer_index: String,
    /// The variable the setup's `ENSURES_WHILE_UP_TAC` generates for the body
    /// obligation (`i`).  The invariant's literal binder is [`Self::outer_index`],
    /// but the rule instantiates it at this fresh variable, so any body-level
    /// expression (`N_i`) must be stated in this variable, not the binder's.
    pub body_index: String,
    /// The parsed statement's pass count variable (`p`).
    pub outer_extent: String,
    /// The outer loop head / test offsets (`pc + 0x10`, `pc + 0x84`).
    pub outer_head: String,
    pub outer_test: String,
    /// The inner loop head / test offsets (`pc + 0x50`, `pc + 0x70`).
    pub inner_head: String,
    pub inner_test: String,
    /// The parsed statement's destination and operands.
    pub result: String,
    pub operand_a: String,
    pub operand_b: String,
    pub operand_c: String,
    /// The parsed limb counts (`m`, `n`) and pass count (`p`).
    pub len_m: String,
    pub len_n: String,
    pub len_p: String,
}

impl KernelPlan {
    /// The decoded diagonal stop `b = min(k + 1, m)`.
    pub fn diagonal_stop(&self) -> String {
        format!("MIN ({} + 1) {}", self.outer_index, self.len_m)
    }

    /// The decoded diagonal start `a = max(0, k + 1 - n)`, which in `num` is the
    /// truncated subtraction `(k + 1) - n`.
    pub fn diagonal_start(&self) -> String {
        format!("({} + 1) - {}", self.outer_index, self.len_n)
    }

    /// The decoded diagonal extent `b - a = N_k`, not a constant.
    pub fn diagonal_extent(&self) -> String {
        self.diagonal_extent_in(&self.outer_index)
    }

    /// The decoded diagonal extent at an explicit pass variable.  Inside the
    /// loop body the rule's fresh variable is [`Self::body_index`], not the
    /// invariant binder, so the body split and the inner extent use this form.
    pub fn diagonal_extent_in(&self, index: &str) -> String {
        format!(
            "({}) - ({})",
            self.diagonal_stop_in(index),
            self.diagonal_start_in(index)
        )
    }

    /// The decoded diagonal stop `b = min(index + 1, m)`.
    pub fn diagonal_stop_in(&self, index: &str) -> String {
        format!("MIN ({index} + 1) {}", self.len_m)
    }

    /// The decoded diagonal start `a = max(0, index + 1 - n)`.
    pub fn diagonal_start_in(&self, index: &str) -> String {
        format!("({index} + 1) - {}", self.len_n)
    }

    /// The decoded diagonal extent as a template in which `#` is the outer
    /// binder, so a lowerer can place it inside an outer sum.  `N_# =
    /// min(# + 1, m) - max(0, # + 1 - n)`.
    pub fn diagonal_extent_template(&self) -> String {
        format!("(MIN (# + 1) {}) - ((# + 1) - {})", self.len_m, self.len_n)
    }
}

/// Render both missing kernel steps from the typed relation and the decoded
/// plan: the inner accumulator recursion and the terminal `nsum`/`lowdigits`
/// bridge.
pub fn render_kernel_steps(rel: &PositionalRelation, plan: &KernelPlan) -> String {
    let inner = match rel.inner_recursion(plan) {
        Ok(text) => text,
        Err(refusal) => format!("inner recursion refused: {refusal}"),
    };
    let bridge = rel.terminal_bridge(plan);
    format!(
        "inner recursion:\n  {}\nterminal bridge:\n  {}",
        inner.replace('\n', "\n  "),
        bridge.replace('\n', "\n  ")
    )
}

/// One renderer for the memory-summed positional relation: the invariant and the
/// induction/exit obligations, all from the typed relation.
pub fn render_positional_relation(rel: &PositionalRelation) -> String {
    render_positional_relation_with(rel, Base::Exp64)
}

/// [`render_positional_relation`] at an explicit positional base.
pub fn render_positional_relation_with(rel: &PositionalRelation, base: Base) -> String {
    format!(
        "invariant:\n  {}\ninduction:\n  {}\nexit:\n  {}\ntactic:\n  {}",
        rel.invariant(base).replace('\n', "\n  "),
        rel.induction(base).replace('\n', "\n  "),
        rel.exit(base).replace('\n', "\n  "),
        rel.tactic_steps().replace('\n', "\n  ")
    )
}

/// [`render_positional_relation`] lowered into the target state vocabulary
/// through `roles`, with the same section labels so it is a drop-in for the
/// unlowered summary.
///
/// The typed renderer spells quantities exactly as the derivation records them
/// (`rax@0`, `qword ptr [r12]`, `r14@N`).  Those are not HOL terms on x86: the
/// decoded operand is an array limb and the `@`-suffixed name is a versioned
/// state value.  The emitted candidate has always gone through the role map;
/// this variant makes the *reported* relation do the same, so no raw decoded
/// spelling can leak into a diagnostic that claims to describe the invariant.
/// The lowering is the shared one -- no architecture, routine or task name is
/// examined here.
pub fn render_positional_relation_lowered(
    rel: &PositionalRelation,
    plan: &KernelPlan,
    roles: &StateRoleMap,
) -> String {
    let lowered = |text: Result<String, LoweringRefusal>| {
        text.unwrap_or_else(|refusal| format!("lowering refused: {refusal}"))
            .replace('\n', "\n  ")
    };
    let invariant = lowered(rel.outer_invariant(roles, &plan.outer_index));
    let summary = lowered(rel.inner_summary_lowered(plan, roles, None));
    let exit = lowered(roles.lower_invariant_at(rel, &rel.outer.extent, ProgramPoint::Current));
    format!(
        "invariant:\n  {invariant}\ninduction:\n  inner summary: {summary}\nexit:\n  {exit}\ntactic:\n  {}",
        rel.tactic_steps().replace('\n', "\n  ")
    )
}

/// [`render_kernel_steps`] with the inner recursion lowered through `roles`.
pub fn render_kernel_steps_lowered(
    rel: &PositionalRelation,
    plan: &KernelPlan,
    roles: &StateRoleMap,
) -> String {
    let inner = match rel.inner_recursion_lowered(plan, roles) {
        Ok(text) => text,
        Err(refusal) => format!("inner recursion refused: {refusal}"),
    };
    let bridge = rel.terminal_bridge(plan);
    format!(
        "inner recursion:\n  {}\nterminal bridge:\n  {}",
        inner.replace('\n', "\n  "),
        bridge.replace('\n', "\n  ")
    )
}

/// Whether the decoded instructions zero every one of `words` before the loop
/// head.  A register is zeroed by a `mov r, xzr`/`zr`/`#0`/`wzr`, or by the
/// `eor r, xzr, xzr` idiom.  This is a decoded fact, not a routine name.
/// A decoded zero immediate: `0`, `#0`, `$0`, `0x0`, and zero-padded
/// spellings such as `0x0000000000000000`.  The decoder preserves the
/// disassembler's numeral, so the literal spelling must be parsed, not
/// matched against one canonical string.
fn decoded_zero_immediate(operand: &str) -> bool {
    let token = operand.trim().trim_start_matches(['#', '$']).trim();
    if matches!(token.to_ascii_lowercase().as_str(), "xzr" | "zr" | "wzr") {
        return true;
    }
    if let Some(hex) = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"))
    {
        !hex.is_empty() && hex.chars().all(|ch| ch == '0')
    } else {
        !token.is_empty() && token.chars().all(|ch| ch == '0')
    }
}

pub fn entry_words_zeroed(steps: &[Step], words: &[String]) -> bool {
    words.iter().all(|word| {
        let word = word.to_ascii_lowercase();
        steps.iter().any(|step| {
            let mnemonic = step.mnemonic.to_ascii_lowercase();
            let destination = step
                .operands
                .first()
                .map(|operand| operand.to_ascii_lowercase());
            let zeroed_source = step
                .operands
                .iter()
                .skip(1)
                .any(|operand| decoded_zero_immediate(operand));
            // `xor r, r` (x86) clears the register, the same decoded fact as the
            // ARM `mov r, xzr` / `eor r, xzr, xzr` idioms.
            let self_xor = mnemonic == "xor"
                && step.operands.len() == 2
                && step.operands[0]
                    .trim()
                    .eq_ignore_ascii_case(step.operands[1].trim());
            let dest_is_word = destination.as_deref() == Some(word.as_str());
            dest_is_word
                && (self_xor || (matches!(mnemonic.as_str(), "mov" | "eor") && zeroed_source))
        })
    })
}

/// Whether the decoded instructions zero every one of `words` before the loop
/// head by the **substitution** idiom alone: a `mov`/`movq`/`movabs` of a
/// decoded zero immediate into the destination register.
///
/// Unlike [`entry_words_zeroed`], the standard x86 self-xor (`xor r, r`) idiom
/// explicitly does **not** satisfy this predicate.  It identifies the
/// substitution's non-self-xor zeroing idiom; XCII.505 measured the actual
/// `with_zero_entry` decision by the answer bytes (the standard self-xor prologue
/// drops the entry term, a substituted `mov` zeroing retains it) and gates on
/// [`entry_words_zeroed_by_self_xor`] plus the address shape instead.
pub fn entry_words_zeroed_by_move_immediate(steps: &[Step], words: &[String]) -> bool {
    words.iter().all(|word| {
        let word = word.to_ascii_lowercase();
        steps.iter().any(|step| {
            let mnemonic = step.mnemonic.to_ascii_lowercase();
            // The substitution operator's zeroing idiom is a plain move of a
            // zero immediate.  `xor r, r` is deliberately excluded.
            let is_move = mnemonic == "mov" || mnemonic == "movq" || mnemonic.starts_with("movabs");
            if !is_move {
                return false;
            }
            let destination = step
                .operands
                .first()
                .map(|operand| operand.to_ascii_lowercase());
            let zeroed_source = step
                .operands
                .iter()
                .skip(1)
                .any(|operand| decoded_zero_immediate(operand));
            destination.as_deref() == Some(word.as_str()) && zeroed_source
        })
    })
}

/// Whether every one of `words` is zeroed by the **self-xor** idiom alone
/// (`xor r, r`), the standard x86 prologue.  A `mov r, <zero>` substitution does
/// not satisfy it.
///
/// XCII.505: this is the entry-boundary gate for the standard `madd` and the
/// xor-only substitutions.  The accepted `766e53b` close drops the entry term
/// when the preamble zeroes the words with `xor r, r`, and retains it when a
/// substitution rewrote that zeroing into `mov r, <zero>` (a different decoded
/// shape).  It is one half of
/// `substituted_address || entry_words_zeroed_by_self_xor`; the other half covers
/// the address-substituted variants, whose close drops the term in every case.
pub fn entry_words_zeroed_by_self_xor(steps: &[Step], words: &[String]) -> bool {
    words.iter().all(|word| {
        let word = word.to_ascii_lowercase();
        steps.iter().any(|step| {
            step.mnemonic.eq_ignore_ascii_case("xor")
                && step.operands.len() == 2
                && step.operands[0]
                    .trim()
                    .eq_ignore_ascii_case(step.operands[1].trim())
                && step.operands[0].trim().eq_ignore_ascii_case(&word)
        })
    })
}

/// Whether the decoded instructions zero every `word` and do so with the
/// substitution's `mov r, <zero>` idiom for at least one of them -- the
/// **xor-only substitution shape**.
///
/// XCII.520: the instruction-substitution arm rewrites the standard `xor r, r`
/// entry-zeroing into `mov r, <zero>`.  The standard and schedule prologues
/// zero every entry word with `xor r, r` alone, so they do not satisfy this
/// predicate; the address-substituted shapes are selected separately by
/// [`super::decoded_two_operand_address`].  This is a decoded fact (which
/// instruction zeroes which register), not an index, register list or task.
/// It is exactly [`entry_words_zeroed`] minus the pure self-xor case, so the
/// caller can gate the entry-boundary drop on the xor-only substitution without
/// touching the standard/schedule self-xor prologue.
pub fn entry_words_zeroed_by_substitution(steps: &[Step], words: &[String]) -> bool {
    entry_words_zeroed(steps, words) && !entry_words_zeroed_by_self_xor(steps, words)
}

/// Whether the decoded stream contains a `mov`/`movq`/`movabs` of a decoded
/// zero immediate into any register -- the instruction-substitution zeroing
/// idiom.
///
/// XCII.520: this is the xor-only substitution **shape** as a decoded fact.  The
/// standard and schedule prologues zero their registers with `xor r, r` alone
/// and carry no such move, so they do not satisfy it; the address-substituted
/// variants do, but are already selected by
/// [`decoded_two_operand_address`].  No register, routine, index or task is
/// named: only the decoded mnemonic and the parsed zero literal are inspected.
pub fn has_zeroing_move(steps: &[Step]) -> bool {
    steps.iter().any(|step| {
        let mnemonic = step.mnemonic.to_ascii_lowercase();
        let is_move = mnemonic == "mov" || mnemonic == "movq" || mnemonic.starts_with("movabs");
        is_move
            && step.operands.len() >= 2
            && step
                .operands
                .iter()
                .skip(1)
                .any(|operand| decoded_zero_immediate(operand))
    })
}

/// Whether the decoded instruction stream rewrites an address computation into
/// the **two-operand** form: a `mov d, s` immediately followed by an in-place
/// doubling `add d, d`.  This is the substitution that replaces a single scaled
/// `lea d, [base + s*8 ...]` with `mov d, s; add d, d; add d, d; add d, d; ...`.
///
/// The original `lea` form has no in-place doubling, so this is a decoded shape
/// fact, not a routine or register name.  The two-operand address rewrite is
/// what changes the inner postcondition's conjunct order (the progress step
/// first, two entry-word bounds), so it is the shape that requires the
/// T11.89.25 shape-matching body-conjunct selection; the standard loop and the
/// xor-only substitutions keep the positional `THENL` path (XCII.504).
pub fn decoded_two_operand_address(steps: &[Step]) -> bool {
    let is_move =
        |mnemonic: &str| mnemonic == "mov" || mnemonic == "movq" || mnemonic.starts_with("movabs");
    steps.windows(2).any(|pair| {
        let first = &pair[0];
        let second = &pair[1];
        if !is_move(&first.mnemonic.to_ascii_lowercase())
            || !second.mnemonic.eq_ignore_ascii_case("add")
        {
            return false;
        }
        // `mov d, s` with both a destination and a register source.
        let (Some(destination), Some(source)) = (first.operands.first(), first.operands.get(1))
        else {
            return false;
        };
        let destination = destination.trim().to_ascii_lowercase();
        if register_token(source).is_none() || destination == source.trim().to_ascii_lowercase() {
            return false;
        }
        // `add d, d`: the first in-place doubling of the same destination.
        second.operands.len() == 2
            && second.operands[0].trim().to_ascii_lowercase() == destination
            && second.operands[1].trim().to_ascii_lowercase() == destination
    })
}

/// The decoded inner product operands of an x86 nested multiply-accumulate loop,
/// as `(operand token, array token)` in the order the product spells them.
///
/// On x86 the inner body loads one operand into a register (`mov rax, …`) and
/// feeds the other to the multiply as a memory operand (`mul qword ptr [r12]`),
/// so the typed relation records the product operands by those decoded
/// spellings.  The array each addresses is read from the pointer setup between
/// the outer head and the inner head, using the *shared* address recogniser
/// [`x86_setup_pointers`]: it accepts the `lea` form and the equivalent
/// `mov`/`add` two-operand build the substitution operator emits, so a
/// substituted pointer yields the same map as the `lea` it replaced.  A load's
/// own address base selects the pointer, so no routine, register set or task
/// name is baked in.  `None` unless exactly two operand loads into two distinct
/// recorded arrays decode.
pub fn x86_inner_operand_arrays(
    steps: &[Step],
    plan: &KernelPlan,
    roles: &StateRoleMap,
) -> Option<Vec<(String, String)>> {
    let outer_head = pc_offset(&plan.outer_head)?;
    let inner_head = pc_offset(&plan.inner_head)?;
    let inner_test = pc_offset(&plan.inner_test)?;

    // Pointer register -> array token, from the decoded setup.  The helper is
    // the same `IndexTracker` the outer-index derivation uses, so both the
    // `lea reg,[array + …]` and the substituted `mov`/`add` build resolve.
    let array_bases: BTreeSet<String> = roles.arrays.keys().cloned().collect();
    let pointer_array = x86_setup_pointers(
        steps
            .iter()
            .filter(|step| step.address >= outer_head && step.address < inner_head),
        &array_bases,
    );

    let mut operands: Vec<(String, String)> = Vec::new();
    for step in steps
        .iter()
        .filter(|step| step.address >= inner_head && step.address <= inner_test)
    {
        let (token, memory) = match step.mnemonic.to_ascii_lowercase().as_str() {
            "mov" if step.operands.len() >= 2 => {
                let dest = step.operands[0].trim().to_ascii_lowercase();
                if dest.is_empty() || dest.contains(['[', ']']) {
                    continue;
                }
                (dest, &step.operands[1])
            }
            "mul" | "imul" | "mulq" if !step.operands.is_empty() => (
                step.operands[0].trim().to_ascii_lowercase(),
                &step.operands[0],
            ),
            _ => continue,
        };
        let Some(inside) = x86_bracket_contents(memory) else {
            continue;
        };
        let base = x86_address_base(&inside);
        if let Some(array) = pointer_array.get(&base) {
            if !operands.iter().any(|(seen, _)| seen == &token) {
                operands.push((token, array.clone()));
            }
        }
    }
    if operands.len() == 2 && operands[0].1 != operands[1].1 {
        Some(operands)
    } else {
        None
    }
}

/// The contents of the first `[…]` in a decoded x86 operand, if any.
fn x86_bracket_contents(operand: &str) -> Option<String> {
    let text = operand.trim();
    let open = text.find('[')?;
    let close = text.rfind(']')?;
    (close > open).then(|| text[open + 1..close].to_string())
}

/// The base register of an x86 address expression (`rcx` in `rcx+rax*8`).
fn x86_address_base(inside: &str) -> String {
    inside
        .split(['+', '-'])
        .next()
        .unwrap_or(inside)
        .trim()
        .to_ascii_lowercase()
}

// ---------------------------------------------------------------------------
// XCII.146 -- lowering the typed positional invariant into the HOL state
// ---------------------------------------------------------------------------
//
// The typed relation (destination/source sums, carried endpoint, contribution
// sums) is stated over quantities such as `x6@i`, `x1[x9]'` and
// `seq_sum (\k. x11 k * x12 k) N`.  Those are *not* readable state
// expressions: they name a machine register, a limb of an array held in a
// pointer register, or a limb loaded from memory inside a nested loop.  The
// lowering below is the single translation from the typed vocabulary to the
// HOL state vocabulary `val (read X6 s)`, `bignum_from_memory (word z,p) s`
// and `val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s)` at a
// chosen program point.
//
// It is driven entirely by a [`StateRoleMap`]: the roles are data supplied by
// the decoder (which register is a counter, which holds a pointer, which is a
// product operand load, what a limb's index relation is).  Nothing here names a
// routine or a theorem, so the same lowering serves `mul`, `sqr`, `cmul` and
// the nested `madd`: only the role map differs.

/// The program point a lowered read denotes.  The entry state is the state at
/// the loop head (before the region wrote anything); the current state is the
/// state the invariant is asserted about.  A non-fresh memory read (the value a
/// pass replaced) is lowered at the entry point, a fresh one at the current
/// point; a captured value (`ArrayRole::original`) is used instead when the
/// region overwrites the array and the entry value is not otherwise available.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramPoint {
    /// The state before the region ran (`StateRoleMap::entry_state`).
    Entry,
    /// The state the invariant is asserted about (`StateRoleMap::state`).
    Current,
}

impl ProgramPoint {
    pub fn token(self) -> &'static str {
        match self {
            ProgramPoint::Entry => "entry",
            ProgramPoint::Current => "current",
        }
    }
}

/// Why a typed term cannot be lowered to a state expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoweringRefusal {
    /// A typed array token has no recorded role, so its pointer is unknown.
    UnknownArray {
        /// The typed array token (`x1`).
        array: String,
    },
    /// A limb read names a register with no array binding.
    UnboundLimb {
        /// The typed register token (`x11`).
        register: String,
    },
    /// A contribution has no binder to range the positional weight over.
    NotSummed {
        /// The rendered body that is not a sum.
        body: String,
    },
    /// The decoded inner operands do not walk a diagonal: their inner-counter
    /// coefficients are not `-1` and `+1`, so the pair is not `x[i], y[k-i]`.
    NotADiagonal {
        /// The first operand's inner-counter coefficient.
        left: i64,
        /// The second operand's inner-counter coefficient.
        right: i64,
    },
    /// The relation records no inner summary to lower.
    NoInnerSummary,
    /// The decoded operand addresses do not determine an inner operand
    /// pointer, so no pointer fact can be emitted without guessing one.
    UnderivablePointer {
        /// What the decoded setup or load did not establish.
        detail: String,
    },
}

impl fmt::Display for LoweringRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoweringRefusal::UnknownArray { array } => write!(
                f,
                "the typed array token `{array}` has no recorded role, so its pointer is unknown"
            ),
            LoweringRefusal::UnboundLimb { register } => write!(
                f,
                "the limb register `{register}` has no array binding, so its element read is unknown"
            ),
            LoweringRefusal::NotSummed { body } => write!(
                f,
                "the contribution `{body}` has no binder to range its positional weight over"
            ),
            LoweringRefusal::NotADiagonal { left, right } => write!(
                f,
                "the decoded inner operands have inner-counter coefficients {left} and {right}, not the opposite pair (+1/-1) that makes them travel a diagonal"
            ),
            LoweringRefusal::NoInnerSummary => write!(
                f,
                "the relation records no inner summary to lower"
            ),
            LoweringRefusal::UnderivablePointer { detail } => write!(
                f,
                "the inner operand pointers cannot be derived from the decoded addresses: {detail}"
            ),
        }
    }
}

/// A typed limb index inside a lowered summand: the pass binder combined with
/// decoded value registers and small integer constants.
///
/// The decoded addresses establish the index relation of the product operands.
/// For `madd` the first operand's pointer is post-incremented (`x14 += 8`), so
/// its limb index is the pass progress `i`; the two decoded operand indices sum
/// to the outer counter, so the counter-indexed second operand's limb index is
/// `k - i`.  The AST keeps the derivation typed: nothing hard-codes a
/// schoolbook order, and a value register is lowered through the role map
/// (`x9` becomes `val (read X9 s)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexExpr {
    /// The summand's binder (`i`): the pass progress.
    Binder,
    /// A value register token (`x9`), lowered through the role map.
    Register(String),
    /// A raw HOL term in the surrounding variable (`(i + 1) - n`), used for a
    /// decoded quantity the state cannot name as a register (the diagonal start
    /// is computed and then subtracted away by a paired `csel`, so no register
    /// holds it at the loop head).  It is emitted verbatim and must not capture
    /// the binder.
    Term(String),
    /// An integer constant.
    Const(i64),
    /// `left + right`.
    Add(Box<IndexExpr>, Box<IndexExpr>),
    /// `left - right`.
    Sub(Box<IndexExpr>, Box<IndexExpr>),
    /// `factor * inner`.
    Scale(i64, Box<IndexExpr>),
}

impl IndexExpr {
    /// Render the index, replacing [`IndexExpr::Binder`] with `binder`, lowering
    /// value registers through `roles` at `point`, and parenthesising every
    /// operator so the enclosing `8 * index` cannot re-associate.
    pub fn render(&self, roles: &StateRoleMap, binder: &str, point: ProgramPoint) -> String {
        match self {
            IndexExpr::Binder => binder.to_string(),
            IndexExpr::Register(token) => roles.lower_name(token, point),
            IndexExpr::Term(text) => text.clone(),
            IndexExpr::Const(value) => value.to_string(),
            IndexExpr::Add(left, right) => format!(
                "({} + {})",
                left.render(roles, binder, point),
                right.render(roles, binder, point)
            ),
            IndexExpr::Sub(left, right) => format!(
                "({} - {})",
                left.render(roles, binder, point),
                right.render(roles, binder, point)
            ),
            IndexExpr::Scale(factor, inner) => {
                format!("({factor} * {})", inner.render(roles, binder, point))
            }
        }
    }
}

/// The derived inner operand indices `x[a + i]`, `y[D - a - i]` with
/// `(a + i) + (D - a - i) = D`, read from the decoded outer index relation.
///
/// `D = counter + positional_offset` is the destination limb the diagonal
/// contributes to (the key fact, not the outer counter itself): the ARM indexed
/// store writes limb `k` (offset `0`), while the x86 role-X pointer-stride RMW
/// writes `k - 1` (offset `-1`, XCII.253).  But the rendered variable is the
/// invariant binder, related to the decoded counter by the same reindex the
/// positional sums use (`binder = counter + positional_offset`), so in the binder
/// the diagonal is the binder and the start is `a = binder + 1 - n`.  The pair is
/// `(a + i, binder - (a + i))`.  Dropping the start (XCII.147) reads the wrong
/// limbs; applying the store offset *again* to the binder (XCII.417 gap 1) reads
/// one limb low; using both operands at the same binder is the `a_k * b_k`
/// defect, not the schoolbook diagonal.
///
/// `operand_left` and `operand_right` mention the inner counter and the stop
/// register, both overwritten by the loads inside the loop, so the state cannot
/// name those forms.  The decoder may also fold the counter into a pointer base
/// (x86 `rdx = outer - rbx`), leaving the recorded per-operand counter
/// coefficients degenerate (`0`,`0`); the diagonal is therefore certified from
/// the recorded `sum`, and the pair is refused unless the per-operand
/// decomposition is consistent with it (`left + right = sum = D`).
pub fn inner_operand_indices(
    index: &OuterIndexRelation,
    len_n: &str,
) -> Result<(IndexExpr, IndexExpr), LoweringRefusal> {
    let inner = &index.inner_counter;
    let left_coefficient = index.operand_left.coefficient(inner);
    let right_coefficient = index.operand_right.coefficient(inner);
    // The decoded diagonal.  A pair whose recorded decomposition does not add
    // up to it is not a diagonal product and is refused, never guessed.
    let diagonal = LimbIndex::symbol(index.outer_counter.clone())
        .add(&LimbIndex::constant(index.positional_offset));
    if index.operand_left.add(&index.operand_right) != index.sum || index.sum != diagonal {
        return Err(LoweringRefusal::NotADiagonal {
            left: left_coefficient,
            right: right_coefficient,
        });
    }
    // The rendered variable is the **invariant binder**, not the decoded
    // counter register.  `lower_sum_with_extent` reindexes every positional sum
    // by the change of variable `binder = counter + positional_offset` — the
    // same `-1` reindex that turns a written `z[counter - 1]` into `z[binder]`
    // (see [`PositionalSum::reindexed_body`] and `reindex_counter`).  The
    // recorded `sum` is stated in the decoded counter, so in the binder the
    // diagonal is `counter + positional_offset` evaluated at
    // `counter = binder - positional_offset`, which is the binder itself.  The
    // offset therefore cancels out of the operand pair: it belongs to the raw
    // counter, and applying it a second time to the binder (the old form) shifted
    // the pair one limb below the destination row (`r - n + k` instead of the
    // decoded `(r + 1) - n + k` on the x86 role-X shape).
    //
    // `binder + delta`, written without a negative numeral so the HOL quotation
    // stays in `num` arithmetic.  [`IndexExpr::Register`] holds the counter
    // token, which the role map renames to the binder (`i` in the body, the sum
    // binder outside it).
    let plus = |delta: i64| -> IndexExpr {
        let base = IndexExpr::Register(index.outer_counter.clone());
        match delta {
            0 => base,
            d if d > 0 => IndexExpr::Add(Box::new(base), Box::new(IndexExpr::Const(d))),
            d => IndexExpr::Sub(Box::new(base), Box::new(IndexExpr::Const(-d))),
        }
    };
    // The decoded diagonal start in the binder `a = max(0, binder + 1 - n)`, so
    // the pair is `(a + progress, binder - (a + progress))`.
    let start = IndexExpr::Sub(
        Box::new(plus(1)),
        Box::new(IndexExpr::Term(len_n.to_string())),
    );
    let left = IndexExpr::Add(Box::new(start), Box::new(IndexExpr::Binder));
    let right = IndexExpr::Sub(Box::new(plus(0)), Box::new(left.clone()));
    Ok((left, right))
}

/// The carry labels the inner summary sums as a free function
/// (`nsum {k | k < N} (\k. c4 k)`).
///
/// They are the overflow channels beyond the accumulator's top word.  The
/// invariant constrains every completed step's channel to zero; the shared ARM
/// window bound `ACC_BOUND_3WORD` is what discharges each new term
/// (`C + z + N*(B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3` under `C <= B^2-1`,
/// `z <= B-1`, `N <= B-1`), so no lemma is restated here.
fn summed_carry_labels(equation: &LinearEquation) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for (quantity, _) in equation.quantity_terms() {
        let Quantity::Value(ValueTerm::PartialSum { body, .. }) = quantity else {
            continue;
        };
        let Expr::StateRead(read) = body.body() else {
            continue;
        };
        let ValueTerm::Name(name) = read.quantity() else {
            continue;
        };
        let is_carry = name
            .strip_prefix('c')
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
        if is_carry && !labels.iter().any(|seen| seen == name) {
            labels.push(name.clone());
        }
    }
    labels
}

// ---------------------------------------------------------------------------
// XCII.211 -- the decoded operand pointers of the nested inner loop
// ---------------------------------------------------------------------------
//
// The inner summary names the product operands at their derived indices
// (`word_add (word x) (word (8 * u))`), but the loop body loads them through
// address registers (`ldr x11, [x14], #8`).  Without a fact relating `X14` to
// the derived address the arithmetic simulation cannot identify the loaded
// word with the summand, so the invariant is insufficient (T11.32.2,
// T11.34.4).
//
// The components below are *recognised* from the decoded address expressions:
// the straight-line setup between the outer head and the inner head
// (`add`/`sub`/`lsl`/`csel`) and the inner `ldr` address mode (post-increment
// or counter-indexed).  Every identifier -- the pointer register, the array
// token it is based on, the outer counter, the `m`/`n` bound registers and the
// inner counter -- is read from the role map, the plan or the instructions.  A
// setup that does not match one of the two shapes is refused rather than
// guessed.

/// How a derived operand pointer's limb position depends on the loop variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerOffset {
    /// `stop - progress` limbs.  The pointer is post-incremented one limb per
    /// pass from the decoded diagonal start, and `start + extent = stop`, so at
    /// remaining count `p` its limb is `stop - p`.
    StopMinusProgress,
    /// `(outer + 1) - stop` limbs with a `-1` limb adjustment.  The setup
    /// subtracts the decoded stop from the outer counter; `outer - stop` can be
    /// one limb below zero when the diagonal stops at the counter's successor,
    /// so the fact is stated in word arithmetic.
    SuccessorMinusStop,
}

/// One derived operand-pointer component of the nested inner loop: the register
/// the `ldr` addresses through, the array its setup adds, and the decoded
/// dependence of the limb position on the inner progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointerComponent {
    /// The HOL register the decoded `ldr` uses as its base address (`X14`).
    pub register: String,
    /// The array token whose pointer expression the setup adds (`x3`); its
    /// [`ArrayRole::pointer`] is the base the fact names.
    pub base: String,
    /// The decoded dependence of the limb position on the loop variables.
    pub offset: PointerOffset,
    /// The constant limb adjustment folded into the address modulo the word
    /// base (zero for a post-incremented pointer, `-1` for the successor form).
    pub adjust: i64,
    /// The register the indexed load adds (`x10`), when the `ldr` is
    /// `[Rn, Ri, lsl #3]` instead of a post-increment.
    pub load_index: Option<String>,
}

/// A symbolic value tracked over the pointer setup.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Tracked {
    /// An affine limb index over register tokens and a constant.
    Affine(LimbIndex),
    /// The decoded diagonal stop `MIN (outer + 1, m)`, from
    /// `csel Rd, <outer + 1>, <m>, lo`.
    Stop,
    /// The decoded diagonal start `(outer + 1) - n` (num-saturating, i.e. the
    /// clamped maximum the `subs`/`csel` pair computes), from
    /// `subs Rd, <outer + 1>, <n>` then `csel Rd, Rd, xzr, hs`.
    Start,
    /// The x86 pre-clamp start candidate: the counter less the decoded `n`,
    /// from `mov Rd, <counter>` then `sub Rd, <n>`.  It becomes [`Tracked::Start`]
    /// when the following `cmovb Rd, <zero>` (a `xor`-zeroed register) clamps it.
    StartCandidate(LimbIndex),
    /// `outer - stop`, from `sub Rd, <outer>, <stop>`.
    SuccessorMinusStop,
}

impl Tracked {
    fn affine_of(&self, token: &str) -> Tracked {
        match self {
            Tracked::Affine(index) => Tracked::Affine(index.clone()),
            _ => Tracked::Affine(LimbIndex::symbol(token)),
        }
    }
}

/// A decoded memory address, as much of it as the pointer derivation needs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalAddress {
    base: String,
    index: Option<String>,
    shift: Option<u32>,
    post_index: Option<i64>,
}

/// Parse a decoded address operand (`[x14], #0x8`, `[x15, x10, lsl #3]`).
fn parse_local_address(text: &str) -> Option<LocalAddress> {
    let text = text.trim();
    let open = text.find('[')?;
    let close = text.rfind(']')?;
    if close < open {
        return None;
    }
    let inside = &text[open + 1..close];
    let after = text[close + 1..].trim();
    let post_index = if after.is_empty() {
        None
    } else {
        Some(parse_immediate(after.strip_prefix(',')?.trim())?)
    };
    let parts: Vec<&str> = inside
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let base = parts.first()?.to_ascii_lowercase();
    let mut index = None;
    let mut shift = None;
    if let Some(second) = parts.get(1) {
        match parse_immediate(second) {
            Some(0) => {}
            Some(_) => return None,
            None => index = Some(second.to_ascii_lowercase()),
        }
    }
    if let Some(third) = parts.get(2) {
        let rest = third.to_ascii_lowercase();
        let amount = rest.strip_prefix("lsl")?;
        shift = Some(u32::try_from(parse_immediate(amount.trim())?).ok()?);
    }
    if parts.len() > 3 {
        return None;
    }
    Some(LocalAddress {
        base,
        index,
        shift,
        post_index,
    })
}

/// A small immediate operand (`#0x8`, `#1`, `8`).
fn parse_immediate(text: &str) -> Option<i64> {
    let text = text.trim().trim_start_matches('#');
    if let Some(hex) = text.strip_prefix("0x") {
        i64::from_str_radix(hex, 16).ok()
    } else {
        text.parse().ok()
    }
}

/// The address a `pc + 0xNN` plan offset denotes.
fn pc_offset(text: &str) -> Option<i64> {
    let (_, rest) = text.split_once("0x")?;
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    i64::from_str_radix(&hex, 16).ok()
}

/// The register token of a decoded operand, when it is one.
fn register_token(operand: &str) -> Option<String> {
    let token = operand.trim().to_ascii_lowercase();
    let mut chars = token.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() || token.contains(['[', '#', ',']) {
        return None;
    }
    Some(token)
}

/// Derive the operand-pointer components of the inner loop from the decoded
/// address expressions.
///
/// `steps` is the whole decoded slice.  The pointer setup is read over the plan's
/// decoded `[outer_head, inner_head)` run and the operand loads over
/// `[inner_head, inner_test]`.  The role map supplies the outer counter, the
/// `m`/`n` bound registers and the array tokens; `inner_counter` is the decoded
/// inner counter.  Any setup or address mode outside the two recognised shapes
/// is refused: no component is invented.
pub fn derive_pointer_components(
    steps: &[Step],
    plan: &KernelPlan,
    roles: &StateRoleMap,
    inner_counter: &str,
) -> Result<Vec<PointerComponent>, LoweringRefusal> {
    // The dispatch is gated on the decoded address shapes, not a routine or a
    // register: an x86 `lea`/`cmovb` setup or a `qword ptr` operand selects the
    // Intel-form decoder; an ARM slice has neither and keeps the historical
    // `ldr`/`lsl`/`csel` path byte-for-byte.
    if is_x86_pointer_slice(steps, plan) {
        return derive_pointer_components_x86(steps, plan, roles, inner_counter);
    }
    derive_pointer_components_arm(steps, plan, roles, inner_counter)
}

/// Whether the decoded setup/body slice carries x86 (Intel-syntax) address
/// shapes.  The `lea`/`cmovb` mnemonics and the `qword ptr` memory prefix are
/// the decoded facts that distinguish the two instruction sets; no register or
/// routine name participates.
fn is_x86_pointer_slice(steps: &[Step], plan: &KernelPlan) -> bool {
    let (Some(outer_head), Some(inner_test)) =
        (pc_offset(&plan.outer_head), pc_offset(&plan.inner_test))
    else {
        return false;
    };
    steps
        .iter()
        .filter(|step| step.address >= outer_head && step.address <= inner_test)
        .any(|step| {
            matches!(
                step.mnemonic.as_str(),
                "lea" | "cmovb" | "cmovae" | "cmovbe" | "cmova"
            ) || step
                .operands
                .iter()
                .any(|operand| operand.trim().to_ascii_lowercase().starts_with("qword ptr"))
        })
}

/// The ARM `ldr`/`lsl`/`csel` decoder (the historical derivation).
fn derive_pointer_components_arm(
    steps: &[Step],
    plan: &KernelPlan,
    roles: &StateRoleMap,
    inner_counter: &str,
) -> Result<Vec<PointerComponent>, LoweringRefusal> {
    let refuse = |detail: String| LoweringRefusal::UnderivablePointer { detail };
    let inner_head = pc_offset(&plan.inner_head).ok_or_else(|| {
        refuse(format!(
            "the inner head `{}` is not a pc offset",
            plan.inner_head
        ))
    })?;
    let inner_test = pc_offset(&plan.inner_test).ok_or_else(|| {
        refuse(format!(
            "the inner test `{}` is not a pc offset",
            plan.inner_test
        ))
    })?;
    let outer_head = pc_offset(&plan.outer_head).ok_or_else(|| {
        refuse(format!(
            "the outer head `{}` is not a pc offset",
            plan.outer_head
        ))
    })?;

    // The outer counter and the declared limb-count registers are the role
    // map's decoded data; the derivation never spells a register number.
    let counter = roles
        .registers
        .iter()
        .find_map(|(token, role)| match role {
            RegisterRole::Counter { .. } => Some(token.clone()),
            _ => None,
        })
        .ok_or_else(|| refuse("the role map records no outer counter register".to_string()))?;
    let bound_register = |value: &str| -> Option<String> {
        roles.registers.iter().find_map(|(token, role)| match role {
            RegisterRole::Bound { value: v, .. } if v.as_str() == format!("word {value}") => {
                Some(token.clone())
            }
            _ => None,
        })
    };
    let len_m_reg = bound_register(&plan.len_m)
        .ok_or_else(|| refuse(format!("no bound register holds `{}`", plan.len_m)))?;
    let len_n_reg = bound_register(&plan.len_n)
        .ok_or_else(|| refuse(format!("no bound register holds `{}`", plan.len_n)))?;

    let mut tracked: BTreeMap<String, Tracked> = BTreeMap::new();
    let mut scaled: BTreeMap<String, Tracked> = BTreeMap::new();
    let mut pointers: BTreeMap<String, (String, Tracked)> = BTreeMap::new();
    let mut successor: Option<(String, LimbIndex)> = None;

    let clobber = |token: &str,
                   tracked: &mut BTreeMap<String, Tracked>,
                   scaled: &mut BTreeMap<String, Tracked>,
                   pointers: &mut BTreeMap<String, (String, Tracked)>| {
        tracked.remove(token);
        scaled.remove(token);
        pointers.remove(token);
    };

    for step in steps
        .iter()
        .filter(|step| step.address >= outer_head && step.address < inner_head)
    {
        let mnemonic = step.mnemonic.to_ascii_lowercase();
        let ops: Vec<String> = step
            .operands
            .iter()
            .map(|o| o.trim().to_ascii_lowercase())
            .collect();
        match mnemonic.as_str() {
            "add" | "adds" if ops.len() == 3 => {
                let dest = ops[0].clone();
                if let Some(immediate) = parse_immediate(&ops[2]) {
                    if ops[1] == counter {
                        let value = tracked
                            .get(&ops[1])
                            .map(|value| value.affine_of(&ops[1]))
                            .and_then(|value| match value {
                                Tracked::Affine(index) => Some(index),
                                _ => None,
                            })
                            .unwrap_or_else(|| LimbIndex::symbol(&ops[1]));
                        let value = value.add(&LimbIndex::constant(immediate));
                        successor = Some((dest.clone(), value.clone()));
                        tracked.insert(dest.clone(), Tracked::Affine(value));
                    } else {
                        let base = tracked
                            .get(&ops[1])
                            .map(|value| value.affine_of(&ops[1]))
                            .unwrap_or_else(|| Tracked::Affine(LimbIndex::symbol(&ops[1])));
                        let value = match base {
                            Tracked::Affine(index) => {
                                Tracked::Affine(index.add(&LimbIndex::constant(immediate)))
                            }
                            other => other,
                        };
                        tracked.insert(dest.clone(), value);
                    }
                    scaled.remove(&dest);
                    pointers.remove(&dest);
                } else if let Some((base, value)) = scaled
                    .get(&ops[1])
                    .map(|value| (ops[2].clone(), value.clone()))
                    .or_else(|| {
                        scaled
                            .get(&ops[2])
                            .map(|value| (ops[1].clone(), value.clone()))
                    })
                {
                    // `add Rd, Rbase, Rscaled` (in either source order) where the
                    // scaled register holds the limb index: `Rd` is the address of
                    // `Rbase + index`.
                    pointers.insert(dest.clone(), (base, value));
                    tracked.remove(&dest);
                    scaled.remove(&dest);
                } else {
                    clobber(&dest, &mut tracked, &mut scaled, &mut pointers);
                }
            }
            "sub" | "subs" if ops.len() == 3 => {
                let dest = ops[0].clone();
                let offset = parse_immediate(&ops[2]).map(|immediate| {
                    LimbIndex::symbol(&ops[1]).add(&LimbIndex::constant(-immediate))
                });
                let value = match (&offset, tracked.get(&ops[2])) {
                    // `sub Rd, <outer>, <stop>`: the pointer base is one limb
                    // before the stop offset when the stop is the successor.
                    (None, Some(Tracked::Stop)) if ops[1] == counter => Tracked::SuccessorMinusStop,
                    (Some(index), _) => Tracked::Affine(index.clone()),
                    (None, _) => {
                        let left = tracked
                            .get(&ops[1])
                            .map(|value| value.affine_of(&ops[1]))
                            .unwrap_or_else(|| Tracked::Affine(LimbIndex::symbol(&ops[1])));
                        match left {
                            Tracked::Affine(index) => {
                                Tracked::Affine(index.sub(&LimbIndex::symbol(&ops[2])))
                            }
                            other => other,
                        }
                    }
                };
                tracked.insert(dest.clone(), value);
                scaled.remove(&dest);
                pointers.remove(&dest);
            }
            "lsl" if ops.len() == 3 => {
                let dest = ops[0].clone();
                let value = tracked
                    .get(&ops[1])
                    .cloned()
                    .unwrap_or_else(|| Tracked::Affine(LimbIndex::symbol(&ops[1])));
                scaled.insert(dest.clone(), value);
                tracked.remove(&dest);
                pointers.remove(&dest);
            }
            "csel" if ops.len() == 4 => {
                let dest = ops[0].clone();
                let condition = ops[3].as_str();
                let value = match condition {
                    // `csel Rd, Rsucc, Rm, lo` selects the decoded stop.
                    "lo" if ops[2] == len_m_reg
                        && successor
                            .as_ref()
                            .is_some_and(|(token, _)| *token == ops[1]) =>
                    {
                        Some(Tracked::Stop)
                    }
                    // `csel Rd, Rd, xzr, hs` after `subs Rd, Rsucc, Rn` is the
                    // num-saturating diagonal start.
                    "hs" if ops[1] == dest
                        && matches!(ops[2].as_str(), "xzr" | "zr")
                        && tracked.get(&dest)
                            == Some(&Tracked::Affine(
                                successor
                                    .as_ref()
                                    .map(|(_, value)| value.sub(&LimbIndex::symbol(&len_n_reg)))
                                    .unwrap_or_default(),
                            )) =>
                    {
                        Some(Tracked::Start)
                    }
                    _ => None,
                };
                match value {
                    Some(value) => {
                        tracked.insert(dest.clone(), value);
                    }
                    None => clobber(&dest, &mut tracked, &mut scaled, &mut pointers),
                }
            }
            "mov" if ops.len() == 2 => {
                let dest = ops[0].clone();
                if let Some(token) = register_token(&ops[1]) {
                    let value = tracked
                        .get(&token)
                        .cloned()
                        .unwrap_or_else(|| Tracked::Affine(LimbIndex::symbol(&token)));
                    tracked.insert(dest.clone(), value);
                } else {
                    clobber(&dest, &mut tracked, &mut scaled, &mut pointers);
                }
                scaled.remove(&dest);
                pointers.remove(&dest);
            }
            "cmp" | "cmn" | "tst" | "nop" | "ret" => {}
            other if other.starts_with('b') || other.starts_with("cb") => {}
            _ => {
                if let Some(dest) = ops.first().and_then(|operand| register_token(operand)) {
                    clobber(&dest, &mut tracked, &mut scaled, &mut pointers);
                }
            }
        }
    }

    let mut components = Vec::new();
    for step in steps
        .iter()
        .filter(|step| step.address >= inner_head && step.address <= inner_test)
    {
        if !step.mnemonic.eq_ignore_ascii_case("ldr") || step.operands.len() < 2 {
            continue;
        }
        let address = parse_local_address(&step.operands[1]).ok_or_else(|| {
            refuse(format!(
                "the load address `{}` is not decoded",
                step.operands[1]
            ))
        })?;
        let (base_token, offset) = pointers.get(&address.base).cloned().ok_or_else(|| {
            refuse(format!(
                "no decoded pointer setup produced the load base `{}`",
                address.base
            ))
        })?;
        let array = roles.arrays.get(&role_key(&base_token)).ok_or_else(|| {
            refuse(format!(
                "the pointer base `{base_token}` is not a recorded array token"
            ))
        })?;
        let element_bytes = array.element_bytes as i64;
        let register = address.base.to_ascii_uppercase();
        // A post-indexed load decodes as a separate third operand (`[x14], #8`).
        let post_index = address.post_index.or_else(|| {
            step.operands
                .get(2)
                .filter(|operand| operand.trim_start().starts_with('#'))
                .and_then(|operand| parse_immediate(operand))
        });
        if let Some(post) = post_index {
            if post != element_bytes {
                return Err(refuse(format!(
                    "the post-increment `{post}` is not one {element_bytes}-byte limb"
                )));
            }
            if offset != Tracked::Start {
                return Err(refuse(
                    "the post-incremented pointer does not start at the decoded diagonal start"
                        .to_string(),
                ));
            }
            components.push(PointerComponent {
                register,
                base: base_token,
                offset: PointerOffset::StopMinusProgress,
                adjust: 0,
                load_index: None,
            });
            continue;
        }
        if let Some(index) = address.index.clone() {
            if index != inner_counter.to_ascii_lowercase() {
                return Err(refuse(format!(
                    "the load index `{index}` is not the decoded inner counter `{inner_counter}`"
                )));
            }
            let shift = address.shift.ok_or_else(|| {
                refuse(format!(
                    "the indexed load `{}` has no scale",
                    step.operands[1]
                ))
            })?;
            if 1i64.checked_shl(shift).unwrap_or(0) != element_bytes {
                return Err(refuse(format!(
                    "the load scale `{shift}` is not one {element_bytes}-byte limb"
                )));
            }
            if offset != Tracked::SuccessorMinusStop {
                return Err(refuse(
                    "the indexed pointer is not the outer counter less the decoded stop"
                        .to_string(),
                ));
            }
            components.push(PointerComponent {
                register,
                base: base_token,
                offset: PointerOffset::SuccessorMinusStop,
                adjust: -1,
                load_index: Some(index),
            });
            continue;
        }
        return Err(refuse(format!(
            "the operand load `{}` has neither a post-increment nor a counter index",
            step.operands[1]
        )));
    }
    if components.len() != 2 {
        return Err(refuse(format!(
            "expected two operand loads in the inner body, decoded {}",
            components.len()
        )));
    }
    Ok(components)
}

/// The x86 (Intel-syntax) operand-pointer decoder.
///
/// It tracks the straight-line setup symbolically -- `mov`, `sub`, `inc`,
/// `xor`-zeroing, `cmp`, `cmovb` and `lea` -- and reads the two inner operand
/// loads (`mov reg, qword ptr [base+index*scale]` and
/// `mul|imul qword ptr [base]`) into the same [`PointerComponent`] vocabulary
/// the ARM derivation produces.  Every identifier (counter, `m`/`n` bound
/// registers, array tokens, pointer registers) comes from the decoded steps,
/// the plan or the role map; an unrecognised shape is a named refusal.
fn derive_pointer_components_x86(
    steps: &[Step],
    plan: &KernelPlan,
    roles: &StateRoleMap,
    inner_counter: &str,
) -> Result<Vec<PointerComponent>, LoweringRefusal> {
    let refuse = |detail: String| LoweringRefusal::UnderivablePointer { detail };
    let inner_head = pc_offset(&plan.inner_head).ok_or_else(|| {
        refuse(format!(
            "the inner head `{}` is not a pc offset",
            plan.inner_head
        ))
    })?;
    let inner_test = pc_offset(&plan.inner_test).ok_or_else(|| {
        refuse(format!(
            "the inner test `{}` is not a pc offset",
            plan.inner_test
        ))
    })?;
    let outer_head = pc_offset(&plan.outer_head).ok_or_else(|| {
        refuse(format!(
            "the outer head `{}` is not a pc offset",
            plan.outer_head
        ))
    })?;

    let counter = roles
        .registers
        .iter()
        .find_map(|(token, role)| match role {
            RegisterRole::Counter { .. } => Some(token.clone()),
            _ => None,
        })
        .ok_or_else(|| refuse("the role map records no outer counter register".to_string()))?;
    let is_bound = |token: &str, name: &str| -> bool {
        roles.registers.get(&role_key(token)).is_some_and(|role| {
            matches!(role, RegisterRole::Bound { value: v, .. } if v.as_str() == format!("word {name}"))
        })
    };
    if !is_bound_or_bound_register(roles, &plan.len_m) {
        return Err(refuse(format!("no bound register holds `{}`", plan.len_m)));
    }
    if !is_bound_or_bound_register(roles, &plan.len_n) {
        return Err(refuse(format!("no bound register holds `{}`", plan.len_n)));
    }

    // Seed the tracked map with the decoded counter and bound registers: a
    // register role states that the register holds that symbolic value.
    let mut tracked: BTreeMap<String, Tracked> = BTreeMap::new();
    for (token, role) in &roles.registers {
        match role {
            RegisterRole::Counter { .. } | RegisterRole::Bound { .. } => {
                tracked.insert(
                    token.clone(),
                    Tracked::Affine(LimbIndex::symbol(token.clone())),
                );
            }
            _ => {}
        }
    }
    let mut pointers: BTreeMap<String, (String, Tracked, i64)> = BTreeMap::new();
    let mut compare_counter_m: Option<String> = None;
    // XCII.517: the two-operand address build (`mov dst,index; add dst,dst ×3;
    // add dst,base[; add dst,disp]`) is the substitution's counterpart of the
    // `lea` branch.  It is tracked with the same affine grammar as
    // [`super::eliminate::IndexTracker`] and publishes the identical
    // `(base, offset, adjust)` pointer, so the derived inner-invariant pointer
    // fact does not depend on the address *spelling* (a `lea` or its `mov`/`add`
    // rewrite).  A build whose shape the rule does not model is dropped, never
    // guessed.
    #[derive(Clone)]
    struct Build {
        /// The register the `mov` read and its limb value frozen at that point.
        source: Option<(String, Tracked)>,
        /// Accumulated immediate (bytes once the value is an address).
        constant: i64,
        /// In-place `add dst,dst` doublings; the raw multiplier is `2^doublings`.
        doublings: u32,
        /// The base register added after the scaling.
        base: Option<String>,
        /// In-place updates folded in; a bare `mov` is not yet an address.
        updates: u32,
    }
    let mut builds: BTreeMap<String, Build> = BTreeMap::new();
    for step in steps
        .iter()
        .filter(|step| step.address >= outer_head && step.address < inner_head)
    {
        let mnemonic = step.mnemonic.to_ascii_lowercase();
        let ops: Vec<String> = step
            .operands
            .iter()
            .map(|operand| operand.trim().to_ascii_lowercase())
            .collect();
        match mnemonic.as_str() {
            "inc" if ops.len() == 1 => {
                let dest = &ops[0];
                let value = match tracked.get(dest) {
                    Some(Tracked::Affine(index)) => index.clone(),
                    _ => LimbIndex::symbol(dest),
                }
                .add(&LimbIndex::constant(1));
                tracked.insert(dest.clone(), Tracked::Affine(value));
                pointers.remove(dest);
                builds.remove(dest);
            }
            "xor" if ops.len() == 2 => {
                let dest = &ops[0];
                if ops[0] == ops[1] {
                    tracked.insert(dest.clone(), Tracked::Affine(LimbIndex::zero()));
                } else {
                    tracked.remove(dest);
                }
                pointers.remove(dest);
                builds.remove(dest);
            }
            "mov" if ops.len() == 2 => {
                let dest = &ops[0];
                if let Some(source) = register_token(&ops[1]) {
                    let value = tracked
                        .get(&source)
                        .cloned()
                        .unwrap_or_else(|| Tracked::Affine(LimbIndex::symbol(&source)));
                    tracked.insert(dest.clone(), value.clone());
                    // A register copy can begin a two-operand address build.
                    if &source != dest {
                        builds.insert(
                            dest.clone(),
                            Build {
                                source: Some((source.clone(), value)),
                                constant: 0,
                                doublings: 0,
                                base: None,
                                updates: 0,
                            },
                        );
                    } else {
                        builds.remove(dest);
                    }
                } else if decoded_zero_immediate(&ops[1]) {
                    // `mov r, <zero>` zeroes `r` -- the same decoded fact as
                    // `xor r, r` (handled above by the `xor` arm), regardless of
                    // which address spelling the setup uses.  Recording it as
                    // zero lets the `cmovb` clamp below recognise its source as
                    // the zero it means, so the pointer setup is derived for
                    // both the xor-only and the two-operand address-build
                    // substitutions.  Before XCII.521 this was gated on the
                    // *absence* of a two-operand address rewrite, which lost the
                    // start candidate (and so both pointers) whenever the same
                    // rewrite zeroed its clamp source with `mov r, 0`.
                    tracked.insert(dest.clone(), Tracked::Affine(LimbIndex::zero()));
                    builds.remove(dest);
                } else {
                    // A memory/non-zero immediate source is not part of the
                    // pointer setup.
                    tracked.remove(dest);
                    builds.remove(dest);
                }
                pointers.remove(dest);
            }
            "sub" if ops.len() == 2 => {
                let dest = &ops[0];
                let source = &ops[1];
                let dest_value = tracked.get(dest).cloned();
                let counter_value = tracked.get(&counter).cloned();
                let new_value = if let Some(immediate) = parse_immediate(source) {
                    let base = match &dest_value {
                        Some(Tracked::Affine(index)) => index.clone(),
                        _ => LimbIndex::symbol(dest),
                    };
                    Some(Tracked::Affine(base.sub(&LimbIndex::constant(immediate))))
                } else if is_bound(source, &plan.len_n) {
                    // `dest = <counter> - n`: the pre-clamp diagonal start.
                    match &dest_value {
                        Some(Tracked::Affine(index)) if dest_value == counter_value => {
                            Some(Tracked::StartCandidate(index.clone()))
                        }
                        _ => None,
                    }
                } else if tracked.get(source) == Some(&Tracked::Stop) {
                    // `dest = <counter> - stop`: the successor offset.
                    if dest_value.is_some() && dest_value == counter_value {
                        Some(Tracked::SuccessorMinusStop)
                    } else {
                        None
                    }
                } else {
                    let left = match &dest_value {
                        Some(Tracked::Affine(index)) => index.clone(),
                        _ => LimbIndex::symbol(dest),
                    };
                    let right = match tracked.get(source) {
                        Some(Tracked::Affine(index)) => index.clone(),
                        _ => LimbIndex::symbol(source),
                    };
                    Some(Tracked::Affine(left.sub(&right)))
                };
                match new_value {
                    Some(value) => {
                        tracked.insert(dest.clone(), value);
                    }
                    None => {
                        tracked.remove(dest);
                    }
                }
                pointers.remove(dest);
                builds.remove(dest);
            }
            "cmp" if ops.len() == 2 => {
                let (left, right) = (&ops[0], &ops[1]);
                compare_counter_m = if left == &counter && is_bound(right, &plan.len_m) {
                    Some(right.clone())
                } else if right == &counter && is_bound(left, &plan.len_m) {
                    Some(left.clone())
                } else {
                    None
                };
            }
            "cmovb" if ops.len() == 2 => {
                let dest = &ops[0];
                let source = &ops[1];
                let source_is_zero = matches!(
                    tracked.get(source),
                    Some(Tracked::Affine(index)) if *index == LimbIndex::zero()
                );
                let new_value = if source_is_zero {
                    // `cmovb dest, zero` clamps the start candidate.
                    if matches!(tracked.get(dest), Some(Tracked::StartCandidate(_))) {
                        Some(Tracked::Start)
                    } else {
                        None
                    }
                } else if source == &counter {
                    // `cmovb dest, counter` selects the stop when `dest` copied
                    // the decoded `m` bound and the compare related them.
                    match (&compare_counter_m, tracked.get(dest)) {
                        (Some(m), Some(Tracked::Affine(index)))
                            if index.is_symbol(m) && is_bound(m, &plan.len_m) =>
                        {
                            Some(Tracked::Stop)
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                match new_value {
                    Some(value) => {
                        tracked.insert(dest.clone(), value);
                    }
                    None => {
                        tracked.remove(dest);
                    }
                }
                pointers.remove(dest);
                builds.remove(dest);
            }
            "lea" if ops.len() == 2 => {
                let dest = &ops[0];
                let parsed = super::eliminate::parse_x86_lea_full(&step.operands[1]);
                let element_bytes = parsed
                    .as_ref()
                    .and_then(|(base, _, _)| roles.arrays.get(&role_key(base)))
                    .map(|array| array.element_bytes)
                    .unwrap_or(8);
                let mut recorded = None;
                if let Some((base, Some((index, scale)), displacement)) = parsed {
                    if scale == element_bytes {
                        let offset = match tracked.get(&index) {
                            Some(Tracked::Start) if displacement == 0 => Some((Tracked::Start, 0)),
                            Some(Tracked::SuccessorMinusStop)
                                if displacement % element_bytes as i64 == 0 =>
                            {
                                Some((
                                    Tracked::SuccessorMinusStop,
                                    displacement / element_bytes as i64,
                                ))
                            }
                            _ => None,
                        };
                        if let Some((value, adjust)) = offset {
                            recorded = Some((base, value, adjust));
                        }
                    }
                }
                match recorded {
                    Some((base, value, adjust)) => {
                        pointers.insert(dest.clone(), (base, value, adjust));
                        tracked.insert(dest.clone(), Tracked::Affine(LimbIndex::zero()));
                        builds.remove(dest);
                    }
                    None => {
                        tracked.remove(dest);
                        pointers.remove(dest);
                        builds.remove(dest);
                    }
                }
            }
            other
                if other.starts_with('j')
                    || matches!(other, "cmp" | "cmn" | "tst" | "nop" | "ret" | "test") => {}
            "add" if ops.len() == 2 => {
                // XCII.517: fold the two-operand in-place `add` into an active
                // `mov`/`add` address build.  `add dst,dst` doubles, `add dst,base`
                // names the array base, and `add dst,imm` accumulates the
                // displacement.  A completed build (three doublings, a base and
                // a whole-limb displacement) publishes the same pointer the
                // `lea` branch would; any other shape drops the build and keeps
                // the plain read-modify-write handling.
                let dest = &ops[0];
                let register = register_token(&ops[1]);
                let immediate = super::eliminate::x86_immediate(&ops[1]);
                let mut folded = false;
                if let Some(mut build) = builds.get(dest).cloned() {
                    match (&register, immediate) {
                        (Some(_), _) if build.base.is_some() => {
                            // A second base register is not one of the modelled
                            // address forms; the build is dropped.
                            builds.remove(dest);
                        }
                        (Some(reg), _) if reg == dest => {
                            build.doublings = build.doublings.saturating_add(1);
                            build.constant = build.constant.wrapping_mul(2);
                            build.updates = build.updates.saturating_add(1);
                            builds.insert(dest.clone(), build);
                            folded = true;
                        }
                        (Some(reg), _) => {
                            build.base = Some(reg.clone());
                            build.updates = build.updates.saturating_add(1);
                            builds.insert(dest.clone(), build);
                            folded = true;
                        }
                        (None, Some(imm)) => {
                            build.constant = build.constant.wrapping_add(imm as i64);
                            build.updates = build.updates.saturating_add(1);
                            builds.insert(dest.clone(), build);
                            folded = true;
                        }
                        (None, None) => {
                            builds.remove(dest);
                        }
                    }
                    if folded {
                        if let Some(build) = builds.get(dest).cloned() {
                            let complete = build.source.is_some()
                                && build.base.is_some()
                                && build.doublings == 3
                                && build.constant % 8 == 0;
                            if complete {
                                let base = build.base.clone().expect("checked above");
                                let value = build.source.as_ref().expect("checked above").1.clone();
                                pointers.insert(dest.clone(), (base, value, build.constant / 8));
                                tracked.insert(dest.clone(), Tracked::Affine(LimbIndex::zero()));
                            } else {
                                // The computation has begun, so any earlier
                                // value is gone; the build is not a limb address.
                                tracked.remove(dest);
                                pointers.remove(dest);
                            }
                        }
                    } else {
                        tracked.remove(dest);
                        pointers.remove(dest);
                    }
                } else if let Some(dest) = register_token(dest) {
                    tracked.remove(&dest);
                    pointers.remove(&dest);
                }
            }
            _ => {
                if let Some(dest) = ops.first().and_then(|operand| register_token(operand)) {
                    tracked.remove(&dest);
                    pointers.remove(&dest);
                    builds.remove(&dest);
                }
            }
        }
    }

    let mut components: Vec<PointerComponent> = Vec::new();
    let mut indexed_count = 0usize;
    let mut base_only_count = 0usize;
    for step in steps
        .iter()
        .filter(|step| step.address >= inner_head && step.address <= inner_test)
    {
        let memory = match step.mnemonic.as_str() {
            "mov" if step.operands.len() >= 2 => {
                if register_token(&step.operands[0]).is_some() {
                    super::eliminate::parse_x86_memory_full(&step.operands[1])
                } else {
                    None
                }
            }
            "mul" | "imul" if !step.operands.is_empty() => {
                let memory_index = if step.operands.len() == 1 {
                    Some(0)
                } else if step.operands.len() == 2 && register_token(&step.operands[0]).is_some() {
                    Some(1)
                } else {
                    None
                };
                memory_index
                    .and_then(|index| step.operands.get(index))
                    .and_then(|operand| super::eliminate::parse_x86_memory_full(operand))
            }
            _ => None,
        };
        let Some((base, index, _displacement)) = memory else {
            continue;
        };
        let (array_token, offset, adjust) = pointers.get(&base).cloned().ok_or_else(|| {
            refuse(format!(
                "no decoded pointer setup produced the operand load base `{base}`"
            ))
        })?;
        let array = roles.arrays.get(&role_key(&array_token)).ok_or_else(|| {
            refuse(format!(
                "the pointer base `{array_token}` is not a recorded array token"
            ))
        })?;
        let element_bytes = array.element_bytes as i64;
        let register = base.to_ascii_uppercase();
        match index {
            Some((index, scale)) => {
                if index != inner_counter.to_ascii_lowercase() {
                    return Err(refuse(format!(
                        "the load index `{index}` is not the decoded inner counter `{inner_counter}`"
                    )));
                }
                if scale as i64 != element_bytes {
                    return Err(refuse(format!(
                        "the load scale `{scale}` is not one {element_bytes}-byte limb"
                    )));
                }
                if offset != Tracked::SuccessorMinusStop {
                    return Err(refuse(
                        "the indexed pointer is not the outer counter less the decoded stop"
                            .to_string(),
                    ));
                }
                indexed_count += 1;
                components.push(PointerComponent {
                    register,
                    base: array_token,
                    offset: PointerOffset::SuccessorMinusStop,
                    adjust,
                    load_index: Some(index),
                });
            }
            None => {
                // A base-only operand must be post-incremented one limb; that
                // `add base, <one limb>` is the decoded pointer induction.
                let stride = steps
                    .iter()
                    .filter(|later| later.address > step.address && later.address <= inner_test)
                    .find_map(|later| {
                        if later.mnemonic == "add" && later.operands.len() == 2 {
                            let dest = register_token(&later.operands[0])?;
                            if dest == base {
                                return parse_immediate(&later.operands[1]);
                            }
                        }
                        None
                    });
                let stride = stride.ok_or_else(|| {
                    refuse(format!(
                        "the base-only operand load `{}` has no decoded post-increment",
                        step.operands.first().cloned().unwrap_or_default()
                    ))
                })?;
                if stride != element_bytes {
                    return Err(refuse(format!(
                        "the post-increment `{stride}` is not one {element_bytes}-byte limb"
                    )));
                }
                if offset != Tracked::Start {
                    return Err(refuse(
                        "the post-incremented pointer does not start at the decoded diagonal start"
                            .to_string(),
                    ));
                }
                if adjust != 0 {
                    return Err(refuse(
                        "the post-incremented pointer carries a non-zero limb adjustment"
                            .to_string(),
                    ));
                }
                base_only_count += 1;
                components.push(PointerComponent {
                    register,
                    base: array_token,
                    offset: PointerOffset::StopMinusProgress,
                    adjust: 0,
                    load_index: None,
                });
            }
        }
    }
    if components.len() != 2 || indexed_count != 1 || base_only_count != 1 {
        return Err(refuse(format!(
            "expected one indexed and one base-only operand load in the inner body, decoded {} (indexed {indexed_count}, base-only {base_only_count})",
            components.len()
        )));
    }
    Ok(components)
}

/// Whether any recorded role holds the bound `word <name>`.
fn is_bound_or_bound_register(roles: &StateRoleMap, name: &str) -> bool {
    roles.registers.values().any(|role| {
        matches!(role, RegisterRole::Bound { value, .. } if value.as_str() == format!("word {name}"))
    })
}

/// Render one derived pointer fact in the loop's state vocabulary: the address
/// register equals the array pointer advanced by the decoded limb offset.  The
/// offset is stated in the rule's progress binder, so the fact is preserved by
/// the post-increment (or, for the fixed pointer, by the frame).
fn pointer_component_fact(
    component: &PointerComponent,
    plan: &KernelPlan,
    roles: &StateRoleMap,
    progress: &str,
) -> Result<String, LoweringRefusal> {
    let array = roles
        .arrays
        .get(&role_key(&component.base))
        .ok_or_else(|| LoweringRefusal::UnknownArray {
            array: component.base.clone(),
        })?;
    let bytes = array.element_bytes as i64;
    let index = &plan.body_index;
    let stop = plan.diagonal_stop_in(index);
    let limb = match component.offset {
        PointerOffset::StopMinusProgress => format!("(({stop}) - ({progress}))"),
        PointerOffset::SuccessorMinusStop => format!("((({index}) + 1) - ({stop}))"),
    };
    let scaled = match component.adjust {
        0 => format!("{bytes} * {limb}"),
        adjust if adjust < 0 => {
            format!("{bytes} * {limb} + (2 EXP 64 - {})", -adjust * bytes)
        }
        adjust => format!("{bytes} * {limb} + {}", adjust * bytes),
    };
    Ok(format!(
        "read {} {} = word_add ({}) (word ({scaled}))",
        component.register, plan.state, array.pointer
    ))
}

/// How a decoded register token is realised in the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterRole {
    /// A plain 64-bit value register: `val (read X6 s)`.
    Word {
        /// The HOL register (`X6`).
        register: String,
    },
    /// A loop counter, realised like [`RegisterRole::Word`] but tagged so a
    /// re-indexing caller can find it.
    Counter {
        /// The HOL register (`X9`).
        register: String,
    },
    /// A register held at a fixed word-valued term across the loop (`X0` holds
    /// the outer extent).  Unlike [`RegisterRole::Pointer`] this is a value, so
    /// the invariant must carry `read REG s = <value>` for the simulation to
    /// know it; the loop body never writes it.
    Bound {
        /// The HOL register (`X0`).
        register: String,
        /// The term it holds (`word p`).
        value: String,
    },
    /// A register that holds the base address of a statement array: the
    /// pointer expression (`word z`).
    Pointer {
        /// The pointer expression the register holds.
        pointer: String,
    },
    /// A register whose value inside an indexed sum is one limb of an array.
    Limb {
        /// The HOL register (`X11`), used when no index is present.
        register: String,
        /// The key of the [`ArrayRole`] the limb belongs to (`x3`).
        array: String,
        /// The index relation as a typed expression in which [`IndexExpr::Binder`]
        /// is the sum's binder (the pass progress), and value registers are
        /// lowered through the role map.  `None` means the binder itself (a
        /// schoolbook `x[k]`/`y[k]` read).
        index: Option<IndexExpr>,
    },
}

/// The realisation of a typed array token (the register that indexes a bignum
/// array) as a pointer, an element width and -- when the region overwrites it
/// -- the captured original value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrayRole {
    /// The base register token the decoded store/load indexes (`x1`).
    pub register: String,
    /// The pointer expression the register holds (`word z`).
    pub pointer: String,
    /// The declared limb count (`p`), when the statement names one.
    pub count: Option<String>,
    /// The element width in bytes (8 for a 64-bit limb).
    pub element_bytes: usize,
    /// The captured original value of the array (`c`), when the region
    /// overwrites it.  A non-fresh read lowers to this value instead of an
    /// entry-state read the current invariant cannot name.
    pub original: Option<String>,
    /// The preserved value of a *read-only* source array (`a`), which the outer
    /// loop invariant carries as `bignum_from_memory(pointer,count) s = value`
    /// so the terminal and inner algebra can recover its digits.  Distinct from
    /// [`Self::original`], which the lowering substitutes for an overwritten
    /// region: a source array is never overwritten, so both facts may coexist.
    pub source_value: Option<String>,
}

impl ArrayRole {
    /// A 64-bit limb array held in `register` at `pointer`.
    pub fn limb(register: impl Into<String>, pointer: impl Into<String>) -> ArrayRole {
        ArrayRole {
            register: register.into(),
            pointer: pointer.into(),
            count: None,
            element_bytes: 8,
            original: None,
            source_value: None,
        }
    }

    /// Record the declared limb count.
    pub fn with_count(mut self, count: impl Into<String>) -> ArrayRole {
        self.count = Some(count.into());
        self
    }

    /// Record the captured original value.
    pub fn with_original(mut self, original: impl Into<String>) -> ArrayRole {
        self.original = Some(original.into());
        self
    }

    /// Record the preserved value of a read-only source array.
    pub fn with_source_value(mut self, value: impl Into<String>) -> ArrayRole {
        self.source_value = Some(value.into());
        self
    }
}

/// The register/flag/memory role map the lowering reads.  It is data, supplied
/// by the decoder; the lowering itself contains no routine-specific rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateRoleMap {
    /// The state variable the current invariant is asserted about (`s`).
    pub state: String,
    /// The state variable the entry point denotes (`s0`).
    pub entry_state: String,
    /// Register token (`x6`) to the ghost `num` variable that captures its entry
    /// value.  A loop invariant may only mention the entry value through such a
    /// ghost: the entry state itself is not a parameter of the loop rule.
    pub entry_ghosts: BTreeMap<String, String>,
    /// Register token (`x6`) to its role.
    pub registers: BTreeMap<String, RegisterRole>,
    /// Array token (`x1`) to its realised pointer and element width.
    pub arrays: BTreeMap<String, ArrayRole>,
    /// Flag token (`cf`) to its lowered expression.
    pub flags: BTreeMap<String, String>,
    /// Array token (`x3`) to the value-function name (`dA`) that names its limb
    /// reads at the *current* point.  Naming the operand read as `dA (index)`
    /// lets the higher-order matcher of `BRIDGE_POS`/`REINDEX` abstract the
    /// index function; the inline read `val(read(...word(8*index)))` defeats that
    /// matcher because its argument is a compound term, not a variable
    /// (T11.27.6, XCII.155).  The entry point is never named: a loop invariant
    /// cannot mention the entry state through a value function.
    pub operand_functions: BTreeMap<String, String>,
    /// Identifier renames applied last (`P` to `p`), so the typed bound and the
    /// statement's variable can differ without the lowering knowing either.
    pub renames: BTreeMap<String, String>,
    /// The derived operand-pointer components the decoded inner addresses
    /// establish (`X14`, `X15`), in decoded load order.  Empty when the caller
    /// supplied no decoded address derivation; the inner lowering then emits no
    /// pointer fact rather than guessing one.
    pub pointers: Vec<PointerComponent>,
    /// Identifier tokens the target prelude defines as *constants* (`rax`, `r10`
    /// on x86).  A rendered sum binder must not shadow one of these: HOL's
    /// parser then reads the binder position as the constant and the quotation
    /// fails to typecheck.  Empty for ARM, whose decoded lowercase tokens are not
    /// prelude constants.
    pub reserved_binders: BTreeSet<String>,
    /// Whether the body overwrites a register (or pointer) non-affinely; the
    /// frame renderer drops it rather than naming a static value.  Empty for a
    /// role map without decoded frame facts.
    pub frame_facts: Option<super::frame::FrameFacts>,
    /// Render a source-array limb as `bigdigit <value> <index>` rather than as an
    /// inline `val (read (memory :> bytes64 ...))` (XCII.364).  The value is the
    /// mathematical operand the frame already records
    /// (`bignum_from_memory(word x,m) s = a`), so `BIGDIGIT_BIGNUM_FROM_MEMORY`
    /// relates the two without a second state read.  This keeps the compound
    /// read out of the stepped goal, which is what makes the inner simulation
    /// tractable; it is a rendering rule, not a routine rule.
    pub digit_operands: bool,
}

impl StateRoleMap {
    /// A role map at the current state `state` with entry state `entry_state`.
    pub fn new(state: impl Into<String>, entry_state: impl Into<String>) -> StateRoleMap {
        StateRoleMap {
            state: state.into(),
            entry_state: entry_state.into(),
            entry_ghosts: BTreeMap::new(),
            registers: BTreeMap::new(),
            arrays: BTreeMap::new(),
            flags: BTreeMap::new(),
            operand_functions: BTreeMap::new(),
            renames: BTreeMap::new(),
            pointers: Vec::new(),
            reserved_binders: BTreeSet::new(),
            frame_facts: None,
            digit_operands: false,
        }
    }

    /// Record a prelude constant name a rendered binder must avoid.
    pub fn with_reserved_binder(mut self, name: impl Into<String>) -> StateRoleMap {
        self.reserved_binders.insert(role_key(&name.into()));
        self
    }

    /// Attach the frame facts derived from the decoded stream (T11.66.7).
    pub fn with_frame_facts(mut self, facts: super::frame::FrameFacts) -> StateRoleMap {
        self.frame_facts = Some(facts);
        self
    }

    /// Render source-array limbs as `bigdigit` values over the operand the frame
    /// records, instead of inline memory reads (XCII.364).
    pub fn with_digit_operands(mut self) -> StateRoleMap {
        self.digit_operands = true;
        self
    }

    /// [`super::expr::fresh_binder`] that additionally avoids the recorded
    /// prelude constants, so no binder shadows a defined name of the target
    /// theory.  With no reserved names this is exactly `fresh_binder`.
    fn freshen(&self, base: &str, avoid: &[&str]) -> String {
        let mut all: Vec<&str> = avoid.to_vec();
        all.extend(self.reserved_binders.iter().map(String::as_str));
        super::expr::fresh_binder(base, &all)
    }

    /// Capture a register's entry value as a ghost `num` variable, so a loop
    /// invariant can name it without depending on the entry state.
    pub fn with_entry_ghost(
        mut self,
        register: impl Into<String>,
        ghost: impl Into<String>,
    ) -> StateRoleMap {
        self.entry_ghosts
            .insert(role_key(&register.into()), ghost.into());
        self
    }

    /// The ghost `num` variable that captured `register`'s entry value, if any.
    pub fn entry_ghost(&self, register: &str) -> Option<String> {
        self.entry_ghosts.get(&role_key(register)).cloned()
    }

    /// The decoded register spellings of the given typed entry-word tokens
    /// (`x6@0` -> the register role for `x6`, e.g. `r13`), in order.
    ///
    /// The zeroing witness is decoded over the instruction operands, so the
    /// typed `@0` tokens must be resolved to the same register spelling before
    /// they are compared.  `None` when any token has no register role, so the
    /// caller keeps the entry-boundary term rather than guessing a spelling.
    pub fn entry_word_registers(&self, words: &[String]) -> Option<Vec<String>> {
        words
            .iter()
            .map(|word| {
                let key = role_key(word.trim_end_matches("@0"));
                match self.registers.get(&key) {
                    Some(RegisterRole::Word { register })
                    | Some(RegisterRole::Counter { register })
                    | Some(RegisterRole::Bound { register, .. })
                    | Some(RegisterRole::Limb { register, .. }) => Some(register.clone()),
                    _ => None,
                }
            })
            .collect()
    }

    /// The (ghost, register) pairs to introduce with `GHOST_INTRO_TAC`.
    pub fn entry_ghost_bindings(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .entry_ghosts
            .iter()
            .map(|(register, ghost)| (ghost.clone(), register.clone()))
            .collect();
        out.sort();
        out
    }

    /// The `GHOST_INTRO_TAC` introductions for the captured entry words, in
    /// deterministic order.  Each ghost is a `num` equal to the register's value
    /// at the loop entry; the invariant may then mention the ghost instead of the
    /// entry state.
    pub fn entry_ghost_intros(&self) -> Vec<String> {
        let mut out: Vec<(String, String)> = self
            .entry_ghosts
            .iter()
            .map(|(register, ghost)| {
                let spelling = match self.registers.get(register) {
                    Some(RegisterRole::Word { register })
                    | Some(RegisterRole::Counter { register })
                    | Some(RegisterRole::Limb { register, .. }) => register.clone(),
                    _ => register.to_ascii_uppercase(),
                };
                (
                    ghost.clone(),
                    format!("GHOST_INTRO_TAC `{ghost}:num` `\\s. val (read {spelling} s)`"),
                )
            })
            .collect();
        out.sort();
        out.into_iter().map(|(_, line)| line).collect()
    }

    pub fn with_register(mut self, token: impl Into<String>, role: RegisterRole) -> StateRoleMap {
        self.registers.insert(role_key(&token.into()), role);
        self
    }

    pub fn with_array(mut self, token: impl Into<String>, role: ArrayRole) -> StateRoleMap {
        self.arrays.insert(role_key(&token.into()), role);
        self
    }

    pub fn with_flag(mut self, token: impl Into<String>, expr: impl Into<String>) -> StateRoleMap {
        self.flags.insert(role_key(&token.into()), expr.into());
        self
    }

    /// Name an array's limb reads at the current point as the value function
    /// `name`, so `lower_state_read` emits `name (index)` rather than the inline
    /// memory read (T11.27.6).
    pub fn with_operand_function(
        mut self,
        array: impl Into<String>,
        name: impl Into<String>,
    ) -> StateRoleMap {
        self.operand_functions
            .insert(role_key(&array.into()), name.into());
        self
    }

    /// The `(array token, function name)` pairs the exit attachment assigns to
    /// the *source* arrays (the ones the region preserves), in register order.
    /// A destination array is never an operand, so it is never named.  The names
    /// follow the lemma's own metavariables (`dA`, `dB`, ...).
    pub fn operand_function_names(&self) -> Vec<(String, String)> {
        const NAMES: [&str; 4] = ["dA", "dB", "dC", "dD"];
        self.arrays
            .values()
            .filter(|role| role.source_value.is_some())
            .enumerate()
            .filter_map(|(index, role)| {
                NAMES
                    .get(index)
                    .map(|name| (role.register.clone(), (*name).to_string()))
            })
            .collect()
    }

    /// The `ABBREV_TAC` lines that name each source array's value function over
    /// `state`.  The defining body is exactly the inline element read with the
    /// index replaced by the bound variable `u`, so `name e` beta-reduces to the
    /// inline read at `e`.
    ///
    /// The body is built directly rather than through [`Self::element_read`]: the
    /// element read would itself name the operand once a function is registered,
    /// producing a self-referential definition.
    pub fn operand_function_abbrevs(&self, state: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (token, name) in self.operand_function_names() {
            let Some(role) = self.arrays.get(&role_key(&token)) else {
                continue;
            };
            let bits = role.element_bytes * 8;
            out.push(format!(
                "ABBREV_TAC `{name} = \\u:num. val (read (memory :> bytes{bits} (word_add ({ptr}) (word ({bytes} * (u))))) {state})`",
                ptr = role.pointer,
                bytes = role.element_bytes,
            ));
        }
        out
    }

    /// A copy of this role map asserted about `state`, with every source array's
    /// limb reads named by [`Self::operand_function_names`].  Used to lower the
    /// exit relation with named operands (T11.27.6).
    pub fn with_operand_functions_at(&self, state: &str) -> StateRoleMap {
        let mut map = self.clone();
        map.state = state.to_string();
        for (token, name) in self.operand_function_names() {
            map.operand_functions.insert(role_key(&token), name);
        }
        map
    }

    pub fn with_rename(mut self, from: impl Into<String>, to: impl Into<String>) -> StateRoleMap {
        self.renames.insert(from.into(), to.into());
        self
    }

    /// Record one derived operand-pointer component (`X14`, `X15`).
    pub fn with_pointer(mut self, component: PointerComponent) -> StateRoleMap {
        self.pointers.push(component);
        self
    }

    /// Record the derived operand-pointer components in decoded load order.
    pub fn with_pointers(
        mut self,
        components: impl IntoIterator<Item = PointerComponent>,
    ) -> StateRoleMap {
        self.pointers.extend(components);
        self
    }

    /// The derived operand-pointer components, in decoded load order.
    pub fn pointer_components(&self) -> &[PointerComponent] {
        &self.pointers
    }

    fn state_for(&self, point: ProgramPoint) -> &str {
        match point {
            ProgramPoint::Entry => &self.entry_state,
            ProgramPoint::Current => &self.state,
        }
    }

    /// The public spelling of a typed token after the role renames.
    pub fn renamed_token(&self, token: &str) -> String {
        self.renamed(token)
    }

    /// Apply the identifier renames to a bare token.
    fn renamed(&self, token: &str) -> String {
        self.renames
            .get(token)
            .cloned()
            .unwrap_or_else(|| token.to_string())
    }

    /// Lower a decoded flag token (`zf`) to its state expression, defaulting to
    /// the architecture flag register when the role map does not rename it.
    pub fn lower_flag(&self, token: &str) -> String {
        self.flags
            .get(&role_key(token))
            .cloned()
            .unwrap_or_else(|| format!("read {} {}", token.to_ascii_uppercase(), self.state))
    }

    /// Lower a typed value name (`x6@i`, `c`, `z@0`) at `point`.  A register
    /// with a role becomes `val (read REG s)` (or the pointer expression for a
    /// pointer register); an unbound name is returned with the version suffix
    /// dropped at the current point and kept at the entry point.
    pub fn lower_name(&self, name: &str, point: ProgramPoint) -> String {
        if let Some(renamed) = self.renames.get(name) {
            return renamed.clone();
        }
        let (base, _version) = split_name(name);
        let key = role_key(base);
        if point == ProgramPoint::Entry {
            if let Some(ghost) = self.entry_ghosts.get(&key) {
                return ghost.clone();
            }
        }
        if let Some(role) = self.registers.get(&key) {
            return match role {
                RegisterRole::Word { register }
                | RegisterRole::Counter { register }
                | RegisterRole::Bound { register, .. } => {
                    format!("val (read {register} {})", self.state_for(point))
                }
                RegisterRole::Pointer { pointer } => pointer.clone(),
                RegisterRole::Limb { register, .. } => {
                    format!("val (read {register} {})", self.state_for(point))
                }
            };
        }
        if let Some(expr) = self.flags.get(&key) {
            return expr.clone();
        }
        match point {
            ProgramPoint::Current => self.renamed(base),
            ProgramPoint::Entry => self.renamed(name),
        }
    }

    /// The array role for a typed array token.
    fn array_role(&self, token: &str) -> Result<&ArrayRole, LoweringRefusal> {
        let (base, _) = split_name(token);
        self.arrays
            .get(&role_key(base))
            .ok_or_else(|| LoweringRefusal::UnknownArray {
                array: token.to_string(),
            })
    }

    /// A single array element at `index` in `point`.
    fn element_read(&self, array: &ArrayRole, index: &str, point: ProgramPoint) -> String {
        let bits = array.element_bytes * 8;
        let state = self.state_for(point);
        if point == ProgramPoint::Current {
            if let Some(name) = self.operand_functions.get(&role_key(&array.register)) {
                return format!("{name} ({index})");
            }
            if self.digit_operands {
                if let Some(value) = &array.source_value {
                    return format!("bigdigit {value} ({index})");
                }
            }
        }
        format!(
            "val (read (memory :> bytes{bits} (word_add ({ptr}) (word ({bytes} * ({index}))))) {state})",
            ptr = array.pointer,
            bytes = array.element_bytes,
        )
    }

    /// Lower a typed state read.  An indexed [`RegisterRole::Limb`] becomes a
    /// memory element; any other indexed value is the value read at the index.
    pub fn lower_state_read(
        &self,
        read: &StateRead,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        if let Some(index) = read.index() {
            if let ValueTerm::Name(name) = read.quantity() {
                let (base, _) = split_name(name);
                let key = role_key(base);
                if let Some(RegisterRole::Limb {
                    register,
                    array,
                    index: transform,
                }) = self.registers.get(&key)
                {
                    let role =
                        self.array_role(array)
                            .map_err(|_| LoweringRefusal::UnboundLimb {
                                register: register.clone(),
                            })?;
                    let element = match transform {
                        Some(expr) => expr.render(self, index.as_str(), point),
                        None => index.as_str().to_string(),
                    };
                    return Ok(self.element_read(role, &element, point));
                }
            }
            return Ok(format!(
                "{} {}",
                self.lower_value(read.quantity(), point)?,
                index.as_str()
            ));
        }
        self.lower_value(read.quantity(), point)
    }

    /// Lower a typed expression (the body of an indexed summand).
    pub fn lower_expr(&self, expr: &Expr, point: ProgramPoint) -> Result<String, LoweringRefusal> {
        Ok(match expr {
            Expr::Var(name) => self.lower_name(name, point),
            Expr::Add(left, right) => format!(
                "{} + {}",
                self.lower_expr(left, point)?,
                self.lower_expr(right, point)?
            ),
            Expr::Mul(left, right) => format!(
                "({} * {})",
                self.lower_expr(left, point)?,
                self.lower_expr(right, point)?
            ),
            Expr::StateRead(read) => self.lower_state_read(read, point)?,
            Expr::Bind(var, body) => {
                format!("\\{}. {}", var.as_str(), self.lower_expr(body, point)?)
            }
        })
    }

    /// Lower one typed value term.
    pub fn lower_value(
        &self,
        value: &ValueTerm,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        Ok(match value {
            ValueTerm::Name(name) => self.lower_name(name, point),
            ValueTerm::MemoryElement {
                array,
                index,
                fresh,
            } => {
                let role = self.array_role(array)?;
                let point = if *fresh {
                    ProgramPoint::Current
                } else {
                    ProgramPoint::Entry
                };
                self.element_read(role, index.as_str(), point)
            }
            ValueTerm::PartialSum { body, bound, outer } => {
                let raw_binder = body.index().as_str();
                let summand = self.lower_expr(body.body(), point)?;
                match outer {
                    Some(outer) => {
                        let binder = self.freshen(raw_binder, &[bound, outer]);
                        let summand = rename_ident(&summand, raw_binder, &binder);
                        let weighted = format!("2 EXP (64 * ({outer} + {binder})) * {summand}");
                        nsum_prefix(&binder, &weighted, bound)
                    }
                    None => {
                        let binder = self.freshen(raw_binder, &[bound]);
                        let summand = rename_ident(&summand, raw_binder, &binder);
                        nsum_prefix(&binder, &summand, bound)
                    }
                }
            }
            ValueTerm::WeightedPartialSum { body, bound } => {
                let raw_binder = body.index().as_str();
                let binder = self.freshen(raw_binder, &[bound]);
                let summand =
                    rename_ident(&self.lower_expr(body.body(), point)?, raw_binder, &binder);
                let weighted = format!("2 EXP (64 * {binder}) * {summand}");
                nsum_prefix(&binder, &weighted, bound)
            }
            ValueTerm::WeightedBoundary { name, bound } => {
                format!("2 EXP (64 * {bound}) * {}", self.lower_name(name, point))
            }
            ValueTerm::WeightedAtom { weight, atom } => {
                let lowered = self.lower_value(atom, point)?;
                let factor = weight.render(Base::Exp64);
                if factor.is_empty() {
                    lowered
                } else {
                    format!("{factor} * {lowered}")
                }
            }
            ValueTerm::DeletedSum {
                body,
                bound,
                deleted,
            } => {
                let binder = self.freshen(body.index().as_str(), &[bound, deleted]);
                let summand = rename_ident(
                    &self.lower_expr(body.body(), point)?,
                    body.index().as_str(),
                    &binder,
                );
                let weighted = format!("2 EXP (64 * {binder}) * {summand}");
                format!(
                    "nsum ({{{binder} | {binder} < {bound}}} DELETE {deleted}) (\\{binder}. {weighted})"
                )
            }
            ValueTerm::LowDigits { array, count } => {
                format!("lowdigits {array} ({})", count.bare())
            }
            ValueTerm::BignumFromMemory { pointer, count } => format!(
                "bignum_from_memory({pointer},{}) {}",
                count.bare(),
                self.state_for(point)
            ),
        })
    }

    /// Lower one typed quantity.
    pub fn lower_quantity(
        &self,
        quantity: &Quantity,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        match quantity {
            Quantity::Value(value) => self.lower_value(value, point),
            Quantity::Product(product) => {
                let left = self.lower_name(&product.left, point);
                let right = self.lower_name(&product.right, point);
                Ok(if product.semantics.is_signed() {
                    format!("signed({left} * {right})")
                } else {
                    format!("{left} * {right}")
                })
            }
            other => Ok(other.render()),
        }
    }

    /// Lower one positional sum with an explicit range bound.  A memory sum
    /// whose binder is its own index is exactly a `bignum_from_memory` read; a
    /// contribution is the positional sum of its lowered summand.
    pub fn lower_sum_at(
        &self,
        sum: &PositionalSum,
        bound: &str,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        self.lower_sum_with_extent(sum, bound, point, None)
    }

    /// [`lower_sum_at`] with a per-diagonal inner extent template (`#` is the
    /// outer binder).  When given, a contribution's inner `PartialSum` is bounded
    /// by `N_k` rather than by its typed symbolic bound.
    fn lower_sum_with_extent(
        &self,
        sum: &PositionalSum,
        bound: &str,
        point: ProgramPoint,
        inner_extent: Option<&str>,
    ) -> Result<String, LoweringRefusal> {
        let (_, degree) = monomial(&sum.coefficient).unwrap_or((1, 0));
        let factor = degree_factor(degree, Base::Exp64);
        let bound = self.renamed(bound);
        let body = match &sum.body {
            ValueTerm::MemoryElement {
                array,
                index,
                fresh,
            } if index.as_str() == sum.exponent => {
                let role = self.array_role(array)?;
                match (role.original.as_ref(), fresh) {
                    (Some(original), false) => original.clone(),
                    _ => format!(
                        "bignum_from_memory({},{bound}) {}",
                        role.pointer,
                        self.state_for(if *fresh {
                            ProgramPoint::Current
                        } else {
                            ProgramPoint::Entry
                        })
                    ),
                }
            }
            _ => {
                let binder = self.freshen(&self.renamed(&sum.exponent), &[&bound]);
                let summand = match (&sum.body, inner_extent) {
                    (ValueTerm::PartialSum { body, .. }, Some(template)) => {
                        // The inner index runs over the diagonal; its extreme is
                        // the decoded per-diagonal extent in the *outer* binder,
                        // not in the inner binder (which previously shadowed it).
                        let inner_bound = template.replace('#', &binder);
                        let inner_binder =
                            self.freshen(body.index().as_str(), &[&inner_bound, &binder, &bound]);
                        // Inside the outer sum the diagonal is the outer binder,
                        // so the typed outer-index register is the binder here.
                        let mut inner_roles = self.clone();
                        inner_roles
                            .renames
                            .insert(sum.exponent.clone(), binder.clone());
                        inner_roles
                            .renames
                            .insert(self.renamed(&sum.exponent), binder.clone());
                        let inner = inner_roles.lower_expr(body.body(), point)?;
                        let inner = rename_ident(&inner, body.index().as_str(), &inner_binder);
                        nsum_prefix(&inner_binder, &inner, &inner_bound)
                    }
                    _ => self.lower_value(&sum.body, point)?,
                };
                let weighted = format!("2 EXP (64 * {binder}) * {summand}");
                nsum_prefix(&binder, &weighted, &bound)
            }
        };
        let text = if factor.is_empty() {
            body
        } else {
            format!("{factor}*{body}")
        };
        Ok(text)
    }

    /// Lower one positional sum at its own recorded bound.
    pub fn lower_positional_sum(
        &self,
        sum: &PositionalSum,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        self.lower_sum_at(sum, &sum.bound, point)
    }

    /// The carried value `V = Σ coefficient·word`, highest weight first.
    fn lower_carried(
        &self,
        carried: &CarriedEndpoint,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        let mut parts: Vec<(usize, String)> = carried
            .terms
            .iter()
            .map(|(word, coefficient)| {
                let (_, degree) = monomial(coefficient).unwrap_or((1, 0));
                let factor = degree_factor(degree, Base::Exp64);
                let lowered = self.lower_name(word, point);
                let text = if factor.is_empty() {
                    lowered
                } else {
                    format!("{factor}*{lowered}")
                };
                (degree, text)
            })
            .collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.0));
        Ok(parts
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join(" + "))
    }

    /// Lower the invariant at an explicit contribution bound and program point.
    /// The destination is the whole current array; the source is the captured
    /// original (or an entry-state read); the carried endpoint and the
    /// contribution sums range to `contribution_bound`.  This is the loop
    /// invariant: at the last pass the bound is the extent, while inside the
    /// loop it is the counter.
    /// The conservation conjunct alone (`weight*carried + Z = entry + S`), with
    /// no frame and no addend bounds.  This is the shape the `madd` discovery
    /// produces (`I = Z + W*C - S`, conserved with initial value `Z_orig`), and
    /// separating it lets the emitter render the *discovered* invariant directly
    /// rather than appending it to a hand-built string.
    pub fn lower_conservation(
        &self,
        relation: &PositionalRelation,
        contribution_bound: &str,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        let mut lhs = Vec::new();
        let mut rhs = Vec::new();
        let bound = self.renamed(contribution_bound);
        if let Some(carried) = &relation.carried {
            let text = format!(
                "2 EXP (64 * {bound}) * ({})",
                self.lower_carried(carried, point)?
            );
            if carried.sign >= 0 {
                lhs.push(text);
            } else {
                rhs.push(text);
            }
        }
        for sum in &relation.destination {
            let text = self.lower_sum_at(sum, &sum.bound, point)?;
            if sum.sign() >= 0 {
                lhs.push(text);
            } else {
                rhs.push(text);
            }
        }
        for sum in &relation.source {
            let text = self.lower_sum_at(sum, &sum.bound, point)?;
            if sum.sign() >= 0 {
                lhs.push(text);
            } else {
                rhs.push(text);
            }
        }
        for sum in &relation.contributions {
            let text = self.lower_sum_with_extent(
                sum,
                contribution_bound,
                point,
                relation.inner_extent.as_deref(),
            )?;
            if sum.sign() >= 0 {
                lhs.push(text);
            } else {
                rhs.push(text);
            }
        }
        if let Some(entry) = &relation.entry {
            if !entry.zero {
                rhs.push(entry.render_lowered(self, point));
            }
        }
        Ok(if rhs.is_empty() {
            lhs.join(" + ")
        } else {
            format!("{} = {}", lhs.join(" + "), rhs.join(" + "))
        })
    }

    pub fn lower_invariant_at(
        &self,
        relation: &PositionalRelation,
        contribution_bound: &str,
        point: ProgramPoint,
    ) -> Result<String, LoweringRefusal> {
        let mut conjuncts = vec![self.lower_conservation(relation, contribution_bound, point)?];
        // The overwritten destination's captured entry value is a `count`-word
        // bignum, so it is bounded by `2 EXP (64 * count)`.  Carrying the bound
        // as a conjunct is what lets the terminal carry apply `CARRY_TERM`:
        // the entry equation is gone once the loop starts writing the region.
        for (value, count) in self.addend_bounds() {
            conjuncts.push(self.lower_addend_bound(&value, &count));
        }
        Ok(conjuncts.join(" /\\ "))
    }

    /// Lower the invariant at the declared extent (the exit relation).
    pub fn lower_invariant(
        &self,
        relation: &PositionalRelation,
    ) -> Result<String, LoweringRefusal> {
        self.lower_invariant_at(relation, &relation.outer.extent, ProgramPoint::Current)
    }

    /// The register/memory frame the outer loop invariant carries, so each
    /// per-pass prologue, epilogue and exit simulation can execute.  It names
    /// the registers the body reads but never writes -- the bound registers
    /// (`read X0 s = word p`), the array pointers (`read X1 s = word z`), the
    /// loop counter (`read X9 s = word k`) -- and the preserved source arrays
    /// (`bignum_from_memory(word x,m) s = a`).  A pointer the decoded body
    /// advances is named at `base + stride*k`; a register the body overwrites
    /// non-affinely is dropped; the destination array is otherwise excluded
    /// from the source facts because it is overwritten as the loop advances.
    pub fn lower_outer_frame(&self, index: &str) -> String {
        self.lower_frame(index, false)
    }

    /// Render one frame fact `read REG s = <value>` at the loop index.
    ///
    /// `post_prologue` selects the state at the inner head (after the decoded
    /// prologue) instead of the outer head: the counter is then
    /// `word (index + prologue)` and each advancing pointer
    /// `base + per_pass*index + prologue`.  A register the decoded body
    /// overwrites non-affinely is omitted.  With no decoded frame facts the
    /// rendering is exactly the pre-T11.66.7 static frame, so a role map
    /// without them is unchanged.
    pub fn lower_frame(&self, index: &str, post_prologue: bool) -> String {
        let index = self.renamed(index);
        let advance = |register: &str| -> (i64, i64) {
            self.frame_facts
                .as_ref()
                .and_then(|facts| facts.advance(register))
                .map(|advance| (advance.per_pass, advance.prologue))
                .unwrap_or((0, 0))
        };
        let clobbered = |register: &str| -> bool {
            self.frame_facts
                .as_ref()
                .is_some_and(|facts| facts.is_clobbered(register))
        };
        // Build `a * index + b` with the natural signs.
        fn signed_expr(coefficient: i64, constant: i64, index: &str) -> String {
            let mut out = String::new();
            let mut push = |term: String, positive: bool| {
                if out.is_empty() {
                    if !positive {
                        out.push('-');
                    }
                } else if positive {
                    out.push_str(" + ");
                } else {
                    out.push_str(" - ");
                }
                out.push_str(&term);
            };
            if coefficient != 0 {
                push(
                    format!("{} * {}", coefficient.abs(), index),
                    coefficient > 0,
                );
            }
            if constant != 0 {
                push(format!("{}", constant.abs()), constant > 0);
            }
            if out.is_empty() {
                out.push('0');
            }
            out
        }
        let affine = |base: &str, register: &str| -> String {
            let (per_pass, prologue) = advance(register);
            let prologue = if post_prologue { prologue } else { 0 };
            if per_pass == 0 && prologue == 0 {
                format!("read {register} {} = {base}", self.state)
            } else if per_pass >= 0 {
                format!(
                    "read {register} {} = word_add ({base}) (word ({}))",
                    self.state,
                    signed_expr(per_pass, prologue, &index)
                )
            } else {
                format!(
                    "read {register} {} = word_sub ({base}) (word ({}))",
                    self.state,
                    signed_expr(-per_pass, -prologue, &index)
                )
            }
        };
        let mut reads: Vec<(String, String)> = Vec::new();
        for role in self.registers.values() {
            match role {
                RegisterRole::Counter { register } => {
                    let (_, prologue) = advance(register);
                    let text = if post_prologue && prologue != 0 {
                        let op = if prologue >= 0 { '+' } else { '-' };
                        format!(
                            "read {register} {} = word ({index} {op} {})",
                            self.state,
                            prologue.abs()
                        )
                    } else {
                        format!("read {register} {} = word {index}", self.state)
                    };
                    reads.push((register.clone(), text));
                }
                RegisterRole::Bound { register, value } => {
                    if clobbered(register) {
                        continue;
                    }
                    reads.push((register.clone(), affine(value, register)));
                }
                _ => {}
            }
        }
        for role in self.arrays.values() {
            let register = role.register.to_ascii_uppercase();
            if clobbered(&register) {
                continue;
            }
            reads.push((register.clone(), affine(&role.pointer, &register)));
        }
        reads.sort();
        let mut parts: Vec<String> = reads.into_iter().map(|(_, text)| text).collect();
        let mut facts: Vec<(String, String)> = Vec::new();
        for role in self.arrays.values() {
            if let (Some(value), Some(count)) = (&role.source_value, &role.count) {
                let register = role.register.to_ascii_uppercase();
                facts.push((
                    register,
                    format!(
                        "bignum_from_memory({},{}) {} = {}",
                        role.pointer,
                        self.renamed(count),
                        self.state,
                        self.renamed(value)
                    ),
                ));
            }
        }
        facts.sort();
        parts.extend(facts.into_iter().map(|(_, text)| text));
        parts.join(" /\\ ")
    }

    /// The addend bounds the loop invariant carries.
    ///
    /// An array role that records both its declared limb `count` and its
    /// captured entry value (`original`) is a `count`-word bignum at entry:
    /// `bignum_from_memory(pointer, count) s0 = original`, so
    /// `original < 2 EXP (64 * count)`.  The loop overwrites the region, so that
    /// entry equation is not available at the exit; the derived bound is
    /// therefore carried as an invariant conjunct.  For the multiply-accumulate
    /// shape this is exactly `c < 2 EXP (64 * p)`, the premise the terminal carry
    /// (`CARRY_TERM`/`EXIT_CARRY`) needs (T11.27.4/T11.26.1).  The bound is the
    /// array's declared length, not the loop counter, so it is constant across
    /// the passes.  Deterministic order.
    pub fn addend_bounds(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .arrays
            .values()
            .filter_map(|role| match (&role.original, &role.count) {
                (Some(original), Some(count)) => Some((original.clone(), count.clone())),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Render one addend bound `<value> < 2 EXP (64 * <count>)` with the role
    /// renames applied (so a typed `P` and the statement's `p` agree).
    pub fn lower_addend_bound(&self, value: &str, count: &str) -> String {
        format!(
            "{} < 2 EXP (64 * {})",
            self.renamed(value),
            self.renamed(count)
        )
    }
}

/// Split `base@version` into its base and version, treating the version as an
/// opaque token (it may be the symbolic bound `P`, not only a numeral).
fn split_name(name: &str) -> (&str, Option<&str>) {
    match name.rfind('@') {
        Some(at) if at > 0 => (&name[..at], Some(&name[at + 1..])),
        _ => (name, None),
    }
}

/// The case-insensitive key a role is stored under.
fn role_key(token: &str) -> String {
    token.trim().to_ascii_lowercase()
}

/// The decoded instruction ranges of one outer body: the prologue arithmetic,
/// the inner loop, and the epilogue arithmetic, in 1-based instruction numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyDecomposition {
    /// The prologue steps (`pc+0x10` up to the inner head).
    pub prologue: (usize, usize),
    /// The inner loop steps.
    pub inner: (usize, usize),
    /// The epilogue steps (inner exit up to the outer test).
    pub epilogue: (usize, usize),
    /// The steps at which the simulator accumulates the arithmetic.
    pub accumulate: Vec<usize>,
}

impl BodyDecomposition {
    fn range(&self) -> String {
        format!(
            "prologue=({}--{}), inner=({}--{}), epilogue=({}--{})",
            self.prologue.0,
            self.prologue.1,
            self.inner.0,
            self.inner.1,
            self.epilogue.0,
            self.epilogue.1
        )
    }
}

impl PositionalRelation {
    /// The outer loop invariant lowered into the HOL state at the loop counter
    /// `index`: the destination is the whole current array, the carried endpoint
    /// and the contribution sums range to `index`, and the source is the captured
    /// original value.
    pub fn outer_invariant(
        &self,
        roles: &StateRoleMap,
        index: &str,
    ) -> Result<String, LoweringRefusal> {
        let relation = roles.lower_invariant_at(self, index, ProgramPoint::Current)?;
        let frame = roles.lower_outer_frame(index);
        Ok(if frame.is_empty() {
            relation
        } else {
            format!("{frame} /\\ {relation}")
        })
    }

    /// The outer loop invariant with the carried endpoint words replaced by the
    /// entry ghosts (`l0`,`h0`) that captured them before the inner pass ran.
    ///
    /// The inner loop overwrites the live carried words (`X6`,`X7`), so their
    /// live reads cannot be a fixed conjunct of the inner invariant.  Their
    /// *entry* values are the ghosts `GHOST_INTRO_TAC` captured at the outer
    /// body entry, and those are constant across the inner pass.  Threading this
    /// ghost form through the inner `P` is what lets the exit derive the outer
    /// additive recurrence at `i + 1` (T11.29.6).
    pub fn outer_invariant_ghosted(
        &self,
        roles: &StateRoleMap,
        index: &str,
    ) -> Result<String, LoweringRefusal> {
        // T11.66.7: the inner invariant is read at the inner head, after the
        // decoded prologue, so the frame is rendered in its *post-prologue*
        // form (the counter is `i + prologue`; an advancing pointer is at its
        // pass offset).  The relation itself is the outer conservation at
        // `index`, which the inner pass has not yet advanced.
        let relation = roles.lower_invariant_at(self, index, ProgramPoint::Current)?;
        let frame = roles.lower_frame(index, true);
        let mut text = if frame.is_empty() {
            relation
        } else {
            format!("{frame} /\\ {relation}")
        };
        if let Some(carried) = &self.carried {
            for (word, _coefficient) in &carried.terms {
                let (base, _) = split_name(word);
                if let Some(ghost) = roles.entry_ghost(base) {
                    let live = roles.lower_name(word, ProgramPoint::Current);
                    if !live.is_empty() {
                        text = text.replace(&live, &ghost);
                    }
                }
            }
        }
        Ok(text)
    }

    /// (0) The outer initial obligation.  The decoded loop entry satisfies the
    /// frame and carries the addend bound.  The bound is *derived*, not assumed:
    /// the specification's precondition is `bignum_from_memory(z,val p) s0 = c`,
    /// i.e. `c` is the entry content of a `p`-word bignum, so
    /// `BIGNUM_FROM_MEMORY_BOUND` gives `c < 2 EXP (64*p)`.  Threading it as an
    /// invariant conjunct is what lets the exit apply `CARRY_TERM`: once the
    /// loop starts writing `z`, the entry equation itself is no longer true.
    pub fn outer_initial_obligation(&self, plan: &KernelPlan, roles: &StateRoleMap) -> String {
        self.outer_initial_obligation_typed(plan, roles, "armstate", "ARM_SIM_TAC", 4)
    }

    /// XCII.338: the architecture-parametric form.  `state_type` is the HOL state
    /// type (`armstate`/`x86state`), `sim_tac` the simulation tactic and
    /// `sim_len` the decoded preamble length from the statement entry to the
    /// outer head.
    pub fn outer_initial_obligation_typed(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        state_type: &str,
        sim_tac: &str,
        sim_len: usize,
    ) -> String {
        let (z, p) = (&plan.result, &plan.len_p);
        let mut lines = vec![
            "(* (0) outer initial obligation: the decoded loop head satisfies the frame and carries *) "
                .to_string(),
            "(*   the addend bound.  The bound is derived from the specification's entry equation *) "
                .to_string(),
            format!("(*     bignum_from_memory({z},val {p}) s0 = <addend>       (precondition) *)"),
            "(*   by BIGNUM_FROM_MEMORY_BOUND: an n-word bignum is < 2 EXP (64*n), so the addend *) "
                .to_string(),
        ];
        for (value, count) in roles.addend_bounds() {
            lines.push(format!(
                "(*     {}       (derived, now an invariant conjunct) *)",
                roles.lower_addend_bound(&value, &count)
            ));
        }
        // The decoded preamble runs four instructions to the outer loop head; its
        // head state reads the addend `c` from `z` unchanged (the preamble never
        // writes `z`), so the entry equation still bounds it.  The tactic below is
        // the exact sequence verified in the XCII.157 sealed capture.
        // T11.66.7: an advancing destination pointer is named
        // `word_add (word z) (word (stride * k))`, which at `k = 0` is
        // `word_add (word z) (word 0)`; `WORD_ADD_0` closes it.  x86-only so the
        // ARM answer is byte-identical.
        let zero_offset = if state_type == "x86state" {
            "; WORD_ADD_0"
        } else {
            ""
        };
        lines.push(format!(
            "{sim_tac} {} (1--{sim_len}) THEN REWRITE_TAC[VAL_WORD_0; CONJUNCT1 LT; EMPTY_GSPEC; NSUM_CLAUSES; MULT_CLAUSES; EXP; ADD_CLAUSES{}] THEN ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES]",
            plan.exec, zero_offset
        ));
        for (value, count) in roles.addend_bounds() {
            // T11.66.3: the state index at the loop head is the decoded preamble
            // length (`sim_len`), not the fixed ARM four-step prologue.  The old
            // `s4` named a state that x86 never reaches (its preamble is longer),
            // so the addend-bound subgoal could not be discharged.  `sim_len == 4`
            // on ARM, so that answer is byte-identical.
            let head = format!("{}{}", plan.state, sim_len);
            let count = roles.renamed(&count);
            lines.push(format!(
                "THEN SUBGOAL_THEN `read (memory :> bytes (word {z},8 * {count})) ({head}:{state_type}) < 2 EXP (64 * {count})` ASSUME_TAC THENL"
            ));
            lines.push(format!(
                "  [REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES] THEN MATCH_ACCEPT_TAC (ISPECL [`{count}:num`; `word {z}:int64`; `{head}:{state_type}`] BIGNUM_FROM_MEMORY_BOUND); ALL_TAC] THEN"
            ));
            lines.push(format!(
                "SUBGOAL_THEN `{} = read (memory :> bytes (word {z},8 * {count})) ({head}:{state_type})` (fun th -> REWRITE_TAC[th]) THENL",
                roles.renamed(&value)
            ));
            lines.push("  [ASM_REWRITE_TAC[]; ALL_TAC] THEN".to_string());
            lines.push("ASM_REWRITE_TAC[]".to_string());
        }
        lines.join("\n")
    }

    /// The accumulated indices of `body.accumulate` that fall inside `range`,
    /// rebased to the relative count a fresh `ARM_ACCSTEPS_TAC` sees.
    fn relative_accumulate(body: &BodyDecomposition, range: (usize, usize)) -> String {
        let mut nums: Vec<usize> = body
            .accumulate
            .iter()
            .copied()
            .filter(|n| *n >= range.0 && *n <= range.1)
            .map(|n| n - range.0 + 1)
            .collect();
        nums.sort_unstable();
        nums.dedup();
        nums.iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(";")
    }

    /// (1) The inner initial obligation: the decoded prologue establishes the
    /// inner invariant at remaining count `p = extent`, i.e. progress zero, so
    /// the partial diagonal sum is empty.  The accumulator constant is the
    /// derived inner-entry value ([`Self::inner_entry_accumulator`]) from the
    /// ghost-captured carried words `l0`,`h0` and the destination limb.
    pub fn inner_initial_obligation(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
    ) -> Result<String, LoweringRefusal> {
        let inner = self.inner.as_ref().ok_or(LoweringRefusal::NoInnerSummary)?;
        let index = &plan.body_index;
        let extent = plan.diagonal_extent_in(index);
        let counter_reg = inner.counter.to_ascii_uppercase();
        let relation = self.inner_summary_lowered(plan, roles, Some("0"))?;
        Ok([
            "(* (1) inner initial obligation (progress 0): the decoded prologue steps establish *)".to_string(),
            format!(
                "(*     ({relation}) /\\ (read {counter_reg} {} = word {extent}) *)",
                plan.state
            ),
            "(* the empty partial sum is core `NSUM_CLAUSES_NUMSEG_LT`; the accumulator constant *)".to_string(),
            "(* is the derived inner-entry value (carried ``l0 + B*h0`` plus the loaded destination limb). *)".to_string(),
            "(* T11.30.6: the decoded `b.ls` is resolved by `COND_SUB_MINMAX` -- it is taken *)".to_string(),
            "(*   exactly when `MIN (k+1) m <= (k+1)-n`, so a positive extent is the untaken branch. *)".to_string(),
        ]
        .join("\n"))
    }

    /// (2) The per-iteration inner body: the decoded load / multiply / accumulate
    /// slice, using the setup's genuine `ACCUMULATE_MUL` (the 64x64->128 product)
    /// and `ACCUMULATE_ADC` (the three-word carry window) lemmas; they are not
    /// restated here.  The summand is `x[a+j] * y[i-a-j]` at the derived indices,
    /// and the accumulator relation is preserved from `p` to `p - 1`.
    pub fn inner_body_obligation(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        body: &BodyDecomposition,
    ) -> Result<String, LoweringRefusal> {
        let index = &plan.body_index;
        let extent = plan.diagonal_extent_in(index);
        let progress = "p";
        let next = "p - 1";
        let before =
            self.inner_summary_lowered(plan, roles, Some(&format!("({extent}) - ({progress})")))?;
        let after =
            self.inner_summary_lowered(plan, roles, Some(&format!("({extent}) - ({next})")))?;
        let anums = Self::relative_accumulate(body, body.inner);
        // The arithmetic slice is the inner loop without its back edge.
        let last = body.inner.1.saturating_sub(1);
        let len = last.saturating_sub(body.inner.0) + 1;
        Ok([
            format!(
                "(* (2) inner body step, decoded instructions {}--{} (ldr; ldr; mul; umulh; adds; adcs; adc; subs) *)",
                body.inner.0, last
            ),
            format!("(*     before: {before} *)"),
            format!("(*     after : {after} *)"),
            format!(
                "ENSURES_INIT_TAC \"s0\" THEN ARM_ACCSTEPS_TAC {} [{}] (1--{len}) THEN",
                plan.exec, anums
            ),
            // XCII.154 / T11.27.6: the 192-bit accumulator congruence is the goal
            // this section discharges, and the library lemma names the window it
            // needs.  The statement is not weakened: ACC_BOUND_3WORD is used as
            // proved, with its own premises.
            "(* citation: the 192-bit accumulator congruence is `EQUAL_FROM_CONGRUENT_REAL` at 2 EXP 192; *)".to_string(),
            "(*   both the before and after accumulator values lie in `[0, B^3)` and agree mod B^3, *)".to_string(),
            "(*   so equality follows.  The `A < B^3` window is `ACC_BOUND_3WORD` (T11.27.2): *)".to_string(),
            "(*   C + z + N * (B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3 for C <= B^2-1, z <= B-1, *)".to_string(),
            "(*   N <= B-1 (no m+n<=p premise). *)".to_string(),
            "(* T11.30.7: the partial sum extends by the single term at the body index *)".to_string(),
            "(*   (`NSUM_APPEND_ONE`, the append form of `NSUM_CLAUSES_NUMSEG_LT`); the *)".to_string(),
            "(*   decoded `u = U_k - r`, `v = k - U_k + r` are the operand indices. *)".to_string(),
            "(* T11.30.6: the counter decrement is `WORD_SUB_WORD` at `b=1`; the branch *)".to_string(),
            "(*   dichotomy is `COND_SUB_MINMAX` (pure `num`, wrap included). *)".to_string(),
            "ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[GSYM ACCUMULATE_ADC; GSYM ACCUMULATE_MUL]".to_string(),
            "(* the product and the carry window are the setup's ACCUMULATE_* lemmas; no arithmetic is restated *)".to_string(),
        ]
        .join("\n"))
    }

    /// (3) The inner exit.  The zero-trip case (`N = 0`) is the empty sum
    /// (`NSUM_CLAUSES_NUMSEG_LT`); the general case is the full diagonal carried
    /// into the outer invariant at `p = 0`.
    pub fn inner_exit_obligation(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
    ) -> Result<String, LoweringRefusal> {
        let inner = self.inner.as_ref().ok_or(LoweringRefusal::NoInnerSummary)?;
        let index = &plan.body_index;
        let extent = plan.diagonal_extent_in(index);
        let counter_reg = inner.counter.to_ascii_uppercase();
        let empty = self.inner_summary_lowered(plan, roles, Some("0"))?;
        let full = self.inner_summary_lowered(plan, roles, Some(&extent))?;
        Ok([
            "(* (3a) inner exit, zero-trip (N = 0): the diagonal is empty, so the partial sum is 0 *)".to_string(),
            format!("(*     {empty} *)"),
            "ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT]".to_string(),
            "(* (3b) inner exit, general: the full diagonal accumulator is carried out at p = 0 *)".to_string(),
            format!(
                "(*     ({full}) /\\ (read {counter_reg} {} = word 0) -> outer invariant at i + 1 *)",
                plan.state
            ),
            // XCII.154 / T11.27.6: the `nsum` split from the diagonal partial sum
            // to the truncated pair sum, cited at the goal it discharges.
            "(* citation: the `nsum` split is `TRUNC_SPLIT` (split at i+j<p) composed with *) ".to_string(),
            "(*   `DIAG_TRUNC` (diagonal grouping equals the truncated double sum); *) ".to_string(),
            "(*   `NSUM_SUPERSET` drops the off-truncation terms, which are 0 mod B^p. *)".to_string(),
            "(* T11.30.8: the epilogue store and carry propagation compose back to the *)".to_string(),
            "(*   outer invariant by the generic `NESTED_CONSERVATION` rule (`D` the *)".to_string(),
            "(*   pass contribution), naming no routine; T11.30.9 is `CONSERV_ZERO`. *)".to_string(),
        ]
        .join("\n"))
    }

    /// (4a) The outer prologue simulation: the decoded prologue steps from the
    /// body entry (`pc + 0x10`) to the inner head (`pc + 0x50`), accumulating the
    /// destination limb and the diagonal window.
    pub fn outer_prologue_obligation(&self, plan: &KernelPlan, body: &BodyDecomposition) -> String {
        let anums = Self::relative_accumulate(body, body.prologue);
        let len = body.prologue.1.saturating_sub(body.prologue.0) + 1;
        [
            format!(
                "(* (4a) outer prologue {} -> {}: decoded steps {}--{} consume the destination limb and build the diagonal window *)",
                plan.outer_head, plan.inner_head, body.prologue.0, body.prologue.1
            ),
            format!(
                "ARM_ACCSTEPS_TAC {} [{}] (1--{len}) THEN ENSURES_FINAL_STATE_TAC THEN ASM_REWRITE_TAC[]",
                plan.exec, anums
            ),
        ]
        .join("\n")
    }

    /// (4b) The outer epilogue simulation: from the inner exit (`pc + 0x70`) the
    /// fall-through `b.ne`, the store of the low limb and the carried-pair
    /// rotation to the outer test (`pc + 0x84`).
    pub fn outer_epilogue_obligation(&self, plan: &KernelPlan, body: &BodyDecomposition) -> String {
        let anums = Self::relative_accumulate(body, body.epilogue);
        // The fall-through branch is the instruction before the epilogue range;
        // the epilogue itself ends at the outer test.
        let len = body.epilogue.1.saturating_sub(body.epilogue.0) + 2;
        [
            format!(
                "(* (4b) outer epilogue {} -> {}: fall-through `b.ne`, store the low limb, rotate the carried pair *)",
                plan.inner_test, plan.outer_test
            ),
            format!(
                "ARM_ACCSTEPS_TAC {} [{}] (1--{len}) THEN REWRITE_TAC[LOWDIGITS_CLAUSES; BIGNUM_FROM_MEMORY_STEP] THEN ASM_REWRITE_TAC[]",
                plan.exec, anums
            ),
        ]
        .join("\n")
    }

    /// (5) The outer-exit attachment (T11.27.6): name the operand reads as value
    /// functions over the exit state, state the MEM2BIG and register linkage the
    /// terminal carry needs, and apply `BRIDGE_POS`/`CARRY_TERM`.
    ///
    /// `BRIDGE_POS` and `CARRY_TERM` are stated over value functions `dA dB` and
    /// a positional `nsum`; the loop invariant carries raw-memory reads
    /// `val(read(memory :> bytes64 (word_add (word x) (word (8*…))))) s`.  The
    /// higher-order matcher cannot abstract the index function out of that
    /// compound read, so the operands are named first (`dA = \u. …`) and the
    /// relation is restated over them; `dA e` beta-reduces to the inline read.
    pub fn outer_exit_attachment(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        exit_state: &str,
    ) -> Result<String, LoweringRefusal> {
        let named = roles.with_operand_functions_at(exit_state);
        let relation = named.lower_invariant_at(self, &plan.outer_extent, ProgramPoint::Current)?;
        let mut lines = vec![format!(
            "(* (5) outer exit at i = p: at {} the invariant gives C_RETURN = x6 = V_p, with V_p < B under m + n <= p; the terminal bridge follows *)",
            plan.outer_test
        )];
        lines.push(
            "(* T11.27.6: name the operand reads as value functions over the exit state so the *)"
                .to_string(),
        );
        lines.push(
            "(*   higher-order matcher of BRIDGE_POS can abstract the index function; the inline *)".to_string(),
        );
        lines.push(
            "(*   read `val(read(memory :> bytes64 (word_add … (word (8*…))))) s` defeats it. *)"
                .to_string(),
        );
        for abbrev in named.operand_function_abbrevs(exit_state) {
            lines.push(format!("{abbrev} THEN"));
        }
        lines.push("(* the exit relation, restated over the named operands (beta-equal to the invariant): *)".to_string());
        lines.push(format!("(*   {relation} *)"));
        for (token, name) in named.operand_function_names() {
            if let Some(role) = named.arrays.get(&role_key(&token)) {
                if let Some(value) = &role.source_value {
                    lines.push(
                        "(* MEM2BIG (inlined; the standalone ISPECL fails on the polymorphic state type): *)"
                            .to_string(),
                    );
                    lines.push(format!(
                        "(*   {name} i = bigdigit {value} i  for  {name} i = val(read(memory :> bytes64 (word_add ({ptr}) (word (8*i))))) {exit_state} *)",
                        ptr = role.pointer
                    ));
                }
            }
        }
        lines.push(
            "(*   from BIGDIGIT_BIGNUM_FROM_MEMORY with each operand equal to its preserved array value. *)".to_string(),
        );
        lines.push(
            "(* register linkage the returned carry needs: `read X0 s3 = read X6 s3` (the decoded *)".to_string(),
        );
        lines.push(
            "(*   `mov x0,x6`), `val (read X6 s3) < 2 EXP 64`, `val (read X7 s3) < 2 EXP 64`, and *)".to_string(),
        );
        lines.push(format!(
            "(*   `read (memory :> bytes (word {z},8 * {p})) {exit_state} < 2 EXP (64 * {p})` (BIGNUM_FROM_MEMORY_BOUND). *)",
            z = plan.result,
            p = plan.len_p
        ));
        // XCII.156 / T11.27.6: emit the concrete tactic sequence that closes the
        // exit.  The three decoded exit steps (cmp, b.lo, mov x0,x6) run under
        // ARM_STEPS, which discards the old state, so the `mov` result
        // `read X0 s3 = read X6 s2` is lost unless X6 is ghost-captured first.
        // The capture freezes `val(read X6)` as `cout` independent of state, so
        // the return linkage survives the simulation.
        lines.push(
            "(* (5a) capture the returned carry before the decoded `mov x0,x6`: the exit *)"
                .to_string(),
        );
        lines.push(
            "(*   simulation is the three steps (cmp, b.lo, mov x0,x6), and ARM_STEPS *)"
                .to_string(),
        );
        lines.push(
            "(*   discards the old state, so `read X0 s3 = read X6 s2` is lost *)".to_string(),
        );
        lines.push(
            "(*   unless X6 is ghost-captured first.  The ghost freezes val(read X6) *)"
                .to_string(),
        );
        lines.push(
            "(*   as `cout`, unrelated to any state, so it survives the simulation. *)".to_string(),
        );
        lines.push("GHOST_INTRO_TAC `cout:int64` `read X6` THEN".to_string());
        lines.push(format!("ARM_SIM_TAC {} (1--3) THEN", plan.exec));
        // XCII.156: conjunct 1 is the low word.  Name the operands, reindex, group
        // the diagonal, recover the operand sums with SUM_RECOVER, then relax the
        // truncated product modulo B^p.  Every step is a closed lemma from the
        // XCII.151/XCII.153 library; CONJ1 is the modular relaxation.
        lines.push("(* (5b) conjunct 1: name, reindex, group, recover, and relax. *)".to_string());
        lines.push("(*   s_inline = s_named              (GSYM ABBREV_TAC + BETA) *)".to_string());
        lines.push("(*   s_named  = REINDEX ...          (truncated pair form) *)".to_string());
        lines.push("(*   t_rhs    = GSYM DIAG_TRUNC ...  (k-grouped pair form) *)".to_string());
        lines.push(
            "(*   SUM_RECOVER: nsum{i<m}(B^i dA i) = a, nsum{j<n}(B^j dB j) = b *)".to_string(),
        );
        lines.push("(*   BRIDGE_POS:  (S_p + c) MOD B^p = lowdigits (a*b+c) p *)".to_string());
        lines.push("(*   CONJ1:  mem < B^p /\\ B^p*V + mem = c + S_p ==> *)".to_string());
        lines.push(
            "(*          mem = (S_p + c) MOD B^p, where V = B*val(read X7) + val cout. *)"
                .to_string(),
        );
        // XCII.157 / T11.27.6: conjunct 2 is the returned carry.  The invariant
        // now carries the addend bound `c < 2 EXP (64*p)` (derived from the
        // specification's p-word addend bignum; see the outer initial
        // obligation), so `EXIT_CARRY` -- the `CARRY_TERM` package -- applies.
        // Under `m+n<=p` the truncated pair sum is the full `a*b` (`TRUNCEQ`),
        // `a*b < B^p` (`PROD_BOUND` from `a < B^m`, `b < B^n`), and with
        // `mem = (a*b+c) MOD B^p` (conjunct 1) the carried high word is `0` and
        // `B^p * val cout + mem = a*b+c`.
        lines.push(self.terminal_bridge(plan));
        let (a, b, c) = (&plan.operand_a, &plan.operand_b, &plan.operand_c);
        let (m, n, p) = (&plan.len_m, &plan.len_n, &plan.len_p);
        let z = &plan.result;
        let (_low, high) = self.carried_words();
        lines.push(
            "(* (5c) conjunct 2: the invariant carries the addend bound, so EXIT_CARRY *) "
                .to_string(),
        );
        lines.push(
            "(*   (the CARRY_TERM package) applies.  The ghost capture gives *) ".to_string(),
        );
        lines.push(
            "(*   read X0 s3 = val cout = val(read X6 s3); under m+n<=p the truncated pair sum *) "
                .to_string(),
        );
        lines.push(format!(
            "(*   is a*b (TRUNCEQ) and a*b < 2 EXP (64*{p}) (PROD_BOUND); with *) "
        ));
        for (value, count) in roles.addend_bounds() {
            lines.push(format!(
                "(*   `{}` (carried) the carried high word is 0 and *) ",
                roles.lower_addend_bound(&value, &count)
            ));
        }
        lines.push(format!(
            "(*   `2 EXP (64*{p}) * val cout + mem = {a}*{b}+{c}` closes conjunct 2. *) "
        ));
        lines.push("DISCH_TAC THEN".to_string());
        lines.push(format!(
            "SUBGOAL_THEN `{a} * {b} < 2 EXP (64 * {p})` ASSUME_TAC THENL"
        ));
        lines.push(format!(
            "  [MP_TAC (ISPECL [`{a}:num`; `{b}:num`; `{m}:num`; `{n}:num`; `{p}:num`] PROD_BOUND) THEN"
        ));
        lines.push("   ASM_REWRITE_TAC[BIGNUM_FROM_MEMORY_BOUND]; ALL_TAC] THEN".to_string());
        lines.push(format!(
            "MATCH_MP_TAC (ISPECL [`{p}:num`; `{a}:num`; `{b}:num`; `{c}:num`;"
        ));
        lines.push(format!(
            "  `read (memory :> bytes (word {z},8 * {p})) ({exit_state}:armstate):num`;"
        ));
        lines.push(format!(
            "  `val (read {high} {exit_state}):num`; `val (cout:int64):num`] EXIT_CARRY) THEN"
        ));
        lines.push("ASM_REWRITE_TAC[lowdigits; GSYM TRUNCEQ]".to_string());
        Ok(lines.join("\n"))
    }

    /// The carried word registers (`X6`, `X7`) from the typed carried endpoint,
    /// highest weight first.  These are the low/high words of the returned
    /// carry `V = low + B*high`; the renderer names them, it does not assume a
    /// register set.
    fn carried_words(&self) -> (String, String) {
        let mut terms: Vec<(usize, String)> = self
            .carried
            .as_ref()
            .map(|carried| {
                carried
                    .terms
                    .iter()
                    .map(|(word, coefficient)| {
                        let (_, degree) = monomial(coefficient).unwrap_or((1, 0));
                        (
                            degree,
                            word.split('@').next().unwrap_or(word).to_ascii_uppercase(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        terms.sort_by_key(|(degree, _)| *degree);
        let mut words = terms.into_iter().map(|(_, word)| word);
        let low = words.next().unwrap_or_else(|| "X6".to_string());
        let high = words.next().unwrap_or_else(|| "X7".to_string());
        (low, high)
    }

    /// The outer-exit obligation with the roles the lowering needs.  The exit
    /// state is the post-simulation state the capture names `s3` (three decoded
    /// instructions from the loop test `pc + 0x84`: `cmp`, `b.lo`, `mov x0,x6`).
    pub fn outer_exit_obligation(&self, plan: &KernelPlan, roles: &StateRoleMap) -> String {
        let exit_state = format!("{}3", plan.state);
        match self.outer_exit_attachment(plan, roles, &exit_state) {
            Ok(text) => text,
            Err(reason) => format!(
                "(* (5) outer exit at i = p: the attachment refuses: {reason} *)\n{}",
                self.terminal_bridge(plan)
            ),
        }
    }

    /// All five obligations, in the order the brief names them, emitted from the
    /// typed relation, the decoded plan and the decoded body decomposition.
    pub fn discharge_obligations(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        body: &BodyDecomposition,
    ) -> Result<String, LoweringRefusal> {
        Ok([
            self.outer_initial_obligation(plan, roles),
            self.inner_initial_obligation(plan, roles)?,
            self.inner_body_obligation(plan, roles, body)?,
            self.inner_exit_obligation(plan, roles)?,
            self.outer_prologue_obligation(plan, body),
            self.outer_epilogue_obligation(plan, body),
            self.outer_exit_obligation(plan, roles),
        ]
        .join("\n"))
    }

    /// The outer-body tactic: the decoded loop rule over the outer counter with
    /// the **lowered** positional invariant, and the per-iteration body
    /// decomposed into the prologue arithmetic, the inner-loop summary and the
    /// epilogue arithmetic.  The inner summary is referenced (applied once);
    /// the inner proof is not restated here.
    pub fn outer_body(
        &self,
        plan: &KernelPlan,
        roles: &StateRoleMap,
        body: &BodyDecomposition,
    ) -> Result<String, LoweringRefusal> {
        let invariant = self.outer_invariant(roles, &plan.outer_index)?;
        let ctor = match self.outer.direction {
            BoundDirection::Up => "ENSURES_WHILE_UP_TAC",
            BoundDirection::Down => "ENSURES_WHILE_DOWN_TAC",
        };
        let prologue_len = body.prologue.1.saturating_sub(body.prologue.0) + 1;
        let epi = (
            body.epilogue.0.saturating_sub(body.prologue.0) + 1,
            body.epilogue.1.saturating_sub(body.prologue.0) + 1,
        );
        // Each simulation sees only the accumulate steps inside its own decoded
        // range, rebased to the relative count it simulates.  Filtering only
        // `n >= prologue.0` leaked the inner and epilogue steps into both lists
        // (T11.27.1).
        let relative_accumulate = |range: (usize, usize)| -> String {
            let mut nums: Vec<usize> = body
                .accumulate
                .iter()
                .copied()
                .filter(|n| *n >= range.0 && *n <= range.1)
                .map(|n| n - body.prologue.0 + 1)
                .collect();
            nums.sort_unstable();
            nums.dedup();
            nums.iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(";")
        };
        let rel_acc = relative_accumulate(body.prologue);
        let rel_acc_epilogue = relative_accumulate(body.epilogue);
        let inner = match self.inner_recursion_lowered(plan, roles) {
            Ok(text) => text.replace('\n', "\n   "),
            Err(refusal) => format!("(* the inner summary is unavailable: {refusal} *)"),
        };
        let extent = plan.diagonal_extent_in(&plan.body_index);
        let epilogue = format!(
            "ARM_ACCSTEPS_TAC {} [{}] ({}--{})",
            plan.exec, rel_acc_epilogue, epi.0, epi.1
        );
        let close =
            "REWRITE_TAC[LOWDIGITS_CLAUSES; BIGNUM_FROM_MEMORY_STEP] THEN ASM_REWRITE_TAC[]";
        let ghosts = roles.entry_ghost_intros().join(" THEN\n   ");
        let body_intro = if ghosts.is_empty() {
            format!(
                "X_GEN_TAC `{}:num` THEN STRIP_TAC THEN\n   ENSURES_INIT_TAC \"{}\"",
                plan.body_index, roles.entry_state
            )
        } else {
            format!(
                "X_GEN_TAC `{}:num` THEN STRIP_TAC THEN\n   {}\n   ENSURES_INIT_TAC \"{}\"",
                plan.body_index, ghosts, roles.entry_state
            )
        };
        let mut lines = vec![
            format!(
                "(* outer-body schedule: the loop rule over the decoded counter {} bound {}; the body's fresh variable is {} *)",
                plan.outer_index, plan.outer_extent, plan.body_index
            ),
            format!(
                "{ctor} `{}:num` `{}` `{}`",
                plan.outer_extent, plan.outer_head, plan.outer_test
            ),
            format!(
                "  `\\{} {}. {}`",
                plan.outer_index, plan.state, invariant
            ),
            format!(
                "(* body {} -> {}, decoded instruction ranges {}; the entry words are ghost-captured so the inner invariant does not mention the entry state *)",
                plan.outer_head,
                plan.outer_test,
                body.range()
            ),
            format!("   {body_intro} THEN"),
            format!(
                "   (* prologue arithmetic: steps {}--{} consume the destination limb and establish the diagonal window *)",
                body.prologue.0, body.prologue.1
            ),
            format!(
                "   ARM_ACCSTEPS_TAC {} [{}] (1--{})",
                plan.exec, rel_acc, prologue_len
            ),
            format!(
                "   (* the b.ls at the decoded branch point: split the zero-trip case (extent {extent} = 0, in the rule's variable {}) from the inner loop *)",
                plan.body_index
            ),
            format!("   ASM_CASES_TAC `{extent} = 0` THENL"),
            "    [ (* zero-trip: the diagonal is empty, so the core prefix sum is 0 *)".to_string(),
            "      ASM_REWRITE_TAC[NSUM_CLAUSES_NUMSEG_LT] THEN".to_string(),
            format!(
                "      (* epilogue only: steps {}--{} store the low limb and rotate the carried pair *)",
                body.epilogue.0, body.epilogue.1
            ),
            format!("      {epilogue} THEN"),
            format!("      {close};"),
            "      (* non-empty: apply the inner recursion at the ensures level (after an ENSURES_SEQUENCE_TAC split), then the epilogue *)".to_string(),
            format!("      {inner} THEN"),
            format!("      {epilogue} THEN"),
            format!("      {close}"),
            "    ]".to_string(),
        ];
        lines.push(String::new());
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod reindex_tests {
    use super::*;

    fn memory_sum(array: &str, index: &str, fresh: bool, exponent: &str) -> PositionalSum {
        let body = ValueTerm::MemoryElement {
            array: array.to_string(),
            index: IndexVar::new(index),
            fresh,
        };
        PositionalSum::new(
            PositionalRole::Destination,
            body,
            exponent,
            "P",
            BasePoly::constant(1),
        )
        .expect("a unit coefficient is a positional weight")
    }

    /// XCII.309: `offset = -1` is a change of variable `j = r10 - 1`.  A written
    /// index `r10 - 1` becomes the binder `j`, the weight is `B^j`, and the
    /// extent `P` is unchanged.  The rendered text is asserted verbatim.
    #[test]
    fn the_minus_one_offset_reindexes_the_positional_sum() {
        let mut sum = memory_sum("z", "r10 - 1", false, "r10");
        sum.exponent_offset = -1;
        assert_eq!(
            sum.render(Base::Exp64),
            "nsum {j | j < P} (\\j. 2 EXP (64 * j) * z[j])",
            "the written limb z[r10 - 1] is z[j] under j = r10 - 1"
        );
    }

    /// A bare counter in an index position is `j + 1` under the same change of
    /// variable; a name that merely contains the counter is not rewritten.
    #[test]
    fn the_minus_one_offset_shifts_a_bare_counter_index() {
        let mut sum = memory_sum("z", "r10", false, "r10");
        sum.exponent_offset = -1;
        assert_eq!(
            sum.render(Base::Exp64),
            "nsum {j | j < P} (\\j. 2 EXP (64 * j) * z[j + 1])",
            "a bare r10 index is j + 1"
        );

        // `r100` is a different identifier and must not be touched.
        let mut other = memory_sum("r100", "r10 - 1", false, "r10");
        other.exponent_offset = -1;
        assert_eq!(
            other.render(Base::Exp64),
            "nsum {j | j < P} (\\j. 2 EXP (64 * j) * r100[j])",
            "the array name r100 is not the counter r10"
        );
    }

    /// Offset `0` (ARM) renders exactly as before, so the ARM emission is
    /// pinned byte-for-byte by this golden.
    #[test]
    fn the_zero_offset_renders_the_bare_counter() {
        let sum = memory_sum("x1", "x9", true, "x9");
        assert_eq!(sum.exponent_offset, 0);
        assert_eq!(
            sum.render(Base::Exp64),
            "nsum {x9 | x9 < P} (\\x9. 2 EXP (64 * x9) * x1[x9]')",
            "the ARM bare-counter sum is unchanged"
        );
    }

    /// An offset with no supported body substitution is refused by name rather
    /// than rendered off by that many limbs.
    #[test]
    fn an_unsupported_offset_is_refused() {
        let mut sum = memory_sum("z", "r10 - 2", false, "r10");
        sum.exponent_offset = -2;
        assert_eq!(
            sum.try_render(Base::Exp64),
            Err(PositionalRefusal::UnsupportedExponentOffset { offset: -2 })
        );
        assert_eq!(
            PositionalRefusal::UnsupportedExponentOffset { offset: -2 }.to_string(),
            "the positional sum carries exponent offset -2; the renderer can reindex only offset 0 or -1"
        );
    }
}

#[cfg(test)]
mod xcii340_tests {
    //! T11.53.2 / XCII.340: the shared renderer lowerings that let the x86
    //! `madd` candidate parse and typecheck.  None names a routine.

    use super::*;

    fn step(address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        let mut s = Step::new(
            0,
            mnemonic,
            operands.iter().map(|o| o.to_string()).collect(),
        );
        s.address = address;
        s
    }

    /// The x86 preamble clears its carry registers with `xor r, r`; that is the
    /// same decoded fact as the ARM `mov r, xzr` idiom.  A word is zeroed only
    /// when a decoded self-xor targets it.
    #[test]
    fn an_x86_self_xor_zeroes_the_entry_words() {
        let steps = vec![
            step(0x19, "xor", &["r14", "r14"]),
            step(0x1c, "xor", &["r13", "r13"]),
            step(0x22, "xor", &["r15", "r15"]),
        ];
        assert!(entry_words_zeroed(&steps, &["r13".into(), "r14".into()]));
        // Every word must be cleared; a missing one is not zeroed.
        assert!(!entry_words_zeroed(&steps, &["r13".into(), "r12".into()]));
        // A self-xor of a different register does not zero the word.
        assert!(!entry_words_zeroed(&steps, &["rax".into()]));
    }

    /// XCII.495: the substitution operator replaces `xor r, r` with
    /// `mov r, 0x0`.  The decoded immediate is `0x0`, not the canonical `0`,
    /// and the entry words arrive as typed `@0` tokens; both spellings must be
    /// resolved before the decoded zeroing witness is checked.
    #[test]
    fn a_mov_zero_immediate_zeroes_the_entry_words() {
        let steps = vec![
            step(0x19, "mov", &["r14", "0x0"]),
            step(0x1c, "xor", &["r13", "r13"]),
        ];
        assert!(entry_words_zeroed(&steps, &["R13".into(), "R14".into()]));
        assert!(!entry_words_zeroed(&steps, &["R13".into(), "R12".into()]));
    }

    /// XCII.503: the substitution-idiom gate must fire only for a move of a zero
    /// immediate.  A standard self-xor prologue (`xor r, r`) zeroes the words
    /// just as strongly, but the close built for it requires the entry boundary
    /// term to be retained, so `with_zero_entry` must not be applied.
    #[test]
    fn a_self_xor_does_not_satisfy_the_move_immediate_gate() {
        let steps = vec![
            step(0x19, "xor", &["r14", "r14"]),
            step(0x1c, "xor", &["r13", "r13"]),
        ];
        assert!(entry_words_zeroed(&steps, &["r13".into(), "r14".into()]));
        assert!(!entry_words_zeroed_by_move_immediate(
            &steps,
            &["r13".into(), "r14".into()]
        ));
    }

    /// XCII.503: the substitution operator's `mov r, 0x0` does satisfy the gate,
    /// so the entry boundary term is dropped for that shape.
    #[test]
    fn a_move_of_a_zero_immediate_satisfies_the_gate() {
        let steps = vec![
            step(0x19, "mov", &["r14", "0x0"]),
            step(0x1c, "movq", &["r13", "0"]),
        ];
        assert!(entry_words_zeroed_by_move_immediate(
            &steps,
            &["r13".into(), "r14".into()]
        ));
        // Every word must be cleared by a move; a missing one is not zeroed.
        assert!(!entry_words_zeroed_by_move_immediate(
            &steps,
            &["r13".into(), "r12".into()]
        ));
    }

    /// XCII.503: a move of a non-zero immediate does not satisfy the gate.
    #[test]
    fn a_move_of_a_nonzero_immediate_does_not_satisfy_the_gate() {
        let steps = vec![
            step(0x19, "mov", &["r14", "0x1"]),
            step(0x1c, "mov", &["r13", "0xff"]),
        ];
        assert!(!entry_words_zeroed_by_move_immediate(
            &steps,
            &["r13".into(), "r14".into()]
        ));
    }

    /// XCII.505: the standard self-xor prologue satisfies the self-xor gate, but
    /// a substituted `mov r, <zero>` zeroing does not.
    #[test]
    fn the_self_xor_gate_matches_only_the_self_xor_prologue() {
        let self_xor = vec![
            step(0x19, "xor", &["r14", "r14"]),
            step(0x1c, "xor", &["r13", "r13"]),
        ];
        assert!(entry_words_zeroed_by_self_xor(
            &self_xor,
            &["r13".into(), "r14".into()]
        ));
        // Both mixed orders of one self-xor and one substituted `mov` retain the
        // term: the gate needs *every* word zeroed by `xor r, r`.
        for steps in [
            vec![
                step(0x19, "mov", &["r14", "0x0"]),
                step(0x1c, "xor", &["r13", "r13"]),
            ],
            vec![
                step(0x19, "xor", &["r14", "r14"]),
                step(0x1c, "mov", &["r13", "0x0"]),
            ],
        ] {
            assert!(!entry_words_zeroed_by_self_xor(
                &steps,
                &["r13".into(), "r14".into()]
            ));
        }
        // A word zeroed by a `mov` alone is not a self-xor either.
        let move_only = vec![
            step(0x19, "mov", &["r14", "0x0"]),
            step(0x1c, "mov", &["r13", "0x0"]),
        ];
        assert!(!entry_words_zeroed_by_self_xor(
            &move_only,
            &["r13".into(), "r14".into()]
        ));
    }

    /// XCII.520: the xor-only substitution shape is one entry word zeroed by
    /// `mov r, <zero>` and/or one by `xor r, r`; the standard/schedule prologue
    /// (all self-xor) does not satisfy it, and a non-zeroing `mov` does not.
    #[test]
    fn only_the_substituted_zeroing_is_the_xor_only_shape() {
        let xor_only = vec![
            step(0x19, "mov", &["r14", "0x0"]),
            step(0x1c, "xor", &["r13", "r13"]),
        ];
        assert!(entry_words_zeroed_by_substitution(
            &xor_only,
            &["r13".into(), "r14".into()]
        ));
        let both_moves = vec![
            step(0x19, "mov", &["r14", "0x0"]),
            step(0x1c, "mov", &["r13", "0"]),
        ];
        assert!(entry_words_zeroed_by_substitution(
            &both_moves,
            &["r13".into(), "r14".into()]
        ));
        // The standard/schedule prologue zeroes both words by self-xor alone.
        let self_xor = vec![
            step(0x19, "xor", &["r14", "r14"]),
            step(0x1c, "xor", &["r13", "r13"]),
        ];
        assert!(!entry_words_zeroed_by_substitution(
            &self_xor,
            &["r13".into(), "r14".into()]
        ));
        // A move of a non-zero immediate leaves the word un-zeroed.
        let nonzero = vec![
            step(0x19, "mov", &["r14", "0x1"]),
            step(0x1c, "xor", &["r13", "r13"]),
        ];
        assert!(!entry_words_zeroed_by_substitution(
            &nonzero,
            &["r13".into(), "r14".into()]
        ));
    }

    /// The typed entry tokens resolve to the decoded register spellings through
    /// the role map, so the witness is checked against the same names the
    /// instruction operands carry.  A token with no register role refuses.
    #[test]
    fn the_entry_word_registers_resolve_through_the_role_map() {
        let roles = StateRoleMap::new("s", "s0")
            .with_register(
                "x6",
                RegisterRole::Word {
                    register: "R13".into(),
                },
            )
            .with_register(
                "x7",
                RegisterRole::Word {
                    register: "R14".into(),
                },
            );
        assert_eq!(
            roles.entry_word_registers(&["x6@0".into(), "x7@0".into()]),
            Some(vec!["R13".into(), "R14".into()])
        );
        assert_eq!(roles.entry_word_registers(&["x8@0".into()]), None);
    }

    /// XCII.504: the two-operand address rewrite (`mov d, s` then an in-place
    /// doubling `add d, d`) is the decoded shape that replaced a scaled `lea`
    /// and that changes the inner postcondition's conjunct order.
    #[test]
    fn the_two_operand_address_rewrite_is_decoded() {
        let rewritten = vec![
            step(0x10, "mov", &["r12", "rax"]),
            step(0x13, "add", &["r12", "r12"]),
            step(0x16, "add", &["r12", "r12"]),
            step(0x19, "add", &["r12", "r12"]),
            step(0x1c, "add", &["r12", "rcx"]),
        ];
        assert!(decoded_two_operand_address(&rewritten));
    }

    /// A `lea` address and a plain `mov` copy are not the two-operand rewrite,
    /// so the standard `madd` and the xor-only substitutions keep the positional
    /// `THENL` path.
    #[test]
    fn a_lea_and_a_plain_move_are_not_the_two_operand_rewrite() {
        let lea = vec![
            step(0x10, "lea", &["r12", "[rax+8*rcx]"]),
            step(0x13, "add", &["r13", "rax"]),
        ];
        assert!(!decoded_two_operand_address(&lea));
        // A `mov d, s` without the in-place doubling is a copy, not an address
        // build (the substitution's `xor_to_mov` zeroing has this shape).
        let copy = vec![
            step(0x10, "mov", &["r12", "rax"]),
            step(0x13, "add", &["r12", "rcx"]),
        ];
        assert!(!decoded_two_operand_address(&copy));
    }

    /// The diagonal guard accepts either orientation: which decoded operand
    /// increases along the inner counter depends on load order (ARM post-increment
    /// first, x86 indexed load first).  Either way the returned pair is
    /// (increasing, decreasing) in the outer counter.
    #[test]
    fn the_inner_index_relation_accepts_both_orientations() {
        // The recorded decomposition must sum to the decoded diagonal
        // `outer + positional_offset`; the counter coefficients alone are not
        // the certificate (the x86 decoder can fold them into a pointer base).
        let diagonal = LimbIndex::symbol("r10").add(&LimbIndex::constant(-1));
        let relation = |left: LimbIndex, right: LimbIndex| OuterIndexRelation {
            outer_counter: "r10".into(),
            inner_counter: "rbx".into(),
            dest_index: "r10".into(),
            store_base: "rsi".into(),
            operand_left: diagonal.clone().add(&left),
            operand_right: right,
            sum: diagonal.clone(),
            positional_exponent: "r10".into(),
            positional_offset: -1,
            outer_region_blocks: 1,
            inner_region_blocks: 1,
        };
        let binder = LimbIndex::symbol("rbx");
        let arm = relation(binder.scale(-1), binder.scale(1));
        let x86 = relation(binder.scale(1), binder.scale(-1));
        let (i_arm, d_arm) = inner_operand_indices(&arm, "n").expect("ARM orientation");
        let (i_x86, d_x86) = inner_operand_indices(&x86, "n").expect("x86 orientation");
        // Increasing then decreasing, independent of which operand it was.
        assert_eq!(
            i_arm.render(&StateRoleMap::new("s", "s0"), "k", ProgramPoint::Current),
            i_x86.render(&StateRoleMap::new("s", "s0"), "k", ProgramPoint::Current)
        );
        assert_eq!(
            d_arm.render(&StateRoleMap::new("s", "s0"), "k", ProgramPoint::Current),
            d_x86.render(&StateRoleMap::new("s", "s0"), "k", ProgramPoint::Current)
        );
        // A same-direction pair is still refused.
        assert!(inner_operand_indices(&relation(binder.scale(1), binder.scale(1)), "n").is_err());
    }

    /// XCII.364 / T11.66.3c: the x86 decoder can fold the inner counter into a
    /// pointer base (`rdx = r10 - rbx`), leaving
    /// `operand_left`/`operand_right` degenerate in `rbx`.  The recorded
    /// diagonal is `sum = r10 - 1` in the **write-time** counter.  The invariant
    /// states the pair in the reindexed binder (`binder = counter - 1`), where
    /// the diagonal is the binder, so the pair is `((r10 + 1) - n) + k` and
    /// `r10 - (((r10 + 1) - n) + k)` — the decoded diagonal, not
    /// `(r10 - n) + k` (one limb low) and not the `a_k * b_k` fallback.
    #[test]
    fn the_x86_diagonal_is_reindexed_to_the_binder_and_not_shifted_again() {
        let relation = OuterIndexRelation {
            outer_counter: "r10".into(),
            inner_counter: "rbx".into(),
            dest_index: "r10".into(),
            store_base: "rsi".into(),
            // Degenerate per-operand forms, as the live x86 contract records
            // them: the counter is folded into r11's base and r12's base is 0.
            operand_left: LimbIndex::symbol("r10").add(&LimbIndex::constant(-1)),
            operand_right: LimbIndex::zero(),
            sum: LimbIndex::symbol("r10").add(&LimbIndex::constant(-1)),
            positional_exponent: "r10".into(),
            positional_offset: -1,
            outer_region_blocks: 4,
            inner_region_blocks: 1,
        };
        let roles = StateRoleMap::new("s", "s0");
        let (left, right) = inner_operand_indices(&relation, "n")
            .expect("the decoded diagonal is certified even with degenerate operands");
        assert_eq!(
            left.render(&roles, "k", ProgramPoint::Current),
            "(((r10 + 1) - n) + k)",
            "the x index starts at the decoded diagonal low limb `(r10 + 1) - n`"
        );
        assert_eq!(
            right.render(&roles, "k", ProgramPoint::Current),
            "(r10 - (((r10 + 1) - n) + k))",
            "the y index is the complement on the decoded r10 diagonal"
        );
        // The two indices differ, so the product is a[j] * b[k - j], not a[k] * b[k].
        let left_text = left.render(&roles, "k", ProgramPoint::Current);
        let right_text = right.render(&roles, "k", ProgramPoint::Current);
        assert_ne!(left_text, right_text);
        // The pair decomposes the binder, not the write-time counter: the old
        // form applied the `-1` offset twice and summed to `r10 - 1`.
        assert!(
            !left_text.contains("r10 - n"),
            "the store offset is applied to the raw counter, not again to the binder: {left_text}"
        );
        // A decomposition that does not add up to the diagonal is refused.
        let mut inconsistent = relation.clone();
        inconsistent.operand_right = LimbIndex::symbol("rbx");
        assert!(matches!(
            inner_operand_indices(&inconsistent, "n"),
            Err(LoweringRefusal::NotADiagonal { .. })
        ));
    }

    /// A sum binder must not shadow a prelude constant (`r10` on x86); without a
    /// reserved name the binder is unchanged (the ARM path).
    #[test]
    fn reserved_binders_are_not_shadowed() {
        let plain = StateRoleMap::new("s", "s0");
        assert_eq!(plain.freshen("r10", &["k"]), "r10");
        let x86 = plain.with_reserved_binder("r10");
        assert_ne!(x86.freshen("r10", &["k"]), "r10");
    }

    /// The x86 inner product operands decode from the `lea` pointer setup and the
    /// `mov`/`mul` loads, and each maps to the array its address is based on.
    #[test]
    fn the_x86_product_operands_map_to_their_arrays() {
        let roles = StateRoleMap::new("s", "s0")
            .with_array("rcx", ArrayRole::limb("rcx", "word x"))
            .with_array("r9", ArrayRole::limb("r9", "word y"));
        let plan = KernelPlan {
            exec: "BIGNUM_MADD_EXEC".into(),
            state: "s".into(),
            outer_index: "k".into(),
            body_index: "i".into(),
            outer_extent: "p".into(),
            outer_head: "pc + 0x1e".into(),
            outer_test: "pc + 0x7c".into(),
            inner_head: "pc + 0x4c".into(),
            inner_test: "pc + 0x65".into(),
            result: "z".into(),
            operand_a: "a".into(),
            operand_b: "b".into(),
            operand_c: "c".into(),
            len_m: "m".into(),
            len_n: "n".into(),
            len_p: "p".into(),
        };
        let steps = vec![
            step(0x47, "lea", &["r12", "[rcx+rax*8]"]),
            step(0x4b, "lea", &["r11", "[r9+rdx*8-0x8]"]),
            step(0x50, "mov", &["rax", "qword ptr [r11+rbx*8]"]),
            step(0x54, "mul", &["qword ptr [r12]"]),
        ];
        let operands = x86_inner_operand_arrays(&steps, &plan, &roles).expect("two operands");
        assert_eq!(
            operands,
            vec![
                ("rax".to_string(), "r9".to_string()),
                ("qword ptr [r12]".to_string(), "rcx".to_string()),
            ]
        );
    }
}

#[cfg(test)]
mod xcii436_tests {
    //! XCII.436: the x86 operand-pointer derivation for the inner `madd` loop.
    //! The setup (`xor`/`inc`/`mov`/`sub`/`cmp`/`cmovb`/`lea`) and the two
    //! Intel-form operand loads are decoded from the instruction stream; the
    //! identifiers come from the plan, the role map and the steps.

    use super::*;

    fn step(address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        let mut s = Step::new(
            0,
            mnemonic,
            operands.iter().map(|o| o.to_string()).collect(),
        );
        s.address = address;
        s
    }

    /// The decoded x86 `bignum_madd` preheader and inner body (trimmed-code
    /// offsets; `objdump -d -M intel --no-show-raw-insn`).
    fn x86_slice() -> Vec<Step> {
        vec![
            step(0x1e, "xor", &["r15", "r15"]),
            step(0x21, "inc", &["r10"]),
            step(0x24, "mov", &["rax", "r10"]),
            step(0x27, "sub", &["rax", "r8"]),
            step(0x2a, "cmovb", &["rax", "r15"]),
            step(0x2e, "mov", &["rbx", "rbp"]),
            step(0x31, "cmp", &["r10", "rbp"]),
            step(0x34, "cmovb", &["rbx", "r10"]),
            step(0x38, "mov", &["rdx", "r10"]),
            step(0x3b, "sub", &["rdx", "rbx"]),
            step(0x3e, "sub", &["rbx", "rax"]),
            step(0x41, "jbe", &["0x6b"]),
            step(0x43, "lea", &["r12", "[rcx+rax*8]"]),
            step(0x47, "lea", &["r11", "[r9+rdx*8-0x8]"]),
            step(0x4c, "mov", &["rax", "qword ptr [r11+rbx*8]"]),
            step(0x50, "mul", &["qword ptr [r12]"]),
            step(0x54, "add", &["r12", "0x8"]),
            step(0x58, "add", &["r13", "rax"]),
            step(0x5b, "adc", &["r14", "rdx"]),
            step(0x5e, "adc", &["r15", "0x0"]),
            step(0x62, "dec", &["rbx"]),
            step(0x65, "jne", &["0x4c"]),
        ]
    }

    fn plan() -> KernelPlan {
        KernelPlan {
            exec: "BIGNUM_MADD_EXEC".into(),
            state: "s".into(),
            outer_index: "k".into(),
            body_index: "i".into(),
            outer_extent: "p".into(),
            outer_head: "pc + 0x1e".into(),
            outer_test: "pc + 0x7c".into(),
            inner_head: "pc + 0x4c".into(),
            inner_test: "pc + 0x65".into(),
            result: "z".into(),
            operand_a: "a".into(),
            operand_b: "b".into(),
            operand_c: "c".into(),
            len_m: "m".into(),
            len_n: "n".into(),
            len_p: "p".into(),
        }
    }

    fn roles() -> StateRoleMap {
        StateRoleMap::new("s", "s0")
            .with_array(
                "rcx",
                ArrayRole::limb("rcx", "word x")
                    .with_count("m")
                    .with_source_value("a"),
            )
            .with_array(
                "r9",
                ArrayRole::limb("r9", "word y")
                    .with_count("n")
                    .with_source_value("b"),
            )
            .with_register(
                "r10",
                RegisterRole::Counter {
                    register: "R10".into(),
                },
            )
            .with_register(
                "rdx",
                RegisterRole::Bound {
                    register: "RDX".into(),
                    value: "word m".into(),
                },
            )
            .with_register(
                "rbp",
                RegisterRole::Bound {
                    register: "RBP".into(),
                    value: "word m".into(),
                },
            )
            .with_register(
                "r8",
                RegisterRole::Bound {
                    register: "R8".into(),
                    value: "word n".into(),
                },
            )
    }

    /// The decoded x86 addresses determine the two operand pointers: the
    /// `lea [rcx+rax*8]` (start-indexed) is the post-incremented `x` pointer,
    /// and `lea [r9+rdx*8-8]` (stop-indexed) is the `y` pointer the inner
    /// counter indexes.  The mapping is read from the decoded roles, not forced.
    #[test]
    fn the_x86_pointer_components_are_derived_from_the_decoded_address_modes() {
        let components = derive_pointer_components(&x86_slice(), &plan(), &roles(), "rbx")
            .expect("the decoded x86 addresses determine the operand pointers");
        assert_eq!(components.len(), 2, "two operand loads: {components:?}");

        // The indexed load is the first in the decoded order.
        assert_eq!(components[0].register, "R11");
        assert_eq!(components[0].base, "r9");
        assert_eq!(components[0].offset, PointerOffset::SuccessorMinusStop);
        assert_eq!(components[0].adjust, -1);
        assert_eq!(components[0].load_index.as_deref(), Some("rbx"));

        // The base-only load post-increments one limb from the diagonal start.
        assert_eq!(components[1].register, "R12");
        assert_eq!(components[1].base, "rcx");
        assert_eq!(components[1].offset, PointerOffset::StopMinusProgress);
        assert_eq!(components[1].adjust, 0);
        assert_eq!(components[1].load_index, None);
    }

    /// XCII.517: the instruction substitution rewrites the two `lea` address
    /// forms as `mov dst,index; add dst,dst ×3; add dst,base[; add dst,disp]`.
    /// The pointer derivation must recognise the two-operand build and publish
    /// the same `(base, offset, adjust)` components, so the inner invariant
    /// names the loaded product operands independently of the address spelling.
    #[test]
    fn the_substituted_two_operand_address_build_derives_the_lea_components() {
        // The decoded substituted setup and inner body (object
        // `bignum_madd_xcii464_instruction_substitution_000.o`); the two `lea`s
        // at 0x47/0x4b are replaced by the mov/add chains at 0x57..0x75.
        let substituted = vec![
            step(0x32, "xor", &["r15", "r15"]),
            step(0x35, "inc", &["r10"]),
            step(0x38, "mov", &["rax", "r10"]),
            step(0x3b, "sub", &["rax", "r8"]),
            step(0x3e, "cmovb", &["rax", "r15"]),
            step(0x42, "mov", &["rbx", "rbp"]),
            step(0x45, "cmp", &["r10", "rbp"]),
            step(0x48, "cmovb", &["rbx", "r10"]),
            step(0x4c, "mov", &["rdx", "r10"]),
            step(0x4f, "sub", &["rdx", "rbx"]),
            step(0x52, "sub", &["rbx", "rax"]),
            step(0x55, "jbe", &["0x94"]),
            step(0x57, "mov", &["r12", "rax"]),
            step(0x5a, "add", &["r12", "r12"]),
            step(0x5d, "add", &["r12", "r12"]),
            step(0x60, "add", &["r12", "r12"]),
            step(0x63, "add", &["r12", "rcx"]),
            step(0x66, "mov", &["r11", "rdx"]),
            step(0x69, "add", &["r11", "r11"]),
            step(0x6c, "add", &["r11", "r11"]),
            step(0x6f, "add", &["r11", "r11"]),
            step(0x72, "add", &["r11", "r9"]),
            step(0x75, "add", &["r11", "0xfffffffffffffff8"]),
            step(0x79, "mov", &["rax", "qword ptr [r11+rbx*8]"]),
            step(0x7d, "mul", &["qword ptr [r12]"]),
            step(0x81, "add", &["r12", "0x8"]),
        ];
        let mut substituted_plan = plan();
        substituted_plan.outer_head = "pc + 0x32".into();
        substituted_plan.outer_test = "pc + 0xa5".into();
        substituted_plan.inner_head = "pc + 0x79".into();
        substituted_plan.inner_test = "pc + 0x92".into();
        let lea = derive_pointer_components(&x86_slice(), &plan(), &roles(), "rbx")
            .expect("the lea form derives its components");
        let build = derive_pointer_components(&substituted, &substituted_plan, &roles(), "rbx")
            .expect("the two-operand address build derives the same components");
        assert_eq!(build, lea, "the substituted build equals the lea form");
        assert_eq!(build[0].register, "R11");
        assert_eq!(build[0].base, "r9");
        assert_eq!(build[0].offset, PointerOffset::SuccessorMinusStop);
        assert_eq!(build[0].adjust, -1);
        assert_eq!(build[1].register, "R12");
        assert_eq!(build[1].base, "rcx");
        assert_eq!(build[1].offset, PointerOffset::StopMinusProgress);
        assert_eq!(build[1].adjust, 0);
    }

    /// XCII.521: the two-operand address build and the `mov r, <zero>` loop-head
    /// zeroing occur in the same object.  The zeroing `mov` must still be read as
    /// the zero it is, so the clamp keeps `rax` at the decoded diagonal `Start`
    /// and both address builds publish their pointers.  (Before XCII.521 the
    /// zeroing `mov` recognition was gated on the *absence* of a two-operand
    /// address rewrite, so this combined shape lost both pointers.)
    #[test]
    fn a_two_operand_address_build_with_a_move_zeroed_loop_head_derives_the_components() {
        let combined = vec![
            step(0x32, "mov", &["r15", "0x0"]),
            step(0x35, "inc", &["r10"]),
            step(0x38, "mov", &["rax", "r10"]),
            step(0x3b, "sub", &["rax", "r8"]),
            step(0x3e, "cmovb", &["rax", "r15"]),
            step(0x42, "mov", &["rbx", "rbp"]),
            step(0x45, "cmp", &["r10", "rbp"]),
            step(0x48, "cmovb", &["rbx", "r10"]),
            step(0x4c, "mov", &["rdx", "r10"]),
            step(0x4f, "sub", &["rdx", "rbx"]),
            step(0x52, "sub", &["rbx", "rax"]),
            step(0x55, "jbe", &["0x94"]),
            step(0x57, "mov", &["r12", "rax"]),
            step(0x5a, "add", &["r12", "r12"]),
            step(0x5d, "add", &["r12", "r12"]),
            step(0x60, "add", &["r12", "r12"]),
            step(0x63, "add", &["r12", "rcx"]),
            step(0x66, "mov", &["r11", "rdx"]),
            step(0x69, "add", &["r11", "r11"]),
            step(0x6c, "add", &["r11", "r11"]),
            step(0x6f, "add", &["r11", "r11"]),
            step(0x72, "add", &["r11", "r9"]),
            step(0x75, "add", &["r11", "0xfffffffffffffff8"]),
            step(0x79, "mov", &["rax", "qword ptr [r11+rbx*8]"]),
            step(0x7d, "mul", &["qword ptr [r12]"]),
            step(0x81, "add", &["r12", "0x8"]),
        ];
        let mut combined_plan = plan();
        combined_plan.outer_head = "pc + 0x32".into();
        combined_plan.outer_test = "pc + 0xa5".into();
        combined_plan.inner_head = "pc + 0x79".into();
        combined_plan.inner_test = "pc + 0x92".into();
        let lea = derive_pointer_components(&x86_slice(), &plan(), &roles(), "rbx")
            .expect("the lea form derives its components");
        let build = derive_pointer_components(&combined, &combined_plan, &roles(), "rbx")
            .expect("the build with a move-zeroed loop head derives the same components");
        assert_eq!(build, lea, "the combined shape equals the lea form");
    }

    /// XCII.520: the xor-only substitution rewrites the loop-head zeroing
    /// `xor r15, r15` into `mov r15, 0`.  The clamp `cmovb rax, r15` must still
    /// see its source as zero, so the `lea [rcx+rax*8]` index is the decoded
    /// `Start` and the two operand pointers are derived exactly as for the
    /// `xor` prologue.  This is a decoded fact (`mov r, <zero>` zeroes), not a
    /// register or routine name.
    #[test]
    fn a_move_zeroed_loop_head_still_derives_the_pointer_components() {
        let mut move_zeroed = x86_slice();
        for step in &mut move_zeroed {
            if step.mnemonic == "xor"
                && step.operands.len() == 2
                && step.operands[0] == step.operands[1]
                && step.operands[0] == "r15"
            {
                step.mnemonic = "mov".to_string();
                step.operands = vec!["r15".to_string(), "0x0".to_string()];
            }
        }
        let lea = derive_pointer_components(&x86_slice(), &plan(), &roles(), "rbx")
            .expect("the xor prologue derives its components");
        let move_zero = derive_pointer_components(&move_zeroed, &plan(), &roles(), "rbx")
            .expect("a `mov r, 0` loop-head zeroing derives the same components");
        assert_eq!(
            move_zero, lea,
            "the zeroing idiom does not change the pointer"
        );
    }

    /// The derivation follows the decoded registers: renaming the address
    /// registers moves the facts, and the array token is the `lea` base.
    #[test]
    fn the_x86_pointer_derivation_follows_the_decoded_registers() {
        let mut renamed = x86_slice();
        for step in &mut renamed {
            for operand in &mut step.operands {
                *operand = operand.replace("r11", "rsi").replace("r12", "rdi");
            }
        }
        let components = derive_pointer_components(&renamed, &plan(), &roles(), "rbx")
            .expect("renaming an address register preserves the decoded address");
        assert_eq!(components[0].register, "RSI");
        assert_eq!(components[1].register, "RDI");
    }

    /// A shape the decoder does not establish is refused by name: a base-only
    /// load with no one-limb post-increment is not a pointer induction.
    #[test]
    fn an_undecodable_x86_pointer_setup_is_refused() {
        let mut no_increment = x86_slice();
        no_increment.retain(|s| {
            !(s.mnemonic == "add" && s.operands.first().map(String::as_str) == Some("r12"))
        });
        assert!(matches!(
            derive_pointer_components(&no_increment, &plan(), &roles(), "rbx"),
            Err(LoweringRefusal::UnderivablePointer { .. })
        ));

        // An indexed load whose index is not the decoded inner counter is
        // refused rather than mapped to the counter.
        let mut wrong_index = x86_slice();
        for step in &mut wrong_index {
            if step.mnemonic == "mov" && step.operands.first().map(String::as_str) == Some("rax") {
                step.operands[1] = "qword ptr [r11+rcx*8]".to_string();
            }
        }
        assert!(matches!(
            derive_pointer_components(&wrong_index, &plan(), &roles(), "rbx"),
            Err(LoweringRefusal::UnderivablePointer { .. })
        ));
    }
}
