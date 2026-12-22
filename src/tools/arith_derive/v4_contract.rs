//! Shared typed derivation of v4 reserve target-contract eligibility fields
//! from the independent [`MontOutputContract`] (T11.118.9).
//!
//! The frozen `reserve_v4_metadata` / `reserve_populations` ports emit v4
//! contract JSON whose bytes are compared against frozen Python oracles.  This
//! module is the additive typed consumer: it derives the Montgomery operation,
//! output contract and active obligation list from the same public-query v4
//! fields (`operation_class`, `guard_shape`, `limb_count`,
//! `reduction_requirement`), validates the contract with the shared
//! [`MontOutputContract::validate`] rules, and refuses any class for which the
//! shared Montgomery calculus has no operation (for example
//! `constant_multiply_mod`).  Eligibility gates can consume this derivation
//! without changing the frozen JSON emission.

use super::mont_calculus::{
    MontBounds, MontConstructionCore, MontCorrection, MontEqualityForm, MontGuard, MontOperation,
    MontOutputContract, MontOutputObligation,
};

/// A typed derivation of one v4 target contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V4MontDerivation {
    pub operation_class: String,
    pub operation: MontOperation,
    pub contract: MontOutputContract,
    pub obligations: Vec<MontOutputObligation>,
    pub limb_count: u64,
    pub guard_shape: String,
    pub reduction_requirement: String,
    pub matches_preset: bool,
}

/// Why a v4 contract could not be lowered into the shared Montgomery calculus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum V4MontRefusal {
    UnknownClass {
        operation_class: String,
    },
    NoMontgomeryOperation {
        operation_class: String,
    },
    UnsupportedGuardShape {
        operation_class: String,
        guard_shape: String,
    },
    UnsupportedReductionRequirement {
        operation_class: String,
        reduction_requirement: String,
    },
    InvalidLimbCount {
        limb_count: u64,
    },
    ContractInvalid {
        operation_class: String,
        reason: String,
    },
}

impl V4MontRefusal {
    pub fn code(&self) -> &'static str {
        match self {
            V4MontRefusal::UnknownClass { .. } => "V4UnknownOperationClass",
            V4MontRefusal::NoMontgomeryOperation { .. } => "V4NoMontgomeryOperation",
            V4MontRefusal::UnsupportedGuardShape { .. } => "V4UnsupportedGuardShape",
            V4MontRefusal::UnsupportedReductionRequirement { .. } => {
                "V4UnsupportedReductionRequirement"
            }
            V4MontRefusal::InvalidLimbCount { .. } => "V4InvalidLimbCount",
            V4MontRefusal::ContractInvalid { .. } => "V4ContractInvalid",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            V4MontRefusal::UnknownClass { operation_class } => {
                format!("unknown v4 operation_class `{operation_class}`")
            }
            V4MontRefusal::NoMontgomeryOperation { operation_class } => format!(
                "operation_class `{operation_class}` has no named Montgomery operation in the shared calculus"
            ),
            V4MontRefusal::UnsupportedGuardShape {
                operation_class,
                guard_shape,
            } => format!(
                "operation_class `{operation_class}` has unsupported guard_shape `{guard_shape}`"
            ),
            V4MontRefusal::UnsupportedReductionRequirement {
                operation_class,
                reduction_requirement,
            } => format!(
                "operation_class `{operation_class}` has unsupported reduction_requirement `{reduction_requirement}`"
            ),
            V4MontRefusal::InvalidLimbCount { limb_count } => {
                format!("v4 target contract limb_count must be positive, found {limb_count}")
            }
            V4MontRefusal::ContractInvalid {
                operation_class,
                reason,
            } => format!(
                "derived v4 MontOutputContract for `{operation_class}` is invalid: {reason}"
            ),
        }
    }
}

impl std::fmt::Display for V4MontRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.detail())
    }
}

impl std::error::Error for V4MontRefusal {}

