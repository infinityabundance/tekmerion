//! Unified Montgomery calculus and operation/output-contract separation
//! (T11.116.22).
//!
//! The Montgomery family has seven named operators (`montmul`, `amontmul`,
//! `montsqr`, `amontsqr`, `tomont`, `demont`, `deamont`) and several distinct
//! output obligations (input guard, congruence versus canonical equality,
//! result/intermediate bounds, and conditional correction).  Historically the
//! two dimensions were encoded together in route tuples and template switches:
//! the operation selected both the arithmetic tail and the output form, and the
//! unguarded proof-recipe selection was a separate boolean branch.
//!
//! This module makes the two dimensions first-class and independent:
//!
//! * [`MontOperation`] names the seven Montgomery operators and exposes their
//!   *arithmetic* semantics through [`MontArithmetic`]: a product, square,
//!   forward conversion or reduction, with the radix factor direction
//!   (`R` or `R^{-1}`) and operand arity.  It contains no output obligation;
//! * [`MontOutputContract`] is the independent output-obligation record:
//!   [`MontGuard`] (`guarded`/`unguarded`), [`MontEqualityForm`]
//!   (`congruence`/`canonical`), [`MontBounds`] (input/intermediate/result
//!   bounds) and [`MontCorrection`] (`none`/conditional subtract/conditional
//!   select/fold).  [`MontOutputContract::obligations`] enumerates the active
//!   obligation kinds and [`MontOutputContract::validate`] refuses internally
//!   inconsistent contracts;
//! * [`MontConstructionCore`] is the single shared construction path.  It
//!   lowers the operation's arithmetic stage through the typed
//!   [`super::scalar_calculus`] primitives (`LocalLimbProductCarry`,
//!   `QuotientRemainder`, `ConditionalCorrection`), validates the independent
//!   contract, and selects the typed proof-producing unguarded recipe
//!   ([`super::mont_unguarded_primitives::MontUnguardedRecipe`]) from the
//!   contract's correction obligation.
//!
//! Nothing here names a task id, a modulus literal or a machine register.  Every
//! role is a decoded [`Quantity`], the symbolic modulus is a [`BasePoly`], and
//! the limb width is a validated [`ScalarWidth`].  This module is a typed
//! construction/obligation layer, not a kernel proof: it runs no tactic and
//! claims no kernel closure.

use std::fmt;

use super::expr::{BasePoly, Quantity};
use super::mont_unguarded_primitives::{MontUnguardedBindings, MontUnguardedRecipe};
use super::relational_ir::{ModularCongruence, RelationalRelation};
use super::scalar_calculus::{
    ConditionalCorrection, CorrectionCases, LocalLimbProductCarry, QuotientRemainder,
    ScalarRefusal, ScalarWidth,
};

// ---------------------------------------------------------------------------
// Arithmetic operations
// ---------------------------------------------------------------------------

/// The seven named Montgomery operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MontOperation {
    MontMul,
    AMontMul,
    MontSqr,
    AMontSqr,
    ToMont,
    DeMont,
    DeAMont,
}

/// The arithmetic shape of a Montgomery operation, independent of its output
/// obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontArithmeticKind {
    /// Two-operand Montgomery product `x * y`.
    Product,
    /// One-operand Montgomery square `x * x`.
    Square,
    /// Forward conversion `R * x`.
    ForwardConversion,
    /// De-Montgomery reduction `R^{-1} * x`.
    Reduction,
}

impl MontArithmeticKind {
    pub const ALL: &'static [MontArithmeticKind] = &[
        MontArithmeticKind::Product,
        MontArithmeticKind::Square,
        MontArithmeticKind::ForwardConversion,
        MontArithmeticKind::Reduction,
    ];

    pub fn token(self) -> &'static str {
        match self {
            MontArithmeticKind::Product => "product",
            MontArithmeticKind::Square => "square",
            MontArithmeticKind::ForwardConversion => "forward-conversion",
            MontArithmeticKind::Reduction => "reduction",
        }
    }

    /// Whether the arithmetic stage is a limb product (and therefore consumes
    /// [`MontProductRoles`]).
    pub fn requires_product_roles(self) -> bool {
        matches!(
            self,
            MontArithmeticKind::Product | MontArithmeticKind::Square
        )
    }
}

/// The Montgomery radix factor direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontFactor {
    /// `R^{-1}` (`R = 2^(64*limbs)`): reduction/product/square.
    InverseRadix,
    /// `R`: forward conversion.
    Radix,
}

impl MontFactor {
    pub fn token(self) -> &'static str {
        match self {
            MontFactor::InverseRadix => "inverse-radix",
            MontFactor::Radix => "radix",
        }
    }
}

/// The typed arithmetic semantics of a Montgomery operation: shape, factor
/// direction and operand arity.  This type deliberately carries no output
/// obligation (guard, congruence/canonical form, bounds or correction).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MontArithmetic {
    kind: MontArithmeticKind,
    factor: MontFactor,
    arity: usize,
}

impl MontArithmetic {
    pub const fn new(kind: MontArithmeticKind, factor: MontFactor, arity: usize) -> Self {
        Self {
            kind,
            factor,
            arity,
        }
    }

    pub const fn kind(self) -> MontArithmeticKind {
        self.kind
    }

    pub const fn factor(self) -> MontFactor {
        self.factor
    }

    pub const fn arity(self) -> usize {
        self.arity
    }

    pub fn requires_product_roles(self) -> bool {
        self.kind.requires_product_roles()
    }

