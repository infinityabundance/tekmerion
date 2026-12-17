//! Sparse per-limb compact certificate for arithmetic constructions (T11.112.9).
//!
//! The width-general Montgomery development constructor currently carries every
//! derived theorem of a width in one proof state; measured peak memory rises
//! with a local exponent of ~3.9 at widths 8→9 (XCII.695).  Holding every
//! derived theorem scales badly once widths approach RSA-sized limb counts.
//!
//! This module is the structural counterpart: a **compact certificate** is a
//! sparse list of independent per-limb local obligations plus explicit
//! adjacent-link obligations.  Each local obligation carries only its boundary
//! state (limb word, carry/borrow value and bound, weight index, modulus
//! relation and side conditions) and the exact local arithmetic relation it
//! claims.  A checker replays one obligation at a time and retains only the
//! current boundary; it never stores a list of intermediate derived theorems.
//!
//! This is a deterministic structural/prototype checker, **not** a HOL Light
//! kernel proof and **not** a measured RSA memory prediction.  The synthetic
//! modulus family (`2^32 + 2n + 1`) matches the development constructor's
//! width family only so that widths 4..9 and 10..16 can be exercised as
//! certificate data.
//!
//! The checker refuses:
//!  * missing adjacent links ([`CompactCertificateRefusal::MissingLink`]);
//!  * links or local steps spanning more than one limb/weight
//!    ([`CompactCertificateRefusal::OverbroadLink`],
//!    [`CompactCertificateRefusal::OverbroadLocalStep`]);
//!  * adjacent carry, weight, word, limb-index or modulus-relation mismatches;
//!  * overbroad or failed side conditions; and
//!  * malformed or non-canonical serialization.

use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Write as _;

/// The limb base is `2^64` in this synthetic local model.
pub const LIMB_BITS: u32 = 64;
/// The limb base as a wide integer.
pub const LIMB_BASE: u128 = 1u128 << 64;
/// The largest carry bound accepted by the synthetic local side-condition
/// policy.  A bound above this is overbroad and refused.
pub const LOCAL_CARRY_BOUND_LIMIT: u64 = 4;
/// Canonical serialization header.
pub const CERTIFICATE_SCHEMA: &str = "TEKMERION_COMPACT_CERTIFICATE_V1";

/// The synthetic modulus of width `n`: `2^32 + 2n + 1` (the XCII.695 family).
///
/// The arithmetic is ordinary Rust integer arithmetic, not a proof claim.
pub fn synthetic_modulus(width: usize) -> Result<u64, CompactCertificateRefusal> {
    if width == 0 {
        return Err(CompactCertificateRefusal::EmptyCertificate);
    }
    let doubled = (width as u64)
        .checked_mul(2)
        .ok_or(CompactCertificateRefusal::WidthOverflow { width })?;
    let modulus = (1u64 << 32)
        .checked_add(doubled)
        .and_then(|value| value.checked_add(1))
        .ok_or(CompactCertificateRefusal::WidthOverflow { width })?;
    Ok(modulus)
}

/// Multiplicative inverse of an odd `u64` modulo `2^64` (Newton iteration).
pub fn inverse_odd_u64(value: u64) -> u64 {
    let mut inverse = 1u64;
    for _ in 0..6 {
        inverse = inverse.wrapping_mul(2u64.wrapping_sub(value.wrapping_mul(inverse)));
    }
    inverse
}

/// The modulus relation carried by every limb boundary: `modulus` is odd and
/// `modulus * inverse == 1 (mod 2^base_bits)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LimbModulusRelation {
    pub modulus: u64,
    pub inverse: u64,
    pub base_bits: u32,
}

impl LimbModulusRelation {
    /// The synthetic relation for a width (same modulus family as XCII.695).
    pub fn synthetic(width: usize) -> Result<Self, CompactCertificateRefusal> {
        let modulus = synthetic_modulus(width)?;
        Ok(LimbModulusRelation {
            modulus,
            inverse: inverse_odd_u64(modulus),
            base_bits: LIMB_BITS,
        })
    }

    /// Check the relation itself (base width, oddness, inverse identity).
    pub fn check(&self) -> Result<(), CompactCertificateRefusal> {
        if self.base_bits != LIMB_BITS {
            return Err(CompactCertificateRefusal::UnsupportedBaseBits {
                bits: self.base_bits,
            });
        }
        if self.modulus % 2 == 0 {
            return Err(CompactCertificateRefusal::ModulusNotOdd {
                modulus: self.modulus,
            });
        }
        if self.modulus.wrapping_mul(self.inverse) != 1 {
            return Err(CompactCertificateRefusal::InverseIdentityFailed {
                modulus: self.modulus,
                inverse: self.inverse,
            });
        }
        Ok(())
    }
}

/// A typed local side condition carried by a limb boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimbSideCondition {
    /// `word < 2^64`.
    WordBelowBase,
    /// The boundary carry/borrow is at most `bound`, and that bound is policy
    /// admissible (`<= LOCAL_CARRY_BOUND_LIMIT`).
    CarryWithinBound { bound: u64 },
    /// The boundary weight index is within the chain width (`weight <= width`).
    WeightWithinWidth { width: usize },
    /// The modulus is odd.
    ModulusOdd,
    /// `modulus * inverse == 1 (mod 2^64)`.
    InverseIdentity,
}

impl LimbSideCondition {
    fn token(self) -> String {
        match self {
            LimbSideCondition::WordBelowBase => "word-below-base".to_string(),
            LimbSideCondition::CarryWithinBound { bound } => format!("carry-bound:{bound}"),
            LimbSideCondition::WeightWithinWidth { width } => {
                format!("weight-within-width:{width}")
            }
            LimbSideCondition::ModulusOdd => "modulus-odd".to_string(),
            LimbSideCondition::InverseIdentity => "inverse-identity".to_string(),
        }
    }

    fn parse(token: &str) -> Result<Self, String> {
        if token == "word-below-base" {
            return Ok(LimbSideCondition::WordBelowBase);
        }
        if token == "modulus-odd" {
            return Ok(LimbSideCondition::ModulusOdd);
        }
        if token == "inverse-identity" {
            return Ok(LimbSideCondition::InverseIdentity);
        }
        if let Some(rest) = token.strip_prefix("carry-bound:") {
            let bound = rest
                .parse::<u64>()
                .map_err(|_| format!("invalid carry-bound side condition `{token}`"))?;
            return Ok(LimbSideCondition::CarryWithinBound { bound });
        }
        if let Some(rest) = token.strip_prefix("weight-within-width:") {
            let width = rest
                .parse::<usize>()
                .map_err(|_| format!("invalid weight-within-width side condition `{token}`"))?;
            return Ok(LimbSideCondition::WeightWithinWidth { width });
        }
        Err(format!("unknown side condition `{token}`"))
    }
}

/// A single limb boundary state.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LimbBoundary {
    pub limb_index: usize,
    pub weight_index: usize,
    pub word: u64,
    pub carry: u64,
    pub carry_bound: u64,
    pub modulus_relation: LimbModulusRelation,
    pub side_conditions: BTreeSet<LimbSideCondition>,
}

impl LimbBoundary {
    fn required_conditions(
        width: usize,
        bound: u64,
        relation: &LimbModulusRelation,
    ) -> BTreeSet<LimbSideCondition> {
        let mut conditions = BTreeSet::new();
        conditions.insert(LimbSideCondition::WordBelowBase);
        conditions.insert(LimbSideCondition::CarryWithinBound { bound });
        conditions.insert(LimbSideCondition::WeightWithinWidth { width });
        conditions.insert(LimbSideCondition::ModulusOdd);
        conditions.insert(LimbSideCondition::InverseIdentity);
        if relation.modulus % 2 == 0 {
            conditions.remove(&LimbSideCondition::ModulusOdd);
        }
        conditions
    }
}

/// The exact local arithmetic operation: one widening multiply-accumulate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimbLocalOperation {
    pub left: u64,
    pub right: u64,
}

/// One independently checkable local limb obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalLimbStep {
    pub chain: usize,
    pub limb: usize,
    pub before: LimbBoundary,
    pub after: LimbBoundary,
    pub operation: LimbLocalOperation,
}

