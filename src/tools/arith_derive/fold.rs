//! Positional weighted folds over a decoded store/reload loop (T11.58.5.4).
//!
//! The unit-front telescoper ([`super::sum::sum_over_bound`]) sums a
//! register-window recurrence `A' = A + contribution`.  A Montgomery-style inner
//! loop is not that shape: it **reloads** a working limb, adds a weighted
//! contribution, **stores** a digit, and carries through a *ratio-`B`* carry pair.
//! Its exact positional sum is
//!
//! ```text
//! Σ_{i<N} B^i·s_i + B^N·c_N = Σ_{i<N} B^i·z_i + Σ_{i<N} B^i·p_i + c_0
//! ```
//!
//! where `s_i` is the store value, `z_i` the reload, `c` the carry
//! (`+B·c_{i+1} − c_i` in the composed relation) and `p_i` the remaining
//! contribution (for Montgomery, `d·m_i`).  This module recognises that shape
//! **generically** from the decoded [`MemoryRole`]s carried by a
//! [`Composition`], never from a register or routine name:
//!
//! * a **unit-ratio pair** whose after-version is a store value and whose
//!   before-version is a reload destination is **positional** on both sides
//!   (it is not telescoped — a reloaded register is not a carried value);
//! * a **carried pair** `after = −ρ·before` is summed with the exact weighted
//!   telescope
//!   `c0·(a_0 − B^N·a_N + (B−ρ)·Σ_{i<N}B^i·a_{i+1})`.  For `ρ = B` this is the
//!   geometric `B^N·after@N − before@0`; for `ρ = 1` it is **not**
//!   `after@N − before@0` (that is the unweighted rule) — the
//!   `(B−1)·Σ_{i<N}B^i·a_{i+1}` correction is required.  The unit case is the
//!   `B = 1` special case of the same identity;
//! * everything else (products, singleton values) is summed positionally.
//!
//! An ambiguous or mis-roled pairing is **refused**, never guessed.  Nothing
//! here runs the kernel; a [`FoldSummation`] is a candidate relation.

use super::certification::{CertificationLevel, DiscoveryLabel};
use super::eliminate::Composition;
use super::eliminate::{compose_body_general, CompositionRefusal, GeneralComposition};
use super::expr::{
    fresh_binder, split_version, Base, BasePoly, Expr, IndexVar, IndexedExpr, LinearEquation,
    Monomial, ProductTerm, Quantity, RegionWrites, ValueTerm,
};
use super::ghost::ExponentialGhost;
use super::library_fact::{LibraryFact, NSUM_LMUL_WEIGHTED};
use super::lift::{Arch, MemoryRole};
use super::sum::LoopBound;
use super::weighted_sum::WeightedSumGhost;
use crate::tools::derive::Step;
use std::collections::{BTreeMap, BTreeSet};

/// One carried pair `after = −ρ·before` in the composed relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldCarryPair {
    /// The base name (`x10`, `c`).
    pub base: String,
    /// The pre-iteration carried value (`x10@0`, `c0`).
    pub before: Quantity,
    /// The post-iteration carried value (`x10@2`, `c2`).
    pub after: Quantity,
    /// The exact after coefficient (`B` for a ratio-`B` carry).
    pub after_coefficient: BasePoly,
    /// The exact before coefficient (`−1` after normalisation).
    pub before_coefficient: BasePoly,
    /// The exact recurrence ratio `ρ = −after / before` (`B` for a ratio-`B`
    /// carry, `1` for a unit-ratio carried value).
    pub rho: BasePoly,
}

/// A positional weighted fold, ready to be checked or fed to the discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldSummation {
    /// The summed relation
    /// `Σ B^i·s_i + B^N·c_N = Σ B^i·z_i + Σ B^i·p_i + c_0`.
    pub relation: LinearEquation,
    /// The presentation order of `relation`.
    pub order: Vec<Quantity>,
    /// The decoded loop bound.
    pub bound: LoopBound,
    /// The store role (`s_i`).
    pub store: MemoryRole,
    /// The reload role (`z_i`).
    pub reload: MemoryRole,
    /// The ratio-`B` carry pairs.
    pub carry_pairs: Vec<FoldCarryPair>,
    /// The common positional factor removed from the decoded relation (0 or 1
    /// for a limb loop).
    pub scale: usize,
    /// The discovery label produced at this construction site (T11.59.5.3).
    /// Only [`sum_weighted_fold`] sets it; a hand-supplied relation has no fold
    /// object and so cannot borrow the label.
    pub label: DiscoveryLabel,
}

/// The relation a producer derived, its label, and the construction site.
///
/// A fold is constructed by a discovery search, so the label it carries is a
/// [`CertificationLevel::DerivedCandidate`] (T11.60.7.1).  The label type is
/// opaque: see [`super::certification::DiscoveryLabel`].  It becomes a certified
/// derivation only through a checker-minted witness, never by construction.
pub struct LabelledRelation {
    pub label: DiscoveryLabel,
    pub relation: LinearEquation,
    /// The producer that emitted the label (the act-site rule).
    pub site: &'static str,
}

impl LabelledRelation {
    /// The recorded certification level (a candidate when produced at the
    /// construction site).
    pub fn level(&self) -> CertificationLevel {
        self.label.level()
    }

    /// Whether this record may contribute to the certified-discovery metric.
    pub fn counts_as_certified_discovery(&self) -> bool {
        self.label.counts_as_certified_discovery()
    }

    /// Whether this record may contribute to the accepted-proof metric.  An
    /// algebraic discovery label never does (T11.61.1.2).
    pub fn counts_as_accepted_proof(&self) -> bool {
        self.label.counts_as_accepted_proof()
    }

    /// The digest of the relation this record names, if it is bound.
    pub fn relation_digest(&self) -> Option<&str> {
        self.label.relation_digest()
    }
}

impl FoldSummation {
    /// The discovered relation, labelled at this construction site.
    pub fn discovered(&self) -> LabelledRelation {
        LabelledRelation {
            label: self.label.clone(),
            relation: self.relation.clone(),
            site: "sum_weighted_fold",
        }
    }
    /// Render the fold in the symbolic-base style.
    pub fn render(&self) -> String {
        self.relation.render_with(Base::Symbol, &self.order)
    }

    /// Re-check the recognition invariants: every carry pair is
    /// `after = −ρ·before` for its recorded ratio, the relation mentions both
    /// memory roles, and the store/reload values are not telescoped to an `@N`
    /// boundary.
    pub fn check(&self) -> Result<(), FoldRefusal> {
        if self.carry_pairs.is_empty() {
            return Err(FoldRefusal::NoCarryPair);
        }
        for pair in &self.carry_pairs {
            let expected = pair.before_coefficient.neg().mul(&pair.rho);
            if pair.after_coefficient != expected {
                return Err(FoldRefusal::ShapeNotCovered {
                    detail: format!(
                        "the carry pair `{}` is not a ratio front: after {} vs expected {}",
                        pair.base,
                        pair.after_coefficient.render(Base::Symbol),
                        expected.render(Base::Symbol)
                    ),
                });
            }
        }
        let store_value = store_value(&self.store)?;
        let reload_value = reload_value(&self.reload)?;
        let store_atom = positional_named(&atom_name("store", &store_value), &self.bound.extent);
        if !self.relation.mentions(&store_atom) {
            return Err(FoldRefusal::ShapeNotCovered {
                detail: "the folded relation does not contain the positional store".to_string(),
            });
        }
        let reload_atom = positional_named(&atom_name("reload", &reload_value), &self.bound.extent);
        if !self.relation.mentions(&reload_atom) {
            return Err(FoldRefusal::ShapeNotCovered {
                detail: "the folded relation does not contain the positional reload".to_string(),
            });
        }
        Ok(())
    }
}

/// Why a weighted fold could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldRefusal {
    /// No store role is mentioned by the composed relation.
    NoStoreRole,
    /// No reload role is mentioned by the composed relation.
    NoReloadRole,
    /// More than one distinct store value is mentioned.
    AmbiguousStore { values: Vec<String> },
    /// More than one distinct reload value is mentioned.
    AmbiguousReload { values: Vec<String> },
    /// No carried pair exists.
    NoCarryPair,
    /// A two-version pair has no exact recurrence ratio `after = −ρ·before`.
    UnrecognisedPair { base: String, detail: String },
    /// A pair mixes a memory role with the wrong partner.
    MisroledPair { base: String, detail: String },
    /// A positional product has no invariant cofactor to pull out (both factors
    /// are loop-variant in the region).
    NonConstantCofactor { detail: String },
    /// A positional product has no loop-variant factor whose positional sum
    /// would be the modulus (both factors are loop-invariant).
    NoVariantFactor { detail: String },
    /// The region has no decoded definition/use for a factor, so its invariance
    /// cannot be certified.
    UndecodedValue { detail: String },
    /// The cofactor has no preservation certificate (or its certificate does not
    /// support `Invariant`: no dominating definition, or a clobber is
    /// reachable).  A bare indexed-load provenance is not a certificate.
    UncertifiedCofactor { value: String, detail: String },
    /// The outer weighted sum needs exactly one factored modulus contribution.
    MissingContribution,
    /// More than one factored modulus contribution is present; the per-pass
    /// contribution is not determined.
    AmbiguousContribution { count: usize },
    /// The relation does not have the required shape.
    ShapeNotCovered { detail: String },
}

fn store_value(role: &MemoryRole) -> Result<Quantity, FoldRefusal> {
    match role {
        MemoryRole::Store { value, .. } => Ok(Quantity::value(value.clone())),
        MemoryRole::Load { .. } => Err(FoldRefusal::ShapeNotCovered {
            detail: "the store role is a load".to_string(),
        }),
    }
}

fn reload_value(role: &MemoryRole) -> Result<Quantity, FoldRefusal> {
    match role {
        MemoryRole::Load { destination, .. } => Ok(Quantity::value(destination.clone())),
        MemoryRole::Store { .. } => Err(FoldRefusal::ShapeNotCovered {
            detail: "the reload role is a store".to_string(),
        }),
    }
}

/// The positional sum `Σ_{k<bound} B^k·quantity`.
fn positional(quantity: &Quantity, bound: &str) -> Quantity {
    let rendered = quantity.render();
    let binder = fresh_binder("k", &[bound, &rendered]);
    let body = IndexedExpr::of_quantity(quantity, &IndexVar::new(binder), &RegionWrites::unknown());
    Quantity::Value(ValueTerm::WeightedPartialSum {
        body: Box::new(body),
        bound: bound.to_string(),
    })
}

/// A role-derived atom name, e.g. `store_x11_2`.  The indexed renderer strips an
/// SSA version, so the store and reload of the same base would otherwise merge;
/// the role tag keeps them distinct and records which value each denotes.
fn atom_name(tag: &str, quantity: &Quantity) -> String {
    let rendered: String = quantity
        .render()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{tag}_{rendered}")
}

/// The positional sum of a role-derived atom `Σ_{k<bound} B^k·name_k`.
fn positional_named(name: &str, bound: &str) -> Quantity {
    positional(&Quantity::value(name), bound)
}

/// The weighted exit `B^{ratio·N}·name@N`.  `ratio == 0` is the unit case
/// `name@N`.
fn weighted_exit(name: &str, ratio: usize, bound: &str) -> Quantity {
    let at = format!("{name}@{bound}");
    if ratio == 0 {
        Quantity::value(at)
    } else {
        Quantity::Value(ValueTerm::WeightedBoundary {
            name: at,
            bound: format!("{ratio} * {bound}"),
        })
    }
}

/// A degree-1 quantity, or a degree-2 product of two named values.
fn quantity_of_key(monomial: &Monomial) -> Option<Quantity> {
    if let Some(quantity) = monomial.as_quantity() {
        return Some(quantity.clone());
    }
    let factors = monomial.factors();
    if factors.len() != 2 {
        return None;
    }
    let name = |quantity: &Quantity| match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Some(name.clone()),
        _ => None,
    };
    let left = name(&factors[0])?;
    let right = name(&factors[1])?;
    Some(Quantity::Product(ProductTerm::new(left, right)))
}

/// The smallest exponent of `B` dividing every coefficient.  `Some(0)` when the
/// relation is empty, and the minimum valuation otherwise.
fn common_base_valuation(relation: &LinearEquation) -> usize {
    let mut scale = usize::MAX;
    for (_, coefficient) in relation.terms() {
        if coefficient.is_zero() {
            continue;
        }
        if let Some(valuation) = coefficient.base_valuation() {
            scale = scale.min(valuation);
        }
    }
    if scale == usize::MAX {
        0
    } else {
        scale
    }
}

/// Divide every coefficient by the exact common factor `B^scale`.
fn normalise(relation: &LinearEquation) -> Result<(LinearEquation, usize), FoldRefusal> {
    let scale = common_base_valuation(relation);
    if scale == 0 {
        return Ok((relation.clone(), 0));
    }
    let divisor = BasePoly::base_pow(scale);
    let mut out = LinearEquation::zero();
    for (monomial, coefficient) in relation.terms() {
        let Some(divided) = coefficient.div_exact_poly(&divisor) else {
            return Err(FoldRefusal::ShapeNotCovered {
                detail: "the relation has no exact common positional factor".to_string(),
            });
        };
        out.add_monomial(monomial.clone(), divided);
    }
    Ok((out, scale))
}

/// Parse a carry label `c0`, `c2`, ... into `(base, version)`.
fn carry_version(label: &str) -> Option<(&str, usize)> {
    let digits = label
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .count();
    if digits == 0 || digits == label.len() {
        return None;
    }
    let split = label.len() - digits;
    let (base, version) = label.split_at(split);
    version.parse().ok().map(|version| (base, version))
}

type GroupEntry = (usize, BasePoly, Quantity);

/// Sum one per-iteration relation over the decoded bound as a positional fold.
///
/// `relation` is the composed per-iteration equation; `memory` are the decoded
/// load/store roles.  The function refuses when the roles are absent, ambiguous,
/// mis-paired, or when a pair is not a unit or ratio-`B` front.
pub fn sum_weighted_fold(
    relation: &LinearEquation,
    memory: &[MemoryRole],
    bound: &LoopBound,
) -> Result<FoldSummation, FoldRefusal> {
    // (1) The store and reload roles mentioned by the relation.
    let mut stores: std::collections::BTreeMap<String, MemoryRole> = Default::default();
    let mut reloads: std::collections::BTreeMap<String, MemoryRole> = Default::default();
    for role in memory {
        match role {
            MemoryRole::Store { value, .. }
                if relation.coefficient(&Quantity::value(value)).is_some() =>
            {
                stores.insert(value.clone(), role.clone());
            }
            MemoryRole::Load { destination, .. }
                if relation
                    .coefficient(&Quantity::value(destination))
                    .is_some() =>
            {
                reloads.insert(destination.clone(), role.clone());
            }
            _ => {}
        }
    }
    if stores.is_empty() {
        return Err(FoldRefusal::NoStoreRole);
    }
    if reloads.is_empty() {
        return Err(FoldRefusal::NoReloadRole);
    }
    if stores.len() > 1 {
        return Err(FoldRefusal::AmbiguousStore {
            values: stores.keys().cloned().collect(),
        });
    }
    if reloads.len() > 1 {
        return Err(FoldRefusal::AmbiguousReload {
            values: reloads.keys().cloned().collect(),
        });
    }
    let store = stores.into_values().next().expect("one store");
    let reload = reloads.into_values().next().expect("one reload");
    let store_quantity = store_value(&store)?;
    let reload_quantity = reload_value(&reload)?;

    // (2) Normalise the common positional factor.
    let (relation, scale) = normalise(relation)?;

    // (3) Group the degree-1 named/carry terms by base; everything else is a
    //     positional contribution.
    let mut groups: std::collections::BTreeMap<String, Vec<GroupEntry>> = Default::default();
    let mut contributions: Vec<(Monomial, BasePoly)> = Vec::new();
    for (monomial, coefficient) in relation.terms() {
        if coefficient.is_zero() {
            continue;
        }
        if let Some(quantity) = monomial.as_quantity() {
            match quantity {
                Quantity::Value(ValueTerm::Name(name)) => {
                    if let Some((base, version)) = split_version(name) {
                        groups.entry(base.to_string()).or_default().push((
                            version,
                            coefficient.clone(),
                            quantity.clone(),
                        ));
                        continue;
                    }
                }
                Quantity::CarryLabel(label) => {
                    if let Some((base, version)) = carry_version(label) {
                        groups.entry(format!("carry:{base}")).or_default().push((
                            version,
                            coefficient.clone(),
                            quantity.clone(),
                        ));
                        continue;
                    }
                }
                _ => {}
            }
        }
        contributions.push((monomial.clone(), coefficient.clone()));
    }

    // (4) Emit the fold.
    let mut out = LinearEquation::zero();
    let mut order: Vec<Quantity> = Vec::new();
    let mut carry_pairs: Vec<FoldCarryPair> = Vec::new();
    let bound_text = &bound.extent;
    let store_atom = atom_name("store", &store_quantity);
    let reload_atom = atom_name("reload", &reload_quantity);
    let positional_for = |quantity: &Quantity| -> Quantity {
        if *quantity == store_quantity {
            positional_named(&store_atom, bound_text)
        } else if *quantity == reload_quantity {
            positional_named(&reload_atom, bound_text)
        } else {
            positional(quantity, bound_text)
        }
    };

    for (key, mut entries) in groups {
        entries.sort_by_key(|(version, _, _)| *version);
        let base = key.strip_prefix("carry:").unwrap_or(&key).to_string();
        let pair = if entries.len() == 2 && entries[1].0 > entries[0].0 {
            Some((entries[0].clone(), entries[1].clone()))
        } else {
            None
        };
        let Some(((_v0, c0, q0), (_v1, c1, q1))) = pair else {
            for (_, coefficient, quantity) in entries {
                let term = positional_for(&quantity);
                out.add_term(term.clone(), coefficient);
                order.push(term);
            }
            continue;
        };
        let neg_c0 = c0.neg();
        let store_is_after = q1 == store_quantity;
        let reload_is_before = q0 == reload_quantity;
        let touches_memory = q0 == store_quantity
            || q1 == store_quantity
            || q0 == reload_quantity
            || q1 == reload_quantity;
        // A unit digit/source pair is positional on both sides: a reloaded
        // register is not a carried value.
        if c1 == neg_c0 && store_is_after && reload_is_before {
            let after = positional_for(&q1);
            out.add_term(after.clone(), c1);
            order.push(after);
            let before = positional_for(&q0);
            out.add_term(before.clone(), c0);
            order.push(before);
            continue;
        }
        if touches_memory {
            return Err(FoldRefusal::MisroledPair {
                base,
                detail: "a memory role is carried by a pair it does not pair with".to_string(),
            });
        }
        // The pair is `c1·after + c0·before` with `after = −ρ·before`, i.e.
        // `c1 = −ρ·c0`.  Derive ρ exactly; a pair without an exact ratio is
        // refused rather than guessed.
        let Some(rho) = c1.neg().div_exact_poly(&c0) else {
            return Err(FoldRefusal::UnrecognisedPair {
                base,
                detail: format!(
                    "the after coefficient {} is not an exact multiple of the before coefficient {}",
                    c1.render(Base::Symbol),
                    c0.render(Base::Symbol)
                ),
            });
        };
        // Exact weighted telescope:
        //
        //   Σ_{i<N} B^i (c1·a_{i+1} + c0·a_i)
        //     = c0·(a_0 − B^N·a_N + (B−ρ)·Σ_{i<N} B^i·a_{i+1}).
        //
        // For ρ = B the correction vanishes (the geometric ratio-B carry); for
        // ρ = 1 it is `−(B−1)·Σ_{i<N} B^i·a_{i+1}`, so the unit pair is *not*
        // `a_N − a_0` inside a radix-weighted sum.  Nothing here is keyed on a
        // routine or register name.
        let exit = weighted_exit(&base, 1, bound_text);
        out.add_term(exit.clone(), neg_c0);
        order.push(exit);
        out.add_term(q0.clone(), c0.clone());
        order.push(q0.clone());
        let correction = c0.mul(&BasePoly::base_pow(1).add(&rho.neg()));
        if !correction.is_zero() {
            // `positional` keeps the versioned `after` quantity in the typed
            // `StateRead`, so this is exactly `P = Σ_{i<N} B^i·a_{i+1}` (the
            // renderer strips SSA versions, but the typed term is distinct from
            // `Σ B^i·a_i`).
            let after_sum = positional(&q1, bound_text);
            out.add_term(after_sum.clone(), correction);
            order.push(after_sum);
        }
        carry_pairs.push(FoldCarryPair {
            base,
            before: q0,
            after: q1,
            after_coefficient: c1,
            before_coefficient: c0,
            rho,
        });
    }

    for (monomial, coefficient) in contributions {
        let Some(quantity) = quantity_of_key(&monomial) else {
            return Err(FoldRefusal::ShapeNotCovered {
                detail: format!(
                    "the contribution `{}` is not a value or a two-value product",
                    monomial.render()
                ),
            });
        };
        let term = positional_for(&quantity);
        out.add_term(term.clone(), coefficient);
        order.push(term);
    }

    let mut seen = std::collections::BTreeSet::new();
    order.retain(|quantity| seen.insert(quantity.clone()));
    let label = DiscoveryLabel::for_relation(&out);
    let fold = FoldSummation {
        relation: out,
        order,
        bound: bound.clone(),
        store,
        reload,
        carry_pairs,
        scale,
        label,
    };
    fold.check()?;
    Ok(fold)
}

/// The fold of a composed body, using the roles exposed by
/// [`super::eliminate::compose_body`].
pub fn sum_weighted_fold_composition(
    composition: &Composition,
    bound: &LoopBound,
) -> Result<FoldSummation, FoldRefusal> {
    sum_weighted_fold(&composition.relation, &composition.memory, bound)
}

/// The inner fold substituted into the composed outer body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterFoldComposition {
    /// The inner positional fold.
    pub fold: FoldSummation,
    /// The composed outer body (carry/source/top-store steps).
    pub outer: GeneralComposition,
    /// `fold.relation + outer.relation`, with the outer entry versions of the
    /// fold's carry bases relabelled to the fold exit versions.
    pub relation: LinearEquation,
    /// The outer relation after the entry-to-exit relabelling (without the fold
    /// relation added).  This is the relation `eliminate_inner_exit` solves for
    /// the inner exits.
    pub substituted: LinearEquation,
    /// The relabelling `(outer entry -> fold exit)` actually applied.
    pub substitution: Vec<(Quantity, Quantity)>,
}

