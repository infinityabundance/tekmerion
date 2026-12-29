//! Shared certified arithmetic normal forms (T11.139.18).
//!
//! This module is the single mathematical intelligence that lifts family
//! specific arithmetic semantics into a common, exactly certified normal-form
//! vocabulary.  It reuses the existing [`MachineSemantics`] fact system and the
//! exact [`find_certificate_with_budgets`] rational linear-span certificate
//! finder; it adds no parallel solver and no soundness shortcut.
//!
//! Four shared normal forms are represented once:
//!
//! * [`QuotientApproximation`] — `dividend = quotient * modulus + residual`,
//!   optionally with the radix/pseudo-Mersenne decomposition
//!   `modulus = radix - delta`, `dividend = high * radix + low`,
//!   `quotient = high + adjustment`, `residual = low + high*delta -
//!   adjustment*modulus`;
//! * [`ResidualBound`] — `lower <= residual <= upper` with an allowed
//!   [`CorrectionClass`], certified by exact linear relations plus explicit
//!   supplied nonnegativity witnesses for the complement atoms (never inferred
//!   from syntax or simulation);
//! * [`ModularCongruenceForm`] — `lhs = rhs (mod modulus)` modulo a word base
//!   `2^width` or an exact modulus, lowered through the existing
//!   [`RelationshipCandidate::Congruence`] verifier;
//! * [`ConditionalCorrectionForm`] — a guarded modulus correction
//!   `raw = corrected + modulus * correction` (or the additive orientation)
//!   whose guard domain is itself a certified [`ResidualBound`] and whose mask
//!   (when present) is a certified [`MaskMeaning`].
//!
//! In addition, [`MaskMeaning`] makes the meaning-based mask inference
//! first-class: `word = (2^width - 1) * carry` (direct) or
//! `word = (2^width - 1) * (1 - carry)` (complement), and
//! `and_atom = constant * carry` (or `constant * (1 - carry)`), each relation
//! certified by the same exact linear-span machinery.  It is usable both
//! directly through [`certify_mask_meaning`] and as the first-class
//! `RelationshipCandidate::MaskMeaning` relationship handled by
//! [`MachineSemantics::verify_candidate`].
//!
//! Family-specific front ends preserve the existing extraction paths:
//! [`recover_montgomery_normal_forms`] consumes the shared
//! [`MontConstruction`](super::mont_calculus::MontConstruction) produced by the
//! Montgomery calculus / product-lattice adapter,
//! [`recover_cmul_normal_forms`] consumes decoded constant-multiply roles and
//! derives the pseudo-Mersenne decomposition, and
//! [`recover_modular_reduction_forms_from_barrett`] consumes the existing exact
//! [`BarrettCertificate`](crate::tools::quotient_calculus::BarrettCertificate).
//! All three return the same [`RecoveredNormalForms`] representation and call
//! the one core verifier [`certify_normal_form`].
//!
//! Nothing here names a task id, benchmark target, modulus literal or machine
//! register.  The modulus and atom roles enter as arguments recovered by the
//! caller from the goal or semantics; reconstruction is bounded by
//! [`NormalFormBudget`] and fails closed with a typed [`NormalFormRefusal`].
//! Concrete simulation is never a premise of a certificate.

use std::cmp::Ordering;
use std::fmt;

use super::exact_int::ExactInt;
use super::linear_certificate::{
    find_certificate_with_budgets, Budgets, Fraction, LinearForm, ObstructionRefusal,
};
use super::relationship_discovery::{
    MachineSemantics, RelationshipCandidate, RelationshipClass, RelationshipRefusal,
    SuppliedNonnegativityWitness, VerificationEvidence, VerificationOutcome,
};
use super::signed_product::{
    CertifiedConditionalNegation, CertifiedKaratsubaReconstruction, CertifiedSignedDifference,
    CertifiedSignedProduct, ConditionalNegationForm, KaratsubaReconstructionForm,
    SignedDifferenceForm, SignedProductForm,
};

pub const TASK: &str = "T11.139.18";
pub const NORMAL_FORM_SCHEMA: &str = "tekmerion.shared-arithmetic-normal-forms/1";

/// Hard ceiling on a normal-form arithmetic width (bits).
pub const MAX_NORMAL_FORM_WIDTH_BITS: u32 = 4096;
/// Default width ceiling in [`NormalFormBudget`].
pub const DEFAULT_NORMAL_FORM_WIDTH_BITS: u32 = 1024;
/// Hard ceiling on the number of relations a single certified form may carry.
pub const MAX_NORMAL_FORM_RELATIONS: usize = 64;
/// Default relation ceiling in [`NormalFormBudget`].
pub const DEFAULT_NORMAL_FORM_RELATIONS: usize = 32;
/// Hard ceiling on the number of `word_and` rows in one mask meaning.
pub const MAX_MASK_AND_ROWS: usize = 64;
/// Hard ceiling on a correction-step allowance (`max_steps`).
pub const MAX_CORRECTION_STEPS: u32 = 64;

// ---------------------------------------------------------------------------
// Shared refusals
// ---------------------------------------------------------------------------

/// Why an exact normal-form relation could not be certified against the
/// supplied [`MachineSemantics`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationRefusalReason {
    /// The relation is not in the exact rational span of the supplied facts.
    NotEntailed { detail: String },
    /// The supplied facts plus the relation derive `1 = 0`.
    FalseUnderFacts { detail: String },
    /// The exact certificate search stopped on a budget.
    Budget(ObstructionRefusal),
    /// The span search returned no rational/integer certificate.
    MissingCertificate { detail: String },
}

impl fmt::Display for RelationRefusalReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelationRefusalReason::NotEntailed { detail } => {
                write!(f, "not entailed by the supplied exact facts: {detail}")
            }
            RelationRefusalReason::FalseUnderFacts { detail } => {
                write!(f, "false under the supplied exact facts: {detail}")
            }
            RelationRefusalReason::Budget(err) => write!(f, "budget stop: {err}"),
            RelationRefusalReason::MissingCertificate { detail } => {
                write!(f, "missing exact certificate: {detail}")
            }
        }
    }
}

/// Typed fail-closed refusal from the shared normal-form layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalFormRefusal {
    /// The supplied [`NormalFormBudget`] is malformed or above a hard ceiling.
    InvalidBudget { detail: String },
    /// A width is zero or exceeds the budget/ceiling.
    WidthOutOfRange { width: u32, maximum: u32 },
    /// A modulus must be strictly positive.
    ModulusNotPositive { modulus: ExactInt },
    /// Reconstruction would need more relations than the budget allows.
    StepBudgetExceeded { limit: usize, needed: usize },
    /// A required role atom is empty or malformed.
    EmptyAtom { role: &'static str },
    /// A role atom is not valid for its position (for example duplicated).
    InvalidAtomRole { role: &'static str, detail: String },
    /// A mask meaning carries more `word_and` rows than the hard ceiling.
    MaskRowLimitExceeded { rows: usize, limit: usize },
    /// A mask constant is outside `[0, 2^width)`.
    MaskConstantOutOfRange { constant: ExactInt, width: u32 },
    /// An exact linear relation failed certification.
    RelationNotCertified {
        form: &'static str,
        relation: String,
        reason: RelationRefusalReason,
    },
    /// A needed supplied nonnegativity witness is absent or has a negative
    /// lower endpoint.
    MissingNonnegativityWitness { atom: String, role: &'static str },
    /// An explicit bound witness atom could not be supplied or recovered from
    /// the semantics facts.
    MissingBoundWitness {
        role: &'static str,
        atom: String,
        bound: ExactInt,
    },
    /// A residual bound has `lower > upper`.
    BoundOrderInvalid { lower: ExactInt, upper: ExactInt },
    /// The modulus has no bounded pseudo-Mersenne radix representation.
    PseudoMersenneNotRepresentable { modulus: ExactInt, detail: String },
    /// A claimed pseudo-Mersenne decomposition is internally inconsistent.
    PseudoMersenneDeltaOutOfRange {
        modulus: ExactInt,
        radix: ExactInt,
        delta: ExactInt,
    },
    /// The declared correction class, direction and guard bound disagree.
    CorrectionClassMismatch { detail: String },
    /// A mask/guard binding could not be certified or is structurally wrong.
    MaskCarryMismatch { detail: String },
    /// A family front end did not receive all roles needed for a form.
    MissingNormalForm {
        family: &'static str,
        kind: &'static str,
        detail: String,
    },
    /// An existing exact source certificate refused.
    SourceCertificateRefused {
        source: &'static str,
        detail: String,
    },
    /// A supplied nonnegativity witness has a negative lower endpoint.
    NegativeNonnegativityWitness {
        atom: String,
        role: &'static str,
        lower: ExactInt,
    },
    /// Composed signed subforms disagree on their arithmetic width.
    SignedFormWidthMismatch {
        role: &'static str,
        expected: u32,
        actual: u32,
    },
    /// A signed-form constant is not the exact value derived from the form.
    MalformedSignedConstant {
        role: &'static str,
        expected: ExactInt,
        actual: ExactInt,
    },
    /// A declared signed monomial role does not match its operand pair.
    MonomialMismatch { role: &'static str, detail: String },
    /// Exact monomial normalization exceeded its deterministic term ceiling.
    MonomialBudgetExceeded { terms: usize, limit: usize },
    /// Composed signed-product roles disagree structurally.
    SignedFormMismatch { detail: String },
}

impl fmt::Display for NormalFormRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NormalFormRefusal::InvalidBudget { detail } => {
                write!(f, "invalid normal-form budget: {detail}")
            }
            NormalFormRefusal::WidthOutOfRange { width, maximum } => {
                write!(f, "width {width} is outside 1..={maximum}")
            }
            NormalFormRefusal::ModulusNotPositive { modulus } => {
                write!(f, "modulus {modulus} is not strictly positive")
            }
            NormalFormRefusal::StepBudgetExceeded { limit, needed } => write!(
                f,
                "normal form needs {needed} relation(s), exceeding the budget of {limit}"
            ),
            NormalFormRefusal::EmptyAtom { role } => {
                write!(f, "required role `{role}` has an empty atom")
            }
            NormalFormRefusal::InvalidAtomRole { role, detail } => {
                write!(f, "invalid atom for role `{role}`: {detail}")
            }
            NormalFormRefusal::MaskRowLimitExceeded { rows, limit } => {
                write!(f, "mask meaning has {rows} word_and rows, exceeding {limit}")
            }
            NormalFormRefusal::MaskConstantOutOfRange { constant, width } => {
                write!(f, "mask constant {constant} is outside [0, 2^{width})")
            }
            NormalFormRefusal::RelationNotCertified {
                form,
                relation,
                reason,
            } => write!(f, "{form} relation `{relation}` was not certified: {reason}"),
            NormalFormRefusal::MissingNonnegativityWitness { atom, role } => write!(
                f,
                "role `{role}` needs a supplied nonnegativity witness for `{atom}`"
            ),
            NormalFormRefusal::MissingBoundWitness {
                role,
                atom,
                bound,
            } => write!(
                f,
                "bound role `{role}` for `{atom}` needs an explicit witness for bound {bound}"
            ),
            NormalFormRefusal::BoundOrderInvalid { lower, upper } => {
                write!(f, "residual bound lower {lower} exceeds upper {upper}")
            }
            NormalFormRefusal::PseudoMersenneNotRepresentable { modulus, detail } => {
                write!(f, "modulus {modulus} is not pseudo-Mersenne: {detail}")
            }
            NormalFormRefusal::PseudoMersenneDeltaOutOfRange {
                modulus,
                radix,
                delta,
            } => write!(
                f,
                "pseudo-Mersenne decomposition inconsistent: modulus={modulus} radix={radix} delta={delta}"
            ),
            NormalFormRefusal::CorrectionClassMismatch { detail } => {
                write!(f, "correction class mismatch: {detail}")
            }
            NormalFormRefusal::MaskCarryMismatch { detail } => {
                write!(f, "mask/carry binding mismatch: {detail}")
            }
            NormalFormRefusal::MissingNormalForm {
                family,
                kind,
                detail,
            } => write!(f, "family `{family}` has no {kind} normal form: {detail}"),
            NormalFormRefusal::SourceCertificateRefused { source, detail } => {
                write!(f, "source certificate `{source}` refused: {detail}")
            }
            NormalFormRefusal::NegativeNonnegativityWitness { atom, role, lower } => write!(
                f,
                "role `{role}` has a negative nonnegativity witness for `{atom}`: lower={lower}"
            ),
            NormalFormRefusal::SignedFormWidthMismatch {
                role,
                expected,
                actual,
            } => write!(
                f,
                "signed form `{role}` width {actual} disagrees with expected width {expected}"
            ),
            NormalFormRefusal::MalformedSignedConstant {
                role,
                expected,
                actual,
            } => write!(
                f,
                "signed form constant `{role}` is malformed: expected {expected}, got {actual}"
            ),
            NormalFormRefusal::MonomialMismatch { role, detail } => {
                write!(f, "signed monomial `{role}` mismatch: {detail}")
            }
            NormalFormRefusal::MonomialBudgetExceeded { terms, limit } => write!(
                f,
                "signed monomial normalization has {terms} terms, exceeding {limit}"
            ),
            NormalFormRefusal::SignedFormMismatch { detail } => {
                write!(f, "signed form mismatch: {detail}")
            }
        }
    }
}

