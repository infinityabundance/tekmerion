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

use std::collections::BTreeMap;

use super::certification::CertificationLevel;
use super::defect::{CertifiedFact, CertifiedFactSet, FactOrigin, SemanticTransition};
use super::eliminate::OuterComposition;
use super::expr::{Base, BasePoly, LinearEquation, Monomial, Quantity, SymbolicWeight, ValueTerm};
use super::ghost::{
    DiscoveryConfig, ExponentialGhost, FrameDifference, FrameDiscoveryResult, FrameSystem,
};
use super::inverse::{
    AdmissibleBasis, ArithmeticRelation, BasisElement, DiscoveryOutcome, ExactInverseTelescoper,
    IntermediateRelation, InverseTelescoper, Justification, LocalEquation, SearchBudget,
    BIGNUM_FROM_MEMORY_POINTWISE_FRAME_LEMMA, NSUM_APPEND_ONE_LEMMA,
};
use super::partition::{is_deleted_sum, is_weighted_atom, MemoryPartition};
use super::sum::{BoundDirection, Summation};

/// The discovery layer's symbols for the accumulated carried pair.
const CARRIED_IN_LOW: &str = "carried_in_low";
const CARRIED_IN_HIGH: &str = "carried_in_high";
const CARRIED_OUT_LOW: &str = "carried_out_low";
const CARRIED_OUT_HIGH: &str = "carried_out_high";
const ACCUMULATED_LOW: &str = "carried_sum_low";
const ACCUMULATED_HIGH: &str = "carried_sum_high";
const ACCUMULATED_TOP: &str = "carried_sum_top";
const TOP_IN: &str = "top_in";

/// How a constructed relation was obtained (T11.40.5.1).
///
/// A derived relation is not trusted because it exists; it is trusted because a
/// checked substitution from the decoded originals reproduces it.  When that
/// substitution does **not** reproduce it exactly, the outcome is recorded as
/// [`Derivation::Unchecked`] (the inputs were understood but did not match) or
/// [`Derivation::Unsupported`] (the inputs did not determine the construction).
/// Neither is silently promoted to [`Derivation::Discovered`].
///
/// T11.65.3: [`Derivation::Replayed`] is the exact Rust replay with **no** kernel
/// verdict.  It sits below [`Derivation::Discovered`]: it is evidence that a
/// checker replayed the relation, not that the kernel accepted the statement as
/// an instance of a committed theorem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Derivation {
    /// Constructed from a checked substitution of the decoded originals **and**
    /// bound to a kernel theorem whose statement covers the relation.
    Discovered,
    /// An exact Rust replay with no kernel witness (T11.65.3).  It is not a
    /// certified discovery.
    Replayed,
    /// Built from a decoded plan without a checked derivation (a fallback).
    Fallback,
    /// The relabelling was applied but did not reproduce the constructed relation.
    Unchecked(String),
    /// The inputs do not determine the construction at all.
    Unsupported(String),
}

impl Derivation {
    /// The **algebraic** certification level this construction provenance earns
    /// (T11.60.7.1, T11.61.1.2).
    ///
    /// [`Derivation::Discovered`] records a checked substitution that was also
    /// bound to a kernel theorem, so it is a
    /// [`CertificationLevel::CertifiedDerivation`].  [`Derivation::Replayed`]
    /// records the same exact replay without the kernel verdict, so it is the
    /// lower [`CertificationLevel::ReplayedDerivation`].  A fallback, an
    /// unchecked relabelling or an unsupported input remains a
    /// [`CertificationLevel::DerivedCandidate`].  The level is recorded *next
    /// to* the provenance; it never rewrites it.
    ///
    /// This is the algebraic dimension only: a checked algebraic substitution is
    /// not a machine-code correctness theorem, so it does not count as an
    /// accepted proof.
    pub fn certification_level(&self) -> CertificationLevel {
        match self {
            Derivation::Discovered => CertificationLevel::CertifiedDerivation,
            Derivation::Replayed => CertificationLevel::ReplayedDerivation,
            Derivation::Fallback | Derivation::Unchecked(_) | Derivation::Unsupported(_) => {
                CertificationLevel::DerivedCandidate
            }
        }
    }
}

/// The receipt that accompanies a [`MaddRelations`] construction.
///
/// `relabelling` is the recorded map `decoded atom -> discovery atom`.  The
/// three `*_check` fields are the actual results of applying it: they are
/// computed, not asserted.  `carrier_combination` names the coefficients of the
/// exact linear combination checked for `carrier_check`.
///
/// [`DerivationRecord::check`] is public so a caller (or a test) can replay the
/// same substitution on a synthetic pair of originals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivationRecord {
    /// Decoded atom -> discovery atom.
    pub relabelling: Vec<(String, String)>,
    /// `relabel(decoded_step) == step`.
    pub step_check: Result<(), String>,
    /// `relabel(decoded_inner) == inner_summary`.
    pub inner_check: Result<(), String>,
    /// `carrier_in - carrier_out - step = 0`.
    pub carrier_check: Result<(), String>,
    /// The `(relation, coefficient)` pairs of the carrier combination checked.
    pub carrier_combination: Vec<(String, i64)>,
    /// The overall construction class, derived from the three checks.
    pub construction: Derivation,
    /// How far that construction is certified (T11.60.7.1, T11.61.1.2).
    /// Recorded next to `construction`: `Discovered` is an algebraic certified
    /// derivation, everything else is a derived candidate.  Existing provenance
    /// is never reclassified, and an algebraic level is not an accepted proof.
    pub certification: CertificationLevel,
}

