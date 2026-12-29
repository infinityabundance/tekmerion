//! Typed obstruction-directed relationship discovery (T11.111.2).
//!
//! The earlier [`super::linear_certificate::required_relationships`] API
//! discovers only unit relations `atom = 0` from an exact obstruction witness.
//! This module adds the typed relationship classes requested by the review:
//!
//! 1. equality `x = y` ([`RelationshipClass::Equality`]),
//! 2. affine conservation `a*x + b*y = c`
//!    ([`RelationshipClass::AffineConservation`]),
//! 3. bounds `l <= x <= u` ([`RelationshipClass::Bounds`]),
//! 4. congruence `x = y (mod m)` ([`RelationshipClass::Congruence`]),
//! 5. product decomposition `x*y = l + B*h`
//!    ([`RelationshipClass::ProductDecomposition`]),
//! 6. inductive recurrence `s_{i+1} = F(s_i, d_i)`
//!    ([`RelationshipClass::InductiveRecurrence`]),
//!
//! plus the historical unit class `atom = 0` ([`RelationshipClass::Unit`]).
//!
//! A candidate is never adopted from syntax alone.  It is first translated to
//! its exact rational linear relation when that is faithful, and then exactly
//! verified against the supplied [`MachineSemantics`] facts.  Classes that are
//! genuinely outside the linear-equality fragment return an explicit typed
//! [`RelationshipRefusal`] instead of being linearised or guessed.  In
//! particular:
//!
//! - bounds return [`RelationshipRefusal::NeedsNonnegativityWitness`],
//! - product decompositions with a nonlinear term return
//!   [`RelationshipRefusal::NonlinearTerm`],
//! - an opaque / uncertified recurrence returns
//!   [`RelationshipRefusal::UncertifiedRecurrence`],
//! - a congruence without an explicit quotient-witness atom returns
//!   [`RelationshipRefusal::NeedsQuotientWitness`]; with the witness `q` it is
//!   represented by the exact linear relation `x - y - m*q = 0`.
//!
//! At each obstruction step, candidates are ranked by the exact obstruction
//! effect `r^T v` for the current witness `v`.  A candidate with `r^T v = 0`
//! is recorded as not selected.  Certified candidates with nonzero effect are
//! added one at a time, the exact obstruction is recomputed, and the loop
//! stops when the target enters the linear span.  The selected set is reduced
//! by the same deterministic inclusion-minimal deletion pass as the historical
//! unit API.
//!
//! This is candidate discovery and verification machinery supplied with
//! explicit candidates and semantics facts; it does not claim automatic
//! discovery from raw assembly or any new benchmark coverage.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::exact_int::ExactInt;
use super::linear_certificate::{
    find_certificate_with_budgets, find_obstruction_with_budgets, Budgets, Fraction, LinearForm,
    Obstruction, ObstructionContext, ObstructionRefusal, ObstructionWitness,
};
use super::normal_forms::{
    verify_mask_meaning_candidate, CertifiedMaskMeaning, MaskAndRow, MaskMeaning, MaskPolarity,
};
use super::signed_product::{
    verify_signed_product_candidate, CertifiedSignedProduct, SignedProductForm,
};

/// The typed class of a relationship candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelationshipClass {
    /// Unit relation `atom = 0` (or the constant-unit relation `1 = 0`).
    Unit,
    /// Equality `x = y`.
    Equality,
    /// Affine conservation `a*x + b*y = c`.
    AffineConservation,
    /// Two-sided bound `l <= x <= u`.
    Bounds,
    /// Congruence `x = y (mod m)` with an explicit quotient-witness atom.
    Congruence,
    /// Product decomposition `x*y = l + B*h`.
    ProductDecomposition,
    /// Inductive recurrence `s_{i+1} = F(s_i, d_i)`.
    InductiveRecurrence,
    /// Certified two-sided carry/borrow bound `0 <= atom <= upper` with an
    /// explicit nonnegative residue witness `residue = upper - atom`.
    CarryBound,
    /// Certified first-class mask meaning (T11.139.18): the word row
    /// `w = (2^width - 1)*c` (direct) or `w = (2^width - 1)*(1 - c)`
    /// (complement), together with every `word_and(K, w) = K*c` (or
    /// `K*(1-c)`) row, each certified as an exact linear consequence.
    MaskMeaning,
    /// Certified first-class signed product (T11.140.3): the signed product
    /// `D = (a1-a0)(b0-b1)` with its exact expansion, sign bits, sign mask,
    /// magnitude product and signed-magnitude sign relation, each certified by
    /// the shared exact verifier.
    SignedProduct,
}

impl RelationshipClass {
    /// Stable lower-case identifier used in deterministic renderings.
    pub fn as_str(self) -> &'static str {
        match self {
            RelationshipClass::Unit => "unit",
            RelationshipClass::Equality => "equality",
            RelationshipClass::AffineConservation => "affine_conservation",
            RelationshipClass::Bounds => "bounds",
            RelationshipClass::Congruence => "congruence",
            RelationshipClass::ProductDecomposition => "product_decomposition",
            RelationshipClass::InductiveRecurrence => "inductive_recurrence",
            RelationshipClass::CarryBound => "carry_bound",
            RelationshipClass::MaskMeaning => "mask_meaning",
            RelationshipClass::SignedProduct => "signed_product",
        }
    }
}

impl fmt::Display for RelationshipClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The step map of an inductive recurrence candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecurrenceStep {
    /// Exact affine step
    /// `s_{i+1} = state_coefficient * s_i + driver_coefficient * d_i + constant`.
    Affine {
        state_coefficient: Fraction,
        driver_coefficient: Fraction,
        constant: Fraction,
    },
    /// A step map not given as an exact affine relation (nonlinear or
    /// unspecified).  It cannot be translated to the rational linear fragment
    /// and is refused as [`RelationshipRefusal::UncertifiedRecurrence`].
    Opaque {
        /// Stable diagnostic description of why the step map is opaque.
        detail: String,
    },
}

impl RecurrenceStep {
    /// Construct an opaque step map with a diagnostic description.
    pub fn opaque(detail: impl Into<String>) -> RecurrenceStep {
        RecurrenceStep::Opaque {
            detail: detail.into(),
        }
    }
}

