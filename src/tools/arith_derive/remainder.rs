//! The `madd` ghost remainder, discovered from the decoded transitions
//! (T11.38.8).
//!
//! The inverse telescoper ([`super::inverse`]) was demonstrated on a synthetic
//! carry step (XCII.174).  This module feeds it the **real** decoded `madd`
//! chain — the inner summary `C3@N = C3@0 + P_k` and the outer per-pass step
//! `B*C_{k+1} + z'_k = C_k + z_k + P_k` — plus the positional relation, and asks
//! the exact solver to derive the intermediate decomposition
//!
//! ```text
//! Z_k      = B^k*z_k  + R        (1)  the pre-store destination split
//! A        = C_k + z_k + P_k     (2)  the incoming carrier
//! A        = z'_k + B*C_{k+1}    (3)  the outgoing carrier
//! Z_{k+1}  = B^k*z'_k + R        (4)  the post-store destination split
//! S_{k+1}  = S_k + B^k*P_k       (5)  the running weighted contribution
//! ```
//!
//! The outcomes are kept distinct exactly as [`DiscoveryOutcome`] requires:
//!
//! * relations (2)/(3) are derivable from the decoded step: the engine solves
//!   `(3) = (2) − step` with a discovered exact coefficient `−1` over `Z[B]`.
//!   This is the *intermediate decomposition*: `A` is the shared carrier and
//!   the decoded step is the relation tying the two halves together;
//! * relations (1)/(4) — the remainder split — is **not** derivable from the
//!   decoded transitions.  The residual names the whole-array quantity `Z_k`, the
//!   positional-weight atom `B^k*z_k` and the remainder `R`; none occurs in the
//!   decoded per-pass step or the inner summary, and the positional weight `B^k`
//!   (a symbolic exponent) is not a constant `Z[B]` coefficient.  The obstruction
//!   is about the supplied basis, not an impossibility proof: the missing
//!   representation is the array-partition / pointwise store frame (T11.38.4,
//!   T11.34.1);
//! * relation (5) is the *definitional* weighted recurrence that
//!   [`super::eliminate::compose_outer`] instantiates; it is likewise not a
//!   linear consequence of the per-pass step and is reported together with its
//!   obstruction rather than claimed as derived.
//!
//! Nothing here runs the kernel.  The candidates are proposals; the obstruction
//! is a diagnosis.  The emitter emits the canonical remainder complement
//! ([`RemainderGhost`]) when the solver obstructs, and a discovered term when it
//! succeeds; the outcome is always recorded.

use super::defect::SemanticTransition;
use super::eliminate::OuterComposition;
use super::expr::{Base, BasePoly, LinearEquation, Quantity, ValueTerm};
use super::inverse::{
    AdmissibleBasis, ArithmeticRelation, BasisElement, DiscoveryOutcome, ExactInverseTelescoper,
    IntermediateRelation, InverseTelescoper, LocalEquation, SearchBudget,
};
use super::sum::Summation;

/// The discovery layer's symbols for the accumulated carried pair.
const CARRIED_IN_LOW: &str = "carried_in_low";
const CARRIED_IN_HIGH: &str = "carried_in_high";
const CARRIED_OUT_LOW: &str = "carried_out_low";
const CARRIED_OUT_HIGH: &str = "carried_out_high";
const ACCUMULATED_LOW: &str = "carried_sum_low";
const ACCUMULATED_HIGH: &str = "carried_sum_high";
const ACCUMULATED_TOP: &str = "carried_sum_top";
const TOP_IN: &str = "top_in";