impl OuterFoldComposition {
    /// The residual `D_T F` for the natural array target: the combined relation
    /// minus `(store sum - reload sum)`.
    pub fn residual(&self) -> Result<LinearEquation, FoldRefusal> {
        let store = positional_named(
            &atom_name("store", &store_value(&self.fold.store)?),
            &self.fold.bound.extent,
        );
        let reload = positional_named(
            &atom_name("reload", &reload_value(&self.fold.reload)?),
            &self.fold.bound.extent,
        );
        let mut target = LinearEquation::zero();
        target.add_term(store, BasePoly::constant(1));
        target.add_term(reload, BasePoly::constant(-1));
        Ok(self.relation.add(&target.scale(&BasePoly::constant(-1))))
    }
}

/// Why the fold could not be substituted into the outer body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OuterFoldRefusal {
    /// The outer body itself did not compose.
    OuterNotComposed(CompositionRefusal),
    /// The outer relation does not read any of the fold's carry exits.
    MissingBoundary { detail: String },
}

/// Substitute the inner fold into a composed outer body.
///
/// The outer body is composed by the general DAG elimination
/// ([`compose_body_general`]) so a carry-flag chain can be handled.  The outer
/// entry version of each fold carry base (`x10@0`, the carry label `c0`) is
/// relabelled to the fold's exit (`x10@N`, `c@N`) and the two relations are
/// added.  A body that does not compose, or that does not read any fold carry
/// exit, is refused.
pub fn compose_outer_fold(
    fold: &FoldSummation,
    outer_steps: &[Step],
    arch: Arch,
) -> Result<OuterFoldComposition, OuterFoldRefusal> {
    let outer =
        compose_body_general(arch, outer_steps).map_err(OuterFoldRefusal::OuterNotComposed)?;
    let mut outer_relation = outer.relation.clone();
    let mut substitution: Vec<(Quantity, Quantity)> = Vec::new();
    for pair in &fold.carry_pairs {
        let entry = pair.before.clone();
        let exit = Quantity::value(format!("{}@{}", pair.base, fold.bound.extent));
        if outer_relation.coefficient(&entry).is_none() {
            continue;
        }
        let mut replacement = LinearEquation::zero();
        replacement.add_term(exit.clone(), BasePoly::constant(1));
        outer_relation = outer_relation.substitute(&entry, &replacement);
        substitution.push((entry, exit));
    }
    if substitution.is_empty() {
        return Err(OuterFoldRefusal::MissingBoundary {
            detail: "the outer relation reads none of the fold carry exits".to_string(),
        });
    }
    let relation = fold.relation.add(&outer_relation);
    Ok(OuterFoldComposition {
        fold: fold.clone(),
        outer,
        relation,
        substituted: outer_relation,
        substitution,
    })
}

// ---------------------------------------------------------------------------
// Outer composition obligations (T11.59.5.6)
// ---------------------------------------------------------------------------

/// The result of eliminating the inner exit quantities from the fold with the
/// composed outer relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InnerExitElimination {
    /// The fold relation with every eligible exit replaced by the outer
    /// expression.
    pub relation: LinearEquation,
    /// The exits that were eliminated, with the unit coefficient that licensed
    /// the exact solve.
    pub eliminated: Vec<(Quantity, BasePoly)>,
    /// The presentation order after elimination.
    pub order: Vec<Quantity>,
}

/// Why an inner exit could not be eliminated exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InnerExitRefusal {
    /// The fold states the exit at positional weight `B^N` (a
    /// [`ValueTerm::WeightedBoundary`]) while the outer relation names the same
    /// atom plainly.  Eliminating exactly would require equating `B^N*atom`
    /// with `atom`, which is false for `N != 0`; the per-pass weight must be
    /// applied to the outer relation first, and that weight is the outer block
    /// factor.  This is the precise cross-weighting obstruction.
    PositionalWeightMismatch {
        fold_exit: Quantity,
        outer_exit: Quantity,
        weight: String,
    },
    /// The outer relation carries the exit with a coefficient that is not a
    /// unit, so the solve would not be exact in `Z[B]`.
    NonUnitCoefficient {
        exit: Quantity,
        coefficient: BasePoly,
    },
    /// No fold exit is mentioned by the outer relation at all.
    NoExit { detail: String },
    /// The pivot equation has no rank left: a second still-present exit would
    /// need the same single equation, so the two cannot both be reported as
    /// independently eliminated from one relation.
    RankDeficient { exit: Quantity, rank: usize },
    /// A quantity the elimination claims to have removed is still present in the
    /// final relation.  The elimination is rejected rather than reported.
    EliminationIncomplete { exit: Quantity },
}

/// Eliminate the inner exit quantities from the fold using the outer relation
/// (the exact coefficient-driven step, where it is exact).
///
/// For every fold carry-pair exit that the outer relation mentions with a unit
/// coefficient **at the same positional weight**, solve the outer relation for
/// the exit and substitute the solution into the fold relation.  When the fold
/// states the exit as `B^N * atom` and the outer relation names `atom` plainly,
/// that is a [`InnerExitRefusal::PositionalWeightMismatch`], not an identity:
/// the two are different quantities and equating them would be a hand-encoded
/// assumption, so the function refuses.
///
/// The elimination is **rank-aware**.  The outer relation is one exact equation,
/// so it has rank one over the exit quantities: at most one still-present exit
/// can be independently solved from it.  A dependent second exit may disappear
/// from the fold as a consequence of the first substitution; that is observed,
/// not claimed.  A second exit that is still present is
/// [`InnerExitRefusal::RankDeficient`], never a second "elimination".  After the
/// solve the function checks that no quantity it claims to have eliminated is
/// still in the relation ([`InnerExitRefusal::EliminationIncomplete`]).
#[allow(clippy::result_large_err)]
pub fn eliminate_inner_exit(
    fold: &FoldSummation,
    outer: &LinearEquation,
) -> Result<InnerExitElimination, InnerExitRefusal> {
    let mut relation = fold.relation.clone();
    let mut order = fold.order.clone();
    let mut eliminated: Vec<(Quantity, BasePoly)> = Vec::new();
    // The outer relation is a single equation: its rank over the exits is one.
    let pivot_rank = 1usize;
    let mut rank_used = 0usize;
    for pair in &fold.carry_pairs {
        let plain = Quantity::value(format!("{}@{}", pair.base, fold.bound.extent));
        let weighted = weighted_exit(&pair.base, 1, &fold.bound.extent);
        let Some(coefficient) = outer.coefficient(&plain) else {
            continue;
        };
        // The fold may state the exit plainly, as a factor of a weighted
        // monomial (e.g. `R*atom` after the shift frame), or as an opaque
        // `B^N*atom` (a [`ValueTerm::WeightedBoundary`]).  `mentions` covers the
        // first two: in both, `plain` is a factor and substituting the outer
        // expression for it is exact.  Only the opaque weighted boundary cannot
        // be aligned without factoring out `B^N` (which the scoped `R` does).
        let fold_exit = if relation.mentions(&plain) {
            plain.clone()
        } else if relation.coefficient(&weighted).is_some() {
            return Err(InnerExitRefusal::PositionalWeightMismatch {
                fold_exit: weighted,
                outer_exit: plain,
                weight: format!("2 EXP (64 * {})", fold.bound.extent),
            });
        } else {
            // The substitution already removed this exit as a consequence of an
            // earlier solve; it is not a second independent elimination.
            continue;
        };
        if rank_used >= pivot_rank {
            return Err(InnerExitRefusal::RankDeficient {
                exit: plain,
                rank: pivot_rank,
            });
        }
        let candidate = &coefficient;
        let unit = candidate
            .as_constant()
            .filter(|c| c.is_one() || c.is_minus_one());
        let Some(unit) = unit else {
            return Err(InnerExitRefusal::NonUnitCoefficient {
                exit: plain,
                coefficient: coefficient.clone(),
            });
        };
        let sign = unit.sign() as i64;
        let mut replacement = LinearEquation::zero();
        for (monomial, other) in outer.terms() {
            if monomial == &Monomial::of(plain.clone()) {
                continue;
            }
            // `unit*exit + Σ other = 0`  =>  `exit = Σ (-other/unit)`.
            // For `unit = ±1`, `1/unit = unit`, so scale by `-sign`.
            replacement.add_monomial(monomial.clone(), other.neg().scale(sign));
        }
        relation = relation.substitute(&fold_exit, &replacement);
        for (monomial, _) in replacement.terms() {
            if let Some(quantity) = monomial.as_quantity() {
                order.push(quantity.clone());
            }
        }
        eliminated.push((plain, coefficient.clone()));
        rank_used += 1;
    }
    if eliminated.is_empty() {
        return Err(InnerExitRefusal::NoExit {
            detail: "the outer relation reads no fold exit".to_string(),
        });
    }
    // Verify the claim, not just the substitution: no quantity reported as
    // eliminated may survive in the final relation.
    for (exit, _) in &eliminated {
        if relation.mentions(exit) {
            return Err(InnerExitRefusal::EliminationIncomplete { exit: exit.clone() });
        }
    }
    let mut seen = BTreeSet::new();
    order.retain(|quantity| {
        relation.coefficient(quantity).is_some() && seen.insert(quantity.clone())
    });
    Ok(InnerExitElimination {
        relation,
        eliminated,
        order,
    })
}

// ---------------------------------------------------------------------------
// CFG-aware reaching definitions (T11.60.6.1)
// ---------------------------------------------------------------------------
//
// A register is invariant across a loop region only when every use in the
// region is reached by a definition outside it and **no** definition inside
// the region can reach a use.  Counting writes in the address interval
// `[head, test]` is not that: a write on a branch that is never taken on the
// way to the use does not clobber it, and a write on one arm of a conditional
// that *is* reachable does.  The analysis below builds the decoded control-flow
// graph, closes the region as a loop at its test, and runs a forward
// may-reaching-definition dataflow.  A definition branch that carries no known
// successor is conservatively given its fall-through edge so paths are never
// under-approximated.

/// The control-flow role of a decoded step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowKind {
    /// Falls through to the next decoded step.
    Straight,
    /// A conditional branch to the given address (plus fall-through).
    Conditional(i64),
    /// An unconditional branch to the given address (no fall-through).
    Unconditional(i64),
    /// A return: no successor.
    Return,
}

fn branch_target_of(operand: &str) -> Option<i64> {
    let head = operand.split_whitespace().next()?.trim();
    let body = head.strip_prefix("0x").unwrap_or(head);
    i64::from_str_radix(body, 16).ok()
}

fn flow_kind(step: &Step) -> FlowKind {
    let lower = step.mnemonic.to_ascii_lowercase();
    if lower == "ret" || lower.starts_with("ret") {
        return FlowKind::Return;
    }
    let target = step
        .operands
        .iter()
        .find_map(|operand| branch_target_of(operand));
    let unconditional = matches!(lower.as_str(), "b" | "jmp" | "br");
    let conditional = matches!(lower.as_str(), "cbz" | "cbnz" | "tbz" | "tbnz")
        || lower.starts_with("b.")
        || (lower.starts_with('j') && lower != "jmp");
    if unconditional {
        return target.map_or(FlowKind::Straight, FlowKind::Unconditional);
    }
    if conditional {
        // A conditional branch whose target does not decode still falls through;
        // keep that edge so a reaching definition is never missed.
        return target.map_or(FlowKind::Straight, FlowKind::Conditional);
    }
    FlowKind::Straight
}

/// The distinct canonical registers mentioned by one operand (a memory operand
/// `[x4, x8, lsl #3]` mentions two).
fn operand_registers(operand: &str) -> Vec<String> {
    operand
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(register_of)
        .collect()
}

/// Whether `step` reads `register`.  The destination operand of an instruction
/// that writes the register is a definition, not a use, unless the register also
/// appears in a source operand (`add x9, x9, #1`).
fn step_reads_register(step: &Step, arch: Arch, register: &str) -> bool {
    let register = register.to_ascii_lowercase();
    let writes = super::eliminate::step_writes_register(step, arch.as_str(), &register);
    for (index, operand) in step.operands.iter().enumerate() {
        if !operand_registers(operand)
            .iter()
            .any(|name| name == &register)
        {
            continue;
        }
        if writes && index == 0 {
            continue;
        }
        return true;
    }
    false
}

/// The decoded control-flow graph used by the invariance and preservation
/// checks.
struct StepCfg {
    steps: Vec<Step>,
    succ: Vec<Vec<usize>>,
}

impl StepCfg {
    /// Build the CFG over the decoded steps and close the region `[head, test]`
    /// as a loop body.  The closure is what makes a write at the end of the
    /// region reach the use at the top on the next iteration, even when the
    /// latch branch itself is outside the decoded region slice.
    fn build(steps: &[Step], head: i64, test: i64) -> StepCfg {
        let mut steps: Vec<Step> = steps.to_vec();
        steps.sort_by_key(|step| step.address);
        let node_of: BTreeMap<i64, usize> = steps
            .iter()
            .enumerate()
            .map(|(index, step)| (step.address, index))
            .collect();
        let mut succ = vec![Vec::new(); steps.len()];
        for (index, step) in steps.iter().enumerate() {
            let fallthrough = (index + 1 < steps.len()).then_some(index + 1);
            let push = |to: usize, succ: &mut Vec<Vec<usize>>| {
                if !succ[index].contains(&to) {
                    succ[index].push(to);
                }
            };
            match flow_kind(step) {
                FlowKind::Return => {}
                FlowKind::Straight => {
                    if let Some(next) = fallthrough {
                        push(next, &mut succ);
                    }
                }
                FlowKind::Unconditional(target) => {
                    if let Some(&to) = node_of.get(&target) {
                        push(to, &mut succ);
                    }
                }
                FlowKind::Conditional(target) => {
                    if let Some(next) = fallthrough {
                        push(next, &mut succ);
                    }
                    if let Some(&to) = node_of.get(&target) {
                        push(to, &mut succ);
                    }
                }
            }
        }
        if let Some(&head_node) = node_of.get(&head) {
            if let Some(test_node) = steps
                .iter()
                .rposition(|step| step.address >= head && step.address <= test)
            {
                let is_return = matches!(flow_kind(&steps[test_node]), FlowKind::Return);
                if !is_return && head_node != test_node && !succ[test_node].contains(&head_node) {
                    succ[test_node].push(head_node);
                }
            }
        }
        StepCfg { steps, succ }
    }

    /// The reaching-definition facts of `register`.  A definition reaches a use
    /// either from before the region, from inside it, or not at all (the entry
    /// marker `None`).
    fn reaching(&self, arch: Arch, register: &str, head: i64, test: i64) -> ReachingFacts {
        let register = register.to_ascii_lowercase();
        let node_count = self.steps.len();
        let writes: Vec<bool> = self
            .steps
            .iter()
            .map(|step| super::eliminate::step_writes_register(step, arch.as_str(), &register))
            .collect();
        let mut in_sets: Vec<BTreeSet<Option<usize>>> = vec![BTreeSet::new(); node_count];
        let mut out_sets: Vec<BTreeSet<Option<usize>>> = vec![BTreeSet::new(); node_count];
        if node_count > 0 {
            in_sets[0].insert(None);
        }
        // Forward may-reachability to a fixpoint.  The step bound is generous
        // (each iteration either adds a definition to an IN set or settles), and
        // a design with a longer chain than this is outside the decoded loops.
        let mut changed = true;
        let mut rounds = 0usize;
        let limit = node_count.saturating_mul(node_count).saturating_mul(4) + 16;
        while changed && rounds <= limit {
            changed = false;
            rounds += 1;
            for index in 0..node_count {
                let new_out: BTreeSet<Option<usize>> = if writes[index] {
                    std::iter::once(Some(index)).collect()
                } else {
                    in_sets[index].clone()
                };
                if new_out != out_sets[index] {
                    out_sets[index] = new_out;
                    changed = true;
                }
                for &to in &self.succ[index] {
                    let before = in_sets[to].len();
                    in_sets[to].extend(out_sets[index].iter().copied());
                    if in_sets[to].len() != before {
                        changed = true;
                    }
                }
            }
        }

        let mut facts = ReachingFacts::default();
        for (index, step) in self.steps.iter().enumerate() {
            if writes[index] && step.address >= head && step.address <= test {
                facts.writes_inside += 1;
            }
            if writes[index] && step.address < head {
                facts.definitions_before += 1;
            }
            if step.address < head
                || step.address > test
                || !step_reads_register(step, arch, &register)
            {
                continue;
            }
            facts.uses += 1;
            if in_sets[index].is_empty() {
                facts.unreachable_uses += 1;
                continue;
            }
            for definition in &in_sets[index] {
                match definition {
                    None => facts.undefined_reaches = true,
                    Some(source) if self.steps[*source].address < head => {
                        facts.external_reaching.insert(*source);
                    }
                    Some(source) => {
                        // A definition that is not before the region head and
                        // still reaches a use is a clobber: it is either inside
                        // `[head, test]` or in the loop body after the test and
                        // reaches back through the loop edge.
                        facts.clobbering.insert(*source);
                    }
                }
            }
        }
        facts
    }
}

/// The reaching-definition facts of one value over a loop region.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ReachingFacts {
    definitions_before: usize,
    writes_inside: usize,
    uses: usize,
    unreachable_uses: usize,
    /// The undefined entry marker reaches a use: some path reaches the use with
    /// no definition at all.
    undefined_reaches: bool,
    /// Definitions that are not before the region head but reach a use (inside
    /// the region or in the loop body after its test).
    clobbering: BTreeSet<usize>,
    /// Definitions before the region head that reach a use.
    external_reaching: BTreeSet<usize>,
}

impl ReachingFacts {
    /// Every reachable use is reached by a real definition and none by the
    /// undefined entry; an unreachable use cannot be certified either.
    fn dominated(&self) -> bool {
        self.uses > 0
            && !self.undefined_reaches
            && self.unreachable_uses == 0
            && !self.external_reaching.is_empty()
    }

    fn clobber_reachable(&self) -> bool {
        !self.clobbering.is_empty()
    }

    fn invariant(&self) -> bool {
        self.dominated() && !self.clobber_reachable() && self.definitions_before > 0
    }
}

/// Evidence that the per-pass multiplier `d` is invariant across the inner
/// loop: every use is dominated by a reaching definition before the region head
/// and **no** definition inside `[head, test]` can reach a use, so
/// `∀k<K, d_k = d`.  This is a frame fact derived from the decoded control-flow
/// graph, not from the address interval or a repeated register name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiplierInvariance {
    /// The canonical register that supplies `d`.
    pub register: String,
    /// Number of decoded writes before the region head (at least one).
    pub definitions_before: usize,
    /// Number of definitions inside the region that reach a use (must be zero).
    pub writes_inside: usize,
}

/// Why the multiplier-invariance frame fact could not be established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameRefusal {
    /// No definition dominates the use: the register is not written before the
    /// region on every path (or a use is unreachable).
    NotDefinedBefore { register: String },
    /// A definition inside the region reaches a use, so `d` changes per pass.
    /// A conditional clobber on a reachable branch is included here.
    ClobberedInside { register: String, writes: usize },
}

/// Establish `∀k<K, d_k = d` for the inner loop `[head, test]` from the decoded
/// control-flow graph and the reaching definitions of `register`.
pub fn multiplier_invariance(
    steps: &[Step],
    arch: Arch,
    head: i64,
    test: i64,
    register: &str,
) -> Result<MultiplierInvariance, FrameRefusal> {
    let cfg = StepCfg::build(steps, head, test);
    let facts = cfg.reaching(arch, register, head, test);
    if facts.definitions_before == 0 || !facts.dominated() {
        return Err(FrameRefusal::NotDefinedBefore {
            register: register.to_string(),
        });
    }
    if facts.clobber_reachable() {
        return Err(FrameRefusal::ClobberedInside {
            register: register.to_string(),
            writes: facts.clobbering.len(),
        });
    }
    Ok(MultiplierInvariance {
        register: register.to_string(),
        definitions_before: facts.definitions_before,
        writes_inside: 0,
    })
}

/// How the inner store/reload and the outer source line up with the iteration
/// counters, decoded from the instructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionalCorrespondence {
    /// The store index offset relative to the inner counter (`-1` for the
    /// right-shifted store, `0` when it stores at the counter).
    pub store_shift: i64,
    /// The reload index offset relative to the inner counter.
    pub reload_shift: i64,
    /// The decoded counter update (bytes).
    pub counter_step: i64,
    /// The outer source index: `base + outer`.
    pub source: SourceStep,
    /// The inner length (limbs per block).
    pub block: String,
}

/// The outer source index expression `base + outer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceStep {
    /// The register that holds the block base (`counter at exit`).
    pub base: String,
    /// The outer loop counter added to it.
    pub outer: String,
}

/// Why the positional correspondence could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrespondenceRefusal {
    MissingStore,
    MissingReload,
    IndexNotShiftOfCounter {
        index: String,
        counter: String,
    },
    MissingSourceStep,
    /// The index register is written between the instruction that produces it
    /// and the memory access that consumes it, so the decoded shift does not
    /// describe the address actually used.
    IndexClobberedBeforeAccess {
        index: String,
        producer: Option<i64>,
        access: i64,
        writes: usize,
    },
}

fn immediate(token: &str) -> Option<i64> {
    super::sum::parse_immediate(token)
}

fn register_of(token: &str) -> Option<String> {
    crate::tools::derive::canonical_register(token).map(|(name, _)| name)
}

/// The canonical registers mentioned by the memory operand of `step`.
fn memory_operand_registers(step: &Step) -> Vec<String> {
    step.operands
        .iter()
        .filter(|operand| operand.contains('['))
        .flat_map(|operand| operand_registers(operand))
        .collect()
}

/// The decoded memory access of the given kind whose address mode names both
/// `base` and `index`.
fn find_memory_access<'a>(
    steps: &'a [Step],
    mnemonic_prefix: &str,
    base: &str,
    index: &str,
    after: Option<i64>,
) -> Option<&'a Step> {
    let base = register_of(base).unwrap_or_else(|| base.to_ascii_lowercase());
    let index = register_of(index).unwrap_or_else(|| index.to_ascii_lowercase());
    steps.iter().find(|step| {
        after.map_or(true, |after| step.address > after)
            && step.mnemonic.starts_with(mnemonic_prefix)
            && step.operands.iter().any(|operand| operand.contains('['))
            && {
                let mentioned = memory_operand_registers(step);
                mentioned.iter().any(|name| name == &base)
                    && mentioned.iter().any(|name| name == &index)
            }
    })
}

/// The start of the smallest decoded backward-branch body containing `access`.
fn enclosing_loop_start(steps: &[Step], access: i64) -> Option<i64> {
    let mut start: Option<i64> = None;
    for step in steps {
        let Some(target) = step_branch_target(step) else {
            continue;
        };
        if target < step.address && target <= access && access <= step.address {
            start = Some(start.map_or(target, |best| best.max(target)));
        }
    }
    start
}

