//! T11.62.4 / T11.63.1 — the Montgomery entry cancellation and the combined
//! accumulator.
//!
//! Two pieces of the Montgomery reduction that the discovery pipeline left open
//! are made explicit here, generically (no routine, register or task id is a
//! key: every atom is a decoded role):
//!
//! 1. **The inverse precondition, corrected for truncation.** The routine
//!    requires a precomputed inverse `w` with `w·n0 ≡ -1 (mod B)` (`n0` the
//!    modulus' low limb, `B` the limb base). The decoded `mul` keeps only the
//!    **low** word of `z0·w`, so the multiplier is `q = (z0·w) MOD B`, not
//!    `z0·w`; with the discarded high word `u = (z0·w) DIV B` the machine
//!    relation is `z0·w = q + B·u`. [`InversePrecondition`] admits the
//!    specification fact and [`EntryCancellation`] derives, from the scaled
//!    precondition and the truncation, the machine entry carry
//!    `e = z0·C_inv − u·n0` (`C_inv = (w·n0+1)/B`) and
//!    `z0 + q·n0 = B·e`. The decoded entry carries (`c0`, the carry out of the
//!    low add, and `high = x10@0`) combine into `e`; they do **not** vanish to
//!    zero. The old premise `e = z0·C_inv` is the special case `u = 0` and is
//!    refused unless that premise is separately discharged
//!    ([`EntryCancellation::entry_carry_under_exact_truncation`]).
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
//! # Checker discipline
//!
//! Every checker in this module carries at least one **known-wrong** input that it
//! must refuse.  [`telescope_check`] is the entry-carry checker: its symbolic
//! ratio-`B` telescoping is only a secondary component.  The decision between the
//! corrected machine carry `e = z0·C_inv − u·n0` and the old `e = z0·C_inv` comes
//! from instantiating the pass on the small-radix machine transitions (`B = 10`
//! and `B = 16`, the grid the exhaustive entry test already uses) where the
//! truncated multiply `q = (z0·w) MOD B` discards the high word
//! `u = (z0·w) DIV B`.  The permanent negative control is
//! `the_telescope_check_refuses_the_old_entry_carry_target`; it asserts that the
//! old target is refused and the corrected one accepted.
//!
//! # Honest scope
//!
//! The combined accumulator's target holds exactly **once the entry carry `e` is
//! folded into `T`** (it is the low-limb carry the pass starts with). With
//! `T = Z + B^K·C` alone, the surviving term is `e = z0·C_inv − u·n0`, which
//! the precondition proves is the entry carried value and not zero. The
//! telescoped transport is the `OUTER_SHIFT_FOLD` instance of `RADIX_FOLD`; this
//! module only builds the typed relations, it does not run the kernel.

use super::certification::{CertificationLevel, DiscoveryLabel};
use super::check::{CertificateEquation, EliminationCertificate};
use super::exact_int::ExactInt;
use super::expr::{Base, BasePoly, LinearEquation, Monomial, ProductTerm, Quantity};
use super::fold::LabelledRelation;
use super::library_fact::{
    LibraryFact, MONT_ENTRY_CARRY, MONT_INVERSE_PRECONDITION, MONT_PROLOGUE_FOLD,
};
use super::remainder::Derivation;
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

    /// The old monomial `z0·C_inv`.
    ///
    /// This is **not** the machine entry carry: the decoded `mul` truncates,
    /// so the carried value is `e = z0·C_inv − u·n0`.  The monomial is kept
    /// only so the special case `u = 0` can be named when that premise is
    /// separately discharged.
    pub fn z0_cinv(&self, z0: &Quantity) -> Monomial {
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
        relation.add_monomial(self.z0_cinv(z0), base().neg());
        relation
    }
}

// ---------------------------------------------------------------------------
// The entry cancellation for the first limb
// ---------------------------------------------------------------------------

/// The first-limb cancellation under the inverse precondition, corrected for the
/// **truncated** decoded multiplier.
///
/// The decoded `mul` keeps only the low word `q = (z0·w) MOD B`; with the
/// discarded high word `u = (z0·w) DIV B` the machine relation is
/// `z0·w = q + B·u`.  The derivation is
///
/// ```text
/// z0 + z0·w·n0          = B·(z0·C_inv)     (scaled precondition)
/// z0·w·n0               = q·n0 + B·(u·n0)  (scaled truncation)
/// z0 + q·n0             = B·e               (e = z0·C_inv − u·n0)
/// q·n0                  = low + B·high      (decoded mul/umulh split)
/// z0 + low              = B·t               (the low word vanishes mod B)
/// t + high              = e                 (the carries combine)
/// ```
///
/// `t` is the decoded carry (`c0`, the carry out of the low add) and `high` is
/// `x10@0`.  The pair `(c0, high)` does not vanish; it combines into the machine
/// entry carry `e`, which is `z0·C_inv − u·n0`, **not** `z0·C_inv`.  The latter
/// is only the special case `u = 0` (exact truncation), which
/// [`EntryCancellation::entry_carry_under_exact_truncation`] refuses unless the
/// caller separately supplies that premise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryCancellation {
    /// The admitted fact this cancellation consumes.
    pub fact: LibraryFact,
    /// The destination's low limb at the pass entry `z0`.
    pub z0: Quantity,
    /// The decoded multiplier `q = (z0·w) MOD B` (the low word of
    /// `mul <q>, <z0>, <w>`).
    pub multiplier: Quantity,
    /// The modulus' low limb `n0`.
    pub modulus_limb: Quantity,
    /// The discarded high word `u = (z0·w) DIV B` of the truncated product.  It
    /// is a ghost: the decoded `mul` does not retain it.
    pub high_word: Quantity,
    /// The low word of `q·n0` (`x12@0`).
    pub low: Quantity,
    /// The high word of `q·n0` (`x10@0`).
    pub high: Quantity,
    /// The machine entry carry `e = z0·C_inv − u·n0`.
    pub entry_carry: Quantity,
    /// The low-add carry `t` (`c0`).
    pub low_carry: Quantity,
    /// The inverse quotient `C_inv = (n0·w + 1) DIV B`.
    pub inverse_carry: Quantity,
    /// `z0·w − q − B·u = 0` (the decoded `mul` truncation).
    pub truncation: LinearEquation,
    /// `q·n0 − low − B·high = 0` (the `mul`/`umulh` split).
    pub product_split: LinearEquation,
    /// `z0 + z0·w·n0 − B·(z0·C_inv) = 0` (the precondition scaled by `z0`).
    pub scaled_precondition: LinearEquation,
    /// `e − z0·C_inv + u·n0 = 0` (the corrected entry carry).
    pub entry_carry_definition: LinearEquation,
    /// `z0 + q·n0 − B·e = 0` (the truncated boundary).
    pub vanishing: LinearEquation,
    /// `z0 + low − B·t = 0` (the low word vanishes).
    pub low_word: LinearEquation,
    /// `t + high − e = 0` (the carries combine).
    pub carry_definition: LinearEquation,
}