/// A typed machine-checkable relationship candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelationshipCandidate {
    /// `atom = 0`, or `1 = 0` when `atom` is `None` (historical unit class).
    Unit {
        /// The atom pinned to zero, or `None` for the constant-unit relation.
        atom: Option<String>,
    },
    /// Equality `left = right`.
    Equality {
        /// Left-hand atom.
        left: String,
        /// Right-hand atom.
        right: String,
    },
    /// Affine conservation `a * x + b * y = c`.
    AffineConservation {
        /// First atom `x`.
        x: String,
        /// Coefficient `a` of `x`.
        a: Fraction,
        /// Second atom `y`.
        y: String,
        /// Coefficient `b` of `y`.
        b: Fraction,
        /// Right-hand constant `c`.
        c: Fraction,
    },
    /// Two-sided bound `lower <= atom <= upper`.
    Bounds {
        /// Bounded atom.
        atom: String,
        /// Lower endpoint.
        lower: Fraction,
        /// Upper endpoint.
        upper: Fraction,
    },
    /// Congruence `x = y (mod modulus)`.
    ///
    /// The congruence is exact only with an explicit quotient-witness atom `q`,
    /// in which case it denotes the linear relation `x - y - modulus * q = 0`.
    /// Omitting `quotient_atom` is refused rather than interpreted silently.
    Congruence {
        /// Left-hand atom.
        x: String,
        /// Right-hand atom.
        y: String,
        /// Nonzero modulus.
        modulus: Fraction,
        /// Explicit quotient-witness atom `q`.
        quotient_atom: Option<String>,
    },
    /// Product decomposition `x * y = low + base * high`.
    ProductDecomposition {
        /// Left factor.
        x: String,
        /// Right factor.
        y: String,
        /// Low-part atom.
        low: String,
        /// Base coefficient `B`.
        base: Fraction,
        /// High-part atom.
        high: String,
    },
    /// Inductive recurrence `next_state = F(state, driver)`.
    InductiveRecurrence {
        /// State atom `s_i`.
        state: String,
        /// Successor state atom `s_{i+1}`.
        next_state: String,
        /// Driver atom `d_i`.
        driver: String,
        /// Step map `F`.
        step: RecurrenceStep,
    },
    /// Carry/borrow bound `0 <= atom <= upper` certified by the exact
    /// complement relation `atom + residue_atom = upper` together with a
    /// supplied nonnegativity witness `0 <= residue_atom`.
    ///
    /// The witness is never inferred from syntax: the verifier refuses with
    /// [`RelationshipRefusal::NeedsNonnegativityWitness`] unless the supplied
    /// [`MachineSemantics`] carries an explicit nonnegativity witness for
    /// `residue_atom`.
    CarryBound {
        /// Bounded carry/borrow atom.
        atom: String,
        /// Upper endpoint `upper = atom + residue_atom`.
        upper: Fraction,
        /// Explicit nonnegative complement atom `residue_atom = upper - atom`.
        residue_atom: String,
    },
    /// Certified meaning-based mask inference (T11.139.18).
    ///
    /// A mask meaning is a conjunct of exact linear relations (the word row and
    /// every `word_and` row); it is certified as a composite first-class
    /// relationship, never linearised into a single form or guessed from names.
    MaskMeaning {
        /// Mask word width in bits.
        width_bits: u32,
        /// The mask word atom `w`.
        word_atom: String,
        /// The carry/boolean atom `c`.
        carry_atom: String,
        /// Direct `(2^width - 1)*c` or complement `(2^width - 1)*(1-c)`.
        polarity: MaskPolarity,
        /// Every `word_and(K, w)` row (constant `K`, AND atom).
        and_rows: Vec<MaskAndRow>,
    },
    /// Certified signed-product relationship (T11.140.3).
    ///
    /// A signed product is a composite of exact linear relations (the two
    /// signed differences, their sign masks/value relations, the four-term
    /// expansion, the sign combination and the signed-magnitude product
    /// relation); it is certified as one first-class relationship through the
    /// shared signed-product verifier, never linearised into a single form.
    SignedProduct {
        /// The shared signed-product form to certify.
        form: SignedProductForm,
    },
}

impl RelationshipCandidate {
    /// The typed class of this candidate.
    pub fn class(&self) -> RelationshipClass {
        match self {
            RelationshipCandidate::Unit { .. } => RelationshipClass::Unit,
            RelationshipCandidate::Equality { .. } => RelationshipClass::Equality,
            RelationshipCandidate::AffineConservation { .. } => {
                RelationshipClass::AffineConservation
            }
            RelationshipCandidate::Bounds { .. } => RelationshipClass::Bounds,
            RelationshipCandidate::Congruence { .. } => RelationshipClass::Congruence,
            RelationshipCandidate::ProductDecomposition { .. } => {
                RelationshipClass::ProductDecomposition
            }
            RelationshipCandidate::InductiveRecurrence { .. } => {
                RelationshipClass::InductiveRecurrence
            }
            RelationshipCandidate::CarryBound { .. } => RelationshipClass::CarryBound,
            RelationshipCandidate::MaskMeaning { .. } => RelationshipClass::MaskMeaning,
            RelationshipCandidate::SignedProduct { .. } => RelationshipClass::SignedProduct,
        }
    }

    /// Stable deterministic rendering of the candidate.
    pub fn render(&self) -> String {
        match self {
            RelationshipCandidate::Unit { atom } => match atom {
                Some(atom) => format!("{atom} = 0"),
                None => "1 = 0".to_string(),
            },
            RelationshipCandidate::Equality { left, right } => format!("{left} = {right}"),
            RelationshipCandidate::AffineConservation { x, a, y, b, c } => format!(
                "{}*{x} + {}*{y} = {}",
                render_fraction(a),
                render_fraction(b),
                render_fraction(c)
            ),
            RelationshipCandidate::Bounds { atom, lower, upper } => format!(
                "{} <= {atom} <= {}",
                render_fraction(lower),
                render_fraction(upper)
            ),
            RelationshipCandidate::Congruence {
                x,
                y,
                modulus,
                quotient_atom,
            } => match quotient_atom {
                Some(quotient) => format!(
                    "{x} = {y} (mod {}) [quotient {quotient}]",
                    render_fraction(modulus)
                ),
                None => format!(
                    "{x} = {y} (mod {}) [no quotient witness]",
                    render_fraction(modulus)
                ),
            },
            RelationshipCandidate::ProductDecomposition {
                x,
                y,
                low,
                base,
                high,
            } => format!("{x} * {y} = {low} + {}*{high}", render_fraction(base)),
            RelationshipCandidate::InductiveRecurrence {
                state,
                next_state,
                driver,
                step,
            } => match step {
                RecurrenceStep::Affine {
                    state_coefficient,
                    driver_coefficient,
                    constant,
                } => format!(
                    "{next_state} = {}*{state} + {}*{driver} + {}",
                    render_fraction(state_coefficient),
                    render_fraction(driver_coefficient),
                    render_fraction(constant)
                ),
                RecurrenceStep::Opaque { detail } => {
                    format!("{next_state} = F({state}, {driver}) [{detail}]")
                }
            },
            RelationshipCandidate::CarryBound {
                atom,
                upper,
                residue_atom,
            } => format!(
                "0 <= {atom} <= {} [residue {residue_atom}, {residue_atom} >= 0]",
                render_fraction(upper)
            ),
            RelationshipCandidate::MaskMeaning {
                width_bits,
                word_atom,
                carry_atom,
                polarity,
                and_rows,
            } => MaskMeaning::new(
                *width_bits,
                word_atom.clone(),
                carry_atom.clone(),
                *polarity,
                and_rows.clone(),
            )
            .render(),
            RelationshipCandidate::SignedProduct { form } => form.render(),
        }
    }

