//! Shared typed scalar-arithmetic calculus across arithmetic families
//! (T11.116.20).
//!
//! The scalar arithmetic families (`cmul`, `cmadd`, `madd`, `mul`, `mul_trunc`,
//! `sqr`, `tomont`, `montmul`, `montsqr`) all use the same local relation
//!
//! ```text
//! a_i * b_j + s + k = r + B * k'
//! ```
//!
//! where `a_i`, `b_j` are limb operands, `s` is an optional addend limb, `k`
//! the incoming carry, `r` the written result limb and `k'` the outgoing carry.
//! The families differ only in which roles are present and how the per-limb
//! relations are weighted, telescoped, divided by a modulus and conditionally
//! corrected.  This module makes those operations first-class typed primitives:
//!
//! * [`LocalLimbProductCarry`] encodes the local product/carry relation, lowers
//!   it through the canonical [`ProductAccumulator`] relational IR and can
//!   evaluate or check a concrete instance exactly at every width up to 64 bits;
//! * [`WeightedLimbReconstruction`] and [`LimbSplit`] encode weighted limb
//!   reconstruction `total = Σ B^e * limb` and its carry-split special case;
//! * [`CarryTelescope`] composes a consecutive chain of local relations whose
//!   carries link (`k'_{j} = k_{j+1}`) into the weighted telescoped relation
//!   `Σ B^e (a b + s - r) + B^{e_0} k_0 - B^{e_last + 1} k_last' = 0`, and
//!   replays the telescoping against the weighted sum of the local equations;
//! * [`PositionalLimbSum`] exposes the symbolic positional sum through the
//!   shared primitive so `weighted_sum` constructs its definition through it;
//! * [`QuotientRemainder`] and [`ConditionalCorrection`] encode the quotient /
//!   remainder and conditional-correction obligations, lowering through the
//!   canonical [`ModularCongruence`] where applicable.
//!
//! Nothing here names a task id, routine symbol, modulus literal or machine
//! register.  Every role is a decoded [`Quantity`]; the width is an explicit
//! [`ScalarWidth`] and the modulus of a symbolic congruence is a [`BasePoly`].
//! Nothing here runs the kernel: these are typed code-level primitives, not
//! proof text.

use std::fmt;

use super::expr::{BasePoly, LinearEquation, Monomial, Quantity, SymbolicWeight, LIMB_BITS};
use super::relational_ir::{
    CarryRecurrence, ModularCongruence, ProductAccumulator, ProductOperands, RelationalIrError,
    RelationalRelation, WeightedLimbSum,
};

/// The largest limb width the exact evaluator supports in `u128`.
pub const MAX_SCALAR_WIDTH: u32 = 64;

/// A validated limb width `1..=64` with base `B = 2^bits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScalarWidth {
    bits: u32,
}

impl ScalarWidth {
    /// The canonical 64-bit limb width.
    pub const fn limb64() -> ScalarWidth {
        ScalarWidth { bits: LIMB_BITS }
    }

    /// Validate a limb width in `1..=64`.
    pub fn new(bits: u32) -> Result<ScalarWidth, ScalarRefusal> {
        if bits == 0 {
            return Err(ScalarRefusal::ZeroWidth);
        }
        if bits > MAX_SCALAR_WIDTH {
            return Err(ScalarRefusal::WidthTooLarge {
                bits,
                maximum: MAX_SCALAR_WIDTH,
            });
        }
        Ok(ScalarWidth { bits })
    }

    pub fn bits(self) -> u32 {
        self.bits
    }

    /// The radix `B = 2^bits` (valid for `bits <= 64` in `u128`).
    pub fn base(self) -> u128 {
        1u128 << self.bits
    }

    /// The limb mask `B - 1`.
    pub fn mask(self) -> u128 {
        self.base() - 1
    }

    fn require_limb(self, role: &'static str, value: u128) -> Result<(), ScalarRefusal> {
        if value >= self.base() {
            Err(ScalarRefusal::OperandOutOfRange {
                role,
                value,
                width: self.bits,
            })
        } else {
            Ok(())
        }
    }
}