impl std::error::Error for NormalFormRefusal {}

// ---------------------------------------------------------------------------
// Budget
// ---------------------------------------------------------------------------

/// Deterministic reconstruction bounds for the shared normal-form layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalFormBudget {
    /// Maximum arithmetic width in bits (default 1024, hard ceiling 4096).
    pub max_width_bits: u32,
    /// Maximum exact linear relations per normal form (default 32, ceiling 64).
    pub max_relations_per_form: usize,
    /// Maximum distinct atoms handed to the exact span solver.
    pub max_atoms: u64,
    /// Maximum facts/rows handed to the exact span solver.
    pub max_rows: u64,
    /// Maximum intermediate coefficient bit-length.
    pub max_coefficient_bits: u64,
    /// Maximum elimination update steps.
    pub max_eliminations: u64,
    /// Maximum sparse fill-in entries.
    pub max_fill_in: u64,
}

impl Default for NormalFormBudget {
    fn default() -> Self {
        let linear = Budgets::default();
        NormalFormBudget {
            max_width_bits: DEFAULT_NORMAL_FORM_WIDTH_BITS,
            max_relations_per_form: DEFAULT_NORMAL_FORM_RELATIONS,
            max_atoms: linear.max_atoms,
            max_rows: linear.max_rows,
            max_coefficient_bits: linear.max_coefficient_bits,
            max_eliminations: linear.max_eliminations,
            max_fill_in: linear.max_fill_in,
        }
    }
}

impl NormalFormBudget {
    /// Construct a budget from an existing exact [`Budgets`] record, keeping the
    /// default width/relation ceilings.
    pub fn from_linear_budgets(budgets: &Budgets) -> NormalFormBudget {
        NormalFormBudget {
            max_width_bits: DEFAULT_NORMAL_FORM_WIDTH_BITS,
            max_relations_per_form: DEFAULT_NORMAL_FORM_RELATIONS,
            max_atoms: budgets.max_atoms,
            max_rows: budgets.max_rows,
            max_coefficient_bits: budgets.max_coefficient_bits,
            max_eliminations: budgets.max_eliminations,
            max_fill_in: budgets.max_fill_in,
        }
    }

    /// The exact linear-span budgets carried by this record.
    pub fn linear_budgets(&self) -> Budgets {
        Budgets {
            max_atoms: self.max_atoms,
            max_rows: self.max_rows,
            max_coefficient_bits: self.max_coefficient_bits,
            max_eliminations: self.max_eliminations,
            max_fill_in: self.max_fill_in,
        }
    }

    /// Validate the budget against the hard ceilings.
    pub fn validate(&self) -> Result<(), NormalFormRefusal> {
        if self.max_width_bits == 0 || self.max_width_bits > MAX_NORMAL_FORM_WIDTH_BITS {
            return Err(NormalFormRefusal::InvalidBudget {
                detail: format!(
                    "max_width_bits {} is outside 1..={MAX_NORMAL_FORM_WIDTH_BITS}",
                    self.max_width_bits
                ),
            });
        }
        if self.max_relations_per_form == 0
            || self.max_relations_per_form > MAX_NORMAL_FORM_RELATIONS
        {
            return Err(NormalFormRefusal::InvalidBudget {
                detail: format!(
                    "max_relations_per_form {} is outside 1..={MAX_NORMAL_FORM_RELATIONS}",
                    self.max_relations_per_form
                ),
            });
        }
        if self.max_atoms == 0
            || self.max_rows == 0
            || self.max_coefficient_bits == 0
            || self.max_eliminations == 0
            || self.max_fill_in == 0
        {
            return Err(NormalFormRefusal::InvalidBudget {
                detail: "linear certificate budgets must be nonzero".to_string(),
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Exact relation helpers (the single certifier)
// ---------------------------------------------------------------------------

fn ratio_i64(value: i64) -> Fraction {
    Fraction::from_i64(value)
}

fn ratio_exact(value: &ExactInt) -> Fraction {
    Fraction::from_exact_int(value.clone())
}

fn linear_form(terms: &[(&str, Fraction)], constant: Fraction) -> LinearForm {
    let mut form = LinearForm::zero();
    for (atom, coefficient) in terms {
        form.atom(atom, coefficient.clone());
    }
    if !constant.is_zero() {
        form = form.with_constant(constant);
    }
    form
}

fn render_fraction(value: &Fraction) -> String {
    if value.is_integer() {
        format!("{}", value.numerator())
    } else {
        format!("{}/{}", value.numerator(), value.denominator())
    }
}

fn render_relation(relation: &LinearForm) -> String {
    let mut parts: Vec<String> = Vec::new();
    for atom in relation.atoms() {
        let coefficient = relation.coefficient(atom);
        if coefficient.is_zero() {
            continue;
        }
        parts.push(format!("{}*{atom}", render_fraction(&coefficient)));
    }
    if !relation.constant().is_zero() {
        parts.push(format!("const={}", render_fraction(relation.constant())));
    }
    if parts.is_empty() {
        "0".to_string()
    } else {
        parts.join("+")
    }
}

fn check_relation_budget(
    needed: usize,
    budget: &NormalFormBudget,
) -> Result<(), NormalFormRefusal> {
    if needed > budget.max_relations_per_form {
        Err(NormalFormRefusal::StepBudgetExceeded {
            limit: budget.max_relations_per_form,
            needed,
        })
    } else {
        Ok(())
    }
}

fn validate_width(
    width: u32,
    budget: &NormalFormBudget,
) -> Result<(), NormalFormRefusal> {
    if width == 0 || width > budget.max_width_bits {
        Err(NormalFormRefusal::WidthOutOfRange {
            width,
            maximum: budget.max_width_bits,
        })
    } else {
        Ok(())
    }
}

fn validate_modulus(modulus: &ExactInt) -> Result<(), NormalFormRefusal> {
    if modulus.sign() <= 0 {
        Err(NormalFormRefusal::ModulusNotPositive {
            modulus: modulus.clone(),
        })
    } else {
        Ok(())
    }
}

fn require_atom(role: &'static str, atom: &str) -> Result<(), NormalFormRefusal> {
    if atom.trim().is_empty() {
        Err(NormalFormRefusal::EmptyAtom { role })
    } else {
        Ok(())
    }
}

fn require_distinct(
    role: &'static str,
    atom: &str,
    others: &[(&'static str, &str)],
) -> Result<(), NormalFormRefusal> {
    for (other_role, other_atom) in others {
        if atom == *other_atom {
            return Err(NormalFormRefusal::InvalidAtomRole {
                role,
                detail: format!("atom `{atom}` duplicates role `{other_role}`"),
            });
        }
    }
    Ok(())
}

fn nonnegative_witness(
    semantics: &MachineSemantics,
    atom: &str,
    role: &'static str,
) -> Result<SuppliedNonnegativityWitness, NormalFormRefusal> {
    match semantics.nonnegativity_for(atom) {
        Some(witness) if !witness.lower.numerator().is_negative() => Ok(witness.clone()),
        _ => Err(NormalFormRefusal::MissingNonnegativityWitness {
            atom: atom.to_string(),
            role,
        }),
    }
}

/// The single exact linear-relation certifier.  It calls the existing exact
/// rational span solver and returns an [`VerificationEvidence::ExactLinearSpan`]
/// certificate; when the relation is not entailed it distinguishes an exact
/// refutation from a merely unproven relation, and a budget stop is returned
/// separately.  No simulation or concrete assignment participates.
pub fn certify_relation(
    semantics: &MachineSemantics,
    relation: &LinearForm,
    budgets: &Budgets,
) -> Result<VerificationEvidence, NormalFormRefusal> {
    let certificate =
        find_certificate_with_budgets(&semantics.facts, relation, budgets).map_err(|err| {
            NormalFormRefusal::RelationNotCertified {
                form: "relation",
                relation: render_relation(relation),
                reason: RelationRefusalReason::Budget(ObstructionRefusal::Budget(err)),
            }
        })?;
    if certificate.in_span() {
        let lambda = certificate.rational_lambda.clone().ok_or_else(|| {
            NormalFormRefusal::RelationNotCertified {
                form: "relation",
                relation: render_relation(relation),
                reason: RelationRefusalReason::MissingCertificate {
                    detail: "exact span search returned no rational certificate".to_string(),
                },
            }
        })?;
        let mu =
            certificate
                .lambda
                .clone()
                .ok_or_else(|| NormalFormRefusal::RelationNotCertified {
                    form: "relation",
                    relation: render_relation(relation),
                    reason: RelationRefusalReason::MissingCertificate {
                        detail: "exact span search returned no integer certificate".to_string(),
                    },
                })?;
        return Ok(VerificationEvidence::ExactLinearSpan {
            semantics_facts: semantics.facts.len(),
            rank_facts: certificate.rank_facts,
            rank_with_relation: certificate.rank_with_target,
            lambda,
            denominator: certificate.denominator.clone(),
            mu,
        });
    }
    let mut augmented = semantics.facts.clone();
    augmented.push(relation.clone());
    let contradiction_target = LinearForm::zero().with_constant(Fraction::one());
    let contradiction = find_certificate_with_budgets(&augmented, &contradiction_target, budgets)
        .map_err(|err| NormalFormRefusal::RelationNotCertified {
        form: "relation",
        relation: render_relation(relation),
        reason: RelationRefusalReason::Budget(ObstructionRefusal::Budget(err)),
    })?;
    if contradiction.in_span() {
        Err(NormalFormRefusal::RelationNotCertified {
            form: "relation",
            relation: render_relation(relation),
            reason: RelationRefusalReason::FalseUnderFacts {
                detail: format!(
                    "supplied facts plus the relation derive 1 = 0 (rank {} -> {})",
                    contradiction.rank_facts, contradiction.rank_with_target
                ),
            },
        })
    } else {
        Err(NormalFormRefusal::RelationNotCertified {
            form: "relation",
            relation: render_relation(relation),
            reason: RelationRefusalReason::NotEntailed {
                detail: "relation is not in the exact rational span of the supplied facts"
                    .to_string(),
            },
        })
    }
}

fn certify_form_relation(
    form: &'static str,
    semantics: &MachineSemantics,
    relation: &LinearForm,
    budgets: &Budgets,
) -> Result<VerificationEvidence, NormalFormRefusal> {
    match certify_relation(semantics, relation, budgets) {
        Ok(evidence) => Ok(evidence),
        Err(NormalFormRefusal::RelationNotCertified { reason, .. }) => {
            Err(NormalFormRefusal::RelationNotCertified {
                form,
                relation: render_relation(relation),
                reason,
            })
        }
        Err(other) => Err(other),
    }
}

// ---------------------------------------------------------------------------
// Certified mask meaning
// ---------------------------------------------------------------------------

/// Whether the mask word is `(2^width - 1) * carry` (direct) or
/// `(2^width - 1) * (1 - carry)` (complement / negated mask).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaskPolarity {
    Direct,
    Complement,
}

impl MaskPolarity {
    pub fn token(self) -> &'static str {
        match self {
            MaskPolarity::Direct => "direct",
            MaskPolarity::Complement => "complement",
        }
    }

    pub fn parse(token: &str) -> Option<MaskPolarity> {
        match token {
            "direct" | "normal" => Some(MaskPolarity::Direct),
            "complement" | "reverse" | "neg" => Some(MaskPolarity::Complement),
            _ => None,
        }
    }
}

impl fmt::Display for MaskPolarity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.token())
    }
}

/// One `word_and(constant, word)` meaning row: `and_atom = constant * carry`
/// (direct) or `and_atom = constant * (1 - carry)` (complement).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaskAndRow {
    pub constant: ExactInt,
    pub atom: String,
}

/// A certified mask meaning over a word width and a carry/boolean atom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskMeaning {
    pub width_bits: u32,
    pub word_atom: String,
    pub carry_atom: String,
    pub polarity: MaskPolarity,
    pub and_rows: Vec<MaskAndRow>,
}

/// One certified `word_and` row, with its exact linear relation and evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedMaskAndRow {
    pub row: MaskAndRow,
    pub relation: LinearForm,
    pub evidence: VerificationEvidence,
}