    /// Translate this candidate into its exact rational linear relation
    /// `lhs - rhs = 0` when that translation is faithful.
    ///
    /// Bounds, nonlinear product decompositions, opaque recurrences and
    /// congruences lacking an explicit quotient witness return a typed
    /// [`RelationshipRefusal`] rather than being silently linearised.
    pub fn linear_relation(&self) -> Result<LinearForm, RelationshipRefusal> {
        match self {
            RelationshipCandidate::Unit { atom } => match atom {
                Some(atom) => Ok(form_from_terms(
                    &[(atom.as_str(), Fraction::one())],
                    Fraction::zero(),
                )),
                None => Ok(form_from_terms(&[], Fraction::one())),
            },
            RelationshipCandidate::Equality { left, right } => Ok(form_from_terms(
                &[
                    (left.as_str(), Fraction::one()),
                    (right.as_str(), Fraction::from_i64(-1)),
                ],
                Fraction::zero(),
            )),
            RelationshipCandidate::AffineConservation { x, a, y, b, c } => Ok(form_from_terms(
                &[(x.as_str(), a.clone()), (y.as_str(), b.clone())],
                c.neg(),
            )),
            RelationshipCandidate::Bounds { atom, lower, upper } => {
                if fraction_cmp(lower, upper) == Ordering::Greater {
                    Err(RelationshipRefusal::InvalidCandidate {
                        detail: format!(
                            "bounds for `{atom}` have lower {} greater than upper {}",
                            render_fraction(lower),
                            render_fraction(upper)
                        ),
                    })
                } else {
                    Err(RelationshipRefusal::NeedsNonnegativityWitness {
                        atom: atom.clone(),
                        lower: Box::new(lower.clone()),
                        upper: Box::new(upper.clone()),
                    })
                }
            }
            RelationshipCandidate::Congruence {
                x,
                y,
                modulus,
                quotient_atom,
            } => {
                if modulus.is_zero() {
                    return Err(RelationshipRefusal::InvalidCandidate {
                        detail: format!("congruence modulus for `{x}` and `{y}` is zero"),
                    });
                }
                let Some(quotient) = quotient_atom else {
                    return Err(RelationshipRefusal::NeedsQuotientWitness {
                        x: x.clone(),
                        y: y.clone(),
                        modulus: Box::new(modulus.clone()),
                    });
                };
                if quotient.is_empty() {
                    return Err(RelationshipRefusal::InvalidCandidate {
                        detail: format!(
                            "congruence quotient-witness atom for `{x}` and `{y}` is empty"
                        ),
                    });
                }
                Ok(form_from_terms(
                    &[
                        (x.as_str(), Fraction::one()),
                        (y.as_str(), Fraction::from_i64(-1)),
                        (quotient.as_str(), modulus.neg()),
                    ],
                    Fraction::zero(),
                ))
            }
            RelationshipCandidate::ProductDecomposition { x, y, .. } => {
                Err(RelationshipRefusal::NonlinearTerm {
                    class: RelationshipClass::ProductDecomposition,
                    term: format!("{x} * {y}"),
                })
            }
            RelationshipCandidate::InductiveRecurrence {
                state,
                next_state,
                driver,
                step,
            } => match step {
                RecurrenceStep::Affine {
                    state_coefficient,
                    driver_coefficient,
                    constant,
                } => Ok(form_from_terms(
                    &[
                        (next_state.as_str(), Fraction::one()),
                        (state.as_str(), state_coefficient.neg()),
                        (driver.as_str(), driver_coefficient.neg()),
                    ],
                    constant.neg(),
                )),
                RecurrenceStep::Opaque { detail } => {
                    Err(RelationshipRefusal::UncertifiedRecurrence {
                        state: state.clone(),
                        next_state: next_state.clone(),
                        detail: detail.clone(),
                    })
                }
            },
            RelationshipCandidate::CarryBound {
                atom,
                upper,
                residue_atom,
            } => {
                if fraction_cmp(upper, &Fraction::zero()) == Ordering::Less {
                    return Err(RelationshipRefusal::InvalidCandidate {
                        detail: format!(
                            "carry bound for `{atom}` has negative upper endpoint {}",
                            render_fraction(upper)
                        ),
                    });
                }
                if residue_atom.is_empty() {
                    return Err(RelationshipRefusal::InvalidCandidate {
                        detail: format!(
                            "carry bound for `{atom}` has an empty residue witness atom"
                        ),
                    });
                }
                if residue_atom == atom {
                    return Err(RelationshipRefusal::InvalidCandidate {
                        detail: format!(
                            "carry bound for `{atom}` uses the bounded atom itself as its residue witness"
                        ),
                    });
                }
                Ok(form_from_terms(
                    &[
                        (atom.as_str(), Fraction::one()),
                        (residue_atom.as_str(), Fraction::one()),
                    ],
                    upper.neg(),
                ))
            }
            RelationshipCandidate::MaskMeaning {
                width_bits,
                and_rows,
                ..
            } => Err(RelationshipRefusal::CompositeCandidate {
                class: RelationshipClass::MaskMeaning,
                relations: 1 + and_rows.len(),
                detail: format!(
                    "mask meaning of width {width_bits} is a conjunct of {} exact linear relation(s) certified by the composite mask verifier",
                    1 + and_rows.len()
                ),
            }),
            RelationshipCandidate::SignedProduct { form } => {
                let relations = form.relations().map_err(|refusal| {
                    RelationshipRefusal::InvalidCandidate {
                        detail: format!("signed product form is invalid: {refusal}"),
                    }
                })?;
                Err(RelationshipRefusal::CompositeCandidate {
                    class: RelationshipClass::SignedProduct,
                    relations: relations.len(),
                    detail: format!(
                        "signed product form is a conjunct of {} exact linear relation(s) certified by the composite signed-product verifier",
                        relations.len()
                    ),
                })
            }
        }
    }
}

/// Why a relationship candidate was not adopted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelationshipRefusal {
    /// A bound needs an explicit supplied nonnegativity/range witness; an
    /// inequality is not silently replaced by an equation.
    NeedsNonnegativityWitness {
        /// Bounded atom.
        atom: String,
        /// Lower endpoint.
        lower: Box<Fraction>,
        /// Upper endpoint.
        upper: Box<Fraction>,
    },
    /// The candidate contains a genuinely nonlinear term that cannot enter the
    /// rational linear-equality fragment.
    NonlinearTerm {
        /// Candidate class.
        class: RelationshipClass,
        /// The nonlinear term, rendered deterministically.
        term: String,
    },
    /// A congruence was given without the explicit quotient-witness atom.
    NeedsQuotientWitness {
        /// Left-hand atom.
        x: String,
        /// Right-hand atom.
        y: String,
        /// Modulus.
        modulus: Box<Fraction>,
    },
    /// An inductive recurrence whose step map is not given as an exact affine
    /// relation cannot be certified by the linear verifier.
    UncertifiedRecurrence {
        /// State atom.
        state: String,
        /// Successor state atom.
        next_state: String,
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The supplied verifier does not support this candidate class.
    UnsupportedClass {
        /// Candidate class.
        class: RelationshipClass,
    },
    /// The candidate relation is refuted by the supplied exact facts: the
    /// facts and the candidate together derive `1 = 0`.
    FalseUnderFacts {
        /// Candidate class.
        class: RelationshipClass,
        /// Deterministic rendering of the rejected candidate.
        relation: String,
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The candidate relation is not entailed by the supplied exact facts.
    /// Adoption fails closed rather than guessing.
    NotEntailed {
        /// Candidate class.
        class: RelationshipClass,
        /// Deterministic rendering of the unverified candidate.
        relation: String,
        /// Stable diagnostic detail.
        detail: String,
    },
    /// The candidate parameters are malformed (for example a zero modulus).
    InvalidCandidate {
        /// Stable diagnostic detail.
        detail: String,
    },
    /// A relationship class denotes several exact linear relations at once and
    /// is certified by its composite verifier rather than one `LinearForm`.
    CompositeCandidate {
        /// Candidate class.
        class: RelationshipClass,
        /// Number of exact relations in the composite.
        relations: usize,
        /// Stable diagnostic detail.
        detail: String,
    },
}

impl fmt::Display for RelationshipRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelationshipRefusal::NeedsNonnegativityWitness {
                atom,
                lower,
                upper,
            } => write!(
                f,
                "bounds `{} <= {atom} <= {}` need a supplied nonnegativity/range witness",
                render_fraction(lower),
                render_fraction(upper)
            ),
            RelationshipRefusal::NonlinearTerm { class, term } => write!(
                f,
                "candidate class {class} contains nonlinear term `{term}` outside the rational linear-equality fragment"
            ),
            RelationshipRefusal::NeedsQuotientWitness { x, y, modulus } => write!(
                f,
                "congruence `{x} = {y} (mod {})` needs an explicit quotient-witness atom; modular arithmetic is not interpreted silently",
                render_fraction(modulus)
            ),
            RelationshipRefusal::UncertifiedRecurrence {
                state,
                next_state,
                detail,
            } => write!(
                f,
                "recurrence `{next_state} = F({state}, d)` is uncertified: {detail}"
            ),
            RelationshipRefusal::UnsupportedClass { class } => {
                write!(f, "supplied verifier does not support candidate class {class}")
            }
            RelationshipRefusal::FalseUnderFacts {
                class,
                relation,
                detail,
            } => write!(
                f,
                "candidate {class} `{relation}` is false under the supplied exact facts: {detail}"
            ),
            RelationshipRefusal::NotEntailed {
                class,
                relation,
                detail,
            } => write!(
                f,
                "candidate {class} `{relation}` is not entailed by the supplied exact facts: {detail}"
            ),
            RelationshipRefusal::InvalidCandidate { detail } => {
                write!(f, "invalid relationship candidate: {detail}")
            }
            RelationshipRefusal::CompositeCandidate {
                class,
                relations,
                detail,
            } => write!(
                f,
                "candidate class {class} is a composite of {relations} exact relations: {detail}"
            ),
        }
    }
}