/// Why a scalar-calculus primitive refused an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarRefusal {
    /// A limb width of zero is not a positional base.
    ZeroWidth,
    /// The exact evaluator supports widths up to 64 bits in `u128`.
    WidthTooLarge { bits: u32, maximum: u32 },
    /// A required role name is empty.
    EmptyRole { role: &'static str },
    /// A quantity occurs in two roles of the same relation.
    DuplicateRole {
        role: &'static str,
        first_role: &'static str,
        quantity: String,
    },
    /// Two linked steps disagree on the limb width.
    WidthMismatch { expected: u32, found: u32 },
    /// A limb operand is not below the base `B`.
    OperandOutOfRange {
        role: &'static str,
        value: u128,
        width: u32,
    },
    /// Exact evaluation overflowed `u128`.
    ArithmeticOverflow { operation: &'static str },
    /// A required list field is empty.
    EmptyField { field: &'static str },
    /// A weighted reconstruction repeats an exponent.
    DuplicateExponent { exponent: u32 },
    /// A carry-telescope chain has no steps.
    EmptySteps,
    /// Two adjacent weighted steps do not have consecutive exponents.
    NonConsecutiveExponent {
        step: usize,
        expected: u32,
        found: u32,
    },
    /// A carry link between adjacent steps does not match.
    MismatchedLink {
        step: usize,
        expected: String,
        found: String,
    },
    /// The telescoped equation did not replay against the weighted local sum.
    TelescopeMismatch { detail: String },
    /// A modulus is zero.
    ModulusZero,
    /// A remainder is not strictly below its modulus.
    RemainderOutOfRange { remainder: u128, modulus: u128 },
    /// A correction input is not below `2 * modulus`.
    CorrectionOutOfRange { raw: u128, modulus: u128 },
    /// A concrete evaluation disagreed with the expected value.
    EvaluationMismatch {
        role: &'static str,
        expected: u128,
        found: u128,
    },
    /// The underlying relational IR refused the constructed relation.
    Relational(RelationalIrError),
}

impl fmt::Display for ScalarRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScalarRefusal::ZeroWidth => write!(f, "scalar width must be positive"),
            ScalarRefusal::WidthTooLarge { bits, maximum } => {
                write!(f, "scalar width {bits} exceeds the maximum {maximum}")
            }
            ScalarRefusal::EmptyRole { role } => {
                write!(f, "the scalar role `{role}` is empty")
            }
            ScalarRefusal::DuplicateRole {
                role,
                first_role,
                quantity,
            } => write!(
                f,
                "the scalar role `{role}` reuses `{quantity}` from `{first_role}`"
            ),
            ScalarRefusal::WidthMismatch { expected, found } => {
                write!(
                    f,
                    "scalar width mismatch: expected {expected}, found {found}"
                )
            }
            ScalarRefusal::OperandOutOfRange { role, value, width } => write!(
                f,
                "the scalar {role} value {value} does not fit a {width}-bit limb"
            ),
            ScalarRefusal::ArithmeticOverflow { operation } => {
                write!(f, "exact scalar evaluation overflowed during {operation}")
            }
            ScalarRefusal::EmptyField { field } => {
                write!(f, "the scalar field `{field}` is empty")
            }
            ScalarRefusal::DuplicateExponent { exponent } => {
                write!(f, "the weighted reconstruction repeats exponent {exponent}")
            }
            ScalarRefusal::EmptySteps => {
                write!(f, "a carry telescope requires at least one local step")
            }
            ScalarRefusal::NonConsecutiveExponent {
                step,
                expected,
                found,
            } => write!(
                f,
                "telescope step {step} has exponent {found}, expected {expected}"
            ),
            ScalarRefusal::MismatchedLink {
                step,
                expected,
                found,
            } => write!(
                f,
                "telescope step {step} carry link mismatch: expected `{expected}`, found `{found}`"
            ),
            ScalarRefusal::TelescopeMismatch { detail } => {
                write!(f, "carry telescope replay failed: {detail}")
            }
            ScalarRefusal::ModulusZero => write!(f, "the scalar modulus is zero"),
            ScalarRefusal::RemainderOutOfRange { remainder, modulus } => {
                write!(f, "remainder {remainder} is not below modulus {modulus}")
            }
            ScalarRefusal::CorrectionOutOfRange { raw, modulus } => write!(
                f,
                "correction input {raw} is not below 2*modulus ({modulus})"
            ),
            ScalarRefusal::EvaluationMismatch {
                role,
                expected,
                found,
            } => write!(
                f,
                "concrete scalar {role} mismatch: expected {expected}, found {found}"
            ),
            ScalarRefusal::Relational(error) => {
                write!(f, "relational IR refused the scalar primitive: {error}")
            }
        }
    }
}

impl std::error::Error for ScalarRefusal {}

fn require_role(role: &'static str, quantity: &Quantity) -> Result<(), ScalarRefusal> {
    if quantity.render().trim().is_empty() {
        Err(ScalarRefusal::EmptyRole { role })
    } else {
        Ok(())
    }
}

fn require_distinct(
    role: &'static str,
    quantity: &Quantity,
    others: &[(&'static str, &Quantity)],
) -> Result<(), ScalarRefusal> {
    require_role(role, quantity)?;
    for (other_role, other) in others {
        if quantity == *other {
            return Err(ScalarRefusal::DuplicateRole {
                role,
                first_role: other_role,
                quantity: quantity.render(),
            });
        }
    }
    Ok(())
}

fn map_ir<T>(result: Result<T, RelationalIrError>) -> Result<T, ScalarRefusal> {
    result.map_err(ScalarRefusal::Relational)
}

// ---------------------------------------------------------------------------
// Local limb-product/carry relation
// ---------------------------------------------------------------------------

/// The exact result and outgoing carry of evaluating a local relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalLimbOutcome {
    pub result: u128,
    pub carry_out: u128,
}

/// The local limb-product/carry relation
/// `left * right + addend + carry_in = result + B * carry_out`.
///
/// `addend` (the decoded `s`) and `carry_in` (the incoming carry `k`) are
/// optional: a family such as constant multiplication has no separate addend,
/// while multiply-accumulate families carry both.  The two product operands may
/// be the same quantity (squaring); every other role must be distinct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalLimbProductCarry {
    pub width: ScalarWidth,
    pub left: Quantity,
    pub right: Quantity,
    pub addend: Option<Quantity>,
    pub carry_in: Option<Quantity>,
    pub result: Quantity,
    pub carry_out: Quantity,
}

impl LocalLimbProductCarry {
    pub fn new(
        width: ScalarWidth,
        left: Quantity,
        right: Quantity,
        addend: Option<Quantity>,
        carry_in: Option<Quantity>,
        result: Quantity,
        carry_out: Quantity,
    ) -> Result<LocalLimbProductCarry, ScalarRefusal> {
        let relation = LocalLimbProductCarry {
            width,
            left,
            right,
            addend,
            carry_in,
            result,
            carry_out,
        };
        relation.validate()?;
        Ok(relation)
    }

    pub fn validate(&self) -> Result<(), ScalarRefusal> {
        require_role("left", &self.left)?;
        require_role("right", &self.right)?;
        require_distinct(
            "result",
            &self.result,
            &[("left", &self.left), ("right", &self.right)],
        )?;
        require_distinct(
            "carry_out",
            &self.carry_out,
            &[
                ("left", &self.left),
                ("right", &self.right),
                ("result", &self.result),
            ],
        )?;
        let mut used: Vec<(&'static str, &Quantity)> = vec![
            ("left", &self.left),
            ("right", &self.right),
            ("result", &self.result),
            ("carry_out", &self.carry_out),
        ];
        if let Some(addend) = &self.addend {
            require_distinct("addend", addend, &used)?;
            used.push(("addend", addend));
        }
        if let Some(carry_in) = &self.carry_in {
            require_distinct("carry_in", carry_in, &used)?;
        }
        Ok(())
    }

    /// Lower through the canonical product-accumulator relational IR:
    /// `left*right + addend + carry_in = result + B*carry_out`.
    pub fn to_product_accumulator(&self) -> Result<ProductAccumulator, ScalarRefusal> {
        self.validate()?;
        let mut addends = Vec::new();
        if let Some(addend) = &self.addend {
            addends.push(addend.clone());
        }
        if let Some(carry_in) = &self.carry_in {
            addends.push(carry_in.clone());
        }
        map_ir(ProductAccumulator::new(
            self.width.bits(),
            self.carry_out.clone(),
            self.result.clone(),
            vec![ProductOperands::new(self.left.clone(), self.right.clone())],
            addends,
        ))
    }