    /// Build the shared local limb-product/carry relation for a product or
    /// square operation.  Unary conversions and reductions have no local
    /// product limb relation and are refused with a typed reason.
    #[allow(clippy::too_many_arguments)]
    pub fn local_limb_relation(
        self,
        width: ScalarWidth,
        left: &Quantity,
        right: &Quantity,
        addend: Option<&Quantity>,
        carry_in: Option<&Quantity>,
        result: &Quantity,
        carry_out: &Quantity,
    ) -> Result<LocalLimbProductCarry, MontCalculusRefusal> {
        if !self.requires_product_roles() {
            return Err(MontCalculusRefusal::UnaryArithmeticHasNoLocalProduct { kind: self.kind });
        }
        if self.kind == MontArithmeticKind::Square && left != right {
            return Err(MontCalculusRefusal::SquareOperandMismatch {
                left: left.render(),
                right: right.render(),
            });
        }
        LocalLimbProductCarry::new(
            width,
            left.clone(),
            right.clone(),
            addend.cloned(),
            carry_in.cloned(),
            result.clone(),
            carry_out.clone(),
        )
        .map_err(MontCalculusRefusal::Scalar)
    }
}

impl MontOperation {
    pub const ALL: &'static [MontOperation] = &[
        MontOperation::MontMul,
        MontOperation::AMontMul,
        MontOperation::MontSqr,
        MontOperation::AMontSqr,
        MontOperation::ToMont,
        MontOperation::DeMont,
        MontOperation::DeAMont,
    ];

    /// The public operator spelling.  This is an operation token, never a task
    /// id, modulus literal or register name.
    pub fn token(self) -> &'static str {
        match self {
            MontOperation::MontMul => "montmul",
            MontOperation::AMontMul => "amontmul",
            MontOperation::MontSqr => "montsqr",
            MontOperation::AMontSqr => "amontsqr",
            MontOperation::ToMont => "tomont",
            MontOperation::DeMont => "demont",
            MontOperation::DeAMont => "deamont",
        }
    }

    /// Resolve a declared operator spelling.
    pub fn from_token(token: &str) -> Option<MontOperation> {
        MontOperation::ALL
            .iter()
            .copied()
            .find(|operation| operation.token() == token)
    }

    /// The arithmetic semantics of this operation.  This is independent of any
    /// [`MontOutputContract`].
    pub fn arithmetic(self) -> MontArithmetic {
        match self {
            MontOperation::MontMul | MontOperation::AMontMul => {
                MontArithmetic::new(MontArithmeticKind::Product, MontFactor::InverseRadix, 2)
            }
            MontOperation::MontSqr | MontOperation::AMontSqr => {
                MontArithmetic::new(MontArithmeticKind::Square, MontFactor::InverseRadix, 1)
            }
            MontOperation::ToMont => {
                MontArithmetic::new(MontArithmeticKind::ForwardConversion, MontFactor::Radix, 1)
            }
            MontOperation::DeMont | MontOperation::DeAMont => {
                MontArithmetic::new(MontArithmeticKind::Reduction, MontFactor::InverseRadix, 1)
            }
        }
    }

    /// The default output contract used by the named operator.  Callers that
    /// have independently decoded their obligations pass a
    /// [`MontOutputContract`] directly instead; the operation and contract are
    /// separate values.
    pub fn preset_contract(self) -> MontOutputContract {
        match self {
            MontOperation::MontMul | MontOperation::MontSqr => MontOutputContract::new(
                MontGuard::Guarded,
                MontEqualityForm::Canonical,
                MontBounds::new(true, Some(2), true),
                MontCorrection::ConditionalSubtract,
            ),
            MontOperation::AMontMul | MontOperation::AMontSqr => MontOutputContract::new(
                MontGuard::Unguarded,
                MontEqualityForm::Congruence,
                MontBounds::new(false, None, false),
                MontCorrection::ConditionalSelect,
            ),
            MontOperation::ToMont => MontOutputContract::new(
                MontGuard::Unguarded,
                MontEqualityForm::Canonical,
                MontBounds::new(false, None, true),
                MontCorrection::None,
            ),
            MontOperation::DeMont => MontOutputContract::new(
                MontGuard::Guarded,
                MontEqualityForm::Canonical,
                MontBounds::new(true, None, true),
                MontCorrection::None,
            ),
            MontOperation::DeAMont => MontOutputContract::new(
                MontGuard::Unguarded,
                MontEqualityForm::Canonical,
                MontBounds::new(false, None, true),
                MontCorrection::ConditionalSubtract,
            ),
        }
    }

    /// Validate that a contract is internally consistent.  The operation
    /// supplies no hidden obligation: it only calls the contract validator.
    pub fn validate_contract(
        self,
        contract: MontOutputContract,
    ) -> Result<(), MontCalculusRefusal> {
        contract.validate()
    }
}

// ---------------------------------------------------------------------------
// Output obligations
// ---------------------------------------------------------------------------

/// Whether the statement carries an input guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontGuard {
    Guarded,
    Unguarded,
}

impl MontGuard {
    pub fn token(self) -> &'static str {
        match self {
            MontGuard::Guarded => "guarded",
            MontGuard::Unguarded => "unguarded",
        }
    }
}

/// Whether the postcondition is a congruence or a canonical reduced equality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontEqualityForm {
    /// `z == value (mod p)`: no uniqueness/canonicality claim.
    Congruence,
    /// `z = value MOD p`: canonical reduced equality.
    Canonical,
}

impl MontEqualityForm {
    pub fn token(self) -> &'static str {
        match self {
            MontEqualityForm::Congruence => "congruence",
            MontEqualityForm::Canonical => "canonical",
        }
    }
}

/// The correction obligation of the final result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MontCorrection {
    /// No conditional correction is required by the output contract.
    None,
    /// A borrow/mask conditional subtraction of one modulus.
    ConditionalSubtract,
    /// A per-limb conditional select between `raw` and `raw - modulus`.
    ConditionalSelect,
    /// A fold/rotation correction (no branch).
    Fold,
}

impl MontCorrection {
    pub fn token(self) -> &'static str {
        match self {
            MontCorrection::None => "none",
            MontCorrection::ConditionalSubtract => "conditional-subtract",
            MontCorrection::ConditionalSelect => "conditional-select",
            MontCorrection::Fold => "fold",
        }
    }
}