/// Exact verification evidence for an adopted relationship.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationEvidence {
    /// Verified as an exact rational linear consequence of the supplied
    /// semantics facts:
    ///
    /// ```text
    /// relation = sum_i lambda_i * semantics_fact_i
    /// D * relation = sum_i mu_i * semantics_fact_i
    /// ```
    ExactLinearSpan {
        /// Number of supplied semantics facts.
        semantics_facts: usize,
        /// Rank of the semantics fact rows.
        rank_facts: usize,
        /// Rank after adjoining the candidate relation.
        rank_with_relation: usize,
        /// Exact rational certificate coefficients.
        lambda: Vec<Fraction>,
        /// Positive common denominator `D`.
        denominator: ExactInt,
        /// Denominator-cleared integer certificate coefficients `mu = D * lambda`.
        mu: Vec<ExactInt>,
    },
    /// Certified by an explicit caller-supplied verifier/witness.
    SuppliedExactWitness {
        /// Stable description of the supplied certification.
        detail: String,
    },
    /// A carry/borrow bound certified by the exact linear witness relation
    /// `atom + residue_atom - upper = 0` plus a supplied nonnegativity witness
    /// for `residue_atom`.  The linear part is verified by the exact rational
    /// span certificate; the inequality part is the explicit supplied witness,
    /// never inferred.
    CertifiedCarryBound(Box<CarryBoundCertificate>),
    /// A mask meaning certified by exact linear span for its word row and every
    /// `word_and` row (or its complement polarity).
    CertifiedMaskMeaning(Box<CertifiedMaskMeaning>),
    /// A signed product certified by exact linear span for every exact relation
    /// of its signed differences, expansion, sign combination and sign/magnitude
    /// product relation, with supplied nonnegativity witnesses.
    CertifiedSignedProduct(Box<CertifiedSignedProduct>),
}

/// The typed certificate produced for an adopted [`RelationshipCandidate::CarryBound`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarryBoundCertificate {
    /// Bounded carry/borrow atom.
    pub atom: String,
    /// Upper endpoint.
    pub upper: Fraction,
    /// Explicit nonnegative complement atom.
    pub residue_atom: String,
    /// The supplied nonnegativity witness that certifies the residue.
    pub witness: SuppliedNonnegativityWitness,
    /// Number of supplied semantics facts.
    pub semantics_facts: usize,
    /// Rank of the semantics fact rows.
    pub rank_facts: usize,
    /// Rank after adjoining the candidate relation.
    pub rank_with_relation: usize,
    /// Exact rational certificate coefficients.
    pub lambda: Vec<Fraction>,
    /// Positive common denominator `D`.
    pub denominator: ExactInt,
    /// Denominator-cleared integer certificate coefficients `mu = D * lambda`.
    pub mu: Vec<ExactInt>,
}

/// A caller-supplied nonnegativity witness for one atom: `lower <= atom`.
///
/// This is an explicit machine-semantics/invariant fact supplied by the caller,
/// never derived or guessed by the relationship verifier.  A carry-bound
/// candidate consumes it only when `lower >= 0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuppliedNonnegativityWitness {
    /// The atom the witness bounds from below.
    pub atom: String,
    /// The certified lower endpoint (must be `>= 0` to certify nonnegativity).
    pub lower: Fraction,
    /// Stable description of the supplied invariant/source.
    pub source: String,
}

impl SuppliedNonnegativityWitness {
    /// A supplied `0 <= atom` witness with a stable source description.
    pub fn new(atom: impl Into<String>, source: impl Into<String>) -> SuppliedNonnegativityWitness {
        SuppliedNonnegativityWitness {
            atom: atom.into(),
            lower: Fraction::zero(),
            source: source.into(),
        }
    }

    /// Replace the supplied lower endpoint (builder style).
    pub fn with_lower(mut self, lower: Fraction) -> SuppliedNonnegativityWitness {
        self.lower = lower;
        self
    }
}

/// The result of asking a [`RelationshipVerifier`] about one candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerificationOutcome {
    /// Certified against the supplied exact machine semantics.  `relation` is
    /// the exact linear consequence to add to the current fact matrix.
    Certified {
        /// Exact linear relation `lhs - rhs = 0`.
        relation: LinearForm,
        /// How the relation was verified.
        verification: VerificationEvidence,
    },
    /// Refused with a typed reason; never treated as an adopted fact.
    Refused(RelationshipRefusal),
}

/// Explicit verifier/certification interface for relationship candidates.
///
/// The built-in [`MachineSemantics`] implementation performs exact rational
/// linear verification for the linear-equality classes and congruence with a
/// quotient witness, and fails closed with typed refusals for the nonlinear
/// classes.  Callers with a genuine certification for another class may supply
/// their own implementation; it must still return a typed refusal whenever it
/// cannot certify the candidate.
pub trait RelationshipVerifier {
    /// Certify or refuse `candidate` against this verifier's exact facts.
    fn verify_candidate(
        &self,
        candidate: &RelationshipCandidate,
        budgets: &Budgets,
    ) -> Result<VerificationOutcome, ObstructionRefusal>;
}

/// Supplied exact machine semantics / invariant facts used to verify
/// relationship candidates before adoption.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MachineSemantics {
    /// Exact rational linear equations the machine semantics/invariants
    /// establish.
    pub facts: Vec<LinearForm>,
    /// Explicit supplied nonnegativity/range witnesses; these are never
    /// inferred from the linear facts.
    pub nonnegativity: Vec<SuppliedNonnegativityWitness>,
}

impl MachineSemantics {
    /// Construct a semantics context from exact linear facts.
    pub fn new(facts: Vec<LinearForm>) -> MachineSemantics {
        MachineSemantics {
            facts,
            nonnegativity: Vec::new(),
        }
    }

    /// Add one exact linear fact (builder style).
    pub fn with_fact(mut self, fact: LinearForm) -> MachineSemantics {
        self.facts.push(fact);
        self
    }

    /// Add one explicit supplied nonnegativity witness (builder style).
    pub fn with_nonnegativity(mut self, witness: SuppliedNonnegativityWitness) -> MachineSemantics {
        self.nonnegativity.push(witness);
        self
    }

    /// The supplied nonnegativity witness for `atom`, if any.
    pub fn nonnegativity_for(&self, atom: &str) -> Option<&SuppliedNonnegativityWitness> {
        self.nonnegativity
            .iter()
            .find(|witness| witness.atom == atom)
    }

    /// The supplied exact linear facts.
    pub fn facts(&self) -> &[LinearForm] {
        &self.facts
    }

    /// Generate typed relationship candidates from the admissible semantics
    /// facts (T11.118.19).
    ///
    /// Every generated candidate is faithful to a supplied semantics fact (or
    /// its negation/scaling), so it is entailed by construction and is still
    /// independently verified by [`Self::verify_candidate`] before any discovery
    /// selection.  Facts that cannot be represented faithfully by a typed
    /// candidate class are skipped rather than guessed or linearised.
    pub fn generate_candidates(&self) -> Vec<RelationshipCandidate> {
        generate_candidates_from_semantics(self)
    }