/// The five named relations of the decomposition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaddRelations {
    /// The accumulator words the inner chain writes (`x6`, `x7`, `x8`).
    pub accumulator: Vec<Quantity>,
    /// The carried words across the outer back edge (`x6`, `x7`, `x9`).
    pub carried: Vec<Quantity>,
    /// The carried low/high pair (`x6`, `x7`).
    pub carry_pair: Vec<String>,
    /// The destination array base register (`x1`).
    pub store_base: String,
    /// The destination index register (`x9`).
    pub outer_index: String,
    /// The inner extent (`N`).
    pub inner_extent: String,
    /// The inner contribution atom `P_k`.
    pub contribution: Quantity,
    /// Relation (1): `Z_k = B^k*z_k + R`.
    pub remainder_in: LinearEquation,
    /// Relation (2): `A = C_k + z_k + P_k`.
    pub carrier_in: LinearEquation,
    /// Relation (3): `A = z'_k + B*C_{k+1}`.
    pub carrier_out: LinearEquation,
    /// Relation (4): `Z_{k+1} = B^k*z'_k + R`.
    pub remainder_out: LinearEquation,
    /// Relation (5): `S_{k+1} = S_k + B^k*P_k`.
    pub weighted: LinearEquation,
    /// The decoded per-pass step `B*C_{k+1} + z'_k = C_k + z_k + P_k`,
    /// relabelled to the discovery symbols.
    pub step: LinearEquation,
    /// The decoded inner summary, relabelled.
    pub inner_summary: LinearEquation,
    /// The verbatim decoded per-pass transition, for the record.
    pub decoded_step: LinearEquation,
    /// The verbatim decoded inner summary, for the record.
    pub decoded_inner: LinearEquation,
}

impl MaddRelations {
    /// The five relations as labelled local equations, in order (1)–(5).
    pub fn locals(&self) -> Vec<LocalEquation> {
        vec![
            LocalEquation::new("Z_k = B^k*z_k + R", self.remainder_in.clone()),
            LocalEquation::new("A = C_k + z_k + P_k", self.carrier_in.clone()),
            LocalEquation::new("A = z'_k + B*C_{k+1}", self.carrier_out.clone()),
            LocalEquation::new("Z_{k+1} = B^k*z'_k + R", self.remainder_out.clone()),
            LocalEquation::new("S_{k+1} = S_k + B^k*P_k", self.weighted.clone()),
        ]
    }
}

/// The result of the discovery run: the three probes plus the inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaddRemainderDiscovery {
    pub relations: MaddRelations,
    /// Relation (3) derived from relation (2) and the decoded step.
    pub per_pass: DiscoveryOutcome,
    /// Relations (1)/(4), the remainder split.
    pub remainder: DiscoveryOutcome,
    /// Relation (5), the weighted recurrence.
    pub weighted: DiscoveryOutcome,
    /// The supplied basis labels.
    pub basis_labels: Vec<String>,
}

impl MaddRemainderDiscovery {
    /// The discovered decomposition terms of the per-pass probe, if any.
    pub fn per_pass_terms(&self) -> Option<&[IntermediateRelation]> {
        match &self.per_pass {
            DiscoveryOutcome::Candidate { decomposition, .. } => Some(decomposition),
            _ => None,
        }
    }

    /// The discovered remainder formula, or `None` when the relation is
    /// obstructed.  This is what the emitter prefers over the canonical ghost.
    pub fn remainder_term(&self) -> Option<String> {
        match &self.remainder {
            DiscoveryOutcome::Candidate { potential, .. } if !potential.relation().is_zero() => {
                Some(render_relation(potential.relation(), &[]))
            }
            _ => None,
        }
    }

    /// A rendered diagnosis of the first obstructed probe, for the receipt.
    pub fn obstruction_summary(&self) -> Option<String> {
        for (label, outcome) in [
            ("Z_k = B^k*z_k + R", &self.remainder),
            ("S_{k+1} = S_k + B^k*P_k", &self.weighted),
        ] {
            if let DiscoveryOutcome::Obstruction { residual, missing } = outcome {
                let missing: Vec<String> = missing
                    .iter()
                    .map(|dependency| dependency.symbol.name.clone())
                    .collect();
                return Some(format!(
                    "relation `{label}` is obstructed: residual `{}` over missing {{{}}}",
                    residual.render(Base::Symbol),
                    missing.join(", ")
                ));
            }
        }
        None
    }
}