/// Derive the typed Montgomery operation/contract from the v4 public-query
/// fields.  The rules are structural and fail closed:
///
/// * `forward_montgomery_conversion` -> `tomont`, unguarded canonical result with
///   no correction and no intermediate bound;
/// * `fixed_width_x86_demont_inverse_mod` -> `deamont` for an unguarded input
///   bound with conditional select and `< 2*modulus` intermediate bound, or
///   `demont` for a guarded `a < p` canonical reduction;
/// * `constant_multiply_mod` -> typed refusal because the seven named
///   Montgomery operations contain no constant-multiply operator (it is not
///   silently relabelled as a Montgomery operation).
pub fn derive_v4_mont_contract(
    operation_class: &str,
    guard_shape: &str,
    limb_count: u64,
    reduction_requirement: &str,
) -> Result<V4MontDerivation, V4MontRefusal> {
    if limb_count == 0 {
        return Err(V4MontRefusal::InvalidLimbCount { limb_count });
    }
    let class = operation_class.to_string();
    let (operation, contract, expected_reduction) = match operation_class {
        "forward_montgomery_conversion" => {
            let contract = MontOutputContract::new(
                MontGuard::Unguarded,
                MontEqualityForm::Canonical,
                MontBounds::new(false, None, true),
                MontCorrection::None,
            );
            (
                MontOperation::ToMont,
                contract,
                "forward_multiply_mod_reduction",
            )
        }
        "fixed_width_x86_demont_inverse_mod" => match guard_shape {
            "unguarded" => (
                MontOperation::DeAMont,
                MontOutputContract::new(
                    MontGuard::Unguarded,
                    MontEqualityForm::Canonical,
                    MontBounds::new(false, Some(2), true),
                    MontCorrection::ConditionalSelect,
                ),
                "montgomery_reduction",
            ),
            "a_lt_p" => (
                MontOperation::DeMont,
                MontOutputContract::new(
                    MontGuard::Guarded,
                    MontEqualityForm::Canonical,
                    MontBounds::new(true, None, true),
                    MontCorrection::None,
                ),
                "montgomery_reduction",
            ),
            other => {
                return Err(V4MontRefusal::UnsupportedGuardShape {
                    operation_class: class,
                    guard_shape: other.to_string(),
                })
            }
        },
        "constant_multiply_mod" => {
            return Err(V4MontRefusal::NoMontgomeryOperation {
                operation_class: class,
            })
        }
        other => {
            return Err(V4MontRefusal::UnknownClass {
                operation_class: other.to_string(),
            })
        }
    };
    if reduction_requirement != expected_reduction {
        return Err(V4MontRefusal::UnsupportedReductionRequirement {
            operation_class: class,
            reduction_requirement: reduction_requirement.to_string(),
        });
    }
    if let Err(error) = contract.validate() {
        return Err(V4MontRefusal::ContractInvalid {
            operation_class: class,
            reason: error.to_string(),
        });
    }
    // The operation's preset contract is recorded for information only.  The
    // derived contract is independently validated below; it need not equal a
    // preset because the contract is an independent entitlement (for example
    // the unguarded deamont class explicitly asserts a `< 2*modulus`
    // intermediate bound with conditional select while the preset names only
    // conditional subtract).
    let preset = operation.preset_contract();
    let matches_preset = preset == contract;
    // The construction selector also validates the contract for this operation.
    if operation.validate_contract(contract).is_err() {
        return Err(V4MontRefusal::ContractInvalid {
            operation_class: class,
            reason: "operation contract validation failed".to_string(),
        });
    }
    let obligations = contract.obligations();
    Ok(V4MontDerivation {
        operation_class: class,
        operation,
        contract,
        obligations,
        limb_count,
        guard_shape: guard_shape.to_string(),
        reduction_requirement: reduction_requirement.to_string(),
        matches_preset,
    })
}

/// Eagerly validate that the shared unguarded recipe selector accepts the
/// derived contract shape when a correction obligation is present.  A guarded
/// contract is validated through `validate_contract` and has no unguarded
/// recipe by design.
pub fn validate_derivation(
    derivation: &V4MontDerivation,
) -> Result<(), super::mont_calculus::MontCalculusRefusal> {
    derivation
        .operation
        .validate_contract(derivation.contract)?;
    if derivation.contract.has_correction() && derivation.contract.is_unguarded() {
        let _ =
            MontConstructionCore::recipe_for_contract(derivation.operation, derivation.contract)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_forward_class_derives_tomont_preset_contract() {
        let derivation = derive_v4_mont_contract(
            "forward_montgomery_conversion",
            "unguarded",
            6,
            "forward_multiply_mod_reduction",
        )
        .expect("forward class");
        assert_eq!(derivation.operation, MontOperation::ToMont);
        assert_eq!(derivation.contract, MontOperation::ToMont.preset_contract());
        assert!(derivation.matches_preset);
        assert!(validate_derivation(&derivation).is_ok());
    }

    #[test]
    fn constant_multiply_is_a_typed_refusal_not_a_relabel() {
        assert_eq!(
            derive_v4_mont_contract(
                "constant_multiply_mod",
                "a_lt_p",
                6,
                "full_modular_reduction"
            ),
            Err(V4MontRefusal::NoMontgomeryOperation {
                operation_class: "constant_multiply_mod".to_string(),
            })
        );
    }

    #[test]
    fn demont_guard_shapes_map_to_guarded_and_unguarded_operations() {
        let guarded = derive_v4_mont_contract(
            "fixed_width_x86_demont_inverse_mod",
            "a_lt_p",
            4,
            "montgomery_reduction",
        )
        .expect("guarded reduction");
        assert_eq!(guarded.operation, MontOperation::DeMont);
        assert_eq!(guarded.contract.guard, MontGuard::Guarded);
        let unguarded = derive_v4_mont_contract(
            "fixed_width_x86_demont_inverse_mod",
            "unguarded",
            4,
            "montgomery_reduction",
        )
        .expect("unguarded reduction");
        assert_eq!(unguarded.operation, MontOperation::DeAMont);
        assert_eq!(
            unguarded.contract.correction,
            MontCorrection::ConditionalSelect
        );
        assert!(validate_derivation(&unguarded).is_ok());
    }

    #[test]
    fn unknown_class_and_bad_reduction_refuse() {
        assert!(matches!(
            derive_v4_mont_contract("curve_group_point_scalar", "unguarded", 6, "none"),
            Err(V4MontRefusal::UnknownClass { .. })
        ));
        assert!(matches!(
            derive_v4_mont_contract(
                "forward_montgomery_conversion",
                "unguarded",
                0,
                "forward_multiply_mod_reduction"
            ),
            Err(V4MontRefusal::InvalidLimbCount { limb_count: 0 })
        ));
        assert!(matches!(
            derive_v4_mont_contract(
                "forward_montgomery_conversion",
                "unguarded",
                6,
                "montgomery_reduction"
            ),
            Err(V4MontRefusal::UnsupportedReductionRequirement { .. })
        ));
    }
}
