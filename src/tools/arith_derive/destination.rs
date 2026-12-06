//! The coarse destination partition and the coarse conservation assembly
//! (TODO T11.41.8, XCII.194).
//!
//! The `madd` obstruction is, at the fine level, a flat residual over the
//! carried words and the destination limb:
//!
//! ```text
//! W*X6 + B*W*X7 - B*W*X6' - B^2*W*X7'
//! ```
//!
//! Coarsening recognises three structures inside it:
//!
//!  * the two carried words group into the positional atom `C = X6 + B*X7`
//!    (T11.41.3), which turns the four monomials into two, `W*C - B*W*C'`;
//!  * the destination array is one object, a [`DestinationPartition`] with the
//!    interface "affected limb / unaffected region / positional weight /
//!    preservation obligation / whole-array update" (T11.41.8.1);
//!  * the conservation law is assembled at that level (T11.41.8.3).
//!
//! # What is exact here
//!
//! Every relation is an exact [`LinearEquation`] over typed atoms, and every
//! construction is replayed before it is returned.  [`assemble_coarse_conservation`]
//! derives each component from the real decoded [`MaddRelations`] and refuses
//! (returns `Err`) when it cannot reproduce the source relation exactly; it
//! never hand-builds a coarse form and asserts it.  [`CoarseAssembly::check`]
//! then replays the linear combination `frame + B^k * per-pass - weighted` and
//! requires it to equal the target exactly.
//!
//! # What is *not* claimed
//!
//! A [`DestinationPartition`] and a [`CoarseAssembly`] are candidates in the
//! discovery layer, not kernel results.  The destination node's evidence is
//! [`EvidenceStatus::Definitional`] because the partition identity is a
//! definition of the finite positional sum, not a theorem proved here.  Nothing
//! in this module runs the kernel or reports closure.

use std::collections::BTreeSet;

use crate::tools::derive::{Form, Step};
use crate::tools::proof_ir::CarryEncoding;

use super::coarsen::{
    coarsen, CoarseGraph, CoarseNode, CoarseningContext, CoarseningPlan, CoarseningStep,
    EvidenceStatus, MathematicalStructure, NodeId, SemanticInterface,
};
use super::construct::PreservationObligation;
use super::defect::SemanticTransition;
use super::expr::{
    Base, BasePoly, IndexVar, LinearEquation, Monomial, Quantity, SymbolicWeight, ValueTerm,
};
use super::lift::{lift_step, CarryTerm, StepEquation};
use super::remainder::MaddRelations;
use super::{InitialisationObligation, ProgramPointId, SemanticContextId, StateVersionId};

// ---------------------------------------------------------------------------
// A. The destination partition as one coarse object (T11.41.8.1)
// ---------------------------------------------------------------------------

/// The obstruction `{Z_k, B^k*z_k, R}` reified as one object with an interface.
///
/// The three fine atoms are the whole-array quantity `Z_k`, the affected
/// positional limb `B^k*z_k`, and the untouched complement `R`.  Coarsening
/// keeps them together: the affected limb, the unaffected region, the weight it
/// carries, the obligation that the rest is preserved, and the whole-array
/// update are one structure with one identity in the [`CoarseGraph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinationPartition {
    /// The limb the pass stores (`z_k`), without its positional weight.
    pub affected_limb: Quantity,
    /// The complement `R = Σ_{j<P, j≠k} B^j z_j`, left unchanged.
    pub unaffected_region: Quantity,
    /// The positional weight `B^k` as a symbolic weight atom.
    pub positional_weight: Quantity,
    /// The obligation that every other index is preserved.
    pub preservation: PreservationObligation,
    /// `Z' - Z - B^k*z'_k + B^k*z_k = 0`.
    pub whole_array_update: LinearEquation,
    /// The coarse-graph node the object owns.
    pub node: NodeId,
}