    pub fn to_relational_relation(&self) -> Result<RelationalRelation, ScalarRefusal> {
        Ok(RelationalRelation::ProductAccumulator(
            self.to_product_accumulator()?,
        ))
    }

    pub fn to_linear_equation(&self) -> Result<LinearEquation, ScalarRefusal> {
        map_ir(self.to_product_accumulator()?.to_linear_equation())
    }

    /// Whether lowering this primitive reproduces `equation` exactly.
    pub fn equivalent_equation(&self, equation: &LinearEquation) -> bool {
        self.to_linear_equation()
            .map(|lowered| lowered.same_as(equation))
            .unwrap_or(false)
    }

    /// Evaluate the local relation at concrete limb values.  Operand limbs must
    /// be below `B`; arithmetic overflow out of `u128` is refused.
    pub fn evaluate(
        &self,
        left: u128,
        right: u128,
        addend: u128,
        carry_in: u128,
    ) -> Result<LocalLimbOutcome, ScalarRefusal> {
        self.width.require_limb("left", left)?;
        self.width.require_limb("right", right)?;
        let product = left
            .checked_mul(right)
            .ok_or(ScalarRefusal::ArithmeticOverflow {
                operation: "local limb product",
            })?;
        let total = product
            .checked_add(addend)
            .ok_or(ScalarRefusal::ArithmeticOverflow {
                operation: "local addend sum",
            })?
            .checked_add(carry_in)
            .ok_or(ScalarRefusal::ArithmeticOverflow {
                operation: "local carry-in sum",
            })?;
        let base = self.width.base();
        Ok(LocalLimbOutcome {
            result: total % base,
            carry_out: total / base,
        })
    }

    /// Check a concrete instance against the local relation.
    pub fn check_instance(
        &self,
        left: u128,
        right: u128,
        addend: u128,
        carry_in: u128,
        result: u128,
        carry_out: u128,
    ) -> Result<(), ScalarRefusal> {
        let outcome = self.evaluate(left, right, addend, carry_in)?;
        if outcome.result != result {
            return Err(ScalarRefusal::EvaluationMismatch {
                role: "result",
                expected: outcome.result,
                found: result,
            });
        }
        if outcome.carry_out != carry_out {
            return Err(ScalarRefusal::EvaluationMismatch {
                role: "carry_out",
                expected: outcome.carry_out,
                found: carry_out,
            });
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Weighted limb reconstruction and carry splits
// ---------------------------------------------------------------------------

/// One weighted limb `B^exponent * quantity`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedLimbTerm {
    pub exponent: u32,
    pub quantity: Quantity,
}

impl WeightedLimbTerm {
    pub fn new(exponent: u32, quantity: Quantity) -> WeightedLimbTerm {
        WeightedLimbTerm { exponent, quantity }
    }
}

/// A weighted limb reconstruction `result = Σ_j B^{exponent_j} * quantity_j`.
///
/// Exponents are canonicalised in strictly increasing order; a repeated
/// exponent is refused rather than silently combined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedLimbReconstruction {
    pub width: ScalarWidth,
    pub result: Quantity,
    pub terms: Vec<WeightedLimbTerm>,
}

impl WeightedLimbReconstruction {
    pub fn new(
        width: ScalarWidth,
        result: Quantity,
        mut terms: Vec<WeightedLimbTerm>,
    ) -> Result<WeightedLimbReconstruction, ScalarRefusal> {
        require_role("result", &result)?;
        if terms.is_empty() {
            return Err(ScalarRefusal::EmptyField { field: "terms" });
        }
        terms.sort_by_key(|term| term.exponent);
        for (position, term) in terms.iter().enumerate() {
            require_role("limb", &term.quantity)?;
            if position > 0 && terms[position - 1].exponent == term.exponent {
                return Err(ScalarRefusal::DuplicateExponent {
                    exponent: term.exponent,
                });
            }
        }
        let mut others: Vec<(&'static str, &Quantity)> = Vec::new();
        for term in &terms {
            require_distinct("limb", &term.quantity, &others)?;
            others.push(("limb", &term.quantity));
        }
        require_distinct("result", &result, &others)?;
        Ok(WeightedLimbReconstruction {
            width,
            result,
            terms,
        })
    }

    pub fn to_linear_equation(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.result.clone(), BasePoly::constant(1));
        for term in &self.terms {
            relation.add_term(
                term.quantity.clone(),
                BasePoly::base_pow(term.exponent as usize).neg(),
            );
        }
        relation
    }

    /// Evaluate `Σ B^{exponent} * value` exactly; overflow is refused.
    pub fn evaluate_sum(&self, values: &[u128]) -> Result<u128, ScalarRefusal> {
        if values.len() != self.terms.len() {
            return Err(ScalarRefusal::EmptyField {
                field: "weighted values",
            });
        }
        let base = self.width.base();
        let mut total = 0u128;
        for (term, value) in self.terms.iter().zip(values) {
            let mut weight = 1u128;
            for _ in 0..term.exponent {
                weight = weight
                    .checked_mul(base)
                    .ok_or(ScalarRefusal::ArithmeticOverflow {
                        operation: "weighted limb exponent",
                    })?;
            }
            let contribution =
                value
                    .checked_mul(weight)
                    .ok_or(ScalarRefusal::ArithmeticOverflow {
                        operation: "weighted limb term",
                    })?;
            total = total
                .checked_add(contribution)
                .ok_or(ScalarRefusal::ArithmeticOverflow {
                    operation: "weighted limb sum",
                })?;
        }
        Ok(total)
    }
}

/// A limb split `total = low + B * high`, the two-word special case of the
/// weighted reconstruction.  It lowers both to the canonical carry-recurrence
/// IR and to the weighted reconstruction equation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimbSplit {
    pub width: ScalarWidth,
    pub total: Quantity,
    pub low: Quantity,
    pub high: Quantity,
}

impl LimbSplit {
    pub fn new(
        width: ScalarWidth,
        total: Quantity,
        low: Quantity,
        high: Quantity,
    ) -> Result<LimbSplit, ScalarRefusal> {
        let split = LimbSplit {
            width,
            total,
            low,
            high,
        };
        split.validate()?;
        Ok(split)
    }