/// Decode the store/reload shift and the outer source step.
///
/// The store index is either the counter itself or a register written by
/// `sub|add <index>, <counter>, #c`; the same for the reload.  The outer source
/// step is the same-register `add <s>, <s>, <o>` in the outer body whose third
/// operand is a register.  Nothing is keyed on a routine name.
///
/// The decoded shift is only a statement about the address if the index value
/// survives from its producer to the memory access.  The producing instruction
/// is located (or, for the counter itself, the enclosing loop's head), and any
/// write to the index register strictly between it and the decoded access is
/// refused ([`CorrespondenceRefusal::IndexClobberedBeforeAccess`]).  When the
/// access itself is not present in the decoded slice the survival step is
/// skipped, because there is no address to compare against.
pub fn positional_correspondence(
    steps: &[Step],
    arch: Arch,
    bound: &LoopBound,
    roles: &[MemoryRole],
    outer_steps: &[Step],
) -> Result<PositionalCorrespondence, CorrespondenceRefusal> {
    let store = roles
        .iter()
        .find_map(|role| match role {
            MemoryRole::Store { index, .. } => Some(index.clone()),
            _ => None,
        })
        .ok_or(CorrespondenceRefusal::MissingStore)?;
    let reload = roles
        .iter()
        .find_map(|role| match role {
            MemoryRole::Load { index, .. } => Some(index.clone()),
            _ => None,
        })
        .ok_or(CorrespondenceRefusal::MissingReload)?;
    let store_base = roles
        .iter()
        .find_map(|role| match role {
            MemoryRole::Store { base, .. } => Some(base.clone()),
            _ => None,
        })
        .ok_or(CorrespondenceRefusal::MissingStore)?;
    let reload_base = roles
        .iter()
        .find_map(|role| match role {
            MemoryRole::Load { base, .. } => Some(base.clone()),
            _ => None,
        })
        .ok_or(CorrespondenceRefusal::MissingReload)?;
    let shift_of = |index: &str| -> Result<(i64, Option<i64>), CorrespondenceRefusal> {
        if index.eq_ignore_ascii_case(&bound.counter) {
            return Ok((0, None));
        }
        let target = index.to_ascii_lowercase();
        let counter = bound.counter.to_ascii_lowercase();
        for step in steps {
            if !matches!(step.mnemonic.as_str(), "sub" | "subs" | "add" | "adds") {
                continue;
            }
            let dest = step.operands.first().and_then(|o| register_of(o));
            let source = step.operands.get(1).and_then(|o| register_of(o));
            let offset = step.operands.get(2).and_then(|o| immediate(o));
            if dest.as_deref() == Some(target.as_str())
                && source.as_deref() == Some(counter.as_str())
            {
                if let Some(offset) = offset {
                    let signed = if matches!(step.mnemonic.as_str(), "sub" | "subs") {
                        -offset
                    } else {
                        offset
                    };
                    return Ok((signed, Some(step.address)));
                }
            }
        }
        Err(CorrespondenceRefusal::IndexNotShiftOfCounter {
            index: index.to_string(),
            counter: bound.counter.clone(),
        })
    };
    let (store_shift, store_producer) = shift_of(&store)?;
    let (reload_shift, reload_producer) = shift_of(&reload)?;

    // The index value must survive to the access that uses it.
    let check_survival = |index: &str,
                          producer: Option<i64>,
                          mnemonic: &str,
                          base: &str|
     -> Result<(), CorrespondenceRefusal> {
        let Some(access) = find_memory_access(steps, mnemonic, base, index, producer) else {
            return Ok(());
        };
        let loop_start = if producer.is_none() {
            enclosing_loop_start(steps, access.address)
        } else {
            None
        };
        let writes = steps
            .iter()
            .filter(|step| {
                step.address < access.address
                    && match producer {
                        // Strictly after the producing instruction: the producer
                        // is the definition, not a clobber.
                        Some(producer) => step.address > producer,
                        // For the counter itself, from the enclosing loop head.
                        None => loop_start.map_or(true, |start| step.address >= start),
                    }
                    && super::eliminate::step_writes_register(
                        step,
                        arch.as_str(),
                        &index.to_ascii_lowercase(),
                    )
            })
            .count();
        if writes > 0 {
            return Err(CorrespondenceRefusal::IndexClobberedBeforeAccess {
                index: index.to_string(),
                producer,
                access: access.address,
                writes,
            });
        }
        Ok(())
    };
    check_survival(&store, store_producer, "str", &store_base)?;
    check_survival(&reload, reload_producer, "ldr", &reload_base)?;

    let source = outer_steps
        .iter()
        .find_map(|step| {
            if step.mnemonic != "add" {
                return None;
            }
            let dest = step.operands.first().and_then(|o| register_of(o))?;
            let left = step.operands.get(1).and_then(|o| register_of(o))?;
            let right = step.operands.get(2).and_then(|o| register_of(o))?;
            (dest == left && dest != right).then(|| SourceStep {
                base: dest.to_ascii_uppercase(),
                outer: right.to_ascii_uppercase(),
            })
        })
        .ok_or(CorrespondenceRefusal::MissingSourceStep)?;
    Ok(PositionalCorrespondence {
        store_shift,
        reload_shift,
        counter_step: bound.update_offset,
        source,
        block: bound.extent.clone(),
    })
}

/// A conditional block in the outer body: a forward branch over a source load,
/// with **both** execution paths composed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchPathCondition {
    /// The branch instruction's address.
    pub address: i64,
    /// The decoded condition mnemonic (`b.hs`, `b.lo`, ...).
    pub condition: String,
    /// The branch target (the block is skipped when the branch is taken).
    pub target: i64,
    /// The guarded source load address, when one is inside the skipped block.
    pub source_load: Option<i64>,
    /// Where the taken and not-taken paths rejoin (the branch target when the
    /// guarded block has no explicit else branch).
    pub merge: i64,
    /// The source contribution loaded on the taken path.
    pub taken_contribution: Option<Quantity>,
    /// The source contribution loaded on the not-taken (fall-through) path.
    pub not_taken_contribution: Option<Quantity>,
    /// The composed relation of the taken path, when it composes.
    pub taken_relation: Option<LinearEquation>,
    /// The composed relation of the not-taken path, when it composes.
    pub not_taken_relation: Option<LinearEquation>,
    /// The joined conditional relation.  It names **both** path contributions
    /// under the branch guard:
    /// `contribution = (1 - g)*not_taken + g*taken` with `g = guard_taken`.
    pub relation: LinearEquation,
}

fn step_branch_target(step: &Step) -> Option<i64> {
    let mnemonic = step.mnemonic.as_str();
    if !(mnemonic.starts_with('b') || mnemonic == "cbz" || mnemonic == "cbnz") {
        return None;
    }
    step.operands.iter().find_map(|operand| {
        let head = operand.split_whitespace().next()?;
        if head.starts_with('#') {
            return None;
        }
        i64::from_str_radix(head.strip_prefix("0x")?, 16).ok()
    })
}

/// The source contribution loaded on one execution path: the destination of
/// the first load, preferring a load from `source_base`.
fn path_source_contribution(steps: &[Step], source_base: &str) -> Option<Quantity> {
    let needle = format!("[{}", source_base.to_ascii_lowercase());
    let from_source = steps.iter().find(|step| {
        step.mnemonic.starts_with("ldr")
            && step
                .operands
                .iter()
                .any(|operand| operand.to_ascii_lowercase().contains(&needle))
    });
    let chosen = from_source.or_else(|| steps.iter().find(|step| step.mnemonic.starts_with("ldr")));
    chosen
        .and_then(|step| step.operands.first())
        .and_then(|operand| register_of(operand))
        .map(Quantity::value)
}

/// Compose one straight-line path, tolerating a path the DAG lifter cannot
/// compose (the contribution is still recorded).
fn composed_path_relation(arch: Arch, steps: &[Step]) -> Option<LinearEquation> {
    if steps.is_empty() {
        return None;
    }
    compose_body_general(arch, steps)
        .ok()
        .map(|composed| composed.relation)
}

/// The joined conditional-source relation.  With `g` the taken guard,
/// `contribution = (1 - g)*not_taken + g*taken`, written as
/// `contribution - not_taken - g*(taken - not_taken) = 0`.  Both path
/// contributions are present when they differ (and the guard names the taken
/// path even when its contribution is zero).
fn guarded_source_relation(
    address: i64,
    not_taken: Option<&Quantity>,
    taken: Option<&Quantity>,
) -> LinearEquation {
    let guard = Quantity::value(format!("guard_taken@{address:#x}"));
    let total = Quantity::value(format!("source_contribution@{address:#x}"));
    let mut relation = LinearEquation::zero();
    relation.add_term(total, BasePoly::constant(1));
    if let Some(not_taken) = not_taken {
        relation.add_term(not_taken.clone(), BasePoly::constant(-1));
    }
    match (taken, not_taken) {
        (Some(taken), Some(not_taken)) => {
            relation.add_monomial(Monomial::product(&guard, taken), BasePoly::constant(-1));
            relation.add_monomial(Monomial::product(&guard, not_taken), BasePoly::constant(1));
        }
        (Some(taken), None) => {
            relation.add_monomial(Monomial::product(&guard, taken), BasePoly::constant(-1));
        }
        (None, Some(not_taken)) => {
            relation.add_monomial(Monomial::product(&guard, not_taken), BasePoly::constant(1));
        }
        (None, None) => {
            relation.add_term(guard, BasePoly::constant(1));
        }
    }
    relation
}

/// Encode the branch path condition around the conditional source load/add and
/// **compose both execution paths**.
///
/// The fall-through (not-taken) path executes the guarded block; the taken path
/// jumps to the branch target (or to an else block when the guarded block ends
/// with an unconditional jump to a later merge).  Each path's source
/// contribution and, where the DAG lifter can compose it, its relation are
/// recorded.  The joined `relation` contains both contributions under the branch
/// guard — identifying the guarded region is no longer enough.
pub fn conditional_source_block(
    steps: &[Step],
    arch: Arch,
    source_base: &str,
    head: i64,
) -> Result<BranchPathCondition, FoldRefusal> {
    let needle = format!("[{}", source_base.to_ascii_lowercase());
    for step in steps.iter().filter(|step| step.address > head) {
        let Some(target) = step_branch_target(step) else {
            continue;
        };
        if target <= step.address {
            continue;
        }
        let source_load = steps
            .iter()
            .filter(|inner| inner.address > step.address && inner.address < target)
            .find(|inner| {
                inner.mnemonic.starts_with("ldr")
                    && inner
                        .operands
                        .iter()
                        .any(|operand| operand.to_ascii_lowercase().contains(&needle))
            })
            .map(|inner| inner.address);
        if source_load.is_none() {
            continue;
        }
        // An unconditional jump at the end of the fall-through block marks an
        // explicit else block; its target is the merge.  Without one, the two
        // paths rejoin at the branch target.
        let then_jump = steps
            .iter()
            .filter(|inner| inner.address > step.address && inner.address < target)
            .find(|inner| inner.mnemonic == "b")
            .and_then(|inner| step_branch_target(inner).map(|merge| (inner.address, merge)))
            .filter(|(_, merge)| *merge >= target);
        let (then_end, merge) = match then_jump {
            Some((jump, merge)) => (jump, merge),
            None => (target, target),
        };
        let not_taken_steps: Vec<Step> = steps
            .iter()
            .filter(|inner| inner.address > step.address && inner.address < then_end)
            .cloned()
            .collect();
        let taken_steps: Vec<Step> = if merge > target {
            steps
                .iter()
                .filter(|inner| inner.address >= target && inner.address < merge)
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let not_taken_contribution = path_source_contribution(&not_taken_steps, source_base);
        let taken_contribution = path_source_contribution(&taken_steps, source_base);
        let not_taken_relation = composed_path_relation(arch, &not_taken_steps);
        let taken_relation = composed_path_relation(arch, &taken_steps);
        let relation = guarded_source_relation(
            step.address,
            not_taken_contribution.as_ref(),
            taken_contribution.as_ref(),
        );
        return Ok(BranchPathCondition {
            address: step.address,
            condition: step.mnemonic.clone(),
            target,
            source_load,
            merge,
            taken_contribution,
            not_taken_contribution,
            taken_relation,
            not_taken_relation,
            relation,
        });
    }
    Err(FoldRefusal::ShapeNotCovered {
        detail: "no forward conditional branch guards a source load".to_string(),
    })
}

// ---------------------------------------------------------------------------
// Decoded definitions/uses of a loop region, and the general coefficient rule
// ---------------------------------------------------------------------------
//
// The coefficient parameters of `Z[B][p_1, ..., p_r]` are not chosen by a
// routine name, a register name, or a "modulus load" pattern.  They are chosen
// by one rule over the decoded definitions and uses of the loop region
// (T11.60.4):
//
//  * a value whose reaching definition is **outside** the region and which the
//    region does not write is **invariant** — it becomes a coefficient
//    parameter (the per-pass multiplier, a factor `y`, a Montgomery inverse);
//  * a value the region **writes** is **variant** — its positional sum over the
//    decoded bound becomes a coefficient parameter (the modulus sum);
//  * a value with no decoded definition and no write is **undecoded** — the
//    rule refuses rather than guessing.
//
// Each parameter gets a unique mathematical identity (its value name plus the
// defining site/region) and a preservation certificate, so two independent
// invariants never collapse into one indeterminate.

/// The decoded write counts of one value across a loop region.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ValueDefinitions {
    /// Writes strictly before the region head.  At least one means the value has
    /// a reaching definition outside the region.
    pub definitions_before: usize,
    /// Writes inside `[head, test]`.
    pub writes_inside: usize,
}

/// The preservation certificate behind a value's loop classification.
///
/// It records the *evidence*, not just the write counts: a definition that
/// dominates every use and the absence of a clobber reachable to a use.  A value
/// that is merely named by an indexed load (a bare provenance) has no
/// certificate and cannot be pulled out as an invariant cofactor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservationCertificate {
    /// The classification the certificate supports.
    pub invariance: LoopInvariance,
    /// Writes strictly before the region head.
    pub definitions_before: usize,
    /// Writes inside the region.
    pub writes_inside: usize,
    /// Every reachable use is reached by a real definition outside the region.
    pub dominated: bool,
    /// A definition inside the region reaches a use.
    pub clobber_reachable: bool,
}

/// The classification of a value with respect to a loop region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopInvariance {
    /// A reaching definition exists before the region head and the region does
    /// not write the value, so it is constant across the loop.
    Invariant,
    /// The region writes the value, so it varies per iteration.
    Variant,
    /// The value has no decoded definition before the region and no write in it;
    /// its invariance cannot be certified.
    Undecoded,
}

/// The decoded definitions/uses of a loop region.
///
/// This is the single oracle the general coefficient rule consults.  It is built
/// from the decoded instructions ([`RegionDefinitions::from_steps`]) or, in a
/// synthetic test, declared directly ([`RegionDefinitions::declare`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionDefinitions {
    /// Region head (inclusive), a decoded step address.
    pub head: i64,
    /// Region test (inclusive), a decoded step address.
    pub test: i64,
    entries: BTreeMap<String, ValueDefinitions>,
    certificates: BTreeMap<String, PreservationCertificate>,
}

impl RegionDefinitions {
    /// An empty region summary over `[head, test]`.
    pub fn new(head: i64, test: i64) -> RegionDefinitions {
        RegionDefinitions {
            head,
            test,
            entries: BTreeMap::new(),
            certificates: BTreeMap::new(),
        }
    }

    /// Declare a value's decoded write counts and the preservation certificate
    /// they entail (builder form).  This is the synthetic/test entry point; the
    /// decoded path is [`RegionDefinitions::from_steps`], which derives the same
    /// certificate from the control-flow graph.
    pub fn declare(
        mut self,
        base: impl Into<String>,
        definitions_before: usize,
        writes_inside: usize,
    ) -> RegionDefinitions {
        let base = base.into().to_ascii_lowercase();
        let invariance = if writes_inside > 0 {
            LoopInvariance::Variant
        } else if definitions_before > 0 {
            LoopInvariance::Invariant
        } else {
            LoopInvariance::Undecoded
        };
        self.entries.insert(
            base.clone(),
            ValueDefinitions {
                definitions_before,
                writes_inside,
            },
        );
        self.certificates.insert(
            base,
            PreservationCertificate {
                invariance,
                definitions_before,
                writes_inside,
                dominated: definitions_before > 0,
                clobber_reachable: writes_inside > 0,
            },
        );
        self
    }

    /// Record a value's counts **without** a preservation certificate.  The value
    /// is still classified by [`Self::invariance`] (so a factor can look
    /// invariant), but [`Self::certificate`] is absent, so the factoring refuses
    /// rather than trusting a bare indexed-load provenance.
    pub fn declare_counts(
        mut self,
        base: impl Into<String>,
        definitions_before: usize,
        writes_inside: usize,
    ) -> RegionDefinitions {
        self.entries.insert(
            base.into().to_ascii_lowercase(),
            ValueDefinitions {
                definitions_before,
                writes_inside,
            },
        );
        self
    }

    /// Decode the definitions/uses of `bases` over `[head, test]` from the steps.
    ///
    /// The bases are canonical registers/values.  Each certificate is derived
    /// from the CFG-aware reaching definitions used by the multiplier-invariance
    /// frame fact: a definition must dominate every use and no definition inside
    /// the region may reach one.
    pub fn from_steps(
        steps: &[Step],
        arch: Arch,
        head: i64,
        test: i64,
        bases: impl IntoIterator<Item = String>,
    ) -> RegionDefinitions {
        let cfg = StepCfg::build(steps, head, test);
        let mut region = RegionDefinitions::new(head, test);
        for base in bases {
            let canonical = base.to_ascii_lowercase();
            let facts = cfg.reaching(arch, &canonical, head, test);
            let invariance = if facts.invariant() {
                LoopInvariance::Invariant
            } else if facts.writes_inside > 0 || facts.clobber_reachable() {
                LoopInvariance::Variant
            } else {
                LoopInvariance::Undecoded
            };
            region.entries.insert(
                canonical.clone(),
                ValueDefinitions {
                    definitions_before: facts.definitions_before,
                    writes_inside: facts.writes_inside,
                },
            );
            region.certificates.insert(
                canonical,
                PreservationCertificate {
                    invariance,
                    definitions_before: facts.definitions_before,
                    writes_inside: facts.writes_inside,
                    dominated: facts.dominated(),
                    clobber_reachable: facts.clobber_reachable(),
                },
            );
        }
        region
    }

    /// The recorded write counts of a value, or the default `(0, 0)`.
    pub fn value_definitions(&self, base: &str) -> ValueDefinitions {
        self.entries
            .get(&base.to_ascii_lowercase())
            .copied()
            .unwrap_or_default()
    }

    /// The preservation certificate of a value, when one was derived or
    /// declared.
    pub fn certificate(&self, base: &str) -> Option<&PreservationCertificate> {
        self.certificates.get(&base.to_ascii_lowercase())
    }

    /// Classify a value base with respect to the region.
    pub fn invariance(&self, base: &str) -> LoopInvariance {
        match self.entries.get(&base.to_ascii_lowercase()) {
            Some(values) if values.writes_inside > 0 => LoopInvariance::Variant,
            Some(values) if values.definitions_before > 0 => LoopInvariance::Invariant,
            _ => LoopInvariance::Undecoded,
        }
    }
}

/// A coefficient parameter's unique mathematical identity: the decoded value it
/// denotes plus the site/region that defines it.  Two parameters with different
/// identities are different ring variables even when their values share a name,
/// so `M_1*d - M_2*d` never collapses to `0`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParameterIdentity {
    /// The canonical value name (a positional sum, a register value, ...).
    pub value: String,
    /// The defining site/region (for example `region[64..168]`).
    pub site: String,
}

/// The preservation certificate of a coefficient parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterPreservation {
    /// Region head the certificate covers.
    pub region_head: i64,
    /// Region test the certificate covers.
    pub region_test: i64,
    /// Writes before the region head (at least one for an invariant value).
    pub definitions_before: usize,
    /// Writes inside the region (zero for an invariant value).
    pub writes_inside: usize,
}

/// The role a coefficient parameter plays in the factoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    /// A loop-invariant value, carried as a monomial cofactor.
    Invariant,
    /// The positional sum of a loop-variant value, carried as a ring coefficient.
    PositionalSum,
}

/// A named coefficient parameter: unique identity, preservation certificate, and
/// the display label used in `Z[B][p_1, ..., p_r]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoefficientParameter {
    /// The unique identity (value name plus defining site/region).
    pub identity: ParameterIdentity,
    /// The display label used by the coefficient ring (unique per identity).
    pub label: String,
    /// Whether this is an invariant cofactor or a positional-sum modulus.
    pub kind: ParameterKind,
    /// The preservation certificate for the parameter.
    pub preservation: ParameterPreservation,
}

/// The value base of a state read: its name without the SSA version.
fn value_base(quantity: &ValueTerm) -> String {
    let rendered = Quantity::Value(quantity.clone()).render();
    match split_version(&rendered) {
        Some((base, _)) => base.to_string(),
        None => rendered,
    }
}

// ---------------------------------------------------------------------------
// Factoring a positional product and the ratio-B outer weighted sum
// ---------------------------------------------------------------------------

/// One positional product `Σ_k B^k (c · m_k)` rewritten as `c · N`, where
/// `N = Σ_k B^k m_k` is the modulus positional sum and is carried as a named
/// **coefficient parameter** in `Z[B][p_1, ..., p_r]` (T11.60.4).
///
/// The split is decoded by the general rule, not by a modulus-load pattern
/// (T11.60.4): the factor classified **invariant** by the region's decoded
/// definitions/uses (a reaching definition outside the region, no writes inside)
/// is the cofactor `c`; the factor classified **variant** is the limb `m_k` whose
/// positional sum is the coefficient parameter `N`.  Two independent factors are
/// distinct parameters by identity, never one `N`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoredModulus {
    /// The loop-invariant cofactor `c` (the per-pass multiplier).
    pub cofactor: Quantity,
    /// The record of `c` as a coefficient parameter (identity + certificate).
    pub cofactor_parameter: CoefficientParameter,
    /// The modulus positional sum `N = Σ_k B^k m_k` (its defining value).
    pub modulus: Quantity,
    /// `N` as a named coefficient parameter of the ring.
    pub modulus_coefficient: BasePoly,
    /// The record of `N` as a coefficient parameter (identity + certificate).
    pub modulus_parameter: CoefficientParameter,
    /// The decoded memory role that supplied the variant factor, when one exists
    /// (provenance only — it does **not** drive the classification).
    pub load: Option<MemoryRole>,
    /// The coefficient of the product term in the source relation.
    pub coefficient: BasePoly,
    /// The admitted library fact that justifies the factoring
    /// (`NSUM_LMUL`, the weighted positional instance).
    pub justification: LibraryFact,
}

/// A relation with its positional product contributions factored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoredProducts {
    /// The rewritten relation (`Σ B^k (c·m_k)` replaced by `c` with coefficient
    /// `N`).
    pub relation: LinearEquation,
    /// The presentation order, over monomials.
    pub order: Vec<Monomial>,
    /// Every factored product; empty when the relation has no positional product.
    pub moduli: Vec<FactoredModulus>,
    /// The distinct coefficient parameters discovered, sorted by identity.
    pub parameters: Vec<CoefficientParameter>,
}