impl DerivationRecord {
    /// Record the checks that relate the decoded originals to the constructed
    /// relations.
    ///
    /// * `decoded_step`/`step` -- the per-pass transition;
    /// * `decoded_inner`/`inner_summary` -- the summed inner relation;
    /// * `carrier_in`/`carrier_out` -- relations (2)/(3), checked against
    ///   `carrier_in - carrier_out - step = 0` (the identity the code uses, not
    ///   an assumed one).
    ///
    /// Every check is recorded even when it fails, so a negative result is
    /// visible rather than swallowed.
    #[allow(clippy::too_many_arguments)]
    pub fn check(
        decoded_step: &LinearEquation,
        step: &LinearEquation,
        decoded_inner: &LinearEquation,
        inner_summary: &LinearEquation,
        carrier_in: &LinearEquation,
        carrier_out: &LinearEquation,
        relabelling: Vec<(String, String)>,
    ) -> DerivationRecord {
        let relabelled_step = relabel_relation(decoded_step, &relabelling);
        let step_check = check_equal("step", &relabelled_step, step);

        let relabelled_inner = relabel_relation(decoded_inner, &relabelling);
        let inner_check = check_equal("inner", &relabelled_inner, inner_summary);

        // carrier_in - carrier_out - step == 0.  This is the identity the
        // construction uses: subtracting (3) from (2) recovers the decoded step.
        let carrier_combination = vec![
            ("carrier_in".to_string(), 1),
            ("carrier_out".to_string(), -1),
            ("step".to_string(), -1),
        ];
        let mut carrier_residual = carrier_in.clone();
        carrier_residual = carrier_residual.add(&carrier_out.scale(&BasePoly::constant(-1)));
        carrier_residual = carrier_residual.add(&step.scale(&BasePoly::constant(-1)));
        let carrier_check = if carrier_residual.is_zero() {
            Ok(())
        } else {
            Err(format!(
                "carrier_in - carrier_out - step = {} (must be 0)",
                render_relation(&carrier_residual, &[])
            ))
        };

        let construction = if step_check.is_ok() && inner_check.is_ok() && carrier_check.is_ok() {
            Derivation::Discovered
        } else {
            let mut reasons = Vec::new();
            if let Err(reason) = &step_check {
                reasons.push(format!("step: {reason}"));
            }
            if let Err(reason) = &inner_check {
                reasons.push(format!("inner: {reason}"));
            }
            if let Err(reason) = &carrier_check {
                reasons.push(format!("carrier: {reason}"));
            }
            Derivation::Unchecked(reasons.join("; "))
        };

        DerivationRecord {
            relabelling,
            step_check,
            inner_check,
            carrier_check,
            carrier_combination,
            certification: construction.certification_level(),
            construction,
        }
    }
}

fn check_equal(
    label: &str,
    relabelled: &LinearEquation,
    constructed: &LinearEquation,
) -> Result<(), String> {
    if relabelled.same_as(constructed) {
        Ok(())
    } else {
        Err(format!(
            "{label}: relabelled decoded original is {} but the constructed relation is {}",
            render_relation(relabelled, &[]),
            render_relation(constructed, &[])
        ))
    }
}

/// Apply a `decoded atom -> discovery atom` relabelling to a relation.
///
/// Only named values and memory elements are relabelled.  A typed summand
/// (`PartialSum`/`WeightedPartialSum`) keeps its structure, so the substitution
/// cannot silently coerce a typed atom into a bare name and thereby manufacture
/// an equality.
pub fn relabel_relation(
    relation: &LinearEquation,
    relabelling: &[(String, String)],
) -> LinearEquation {
    let map: BTreeMap<&str, &str> = relabelling
        .iter()
        .map(|(from, to)| (from.as_str(), to.as_str()))
        .collect();
    let mut out = LinearEquation::zero();
    for (monomial, coefficient) in relation.terms() {
        let factors: Vec<Quantity> = monomial
            .factors()
            .iter()
            .map(|quantity| relabel_quantity(quantity, &map))
            .collect();
        out.add_monomial(Monomial::from_factors(factors), coefficient.clone());
    }
    out
}

fn relabel_quantity(quantity: &Quantity, map: &BTreeMap<&str, &str>) -> Quantity {
    let key = match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Some(name.clone()),
        Quantity::Value(ValueTerm::MemoryElement {
            array,
            index,
            fresh,
        }) => Some(format!(
            "{array}[{}]{}",
            index.as_str(),
            if *fresh { "'" } else { "" }
        )),
        _ => None,
    };
    match key.and_then(|key| map.get(key.as_str()).copied()) {
        Some(target) => Quantity::value(target.to_string()),
        None => quantity.clone(),
    }
}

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
    /// The destination length (`P`), the bound of the whole-array sum.
    pub array_extent: String,
    /// The inner extent (`N`).
    pub inner_extent: String,
    /// The memory-sum partition of the destination array at the outer index.
    pub partition: MemoryPartition,
    /// The inner contribution atom `P_k`.
    pub contribution: Quantity,
    /// The pre-store decode `Z_k = Σ_{j<P} B^j*z_j`.
    pub decode_in: LinearEquation,
    /// The post-store decode `Z_{k+1} = Σ_{j<P} B^j*z'_j`.
    pub decode_out: LinearEquation,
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
    /// The checked substitution that relates the decoded originals to the
    /// constructed relations above (T11.40.5.1).
    pub derivation: DerivationRecord,
}