    pub fn validate(&self) -> Result<(), ScalarRefusal> {
        require_role("total", &self.total)?;
        require_distinct("low", &self.low, &[("total", &self.total)])?;
        require_distinct(
            "high",
            &self.high,
            &[("total", &self.total), ("low", &self.low)],
        )?;
        Ok(())
    }

    pub fn to_weighted_reconstruction(&self) -> Result<WeightedLimbReconstruction, ScalarRefusal> {
        self.validate()?;
        WeightedLimbReconstruction::new(
            self.width,
            self.total.clone(),
            vec![
                WeightedLimbTerm::new(0, self.low.clone()),
                WeightedLimbTerm::new(1, self.high.clone()),
            ],
        )
    }

    pub fn to_carry_recurrence(&self) -> Result<CarryRecurrence, ScalarRefusal> {
        self.validate()?;
        map_ir(CarryRecurrence::new(
            self.width.bits(),
            Some(self.total.clone()),
            Vec::new(),
            self.high.clone(),
            false,
            vec![self.low.clone()],
            None,
        ))
    }

    pub fn to_relational_relation(&self) -> Result<RelationalRelation, ScalarRefusal> {
        Ok(RelationalRelation::Carry(self.to_carry_recurrence()?))
    }

    pub fn to_linear_equation(&self) -> Result<LinearEquation, ScalarRefusal> {
        Ok(self.to_weighted_reconstruction()?.to_linear_equation())
    }
}

/// A single decoded carry recurrence exposed through the shared primitive.
/// `result + side_terms + B*next_carry = sources + previous_carry` when
/// `carry_positive`, else `result + side_terms = sources + previous_carry + B*next_carry`.
pub fn carry_recurrence(
    width: ScalarWidth,
    result: Option<Quantity>,
    side_terms: Vec<Quantity>,
    next_carry: Quantity,
    carry_positive: bool,
    sources: Vec<Quantity>,
    previous_carry: Option<Quantity>,
) -> Result<RelationalRelation, ScalarRefusal> {
    map_ir(
        CarryRecurrence::new(
            width.bits(),
            result,
            side_terms,
            next_carry,
            carry_positive,
            sources,
            previous_carry,
        )
        .map(RelationalRelation::Carry),
    )
}

// ---------------------------------------------------------------------------
// Positional weighted-limb sum
// ---------------------------------------------------------------------------

/// The symbolic positional sum `total = B^offset · Σ_{j<bound} B^j · limb(j)`
/// exposed as a shared primitive around [`WeightedLimbSum`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionalLimbSum {
    width: ScalarWidth,
    inner: WeightedLimbSum,
}

impl PositionalLimbSum {
    pub fn new(
        width: ScalarWidth,
        total: Quantity,
        limb: Quantity,
        index: impl Into<String>,
        bound: impl Into<String>,
        weight: SymbolicWeight,
        initial_offset: usize,
    ) -> Result<PositionalLimbSum, ScalarRefusal> {
        let inner = map_ir(WeightedLimbSum::new(
            total,
            limb,
            index,
            bound,
            weight,
            initial_offset,
            width.bits(),
        ))?;
        Ok(PositionalLimbSum { width, inner })
    }

    pub fn width(&self) -> ScalarWidth {
        self.width
    }

    pub fn inner(&self) -> &WeightedLimbSum {
        &self.inner
    }

    pub fn relational_relation(&self) -> RelationalRelation {
        RelationalRelation::WeightedSum(self.inner.clone())
    }

    pub fn to_linear_equation(&self) -> Result<LinearEquation, ScalarRefusal> {
        map_ir(self.inner.to_linear_equation())
    }
}

// ---------------------------------------------------------------------------
// Carry telescope
// ---------------------------------------------------------------------------

/// One weighted local step in a carry-telescope chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelescopedStep {
    pub exponent: u32,
    pub local: LocalLimbProductCarry,
}

/// A consecutive chain of local limb-product/carry relations whose outgoing
/// carry of step `j` is the incoming carry of step `j + 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryTelescope {
    pub width: ScalarWidth,
    pub steps: Vec<TelescopedStep>,
}

impl CarryTelescope {
    pub fn new(
        width: ScalarWidth,
        steps: Vec<TelescopedStep>,
    ) -> Result<CarryTelescope, ScalarRefusal> {
        let telescope = CarryTelescope { width, steps };
        telescope.validate()?;
        Ok(telescope)
    }

    /// Build a chain with consecutive exponents `0..len-1`.
    pub fn from_chain(
        width: ScalarWidth,
        locals: Vec<LocalLimbProductCarry>,
    ) -> Result<CarryTelescope, ScalarRefusal> {
        if locals.is_empty() {
            return Err(ScalarRefusal::EmptySteps);
        }
        let steps = locals
            .into_iter()
            .enumerate()
            .map(|(index, local)| TelescopedStep {
                exponent: index as u32,
                local,
            })
            .collect();
        CarryTelescope::new(width, steps)
    }

    pub fn validate(&self) -> Result<(), ScalarRefusal> {
        if self.steps.is_empty() {
            return Err(ScalarRefusal::EmptySteps);
        }
        for (index, step) in self.steps.iter().enumerate() {
            step.local.validate()?;
            if step.local.width != self.width {
                return Err(ScalarRefusal::WidthMismatch {
                    expected: self.width.bits(),
                    found: step.local.width.bits(),
                });
            }
            if index == 0 {
                continue;
            }
            let previous = &self.steps[index - 1];
            let expected =
                previous
                    .exponent
                    .checked_add(1)
                    .ok_or(ScalarRefusal::ArithmeticOverflow {
                        operation: "telescope exponent",
                    })?;
            if step.exponent != expected {
                return Err(ScalarRefusal::NonConsecutiveExponent {
                    step: index,
                    expected,
                    found: step.exponent,
                });
            }
            match &step.local.carry_in {
                Some(carry_in) if *carry_in == previous.local.carry_out => {}
                Some(carry_in) => {
                    return Err(ScalarRefusal::MismatchedLink {
                        step: index,
                        expected: previous.local.carry_out.render(),
                        found: carry_in.render(),
                    });
                }
                None => {
                    return Err(ScalarRefusal::MismatchedLink {
                        step: index,
                        expected: previous.local.carry_out.render(),
                        found: "<absent>".to_string(),
                    });
                }
            }
        }
        Ok(())
    }