/// The full certified mask meaning: the value row and every `word_and` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedMaskMeaning {
    pub meaning: MaskMeaning,
    pub value_relation: LinearForm,
    pub value_evidence: VerificationEvidence,
    pub and_rows: Vec<CertifiedMaskAndRow>,
}

impl MaskMeaning {
    /// Construct a direct or complement mask meaning.
    pub fn new(
        width_bits: u32,
        word_atom: impl Into<String>,
        carry_atom: impl Into<String>,
        polarity: MaskPolarity,
        and_rows: Vec<MaskAndRow>,
    ) -> MaskMeaning {
        MaskMeaning {
            width_bits,
            word_atom: word_atom.into(),
            carry_atom: carry_atom.into(),
            polarity,
            and_rows,
        }
    }

    /// `2^width` as an exact integer.
    pub fn base(&self) -> Result<ExactInt, NormalFormRefusal> {
        if self.width_bits == 0 {
            return Err(NormalFormRefusal::WidthOutOfRange {
                width: self.width_bits,
                maximum: MAX_NORMAL_FORM_WIDTH_BITS,
            });
        }
        Ok(ExactInt::one().shl(self.width_bits as u64))
    }

    /// Validate widths, atoms and constant ranges against the budget.
    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        validate_width(self.width_bits, budget)?;
        require_atom("mask.word", &self.word_atom)?;
        require_atom("mask.carry", &self.carry_atom)?;
        require_distinct(
            "mask.carry",
            &self.carry_atom,
            &[("mask.word", self.word_atom.as_str())],
        )?;
        let max_rows = MAX_MASK_AND_ROWS.min(budget.max_relations_per_form.saturating_sub(1));
        if self.and_rows.len() > max_rows {
            return Err(NormalFormRefusal::MaskRowLimitExceeded {
                rows: self.and_rows.len(),
                limit: max_rows,
            });
        }
        check_relation_budget(1 + self.and_rows.len(), budget)?;
        let base = self.base()?;
        let mut seen_atoms: Vec<&str> = vec![self.word_atom.as_str(), self.carry_atom.as_str()];
        for row in &self.and_rows {
            require_atom("mask.and", &row.atom)?;
            if seen_atoms.contains(&row.atom.as_str()) {
                return Err(NormalFormRefusal::InvalidAtomRole {
                    role: "mask.and",
                    detail: format!(
                        "atom `{}` occurs more than once in the mask meaning",
                        row.atom
                    ),
                });
            }
            seen_atoms.push(row.atom.as_str());
            if row.constant.sign() < 0 || row.constant.cmp(&base) != Ordering::Less {
                return Err(NormalFormRefusal::MaskConstantOutOfRange {
                    constant: row.constant.clone(),
                    width: self.width_bits,
                });
            }
        }
        Ok(())
    }

    /// The exact linear relations encoded by this mask meaning, in a stable
    /// order: the word value row first, then each `word_and` row.
    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        let base = self.base()?;
        let bm1 = base.sub(&ExactInt::one());
        let bm1_f = ratio_exact(&bm1);
        let (value_relation, and_relations) = match self.polarity {
            MaskPolarity::Direct => {
                let value = linear_form(
                    &[
                        (self.word_atom.as_str(), ratio_i64(1)),
                        (self.carry_atom.as_str(), bm1_f.neg()),
                    ],
                    Fraction::zero(),
                );
                let rows: Vec<LinearForm> = self
                    .and_rows
                    .iter()
                    .map(|row| {
                        let k = ratio_exact(&row.constant);
                        linear_form(
                            &[
                                (row.atom.as_str(), ratio_i64(1)),
                                (self.carry_atom.as_str(), k.neg()),
                            ],
                            Fraction::zero(),
                        )
                    })
                    .collect();
                (value, rows)
            }
            MaskPolarity::Complement => {
                let value = linear_form(
                    &[
                        (self.word_atom.as_str(), ratio_i64(1)),
                        (self.carry_atom.as_str(), bm1_f.clone()),
                    ],
                    bm1_f.neg(),
                );
                let rows: Vec<LinearForm> = self
                    .and_rows
                    .iter()
                    .map(|row| {
                        let k = ratio_exact(&row.constant);
                        linear_form(
                            &[
                                (row.atom.as_str(), ratio_i64(1)),
                                (self.carry_atom.as_str(), k.clone()),
                            ],
                            k.neg(),
                        )
                    })
                    .collect();
                (value, rows)
            }
        };
        let mut out = Vec::with_capacity(1 + and_relations.len());
        out.push(value_relation);
        out.extend(and_relations);
        Ok(out)
    }

    /// Deterministic rendering of the mask meaning.
    pub fn render(&self) -> String {
        let width = self.width_bits;
        let mut out = match self.polarity {
            MaskPolarity::Direct => format!(
                "{} = (2^{width}-1)*{} [direct]",
                self.word_atom, self.carry_atom
            ),
            MaskPolarity::Complement => format!(
                "{} = (2^{width}-1)*(1-{}) [complement]",
                self.word_atom, self.carry_atom
            ),
        };
        for row in &self.and_rows {
            match self.polarity {
                MaskPolarity::Direct => out.push_str(&format!(
                    "; {} = {}*{}",
                    row.atom, row.constant, self.carry_atom
                )),
                MaskPolarity::Complement => out.push_str(&format!(
                    "; {} = {}*(1-{})",
                    row.atom, row.constant, self.carry_atom
                )),
            }
        }
        out
    }
}

/// Certify a mask meaning against supplied exact machine semantics.
pub fn certify_mask_meaning(
    meaning: &MaskMeaning,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedMaskMeaning, NormalFormRefusal> {
    budget.validate()?;
    meaning.validate(budget)?;
    let budgets = budget.linear_budgets();
    let relations = meaning.relations()?;
    let mut iter = relations.into_iter();
    let value_relation = iter
        .next()
        .ok_or_else(|| NormalFormRefusal::EmptyAtom { role: "mask.word" })?;
    let value_evidence =
        certify_form_relation("mask_meaning", semantics, &value_relation, &budgets)?;
    let mut and_rows = Vec::with_capacity(meaning.and_rows.len());
    for row in &meaning.and_rows {
        let relation = iter
            .next()
            .ok_or_else(|| NormalFormRefusal::InvalidAtomRole {
                role: "mask.and",
                detail: format!("missing relation for atom `{}`", row.atom),
            })?;
        let evidence = certify_form_relation("mask_meaning", semantics, &relation, &budgets)?;
        and_rows.push(CertifiedMaskAndRow {
            row: row.clone(),
            relation,
            evidence,
        });
    }
    Ok(CertifiedMaskMeaning {
        meaning: meaning.clone(),
        value_relation,
        value_evidence,
        and_rows,
    })
}

/// Convert a [`NormalFormRefusal`] from mask certification into the existing
/// [`RelationshipRefusal`] vocabulary used by relationship discovery.
fn mask_normal_form_refusal_to_relationship(
    meaning: &MaskMeaning,
    refusal: NormalFormRefusal,
) -> RelationshipRefusal {
    match refusal {
        NormalFormRefusal::RelationNotCertified {
            relation, reason, ..
        } => match reason {
            RelationRefusalReason::NotEntailed { detail }
            | RelationRefusalReason::MissingCertificate { detail } => {
                RelationshipRefusal::NotEntailed {
                    class: RelationshipClass::MaskMeaning,
                    relation,
                    detail,
                }
            }
            RelationRefusalReason::FalseUnderFacts { detail } => {
                RelationshipRefusal::FalseUnderFacts {
                    class: RelationshipClass::MaskMeaning,
                    relation,
                    detail,
                }
            }
            RelationRefusalReason::Budget(err) => RelationshipRefusal::InvalidCandidate {
                detail: format!("mask meaning exact certification budget stop: {err}"),
            },
        },
        other => RelationshipRefusal::InvalidCandidate {
            detail: format!("invalid mask meaning `{}`: {other}", meaning.render()),
        },
    }
}

/// Verify a first-class mask-meaning relationship through the existing exact
/// verifier path.  A budget stop is returned as `Err(ObstructionRefusal)`; an
/// uncertified meaning is returned as `Ok(Err(RelationshipRefusal))`; a
/// certified meaning is returned as `Ok(Ok(CertifiedMaskMeaning))`.
pub fn verify_mask_meaning_candidate(
    meaning: &MaskMeaning,
    semantics: &MachineSemantics,
    budgets: &Budgets,
) -> Result<Result<CertifiedMaskMeaning, RelationshipRefusal>, ObstructionRefusal> {
    let budget = NormalFormBudget::from_linear_budgets(budgets);
    match certify_mask_meaning(meaning, semantics, &budget) {
        Ok(certified) => Ok(Ok(certified)),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::Budget(ObstructionRefusal::Budget(err)),
            ..
        }) => Err(ObstructionRefusal::Budget(err)),
        Err(NormalFormRefusal::RelationNotCertified {
            reason: RelationRefusalReason::Budget(err),
            ..
        }) => Err(err),
        Err(refusal) => Ok(Err(mask_normal_form_refusal_to_relationship(
            meaning, refusal,
        ))),
    }
}

// ---------------------------------------------------------------------------
// Shared normal forms
// ---------------------------------------------------------------------------

/// How a residual is allowed to be corrected once its bound is established.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CorrectionClass {
    /// No conditional correction obligation.
    None,
    /// Up to `max_steps` additions of one modulus.
    AddModulus { max_steps: u32 },
    /// Up to `max_steps` subtractions of one modulus.
    SubtractModulus { max_steps: u32 },
    /// Signed correction in `[-max_steps, max_steps]`.
    EitherModulus { max_steps: u32 },
    /// A mask/guard conditional selection with up to `max_steps` corrections.
    ConditionalSelect { max_steps: u32 },
    /// A fold/rotation correction with no simple branch.
    Fold,
}

impl CorrectionClass {
    pub const fn none() -> CorrectionClass {
        CorrectionClass::None
    }

    pub const fn add_one() -> CorrectionClass {
        CorrectionClass::AddModulus { max_steps: 1 }
    }

    pub const fn subtract_one() -> CorrectionClass {
        CorrectionClass::SubtractModulus { max_steps: 1 }
    }

    pub const fn either_one() -> CorrectionClass {
        CorrectionClass::EitherModulus { max_steps: 1 }
    }

    pub const fn conditional_select_one() -> CorrectionClass {
        CorrectionClass::ConditionalSelect { max_steps: 1 }
    }

    pub fn max_steps(&self) -> Option<u32> {
        match self {
            CorrectionClass::None | CorrectionClass::Fold => None,
            CorrectionClass::AddModulus { max_steps }
            | CorrectionClass::SubtractModulus { max_steps }
            | CorrectionClass::EitherModulus { max_steps }
            | CorrectionClass::ConditionalSelect { max_steps } => Some(*max_steps),
        }
    }

    pub fn token(&self) -> String {
        match self {
            CorrectionClass::None => "none".to_string(),
            CorrectionClass::AddModulus { max_steps } => {
                format!("add-modulus:{max_steps}")
            }
            CorrectionClass::SubtractModulus { max_steps } => {
                format!("subtract-modulus:{max_steps}")
            }
            CorrectionClass::EitherModulus { max_steps } => {
                format!("either-modulus:{max_steps}")
            }
            CorrectionClass::ConditionalSelect { max_steps } => {
                format!("conditional-select:{max_steps}")
            }
            CorrectionClass::Fold => "fold".to_string(),
        }
    }

    pub fn validate(&self) -> Result<(), NormalFormRefusal> {
        if let Some(steps) = self.max_steps() {
            if steps == 0 || steps > MAX_CORRECTION_STEPS {
                return Err(NormalFormRefusal::CorrectionClassMismatch {
                    detail: format!(
                        "correction class max_steps {steps} is outside 1..={MAX_CORRECTION_STEPS}"
                    ),
                });
            }
        }
        Ok(())
    }
}

impl fmt::Display for CorrectionClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.token())
    }
}

/// A single arithmetic measurement width in bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NormalFormWidth {
    bits: u32,
}

impl NormalFormWidth {
    pub fn new(bits: u32) -> Result<NormalFormWidth, NormalFormRefusal> {
        if bits == 0 || bits > MAX_NORMAL_FORM_WIDTH_BITS {
            Err(NormalFormRefusal::WidthOutOfRange {
                width: bits,
                maximum: MAX_NORMAL_FORM_WIDTH_BITS,
            })
        } else {
            Ok(NormalFormWidth { bits })
        }
    }

    pub fn bits(self) -> u32 {
        self.bits
    }
}

/// Optional radix/pseudo-Mersenne decomposition of a quotient approximation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotientDecomposition {
    /// Only the shared identity `dividend = quotient*modulus + residual`.
    None,
    /// `modulus = radix - delta`, `dividend = high*radix + low`,
    /// `quotient = high + adjustment`,
    /// `residual = low + high*delta - adjustment*modulus`.
    RadixPseudoMersenne {
        radix_bits: u32,
        radix: ExactInt,
        delta: ExactInt,
        high: String,
        low: String,
        adjustment: String,
    },
}