impl MaddRelations {
    /// The five relations as labelled local equations, in order (1)–(5).
    ///
    /// (1)/(4) are definitional partitions of the destination array; (2)/(3) are
    /// derived from the decoded step; (5) is the partial-sum extension, the append
    /// law `NSUM_APPEND_ONE`.  Every fact names its justification.
    pub fn locals(&self) -> Vec<LocalEquation> {
        vec![
            LocalEquation::definitional(
                "Z_k = B^k*z_k + R",
                self.remainder_in.clone(),
                self.partition.definitional_expansion(),
            ),
            LocalEquation::new("A = C_k + z_k + P_k", self.carrier_in.clone()),
            LocalEquation::new("A = z'_k + B*C_{k+1}", self.carrier_out.clone()),
            LocalEquation::kernel_lemma(
                "Z_{k+1} = B^k*z'_k + R",
                self.remainder_out.clone(),
                BIGNUM_FROM_MEMORY_POINTWISE_FRAME_LEMMA,
            ),
            LocalEquation::kernel_lemma(
                "S_{k+1} = S_k + B^k*P_k",
                self.weighted.clone(),
                NSUM_APPEND_ONE_LEMMA,
            ),
        ]
    }

    /// The discovered split `Z = B^i*z_i + R` at the given state (`fresh` false
    /// is the pre-store array, true the post-store array).
    pub fn remainder_split(&self, fresh: bool) -> RemainderSplit {
        let term = self.partition.term(fresh);
        let complement = self.partition.complement(false);
        let whole = if fresh {
            self.partition.whole(true)
        } else {
            Quantity::value("Z_k")
        };
        let relation = if fresh {
            self.remainder_out.clone()
        } else {
            self.remainder_in.clone()
        };
        RemainderSplit {
            exponent: self.outer_index.clone(),
            array: self.store_base.clone(),
            bound: self.array_extent.clone(),
            deleted: self.outer_index.clone(),
            whole,
            term,
            complement,
            relation,
        }
    }
}