    /// The weighted sum `Σ_j B^{exponent_j} * L_j` of the local equations.
    pub fn weighted_local_sum(&self) -> Result<LinearEquation, ScalarRefusal> {
        self.validate()?;
        let mut sum = LinearEquation::zero();
        for step in &self.steps {
            let weight = BasePoly::base_pow(step.exponent as usize);
            let equation = step.local.to_linear_equation()?;
            sum = sum.add(&equation.scale(&weight));
        }
        Ok(sum)
    }

    /// The telescoped aggregate, with linked carries cancelled:
    /// `Σ_j B^{e_j}(a_j b_j + s_j - r_j) + B^{e_0} k_0 - B^{e_last + 1} k_last' = 0`.
    pub fn telescoped_equation(&self) -> Result<LinearEquation, ScalarRefusal> {
        self.validate()?;
        let mut relation = LinearEquation::zero();
        for (index, step) in self.steps.iter().enumerate() {
            let weight = BasePoly::base_pow(step.exponent as usize);
            let local = &step.local;
            relation.add_monomial(Monomial::product(&local.left, &local.right), weight.clone());
            if let Some(addend) = &local.addend {
                relation.add_term(addend.clone(), weight.clone());
            }
            relation.add_term(local.result.clone(), weight.neg());
            if index == 0 {
                if let Some(carry_in) = &local.carry_in {
                    relation.add_term(carry_in.clone(), weight);
                }
            }
        }
        let last = self.steps.last().expect("validated non-empty telescope");
        let terminal_weight =
            last.exponent
                .checked_add(1)
                .ok_or(ScalarRefusal::ArithmeticOverflow {
                    operation: "telescope terminal exponent",
                })?;
        relation.add_term(
            last.local.carry_out.clone(),
            BasePoly::base_pow(terminal_weight as usize).neg(),
        );
        let weighted = self.weighted_local_sum()?;
        if !relation.same_as(&weighted) {
            return Err(ScalarRefusal::TelescopeMismatch {
                detail: "telescoped aggregate differs from the weighted local sum".to_string(),
            });
        }
        Ok(relation)
    }

    pub fn check(&self) -> bool {
        self.telescoped_equation().is_ok()
    }

    /// The written limb terms `r_j` of the chain as a weighted reconstruction.
    pub fn result_terms(&self) -> Result<Vec<WeightedLimbTerm>, ScalarRefusal> {
        self.validate()?;
        Ok(self
            .steps
            .iter()
            .map(|step| WeightedLimbTerm::new(step.exponent, step.local.result.clone()))
            .collect())
    }

    /// Build the weighted reconstruction `total = Σ_j B^{e_j} r_j` for the
    /// written limbs of the chain.
    pub fn result_reconstruction(
        &self,
        total: Quantity,
    ) -> Result<WeightedLimbReconstruction, ScalarRefusal> {
        WeightedLimbReconstruction::new(self.width, total, self.result_terms()?)
    }

    pub fn initial_carry(&self) -> Option<&Quantity> {
        self.steps
            .first()
            .and_then(|step| step.local.carry_in.as_ref())
    }

    pub fn terminal_carry(&self) -> Option<&Quantity> {
        self.steps.last().map(|step| &step.local.carry_out)
    }
}

// ---------------------------------------------------------------------------
// Quotient / remainder and conditional correction obligations
// ---------------------------------------------------------------------------

/// The exact quotient/remainder obligation
/// `value = modulus * quotient + remainder`, with the canonical congruence
/// `value ≡ remainder (mod modulus)` used as the witness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotientRemainder {
    pub width: ScalarWidth,
    pub value: Quantity,
    pub modulus: BasePoly,
    pub quotient: Quantity,
    pub remainder: Quantity,
}

impl QuotientRemainder {
    pub fn new(
        width: ScalarWidth,
        value: Quantity,
        modulus: BasePoly,
        quotient: Quantity,
        remainder: Quantity,
    ) -> Result<QuotientRemainder, ScalarRefusal> {
        let obligation = QuotientRemainder {
            width,
            value,
            modulus,
            quotient,
            remainder,
        };
        obligation.to_congruence()?;
        Ok(obligation)
    }

    pub fn to_congruence(&self) -> Result<ModularCongruence, ScalarRefusal> {
        require_role("value", &self.value)?;
        require_distinct("quotient", &self.quotient, &[("value", &self.value)])?;
        require_distinct(
            "remainder",
            &self.remainder,
            &[("value", &self.value), ("quotient", &self.quotient)],
        )?;
        map_ir(ModularCongruence::new(
            self.value.clone(),
            self.remainder.clone(),
            self.modulus.clone(),
            self.quotient.clone(),
            None,
        ))
    }

    pub fn to_relational_relation(&self) -> Result<RelationalRelation, ScalarRefusal> {
        Ok(RelationalRelation::Congruence(self.to_congruence()?))
    }

    pub fn to_linear_equation(&self) -> Result<LinearEquation, ScalarRefusal> {
        map_ir(self.to_congruence()?.to_linear_equation())
    }

    /// Evaluate `quotient * modulus + remainder` exactly and require a canonical
    /// remainder `0 <= remainder < modulus`.
    pub fn evaluate(quotient: u128, modulus: u128, remainder: u128) -> Result<u128, ScalarRefusal> {
        if modulus == 0 {
            return Err(ScalarRefusal::ModulusZero);
        }
        if remainder >= modulus {
            return Err(ScalarRefusal::RemainderOutOfRange { remainder, modulus });
        }
        let product = quotient
            .checked_mul(modulus)
            .ok_or(ScalarRefusal::ArithmeticOverflow {
                operation: "quotient times modulus",
            })?;
        product
            .checked_add(remainder)
            .ok_or(ScalarRefusal::ArithmeticOverflow {
                operation: "quotient product plus remainder",
            })
    }