/// Shared quotient-approximation normal form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotientApproximation {
    pub width_bits: u32,
    pub dividend: String,
    pub quotient: String,
    pub modulus: ExactInt,
    pub residual: String,
    pub decomposition: QuotientDecomposition,
}

/// Certified quotient approximation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedQuotientApproximation {
    pub form: QuotientApproximation,
    pub relations: Vec<LinearForm>,
    pub evidence: Vec<VerificationEvidence>,
}

impl QuotientApproximation {
    pub fn new(
        width_bits: u32,
        dividend: impl Into<String>,
        quotient: impl Into<String>,
        modulus: ExactInt,
        residual: impl Into<String>,
        decomposition: QuotientDecomposition,
    ) -> QuotientApproximation {
        QuotientApproximation {
            width_bits,
            dividend: dividend.into(),
            quotient: quotient.into(),
            modulus,
            residual: residual.into(),
            decomposition,
        }
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        validate_width(self.width_bits, budget)?;
        validate_modulus(&self.modulus)?;
        require_atom("quotient.dividend", &self.dividend)?;
        require_atom("quotient.quotient", &self.quotient)?;
        require_atom("quotient.residual", &self.residual)?;
        require_distinct(
            "quotient.quotient",
            &self.quotient,
            &[("quotient.dividend", self.dividend.as_str())],
        )?;
        require_distinct(
            "quotient.residual",
            &self.residual,
            &[
                ("quotient.dividend", self.dividend.as_str()),
                ("quotient.quotient", self.quotient.as_str()),
            ],
        )?;
        match &self.decomposition {
            QuotientDecomposition::None => {
                check_relation_budget(1, budget)?;
            }
            QuotientDecomposition::RadixPseudoMersenne {
                radix_bits,
                radix,
                delta,
                high,
                low,
                adjustment,
            } => {
                validate_width(*radix_bits, budget)?;
                let expected_radix = ExactInt::one().shl(*radix_bits as u64);
                if *radix != expected_radix {
                    return Err(NormalFormRefusal::PseudoMersenneDeltaOutOfRange {
                        modulus: self.modulus.clone(),
                        radix: radix.clone(),
                        delta: delta.clone(),
                    });
                }
                if delta.sign() <= 0
                    || delta.cmp(&self.modulus) != Ordering::Less
                    || delta.add(&self.modulus) != *radix
                {
                    return Err(NormalFormRefusal::PseudoMersenneDeltaOutOfRange {
                        modulus: self.modulus.clone(),
                        radix: radix.clone(),
                        delta: delta.clone(),
                    });
                }
                require_atom("quotient.high", high)?;
                require_atom("quotient.low", low)?;
                require_atom("quotient.adjustment", adjustment)?;
                require_distinct("quotient.low", low, &[("quotient.high", high.as_str())])?;
                require_distinct(
                    "quotient.adjustment",
                    adjustment,
                    &[
                        ("quotient.high", high.as_str()),
                        ("quotient.low", low.as_str()),
                    ],
                )?;
                check_relation_budget(4, budget)?;
            }
        }
        Ok(())
    }

    /// The exact linear relations of this quotient approximation in a stable
    /// order: the shared identity first, then the decomposition rows.
    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        let modulus = ratio_exact(&self.modulus);
        let mut out = Vec::new();
        out.push(linear_form(
            &[
                (self.dividend.as_str(), ratio_i64(1)),
                (self.quotient.as_str(), modulus.neg()),
                (self.residual.as_str(), ratio_i64(-1)),
            ],
            Fraction::zero(),
        ));
        if let QuotientDecomposition::RadixPseudoMersenne {
            radix,
            delta,
            high,
            low,
            adjustment,
            ..
        } = &self.decomposition
        {
            let radix_f = ratio_exact(radix);
            let delta_f = ratio_exact(delta);
            out.push(linear_form(
                &[
                    (self.dividend.as_str(), ratio_i64(1)),
                    (high.as_str(), radix_f.neg()),
                    (low.as_str(), ratio_i64(-1)),
                ],
                Fraction::zero(),
            ));
            out.push(linear_form(
                &[
                    (self.quotient.as_str(), ratio_i64(1)),
                    (high.as_str(), ratio_i64(-1)),
                    (adjustment.as_str(), ratio_i64(-1)),
                ],
                Fraction::zero(),
            ));
            out.push(linear_form(
                &[
                    (self.residual.as_str(), ratio_i64(1)),
                    (low.as_str(), ratio_i64(-1)),
                    (high.as_str(), delta_f.neg()),
                    (adjustment.as_str(), modulus.clone()),
                ],
                Fraction::zero(),
            ));
        }
        Ok(out)
    }

    pub fn render(&self) -> String {
        let mut out = format!(
            "{} = {}*{} + {}",
            self.dividend, self.modulus, self.quotient, self.residual
        );
        if let QuotientDecomposition::RadixPseudoMersenne {
            radix_bits,
            delta,
            high,
            low,
            adjustment,
            ..
        } = &self.decomposition
        {
            out.push_str(&format!(
                " [pseudo-Mersenne 2^{radix_bits}: {high},{low},{adjustment}; delta={delta}]"
            ));
        }
        out
    }
}

/// Certify a quotient approximation against supplied exact semantics.
pub fn certify_quotient_approximation(
    form: &QuotientApproximation,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedQuotientApproximation, NormalFormRefusal> {
    budget.validate()?;
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    let relations = form.relations()?;
    check_relation_budget(relations.len(), budget)?;
    let mut evidence = Vec::with_capacity(relations.len());
    for relation in &relations {
        evidence.push(certify_form_relation(
            "quotient_approximation",
            semantics,
            relation,
            &budgets,
        )?);
    }
    Ok(CertifiedQuotientApproximation {
        form: form.clone(),
        relations,
        evidence,
    })
}

/// Shared residual-bound normal form `lower <= residual <= upper` with an
/// allowed correction class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidualBound {
    pub residual: String,
    pub lower: ExactInt,
    pub upper: ExactInt,
    /// Optional explicit lower-complement witness atom `s` with
    /// `residual - s = lower` and `s >= 0` (or `s == residual` when
    /// `lower == 0`).  When absent it is recovered deterministically from the
    /// semantics facts and supplied nonnegativity witnesses.
    pub lower_witness: Option<String>,
    /// Optional explicit upper-complement witness atom `t` with
    /// `residual + t = upper` and `t >= 0`.
    pub upper_witness: Option<String>,
    pub correction: CorrectionClass,
}

/// Certified residual bound, preserving the exact witness identities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedResidualBound {
    pub form: ResidualBound,
    /// Exact equality `residual = lower` when `lower == upper`.
    pub equality: Option<(LinearForm, VerificationEvidence)>,
    pub lower_witness_atom: Option<String>,
    pub lower_witness: Option<SuppliedNonnegativityWitness>,
    pub lower_relation: Option<(LinearForm, VerificationEvidence)>,
    pub upper_witness_atom: Option<String>,
    pub upper_witness: Option<SuppliedNonnegativityWitness>,
    pub upper_relation: Option<(LinearForm, VerificationEvidence)>,
}

impl ResidualBound {
    pub fn new(
        residual: impl Into<String>,
        lower: ExactInt,
        upper: ExactInt,
        correction: CorrectionClass,
    ) -> ResidualBound {
        ResidualBound {
            residual: residual.into(),
            lower,
            upper,
            lower_witness: None,
            upper_witness: None,
            correction,
        }
    }

    pub fn with_lower_witness(mut self, atom: impl Into<String>) -> ResidualBound {
        self.lower_witness = Some(atom.into());
        self
    }

    pub fn with_upper_witness(mut self, atom: impl Into<String>) -> ResidualBound {
        self.upper_witness = Some(atom.into());
        self
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        budget.validate()?;
        require_atom("bound.residual", &self.residual)?;
        self.correction.validate()?;
        if self.lower.cmp(&self.upper) == Ordering::Greater {
            return Err(NormalFormRefusal::BoundOrderInvalid {
                lower: self.lower.clone(),
                upper: self.upper.clone(),
            });
        }
        if let Some(atom) = &self.lower_witness {
            require_atom("bound.lower_witness", atom)?;
        }
        if let Some(atom) = &self.upper_witness {
            require_atom("bound.upper_witness", atom)?;
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        format!(
            "{} <= {} <= {} [correction {}]",
            self.lower, self.residual, self.upper, self.correction
        )
    }
}

fn find_lower_bound_witness(
    semantics: &MachineSemantics,
    residual: &str,
    lower: &ExactInt,
    budget: &NormalFormBudget,
) -> Option<String> {
    if lower.is_zero() && semantics.nonnegativity_for(residual).is_some() {
        return Some(residual.to_string());
    }
    let max_rows = budget.max_rows.min(usize::MAX as u64) as usize;
    let lower_f = ratio_exact(lower);
    for fact in semantics.facts.iter().take(max_rows) {
        let coefficient_residual = fact.coefficient(residual);
        if coefficient_residual.is_zero() {
            continue;
        }
        let other: Vec<(String, Fraction)> = fact
            .atoms()
            .filter(|atom| atom.as_str() != residual)
            .map(|atom| (atom.clone(), fact.coefficient(atom)))
            .filter(|(_, coefficient)| !coefficient.is_zero())
            .collect();
        if other.len() != 1 {
            continue;
        }
        let (atom, coefficient) = &other[0];
        if coefficient.add(&coefficient_residual).is_zero()
            && fact
                .constant()
                .add(&coefficient_residual.mul(&lower_f))
                .is_zero()
            && semantics.nonnegativity_for(atom).is_some()
        {
            return Some(atom.clone());
        }
    }
    None
}

fn find_upper_bound_witness(
    semantics: &MachineSemantics,
    residual: &str,
    upper: &ExactInt,
    budget: &NormalFormBudget,
) -> Option<String> {
    let max_rows = budget.max_rows.min(usize::MAX as u64) as usize;
    let upper_f = ratio_exact(upper);
    for fact in semantics.facts.iter().take(max_rows) {
        let coefficient_residual = fact.coefficient(residual);
        if coefficient_residual.is_zero() {
            continue;
        }
        let other: Vec<(String, Fraction)> = fact
            .atoms()
            .filter(|atom| atom.as_str() != residual)
            .map(|atom| (atom.clone(), fact.coefficient(atom)))
            .filter(|(_, coefficient)| !coefficient.is_zero())
            .collect();
        if other.len() != 1 {
            continue;
        }
        let (atom, coefficient) = &other[0];
        if *coefficient == coefficient_residual
            && fact
                .constant()
                .add(&coefficient_residual.mul(&upper_f))
                .is_zero()
            && semantics.nonnegativity_for(atom).is_some()
        {
            return Some(atom.clone());
        }
    }
    None
}

/// Certify a residual bound.  An equality `lower == upper` is certified by the
/// exact relation `residual - lower = 0`.  Otherwise both sides need explicit
/// nonnegative complement witnesses: either supplied on the form or recovered
/// deterministically from the semantics facts (`residual - s = lower` /
/// `residual + t = upper` with `s`, `t` carrying supplied nonnegativity
/// witnesses).  Missing witnesses fail closed.
pub fn certify_residual_bound(
    form: &ResidualBound,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedResidualBound, NormalFormRefusal> {
    budget.validate()?;
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    check_relation_budget(2, budget)?;
    if form.lower == form.upper {
        let relation = linear_form(
            &[(form.residual.as_str(), ratio_i64(1))],
            ratio_exact(&form.lower).neg(),
        );
        let evidence = certify_form_relation("residual_bound", semantics, &relation, &budgets)?;
        return Ok(CertifiedResidualBound {
            form: form.clone(),
            equality: Some((relation, evidence)),
            lower_witness_atom: None,
            lower_witness: None,
            lower_relation: None,
            upper_witness_atom: None,
            upper_witness: None,
            upper_relation: None,
        });
    }

    // Lower side: residual - lower >= 0.
    let lower_atom = match &form.lower_witness {
        Some(atom) => atom.clone(),
        None => find_lower_bound_witness(semantics, &form.residual, &form.lower, budget)
            .ok_or_else(|| NormalFormRefusal::MissingBoundWitness {
                role: "lower",
                atom: form.residual.clone(),
                bound: form.lower.clone(),
            })?,
    };
    let lower_witness = nonnegative_witness(semantics, &lower_atom, "lower")?;
    let lower_relation = if lower_atom == form.residual && form.lower.is_zero() {
        None
    } else {
        if lower_atom == form.residual && !form.lower.is_zero() {
            return Err(NormalFormRefusal::MissingBoundWitness {
                role: "lower",
                atom: form.residual.clone(),
                bound: form.lower.clone(),
            });
        }
        let relation = linear_form(
            &[
                (form.residual.as_str(), ratio_i64(1)),
                (lower_atom.as_str(), ratio_i64(-1)),
            ],
            ratio_exact(&form.lower).neg(),
        );
        let evidence = certify_form_relation("residual_bound", semantics, &relation, &budgets)?;
        Some((relation, evidence))
    };

    // Upper side: upper - residual >= 0.
    let upper_atom = match &form.upper_witness {
        Some(atom) => atom.clone(),
        None => find_upper_bound_witness(semantics, &form.residual, &form.upper, budget)
            .ok_or_else(|| NormalFormRefusal::MissingBoundWitness {
                role: "upper",
                atom: form.residual.clone(),
                bound: form.upper.clone(),
            })?,
    };
    let upper_witness = nonnegative_witness(semantics, &upper_atom, "upper")?;
    let relation = linear_form(
        &[
            (form.residual.as_str(), ratio_i64(1)),
            (upper_atom.as_str(), ratio_i64(1)),
        ],
        ratio_exact(&form.upper).neg(),
    );
    let evidence = certify_form_relation("residual_bound", semantics, &relation, &budgets)?;

    Ok(CertifiedResidualBound {
        form: form.clone(),
        equality: None,
        lower_witness_atom: Some(lower_atom),
        lower_witness: Some(lower_witness),
        lower_relation,
        upper_witness_atom: Some(upper_atom),
        upper_witness: Some(upper_witness),
        upper_relation: Some((relation, evidence)),
    })
}

/// The modulus of a shared modular-congruence form: either a word base
/// `2^width` or an exact integer modulus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CongruenceModulus {
    Word { width_bits: u32 },
    Exact { modulus: ExactInt },
}

impl CongruenceModulus {
    pub fn exact_value(&self) -> Result<ExactInt, NormalFormRefusal> {
        match self {
            CongruenceModulus::Word { width_bits } => {
                if *width_bits == 0 || *width_bits > MAX_NORMAL_FORM_WIDTH_BITS {
                    Err(NormalFormRefusal::WidthOutOfRange {
                        width: *width_bits,
                        maximum: MAX_NORMAL_FORM_WIDTH_BITS,
                    })
                } else {
                    Ok(ExactInt::one().shl(*width_bits as u64))
                }
            }
            CongruenceModulus::Exact { modulus } => {
                validate_modulus(modulus)?;
                Ok(modulus.clone())
            }
        }
    }

