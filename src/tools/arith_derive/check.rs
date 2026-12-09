//! The certificate checker: a small, auditable replay boundary.
//!
//! This module depends only on [`super::expr`] and [`super::certification`]
//! (the certificate data and witness types it mints).  It deliberately does
//! not import the inference modules (`lift`, `sum`, `defect`, `eliminate`) or
//! the emitter.

use super::certification::{
    digest_parts, encode_base_poly, encode_quantity, push_field, relation_digest,
    CertificationLevel, CertificationWitness, DiscoveryLabel, ELIMINATION_CHECKER_IDENTITY,
};
use super::expr::{
    BasePoly, LinearEquation, ProductSemantics, ProductTerm, Quantity, SignedProductSign,
};

/// The equations that were substituted, in order, followed by the multiplier
/// applied to each and the resulting identity.  A certificate is data: the
/// checker replays it and never trusts the constructor that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateEquation {
    pub label: String,
    pub terms: Vec<CertificateTerm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateTerm {
    pub quantity: Quantity,
    pub coefficient: BasePoly,
}

impl CertificateEquation {
    pub(crate) fn from_relation(
        label: impl Into<String>,
        relation: &LinearEquation,
    ) -> CertificateEquation {
        CertificateEquation {
            label: label.into(),
            terms: relation
                .quantity_terms()
                .map(|(quantity, coefficient)| CertificateTerm {
                    quantity: quantity.clone(),
                    coefficient: coefficient.clone(),
                })
                .collect(),
        }
    }

    pub(crate) fn to_relation(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        for term in &self.terms {
            relation.add_term(term.quantity.clone(), term.coefficient.clone());
        }
        relation
    }

    /// The recorded terms as a linear relation (a public replay for checkers
    /// outside this module).
    pub fn relation(&self) -> LinearEquation {
        self.to_relation()
    }
}

/// A side condition the composition carries.  The checker validates each one;
/// an omitted or contradicted condition is a refused certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SideCondition {
    /// The positional base is `2^base_bits`.
    LimbBase { base_bits: u32 },
    /// An operand is a `width`-bit word (so its limb sum fits the base).
    OperandWidth { quantity: Quantity, width: u32 },
    /// Whether the pre-loop carry is established to be zero.  If it is, the
    /// term must be absent from the result; if it is not, it must be retained.
    InitialCarry { carry: Quantity, established: bool },
    /// A widening product and the interpretation its low/high words were decoded
    /// with (T11.24.3).  A signed product must carry the `-B^2*sigma` correction
    /// channel in the certificate's equations; an unsigned product must not.
    ProductSemantics {
        product: ProductTerm,
        high: String,
        semantics: ProductSemantics,
    },
}

/// Why a certificate does not replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificateError {
    Empty,
    ArityMismatch {
        equations: usize,
        multipliers: usize,
    },
    EliminatedNotShared {
        quantity: Quantity,
    },
    EliminatedNotCancelled {
        quantity: Quantity,
    },
    EliminatedStillInResult {
        quantity: Quantity,
    },
    ResultMismatch,
    SideCondition {
        detail: String,
    },
}

impl std::fmt::Display for CertificateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CertificateError::Empty => write!(f, "the certificate has no equations"),
            CertificateError::ArityMismatch {
                equations,
                multipliers,
            } => write!(f, "{equations} equation(s) but {multipliers} multiplier(s)"),
            CertificateError::EliminatedNotShared { quantity } => write!(
                f,
                "{} is claimed eliminated but appears in fewer than two equations",
                quantity.render()
            ),
            CertificateError::EliminatedNotCancelled { quantity } => write!(
                f,
                "the coefficient of {} does not cancel",
                quantity.render()
            ),
            CertificateError::EliminatedStillInResult { quantity } => write!(
                f,
                "the eliminated {} still appears in the result",
                quantity.render()
            ),
            CertificateError::ResultMismatch => write!(
                f,
                "the substituted equations do not reproduce the stated result"
            ),
            CertificateError::SideCondition { detail } => {
                write!(f, "side condition failed: {detail}")
            }
        }
    }
}

/// A checkable elimination record (T11.20.4): the substituted equations, the
/// coefficient vector (polynomial multipliers in `B`), the eliminated
/// quantities, the resulting identity, and the side conditions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EliminationCertificate {
    pub base_bits: u32,
    pub equations: Vec<CertificateEquation>,
    pub multipliers: Vec<BasePoly>,
    pub eliminated: Vec<Quantity>,
    pub result: CertificateEquation,
    pub side_conditions: Vec<SideCondition>,
}