    /// Check a concrete instance of the quotient/remainder obligation.
    pub fn check_instance(
        &self,
        value: u128,
        modulus: u128,
        quotient: u128,
        remainder: u128,
    ) -> Result<(), ScalarRefusal> {
        let expected = Self::evaluate(quotient, modulus, remainder)?;
        if expected != value {
            return Err(ScalarRefusal::EvaluationMismatch {
                role: "quotient remainder value",
                expected,
                found: value,
            });
        }
        Ok(())
    }
}

/// The two outcomes of one conditional modulus correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CorrectionBranch {
    /// `raw < modulus`: the corrected value equals the raw value.
    Keep,
    /// `modulus <= raw < 2*modulus`: subtract one modulus.
    Subtract,
}

/// The branch equations of a [`ConditionalCorrection`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionCases {
    pub keep: LinearEquation,
    pub subtract: LinearEquation,
}

/// The conditional-correction obligation
/// `raw = corrected + modulus * borrow`, with `borrow in {0, 1}`:
/// the `borrow = 0` branch is `raw = corrected`, the `borrow = 1` branch is
/// `raw = corrected + modulus`.  The modulus and borrow are decoded quantities,
/// never modulus literals or flags baked into this module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionalCorrection {
    pub width: ScalarWidth,
    pub raw: Quantity,
    pub corrected: Quantity,
    pub modulus: Quantity,
    pub borrow: Quantity,
}

impl ConditionalCorrection {
    pub fn new(
        width: ScalarWidth,
        raw: Quantity,
        corrected: Quantity,
        modulus: Quantity,
        borrow: Quantity,
    ) -> Result<ConditionalCorrection, ScalarRefusal> {
        let correction = ConditionalCorrection {
            width,
            raw,
            corrected,
            modulus,
            borrow,
        };
        correction.validate()?;
        Ok(correction)
    }

    pub fn validate(&self) -> Result<(), ScalarRefusal> {
        require_role("raw", &self.raw)?;
        require_distinct("corrected", &self.corrected, &[("raw", &self.raw)])?;
        require_distinct(
            "modulus",
            &self.modulus,
            &[("raw", &self.raw), ("corrected", &self.corrected)],
        )?;
        require_distinct(
            "borrow",
            &self.borrow,
            &[
                ("raw", &self.raw),
                ("corrected", &self.corrected),
                ("modulus", &self.modulus),
            ],
        )?;
        Ok(())
    }

    /// The full relation `raw - corrected - modulus * borrow = 0`.
    pub fn to_linear_equation(&self) -> Result<LinearEquation, ScalarRefusal> {
        self.validate()?;
        let mut relation = LinearEquation::zero();
        relation.add_term(self.raw.clone(), BasePoly::constant(1));
        relation.add_term(self.corrected.clone(), BasePoly::constant(-1));
        relation.add_monomial(
            Monomial::product(&self.modulus, &self.borrow),
            BasePoly::constant(-1),
        );
        Ok(relation)
    }

    /// The two branch equations obtained by fixing the borrow flag.
    pub fn cases(&self) -> Result<CorrectionCases, ScalarRefusal> {
        self.validate()?;
        let mut keep = LinearEquation::zero();
        keep.add_term(self.raw.clone(), BasePoly::constant(1));
        keep.add_term(self.corrected.clone(), BasePoly::constant(-1));
        let mut subtract = LinearEquation::zero();
        subtract.add_term(self.raw.clone(), BasePoly::constant(1));
        subtract.add_term(self.corrected.clone(), BasePoly::constant(-1));
        subtract.add_term(self.modulus.clone(), BasePoly::constant(-1));
        Ok(CorrectionCases { keep, subtract })
    }

    /// Decide the branch for a raw value and numeric modulus.
    pub fn expected_branch(raw: u128, modulus: u128) -> Result<CorrectionBranch, ScalarRefusal> {
        if modulus == 0 {
            return Err(ScalarRefusal::ModulusZero);
        }
        if raw < modulus {
            return Ok(CorrectionBranch::Keep);
        }
        let reduced = raw - modulus;
        if reduced >= modulus {
            return Err(ScalarRefusal::CorrectionOutOfRange { raw, modulus });
        }
        Ok(CorrectionBranch::Subtract)
    }

    /// Check a concrete instance of the conditional correction.
    pub fn check_instance(
        &self,
        raw: u128,
        modulus: u128,
        corrected: u128,
    ) -> Result<CorrectionBranch, ScalarRefusal> {
        let branch = Self::expected_branch(raw, modulus)?;
        let expected = match branch {
            CorrectionBranch::Keep => raw,
            CorrectionBranch::Subtract => raw - modulus,
        };
        if expected != corrected {
            return Err(ScalarRefusal::EvaluationMismatch {
                role: "corrected",
                expected,
                found: corrected,
            });
        }
        Ok(branch)
    }
}

#[cfg(test)]
mod tests {
    use super::super::expr::LIMB_BITS;
    use super::*;

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    fn local(width: u32, with_addend: bool) -> LocalLimbProductCarry {
        let width = ScalarWidth::new(width).expect("valid width");
        LocalLimbProductCarry::new(
            width,
            q("a_i"),
            q("b_j"),
            with_addend.then(|| q("s")),
            Some(q("k")),
            q("r"),
            q("k_next"),
        )
        .expect("valid local relation")
    }

    #[test]
    fn widths_validate_and_refuse_zero_or_too_large() {
        for bits in [1, 8, 16, 32, 64] {
            let width = ScalarWidth::new(bits).expect("valid width");
            assert_eq!(width.bits(), bits);
            assert_eq!(width.mask(), (1u128 << bits) - 1);
        }
        assert_eq!(ScalarWidth::new(0), Err(ScalarRefusal::ZeroWidth));
        assert_eq!(
            ScalarWidth::new(65),
            Err(ScalarRefusal::WidthTooLarge {
                bits: 65,
                maximum: MAX_SCALAR_WIDTH
            })
        );
    }