/// Build the destination partition from the decoded `madd` relations, register
/// it in the coarse graph, and return it.
///
/// The node's `kind` is [`MathematicalStructure::MemoryPartition`]; its
/// `interface` fills all five fields; its `evidence` is
/// [`EvidenceStatus::Definitional`] because the partition identity holds by the
/// definition of the finite positional sum, not by a kernel call.
pub fn destination_partition(
    relations: &MaddRelations,
    graph: &mut CoarseGraph,
) -> DestinationPartition {
    let affected_limb = Quantity::Value(ValueTerm::MemoryElement {
        array: relations.store_base.clone(),
        index: IndexVar::new(relations.outer_index.clone()),
        fresh: false,
    });
    let unaffected_region = relations.partition.complement(false);
    let weight = SymbolicWeight::symbolic(relations.outer_index.clone());
    let positional_weight = weight_quantity(weight.clone());

    let preservation = PreservationObligation {
        array: relations.store_base.clone(),
        bound: relations.array_extent.clone(),
        written: relations.outer_index.clone(),
        pre_state: "pre".to_string(),
        post_state: "post".to_string(),
    };

    // `Z' - Z - B^k*z'_k + B^k*z_k = 0`: the whole-array difference, built from
    // the typed partition accessors.
    let mut whole_array_update = LinearEquation::zero();
    whole_array_update.add_term(relations.partition.whole(true), BasePoly::constant(1));
    whole_array_update.add_term(relations.partition.whole(false), BasePoly::constant(-1));
    whole_array_update.add_term(relations.partition.term(true), BasePoly::constant(-1));
    whole_array_update.add_term(relations.partition.term(false), BasePoly::constant(1));

    let interface = SemanticInterface {
        affected: vec![affected_limb.render()],
        unaffected: vec![unaffected_region.render()],
        weight: Some(weight.render(Base::Exp64)),
        obligation: Some(preservation.statement()),
        update: Some(render_relation(&whole_array_update)),
    };
    let node = CoarseNode::new(MathematicalStructure::MemoryPartition)
        .with_interface(interface)
        .with_evidence(EvidenceStatus::Definitional);
    let node = graph.add(node);

    DestinationPartition {
        affected_limb,
        unaffected_region,
        positional_weight,
        preservation,
        whole_array_update,
        node,
    }
}

/// `B^k` as a typed quantity: the symbolic weight applied to the multiplicative
/// identity.  This keeps the weight a first-class [`SymbolicWeight`] instead of a
/// `Z[B]` coefficient (the exponent is a register, not a numeral).
fn weight_quantity(weight: SymbolicWeight) -> Quantity {
    Quantity::Value(ValueTerm::WeightedAtom {
        weight,
        atom: Box::new(ValueTerm::Name("1".to_string())),
    })
}

// ---------------------------------------------------------------------------
// B. The coarse conservation assembly (T11.41.8.3)
// ---------------------------------------------------------------------------

/// The exact linear combination that entails `d(Z + B^k*C_k - S) = 0`.
///
/// The three components are
///
/// ```text
/// frame     dZ - B^k*z'_k + B^k*z_k           = 0   from Z_{k+1} - Z_k = B^k(z'_k - z_k)
/// per-pass  B*C_{k+1} + z'_k - C_k - z_k - P_k = 0   the decoded step, carriers grouped
/// weighted  dS - B^k*P_k                       = 0   from S_{k+1} - S_k = B^k*P_k
/// ```
///
/// The combination `frame + B^k * per-pass - weighted` is
///
/// ```text
/// dZ + B^{k+1}*C_{k+1} - B^k*C_k - dS = 0.
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoarseAssembly {
    /// The named components (`"frame"`, `"per-pass"`, `"weighted"`).
    pub components: Vec<(String, LinearEquation)>,
    /// The multiplier for each component, in the same order.  The per-pass
    /// multiplier is applied *after* the symbolic weight `B^k` (see
    /// [`CoarseAssembly::check`]); it is `1` in the canonical assembly.
    pub coefficients: Vec<BasePoly>,
    /// `dZ + B^{k+1}*C_{k+1} - B^k*C_k - dS = 0`.
    pub target: LinearEquation,
}

impl CoarseAssembly {
    fn index_of(&self, name: &str) -> Option<usize> {
        self.components.iter().position(|(n, _)| n == name)
    }