/// The bound obligations carried by an output contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MontBounds {
    /// An input guard bound is present in the statement.
    pub input_guard_bound: bool,
    /// The intermediate raw value is below this multiple of the modulus
    /// (`None` if no such bound is asserted).  A conditional correction is
    /// represented for `Some(2)`; smaller or larger multiples need a different
    /// correction obligation.
    pub intermediate_below_multiple: Option<u32>,
    /// The result is required to be below the modulus (canonical residue).
    pub result_below_modulus: bool,
}

impl MontBounds {
    pub const fn new(
        input_guard_bound: bool,
        intermediate_below_multiple: Option<u32>,
        result_below_modulus: bool,
    ) -> Self {
        Self {
            input_guard_bound,
            intermediate_below_multiple,
            result_below_modulus,
        }
    }

    pub const fn none() -> Self {
        Self::new(false, None, false)
    }

    pub const fn canonical() -> Self {
        Self::new(false, None, true)
    }

    pub const fn has_any(self) -> bool {
        self.input_guard_bound
            || self.intermediate_below_multiple.is_some()
            || self.result_below_modulus
    }
}

/// The output-obligation kinds an [`MontOutputContract`] activates.  The
/// ordering is stable (`guard`, `equality`, `bounds`, `correction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MontOutputObligation {
    Guarded,
    Unguarded,
    Congruence,
    Canonical,
    Bounds,
    Correction,
}

impl MontOutputObligation {
    pub const ALL: &'static [MontOutputObligation] = &[
        MontOutputObligation::Guarded,
        MontOutputObligation::Unguarded,
        MontOutputObligation::Congruence,
        MontOutputObligation::Canonical,
        MontOutputObligation::Bounds,
        MontOutputObligation::Correction,
    ];

    pub fn token(self) -> &'static str {
        match self {
            MontOutputObligation::Guarded => "guarded",
            MontOutputObligation::Unguarded => "unguarded",
            MontOutputObligation::Congruence => "congruence",
            MontOutputObligation::Canonical => "canonical",
            MontOutputObligation::Bounds => "bounds",
            MontOutputObligation::Correction => "correction",
        }
    }
}

/// The independent output contract of a Montgomery statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MontOutputContract {
    pub guard: MontGuard,
    pub equality: MontEqualityForm,
    pub bounds: MontBounds,
    pub correction: MontCorrection,
}

impl MontOutputContract {
    pub const fn new(
        guard: MontGuard,
        equality: MontEqualityForm,
        bounds: MontBounds,
        correction: MontCorrection,
    ) -> Self {
        Self {
            guard,
            equality,
            bounds,
            correction,
        }
    }

    pub const fn is_congruence(self) -> bool {
        matches!(self.equality, MontEqualityForm::Congruence)
    }

    pub const fn is_canonical(self) -> bool {
        matches!(self.equality, MontEqualityForm::Canonical)
    }

    pub const fn is_unguarded(self) -> bool {
        matches!(self.guard, MontGuard::Unguarded)
    }

    pub const fn has_correction(self) -> bool {
        !matches!(self.correction, MontCorrection::None)
    }

    /// The active output-obligation kinds, in stable order.
    pub fn obligations(self) -> Vec<MontOutputObligation> {
        let mut out = Vec::with_capacity(4);
        out.push(match self.guard {
            MontGuard::Guarded => MontOutputObligation::Guarded,
            MontGuard::Unguarded => MontOutputObligation::Unguarded,
        });
        out.push(match self.equality {
            MontEqualityForm::Congruence => MontOutputObligation::Congruence,
            MontEqualityForm::Canonical => MontOutputObligation::Canonical,
        });
        if self.bounds.has_any() {
            out.push(MontOutputObligation::Bounds);
        }
        if self.has_correction() {
            out.push(MontOutputObligation::Correction);
        }
        out
    }