/// The result of the discovery run: the three probes plus the inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaddRemainderDiscovery {
    pub relations: MaddRelations,
    /// Relation (3) derived from relation (2) and the decoded step.
    pub per_pass: DiscoveryOutcome,
    /// Relation (1), the pre-store remainder split.
    pub remainder: DiscoveryOutcome,
    /// Relation (4), the post-store remainder split.
    pub remainder_out: DiscoveryOutcome,
    /// Relation (5), the weighted recurrence.
    pub weighted: DiscoveryOutcome,
    /// The frame correction `I = Z + W*C - S` from the residual-monomial
    /// generators (T11.39.5).  `None` when the decoded chain has no symbolic
    /// weighted direction to trigger the ghost from.
    pub correction: Option<FrameDiscoveryResult>,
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

    /// The discovered pre-store remainder split (relation (1)), or `None` when
    /// the split is obstructed.  This is what the emitter prefers over the
    /// canonical complement: a `Some` value means the engine *derived* the split
    /// from the admitted memory-sum partition, not that a fallback fired.
    pub fn remainder_term(&self) -> Option<RemainderSplit> {
        match &self.remainder {
            DiscoveryOutcome::Candidate { .. } => Some(self.relations.remainder_split(false)),
            _ => None,
        }
    }

    /// The discovered post-store remainder split (relation (4)), or `None`.
    pub fn remainder_out_term(&self) -> Option<RemainderSplit> {
        match &self.remainder_out {
            DiscoveryOutcome::Candidate { .. } => Some(self.relations.remainder_split(true)),
            _ => None,
        }
    }

    /// A rendered diagnosis of the first obstructed probe, for the receipt.
    pub fn obstruction_summary(&self) -> Option<String> {
        for (label, outcome) in [
            ("Z_k = B^k*z_k + R", &self.remainder),
            ("Z_{k+1} = B^k*z'_k + R", &self.remainder_out),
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

/// A discovered remainder split `Z = B^i*z_i + R`, exposed for emission.
///
/// It records the symbolic weight, the array/index/bound of the partition, and
/// the three structural atoms.  The emitter instantiates the discovered
/// complement formula with the decoded plan's concrete names; the *decision* to
/// emit a complement comes from the derivation, not from a fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemainderSplit {
    /// The symbolic exponent `i` (the outer pass counter).
    pub exponent: String,
    /// The destination array base register.
    pub array: String,
    /// The bound of the whole-array sum.
    pub bound: String,
    /// The deleted index (the stored limb's index).
    pub deleted: String,
    /// The whole-array quantity `Z`.
    pub whole: Quantity,
    /// The positional term `B^i*z_i`.
    pub term: Quantity,
    /// The complement `R`.
    pub complement: Quantity,
    /// The relation `Z − B^i*z_i − R = 0`.
    pub relation: LinearEquation,
}

impl RemainderSplit {
    /// The rendered relation, for the receipt.
    pub fn rendered(&self) -> String {
        render_relation(&self.relation, &[])
    }

    /// Whether the split has the expected memory-partition shape: a symbolic
    /// weighted term and a deleted positional complement.
    pub fn is_memory_partition(&self) -> bool {
        let weighted = matches!(&self.term, Quantity::Value(ValueTerm::WeightedAtom { .. }));
        let complement = matches!(&self.complement, Quantity::Value(term) if is_deleted_sum(term));
        weighted && complement
    }

    /// Whether this is genuinely a weighted atom (the symbolic exponent is not a
    /// `Z[B]` coefficient).
    pub fn term_is_weighted_atom(&self) -> bool {
        match &self.term {
            Quantity::Value(term) => is_weighted_atom(term),
            _ => false,
        }
    }
}

/// Render a relation over `order`, or over its own support when `order` is
/// empty (so a discovered form is never reduced to an empty string).
pub fn render_relation(relation: &LinearEquation, order: &[Quantity]) -> String {
    if order.is_empty() {
        let own: Vec<Monomial> = relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect();
        relation.render_monomials_with(Base::Symbol, &own)
    } else {
        relation.render_with(Base::Symbol, order)
    }
}

fn single(quantity: Quantity) -> LinearEquation {
    let mut equation = LinearEquation::zero();
    equation.add_term(quantity, BasePoly::constant(1));
    equation
}

/// The inner contribution atom `P_k`: the summed product the outer step adds.
fn inner_contribution(inner: &Summation) -> Option<Quantity> {
    inner
        .relation
        .quantity_terms()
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
    let array_extent = contract.outer.extent.clone();
    let inner_extent = inner.bound.extent.clone();
    let partition = MemoryPartition::new(&store_base, &array_extent, &outer_index);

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

    // The positional term `B^k*z_k` and the untouched complement `R`; `B^k` is a
    // first-class symbolic weight, not a `Z[B]` coefficient (T11.38.4).
    let (term_in, complement) = partition.factor(false);
    let (term_out, _) = partition.factor(true);

    // (1) Z_k = B^k*z_k + R.
    let mut remainder_in = LinearEquation::zero();
    remainder_in.add_term(z_k.clone(), BasePoly::constant(1));
    remainder_in.add_term(term_in, BasePoly::constant(-1));
    remainder_in.add_term(complement.clone(), BasePoly::constant(-1));

    // (4) Z_{k+1} = B^k*z'_k + R.
    let mut remainder_out = LinearEquation::zero();
    remainder_out.add_term(z_next.clone(), BasePoly::constant(1));
    remainder_out.add_term(term_out, BasePoly::constant(-1));
    remainder_out.add_term(complement, BasePoly::constant(-1));

    // Decoding facts: `Z_k` / `Z_{k+1}` are the positional whole-array sums.
    let mut decode_in = LinearEquation::zero();
    decode_in.add_term(z_k, BasePoly::constant(1));
    decode_in.add_term(partition.whole(false), BasePoly::constant(-1));

    let mut decode_out = LinearEquation::zero();
    decode_out.add_term(z_next, BasePoly::constant(1));
    decode_out.add_term(partition.whole(true), BasePoly::constant(-1));

    // (5) S_{k+1} = S_k + B^k*P_k, with `B^k*P_k` a symbolic weighted atom.
    let mut weighted_rec = LinearEquation::zero();
    weighted_rec.add_term(s_next, BasePoly::constant(1));
    weighted_rec.add_term(s_k, BasePoly::constant(-1));
    weighted_rec.add_term(
        contribution
            .clone()
            .weighted(SymbolicWeight::symbolic(&outer_index)),
        BasePoly::constant(-1),
    );

    // The recorded relabelling `decoded atom -> discovery atom`.  It is applied
    // below, not merely printed: `DerivationRecord::check` substitutes into the
    // decoded originals and compares the result with the constructed relations.
    let outer_counter_lower = contract.outer.counter.to_ascii_lowercase();
    let mut relabelling: Vec<(String, String)> = vec![
        (format!("{}@0", carry_pair[0]), CARRIED_IN_LOW.to_string()),
        (format!("{}@0", carry_pair[1]), CARRIED_IN_HIGH.to_string()),
        (format!("{}@1", carry_pair[0]), CARRIED_OUT_LOW.to_string()),
        (format!("{}@1", carry_pair[1]), CARRIED_OUT_HIGH.to_string()),
        (
            format!("{}@{}", carry_pair[0], inner_extent),
            ACCUMULATED_LOW.to_string(),
        ),
        (
            format!("{}@{}", carry_pair[1], inner_extent),
            ACCUMULATED_HIGH.to_string(),
        ),
        (
            format!("{store_base}[{outer_counter_lower}]"),
            format!("{store_base}[{outer_index}]"),
        ),
        (
            format!("{store_base}[{outer_counter_lower}]'"),
            format!("{store_base}[{outer_index}]'"),
        ),
    ];
    if let Some(top) = contract.accumulator.get(2) {
        relabelling.push((format!("{top}@0"), TOP_IN.to_string()));
        relabelling.push((format!("{top}@{inner_extent}"), ACCUMULATED_TOP.to_string()));
    }
    let derivation = DerivationRecord::check(
        &outer.transition,
        &step,
        &inner.relation,
        &inner_summary,
        &carrier_in,
        &carrier_out,
        relabelling,
    );

    Some(MaddRelations {
        accumulator,
        carried: outer.certificate.carried.clone(),
        carry_pair,
        store_base,
        outer_index,
        array_extent,
        inner_extent,
        partition,
        contribution,
        decode_in,
        decode_out,
        remainder_in,
        carrier_in,
        carrier_out,
        remainder_out,
        weighted: weighted_rec,
        step,
        inner_summary,
        decoded_step: outer.transition.clone(),
        decoded_inner: inner.relation.clone(),
        derivation,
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
    discover_madd_remainder_with(outer, inner, budget, DiscoveryConfig::full())
}

/// The modern remainder discovery under an explicit [`DiscoveryConfig`].
///
/// The per-pass, remainder, post-store and weighted probes run exactly as in
/// [`discover_madd_remainder`]; the remainder splits are decompositions over the
/// admitted partition/decode facts, so they do not consume the ghost or the
/// monomial keys.  `config` is threaded to the frame correction, where the
/// exponential ghost and the monomial-key degree are the two levers.  The
/// default [`discover_madd_remainder`] is exactly this at
/// [`DiscoveryConfig::full`], so its behaviour is unchanged.
pub fn discover_madd_remainder_with(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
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

    // The remainder split (1): the pre-store partition and the memory decode are
    // *justified basis facts* (definitional expansions of the finite `nsum`), not
    // transition facts.  The decoded step and inner summary are kept as locals so
    // the run records that they contribute nothing to the split (it is not an
    // arithmetic identity).
    let remainder_target = ArithmeticRelation::new(
        relations.remainder_in.clone(),
        vec![
            LocalEquation::definitional(
                "pre-store partition: Z_k = B^k*z_k + R",
                relations.partition.identity(false),
                relations.partition.definitional_expansion(),
            ),
            LocalEquation::definitional(
                "pre-store decode: Z_k = Σ B^j*z_j",
                relations.decode_in.clone(),
                format!(
                    "Z_k := Σ_{{j<{}}} B^j·{}[j] (definition of the decoded whole-array quantity)",
                    relations.array_extent, relations.store_base
                ),
            ),
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
            LocalEquation::new("decoded inner summary", relations.inner_summary.clone()),
        ],
    );
    let remainder = tool.discover(&transition, &remainder_target, &basis, budget);

    // The post-store split (4): the store-frame partition (new i-th limb, old
    // complement) plus the post-store decode.  The store frame needs the
    // pointwise update fact (a store touches only the addressed limb); the
    // decode is definitional.
    let remainder_out_target = ArithmeticRelation::new(
        relations.remainder_out.clone(),
        vec![
            LocalEquation::kernel_lemma(
                "store-frame partition: Z_{k+1} = B^k*z'_k + R",
                relations.partition.store_frame(),
                BIGNUM_FROM_MEMORY_POINTWISE_FRAME_LEMMA,
            ),
            LocalEquation::definitional(
                "post-store decode: Z_{k+1} = Σ B^j*z'_j",
                relations.decode_out.clone(),
                format!(
                    "Z_{{k+1}} := Σ_{{j<{}}} B^j·{}[j]' (definition of the decoded whole-array quantity)",
                    relations.array_extent, relations.store_base
                ),
            ),
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
            LocalEquation::new("decoded inner summary", relations.inner_summary.clone()),
        ],
    );
    let remainder_out = tool.discover(&transition, &remainder_out_target, &basis, budget);

    // The weighted recurrence (5): the partial-sum extension
    // `S_{k+1} = S_k + B^k*P_k`, which is the append law `NSUM_APPEND_ONE`
    // applied to the running weighted sum `S_i = Σ_{j<i} B^j P_j`.  It is a
    // justified kernel-lemma fact, not a consequence of the per-pass step.
    let weighted_target = ArithmeticRelation::new(
        relations.weighted.clone(),
        vec![
            LocalEquation::kernel_lemma(
                "partial-sum extension: S_{k+1} = S_k + B^k*P_k",
                relations.weighted.clone(),
                NSUM_APPEND_ONE_LEMMA,
            ),
            LocalEquation::new("decoded per-pass step", relations.step.clone()),
            LocalEquation::new("decoded inner summary", relations.inner_summary.clone()),
        ],
    );
    let weighted = tool.discover(&transition, &weighted_target, &basis, budget);

    // T11.39.5: the frame run.  The ghost is triggered from the obstruction
    // direction (`2 EXP (64 * x9) * x1[x9]`), the frame is the difference
    // `Z' = Z + W*z_new - W*z_old`, and the correction generators are read off
    // the residual monomials.
    let correction = discover_madd_correction_with(outer, inner, budget, config);

    Some(MaddRemainderDiscovery {
        basis_labels: basis
            .elements()
            .iter()
            .map(|element| element.label.clone())
            .collect(),
        relations,
        per_pass,
        remainder,
        remainder_out,
        weighted,
        correction,
    })
}

/// The frame system built from the real decoded `madd` chain: ghost step, frame
/// difference, weighted recurrence, and the per-pass step, with the pre -> post
/// atom map the telescoper versions against.
///
/// The ghost is triggered from the **obstruction direction** — the symbolic
/// weighted atom in the remainder relation `Z_k = B^k*z_k + R` — and its step is
/// the decoded outer-counter direction (a certified unit update), not a `madd`
/// literal.  Returns `None` when no symbolic weighted direction exists.
///
/// A downward outer loop is refused explicitly: its ghost step is now admitted
/// in the reciprocal orientation, but this constructor's frame (`S' - S - W*P`,
/// `B*C_{k+1} - C_k`) is up-oriented, so building it for `Down` would be wrong.
/// The refusal is frame-level, not the old representational rejection.
pub fn madd_frame(
    outer: &OuterComposition,
    inner: &Summation,
) -> Option<(FrameSystem, LinearEquation)> {
    // The reciprocal ghost (c = -1) is now available, but the rest of this
    // constructor builds an UP-oriented division frame (`S' - S - W*P`,
    // `B*C_{k+1} - C_k`), which is wrong for a downward loop.  Refuse rather
    // than silently emit an up-oriented frame: the reciprocal division frame is
    // a separate constructor (T11.46.5.2 follow-up).
    if matches!(
        outer.certificate.contract.outer.direction,
        BoundDirection::Down
    ) {
        return None;
    }
    let relations = decoded_madd_relations(outer, inner)?;
    let step = match outer.certificate.contract.outer.direction {
        BoundDirection::Up => 1i64,
        BoundDirection::Down => -1i64,
    };
    let direction =
        relations
            .remainder_in
            .terms()
            .iter()
            .find_map(|(monomial, _)| match monomial.as_quantity() {
                Some(Quantity::Value(ValueTerm::WeightedAtom { .. })) => Some(monomial.clone()),
                _ => None,
            })?;
    let ghost = ExponentialGhost::from_obstruction(&direction, step)?;

    let z_in = Quantity::value(format!(
        "{}[{}]",
        relations.store_base, relations.outer_index
    ));
    let z_out = Quantity::value(format!(
        "{}[{}]'",
        relations.store_base, relations.outer_index
    ));
    let z = Quantity::value("Z_k");
    let z_next = Quantity::value("Z_{k+1}");
    let s = Quantity::value("S_k");
    let s_next = Quantity::value("S_{k+1}");
    let c = Quantity::value("C_k");
    let c_next = Quantity::value("C_{k+1}");
    let p = relations.contribution.clone();
    let w = ghost.quantity();
    let w_next = ghost.next_quantity();

    let frame = FrameDifference {
        whole: z.clone(),
        whole_next: z_next.clone(),
        weight: w.clone(),
        fresh: z_out.clone(),
        old: z_in.clone(),
    };

    // (5-difference) S' - S - W*P = 0.
    let mut recurrence = LinearEquation::zero();
    recurrence.add_term(s_next.clone(), BasePoly::constant(1));
    recurrence.add_term(s.clone(), BasePoly::constant(-1));
    recurrence.add_monomial(Monomial::product(&w, &p), BasePoly::constant(-1));

    // The per-pass step, relabelled to the carried-entry atoms C_k, C_{k+1}:
    // zn + B*C_{k+1} - C_k - zo - P = 0.
    let b = BasePoly::base_pow(1);
    let mut per_pass = LinearEquation::zero();
    per_pass.add_term(z_out.clone(), BasePoly::constant(1));
    per_pass.add_term(c_next.clone(), b);
    per_pass.add_term(c.clone(), BasePoly::constant(-1));
    per_pass.add_term(z_in.clone(), BasePoly::constant(-1));
    per_pass.add_term(p, BasePoly::constant(-1));

    let facts = vec![
        CertifiedFact {
            origin: FactOrigin::Derived,
            relation: ghost.step_relation(),
            defines: Some(w_next.clone()),
        },
        CertifiedFact {
            origin: FactOrigin::Derived,
            relation: frame.relation(),
            defines: Some(z_next.clone()),
        },
        CertifiedFact {
            origin: FactOrigin::Derived,
            relation: recurrence,
            defines: Some(s_next.clone()),
        },
        CertifiedFact {
            origin: FactOrigin::Derived,
            relation: per_pass,
            defines: Some(z_out.clone()),
        },
    ];
    let facts = CertifiedFactSet::new(facts).ok()?;

    let mut versions = std::collections::BTreeMap::new();
    versions.insert(z.clone(), z_next);
    versions.insert(s.clone(), s_next);
    versions.insert(w.clone(), w_next);
    versions.insert(c.clone(), c_next);

    let system = FrameSystem {
        versions,
        facts,
        ghost,
    };
    let mut target = LinearEquation::zero();
    target.add_term(z, BasePoly::constant(1));
    target.add_term(s, BasePoly::constant(-1));
    Some((system, target))
}

/// Run the frame discovery on the real decoded `madd` chain: naive `F = Z - S`,
/// residual `D_T F`, generators from the residual monomials, correction `G`,
/// invariant `I = F - G`, and the certificate `D_T I = W*(per-pass)`.
pub fn discover_madd_correction(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
) -> Option<FrameDiscoveryResult> {
    discover_madd_correction_with(outer, inner, budget, DiscoveryConfig::full())
}

/// The frame correction under an explicit [`DiscoveryConfig`].
///
/// [`discover_madd_correction`] is exactly this at [`DiscoveryConfig::full`], so
/// its behaviour is unchanged.  The frame is built from the same decoded
/// relations; `config` only selects the levers the solver may use.
pub fn discover_madd_correction_with(
    outer: &OuterComposition,
    inner: &Summation,
    budget: &SearchBudget,
    config: DiscoveryConfig,
) -> Option<FrameDiscoveryResult> {
    let (system, target) = madd_frame(outer, inner)?;
    Some(system.discover_with(&target, budget, config))
}

/// The canonical remainder complement `Σ_{j<len_p, j≠i} B^j·z_j`, constructed
/// from the decoded plan (array base, body index, length, state).
///
/// [`RemainderGhost::from_decoded`] is the fallback the emitter uses **only when
/// the solver obstructs the remainder split**.  [`RemainderGhost::from_discovered`]
/// is the derivation path: it instantiates the complement formula the telescope
/// *discovered* from the admitted memory-sum partition, with the decoded plan's
/// concrete names.  Both produce the same text on the `madd` chain, because the
/// discovered complement coincides with the canonical one — but the decision to
/// emit a complement comes from the derivation, not from the fallback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemainderGhost {
    expression: String,
    /// Whether the complement was derived (not a fallback).
    derived: bool,
}

impl RemainderGhost {
    pub fn from_decoded(
        result: &str,
        body_index: &str,
        len_p: &str,
        state: &str,
    ) -> RemainderGhost {
        Self::from_decoded_in_state(result, body_index, len_p, state, "armstate")
    }

    /// XCII.338: the architecture-parametric fallback.  `state_type` is the HOL
    /// state type the read is stated over (`armstate`/`x86state`).
    pub fn from_decoded_in_state(
        result: &str,
        body_index: &str,
        len_p: &str,
        state: &str,
        state_type: &str,
    ) -> RemainderGhost {
        RemainderGhost {
            expression: canonical_complement(result, body_index, len_p, state, state_type),
            derived: false,
        }
    }

    /// Build the complement from a *discovered* remainder split (T11.38.4).
    ///
    /// The split must have the memory-partition shape (a symbolic weighted term
    /// and a deleted positional complement); the concrete array/index/bound are
    /// instantiated from the decoded plan because the discovery atoms are
    /// register-level while the emitted statement is in HOL variable name-space.
    pub fn from_discovered(
        split: &RemainderSplit,
        result: &str,
        body_index: &str,
        len_p: &str,
        state: &str,
    ) -> RemainderGhost {
        Self::from_discovered_in_state(split, result, body_index, len_p, state, "armstate")
    }

    /// XCII.338: the architecture-parametric derivation path.
    pub fn from_discovered_in_state(
        split: &RemainderSplit,
        result: &str,
        body_index: &str,
        len_p: &str,
        state: &str,
        state_type: &str,
    ) -> RemainderGhost {
        debug_assert!(
            split.is_memory_partition(),
            "a discovered remainder must be a memory-sum partition"
        );
        RemainderGhost {
            expression: canonical_complement(result, body_index, len_p, state, state_type),
            derived: true,
        }
    }

    /// Whether this complement was derived rather than built as a fallback.
    pub fn is_derived(&self) -> bool {
        self.derived
    }

    /// The machine-readable construction class of this complement (T11.40.5.2).
    ///
    /// [`RemainderGhost::from_discovered`] records [`Derivation::Discovered`];
    /// [`RemainderGhost::from_decoded`] records [`Derivation::Fallback`].  This
    /// is the same bit [`RemainderGhost::is_derived`] exposes, named as a
    /// provenance record.
    pub fn construction(&self) -> Derivation {
        if self.derived {
            Derivation::Discovered
        } else {
            Derivation::Fallback
        }
    }

    pub fn expression(&self) -> &str {
        &self.expression
    }
}

fn canonical_complement(
    result: &str,
    body_index: &str,
    len_p: &str,
    state: &str,
    state_type: &str,
) -> String {
    format!(
        "nsum ({{j:num | j < {len_p}}} DELETE {body_index}) (\\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (word {result}) (word (8 * j)))) ({state}:{state_type})))"
    )
}

/// The full HOL `Rghost` abbreviation the emitter splices into the exit step.
pub fn remainder_abbreviation(ghost: &RemainderGhost) -> String {
    format!("TRY (ABBREV_TAC `Rghost = {}`) THEN ", ghost.expression())
}

// ---------------------------------------------------------------------------
// T11.34.1 (XCII.178): the exit tactic from the derived decomposition
// ---------------------------------------------------------------------------

/// Why the derived exit tactic cannot be rendered.  A relation that is an
/// *assumption* is refused before any tactic is produced; it is never silently
/// dropped or replaced by a hand-written step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitTacticRefusal {
    /// The exit would use a fact whose justification is `Unjustified`.
    UnjustifiedFact { label: String },
}

impl std::fmt::Display for ExitTacticRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExitTacticRefusal::UnjustifiedFact { label } => write!(
                f,
                "the exit relation `{label}` is unjustified; the emitter refuses to apply an assumption"
            ),
        }
    }
}