    /// Replay the exact combination and require it to equal the target.
    ///
    /// The per-pass component is weighted by the symbolic weight `B^k` read from
    /// the frame component before its multiplier is applied.  If the weight
    /// cannot be read, or the combination does not reproduce the target, the
    /// method returns `Err` naming the precise mismatch; it never adjusts the
    /// target to fit.
    pub fn check(&self) -> Result<(), String> {
        if self.components.len() != self.coefficients.len() {
            return Err(format!(
                "the assembly has {} components but {} coefficients",
                self.components.len(),
                self.coefficients.len()
            ));
        }
        let frame_index = self
            .index_of("frame")
            .ok_or_else(|| "the assembly has no `frame` component".to_string())?;
        let per_pass_index = self
            .index_of("per-pass")
            .ok_or_else(|| "the assembly has no `per-pass` component".to_string())?;
        let weighted_index = self
            .index_of("weighted")
            .ok_or_else(|| "the assembly has no `weighted` component".to_string())?;

        let (frame, frame_mul) = (
            &self.components[frame_index].1,
            &self.coefficients[frame_index],
        );
        let (per_pass, per_pass_mul) = (
            &self.components[per_pass_index].1,
            &self.coefficients[per_pass_index],
        );
        let (weighted, weighted_mul) = (
            &self.components[weighted_index].1,
            &self.coefficients[weighted_index],
        );

        let weight = symbolic_weight(frame).ok_or_else(|| {
            "the frame component carries no symbolic positional weight, so the B^k-weighted \
             per-pass cannot be replayed"
                .to_string()
        })?;
        let weighted_per_pass = apply_symbolic_weight(per_pass, &weight)?;

        let mut lhs = frame.scale(frame_mul);
        lhs = lhs.add(&weighted_per_pass.scale(per_pass_mul));
        lhs = lhs.add(&weighted.scale(weighted_mul));

        if lhs.same_as(&self.target) {
            Ok(())
        } else {
            Err(format!(
                "the coarse assembly does not replay: the exact combination is `{}` but the \
                 target is `{}`",
                render_relation(&lhs),
                render_relation(&self.target)
            ))
        }
    }
}

/// Assemble the coarse conservation law from the decoded `madd` relations.
///
/// Each component is derived from a real decoded relation and checked before it
/// is stored:
///
///  * the frame is `remainder_out - remainder_in` with `dZ = Z_{k+1} - Z_k`;
///  * the per-pass step is the decoded step with the carried pair grouped into
///    `C_k`/`C_{k+1}`;
///  * the weighted component is relation (5) with `dS = S_{k+1} - S_k`.
///
/// The whole assembly is then replayed by [`CoarseAssembly::check`].  A failed
/// derivation returns `Err`; nothing is fabricated.
pub fn assemble_coarse_conservation(relations: &MaddRelations) -> Result<CoarseAssembly, String> {
    let k = relations.outer_index.clone();
    let weight = SymbolicWeight::symbolic(&k);
    let b = BasePoly::base_pow(1);
    let one = BasePoly::constant(1);
    let neg_one = BasePoly::constant(-1);

    let z_in = Quantity::value(format!("{}[{}]", relations.store_base, k));
    let z_out = Quantity::value(format!("{}[{}]'", relations.store_base, k));
    let p = relations.contribution.clone();
    let ck = Quantity::value("C_k");
    let ck1 = Quantity::value("C_{k+1}");
    let dz = Quantity::value("dZ");
    let ds = Quantity::value("dS");

    // frame: dZ - B^k*z'_k + B^k*z_k = 0.
    let mut frame = LinearEquation::zero();
    frame.add_term(dz.clone(), one.clone());
    frame.add_term(z_out.clone().weighted(weight.clone()), neg_one.clone());
    frame.add_term(z_in.clone().weighted(weight.clone()), one.clone());
    verify_frame(&frame, relations, &dz)?;

    // per-pass: B*C_{k+1} + z'_k - C_k - z_k - P_k = 0.
    let mut per_pass = LinearEquation::zero();
    per_pass.add_term(ck1.clone(), b.clone());
    per_pass.add_term(z_out.clone(), one.clone());
    per_pass.add_term(ck.clone(), neg_one.clone());
    per_pass.add_term(z_in.clone(), neg_one.clone());
    per_pass.add_term(p.clone(), neg_one.clone());
    verify_per_pass(&per_pass, relations, &ck, &ck1, &z_in)?;

    // weighted: dS - B^k*P_k = 0.
    let mut weighted = LinearEquation::zero();
    weighted.add_term(ds.clone(), one.clone());
    weighted.add_term(p.clone().weighted(weight.clone()), neg_one.clone());
    verify_weighted(&weighted, relations, &ds)?;

    // target: dZ + B*(B^k*C_{k+1}) - B^k*C_k - dS = 0.
    let mut target = LinearEquation::zero();
    target.add_term(dz.clone(), one.clone());
    target.add_monomial(
        Monomial::of(ck1.clone().weighted(weight.clone())),
        b.clone(),
    );
    target.add_term(ck.clone().weighted(weight.clone()), neg_one.clone());
    target.add_term(ds.clone(), neg_one.clone());

    let assembly = CoarseAssembly {
        components: vec![
            ("frame".to_string(), frame),
            ("per-pass".to_string(), per_pass),
            ("weighted".to_string(), weighted),
        ],
        coefficients: vec![one.clone(), one.clone(), neg_one.clone()],
        target,
    };
    assembly.check()?;
    Ok(assembly)
}