    /// Refuse an internally contradictory contract.  A canonical equality
    /// needs a result-below-modulus bound, a guarded statement needs an input
    /// bound and an unguarded statement cannot claim one, and a correction
    /// multiple must be at least two (with the conditional-correction forms
    /// specifically at two).
    pub fn validate(self) -> Result<(), MontCalculusRefusal> {
        match self.guard {
            MontGuard::Guarded if !self.bounds.input_guard_bound => {
                return Err(MontCalculusRefusal::GuardBoundMissing);
            }
            MontGuard::Unguarded if self.bounds.input_guard_bound => {
                return Err(MontCalculusRefusal::UnguardedWithInputGuardBound);
            }
            _ => {}
        }
        if self.equality == MontEqualityForm::Canonical && !self.bounds.result_below_modulus {
            return Err(MontCalculusRefusal::CanonicalRequiresResultBound);
        }
        if let Some(multiple) = self.bounds.intermediate_below_multiple {
            if multiple < 2 {
                return Err(MontCalculusRefusal::InvalidIntermediateBound { multiple });
            }
            if matches!(
                self.correction,
                MontCorrection::ConditionalSubtract | MontCorrection::ConditionalSelect
            ) && multiple != 2
            {
                return Err(MontCalculusRefusal::UnsupportedCorrectionMultiple {
                    correction: self.correction,
                    multiple,
                });
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------

/// Why the Montgomery calculus refused a construction or contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MontCalculusRefusal {
    /// A required contract has a guarded statement without an input bound.
    GuardBoundMissing,
    /// An unguarded contract still claims an input-bound obligation.
    UnguardedWithInputGuardBound,
    /// A canonical equality has no result-below-modulus obligation.
    CanonicalRequiresResultBound,
    /// An intermediate bound multiple below two is not a valid reduction range.
    InvalidIntermediateBound { multiple: u32 },
    /// A conditional correction is only implemented for a `< 2*modulus` bound.
    UnsupportedCorrectionMultiple {
        correction: MontCorrection,
        multiple: u32,
    },
    /// A product/square operation was built without product roles.
    MissingProductRoles { operation: MontOperation },
    /// A two-operand product was built without its right operand.
    MissingProductOperand {
        operation: MontOperation,
        role: &'static str,
    },
    /// A square was given two distinct operand roles.
    SquareOperandMismatch { left: String, right: String },
    /// A contract with a correction obligation has no correction roles.
    MissingCorrectionRoles {
        operation: MontOperation,
        correction: MontCorrection,
    },
    /// A unary forward/reduction operation has no local limb product.
    UnaryArithmeticHasNoLocalProduct { kind: MontArithmeticKind },
    /// An unguarded proof recipe was requested for a guarded contract.
    GuardedContractHasNoUnguardedRecipe { operation: MontOperation },
    /// An unguarded proof recipe needs a correction obligation.
    MissingCorrectionObligation { operation: MontOperation },
    /// The underlying scalar-calculus primitive refused the decoded roles.
    Scalar(ScalarRefusal),
}

impl fmt::Display for MontCalculusRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MontCalculusRefusal::GuardBoundMissing => {
                write!(f, "a guarded contract requires an input bound obligation")
            }
            MontCalculusRefusal::UnguardedWithInputGuardBound => {
                write!(f, "an unguarded contract cannot claim an input bound")
            }
            MontCalculusRefusal::CanonicalRequiresResultBound => write!(
                f,
                "a canonical equality requires a result-below-modulus bound"
            ),
            MontCalculusRefusal::InvalidIntermediateBound { multiple } => write!(
                f,
                "intermediate bound multiple {multiple} is below two"
            ),
            MontCalculusRefusal::UnsupportedCorrectionMultiple {
                correction,
                multiple,
            } => write!(
                f,
                "correction `{}` does not support intermediate multiple {multiple}",
                correction.token()
            ),
            MontCalculusRefusal::MissingProductRoles { operation } => write!(
                f,
                "operation `{}` requires product roles",
                operation.token()
            ),
            MontCalculusRefusal::MissingProductOperand { operation, role } => write!(
                f,
                "operation `{}` requires the `{role}` product role",
                operation.token()
            ),
            MontCalculusRefusal::SquareOperandMismatch { left, right } => write!(
                f,
                "square operands must be the same role, found `{left}` and `{right}`"
            ),
            MontCalculusRefusal::MissingCorrectionRoles {
                operation,
                correction,
            } => write!(
                f,
                "operation `{}` contract with correction `{}` requires correction roles",
                operation.token(),
                correction.token()
            ),
            MontCalculusRefusal::UnaryArithmeticHasNoLocalProduct { kind } => write!(
                f,
                "arithmetic `{}` has no local limb product relation",
                kind.token()
            ),
            MontCalculusRefusal::GuardedContractHasNoUnguardedRecipe { operation } => write!(
                f,
                "operation `{}` has a guarded contract; it uses the guarded close, not an unguarded recipe",
                operation.token()
            ),
            MontCalculusRefusal::MissingCorrectionObligation { operation } => write!(
                f,
                "operation `{}` has no correction obligation to select an unguarded recipe",
                operation.token()
            ),
            MontCalculusRefusal::Scalar(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for MontCalculusRefusal {}

impl From<ScalarRefusal> for MontCalculusRefusal {
    fn from(value: ScalarRefusal) -> Self {
        MontCalculusRefusal::Scalar(value)
    }
}

// ---------------------------------------------------------------------------
// Shared construction core
// ---------------------------------------------------------------------------

/// Decoded roles for the shared local limb-product/carry primitive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontProductRoles {
    pub left: Quantity,
    pub right: Option<Quantity>,
    pub addend: Option<Quantity>,
    pub carry_in: Option<Quantity>,
    pub result: Quantity,
    pub carry_out: Quantity,
}

impl MontProductRoles {
    pub fn new(
        left: Quantity,
        right: Option<Quantity>,
        addend: Option<Quantity>,
        carry_in: Option<Quantity>,
        result: Quantity,
        carry_out: Quantity,
    ) -> Self {
        Self {
            left,
            right,
            addend,
            carry_in,
            result,
            carry_out,
        }
    }

    pub fn unary(
        left: Quantity,
        addend: Option<Quantity>,
        carry_in: Option<Quantity>,
        result: Quantity,
        carry_out: Quantity,
    ) -> Self {
        Self::new(left, None, addend, carry_in, result, carry_out)
    }
}

/// Decoded roles for the shared quotient/remainder (congruence/reduction)
/// primitive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontReductionRoles {
    pub value: Quantity,
    pub modulus: BasePoly,
    pub quotient: Quantity,
    pub remainder: Quantity,
}

impl MontReductionRoles {
    pub fn new(
        value: Quantity,
        modulus: BasePoly,
        quotient: Quantity,
        remainder: Quantity,
    ) -> Self {
        Self {
            value,
            modulus,
            quotient,
            remainder,
        }
    }
}

/// Decoded roles for the shared conditional-correction primitive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontCorrectionRoles {
    pub raw: Quantity,
    pub corrected: Quantity,
    pub modulus: Quantity,
    pub borrow: Quantity,
}

impl MontCorrectionRoles {
    pub fn new(raw: Quantity, corrected: Quantity, modulus: Quantity, borrow: Quantity) -> Self {
        Self {
            raw,
            corrected,
            modulus,
            borrow,
        }
    }
}

/// All decoded roles the shared construction core consumes.  Each bundle is
/// generic: no task id, modulus literal or machine register occurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontCoreRoles {
    pub width: ScalarWidth,
    pub product: Option<MontProductRoles>,
    pub reduction: MontReductionRoles,
    pub correction: Option<MontCorrectionRoles>,
}

impl MontCoreRoles {
    pub fn new(width: ScalarWidth, reduction: MontReductionRoles) -> Self {
        Self {
            width,
            product: None,
            reduction,
            correction: None,
        }
    }

    pub fn with_product(mut self, product: MontProductRoles) -> Self {
        self.product = Some(product);
        self
    }