/// One explicit chain/link obligation between adjacent limb obligations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalLinkObligation {
    pub chain: usize,
    pub from_limb: usize,
    pub to_limb: usize,
    pub shared_weight: usize,
    pub shared_carry: u64,
    pub shared_carry_bound: u64,
    pub shared_modulus: u64,
    pub shared_inverse: u64,
}

/// A sparse compact certificate: local limb obligations plus explicit links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactCertificate {
    pub width: usize,
    pub chains: usize,
    pub modulus_relation: LimbModulusRelation,
    pub local_steps: Vec<LocalLimbStep>,
    pub links: Vec<LocalLinkObligation>,
}

/// Why a compact certificate is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactCertificateRefusal {
    EmptyCertificate,
    WidthOverflow {
        width: usize,
    },
    WidthMismatch {
        expected: usize,
        found: usize,
    },
    UnsupportedBaseBits {
        bits: u32,
    },
    ModulusNotOdd {
        modulus: u64,
    },
    InverseIdentityFailed {
        modulus: u64,
        inverse: u64,
    },
    ChainCountMismatch {
        declared: usize,
        found: usize,
    },
    MissingChain {
        chain: usize,
    },
    UnknownChain {
        chain: usize,
        chains: usize,
    },
    DuplicateStep {
        chain: usize,
        limb: usize,
    },
    NonCanonicalOrder {
        kind: &'static str,
        index: usize,
    },
    StepLimbMismatch {
        chain: usize,
        expected_limb: usize,
        found_limb: usize,
    },
    OverbroadLocalStep {
        chain: usize,
        limb: usize,
        before_weight: usize,
        after_weight: usize,
    },
    LimbBoundaryMismatch {
        chain: usize,
        limb: usize,
        field: &'static str,
        expected: String,
        found: String,
    },
    LocalEquationMismatch {
        chain: usize,
        limb: usize,
        lhs: u128,
        rhs: u128,
    },
    CarryBoundExceeded {
        chain: usize,
        limb: usize,
        carry: u64,
        bound: u64,
    },
    SideConditionFailed {
        chain: usize,
        limb: usize,
        condition: String,
        detail: String,
    },
    OverbroadSideCondition {
        chain: usize,
        limb: usize,
        condition: String,
        bound: u64,
        limit: u64,
    },
    ModulusRelationMismatch {
        chain: usize,
        limb: usize,
        field: &'static str,
        expected: String,
        found: String,
    },
    MissingLink {
        chain: usize,
        from_limb: usize,
        to_limb: usize,
    },
    OverbroadLink {
        chain: usize,
        from_limb: usize,
        to_limb: usize,
    },
    LinkEndpointMismatch {
        chain: usize,
        expected_from: usize,
        expected_to: usize,
        found_from: usize,
        found_to: usize,
    },
    DuplicateLink {
        chain: usize,
        from_limb: usize,
        to_limb: usize,
    },
    LinkOrderMismatch {
        index: usize,
    },
    UnknownLinkEndpoint {
        chain: usize,
        from_limb: usize,
        to_limb: usize,
    },
    CarryMismatch {
        chain: usize,
        limb: usize,
        field: &'static str,
        expected: u64,
        found: u64,
    },
    WeightMismatch {
        chain: usize,
        limb: usize,
        expected: usize,
        found: usize,
    },
    BoundaryWordMismatch {
        chain: usize,
        limb: usize,
        expected: u64,
        found: u64,
    },
    SerializationMalformed {
        line: usize,
        detail: String,
    },
    SerializationMismatch {
        detail: String,
    },
}

impl fmt::Display for CompactCertificateRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompactCertificateRefusal::EmptyCertificate => {
                write!(f, "the certificate is empty")
            }
            CompactCertificateRefusal::WidthOverflow { width } => {
                write!(f, "width {width} overflows the synthetic modulus family")
            }
            CompactCertificateRefusal::WidthMismatch { expected, found } => {
                write!(f, "width mismatch: expected {expected}, found {found}")
            }
            CompactCertificateRefusal::UnsupportedBaseBits { bits } => {
                write!(
                    f,
                    "unsupported limb base bits {bits} (expected {LIMB_BITS})"
                )
            }
            CompactCertificateRefusal::ModulusNotOdd { modulus } => {
                write!(f, "modulus {modulus} is not odd")
            }
            CompactCertificateRefusal::InverseIdentityFailed { modulus, inverse } => {
                write!(
                    f,
                    "modulus {modulus} * inverse {inverse} != 1 (mod 2^{LIMB_BITS})"
                )
            }
            CompactCertificateRefusal::ChainCountMismatch { declared, found } => {
                write!(f, "declared {declared} chains but found {found}")
            }
            CompactCertificateRefusal::MissingChain { chain } => {
                write!(f, "chain {chain} has no local obligations")
            }
            CompactCertificateRefusal::UnknownChain { chain, chains } => {
                write!(f, "chain {chain} is outside the declared {chains} chains")
            }
            CompactCertificateRefusal::DuplicateStep { chain, limb } => {
                write!(f, "duplicate local step at chain {chain} limb {limb}")
            }
            CompactCertificateRefusal::NonCanonicalOrder { kind, index } => {
                write!(f, "{kind} order is not canonical at index {index}")
            }
            CompactCertificateRefusal::StepLimbMismatch {
                chain,
                expected_limb,
                found_limb,
            } => write!(
                f,
                "chain {chain}: expected limb {expected_limb}, found {found_limb}"
            ),
            CompactCertificateRefusal::OverbroadLocalStep {
                chain,
                limb,
                before_weight,
                after_weight,
            } => write!(
                f,
                "chain {chain} limb {limb}: local step spans weights \
                 {before_weight}->{after_weight} (overbroad; must be exactly 1)"
            ),
            CompactCertificateRefusal::LimbBoundaryMismatch {
                chain,
                limb,
                field,
                expected,
                found,
            } => write!(
                f,
                "chain {chain} limb {limb}: boundary {field} mismatch \
                 expected={expected} found={found}"
            ),
            CompactCertificateRefusal::LocalEquationMismatch {
                chain,
                limb,
                lhs,
                rhs,
            } => write!(
                f,
                "chain {chain} limb {limb}: local equation mismatch \
                 lhs={lhs} rhs={rhs}"
            ),
            CompactCertificateRefusal::CarryBoundExceeded {
                chain,
                limb,
                carry,
                bound,
            } => write!(
                f,
                "chain {chain} limb {limb}: carry {carry} exceeds bound {bound}"
            ),
            CompactCertificateRefusal::SideConditionFailed {
                chain,
                limb,
                condition,
                detail,
            } => write!(
                f,
                "chain {chain} limb {limb}: side condition {condition} failed: {detail}"
            ),
            CompactCertificateRefusal::OverbroadSideCondition {
                chain,
                limb,
                condition,
                bound,
                limit,
            } => write!(
                f,
                "chain {chain} limb {limb}: side condition {condition} bound {bound} \
                 is overbroad (limit {limit})"
            ),
            CompactCertificateRefusal::ModulusRelationMismatch {
                chain,
                limb,
                field,
                expected,
                found,
            } => write!(
                f,
                "chain {chain} limb {limb}: modulus relation {field} mismatch \
                 expected={expected} found={found}"
            ),
            CompactCertificateRefusal::MissingLink {
                chain,
                from_limb,
                to_limb,
            } => write!(f, "chain {chain}: missing link {from_limb}->{to_limb}"),
            CompactCertificateRefusal::OverbroadLink {
                chain,
                from_limb,
                to_limb,
            } => write!(
                f,
                "chain {chain}: overbroad link {from_limb}->{to_limb} \
                 (must connect adjacent limbs)"
            ),
            CompactCertificateRefusal::LinkEndpointMismatch {
                chain,
                expected_from,
                expected_to,
                found_from,
                found_to,
            } => write!(
                f,
                "chain {chain}: expected link {expected_from}->{expected_to}, \
                 found {found_from}->{found_to}"
            ),
            CompactCertificateRefusal::DuplicateLink {
                chain,
                from_limb,
                to_limb,
            } => write!(f, "chain {chain}: duplicate link {from_limb}->{to_limb}"),
            CompactCertificateRefusal::LinkOrderMismatch { index } => {
                write!(f, "link order is not canonical at index {index}")
            }
            CompactCertificateRefusal::UnknownLinkEndpoint {
                chain,
                from_limb,
                to_limb,
            } => write!(
                f,
                "chain {chain}: link {from_limb}->{to_limb} has no matching local step"
            ),
            CompactCertificateRefusal::CarryMismatch {
                chain,
                limb,
                field,
                expected,
                found,
            } => write!(
                f,
                "chain {chain} limb {limb}: carry {field} mismatch \
                 expected={expected} found={found}"
            ),
            CompactCertificateRefusal::WeightMismatch {
                chain,
                limb,
                expected,
                found,
            } => write!(
                f,
                "chain {chain} limb {limb}: weight mismatch expected={expected} found={found}"
            ),
            CompactCertificateRefusal::BoundaryWordMismatch {
                chain,
                limb,
                expected,
                found,
            } => write!(
                f,
                "chain {chain} limb {limb}: boundary word mismatch \
                 expected={expected} found={found}"
            ),
            CompactCertificateRefusal::SerializationMalformed { line, detail } => {
                write!(f, "serialization malformed at line {line}: {detail}")
            }
            CompactCertificateRefusal::SerializationMismatch { detail } => {
                write!(f, "serialization mismatch: {detail}")
            }
        }
    }
}