    /// Discover typed relationships using candidates generated from the
    /// admissible semantics facts (T11.118.19).  No external candidate list is
    /// required; every candidate is exact-verified against the same semantics
    /// before adoption.
    pub fn discover_from_semantics(
        &self,
        facts: &[LinearForm],
        target: &LinearForm,
        budgets: &Budgets,
    ) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
        let candidates = self.generate_candidates();
        discover_relationships_with_budgets(facts, target, &candidates, self, budgets)
    }

    /// Verify one candidate exactly against the supplied semantics facts.
    ///
    /// A linear relation `r` is adopted exactly when `r` lies in the rational
    /// span of [`MachineSemantics::facts`], in which case an exact certificate
    /// is returned.  If `r` is not in that span, the candidate is refused as
    /// [`RelationshipRefusal::FalseUnderFacts`] when the facts plus `r` derive
    /// the contradiction `1 = 0`, and as
    /// [`RelationshipRefusal::NotEntailed`] otherwise (fail closed).
    pub fn verify_candidate(
        &self,
        candidate: &RelationshipCandidate,
        budgets: &Budgets,
    ) -> Result<VerificationOutcome, ObstructionRefusal> {
        <Self as RelationshipVerifier>::verify_candidate(self, candidate, budgets)
    }
}

impl RelationshipVerifier for MachineSemantics {
    fn verify_candidate(
        &self,
        candidate: &RelationshipCandidate,
        budgets: &Budgets,
    ) -> Result<VerificationOutcome, ObstructionRefusal> {
        if let RelationshipCandidate::MaskMeaning {
            width_bits,
            word_atom,
            carry_atom,
            polarity,
            and_rows,
        } = candidate
        {
            let meaning = MaskMeaning::new(
                *width_bits,
                word_atom.clone(),
                carry_atom.clone(),
                *polarity,
                and_rows.clone(),
            );
            return match verify_mask_meaning_candidate(&meaning, self, budgets)? {
                Ok(certified) => Ok(VerificationOutcome::Certified {
                    relation: certified.value_relation.clone(),
                    verification: VerificationEvidence::CertifiedMaskMeaning(Box::new(certified)),
                }),
                Err(refusal) => Ok(VerificationOutcome::Refused(refusal)),
            };
        }
        if let RelationshipCandidate::SignedProduct { form } = candidate {
            return match verify_signed_product_candidate(form, self, budgets)? {
                Ok(certified) => Ok(VerificationOutcome::Certified {
                    relation: certified.expansion_relation.clone(),
                    verification: VerificationEvidence::CertifiedSignedProduct(Box::new(certified)),
                }),
                Err(refusal) => Ok(VerificationOutcome::Refused(refusal)),
            };
        }
        let relation = match candidate.linear_relation() {
            Ok(relation) => relation,
            Err(refusal) => return Ok(VerificationOutcome::Refused(refusal)),
        };
        let carry_bound_witness = match candidate {
            RelationshipCandidate::CarryBound {
                atom,
                upper,
                residue_atom,
            } => match self.nonnegativity_for(residue_atom) {
                Some(witness)
                    if fraction_cmp(&witness.lower, &Fraction::zero()) != Ordering::Less =>
                {
                    Some((
                        atom.clone(),
                        upper.clone(),
                        residue_atom.clone(),
                        witness.clone(),
                    ))
                }
                _ => {
                    return Ok(VerificationOutcome::Refused(
                        RelationshipRefusal::NeedsNonnegativityWitness {
                            atom: atom.clone(),
                            lower: Box::new(Fraction::zero()),
                            upper: Box::new(upper.clone()),
                        },
                    ));
                }
            },
            _ => None,
        };
        let certificate = match find_certificate_with_budgets(&self.facts, &relation, budgets) {
            Ok(certificate) => certificate,
            Err(err) => return Err(ObstructionRefusal::Budget(err)),
        };
        if certificate.in_span() {
            let Some(lambda) = certificate.rational_lambda.clone() else {
                return Ok(VerificationOutcome::Refused(
                    RelationshipRefusal::NotEntailed {
                        class: candidate.class(),
                        relation: candidate.render(),
                        detail: "exact span search returned no rational certificate".to_string(),
                    },
                ));
            };
            let Some(mu) = certificate.lambda.clone() else {
                return Ok(VerificationOutcome::Refused(
                    RelationshipRefusal::NotEntailed {
                        class: candidate.class(),
                        relation: candidate.render(),
                        detail: "exact span search returned no integer certificate".to_string(),
                    },
                ));
            };
            let verification = match carry_bound_witness {
                Some((atom, upper, residue_atom, witness)) => {
                    VerificationEvidence::CertifiedCarryBound(Box::new(CarryBoundCertificate {
                        atom,
                        upper,
                        residue_atom,
                        witness,
                        semantics_facts: self.facts.len(),
                        rank_facts: certificate.rank_facts,
                        rank_with_relation: certificate.rank_with_target,
                        lambda,
                        denominator: certificate.denominator.clone(),
                        mu,
                    }))
                }
                None => VerificationEvidence::ExactLinearSpan {
                    semantics_facts: self.facts.len(),
                    rank_facts: certificate.rank_facts,
                    rank_with_relation: certificate.rank_with_target,
                    lambda,
                    denominator: certificate.denominator.clone(),
                    mu,
                },
            };
            return Ok(VerificationOutcome::Certified {
                relation,
                verification,
            });
        }

        // Not entailed by the semantics facts.  Distinguish an exact
        // refutation (facts + candidate derive 1 = 0) from a merely unproven
        // candidate; both are refused and neither is adopted.
        let mut augmented = self.facts.clone();
        augmented.push(relation);
        let contradiction_target = LinearForm::zero().with_constant(Fraction::one());
        let contradiction =
            match find_certificate_with_budgets(&augmented, &contradiction_target, budgets) {
                Ok(certificate) => certificate,
                Err(err) => return Err(ObstructionRefusal::Budget(err)),
            };
        if contradiction.in_span() {
            Ok(VerificationOutcome::Refused(
                RelationshipRefusal::FalseUnderFacts {
                    class: candidate.class(),
                    relation: candidate.render(),
                    detail: format!(
                        "supplied semantics facts plus candidate derive 1 = 0 (refutation rank {} -> {})",
                        contradiction.rank_facts, contradiction.rank_with_target
                    ),
                },
            ))
        } else {
            Ok(VerificationOutcome::Refused(
                RelationshipRefusal::NotEntailed {
                    class: candidate.class(),
                    relation: candidate.render(),
                    detail:
                        "relation is not in the exact rational span of the supplied semantics facts"
                            .to_string(),
                },
            ))
        }
    }
}

/// A relationship adopted after exact verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdoptedRelationship {
    /// Index of the candidate in the caller-supplied candidate list.
    pub candidate_index: usize,
    /// Typed candidate class.
    pub class: RelationshipClass,
    /// The original typed candidate.
    pub candidate: RelationshipCandidate,
    /// Exact linear relation `lhs - rhs = 0` added to the current fact matrix.
    pub relation: LinearForm,
    /// Exact `r^T v` for the obstruction witness at the step this candidate was
    /// selected (`!= 0`).
    pub obstruction_dot: Fraction,
    /// How the relation was verified against the supplied machine semantics.
    pub verification: VerificationEvidence,
}

/// What happened to one candidate at one obstruction step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateOutcome {
    /// Certified and selected to advance the current obstruction.
    Adopted {
        /// Exact linear relation added.
        relation: LinearForm,
        /// Exact verification evidence.
        verification: VerificationEvidence,
    },
    /// Certified but not selected at this step (for example `r^T v == 0`, or
    /// outranked by another candidate).
    NotSelected {
        /// Exact linear relation that was certified.
        relation: LinearForm,
        /// Exact verification evidence.
        verification: VerificationEvidence,
    },
    /// Refused for a named typed reason.
    Refused(RelationshipRefusal),
}

/// The evaluation of one candidate at one obstruction step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateDecisionRecord {
    /// Index of the candidate in the caller-supplied candidate list.
    pub candidate_index: usize,
    /// Typed candidate class.
    pub class: RelationshipClass,
    /// The original typed candidate.
    pub candidate: RelationshipCandidate,
    /// Exact `r^T v` when the candidate has an exact linear relation; `None`
    /// when translation was refused (for example bounds or a nonlinear term).
    pub obstruction_dot: Option<Fraction>,
    /// Adopted / not selected / typed refusal.
    pub outcome: CandidateOutcome,
}