    pub fn with_correction(mut self, correction: MontCorrectionRoles) -> Self {
        self.correction = Some(correction);
        self
    }
}

/// The typed construction assembled by [`MontConstructionCore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontConstruction {
    pub operation: MontOperation,
    pub arithmetic: MontArithmetic,
    pub contract: MontOutputContract,
    /// The shared local limb-product/carry relation, present for product and
    /// square arithmetic and absent for forward conversion/reduction.
    pub local_relation: Option<LocalLimbProductCarry>,
    /// The shared quotient/remainder relation, present for every operation.
    pub quotient_relation: QuotientRemainder,
    /// The shared conditional-correction relation, present iff the contract
    /// carries a correction obligation.
    pub correction_relation: Option<ConditionalCorrection>,
    /// The active output-obligation kinds from the contract.
    pub obligations: Vec<MontOutputObligation>,
}

impl MontConstruction {
    /// Build the local limb-product/carry relational IR, if this operation's
    /// arithmetic requires it.
    pub fn local_ir(&self) -> Result<Option<RelationalRelation>, ScalarRefusal> {
        match &self.local_relation {
            Some(relation) => Ok(Some(relation.to_relational_relation()?)),
            None => Ok(None),
        }
    }

    /// The quotient/remainder congruence lowering (shared across all seven
    /// operations).
    pub fn quotient_congruence(&self) -> Result<ModularCongruence, ScalarRefusal> {
        self.quotient_relation.to_congruence()
    }

    /// The quotient/remainder relational IR lowering.
    pub fn quotient_ir(&self) -> Result<RelationalRelation, ScalarRefusal> {
        self.quotient_relation.to_relational_relation()
    }

    /// The correction branch equations, when the contract carries a
    /// correction obligation.
    pub fn correction_cases(&self) -> Result<Option<CorrectionCases>, ScalarRefusal> {
        match &self.correction_relation {
            Some(correction) => Ok(Some(correction.cases()?)),
            None => Ok(None),
        }
    }

    /// Select the typed proof-producing unguarded recipe from the contract's
    /// correction obligation.
    pub fn unguarded_recipe(&self) -> Result<MontUnguardedRecipe, MontCalculusRefusal> {
        MontConstructionCore::recipe_for_contract(self.operation, self.contract)
    }

    /// Render the unguarded proof recipe with decoded bindings.
    pub fn render_unguarded(
        &self,
        bindings: &MontUnguardedBindings,
    ) -> Result<String, MontCalculusRefusal> {
        Ok(self.unguarded_recipe()?.render(bindings))
    }
}

/// The single shared construction core for the Montgomery family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MontConstructionCore;

impl MontConstructionCore {
    /// Select the typed unguarded proof recipe from an independent output
    /// contract.  Guarded contracts use the guarded close and are refused here;
    /// a correction obligation selects `conditional_select` or `mask_carry`
    /// (the latter for subtract/fold corrections), and a contract with no
    /// correction obligation has no unguarded recipe.
    pub fn recipe_for_contract(
        operation: MontOperation,
        contract: MontOutputContract,
    ) -> Result<MontUnguardedRecipe, MontCalculusRefusal> {
        operation.validate_contract(contract)?;
        if !contract.is_unguarded() {
            return Err(MontCalculusRefusal::GuardedContractHasNoUnguardedRecipe { operation });
        }
        match contract.correction {
            MontCorrection::ConditionalSelect => Ok(MontUnguardedRecipe::conditional_select()),
            MontCorrection::ConditionalSubtract | MontCorrection::Fold => {
                Ok(MontUnguardedRecipe::mask_carry())
            }
            MontCorrection::None => {
                Err(MontCalculusRefusal::MissingCorrectionObligation { operation })
            }
        }
    }