/// Structural footprint of the streaming checker.  These are counts of values
/// retained by the checker, not a memory measurement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SparseCheckFootprint {
    pub max_live_boundaries: usize,
    pub max_live_local_steps: usize,
    pub max_live_links: usize,
    pub retained_derived_theorems: usize,
}

/// Per-chain counter summary returned by the streaming checker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainCheckSummary {
    pub chain: usize,
    pub steps: usize,
    pub links: usize,
}

/// Result of checking a compact certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedCompactCertificate {
    pub width: usize,
    pub chains: usize,
    pub local_steps_checked: usize,
    pub links_checked: usize,
    pub footprint: SparseCheckFootprint,
}

/// Deterministic serialization size accounting (bytes/counts only, not RAM).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateSizeAccounting {
    pub width: usize,
    pub chains: usize,
    pub local_steps: usize,
    pub link_obligations: usize,
    pub boundary_records: usize,
    pub unique_boundary_records: usize,
    pub serialized_bytes: usize,
    pub serialized_lines: usize,
    pub header_bytes: usize,
    pub local_step_bytes: usize,
    pub link_bytes: usize,
    pub derived_theorem_records: usize,
}

/// A streaming per-chain checker.  It retains at most one boundary, one local
/// step and one link at a time; it never collects intermediate theorems.
#[derive(Debug, Clone)]
pub struct LimbChainChecker {
    chain: usize,
    width: usize,
    modulus_relation: LimbModulusRelation,
    expected_limb: usize,
    current: Option<LimbBoundary>,
    steps_checked: usize,
    links_checked: usize,
    max_live_boundaries: usize,
    max_live_local_steps: usize,
    max_live_links: usize,
}

impl LimbChainChecker {
    pub fn new(chain: usize, width: usize, modulus_relation: LimbModulusRelation) -> Self {
        LimbChainChecker {
            chain,
            width,
            modulus_relation,
            expected_limb: 0,
            current: None,
            steps_checked: 0,
            links_checked: 0,
            max_live_boundaries: 0,
            max_live_local_steps: 0,
            max_live_links: 0,
        }
    }

    /// The number of boundary states currently retained (0 or 1).
    pub fn live_boundaries(&self) -> usize {
        if self.current.is_some() {
            1
        } else {
            0
        }
    }

