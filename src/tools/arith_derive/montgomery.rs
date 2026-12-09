//! T11.62.4 — the Montgomery entry cancellation and the combined accumulator.
//!
//! Two pieces of the Montgomery reduction that the discovery pipeline left open
//! are made explicit here, generically (no routine, register or task id is a
//! key: every atom is a decoded role):
//!
//! 1. **The inverse precondition.** The routine requires a precomputed inverse
//!    `w` with `w·n0 ≡ -1 (mod B)` (`n0` the modulus' low limb, `B` the limb
//!    base). [`InversePrecondition`] admits that as the routine's specification
//!    fact and derives the first-limb cancellation: with `q = z0·w` the low word
//!    of `z0 + q·n0` vanishes modulo `B`, so `z0 + q·n0 = B·entry_carry` with
//!    `entry_carry = z0·C_inv` (`C_inv = (w·n0+1)/B`). The decoded entry carries
//!    (`c0`, the carry out of the low add, and `high = x10@0`) combine into that
//!    single carried value; they do **not** vanish to zero. [`EntryCancellation`]
//!    records the split `q·n0 = low + B·high`, the vanishing low word
//!    `z0 + low = B·t`, and the combination `t + high = entry_carry`, and
//!    [`EntryCancellation::check`] replays the exact linear combination.
//!
//! 2. **The combined accumulator.** Instead of eliminating the outer carry `C`
//!    as a residual, [`CombinedAccumulator`] keeps `T = Z + B^K·C` (the
//!    destination buffer plus its high carry). Substituting `Z = T − B^K·C` into
//!    the completed per-pass recurrence cancels the whole outer `C` frame, and
//!    [`CombinedPass`] reads the resulting ratio-`B` front
//!    `B·T_{j+1} = T_j + n·d_j + B^K·a_j` from the canonical relation (not a
//!    manual transcription). [`weighted_transport_contribution`] builds the
//!    weighted right-hand side `n·Q + B^K·A` of the general weighted recurrence,
//!    whose telescoped form is `B^N·T_N = T_0 + n·Q + B^K·A`.
//!
//! # Honest scope
//!
//! The combined accumulator's target holds exactly **once the entry carry is
//! folded into `T`** (it is the low-limb carry the pass starts with). With
//! `T = Z + B^K·C` alone, the surviving term is `entry_carry = z0·C_inv`, which
//! the precondition proves is the entry carried value and not zero. The
//! telescoped transport is the `OUTER_SHIFT_FOLD` instance of `RADIX_FOLD`; this
//! module only builds the typed relations, it does not run the kernel.

use super::certification::DiscoveryLabel;
use super::expr::{Base, BasePoly, LinearEquation, Monomial, Quantity};
use super::fold::LabelledRelation;
use super::library_fact::{LibraryFact, MONT_ENTRY_CARRY, MONT_INVERSE_PRECONDITION};
use super::weighted_sum::WeightedSumGhost;

fn base() -> BasePoly {
    BasePoly::base_pow(1)
}

fn one() -> BasePoly {
    BasePoly::constant(1)
}

fn neg_one() -> BasePoly {
    BasePoly::constant(-1)
}

/// Render a relation over its own support.
fn render(relation: &LinearEquation) -> String {
    let order: Vec<Monomial> = relation
        .terms()
        .iter()
        .map(|(monomial, _)| monomial.clone())
        .collect();
    relation.render_monomials_with(Base::Symbol, &order)
}

// ---------------------------------------------------------------------------
// The inverse precondition
// ---------------------------------------------------------------------------

/// The admitted specification precondition `w·n0 ≡ -1 (mod B)`.
///
/// This is the routine's contract, not a theorem about the code: the caller
/// supplies `w`. [`MONT_INVERSE_PRECONDITION`] is the kernel-checked normalised
/// form `(n0·w) MOD B = (B−1) MOD B ⇒ (n0·w + 1) MOD B = 0`; `C_inv` is the
/// quotient `(n0·w + 1) DIV B`, so `w·n0 + 1 = B·C_inv` exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InversePrecondition {
    /// The admitted fact id and statement.
    pub fact: LibraryFact,
    /// The modulus' low limb `n0`.
    pub modulus_limb: Quantity,
    /// The precomputed inverse `w`.
    pub inverse: Quantity,
    /// The quotient `C_inv = (w·n0 + 1) DIV B`.
    pub carry: Quantity,
}