    /// Validate the contract and build the shared arithmetic / output stages.
    pub fn build(
        operation: MontOperation,
        contract: MontOutputContract,
        roles: &MontCoreRoles,
    ) -> Result<MontConstruction, MontCalculusRefusal> {
        operation.validate_contract(contract)?;
        let arithmetic = operation.arithmetic();
        let local_relation = if arithmetic.requires_product_roles() {
            let product = roles
                .product
                .as_ref()
                .ok_or(MontCalculusRefusal::MissingProductRoles { operation })?;
            let right =
                match arithmetic.kind() {
                    MontArithmeticKind::Product => product.right.as_ref().ok_or(
                        MontCalculusRefusal::MissingProductOperand {
                            operation,
                            role: "right",
                        },
                    )?,
                    MontArithmeticKind::Square => {
                        if let Some(right) = &product.right {
                            if right != &product.left {
                                return Err(MontCalculusRefusal::SquareOperandMismatch {
                                    left: product.left.render(),
                                    right: right.render(),
                                });
                            }
                        }
                        &product.left
                    }
                    _ => unreachable!("product roles imply a product or square arithmetic"),
                };
            Some(arithmetic.local_limb_relation(
                roles.width,
                &product.left,
                right,
                product.addend.as_ref(),
                product.carry_in.as_ref(),
                &product.result,
                &product.carry_out,
            )?)
        } else {
            None
        };
        let quotient_relation = QuotientRemainder::new(
            roles.width,
            roles.reduction.value.clone(),
            roles.reduction.modulus.clone(),
            roles.reduction.quotient.clone(),
            roles.reduction.remainder.clone(),
        )?;
        let correction_relation =
            if contract.has_correction() {
                let correction = roles.correction.as_ref().ok_or(
                    MontCalculusRefusal::MissingCorrectionRoles {
                        operation,
                        correction: contract.correction,
                    },
                )?;
                Some(ConditionalCorrection::new(
                    roles.width,
                    correction.raw.clone(),
                    correction.corrected.clone(),
                    correction.modulus.clone(),
                    correction.borrow.clone(),
                )?)
            } else {
                None
            };
        let obligations = contract.obligations();
        Ok(MontConstruction {
            operation,
            arithmetic,
            contract,
            local_relation,
            quotient_relation,
            correction_relation,
            obligations,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    fn width(bits: u32) -> ScalarWidth {
        ScalarWidth::new(bits).expect("valid width")
    }

    fn roles(bits: u32, with_product: bool, with_correction: bool) -> MontCoreRoles {
        let mut roles = MontCoreRoles::new(
            width(bits),
            MontReductionRoles::new(
                q("value"),
                BasePoly::modulus(),
                q("quotient"),
                q("remainder"),
            ),
        );
        if with_product {
            roles = roles.with_product(MontProductRoles::new(
                q("left"),
                Some(q("right")),
                Some(q("addend")),
                Some(q("carry_in")),
                q("result"),
                q("carry_out"),
            ));
        }
        if with_correction {
            roles = roles.with_correction(MontCorrectionRoles::new(
                q("raw"),
                q("corrected"),
                q("modulus_quantity"),
                q("borrow"),
            ));
        }
        roles
    }

    #[test]
    fn all_seven_operations_have_typed_arithmetic_and_tokens() {
        let mut tokens = BTreeSet::new();
        for operation in MontOperation::ALL {
            assert!(tokens.insert(operation.token()));
            assert_eq!(
                MontOperation::from_token(operation.token()),
                Some(*operation)
            );
            let arithmetic = operation.arithmetic();
            assert!((1..=2).contains(&arithmetic.arity()));
            assert_eq!(
                arithmetic.requires_product_roles(),
                matches!(
                    arithmetic.kind(),
                    MontArithmeticKind::Product | MontArithmeticKind::Square
                )
            );
        }
        assert_eq!(tokens.len(), 7);
        assert_eq!(MontOperation::from_token("not-an-operation"), None);

        let mul = MontOperation::MontMul.arithmetic();
        let amul = MontOperation::AMontMul.arithmetic();
        assert_eq!(mul, amul);
        assert_eq!(mul.kind(), MontArithmeticKind::Product);
        assert_eq!(mul.factor(), MontFactor::InverseRadix);
        assert_eq!(mul.arity(), 2);

        let sqr = MontOperation::MontSqr.arithmetic();
        assert_eq!(sqr, MontOperation::AMontSqr.arithmetic());
        assert_eq!(sqr.kind(), MontArithmeticKind::Square);
        assert_eq!(sqr.arity(), 1);

        let to = MontOperation::ToMont.arithmetic();
        assert_eq!(to.kind(), MontArithmeticKind::ForwardConversion);
        assert_eq!(to.factor(), MontFactor::Radix);
        assert_eq!(to.arity(), 1);

        let de = MontOperation::DeMont.arithmetic();
        assert_eq!(de, MontOperation::DeAMont.arithmetic());
        assert_eq!(de.kind(), MontArithmeticKind::Reduction);
        assert_eq!(de.factor(), MontFactor::InverseRadix);
        assert_eq!(de.arity(), 1);
    }

    #[test]
    fn output_contracts_are_independent_and_enumerate_obligations() {
        for operation in MontOperation::ALL {
            let preset = operation.preset_contract();
            preset.validate().expect("preset contract is valid");
            let obligations = preset.obligations();
            assert!(obligations.contains(&match preset.guard {
                MontGuard::Guarded => MontOutputObligation::Guarded,
                MontGuard::Unguarded => MontOutputObligation::Unguarded,
            }));
            assert!(obligations.contains(&match preset.equality {
                MontEqualityForm::Congruence => MontOutputObligation::Congruence,
                MontEqualityForm::Canonical => MontOutputObligation::Canonical,
            }));
            assert_eq!(
                obligations.contains(&MontOutputObligation::Correction),
                preset.has_correction()
            );
            assert_eq!(
                obligations.contains(&MontOutputObligation::Bounds),
                preset.bounds.has_any()
            );
        }

        // The same arithmetic operation can carry a different valid output
        // contract without changing its arithmetic semantics.
        let arithmetic = MontOperation::MontMul.arithmetic();
        let canonical = MontOutputContract::new(
            MontGuard::Guarded,
            MontEqualityForm::Canonical,
            MontBounds::new(true, Some(2), true),
            MontCorrection::ConditionalSubtract,
        );
        let unguarded = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Congruence,
            MontBounds::new(false, None, true),
            MontCorrection::ConditionalSelect,
        );
        assert_eq!(MontOperation::MontMul.arithmetic(), arithmetic);
        assert_ne!(canonical.obligations(), unguarded.obligations());
        assert_eq!(
            canonical.obligations(),
            vec![
                MontOutputObligation::Guarded,
                MontOutputObligation::Canonical,
                MontOutputObligation::Bounds,
                MontOutputObligation::Correction,
            ]
        );
        assert_eq!(
            unguarded.obligations(),
            vec![
                MontOutputObligation::Unguarded,
                MontOutputObligation::Congruence,
                MontOutputObligation::Bounds,
                MontOutputObligation::Correction,
            ]
        );
    }

    #[test]
    fn contract_validation_refuses_inconsistent_obligations() {
        let missing_guard_bound = MontOutputContract::new(
            MontGuard::Guarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, Some(2), true),
            MontCorrection::ConditionalSubtract,
        );
        assert_eq!(
            missing_guard_bound.validate(),
            Err(MontCalculusRefusal::GuardBoundMissing)
        );
        let spurious_guard_bound = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(true, None, true),
            MontCorrection::None,
        );
        assert_eq!(
            spurious_guard_bound.validate(),
            Err(MontCalculusRefusal::UnguardedWithInputGuardBound)
        );
        let canonical_without_bound = MontOutputContract::new(
            MontGuard::Guarded,
            MontEqualityForm::Canonical,
            MontBounds::new(true, Some(2), false),
            MontCorrection::ConditionalSubtract,
        );
        assert_eq!(
            canonical_without_bound.validate(),
            Err(MontCalculusRefusal::CanonicalRequiresResultBound)
        );
        let bad_multiple = MontOutputContract::new(
            MontGuard::Guarded,
            MontEqualityForm::Canonical,
            MontBounds::new(true, Some(1), true),
            MontCorrection::ConditionalSubtract,
        );
        assert_eq!(
            bad_multiple.validate(),
            Err(MontCalculusRefusal::InvalidIntermediateBound { multiple: 1 })
        );
        let unsupported_multiple = MontOutputContract::new(
            MontGuard::Guarded,
            MontEqualityForm::Canonical,
            MontBounds::new(true, Some(3), true),
            MontCorrection::ConditionalSelect,
        );
        assert_eq!(
            unsupported_multiple.validate(),
            Err(MontCalculusRefusal::UnsupportedCorrectionMultiple {
                correction: MontCorrection::ConditionalSelect,
                multiple: 3,
            })
        );
    }