    #[test]
    fn local_relation_lowers_and_evaluates_across_widths() {
        for bits in [8u32, 16, 32, 64] {
            let relation = local(bits, true);
            let accumulator = relation.to_product_accumulator().expect("lowers");
            assert_eq!(accumulator.base_bits, bits);
            assert_eq!(
                relation.to_linear_equation().expect("equation"),
                accumulator.to_linear_equation().expect("equation")
            );
            assert_eq!(
                relation.to_relational_relation().expect("relation"),
                RelationalRelation::ProductAccumulator(accumulator)
            );
            let base = 1u128 << bits;
            let left = base - 2;
            let right = base - 3;
            let addend = base - 5;
            let carry = 7;
            let outcome = relation
                .evaluate(left, right, addend, carry)
                .expect("evaluates");
            assert_eq!(outcome.result, (left * right + addend + carry) % base);
            assert_eq!(outcome.carry_out, (left * right + addend + carry) / base);
            relation
                .check_instance(
                    left,
                    right,
                    addend,
                    carry,
                    outcome.result,
                    outcome.carry_out,
                )
                .expect("instance matches");
        }
    }

    #[test]
    fn local_relation_refuses_invalid_roles_and_overflow() {
        let width = ScalarWidth::new(64).expect("width");
        let duplicate = LocalLimbProductCarry::new(
            width,
            q("a"),
            q("b"),
            Some(q("k")),
            Some(q("k")),
            q("r"),
            q("k_next"),
        );
        assert!(matches!(
            duplicate,
            Err(ScalarRefusal::DuplicateRole { .. })
        ));
        let empty =
            LocalLimbProductCarry::new(width, q(" "), q("b"), None, None, q("r"), q("k_next"));
        assert_eq!(empty, Err(ScalarRefusal::EmptyRole { role: "left" }));
        let relation = local(64, true);
        assert_eq!(
            relation.evaluate(1u128 << 64, 1, 0, 0),
            Err(ScalarRefusal::OperandOutOfRange {
                role: "left",
                value: 1u128 << 64,
                width: 64
            })
        );
        assert_eq!(
            relation.evaluate(u64::MAX as u128, u64::MAX as u128, u128::MAX, 0),
            Err(ScalarRefusal::ArithmeticOverflow {
                operation: "local addend sum"
            })
        );
        assert_eq!(
            relation.check_instance(1, 2, 3, 4, 10, 0),
            Err(ScalarRefusal::EvaluationMismatch {
                role: "result",
                expected: 9,
                found: 10
            })
        );
    }

    #[test]
    fn limb_split_and_weighted_reconstruction_agree() {
        let width = ScalarWidth::new(64).expect("width");
        let split = LimbSplit::new(width, q("Z"), q("z0"), q("Z_hi")).expect("split");
        let reconstruction = split.to_weighted_reconstruction().expect("reconstruction");
        let equation = split.to_linear_equation().expect("equation");
        assert_eq!(equation, reconstruction.to_linear_equation());
        assert_eq!(
            split
                .to_relational_relation()
                .expect("relation")
                .to_linear_equation()
                .expect("carry equation"),
            equation
        );
        assert_eq!(
            reconstruction.evaluate_sum(&[5, 2]).expect("weighted sum"),
            5 + 2 * (1u128 << 64)
        );
        let duplicate = WeightedLimbReconstruction::new(
            width,
            q("Z"),
            vec![
                WeightedLimbTerm::new(1, q("a")),
                WeightedLimbTerm::new(1, q("b")),
            ],
        );
        assert_eq!(
            duplicate,
            Err(ScalarRefusal::DuplicateExponent { exponent: 1 })
        );
        let empty = WeightedLimbReconstruction::new(width, q("Z"), Vec::new());
        assert_eq!(empty, Err(ScalarRefusal::EmptyField { field: "terms" }));
    }

    #[test]
    fn carry_telescope_composes_consecutive_linked_steps() {
        let width = ScalarWidth::new(64).expect("width");
        let mut steps = Vec::new();
        for index in 0..3 {
            let carry_in = if index == 0 {
                Some(q("k0"))
            } else {
                Some(q(&format!("k{index}")))
            };
            let result = q(&format!("r{index}"));
            let relation = LocalLimbProductCarry::new(
                width,
                q(&format!("a{index}")),
                q(&format!("b{index}")),
                Some(q(&format!("s{index}"))),
                carry_in,
                result,
                q(&format!("k{}", index + 1)),
            )
            .expect("step");
            steps.push(TelescopedStep {
                exponent: index as u32,
                local: relation,
            });
        }
        let telescope = CarryTelescope::new(width, steps).expect("telescope");
        assert!(telescope.check());
        let weighted = telescope.weighted_local_sum().expect("weighted sum");
        let telescoped = telescope.telescoped_equation().expect("telescoped");
        assert!(telescoped.same_as(&weighted));
        // The carry terms telescope: k0 survives at B^0 and k3 at -B^3.
        assert_eq!(
            telescoped.coefficient(&q("k0")),
            Some(&BasePoly::constant(1))
        );
        assert_eq!(
            telescoped.coefficient(&q("k1")),
            None,
            "intermediate carries cancel"
        );
        assert_eq!(
            telescoped.coefficient(&q("k3")),
            Some(&BasePoly::base_pow(3).neg())
        );
        assert_eq!(telescope.initial_carry(), Some(&q("k0")));
        assert_eq!(telescope.terminal_carry(), Some(&q("k3")));
        let reconstruction = telescope
            .result_reconstruction(q("R"))
            .expect("result reconstruction");
        assert_eq!(reconstruction.to_linear_equation(), {
            let mut expected = LinearEquation::zero();
            expected.add_term(q("R"), BasePoly::constant(1));
            expected.add_term(q("r0"), BasePoly::constant(-1));
            expected.add_term(q("r1"), BasePoly::base_pow(1).neg());
            expected.add_term(q("r2"), BasePoly::base_pow(2).neg());
            expected
        });
    }