impl InversePrecondition {
    /// Admit the precondition with a fresh quotient `C_inv`.
    pub fn admit(modulus_limb: Quantity, inverse: Quantity) -> InversePrecondition {
        InversePrecondition {
            fact: MONT_INVERSE_PRECONDITION,
            modulus_limb,
            inverse,
            carry: Quantity::value("C_inv"),
        }
    }

    /// The entry carry `z0·C_inv`.
    ///
    /// From `w·n0 + 1 = B·C_inv`, multiplying by `z0` and using `q = z0·w`:
    /// `z0 + q·n0 = B·(z0·C_inv)`.
    pub fn entry_carry(&self, z0: &Quantity) -> Monomial {
        Monomial::product(z0, &self.carry)
    }

    /// The precondition scaled by `z0`, homogeneous:
    /// `z0 + z0·w·n0 − B·(z0·C_inv) = 0`.
    ///
    /// The constant `+1` of `w·n0 + 1 = B·C_inv` is absorbed by multiplying
    /// through by `z0`; the equation stays linear over monomials (no constant
    /// term is introduced).
    pub fn scaled_entry(&self, z0: &Quantity) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(z0.clone(), one());
        relation.add_monomial(
            Monomial::from_factors(vec![
                z0.clone(),
                self.inverse.clone(),
                self.modulus_limb.clone(),
            ]),
            one(),
        );
        relation.add_monomial(self.entry_carry(z0), base().neg());
        relation
    }
}

// ---------------------------------------------------------------------------
// The entry cancellation for the first limb
// ---------------------------------------------------------------------------

/// The first-limb cancellation under the inverse precondition.
///
/// With the decoded product split `q·n0 = low + B·high` and `q = z0·w`:
///
/// ```text
/// z0 + low          = B·t             (the low word vanishes mod B)
/// t + high          = entry_carry     (the two carries combine)
/// z0 + q·n0         = B·entry_carry    (equivalently)
/// ```
///
/// `t` is the decoded carry (`c0`, the carry out of the low add) and `high` is
/// `x10@0`. Under the congruence `low` is exactly the complement of `z0` modulo
/// `B`, so `z0 + low` is a multiple of `B` and its low word is zero; the pair
/// `(c0, high)` does not vanish but combines into the single carried value
/// `z0·C_inv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryCancellation {
    /// The admitted fact this cancellation consumes.
    pub fact: LibraryFact,
    /// The destination's low limb at the pass entry `z0`.
    pub z0: Quantity,
    /// The per-pass multiplier `q = z0·w`.
    pub multiplier: Quantity,
    /// The modulus' low limb `n0`.
    pub modulus_limb: Quantity,
    /// The low word of `q·n0` (`x12@0`).
    pub low: Quantity,
    /// The high word of `q·n0` (`x10@0`).
    pub high: Quantity,
    /// The single carried value `z0·C_inv`.
    pub entry_carry: Monomial,
    /// The low-add carry `t` (`c0`).
    pub low_carry: Quantity,
    /// `q − z0·w = 0` (the multiplier definition).
    pub multiplier_definition: LinearEquation,
    /// `q·n0 − low − B·high = 0` (the `mul`/`umulh` split).
    pub product_split: LinearEquation,
    /// `z0 + z0·w·n0 − B·entry_carry = 0` (the precondition scaled by `z0`).
    pub scaled_precondition: LinearEquation,
    /// `z0 + q·n0 − B·entry_carry = 0` (after eliminating `q`).
    pub vanishing: LinearEquation,
    /// `z0 + low − B·t = 0` (the low word vanishes).
    pub low_word: LinearEquation,
    /// `t + high − entry_carry = 0` (the carries combine).
    pub carry_definition: LinearEquation,
}