impl EliminationCertificate {
    /// Replay the certificate and, only on success, mint the witness that can
    /// raise a [`super::certification::DiscoveryLabel`] to
    /// [`CertificationLevel::CertifiedDerivation`] (T11.60.7.1, T11.61.1.1).
    ///
    /// An `EliminationCertificate` is publicly constructible, so holding one is
    /// not evidence; the witness is minted only after [`Self::check`] succeeds,
    /// and it is bound to the *result relation this checker actually verified*
    /// together with the certificate's context, its own digest, and this
    /// checker's identity.  A witness for one relation therefore cannot promote
    /// an unrelated candidate, and a witness for one context or certificate
    /// cannot promote a candidate claiming another (T11.62.6.1).
    pub fn certify(&self) -> Result<CertificationWitness, CertificateError> {
        self.check()?;
        let relation = self.result.to_relation();
        let context = self.context_digest();
        Ok(CertificationWitness::mint(
            relation_digest(&relation),
            context.clone(),
            self.certificate_digest(&context),
            ELIMINATION_CHECKER_IDENTITY,
        ))
    }

    /// A candidate label bound to the **whole** object this certificate names:
    /// its result relation, its context, the certificate digest and the checker
    /// identity.
    ///
    /// It is still only a candidate — binding is a claim, and a later
    /// [`super::certification::DiscoveryLabel::certified_derivation`] refuses a
    /// witness whose relation, context or certificate differs from the claim.
    /// A certificate that does not replay can still name a candidate; the
    /// promotion is where the check is demanded.
    pub fn candidate_label(&self) -> DiscoveryLabel {
        let relation = self.result.to_relation();
        let context = self.context_digest();
        DiscoveryLabel::for_checked_object(
            relation_digest(&relation),
            context.clone(),
            self.certificate_digest(&context),
            ELIMINATION_CHECKER_IDENTITY,
        )
    }

    /// The **algebraic** certification level this certificate has actually
    /// earned: a successful replay is a certified derivation, otherwise the
    /// record remains a derived candidate.
    ///
    /// This is the algebraic dimension only.  It does not claim machine-code
    /// correctness, so it is not an accepted proof (T11.61.1.2).
    pub fn certification_level(&self) -> CertificationLevel {
        match self.check() {
            Ok(()) => CertificationLevel::CertifiedDerivation,
            Err(_) => CertificationLevel::DerivedCandidate,
        }
    }

    /// Digest of everything the replay checked except the result relation: the
    /// limb base, the substituted equations, the multipliers, the eliminated
    /// quantities and the side conditions.
    ///
    /// Every field is encoded explicitly and length-prefixed (T11.63.2): no
    /// `Debug` output, so the digest does not move when a derive or field order
    /// changes.
    fn context_digest(&self) -> String {
        let mut parts = Vec::new();
        parts.push(format!("base_bits={}", self.base_bits));
        for equation in &self.equations {
            parts.push(format!("equation_label={}", equation.label));
            parts.push(format!(
                "equation_relation={}",
                relation_digest(&equation.to_relation())
            ));
        }
        for multiplier in &self.multipliers {
            parts.push(format!("multiplier={}", encode_base_poly(multiplier)));
        }
        for quantity in &self.eliminated {
            parts.push(format!("eliminated={}", encode_quantity(quantity)));
        }
        for condition in &self.side_conditions {
            parts.push(format!(
                "side_condition={}",
                encode_side_condition(condition)
            ));
        }
        digest_parts("tekmerion.elimination.context.v2", &parts)
    }

    /// Digest of the whole certificate, including the result relation and the
    /// checker identity, given its already-computed context digest.
    fn certificate_digest(&self, context: &str) -> String {
        let parts = vec![
            format!("checker={ELIMINATION_CHECKER_IDENTITY}"),
            format!("context={context}"),
            format!("result={}", relation_digest(&self.result.to_relation())),
        ];
        digest_parts("tekmerion.elimination.certificate.v2", &parts)
    }