/// One obstruction-directed relationship discovery step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationshipDiscoveryStep {
    /// 1-based discovery step.
    pub step: usize,
    /// Exact obstruction witness at this step (before any addition).
    pub witness: ObstructionWitness,
    /// Every supplied candidate evaluated at this step, in input order.
    pub evaluations: Vec<CandidateDecisionRecord>,
    /// The selected relationship, or `None` for a terminal step where no
    /// candidate could eliminate the current obstruction.
    pub selected: Option<AdoptedRelationship>,
    /// Number of facts after adding the selected relationship (if any).
    pub facts_after: usize,
    /// Whether the selected relationship survived inclusion-minimal reduction.
    pub retained_after_minimisation: bool,
}

/// Terminal disposition of one supplied candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateStatus {
    /// Adopted and retained in the final minimal relationship set; the index
    /// identifies the entry in [`DiscoveredRelationships::relationships`].
    Adopted {
        /// Index into the final `relationships` vector.
        relationship_index: usize,
    },
    /// Adopted at a discovery step but removed by the deterministic
    /// inclusion-minimal deletion pass.
    AdoptedRemovedByMinimisation {
        /// The 1-based discovery step where it was adopted.
        step: usize,
    },
    /// Certified by the supplied semantics but never selected (for example
    /// `r^T v == 0` for the obstruction witness, or always outranked).
    NotSelected {
        /// Exact obstruction dot recorded at the first evaluation with a linear
        /// relation.
        obstruction_dot: Fraction,
    },
    /// Refused with a named typed reason; never adopted.
    Refused(RelationshipRefusal),
}

/// Terminal disposition of a candidate, indexed by its position in the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateDisposition {
    /// Index in the caller-supplied candidate list.
    pub candidate_index: usize,
    /// Typed candidate class.
    pub class: RelationshipClass,
    /// The original typed candidate.
    pub candidate: RelationshipCandidate,
    /// Exact obstruction dot at the first evaluation where a linear relation
    /// existed.
    pub first_obstruction_dot: Option<Fraction>,
    /// Terminal status.
    pub status: CandidateStatus,
}

/// The full result of typed relationship discovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredRelationships {
    /// The exact obstruction of the original facts/target.
    pub obstruction: Obstruction,
    /// The inclusion-minimal adopted relationships, in discovery order.
    pub relationships: Vec<AdoptedRelationship>,
    /// Every obstruction step, including a terminal step with no selection
    /// when the supplied candidates cannot close the obstruction.
    pub trace: Vec<RelationshipDiscoveryStep>,
    /// Terminal disposition for every supplied candidate, in input order.
    pub candidate_dispositions: Vec<CandidateDisposition>,
    /// Verified: the augmented system derives the target and removing any
    /// single relationship leaves the target out of span.
    pub is_minimal: bool,
    /// The obstruction remaining when the supplied candidates did not close
    /// the target; `None` when the target is in span.
    pub residual_obstruction: Option<Obstruction>,
}

impl DiscoveredRelationships {
    /// The adopted candidate relations in deterministic discovery order.
    pub fn relations(&self) -> impl Iterator<Item = &LinearForm> {
        self.relationships
            .iter()
            .map(|relationship| &relationship.relation)
    }

    /// Whether the retained relationships make the target derivable.
    pub fn is_closed(&self) -> bool {
        self.residual_obstruction.is_none()
    }
}

struct CandidateEvaluation {
    candidate_index: usize,
    class: RelationshipClass,
    candidate: RelationshipCandidate,
    render: String,
    dot: Option<Fraction>,
    certified: Option<(LinearForm, VerificationEvidence)>,
    refusal: Option<RelationshipRefusal>,
}

fn ranking_order(
    left: &CandidateEvaluation,
    left_dot: &Fraction,
    right: &CandidateEvaluation,
    right_dot: &Fraction,
) -> Ordering {
    // Better candidate sorts first: larger |r^T v|, then class order, then
    // deterministic candidate rendering, then input position.
    fraction_abs_cmp(right_dot, left_dot)
        .then_with(|| left.class.cmp(&right.class))
        .then_with(|| left.render.cmp(&right.render))
        .then_with(|| left.candidate_index.cmp(&right.candidate_index))
}