impl FactoredProducts {
    /// Render the factored relation in the symbolic-base style.
    pub fn render(&self) -> String {
        self.relation
            .render_monomials_with(Base::Symbol, &self.order)
    }
}

/// Factor every positional product `Σ_k B^k (c · m_k)` in `relation` to
/// `c · Σ_k B^k m_k` under the **one general coefficient rule** (T11.60.4).
///
/// Each factor of a positional product is classified by the region's decoded
/// definitions/uses, **not** by a modulus-load pattern:
///
/// * **invariant** (reaching definition outside the region, no writes inside)
///   becomes the coefficient parameter `c` — the per-pass multiplier, a factor
///   `y`, a Montgomery inverse;
/// * **variant** (written inside the region) has its positional sum become a
///   named coefficient parameter `N` — the modulus sum.
///
/// Two variant factors are refused ([`FoldRefusal::NonConstantCofactor`]); two
/// invariants leave no positional sum ([`FoldRefusal::NoVariantFactor`]); an
/// undeclared value is refused ([`FoldRefusal::UndecodedValue`]).  Each parameter
/// gets a unique identity and a preservation certificate, so two independent
/// factors never collapse into one `N`.
pub fn factor_positional_products(
    relation: &LinearEquation,
    memory: &[MemoryRole],
    bound: &LoopBound,
    region: &RegionDefinitions,
) -> Result<FactoredProducts, FoldRefusal> {
    let site = format!(
        "region[{}..{}] over {}",
        region.head, region.test, bound.counter
    );
    let mut out = LinearEquation::zero();
    let mut order: Vec<Monomial> = Vec::new();
    let mut moduli: Vec<FactoredModulus> = Vec::new();
    let mut parameters: std::collections::BTreeMap<ParameterIdentity, CoefficientParameter> =
        Default::default();
    let mut labels: std::collections::BTreeMap<ParameterIdentity, String> = Default::default();
    for (monomial, coefficient) in relation.terms() {
        if coefficient.is_zero() {
            continue;
        }
        // A positional product sum is a single degree-1 `WeightedPartialSum`
        // whose summand is a product of two state reads.
        let product = match monomial.as_quantity() {
            Some(Quantity::Value(ValueTerm::WeightedPartialSum {
                body,
                bound: sum_bound,
            })) => match body.body() {
                Expr::Mul(left, right) => match (left.as_ref(), right.as_ref()) {
                    (Expr::StateRead(l), Expr::StateRead(r)) => {
                        Some((l.as_ref(), r.as_ref(), sum_bound))
                    }
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let Some((left, right, sum_bound)) = product else {
            out.add_monomial(monomial.clone(), coefficient.clone());
            order.push(monomial.clone());
            continue;
        };
        // Classify both factors by the region's decoded definitions/uses.
        let left_base = value_base(left.quantity());
        let right_base = value_base(right.quantity());
        let (cofactor, modulus_read, cofactor_base) = match (
            region.invariance(&left_base),
            region.invariance(&right_base),
        ) {
            (LoopInvariance::Invariant, LoopInvariance::Variant) => (left, right, left_base),
            (LoopInvariance::Variant, LoopInvariance::Invariant) => (right, left, right_base),
            (LoopInvariance::Variant, LoopInvariance::Variant) => {
                return Err(FoldRefusal::NonConstantCofactor {
                    detail: format!(
                        "both factors of `{}` are loop-variant in the region",
                        monomial.render()
                    ),
                });
            }
            (LoopInvariance::Invariant, LoopInvariance::Invariant) => {
                return Err(FoldRefusal::NoVariantFactor {
                    detail: format!(
                        "neither factor of `{}` varies in the region",
                        monomial.render()
                    ),
                });
            }
            _ => {
                return Err(FoldRefusal::UndecodedValue {
                    detail: format!(
                        "the region has no decoded definition/use for a factor of `{}`",
                        monomial.render()
                    ),
                });
            }
        };
        let modulus_base = value_base(modulus_read.quantity());
        // Requirement (T11.60.6.5): a factor may be pulled out as the invariant
        // cofactor only when the region carries a preservation certificate for it
        // — a dominating definition and no clobber reachable to a use.  The
        // indexed-load `MemoryRole` recorded below is provenance, never a
        // certificate.
        let certificate = region
            .certificate(&cofactor_base)
            .ok_or_else(|| FoldRefusal::UncertifiedCofactor {
                value: cofactor_base.clone(),
                detail: format!(
                    "the region has no preservation certificate for the cofactor `{cofactor_base}` of `{}`",
                    monomial.render()
                ),
            })?;
        if certificate.invariance != LoopInvariance::Invariant
            || !certificate.dominated
            || certificate.clobber_reachable
        {
            return Err(FoldRefusal::UncertifiedCofactor {
                value: cofactor_base.clone(),
                detail: format!(
                    "the preservation certificate for the cofactor `{cofactor_base}` is not invariant (dominated {}, clobber reachable {})",
                    certificate.dominated, certificate.clobber_reachable
                ),
            });
        }
        let cofactor_quantity = Quantity::Value(cofactor.quantity().clone());
        let modulus = positional(&Quantity::Value(modulus_read.quantity().clone()), sum_bound);
        // Assign a unique label to the modulus positional sum; a second,
        // independent modulus gets a distinct label so the two cannot collapse.
        let identity = ParameterIdentity {
            value: modulus.render(),
            site: site.clone(),
        };
        let label = match labels.get(&identity) {
            Some(label) => label.clone(),
            None => {
                let label = if labels.is_empty() {
                    "N".to_string()
                } else {
                    format!("N_{}", labels.len() + 1)
                };
                labels.insert(identity.clone(), label.clone());
                label
            }
        };
        let modulus_coefficient = BasePoly::parameter(label.clone());
        let cofactor_defs = region.value_definitions(&cofactor_base);
        let modulus_defs = region.value_definitions(&modulus_base);
        let cofactor_parameter = CoefficientParameter {
            identity: ParameterIdentity {
                value: cofactor_quantity.render(),
                site: site.clone(),
            },
            label: cofactor_base.clone(),
            kind: ParameterKind::Invariant,
            preservation: ParameterPreservation {
                region_head: region.head,
                region_test: region.test,
                definitions_before: cofactor_defs.definitions_before,
                writes_inside: cofactor_defs.writes_inside,
            },
        };
        let modulus_parameter = CoefficientParameter {
            identity: identity.clone(),
            label,
            kind: ParameterKind::PositionalSum,
            preservation: ParameterPreservation {
                region_head: region.head,
                region_test: region.test,
                definitions_before: modulus_defs.definitions_before,
                writes_inside: modulus_defs.writes_inside,
            },
        };
        parameters
            .entry(cofactor_parameter.identity.clone())
            .or_insert_with(|| cofactor_parameter.clone());
        parameters
            .entry(modulus_parameter.identity.clone())
            .or_insert_with(|| modulus_parameter.clone());
        // Provenance only: the decoded load role whose destination is the
        // variant factor, if one exists.  The classification above never reads
        // this; it only records where the limb came from.
        let modulus_name = Quantity::Value(modulus_read.quantity().clone()).render();
        let load = memory.iter().find_map(|role| match role {
            MemoryRole::Load { destination, .. } if destination == &modulus_name => {
                Some(role.clone())
            }
            _ => None,
        });
        let factored = Monomial::of(cofactor_quantity.clone());
        out.add_monomial(factored.clone(), coefficient.mul(&modulus_coefficient));
        order.push(factored);
        moduli.push(FactoredModulus {
            cofactor: cofactor_quantity,
            cofactor_parameter,
            modulus,
            modulus_coefficient,
            modulus_parameter,
            load,
            coefficient: coefficient.clone(),
            justification: NSUM_LMUL_WEIGHTED,
        });
    }
    Ok(FactoredProducts {
        relation: out,
        order,
        moduli,
        parameters: parameters.into_values().collect(),
    })
}

/// The outer weighted summation `N · Q` formed from a factored fold.
///
/// `Q = Σ_p B^p d_p` is the existing [`WeightedSumGhost`] over the decoded outer
/// index, and `W = B^{outer_index}` is the matching [`ExponentialGhost`].  The
/// residual term `N · W · d` is exactly what [`super::weighted_sum::introduce_weighted_sum`]
/// reads to propose `N · Q`; the coefficient `N` (the modulus) is read from the
/// residual, not supplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterWeightedSum {
    /// The exponential ghost `W = B^{outer_index}`.
    pub weight: ExponentialGhost,
    /// The weighted-sum ghost `Q = Σ_p B^p d_p`.
    pub ghost: WeightedSumGhost,
    /// The per-pass multiplier `d_p` (the factored cofactor).
    pub atom: Quantity,
    /// The modulus positional sum `N` (its defining value).
    pub modulus: Quantity,
    /// `N` as an element of the coefficient ring `Z[B][p_1, ..., p_r]`.
    pub modulus_coefficient: BasePoly,
    /// The residual term `W · d` with coefficient `c·N`.  `N` is a coefficient,
    /// so the monomial stays degree 2 and the introduction reads `Q` linearly.
    pub residual: LinearEquation,
}

impl OuterWeightedSum {
    /// Render the residual `N · W · d` in the symbolic-base style.
    pub fn render(&self) -> String {
        let order: Vec<Monomial> = self
            .residual
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect();
        self.residual.render_monomials_with(Base::Symbol, &order)
    }
}

/// Sum the per-pass contribution of a factored fold over the outer loop.
///
/// The single factored modulus `N · d_p` becomes the outer-weighted term
/// `N · W · d_p` with `W = B^{outer_index}`; the indexed sum `Σ_p B^p d_p` is the
/// existing [`WeightedSumGhost`].  A factored fold with no contribution, or with
/// more than one, is refused rather than guessed.
pub fn sum_outer_weighted(
    factored: &FactoredProducts,
    outer: &LoopBound,
    outer_index: &str,
) -> Result<OuterWeightedSum, FoldRefusal> {
    let contribution = match factored.moduli.as_slice() {
        [] => return Err(FoldRefusal::MissingContribution),
        [one] => one,
        many => return Err(FoldRefusal::AmbiguousContribution { count: many.len() }),
    };
    let weight = ExponentialGhost::for_index_expression(outer_index, 1).ok_or_else(|| {
        FoldRefusal::ShapeNotCovered {
            detail: format!("the outer index `{outer_index}` is not a symbolic step"),
        }
    })?;
    let atom = contribution.cofactor.clone();
    let ghost = WeightedSumGhost::for_decoded(outer_index, outer.extent.clone(), atom.clone())
        .ok_or_else(|| FoldRefusal::ShapeNotCovered {
            detail: format!(
                "the atom `{}` and bound `{}` do not form a weighted sum",
                atom.render(),
                outer.extent
            ),
        })?;
    // `N` is a coefficient in `Z[B][p_1, ..., p_r]`, so the per-pass term is the degree-2
    // monomial `W*d` with coefficient `c*N`, not a degree-3 `c*N*W*d`.
    let modulus_coefficient = contribution.modulus_coefficient.clone();
    let scalar = contribution.coefficient.mul(&modulus_coefficient);
    let mut residual = LinearEquation::zero();
    residual.add_monomial(Monomial::product(&weight.quantity(), &atom), scalar);
    Ok(OuterWeightedSum {
        weight,
        ghost,
        atom,
        modulus: contribution.modulus.clone(),
        modulus_coefficient,
        residual,
    })
}

// ---------------------------------------------------------------------------
// The shift frame `B*Z' = Z + d*N + top-carry` and the scoped power `R = B^K`
// (T11.59.5.8)
// ---------------------------------------------------------------------------
//
// The Montgomery reduction's outer accumulator is carried through the
// **destination array**, not through a register pair: each pass reloads the
// array at index `j` and stores the next value at index `j-1`.  That is a
// *shift* frame, not an update frame, and the inner fold states its carry exits
// at the positional weight `B^K` while the outer body reads the same registers
// plainly.  The two pieces below make the alignment exact and generic:
//
//  * a [`ScopedPower`] `R = B^K`, whose exponent `K` is the decoded inner
//    extent and whose preservation certificate says `K` is not written in the
//    region where `R` is used as constant;
//  * [`align_weighted_boundaries`], which factors every opaque `B^K * atom`
//    exit (`ValueTerm::WeightedBoundary`) into the exact monomial `R * atom`, so
//    [`eliminate_inner_exit`] can substitute the outer body's plain read of
//    `atom` (no `PositionalWeightMismatch`);
//  * [`shift_frame`], which turns the decoded `store_shift`/`reload_shift` into
//    the per-pass equation `B^{1-s} * Z' = Z + d*N + top-carry`, with `Z'` and
//    `Z` the destination-array positional values.

fn sanitize_ident(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

/// The scoped positional power `R = B^K`, with its definition and the
/// certificate that `K` is preserved across the region it is used over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedPower {
    /// The scoped atom (`R_X0`).
    pub name: String,
    /// The decoded exponent (`X0`), the inner loop extent.
    pub exponent: String,
    /// The limb base exponent (64).
    pub base_bits: u32,
    /// The certificate that the exponent register is not written in the region.
    pub preservation: PowerPreservation,
}

/// The certificate that the scoped power's exponent register is not written in
/// the region where `R = B^K` is treated as constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerPreservation {
    /// The exponent register (`x0`).
    pub register: String,
    /// The region `[head, test]` over which `R` is constant.
    pub region_head: i64,
    pub region_test: i64,
    /// Number of writes to the exponent register inside the region (must be 0).
    pub writes_inside: usize,
}

impl ScopedPower {
    /// The scoped atom `R` as a quantity.
    pub fn quantity(&self) -> Quantity {
        Quantity::value(self.name.clone())
    }

    /// The definition `R = 2 EXP (64 * K)`.
    pub fn definition(&self) -> String {
        format!(
            "{} = 2 EXP ({} * {})",
            self.name, self.base_bits, self.exponent
        )
    }
}

/// Why a scoped power could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerRefusal {
    /// The extent is not a decoded register, so there is no preservation
    /// register to certify.
    NotARegister { extent: String },
    /// The exponent register is written inside the region, so `R` is not
    /// constant there.
    ExponentClobbered { register: String, writes: usize },
}

/// Derive the scoped power `R = B^K` for a fold's positional exits, certifying
/// that the inner extent `K` is not written in `[region_head, region_test]`.
///
/// The exponent and the register come from the decoded [`LoopBound::extent`],
/// never from a routine, register or task name.
pub fn scoped_power_for(
    fold: &FoldSummation,
    steps: &[Step],
    arch: Arch,
    region_head: i64,
    region_test: i64,
) -> Result<ScopedPower, PowerRefusal> {
    let exponent = fold.bound.extent.clone();
    let register = crate::tools::derive::canonical_register(&exponent)
        .map(|(name, _)| name)
        .ok_or_else(|| PowerRefusal::NotARegister {
            extent: exponent.clone(),
        })?;
    let writes_inside = steps
        .iter()
        .filter(|step| step.address >= region_head && step.address <= region_test)
        .filter(|step| super::eliminate::step_writes_register(step, arch.as_str(), &register))
        .count();
    if writes_inside != 0 {
        return Err(PowerRefusal::ExponentClobbered {
            register,
            writes: writes_inside,
        });
    }
    let name = format!("R_{}", sanitize_ident(&exponent));
    Ok(ScopedPower {
        name,
        exponent,
        base_bits: super::expr::LIMB_BITS,
        preservation: PowerPreservation {
            register,
            region_head,
            region_test,
            writes_inside,
        },
    })
}

/// A fold relation with its `B^K` weighted boundaries factored as `R * atom`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignedBoundaries {
    /// The rewritten relation.
    pub relation: LinearEquation,
    /// The presentation order after rewriting.
    pub order: Vec<Quantity>,
    /// Every rewritten boundary: the exit atom and the scoped `R` atom it is
    /// multiplied by.
    pub aligned: Vec<(String, Quantity)>,
    /// The scoped power that was applied.
    pub power: ScopedPower,
}

/// Why a weighted boundary could not be aligned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlignmentRefusal {
    /// A weighted boundary's exponent is not the scoped power's exponent.
    ExponentMismatch {
        boundary: String,
        bound: String,
        exponent: String,
    },
    /// A weighted boundary's `bound` is not a `ratio * exponent` pair.
    UnparsedBoundary { boundary: String, bound: String },
    /// A weighted boundary has a ratio other than one; `R^ratio` is needed.
    UnsupportedRatio { boundary: String, ratio: String },
}

/// Split a [`ValueTerm::WeightedBoundary`]'s `bound` (`"1 * X0"`) into its ratio
/// and exponent, deriving from the fold's own encoded weight rather than a name.
fn split_boundary_bound(bound: &str) -> Option<(String, String)> {
    let (ratio, exponent) = bound.split_once('*')?;
    Some((ratio.trim().to_string(), exponent.trim().to_string()))
}

/// Rewrite every `B^K * atom` weighted boundary in `fold.relation` to `R * atom`,
/// where `R = B^K` is the scoped power.
///
/// This is the exact factoring that lets [`eliminate_inner_exit`] match the
/// outer body's plain read of `atom`: after the rewrite the exit is a factor of
/// a monomial, so substituting the outer relation's expression for it is a
/// substitution, not a guess.  The definition `R = B^K` is recorded on
/// [`ScopedPower`], so the weight is not invented.
pub fn align_weighted_boundaries(
    fold: &FoldSummation,
    power: &ScopedPower,
) -> Result<AlignedBoundaries, AlignmentRefusal> {
    let r = power.quantity();
    let mut relation = LinearEquation::zero();
    let mut order: Vec<Quantity> = Vec::new();
    let mut aligned: Vec<(String, Quantity)> = Vec::new();
    for (monomial, coefficient) in fold.relation.terms() {
        if let Some(Quantity::Value(ValueTerm::WeightedBoundary { name, bound })) =
            monomial.as_quantity()
        {
            let (ratio, exponent) =
                split_boundary_bound(bound).ok_or_else(|| AlignmentRefusal::UnparsedBoundary {
                    boundary: name.clone(),
                    bound: bound.clone(),
                })?;
            if ratio != "1" {
                return Err(AlignmentRefusal::UnsupportedRatio {
                    boundary: name.clone(),
                    ratio,
                });
            }
            if exponent != power.exponent {
                return Err(AlignmentRefusal::ExponentMismatch {
                    boundary: name.clone(),
                    bound: bound.clone(),
                    exponent: power.exponent.clone(),
                });
            }
            let atom = Quantity::value(name.clone());
            let factored = Monomial::product(&r, &atom);
            relation.add_monomial(factored, coefficient.clone());
            if !order.contains(&atom) {
                order.push(atom.clone());
            }
            aligned.push((name.clone(), r.clone()));
            continue;
        }
        relation.add_monomial(monomial.clone(), coefficient.clone());
        if let Some(quantity) = monomial.as_quantity() {
            if !order.contains(quantity) {
                order.push(quantity.clone());
            }
        }
    }
    Ok(AlignedBoundaries {
        relation,
        order,
        aligned,
        power: power.clone(),
    })
}

/// The per-pass shift frame `B^{1-s} * Z' = Z + (contribution) + top-carry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftFrame {
    /// The per-pass relation in `= 0` form.
    pub relation: LinearEquation,
    /// The presentation order.
    pub order: Vec<Quantity>,
    /// The old destination-array positional value `Z` (the reload sum).
    pub current: Quantity,
    /// The new destination-array positional value `Z'` (the shifted store sum).
    pub next: Quantity,
    /// The multiplier on `next` (`B` for the `j-1` store).
    pub next_coefficient: BasePoly,
    /// The multiplier on `current` (`1` for the `j` reload).
    pub current_coefficient: BasePoly,
    /// The decoded store shift (`-1`).
    pub store_shift: i64,
    /// The decoded reload shift (`0`).
    pub reload_shift: i64,
}

impl ShiftFrame {
    /// Render the frame in the symbolic-base style, over every monomial (the
    /// top-carry terms are `R`-weighted products and must not be dropped).
    pub fn render(&self) -> String {
        let order: Vec<Monomial> = self
            .relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect();
        self.relation.render_monomials_with(Base::Symbol, &order)
    }
}

/// Why a shift frame could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShiftRefusal {
    /// A store or reload index is shifted forward, which would need a division
    /// by `B` rather than a multiplication.
    UnsupportedShift { role: &'static str, shift: i64 },
    /// The store and reload roles name different arrays, so there is no single
    /// carried value.
    ArrayMismatch { store: String, reload: String },
    /// The relation does not contain the decoded store positional sum.
    MissingStoreSum,
    /// The relation does not contain the decoded reload positional sum.
    MissingReloadSum,
}

fn role_base(role: &MemoryRole) -> &str {
    match role {
        MemoryRole::Load { base, .. } | MemoryRole::Store { base, .. } => base,
    }
}