/// Render a relation over `order`, or over its own support when `order` is
/// empty (so a discovered form is never reduced to an empty string).
pub fn render_relation(relation: &LinearEquation, order: &[Quantity]) -> String {
    let own: Vec<Quantity> = relation
        .terms()
        .iter()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    let order = if order.is_empty() { &own } else { order };
    relation.render_with(Base::Symbol, order)
}

fn single(quantity: Quantity) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(quantity, BasePoly::constant(1));
    equation
}

fn weighted(atom: &Quantity, exponent: &str) -> Quantity {
    Quantity::Value(ValueTerm::WeightedBoundary {
        name: atom.render(),
        bound: exponent.to_string(),
    })
}

/// The inner contribution atom `P_k`: the summed product the outer step adds.
fn inner_contribution(inner: &Summation) -> Option<Quantity> {
    inner
        .relation
        .terms()
        .iter()
        .find_map(|(quantity, _)| match quantity {
            Quantity::Value(ValueTerm::PartialSum { .. })
            | Quantity::Value(ValueTerm::WeightedPartialSum { .. }) => Some(quantity.clone()),
            _ => None,
        })
}

/// Recover the five relations from the real decoded `madd` composition.
///
/// The unversioned discovery symbols (`carried_in_low`, `carried_out_high`,
/// `A`, `R`, `Z_k`, ..., `S_{k+1}`) are the solver's variables; the destination
/// limb and the partial sum are the decoded typed quantities.  The decoded
/// per-pass step and inner summary are kept verbatim in
/// `decoded_step`/`decoded_inner`, and `step`/`inner_summary` are their
/// relabelling to the discovery symbols.
pub fn decoded_madd_relations(
    outer: &OuterComposition,
    inner: &Summation,
) -> Option<MaddRelations> {
    let contract = &outer.certificate.contract;
    let accumulator = outer.certificate.accumulator.clone();
    if accumulator.len() < 2 {
        return None;
    }
    let carry_pair = contract.carry_words();
    if carry_pair.len() != 2 {
        return None;
    }
    let contribution = inner_contribution(inner)?;
    let store_base = contract.index.store_base.clone();
    let outer_index = contract.index.dest_index.clone();
    let inner_extent = inner.bound.extent.clone();

    let z_in = Quantity::value(format!("{store_base}[{outer_index}]"));
    let z_out = Quantity::value(format!("{store_base}[{outer_index}]'"));
    let c_in_lo = Quantity::value(CARRIED_IN_LOW);
    let c_in_hi = Quantity::value(CARRIED_IN_HIGH);
    let c_out_lo = Quantity::value(CARRIED_OUT_LOW);
    let c_out_hi = Quantity::value(CARRIED_OUT_HIGH);
    let s_low = Quantity::value(ACCUMULATED_LOW);
    let s_high = Quantity::value(ACCUMULATED_HIGH);
    let s_top = Quantity::value(ACCUMULATED_TOP);
    let a = Quantity::value("A");
    let r = Quantity::value("R");
    let z_k = Quantity::value("Z_k");
    let z_next = Quantity::value("Z_{k+1}");
    let s_k = Quantity::value("S_k");
    let s_next = Quantity::value("S_{k+1}");

    let b = BasePoly::base_pow(1);
    let b2 = BasePoly::base_pow(2);

    // (2) A = C_k + z_k + P_k, with C_k = low@0 + B*high@0.
    let mut carrier_in = LinearEquation::zero();
    carrier_in.add_term(a.clone(), BasePoly::constant(1));
    carrier_in.add_term(c_in_lo, BasePoly::constant(-1));
    carrier_in.add_term(c_in_hi, b.neg());
    carrier_in.add_term(z_in.clone(), BasePoly::constant(-1));
    carrier_in.add_term(contribution.clone(), BasePoly::constant(-1));

    // (3) A = z'_k + B*C_{k+1}, with C_{k+1} = low@1 + B*high@1.
    let mut carrier_out = LinearEquation::zero();
    carrier_out.add_term(a.clone(), BasePoly::constant(1));
    carrier_out.add_term(z_out.clone(), BasePoly::constant(-1));
    carrier_out.add_term(c_out_lo.clone(), b.neg());
    carrier_out.add_term(c_out_hi.clone(), b2.neg());

    // decoded per-pass step: B*C_{k+1} + z'_k - C_k - z_k - P_k = 0.
    let mut step = LinearEquation::zero();
    step.add_term(c_out_lo, b.clone());
    step.add_term(c_out_hi, b2.clone());
    step.add_term(z_out.clone(), BasePoly::constant(1));
    step.add_term(Quantity::value(CARRIED_IN_LOW), BasePoly::constant(-1));
    step.add_term(Quantity::value(CARRIED_IN_HIGH), b.neg());
    step.add_term(z_in.clone(), BasePoly::constant(-1));
    step.add_term(contribution.clone(), BasePoly::constant(-1));

    // decoded inner summary relabelled:
    // C3@N = C3@0 + P_k, C3 = low + B*high + B^2*top.
    let mut inner_summary = LinearEquation::zero();
    inner_summary.add_term(s_low, BasePoly::constant(1));
    inner_summary.add_term(s_high, b.clone());
    inner_summary.add_term(s_top, b2.clone());
    inner_summary.add_term(Quantity::value(CARRIED_IN_LOW), BasePoly::constant(-1));
    inner_summary.add_term(Quantity::value(CARRIED_IN_HIGH), b.neg());
    inner_summary.add_term(Quantity::value(TOP_IN), b2.neg());
    inner_summary.add_term(contribution.clone(), BasePoly::constant(-1));

    // (1) Z_k = B^k*z_k + R.
    let mut remainder_in = LinearEquation::zero();
    remainder_in.add_term(z_k, BasePoly::constant(1));
    remainder_in.add_term(weighted(&z_in, &outer_index), BasePoly::constant(-1));
    remainder_in.add_term(r.clone(), BasePoly::constant(-1));

    // (4) Z_{k+1} = B^k*z'_k + R.
    let mut remainder_out = LinearEquation::zero();
    remainder_out.add_term(z_next, BasePoly::constant(1));
    remainder_out.add_term(weighted(&z_out, &outer_index), BasePoly::constant(-1));
    remainder_out.add_term(r, BasePoly::constant(-1));

    // (5) S_{k+1} = S_k + B^k*P_k.
    let mut weighted_rec = LinearEquation::zero();
    weighted_rec.add_term(s_next, BasePoly::constant(1));
    weighted_rec.add_term(s_k, BasePoly::constant(-1));
    weighted_rec.add_term(
        weighted(&contribution, &outer_index),
        BasePoly::constant(-1),
    );

    Some(MaddRelations {
        accumulator,
        carried: outer.certificate.carried.clone(),
        carry_pair,
        store_base,
        outer_index,
        inner_extent,
        contribution,
        remainder_in,
        carrier_in,
        carrier_out,
        remainder_out,
        weighted: weighted_rec,
        step,
        inner_summary,
        decoded_step: outer.transition.clone(),
        decoded_inner: inner.relation.clone(),
    })
}

