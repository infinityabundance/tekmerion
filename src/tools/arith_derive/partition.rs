//! Memory-sum partition identities as admissible *basis facts* (T11.38.4).
//!
//! The remainder split of the `madd` chain,
//!
//! ```text
//! Z_k = B^k*z_k + R,
//! ```
//!
//! is not an arithmetic transition: it is a *definitional decomposition* of the
//! destination array.  The whole-array quantity
//!
//! ```text
//! Z_k = Σ_{j<p} B^j * z_j
//! ```
//!
//! splits at any index `i` into the positional term and the complement
//!
//! ```text
//! Σ_{j<p} B^j z_j = B^i z_i + Σ_{j<p, j≠i} B^j z_j.
//! ```
//!
//! The weight `B^i` has a *symbolic* exponent (`i` is the outer pass counter, not
//! a numeral), so it is not a coefficient in `Z[B]`.  It is carried as a
//! first-class [`SymbolicWeight`] atom (see [`super::expr`]).  This module builds
//! the identity from that representation and exposes the factoring operation
//! `whole ↦ (B^i z_i, complement)` the telescope uses when it inverts a defect.
//!
//! The identity is admitted *as a basis fact*, not derived from the decoded
//! transitions: it is true by the definition of the finite positional sum, and a
//! linear solver over the transition equations alone can never reach it (XCII.175
//! named exactly that obstruction).  Nothing here runs the kernel.

use super::expr::{
    fresh_binder, BasePoly, IndexVar, IndexedExpr, LinearEquation, Quantity, RegionWrites,
    SymbolicWeight, ValueTerm,
};

/// The positional memory sum `Σ_{j<bound} B^j · array[j]` and its partition at a
/// chosen index.
///
/// `index` is the exponent that is factored out (the outer pass counter for the
/// `madd` chain); `binder` is the sum's own bound variable and is kept distinct
/// from `index` so the identity is `Σ_j … = B^i (…) + Σ_{j≠i} …`, not a
/// self-referential deletion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryPartition {
    /// The array base register (e.g. `x1`).
    array: String,
    /// The number of limbs summed (`p`, the destination length).
    bound: String,
    /// The bound variable of the sum (`j`).
    binder: IndexVar,
    /// The index factored out / deleted (`i`, the outer pass counter).
    index: String,
}

impl MemoryPartition {
    /// Build the partition of `array[0..bound]` at `index`.
    pub fn new(
        array: impl Into<String>,
        bound: impl Into<String>,
        index: impl Into<String>,
    ) -> MemoryPartition {
        let array = array.into();
        let bound = bound.into();
        let index = index.into();
        let binder = IndexVar::new(fresh_binder("j", &[&bound, &index]));
        MemoryPartition {
            array,
            bound,
            binder,
            index,
        }
    }

    pub fn array(&self) -> &str {
        &self.array
    }

    pub fn bound(&self) -> &str {
        &self.bound
    }

    pub fn index(&self) -> &str {
        &self.index
    }

    fn element(&self, fresh: bool) -> Quantity {
        Quantity::Value(ValueTerm::MemoryElement {
            array: self.array.clone(),
            index: self.binder.clone(),
            fresh,
        })
    }

    fn body(&self, fresh: bool) -> IndexedExpr {
        IndexedExpr::of_quantity(&self.element(fresh), &self.binder, &RegionWrites::unknown())
    }

    /// The whole-array quantity `Σ_{j<bound} B^j array[j]`.
    pub fn whole(&self, fresh: bool) -> Quantity {
        Quantity::Value(ValueTerm::WeightedPartialSum {
            body: Box::new(self.body(fresh)),
            bound: self.bound.clone(),
        })
    }

    /// The positional term `B^i · array[i]`, with `B^i` a symbolic weight.
    pub fn term(&self, fresh: bool) -> Quantity {
        Quantity::Value(ValueTerm::WeightedAtom {
            weight: SymbolicWeight::symbolic(self.index.clone()),
            atom: Box::new(ValueTerm::MemoryElement {
                array: self.array.clone(),
                index: IndexVar::new(self.index.clone()),
                fresh,
            }),
        })
    }

    /// The complement `Σ_{j<bound, j≠i} B^j array[j]`.
    pub fn complement(&self, fresh: bool) -> Quantity {
        Quantity::Value(ValueTerm::DeletedSum {
            body: Box::new(self.body(fresh)),
            bound: self.bound.clone(),
            deleted: self.index.clone(),
        })
    }

    /// Factor `B^i` out of the whole sum: return `(B^i array[i], complement)`
    /// such that `whole = term + complement`.
    ///
    /// This is the operation the telescope needs; it is *derived from the typed
    /// representation*, not special-cased for a literal index.
    pub fn factor(&self, fresh: bool) -> (Quantity, Quantity) {
        (self.term(fresh), self.complement(fresh))
    }

    /// The recorded definitional expansion of the partition identity.
    ///
    /// The fact holds by unfolding [`ValueTerm::WeightedPartialSum`] (the finite
    /// `nsum` over `{j | j < bound}`) and splitting the sum at `index`.  The
    /// expansion is recorded so a reader can replay the equality rather than
    /// take the identity on trust.
    pub fn definitional_expansion(&self) -> String {
        format!(
            "Σ_{{j<{bound}}} B^j·{array}[j] = B^{index}·{array}[{index}] + \
             Σ_{{j<{bound}, j≠{index}}} B^j·{array}[j]  \
             (unfold WeightedPartialSum: nsum over {{j | j < {bound}}} of 2 EXP (64*j)·{array}[j], split at j = {index})",
            bound = self.bound,
            array = self.array,
            index = self.index,
        )
    }

    /// The partition identity `whole = term + complement` as a linear relation
    /// `whole − term − complement = 0`, ready to be admitted as a basis fact.
    pub fn identity(&self, fresh: bool) -> LinearEquation {
        let (term, complement) = self.factor(fresh);
        let mut relation = LinearEquation::zero();
        relation.add_term(self.whole(fresh), BasePoly::constant(1));
        relation.add_term(term, BasePoly::constant(-1));
        relation.add_term(complement, BasePoly::constant(-1));
        relation
    }

    /// The store-frame identity `whole' = B^i array[i]' + (old complement)`:
    /// the post-store whole array is the freshly written `i`-th limb plus the
    /// **unchanged** rest.  This is the pointwise store frame, expressed as the
    /// same partition at a fresh term, and it is what carries relation (4).
    pub fn store_frame(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.whole(true), BasePoly::constant(1));
        relation.add_term(self.term(true), BasePoly::constant(-1));
        // The complement keeps its pre-store value: the write touches only `i`.
        relation.add_term(self.complement(false), BasePoly::constant(-1));
        relation
    }
}

/// Whether a value term is a symbolic weighted atom `B^i * atom`.
pub fn is_weighted_atom(term: &ValueTerm) -> bool {
    matches!(term, ValueTerm::WeightedAtom { .. })
}

/// Whether a value term is the deleted positional sum `Σ_{j<p, j≠i} B^j …`.
pub fn is_deleted_sum(term: &ValueTerm) -> bool {
    matches!(term, ValueTerm::DeletedSum { .. })
}