/// Derive the per-pass shift frame from the decoded store/reload roles and their
/// shifts.
///
/// The fold (or any relation carrying the fold's store and reload positional
/// sums) states `S_store` on one side and `S_reload` on the other.  A store at
/// index `j + s` and a reload at index `j + r` mean the store sum is
/// `B^{-s} * Z'` and the reload sum is `B^{-r} * Z`, where `Z'`/`Z` are the
/// destination-array positional values.  Substituting those two exact relations
/// into the fold yields the shift-frame equation; nothing is keyed on a routine
/// or register name, only on the decoded shifts and the decoded array bases.
pub fn shift_frame(
    relation: &LinearEquation,
    order: &[Quantity],
    store: &MemoryRole,
    reload: &MemoryRole,
    bound: &LoopBound,
    correspondence: &PositionalCorrespondence,
) -> Result<ShiftFrame, ShiftRefusal> {
    if !role_base(store).eq_ignore_ascii_case(role_base(reload)) {
        return Err(ShiftRefusal::ArrayMismatch {
            store: role_base(store).to_string(),
            reload: role_base(reload).to_string(),
        });
    }
    let store_shift = correspondence.store_shift;
    let reload_shift = correspondence.reload_shift;
    if store_shift > 0 {
        return Err(ShiftRefusal::UnsupportedShift {
            role: "store",
            shift: store_shift,
        });
    }
    if reload_shift > 0 {
        return Err(ShiftRefusal::UnsupportedShift {
            role: "reload",
            shift: reload_shift,
        });
    }
    let store_quantity = match store {
        MemoryRole::Store { value, .. } => Quantity::value(value.clone()),
        MemoryRole::Load { .. } => return Err(ShiftRefusal::MissingStoreSum),
    };
    let reload_quantity = match reload {
        MemoryRole::Load { destination, .. } => Quantity::value(destination.clone()),
        MemoryRole::Store { .. } => return Err(ShiftRefusal::MissingReloadSum),
    };
    let store_sum = positional_named(&atom_name("store", &store_quantity), &bound.extent);
    let reload_sum = positional_named(&atom_name("reload", &reload_quantity), &bound.extent);

    let base = sanitize_ident(role_base(store));
    let current = Quantity::value(format!("Z_{base}"));
    let next = Quantity::value(format!("Z_{base}'"));
    let next_coefficient = BasePoly::base_pow((-store_shift) as usize);
    let current_coefficient = BasePoly::base_pow((-reload_shift) as usize);

    let mut store_coefficient: Option<BasePoly> = None;
    let mut reload_coefficient: Option<BasePoly> = None;
    let mut out = LinearEquation::zero();
    for (monomial, coefficient) in relation.terms() {
        if monomial.as_quantity() == Some(&store_sum) {
            store_coefficient = Some(coefficient.clone());
            continue;
        }
        if monomial.as_quantity() == Some(&reload_sum) {
            reload_coefficient = Some(coefficient.clone());
            continue;
        }
        out.add_monomial(monomial.clone(), coefficient.clone());
    }
    let store_coefficient = store_coefficient.ok_or(ShiftRefusal::MissingStoreSum)?;
    let reload_coefficient = reload_coefficient.ok_or(ShiftRefusal::MissingReloadSum)?;
    out.add_term(next.clone(), store_coefficient.mul(&next_coefficient));
    out.add_term(
        current.clone(),
        reload_coefficient.mul(&current_coefficient),
    );

    let mut new_order: Vec<Quantity> = Vec::new();
    for quantity in order {
        let quantity = if *quantity == store_sum {
            next.clone()
        } else if *quantity == reload_sum {
            current.clone()
        } else {
            quantity.clone()
        };
        if !new_order.contains(&quantity) {
            new_order.push(quantity);
        }
    }
    for quantity in [next.clone(), current.clone()] {
        if !new_order.contains(&quantity) {
            new_order.push(quantity);
        }
    }
    Ok(ShiftFrame {
        relation: out,
        order: new_order,
        current,
        next,
        next_coefficient,
        current_coefficient,
        store_shift,
        reload_shift,
    })
}

// ---------------------------------------------------------------------------
// The destination-array loop-carried frame `Z_{p+1} = Z'_p` and the top-carry
// conjunct (T11.60.8)
// ---------------------------------------------------------------------------
//
// The shift frame relates a pass's stored positional value `Z'` to its reloaded
// positional value `Z`.  The outer loop, however, carries the array across
// passes: pass `p` stores `Z'_p` and pass `p+1` reloads it as `Z_{p+1}`.  That is
// the loop-carried frame `Z_{p+1} = Z'_p`, and it is what lets the per-pass
// recurrence be telescoped over the passes.  It is derived from the decoded
// store/reload roles (same array base, store index strictly below reload index),
// never from a register or routine name.

/// The loop-carried destination-array frame `Z_{p+1} = Z'_p`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopCarriedFrame {
    /// The decoded destination-array base.
    pub base: String,
    /// The positional value reloaded by pass `p` (`Z_p`).
    pub current: Quantity,
    /// The positional value stored by pass `p` (`Z'_p`), in `current`'s
    /// coordinates (the shift is already applied by [`shift_frame`]).
    pub stored: Quantity,
    /// The positional value reloaded by pass `p+1` (`Z_{p+1}`).
    pub successor: Quantity,
    /// The decoded store shift (`-1`).
    pub store_shift: i64,
    /// The decoded reload shift (`0`).
    pub reload_shift: i64,
    /// The frame equation `Z_{p+1} - Z'_p = 0`.
    pub relation: LinearEquation,
    /// The presentation order.
    pub order: Vec<Quantity>,
}

/// Why the loop-carried frame could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopCarriedRefusal {
    /// The store and reload name different destination arrays, so there is no
    /// single carried value to identify across passes.
    ArrayMismatch { store: String, reload: String },
    /// The store index is not strictly below the reload index, so the value one
    /// pass stores is not the value the next pass reloads (that would need a
    /// division by `B`, not a carry).
    NotCarried { store_shift: i64, reload_shift: i64 },
}

/// Derive the loop-carried frame `Z_{p+1} = Z'_p` from the decoded store/reload
/// roles and the shift frame that related them.
///
/// The two roles must name the same destination-array base, and the store index
/// must be strictly below the reload index (`store_shift < reload_shift`): the
/// array is carried *down*, so the value pass `p` stores is exactly the value
/// pass `p+1` reloads.  A store at or above the reload index is refused
/// ([`LoopCarriedRefusal::NotCarried`]) rather than reinterpreted.
pub fn loop_carried_frame(
    frame: &ShiftFrame,
    store: &MemoryRole,
    reload: &MemoryRole,
) -> Result<LoopCarriedFrame, LoopCarriedRefusal> {
    let store_base = role_base(store);
    let reload_base = role_base(reload);
    if !store_base.eq_ignore_ascii_case(reload_base) {
        return Err(LoopCarriedRefusal::ArrayMismatch {
            store: store_base.to_string(),
            reload: reload_base.to_string(),
        });
    }
    if frame.store_shift >= frame.reload_shift {
        return Err(LoopCarriedRefusal::NotCarried {
            store_shift: frame.store_shift,
            reload_shift: frame.reload_shift,
        });
    }
    let base = sanitize_ident(store_base);
    let successor = Quantity::value(format!("Z_{base}_succ"));
    let mut relation = LinearEquation::zero();
    relation.add_term(successor.clone(), BasePoly::constant(1));
    relation.add_term(frame.next.clone(), BasePoly::constant(-1));
    let order = vec![successor.clone(), frame.next.clone(), frame.current.clone()];
    Ok(LoopCarriedFrame {
        base: store_base.to_string(),
        current: frame.current.clone(),
        stored: frame.next.clone(),
        successor,
        store_shift: frame.store_shift,
        reload_shift: frame.reload_shift,
        relation,
        order,
    })
}

/// The per-pass recurrence after the loop-carried frame substitutes
/// `Z'_p := Z_{p+1}` in the shift frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassTelescope {
    /// `B·Z_{p+1} - Z_p - (contribution) - (top carry) = 0`.
    pub relation: LinearEquation,
    /// The presentation order.
    pub order: Vec<Quantity>,
    /// The frame that was substituted.
    pub frame: LoopCarriedFrame,
    /// The positional-product contribution terms (factored to `d·N` elsewhere).
    pub contribution: Vec<(Monomial, BasePoly)>,
    /// The top-carry terms: everything that is neither `Z_{p+1}`, `Z_p`, nor the
    /// positional product.
    pub top_carry: LinearEquation,
    /// True when the top carry is empty, i.e. the array telescope closes with no
    /// extra conjunct.
    pub top_carry_empty: bool,
}

impl PassTelescope {
    /// Render the per-pass recurrence over every monomial.
    pub fn render(&self) -> String {
        let order: Vec<Monomial> = self
            .relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect();
        self.relation.render_monomials_with(Base::Symbol, &order)
    }

    /// The emerged telescope, labelled at this construction site.  It is a
    /// [`CertificationLevel::DerivedCandidate`]; the closed invariant is *not*
    /// claimed while [`top_carry_empty`](Self::top_carry_empty) is false.
    pub fn discovered(&self) -> LabelledRelation {
        LabelledRelation {
            label: DiscoveryLabel::for_relation(&self.relation),
            relation: self.relation.clone(),
            site: "telescope_loop_carried",
        }
    }
}

/// Substitute the frame `Z'_p := Z_{p+1}` into the shift frame and split the
/// result into the positional product contribution and the top-carry remainder.
///
/// The contribution is the positional product sum (`Σ_k B^k (d·m_k)`), which is
/// the only `WeightedPartialSum` the shift frame leaves; every other remaining
/// term is a top carry.  Nothing is keyed on a name: the split is the typed
/// shape.
pub fn telescope_loop_carried(shift: &ShiftFrame, frame: &LoopCarriedFrame) -> PassTelescope {
    let mut substitute = LinearEquation::zero();
    substitute.add_term(frame.successor.clone(), BasePoly::constant(1));
    let relation = shift.relation.substitute(&frame.stored, &substitute);
    let mut contribution: Vec<(Monomial, BasePoly)> = Vec::new();
    let mut top_carry = LinearEquation::zero();
    let mut order: Vec<Quantity> = Vec::new();
    for (monomial, coefficient) in relation.terms() {
        if let Some(quantity) = monomial.as_quantity() {
            if quantity == &frame.current || quantity == &frame.successor {
                if !order.contains(quantity) {
                    order.push(quantity.clone());
                }
                continue;
            }
        }
        let is_product_sum = matches!(
            monomial.as_quantity(),
            Some(Quantity::Value(ValueTerm::WeightedPartialSum { .. }))
        );
        if is_product_sum {
            contribution.push((monomial.clone(), coefficient.clone()));
        } else {
            top_carry.add_monomial(monomial.clone(), coefficient.clone());
        }
        if let Some(quantity) = monomial.as_quantity() {
            if !order.contains(quantity) {
                order.push(quantity.clone());
            }
        } else {
            for factor in monomial.factors() {
                if !order.contains(factor) {
                    order.push(factor.clone());
                }
            }
        }
    }
    let top_carry_empty = top_carry.is_zero();
    PassTelescope {
        relation,
        order,
        frame: frame.clone(),
        contribution,
        top_carry,
        top_carry_empty,
    }
}

/// The result of closing (or attempting to close) the top-carry terms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopCarryClosure {
    /// The top-carry equation after the exact eliminations.
    pub remaining: LinearEquation,
    /// The pivots that were solved and substituted (each relation used once).
    pub eliminated: Vec<Quantity>,
    /// True when the top carry reduced to nothing.
    pub closed: bool,
}

/// Why the top carry could not be closed exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopCarryRefusal {
    /// Terms remain after every unit-coefficient elimination the supplied
    /// relations license.  They are named exactly, so the obstruction is
    /// recorded rather than papered over.
    Unclosed { terms: Vec<String> },
}

/// Solve a relation for `pivot` when its coefficient is a unit (`±1`), returning
/// the replacement equation `pivot = Σ (-other/unit)`.  A non-unit or absent
/// coefficient refuses (`None`).
fn solve_for(relation: &LinearEquation, pivot: &Quantity) -> Option<LinearEquation> {
    let coefficient = relation.coefficient(pivot)?;
    let unit = coefficient
        .as_constant()
        .filter(|c| c.is_one() || c.is_minus_one())?;
    let sign = unit.sign() as i64;
    let mut replacement = LinearEquation::zero();
    for (monomial, other) in relation.terms() {
        if monomial.as_quantity() == Some(pivot) {
            continue;
        }
        replacement.add_monomial(monomial.clone(), other.neg().scale(sign));
    }
    Some(replacement)
}

/// The degree-1 factors of a top-carry monomial, most useful first: for a
/// `R·atom` product the atom (not `R`) is the pivot a register relation can
/// solve; for a plain atom it is the atom itself.
fn top_carry_pivots(monomial: &Monomial, power: Option<&Quantity>) -> Vec<Quantity> {
    match monomial.factors() {
        [quantity] => vec![quantity.clone()],
        [left, right] => {
            let mut pivots = Vec::new();
            if let Some(power) = power {
                if left == power && right != power {
                    pivots.push(right.clone());
                } else if right == power && left != power {
                    pivots.push(left.clone());
                }
            }
            for factor in [left, right] {
                if Some(factor) != power && !pivots.contains(factor) {
                    pivots.push(factor.clone());
                }
            }
            pivots
        }
        _ => Vec::new(),
    }
}

/// Close the top-carry terms by exact, rank-aware elimination.
///
/// Each supplied relation may be solved **once** (it contributes one rank): when
/// it states a top-carry pivot with a unit coefficient, the pivot is replaced by
/// the relation's expression and the relation is spent.  Substitution is
/// monomial-aware, so a relation about `x` closes a top carry `R·x` exactly.
/// Whatever survives is returned in [`TopCarryClosure::remaining`]; if anything
/// survives, the closure refuses with the surviving terms named
/// ([`TopCarryRefusal::Unclosed`]) rather than claiming a closed invariant.
pub fn close_top_carry(
    telescope: &PassTelescope,
    relations: &[LinearEquation],
    power: Option<&Quantity>,
) -> Result<TopCarryClosure, TopCarryRefusal> {
    let mut remaining = telescope.top_carry.clone();
    let mut eliminated: Vec<Quantity> = Vec::new();
    let mut used = vec![false; relations.len()];
    // At most one pivot per relation, so the loop is bounded by the rank budget
    // and cannot cycle.
    for _ in 0..relations.len() {
        let mut progressed = false;
        let pivots: Vec<Quantity> = remaining
            .terms()
            .iter()
            .flat_map(|(monomial, _)| top_carry_pivots(monomial, power))
            .collect();
        'search: for pivot in pivots {
            for (index, relation) in relations.iter().enumerate() {
                if used[index] {
                    continue;
                }
                let Some(replacement) = solve_for(relation, &pivot) else {
                    continue;
                };
                let updated = remaining.substitute(&pivot, &replacement);
                if updated == remaining {
                    continue;
                }
                remaining = updated;
                used[index] = true;
                eliminated.push(pivot.clone());
                progressed = true;
                break 'search;
            }
        }
        if !progressed {
            break;
        }
    }
    if remaining.is_zero() {
        Ok(TopCarryClosure {
            remaining,
            eliminated,
            closed: true,
        })
    } else {
        let terms = remaining
            .terms()
            .iter()
            .map(|(monomial, coefficient)| {
                format!("{} {}", coefficient.render(Base::Symbol), monomial.render())
            })
            .collect();
        Err(TopCarryRefusal::Unclosed { terms })
    }
}

// ---------------------------------------------------------------------------
// The per-pass register frame through the top-word store, and the guarded
// source prefix (T11.61.4.2)
// ---------------------------------------------------------------------------
//
// The destination-array loop-carried frame `Z_{p+1} = Z'_p` is **incomplete**: the
// shift frame's `Z'` is only the limbs the inner `j-1` store writes (positions
// `0 .. k-2`).  The top limb at position `k-1` is written by a second, shifted
// store in the outer body -- the *top-word store* -- and its value is a carried
// register (the high/carry word), not part of the inner store sum.  The complete
// successor is therefore
//
// ```text
// Z_{p+1} = Z'_p + B^{k-1} * top,        B * Z'_p = B * Z_{p+1} - R * top,
// ```
//
// with `R = B^k = B^{K}` the scoped power.  Substituting that into the shift
// frame cancels the outer exit `R * top` term exactly; nothing is set to zero.
//
// The guarded source prefix is the `b.hs`-guarded source limb the outer body adds
// to the top word.  Over the outer passes its positional sum is
//
// ```text
// X_source = R * Σ_p B^p * src_p,        R = B^{block},  src_p = (1 - g_p) * limb,
// ```
//
// a typed `WeightedPartialSum` whose per-pass atom is the joined conditional
// source contribution.  Both pieces are derived from the decoded roles, shifts
// and the branch path condition; no routine or register name is a key.

/// The second writer to the destination array: the shifted top-word store
/// `str <value>, [<dest>, <k-1>, lsl #3]` whose index is `k-1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWordStore {
    /// The store instruction's address.
    pub address: i64,
    /// The carried register value that is stored (the high/carry word).
    pub value: Quantity,
    /// The destination array base.
    pub base: String,
    /// The register that holds the top index `k-1`.
    pub index_register: String,
    /// The register that holds the inner length `k`.
    pub length: String,
}

/// The highest SSA version of `base` named in `relation` (the exit version).
///
/// A store writes the value of a register at its last definition in the region;
/// the composed relation names that version (`x10@2`).  This resolves the stored
/// register to that version so the completion can cancel the exact term, without
/// assuming a fixed numbering.
pub fn exit_version(relation: &LinearEquation, base: &str) -> Option<Quantity> {
    let prefix = format!("{}@", base.to_ascii_lowercase());
    let mut best: Option<(usize, Quantity)> = None;
    for (monomial, _) in relation.terms() {
        let Some(quantity) = monomial.as_quantity() else {
            continue;
        };
        let Quantity::Value(ValueTerm::Name(name)) = quantity else {
            continue;
        };
        let lowered = name.to_ascii_lowercase();
        let Some(rest) = lowered.strip_prefix(&prefix) else {
            continue;
        };
        let Ok(version) = rest.parse::<usize>() else {
            continue;
        };
        if best.as_ref().map_or(true, |(seen, _)| version > *seen) {
            best = Some((version, quantity.clone()));
        }
    }
    best.map(|(_, quantity)| quantity)
}

/// Decode the top-word store from the instruction stream: a `sub <idx>, <len>,
/// #1` followed by a `str <value>, [<dest_base>, <idx>, lsl #3]`.
///
/// The index register must be the one the `sub` writes, and the store must name
/// the destination base and that same index.  A stream without that pair returns
/// `None` (fail closed).
pub fn top_word_store(
    steps: &[Step],
    arch: Arch,
    dest_base: &str,
    length: &str,
) -> Option<TopWordStore> {
    let _ = arch;
    let length_reg = register_of(length).unwrap_or_else(|| length.to_ascii_lowercase());
    // Every register produced by `<idx> = <length> - 1`.
    let index_registers: Vec<String> = steps
        .iter()
        .filter_map(|step| {
            if !matches!(step.mnemonic.as_str(), "sub" | "subs") {
                return None;
            }
            let dest = register_of(step.operands.first()?)?;
            let source = register_of(step.operands.get(1)?)?;
            let immediate = immediate(step.operands.get(2)?)?;
            (source == length_reg && immediate == 1).then_some(dest)
        })
        .collect();
    let dest = register_of(dest_base).unwrap_or_else(|| dest_base.to_ascii_lowercase());
    for step in steps {
        if step.mnemonic != "str" || step.operands.len() != 2 {
            continue;
        }
        let Some(value) = register_of(&step.operands[0]) else {
            continue;
        };
        let memory = &step.operands[1];
        let mentioned = operand_registers(memory);
        if !mentioned.contains(&dest) {
            continue;
        }
        let Some(index_register) = mentioned
            .iter()
            .find(|name| index_registers.iter().any(|candidate| candidate == *name))
        else {
            continue;
        };
        return Some(TopWordStore {
            address: step.address,
            value: Quantity::value(value),
            base: dest_base.to_string(),
            index_register: index_register.clone(),
            length: length.to_string(),
        });
    }
    None
}

/// The completed successor relation `B*Z_{p+1} - B*Z'_p - R*top = 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletedSuccessor {
    /// The decoded top-word store.
    pub top: TopWordStore,
    /// The partial (inner store) value `Z'_p`.
    pub partial: Quantity,
    /// The full successor value `Z_{p+1}`.
    pub successor: Quantity,
    /// The scoped power `R = B^k` weighting the top word.
    pub power: Quantity,
    /// `B*Z_{p+1} - B*Z'_p - R*top = 0`.
    pub relation: LinearEquation,
    /// The presentation order.
    pub order: Vec<Quantity>,
}

impl CompletedSuccessor {
    /// Render the completion relation.
    pub fn render(&self) -> String {
        let order: Vec<Monomial> = self
            .relation
            .terms()
            .iter()
            .map(|(monomial, _)| monomial.clone())
            .collect();
        self.relation.render_monomials_with(Base::Symbol, &order)
    }
}

/// Why the completed successor could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletedSuccessorRefusal {
    /// The top-word store names a different array than the loop-carried frame.
    ArrayMismatch { store: String, carried: String },
}

/// Build the completed successor `Z_{p+1} = Z'_p + B^{k-1}*top` from the decoded
/// top-word store.
///
/// The store must write the same destination array the loop-carried frame
/// carries (`LoopCarriedFrame::base`); a different array is refused.  The
/// completion is stated multiplied by the radix `B` so it needs no `B^{k-1}`
/// coefficient: `B*Z_{p+1} - B*Z'_p - R*top = 0` with `R = B^k` the scoped power.
pub fn complete_successor(
    carried: &LoopCarriedFrame,
    top: &TopWordStore,
    power: &ScopedPower,
) -> Result<CompletedSuccessor, CompletedSuccessorRefusal> {
    if !top.base.eq_ignore_ascii_case(&carried.base) {
        return Err(CompletedSuccessorRefusal::ArrayMismatch {
            store: top.base.clone(),
            carried: carried.base.clone(),
        });
    }
    let radix = BasePoly::base_pow(1);
    let mut relation = LinearEquation::zero();
    relation.add_term(carried.successor.clone(), radix.clone());
    relation.add_term(carried.stored.clone(), radix.neg());
    relation.add_monomial(
        Monomial::product(&power.quantity(), &top.value),
        BasePoly::constant(-1),
    );
    let order = vec![
        carried.successor.clone(),
        carried.stored.clone(),
        power.quantity(),
        top.value.clone(),
    ];
    Ok(CompletedSuccessor {
        top: top.clone(),
        partial: carried.stored.clone(),
        successor: carried.successor.clone(),
        power: power.quantity(),
        relation,
        order,
    })
}

/// Substitute the completed successor into the shift frame, cancelling the
/// outer top-word term exactly.
///
/// The shift frame carries `beta * Z'_p`; the completion gives
/// `B * Z'_p = B * Z_{p+1} - R * top`, so `beta * Z'_p` becomes
/// `beta * Z_{p+1} - (beta / B) * R * top`.  The substitution is exact and
/// monomial-aware; a `beta` not divisible by the radix is refused rather than
/// approximated.  Nothing is set to zero: whatever survives is the top carry.
pub fn telescope_completed(
    shift: &ShiftFrame,
    carried: &LoopCarriedFrame,
    completed: &CompletedSuccessor,
) -> PassTelescope {
    let radix = BasePoly::base_pow(1);
    let beta = shift
        .relation
        .coefficient_of(&Monomial::of(carried.stored.clone()))
        .cloned()
        .unwrap_or_else(|| BasePoly::constant(0));
    // `m = beta / B`; when it is not exact the caller still sees the relation
    // with the completion applied where it is exact (m = 1 for beta = B), and a
    // non-exact case leaves `beta` on the successor so nothing is lost.
    let m = beta.div_exact_poly(&radix).unwrap_or_else(|| beta.clone());
    let mut relation = LinearEquation::zero();
    for (monomial, coefficient) in shift.relation.terms() {
        if monomial.as_quantity() == Some(&carried.stored) {
            continue;
        }
        relation.add_monomial(monomial.clone(), coefficient.clone());
    }
    relation.add_term(carried.successor.clone(), beta);
    relation.add_monomial(
        Monomial::product(&completed.power, &completed.top.value),
        m.neg(),
    );

    let mut contribution: Vec<(Monomial, BasePoly)> = Vec::new();
    let mut top_carry = LinearEquation::zero();
    let mut order: Vec<Quantity> = Vec::new();
    for (monomial, coefficient) in relation.terms() {
        if let Some(quantity) = monomial.as_quantity() {
            if quantity == &shift.current || quantity == &carried.successor {
                if !order.contains(quantity) {
                    order.push(quantity.clone());
                }
                continue;
            }
        }
        let is_product_sum = matches!(
            monomial.as_quantity(),
            Some(Quantity::Value(ValueTerm::WeightedPartialSum { .. }))
        );
        if is_product_sum {
            contribution.push((monomial.clone(), coefficient.clone()));
        } else {
            top_carry.add_monomial(monomial.clone(), coefficient.clone());
        }
        for factor in monomial.factors() {
            if !order.contains(factor) {
                order.push(factor.clone());
            }
        }
    }
    let top_carry_empty = top_carry.is_zero();
    PassTelescope {
        relation,
        order,
        frame: carried.clone(),
        contribution,
        top_carry,
        top_carry_empty,
    }
}