/// Discover typed relationships from `candidates` using an explicit verifier.
///
/// Returns `Ok(None)` when `target` is already in the span of `facts`.
/// Otherwise each step recomputes the exact obstruction witness `v`, evaluates
/// and exactly verifies every candidate, ranks certified candidates by
/// `|r^T v|` (excluding zero-effect candidates as not selected), adds the best
/// one, and stops when the target enters the span.  The selected set is then
/// reduced by the deterministic inclusion-minimal deletion pass.  Every
/// non-adopted candidate carries a named [`RelationshipRefusal`] or is recorded
/// as [`CandidateStatus::NotSelected`].
pub fn discover_relationships_with_verifier(
    facts: &[LinearForm],
    target: &LinearForm,
    candidates: &[RelationshipCandidate],
    verifier: &dyn RelationshipVerifier,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    let Some(initial_obstruction) = find_obstruction_with_budgets(facts, target, context, budgets)?
    else {
        return Ok(None);
    };

    let mut augmented_facts: Vec<LinearForm> = facts.to_vec();
    let mut adopted_relation: Vec<Option<(LinearForm, VerificationEvidence)>> =
        vec![None; candidates.len()];
    let mut ever_adopted_step: Vec<Option<usize>> = vec![None; candidates.len()];
    let mut first_dot: Vec<Option<Fraction>> = vec![None; candidates.len()];
    let mut first_refusal: Vec<Option<RelationshipRefusal>> = vec![None; candidates.len()];
    let mut trace: Vec<RelationshipDiscoveryStep> = Vec::new();
    let mut selected_entries: Vec<(usize, AdoptedRelationship)> = Vec::new();
    let mut pending_obstruction = Some(initial_obstruction.clone());
    let mut residual_obstruction: Option<Obstruction> = None;
    let mut step = 0usize;

    loop {
        let obstruction = match pending_obstruction.take() {
            Some(obstruction) => obstruction,
            None => {
                match find_obstruction_with_budgets(&augmented_facts, target, context, budgets)? {
                    Some(obstruction) => obstruction,
                    None => break,
                }
            }
        };
        step += 1;

        let mut evaluations: Vec<CandidateEvaluation> = Vec::with_capacity(candidates.len());
        for (index, candidate) in candidates.iter().enumerate() {
            let class = candidate.class();
            let render = candidate.render();
            if let Some((relation, verification)) = &adopted_relation[index] {
                let dot = obstruction.witness.dot(relation);
                evaluations.push(CandidateEvaluation {
                    candidate_index: index,
                    class,
                    candidate: candidate.clone(),
                    render,
                    dot: Some(dot),
                    certified: Some((relation.clone(), verification.clone())),
                    refusal: None,
                });
                continue;
            }
            let diagnostic_relation = candidate.linear_relation().ok();
            let diagnostic_dot = diagnostic_relation
                .as_ref()
                .map(|relation| obstruction.witness.dot(relation));
            match verifier.verify_candidate(candidate, budgets)? {
                VerificationOutcome::Certified {
                    relation,
                    verification,
                } => {
                    let dot = obstruction.witness.dot(&relation);
                    if first_dot[index].is_none() {
                        first_dot[index] = Some(dot.clone());
                    }
                    evaluations.push(CandidateEvaluation {
                        candidate_index: index,
                        class,
                        candidate: candidate.clone(),
                        render,
                        dot: Some(dot),
                        certified: Some((relation, verification)),
                        refusal: None,
                    });
                }
                VerificationOutcome::Refused(refusal) => {
                    if first_dot[index].is_none() {
                        if let Some(dot) = &diagnostic_dot {
                            first_dot[index] = Some(dot.clone());
                        }
                    }
                    if first_refusal[index].is_none() {
                        first_refusal[index] = Some(refusal.clone());
                    }
                    evaluations.push(CandidateEvaluation {
                        candidate_index: index,
                        class,
                        candidate: candidate.clone(),
                        render,
                        dot: diagnostic_dot,
                        certified: None,
                        refusal: Some(refusal),
                    });
                }
            }
        }

        let mut chosen: Option<usize> = None;
        for (position, evaluation) in evaluations.iter().enumerate() {
            if evaluation.certified.is_none()
                || ever_adopted_step[evaluation.candidate_index].is_some()
            {
                continue;
            }
            let Some(dot) = &evaluation.dot else {
                continue;
            };
            if dot.is_zero() {
                continue;
            }
            let better = match chosen {
                None => true,
                Some(best_position) => {
                    let best = &evaluations[best_position];
                    let best_dot = best.dot.as_ref().expect("certified candidate has a dot");
                    ranking_order(evaluation, dot, best, best_dot) == Ordering::Less
                }
            };
            if better {
                chosen = Some(position);
            }
        }
        let chosen_index = chosen.map(|position| evaluations[position].candidate_index);

        let mut selected_relationship: Option<AdoptedRelationship> = None;
        let mut records: Vec<CandidateDecisionRecord> = Vec::with_capacity(evaluations.len());
        for evaluation in &evaluations {
            let is_chosen = chosen_index == Some(evaluation.candidate_index);
            let outcome = if is_chosen {
                let (relation, verification) = evaluation
                    .certified
                    .clone()
                    .expect("chosen candidate is certified");
                let dot = obstruction.witness.dot(&relation);
                let adopted = AdoptedRelationship {
                    candidate_index: evaluation.candidate_index,
                    class: evaluation.class,
                    candidate: evaluation.candidate.clone(),
                    relation: relation.clone(),
                    obstruction_dot: dot,
                    verification: verification.clone(),
                };
                selected_relationship = Some(adopted);
                CandidateOutcome::Adopted {
                    relation,
                    verification,
                }
            } else if let Some((relation, verification)) = &evaluation.certified {
                CandidateOutcome::NotSelected {
                    relation: relation.clone(),
                    verification: verification.clone(),
                }
            } else {
                CandidateOutcome::Refused(
                    evaluation
                        .refusal
                        .clone()
                        .expect("non-certified evaluation carries a refusal"),
                )
            };
            records.push(CandidateDecisionRecord {
                candidate_index: evaluation.candidate_index,
                class: evaluation.class,
                candidate: evaluation.candidate.clone(),
                obstruction_dot: evaluation.dot.clone(),
                outcome,
            });
        }

        if let Some(adopted) = selected_relationship {
            let trace_index = trace.len();
            adopted_relation[adopted.candidate_index] =
                Some((adopted.relation.clone(), adopted.verification.clone()));
            ever_adopted_step[adopted.candidate_index] = Some(step);
            augmented_facts.push(adopted.relation.clone());
            let facts_after = augmented_facts.len();
            selected_entries.push((trace_index, adopted.clone()));
            trace.push(RelationshipDiscoveryStep {
                step,
                witness: obstruction.witness,
                evaluations: records,
                selected: Some(adopted),
                facts_after,
                retained_after_minimisation: true,
            });
        } else {
            trace.push(RelationshipDiscoveryStep {
                step,
                witness: obstruction.witness.clone(),
                evaluations: records,
                selected: None,
                facts_after: augmented_facts.len(),
                retained_after_minimisation: false,
            });
            residual_obstruction = Some(obstruction);
            break;
        }
    }

    // Deterministic inclusion-minimal deletion pass.
    let mut kept = selected_entries;
    let mut index = 0usize;
    while index < kept.len() {
        let mut trial: Vec<LinearForm> = facts.to_vec();
        for (other, (_, relationship)) in kept.iter().enumerate() {
            if other != index {
                trial.push(relationship.relation.clone());
            }
        }
        if target_in_linear_span(&trial, target, budgets)? {
            kept.remove(index);
        } else {
            index += 1;
        }
    }

    let relationships: Vec<AdoptedRelationship> = kept
        .iter()
        .map(|(_, relationship)| relationship.clone())
        .collect();
    let retained_trace_indices: BTreeSet<usize> = kept.iter().map(|(index, _)| *index).collect();
    for (trace_index, step_record) in trace.iter_mut().enumerate() {
        step_record.retained_after_minimisation = retained_trace_indices.contains(&trace_index);
    }

    // Verify minimality from scratch.
    let mut augmented: Vec<LinearForm> = facts.to_vec();
    augmented.extend(relationships.iter().map(|r| r.relation.clone()));
    let augmented_in_span = target_in_linear_span(&augmented, target, budgets)?;
    let mut is_minimal = augmented_in_span;
    if is_minimal {
        for removal in 0..relationships.len() {
            let mut without: Vec<LinearForm> = facts.to_vec();
            for (other, relationship) in relationships.iter().enumerate() {
                if other != removal {
                    without.push(relationship.relation.clone());
                }
            }
            if target_in_linear_span(&without, target, budgets)? {
                is_minimal = false;
                break;
            }
        }
    }

    let mut final_indices: BTreeMap<usize, usize> = BTreeMap::new();
    for (relationship_index, relationship) in relationships.iter().enumerate() {
        final_indices
            .entry(relationship.candidate_index)
            .or_insert(relationship_index);
    }
    let mut candidate_dispositions = Vec::with_capacity(candidates.len());
    for (candidate_index, candidate) in candidates.iter().enumerate() {
        let status = if let Some(&relationship_index) = final_indices.get(&candidate_index) {
            CandidateStatus::Adopted { relationship_index }
        } else if let Some(step) = ever_adopted_step[candidate_index] {
            CandidateStatus::AdoptedRemovedByMinimisation { step }
        } else if let Some(refusal) = first_refusal[candidate_index].clone() {
            CandidateStatus::Refused(refusal)
        } else {
            CandidateStatus::NotSelected {
                obstruction_dot: first_dot[candidate_index].clone().unwrap_or_default(),
            }
        };
        candidate_dispositions.push(CandidateDisposition {
            candidate_index,
            class: candidate.class(),
            candidate: candidate.clone(),
            first_obstruction_dot: first_dot[candidate_index].clone(),
            status,
        });
    }

    Ok(Some(DiscoveredRelationships {
        obstruction: initial_obstruction,
        relationships,
        trace,
        candidate_dispositions,
        is_minimal,
        residual_obstruction,
    }))
}