    pub fn render(&self) -> String {
        match self {
            CongruenceModulus::Word { width_bits } => format!("2^{width_bits}"),
            CongruenceModulus::Exact { modulus } => modulus.to_string(),
        }
    }
}

/// Shared modular-congruence normal form `lhs = rhs (mod modulus)` with an
/// explicit quotient witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModularCongruenceForm {
    pub lhs: String,
    pub rhs: String,
    pub modulus: CongruenceModulus,
    pub quotient: String,
}

/// Certified modular congruence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedModularCongruence {
    pub form: ModularCongruenceForm,
    pub modulus: ExactInt,
    pub relation: LinearForm,
    pub evidence: VerificationEvidence,
}

impl ModularCongruenceForm {
    pub fn new(
        lhs: impl Into<String>,
        rhs: impl Into<String>,
        modulus: CongruenceModulus,
        quotient: impl Into<String>,
    ) -> ModularCongruenceForm {
        ModularCongruenceForm {
            lhs: lhs.into(),
            rhs: rhs.into(),
            modulus,
            quotient: quotient.into(),
        }
    }

    pub fn validate(&self, budget: &NormalFormBudget) -> Result<ExactInt, NormalFormRefusal> {
        budget.validate()?;
        if let CongruenceModulus::Word { width_bits } = &self.modulus {
            validate_width(*width_bits, budget)?;
        }
        let modulus = self.modulus.exact_value()?;
        require_atom("congruence.lhs", &self.lhs)?;
        require_atom("congruence.rhs", &self.rhs)?;
        require_atom("congruence.quotient", &self.quotient)?;
        require_distinct(
            "congruence.rhs",
            &self.rhs,
            &[("congruence.lhs", self.lhs.as_str())],
        )?;
        require_distinct(
            "congruence.quotient",
            &self.quotient,
            &[
                ("congruence.lhs", self.lhs.as_str()),
                ("congruence.rhs", self.rhs.as_str()),
            ],
        )?;
        Ok(modulus)
    }

    pub fn relation(&self) -> Result<LinearForm, NormalFormRefusal> {
        let modulus = self.modulus.exact_value()?;
        Ok(linear_form(
            &[
                (self.lhs.as_str(), ratio_i64(1)),
                (self.rhs.as_str(), ratio_i64(-1)),
                (self.quotient.as_str(), ratio_exact(&modulus).neg()),
            ],
            Fraction::zero(),
        ))
    }

    pub fn render(&self) -> String {
        format!(
            "{} = {} (mod {}) [quotient {}]",
            self.lhs,
            self.rhs,
            self.modulus.render(),
            self.quotient
        )
    }
}

/// Certify a modular congruence through the existing exact
/// [`RelationshipCandidate::Congruence`] verifier.
pub fn certify_modular_congruence(
    form: &ModularCongruenceForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedModularCongruence, NormalFormRefusal> {
    let modulus = form.validate(budget)?;
    check_relation_budget(1, budget)?;
    let budgets = budget.linear_budgets();
    let relation = form.relation()?;
    let candidate = RelationshipCandidate::Congruence {
        x: form.lhs.clone(),
        y: form.rhs.clone(),
        modulus: ratio_exact(&modulus),
        quotient_atom: Some(form.quotient.clone()),
    };
    let outcome = semantics
        .verify_candidate(&candidate, &budgets)
        .map_err(|err| NormalFormRefusal::RelationNotCertified {
            form: "modular_congruence",
            relation: render_relation(&relation),
            reason: RelationRefusalReason::Budget(err),
        })?;
    match outcome {
        VerificationOutcome::Certified {
            relation: certified_relation,
            verification,
        } => Ok(CertifiedModularCongruence {
            form: form.clone(),
            modulus,
            relation: certified_relation,
            evidence: verification,
        }),
        VerificationOutcome::Refused(refusal) => {
            let reason = match refusal {
                RelationshipRefusal::NotEntailed { detail, .. } => {
                    RelationRefusalReason::NotEntailed { detail }
                }
                RelationshipRefusal::FalseUnderFacts { detail, .. } => {
                    RelationRefusalReason::FalseUnderFacts { detail }
                }
                other => RelationRefusalReason::MissingCertificate {
                    detail: other.to_string(),
                },
            };
            Err(NormalFormRefusal::RelationNotCertified {
                form: "modular_congruence",
                relation: render_relation(&relation),
                reason,
            })
        }
    }
}

/// Orientation of the correction relation in a conditional correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CorrectionDirection {
    /// `raw = corrected + modulus * correction` (subtract modulus).
    Subtract,
    /// `corrected = raw + modulus * correction` (add modulus).
    Add,
    /// `raw = corrected + modulus * correction` with signed `correction`.
    Either,
}

impl CorrectionDirection {
    pub fn token(self) -> &'static str {
        match self {
            CorrectionDirection::Subtract => "subtract",
            CorrectionDirection::Add => "add",
            CorrectionDirection::Either => "either",
        }
    }
}

impl fmt::Display for CorrectionDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.token())
    }
}

/// Shared conditional-correction normal form: a guarded modulus correction
/// whose guard domain is a certified residual bound and whose optional mask is
/// a certified mask meaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalCorrectionForm {
    pub width_bits: u32,
    pub raw: String,
    pub corrected: String,
    pub modulus: ExactInt,
    pub correction: String,
    pub correction_bound: ResidualBound,
    pub direction: CorrectionDirection,
    pub class: CorrectionClass,
    pub mask: Option<MaskMeaning>,
}

/// Certified conditional correction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedConditionalCorrection {
    pub form: ConditionalCorrectionForm,
    pub relation: LinearForm,
    pub relation_evidence: VerificationEvidence,
    pub bound: CertifiedResidualBound,
    pub mask: Option<CertifiedMaskMeaning>,
    pub mask_carry_relation: Option<(LinearForm, VerificationEvidence)>,
}

impl ConditionalCorrectionForm {
    pub fn validate(&self, budget: &NormalFormBudget) -> Result<(), NormalFormRefusal> {
        budget.validate()?;
        validate_width(self.width_bits, budget)?;
        validate_modulus(&self.modulus)?;
        require_atom("correction.raw", &self.raw)?;
        require_atom("correction.corrected", &self.corrected)?;
        require_atom("correction.correction", &self.correction)?;
        require_distinct(
            "correction.corrected",
            &self.corrected,
            &[("correction.raw", self.raw.as_str())],
        )?;
        require_distinct(
            "correction.correction",
            &self.correction,
            &[
                ("correction.raw", self.raw.as_str()),
                ("correction.corrected", self.corrected.as_str()),
            ],
        )?;
        if self.correction_bound.residual != self.correction {
            return Err(NormalFormRefusal::CorrectionClassMismatch {
                detail: format!(
                    "correction bound residual `{}` differs from correction atom `{}`",
                    self.correction_bound.residual, self.correction
                ),
            });
        }
        self.correction_bound.validate(budget)?;
        self.class.validate()?;
        let lower = &self.correction_bound.lower;
        let upper = &self.correction_bound.upper;
        let zero = ExactInt::zero();
        let one = ExactInt::one();
        let neg_one = one.neg();
        match &self.class {
            CorrectionClass::None => {
                if self.direction != CorrectionDirection::Subtract
                    || lower != &zero
                    || upper != &zero
                {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: "class `none` requires subtract direction and bound [0, 0]"
                            .to_string(),
                    });
                }
            }
            CorrectionClass::AddModulus { max_steps } => {
                let max = ExactInt::from_i64(*max_steps as i64);
                if self.direction != CorrectionDirection::Add || lower != &zero || upper != &max {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: format!(
                            "class `add-modulus:{max_steps}` requires add direction and bound [0, {max_steps}]"
                        ),
                    });
                }
            }
            CorrectionClass::SubtractModulus { max_steps } => {
                let max = ExactInt::from_i64(*max_steps as i64);
                if self.direction != CorrectionDirection::Subtract
                    || lower != &zero
                    || upper != &max
                {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: format!(
                            "class `subtract-modulus:{max_steps}` requires subtract direction and bound [0, {max_steps}]"
                        ),
                    });
                }
            }
            CorrectionClass::ConditionalSelect { max_steps } => {
                let max = ExactInt::from_i64(*max_steps as i64);
                if self.direction != CorrectionDirection::Subtract
                    || lower != &zero
                    || upper != &max
                {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: format!(
                            "class `conditional-select:{max_steps}` requires subtract direction and bound [0, {max_steps}]"
                        ),
                    });
                }
            }
            CorrectionClass::EitherModulus { max_steps } => {
                let max = ExactInt::from_i64(*max_steps as i64);
                if self.direction != CorrectionDirection::Either
                    || lower != &max.neg()
                    || upper != &max
                {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: format!(
                            "class `either-modulus:{max_steps}` requires either direction and bound [{}, {max_steps}]",
                            max.neg()
                        ),
                    });
                }
            }
            CorrectionClass::Fold => {
                if matches!(self.direction, CorrectionDirection::Subtract) && lower < &neg_one {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: "class `fold` bound is below -1".to_string(),
                    });
                }
                if matches!(self.direction, CorrectionDirection::Add)
                    && (lower < &zero || lower > &zero && lower > &one)
                {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: "class `fold` add direction requires a nonnegative bound"
                            .to_string(),
                    });
                }
                if matches!(self.direction, CorrectionDirection::Either)
                    && (lower < &neg_one || upper > &one)
                {
                    return Err(NormalFormRefusal::CorrectionClassMismatch {
                        detail: "class `fold` either direction requires bound within [-1, 1]"
                            .to_string(),
                    });
                }
            }
        }
        let binary_mask_allowed = matches!(
            self.class,
            CorrectionClass::AddModulus { max_steps: 1 }
                | CorrectionClass::SubtractModulus { max_steps: 1 }
                | CorrectionClass::ConditionalSelect { max_steps: 1 }
        ) && lower == &zero
            && upper == &one;
        if let Some(mask) = &self.mask {
            if !binary_mask_allowed {
                return Err(NormalFormRefusal::MaskCarryMismatch {
                    detail: format!(
                        "mask/guard binding requires a binary one-modulus correction class, got {} direction {} bound [{lower}, {upper}]",
                        self.class, self.direction
                    ),
                });
            }
            mask.validate(budget)?;
        }
        Ok(())
    }

    /// The exact correction relation.
    pub fn relation(&self) -> Result<LinearForm, NormalFormRefusal> {
        let modulus = ratio_exact(&self.modulus);
        let relation = match self.direction {
            CorrectionDirection::Subtract | CorrectionDirection::Either => linear_form(
                &[
                    (self.raw.as_str(), ratio_i64(1)),
                    (self.corrected.as_str(), ratio_i64(-1)),
                    (self.correction.as_str(), modulus.neg()),
                ],
                Fraction::zero(),
            ),
            CorrectionDirection::Add => linear_form(
                &[
                    (self.corrected.as_str(), ratio_i64(1)),
                    (self.raw.as_str(), ratio_i64(-1)),
                    (self.correction.as_str(), modulus.neg()),
                ],
                Fraction::zero(),
            ),
        };
        Ok(relation)
    }

    pub fn render(&self) -> String {
        let relation = match self.direction {
            CorrectionDirection::Subtract | CorrectionDirection::Either => format!(
                "{} = {} + {}*{}",
                self.raw, self.corrected, self.modulus, self.correction
            ),
            CorrectionDirection::Add => format!(
                "{} = {} + {}*{}",
                self.corrected, self.raw, self.modulus, self.correction
            ),
        };
        let mut out = format!(
            "{relation} [direction {}, class {}, guard bound {}]",
            self.direction,
            self.class,
            self.correction_bound.render()
        );
        if let Some(mask) = &self.mask {
            out.push_str(&format!("; mask {}", mask.render()));
        }
        out
    }
}