/// The admissible correction basis, built from the quantities actually available
/// on the decoded `madd` transition: the accumulator words, the carried entry,
/// the destination limb before and after the store, the partial sum, and the
/// memory-array quantity.  The remainder `R` is deliberately **not** supplied:
/// it is the direction the solver must account for.
fn decoded_basis(relations: &MaddRelations) -> AdmissibleBasis {
    let z_in = Quantity::value(format!(
        "{}[{}]",
        relations.store_base, relations.outer_index
    ));
    let z_out = Quantity::value(format!(
        "{}[{}]'",
        relations.store_base, relations.outer_index
    ));
    let mut elements = Vec::new();
    for (index, word) in relations.accumulator.iter().enumerate() {
        elements.push(BasisElement::semantic(
            format!("accumulator word {}", index + 1),
            single(word.clone()),
        ));
    }
    elements.push(BasisElement::semantic(
        "carried entry low",
        single(Quantity::value(CARRIED_IN_LOW)),
    ));
    elements.push(BasisElement::semantic(
        "carried entry high",
        single(Quantity::value(CARRIED_IN_HIGH)),
    ));
    elements.push(BasisElement::semantic(
        "destination limb (old)",
        single(z_in),
    ));
    elements.push(BasisElement::semantic(
        "destination limb (new)",
        single(z_out),
    ));
    elements.push(BasisElement::semantic(
        "partial sum",
        single(relations.contribution.clone()),
    ));
    elements.push(BasisElement::semantic(
        "memory-array quantity",
        single(Quantity::value("Z_k")),
    ));
    AdmissibleBasis::new(elements)
}