    fn validate_boundary(
        &self,
        limb: usize,
        boundary: &LimbBoundary,
    ) -> Result<(), CompactCertificateRefusal> {
        if boundary.modulus_relation != self.modulus_relation {
            return Err(CompactCertificateRefusal::ModulusRelationMismatch {
                chain: self.chain,
                limb,
                field: "relation",
                expected: format!("{:?}", self.modulus_relation),
                found: format!("{:?}", boundary.modulus_relation),
            });
        }
        let required = LimbBoundary::required_conditions(
            self.width,
            boundary.carry_bound,
            &self.modulus_relation,
        );
        for condition in required {
            if !boundary.side_conditions.contains(&condition) {
                return Err(CompactCertificateRefusal::SideConditionFailed {
                    chain: self.chain,
                    limb,
                    condition: condition.token(),
                    detail: "required side condition is absent".to_string(),
                });
            }
        }
        for condition in &boundary.side_conditions {
            match *condition {
                LimbSideCondition::WordBelowBase => {
                    if u128::from(boundary.word) >= LIMB_BASE {
                        return Err(CompactCertificateRefusal::SideConditionFailed {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            detail: format!("word {} is not below base", boundary.word),
                        });
                    }
                }
                LimbSideCondition::CarryWithinBound { bound } => {
                    if bound > LOCAL_CARRY_BOUND_LIMIT {
                        return Err(CompactCertificateRefusal::OverbroadSideCondition {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            bound,
                            limit: LOCAL_CARRY_BOUND_LIMIT,
                        });
                    }
                    if boundary.carry_bound != bound {
                        return Err(CompactCertificateRefusal::SideConditionFailed {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            detail: format!(
                                "boundary carry_bound {} does not match condition bound {bound}",
                                boundary.carry_bound
                            ),
                        });
                    }
                    if boundary.carry > bound {
                        return Err(CompactCertificateRefusal::SideConditionFailed {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            detail: format!("carry {} exceeds bound {bound}", boundary.carry),
                        });
                    }
                }
                LimbSideCondition::WeightWithinWidth { width } => {
                    if width != self.width {
                        return Err(CompactCertificateRefusal::WidthMismatch {
                            expected: self.width,
                            found: width,
                        });
                    }
                    if boundary.weight_index > width {
                        return Err(CompactCertificateRefusal::SideConditionFailed {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            detail: format!(
                                "weight {} exceeds width {width}",
                                boundary.weight_index
                            ),
                        });
                    }
                }
                LimbSideCondition::ModulusOdd => {
                    if self.modulus_relation.modulus % 2 == 0 {
                        return Err(CompactCertificateRefusal::SideConditionFailed {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            detail: format!("modulus {} is even", self.modulus_relation.modulus),
                        });
                    }
                }
                LimbSideCondition::InverseIdentity => {
                    if self
                        .modulus_relation
                        .modulus
                        .wrapping_mul(self.modulus_relation.inverse)
                        != 1
                    {
                        return Err(CompactCertificateRefusal::SideConditionFailed {
                            chain: self.chain,
                            limb,
                            condition: condition.token(),
                            detail: "modulus inverse identity is false".to_string(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    fn check_step(&mut self, step: &LocalLimbStep) -> Result<(), CompactCertificateRefusal> {
        if step.chain != self.chain {
            return Err(CompactCertificateRefusal::UnknownChain {
                chain: step.chain,
                chains: self.chain + 1,
            });
        }
        if step.limb != self.expected_limb {
            return Err(CompactCertificateRefusal::StepLimbMismatch {
                chain: self.chain,
                expected_limb: self.expected_limb,
                found_limb: step.limb,
            });
        }
        if step.before.limb_index != step.limb
            || step.after.limb_index != step.limb.saturating_add(1)
        {
            return Err(CompactCertificateRefusal::LimbBoundaryMismatch {
                chain: self.chain,
                limb: step.limb,
                field: "limb_index",
                expected: format!("{0}->{1}", step.limb, step.limb + 1),
                found: format!("{}->{}", step.before.limb_index, step.after.limb_index),
            });
        }
        if step.after.weight_index > step.before.weight_index.saturating_add(1) {
            return Err(CompactCertificateRefusal::OverbroadLocalStep {
                chain: self.chain,
                limb: step.limb,
                before_weight: step.before.weight_index,
                after_weight: step.after.weight_index,
            });
        }
        if step.after.weight_index != step.before.weight_index + 1 {
            return Err(CompactCertificateRefusal::WeightMismatch {
                chain: self.chain,
                limb: step.limb,
                expected: step.before.weight_index + 1,
                found: step.after.weight_index,
            });
        }
        if step.after.modulus_relation != step.before.modulus_relation {
            return Err(CompactCertificateRefusal::ModulusRelationMismatch {
                chain: self.chain,
                limb: step.limb,
                field: "before/after",
                expected: format!("{:?}", step.before.modulus_relation),
                found: format!("{:?}", step.after.modulus_relation),
            });
        }
        if step.after.side_conditions != step.before.side_conditions {
            return Err(CompactCertificateRefusal::LimbBoundaryMismatch {
                chain: self.chain,
                limb: step.limb,
                field: "side_conditions",
                expected: format!("{:?}", step.before.side_conditions),
                found: format!("{:?}", step.after.side_conditions),
            });
        }
        self.validate_boundary(step.limb, &step.before)?;
        self.validate_boundary(step.limb + 1, &step.after)?;

        let lhs = u128::from(step.before.word)
            + u128::from(step.operation.left) * u128::from(step.operation.right)
            + u128::from(step.before.carry);
        let rhs = u128::from(step.after.word) + LIMB_BASE * u128::from(step.after.carry);
        if lhs != rhs {
            return Err(CompactCertificateRefusal::LocalEquationMismatch {
                chain: self.chain,
                limb: step.limb,
                lhs,
                rhs,
            });
        }
        if step.after.carry > step.after.carry_bound {
            return Err(CompactCertificateRefusal::CarryBoundExceeded {
                chain: self.chain,
                limb: step.limb,
                carry: step.after.carry,
                bound: step.after.carry_bound,
            });
        }

        if let Some(current) = &self.current {
            compare_boundaries(self.chain, step.limb, current, &step.before)?;
        }
        self.current = Some(step.after.clone());
        self.expected_limb += 1;
        self.steps_checked += 1;
        self.max_live_boundaries = self.max_live_boundaries.max(self.live_boundaries());
        self.max_live_local_steps = self.max_live_local_steps.max(1);
        Ok(())
    }

    /// Accept one local limb obligation.  Holding only the current boundary.
    pub fn accept_step(&mut self, step: &LocalLimbStep) -> Result<(), CompactCertificateRefusal> {
        self.check_step(step)
    }

    /// Accept the explicit link between the last accepted step and `next`.
    pub fn accept_link(
        &mut self,
        link: &LocalLinkObligation,
        next: &LocalLimbStep,
    ) -> Result<(), CompactCertificateRefusal> {
        if link.chain != self.chain {
            return Err(CompactCertificateRefusal::UnknownChain {
                chain: link.chain,
                chains: self.chain + 1,
            });
        }
        if link.to_limb > link.from_limb.saturating_add(1) {
            return Err(CompactCertificateRefusal::OverbroadLink {
                chain: self.chain,
                from_limb: link.from_limb,
                to_limb: link.to_limb,
            });
        }
        let last_limb =
            self.expected_limb
                .checked_sub(1)
                .ok_or(CompactCertificateRefusal::MissingLink {
                    chain: self.chain,
                    from_limb: 0,
                    to_limb: 1,
                })?;
        if link.from_limb != last_limb || link.to_limb != last_limb + 1 {
            return Err(CompactCertificateRefusal::LinkEndpointMismatch {
                chain: self.chain,
                expected_from: last_limb,
                expected_to: last_limb + 1,
                found_from: link.from_limb,
                found_to: link.to_limb,
            });
        }
        if next.chain != self.chain || next.limb != link.to_limb {
            return Err(CompactCertificateRefusal::StepLimbMismatch {
                chain: self.chain,
                expected_limb: link.to_limb,
                found_limb: next.limb,
            });
        }
        let current = self
            .current
            .as_ref()
            .ok_or(CompactCertificateRefusal::MissingLink {
                chain: self.chain,
                from_limb: last_limb,
                to_limb: last_limb + 1,
            })?;
        if link.shared_weight != current.weight_index {
            return Err(CompactCertificateRefusal::WeightMismatch {
                chain: self.chain,
                limb: link.from_limb,
                expected: current.weight_index,
                found: link.shared_weight,
            });
        }
        if link.shared_carry != current.carry {
            return Err(CompactCertificateRefusal::CarryMismatch {
                chain: self.chain,
                limb: link.from_limb,
                field: "shared_carry",
                expected: current.carry,
                found: link.shared_carry,
            });
        }
        if link.shared_carry_bound != current.carry_bound {
            return Err(CompactCertificateRefusal::CarryMismatch {
                chain: self.chain,
                limb: link.from_limb,
                field: "shared_carry_bound",
                expected: current.carry_bound,
                found: link.shared_carry_bound,
            });
        }
        if link.shared_modulus != current.modulus_relation.modulus {
            return Err(CompactCertificateRefusal::ModulusRelationMismatch {
                chain: self.chain,
                limb: link.from_limb,
                field: "shared_modulus",
                expected: current.modulus_relation.modulus.to_string(),
                found: link.shared_modulus.to_string(),
            });
        }
        if link.shared_inverse != current.modulus_relation.inverse {
            return Err(CompactCertificateRefusal::ModulusRelationMismatch {
                chain: self.chain,
                limb: link.from_limb,
                field: "shared_inverse",
                expected: current.modulus_relation.inverse.to_string(),
                found: link.shared_inverse.to_string(),
            });
        }
        compare_boundaries(self.chain, link.to_limb, current, &next.before)?;
        self.links_checked += 1;
        self.max_live_links = self.max_live_links.max(1);
        Ok(())
    }

    /// Finish the chain and return its deterministic counters.
    pub fn finish(&mut self) -> Result<ChainCheckSummary, CompactCertificateRefusal> {
        if self.steps_checked == 0 {
            return Err(CompactCertificateRefusal::MissingChain { chain: self.chain });
        }
        Ok(ChainCheckSummary {
            chain: self.chain,
            steps: self.steps_checked,
            links: self.links_checked,
        })
    }

    /// The largest counts of boundary/step/link values this checker retained.
    pub fn max_live_counts(&self) -> (usize, usize, usize) {
        (
            self.max_live_boundaries,
            self.max_live_local_steps,
            self.max_live_links,
        )
    }
}

fn compare_boundaries(
    chain: usize,
    limb: usize,
    expected: &LimbBoundary,
    found: &LimbBoundary,
) -> Result<(), CompactCertificateRefusal> {
    if expected.weight_index != found.weight_index {
        return Err(CompactCertificateRefusal::WeightMismatch {
            chain,
            limb,
            expected: expected.weight_index,
            found: found.weight_index,
        });
    }
    if expected.limb_index != found.limb_index {
        return Err(CompactCertificateRefusal::LimbBoundaryMismatch {
            chain,
            limb,
            field: "limb_index",
            expected: expected.limb_index.to_string(),
            found: found.limb_index.to_string(),
        });
    }
    if expected.word != found.word {
        return Err(CompactCertificateRefusal::BoundaryWordMismatch {
            chain,
            limb,
            expected: expected.word,
            found: found.word,
        });
    }
    if expected.carry != found.carry {
        return Err(CompactCertificateRefusal::CarryMismatch {
            chain,
            limb,
            field: "carry",
            expected: expected.carry,
            found: found.carry,
        });
    }
    if expected.carry_bound != found.carry_bound {
        return Err(CompactCertificateRefusal::CarryMismatch {
            chain,
            limb,
            field: "carry_bound",
            expected: expected.carry_bound,
            found: found.carry_bound,
        });
    }
    if expected.modulus_relation != found.modulus_relation {
        let (field, expected_value, found_value) =
            if expected.modulus_relation.modulus != found.modulus_relation.modulus {
                (
                    "modulus",
                    expected.modulus_relation.modulus.to_string(),
                    found.modulus_relation.modulus.to_string(),
                )
            } else if expected.modulus_relation.inverse != found.modulus_relation.inverse {
                (
                    "inverse",
                    expected.modulus_relation.inverse.to_string(),
                    found.modulus_relation.inverse.to_string(),
                )
            } else {
                (
                    "base_bits",
                    expected.modulus_relation.base_bits.to_string(),
                    found.modulus_relation.base_bits.to_string(),
                )
            };
        return Err(CompactCertificateRefusal::ModulusRelationMismatch {
            chain,
            limb,
            field,
            expected: expected_value,
            found: found_value,
        });
    }
    if expected.side_conditions != found.side_conditions {
        return Err(CompactCertificateRefusal::LimbBoundaryMismatch {
            chain,
            limb,
            field: "side_conditions",
            expected: format!("{:?}", expected.side_conditions),
            found: format!("{:?}", found.side_conditions),
        });
    }
    Ok(())
}

/// Build the concrete synthetic certificate for width `n` (4..9 concrete and
/// 10..16 structural exercise use this builder).  The modulus family is
/// `2^32 + 2n + 1`; each chain is a sequence of `n` limb transitions and each
/// chain has `n - 1` explicit adjacent links (`n^2` local steps, `n(n-1)`
/// links).  No HOL proof is run and no memory prediction is made.
pub fn build_synthetic_certificate(
    width: usize,
) -> Result<CompactCertificate, CompactCertificateRefusal> {
    if width == 0 {
        return Err(CompactCertificateRefusal::EmptyCertificate);
    }
    let modulus_relation = LimbModulusRelation::synthetic(width)?;
    modulus_relation.check()?;
    let modulus = modulus_relation.modulus;
    let inverse = modulus_relation.inverse;
    let carry_bound = 2u64;
    let side_conditions = LimbBoundary::required_conditions(width, carry_bound, &modulus_relation);

    let mut local_steps = Vec::with_capacity(width * width);
    let mut links = Vec::with_capacity(width * (width - 1));

    for chain in 0..width {
        let mut word = modulus.wrapping_mul(chain as u64 + 1).wrapping_add(1);
        let mut carry = 0u64;
        for limb in 0..width {
            let before = LimbBoundary {
                limb_index: limb,
                weight_index: limb,
                word,
                carry,
                carry_bound,
                modulus_relation: modulus_relation.clone(),
                side_conditions: side_conditions.clone(),
            };
            let left = modulus;
            let right = modulus.wrapping_add((limb + chain + 1) as u64);
            let operation = LimbLocalOperation { left, right };
            let total = u128::from(word) + u128::from(left) * u128::from(right) + u128::from(carry);
            let next_word = (total % LIMB_BASE) as u64;
            let next_carry = (total / LIMB_BASE) as u64;
            if next_carry > carry_bound {
                return Err(CompactCertificateRefusal::CarryBoundExceeded {
                    chain,
                    limb,
                    carry: next_carry,
                    bound: carry_bound,
                });
            }
            let after = LimbBoundary {
                limb_index: limb + 1,
                weight_index: limb + 1,
                word: next_word,
                carry: next_carry,
                carry_bound,
                modulus_relation: modulus_relation.clone(),
                side_conditions: side_conditions.clone(),
            };
            local_steps.push(LocalLimbStep {
                chain,
                limb,
                before,
                after: after.clone(),
                operation,
            });
            if limb + 1 < width {
                links.push(LocalLinkObligation {
                    chain,
                    from_limb: limb,
                    to_limb: limb + 1,
                    shared_weight: after.weight_index,
                    shared_carry: after.carry,
                    shared_carry_bound: after.carry_bound,
                    shared_modulus: modulus,
                    shared_inverse: inverse,
                });
            }
            word = next_word;
            carry = next_carry;
        }
    }

    Ok(CompactCertificate {
        width,
        chains: width,
        modulus_relation,
        local_steps,
        links,
    })
}

fn check_canonical_order(
    certificate: &CompactCertificate,
) -> Result<(), CompactCertificateRefusal> {
    let mut previous: Option<(usize, usize)> = None;
    for (index, step) in certificate.local_steps.iter().enumerate() {
        if step.chain >= certificate.chains {
            return Err(CompactCertificateRefusal::UnknownChain {
                chain: step.chain,
                chains: certificate.chains,
            });
        }
        if let Some((prev_chain, prev_limb)) = previous {
            if step.chain == prev_chain && step.limb == prev_limb {
                return Err(CompactCertificateRefusal::DuplicateStep {
                    chain: step.chain,
                    limb: step.limb,
                });
            }
            if step.chain < prev_chain || (step.chain == prev_chain && step.limb < prev_limb) {
                return Err(CompactCertificateRefusal::NonCanonicalOrder {
                    kind: "local step",
                    index,
                });
            }
        }
        previous = Some((step.chain, step.limb));
    }
    let mut previous_link: Option<(usize, usize, usize)> = None;
    for (index, link) in certificate.links.iter().enumerate() {
        if let Some((prev_chain, prev_from, prev_to)) = previous_link {
            let key = (link.chain, link.from_limb, link.to_limb);
            let prev_key = (prev_chain, prev_from, prev_to);
            if key == prev_key {
                return Err(CompactCertificateRefusal::DuplicateLink {
                    chain: link.chain,
                    from_limb: link.from_limb,
                    to_limb: link.to_limb,
                });
            }
            if key < prev_key {
                return Err(CompactCertificateRefusal::LinkOrderMismatch { index });
            }
        }
        previous_link = Some((link.chain, link.from_limb, link.to_limb));
    }
    Ok(())
}

/// Check a sparse compact certificate with at most one live boundary.
pub fn check_certificate(
    certificate: &CompactCertificate,
) -> Result<CheckedCompactCertificate, CompactCertificateRefusal> {
    if certificate.width == 0 || certificate.chains == 0 || certificate.local_steps.is_empty() {
        return Err(CompactCertificateRefusal::EmptyCertificate);
    }
    certificate.modulus_relation.check()?;
    check_canonical_order(certificate)?;

    let found_chains = certificate
        .local_steps
        .iter()
        .map(|step| step.chain)
        .max()
        .map(|max| max + 1)
        .unwrap_or(0);
    if found_chains != certificate.chains {
        return Err(CompactCertificateRefusal::ChainCountMismatch {
            declared: certificate.chains,
            found: found_chains,
        });
    }

    let mut max_live_boundaries = 0usize;
    let mut max_live_local_steps = 0usize;
    let mut max_live_links = 0usize;
    let mut local_steps_checked = 0usize;
    let mut links_checked = 0usize;
    let mut link_cursor = 0usize;
    let mut step_cursor = 0usize;
    let mut next_chain = 0usize;

    while step_cursor < certificate.local_steps.len() {
        let chain = certificate.local_steps[step_cursor].chain;
        if chain > next_chain {
            return Err(CompactCertificateRefusal::MissingChain { chain: next_chain });
        }
        next_chain = chain + 1;
        let start = step_cursor;
        while step_cursor < certificate.local_steps.len()
            && certificate.local_steps[step_cursor].chain == chain
        {
            step_cursor += 1;
        }
        let chain_steps = &certificate.local_steps[start..step_cursor];
        let mut checker = LimbChainChecker::new(
            chain,
            certificate.width,
            certificate.modulus_relation.clone(),
        );
        for (position, step) in chain_steps.iter().enumerate() {
            checker.accept_step(step)?;
            local_steps_checked += 1;
            max_live_local_steps = max_live_local_steps.max(1);
            if position + 1 < chain_steps.len() {
                let next = &chain_steps[position + 1];
                let expected_from = step.limb;
                let expected_to = next.limb;
                if expected_to > expected_from.saturating_add(1) {
                    return Err(CompactCertificateRefusal::OverbroadLink {
                        chain,
                        from_limb: expected_from,
                        to_limb: expected_to,
                    });
                }
                if expected_to != expected_from + 1 {
                    return Err(CompactCertificateRefusal::LinkEndpointMismatch {
                        chain,
                        expected_from,
                        expected_to: expected_from + 1,
                        found_from: expected_from,
                        found_to: expected_to,
                    });
                }
                let link = certificate.links.get(link_cursor).ok_or(
                    CompactCertificateRefusal::MissingLink {
                        chain,
                        from_limb: expected_from,
                        to_limb: expected_from + 1,
                    },
                )?;
                if link.chain < chain {
                    return Err(CompactCertificateRefusal::LinkOrderMismatch {
                        index: link_cursor,
                    });
                }
                if link.chain > chain {
                    return Err(CompactCertificateRefusal::MissingLink {
                        chain,
                        from_limb: expected_from,
                        to_limb: expected_from + 1,
                    });
                }
                if link.from_limb != expected_from || link.to_limb != expected_to {
                    if link.to_limb > link.from_limb.saturating_add(1) {
                        return Err(CompactCertificateRefusal::OverbroadLink {
                            chain,
                            from_limb: link.from_limb,
                            to_limb: link.to_limb,
                        });
                    }
                    if link.from_limb > expected_from {
                        return Err(CompactCertificateRefusal::MissingLink {
                            chain,
                            from_limb: expected_from,
                            to_limb: expected_from + 1,
                        });
                    }
                    if link.from_limb < expected_from {
                        return Err(CompactCertificateRefusal::DuplicateLink {
                            chain,
                            from_limb: link.from_limb,
                            to_limb: link.to_limb,
                        });
                    }
                    return Err(CompactCertificateRefusal::LinkEndpointMismatch {
                        chain,
                        expected_from,
                        expected_to,
                        found_from: link.from_limb,
                        found_to: link.to_limb,
                    });
                }
                checker.accept_link(link, next)?;
                link_cursor += 1;
                links_checked += 1;
                max_live_links = max_live_links.max(1);
            }
            let (live_boundaries, live_steps, live_links) = checker.max_live_counts();
            max_live_boundaries = max_live_boundaries.max(live_boundaries);
            max_live_local_steps = max_live_local_steps.max(live_steps);
            max_live_links = max_live_links.max(live_links);
        }
        let summary = checker.finish()?;
        if summary.steps != chain_steps.len() {
            return Err(CompactCertificateRefusal::StepLimbMismatch {
                chain,
                expected_limb: chain_steps.len(),
                found_limb: summary.steps,
            });
        }
    }
    if next_chain < certificate.chains {
        return Err(CompactCertificateRefusal::MissingChain { chain: next_chain });
    }
    if let Some(link) = certificate.links.get(link_cursor) {
        return Err(CompactCertificateRefusal::UnknownLinkEndpoint {
            chain: link.chain,
            from_limb: link.from_limb,
            to_limb: link.to_limb,
        });
    }

    Ok(CheckedCompactCertificate {
        width: certificate.width,
        chains: certificate.chains,
        local_steps_checked,
        links_checked,
        footprint: SparseCheckFootprint {
            max_live_boundaries,
            max_live_local_steps,
            max_live_links,
            retained_derived_theorems: 0,
        },
    })
}

fn side_conditions_token(conditions: &BTreeSet<LimbSideCondition>) -> String {
    if conditions.is_empty() {
        return "-".to_string();
    }
    conditions
        .iter()
        .map(|condition| condition.token())
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_side_conditions(text: &str) -> Result<BTreeSet<LimbSideCondition>, String> {
    let mut conditions = BTreeSet::new();
    if text.is_empty() {
        return Ok(conditions);
    }
    for token in text.split(',') {
        conditions.insert(LimbSideCondition::parse(token)?);
    }
    Ok(conditions)
}

/// Deterministic canonical serialization.  Every line is fixed-order ASCII.
impl CompactCertificate {
    pub fn to_canonical_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "{CERTIFICATE_SCHEMA}");
        let _ = writeln!(out, "width={}", self.width);
        let _ = writeln!(out, "chains={}", self.chains);
        let _ = writeln!(out, "modulus={}", self.modulus_relation.modulus);
        let _ = writeln!(out, "inverse={}", self.modulus_relation.inverse);
        let _ = writeln!(out, "base_bits={}", self.modulus_relation.base_bits);
        let _ = writeln!(out, "local_steps={}", self.local_steps.len());
        let _ = writeln!(out, "link_obligations={}", self.links.len());
        for step in &self.local_steps {
            let _ = writeln!(
                out,
                "step chain={} limb={} limbs={}->{} weights={}->{} words={}->{} \
                 carries={}->{} bounds={}->{} left={} right={} sides={}",
                step.chain,
                step.limb,
                step.before.limb_index,
                step.after.limb_index,
                step.before.weight_index,
                step.after.weight_index,
                step.before.word,
                step.after.word,
                step.before.carry,
                step.after.carry,
                step.before.carry_bound,
                step.after.carry_bound,
                step.operation.left,
                step.operation.right,
                side_conditions_token(&step.before.side_conditions),
            );
        }
        for link in &self.links {
            let _ = writeln!(
                out,
                "link chain={} from_limb={} to_limb={} shared_weight={} \
                 shared_carry={} shared_bound={} shared_modulus={} shared_inverse={}",
                link.chain,
                link.from_limb,
                link.to_limb,
                link.shared_weight,
                link.shared_carry,
                link.shared_carry_bound,
                link.shared_modulus,
                link.shared_inverse,
            );
        }
        out
    }

    /// Deterministic serialization size accounting (bytes and counts only).
    pub fn size_accounting(&self) -> CertificateSizeAccounting {
        let text = self.to_canonical_text();
        let mut header_bytes = 0usize;
        let mut local_step_bytes = 0usize;
        let mut link_bytes = 0usize;
        let mut lines = 0usize;
        for line in text.split_inclusive('\n') {
            lines += 1;
            if line.starts_with("step ") {
                local_step_bytes += line.len();
            } else if line.starts_with("link ") {
                link_bytes += line.len();
            } else {
                header_bytes += line.len();
            }
        }
        CertificateSizeAccounting {
            width: self.width,
            chains: self.chains,
            local_steps: self.local_steps.len(),
            link_obligations: self.links.len(),
            boundary_records: self.local_steps.len() * 2,
            unique_boundary_records: self.local_steps.len() + self.chains,
            serialized_bytes: text.len(),
            serialized_lines: lines,
            header_bytes,
            local_step_bytes,
            link_bytes,
            derived_theorem_records: 0,
        }
    }

    /// Parse the canonical text format.  The caller still has to check it.
    pub fn from_canonical_text(
        text: &str,
    ) -> Result<CompactCertificate, CompactCertificateRefusal> {
        let mut lines = text.lines();
        let header = lines.next().unwrap_or("");
        if header != CERTIFICATE_SCHEMA {
            return Err(CompactCertificateRefusal::SerializationMalformed {
                line: 1,
                detail: format!("expected header `{CERTIFICATE_SCHEMA}`, found `{header}`"),
            });
        }
        let mut width: Option<usize> = None;
        let mut chains: Option<usize> = None;
        let mut modulus: Option<u64> = None;
        let mut inverse: Option<u64> = None;
        let mut base_bits: Option<u32> = None;
        let mut declared_local: Option<usize> = None;
        let mut declared_links: Option<usize> = None;
        let mut local_steps = Vec::new();
        let mut links = Vec::new();
        for (offset, line) in lines.enumerate() {
            let line_number = offset + 2;
            if let Some(rest) = line.strip_prefix("step ") {
                let fields = parse_fields(rest, line_number)?;
                let chain = field_usize(&fields, "chain", line_number)?;
                let limb = field_usize(&fields, "limb", line_number)?;
                let limbs = split_pair(field(&fields, "limbs", line_number)?, line_number)?;
                let weights = split_pair(field(&fields, "weights", line_number)?, line_number)?;
                let words = split_pair(field(&fields, "words", line_number)?, line_number)?;
                let carries = split_pair(field(&fields, "carries", line_number)?, line_number)?;
                let bounds = split_pair(field(&fields, "bounds", line_number)?, line_number)?;
                let before_limb = parse_usize(limbs.0, line_number, "before limb")?;
                let after_limb = parse_usize(limbs.1, line_number, "after limb")?;
                let before_weight = parse_usize(weights.0, line_number, "before weight")?;
                let after_weight = parse_usize(weights.1, line_number, "after weight")?;
                let before_word = parse_u64(words.0, line_number, "before word")?;
                let after_word = parse_u64(words.1, line_number, "after word")?;
                let before_carry = parse_u64(carries.0, line_number, "before carry")?;
                let after_carry = parse_u64(carries.1, line_number, "after carry")?;
                let before_bound = parse_u64(bounds.0, line_number, "before bound")?;
                let after_bound = parse_u64(bounds.1, line_number, "after bound")?;
                let left = parse_u64(field(&fields, "left", line_number)?, line_number, "left")?;
                let right = parse_u64(field(&fields, "right", line_number)?, line_number, "right")?;
                let sides_token = field(&fields, "sides", line_number)?;
                let before_conditions =
                    parse_side_conditions(if sides_token == "-" { "" } else { sides_token })
                        .map_err(|detail| CompactCertificateRefusal::SerializationMalformed {
                            line: line_number,
                            detail,
                        })?;
                let relation = LimbModulusRelation {
                    modulus: modulus.unwrap_or(0),
                    inverse: inverse.unwrap_or(0),
                    base_bits: base_bits.unwrap_or(0),
                };
                local_steps.push(LocalLimbStep {
                    chain,
                    limb,
                    before: LimbBoundary {
                        limb_index: before_limb,
                        weight_index: before_weight,
                        word: before_word,
                        carry: before_carry,
                        carry_bound: before_bound,
                        modulus_relation: relation.clone(),
                        side_conditions: before_conditions.clone(),
                    },
                    after: LimbBoundary {
                        limb_index: after_limb,
                        weight_index: after_weight,
                        word: after_word,
                        carry: after_carry,
                        carry_bound: after_bound,
                        modulus_relation: relation,
                        side_conditions: before_conditions,
                    },
                    operation: LimbLocalOperation { left, right },
                });
                continue;
            }
            if let Some(rest) = line.strip_prefix("link ") {
                let fields = parse_fields(rest, line_number)?;
                links.push(LocalLinkObligation {
                    chain: field_usize(&fields, "chain", line_number)?,
                    from_limb: field_usize(&fields, "from_limb", line_number)?,
                    to_limb: field_usize(&fields, "to_limb", line_number)?,
                    shared_weight: field_usize(&fields, "shared_weight", line_number)?,
                    shared_carry: parse_u64(
                        field(&fields, "shared_carry", line_number)?,
                        line_number,
                        "shared_carry",
                    )?,
                    shared_carry_bound: parse_u64(
                        field(&fields, "shared_bound", line_number)?,
                        line_number,
                        "shared_bound",
                    )?,
                    shared_modulus: parse_u64(
                        field(&fields, "shared_modulus", line_number)?,
                        line_number,
                        "shared_modulus",
                    )?,
                    shared_inverse: parse_u64(
                        field(&fields, "shared_inverse", line_number)?,
                        line_number,
                        "shared_inverse",
                    )?,
                });
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                match key {
                    "width" => width = Some(parse_usize(value, line_number, "width")?),
                    "chains" => chains = Some(parse_usize(value, line_number, "chains")?),
                    "modulus" => modulus = Some(parse_u64(value, line_number, "modulus")?),
                    "inverse" => inverse = Some(parse_u64(value, line_number, "inverse")?),
                    "base_bits" => base_bits = Some(parse_u32(value, line_number, "base_bits")?),
                    "local_steps" => {
                        declared_local = Some(parse_usize(value, line_number, "local_steps")?)
                    }
                    "link_obligations" => {
                        declared_links = Some(parse_usize(value, line_number, "link_obligations")?)
                    }
                    _ => {
                        return Err(CompactCertificateRefusal::SerializationMalformed {
                            line: line_number,
                            detail: format!("unknown header field `{key}`"),
                        })
                    }
                }
                continue;
            }
            return Err(CompactCertificateRefusal::SerializationMalformed {
                line: line_number,
                detail: format!("unrecognized line `{line}`"),
            });
        }
        let width = width.ok_or(CompactCertificateRefusal::SerializationMalformed {
            line: 2,
            detail: "missing width".to_string(),
        })?;
        let chains = chains.ok_or(CompactCertificateRefusal::SerializationMalformed {
            line: 2,
            detail: "missing chains".to_string(),
        })?;
        let modulus = modulus.ok_or(CompactCertificateRefusal::SerializationMalformed {
            line: 2,
            detail: "missing modulus".to_string(),
        })?;
        let inverse = inverse.ok_or(CompactCertificateRefusal::SerializationMalformed {
            line: 2,
            detail: "missing inverse".to_string(),
        })?;
        let base_bits = base_bits.ok_or(CompactCertificateRefusal::SerializationMalformed {
            line: 2,
            detail: "missing base_bits".to_string(),
        })?;
        let declared_local =
            declared_local.ok_or(CompactCertificateRefusal::SerializationMalformed {
                line: 2,
                detail: "missing local_steps count".to_string(),
            })?;
        let declared_links =
            declared_links.ok_or(CompactCertificateRefusal::SerializationMalformed {
                line: 2,
                detail: "missing link_obligations count".to_string(),
            })?;
        if declared_local != local_steps.len() {
            return Err(CompactCertificateRefusal::SerializationMalformed {
                line: 2,
                detail: format!(
                    "declared local_steps={declared_local} but parsed {}",
                    local_steps.len()
                ),
            });
        }
        if declared_links != links.len() {
            return Err(CompactCertificateRefusal::SerializationMalformed {
                line: 2,
                detail: format!(
                    "declared link_obligations={declared_links} but parsed {}",
                    links.len()
                ),
            });
        }
        Ok(CompactCertificate {
            width,
            chains,
            modulus_relation: LimbModulusRelation {
                modulus,
                inverse,
                base_bits,
            },
            local_steps,
            links,
        })
    }
}

fn parse_fields(text: &str, line: usize) -> Result<Vec<(&str, &str)>, CompactCertificateRefusal> {
    let mut fields = Vec::new();
    for token in text.split_whitespace() {
        let (key, value) = token.split_once('=').ok_or_else(|| {
            CompactCertificateRefusal::SerializationMalformed {
                line,
                detail: format!("expected key=value, found `{token}`"),
            }
        })?;
        fields.push((key, value));
    }
    Ok(fields)
}

fn field<'a>(
    fields: &'a [(&'a str, &'a str)],
    key: &str,
    line: usize,
) -> Result<&'a str, CompactCertificateRefusal> {
    fields
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, value)| *value)
        .ok_or_else(|| CompactCertificateRefusal::SerializationMalformed {
            line,
            detail: format!("missing field `{key}`"),
        })
}

fn field_usize(
    fields: &[(&str, &str)],
    key: &str,
    line: usize,
) -> Result<usize, CompactCertificateRefusal> {
    parse_usize(field(fields, key, line)?, line, key)
}

fn parse_usize(value: &str, line: usize, label: &str) -> Result<usize, CompactCertificateRefusal> {
    value
        .parse::<usize>()
        .map_err(|_| CompactCertificateRefusal::SerializationMalformed {
            line,
            detail: format!("invalid {label} `{value}`"),
        })
}

fn parse_u64(value: &str, line: usize, label: &str) -> Result<u64, CompactCertificateRefusal> {
    value
        .parse::<u64>()
        .map_err(|_| CompactCertificateRefusal::SerializationMalformed {
            line,
            detail: format!("invalid {label} `{value}`"),
        })
}

fn parse_u32(value: &str, line: usize, label: &str) -> Result<u32, CompactCertificateRefusal> {
    value
        .parse::<u32>()
        .map_err(|_| CompactCertificateRefusal::SerializationMalformed {
            line,
            detail: format!("invalid {label} `{value}`"),
        })
}

fn split_pair(value: &str, line: usize) -> Result<(&str, &str), CompactCertificateRefusal> {
    value
        .split_once("->")
        .ok_or_else(|| CompactCertificateRefusal::SerializationMalformed {
            line,
            detail: format!("expected a->b pair, found `{value}`"),
        })
}

/// Parse, check and require canonical reserialization to be byte-identical.
pub fn check_serialized(
    text: &str,
) -> Result<CheckedCompactCertificate, CompactCertificateRefusal> {
    let certificate = CompactCertificate::from_canonical_text(text)?;
    let checked = check_certificate(&certificate)?;
    let round_trip = certificate.to_canonical_text();
    if round_trip != text {
        return Err(CompactCertificateRefusal::SerializationMismatch {
            detail: "serialized bytes are not canonical".to_string(),
        });
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certificate(width: usize) -> CompactCertificate {
        build_synthetic_certificate(width).expect("synthetic certificate builds")
    }

    fn checked(width: usize) -> CheckedCompactCertificate {
        check_certificate(&certificate(width)).expect("synthetic certificate checks")
    }

    #[test]
    fn synthetic_certificates_check_for_widths_4_to_9() {
        for width in 4..=9 {
            let cert = certificate(width);
            assert_eq!(cert.width, width);
            assert_eq!(cert.chains, width);
            assert_eq!(cert.local_steps.len(), width * width);
            assert_eq!(cert.links.len(), width * (width - 1));
            assert_eq!(
                cert.modulus_relation.modulus,
                (1u64 << 32) + 2 * width as u64 + 1
            );
            assert_eq!(cert.modulus_relation.modulus % 2, 1);
            assert_eq!(
                cert.modulus_relation
                    .modulus
                    .wrapping_mul(cert.modulus_relation.inverse),
                1
            );
            let outcome = check_certificate(&cert).expect("width checks");
            assert_eq!(outcome.local_steps_checked, width * width);
            assert_eq!(outcome.links_checked, width * (width - 1));
            assert_eq!(outcome.footprint.max_live_boundaries, 1);
            assert_eq!(outcome.footprint.max_live_local_steps, 1);
            assert_eq!(outcome.footprint.max_live_links, 1);
            assert_eq!(outcome.footprint.retained_derived_theorems, 0);
            let text = cert.to_canonical_text();
            assert_eq!(
                text,
                cert.to_canonical_text(),
                "serialization is deterministic"
            );
            let reparsed = CompactCertificate::from_canonical_text(&text)
                .expect("canonical serialization parses");
            assert_eq!(reparsed, cert);
            let from_text = check_serialized(&text).expect("serialized certificate checks");
            assert_eq!(from_text, outcome);
            let sizes = cert.size_accounting();
            assert_eq!(sizes.serialized_bytes, text.len());
            assert_eq!(
                sizes.header_bytes + sizes.local_step_bytes + sizes.link_bytes,
                sizes.serialized_bytes
            );
            assert_eq!(sizes.boundary_records, 2 * width * width);
            assert_eq!(sizes.unique_boundary_records, width * width + width);
            assert_eq!(sizes.derived_theorem_records, 0);
        }
    }

    #[test]
    fn structural_certificate_data_exercises_widths_10_to_16() {
        let mut previous_bytes = 0usize;
        for width in 10..=16 {
            let cert = certificate(width);
            let outcome = checked(width);
            assert_eq!(outcome.local_steps_checked, width * width);
            assert_eq!(outcome.links_checked, width * (width - 1));
            assert_eq!(outcome.footprint.max_live_boundaries, 1);
            let sizes = cert.size_accounting();
            assert!(sizes.serialized_bytes > previous_bytes);
            previous_bytes = sizes.serialized_bytes;
        }
    }

    #[test]
    fn missing_link_is_refused() {
        let mut cert = certificate(4);
        cert.links.remove(1);
        let refusal = check_certificate(&cert).expect_err("missing link refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::MissingLink {
                    chain: 0,
                    from_limb: 1,
                    to_limb: 2
                }
            ),
            "{refusal}"
        );
    }

    #[test]
    fn overbroad_link_is_refused() {
        let mut cert = certificate(4);
        cert.links[0].to_limb = 3;
        let refusal = check_certificate(&cert).expect_err("overbroad link refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::OverbroadLink { chain: 0, .. }
            ),
            "{refusal}"
        );
    }

    #[test]
    fn carry_mismatch_is_refused() {
        let mut cert = certificate(4);
        cert.links[0].shared_carry = cert.links[0].shared_carry.wrapping_add(1);
        let refusal = check_certificate(&cert).expect_err("carry mismatch refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::CarryMismatch {
                    field: "shared_carry",
                    ..
                }
            ),
            "{refusal}"
        );
    }

    #[test]
    fn weight_mismatch_is_refused() {
        let mut cert = certificate(4);
        cert.local_steps[1].before.weight_index += 1;
        let refusal = check_certificate(&cert).expect_err("weight mismatch refused");
        assert!(
            matches!(refusal, CompactCertificateRefusal::WeightMismatch { .. }),
            "{refusal}"
        );
    }

    #[test]
    fn modulus_relation_mismatch_is_refused() {
        let mut cert = certificate(4);
        cert.local_steps[1].before.modulus_relation.inverse ^= 1;
        let refusal = check_certificate(&cert).expect_err("modulus relation refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::ModulusRelationMismatch { .. }
                    | CompactCertificateRefusal::LimbBoundaryMismatch { .. }
            ),
            "{refusal}"
        );
    }

    #[test]
    fn boundary_word_and_side_conditions_are_checked() {
        let mut cert = certificate(4);
        cert.local_steps[0].after.word = cert.local_steps[0].after.word.wrapping_add(1);
        let refusal = check_certificate(&cert).expect_err("local relation refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::LocalEquationMismatch { .. }
            ),
            "{refusal}"
        );

        let mut cert = certificate(4);
        cert.local_steps[1].before.word = cert.local_steps[1].before.word.wrapping_add(1);
        let refusal = check_certificate(&cert).expect_err("boundary word refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::BoundaryWordMismatch { .. }
            ),
            "{refusal}"
        );

        let mut cert = certificate(4);
        let widened = LimbSideCondition::CarryWithinBound {
            bound: LOCAL_CARRY_BOUND_LIMIT + 1,
        };
        {
            let step = &mut cert.local_steps[0];
            for boundary in [&mut step.before, &mut step.after] {
                boundary
                    .side_conditions
                    .remove(&LimbSideCondition::CarryWithinBound { bound: 2 });
                boundary.side_conditions.insert(widened);
                boundary.carry_bound = LOCAL_CARRY_BOUND_LIMIT + 1;
            }
        }
        let refusal = check_certificate(&cert).expect_err("overbroad bound refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::OverbroadSideCondition { .. }
            ),
            "{refusal}"
        );
    }

    #[test]
    fn serialization_detects_tamper_and_is_deterministic() {
        let cert = certificate(4);
        let text = cert.to_canonical_text();
        assert_eq!(text, cert.to_canonical_text());
        check_serialized(&text).expect("valid serialization checks");

        let original = format!("shared_carry={}", cert.links[0].shared_carry);
        let tampered_carry = cert.links[0].shared_carry.wrapping_add(1);
        let tampered = text.replacen(&original, &format!("shared_carry={tampered_carry}"), 1);
        assert_ne!(tampered, text);
        let refusal = check_serialized(&tampered).expect_err("tampered serialization refused");
        assert!(
            matches!(refusal, CompactCertificateRefusal::CarryMismatch { .. }),
            "{refusal}"
        );
        let malformed = text.replacen("width=4", "width=not-a-number", 1);
        let refusal = check_serialized(&malformed).expect_err("malformed serialization refused");
        assert!(
            matches!(
                refusal,
                CompactCertificateRefusal::SerializationMalformed { .. }
            ),
            "{refusal}"
        );
    }

    #[test]
    fn sparse_checker_retains_one_boundary_and_no_theorem_list() {
        let cert = certificate(16);
        let outcome = check_certificate(&cert).expect("width-16 structural data checks");
        assert_eq!(outcome.footprint.max_live_boundaries, 1);
        assert_eq!(outcome.footprint.max_live_local_steps, 1);
        assert_eq!(outcome.footprint.max_live_links, 1);
        assert_eq!(outcome.footprint.retained_derived_theorems, 0);

        let steps = &cert.local_steps[..cert.width];
        let mut checker = LimbChainChecker::new(0, cert.width, cert.modulus_relation.clone());
        checker.accept_step(&steps[0]).expect("first step accepted");
        assert_eq!(checker.live_boundaries(), 1);
        let links = &cert.links[..cert.width - 1];
        checker
            .accept_link(&links[0], &steps[1])
            .expect("first link accepted");
        assert_eq!(checker.live_boundaries(), 1);
        checker
            .accept_step(&steps[1])
            .expect("second step accepted");
        assert_eq!(checker.live_boundaries(), 1);
        let summary = checker.finish().expect("chain finishes");
        assert_eq!(summary.steps, 2);
        assert_eq!(summary.links, 1);
        assert_eq!(checker.max_live_counts().0, 1);
    }
}