/// Generate typed relationship candidates from the admissible exact linear
/// semantics facts (T11.118.19).
///
/// The generator is structural and faithful: each candidate's
/// [`RelationshipCandidate::linear_relation`] is exactly the source fact (or a
/// nonzero rational multiple of it), so the candidate is entailed by the
/// admissible semantics.  The classes generated are:
///
/// * one-atom zero fact -> `Unit { atom }`;
/// * two-atom fact -> `Equality` (when `x - y = 0`), `CarryBound` (when
///   `atom + residue = upper >= 0` and the semantics supplies an explicit
///   nonnegative witness for the residue), or `AffineConservation`;
/// * three-atom `x - y - m*q = 0` fact -> `Congruence` with explicit quotient
///   witness `q` (with a positive modulus when the orientation/negation admits
///   one).
///
/// A fact outside those faithful shapes is skipped; nothing is guessed,
/// approximated or silently linearised.  Duplicate candidates are removed while
/// preserving first-seen deterministic order.
pub fn generate_candidates_from_semantics(
    semantics: &MachineSemantics,
) -> Vec<RelationshipCandidate> {
    let mut out: Vec<RelationshipCandidate> = Vec::new();
    let mut push_unique = |candidate: RelationshipCandidate| {
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    };
    for fact in &semantics.facts {
        let mut terms: Vec<(String, Fraction)> = fact
            .atoms()
            .map(|atom| (atom.clone(), fact.coefficient(atom)))
            .filter(|(_, coeff)| !coeff.is_zero())
            .collect();
        terms.sort_by(|left, right| left.0.cmp(&right.0));
        let constant = fact.constant().clone();
        match terms.as_slice() {
            [(atom, _)] if constant.is_zero() => {
                push_unique(RelationshipCandidate::Unit {
                    atom: Some(atom.clone()),
                });
            }
            [(left, left_coeff), (right, right_coeff)] => {
                let one = Fraction::one();
                let neg_one = Fraction::from_i64(-1);
                let is_one = |value: &Fraction| fraction_cmp(value, &one) == Ordering::Equal;
                let is_neg_one =
                    |value: &Fraction| fraction_cmp(value, &neg_one) == Ordering::Equal;
                if constant.is_zero() && is_one(left_coeff) && is_neg_one(right_coeff) {
                    push_unique(RelationshipCandidate::Equality {
                        left: left.clone(),
                        right: right.clone(),
                    });
                } else if constant.is_zero() && is_neg_one(left_coeff) && is_one(right_coeff) {
                    push_unique(RelationshipCandidate::Equality {
                        left: right.clone(),
                        right: left.clone(),
                    });
                } else {
                    // CarryBound: atom + residue = upper with upper >= 0 and an
                    // explicit supplied nonnegativity witness for the residue.
                    let mut emitted_carry = false;
                    if is_one(left_coeff) && is_one(right_coeff) {
                        let upper = constant.neg();
                        if fraction_cmp(&upper, &Fraction::zero()) != Ordering::Less {
                            for (atom, residue) in [(left, right), (right, left)] {
                                if let Some(witness) = semantics.nonnegativity_for(residue) {
                                    if fraction_cmp(&witness.lower, &Fraction::zero())
                                        != Ordering::Less
                                    {
                                        push_unique(RelationshipCandidate::CarryBound {
                                            atom: atom.clone(),
                                            upper: upper.clone(),
                                            residue_atom: residue.clone(),
                                        });
                                        emitted_carry = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if !emitted_carry {
                        push_unique(RelationshipCandidate::AffineConservation {
                            x: left.clone(),
                            a: left_coeff.clone(),
                            y: right.clone(),
                            b: right_coeff.clone(),
                            c: constant.neg(),
                        });
                    }
                }
            }
            [(a, ca), (b, cb), (q, cq)] if constant.is_zero() => {
                let one = Fraction::one();
                let neg_one = Fraction::from_i64(-1);
                let is_one = |value: &Fraction| fraction_cmp(value, &one) == Ordering::Equal;
                let is_neg_one =
                    |value: &Fraction| fraction_cmp(value, &neg_one) == Ordering::Equal;
                let ordered = [(a, ca), (b, cb), (q, cq)];
                let mut emitted = false;
                for sign in [Fraction::one(), neg_one.clone()] {
                    for (x_idx, (x, x_coeff)) in ordered.iter().enumerate() {
                        if fraction_cmp(&x_coeff.mul(&sign), &one) != Ordering::Equal {
                            continue;
                        }
                        for (y_idx, (y, y_coeff)) in ordered.iter().enumerate() {
                            if x_idx == y_idx
                                || fraction_cmp(&y_coeff.mul(&sign), &neg_one) != Ordering::Equal
                            {
                                continue;
                            }
                            let q_idx = 3 - x_idx - y_idx;
                            let (quotient, q_coeff) = &ordered[q_idx];
                            let modulus = q_coeff.mul(&sign).neg();
                            if modulus.is_zero() {
                                continue;
                            }
                            // Prefer a positive modulus when both orientations exist.
                            if fraction_cmp(&modulus, &Fraction::zero()) == Ordering::Less {
                                continue;
                            }
                            push_unique(RelationshipCandidate::Congruence {
                                x: x.to_string(),
                                y: y.to_string(),
                                modulus,
                                quotient_atom: Some(quotient.to_string()),
                            });
                            emitted = true;
                            break;
                        }
                        if emitted {
                            break;
                        }
                    }
                    if emitted {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Discover typed relationships using candidates generated from the supplied
/// admissible semantics (T11.118.19).
pub fn discover_relationships_from_semantics(
    facts: &[LinearForm],
    target: &LinearForm,
    semantics: &MachineSemantics,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    let candidates = generate_candidates_from_semantics(semantics);
    discover_relationships_with_candidates(facts, target, &candidates, semantics, context, budgets)
}

/// Discover typed relationships from `candidates` using supplied exact machine
/// semantics, with explicit obstruction context and budgets.
pub fn discover_relationships_with_candidates(
    facts: &[LinearForm],
    target: &LinearForm,
    candidates: &[RelationshipCandidate],
    semantics: &MachineSemantics,
    context: &ObstructionContext,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    discover_relationships_with_verifier(
        facts,
        target,
        candidates,
        semantics as &dyn RelationshipVerifier,
        context,
        budgets,
    )
}

/// Discover typed relationships from `candidates` using supplied exact machine
/// semantics and explicit budgets (default obstruction context).
pub fn discover_relationships_from_semantics_with_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    semantics: &MachineSemantics,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    discover_relationships_from_semantics(
        facts,
        target,
        semantics,
        &ObstructionContext::default(),
        budgets,
    )
}

pub fn discover_relationships_with_budgets(
    facts: &[LinearForm],
    target: &LinearForm,
    candidates: &[RelationshipCandidate],
    semantics: &MachineSemantics,
    budgets: &Budgets,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    discover_relationships_with_candidates(
        facts,
        target,
        candidates,
        semantics,
        &ObstructionContext::default(),
        budgets,
    )
}

/// Discover typed relationships from `candidates` using supplied exact machine
/// semantics, default obstruction context and default budgets.
pub fn discover_relationships(
    facts: &[LinearForm],
    target: &LinearForm,
    candidates: &[RelationshipCandidate],
    semantics: &MachineSemantics,
) -> Result<Option<DiscoveredRelationships>, ObstructionRefusal> {
    discover_relationships_with_candidates(
        facts,
        target,
        candidates,
        semantics,
        &ObstructionContext::default(),
        &Budgets::default(),
    )
}

fn target_in_linear_span(
    facts: &[LinearForm],
    target: &LinearForm,
    budgets: &Budgets,
) -> Result<bool, ObstructionRefusal> {
    match find_certificate_with_budgets(facts, target, budgets) {
        Ok(certificate) => Ok(certificate.in_span()),
        Err(err) => Err(ObstructionRefusal::Budget(err)),
    }
}

fn form_from_terms(terms: &[(&str, Fraction)], constant: Fraction) -> LinearForm {
    let mut combined: BTreeMap<String, Fraction> = BTreeMap::new();
    for (atom, coefficient) in terms {
        if coefficient.is_zero() {
            continue;
        }
        let entry = combined.entry((*atom).to_string()).or_default();
        *entry = entry.add(coefficient);
    }
    let mut form = LinearForm::zero();
    for (atom, coefficient) in combined {
        if !coefficient.is_zero() {
            form.atom(&atom, coefficient);
        }
    }
    if !constant.is_zero() {
        form = form.with_constant(constant);
    }
    form
}

fn render_fraction(value: &Fraction) -> String {
    if value.denominator().is_one() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

fn fraction_cmp(left: &Fraction, right: &Fraction) -> Ordering {
    left.numerator()
        .mul(right.denominator())
        .cmp(&right.numerator().mul(left.denominator()))
}

fn fraction_abs_cmp(left: &Fraction, right: &Fraction) -> Ordering {
    left.numerator()
        .abs()
        .mul(right.denominator())
        .cmp(&right.numerator().abs().mul(left.denominator()))
}
