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

/// The label a producer attaches to the relation it derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryLabel {
    /// The relation was produced from the decoded transitions at the site named
    /// in [`LabelledRelation::site`].
    Discovered,
}

/// The discovered relation together with its label and construction site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelledRelation {
    pub label: DiscoveryLabel,
    pub relation: LinearEquation,
    /// The producer that emitted the label (the act-site rule).
    pub site: &'static str,
}

impl FoldSummation {
    /// The discovered relation, labelled at this construction site.
    pub fn discovered(&self) -> LabelledRelation {
        LabelledRelation {
            label: self.label,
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
    /// A positional product has no inner-loop-invariant cofactor to pull out
    /// (both factors are inner-counter-indexed loads).
    NonConstantCofactor { detail: String },
    /// A positional product has no inner-counter-indexed factor to sum as the
    /// modulus (neither factor is an indexed load).
    NoIndexedFactor { detail: String },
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
        if let Some(valuation) = coefficient.coeffs().iter().position(|c| !c.is_zero()) {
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
    let fold = FoldSummation {
        relation: out,
        order,
        bound: bound.clone(),
        store,
        reload,
        carry_pairs,
        scale,
        label: DiscoveryLabel::Discovered,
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
#[allow(clippy::result_large_err)]
pub fn eliminate_inner_exit(
    fold: &FoldSummation,
    outer: &LinearEquation,
) -> Result<InnerExitElimination, InnerExitRefusal> {
    let mut relation = fold.relation.clone();
    let mut order = fold.order.clone();
    let mut eliminated: Vec<(Quantity, BasePoly)> = Vec::new();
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
            continue;
        };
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
    }
    if eliminated.is_empty() {
        return Err(InnerExitRefusal::NoExit {
            detail: "the outer relation reads no fold exit".to_string(),
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    order.retain(|quantity| {
        relation.coefficient(quantity).is_some() && seen.insert(quantity.clone())
    });
    Ok(InnerExitElimination {
        relation,
        eliminated,
        order,
    })
}

/// Evidence that the per-pass multiplier `d` is invariant across the inner
/// loop: it has a reaching definition before the region head and **no** write
/// inside `[head, test]`, so `∀k<K, d_k = d`.  This is a frame fact derived from
/// the decoded writes, not from a repeated register name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiplierInvariance {
    /// The canonical register that supplies `d`.
    pub register: String,
    /// Number of decoded writes before the region head (at least one).
    pub definitions_before: usize,
    /// Number of decoded writes inside the region (must be zero).
    pub writes_inside: usize,
}

/// Why the multiplier-invariance frame fact could not be established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameRefusal {
    /// The register has no decoded write before the region head.
    NotDefinedBefore { register: String },
    /// The register is written inside the region, so `d` changes per pass.
    ClobberedInside { register: String, writes: usize },
}

/// Establish `∀k<K, d_k = d` for the inner loop `[head, test]` from the decoded
/// writes of `register`.
pub fn multiplier_invariance(
    steps: &[Step],
    arch: Arch,
    head: i64,
    test: i64,
    register: &str,
) -> Result<MultiplierInvariance, FrameRefusal> {
    let canonical = register.to_ascii_lowercase();
    let writes_inside = steps
        .iter()
        .filter(|step| step.address >= head && step.address <= test)
        .filter(|step| super::eliminate::step_writes_register(step, arch.as_str(), &canonical))
        .count();
    let definitions_before = steps
        .iter()
        .filter(|step| step.address < head)
        .filter(|step| super::eliminate::step_writes_register(step, arch.as_str(), &canonical))
        .count();
    if definitions_before == 0 {
        return Err(FrameRefusal::NotDefinedBefore {
            register: register.to_string(),
        });
    }
    if writes_inside != 0 {
        return Err(FrameRefusal::ClobberedInside {
            register: register.to_string(),
            writes: writes_inside,
        });
    }
    Ok(MultiplierInvariance {
        register: register.to_string(),
        definitions_before,
        writes_inside,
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
    IndexNotShiftOfCounter { index: String, counter: String },
    MissingSourceStep,
}

fn immediate(token: &str) -> Option<i64> {
    super::sum::parse_immediate(token)
}

fn register_of(token: &str) -> Option<String> {
    crate::tools::derive::canonical_register(token).map(|(name, _)| name)
}

/// Decode the store/reload shift and the outer source step.
///
/// The store index is either the counter itself or a register written by
/// `sub|add <index>, <counter>, #c`; the same for the reload.  The outer source
/// step is the same-register `add <s>, <s>, <o>` in the outer body whose third
/// operand is a register.  Nothing is keyed on a routine name.
pub fn positional_correspondence(
    steps: &[Step],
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
    let shift_of = |index: &str| -> Result<i64, CorrespondenceRefusal> {
        if index.eq_ignore_ascii_case(&bound.counter) {
            return Ok(0);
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
                    return Ok(signed);
                }
            }
        }
        Err(CorrespondenceRefusal::IndexNotShiftOfCounter {
            index: index.to_string(),
            counter: bound.counter.clone(),
        })
    };
    let store_shift = shift_of(&store)?;
    let reload_shift = shift_of(&reload)?;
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

/// A conditional block in the outer body: a forward branch over a source load.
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

/// Encode the branch path condition around the conditional source load/add.
///
/// A forward conditional branch (`b.hs`/`b.lo`) in the outer body that skips a
/// load from `source_base` is returned with its condition and guarded range.  The
/// generated composition treats the source add as unconditional; this record is
/// the missing premise it would need.
pub fn conditional_source_block(
    steps: &[Step],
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
        if source_load.is_some() {
            return Ok(BranchPathCondition {
                address: step.address,
                condition: step.mnemonic.clone(),
                target,
                source_load,
            });
        }
    }
    Err(FoldRefusal::ShapeNotCovered {
        detail: "no forward conditional branch guards a source load".to_string(),
    })
}

// ---------------------------------------------------------------------------
// Factoring a positional product and the ratio-B outer weighted sum
// ---------------------------------------------------------------------------

/// One positional product `Σ_k B^k (c · m_k)` rewritten as `c · N`, where
/// `N = Σ_k B^k m_k` is the modulus positional sum and is carried as a
/// **coefficient** in the extended ring `Z[B][N]` (T11.59.5.2).
///
/// The split is decoded, not named: `m_k` is the factor that matches a
/// [`MemoryRole::Load`] indexed by the fold's counter (the inner loop reloads it
/// each pass), and `c` is the other factor, which the loop does not write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoredModulus {
    /// The inner-loop-invariant cofactor `c` (the per-pass multiplier).
    pub cofactor: Quantity,
    /// The modulus positional sum `N = Σ_k B^k m_k` (its defining value).
    pub modulus: Quantity,
    /// `N` as an element of the coefficient ring `Z[B][N]`.
    pub modulus_coefficient: BasePoly,
    /// The decoded load role that supplies `m_k` (indexed by the inner counter).
    pub load: MemoryRole,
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
}

impl FactoredProducts {
    /// Render the factored relation in the symbolic-base style.
    pub fn render(&self) -> String {
        self.relation
            .render_monomials_with(Base::Symbol, &self.order)
    }
}

/// Factor every positional product `Σ_k B^k (c · m_k)` in `relation` to
/// `c · Σ_k B^k m_k`.
///
/// A product is factored only when exactly one of its factors is an indexed
/// load over `bound.counter` (the modulus limb `m_k`) and the other is not
/// written by the loop (the invariant cofactor `c`).  A product whose two
/// factors both vary (two indexed loads) is refused
/// ([`FoldRefusal::NonConstantCofactor`]); a product with no indexed factor is
/// refused ([`FoldRefusal::NoIndexedFactor`]).  Nothing is keyed on a routine,
/// register or task name: the roles come from the decoded [`MemoryRole`]s and the
/// counter from the decoded [`LoopBound`].
pub fn factor_positional_products(
    relation: &LinearEquation,
    memory: &[MemoryRole],
    bound: &LoopBound,
) -> Result<FactoredProducts, FoldRefusal> {
    let inner_counter = &bound.counter;
    let load_of = |read: &super::expr::StateRead| -> Option<MemoryRole> {
        let ValueTerm::Name(name) = read.quantity() else {
            return None;
        };
        memory
            .iter()
            .find(|role| {
                matches!(role, MemoryRole::Load { destination, index, .. }
                    if destination == name && index.eq_ignore_ascii_case(inner_counter))
            })
            .cloned()
    };
    let mut out = LinearEquation::zero();
    let mut order: Vec<Monomial> = Vec::new();
    let mut moduli: Vec<FactoredModulus> = Vec::new();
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
        if let Some((left, right, sum_bound)) = product {
            let left_load = load_of(left);
            let right_load = load_of(right);
            let (cofactor, modulus_read, load) = match (left_load, right_load) {
                (Some(_), Some(_)) => {
                    return Err(FoldRefusal::NonConstantCofactor {
                        detail: format!(
                            "both factors of `{}` are inner-counter-indexed loads",
                            monomial.render()
                        ),
                    });
                }
                (None, None) => {
                    return Err(FoldRefusal::NoIndexedFactor {
                        detail: format!(
                            "neither factor of `{}` is an inner-counter-indexed load",
                            monomial.render()
                        ),
                    });
                }
                (Some(load), None) => (right, left, load),
                (None, Some(load)) => (left, right, load),
            };
            let cofactor_quantity = Quantity::Value(cofactor.quantity().clone());
            let modulus = positional(&Quantity::Value(modulus_read.quantity().clone()), sum_bound);
            // The factoring moves `N` out of the monomial and into the
            // coefficient: the term is `cofactor` with coefficient `c·N`.
            let modulus_coefficient = BasePoly::modulus();
            let factored = Monomial::of(cofactor_quantity.clone());
            out.add_monomial(factored.clone(), coefficient.mul(&modulus_coefficient));
            order.push(factored);
            moduli.push(FactoredModulus {
                cofactor: cofactor_quantity,
                modulus,
                modulus_coefficient,
                load,
                coefficient: coefficient.clone(),
                justification: NSUM_LMUL_WEIGHTED,
            });
            continue;
        }
        out.add_monomial(monomial.clone(), coefficient.clone());
        order.push(monomial.clone());
    }
    Ok(FactoredProducts {
        relation: out,
        order,
        moduli,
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
    /// `N` as an element of the coefficient ring `Z[B][N]`.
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
    // `N` is a coefficient in `Z[B][N]`, so the per-pass term is the degree-2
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
        for coefficient in poly.coeffs() {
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

    use super::super::weighted_sum::introduce_weighted_sum;

    fn inner_load(destination: &str, base: &str, index: &str) -> MemoryRole {
        MemoryRole::Load {
            destination: destination.to_string(),
            base: base.to_string(),
            index: index.to_string(),
        }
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
    // exactly one factor is an inner-counter-indexed load (`m_k`) and the other
    // is loop-invariant (`c`).  The modulus sum is recognised from the decoded
    // load role, not a name.
    #[test]
    fn a_positional_product_factors_out_its_invariant_cofactor() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![inner_load("x13@0", "x4", "x8")];
        let factored = factor_positional_products(&relation, &memory, &bound())
            .expect("one invariant cofactor and one indexed load factor");
        assert_eq!(factored.moduli.len(), 1);
        let modulus = &factored.moduli[0];
        assert_eq!(
            modulus.cofactor,
            q("x9@0"),
            "the cofactor is the first factor"
        );
        assert_eq!(
            modulus.modulus,
            positional(&q("x13@0"), "N"),
            "the modulus is the positional sum over the indexed load"
        );
        assert_eq!(modulus.load, inner_load("x13@0", "x4", "x8"));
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

    // Both factors indexed by the inner counter: neither can be pulled out, so
    // the factoring is refused rather than guessed.
    #[test]
    fn a_non_constant_cofactor_is_refused() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let memory = vec![
            inner_load("x9@0", "x3", "x8"),
            inner_load("x13@0", "x4", "x8"),
        ];
        let refusal = factor_positional_products(&relation, &memory, &bound())
            .expect_err("two varying factors cannot be factored");
        assert!(
            matches!(refusal, FoldRefusal::NonConstantCofactor { .. }),
            "expected NonConstantCofactor, got {refusal:?}"
        );
    }

    // A product with no inner-counter-indexed factor has no modulus limb to sum.
    #[test]
    fn a_product_without_an_indexed_factor_is_refused() {
        let product = Quantity::Product(ProductTerm::new("x9@0", "x13@0"));
        let mut relation = LinearEquation::zero();
        relation.add_term(positional(&product, "N"), BasePoly::constant(1));
        let refusal = factor_positional_products(&relation, &[], &bound())
            .expect_err("no decoded load means no modulus limb");
        assert!(
            matches!(refusal, FoldRefusal::NoIndexedFactor { .. }),
            "expected NoIndexedFactor, got {refusal:?}"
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
            factor_positional_products(&relation, &memory, &bound()).expect("the product factors");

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

        let introduction = introduce_weighted_sum(&outer.residual, &outer.weight, &outer.atom, "P")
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
        };
        let refusal = sum_outer_weighted(&factored, &outer_bound(), "X7")
            .expect_err("no per-pass contribution");
        assert!(matches!(refusal, FoldRefusal::MissingContribution));
    }

    // -----------------------------------------------------------------------
    // The coefficient ring Z[B][N] and the construction-site label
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
        assert!(!modulus.is_n_free());
        assert_eq!(modulus.n_degree(), Some(1));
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

    #[test]
    fn the_discovered_fold_is_labelled_at_its_construction_site() {
        let mut relation = linear(&[("s@1", 1), ("s@0", -1)]);
        relation.add_term(q("x10@1"), BasePoly::base_pow(1));
        relation.add_term(q("x10@0"), BasePoly::constant(-1));
        let fold = sum_weighted_fold(&relation, &[store("s@1"), load("s@0")], &bound())
            .expect("the synthetic fold forms");
        let labelled = fold.discovered();
        assert_eq!(labelled.label, DiscoveryLabel::Discovered);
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
        let correspondence = positional_correspondence(&steps, &bound, &roles, &outer_steps)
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
        let condition = conditional_source_block(&steps, "X3", 0xdc)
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
}