/// `dZ - B^k*z'_k + B^k*z_k` follows from `remainder_out - remainder_in`.
fn verify_frame(
    frame: &LinearEquation,
    relations: &MaddRelations,
    dz: &Quantity,
) -> Result<(), String> {
    let one = BasePoly::constant(1);
    let addend = plain_named(&relations.remainder_out, &one)
        .ok_or_else(|| "cannot identify Z_{k+1} in the post-store remainder split".to_string())?;
    let subtrahend = plain_named(&relations.remainder_in, &one)
        .ok_or_else(|| "cannot identify Z_k in the pre-store remainder split".to_string())?;

    let mut replacement = LinearEquation::zero();
    replacement.add_term(addend, one.clone());
    replacement.add_term(subtrahend, BasePoly::constant(-1));
    let lifted = frame.substitute(dz, &replacement);

    // `remainder_out - remainder_in` cancels the complement R, leaving
    // `Z_{k+1} - Z_k - term_out + term_in`.  The partition carries the limb as a
    // typed `MemoryElement`; the decoded step names the same limb.  Relabelling
    // the element to its rendered name is exact (it is the same object).
    let mut diff = relations.remainder_out.clone();
    diff = diff.add(&relations.remainder_in.scale(&BasePoly::constant(-1)));
    let diff = memory_to_name(&diff);

    if lifted.same_as(&diff) {
        Ok(())
    } else {
        Err(format!(
            "the frame `dZ = B^k(z'_k - z_k)` does not follow from the remainder split: \
             expected `{}`, got `{}`",
            render_relation(&diff),
            render_relation(&lifted)
        ))
    }
}

/// `B*C_{k+1} + z'_k - C_k - z_k - P_k` unfolds to the decoded step under the
/// carrier definitions `C_k = low@0 + B*high@0`, `C_{k+1} = low@1 + B*high@1`.
fn verify_per_pass(
    per_pass: &LinearEquation,
    relations: &MaddRelations,
    ck: &Quantity,
    ck1: &Quantity,
    z_in: &Quantity,
) -> Result<(), String> {
    let step = &relations.step;
    let b = BasePoly::base_pow(1);
    let b2 = BasePoly::base_pow(2);
    let one = BasePoly::constant(1);
    let neg_one = BasePoly::constant(-1);

    let c_out_hi = unique_coefficient(step, &b2)?;
    let c_out_lo = unique_coefficient(step, &b)?;
    let c_in_hi = unique_coefficient(step, &b.neg())?;

    // The three `-1` terms are the carried-in low word, the destination limb and
    // the contribution.  The last two are named by the public relations, so the
    // remaining term is the carried-in low word.
    let minuses: Vec<Quantity> = step
        .terms()
        .iter()
        .filter_map(|(monomial, coefficient)| {
            if coefficient == &neg_one {
                monomial.as_quantity().cloned()
            } else {
                None
            }
        })
        .collect();
    if minuses.len() != 3 {
        return Err(format!(
            "the decoded step has {} `-1` terms; expected the carried-in low word, z_k and P_k",
            minuses.len()
        ));
    }
    let c_in_lo = minuses
        .iter()
        .find(|quantity| *quantity != z_in && **quantity != relations.contribution)
        .cloned()
        .ok_or_else(|| "cannot identify the carried-in low word in the decoded step".to_string())?;

    let mut ck_def = LinearEquation::zero();
    ck_def.add_term(c_in_lo, one.clone());
    ck_def.add_term(c_in_hi, b.clone());
    let mut ck1_def = LinearEquation::zero();
    ck1_def.add_term(c_out_lo, one.clone());
    // `C_{k+1} = low@1 + B*high@1`; the decoded step's `B^2` on the high word is
    // `B * (B*high)`, so the carrier expansion carries `B`, not `B^2`, there.
    ck1_def.add_term(c_out_hi, b.clone());

    let mut lifted = per_pass.substitute(ck, &ck_def);
    lifted = lifted.substitute(ck1, &ck1_def);
    if lifted.same_as(step) {
        Ok(())
    } else {
        Err(format!(
            "the coarse per-pass step does not unfold to the decoded step: expected `{}`, got `{}`",
            render_relation(step),
            render_relation(&lifted)
        ))
    }
}