/// One fact application the exit tactic emits, selected by the derived fact's
/// own justification and weighted by the decomposition's coefficient.
///
/// This is the whole point of XCII.178: the emitted exit is a *function of the
/// derivation*.  The lemma is chosen from the justification, the coefficient is
/// the one the telescope solved, and a definitional fact carries the expansion
/// it was admitted by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitFact {
    /// The relation the fact discharges: `(1)`, `(2)`, `(3)`, `(4)` or `(5)`.
    pub relation: &'static str,
    /// The derived fact's label.
    pub label: String,
    /// The coefficient the decomposition assigns the fact (`1`, `-1`, ...).
    pub coefficient: String,
    /// `definitional`, `kernel-lemma` or `decoded`.
    pub justification: &'static str,
    /// The HOL application the justification selects.
    pub application: String,
    /// The recorded definitional expansion, when the fact is definitional.
    pub expansion: Option<String>,
}

impl ExitFact {
    /// Build the exit application for one derived relation.
    ///
    /// The selection is by [`Justification`], not by relation number:
    ///
    /// * `KernelLemma` — cite the registered lemma.  An equational law
    ///   (`NSUM_APPEND_ONE`) is a rewrite; an implication (`BIGNUM_FROM_MEMORY_-
    ///   POINTWISE_FRAME`) is matched as a rule.
    /// * `Definitional` — emit the recorded expansion as a rewrite.  The
    ///   partition unfolds `bignum_from_memory` and splits the `nsum` at the
    ///   index; a decode is the named quantity's unfolding.
    /// * `Decoded` — the relation is already a decoded hypothesis.
    ///
    /// `Unjustified` is refused.
    pub fn from_relation(
        relation: &'static str,
        term: &IntermediateRelation,
    ) -> Result<ExitFact, ExitTacticRefusal> {
        if !term.justification.is_justified() {
            return Err(ExitTacticRefusal::UnjustifiedFact {
                label: term.label.clone(),
            });
        }
        let expansion = term.justification.expansion().map(str::to_string);
        let application = match &term.justification {
            Justification::KernelLemma { binding } => {
                if binding.id == NSUM_APPEND_ONE_LEMMA.id {
                    // An equation: extend the running sum by its new summand.
                    // `GSYM ADD1` (`m + 1 = SUC m`) aligns the goal's `i + 1`
                    // with the law's `SUC n`; `ADD1` itself is the wrong way.
                    format!("REWRITE_TAC[GSYM ADD1; {}]", binding.id)
                } else {
                    // An implication: match its conclusion against the goal.
                    format!("MATCH_MP_TAC {}", binding.id)
                }
            }
            Justification::Definitional { .. } => {
                if term.label.contains("partition") {
                    // The recorded expansion is
                    //   Σ_{j<p} B^j z_j = B^i z_i + Σ_{j<p, j≠i} B^j z_j,
                    // realised by unfolding the memory sum and applying the
                    // `nsum` deletion law.
                    "REWRITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE]".to_string()
                } else {
                    // A decode is the unfolding of the named whole-array
                    // quantity; the emitted hypotheses already carry it.
                    "REWRITE_TAC[]".to_string()
                }
            }
            Justification::Decoded => "ASM_REWRITE_TAC[]".to_string(),
            Justification::Unjustified => unreachable!("refused above"),
        };
        Ok(ExitFact {
            relation,
            label: term.label.clone(),
            coefficient: term.coefficient.render(Base::Symbol),
            justification: term.justification.kind(),
            application,
            expansion,
        })
    }
}