    /// Replay the certificate from its own data.  The search that produced it
    /// is untrusted; this check is the boundary.
    pub fn check(&self) -> Result<(), CertificateError> {
        if self.equations.is_empty() {
            return Err(CertificateError::Empty);
        }
        if self.equations.len() != self.multipliers.len() {
            return Err(CertificateError::ArityMismatch {
                equations: self.equations.len(),
                multipliers: self.multipliers.len(),
            });
        }
        let relations: Vec<LinearEquation> = self
            .equations
            .iter()
            .map(CertificateEquation::to_relation)
            .collect();
        let mut combined = LinearEquation::zero();
        for (relation, multiplier) in relations.iter().zip(&self.multipliers) {
            combined = combined.add(&relation.scale(multiplier));
        }
        let result = self.result.to_relation();
        for quantity in &self.eliminated {
            let appearances = relations
                .iter()
                .filter(|relation| relation.coefficient(quantity).is_some())
                .count();
            if appearances < 2 {
                return Err(CertificateError::EliminatedNotShared {
                    quantity: quantity.clone(),
                });
            }
            if combined.coefficient(quantity).is_some() {
                return Err(CertificateError::EliminatedNotCancelled {
                    quantity: quantity.clone(),
                });
            }
            if result.coefficient(quantity).is_some() {
                return Err(CertificateError::EliminatedStillInResult {
                    quantity: quantity.clone(),
                });
            }
        }
        if !combined.same_as(&result) {
            return Err(CertificateError::ResultMismatch);
        }
        for condition in &self.side_conditions {
            match condition {
                SideCondition::LimbBase { base_bits } => {
                    if *base_bits != self.base_bits || *base_bits == 0 {
                        return Err(CertificateError::SideCondition {
                            detail: format!(
                                "limb base records {base_bits} bits but the certificate asserts {} bits",
                                self.base_bits
                            ),
                        });
                    }
                }
                SideCondition::OperandWidth { quantity, width } => {
                    if *width != self.base_bits {
                        return Err(CertificateError::SideCondition {
                            detail: format!(
                                "{} has width {width} but the base is {} bits",
                                quantity.render(),
                                self.base_bits
                            ),
                        });
                    }
                }
                SideCondition::InitialCarry { carry, established } => {
                    let present = result.coefficient(carry).is_some();
                    if *established && present {
                        return Err(CertificateError::SideCondition {
                            detail: format!(
                                "{} is established zero but still appears in the result",
                                carry.render()
                            ),
                        });
                    }
                    if !*established && !present {
                        return Err(CertificateError::SideCondition {
                            detail: format!(
                                "{} is not established but was dropped from the result",
                                carry.render()
                            ),
                        });
                    }
                }
                SideCondition::ProductSemantics {
                    product,
                    high,
                    semantics,
                } => {
                    if product.semantics != *semantics {
                        return Err(CertificateError::SideCondition {
                            detail: format!(
                                "the product atom records {:?} but the certificate declares {:?}",
                                product.semantics, semantics
                            ),
                        });
                    }
                    if semantics.width() != self.base_bits {
                        return Err(CertificateError::SideCondition {
                            detail: format!(
                                "the product width {} disagrees with the base {} bits",
                                semantics.width(),
                                self.base_bits
                            ),
                        });
                    }
                    let sign = Quantity::ProductSign(SignedProductSign::new(
                        high.clone(),
                        semantics.width(),
                    ));
                    let present = relations
                        .iter()
                        .any(|relation| relation.coefficient(&sign).is_some());
                    match semantics {
                        ProductSemantics::Signed { .. } if !present => {
                            return Err(CertificateError::SideCondition {
                                detail: format!(
                                    "the signed product {}*{} omits the B^2*{} correction",
                                    product.left,
                                    product.right,
                                    sign.render()
                                ),
                            });
                        }
                        ProductSemantics::Unsigned { .. } if present => {
                            return Err(CertificateError::SideCondition {
                                detail: format!(
                                    "the unsigned product {}*{} carries a signed correction",
                                    product.left, product.right
                                ),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}

/// A canonical, length-prefixed encoding of a side condition.
///
/// Each variant is tagged explicitly and every field is length-prefixed, so the
/// digest never falls back to `Debug` and does not move when a derive or field
/// order changes (T11.63.2).
fn encode_side_condition(condition: &SideCondition) -> String {
    let mut out = String::from("side-condition");
    match condition {
        SideCondition::LimbBase { base_bits } => {
            push_field(&mut out, "limb-base");
            push_field(&mut out, &base_bits.to_string());
        }
        SideCondition::OperandWidth { quantity, width } => {
            push_field(&mut out, "operand-width");
            push_field(&mut out, &encode_quantity(quantity));
            push_field(&mut out, &width.to_string());
        }
        SideCondition::InitialCarry { carry, established } => {
            push_field(&mut out, "initial-carry");
            push_field(&mut out, &encode_quantity(carry));
            push_field(
                &mut out,
                if *established {
                    "established"
                } else {
                    "retained"
                },
            );
        }
        SideCondition::ProductSemantics {
            product,
            high,
            semantics,
        } => {
            push_field(&mut out, "product-semantics");
            push_field(&mut out, &product.render());
            push_field(&mut out, high);
            push_field(
                &mut out,
                if semantics.is_signed() {
                    "signed"
                } else {
                    "unsigned"
                },
            );
            push_field(&mut out, &semantics.width().to_string());
        }
    }
    out
}
