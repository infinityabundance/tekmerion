//! The certificate checker: a small, auditable replay boundary.
//!
//! This module depends only on [`super::expr`] and its certificate data types.
//! It deliberately does not import the inference modules (`lift`, `sum`,
//! `defect`, `eliminate`) or the emitter.

use super::certification::{CertificationLevel, CertificationWitness};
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
    /// [`CertificationLevel::CertifiedDerivation`] (T11.60.7.1).
    ///
    /// An `EliminationCertificate` is publicly constructible, so holding one is
    /// not evidence; the witness is minted only after [`Self::check`] succeeds.
    pub fn certify(&self) -> Result<CertificationWitness, CertificateError> {
        self.check()?;
        Ok(CertificationWitness::mint())
    }

    /// The level this certificate has actually earned: a successful replay is a
    /// certified derivation, otherwise the record remains a derived candidate.
    pub fn certification_level(&self) -> CertificationLevel {
        match self.check() {
            Ok(()) => CertificationLevel::CertifiedDerivation,
            Err(_) => CertificationLevel::DerivedCandidate,
        }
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