impl EntryCancellation {
    /// Derive the cancellation from the admitted precondition and the decoded
    /// product split. `low_carry` is a fresh `t`.
    pub fn derive(
        pre: &InversePrecondition,
        z0: Quantity,
        multiplier: Quantity,
        low: Quantity,
        high: Quantity,
    ) -> EntryCancellation {
        // `q − z0·w = 0`.
        let mut multiplier_definition = LinearEquation::zero();
        multiplier_definition.add_term(multiplier.clone(), one());
        multiplier_definition.add_monomial(Monomial::product(&z0, &pre.inverse), neg_one());

        // `q·n0 − low − B·high = 0`.
        let mut product_split = LinearEquation::zero();
        product_split.add_monomial(Monomial::product(&multiplier, &pre.modulus_limb), one());
        product_split.add_term(low.clone(), neg_one());
        product_split.add_term(high.clone(), base().neg());

        // `z0 + q·n0 − B·entry_carry = 0` = scaled precondition + n0·(q − z0·w).
        let scaled_precondition = pre.scaled_entry(&z0);
        let vanishing = scaled_precondition
            .add(&multiplier_definition.multiply_monomial(&Monomial::of(pre.modulus_limb.clone())));

        let entry_carry = pre.entry_carry(&z0);
        let low_carry = Quantity::value("t_entry");

        // `t + high − entry_carry = 0`.
        let mut carry_definition = LinearEquation::zero();
        carry_definition.add_term(low_carry.clone(), one());
        carry_definition.add_term(high.clone(), one());
        carry_definition.add_monomial(entry_carry.clone(), neg_one());

        // `z0 + low − B·t = 0`, derived by elimination.
        let low_word = vanishing
            .add(&product_split.scale(&neg_one()))
            .add(&carry_definition.scale(&base().neg()));

        EntryCancellation {
            fact: MONT_ENTRY_CARRY,
            z0,
            multiplier,
            modulus_limb: pre.modulus_limb.clone(),
            low,
            high,
            entry_carry,
            low_carry,
            multiplier_definition,
            product_split,
            scaled_precondition,
            vanishing,
            low_word,
            carry_definition,
        }
    }

    /// The decoded entry pair `c0 + x10@0` (the sum the recurrence carries).
    pub fn decoded_entry_terms(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.low_carry.clone(), one());
        relation.add_term(self.high.clone(), one());
        relation
    }

    /// Replay the two exact linear combinations:
    ///
    /// * `vanishing = scaled_precondition + n0·(q − z0·w)`;
    /// * `low_word = vanishing − product_split − B·(t + high − entry_carry)`.
    pub fn check(&self) -> bool {
        let expected_vanishing = self.scaled_precondition.add(
            &self
                .multiplier_definition
                .multiply_monomial(&Monomial::of(self.modulus_limb.clone())),
        );
        let expected_low = self
            .vanishing
            .add(&self.product_split.scale(&neg_one()))
            .add(&self.carry_definition.scale(&base().neg()));
        expected_vanishing.same_as(&self.vanishing) && expected_low.same_as(&self.low_word)
    }

    /// Whether the low word vanishes: `low_word` is exactly
    /// `z0 + low − B·t`, with no other term.
    pub fn low_word_vanishes(&self) -> bool {
        self.low_word.terms().len() == 3
            && self.low_word.coefficient(&self.z0) == Some(&one())
            && self.low_word.coefficient(&self.low) == Some(&one())
            && self.low_word.coefficient(&self.low_carry) == Some(&base().neg())
    }

    /// Check a *claimed* vanishing relation against the derived one. A claimed
    /// relation that is not the exact combination is refused.
    pub fn verify_vanishing(&self, claimed: &LinearEquation) -> bool {
        claimed.same_as(&self.vanishing)
    }
}

// ---------------------------------------------------------------------------
// The combined accumulator `T = Z + B^K·C`
// ---------------------------------------------------------------------------

/// The combined accumulator `T = Z + B^K·C`: the destination buffer `Z` plus its
/// high carry `C`, weighted by the scoped block power `B^K` (`R`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombinedAccumulator {
    /// The combined value `T`.
    pub value: Quantity,
    /// The destination buffer value `Z`.
    pub buffer: Quantity,
    /// The high carry `C`.
    pub carry: Quantity,
    /// The block power `B^K` (`R`).
    pub power: Quantity,
    /// `T − Z − R·C = 0`.
    pub definition: LinearEquation,
}

impl CombinedAccumulator {
    /// Build `T = Z + R·C`.
    pub fn new(
        value: Quantity,
        buffer: Quantity,
        carry: Quantity,
        power: Quantity,
    ) -> CombinedAccumulator {
        let mut definition = LinearEquation::zero();
        definition.add_term(value.clone(), one());
        definition.add_term(buffer.clone(), neg_one());
        definition.add_monomial(Monomial::product(&power, &carry), neg_one());
        CombinedAccumulator {
            value,
            buffer,
            carry,
            power,
            definition,
        }
    }

    /// `buffer = value − R·carry`, the substitution this accumulator licenses.
    pub fn replacement(&self) -> LinearEquation {
        let mut replacement = LinearEquation::zero();
        replacement.add_term(self.value.clone(), one());
        replacement.add_monomial(Monomial::product(&self.power, &self.carry), neg_one());
        replacement
    }