/// `dS - B^k*P_k` follows from relation (5) with `dS = S_{k+1} - S_k`.
fn verify_weighted(
    weighted: &LinearEquation,
    relations: &MaddRelations,
    ds: &Quantity,
) -> Result<(), String> {
    let one = BasePoly::constant(1);
    let neg_one = BasePoly::constant(-1);
    let s_next = plain_named(&relations.weighted, &one)
        .ok_or_else(|| "cannot identify S_{k+1} in the weighted recurrence".to_string())?;
    let s_prev = plain_named(&relations.weighted, &neg_one)
        .ok_or_else(|| "cannot identify S_k in the weighted recurrence".to_string())?;

    let mut replacement = LinearEquation::zero();
    replacement.add_term(s_next, one.clone());
    replacement.add_term(s_prev, neg_one.clone());
    let lifted = weighted.substitute(ds, &replacement);
    if lifted.same_as(&relations.weighted) {
        Ok(())
    } else {
        Err(format!(
            "the weighted recurrence `dS = B^k*P_k` does not follow from relation (5): \
             expected `{}`, got `{}`",
            render_relation(&relations.weighted),
            render_relation(&lifted)
        ))
    }
}

// ---------------------------------------------------------------------------
// C. Coarsening measurement: atoms, providers, monomials (T11.41.8.2/.5)
// ---------------------------------------------------------------------------

/// The measured size of the residual at one coarsening level.
///
///  * `monomials` -- the number of monomials in the residual;
///  * `atoms` -- the number of distinct factor quantities across the residual;
///  * `providers` -- the number of generator monomials (`W*q` with an unprimed
///    `q`) the residual supports; `providers / monomials` is the number of fine
///    monomials folded into each coarse generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoarseningMeasurement {
    /// The level at which the residual was measured.
    pub level: CoarseningStep,
    /// The distinct factor quantities.
    pub atoms: usize,
    /// The generator monomials (`W*q`, `q` unprimed).
    pub providers: usize,
    /// The residual monomials.
    pub monomials: usize,
}