impl EntryCancellation {
    /// Derive the cancellation from the admitted precondition, the decoded
    /// truncation, and the decoded product split.  `low_carry` is the decoded
    /// carry `c0`; `high_word` is the ghost `u`.
    pub fn derive(
        pre: &InversePrecondition,
        z0: Quantity,
        multiplier: Quantity,
        high_word: Quantity,
        low: Quantity,
        high: Quantity,
        low_carry: Quantity,
    ) -> EntryCancellation {
        // `z0·w − q − B·u = 0`.
        let mut truncation = LinearEquation::zero();
        truncation.add_monomial(Monomial::product(&z0, &pre.inverse), one());
        truncation.add_term(multiplier.clone(), neg_one());
        truncation.add_term(high_word.clone(), base().neg());

        // `q·n0 − low − B·high = 0`.
        let mut product_split = LinearEquation::zero();
        product_split.add_monomial(Monomial::product(&multiplier, &pre.modulus_limb), one());
        product_split.add_term(low.clone(), neg_one());
        product_split.add_term(high.clone(), base().neg());

        // `z0 + z0·w·n0 − B·(z0·C_inv) = 0`.
        let scaled_precondition = pre.scaled_entry(&z0);

        // `e − z0·C_inv + u·n0 = 0`.
        let entry_carry = Quantity::value("e_entry");
        let mut entry_carry_definition = LinearEquation::zero();
        entry_carry_definition.add_term(entry_carry.clone(), one());
        entry_carry_definition.add_monomial(pre.z0_cinv(&z0), neg_one());
        entry_carry_definition
            .add_monomial(Monomial::product(&high_word, &pre.modulus_limb), one());

        // `z0 + q·n0 − B·e = 0`.  Derived below from the scaled precondition,
        // the scaled truncation, and the scaled carry definition; it is built
        // directly here so the field always states the intended relation.
        let mut vanishing = LinearEquation::zero();
        vanishing.add_term(z0.clone(), one());
        vanishing.add_monomial(Monomial::product(&multiplier, &pre.modulus_limb), one());
        vanishing.add_term(entry_carry.clone(), base().neg());

        // `t + high − e = 0`.
        let mut carry_definition = LinearEquation::zero();
        carry_definition.add_term(low_carry.clone(), one());
        carry_definition.add_term(high.clone(), one());
        carry_definition.add_term(entry_carry.clone(), neg_one());

        // `z0 + low − B·t = 0`, derived by elimination.
        let low_word = vanishing
            .add(&product_split.scale(&neg_one()))
            .add(&carry_definition.scale(&base().neg()));

        EntryCancellation {
            fact: MONT_ENTRY_CARRY,
            z0,
            multiplier,
            modulus_limb: pre.modulus_limb.clone(),
            high_word,
            low,
            high,
            entry_carry,
            low_carry,
            inverse_carry: pre.carry.clone(),
            truncation,
            product_split,
            scaled_precondition,
            entry_carry_definition,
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

    /// Replay the exact linear combinations:
    ///
    /// * `vanishing = scaled_precondition − n0·truncation − B·entry_carry_definition`;
    /// * `low_word = vanishing − product_split − B·carry_definition`.
    ///
    /// Both identities are checked symbolically, not assumed.
    pub fn check(&self) -> bool {
        let expected_vanishing = self
            .scaled_precondition
            .add(
                &self
                    .truncation
                    .multiply_monomial(&Monomial::of(self.modulus_limb.clone()))
                    .scale(&neg_one()),
            )
            .add(&self.entry_carry_definition.scale(&base().neg()));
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

    /// The old premise `entry_carry = z0·C_inv`, available **only** when the
    /// caller separately discharges the truncation `u = 0`.
    ///
    /// The caller must pass a relation that is exactly `u = 0` (the separate
    /// premise, e.g. derived from `z0·w < B`).  Without it the claim is refused
    /// (`None`): the module never assumes `u = 0` from the decode, because the
    /// decoded `mul` does not retain the high word and `u = 0` does not follow
    /// from `q = (z0·w) MOD B`.
    pub fn entry_carry_under_exact_truncation(
        &self,
        u_zero: Option<&LinearEquation>,
    ) -> Option<Monomial> {
        let premise = u_zero?;
        let mut expected = LinearEquation::zero();
        expected.add_term(self.high_word.clone(), one());
        if !premise.same_as(&expected) {
            return None;
        }
        Some(Monomial::product(&self.z0, &self.inverse_carry))
    }

    /// The separability relation `(Z + q·n)/B = e + Z_hi + q·n_hi`.
    ///
    /// With `Z = z0 + B·Z_hi` and `n = n0 + B·n_hi`, the first-limb boundary
    /// `z0 + q·n0 = B·e` composes positionally into
    /// `Z + q·n = B·(e + Z_hi + q·n_hi)`.  The quotient `Y = (Z + q·n)/B` is
    /// therefore `e + Z_hi + q·n_hi`; this is the relation the inner fold's
    /// first limb consumes.
    pub fn first_limb_composition(
        &self,
        accumulator: Quantity,
        quotient: Quantity,
        modulus: Quantity,
        accumulator_high: Quantity,
        modulus_high: Quantity,
    ) -> FirstLimbComposition {
        FirstLimbComposition::derive(
            self,
            accumulator,
            quotient,
            modulus,
            accumulator_high,
            modulus_high,
        )
    }
}

/// The positional composition `(Z + q·n)/B = e + Z_hi + q·n_hi`.
///
/// The first limb splits the accumulator `Z = z0 + B·Z_hi` and the modulus
/// `n = n0 + B·n_hi`.  Composing the first-limb boundary `z0 + q·n0 = B·e`
/// gives `Z + q·n = B·(e + Z_hi + q·n_hi)`, so the quotient
/// `Y = (Z + q·n)/B` is `e + Z_hi + q·n_hi`.  [`FirstLimbComposition::check`]
/// replays the exact linear combination; the inner fold's entry pair
/// `c0 + high` is the same `e` through [`EntryCancellation::carry_definition`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstLimbComposition {
    /// The full accumulator `Z`.
    pub accumulator: Quantity,
    /// The first limb `z0`.
    pub z0: Quantity,
    /// The high part `Z_hi` with `Z = z0 + B·Z_hi`.
    pub accumulator_high: Quantity,
    /// The full modulus `n`.
    pub modulus: Quantity,
    /// The modulus' low limb `n0`.
    pub modulus_limb: Quantity,
    /// The high part `n_hi` with `n = n0 + B·n_hi`.
    pub modulus_high: Quantity,
    /// The decoded multiplier `q`.
    pub multiplier: Quantity,
    /// The machine entry carry `e`.
    pub entry_carry: Quantity,
    /// The quotient `Y = (Z + q·n)/B`.
    pub quotient: Quantity,
    /// `Z − z0 − B·Z_hi = 0`.
    pub accumulator_split: LinearEquation,
    /// `n − n0 − B·n_hi = 0`.
    pub modulus_split: LinearEquation,
    /// `Y − e − Z_hi − q·n_hi = 0`.
    pub quotient_definition: LinearEquation,
    /// `Z + q·n − B·Y = 0`.
    pub composition: LinearEquation,
}

impl FirstLimbComposition {
    /// Build the composition from a derived entry cancellation.
    pub fn derive(
        cancellation: &EntryCancellation,
        accumulator: Quantity,
        quotient: Quantity,
        modulus: Quantity,
        accumulator_high: Quantity,
        modulus_high: Quantity,
    ) -> FirstLimbComposition {
        let z0 = cancellation.z0.clone();
        let n0 = cancellation.modulus_limb.clone();
        let q = cancellation.multiplier.clone();
        let e = cancellation.entry_carry.clone();

        // `Z − z0 − B·Z_hi = 0`.
        let mut accumulator_split = LinearEquation::zero();
        accumulator_split.add_term(accumulator.clone(), one());
        accumulator_split.add_term(z0.clone(), neg_one());
        accumulator_split.add_term(accumulator_high.clone(), base().neg());

        // `n − n0 − B·n_hi = 0`.
        let mut modulus_split = LinearEquation::zero();
        modulus_split.add_term(modulus.clone(), one());
        modulus_split.add_term(n0.clone(), neg_one());
        modulus_split.add_term(modulus_high.clone(), base().neg());

        // `Y − e − Z_hi − q·n_hi = 0`.
        let mut quotient_definition = LinearEquation::zero();
        quotient_definition.add_term(quotient.clone(), one());
        quotient_definition.add_term(e.clone(), neg_one());
        quotient_definition.add_term(accumulator_high.clone(), neg_one());
        quotient_definition.add_monomial(Monomial::product(&q, &modulus_high), neg_one());

        // `Z + q·n − B·Y = 0`.
        let mut composition = LinearEquation::zero();
        composition.add_term(accumulator.clone(), one());
        composition.add_monomial(Monomial::product(&q, &modulus), one());
        composition.add_term(quotient.clone(), base().neg());

        FirstLimbComposition {
            accumulator,
            z0,
            accumulator_high,
            modulus,
            modulus_limb: n0,
            modulus_high,
            multiplier: q,
            entry_carry: e,
            quotient,
            accumulator_split,
            modulus_split,
            quotient_definition,
            composition,
        }
    }

    /// Replay `composition = accumulator_split + q·modulus_split
    /// + boundary − B·quotient_definition`, where `boundary` is the first-limb
    /// vanishing relation `z0 + q·n0 − B·e = 0`.
    pub fn check(&self, cancellation: &EntryCancellation) -> bool {
        let expected = self
            .accumulator_split
            .add(
                &self
                    .modulus_split
                    .multiply_monomial(&Monomial::of(self.multiplier.clone())),
            )
            .add(&cancellation.vanishing)
            .add(&self.quotient_definition.scale(&base().neg()));
        expected.same_as(&self.composition)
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

// ---------------------------------------------------------------------------
// The prologue limb absorbed into the inner fold (T11.64.2)
// ---------------------------------------------------------------------------

/// A product `left * right` as **one** quantity of the linear system.
///
/// The elimination checker replays degree-1 relations, so a product that must
/// appear inside a checked substitution is carried as the project's typed
/// product atom ([`Quantity::Product`], rendered `left*right`) rather than as a
/// degree-2 monomial.  The mathematical monomial is identical; the atom is what
/// lets `EliminationCertificate` see it.
fn product_atom(left: &Quantity, right: &Quantity) -> Quantity {
    Quantity::Product(ProductTerm::new(left.render(), right.render()))
}

/// The decoded originals of the absorbed pass, all degree 1 over their atoms.
struct PrologueOrigins {
    /// `Z = z0 + B*Z_hi`.
    accumulator_split: LinearEquation,
    /// `q*N = q*n0 + B*q*n_hi` (the modulus split scaled by the multiplier).
    modulus_split: LinearEquation,
    /// `z0 + q*n0 = B*e` (the prologue limb, iteration 0 of the inner fold).
    prologue: LinearEquation,
    /// `Z' = e + Z_hi + q*n_hi` (the shifted accumulator).
    quotient: LinearEquation,
    /// `B*Z' = Z + q*N` (the absorbed per-pass relation).
    absorbed: LinearEquation,
    /// The typed product atom `q*N`.
    modulus_product: Quantity,
}

/// Build the decoded originals for one pass, treating the prologue as limb 0.
///
/// `z0 + q*n0 = B*e` is the fold relation at `k = 0`, so `e` is the carry *out* of
/// limb 0 and is internal to the fold; the quotient definition carries it into
/// the shifted accumulator `Z'`.  The per-pass relation is therefore exactly
/// `B*Z' = Z + q*N` with no external entry term.
#[allow(clippy::too_many_arguments)]
fn prologue_origins(
    current: &Quantity,
    successor: &Quantity,
    accumulator_low: &Quantity,
    accumulator_high: &Quantity,
    modulus: &Quantity,
    modulus_limb: &Quantity,
    modulus_high: &Quantity,
    multiplier: &Quantity,
    entry_carry: &Quantity,
) -> PrologueOrigins {
    let q_n0 = product_atom(multiplier, modulus_limb);
    let q_nhi = product_atom(multiplier, modulus_high);
    let q_n = product_atom(multiplier, modulus);

    let mut accumulator_split = LinearEquation::zero();
    accumulator_split.add_term(current.clone(), one());
    accumulator_split.add_term(accumulator_low.clone(), neg_one());
    accumulator_split.add_term(accumulator_high.clone(), base().neg());

    let mut modulus_split = LinearEquation::zero();
    modulus_split.add_term(q_n.clone(), one());
    modulus_split.add_term(q_n0.clone(), neg_one());
    modulus_split.add_term(q_nhi.clone(), base().neg());

    let mut prologue = LinearEquation::zero();
    prologue.add_term(accumulator_low.clone(), one());
    prologue.add_term(q_n0, one());
    prologue.add_term(entry_carry.clone(), base().neg());

    let mut quotient = LinearEquation::zero();
    quotient.add_term(successor.clone(), one());
    quotient.add_term(entry_carry.clone(), neg_one());
    quotient.add_term(accumulator_high.clone(), neg_one());
    quotient.add_term(q_nhi, neg_one());

    let mut absorbed = LinearEquation::zero();
    absorbed.add_term(successor.clone(), base());
    absorbed.add_term(current.clone(), neg_one());
    absorbed.add_term(q_n.clone(), neg_one());

    PrologueOrigins {
        accumulator_split,
        modulus_split,
        prologue,
        quotient,
        absorbed,
        modulus_product: q_n,
    }
}

/// The substitution that replays `B*Z' - Z - q*N = 0` from the originals.
///
/// The multipliers are `(-1, -1, -1, B)` on
/// `(accumulator split, scaled modulus split, prologue, quotient)`:
/// the prologue carry `e` cancels and the result is exactly the absorbed
/// per-pass relation.  `e` is the only eliminated quantity.
fn absorbed_certificate(
    origins: &PrologueOrigins,
    entry_carry: &Quantity,
) -> EliminationCertificate {
    EliminationCertificate {
        base_bits: 64,
        equations: vec![
            CertificateEquation::from_relation(
                "accumulator split Z = z0 + B*Z_hi",
                &origins.accumulator_split,
            ),
            CertificateEquation::from_relation(
                "scaled modulus split q*N = q*n0 + B*q*n_hi",
                &origins.modulus_split,
            ),
            CertificateEquation::from_relation("prologue limb z0 + q*n0 = B*e", &origins.prologue),
            CertificateEquation::from_relation(
                "shifted accumulator Z' = e + Z_hi + q*n_hi",
                &origins.quotient,
            ),
        ],
        multipliers: vec![neg_one(), neg_one(), neg_one(), base()],
        eliminated: vec![entry_carry.clone()],
        result: CertificateEquation::from_relation(
            "absorbed pass B*Z' = Z + q*N",
            &origins.absorbed,
        ),
        side_conditions: vec![],
    }
}

/// The prologue absorbed into the inner fold: the per-pass relation is exactly
/// `B*Z' - Z - q*N = 0` and the entry carry `e` has no independent presence.
///
/// The construction is certified only when the checked substitution replays the
/// relation exactly.  On success [`PrologueFold::derivation`] is
/// [`Derivation::Discovered`] and [`PrologueFold::label`] is promoted to
/// [`CertificationLevel::CertifiedDerivation`] through the elimination checker's
/// witness ([`ELIMINATION_CHECKER_IDENTITY`](super::certification::ELIMINATION_CHECKER_IDENTITY))
/// and [`DiscoveryLabel::certified_derivation`].  On failure the derivation is
/// [`Derivation::Unchecked`] with the checker's reason and the label remains a
/// derived candidate: nothing is promoted by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrologueFold {
    /// The kernel fact this construction cites (`MONT_PROLOGUE_FOLD`).
    pub fact: LibraryFact,
    /// The absorbed combined pass `B*Z' - Z - q*N = 0`.
    pub pass: CombinedPass,
    /// The substituted certificate (the four decoded originals).
    pub certificate: EliminationCertificate,
    /// How the relation was obtained.
    pub derivation: Derivation,
    /// The algebraic certification level the construction earned.
    pub certification: CertificationLevel,
    /// The promoted label (or the derived candidate on a refused replay).
    pub label: DiscoveryLabel,
    /// The Montgomery multiplier `q` (the machine low word).
    pub multiplier: Quantity,
    /// The prologue entry carry `e`, cancelled by the absorption.
    pub entry_carry: Quantity,
    /// The typed product atom `q*N`.
    pub modulus_product: Quantity,
}

impl PrologueFold {
    /// Build the absorbed pass from its decoded roles and promote it if the
    /// substitution replays.
    #[allow(clippy::too_many_arguments)]
    fn build(
        current: &Quantity,
        successor: &Quantity,
        accumulator_low: &Quantity,
        accumulator_high: &Quantity,
        modulus: &Quantity,
        modulus_limb: &Quantity,
        modulus_high: &Quantity,
        multiplier: &Quantity,
        entry_carry: &Quantity,
    ) -> PrologueFold {
        let origins = prologue_origins(
            current,
            successor,
            accumulator_low,
            accumulator_high,
            modulus,
            modulus_limb,
            modulus_high,
            multiplier,
            entry_carry,
        );
        let certificate = absorbed_certificate(&origins, entry_carry);

        let mut contribution = LinearEquation::zero();
        contribution.add_term(origins.modulus_product.clone(), one());
        let pass = CombinedPass::build(successor.clone(), current.clone(), contribution);
        debug_assert!(pass.relation.same_as(&origins.absorbed));

        let (derivation, label) = match certificate.certify() {
            Ok(witness) => {
                let candidate = certificate.candidate_label();
                match candidate.certified_derivation(witness) {
                    Ok(label) => (Derivation::Discovered, label),
                    Err(refusal) => (
                        Derivation::Unchecked(format!("promotion refused: {refusal}")),
                        DiscoveryLabel::for_relation(&origins.absorbed),
                    ),
                }
            }
            Err(error) => (
                Derivation::Unchecked(format!("the substitution did not replay: {error}")),
                DiscoveryLabel::for_relation(&origins.absorbed),
            ),
        };
        let certification = label.level();

        PrologueFold {
            fact: MONT_PROLOGUE_FOLD,
            pass,
            certificate,
            derivation,
            certification,
            label,
            multiplier: multiplier.clone(),
            entry_carry: entry_carry.clone(),
            modulus_product: origins.modulus_product,
        }
    }

    /// Absorb the prologue limb of a derived first-limb composition.
    pub fn absorb(composition: &FirstLimbComposition) -> PrologueFold {
        PrologueFold::build(
            &composition.accumulator,
            &composition.quotient,
            &composition.z0,
            &composition.accumulator_high,
            &composition.modulus,
            &composition.modulus_limb,
            &composition.modulus_high,
            &composition.multiplier,
            &composition.entry_carry,
        )
    }

    /// Whether the typed product-atom relation is the existing positional
    /// composition `Z + q*n - B*Y = 0` once the atom `q*N` is expanded to the
    /// degree-2 monomial `q*n`.  The absorbed relation is its negation, so this
    /// bridge only re-orients the sign.
    pub fn matches_positional_composition(&self, composition: &FirstLimbComposition) -> bool {
        let mut expanded = self.pass.relation.scale(&neg_one());
        let mut replacement = LinearEquation::zero();
        replacement.add_monomial(
            Monomial::product(&self.multiplier, &composition.modulus),
            one(),
        );
        expanded = expanded.substitute(&self.modulus_product, &replacement);
        expanded.same_as(&composition.composition)
    }
}

impl FirstLimbComposition {
    /// Absorb the prologue limb into the inner fold (T11.64.2).
    ///
    /// The prologue is iteration 0 of the fold, so its carry `e` is internal and
    /// the per-pass relation becomes exactly `B*Z' = Z + q*N`.  The result is a
    /// [`PrologueFold`]: `derivation` is [`Derivation::Discovered`] and the label
    /// reaches [`CertificationLevel::CertifiedDerivation`] only when the checked
    /// substitution replays; otherwise it stays an unchecked candidate.
    pub fn absorb_prologue(&self) -> PrologueFold {
        PrologueFold::absorb(self)
    }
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

/// The **symbolic** ratio-`B` telescoping certificate (the secondary component
/// of [`telescope_check`]).
///
/// Builds `passes` versioned copies of the pass relation, weights pass `j` by
/// `B^j`, sums, and checks the sum is exactly
/// `B^N·T_N − T_0 − Σ_j B^j·contribution_j`. This is the finite pattern the
/// general `OUTER_SHIFT_FOLD` theorem lifts to a symbolic `N`; the versioned
/// atoms are `T@j`, `T@(j+1)`, and every non-invariant factor `f@j`.
///
/// On its own this check is **blind** to the truncated multiply: it accepts both
/// the corrected entry carry and the old `z0·C_inv`.  It is kept as a component
/// of [`telescope_check`], never as the component that decides the entry
/// carry.
pub fn telescope_check_symbolic(
    pass: &CombinedPass,
    passes: usize,
    invariants: &[Quantity],
) -> bool {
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

/// One concrete small-radix instance of the decoded entry transition.
///
/// It carries the limb base `B`, the modulus' low limb `n0`, the precomputed
/// inverse `w`, and the destination low limb `z0`.  Every other atom of the
/// transition is computed with the **machine's** semantics: the decoded `mul`
/// keeps only the low word, so `q = (z0·w) MOD B` and the discarded high word is
/// `u = (z0·w) DIV B`.
#[derive(Debug, Clone, Copy)]
struct MachineTransition {
    base: u64,
    modulus_limb: u64,
    inverse: u64,
    z0: u64,
}

impl MachineTransition {
    fn multiplier(&self) -> u64 {
        (self.z0 * self.inverse) % self.base
    }

    fn high_word(&self) -> u64 {
        (self.z0 * self.inverse) / self.base
    }

    fn inverse_carry(&self) -> u64 {
        (self.modulus_limb * self.inverse + 1) / self.base
    }

    fn product_low(&self) -> u64 {
        (self.multiplier() * self.modulus_limb) % self.base
    }

    fn product_high(&self) -> u64 {
        (self.multiplier() * self.modulus_limb) / self.base
    }

    fn low_carry(&self) -> u64 {
        (self.z0 + self.product_low()) / self.base
    }

    /// `e = z0·C_inv − u·n0`, the carried value the truncated multiply leaves.
    fn entry_carry(&self) -> ExactInt {
        let value = self.z0 as i128 * self.inverse_carry() as i128
            - self.high_word() as i128 * self.modulus_limb as i128;
        ExactInt::from_i64(value as i64)
    }

    /// Bind every decoded quantity of the entry transition to this instance's
    /// exact value.
    fn assignment<'a>(
        &self,
        pre: &'a InversePrecondition,
        cancellation: &'a EntryCancellation,
    ) -> Vec<(&'a Quantity, ExactInt)> {
        vec![
            (
                &pre.modulus_limb,
                ExactInt::from_i64(self.modulus_limb as i64),
            ),
            (&pre.inverse, ExactInt::from_i64(self.inverse as i64)),
            (&cancellation.z0, ExactInt::from_i64(self.z0 as i64)),
            (
                &cancellation.modulus_limb,
                ExactInt::from_i64(self.modulus_limb as i64),
            ),
            (
                &cancellation.multiplier,
                ExactInt::from_i64(self.multiplier() as i64),
            ),
            (
                &cancellation.high_word,
                ExactInt::from_i64(self.high_word() as i64),
            ),
            (
                &cancellation.low,
                ExactInt::from_i64(self.product_low() as i64),
            ),
            (
                &cancellation.high,
                ExactInt::from_i64(self.product_high() as i64),
            ),
            (
                &cancellation.low_carry,
                ExactInt::from_i64(self.low_carry() as i64),
            ),
            (&cancellation.entry_carry, self.entry_carry()),
            (
                &cancellation.inverse_carry,
                ExactInt::from_i64(self.inverse_carry() as i64),
            ),
        ]
    }
}

/// The exhaustive `B = 10` / `B = 16` grid of admissible entry transitions,
/// the same one `the_truncated_entry_carry_holds_exhaustively_at_small_radix`
/// uses.  For each `n0` the smallest inverse `w` with `(n0·w + 1) MOD B = 0` is
/// chosen; every `z0` is instantiated.
fn small_radix_transitions() -> Vec<MachineTransition> {
    let mut transitions = Vec::new();
    for base in [10_u64, 16_u64] {
        for modulus_limb in 1..base {
            let Some(inverse) = (1..base).find(|inverse| (modulus_limb * inverse + 1) % base == 0)
            else {
                continue;
            };
            for z0 in 0..base {
                transitions.push(MachineTransition {
                    base,
                    modulus_limb,
                    inverse,
                    z0,
                });
            }
        }
    }
    transitions
}

/// The exact value of a `Z[B]` coefficient at limb base `base`, or `None` when
/// the coefficient carries a parameter that this numeric instance cannot bind.
fn evaluate_coefficient(coefficient: &BasePoly, base: u64) -> Option<ExactInt> {
    let coefficients = coefficient.coeffs().ok()?;
    let radix = ExactInt::from_i64(base as i64);
    let mut value = ExactInt::zero();
    for coefficient in coefficients.iter().rev() {
        value = value.mul(&radix).add(coefficient);
    }
    Some(value)
}

/// Evaluate a relation exactly under `assignment`; every factor must have a
/// value.  `None` when the relation is not numerically determined.
fn evaluate_relation(
    relation: &LinearEquation,
    assignment: &[(&Quantity, ExactInt)],
    base: u64,
) -> Option<ExactInt> {
    let mut total = ExactInt::zero();
    for (monomial, coefficient) in relation.terms() {
        let mut term = evaluate_coefficient(coefficient, base)?;
        for factor in monomial.factors() {
            let (_, value) = assignment
                .iter()
                .find(|(quantity, _)| *quantity == factor)?;
            term = term.mul(value);
        }
        total = total.add(&term);
    }
    Some(total)
}

/// Evaluate the *entry support* of a contribution: every factor that is not an
/// assigned entry atom is zero.  This isolates the term that changed (the entry
/// carry) from the free transport atoms (`T`, `n`, `d`, `R`, `a`, ...).
fn evaluate_entry_support(
    relation: &LinearEquation,
    assignment: &[(&Quantity, ExactInt)],
    base: u64,
) -> Option<ExactInt> {
    let mut total = ExactInt::zero();
    for (monomial, coefficient) in relation.terms() {
        let mut values = Vec::with_capacity(monomial.factors().len());
        let mut supported = true;
        for factor in monomial.factors() {
            match assignment.iter().find(|(quantity, _)| *quantity == factor) {
                Some((_, value)) => values.push(value.clone()),
                None => {
                    supported = false;
                    break;
                }
            }
        }
        if !supported {
            continue;
        }
        let mut term = evaluate_coefficient(coefficient, base)?;
        for value in values {
            term = term.mul(&value);
        }
        total = total.add(&term);
    }
    Some(total)
}

/// Whether the pass is consistent with one concrete machine transition.
///
/// Two things must hold numerically (not merely symbolically):
///
/// 1. every relation of the [`EntryCancellation`] — the truncated multiply
///    `z0·w = q + B·u`, the product split, the scaled precondition, the carry
///    definition, the vanishing boundary and the low word — is satisfied by the
///    instance's values;
/// 2. the pass contribution's **entry support** is the machine carried value
///    `e = z0·C_inv − u·n0`, not the old `z0·C_inv`.
fn machine_transition_holds(
    pass: &CombinedPass,
    pre: &InversePrecondition,
    cancellation: &EntryCancellation,
    transition: &MachineTransition,
) -> bool {
    let assignment = transition.assignment(pre, cancellation);
    let relations = [
        &cancellation.truncation,
        &cancellation.product_split,
        &cancellation.scaled_precondition,
        &cancellation.entry_carry_definition,
        &cancellation.vanishing,
        &cancellation.low_word,
        &cancellation.carry_definition,
    ];
    for relation in relations {
        if evaluate_relation(relation, &assignment, transition.base) != Some(ExactInt::zero()) {
            return false;
        }
    }
    match evaluate_entry_support(&pass.contribution, &assignment, transition.base) {
        Some(value) => value == transition.entry_carry(),
        None => false,
    }
}

/// A finite telescoping certificate for the ratio-`B` pass, with the
/// **machine's** low-word multiply.
///
/// The symbolic telescoping ([`telescope_check_symbolic`]) is the secondary
/// component: it checks that the weighted pass relations sum to
/// `B^N·T_N − T_0 − Σ_j B^j·contribution_j`.  It cannot distinguish the
/// corrected entry carry `e = z0·C_inv − u·n0` from the old `e = z0·C_inv`,
/// because it never sees the decoded `mul`'s truncation.
///
/// The decisive component instantiates the pass on the exhaustive `B = 10` and
/// `B = 16` grid ([`small_radix_transitions`]).  For every instance the
/// truncated multiply gives `q = (z0·w) MOD B` and the discarded high word
/// `u = (z0·w) DIV B`; the entry cancellation must replay numerically, and the
/// pass contribution's entry support must equal the machine carried value
/// `e = z0·C_inv − u·n0`.  The old target fails at every instance with `u ≠ 0`.
pub fn telescope_check(
    pass: &CombinedPass,
    passes: usize,
    invariants: &[Quantity],
    pre: &InversePrecondition,
    cancellation: &EntryCancellation,
) -> bool {
    if !telescope_check_symbolic(pass, passes, invariants) {
        return false;
    }
    let transitions = small_radix_transitions();
    if transitions.is_empty() {
        return false;
    }
    transitions
        .iter()
        .all(|transition| machine_transition_holds(pass, pre, cancellation, transition))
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

    // The inverse precondition, corrected for the decoded truncation, yields the
    // machine entry cancellation: `e = z0*C_inv - u*n0`, not `z0*C_inv`.
    #[test]
    fn the_inverse_precondition_gives_the_truncated_entry_cancellation() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        assert_eq!(pre.fact, MONT_INVERSE_PRECONDITION);
        let cancellation = EntryCancellation::derive(
            &pre,
            q("z0"),
            q("q"),
            q("u"),
            q("low"),
            q("high"),
            q("t_entry"),
        );

        assert!(cancellation.check(), "the linear combination replays");
        assert!(
            cancellation.low_word_vanishes(),
            "z0 + low = B*t has a vanishing low word: {}",
            render(&cancellation.low_word)
        );
        assert_eq!(
            cancellation.entry_carry,
            q("e_entry"),
            "the machine entry carry is a fresh carried value"
        );
        assert_eq!(
            cancellation
                .vanishing
                .coefficient_of(&Monomial::product(&q("q"), &q("n0"))),
            Some(&one()),
            "z0 + q*n0 - B*e: {}",
            render(&cancellation.vanishing)
        );
        assert_eq!(
            cancellation
                .vanishing
                .coefficient(&cancellation.entry_carry),
            Some(&base().neg()),
            "the truncation boundary subtracts B*e"
        );
        // `e - z0*C_inv + u*n0 = 0`.
        assert_eq!(
            cancellation
                .entry_carry_definition
                .coefficient(&cancellation.entry_carry),
            Some(&one())
        );
        assert_eq!(
            cancellation
                .entry_carry_definition
                .coefficient_of(&Monomial::product(&q("u"), &q("n0"))),
            Some(&one())
        );
        assert_eq!(
            cancellation
                .entry_carry_definition
                .coefficient_of(&Monomial::product(&q("z0"), &q("C_inv"))),
            Some(&neg_one())
        );
        // `c0 + x10@0 = t + high` is exactly the decoded entry pair.
        let decoded = cancellation.decoded_entry_terms();
        assert_eq!(decoded.coefficient(&cancellation.low_carry), Some(&one()));
        assert_eq!(decoded.coefficient(&cancellation.high), Some(&one()));
        // The carries combine: t + high - e = 0.
        assert!(cancellation
            .carry_definition
            .coefficient(&cancellation.low_carry)
            .is_some());
        assert!(cancellation
            .carry_definition
            .coefficient(&cancellation.entry_carry)
            .is_some());
    }

    // A claimed vanishing relation that is not the exact combination is refused.
    #[test]
    fn a_wrong_entry_cancellation_is_refused() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        let cancellation = EntryCancellation::derive(
            &pre,
            q("z0"),
            q("q"),
            q("u"),
            q("low"),
            q("high"),
            q("t_entry"),
        );

        let mut wrong = LinearEquation::zero();
        wrong.add_term(q("z0"), one());
        wrong.add_term(q("low"), one());
        // Missing the -B*t term.
        assert!(!cancellation.verify_vanishing(&wrong));
        assert!(cancellation.verify_vanishing(&cancellation.vanishing));
    }

    // The old `e = z0*C_inv` premise is refused unless `u = 0` is separately
    // discharged.
    #[test]
    fn the_old_entry_carry_is_refused_without_the_exact_truncation_premise() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        let cancellation = EntryCancellation::derive(
            &pre,
            q("z0"),
            q("q"),
            q("u"),
            q("low"),
            q("high"),
            q("t_entry"),
        );

        assert!(
            cancellation
                .entry_carry_under_exact_truncation(None)
                .is_none(),
            "the module never assumes u = 0 from the decode"
        );

        let mut u_zero = LinearEquation::zero();
        u_zero.add_term(q("u"), one());
        assert_eq!(
            cancellation.entry_carry_under_exact_truncation(Some(&u_zero)),
            Some(Monomial::product(&q("z0"), &q("C_inv"))),
            "a separately supplied u = 0 discharges the old premise"
        );

        let mut u_one = LinearEquation::zero();
        u_one.add_term(q("u"), one());
        u_one.add_term(q("one"), neg_one());
        assert!(
            cancellation
                .entry_carry_under_exact_truncation(Some(&u_one))
                .is_none(),
            "a non-zero high word is not the exact-truncation premise"
        );
    }

    // Exhaustive small-radix arithmetic: every invertible n0 and every z0 at
    // B = 10 and B = 16.  The machine entry carry is `(z0 + q*n0)/B`, never
    // `z0*C_inv` when the truncation carries a high word.
    #[test]
    fn the_truncated_entry_carry_holds_exhaustively_at_small_radix() {
        for b in [10_u64, 16_u64] {
            for n0 in 1..b {
                let Some(w) = (1..b).find(|w| (n0 * w + 1) % b == 0) else {
                    continue;
                };
                let cinv = (n0 * w + 1) / b;
                for z0 in 0..b {
                    let q = (z0 * w) % b;
                    let u = (z0 * w) / b;
                    let low = (q * n0) % b;
                    let high = (q * n0) / b;
                    assert_eq!((z0 + low) % b, 0, "z0 + low vanishes mod B");
                    let t = (z0 + low) / b;
                    let e = z0 * cinv - u * n0;
                    assert_eq!(z0 + q * n0, b * e, "z0 + q*n0 = B*e");
                    assert_eq!(t + high, e, "t + high = e");
                    if u != 0 {
                        assert_ne!(
                            z0 + q * n0,
                            b * (z0 * cinv),
                            "the unreduced-q entry carry must fail when u != 0"
                        );
                    }
                }
            }
        }

        // The two named cases, checked numerically.
        for (b, n0, w, z0) in [(16_u64, 3_u64, 5_u64, 15_u64), (10, 3, 3, 7)] {
            let cinv = (n0 * w + 1) / b;
            let q = (z0 * w) % b;
            let u = (z0 * w) / b;
            let low = (q * n0) % b;
            let high = (q * n0) / b;
            let t = (z0 + low) / b;
            let e = z0 * cinv - u * n0;
            assert_eq!(z0 + q * n0, b * e);
            assert_eq!(t + high, e);
            assert_ne!(e, z0 * cinv, "the named cases have u != 0");
        }
    }

    // The symbolic cancellation replays at the two named small-radix cases.
    #[test]
    fn the_named_small_radix_cases_replay_symbolically() {
        for (_b, _n0, _w, _z0) in [(16_u64, 3_u64, 5_u64, 15_u64), (10, 3, 3, 7)] {
            let pre = InversePrecondition::admit(q("n0"), q("w"));
            let cancellation = EntryCancellation::derive(
                &pre,
                q("z0"),
                q("q"),
                q("u"),
                q("low"),
                q("high"),
                q("t_entry"),
            );
            assert!(cancellation.check());
            assert!(cancellation.low_word_vanishes());
            assert_eq!(cancellation.entry_carry, q("e_entry"));
        }
    }

    // The permanent negative control for the entry-carry checker.  The symbolic
    // ratio-B transport alone accepts *both* the corrected machine target
    // `e = z0*C_inv - u*n0` and the old, wrong `e = z0*C_inv`; that is the defect
    // this test guards.  The strengthened `telescope_check` instantiates the
    // pass on the B = 10 / B = 16 small-radix grid and must ACCEPT the corrected
    // target and REFUSE the old one.  Both outcomes are named in the assertions
    // so a future regression is legible.
    #[test]
    fn the_telescope_check_refuses_the_old_entry_carry_target() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        let cancellation = EntryCancellation::derive(
            &pre,
            q("z0"),
            q("q"),
            q("u"),
            q("low"),
            q("high"),
            q("t_entry"),
        );

        let mut corrected_contribution = LinearEquation::zero();
        corrected_contribution.add_monomial(Monomial::product(&q("n"), &q("d")), one());
        corrected_contribution.add_monomial(Monomial::product(&q("R"), &q("a")), one());
        corrected_contribution.add_term(q("e_entry"), one());
        let corrected_pass = CombinedPass::build(q("T_next"), q("T"), corrected_contribution);

        let mut old_contribution = LinearEquation::zero();
        old_contribution.add_monomial(Monomial::product(&q("n"), &q("d")), one());
        old_contribution.add_monomial(Monomial::product(&q("R"), &q("a")), one());
        old_contribution.add_monomial(Monomial::product(&q("z0"), &q("C_inv")), one());
        let old_pass = CombinedPass::build(q("T_next"), q("T"), old_contribution);

        // The old symbolic-only implementation would have accepted the wrong
        // target: it never sees the truncated multiply.
        for passes in 1..=3 {
            assert!(
                telescope_check_symbolic(&corrected_pass, passes, &[q("n"), q("R")]),
                "the symbolic transport accepts the corrected target (secondary component)"
            );
            assert!(
                telescope_check_symbolic(&old_pass, passes, &[q("n"), q("R")]),
                "the symbolic-only transport also accepts the old target -- the defect guarded here"
            );
        }

        // The strengthened check ACCEPTS the corrected `e = z0*C_inv - u*n0`.
        let corrected_accepted =
            telescope_check(&corrected_pass, 3, &[q("n"), q("R")], &pre, &cancellation);
        // ... and REFUSES the old bare `e = z0*C_inv`.
        let old_accepted = telescope_check(&old_pass, 3, &[q("n"), q("R")], &pre, &cancellation);
        println!(
            "machine-semantics telescope: corrected e = z0*C_inv - u*n0 accepted = \
             {corrected_accepted}; old e = z0*C_inv accepted = {old_accepted}"
        );
        assert!(
            corrected_accepted,
            "ACCEPTED: the corrected target e = z0*C_inv - u*n0 closes under the machine semantics"
        );
        assert!(
            !old_accepted,
            "REFUSED: the old target e = z0*C_inv is not the truncated machine carry"
        );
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
    //
    // This is a **constructed generic pass** (the mechanism test), not the
    // relation recovered from `arm.bignum_montredc`; the recovered relation is
    // consumed by the integration test in `tests/xcii364_mont_discovery.rs`.
    #[test]
    fn the_transport_telescopes_with_the_general_weighted_recurrence() {
        let mut contribution = LinearEquation::zero();
        contribution.add_monomial(Monomial::product(&q("n"), &q("d")), one());
        contribution.add_monomial(Monomial::product(&q("R"), &q("a")), one());
        let pass = CombinedPass::build(q("T_next"), q("T"), contribution);

        for passes in 1..=4 {
            assert!(
                telescope_check_symbolic(&pass, passes, &[q("n"), q("R")]),
                "the ratio-B telescope closes for {passes} passes"
            );
        }
    }

    // `(Z + q*n)/B = e + Z_hi + q*n_hi` composes the first limb with the inner
    // fold: `Z = z0 + B*Z_hi`, `n = n0 + B*n_hi`.
    #[test]
    fn the_first_limb_composes_positionally_with_the_inner_fold() {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        let cancellation =
            EntryCancellation::derive(&pre, q("z0"), q("q"), q("u"), q("low"), q("high"), q("c0"));
        let first_limb =
            cancellation.first_limb_composition(q("Z"), q("Y"), q("n"), q("Z_hi"), q("n_hi"));

        assert!(
            first_limb.check(&cancellation),
            "the positional composition replays: {}",
            render(&first_limb.composition)
        );
        assert_eq!(first_limb.entry_carry, cancellation.entry_carry);
        assert_eq!(
            first_limb
                .composition
                .coefficient_of(&Monomial::product(&q("q"), &q("n"))),
            Some(&one()),
            "Z + q*n - B*Y: {}",
            render(&first_limb.composition)
        );
        assert_eq!(
            first_limb.composition.coefficient(&first_limb.quotient),
            Some(&base().neg())
        );
        // The quotient `Y` is `e + Z_hi + q*n_hi`, and `e = c0 + high`.
        assert_eq!(
            first_limb
                .quotient_definition
                .coefficient(&first_limb.entry_carry),
            Some(&neg_one())
        );
        assert_eq!(
            cancellation
                .carry_definition
                .coefficient(&cancellation.low_carry),
            Some(&one())
        );
        assert_eq!(cancellation.low_carry, q("c0"));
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

    // -----------------------------------------------------------------------
    // T11.64.2: the prologue limb absorbed into the inner fold
    // -----------------------------------------------------------------------

    use super::super::certification::ELIMINATION_CHECKER_IDENTITY;
    use super::super::check::{CertificateEquation, CertificateError};

    fn absorbed_fold() -> (
        PrologueFold,
        FirstLimbComposition,
        InversePrecondition,
        EntryCancellation,
    ) {
        let pre = InversePrecondition::admit(q("n0"), q("w"));
        let cancellation =
            EntryCancellation::derive(&pre, q("z0"), q("q"), q("u"), q("low"), q("high"), q("c0"));
        let composition =
            cancellation.first_limb_composition(q("Z"), q("Z_next"), q("N"), q("Z_hi"), q("n_hi"));
        let fold = PrologueFold::absorb(&composition);
        (fold, composition, pre, cancellation)
    }

    #[test]
    fn the_prologue_limb_absorbs_into_the_inner_fold_and_promotes_to_a_certified_derivation() {
        let (fold, composition, _, _) = absorbed_fold();

        // The relation is exactly `B*Z' - Z - q*N = 0`.
        assert_eq!(fold.pass.relation.coefficient(&q("Z_next")), Some(&base()));
        assert_eq!(fold.pass.relation.coefficient(&q("Z")), Some(&neg_one()));
        assert_eq!(fold.pass.contribution.terms().len(), 1);
        assert_eq!(
            fold.pass.contribution.coefficient(&fold.modulus_product),
            Some(&one())
        );
        assert_eq!(fold.modulus_product.render(), "q*N");
        // With absorption the entry carry has no independent presence.
        assert!(!fold.pass.relation.mentions(&fold.entry_carry));
        assert_eq!(fold.pass.contribution.coefficient(&fold.entry_carry), None);

        // It is the existing positional composition, re-oriented.
        assert!(fold.matches_positional_composition(&composition));

        // The checked substitution replays exactly and is promoted through the
        // elimination checker's witness (no bypass, no hand-written level).
        assert!(fold.certificate.check().is_ok());
        assert!(fold
            .certificate
            .result
            .relation()
            .same_as(&fold.pass.relation));
        assert_eq!(fold.derivation, Derivation::Discovered);
        assert_eq!(fold.certification, CertificationLevel::CertifiedDerivation);
        assert_eq!(fold.label.level(), CertificationLevel::CertifiedDerivation);
        assert_eq!(
            fold.label.evidence().level(),
            CertificationLevel::CertifiedDerivation
        );
        assert!(fold.label.evidence().algebraic().is_some());
        assert_eq!(
            fold.label.checker_identity(),
            Some(ELIMINATION_CHECKER_IDENTITY)
        );
        assert!(fold.label.counts_as_certified_discovery());
        assert!(!fold.label.counts_as_accepted_proof());
        assert_eq!(fold.fact, MONT_PROLOGUE_FOLD);
        println!(
            "T11.64.2 absorption: relation={} ; derivation={:?} ; level={} ; evidence.level={} ; checker={:?}",
            fold.pass.render(),
            fold.derivation,
            fold.certification.token(),
            fold.label.evidence().level().token(),
            fold.label.checker_identity()
        );
    }

    #[test]
    fn without_prologue_absorption_the_entry_carry_survives_and_is_not_the_absorbed_relation() {
        let (fold, composition, _, _) = absorbed_fold();

        // The old transcription keeps the entry carry as an additive residual:
        // `B*Z' = Z + q*N + e`.
        let mut contribution = LinearEquation::zero();
        contribution.add_term(fold.modulus_product.clone(), one());
        contribution.add_term(fold.entry_carry.clone(), one());
        let unabsorbed = CombinedPass::build(
            composition.quotient.clone(),
            composition.accumulator.clone(),
            contribution,
        );
        assert!(!unabsorbed.relation.same_as(&fold.pass.relation));
        assert_eq!(
            unabsorbed.contribution.coefficient(&fold.entry_carry),
            Some(&one()),
            "without absorption the residual e survives: {}",
            unabsorbed.render()
        );
        assert_eq!(fold.pass.contribution.coefficient(&fold.entry_carry), None);

        // A bare candidate is not certified.
        let candidate = DiscoveryLabel::for_relation(&unabsorbed.relation);
        assert_eq!(candidate.level(), CertificationLevel::DerivedCandidate);

        // The substitution that omits the prologue limb does NOT reproduce the
        // absorbed relation: the replay is refused.
        let mut without_prologue = fold.certificate.clone();
        without_prologue.equations.remove(2);
        without_prologue.multipliers.remove(2);
        without_prologue.eliminated.clear();
        assert!(matches!(
            without_prologue.check(),
            Err(CertificateError::ResultMismatch)
        ));
    }

    #[test]
    fn forcing_exact_truncation_does_not_reproduce_the_absorbed_relation() {
        let (fold, composition, _, cancellation) = absorbed_fold();

        // Forcing `u = 0` replaces the machine low word `q` by the full product
        // `z0*w` and the corrected carry `e` by `z0*C_inv`.
        let q_full = Quantity::value("z0*w");
        let e_old = product_atom(&cancellation.z0, &cancellation.inverse_carry);
        let origins = prologue_origins(
            &composition.accumulator,
            &composition.quotient,
            &composition.z0,
            &composition.accumulator_high,
            &composition.modulus,
            &composition.modulus_limb,
            &composition.modulus_high,
            &q_full,
            &e_old,
        );
        // The u=0 route yields `B*Z' = Z + (z0*w)*N`, not `B*Z' = Z + q*N`.
        assert!(!origins.absorbed.same_as(&fold.pass.relation));
        let rendered = render(&origins.absorbed);
        assert!(rendered.contains("z0*w*N"), "{rendered}");
        assert!(!rendered.contains("q*N"), "{rendered}");

        // Claiming the absorbed machine relation from the u=0 equations is
        // refused: the exact-truncation route does not reproduce it.  The u=0
        // substitution does replay its *own* relation, so the refusal is about
        // the machine relation, not a broken certificate.
        let mut exact = absorbed_certificate(&origins, &e_old);
        assert!(
            exact.check().is_ok(),
            "the u=0 substitution replays its own exact-truncation relation"
        );
        exact.result =
            CertificateEquation::from_relation("absorbed pass B*Z' = Z + q*N", &fold.pass.relation);
        assert!(matches!(
            exact.check(),
            Err(CertificateError::ResultMismatch)
        ));

        // Numerically, the machine multiplier is the low word: it differs from
        // the untruncated product whenever the discarded high word is nonzero.
        for transition in small_radix_transitions() {
            if transition.high_word() != 0 {
                assert_eq!(
                    transition.multiplier(),
                    (transition.z0 * transition.inverse) % transition.base
                );
                assert_ne!(transition.multiplier(), transition.z0 * transition.inverse);
            }
        }
    }

    #[test]
    fn the_source_term_is_placed_by_the_outer_weighted_sum_not_the_absorbed_pass() {
        let (fold, _, _, _) = absorbed_fold();
        let power = q("R");
        let source = q("a");
        assert!(!fold.pass.relation.mentions(&power));
        assert!(!fold.pass.relation.mentions(&source));

        let q_ghost = WeightedSumGhost::new("j", "K", q("q"), 1).expect("the multiplier ghost");
        let a_ghost = WeightedSumGhost::new("j", "K", source.clone(), 1).expect("the source ghost");
        let transport =
            weighted_transport_contribution(&BasePoly::modulus(), &q_ghost, &a_ghost, &power);
        assert_eq!(
            transport.coefficient_of(&Monomial::of(q_ghost.quantity())),
            Some(&BasePoly::modulus()),
            "the displacement contribution N*Q"
        );
        assert_eq!(
            transport.coefficient_of(&Monomial::product(&power, &a_ghost.quantity())),
            Some(&one()),
            "the source contribution R*A"
        );
    }
}