    #[test]
    fn carry_telescope_refuses_mismatched_links_and_exponents() {
        let width = ScalarWidth::new(64).expect("width");
        let first = LocalLimbProductCarry::new(
            width,
            q("a0"),
            q("b0"),
            None,
            Some(q("k0")),
            q("r0"),
            q("k1"),
        )
        .expect("first");
        let wrong_link = LocalLimbProductCarry::new(
            width,
            q("a1"),
            q("b1"),
            None,
            Some(q("other_carry")),
            q("r1"),
            q("k2"),
        )
        .expect("second");
        let mismatch = CarryTelescope::new(
            width,
            vec![
                TelescopedStep {
                    exponent: 0,
                    local: first.clone(),
                },
                TelescopedStep {
                    exponent: 1,
                    local: wrong_link,
                },
            ],
        );
        assert!(matches!(
            mismatch,
            Err(ScalarRefusal::MismatchedLink { step: 1, .. })
        ));
        let second = LocalLimbProductCarry::new(
            width,
            q("a1"),
            q("b1"),
            None,
            Some(q("k1")),
            q("r1"),
            q("k2"),
        )
        .expect("second");
        let gap = CarryTelescope::new(
            width,
            vec![
                TelescopedStep {
                    exponent: 0,
                    local: first,
                },
                TelescopedStep {
                    exponent: 2,
                    local: second,
                },
            ],
        );
        assert_eq!(
            gap,
            Err(ScalarRefusal::NonConsecutiveExponent {
                step: 1,
                expected: 1,
                found: 2
            })
        );
        let width_mismatch = LocalLimbProductCarry::new(
            ScalarWidth::new(32).expect("32"),
            q("a1"),
            q("b1"),
            None,
            Some(q("k1")),
            q("r1"),
            q("k2"),
        )
        .expect("32-bit");
        let mismatch_width = CarryTelescope::new(
            width,
            vec![
                TelescopedStep {
                    exponent: 0,
                    local: local(64, false),
                },
                TelescopedStep {
                    exponent: 1,
                    local: width_mismatch,
                },
            ],
        );
        assert_eq!(
            mismatch_width,
            Err(ScalarRefusal::WidthMismatch {
                expected: 64,
                found: 32
            })
        );
    }

    #[test]
    fn quotient_remainder_lowers_and_checks_instances() {
        let width = ScalarWidth::new(64).expect("width");
        let obligation = QuotientRemainder::new(
            width,
            q("value"),
            BasePoly::modulus(),
            q("quotient"),
            q("remainder"),
        )
        .expect("quotient/remainder");
        assert!(matches!(
            obligation.to_relational_relation().expect("relation"),
            RelationalRelation::Congruence(_)
        ));
        assert_eq!(QuotientRemainder::evaluate(7, 11, 4).expect("evaluate"), 81);
        obligation.check_instance(81, 11, 7, 4).expect("instance");
        assert_eq!(
            QuotientRemainder::evaluate(1, 0, 0),
            Err(ScalarRefusal::ModulusZero)
        );
        assert_eq!(
            QuotientRemainder::evaluate(1, 11, 11),
            Err(ScalarRefusal::RemainderOutOfRange {
                remainder: 11,
                modulus: 11
            })
        );
        assert_eq!(
            QuotientRemainder::evaluate(u128::MAX, 2, 0),
            Err(ScalarRefusal::ArithmeticOverflow {
                operation: "quotient times modulus"
            })
        );
        assert_eq!(
            obligation.check_instance(80, 11, 7, 4),
            Err(ScalarRefusal::EvaluationMismatch {
                role: "quotient remainder value",
                expected: 81,
                found: 80
            })
        );
    }

    #[test]
    fn conditional_correction_encodes_keep_and_subtract_branches() {
        let width = ScalarWidth::new(64).expect("width");
        let correction =
            ConditionalCorrection::new(width, q("raw"), q("corrected"), q("modulus"), q("borrow"))
                .expect("correction");
        let cases = correction.cases().expect("cases");
        let mut keep = LinearEquation::zero();
        keep.add_term(q("raw"), BasePoly::constant(1));
        keep.add_term(q("corrected"), BasePoly::constant(-1));
        assert!(cases.keep.same_as(&keep));
        let mut subtract = LinearEquation::zero();
        subtract.add_term(q("raw"), BasePoly::constant(1));
        subtract.add_term(q("corrected"), BasePoly::constant(-1));
        subtract.add_term(q("modulus"), BasePoly::constant(-1));
        assert!(cases.subtract.same_as(&subtract));
        let relation = correction.to_linear_equation().expect("relation");
        assert_eq!(
            relation.coefficient(&q("raw")),
            Some(&BasePoly::constant(1))
        );
        assert_eq!(
            relation.coefficient(&q("corrected")),
            Some(&BasePoly::constant(-1))
        );
        assert_eq!(
            relation.coefficient_of(&Monomial::product(&q("modulus"), &q("borrow"))),
            Some(&BasePoly::constant(-1))
        );

        assert_eq!(
            ConditionalCorrection::expected_branch(3, 11),
            Ok(CorrectionBranch::Keep)
        );
        assert_eq!(
            ConditionalCorrection::expected_branch(11, 11),
            Ok(CorrectionBranch::Subtract)
        );
        assert_eq!(
            ConditionalCorrection::expected_branch(21, 11),
            Ok(CorrectionBranch::Subtract)
        );
        assert_eq!(
            ConditionalCorrection::expected_branch(22, 11),
            Err(ScalarRefusal::CorrectionOutOfRange {
                raw: 22,
                modulus: 11
            })
        );
        assert_eq!(
            ConditionalCorrection::expected_branch(1, 0),
            Err(ScalarRefusal::ModulusZero)
        );
        assert_eq!(
            correction.check_instance(21, 11, 10),
            Ok(CorrectionBranch::Subtract)
        );
        assert_eq!(
            correction.check_instance(21, 11, 11),
            Err(ScalarRefusal::EvaluationMismatch {
                role: "corrected",
                expected: 10,
                found: 11
            })
        );
    }

    #[test]
    fn positional_limb_sum_round_trips_weighted_limb_sum() {
        let width = ScalarWidth::new(64).expect("width");
        let sum = PositionalLimbSum::new(
            width,
            q("Q"),
            q("d"),
            "j",
            "K",
            SymbolicWeight::symbolic("j"),
            0,
        )
        .expect("positional sum");
        let inner = WeightedLimbSum::new(
            q("Q"),
            q("d"),
            "j",
            "K",
            SymbolicWeight::symbolic("j"),
            0,
            LIMB_BITS,
        )
        .expect("weighted limb sum");
        assert_eq!(sum.inner(), &inner);
        assert_eq!(sum.width().bits(), 64);
        assert_eq!(
            sum.relational_relation(),
            RelationalRelation::WeightedSum(inner.clone())
        );
        assert_eq!(
            sum.to_linear_equation().expect("equation"),
            inner.to_linear_equation().expect("equation")
        );
        assert!(sum.relational_relation().render().contains("B^j"));
    }
}