/// Certify a conditional correction: the guard bound, the correction relation,
/// and (when present) the mask meaning plus the exact carry binding
/// `correction - mask.carry = 0`.
pub fn certify_conditional_correction(
    form: &ConditionalCorrectionForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedConditionalCorrection, NormalFormRefusal> {
    form.validate(budget)?;
    let budgets = budget.linear_budgets();
    let bound = certify_residual_bound(&form.correction_bound, semantics, budget)?;
    let relation = form.relation()?;
    let relation_evidence =
        certify_form_relation("conditional_correction", semantics, &relation, &budgets)?;
    let mut certified_mask = None;
    let mut mask_carry_relation = None;
    if let Some(mask) = &form.mask {
        let certified = certify_mask_meaning(mask, semantics, budget)?;
        let binding = linear_form(
            &[
                (form.correction.as_str(), ratio_i64(1)),
                (mask.carry_atom.as_str(), ratio_i64(-1)),
            ],
            Fraction::zero(),
        );
        let evidence = certify_form_relation(
            "conditional_correction_mask_carry",
            semantics,
            &binding,
            &budgets,
        )
        .map_err(|error| NormalFormRefusal::MaskCarryMismatch {
            detail: format!(
                "mask carry binding `{}` not certified: {error}",
                render_relation(&binding)
            ),
        })?;
        certified_mask = Some(certified);
        mask_carry_relation = Some((binding, evidence));
    }
    Ok(CertifiedConditionalCorrection {
        form: form.clone(),
        relation,
        relation_evidence,
        bound,
        mask: certified_mask,
        mask_carry_relation,
    })
}

// ---------------------------------------------------------------------------
// Unified shared normal form and the one core verifier
// ---------------------------------------------------------------------------

/// One shared arithmetic normal form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArithmeticNormalForm {
    QuotientApproximation(QuotientApproximation),
    ResidualBound(ResidualBound),
    ModularCongruence(ModularCongruenceForm),
    ConditionalCorrection(ConditionalCorrectionForm),
    SignedDifference(SignedDifferenceForm),
    ConditionalNegation(ConditionalNegationForm),
    SignedProduct(SignedProductForm),
    KaratsubaReconstruction(KaratsubaReconstructionForm),
}

/// A certified shared normal form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertifiedNormalForm {
    QuotientApproximation(CertifiedQuotientApproximation),
    ResidualBound(CertifiedResidualBound),
    ModularCongruence(CertifiedModularCongruence),
    ConditionalCorrection(CertifiedConditionalCorrection),
    SignedDifference(CertifiedSignedDifference),
    ConditionalNegation(CertifiedConditionalNegation),
    SignedProduct(CertifiedSignedProduct),
    KaratsubaReconstruction(CertifiedKaratsubaReconstruction),
}

impl ArithmeticNormalForm {
    /// Stable kind token.
    pub fn kind(&self) -> &'static str {
        match self {
            ArithmeticNormalForm::QuotientApproximation(_) => "quotient_approximation",
            ArithmeticNormalForm::ResidualBound(_) => "residual_bound",
            ArithmeticNormalForm::ModularCongruence(_) => "modular_congruence",
            ArithmeticNormalForm::ConditionalCorrection(_) => "conditional_correction",
            ArithmeticNormalForm::SignedDifference(_) => "signed_difference",
            ArithmeticNormalForm::ConditionalNegation(_) => "conditional_negation",
            ArithmeticNormalForm::SignedProduct(_) => "signed_product",
            ArithmeticNormalForm::KaratsubaReconstruction(_) => "karatsuba_reconstruction",
        }
    }

    /// Deterministic rendering of the shared normal form.
    pub fn render(&self) -> String {
        match self {
            ArithmeticNormalForm::QuotientApproximation(form) => form.render(),
            ArithmeticNormalForm::ResidualBound(form) => form.render(),
            ArithmeticNormalForm::ModularCongruence(form) => form.render(),
            ArithmeticNormalForm::ConditionalCorrection(form) => form.render(),
            ArithmeticNormalForm::SignedDifference(form) => form.render(),
            ArithmeticNormalForm::ConditionalNegation(form) => form.render(),
            ArithmeticNormalForm::SignedProduct(form) => form.render(),
            ArithmeticNormalForm::KaratsubaReconstruction(form) => form.render(),
        }
    }

    /// Reconstruct the exact relations this form states.  Bound relations need
    /// their explicit witness atoms unless the bound is an equality.
    pub fn relations(&self) -> Result<Vec<LinearForm>, NormalFormRefusal> {
        match self {
            ArithmeticNormalForm::QuotientApproximation(form) => form.relations(),
            ArithmeticNormalForm::ResidualBound(form) => {
                if form.lower == form.upper {
                    Ok(vec![linear_form(
                        &[(form.residual.as_str(), ratio_i64(1))],
                        ratio_exact(&form.lower).neg(),
                    )])
                } else {
                    let lower_atom = form.lower_witness.as_ref().ok_or_else(|| {
                        NormalFormRefusal::MissingBoundWitness {
                            role: "lower",
                            atom: form.residual.clone(),
                            bound: form.lower.clone(),
                        }
                    })?;
                    let upper_atom = form.upper_witness.as_ref().ok_or_else(|| {
                        NormalFormRefusal::MissingBoundWitness {
                            role: "upper",
                            atom: form.residual.clone(),
                            bound: form.upper.clone(),
                        }
                    })?;
                    let mut out = Vec::new();
                    if !(lower_atom == &form.residual && form.lower.is_zero()) {
                        out.push(linear_form(
                            &[
                                (form.residual.as_str(), ratio_i64(1)),
                                (lower_atom.as_str(), ratio_i64(-1)),
                            ],
                            ratio_exact(&form.lower).neg(),
                        ));
                    }
                    out.push(linear_form(
                        &[
                            (form.residual.as_str(), ratio_i64(1)),
                            (upper_atom.as_str(), ratio_i64(1)),
                        ],
                        ratio_exact(&form.upper).neg(),
                    ));
                    Ok(out)
                }
            }
            ArithmeticNormalForm::ModularCongruence(form) => Ok(vec![form.relation()?]),
            ArithmeticNormalForm::ConditionalCorrection(form) => {
                let mut out = vec![form.relation()?];
                if let Some(mask) = &form.mask {
                    out.push(linear_form(
                        &[
                            (form.correction.as_str(), ratio_i64(1)),
                            (mask.carry_atom.as_str(), ratio_i64(-1)),
                        ],
                        Fraction::zero(),
                    ));
                }
                Ok(out)
            }
            ArithmeticNormalForm::SignedDifference(form) => form.relations(),
            ArithmeticNormalForm::ConditionalNegation(form) => form.relations(),
            ArithmeticNormalForm::SignedProduct(form) => form.relations(),
            ArithmeticNormalForm::KaratsubaReconstruction(form) => form.relations(),
        }
    }
}

impl CertifiedNormalForm {
    pub fn kind(&self) -> &'static str {
        match self {
            CertifiedNormalForm::QuotientApproximation(_) => "quotient_approximation",
            CertifiedNormalForm::ResidualBound(_) => "residual_bound",
            CertifiedNormalForm::ModularCongruence(_) => "modular_congruence",
            CertifiedNormalForm::ConditionalCorrection(_) => "conditional_correction",
            CertifiedNormalForm::SignedDifference(_) => "signed_difference",
            CertifiedNormalForm::ConditionalNegation(_) => "conditional_negation",
            CertifiedNormalForm::SignedProduct(_) => "signed_product",
            CertifiedNormalForm::KaratsubaReconstruction(_) => "karatsuba_reconstruction",
        }
    }

    pub fn form(&self) -> ArithmeticNormalForm {
        match self {
            CertifiedNormalForm::QuotientApproximation(cert) => {
                ArithmeticNormalForm::QuotientApproximation(cert.form.clone())
            }
            CertifiedNormalForm::ResidualBound(cert) => {
                ArithmeticNormalForm::ResidualBound(cert.form.clone())
            }
            CertifiedNormalForm::ModularCongruence(cert) => {
                ArithmeticNormalForm::ModularCongruence(cert.form.clone())
            }
            CertifiedNormalForm::ConditionalCorrection(cert) => {
                ArithmeticNormalForm::ConditionalCorrection(cert.form.clone())
            }
            CertifiedNormalForm::SignedDifference(cert) => {
                ArithmeticNormalForm::SignedDifference(cert.form.clone())
            }
            CertifiedNormalForm::ConditionalNegation(cert) => {
                ArithmeticNormalForm::ConditionalNegation(cert.form.clone())
            }
            CertifiedNormalForm::SignedProduct(cert) => {
                ArithmeticNormalForm::SignedProduct(cert.form.clone())
            }
            CertifiedNormalForm::KaratsubaReconstruction(cert) => {
                ArithmeticNormalForm::KaratsubaReconstruction(cert.form.clone())
            }
        }
    }
}

/// The one core verifier for every shared arithmetic normal form.  Every family
/// front end and every direct caller reaches certification through this
/// function; it invokes the exact span solver and existing exact verifiers.
pub fn certify_normal_form(
    form: &ArithmeticNormalForm,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<CertifiedNormalForm, NormalFormRefusal> {
    budget.validate()?;
    match form {
        ArithmeticNormalForm::QuotientApproximation(form) => {
            Ok(CertifiedNormalForm::QuotientApproximation(
                certify_quotient_approximation(form, semantics, budget)?,
            ))
        }
        ArithmeticNormalForm::ResidualBound(form) => Ok(CertifiedNormalForm::ResidualBound(
            certify_residual_bound(form, semantics, budget)?,
        )),
        ArithmeticNormalForm::ModularCongruence(form) => {
            Ok(CertifiedNormalForm::ModularCongruence(
                certify_modular_congruence(form, semantics, budget)?,
            ))
        }
        ArithmeticNormalForm::ConditionalCorrection(form) => {
            Ok(CertifiedNormalForm::ConditionalCorrection(
                certify_conditional_correction(form, semantics, budget)?,
            ))
        }
        ArithmeticNormalForm::SignedDifference(form) => Ok(CertifiedNormalForm::SignedDifference(
            super::signed_product::certify_signed_difference(form, semantics, budget)?,
        )),
        ArithmeticNormalForm::ConditionalNegation(form) => {
            Ok(CertifiedNormalForm::ConditionalNegation(
                super::signed_product::certify_conditional_negation(form, semantics, budget)?,
            ))
        }
        ArithmeticNormalForm::SignedProduct(form) => Ok(CertifiedNormalForm::SignedProduct(
            super::signed_product::certify_signed_product(form, semantics, budget)?,
        )),
        ArithmeticNormalForm::KaratsubaReconstruction(form) => {
            Ok(CertifiedNormalForm::KaratsubaReconstruction(
                super::signed_product::certify_karatsuba_reconstruction(form, semantics, budget)?,
            ))
        }
    }
}

impl MachineSemantics {
    /// Certify a shared arithmetic normal form through the one core verifier.
    pub fn certify_normal_form(
        &self,
        form: &ArithmeticNormalForm,
        budget: &NormalFormBudget,
    ) -> Result<CertifiedNormalForm, NormalFormRefusal> {
        certify_normal_form(form, self, budget)
    }

    /// Certify a mask meaning against this exact semantics record.
    pub fn certify_mask_meaning(
        &self,
        meaning: &MaskMeaning,
        budget: &NormalFormBudget,
    ) -> Result<CertifiedMaskMeaning, NormalFormRefusal> {
        certify_mask_meaning(meaning, self, budget)
    }
}

// ---------------------------------------------------------------------------
// Family front ends
// ---------------------------------------------------------------------------

/// The arithmetic family a shared normal-form bundle was recovered from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArithmeticFamily {
    Cmul,
    Montgomery,
    ModularReduction,
}