    #[test]
    fn shared_core_builds_all_seven_operations_at_two_widths() {
        for operation in MontOperation::ALL {
            for bits in [32u32, 64] {
                let contract = operation.preset_contract();
                let arithmetic = operation.arithmetic();
                let with_product = arithmetic.requires_product_roles();
                let with_correction = contract.has_correction();
                let mut input_roles = roles(bits, with_product, with_correction);
                if arithmetic.kind() == MontArithmeticKind::Square {
                    if let Some(product) = input_roles.product.as_mut() {
                        product.right = None;
                    }
                }
                let construction = MontConstructionCore::build(*operation, contract, &input_roles)
                    .unwrap_or_else(|e| panic!("{} width {bits}: {e}", operation.token()));
                assert_eq!(construction.operation, *operation);
                assert_eq!(construction.arithmetic, operation.arithmetic());
                assert_eq!(construction.contract, contract);
                assert_eq!(construction.obligations, contract.obligations());
                assert_eq!(
                    construction.local_relation.is_some(),
                    with_product,
                    "{} width {bits} local relation presence",
                    operation.token()
                );
                assert_eq!(
                    construction.correction_relation.is_some(),
                    with_correction,
                    "{} width {bits} correction relation presence",
                    operation.token()
                );
                // The quotient/remainder relation is shared by every operation.
                let expected = QuotientRemainder::new(
                    width(bits),
                    q("value"),
                    BasePoly::modulus(),
                    q("quotient"),
                    q("remainder"),
                )
                .expect("direct quotient relation");
                assert_eq!(construction.quotient_relation, expected);
                assert_eq!(
                    construction.quotient_congruence().expect("congruence"),
                    expected.to_congruence().expect("direct congruence")
                );
                if let Some(local) = &construction.local_relation {
                    assert_eq!(local.width.bits(), bits);
                    assert_eq!(
                        local.to_relational_relation().expect("local IR"),
                        construction
                            .local_ir()
                            .expect("local IR result")
                            .expect("present")
                    );
                }
                if let Some(correction) = &construction.correction_relation {
                    assert_eq!(
                        correction.cases().expect("correction cases"),
                        construction
                            .correction_cases()
                            .expect("correction cases result")
                            .expect("present")
                    );
                    assert_eq!(correction.width.bits(), bits);
                }
            }
        }
    }

    #[test]
    fn paired_operations_share_one_arithmetic_core_and_differ_only_in_contract() {
        let bits = 64;
        let input_roles = roles(bits, true, true);
        let mul = MontConstructionCore::build(
            MontOperation::MontMul,
            MontOperation::MontMul.preset_contract(),
            &input_roles,
        )
        .expect("montmul");
        let amul = MontConstructionCore::build(
            MontOperation::AMontMul,
            MontOperation::AMontMul.preset_contract(),
            &input_roles,
        )
        .expect("amontmul");
        assert_eq!(mul.arithmetic, amul.arithmetic);
        assert_eq!(mul.local_relation, amul.local_relation);
        assert_eq!(mul.quotient_relation, amul.quotient_relation);
        assert_ne!(mul.contract, amul.contract);
        assert!(mul.contract.is_canonical());
        assert!(amul.contract.is_congruence());

        let square_roles = {
            let mut square_roles = roles(bits, true, true);
            if let Some(product) = square_roles.product.as_mut() {
                product.right = None;
            }
            square_roles
        };
        let sqr = MontConstructionCore::build(
            MontOperation::MontSqr,
            MontOperation::MontSqr.preset_contract(),
            &square_roles,
        )
        .expect("montsqr");
        let asqr = MontConstructionCore::build(
            MontOperation::AMontSqr,
            MontOperation::AMontSqr.preset_contract(),
            &square_roles,
        )
        .expect("amontsqr");
        assert_eq!(sqr.arithmetic, asqr.arithmetic);
        assert_eq!(sqr.local_relation, asqr.local_relation);
        assert_eq!(sqr.quotient_relation, asqr.quotient_relation);
        assert_ne!(sqr.contract, asqr.contract);

        let dem = MontConstructionCore::build(
            MontOperation::DeMont,
            MontOperation::DeMont.preset_contract(),
            &roles(bits, false, true),
        )
        .expect("demont");
        let deam = MontConstructionCore::build(
            MontOperation::DeAMont,
            MontOperation::DeAMont.preset_contract(),
            &roles(bits, false, true),
        )
        .expect("deamont");
        assert_eq!(dem.arithmetic, deam.arithmetic);
        assert_eq!(dem.quotient_relation, deam.quotient_relation);
        assert_ne!(dem.contract.guard, deam.contract.guard);
    }