/// Measure the `madd` frame residual at `Flat` and `GroupCarriers`.
///
/// The flat residual is `W*X6 + B*W*X7 - B*W*X6' - B^2*W*X7'`; the grouped one
/// is `W*C - B*W*C'` with `C = X6 + B*X7`.  The measurement confirms the
/// four-to-two monomial shrink and that one generator replaces two.  A
/// disagreement is reported as `Err`, never smoothed away.
///
/// `ArraysAsValues` is not measured: the frame residual is over the carried
/// words, not the destination array, so the whole-array atom never occurs and
/// that step is a no-op here.
pub fn measure_madd_levels(
    relations: &MaddRelations,
) -> Result<Vec<CoarseningMeasurement>, String> {
    let (flat, grouped) = madd_residuals(relations)?;
    let ghost = Quantity::value("W");

    let flat_measurement = measure(CoarseningStep::Flat, &flat, &ghost);
    let grouped_measurement = measure(CoarseningStep::GroupCarriers, &grouped, &ghost);

    if flat_measurement.monomials != 4 || grouped_measurement.monomials != 2 {
        return Err(format!(
            "the residual must shrink from four monomials to two, got {} (`{}`) -> {} (`{}`)",
            flat_measurement.monomials,
            render_relation(&flat),
            grouped_measurement.monomials,
            render_relation(&grouped)
        ));
    }
    if flat_measurement.providers != 2 || grouped_measurement.providers != 1 {
        return Err(format!(
            "one generator must replace two, got providers {} -> {}",
            flat_measurement.providers, grouped_measurement.providers
        ));
    }
    Ok(vec![flat_measurement, grouped_measurement])
}

/// The flat and grouped `madd` residual forms, rendered, for the receipt.
///
/// Returns `(flat, grouped)` where the flat form is `W*X6 + B*W*X7 - B*W*X6' -
/// B^2*W*X7'` and the grouped form is `W*C - B*W*C'` with `C = X6 + B*X7`.  The
/// two are produced by the same exact path [`measure_madd_levels`] uses; this is
/// a presentation accessor, not a second construction.
pub fn madd_residual_forms(relations: &MaddRelations) -> Result<(String, String), String> {
    let (flat, grouped) = madd_residuals(relations)?;
    Ok((render_relation(&flat), render_relation(&grouped)))
}

/// The exact flat and grouped residuals, after replaying the carrier grouping.
fn madd_residuals(relations: &MaddRelations) -> Result<(LinearEquation, LinearEquation), String> {
    let flat = flat_frame_residual(relations)?;
    let transition = carry_transition(relations)?;

    let init = InitialisationObligation::new(ProgramPointId::preamble(), StateVersionId::initial());
    let context = CoarseningContext::new(SemanticContextId::of_initialisation(&init))
        .with_transition(transition);
    let plan = CoarseningPlan::through(CoarseningStep::GroupCarriers);
    let grouped = coarsen(&flat, &plan, &context).map_err(|refusal| refusal.to_string())?;
    grouped
        .check()
        .map_err(|reason| format!("the carrier grouping does not replay: {reason}"))?;
    Ok((flat, grouped.coarse))
}

/// The flat `madd` frame residual over the carried pair.
fn flat_frame_residual(relations: &MaddRelations) -> Result<LinearEquation, String> {
    if relations.carry_pair.len() != 2 {
        return Err(format!(
            "the flat frame residual needs a two-word carry pair, found {}",
            relations.carry_pair.len()
        ));
    }
    let w = Quantity::value("W");
    let lo = Quantity::value(relations.carry_pair[0].clone());
    let hi = Quantity::value(relations.carry_pair[1].clone());
    let lo_next = Quantity::value(format!("{}'", relations.carry_pair[0]));
    let hi_next = Quantity::value(format!("{}'", relations.carry_pair[1]));
    let b = BasePoly::base_pow(1);
    let b2 = BasePoly::base_pow(2);

    let mut residual = LinearEquation::zero();
    residual.add_monomial(Monomial::product(&w, &lo), BasePoly::constant(1));
    residual.add_monomial(Monomial::product(&w, &hi), b.clone());
    residual.add_monomial(Monomial::product(&w, &lo_next), b.neg());
    residual.add_monomial(Monomial::product(&w, &hi_next), b2.neg());
    Ok(residual)
}

/// A transition whose outputs are the carried pair, in accumulator order.  Only
/// the output order is read by the carrier grouping, never the names.
fn carry_transition(relations: &MaddRelations) -> Result<SemanticTransition, String> {
    if relations.carry_pair.len() != 2 {
        return Err(format!(
            "the carry grouping needs a two-word carry pair, found {}",
            relations.carry_pair.len()
        ));
    }
    let lo = Quantity::value(relations.carry_pair[0].clone());
    let hi = Quantity::value(relations.carry_pair[1].clone());
    let mut relation = LinearEquation::zero();
    relation.add_term(lo.clone(), BasePoly::constant(1));
    relation.add_term(hi.clone(), BasePoly::constant(1));
    SemanticTransition::new(relation, vec![lo, hi])
        .map_err(|refusal| format!("cannot build the carry transition: {refusal:?}"))
}