impl ArithmeticFamily {
    pub fn token(self) -> &'static str {
        match self {
            ArithmeticFamily::Cmul => "cmul",
            ArithmeticFamily::Montgomery => "montgomery",
            ArithmeticFamily::ModularReduction => "modular_reduction",
        }
    }
}

impl fmt::Display for ArithmeticFamily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.token())
    }
}

/// Shared normal forms recovered from one arithmetic family.  Every front end
/// returns this exact representation, so two families produce the same shared
/// form types and are certified by the same core verifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredNormalForms {
    pub family: ArithmeticFamily,
    pub quotient: Option<CertifiedQuotientApproximation>,
    pub residual_bound: Option<CertifiedResidualBound>,
    pub congruence: Option<CertifiedModularCongruence>,
    pub conditional_correction: Option<CertifiedConditionalCorrection>,
}

impl RecoveredNormalForms {
    fn empty(family: ArithmeticFamily) -> RecoveredNormalForms {
        RecoveredNormalForms {
            family,
            quotient: None,
            residual_bound: None,
            congruence: None,
            conditional_correction: None,
        }
    }

    /// The certified shared forms in a stable order.
    pub fn certified_forms(&self) -> Vec<CertifiedNormalForm> {
        let mut out = Vec::new();
        if let Some(form) = &self.quotient {
            out.push(CertifiedNormalForm::QuotientApproximation(form.clone()));
        }
        if let Some(form) = &self.residual_bound {
            out.push(CertifiedNormalForm::ResidualBound(form.clone()));
        }
        if let Some(form) = &self.congruence {
            out.push(CertifiedNormalForm::ModularCongruence(form.clone()));
        }
        if let Some(form) = &self.conditional_correction {
            out.push(CertifiedNormalForm::ConditionalCorrection(form.clone()));
        }
        out
    }

    /// The shared normal forms (without per-family evidence) in stable order.
    pub fn forms(&self) -> Vec<ArithmeticNormalForm> {
        self.certified_forms()
            .into_iter()
            .map(|certified| certified.form())
            .collect()
    }

    pub fn render(&self) -> String {
        let mut lines = vec![format!("family={}", self.family)];
        for form in self.forms() {
            lines.push(format!("{}: {}", form.kind(), form.render()));
        }
        lines.join("\n")
    }
}

/// Derive the bounded pseudo-Mersenne radix decomposition
/// `modulus = 2^width_bits - delta` for a positive modulus.
pub fn derive_pseudo_mersenne(
    modulus: &ExactInt,
    budget: &NormalFormBudget,
) -> Result<(u32, ExactInt, ExactInt), NormalFormRefusal> {
    budget.validate()?;
    validate_modulus(modulus)?;
    let bits = modulus.bit_length();
    if bits == 0 || bits > budget.max_width_bits as u64 {
        return Err(NormalFormRefusal::WidthOutOfRange {
            width: bits.min(u32::MAX as u64) as u32,
            maximum: budget.max_width_bits,
        });
    }
    let radix_bits = bits as u32;
    let radix = ExactInt::one().shl(bits);
    let delta = radix.sub(modulus);
    if delta.sign() <= 0 || delta.cmp(modulus) != Ordering::Less {
        return Err(NormalFormRefusal::PseudoMersenneNotRepresentable {
            modulus: modulus.clone(),
            detail: format!(
                "derived delta {delta} is not in the open interval (0, modulus) for radix 2^{radix_bits}"
            ),
        });
    }
    Ok((radix_bits, radix, delta))
}

fn mont_correction_class(correction: super::mont_calculus::MontCorrection) -> CorrectionClass {
    match correction {
        super::mont_calculus::MontCorrection::None => CorrectionClass::None,
        super::mont_calculus::MontCorrection::ConditionalSubtract => {
            CorrectionClass::subtract_one()
        }
        super::mont_calculus::MontCorrection::ConditionalSelect => {
            CorrectionClass::conditional_select_one()
        }
        super::mont_calculus::MontCorrection::Fold => CorrectionClass::Fold,
    }
}

/// Recover the shared normal forms from an existing shared
/// [`MontConstruction`](super::mont_calculus::MontConstruction).  The modulus
/// is supplied by the caller from the goal/semantics; the atom roles come from
/// the construction's decoded [`Quantity`](super::expr::Quantity) roles.
pub fn recover_montgomery_normal_forms(
    construction: &super::mont_calculus::MontConstruction,
    semantics: &MachineSemantics,
    modulus: &ExactInt,
    mask: Option<&MaskMeaning>,
    budget: &NormalFormBudget,
) -> Result<RecoveredNormalForms, NormalFormRefusal> {
    budget.validate()?;
    validate_modulus(modulus)?;
    let mut recovered = RecoveredNormalForms::empty(ArithmeticFamily::Montgomery);

    let quotient_relation = &construction.quotient_relation;
    let width_bits = quotient_relation.width.bits();
    let dividend = quotient_relation.value.render();
    let quotient = quotient_relation.quotient.render();
    let residual = quotient_relation.remainder.render();

    let quotient_form = QuotientApproximation::new(
        width_bits,
        dividend.clone(),
        quotient.clone(),
        modulus.clone(),
        residual.clone(),
        QuotientDecomposition::None,
    );
    recovered.quotient = Some(certify_quotient_approximation(
        &quotient_form,
        semantics,
        budget,
    )?);

    let class = mont_correction_class(construction.contract.correction);
    let (lower, upper) =
        if let Some(multiple) = construction.contract.bounds.intermediate_below_multiple {
            if multiple == 0 {
                return Err(NormalFormRefusal::CorrectionClassMismatch {
                    detail: "intermediate bound multiple must be positive".to_string(),
                });
            }
            let multiple = ExactInt::from_i64(multiple as i64);
            (
                ExactInt::zero(),
                multiple.mul(modulus).sub(&ExactInt::one()),
            )
        } else {
            (ExactInt::zero(), modulus.sub(&ExactInt::one()))
        };
    let residual_form = ResidualBound::new(residual.clone(), lower, upper, class.clone());
    recovered.residual_bound = Some(certify_residual_bound(&residual_form, semantics, budget)?);

    let congruence_form = ModularCongruenceForm::new(
        dividend,
        residual,
        CongruenceModulus::Exact {
            modulus: modulus.clone(),
        },
        quotient,
    );
    recovered.congruence = Some(certify_modular_congruence(
        &congruence_form,
        semantics,
        budget,
    )?);

    if let Some(correction) = &construction.correction_relation {
        let direction = match construction.contract.correction {
            super::mont_calculus::MontCorrection::ConditionalSelect
            | super::mont_calculus::MontCorrection::ConditionalSubtract => {
                CorrectionDirection::Subtract
            }
            super::mont_calculus::MontCorrection::Fold => CorrectionDirection::Either,
            super::mont_calculus::MontCorrection::None => CorrectionDirection::Subtract,
        };
        let guard_class = class.clone();
        let guard_lower;
        let guard_upper;
        match &guard_class {
            CorrectionClass::AddModulus { max_steps }
            | CorrectionClass::SubtractModulus { max_steps }
            | CorrectionClass::ConditionalSelect { max_steps } => {
                guard_lower = ExactInt::zero();
                guard_upper = ExactInt::from_i64(*max_steps as i64);
            }
            CorrectionClass::EitherModulus { max_steps } => {
                let max = ExactInt::from_i64(*max_steps as i64);
                guard_lower = max.neg();
                guard_upper = max;
            }
            CorrectionClass::Fold => {
                guard_lower = ExactInt::from_i64(-1);
                guard_upper = ExactInt::one();
            }
            CorrectionClass::None => {
                guard_lower = ExactInt::zero();
                guard_upper = ExactInt::zero();
            }
        }
        let guard_atom = correction.borrow.render();
        let guard_bound = ResidualBound::new(
            guard_atom.clone(),
            guard_lower,
            guard_upper,
            CorrectionClass::None,
        );
        let correction_form = ConditionalCorrectionForm {
            width_bits: correction.width.bits(),
            raw: correction.raw.render(),
            corrected: correction.corrected.render(),
            modulus: modulus.clone(),
            correction: guard_atom,
            correction_bound: guard_bound,
            direction,
            class,
            mask: mask.cloned(),
        };
        recovered.conditional_correction = Some(certify_conditional_correction(
            &correction_form,
            semantics,
            budget,
        )?);
    }

    Ok(recovered)
}

impl super::mont_calculus::MontConstruction {
    /// Recover the shared certified normal forms from this construction.
    pub fn recover_shared_normal_forms(
        &self,
        semantics: &MachineSemantics,
        modulus: &ExactInt,
        mask: Option<&MaskMeaning>,
        budget: &NormalFormBudget,
    ) -> Result<RecoveredNormalForms, NormalFormRefusal> {
        recover_montgomery_normal_forms(self, semantics, modulus, mask, budget)
    }
}

/// Decoded role semantics for the constant-multiply-modulo (CMUL) front end.
/// All roles are generic caller-supplied atom names; the modulus is supplied
/// separately as recovered from the goal/semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmulFrontEndInput {
    pub width_bits: u32,
    pub dividend: String,
    pub high: String,
    pub low: String,
    pub quotient: String,
    pub quotient_adjustment: String,
    pub residual: String,
    /// Optional conditional-correction roles: corrected residual, guard atom,
    /// correction class, direction and optional mask.  When `correction` is
    /// present, all of the corrected/guard roles must be present too.
    pub corrected_residual: Option<String>,
    pub residual_guard: Option<String>,
    pub correction: Option<CorrectionClass>,
    pub direction: Option<CorrectionDirection>,
    pub mask: Option<MaskMeaning>,
}

/// Recover the shared normal forms from CMUL role semantics using the
/// pseudo-Mersenne decomposition of the supplied modulus.
pub fn recover_cmul_normal_forms(
    input: &CmulFrontEndInput,
    modulus: &ExactInt,
    semantics: &MachineSemantics,
    budget: &NormalFormBudget,
) -> Result<RecoveredNormalForms, NormalFormRefusal> {
    budget.validate()?;
    validate_modulus(modulus)?;
    validate_width(input.width_bits, budget)?;
    let (radix_bits, radix, delta) = derive_pseudo_mersenne(modulus, budget)?;
    let mut recovered = RecoveredNormalForms::empty(ArithmeticFamily::Cmul);

    let quotient_form = QuotientApproximation::new(
        input.width_bits,
        input.dividend.clone(),
        input.quotient.clone(),
        modulus.clone(),
        input.residual.clone(),
        QuotientDecomposition::RadixPseudoMersenne {
            radix_bits,
            radix: radix.clone(),
            delta: delta.clone(),
            high: input.high.clone(),
            low: input.low.clone(),
            adjustment: input.quotient_adjustment.clone(),
        },
    );
    recovered.quotient = Some(certify_quotient_approximation(
        &quotient_form,
        semantics,
        budget,
    )?);

    let class = input.correction.clone().unwrap_or(CorrectionClass::None);
    class.validate()?;
    let zero = ExactInt::zero();
    let one = ExactInt::one();
    let p_minus_one = modulus.sub(&one);
    let (lower, upper) = match &class {
        CorrectionClass::None => (zero.clone(), p_minus_one.clone()),
        CorrectionClass::AddModulus { max_steps } => {
            let max = ExactInt::from_i64(*max_steps as i64);
            (max.mul(modulus).neg(), p_minus_one.clone())
        }
        CorrectionClass::SubtractModulus { max_steps } => {
            let max = ExactInt::from_i64(*max_steps as i64);
            (zero.clone(), max.add(&one).mul(modulus).sub(&one))
        }
        CorrectionClass::EitherModulus { max_steps } => {
            let max = ExactInt::from_i64(*max_steps as i64);
            (max.mul(modulus).neg(), max.add(&one).mul(modulus).sub(&one))
        }
        CorrectionClass::ConditionalSelect { .. } => (modulus.neg(), p_minus_one.clone()),
        CorrectionClass::Fold => (modulus.neg(), ExactInt::from_i64(2).mul(modulus).sub(&one)),
    };
    let residual_form = ResidualBound::new(input.residual.clone(), lower, upper, class.clone());
    recovered.residual_bound = Some(certify_residual_bound(&residual_form, semantics, budget)?);

    let congruence_form = ModularCongruenceForm::new(
        input.dividend.clone(),
        input.residual.clone(),
        CongruenceModulus::Exact {
            modulus: modulus.clone(),
        },
        input.quotient.clone(),
    );
    recovered.congruence = Some(certify_modular_congruence(
        &congruence_form,
        semantics,
        budget,
    )?);

    if input.correction.is_some() {
        let corrected = input.corrected_residual.clone().ok_or_else(|| {
            NormalFormRefusal::MissingNormalForm {
                family: "cmul",
                kind: "conditional_correction",
                detail: "correction class present without corrected_residual role".to_string(),
            }
        })?;
        let guard =
            input
                .residual_guard
                .clone()
                .ok_or_else(|| NormalFormRefusal::MissingNormalForm {
                    family: "cmul",
                    kind: "conditional_correction",
                    detail: "correction class present without residual_guard role".to_string(),
                })?;
        let direction = input.direction.unwrap_or(match class {
            CorrectionClass::AddModulus { .. } => CorrectionDirection::Add,
            CorrectionClass::EitherModulus { .. } | CorrectionClass::Fold => {
                CorrectionDirection::Either
            }
            _ => CorrectionDirection::Subtract,
        });
        let (guard_lower, guard_upper) = match &class {
            CorrectionClass::None => (zero.clone(), zero.clone()),
            CorrectionClass::AddModulus { max_steps }
            | CorrectionClass::SubtractModulus { max_steps }
            | CorrectionClass::ConditionalSelect { max_steps } => {
                (zero.clone(), ExactInt::from_i64(*max_steps as i64))
            }
            CorrectionClass::EitherModulus { .. } | CorrectionClass::Fold => {
                let max = ExactInt::from_i64(class.max_steps().unwrap_or(1) as i64);
                (max.neg(), max)
            }
        };
        let guard_bound = ResidualBound::new(
            guard.clone(),
            guard_lower,
            guard_upper,
            CorrectionClass::None,
        );
        let correction_form = ConditionalCorrectionForm {
            width_bits: input.width_bits,
            raw: input.residual.clone(),
            corrected,
            modulus: modulus.clone(),
            correction: guard,
            correction_bound: guard_bound,
            direction,
            class,
            mask: input.mask.clone(),
        };
        recovered.conditional_correction = Some(certify_conditional_correction(
            &correction_form,
            semantics,
            budget,
        )?);
    }

    Ok(recovered)
}