    /// Replace every occurrence of `buffer` in `relation` by `T − R·C`.
    pub fn eliminate(&self, relation: &LinearEquation) -> LinearEquation {
        relation.substitute(&self.buffer, &self.replacement())
    }
}

/// The per-pass ratio-`B` front `B·T_{j+1} = T_j + contribution`, read from a
/// canonical relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombinedPass {
    /// `B·T_{j+1} − T_j − contribution = 0`.
    pub relation: LinearEquation,
    /// The per-pass contribution (`n·d + B^K·a + …`).
    pub contribution: LinearEquation,
    /// The accumulator at pass `j`.
    pub current: Quantity,
    /// The accumulator at pass `j+1`.
    pub successor: Quantity,
}

impl CombinedPass {
    /// Read the pass from a relation whose successor coefficient is `B` and
    /// whose current coefficient is `−1`. Anything else is refused (`None`).
    pub fn from_relation(
        relation: LinearEquation,
        current: Quantity,
        successor: Quantity,
    ) -> Option<CombinedPass> {
        if relation.coefficient(&successor) != Some(&base()) {
            return None;
        }
        if relation.coefficient(&current) != Some(&neg_one()) {
            return None;
        }
        let mut contribution = LinearEquation::zero();
        for (monomial, coefficient) in relation.terms() {
            if monomial.as_quantity() == Some(&successor)
                || monomial.as_quantity() == Some(&current)
            {
                continue;
            }
            contribution.add_monomial(monomial.clone(), coefficient.neg());
        }
        Some(CombinedPass {
            relation,
            contribution,
            current,
            successor,
        })
    }

    /// Build the canonical relation back from the contribution.
    pub fn build(
        successor: Quantity,
        current: Quantity,
        contribution: LinearEquation,
    ) -> CombinedPass {
        let mut relation = LinearEquation::zero();
        relation.add_term(successor.clone(), base());
        relation.add_term(current.clone(), neg_one());
        for (monomial, coefficient) in contribution.terms() {
            relation.add_monomial(monomial.clone(), coefficient.neg());
        }
        CombinedPass {
            relation,
            contribution,
            current,
            successor,
        }
    }

    /// Whether the relation is exactly `B·T' − T − contribution = 0`.
    pub fn check(&self) -> bool {
        let rebuilt = CombinedPass::build(
            self.successor.clone(),
            self.current.clone(),
            self.contribution.clone(),
        );
        rebuilt.relation.same_as(&self.relation)
    }

    /// Render the canonical per-pass recurrence.
    pub fn render(&self) -> String {
        render(&self.relation)
    }

    /// The pass labelled at this construction site.
    ///
    /// It is a [`CertificationLevel::DerivedCandidate`](super::certification::CertificationLevel):
    /// a structural consequence of the decoded relation and the inverse
    /// precondition, not itself a certified discovery or an accepted proof.
    pub fn discovered(&self) -> LabelledRelation {
        LabelledRelation {
            label: DiscoveryLabel::for_relation(&self.relation),
            relation: self.relation.clone(),
            site: "combined_accumulator_pass",
        }
    }
}

/// The weighted right-hand side `n·Q + B^K·A` of the general weighted
/// recurrence, built from the two weighted-sum ghosts.
///
/// `q` is the ghost of the per-pass multiplier `d_j` (`Q = Σ_j B^j·d_j`), `a` the
/// ghost of the source limb (`A = Σ_j B^j·a_j`), and `modulus` the coefficient
/// `n`. The telescoped form is `B^N·T_N = T_0 + n·Q + B^K·A`.
pub fn weighted_transport_contribution(
    modulus: &BasePoly,
    q: &WeightedSumGhost,
    source: &WeightedSumGhost,
    power: &Quantity,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    relation.add_monomial(Monomial::of(q.quantity()), modulus.clone());
    relation.add_monomial(Monomial::product(power, &source.quantity()), one());
    relation
}

/// The guarded source `src = (1 − g)·limb`.
///
/// The decoded branch relation is `src + g·limb = limb` (the joined conditional
/// contribution); substituting `g = 1` forces `src = 0`, so the taken path adds
/// no source. Returns true when `relation` is exactly that three-term identity
/// (nothing is assumed about the guard's value; the *shape* is what makes the
/// zero path exact).
pub fn guarded_source_is_zero_when_taken(
    relation: &LinearEquation,
    source: &Quantity,
    guard: &Quantity,
    limb: &Quantity,
) -> bool {
    relation.terms().len() == 3
        && relation.coefficient(source) == Some(&one())
        && relation.coefficient_of(&Monomial::product(guard, limb)) == Some(&one())
        && relation.coefficient(limb) == Some(&neg_one())
}