fn measure(
    level: CoarseningStep,
    residual: &LinearEquation,
    ghost: &Quantity,
) -> CoarseningMeasurement {
    let mut atoms: BTreeSet<Quantity> = BTreeSet::new();
    for (monomial, _) in residual.terms() {
        for factor in monomial.factors() {
            atoms.insert(factor.clone());
        }
    }
    let providers = residual
        .terms()
        .iter()
        .filter(|(monomial, _)| is_generator_provider(monomial, ghost))
        .count();
    CoarseningMeasurement {
        level,
        atoms: atoms.len(),
        providers,
        monomials: residual.terms().len(),
    }
}

/// Whether a monomial is a generator provider: a `W*q` whose `q` is unprimed
/// (it steps with the transition, so a correction can be built on it).
fn is_generator_provider(monomial: &Monomial, ghost: &Quantity) -> bool {
    if monomial.degree() != 2 || !monomial.contains(ghost) {
        return false;
    }
    match monomial.factors().iter().find(|factor| *factor != ghost) {
        Some(other) => !other.render().ends_with('\''),
        None => false,
    }
}

// ---------------------------------------------------------------------------
// D. Cross-ISA coarse carry signature (T11.41.1.4)
// ---------------------------------------------------------------------------

/// The coarse carry-chain signature of a decoded body.
///
/// The signature is the *algebraic shape* of [`lift_step`]'s result: the form,
/// the operand roles of the recurrence, whether the carries are present, and the
/// carry encoding class.  It deliberately omits the architecture, the register
/// names and the operand arity, so the same carry chain on two ISAs shares one
/// signature while the fine equations differ.
///
/// A body the lifter refuses is refused here with the same reason; nothing is
/// fabricated.
pub fn carry_chain_signature(arch: super::lift::Arch, steps: &[Step]) -> Result<String, String> {
    let equation = lift_step(arch, steps).map_err(|refusal| refusal.to_string())?;
    Ok(coarse_carry_signature(&equation))
}

fn coarse_carry_signature(equation: &StepEquation) -> String {
    let recurrence = equation.recurrence();
    let form = match equation.form {
        Form::Add => "add",
        Form::Sub => "sub",
    };
    format!(
        "form={form};lhs={:?};rhs={:?};carry_in={};carry_out={};word={}",
        recurrence.lhs,
        recurrence.rhs,
        encoding_category(equation.carry_in.as_ref()),
        encoding_category(equation.carry_out.as_ref()),
        if equation.word.is_some() {
            "present"
        } else {
            "none"
        }
    )
}