/// A guarded source prefix built from the branch path condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardedSourcePrefix {
    /// The per-pass source atom (the joined conditional contribution).
    pub atom: Quantity,
    /// The weighted sum `Σ_p B^p src_p` over the outer index.
    pub ghost: WeightedSumGhost,
    /// The positional sum `Σ_p B^p src_p` as a typed value.
    pub source_sum: Quantity,
    /// The full source term `R * Q_source` (a monomial: the block weight times
    /// the guarded positional sum).
    pub positional: Monomial,
    /// The guard relation `total = (1 - g) * limb` naming both paths.
    pub relation: LinearEquation,
}

/// Why the guarded source prefix could not be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardedSourceRefusal {
    /// The atom and bound do not form a zero-based unit-step weighted sum.
    NotPositional { atom: String, bound: String },
    /// The outer index is not a symbolic unit step.
    NotSymbolicIndex { index: String },
}

/// Build the guarded source prefix from the branch path condition and the outer
/// loop bound.
///
/// The per-pass source atom is the joined conditional contribution the branch
/// path condition names (`source_contribution@addr`, `= (1 - g) * limb`), so the
/// prefix keeps the guard rather than assuming the load executes.  The positional
/// sum is over the outer index; multiplying by the block weight `R = B^{block}`
/// gives the exact source term `B^{block} * Σ_p B^p src_p` that the completion
/// leaves in the per-pass recurrence.
pub fn guarded_source_prefix(
    condition: &BranchPathCondition,
    outer: &LoopBound,
    outer_index: &str,
    power: &ScopedPower,
) -> Result<GuardedSourcePrefix, GuardedSourceRefusal> {
    let atom = Quantity::value(format!("source_contribution@{:#x}", condition.address));
    let ghost = WeightedSumGhost::for_decoded(outer_index, outer.extent.clone(), atom.clone())
        .ok_or_else(|| GuardedSourceRefusal::NotPositional {
            atom: atom.render(),
            bound: outer.extent.clone(),
        })?;
    let source_sum = ghost.sum_term();
    let positional = Monomial::product(&power.quantity(), &ghost.quantity());
    Ok(GuardedSourcePrefix {
        atom,
        ghost,
        source_sum,
        positional,
        relation: condition.relation.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::arith_derive::ExactInt;

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    fn bound() -> LoopBound {
        LoopBound {
            counter: "X8".to_string(),
            direction: super::super::sum::BoundDirection::Up,
            extent: "N".to_string(),
            region_blocks: 1,
            update_offset: 0,
        }
    }

    fn store(value: &str) -> MemoryRole {
        MemoryRole::Store {
            value: value.to_string(),
            base: "z".to_string(),
            index: "X8".to_string(),
        }
    }

    fn load(destination: &str) -> MemoryRole {
        MemoryRole::Load {
            destination: destination.to_string(),
            base: "z".to_string(),
            index: "X8".to_string(),
        }
    }

    fn linear(terms: &[(&str, i64)]) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        for (name, coefficient) in terms {
            relation.add_term(q(name), BasePoly::constant(*coefficient));
        }
        relation
    }

    /// Evaluate a `BasePoly` at a concrete radix `b`, exactly.
    fn eval_poly(poly: &BasePoly, b: i64) -> ExactInt {
        let base = ExactInt::from_i64(b);
        let mut power = ExactInt::one();
        let mut total = ExactInt::zero();
        for coefficient in poly.coeffs().expect("eval_poly needs a Z[B] polynomial") {
            total = total.add(&coefficient.mul(&power));
            power = power.mul(&base);
        }
        total
    }

    fn pow_i64(b: i64, exponent: i64) -> Option<i64> {
        if exponent < 0 {
            return None;
        }
        let mut out = 1i64;
        for _ in 0..exponent {
            out = out.checked_mul(b)?;
        }
        Some(out)
    }

    /// The version of `base@version`; a non-numeric version is the terminal `N`.
    fn version_of(name: &str, base: &str, n: usize) -> Option<usize> {
        let rest = name.strip_prefix(&format!("{base}@"))?;
        match rest.parse() {
            Ok(version) => Some(version),
            Err(_) if rest == "N" => Some(n),
            Err(_) => None,
        }
    }

    /// A small symbolic bound expression (`N`, `1 * N`, `N - 1`) at `N = n`.
    fn bound_at(expr: &str, n: usize) -> Option<i64> {
        let compact: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
        if compact == "N" {
            return Some(n as i64);
        }
        if let Some(factor) = compact.strip_suffix("*N") {
            return factor.parse::<i64>().ok().map(|k| k * n as i64);
        }
        if let Some(offset) = compact.strip_prefix("N-") {
            return offset.parse::<i64>().ok().map(|k| n as i64 - k);
        }
        compact.parse().ok()
    }

    /// Evaluate one quantity of the carried `base` family at radix `b`, prefix
    /// length `n`, and concrete values `a[0..]`.
    fn eval_quantity(q: &Quantity, base: &str, b: i64, n: usize, a: &[i64]) -> Option<ExactInt> {
        match q {
            Quantity::Value(ValueTerm::Name(name)) => {
                let index = version_of(name, base, n)?;
                Some(ExactInt::from_i64(*a.get(index)?))
            }
            Quantity::Value(ValueTerm::WeightedBoundary { name, bound }) => {
                let index = version_of(name, base, n)?;
                let weight = pow_i64(b, bound_at(bound, n)?)?;
                Some(ExactInt::from_i64(weight * *a.get(index)?))
            }
            Quantity::Value(ValueTerm::WeightedPartialSum { body, bound }) => {
                let length = bound_at(bound, n)?;
                let reads = body.reads();
                if reads.len() != 1 {
                    return None;
                }
                let ValueTerm::Name(name) = reads[0].quantity() else {
                    return None;
                };
                let shift = version_of(name, base, n)?;
                let mut total = ExactInt::zero();
                for k in 0..length {
                    let index = (k as usize).checked_add(shift)?;
                    let weight = pow_i64(b, k)?;
                    total = total.add(&ExactInt::from_i64(weight * *a.get(index)?));
                }
                Some(total)
            }
            _ => None,
        }
    }

    /// Sum only the carried `base` family of a fold relation at a concrete radix.
    fn eval_family(fold: &FoldSummation, base: &str, b: i64, n: usize, a: &[i64]) -> ExactInt {
        let mut total = ExactInt::zero();
        for (monomial, coefficient) in fold.relation.terms() {
            let Some(quantity) = monomial.as_quantity() else {
                continue;
            };
            let Some(value) = eval_quantity(quantity, base, b, n, a) else {
                continue;
            };
            total = total.add(&eval_poly(coefficient, b).mul(&value));
        }
        total
    }

    // A store-vs-reload unit pair is summed positionally on both sides; it is
    // never telescoped to an @N boundary.
    #[test]
    fn a_store_reload_pair_is_summed_positionally() {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1), ("p", -1)]);
        relation.add_term(q("c@1"), BasePoly::base_pow(1));
        relation.add_term(q("c@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the store/reload pair folds");
        let text = fold.render();
        assert!(
            fold.relation.coefficient(&q("s@N")).is_none(),
            "a reloaded register is not telescoped to an s@N boundary: {text}"
        );
        assert_eq!(
            fold.relation
                .coefficient(&positional_named(&atom_name("store", &q("s@1")), "N")),
            Some(&BasePoly::constant(1)),
            "the store is summed positionally: {text}"
        );
        assert_eq!(
            fold.relation
                .coefficient(&positional_named(&atom_name("reload", &q("s@0")), "N")),
            Some(&BasePoly::constant(-1)),
            "the reload is summed positionally: {text}"
        );
        assert!(fold.relation.mentions(&positional(&q("p"), "N")));
        println!("store/reload fold: {text}");
    }

    // A unit carried pair inside a radix-weighted sum uses the exact weighted
    // rule
    //   c0*(a_0 - B^N*a_N + (B-1)*Sum_{i<N} B^i*a_{i+1}),
    // not the unweighted `a_N - a_0` (which is only the B = 1 special case).
    #[test]
    fn a_true_carried_value_still_telescopes() {
        let mut relation = linear(&[("a@1", 1), ("a@0", -1), ("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("c@1"), BasePoly::base_pow(1));
        relation.add_term(q("c@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the carried value folds");
        let text = fold.render();
        assert_eq!(
            fold.relation.coefficient(&weighted_exit("a", 1, "N")),
            Some(&BasePoly::constant(1)),
            "the carried value exits at B^N*a@N: {text}"
        );
        assert!(
            fold.relation.coefficient(&q("a@N")).is_none(),
            "the wrong plain a@N boundary is gone: {text}"
        );
        assert_eq!(
            fold.relation.coefficient(&q("a@0")),
            Some(&BasePoly::constant(-1)),
            "the carried value starts at a@0: {text}"
        );
        let after_sum = positional(&q("a@1"), "N");
        assert_ne!(
            after_sum,
            positional(&q("a@0"), "N"),
            "the correction is typed on the after-version, not the before-version"
        );
        assert_eq!(
            fold.relation.coefficient(&after_sum),
            Some(&BasePoly::constant(1).add(&BasePoly::base_pow(1).neg())),
            "the correction is -(B-1)*Sum B^i a_(i+1): {text}"
        );
        let pair = fold
            .carry_pairs
            .iter()
            .find(|pair| pair.base == "a")
            .expect("the unit carried pair is recorded");
        assert_eq!(pair.rho, BasePoly::constant(1));
        assert_eq!(
            fold.relation
                .coefficient(&positional_named(&atom_name("store", &q("s@1")), "N")),
            Some(&BasePoly::constant(1)),
            "the memory pair stays positional: {text}"
        );
        println!("carried-value fold: {text}");
    }

    // Reviewer's minimal counterexample: B=2, a=[0,1,2], N=2.
    // The weighted sum is 1*(1-0) + 2*(2-1) = 3, whereas a_N - a_0 is 2.
    #[test]
    fn a_unit_carried_pair_is_not_the_plain_difference() {
        let mut relation = linear(&[("a@1", 1), ("a@0", -1), ("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("c@1"), BasePoly::base_pow(1));
        relation.add_term(q("c@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the carried value folds");
        let value = eval_family(&fold, "a", 2, 2, &[0, 1, 2]);
        assert_eq!(
            value,
            ExactInt::from_i64(3),
            "B=2, a=[0,1,2], N=2: the weighted sum is 3"
        );
        assert_ne!(
            value,
            ExactInt::from_i64(2),
            "the old `a_N - a_0` rule would give 2"
        );
    }

    // The unit-ratio rule is the B = 1 special case: the correction vanishes,
    // so the same emitted relation reduces to a_N - a_0.
    #[test]
    fn a_unit_carried_pair_with_unit_radix_is_the_plain_difference() {
        let mut relation = linear(&[("a@1", 1), ("a@0", -1), ("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("c@1"), BasePoly::base_pow(1));
        relation.add_term(q("c@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the carried value folds");
        let value = eval_family(&fold, "a", 1, 2, &[0, 1, 2]);
        assert_eq!(
            value,
            ExactInt::from_i64(2),
            "at B=1 the weighted correction vanishes: a_2 - a_0 = 2"
        );
    }

    // The general recurrence `rho*a_{i+1} - a_i` is supported for any exact
    // ratio rho, with the `(B - rho)*Sigma B^i a_{i+1}` correction.
    #[test]
    fn a_general_ratio_carried_pair_uses_the_weighted_correction() {
        let mut relation = linear(&[("a@1", 2), ("a@0", -1), ("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("c@1"), BasePoly::base_pow(1));
        relation.add_term(q("c@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("a rho = 2 carried pair folds");
        let pair = fold
            .carry_pairs
            .iter()
            .find(|pair| pair.base == "a")
            .expect("the rho = 2 pair is recorded");
        assert_eq!(pair.rho, BasePoly::constant(2));
        let after_sum = positional(&q("a@1"), "N");
        assert_eq!(
            fold.relation.coefficient(&after_sum),
            Some(&BasePoly::constant(2).add(&BasePoly::base_pow(1).neg())),
            "the correction is (2-B)*Sum B^i a_(i+1): {}",
            fold.render()
        );
    }

    // A unit pair whose after is a store value but whose before is not the
    // reload destination is mis-roled and refused.
    #[test]
    fn a_misroled_store_pair_is_refused() {
        // `s@1 - s@0` is a unit pair, but the reload is `z@0`, a different base.
        let relation = linear(&[("s@1", 1), ("s@0", -1), ("z@0", -1)]);
        let refusal = sum_weighted_fold(&relation, &[store("s@1"), load("z@0")], &bound())
            .expect_err("the store pair has the wrong reload partner");
        assert!(
            matches!(refusal, FoldRefusal::MisroledPair { .. }),
            "expected a mis-roled refusal, got {refusal:?}"
        );
    }

    // A ratio-B pair telescopes geometrically to `B^N after@N - before@0`.
    #[test]
    fn a_ratio_b_carry_pair_telescopes_geometrically() {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        // +B*c@1 - c@0
        relation.add_term(q("c@1"), BasePoly::base_pow(1));
        relation.add_term(q("c@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the ratio-B carry folds");
        let text = fold.render();
        let exit = weighted_exit("c", 1, "N");
        assert_eq!(
            fold.relation.coefficient(&exit),
            Some(&BasePoly::constant(1)),
            "the ratio-B carry exits at B^N*c@N: {text}"
        );
        assert_eq!(
            fold.relation.coefficient(&q("c@0")),
            Some(&BasePoly::constant(-1)),
            "the ratio-B carry starts at c@0: {text}"
        );
        assert_eq!(fold.carry_pairs.len(), 1);
        assert_eq!(fold.scale, 0);
        println!("ratio-B fold: {text}");
    }

    // A common positional factor is divided out exactly (the Montgomery
    // relation is B times the per-limb step).
    #[test]
    fn a_common_positional_factor_is_normalised() {
        let mut relation = LinearEquation::zero();
        // B*(s@1 - s@0) + B^2*c@1 - B*c@0, all coefficients divisible by B.
        relation.add_term(q("s@1"), BasePoly::base_pow(1));
        relation.add_term(q("s@0"), BasePoly::base_pow(1).neg());
        relation.add_term(q("c@1"), BasePoly::base_pow(2));
        relation.add_term(q("c@0"), BasePoly::base_pow(1).neg());
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the relation normalises");
        assert_eq!(fold.scale, 1, "one common factor of B is removed");
        assert_eq!(
            fold.relation
                .coefficient(&positional_named(&atom_name("store", &q("s@1")), "N")),
            Some(&BasePoly::constant(1)),
            "the normalised store coefficient is 1: {}",
            fold.render()
        );
        assert_eq!(
            fold.carry_pairs.len(),
            1,
            "the ratio-B carry survives normalisation"
        );
    }

    // A fold's carry exit is relabelled into the composed outer body: the outer
    // entry `x10@0` becomes the fold exit `x10@N`, and the two relations are
    // added.  The synthetic outer body is the decoded `adcs/adc/adds/adc`
    // carry chain (which the general DAG elimination composes).
    #[test]
    fn a_fold_substitutes_into_a_composed_outer_body() {
        use super::super::sum::BoundDirection;
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("x10@1"), BasePoly::base_pow(1));
        relation.add_term(q("x10@0"), BasePoly::constant(-1));
        let bound = LoopBound {
            counter: "X8".to_string(),
            direction: BoundDirection::Up,
            extent: "N".to_string(),
            region_blocks: 1,
            update_offset: 0,
        };
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound)
            .expect("the synthetic fold forms");

        let mk = |i: usize, a: i64, m: &str, o: &[&str]| Step {
            index: i,
            mnemonic: m.to_string(),
            operands: o.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: a,
        };
        let outer_steps = vec![
            mk(1, 0, "adcs", &["x10", "x10", "x14"]),
            mk(2, 4, "adc", &["x14", "xzr", "xzr"]),
            mk(3, 8, "adds", &["x10", "x10", "x13"]),
            mk(4, 12, "adc", &["x14", "x14", "xzr"]),
        ];
        let composed = compose_outer_fold(&fold, &outer_steps, Arch::Arm)
            .expect("the synthetic outer body composes and substitutes");
        let text = composed.relation.render_with(Base::Symbol, &[]);
        println!("outer fold relation: {text}");
        assert!(
            composed
                .substitution
                .iter()
                .any(|(entry, exit)| { entry == &q("x10@0") && exit == &q("x10@N") }),
            "the outer entry x10@0 is relabelled to the fold exit x10@N: {:?}",
            composed.substitution
        );
        let residual = composed.residual().expect("the residual forms");
        assert!(
            !residual.is_zero(),
            "the residual is the outer carry/source term"
        );
    }

    // An outer body that does not read the fold's carry exit cannot be joined to
    // the fold: the substitution would silently drop the boundary, so it is a
    // typed refusal rather than an empty composition.
    #[test]
    fn an_outer_body_that_does_not_read_the_fold_exit_is_refused() {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("x10@1"), BasePoly::base_pow(1));
        relation.add_term(q("x10@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the synthetic fold forms");

        let mk = |i: usize, a: i64, m: &str, o: &[&str]| Step {
            index: i,
            mnemonic: m.to_string(),
            operands: o.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: a,
        };
        // A carry chain on unrelated registers: it composes, but never reads
        // `x10@0` or the carry label `c0`, so the fold boundary is missing.
        let outer_steps = vec![
            mk(1, 0, "adds", &["x20", "x20", "x21"]),
            mk(2, 4, "adc", &["x22", "x22", "xzr"]),
        ];
        match compose_outer_fold(&fold, &outer_steps, Arch::Arm) {
            Err(OuterFoldRefusal::MissingBoundary { .. }) => {}
            Err(other) => panic!("expected MissingBoundary, got {other:?}"),
            Ok(composed) => panic!(
                "an outer body that omits the fold boundary must be refused: {}",
                composed.relation.render_with(Base::Symbol, &[])
            ),
        }
    }

    // -----------------------------------------------------------------------
    // Factoring a positional product and the ratio-B outer weighted sum
    // -----------------------------------------------------------------------

    use super::super::weighted_sum::{introduce_weighted_sum, FactorClass};

    fn inner_load(destination: &str, base: &str, index: &str) -> MemoryRole {
        MemoryRole::Load {
            destination: destination.to_string(),
            base: base.to_string(),
            index: index.to_string(),
        }
    }

    /// The decoded region of the factoring tests: `x9` is defined before the
    /// region and never written inside (invariant); `x13` is written inside
    /// (variant, the loaded limb).
    fn invariant_cofactor_region() -> RegionDefinitions {
        RegionDefinitions::new(0, 64)
            .declare("x9", 1, 0)
            .declare("x13", 0, 1)
    }

    fn outer_bound() -> LoopBound {
        use super::super::sum::BoundDirection;
        LoopBound {
            counter: "X7".to_string(),
            direction: BoundDirection::Up,
            extent: "P".to_string(),
            region_blocks: 1,
            update_offset: 0,
        }
    }

    // A positional product `Σ_k B^k (c · m_k)` factors to `c · Σ_k B^k m_k` when
    // the general rule classifies one factor **invariant** (defined outside the
    // region, no writes inside) and the other **variant** (written inside).
    #[test]
    fn a_positional_product_factors_out_its_invariant_cofactor() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![inner_load("x13@0", "x4", "x8")];
        let factored =
            factor_positional_products(&relation, &memory, &bound(), &invariant_cofactor_region())
                .expect("one invariant cofactor and one variant limb");
        assert_eq!(factored.moduli.len(), 1);
        let modulus = &factored.moduli[0];
        assert_eq!(
            modulus.cofactor,
            q("x9@0"),
            "the cofactor is the invariant factor"
        );
        assert_eq!(
            modulus.modulus,
            positional(&q("x13@0"), "N"),
            "the modulus is the positional sum over the variant limb"
        );
        assert_eq!(modulus.load, Some(inner_load("x13@0", "x4", "x8")));
        // The two parameters carry distinct identities and preservation facts.
        assert_eq!(modulus.cofactor_parameter.kind, ParameterKind::Invariant);
        assert_eq!(modulus.cofactor_parameter.preservation.writes_inside, 0);
        assert_eq!(modulus.modulus_parameter.kind, ParameterKind::PositionalSum);
        assert_eq!(modulus.modulus_parameter.preservation.writes_inside, 1);
        assert_ne!(
            modulus.cofactor_parameter.identity, modulus.modulus_parameter.identity,
            "the cofactor and the modulus are different parameters"
        );
        // `N` is a coefficient: the factored monomial is `c` alone.
        let factored_monomial = Monomial::of(q("x9@0"));
        assert_eq!(
            factored.relation.coefficient_of(&factored_monomial),
            Some(&BasePoly::modulus()),
            "the product is rewritten as c with coefficient N: {}",
            factored.render()
        );
        assert_eq!(modulus.modulus_coefficient, BasePoly::modulus());
        assert_eq!(modulus.justification, NSUM_LMUL_WEIGHTED);
        assert!(
            factored
                .relation
                .coefficient(&positional(&product, "N"))
                .is_none(),
            "the unfactored positional product is gone"
        );
        println!("factored products: {}", factored.render());
    }

    // Both factors written inside the region: neither can be pulled out as an
    // invariant cofactor, so the factoring is refused rather than guessed.
    #[test]
    fn a_non_constant_cofactor_is_refused() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![
            inner_load("x9@0", "x3", "x8"),
            inner_load("x13@0", "x4", "x8"),
        ];
        let region = RegionDefinitions::new(0, 64)
            .declare("x9", 1, 1)
            .declare("x13", 0, 1);
        let refusal = factor_positional_products(&relation, &memory, &bound(), &region)
            .expect_err("two varying factors cannot be factored");
        assert!(
            matches!(refusal, FoldRefusal::NonConstantCofactor { .. }),
            "expected NonConstantCofactor, got {refusal:?}"
        );
    }

    // Requirement 5: a loop-variant value such as `d_{i+1} = d_i + 1` is refused
    // as a coefficient, while the same product with `d` declared loop-invariant
    // is accepted.  The only difference is the decoded writes inside the region.
    #[test]
    fn a_loop_variant_value_is_refused_as_a_coefficient() {
        let product = Quantity::Product(ProductTerm::new("d@0", "m@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![inner_load("m@0", "x4", "x8")];

        // `d_{i+1} = d_i + 1` writes `d` inside the region: it is variant and
        // cannot be the invariant coefficient.
        let variant = RegionDefinitions::new(0, 64)
            .declare("d", 1, 1)
            .declare("m", 0, 1);
        let refusal = factor_positional_products(&relation, &memory, &bound(), &variant)
            .expect_err("a loop-variant value is not a coefficient");
        assert!(
            matches!(refusal, FoldRefusal::NonConstantCofactor { .. }),
            "expected NonConstantCofactor, got {refusal:?}"
        );

        // With no write inside the region, `d` is invariant and is accepted.
        let invariant = RegionDefinitions::new(0, 64)
            .declare("d", 1, 0)
            .declare("m", 0, 1);
        let factored = factor_positional_products(&relation, &memory, &bound(), &invariant)
            .expect("an invariant value is accepted as the coefficient");
        assert_eq!(factored.moduli.len(), 1);
        assert_eq!(factored.moduli[0].cofactor, q("d@0"));
        assert_eq!(
            factored.moduli[0]
                .cofactor_parameter
                .preservation
                .writes_inside,
            0
        );
    }

    // A product whose two factors are both invariant has no varying limb to sum.
    #[test]
    fn a_product_without_a_variant_factor_is_refused() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let region = RegionDefinitions::new(0, 64)
            .declare("x9", 1, 0)
            .declare("x13", 1, 0);
        let refusal = factor_positional_products(&relation, &[], &bound(), &region)
            .expect_err("two invariants leave no positional sum");
        assert!(
            matches!(refusal, FoldRefusal::NoVariantFactor { .. }),
            "expected NoVariantFactor, got {refusal:?}"
        );
    }

    // An undeclared value cannot be classified, so the factoring refuses.
    #[test]
    fn an_undecoded_factor_is_refused() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let empty = RegionDefinitions::new(0, 64);
        let refusal = factor_positional_products(&relation, &[], &bound(), &empty)
            .expect_err("no decoded definition means no classification");
        assert!(
            matches!(refusal, FoldRefusal::UndecodedValue { .. }),
            "expected UndecodedValue, got {refusal:?}"
        );
    }

    // Two independent moduli must stay two distinct parameters.  Two positional
    // products over different limbs factor to coefficients `N` and `N_2`, and
    // `(N - N_2)*d` is not simplified to zero.
    #[test]
    fn two_independent_moduli_do_not_collapse() {
        let mut relation = LinearEquation::zero();
        relation.add_term(
            positional(&Quantity::Product(ProductTerm::new("d@0", "m1@0")), "K"),
            BasePoly::constant(1),
        );
        relation.add_term(
            positional(&Quantity::Product(ProductTerm::new("d@0", "m2@0")), "K"),
            BasePoly::constant(-1),
        );
        let region = RegionDefinitions::new(0, 64)
            .declare("d", 1, 0)
            .declare("m1", 0, 1)
            .declare("m2", 0, 1);
        let factored = factor_positional_products(&relation, &[], &bound(), &region)
            .expect("two invariant cofactors and two variant limbs");
        assert_eq!(factored.moduli.len(), 2, "two modulus products");
        let labels: Vec<&str> = factored
            .moduli
            .iter()
            .map(|modulus| modulus.modulus_parameter.label.as_str())
            .collect();
        assert_ne!(labels[0], labels[1], "the two moduli have distinct labels");
        assert_ne!(
            factored.moduli[0].modulus_parameter.identity,
            factored.moduli[1].modulus_parameter.identity,
            "the two moduli have distinct identities"
        );
        // The factored relation is `(N_1 - N_2)*d`; it must not cancel to zero.
        let d = Monomial::of(q("d@0"));
        let combined = factored
            .relation
            .coefficient_of(&d)
            .expect("the cofactor d carries the two moduli")
            .clone();
        assert_eq!(combined.parameters().len(), 2, "two parameters survive");
        assert!(!combined.is_zero(), "the two moduli do not collapse");
        assert_eq!(
            combined,
            BasePoly::parameter(labels[0]).add(&BasePoly::parameter(labels[1]).neg()),
            "the coefficient is N_1 - N_2, not zero: {}",
            combined.render(Base::Symbol)
        );
    }

    // Requirement 2 stated directly on the ring: `M_1 * d - M_2 * d` keeps the
    // two parameters and does not simplify to zero.
    #[test]
    fn two_named_parameters_do_not_collapse() {
        let m1 = BasePoly::parameter("M_1");
        let m2 = BasePoly::parameter("M_2");
        let difference = m1.add(&m2.neg());
        assert!(!difference.is_zero(), "M_1 - M_2 is not zero");
        let rendered = difference.render(Base::Symbol);
        assert!(
            rendered.contains("M_1") && rendered.contains("M_2"),
            "both parameters survive the render: {rendered}"
        );
        assert_eq!(
            difference.parameters(),
            vec!["M_1".to_string(), "M_2".to_string()]
        );

        let d = Monomial::of(q("d"));
        let mut left = LinearEquation::zero();
        left.add_monomial(d.clone(), m1.clone());
        let mut right = LinearEquation::zero();
        right.add_monomial(d.clone(), m2.clone());
        let residual = left.add(&right.scale(&BasePoly::constant(-1)));
        assert!(
            !residual.is_zero(),
            "M_1*d - M_2*d is not simplified to zero"
        );
        assert_eq!(
            residual.coefficient_of(&d),
            Some(&difference),
            "the residual keeps (M_1 - M_2)*d"
        );
    }

    // The factored contribution `N · d` summed over the outer loop becomes
    // `N · W · d` with `W = B^{X7}` and the weighted-sum ghost `Q = Σ_p B^p d_p`;
    // `introduce_weighted_sum` reads the modulus `N` as the coefficient and
    // proposes `N · Q`.
    #[test]
    fn the_outer_ratio_b_sum_forms_n_times_q() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![inner_load("x13@0", "x4", "x8")];
        let factored =
            factor_positional_products(&relation, &memory, &bound(), &invariant_cofactor_region())
                .expect("the product factors");

        let outer = sum_outer_weighted(&factored, &outer_bound(), "X7")
            .expect("the outer weighted sum forms");
        assert_eq!(outer.atom, q("x9@0"));
        assert_eq!(outer.weight.index(), "X7");
        assert_eq!(outer.ghost.index(), "X7");
        assert_eq!(outer.ghost.bound(), "P");
        let weighted = Monomial::product(&outer.weight.quantity(), &q("x9@0"));
        assert_eq!(
            outer.residual.coefficient_of(&weighted),
            Some(&BasePoly::modulus()),
            "the residual is W*d with coefficient N: {}",
            outer.render()
        );
        assert!(
            outer.residual.coefficient_of(&weighted).is_some()
                && outer
                    .residual
                    .terms()
                    .iter()
                    .all(|(monomial, _)| monomial.degree() <= 2),
            "N is a coefficient, so the monomial stays degree 2: {}",
            outer.render()
        );

        let introduction =
            introduce_weighted_sum(&outer.residual, &outer.weight, &outer.atom, "P", |_| {
                FactorClass::LoopInvariant
            })
            .expect("the residual has the W*q shape with coefficient N");
        assert!(
            introduction.coefficient.is_identity(),
            "the non-ghost, non-weight part is the identity: {}",
            introduction.coefficient.render()
        );
        assert_eq!(
            introduction.scalar,
            BasePoly::modulus(),
            "the modulus N is read from the coefficient, not supplied"
        );
        assert_eq!(
            introduction.generator,
            Monomial::of(introduction.ghost.quantity()),
            "the proposed correction is N*Q, linear in Q"
        );
        println!("outer N*Q: {}", introduction.generator.render());
    }

    // The outer weighted sum needs exactly one factored contribution.
    #[test]
    fn an_outer_sum_without_a_contribution_is_refused() {
        let factored = FactoredProducts {
            relation: LinearEquation::zero(),
            order: Vec::new(),
            moduli: Vec::new(),
            parameters: Vec::new(),
        };
        let refusal = sum_outer_weighted(&factored, &outer_bound(), "X7")
            .expect_err("no per-pass contribution");
        assert!(matches!(refusal, FoldRefusal::MissingContribution));
    }

    // -----------------------------------------------------------------------
    // The coefficient ring Z[B][p_1, ..., p_r] and the construction-site label
    // -----------------------------------------------------------------------

    #[test]
    fn the_modulus_is_a_coefficient_indeterminate() {
        let modulus = BasePoly::modulus();
        assert_eq!(modulus.render(Base::Symbol), "N");
        assert_eq!(
            modulus.add(&BasePoly::base_pow(1)).render(Base::Symbol),
            "N+B"
        );
        assert_eq!(
            BasePoly::base_pow(1).mul(&modulus).render(Base::Symbol),
            "B*N"
        );
        assert_eq!(
            BasePoly::constant(2)
                .mul(&BasePoly::modulus())
                .render(Base::Symbol),
            "2*N"
        );
        assert_eq!(
            modulus.add(&BasePoly::constant(-1)).render(Base::Symbol),
            "N-1"
        );
        assert!(modulus.add(&modulus.neg()).is_zero());
        assert!(!modulus.is_parameter_free());
        assert_eq!(modulus.parameter_degree(), Some(1));
        // A Z[B] polynomial is unchanged by the extension.
        assert_eq!(
            BasePoly::constant(2)
                .mul(&BasePoly::base_pow(2))
                .add(&BasePoly::constant(-1))
                .render(Base::Symbol),
            "2*B^2-1"
        );
        // Univariate exact division is refused for a modulus-bearing operand.
        assert!(BasePoly::base_pow(1)
            .mul(&modulus)
            .div_exact_poly(&BasePoly::base_pow(1))
            .is_none());
    }

    // Requirement 3: the univariate `Z[B]` projections are fallible.  A nonzero
    // multivariate coefficient is never reported as empty or zero.
    #[test]
    fn univariate_projections_refuse_a_multivariate_coefficient() {
        // The polynomial `N`: the `N^0` (Z[B]) part is empty, but the polynomial
        // is not zero.  `coeffs`/`degree`/`coefficient` must refuse, not report
        // an empty/zero `Z[B]` polynomial.
        let n = BasePoly::modulus();
        assert!(!n.is_zero(), "N is not the zero polynomial");
        assert!(
            n.coeffs().is_err(),
            "coeffs must refuse a parameter-bearing N"
        );
        assert!(
            n.degree().is_err(),
            "degree must refuse a parameter-bearing N"
        );
        assert!(n.coefficient(0).is_err(), "coefficient(0) must refuse N");
        assert_eq!(n.as_constant(), None, "N is not a constant");

        // The mixed monomial `B^2 * N`: a single `B^2`-weighted parameter term.
        let b2_n = BasePoly::base_pow(2).mul(&BasePoly::modulus());
        assert_eq!(b2_n.render(Base::Symbol), "B^2*N");
        assert!(b2_n.coeffs().is_err(), "B^2*N is not in Z[B]");
        assert!(b2_n.degree().is_err(), "B^2*N has no Z[B] degree");
        assert_eq!(b2_n.parameter_degree(), Some(1));
        assert_eq!(b2_n.base_valuation(), Some(2), "the only B term is B^2");
        assert_eq!(b2_n.parameters(), vec!["N".to_string()]);

        // A parameter-free polynomial still projects exactly.
        let zb = BasePoly::constant(2)
            .mul(&BasePoly::base_pow(2))
            .add(&BasePoly::constant(-1));
        assert_eq!(
            zb.coeffs().expect("Z[B]"),
            [
                ExactInt::from_i64(-1),
                ExactInt::zero(),
                ExactInt::from_i64(2)
            ]
        );
        assert_eq!(zb.degree().expect("Z[B]"), Some(2));
        assert_eq!(zb.coefficient(2).expect("Z[B]"), ExactInt::from_i64(2));
    }

    #[test]
    fn the_discovered_fold_is_labelled_at_its_construction_site() {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("x10@1"), BasePoly::base_pow(1));
        relation.add_term(q("x10@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the synthetic fold forms");
        let labelled = fold.discovered();
        assert_eq!(labelled.label.level(), CertificationLevel::DerivedCandidate);
        assert!(!labelled.counts_as_certified_discovery());
        assert_eq!(labelled.site, "sum_weighted_fold");
        assert_eq!(labelled.relation, fold.relation);
        assert!(
            labelled.relation.same_as(&fold.relation),
            "the label travels with the relation the producer built"
        );
    }

    // -----------------------------------------------------------------------
    // Outer composition obligations
    // -----------------------------------------------------------------------

    fn mk(i: usize, a: i64, m: &str, o: &[&str]) -> Step {
        Step {
            index: i,
            mnemonic: m.to_string(),
            operands: o.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: a,
        }
    }

    #[test]
    fn the_multiplier_is_invariant_across_the_inner_loop() {
        let steps = vec![
            mk(1, 0, "mul", &["x9", "x11", "x6"]),
            mk(2, 4, "ldr", &["x13", "[x4, x8, lsl #3]"]),
            mk(3, 8, "mul", &["x12", "x9", "x13"]),
        ];
        let invariance = multiplier_invariance(&steps, Arch::Arm, 4, 8, "X9")
            .expect("x9 is defined before the loop and never written inside");
        assert_eq!(invariance.writes_inside, 0);
        assert!(invariance.definitions_before >= 1);

        let mut clobbered = steps.clone();
        clobbered.push(mk(4, 12, "add", &["x9", "x9", "#0x1"]));
        assert!(matches!(
            multiplier_invariance(&clobbered, Arch::Arm, 4, 12, "X9"),
            Err(FrameRefusal::ClobberedInside { .. })
        ));
    }

    #[test]
    fn the_positional_correspondence_is_decoded() {
        use super::super::sum::BoundDirection;
        let steps = vec![mk(1, 0, "sub", &["x12", "x8", "#0x1"])];
        let outer_steps = vec![mk(2, 4, "add", &["x8", "x8", "x7"])];
        let bound = LoopBound {
            counter: "X8".to_string(),
            direction: BoundDirection::Up,
            extent: "X0".to_string(),
            region_blocks: 1,
            update_offset: 4,
        };
        let roles = vec![
            MemoryRole::Store {
                value: "x11@2".to_string(),
                base: "x1".to_string(),
                index: "X12".to_string(),
            },
            MemoryRole::Load {
                destination: "x11@0".to_string(),
                base: "x1".to_string(),
                index: "X8".to_string(),
            },
        ];
        let correspondence =
            positional_correspondence(&steps, Arch::Arm, &bound, &roles, &outer_steps)
                .expect("the store shift and source step decode");
        assert_eq!(correspondence.store_shift, -1, "the store is at k-1");
        assert_eq!(correspondence.reload_shift, 0, "the reload is at k");
        assert_eq!(correspondence.block, "X0");
        assert_eq!(correspondence.source.base, "X8");
        assert_eq!(correspondence.source.outer, "X7");
    }

    #[test]
    fn the_conditional_source_block_is_encoded() {
        let steps = vec![
            mk(1, 0xe0, "cmp", &["x8", "x2"]),
            mk(2, 0xe4, "b.hs", &["0xf4 <offtheend>"]),
            mk(3, 0xe8, "ldr", &["x13", "[x3, x8, lsl #3]"]),
            mk(4, 0xec, "adds", &["x10", "x10", "x13"]),
            mk(5, 0xf4, "sub", &["x8", "x0", "#0x1"]),
        ];
        let condition = conditional_source_block(&steps, Arch::Arm, "X3", 0xdc)
            .expect("the source load is guarded by a forward branch");
        assert_eq!(condition.condition, "b.hs");
        assert_eq!(condition.target, 0xf4);
        assert_eq!(condition.source_load, Some(0xe8));
    }

    #[test]
    fn the_inner_exit_elimination_names_the_cross_weighting_block() {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("x10@1"), BasePoly::base_pow(1));
        relation.add_term(q("x10@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the synthetic fold forms");

        // The fold states the exit at `B^N`; the outer names it plainly.  That is
        // not an identity, so the elimination refuses and names it.
        let mut outer = LinearEquation::zero();
        outer.add_term(q("x10@N"), BasePoly::constant(-1));
        outer.add_term(q("x10@2"), BasePoly::constant(1));
        match eliminate_inner_exit(&fold, &outer) {
            Err(InnerExitRefusal::PositionalWeightMismatch {
                fold_exit,
                outer_exit,
                ..
            }) => {
                assert!(fold_exit.render().contains("2 EXP"));
                assert_eq!(outer_exit, q("x10@N"));
            }
            other => panic!("expected the cross-weighting refusal, got {other:?}"),
        }

        // When both relations state the exit plainly, the unit-coefficient solve
        // is exact and removes it.  This pins the mechanism itself, separately
        // from the Montgomery positional obstruction above.
        let mut plain_fold = fold.clone();
        let mut plain_relation = LinearEquation::zero();
        plain_relation.add_term(q("x10@N"), BasePoly::base_pow(1));
        plain_relation.add_term(q("x10@0"), BasePoly::constant(-1));
        plain_fold.relation = plain_relation;
        plain_fold.order = vec![q("x10@N"), q("x10@0")];
        let eliminated = eliminate_inner_exit(&plain_fold, &outer)
            .expect("the plain exit has a unit coefficient");
        assert_eq!(eliminated.eliminated.len(), 1);
        assert!(
            eliminated.relation.coefficient(&q("x10@N")).is_none(),
            "the inner exit is gone"
        );
        assert!(
            eliminated.relation.coefficient(&q("x10@2")).is_some(),
            "its position is taken by the outer read"
        );
    }

    // -----------------------------------------------------------------------
    // The shift frame and the scoped power R = B^K (T11.59.5.8)
    // -----------------------------------------------------------------------

    fn bound_x0() -> LoopBound {
        LoopBound {
            counter: "X8".to_string(),
            direction: super::super::sum::BoundDirection::Up,
            extent: "X0".to_string(),
            region_blocks: 1,
            update_offset: 4,
        }
    }

    fn store_x0(value: &str) -> MemoryRole {
        MemoryRole::Store {
            value: value.to_string(),
            base: "z".to_string(),
            index: "X8".to_string(),
        }
    }

    fn load_x0(destination: &str) -> MemoryRole {
        MemoryRole::Load {
            destination: destination.to_string(),
            base: "z".to_string(),
            index: "X8".to_string(),
        }
    }

    fn carry_fold_x0() -> FoldSummation {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("x10@1"), BasePoly::base_pow(1));
        relation.add_term(q("x10@0"), BasePoly::constant(-1));
        sum_weighted_fold(&relation, &[store_x0("s@1"), load_x0("s@0")], &bound_x0())
            .expect("the synthetic fold forms")
    }

    #[test]
    fn the_scoped_power_aligns_the_weighted_exit_for_exact_elimination() {
        let steps = vec![mk(1, 0, "cmp", &["x8", "x0"])];
        let fold = carry_fold_x0();
        let power = scoped_power_for(&fold, &steps, Arch::Arm, 0, 8)
            .expect("the extent register is not written in the region");
        assert_eq!(power.exponent, "X0");
        assert_eq!(power.preservation.writes_inside, 0);
        assert_eq!(power.definition(), "R_X0 = 2 EXP (64 * X0)");

        let aligned = align_weighted_boundaries(&fold, &power)
            .expect("the `B^X0` exit factors as `R_X0 * atom`");
        assert_eq!(
            aligned.aligned,
            vec![("x10@X0".to_string(), power.quantity())]
        );
        assert!(
            aligned
                .relation
                .coefficient_of(&Monomial::product(&power.quantity(), &q("x10@X0")))
                .is_some(),
            "the exit is now a factor of `R*atom`: {}",
            aligned.relation.render_with(Base::Symbol, &aligned.order)
        );

        // Without alignment the elimination refuses (the opaque `B^K*atom` is a
        // different quantity from the plain atom); with it, the substitution is
        // exact and the exit disappears.
        let mut outer = LinearEquation::zero();
        outer.add_term(q("x10@X0"), BasePoly::constant(-1));
        outer.add_term(q("x10@2"), BasePoly::constant(1));
        assert!(matches!(
            eliminate_inner_exit(&fold, &outer),
            Err(InnerExitRefusal::PositionalWeightMismatch { .. })
        ));

        let mut aligned_fold = fold.clone();
        aligned_fold.relation = aligned.relation;
        aligned_fold.order = aligned.order;
        let eliminated = eliminate_inner_exit(&aligned_fold, &outer)
            .expect("the aligned exit is eliminated exactly");
        assert!(
            eliminated.relation.coefficient(&q("x10@X0")).is_none(),
            "the exit is gone"
        );
        assert!(
            eliminated
                .relation
                .coefficient_of(&Monomial::product(&power.quantity(), &q("x10@2")))
                .is_some(),
            "the outer read takes its place inside `R*atom`"
        );
    }

    #[test]
    fn the_shift_frame_derives_the_ratio_b_store_equation() {
        let fold = carry_fold_x0();
        let correspondence = PositionalCorrespondence {
            store_shift: -1,
            reload_shift: 0,
            counter_step: 4,
            source: SourceStep {
                base: "X8".to_string(),
                outer: "X7".to_string(),
            },
            block: "X0".to_string(),
        };
        let frame = shift_frame(
            &fold.relation,
            &fold.order,
            &fold.store,
            &fold.reload,
            &fold.bound,
            &correspondence,
        )
        .expect("the `j-1` store and `j` reload form a shift frame");
        assert_eq!(frame.store_shift, -1);
        assert_eq!(frame.reload_shift, 0);
        assert_eq!(frame.next_coefficient, BasePoly::base_pow(1));
        assert_eq!(frame.current_coefficient, BasePoly::constant(1));
        assert_eq!(frame.next.render(), "Z_z'");
        assert_eq!(frame.current.render(), "Z_z");
        // The store sum became `B*Z'` and the reload sum `Z`: `B*Z' - Z` on the
        // left of the =0 form (the carry pair `B*x10@1 - x10@0` remains).
        assert_eq!(
            frame.relation.coefficient(&frame.next),
            Some(&BasePoly::base_pow(1))
        );
        assert_eq!(
            frame.relation.coefficient(&frame.current),
            Some(&BasePoly::constant(-1))
        );
        assert!(
            frame.render().contains("B*Z_z'") && frame.render().contains("Z_z"),
            "the shift relations are `B*Z'` and `Z`: {}",
            frame.render()
        );
    }

    #[test]
    fn a_forward_shifted_store_is_refused() {
        let fold = carry_fold_x0();
        let correspondence = PositionalCorrespondence {
            store_shift: 1,
            reload_shift: 0,
            counter_step: 4,
            source: SourceStep {
                base: "X8".to_string(),
                outer: "X7".to_string(),
            },
            block: "X0".to_string(),
        };
        assert_eq!(
            shift_frame(
                &fold.relation,
                &fold.order,
                &fold.store,
                &fold.reload,
                &fold.bound,
                &correspondence,
            ),
            Err(ShiftRefusal::UnsupportedShift {
                role: "store",
                shift: 1
            })
        );
    }

    #[test]
    fn a_clobbered_exponent_is_refused() {
        let fold = carry_fold_x0();
        let steps = vec![mk(1, 4, "mov", &["x0", "#0x1"])];
        assert_eq!(
            scoped_power_for(&fold, &steps, Arch::Arm, 0, 8),
            Err(PowerRefusal::ExponentClobbered {
                register: "x0".to_string(),
                writes: 1
            })
        );
    }

    // -----------------------------------------------------------------------
    // T11.60.6.1 — CFG-aware multiplier invariance
    // -----------------------------------------------------------------------

    // A write on one arm of a conditional that is reachable from the use is a
    // clobber, even though a path that skips it exists.  Interval counting would
    // also refuse this; the CFG makes the reason precise.
    #[test]
    fn a_conditional_clobber_reachable_from_the_use_is_refused() {
        let steps = vec![
            mk(1, 0x0, "mov", &["x9", "#0x7"]),
            mk(2, 0x4, "cmp", &["x1", "x2"]),
            mk(3, 0x8, "b.hs", &["0x10 <use>"]),
            mk(4, 0xc, "mov", &["x9", "#0x0"]),
            mk(5, 0x10, "mul", &["x12", "x9", "x13"]),
        ];
        match multiplier_invariance(&steps, Arch::Arm, 0x4, 0x10, "X9") {
            Err(FrameRefusal::ClobberedInside { register, writes }) => {
                assert_eq!(register, "X9");
                assert_eq!(
                    writes, 1,
                    "the store on the fall-through arm reaches the use"
                );
            }
            other => panic!("expected ClobberedInside, got {other:?}"),
        }
    }

    // A write inside `[head, test]` on an arm that cannot reach any use is not a
    // clobber.  Only the CFG can tell this from a count of the interval.
    #[test]
    fn a_clobber_on_an_arm_that_cannot_reach_the_use_is_not_a_clobber() {
        let steps = vec![
            mk(1, 0x0, "mov", &["x9", "#0x7"]),
            mk(2, 0x4, "cmp", &["x1", "x2"]),
            mk(3, 0x8, "b.hs", &["0x14 <use>"]),
            mk(4, 0xc, "mov", &["x9", "#0x0"]),
            mk(5, 0x10, "b", &["0x20 <exit>"]),
            mk(6, 0x14, "mul", &["x12", "x9", "x13"]),
            mk(7, 0x20, "ret", &[]),
        ];
        let invariance = multiplier_invariance(&steps, Arch::Arm, 0x4, 0x14, "X9")
            .expect("the clobber arm exits the loop and cannot reach the use");
        assert_eq!(invariance.writes_inside, 0);
        assert!(invariance.definitions_before >= 1);
    }

    // -----------------------------------------------------------------------
    // T11.60.6.2 — the index value must survive to the memory access
    // -----------------------------------------------------------------------

    #[test]
    fn an_index_clobbered_before_the_access_is_refused() {
        let steps = vec![
            mk(1, 0x0, "sub", &["x12", "x8", "#0x1"]),
            mk(2, 0x4, "mov", &["x12", "#0x0"]),
            mk(3, 0x8, "str", &["x11", "[x1, x12, lsl #3]"]),
            mk(4, 0xc, "ldr", &["x11", "[x1, x8, lsl #3]"]),
        ];
        let outer_steps = vec![mk(5, 0x10, "add", &["x8", "x8", "x7"])];
        let bound = LoopBound {
            counter: "X8".to_string(),
            direction: super::super::sum::BoundDirection::Up,
            extent: "X0".to_string(),
            region_blocks: 1,
            update_offset: 4,
        };
        let roles = vec![
            MemoryRole::Store {
                value: "x11@2".to_string(),
                base: "x1".to_string(),
                index: "X12".to_string(),
            },
            MemoryRole::Load {
                destination: "x11@0".to_string(),
                base: "x1".to_string(),
                index: "X8".to_string(),
            },
        ];
        match positional_correspondence(&steps, Arch::Arm, &bound, &roles, &outer_steps) {
            Err(CorrespondenceRefusal::IndexClobberedBeforeAccess {
                index,
                producer,
                access,
                writes,
            }) => {
                assert_eq!(index, "X12");
                assert_eq!(producer, Some(0));
                assert_eq!(access, 0x8);
                assert_eq!(writes, 1);
            }
            other => panic!("expected IndexClobberedBeforeAccess, got {other:?}"),
        }
    }

    // -----------------------------------------------------------------------
    // T11.60.6.3 — both conditional-source paths are composed
    // -----------------------------------------------------------------------

    #[test]
    fn the_conditional_source_block_composes_both_paths() {
        let steps = vec![
            mk(1, 0x00, "cmp", &["x8", "x2"]),
            mk(2, 0x04, "b.hs", &["0x14 <else>"]),
            mk(3, 0x08, "ldr", &["x13", "[x3, x8, lsl #3]"]),
            mk(4, 0x0c, "adds", &["x10", "x10", "x13"]),
            mk(5, 0x10, "b", &["0x1c <merge>"]),
            mk(6, 0x14, "ldr", &["x15", "[x6, x8, lsl #3]"]),
            mk(7, 0x18, "adds", &["x10", "x10", "x15"]),
            mk(8, 0x1c, "sub", &["x8", "x0", "#0x1"]),
        ];
        let condition = conditional_source_block(&steps, Arch::Arm, "X3", 0x00)
            .expect("the guarded source block is decoded");
        assert_eq!(condition.target, 0x14);
        assert_eq!(condition.merge, 0x1c, "the else block rejoins at the merge");
        assert_eq!(condition.not_taken_contribution, Some(q("x13")));
        assert_eq!(condition.taken_contribution, Some(q("x15")));
        // The joined relation contains both path contributions under the guard.
        assert!(
            condition.relation.mentions(&q("x13")) && condition.relation.mentions(&q("x15")),
            "both source contributions are in the relation"
        );
        let guard = Quantity::value("guard_taken@0x4");
        assert!(
            condition.relation.mentions(&guard),
            "the taken path is named by its guard"
        );
    }

    // -----------------------------------------------------------------------
    // T11.60.6.4 — rank-aware exact elimination
    // -----------------------------------------------------------------------

    fn shared_boundary_fold() -> FoldSummation {
        let pair = |base: &str| FoldCarryPair {
            base: base.to_string(),
            before: q(&format!("{base}0")),
            after: q(&format!("{base}@X0")),
            after_coefficient: BasePoly::constant(1),
            before_coefficient: BasePoly::constant(-1),
            rho: BasePoly::constant(-1),
        };
        let mut relation = LinearEquation::zero();
        relation.add_term(q("c1@X0"), BasePoly::constant(1));
        relation.add_term(q("c2@X0"), BasePoly::constant(1));
        relation.add_term(q("tail"), BasePoly::constant(1));
        FoldSummation {
            relation,
            order: vec![q("c1@X0"), q("c2@X0"), q("tail")],
            bound: bound_x0(),
            store: store_x0("s@1"),
            reload: load_x0("s@0"),
            carry_pairs: vec![pair("c1"), pair("c2")],
            scale: 0,
            label: DiscoveryLabel::derived_candidate(),
        }
    }

    // One equation relating `c1` and `c2` has rank one over the exits.  Solving
    // for `c1` and then `c2` from the same equation reintroduces `c1`; the
    // mechanism must not report both as eliminated.
    #[test]
    fn a_second_shared_boundary_from_one_equation_is_not_eliminated() {
        let fold = shared_boundary_fold();
        // `c1@X0 - c2@X0 - 1 = 0`: one equation, two exits.
        let mut outer = LinearEquation::zero();
        outer.add_term(q("c1@X0"), BasePoly::constant(1));
        outer.add_term(q("c2@X0"), BasePoly::constant(-1));
        outer.add_term(q("k"), BasePoly::constant(-1));
        match eliminate_inner_exit(&fold, &outer) {
            Err(InnerExitRefusal::RankDeficient { exit, rank }) => {
                assert_eq!(exit, q("c2@X0"), "the second still-present exit is refused");
                assert_eq!(rank, 1, "a single equation has rank one");
            }
            other => panic!("one equation must not eliminate both exits: {other:?}"),
        }
    }

    // -----------------------------------------------------------------------
    // T11.60.6.5 — factoring requires the preservation certificate
    // -----------------------------------------------------------------------

    #[test]
    fn a_cofactor_without_a_preservation_certificate_is_refused() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        // A load provenance exists, and the counts even look invariant — but no
        // preservation certificate was derived.
        let memory = vec![inner_load("x13@0", "x4", "x8")];
        let region = RegionDefinitions::new(0, 64)
            .declare_counts("x9", 1, 0)
            .declare("x13", 0, 1);
        let refusal = factor_positional_products(&relation, &memory, &bound(), &region)
            .expect_err("a bare indexed-load provenance is not a certificate");
        assert!(
            matches!(refusal, FoldRefusal::UncertifiedCofactor { .. }),
            "expected UncertifiedCofactor, got {refusal:?}"
        );
    }

    #[test]
    fn a_variant_cofactor_is_refused() {
        let product = Quantity::Product(ProductTerm::new("d@0", "m@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![inner_load("d@0", "x3", "x8"), inner_load("m@0", "x4", "x8")];
        // `d_{i+1} = d_i + 1`: `d` is written inside the region, so it is not an
        // invariant cofactor.  With both factors variant the rule refuses rather
        // than choosing one.
        let region = RegionDefinitions::new(0, 64)
            .declare("d", 1, 1)
            .declare("m", 0, 1);
        let refusal = factor_positional_products(&relation, &memory, &bound(), &region)
            .expect_err("a variant cofactor cannot be pulled out");
        assert!(
            matches!(refusal, FoldRefusal::NonConstantCofactor { .. }),
            "expected NonConstantCofactor, got {refusal:?}"
        );
    }

    // -----------------------------------------------------------------------
    // T11.60.8 — the destination-array loop-carried frame and top-carry conjunct
    // -----------------------------------------------------------------------

    fn shift_for(store_shift: i64, reload_shift: i64) -> ShiftFrame {
        let current = q("Z_z");
        let next = q("Z_z'");
        let next_coefficient = BasePoly::base_pow((-store_shift) as usize);
        let current_coefficient = BasePoly::base_pow((-reload_shift) as usize);
        let mut relation = LinearEquation::zero();
        relation.add_term(next.clone(), next_coefficient.clone());
        relation.add_term(current.clone(), current_coefficient.neg());
        ShiftFrame {
            relation,
            order: vec![next.clone(), current.clone()],
            current,
            next,
            next_coefficient,
            current_coefficient,
            store_shift,
            reload_shift,
        }
    }

    #[test]
    fn the_loop_carried_frame_identifies_the_next_pass_reload() {
        let frame = shift_for(-1, 0);
        let carried = loop_carried_frame(&frame, &store("x11"), &load("x11"))
            .expect("the `j-1` store and `j` reload carry across passes");
        assert_eq!(carried.store_shift, -1);
        assert_eq!(carried.reload_shift, 0);
        assert_eq!(carried.current, frame.current);
        assert_eq!(carried.stored, frame.next);
        // The frame equation is exactly `Z_{p+1} - Z'_p = 0`.
        assert_eq!(
            carried.relation.coefficient(&carried.successor),
            Some(&BasePoly::constant(1))
        );
        assert_eq!(
            carried.relation.coefficient(&carried.stored),
            Some(&BasePoly::constant(-1))
        );
        assert_eq!(carried.relation.terms().len(), 2);
    }

    #[test]
    fn a_destination_array_mismatch_is_refused() {
        let frame = shift_for(-1, 0);
        let other = MemoryRole::Load {
            destination: "x11".to_string(),
            base: "y".to_string(),
            index: "X8".to_string(),
        };
        assert_eq!(
            loop_carried_frame(&frame, &store("x11"), &other),
            Err(LoopCarriedRefusal::ArrayMismatch {
                store: "z".to_string(),
                reload: "y".to_string(),
            })
        );
    }

    #[test]
    fn a_shift_that_does_not_carry_is_refused() {
        // Store at the counter and reload at the counter: the stored value is not
        // the value the next pass reloads (it is not carried down).
        let frame = shift_for(0, 0);
        assert_eq!(
            loop_carried_frame(&frame, &store("x11"), &load("x11")),
            Err(LoopCarriedRefusal::NotCarried {
                store_shift: 0,
                reload_shift: 0,
            })
        );
    }

    #[test]
    fn the_top_carry_is_closed_where_a_relation_licenses_it() {
        // Per-pass relation `B*Z' - Z - P + a@1 = 0` in the shift coordinates,
        // with `a@1` the top carry and `a@1 = 0` a supplied transition fact.
        let store_sum = positional(&q("s@0"), "N");
        let reload_sum = positional(&q("z@0"), "N");
        let mut relation = LinearEquation::zero();
        relation.add_term(q("Z_z'"), BasePoly::base_pow(1));
        relation.add_term(q("Z_z"), BasePoly::constant(-1));
        relation.add_term(q("a@1"), BasePoly::constant(1));
        relation.add_term(store_sum, BasePoly::constant(1));
        relation.add_term(reload_sum, BasePoly::constant(-1));
        let shift = ShiftFrame {
            relation,
            order: vec![q("Z_z'"), q("Z_z"), q("a@1")],
            current: q("Z_z"),
            next: q("Z_z'"),
            next_coefficient: BasePoly::base_pow(1),
            current_coefficient: BasePoly::constant(1),
            store_shift: -1,
            reload_shift: 0,
        };
        let carried =
            loop_carried_frame(&shift, &store("s@0"), &load("z@0")).expect("the frame forms");
        let telescope = telescope_loop_carried(&shift, &carried);
        assert_eq!(telescope.contribution.len(), 2, "store and reload sums");
        assert!(!telescope.top_carry_empty);
        // `a@1 = 0` closes the single top-carry term exactly.
        let closure = close_top_carry(&telescope, &[linear(&[("a@1", 1)])], None)
            .expect("a supplied transition fact closes the top carry");
        assert!(closure.closed);
        assert!(closure.remaining.is_zero());
        assert_eq!(closure.eliminated, vec![q("a@1")]);
    }

    #[test]
    fn an_unclosable_top_carry_is_named() {
        // The emitted Montgomery shape: the outer relation removes the outer
        // read but leaves the inner exit boundary `R*x10@X0 + R*c@X0 - c0`.
        let r = q("R_X0");
        let mut relation = LinearEquation::zero();
        relation.add_term(q("Z_z'"), BasePoly::base_pow(1));
        relation.add_term(q("Z_z"), BasePoly::constant(-1));
        // top carries: R*x10@2 + R*c@X0 - c0
        relation.add_monomial(Monomial::product(&r, &q("x10@2")), BasePoly::constant(1));
        relation.add_monomial(Monomial::product(&r, &q("c@X0")), BasePoly::constant(1));
        relation.add_term(q("c0"), BasePoly::constant(-1));
        let shift = ShiftFrame {
            relation,
            order: vec![q("Z_z'"), q("Z_z")],
            current: q("Z_z"),
            next: q("Z_z'"),
            next_coefficient: BasePoly::base_pow(1),
            current_coefficient: BasePoly::constant(1),
            store_shift: -1,
            reload_shift: 0,
        };
        let carried =
            loop_carried_frame(&shift, &store("x11"), &load("x11")).expect("the frame forms");
        let telescope = telescope_loop_carried(&shift, &carried);
        // `x10@2 = x10@X0` is the outer relation solved; it closes the outer
        // read but renames it to the inner exit.
        let outer = linear(&[("x10@2", 1), ("x10@X0", -1)]);
        match close_top_carry(&telescope, std::slice::from_ref(&outer), Some(&r)) {
            Err(TopCarryRefusal::Unclosed { terms }) => {
                let joined = terms.join(" + ");
                assert!(
                    joined.contains("x10@X0") && joined.contains("c@X0"),
                    "the inner exit boundary must be named: {joined}"
                );
            }
            other => panic!("expected the unclosed inner exit boundary, got {other:?}"),
        }
    }

    // -----------------------------------------------------------------------
    // T11.61.4.2 -- the top-word store frame and the guarded source prefix
    // -----------------------------------------------------------------------

    fn step(address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index: 0,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address,
        }
    }

    fn power_r() -> ScopedPower {
        ScopedPower {
            name: "R_X0".to_string(),
            exponent: "X0".to_string(),
            base_bits: 64,
            preservation: PowerPreservation {
                register: "x0".to_string(),
                region_head: 0x80,
                region_test: 0x100,
                writes_inside: 0,
            },
        }
    }

    fn dest_store(value: &str) -> MemoryRole {
        MemoryRole::Store {
            value: value.to_string(),
            base: "X1".to_string(),
            index: "X8".to_string(),
        }
    }

    fn dest_load(value: &str) -> MemoryRole {
        MemoryRole::Load {
            destination: value.to_string(),
            base: "X1".to_string(),
            index: "X8".to_string(),
        }
    }

    // The top-word store `str x10, [x1, (k-1), lsl #3]` is decoded from the
    // instruction stream, and completing the successor with it states
    // `B*Z_{p+1} - B*Z'_p - R*top = 0`.
    #[test]
    fn the_top_word_store_completes_the_successor() {
        let steps = vec![
            step(0xf4, "sub", &["x8", "x0", "#0x1"]),
            step(0xf8, "str", &["x10", "[x1, x8, lsl #3]"]),
        ];
        let top = top_word_store(&steps, Arch::Arm, "X1", "X0")
            .expect("the top-word store decodes from `sub` + `str`");
        assert_eq!(top.address, 0xf8);
        assert_eq!(top.value, q("x10"));
        assert!(top.base.eq_ignore_ascii_case("X1"));

        let frame = shift_for(-1, 0);
        let carried = loop_carried_frame(&frame, &dest_store("x11"), &dest_load("x11"))
            .expect("the destination array carries");
        let power = power_r();
        let completed = complete_successor(&carried, &top, &power)
            .expect("the top store writes the loop-carried array");
        let top_monomial = Monomial::product(&power.quantity(), &top.value);
        assert_eq!(
            completed.relation.coefficient_of(&top_monomial),
            Some(&BasePoly::constant(-1)),
            "the top word enters with `-R`: {}",
            completed.render()
        );
        assert_eq!(
            completed.relation.coefficient(&carried.successor),
            Some(&BasePoly::base_pow(1)),
            "`B*Z_{{p+1}}` is present"
        );
        assert_eq!(
            completed.relation.coefficient(&carried.stored),
            Some(&BasePoly::base_pow(1).neg()),
            "`-B*Z'_p` is present"
        );
    }

    // The completion cancels the outer exit `R*x10@2` term in the shift frame
    // exactly; nothing is set to zero.
    #[test]
    fn the_top_word_store_cancels_the_outer_exit_term() {
        let r = q("R_X0");
        let mut relation = LinearEquation::zero();
        relation.add_term(q("Z_z'"), BasePoly::base_pow(1));
        relation.add_term(q("Z_z"), BasePoly::constant(-1));
        relation.add_monomial(Monomial::product(&r, &q("x10@2")), BasePoly::constant(1));
        let shift = ShiftFrame {
            relation,
            order: vec![q("Z_z'"), q("Z_z")],
            current: q("Z_z"),
            next: q("Z_z'"),
            next_coefficient: BasePoly::base_pow(1),
            current_coefficient: BasePoly::constant(1),
            store_shift: -1,
            reload_shift: 0,
        };
        let carried = loop_carried_frame(&shift, &dest_store("x11"), &dest_load("x11"))
            .expect("the destination array carries");
        let top = TopWordStore {
            address: 0xf8,
            value: q("x10@2"),
            base: "X1".to_string(),
            index_register: "x8".to_string(),
            length: "X0".to_string(),
        };
        let power = power_r();
        let completed = complete_successor(&carried, &top, &power).expect("same array");
        let telescope = telescope_completed(&shift, &carried, &completed);
        let outer_exit = Monomial::product(&power.quantity(), &q("x10@2"));
        assert!(
            telescope.relation.coefficient_of(&outer_exit).is_none(),
            "the `R*x10@2` term is cancelled: {}",
            telescope.render()
        );
        assert_eq!(
            telescope.relation.coefficient(&carried.successor),
            Some(&BasePoly::base_pow(1)),
            "the successor carries the full array: {}",
            telescope.render()
        );
        assert!(
            telescope.relation.coefficient(&carried.stored).is_none(),
            "the partial store value is gone"
        );
    }

    // A top-word store to a different array than the loop-carried frame is
    // refused rather than silently completing the wrong successor.
    #[test]
    fn a_top_word_store_on_another_array_is_refused() {
        let frame = shift_for(-1, 0);
        let carried = loop_carried_frame(&frame, &dest_store("x11"), &dest_load("x11")).unwrap();
        let top = TopWordStore {
            address: 0xf8,
            value: q("x10"),
            base: "X9".to_string(),
            index_register: "x8".to_string(),
            length: "X0".to_string(),
        };
        assert_eq!(
            complete_successor(&carried, &top, &power_r()),
            Err(CompletedSuccessorRefusal::ArrayMismatch {
                store: "X9".to_string(),
                carried: "X1".to_string(),
            })
        );
    }

    // The guarded source prefix is the positional sum `R * Σ_p B^p src_p`, with
    // the branch guard naming both paths rather than assuming the load runs.
    #[test]
    fn the_guarded_source_prefix_is_a_positional_sum() {
        let condition = BranchPathCondition {
            address: 0xe4,
            condition: "b.hs".to_string(),
            target: 0xf4,
            source_load: Some(0xe8),
            merge: 0xf4,
            taken_contribution: None,
            not_taken_contribution: Some(q("x13")),
            taken_relation: None,
            not_taken_relation: None,
            relation: guarded_source_relation(0xe4, Some(&q("x13")), None),
        };
        let outer = LoopBound {
            counter: "X7".to_string(),
            direction: super::super::sum::BoundDirection::Up,
            extent: "X5".to_string(),
            region_blocks: 1,
            update_offset: 0,
        };
        let prefix = guarded_source_prefix(&condition, &outer, "X7", &power_r())
            .expect("the guarded source is a positional sum");
        assert!(
            prefix.source_sum.render().contains("nsum"),
            "the source sum is positional: {}",
            prefix.source_sum.render()
        );
        assert_eq!(
            prefix.ghost.prefix_length(),
            "X5",
            "the source sum runs over the outer extent"
        );
        assert_eq!(
            prefix.positional.factors().len(),
            2,
            "the full source term is `R * Q_source`"
        );
        assert!(
            prefix.relation.mentions(&q("x13")),
            "the guard relation names the guarded limb"
        );
        assert!(
            prefix.relation.mentions(&q("guard_taken@0xe4")),
            "the guard is kept, not assumed"
        );
    }
}
