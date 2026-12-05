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

use std::fmt;

use super::eliminate::OuterComposition;
use super::exact_int::ExactInt;
use super::expr::{Base, BasePoly, IndexVar, LinearEquation, Quantity, ValueTerm};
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
    let nonzero: Vec<(usize, &ExactInt)> = coefficient
        .coeffs()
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
        d => format!("({token})^{d}"),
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
        })
    }

    /// The summand text.
    pub fn body_text(&self) -> String {
        Quantity::Value(self.body.clone()).render()
    }

    /// Render the weighted sum with its coefficient's magnitude (the caller
    /// places it on the side its sign selects).
    pub fn render(&self, base: Base) -> String {
        let (_, degree) = monomial(&self.coefficient).expect("validated at construction");
        let sum = format!(
            "seq_sum (\\{e}. 2 EXP (64 * {e}) * {body}) {bound}",
            e = self.exponent,
            body = self.body_text(),
            bound = self.bound
        );
        let factor = degree_factor(degree, base);
        if factor.is_empty() {
            sum
        } else {
            format!("{factor}*{sum}")
        }
    }

    /// The signed coefficient's sign (`+1` or `-1`).
    pub fn sign(&self) -> i8 {
        monomial(&self.coefficient)
            .map(|(sign, _)| sign)
            .unwrap_or(1)
    }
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

        let mut destination = Vec::new();
        let mut source = Vec::new();
        for (quantity, coefficient) in outer.transition.terms() {
            if let Quantity::Value(term) = quantity {
                if let ValueTerm::MemoryElement { index, fresh, .. } = term {
                    let role = if *fresh {
                        PositionalRole::Destination
                    } else {
                        PositionalRole::Source
                    };
                    let sum = PositionalSum::new(
                        role,
                        term.clone(),
                        index.as_str().to_string(),
                        bound.clone(),
                        coefficient.clone(),
                    )?;
                    if *fresh {
                        destination.push(sum);
                    } else {
                        source.push(sum);
                    }
                }
            }
        }

        let mut contributions = Vec::new();
        for (quantity, coefficient) in outer.inner.relation.terms() {
            if let Quantity::Value(term @ ValueTerm::PartialSum { .. }) = quantity {
                contributions.push(PositionalSum::new(
                    PositionalRole::Contribution,
                    term.clone(),
                    index.as_str().to_string(),
                    bound.clone(),
                    coefficient.clone(),
                )?);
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
            .terms()
            .iter()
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
            .terms()
            .iter()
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
        Ok([
            format!("(* inner accumulator recursion over the decoded diagonal b - a = {extent} *)"),
            format!("{ctor} {range}"),
            format!("  `{}` `{}`", plan.inner_head, plan.inner_test),
            format!("  `\\i {}. {}`", plan.state, self.inner_invariant(plan)),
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
    /// The outer pass variable (`k`).
    pub outer_index: String,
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
        format!("({}) - ({})", self.diagonal_stop(), self.diagonal_start())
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

/// Whether the decoded instructions zero every one of `words` before the loop
/// head.  A register is zeroed by a `mov r, xzr`/`zr`/`#0`/`wzr`, or by the
/// `eor r, xzr, xzr` idiom.  This is a decoded fact, not a routine name.
pub fn entry_words_zeroed(steps: &[Step], words: &[String]) -> bool {
    words.iter().all(|word| {
        let word = word.to_ascii_lowercase();
        steps.iter().any(|step| {
            let mnemonic = step.mnemonic.to_ascii_lowercase();
            let destination = step
                .operands
                .first()
                .map(|operand| operand.to_ascii_lowercase());
            let zeroed_source = step.operands.iter().skip(1).any(|operand| {
                matches!(
                    operand.to_ascii_lowercase().as_str(),
                    "xzr" | "zr" | "wzr" | "#0" | "0" | "$0"
                )
            });
            matches!(mnemonic.as_str(), "mov" | "eor")
                && destination.as_deref() == Some(word.as_str())
                && zeroed_source
        })
    })
}