fn encoding_category(carry: Option<&CarryTerm>) -> &'static str {
    match carry {
        None => "none",
        Some(term) => match term.encoding {
            CarryEncoding::BooleanFlag => "flag",
            CarryEncoding::InvertedBooleanFlag => "flag-inverted",
            CarryEncoding::WordValue { .. } => "word",
            CarryEncoding::WordMask { .. } => "mask",
            CarryEncoding::MaskThenNegate { .. } => "mask-negate",
        },
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// The unique factor quantity carrying `coefficient`, or an error.
fn unique_coefficient(
    relation: &LinearEquation,
    coefficient: &BasePoly,
) -> Result<Quantity, String> {
    let matches: Vec<Quantity> = relation
        .terms()
        .iter()
        .filter_map(|(monomial, c)| {
            if c == coefficient {
                monomial.as_quantity().cloned()
            } else {
                None
            }
        })
        .collect();
    match matches.as_slice() {
        [quantity] => Ok(quantity.clone()),
        other => Err(format!(
            "expected exactly one term with coefficient `{}`, found {}",
            coefficient.render(Base::Symbol),
            other.len()
        )),
    }
}

/// The unique plain-named quantity (`ValueTerm::Name`) carrying `coefficient`.
fn plain_named(relation: &LinearEquation, coefficient: &BasePoly) -> Option<Quantity> {
    relation.terms().iter().find_map(|(monomial, c)| {
        if c != coefficient {
            return None;
        }
        match monomial.as_quantity() {
            Some(Quantity::Value(ValueTerm::Name(_))) => monomial.as_quantity().cloned(),
            _ => None,
        }
    })
}

/// The first symbolic [`SymbolicWeight`] carried by a weighted atom in `relation`.
fn symbolic_weight(relation: &LinearEquation) -> Option<SymbolicWeight> {
    for (monomial, _) in relation.terms() {
        for factor in monomial.factors() {
            if let Quantity::Value(ValueTerm::WeightedAtom { weight, .. }) = factor {
                if weight.index().is_some() {
                    return Some(weight.clone());
                }
            }
        }
    }
    None
}

/// Multiply every degree-1 term by the symbolic weight `B^k`, producing a
/// weighted atom `B^k * q`.  Only degree-1 relations can be weighted this way;
/// a higher-degree monomial is refused rather than silently misweighted.
fn apply_symbolic_weight(
    relation: &LinearEquation,
    weight: &SymbolicWeight,
) -> Result<LinearEquation, String> {
    let mut out = LinearEquation::zero();
    for (monomial, coefficient) in relation.terms() {
        let Some(quantity) = monomial.as_quantity() else {
            return Err(format!(
                "cannot apply the symbolic weight to the degree-{} monomial `{}`",
                monomial.degree(),
                monomial.render()
            ));
        };
        out.add_monomial(
            Monomial::of(quantity.clone().weighted(weight.clone())),
            coefficient.clone(),
        );
    }
    Ok(out)
}

/// Relabel every typed `MemoryElement` (including inside a `WeightedAtom`) to the
/// plain name it renders as.  The two denote the same limb; the decoded step
/// names it and the partition types it.
fn memory_to_name(relation: &LinearEquation) -> LinearEquation {
    let mut out = LinearEquation::zero();
    for (monomial, coefficient) in relation.terms() {
        let factors: Vec<Quantity> = monomial.factors().iter().map(relabel_memory).collect();
        out.add_monomial(Monomial::from_factors(factors), coefficient.clone());
    }
    out
}

fn relabel_memory(quantity: &Quantity) -> Quantity {
    match quantity {
        Quantity::Value(ValueTerm::MemoryElement {
            array,
            index,
            fresh,
        }) => Quantity::value(format!(
            "{array}[{}]{}",
            index.as_str(),
            if *fresh { "'" } else { "" }
        )),
        Quantity::Value(ValueTerm::WeightedAtom { weight, atom }) => {
            Quantity::Value(ValueTerm::WeightedAtom {
                weight: weight.clone(),
                atom: Box::new(relabel_memory_term(atom)),
            })
        }
        other => other.clone(),
    }
}

fn relabel_memory_term(term: &ValueTerm) -> ValueTerm {
    match term {
        ValueTerm::MemoryElement {
            array,
            index,
            fresh,
        } => ValueTerm::Name(format!(
            "{array}[{}]{}",
            index.as_str(),
            if *fresh { "'" } else { "" }
        )),
        other => other.clone(),
    }
}

/// Render a relation over its own monomial support, for error messages and
/// receipts.
fn render_relation(relation: &LinearEquation) -> String {
    let order: Vec<Monomial> = relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.clone())
        .collect();
    relation.render_monomials_with(Base::Symbol, &order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_coarse_signature_ignores_register_names() {
        // Two `StepEquation`s that differ only in register names share a coarse
        // signature.
        let step = |mnemonic: &str, operands: &[&str]| {
            Step::new(
                1,
                mnemonic,
                operands.iter().map(|operand| operand.to_string()).collect(),
            )
        };
        let arm = lift_step(
            super::super::lift::Arch::Arm,
            &[step("adcs", &["x4", "x4", "x8"])],
        )
        .expect("adcs lifts");
        let other = lift_step(
            super::super::lift::Arch::Arm,
            &[step("adcs", &["x9", "x9", "x2"])],
        )
        .expect("adcs lifts");
        assert_eq!(coarse_carry_signature(&arm), coarse_carry_signature(&other));
        // The fine forms differ.
        assert_ne!(arm.right, other.right);
    }
}