/// A finite telescoping certificate for the ratio-`B` pass.
///
/// Builds `passes` versioned copies of the pass relation, weights pass `j` by
/// `B^j`, sums, and checks the sum is exactly
/// `B^N·T_N − T_0 − Σ_j B^j·contribution_j`. This is the finite pattern the
/// general `OUTER_SHIFT_FOLD` theorem lifts to a symbolic `N`; the versioned
/// atoms are `T@j`, `T@(j+1)`, and every non-invariant factor `f@j`.
pub fn telescope_check(pass: &CombinedPass, passes: usize, invariants: &[Quantity]) -> bool {
    if passes == 0 {
        return false;
    }
    let symbol = pass
        .current
        .render()
        .split('@')
        .next()
        .unwrap_or("T")
        .to_string();
    let version = |quantity: &Quantity, j: usize| -> Quantity {
        if quantity == &pass.current {
            Quantity::value(format!("{symbol}@{j}"))
        } else if quantity == &pass.successor {
            Quantity::value(format!("{symbol}@{}", j + 1))
        } else if invariants.iter().any(|invariant| invariant == quantity) {
            quantity.clone()
        } else {
            Quantity::value(format!("{}~{}", quantity.render(), j))
        }
    };
    let version_relation = |relation: &LinearEquation, j: usize| -> LinearEquation {
        let mut out = LinearEquation::zero();
        for (monomial, coefficient) in relation.terms() {
            let factors: Vec<Quantity> = monomial
                .factors()
                .iter()
                .map(|factor| version(factor, j))
                .collect();
            out.add_monomial(Monomial::from_factors(factors), coefficient.clone());
        }
        out
    };

    // Σ_j B^j·pass_j  (the telescope).
    let mut sum = LinearEquation::zero();
    for j in 0..passes {
        sum = sum.add(&version_relation(&pass.relation, j).scale(&BasePoly::base_pow(j)));
    }

    // B^N·T_N − T_0 − Σ_j B^j·contribution_j.
    let mut expected = LinearEquation::zero();
    expected.add_term(
        Quantity::value(format!("{symbol}@{passes}")),
        BasePoly::base_pow(passes),
    );
    expected.add_term(Quantity::value(format!("{symbol}@0")), neg_one());
    for j in 0..passes {
        let weighted = version_relation(&pass.contribution, j).scale(&BasePoly::base_pow(j));
        expected = expected.add(&weighted.scale(&neg_one()));
    }

    sum.same_as(&expected)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    // The inverse precondition yields the first-limb cancellation: the low word
    // vanishes modulo B, and the decoded carries combine into `z0*C_inv`.
    #[test]
    fn the_inverse_precondition_gives_the_entry_cancellation() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        assert_eq!(pre.fact, MONT_INVERSE_PRECONDITION);
        let cancellation = EntryCancellation::derive(&pre, q("z0"), q("q"), q("low"), q("high"));

        assert!(cancellation.check(), "the linear combination replays");
        assert!(
            cancellation.low_word_vanishes(),
            "z0 + low = B*t has a vanishing low word: {}",
            render(&cancellation.low_word)
        );
        assert_eq!(
            cancellation.entry_carry,
            Monomial::product(&q("z0"), &q("C_inv")),
            "the entry carry is z0*C_inv"
        );
        assert_eq!(
            cancellation
                .vanishing
                .coefficient_of(&Monomial::product(&q("q"), &q("n0"))),
            Some(&one()),
            "z0 + q*n0 - B*entry_carry: {}",
            render(&cancellation.vanishing)
        );
        // `c0 + x10@0 = t + high` is exactly the decoded entry pair.
        let decoded = cancellation.decoded_entry_terms();
        assert_eq!(decoded.coefficient(&cancellation.low_carry), Some(&one()));
        assert_eq!(decoded.coefficient(&cancellation.high), Some(&one()));
        // The carries combine: t + high - entry_carry = 0.
        assert!(cancellation
            .carry_definition
            .coefficient(&cancellation.low_carry)
            .is_some());
        assert!(cancellation
            .carry_definition
            .coefficient_of(&cancellation.entry_carry)
            .is_some());
    }

    // A claimed vanishing relation that is not the exact combination is refused.
    #[test]
    fn a_wrong_entry_cancellation_is_refused() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        let cancellation = EntryCancellation::derive(&pre, q("z0"), q("q"), q("low"), q("high"));

        let mut wrong = LinearEquation::zero();
        wrong.add_term(q("z0"), one());
        wrong.add_term(q("low"), one());
        // Missing the -B*t term.
        assert!(!cancellation.verify_vanishing(&wrong));
        assert!(cancellation.verify_vanishing(&cancellation.vanishing));
    }

    // T = Z + B^K*C and its substitution.
    #[test]
    fn the_combined_accumulator_defines_the_destination_plus_high_carry() {
        let accumulator = CombinedAccumulator::new(q("T"), q("Z"), q("C"), q("R"));
        assert_eq!(accumulator.definition.coefficient(&q("T")), Some(&one()));
        assert_eq!(
            accumulator.definition.coefficient(&q("Z")),
            Some(&neg_one())
        );
        assert_eq!(
            accumulator
                .definition
                .coefficient_of(&Monomial::product(&q("R"), &q("C"))),
            Some(&neg_one()),
            "T - Z - R*C = 0"
        );

        // Eliminating Z from `B*Z - ... = 0` gives the T-form.
        let mut relation = LinearEquation::zero();
        relation.add_term(q("Z"), base());
        relation.add_term(q("W"), neg_one());
        let eliminated = accumulator.eliminate(&relation);
        assert_eq!(eliminated.coefficient(&q("Z")), None);
        assert_eq!(eliminated.coefficient(&q("T")), Some(&base()));
        assert!(eliminated
            .coefficient_of(&Monomial::product(&q("R"), &q("C")))
            .is_some());
    }

    // The combined pass is the ratio-B front B*T' - T = contribution.
    #[test]
    fn the_combined_pass_is_a_ratio_b_front() {
        let mut contribution = LinearEquation::zero();
        contribution.add_monomial(Monomial::product(&q("n"), &q("d")), one());
        contribution.add_monomial(Monomial::product(&q("R"), &q("a")), one());
        let pass = CombinedPass::build(q("T_next"), q("T"), contribution.clone());

        assert!(pass.check());
        assert_eq!(pass.relation.coefficient(&q("T_next")), Some(&base()));
        assert_eq!(pass.relation.coefficient(&q("T")), Some(&neg_one()));

        let read = CombinedPass::from_relation(pass.relation.clone(), q("T"), q("T_next"))
            .expect("the canonical relation reads back");
        assert_eq!(read.contribution, contribution);

        // A relation without the ratio-B front is refused.
        let mut wrong = LinearEquation::zero();
        wrong.add_term(q("T_next"), one());
        wrong.add_term(q("T"), neg_one());
        assert!(CombinedPass::from_relation(wrong, q("T"), q("T_next")).is_none());
    }

    // The finite telescope: B^N*T_N = T_0 + sum_j B^j*contribution_j.
    #[test]
    fn the_transport_telescopes_with_the_general_weighted_recurrence() {
        let mut contribution = LinearEquation::zero();
        contribution.add_monomial(Monomial::product(&q("n"), &q("d")), one());
        contribution.add_monomial(Monomial::product(&q("R"), &q("a")), one());
        let pass = CombinedPass::build(q("T_next"), q("T"), contribution);

        for passes in 1..=4 {
            assert!(
                telescope_check(&pass, passes, &[q("n"), q("R")]),
                "the ratio-B telescope closes for {passes} passes"
            );
        }
    }

    // The guarded source is `(1 - g)*limb`: zero on the taken path.
    #[test]
    fn the_guarded_source_is_zero_on_the_taken_path() {
        let mut relation = LinearEquation::zero();
        relation.add_term(q("src"), one());
        relation.add_monomial(Monomial::product(&q("g"), &q("limb")), one());
        relation.add_term(q("limb"), neg_one());
        assert!(
            guarded_source_is_zero_when_taken(&relation, &q("src"), &q("g"), &q("limb")),
            "src + g*limb = limb makes src = 0 at g = 1"
        );

        // A source with a guard-independent part is not a zero path.
        let mut wrong = relation.clone();
        wrong.add_term(q("extra"), one());
        assert!(!guarded_source_is_zero_when_taken(
            &wrong,
            &q("src"),
            &q("g"),
            &q("limb")
        ));
    }
}