    #[test]
    fn square_uses_one_role_and_refuses_a_distinct_operand() {
        let bits = 64;
        let mut input_roles = roles(bits, true, true);
        let product = input_roles.product.as_mut().expect("product roles");
        product.right = None;
        let square = MontConstructionCore::build(
            MontOperation::MontSqr,
            MontOperation::MontSqr.preset_contract(),
            &input_roles,
        )
        .expect("square with one role");
        let local = square.local_relation.as_ref().expect("local relation");
        assert_eq!(local.left, local.right);
        assert_eq!(local.left, q("left"));

        let mut mismatched = roles(bits, true, true);
        if let Some(product) = mismatched.product.as_mut() {
            product.right = Some(q("other"));
        }
        assert_eq!(
            MontConstructionCore::build(
                MontOperation::MontSqr,
                MontOperation::MontSqr.preset_contract(),
                &mismatched,
            ),
            Err(MontCalculusRefusal::SquareOperandMismatch {
                left: "left".to_string(),
                right: "other".to_string(),
            })
        );
        // A product requires the explicit right operand.
        let mut missing_right = roles(bits, true, true);
        if let Some(product) = missing_right.product.as_mut() {
            product.right = None;
        }
        assert_eq!(
            MontConstructionCore::build(
                MontOperation::MontMul,
                MontOperation::MontMul.preset_contract(),
                &missing_right,
            ),
            Err(MontCalculusRefusal::MissingProductOperand {
                operation: MontOperation::MontMul,
                role: "right",
            })
        );
    }

    #[test]
    fn construction_refuses_missing_roles_with_named_reasons() {
        let bits = 64;
        let no_product = roles(bits, false, true);
        assert_eq!(
            MontConstructionCore::build(
                MontOperation::MontMul,
                MontOperation::MontMul.preset_contract(),
                &no_product,
            ),
            Err(MontCalculusRefusal::MissingProductRoles {
                operation: MontOperation::MontMul,
            })
        );
        let no_correction = roles(bits, true, false);
        assert_eq!(
            MontConstructionCore::build(
                MontOperation::MontMul,
                MontOperation::MontMul.preset_contract(),
                &no_correction,
            ),
            Err(MontCalculusRefusal::MissingCorrectionRoles {
                operation: MontOperation::MontMul,
                correction: MontCorrection::ConditionalSubtract,
            })
        );
        // Unary operations have no local product primitive.
        let unary = MontOperation::DeMont.arithmetic();
        assert_eq!(
            unary.local_limb_relation(width(bits), &q("a"), &q("b"), None, None, &q("r"), &q("k"),),
            Err(MontCalculusRefusal::UnaryArithmeticHasNoLocalProduct {
                kind: MontArithmeticKind::Reduction,
            })
        );
    }

    #[test]
    fn unguarded_recipe_is_selected_from_the_contract_only() {
        let select = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, Some(2), true),
            MontCorrection::ConditionalSelect,
        );
        assert_eq!(
            MontConstructionCore::recipe_for_contract(MontOperation::DeAMont, select),
            Ok(MontUnguardedRecipe::conditional_select())
        );
        let subtract = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, Some(2), true),
            MontCorrection::ConditionalSubtract,
        );
        assert_eq!(
            MontConstructionCore::recipe_for_contract(MontOperation::DeAMont, subtract),
            Ok(MontUnguardedRecipe::mask_carry())
        );
        let fold = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, None, true),
            MontCorrection::Fold,
        );
        assert_eq!(
            MontConstructionCore::recipe_for_contract(MontOperation::DeAMont, fold),
            Ok(MontUnguardedRecipe::mask_carry())
        );
        let guarded = MontOperation::MontMul.preset_contract();
        assert_eq!(
            MontConstructionCore::recipe_for_contract(MontOperation::MontMul, guarded),
            Err(MontCalculusRefusal::GuardedContractHasNoUnguardedRecipe {
                operation: MontOperation::MontMul,
            })
        );
        let no_correction = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, None, true),
            MontCorrection::None,
        );
        assert_eq!(
            MontConstructionCore::recipe_for_contract(MontOperation::DeAMont, no_correction),
            Err(MontCalculusRefusal::MissingCorrectionObligation {
                operation: MontOperation::DeAMont,
            })
        );
    }

    #[test]
    fn unguarded_recipe_renders_the_pinned_templates() {
        let bindings = MontUnguardedBindings::from_decoded("p_generic", 256, "a");
        let select_contract = MontOutputContract::new(
            MontGuard::Unguarded,
            MontEqualityForm::Canonical,
            MontBounds::new(false, Some(2), true),
            MontCorrection::ConditionalSelect,
        );
        let construction = MontConstructionCore::build(
            MontOperation::DeAMont,
            select_contract,
            &roles(64, false, true),
        )
        .expect("construction");
        assert_eq!(
            construction.render_unguarded(&bindings).expect("rendered"),
            MontUnguardedRecipe::conditional_select().render(&bindings)
        );
        assert_eq!(
            MontUnguardedRecipe::conditional_select().render(&bindings),
            MontUnguardedRecipe::conditional_select()
                .render_template()
                .replace("@M@", "p_generic")
                .replace("@F@", "256")
                .replace("@A@", "a")
        );
    }

    #[test]
    fn decoded_roles_are_generic_and_carry_no_literal_keys() {
        let mut haystack = String::new();
        for operation in MontOperation::ALL {
            haystack.push_str(operation.token());
            haystack.push_str(operation.preset_contract().guard.token());
            haystack.push_str(operation.preset_contract().equality.token());
            haystack.push_str(operation.preset_contract().correction.token());
            haystack.push_str(operation.arithmetic().kind().token());
            haystack.push_str(operation.arithmetic().factor().token());
        }
        for obligation in MontOutputObligation::ALL {
            haystack.push_str(obligation.token());
        }
        let tokens: BTreeSet<String> = haystack
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|token| !token.is_empty())
            .map(str::to_lowercase)
            .collect();
        for forbidden in [
            "p256", "p384", "p521", "p25519", "n25519", "sm2", "bignum", "x86", "arm", "rax",
            "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9",
        ] {
            assert!(
                !tokens.contains(forbidden),
                "Montgomery calculus vocabulary contains literal key `{forbidden}`"
            );
        }
    }
}