/// Recover the shared certified normal forms from an existing exact
/// [`BarrettCertificate`](crate::tools::quotient_calculus::BarrettCertificate).
///
/// The concrete certificate is first re-checked by its own exact checker; only
/// then are its exact identities and exact range facts lifted into a supplied
/// [`MachineSemantics`] (with explicit nonnegativity witnesses whose source is
/// the checked certificate).  The shared forms are then certified by the one
/// core verifier against those facts.
/// Lift a checked exact Barrett reduction certificate into supplied
/// [`MachineSemantics`]: the exact certificate identities become linear facts
/// and its exact range/count facts become explicit nonnegativity witnesses.
/// The certificate is re-checked first; any failure refuses.
pub fn lift_barrett_semantics(
    certificate: &crate::tools::quotient_calculus::BarrettCertificate,
    budget: &NormalFormBudget,
) -> Result<(MachineSemantics, ExactInt, u32, ExactInt), NormalFormRefusal> {
    budget.validate()?;
    certificate
        .check()
        .map_err(|error| NormalFormRefusal::SourceCertificateRefused {
            source: "barrett_reduction",
            detail: error.to_string(),
        })?;
    let modulus = certificate.modulus.clone();
    validate_modulus(&modulus)?;
    let width_bits = modulus.bit_length() as u32;
    validate_width(width_bits, budget)?;

    // Generic role atoms, derived only from the certificate roles (no target or
    // literal names).  `quotient` is the Barrett quotient estimate.
    let dividend = "dividend";
    let quotient = "quotient";
    let residual = "residual";
    let corrected = "corrected";
    let true_quotient = "corrected_quotient";
    let correction = "correction_count";
    let residual_complement = "residual_complement";
    let correction_complement = "correction_complement";

    let modulus_f = ratio_exact(&modulus);
    let scale = certificate.scale;
    let scale_exact = ExactInt::from_i64(scale as i64);
    let upper_residual = ExactInt::from_i64(scale as i64 + 1)
        .mul(&modulus)
        .sub(&ExactInt::one());
    let correction_steps = ExactInt::from_i64(certificate.correction.count() as i64);

    let mut facts: Vec<LinearForm> = Vec::new();
    facts.push(linear_form(
        &[
            (dividend, ratio_i64(1)),
            (quotient, modulus_f.neg()),
            (residual, ratio_i64(-1)),
        ],
        Fraction::zero(),
    ));
    facts.push(linear_form(
        &[
            (dividend, ratio_i64(1)),
            (true_quotient, modulus_f.neg()),
            (corrected, ratio_i64(-1)),
        ],
        Fraction::zero(),
    ));
    facts.push(linear_form(
        &[
            (true_quotient, ratio_i64(1)),
            (quotient, ratio_i64(-1)),
            (correction, ratio_i64(-1)),
        ],
        Fraction::zero(),
    ));
    facts.push(linear_form(
        &[
            (residual, ratio_i64(1)),
            (corrected, ratio_i64(-1)),
            (correction, modulus_f.neg()),
        ],
        Fraction::zero(),
    ));
    facts.push(linear_form(
        &[(correction, ratio_i64(1))],
        ratio_exact(&correction_steps).neg(),
    ));
    facts.push(linear_form(
        &[
            (residual, ratio_i64(1)),
            (residual_complement, ratio_i64(1)),
        ],
        ratio_exact(&upper_residual).neg(),
    ));
    facts.push(linear_form(
        &[
            (correction, ratio_i64(1)),
            (correction_complement, ratio_i64(1)),
        ],
        ratio_exact(&scale_exact).neg(),
    ));

    let mut semantics = MachineSemantics::new(facts);
    for atom in [
        residual,
        residual_complement,
        correction,
        correction_complement,
    ] {
        semantics = semantics.with_nonnegativity(SuppliedNonnegativityWitness::new(
            atom,
            "BarrettCertificate::check exact range and correction count",
        ));
    }
    let upper_exclusive = ExactInt::from_i64(scale as i64 + 1).mul(&modulus);
    Ok((
        semantics,
        modulus,
        width_bits,
        upper_exclusive.sub(&ExactInt::one()),
    ))
}

pub fn recover_modular_reduction_forms_from_barrett(
    certificate: &crate::tools::quotient_calculus::BarrettCertificate,
    budget: &NormalFormBudget,
) -> Result<RecoveredNormalForms, NormalFormRefusal> {
    let (semantics, modulus, width_bits, upper_residual) =
        lift_barrett_semantics(certificate, budget)?;
    let scale = certificate.scale;
    let scale_exact = ExactInt::from_i64(scale as i64);
    let dividend = "dividend";
    let quotient = "quotient";
    let residual = "residual";
    let corrected = "corrected";
    let correction = "correction_count";

    let mut recovered = RecoveredNormalForms::empty(ArithmeticFamily::ModularReduction);
    let quotient_form = QuotientApproximation::new(
        width_bits,
        dividend,
        quotient,
        modulus.clone(),
        residual,
        QuotientDecomposition::None,
    );
    recovered.quotient = Some(certify_quotient_approximation(
        &quotient_form,
        &semantics,
        budget,
    )?);

    let residual_form = ResidualBound::new(
        residual,
        ExactInt::zero(),
        upper_residual,
        CorrectionClass::SubtractModulus { max_steps: scale },
    );
    recovered.residual_bound = Some(certify_residual_bound(&residual_form, &semantics, budget)?);

    let congruence_form = ModularCongruenceForm::new(
        dividend,
        residual,
        CongruenceModulus::Exact {
            modulus: modulus.clone(),
        },
        quotient,
    );
    recovered.congruence = Some(certify_modular_congruence(
        &congruence_form,
        &semantics,
        budget,
    )?);

    let guard_bound = ResidualBound::new(
        correction,
        ExactInt::zero(),
        scale_exact,
        CorrectionClass::None,
    );
    let correction_form = ConditionalCorrectionForm {
        width_bits,
        raw: residual.to_string(),
        corrected: corrected.to_string(),
        modulus,
        correction: correction.to_string(),
        correction_bound: guard_bound,
        direction: CorrectionDirection::Subtract,
        class: CorrectionClass::SubtractModulus { max_steps: scale },
        mask: None,
    };
    recovered.conditional_correction = Some(certify_conditional_correction(
        &correction_form,
        &semantics,
        budget,
    )?);

    Ok(recovered)
}

impl crate::tools::quotient_calculus::BarrettCertificate {
    /// Recover the shared certified normal forms from this checked Barrett
    /// reduction certificate.
    pub fn recover_shared_normal_forms(
        &self,
        budget: &NormalFormBudget,
    ) -> Result<RecoveredNormalForms, NormalFormRefusal> {
        recover_modular_reduction_forms_from_barrett(self, budget)
    }
}

// ---------------------------------------------------------------------------
// Unit tests (module-internal helpers)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn small(terms: &[(&str, i64)], constant: i64) -> LinearForm {
        let converted: Vec<(&str, Fraction)> = terms
            .iter()
            .map(|(atom, coefficient)| (*atom, Fraction::from_i64(*coefficient)))
            .collect();
        linear_form(&converted, Fraction::from_i64(constant))
    }

    #[test]
    fn mask_meanings_render_and_validate_both_polarities() {
        let direct = MaskMeaning::new(
            4,
            "w",
            "c",
            MaskPolarity::Direct,
            vec![MaskAndRow {
                constant: ExactInt::from_i64(3),
                atom: "a".to_string(),
            }],
        );
        assert_eq!(direct.render(), "w = (2^4-1)*c [direct]; a = 3*c");
        let base = direct.base().unwrap();
        assert_eq!(base, ExactInt::from_i64(16));

        let complement = MaskMeaning::new(
            4,
            "w",
            "c",
            MaskPolarity::Complement,
            vec![MaskAndRow {
                constant: ExactInt::from_i64(3),
                atom: "a".to_string(),
            }],
        );
        assert_eq!(
            complement.render(),
            "w = (2^4-1)*(1-c) [complement]; a = 3*(1-c)"
        );
        assert_eq!(MaskPolarity::parse("normal"), Some(MaskPolarity::Direct));
        assert_eq!(MaskPolarity::parse("neg"), Some(MaskPolarity::Complement));
        assert_eq!(MaskPolarity::parse("other"), None);
    }

    #[test]
    fn pseudo_mersenne_derivation_is_bounded_and_refuses_powers_of_two() {
        let budget = NormalFormBudget::default();
        let (bits, radix, delta) =
            derive_pseudo_mersenne(&ExactInt::from_i64(251), &budget).unwrap();
        assert_eq!(bits, 8);
        assert_eq!(radix, ExactInt::from_i64(256));
        assert_eq!(delta, ExactInt::from_i64(5));
        assert!(matches!(
            derive_pseudo_mersenne(&ExactInt::from_i64(256), &budget),
            Err(NormalFormRefusal::PseudoMersenneNotRepresentable { .. })
        ));
        assert!(matches!(
            derive_pseudo_mersenne(&ExactInt::from_i64(0), &budget),
            Err(NormalFormRefusal::ModulusNotPositive { .. })
        ));
    }

    #[test]
    fn correction_classes_format_deterministically() {
        assert_eq!(CorrectionClass::none().token(), "none");
        assert_eq!(CorrectionClass::add_one().token(), "add-modulus:1");
        assert_eq!(
            CorrectionClass::subtract_one().token(),
            "subtract-modulus:1"
        );
        assert_eq!(CorrectionClass::either_one().token(), "either-modulus:1");
        assert_eq!(
            CorrectionClass::conditional_select_one().token(),
            "conditional-select:1"
        );
        assert_eq!(CorrectionClass::Fold.token(), "fold");
    }

    #[test]
    fn exact_relation_certifier_accepts_a_consequence_and_refuses_pointwise_model() {
        let semantics = MachineSemantics::new(vec![small(&[("x", 1), ("y", -1)], 0)]);
        let consequence = small(&[("x", 1), ("y", -1)], 0);
        let evidence = certify_relation(&semantics, &consequence, &Budgets::default()).unwrap();
        assert!(matches!(
            evidence,
            VerificationEvidence::ExactLinearSpan { .. }
        ));
        let unrelated = small(&[("x", 1), ("y", -1), ("z", -1)], 0);
        let refusal = certify_relation(&semantics, &unrelated, &Budgets::default()).unwrap_err();
        assert!(matches!(
            refusal,
            NormalFormRefusal::RelationNotCertified {
                reason: RelationRefusalReason::NotEntailed { .. },
                ..
            }
        ));
    }
}