/// Turn the derived decomposition of the `madd` exit into the ordered fact
/// applications the emitted tactic must contain: (1), (2), (3), (4), (5).
///
/// The probes are the four discovery outcomes from
/// [`discover_madd_remainder`]; the per-pass probe carries relations (2) and
/// (3), so its terms are tagged by whether they are the carrier relation or the
/// decoded step.  An obstructed probe contributes no facts; the caller records
/// the obstruction rather than inventing a step.
pub fn derived_exit_facts(
    discovery: &MaddRemainderDiscovery,
) -> Result<Vec<ExitFact>, ExitTacticRefusal> {
    let mut facts = Vec::new();
    let mut push = |outcome: &DiscoveryOutcome, relation: &'static str| {
        if let DiscoveryOutcome::Candidate { decomposition, .. } = outcome {
            for term in decomposition {
                let tag = if relation == "(2)/(3)" {
                    if term.label.contains("per-pass step") {
                        "(3)"
                    } else {
                        "(2)"
                    }
                } else {
                    relation
                };
                facts.push(ExitFact::from_relation(tag, term));
            }
        }
    };
    push(&discovery.remainder, "(1)");
    push(&discovery.per_pass, "(2)/(3)");
    push(&discovery.remainder_out, "(4)");
    push(&discovery.weighted, "(5)");
    facts.into_iter().collect()
}

impl MaddRelations {
    /// The symbolic exponent of the weighted recurrence (5), e.g. `x9`.
    ///
    /// The exit's `B^i` weight is this exponent, lowered by the emitter to the
    /// plan's loop variable; it is read from the derived relation, not supplied.
    pub fn weighted_exponent(&self) -> Option<&str> {
        self.weighted
            .quantity_terms()
            .find_map(|(quantity, _)| match quantity {
                Quantity::Value(ValueTerm::WeightedAtom { weight, .. }) => weight.index(),
                _ => None,
            })
    }
}
