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
}

impl FoldSummation {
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
        substitution,
    })
}

// ---------------------------------------------------------------------------
// Factoring a positional product and the ratio-B outer weighted sum
// ---------------------------------------------------------------------------

/// One positional product `Σ_k B^k (c · m_k)` rewritten as `c · N`, where
/// `N = Σ_k B^k m_k` is the modulus positional sum.
///
/// The split is decoded, not named: `m_k` is the factor that matches a
/// [`MemoryRole::Load`] indexed by the fold's counter (the inner loop reloads it
/// each pass), and `c` is the other factor, which the loop does not write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoredModulus {
    /// The inner-loop-invariant cofactor `c` (the per-pass multiplier).
    pub cofactor: Quantity,
    /// The modulus positional sum `N = Σ_k B^k m_k`.
    pub modulus: Quantity,
    /// The decoded load role that supplies `m_k` (indexed by the inner counter).
    pub load: MemoryRole,
    /// The coefficient of the product term in the source relation.
    pub coefficient: BasePoly,
}

/// A relation with its positional product contributions factored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoredProducts {
    /// The rewritten relation (`Σ B^k (c·m_k)` replaced by `c·N`).
    pub relation: LinearEquation,
    /// The presentation order, over monomials (a factored term is degree-2).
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
            let factored = Monomial::product(&cofactor_quantity, &modulus);
            out.add_monomial(factored.clone(), coefficient.clone());
            order.push(factored);
            moduli.push(FactoredModulus {
                cofactor: cofactor_quantity,
                modulus,
                load,
                coefficient: coefficient.clone(),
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
    /// The modulus positional sum `N`.
    pub modulus: Quantity,
    /// The residual term `N · W · d`.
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
    let mut residual = LinearEquation::zero();
    residual.add_monomial(
        Monomial::from_factors(vec![
            contribution.modulus.clone(),
            weight.quantity(),
            atom.clone(),
        ]),
        contribution.coefficient.clone(),
    );
    Ok(OuterWeightedSum {
        weight,
        ghost,
        atom,
        modulus: contribution.modulus.clone(),
        residual,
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
        let factored_monomial = Monomial::product(&q("x9@0"), &modulus.modulus);
        assert_eq!(
            factored.relation.coefficient_of(&factored_monomial),
            Some(&BasePoly::constant(1)),
            "the product is rewritten as c*N: {}",
            factored.render()
        );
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
        let weighted = Monomial::from_factors(vec![
            outer.modulus.clone(),
            outer.weight.quantity(),
            q("x9@0"),
        ]);
        assert!(
            outer.residual.coefficient_of(&weighted).is_some(),
            "the residual is N*W*d: {}",
            outer.render()
        );

        let introduction = introduce_weighted_sum(&outer.residual, &outer.weight, &outer.atom, "P")
            .expect("the residual has the N*W*q shape");
        assert_eq!(
            introduction.coefficient,
            Monomial::of(outer.modulus.clone()),
            "the modulus N is read from the residual, not supplied"
        );
        assert_eq!(
            introduction.generator,
            Monomial::product(&outer.modulus, &introduction.ghost.quantity()),
            "the proposed correction is N*Q"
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
}