/// Run the inverse telescoper on the real decoded `madd` transitions.
///
/// The transition handed to the telescoper is the decoded inner summary (its
/// low accumulator word is the unit output, so the fact set is admissible); its
/// defect reduction is inert for the unversioned discovery targets, which
/// isolates the decomposition solve.
pub fn discover_madd_remainder(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Option<MaddRemainderDiscovery> {
    let relations = decoded_madd_relations(outer, inner)?;
    let transition = SemanticTransition::new(
        relations.decoded_inner.clone(),
        vec![Quantity::value(format!(
            "{}@{}",
            relations.carry_pair[0], relations.inner_extent
        ))],
    )
    .ok()?;
    let basis = decoded_basis(&relations);
    let tool = ExactInverseTelescoper::new();

    // Per-pass intermediate decomposition: (3) from (2) and the decoded step.
    let per_pass_target = ArithmeticRelation::new(
        relations.carrier_out.clone(),
        vec![
            LocalEquation::new("A = C_k + z_k + P_k", relations.carrier_in.clone()),
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
        ],
    );
    let per_pass = tool.discover(&transition, &per_pass_target, &basis, budget);

    // The remainder split: (1) from the decoded step and the inner summary.
    let remainder_target = ArithmeticRelation::new(
        relations.remainder_in.clone(),
        vec![
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
            LocalEquation::new("decoded inner summary", relations.inner_summary.clone()),
        ],
    );
    let remainder = tool.discover(&transition, &remainder_target, &basis, budget);

    // The weighted recurrence: (5), definitional, probed for completeness.
    let weighted_target = ArithmeticRelation::new(
        relations.weighted.clone(),
        vec![
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
            LocalEquation::new("decoded inner summary", relations.inner_summary.clone()),
        ],
    );
    let weighted = tool.discover(&transition, &weighted_target, &basis, budget);

    Some(MaddRemainderDiscovery {
        basis_labels: basis
            .elements()
            .iter()
            .map(|element| element.label.clone())
            .collect(),
        relations,
        per_pass,
        remainder,
        weighted,
    })
}

/// The canonical remainder complement `Σ_{j<len_p, j≠i} B^j·z_j`, constructed
/// from the decoded plan (array base, body index, length, state).
///
/// This is the fallback the emitter uses when the solver obstructs the
/// remainder split.  It is built here — from decoded quantities — rather than
/// written as a literal on the `emit` path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemainderGhost {
    expression: String,
}

impl RemainderGhost {
    pub fn from_decoded(
        result: &str,
        body_index: &str,
        len_p: &str,
        state: &str,
    ) -> RemainderGhost {
        RemainderGhost {
            expression: format!(
                "nsum ({{j:num | j < {len_p}}} DELETE {body_index}) (\\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word {result}) (word (8 * j)))) ({state}:armstate)))"
            ),
        }
    }

    pub fn expression(&self) -> &str {
        &self.expression
    }
}

/// The full HOL `Rghost` abbreviation the emitter splices into the exit step.
pub fn remainder_abbreviation(ghost: &RemainderGhost) -> String {
    format!("TRY (ABBREV_TAC `Rghost = {}`) THEN ", ghost.expression())
}
