//! Canonical relational arithmetic intermediate representation (T11.104.6).
//!
//! Instruction sequences are lowered into the semantic arithmetic relations
//! below, independently of instruction syntax:
//!
//! * [`WeightedLimbSum`] — `total = B^offset · Σ_{j<bound} B^j · limb(j)`;
//! * [`CarryRecurrence`] — a carry/borrow recurrence
//!   `v + B·c_next = u + c_prev` (and its split/vanishing orientations);
//! * [`ModularCongruence`] — `x ≡ y (mod n)` with a quotient/remainder witness;
//! * [`ProductAccumulator`] — `B·hi + lo = x·y` (or a product-sum with extra
//!   addends);
//! * [`MemoryFrameCondition`] — a region write set, a non-overlap condition, or
//!   a preserved frame;
//! * [`LoopInvariant`] — a canonical set of relations at a program point and
//!   loop index.
//!
//! [`LinearEquation`] / [`Quantity`] remain the algebraic substrate.  Every
//! algebraic relation form here has an exact lowering to a `LinearEquation` and
//! a typed lifting back that refuses shapes it does not recognise instead of
//! guessing.  Memory-frame conditions and loop invariants are not linear
//! equations; their lowering refuses with [`RelationalIrError::NotAlgebraic`]
//! while a loop invariant can lower each of its atomic relations individually.

use super::expr::{
    fresh_binder, Base, BasePoly, Expr, IndexVar, IndexedExpr, LinearEquation, Monomial,
    ProjectionError, Quantity, RegionWrites, SymbolicWeight, ValueTerm, LIMB_BITS,
};
use std::fmt;

/// Why a relational-IR value or conversion was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationalIrError {
    /// A required textual field is empty.
    EmptyField {
        relation: &'static str,
        field: &'static str,
    },
    /// A limb base of zero is not a positional base.
    ZeroBase { relation: &'static str },
    /// A limb base this relation cannot lower.
    UnsupportedBase {
        relation: &'static str,
        expected: u32,
        found: u32,
    },
    /// The explicit weight does not match the explicit index.
    WeightMismatch { expected: String, found: String },
    /// The weight has no symbolic index to lift into the relation.
    UnsupportedWeight {
        relation: &'static str,
        weight: String,
    },
    /// The equation or structured value has a shape the canonical form rejects.
    UnsupportedShape {
        relation: &'static str,
        detail: String,
    },
    /// The equation contains a monomial outside the relation's admitted degree.
    UnsupportedMonomial {
        relation: &'static str,
        detail: String,
    },
    /// The equation carries a coefficient outside the canonical form.
    UnsupportedCoefficient {
        relation: &'static str,
        detail: String,
    },
    /// A role the lifting needs is absent from the equation.
    MissingRole {
        relation: &'static str,
        role: &'static str,
    },
    /// A role is present with the wrong coefficient.
    WrongCoefficient {
        relation: &'static str,
        role: &'static str,
        expected: String,
        found: String,
    },
    /// A coefficient is parameter-bearing where a `Z[B]` projection is needed.
    Projection {
        relation: &'static str,
        error: ProjectionError,
    },
    /// A modulus is zero.
    ZeroModulus,
    /// The relation is not a single linear equation.
    NotAlgebraic { kind: &'static str },
    /// A loop invariant may not directly contain another loop invariant.
    NestedLoopInvariant,
    /// A loop invariant must carry at least one relation.
    EmptyInvariant,
    /// The region write summary is conservative (`unknown`), not a frame fact.
    UnknownRegion { region: String },
}

impl fmt::Display for RelationalIrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelationalIrError::EmptyField { relation, field } => {
                write!(f, "{relation}: the `{field}` field is empty")
            }
            RelationalIrError::ZeroBase { relation } => {
                write!(f, "{relation}: the limb base is zero")
            }
            RelationalIrError::UnsupportedBase {
                relation,
                expected,
                found,
            } => write!(
                f,
                "{relation}: limb base {found} is not the lowering base {expected}"
            ),
            RelationalIrError::WeightMismatch { expected, found } => write!(
                f,
                "weighted-limb-sum: the weight `{found}` does not match the index weight `{expected}`"
            ),
            RelationalIrError::UnsupportedWeight { relation, weight } => write!(
                f,
                "{relation}: the weight `{weight}` has no symbolic index"
            ),
            RelationalIrError::UnsupportedShape { relation, detail } => {
                write!(f, "{relation}: {detail}")
            }
            RelationalIrError::UnsupportedMonomial { relation, detail } => {
                write!(f, "{relation}: {detail}")
            }
            RelationalIrError::UnsupportedCoefficient { relation, detail } => {
                write!(f, "{relation}: {detail}")
            }
            RelationalIrError::MissingRole { relation, role } => {
                write!(f, "{relation}: the role `{role}` is absent from the relation")
            }
            RelationalIrError::WrongCoefficient {
                relation,
                role,
                expected,
                found,
            } => write!(
                f,
                "{relation}: the role `{role}` must have coefficient `{expected}`, found `{found}`"
            ),
            RelationalIrError::Projection { relation, error } => {
                write!(f, "{relation}: {error}")
            }
            RelationalIrError::ZeroModulus => write!(f, "modular-congruence: the modulus is zero"),
            RelationalIrError::NotAlgebraic { kind } => {
                write!(f, "the `{kind}` relation is not a single linear equation")
            }
            RelationalIrError::NestedLoopInvariant => {
                write!(f, "a loop invariant cannot directly contain another loop invariant")
            }
            RelationalIrError::EmptyInvariant => {
                write!(f, "a loop invariant must carry at least one relation")
            }
            RelationalIrError::UnknownRegion { region } => write!(
                f,
                "memory-frame: the region `{region}` has no known write set"
            ),
        }
    }
}

impl std::error::Error for RelationalIrError {}

fn require_nonempty(
    relation: &'static str,
    field: &'static str,
    value: &str,
) -> Result<(), RelationalIrError> {
    if value.trim().is_empty() {
        Err(RelationalIrError::EmptyField { relation, field })
    } else {
        Ok(())
    }
}

fn require_quantity(
    relation: &'static str,
    field: &'static str,
    quantity: &Quantity,
) -> Result<(), RelationalIrError> {
    require_nonempty(relation, field, &quantity.render())
}

fn require_base(relation: &'static str, base_bits: u32) -> Result<(), RelationalIrError> {
    if base_bits == 0 {
        Err(RelationalIrError::ZeroBase { relation })
    } else {
        Ok(())
    }
}

fn render_weight(weight: &SymbolicWeight) -> String {
    match weight {
        SymbolicWeight::Unit => "B^0".to_string(),
        SymbolicWeight::Fixed(exponent) => format!("B^{exponent}"),
        SymbolicWeight::Symbolic(index) => format!("B^{index}"),
    }
}

fn join_rendered(terms: &[String]) -> String {
    if terms.is_empty() {
        "0".to_string()
    } else {
        terms.join(" + ")
    }
}

// ---------------------------------------------------------------------------
// Weighted limb sum
// ---------------------------------------------------------------------------

/// The weighted positional limb sum
/// `total = B^initial_offset · Σ_{j<bound} B^j · limb(j)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedLimbSum {
    /// The aggregate quantity on the left (`Q`).
    pub total: Quantity,
    /// The per-index limb (`limb(j)`).
    pub limb: Quantity,
    /// The semantic index that supplies the positional weight (`j`).
    pub index: String,
    /// The summation bound (`K`).
    pub bound: String,
    /// The explicit positional weight (`B^index`).
    pub weight: SymbolicWeight,
    /// The shift `initial_offset` of the outer factor `B^initial_offset`.
    pub initial_offset: usize,
    /// The limb base width in bits (64 for the decoded positional sum).
    pub base_bits: u32,
}

impl WeightedLimbSum {
    pub fn new(
        total: Quantity,
        limb: Quantity,
        index: impl Into<String>,
        bound: impl Into<String>,
        weight: SymbolicWeight,
        initial_offset: usize,
        base_bits: u32,
    ) -> Result<WeightedLimbSum, RelationalIrError> {
        let relation = WeightedLimbSum {
            total,
            limb,
            index: index.into(),
            bound: bound.into(),
            weight,
            initial_offset,
            base_bits,
        };
        relation.validate()?;
        Ok(relation)
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        require_quantity("weighted-limb-sum", "total", &self.total)?;
        require_quantity("weighted-limb-sum", "limb", &self.limb)?;
        require_nonempty("weighted-limb-sum", "index", &self.index)?;
        require_nonempty("weighted-limb-sum", "bound", &self.bound)?;
        if self.base_bits != LIMB_BITS {
            return Err(RelationalIrError::UnsupportedBase {
                relation: "weighted-limb-sum",
                expected: LIMB_BITS,
                found: self.base_bits,
            });
        }
        match &self.weight {
            SymbolicWeight::Symbolic(index) if index == &self.index => Ok(()),
            other => Err(RelationalIrError::WeightMismatch {
                expected: format!("B^{}", self.index),
                found: render_weight(other),
            }),
        }
    }

    /// Lower to `total - B^initial_offset · Σ_{j<bound} B^j · limb(j) = 0`.
    pub fn to_linear_equation(&self) -> Result<LinearEquation, RelationalIrError> {
        self.validate()?;
        let binder = fresh_binder("i", &[&self.bound, &self.index]);
        let body =
            IndexedExpr::of_quantity(&self.limb, &IndexVar::new(binder), &RegionWrites::unknown());
        let sum = Quantity::Value(ValueTerm::WeightedPartialSum {
            body: Box::new(body),
            bound: self.bound.clone(),
        });
        let mut relation = LinearEquation::zero();
        relation.add_term(self.total.clone(), BasePoly::constant(1));
        relation.add_term(sum, BasePoly::base_pow(self.initial_offset).neg());
        Ok(relation)
    }

    /// Lift a canonical weighted-sum definition back out of a linear equation.
    ///
    /// The weight's symbolic index is not encoded in the `LinearEquation`
    /// term, so the caller supplies the weight explicitly; a non-symbolic weight
    /// is refused instead of guessed.
    pub fn from_linear_equation(
        equation: &LinearEquation,
        weight: SymbolicWeight,
    ) -> Result<WeightedLimbSum, RelationalIrError> {
        let SymbolicWeight::Symbolic(index) = &weight else {
            return Err(RelationalIrError::UnsupportedWeight {
                relation: "weighted-limb-sum",
                weight: render_weight(&weight),
            });
        };
        let mut terms = Vec::new();
        for (monomial, coefficient) in equation.terms() {
            let Some(quantity) = monomial.as_quantity() else {
                return Err(RelationalIrError::UnsupportedMonomial {
                    relation: "weighted-limb-sum",
                    detail: format!(
                        "degree-{} monomial `{}` is not a degree-1 limb term",
                        monomial.degree(),
                        monomial.render()
                    ),
                });
            };
            terms.push((quantity.clone(), coefficient.clone()));
        }
        if terms.len() != 2 {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "weighted-limb-sum",
                detail: format!("expected two terms, found {}", terms.len()),
            });
        }
        let mut sum_position = None;
        for (position, (quantity, _)) in terms.iter().enumerate() {
            if matches!(
                quantity,
                Quantity::Value(ValueTerm::WeightedPartialSum { .. })
            ) {
                if sum_position.is_some() {
                    return Err(RelationalIrError::UnsupportedShape {
                        relation: "weighted-limb-sum",
                        detail: "more than one weighted partial sum term".to_string(),
                    });
                }
                sum_position = Some(position);
            }
        }
        let Some(sum_position) = sum_position else {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "weighted-limb-sum",
                detail: "no weighted partial sum term".to_string(),
            });
        };
        let total_position = 1 - sum_position;
        if terms[total_position].1 != BasePoly::constant(1) {
            return Err(RelationalIrError::WrongCoefficient {
                relation: "weighted-limb-sum",
                role: "total",
                expected: "1".to_string(),
                found: terms[total_position].1.render(Base::Symbol),
            });
        }
        let sum_coefficient = &terms[sum_position].1;
        let magnitude = sum_coefficient.neg();
        let degree = magnitude
            .degree()
            .map_err(|error| RelationalIrError::Projection {
                relation: "weighted-limb-sum",
                error,
            })?;
        let Some(offset) = degree else {
            return Err(RelationalIrError::UnsupportedCoefficient {
                relation: "weighted-limb-sum",
                detail: format!(
                    "the sum coefficient `{}` is not -B^k",
                    sum_coefficient.render(Base::Symbol)
                ),
            });
        };
        if magnitude != BasePoly::base_pow(offset) {
            return Err(RelationalIrError::UnsupportedCoefficient {
                relation: "weighted-limb-sum",
                detail: format!(
                    "the sum coefficient `{}` is not -B^{offset}",
                    sum_coefficient.render(Base::Symbol)
                ),
            });
        }
        let (sum_quantity, _) = &terms[sum_position];
        let (body, bound) = match sum_quantity {
            Quantity::Value(ValueTerm::WeightedPartialSum { body, bound }) => (body, bound),
            _ => {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "weighted-limb-sum",
                    detail: "the sum term is not a weighted partial sum".to_string(),
                });
            }
        };
        let limb = match body.body() {
            Expr::StateRead(read)
                if read.index() == Some(body.index()) && read.invariance().is_none() =>
            {
                Quantity::Value(read.quantity().clone())
            }
            _ => {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "weighted-limb-sum",
                    detail: "the summand is not a single indexed state read".to_string(),
                });
            }
        };
        let relation = WeightedLimbSum {
            total: terms[total_position].0.clone(),
            limb,
            index: index.clone(),
            bound: bound.to_string(),
            weight,
            initial_offset: offset,
            base_bits: LIMB_BITS,
        };
        relation.validate()?;
        if !relation.to_linear_equation()?.same_as(equation) {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "weighted-limb-sum",
                detail: "the lifted weighted limb sum does not reconstruct the equation"
                    .to_string(),
            });
        }
        Ok(relation)
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        let scale = if self.initial_offset == 0 {
            String::new()
        } else {
            format!("B^{} * ", self.initial_offset)
        };
        format!(
            "{} = {}Σ_{{{} < {}}} {} * {}",
            self.total.render(),
            scale,
            self.index,
            self.bound,
            render_weight(&self.weight),
            self.limb.render()
        )
    }
}

// ---------------------------------------------------------------------------
// Carry / borrow recurrence
// ---------------------------------------------------------------------------

/// A carry/borrow recurrence in canonical oriented form:
///
/// * `carry_positive = true`:  `result + side_terms + B·next_carry = sources + previous_carry`;
/// * `carry_positive = false`: `result + side_terms = sources + previous_carry + B·next_carry`.
///
/// The two orientations are kept distinct because the algebraic sign of the
/// weighted carry is part of the existing decoded equations (`StepEquation`'s
/// add recurrence versus a limb split or a vanishing low word).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryRecurrence {
    /// The limb base width in bits.
    pub base_bits: u32,
    /// The unit-coefficient result digit on the carry side, if present.
    pub result: Option<Quantity>,
    /// Additional unit-coefficient terms on the carry side (e.g. the low word
    /// in `z0 + low = B·t`).
    pub side_terms: Vec<Quantity>,
    /// The next carry/borrow, weighted by `B`.
    pub next_carry: Quantity,
    /// Whether `B·next_carry` is on the left with coefficient `+B`.
    pub carry_positive: bool,
    /// Unit-coefficient source terms on the other side.
    pub sources: Vec<Quantity>,
    /// The previous carry/borrow on the other side, if present.
    pub previous_carry: Option<Quantity>,
}

impl CarryRecurrence {
    pub fn new(
        base_bits: u32,
        result: Option<Quantity>,
        side_terms: Vec<Quantity>,
        next_carry: Quantity,
        carry_positive: bool,
        sources: Vec<Quantity>,
        previous_carry: Option<Quantity>,
    ) -> Result<CarryRecurrence, RelationalIrError> {
        let recurrence = CarryRecurrence {
            base_bits,
            result,
            side_terms,
            next_carry,
            carry_positive,
            sources,
            previous_carry,
        };
        recurrence.validate()?;
        Ok(recurrence)
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        require_base("carry-recurrence", self.base_bits)?;
        require_quantity("carry-recurrence", "next_carry", &self.next_carry)?;
        if let Some(result) = &self.result {
            require_quantity("carry-recurrence", "result", result)?;
        }
        for term in &self.side_terms {
            require_quantity("carry-recurrence", "side_term", term)?;
        }
        for source in &self.sources {
            require_quantity("carry-recurrence", "source", source)?;
        }
        if let Some(previous) = &self.previous_carry {
            require_quantity("carry-recurrence", "previous_carry", previous)?;
        }
        let mut terms: Vec<&Quantity> = Vec::new();
        if let Some(result) = &self.result {
            terms.push(result);
        }
        terms.extend(self.side_terms.iter());
        terms.push(&self.next_carry);
        terms.extend(self.sources.iter());
        if let Some(previous) = &self.previous_carry {
            terms.push(previous);
        }
        for (position, term) in terms.iter().enumerate() {
            if terms[..position].contains(term) {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "carry-recurrence",
                    detail: format!(
                        "the quantity `{}` occurs in more than one role",
                        term.render()
                    ),
                });
            }
        }
        Ok(())
    }

    /// Lower the recurrence to its exact linear equation.
    pub fn to_linear_equation(&self) -> Result<LinearEquation, RelationalIrError> {
        self.validate()?;
        let one = BasePoly::constant(1);
        let neg_one = BasePoly::constant(-1);
        let base = BasePoly::base_pow(1);
        let carry_coefficient = if self.carry_positive {
            base
        } else {
            base.neg()
        };
        let mut relation = LinearEquation::zero();
        if let Some(result) = &self.result {
            relation.add_term(result.clone(), one.clone());
        }
        for term in &self.side_terms {
            relation.add_term(term.clone(), one.clone());
        }
        if self.carry_positive {
            relation.add_term(self.next_carry.clone(), carry_coefficient);
            for source in &self.sources {
                relation.add_term(source.clone(), neg_one.clone());
            }
            if let Some(previous) = &self.previous_carry {
                relation.add_term(previous.clone(), neg_one);
            }
        } else {
            for source in &self.sources {
                relation.add_term(source.clone(), neg_one.clone());
            }
            if let Some(previous) = &self.previous_carry {
                relation.add_term(previous.clone(), neg_one);
            }
            relation.add_term(self.next_carry.clone(), carry_coefficient);
        }
        Ok(relation)
    }

    /// Lift a carry recurrence from a linear equation using explicit role
    /// hints.  The remaining unit terms are classified by coefficient sign
    /// (`+1` into `side_terms`, `-1` into `sources`); anything else is refused.
    pub fn from_linear_equation(
        equation: &LinearEquation,
        roles: &CarryRoles<'_>,
    ) -> Result<CarryRecurrence, RelationalIrError> {
        if roles.result == Some(roles.next_carry)
            || roles.previous_carry == Some(roles.next_carry)
            || (roles.result.is_some() && roles.result == roles.previous_carry)
        {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "carry-recurrence",
                detail: "the carry roles collide".to_string(),
            });
        }
        let mut terms = Vec::new();
        for (monomial, coefficient) in equation.terms() {
            let Some(quantity) = monomial.as_quantity() else {
                return Err(RelationalIrError::UnsupportedMonomial {
                    relation: "carry-recurrence",
                    detail: format!(
                        "degree-{} monomial `{}` is not a degree-1 term",
                        monomial.degree(),
                        monomial.render()
                    ),
                });
            };
            terms.push((quantity.clone(), coefficient.clone()));
        }
        let next_position = terms
            .iter()
            .position(|(quantity, _)| quantity == roles.next_carry)
            .ok_or(RelationalIrError::MissingRole {
                relation: "carry-recurrence",
                role: "next_carry",
            })?;
        let base = BasePoly::base_pow(1);
        let next_coefficient = &terms[next_position].1;
        let carry_positive = if *next_coefficient == base {
            true
        } else if *next_coefficient == base.neg() {
            false
        } else {
            return Err(RelationalIrError::WrongCoefficient {
                relation: "carry-recurrence",
                role: "next_carry",
                expected: "B or -B".to_string(),
                found: next_coefficient.render(Base::Symbol),
            });
        };
        let result_position = if let Some(expected) = roles.result {
            let position = terms
                .iter()
                .position(|(quantity, _)| quantity == expected)
                .ok_or(RelationalIrError::MissingRole {
                    relation: "carry-recurrence",
                    role: "result",
                })?;
            if terms[position].1 != BasePoly::constant(1) {
                return Err(RelationalIrError::WrongCoefficient {
                    relation: "carry-recurrence",
                    role: "result",
                    expected: "1".to_string(),
                    found: terms[position].1.render(Base::Symbol),
                });
            }
            Some(position)
        } else {
            None
        };
        let previous_position = if let Some(expected) = roles.previous_carry {
            let position = terms
                .iter()
                .position(|(quantity, _)| quantity == expected)
                .ok_or(RelationalIrError::MissingRole {
                    relation: "carry-recurrence",
                    role: "previous_carry",
                })?;
            if terms[position].1 != BasePoly::constant(-1) {
                return Err(RelationalIrError::WrongCoefficient {
                    relation: "carry-recurrence",
                    role: "previous_carry",
                    expected: "-1".to_string(),
                    found: terms[position].1.render(Base::Symbol),
                });
            }
            Some(position)
        } else {
            None
        };
        let mut side_terms = Vec::new();
        let mut sources = Vec::new();
        for (position, (quantity, coefficient)) in terms.iter().enumerate() {
            if position == next_position
                || Some(position) == result_position
                || Some(position) == previous_position
            {
                continue;
            }
            if *coefficient == BasePoly::constant(1) {
                side_terms.push(quantity.clone());
            } else if *coefficient == BasePoly::constant(-1) {
                sources.push(quantity.clone());
            } else {
                return Err(RelationalIrError::UnsupportedCoefficient {
                    relation: "carry-recurrence",
                    detail: format!(
                        "the term `{}` has coefficient `{}`",
                        quantity.render(),
                        coefficient.render(Base::Symbol)
                    ),
                });
            }
        }
        let recurrence = CarryRecurrence {
            base_bits: roles.base_bits,
            result: result_position.map(|position| terms[position].0.clone()),
            side_terms,
            next_carry: roles.next_carry.clone(),
            carry_positive,
            sources,
            previous_carry: previous_position.map(|position| terms[position].0.clone()),
        };
        recurrence.validate()?;
        if !recurrence.to_linear_equation()?.same_as(equation) {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "carry-recurrence",
                detail: "the lifted recurrence does not reconstruct the equation".to_string(),
            });
        }
        Ok(recurrence)
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        let mut left: Vec<String> = Vec::new();
        if let Some(result) = &self.result {
            left.push(result.render());
        }
        left.extend(self.side_terms.iter().map(Quantity::render));
        let mut right: Vec<String> = self.sources.iter().map(Quantity::render).collect();
        if let Some(previous) = &self.previous_carry {
            right.push(previous.render());
        }
        let carry = format!("B * {}", self.next_carry.render());
        if self.carry_positive {
            left.push(carry);
        } else {
            right.push(carry);
        }
        format!("{} = {}", join_rendered(&left), join_rendered(&right))
    }
}

/// Explicit role hints for [`CarryRecurrence::from_linear_equation`].
#[derive(Debug, Clone, Copy)]
pub struct CarryRoles<'a> {
    pub result: Option<&'a Quantity>,
    pub next_carry: &'a Quantity,
    pub previous_carry: Option<&'a Quantity>,
    pub base_bits: u32,
}

// ---------------------------------------------------------------------------
// Modular congruence
// ---------------------------------------------------------------------------

/// A modular congruence `lhs ≡ rhs (mod modulus)` with a quotient/remainder
/// witness `lhs = rhs + modulus·quotient (+ remainder)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModularCongruence {
    pub lhs: Quantity,
    pub rhs: Quantity,
    pub modulus: BasePoly,
    pub quotient: Quantity,
    pub remainder: Option<Quantity>,
}

impl ModularCongruence {
    pub fn new(
        lhs: Quantity,
        rhs: Quantity,
        modulus: BasePoly,
        quotient: Quantity,
        remainder: Option<Quantity>,
    ) -> Result<ModularCongruence, RelationalIrError> {
        let relation = ModularCongruence {
            lhs,
            rhs,
            modulus,
            quotient,
            remainder,
        };
        relation.validate()?;
        Ok(relation)
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        require_quantity("modular-congruence", "lhs", &self.lhs)?;
        require_quantity("modular-congruence", "rhs", &self.rhs)?;
        require_quantity("modular-congruence", "quotient", &self.quotient)?;
        if let Some(remainder) = &self.remainder {
            require_quantity("modular-congruence", "remainder", remainder)?;
        }
        if self.modulus.is_zero() {
            return Err(RelationalIrError::ZeroModulus);
        }
        if self.modulus.has_negative_coefficient() {
            return Err(RelationalIrError::UnsupportedCoefficient {
                relation: "modular-congruence",
                detail: format!(
                    "the modulus `{}` is not nonnegative",
                    self.modulus.render(Base::Symbol)
                ),
            });
        }
        let mut roles = vec![&self.lhs, &self.rhs, &self.quotient];
        if let Some(remainder) = &self.remainder {
            roles.push(remainder);
        }
        for (position, role) in roles.iter().enumerate() {
            if roles[..position].contains(role) {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "modular-congruence",
                    detail: format!(
                        "the quantity `{}` occurs in more than one role",
                        role.render()
                    ),
                });
            }
        }
        Ok(())
    }

    /// Lower to `lhs - rhs - modulus·quotient (- remainder) = 0`.
    pub fn to_linear_equation(&self) -> Result<LinearEquation, RelationalIrError> {
        self.validate()?;
        let mut relation = LinearEquation::zero();
        relation.add_term(self.lhs.clone(), BasePoly::constant(1));
        relation.add_term(self.rhs.clone(), BasePoly::constant(-1));
        relation.add_term(self.quotient.clone(), self.modulus.neg());
        if let Some(remainder) = &self.remainder {
            relation.add_term(remainder.clone(), BasePoly::constant(-1));
        }
        Ok(relation)
    }

    /// Lift a congruence from a linear equation using explicit role hints.
    pub fn from_linear_equation(
        equation: &LinearEquation,
        roles: &CongruenceRoles<'_>,
    ) -> Result<ModularCongruence, RelationalIrError> {
        let mut role_quantities = vec![roles.lhs, roles.rhs, roles.quotient];
        if let Some(remainder) = roles.remainder {
            role_quantities.push(remainder);
        }
        for (position, quantity) in role_quantities.iter().enumerate() {
            if role_quantities[..position].contains(quantity) {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "modular-congruence",
                    detail: "the congruence roles collide".to_string(),
                });
            }
        }
        let mut lhs_found = false;
        let mut rhs_found = false;
        let mut remainder_found = false;
        let mut quotient_coefficient = None;
        for (monomial, coefficient) in equation.terms() {
            let Some(quantity) = monomial.as_quantity() else {
                return Err(RelationalIrError::UnsupportedMonomial {
                    relation: "modular-congruence",
                    detail: format!(
                        "degree-{} monomial `{}` is not a degree-1 term",
                        monomial.degree(),
                        monomial.render()
                    ),
                });
            };
            if quantity == roles.lhs {
                if *coefficient != BasePoly::constant(1) {
                    return Err(RelationalIrError::WrongCoefficient {
                        relation: "modular-congruence",
                        role: "lhs",
                        expected: "1".to_string(),
                        found: coefficient.render(Base::Symbol),
                    });
                }
                lhs_found = true;
            } else if quantity == roles.rhs {
                if *coefficient != BasePoly::constant(-1) {
                    return Err(RelationalIrError::WrongCoefficient {
                        relation: "modular-congruence",
                        role: "rhs",
                        expected: "-1".to_string(),
                        found: coefficient.render(Base::Symbol),
                    });
                }
                rhs_found = true;
            } else if quantity == roles.quotient {
                quotient_coefficient = Some(coefficient.clone());
            } else if roles.remainder == Some(quantity) {
                if *coefficient != BasePoly::constant(-1) {
                    return Err(RelationalIrError::WrongCoefficient {
                        relation: "modular-congruence",
                        role: "remainder",
                        expected: "-1".to_string(),
                        found: coefficient.render(Base::Symbol),
                    });
                }
                remainder_found = true;
            } else {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "modular-congruence",
                    detail: format!("unexpected term `{}`", quantity.render()),
                });
            }
        }
        if !lhs_found {
            return Err(RelationalIrError::MissingRole {
                relation: "modular-congruence",
                role: "lhs",
            });
        }
        if !rhs_found {
            return Err(RelationalIrError::MissingRole {
                relation: "modular-congruence",
                role: "rhs",
            });
        }
        if roles.remainder.is_some() && !remainder_found {
            return Err(RelationalIrError::MissingRole {
                relation: "modular-congruence",
                role: "remainder",
            });
        }
        let Some(quotient_coefficient) = quotient_coefficient else {
            return Err(RelationalIrError::MissingRole {
                relation: "modular-congruence",
                role: "quotient",
            });
        };
        let modulus = quotient_coefficient.neg();
        if modulus.is_zero() || modulus.has_negative_coefficient() {
            return Err(RelationalIrError::UnsupportedCoefficient {
                relation: "modular-congruence",
                detail: format!(
                    "the quotient coefficient `{}` is not a negative modulus",
                    quotient_coefficient.render(Base::Symbol)
                ),
            });
        }
        let relation = ModularCongruence {
            lhs: roles.lhs.clone(),
            rhs: roles.rhs.clone(),
            modulus,
            quotient: roles.quotient.clone(),
            remainder: roles.remainder.cloned(),
        };
        relation.validate()?;
        if !relation.to_linear_equation()?.same_as(equation) {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "modular-congruence",
                detail: "the lifted congruence does not reconstruct the equation".to_string(),
            });
        }
        Ok(relation)
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        let modulus = self.modulus.render(Base::Symbol);
        let witness = match &self.remainder {
            Some(remainder) => format!(
                "{} = {} + {}*{} + {}",
                self.lhs.render(),
                self.rhs.render(),
                modulus,
                self.quotient.render(),
                remainder.render()
            ),
            None => format!(
                "{} = {} + {}*{}",
                self.lhs.render(),
                self.rhs.render(),
                modulus,
                self.quotient.render()
            ),
        };
        format!(
            "{} ≡ {} (mod {}) [witness: {}]",
            self.lhs.render(),
            self.rhs.render(),
            modulus,
            witness
        )
    }
}

/// Explicit role hints for [`ModularCongruence::from_linear_equation`].
#[derive(Debug, Clone, Copy)]
pub struct CongruenceRoles<'a> {
    pub lhs: &'a Quantity,
    pub rhs: &'a Quantity,
    pub quotient: &'a Quantity,
    pub remainder: Option<&'a Quantity>,
}

// ---------------------------------------------------------------------------
// Product accumulator
// ---------------------------------------------------------------------------

/// The two operands of one product in a [`ProductAccumulator`], in canonical
/// `Quantity` order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProductOperands {
    pub left: Quantity,
    pub right: Quantity,
}

impl ProductOperands {
    pub fn new(left: Quantity, right: Quantity) -> ProductOperands {
        if right < left {
            ProductOperands {
                left: right,
                right: left,
            }
        } else {
            ProductOperands { left, right }
        }
    }

    pub fn validate(&self, relation: &'static str) -> Result<(), RelationalIrError> {
        require_quantity(relation, "product.left", &self.left)?;
        require_quantity(relation, "product.right", &self.right)?;
        if self.right < self.left {
            return Err(RelationalIrError::UnsupportedShape {
                relation,
                detail: format!(
                    "the product operands `{}` and `{}` are not in canonical order",
                    self.left.render(),
                    self.right.render()
                ),
            });
        }
        Ok(())
    }
}

/// A product accumulator `B·high + low = Σ products + Σ addends`.
///
/// The canonical linear form is `Σ products + Σ addends - low - B·high = 0`;
/// with no addends this is the limb decomposition `x·y = low + B·high`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductAccumulator {
    /// The limb base width in bits.
    pub base_bits: u32,
    /// The high word (`hi`) of the accumulator.
    pub high: Quantity,
    /// The low word (`lo`) of the accumulator.
    pub low: Quantity,
    /// The discounted products `x·y`.
    pub products: Vec<ProductOperands>,
    /// Extra unit-coefficient addends (the product-sum form).
    pub addends: Vec<Quantity>,
}

impl ProductAccumulator {
    pub fn new(
        base_bits: u32,
        high: Quantity,
        low: Quantity,
        products: Vec<ProductOperands>,
        addends: Vec<Quantity>,
    ) -> Result<ProductAccumulator, RelationalIrError> {
        let accumulator = ProductAccumulator {
            base_bits,
            high,
            low,
            products,
            addends,
        };
        accumulator.validate()?;
        Ok(accumulator)
    }

    /// The simple product `B·high + low = left·right`.
    pub fn of_product(
        base_bits: u32,
        high: Quantity,
        low: Quantity,
        left: Quantity,
        right: Quantity,
    ) -> Result<ProductAccumulator, RelationalIrError> {
        ProductAccumulator::new(
            base_bits,
            high,
            low,
            vec![ProductOperands::new(left, right)],
            Vec::new(),
        )
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        require_base("product-accumulator", self.base_bits)?;
        require_quantity("product-accumulator", "high", &self.high)?;
        require_quantity("product-accumulator", "low", &self.low)?;
        if self.high == self.low {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "product-accumulator",
                detail: "high and low are the same quantity".to_string(),
            });
        }
        if self.products.is_empty() {
            return Err(RelationalIrError::EmptyField {
                relation: "product-accumulator",
                field: "products",
            });
        }
        for (position, product) in self.products.iter().enumerate() {
            product.validate("product-accumulator")?;
            if self.products[..position].contains(product) {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "product-accumulator",
                    detail: format!(
                        "the product `{}*{}` is repeated",
                        product.left.render(),
                        product.right.render()
                    ),
                });
            }
        }
        for (position, addend) in self.addends.iter().enumerate() {
            require_quantity("product-accumulator", "addend", addend)?;
            if addend == &self.high || addend == &self.low {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "product-accumulator",
                    detail: format!(
                        "the addend `{}` is also an accumulator word",
                        addend.render()
                    ),
                });
            }
            if self.addends[..position].contains(addend) {
                return Err(RelationalIrError::UnsupportedShape {
                    relation: "product-accumulator",
                    detail: format!("the addend `{}` is repeated", addend.render()),
                });
            }
        }
        Ok(())
    }

    /// Lower to `Σ products + Σ addends - low - B·high = 0`.
    pub fn to_linear_equation(&self) -> Result<LinearEquation, RelationalIrError> {
        self.validate()?;
        let one = BasePoly::constant(1);
        let mut relation = LinearEquation::zero();
        for product in &self.products {
            relation.add_monomial(
                Monomial::product(&product.left, &product.right),
                one.clone(),
            );
        }
        for addend in &self.addends {
            relation.add_term(addend.clone(), one.clone());
        }
        relation.add_term(self.low.clone(), BasePoly::constant(-1));
        relation.add_term(self.high.clone(), BasePoly::base_pow(1).neg());
        Ok(relation)
    }

    /// Lift a product accumulator from a linear equation using explicit
    /// high/low role hints.
    pub fn from_linear_equation(
        equation: &LinearEquation,
        roles: &ProductRoles<'_>,
    ) -> Result<ProductAccumulator, RelationalIrError> {
        if roles.high == roles.low {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "product-accumulator",
                detail: "the high and low roles collide".to_string(),
            });
        }
        let one = BasePoly::constant(1);
        let mut products = Vec::new();
        let mut addends = Vec::new();
        let mut found_high = false;
        let mut found_low = false;
        for (monomial, coefficient) in equation.terms() {
            let degree = monomial.degree();
            if degree == 1 {
                let Some(quantity) = monomial.as_quantity() else {
                    return Err(RelationalIrError::UnsupportedShape {
                        relation: "product-accumulator",
                        detail: "a degree-1 monomial has no quantity".to_string(),
                    });
                };
                if quantity == roles.high {
                    if *coefficient != BasePoly::base_pow(1).neg() {
                        return Err(RelationalIrError::WrongCoefficient {
                            relation: "product-accumulator",
                            role: "high",
                            expected: "-B".to_string(),
                            found: coefficient.render(Base::Symbol),
                        });
                    }
                    found_high = true;
                } else if quantity == roles.low {
                    if *coefficient != BasePoly::constant(-1) {
                        return Err(RelationalIrError::WrongCoefficient {
                            relation: "product-accumulator",
                            role: "low",
                            expected: "-1".to_string(),
                            found: coefficient.render(Base::Symbol),
                        });
                    }
                    found_low = true;
                } else {
                    if *coefficient != one {
                        return Err(RelationalIrError::UnsupportedCoefficient {
                            relation: "product-accumulator",
                            detail: format!(
                                "the addend `{}` has coefficient `{}`",
                                quantity.render(),
                                coefficient.render(Base::Symbol)
                            ),
                        });
                    }
                    addends.push(quantity.clone());
                }
            } else if degree == 2 {
                if *coefficient != one {
                    return Err(RelationalIrError::UnsupportedCoefficient {
                        relation: "product-accumulator",
                        detail: format!(
                            "the product `{}` has coefficient `{}`",
                            monomial.render(),
                            coefficient.render(Base::Symbol)
                        ),
                    });
                }
                let factors = monomial.factors();
                let product = ProductOperands::new(factors[0].clone(), factors[1].clone());
                products.push(product);
            } else {
                return Err(RelationalIrError::UnsupportedMonomial {
                    relation: "product-accumulator",
                    detail: format!(
                        "degree-{degree} monomial `{}` is not a product or an addend",
                        monomial.render()
                    ),
                });
            }
        }
        if !found_high {
            return Err(RelationalIrError::MissingRole {
                relation: "product-accumulator",
                role: "high",
            });
        }
        if !found_low {
            return Err(RelationalIrError::MissingRole {
                relation: "product-accumulator",
                role: "low",
            });
        }
        let accumulator = ProductAccumulator {
            base_bits: roles.base_bits,
            high: roles.high.clone(),
            low: roles.low.clone(),
            products,
            addends,
        };
        accumulator.validate()?;
        if !accumulator.to_linear_equation()?.same_as(equation) {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "product-accumulator",
                detail: "the lifted product accumulator does not reconstruct the equation"
                    .to_string(),
            });
        }
        Ok(accumulator)
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        let mut right: Vec<String> = self
            .products
            .iter()
            .map(|product| format!("{} * {}", product.left.render(), product.right.render()))
            .collect();
        right.extend(self.addends.iter().map(Quantity::render));
        format!(
            "B * {} + {} = {}",
            self.high.render(),
            self.low.render(),
            join_rendered(&right)
        )
    }
}

/// Explicit role hints for [`ProductAccumulator::from_linear_equation`].
#[derive(Debug, Clone, Copy)]
pub struct ProductRoles<'a> {
    pub high: &'a Quantity,
    pub low: &'a Quantity,
    pub base_bits: u32,
}

// ---------------------------------------------------------------------------
// Memory-frame condition
// ---------------------------------------------------------------------------

/// A memory-frame condition: a region write set, a non-overlap condition, or a
/// preserved value frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryFrameCondition {
    /// The known write set of a region.
    Region {
        region: String,
        written: Vec<String>,
    },
    /// Two regions are disjoint over the indexed bound.
    NonOverlap {
        region: String,
        first: String,
        second: String,
        index: String,
        bound: String,
    },
    /// A value is preserved across a region whose write set excludes it.
    Frame {
        region: String,
        value: Quantity,
        written: Vec<String>,
    },
}

fn canonical_written<I, S>(written: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut written: Vec<String> = written.into_iter().map(Into::into).collect();
    written.sort();
    written.dedup();
    written
}

fn validate_written(written: &[String]) -> Result<(), RelationalIrError> {
    for base in written {
        require_nonempty("memory-frame", "written", base)?;
    }
    for pair in written.windows(2) {
        if pair[0] >= pair[1] {
            return Err(RelationalIrError::UnsupportedShape {
                relation: "memory-frame",
                detail: "the written set is not a sorted duplicate-free set".to_string(),
            });
        }
    }
    Ok(())
}

impl MemoryFrameCondition {
    /// A region write set; `written` is sorted and deduplicated.
    pub fn region<I, S>(
        region: impl Into<String>,
        written: I,
    ) -> Result<MemoryFrameCondition, RelationalIrError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let condition = MemoryFrameCondition::Region {
            region: region.into(),
            written: canonical_written(written),
        };
        condition.validate()?;
        Ok(condition)
    }

    /// A non-overlap condition between two regions/arrays.
    pub fn non_overlap(
        region: impl Into<String>,
        first: impl Into<String>,
        second: impl Into<String>,
        index: impl Into<String>,
        bound: impl Into<String>,
    ) -> Result<MemoryFrameCondition, RelationalIrError> {
        let condition = MemoryFrameCondition::NonOverlap {
            region: region.into(),
            first: first.into(),
            second: second.into(),
            index: index.into(),
            bound: bound.into(),
        };
        condition.validate()?;
        Ok(condition)
    }

    /// A frame preserving `value` across `region`; `written` is sorted and
    /// deduplicated.
    pub fn frame<I, S>(
        region: impl Into<String>,
        value: Quantity,
        written: I,
    ) -> Result<MemoryFrameCondition, RelationalIrError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let condition = MemoryFrameCondition::Frame {
            region: region.into(),
            value,
            written: canonical_written(written),
        };
        condition.validate()?;
        Ok(condition)
    }

    /// Lift a known [`RegionWrites`] summary into a region write set.  A
    /// conservative (`unknown`) summary is refused rather than treated as an
    /// empty write set.
    pub fn from_region_writes(
        region: &str,
        writes: &RegionWrites,
    ) -> Result<MemoryFrameCondition, RelationalIrError> {
        if !writes.is_known() {
            return Err(RelationalIrError::UnknownRegion {
                region: region.to_string(),
            });
        }
        MemoryFrameCondition::region(region, writes.written().iter().cloned())
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        match self {
            MemoryFrameCondition::Region { region, written } => {
                require_nonempty("memory-frame", "region", region)?;
                validate_written(written)
            }
            MemoryFrameCondition::NonOverlap {
                region,
                first,
                second,
                index,
                bound,
            } => {
                require_nonempty("memory-frame", "region", region)?;
                require_nonempty("memory-frame", "first", first)?;
                require_nonempty("memory-frame", "second", second)?;
                require_nonempty("memory-frame", "index", index)?;
                require_nonempty("memory-frame", "bound", bound)?;
                if first == second {
                    return Err(RelationalIrError::UnsupportedShape {
                        relation: "memory-frame",
                        detail: "the two regions in a non-overlap condition are the same"
                            .to_string(),
                    });
                }
                Ok(())
            }
            MemoryFrameCondition::Frame {
                region,
                value,
                written,
            } => {
                require_nonempty("memory-frame", "region", region)?;
                require_quantity("memory-frame", "value", value)?;
                validate_written(written)
            }
        }
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        match self {
            MemoryFrameCondition::Region { region, written } => {
                format!("region {region} writes [{}]", written.join(", "))
            }
            MemoryFrameCondition::NonOverlap {
                region,
                first,
                second,
                index,
                bound,
            } => format!(
                "non-overlap({region}): {first} and {second} disjoint for {index} < {bound}"
            ),
            MemoryFrameCondition::Frame {
                region,
                value,
                written,
            } => format!(
                "frame({region}): {} unchanged (writes [{}])",
                value.render(),
                written.join(", ")
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// Loop invariant
// ---------------------------------------------------------------------------

/// A canonical set of relations at a program point and loop index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopInvariant {
    pub program_point: String,
    pub index: String,
    pub relations: Vec<RelationalRelation>,
}

impl LoopInvariant {
    /// Build a canonical loop invariant: relations are validated, sorted by
    /// their canonical rendering, and deduplicated.
    pub fn new(
        program_point: impl Into<String>,
        index: impl Into<String>,
        relations: Vec<RelationalRelation>,
    ) -> Result<LoopInvariant, RelationalIrError> {
        let mut invariant = LoopInvariant {
            program_point: program_point.into(),
            index: index.into(),
            relations,
        };
        invariant.validate()?;
        invariant.relations.sort_by_key(RelationalRelation::render);
        invariant.relations.dedup();
        Ok(invariant)
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        require_nonempty("loop-invariant", "program_point", &self.program_point)?;
        require_nonempty("loop-invariant", "index", &self.index)?;
        if self.relations.is_empty() {
            return Err(RelationalIrError::EmptyInvariant);
        }
        for relation in &self.relations {
            if matches!(relation, RelationalRelation::LoopInvariant(_)) {
                return Err(RelationalIrError::NestedLoopInvariant);
            }
            relation.validate()?;
        }
        Ok(())
    }

    /// Lower every atomic relation carried by the invariant.
    pub fn lowered_relations(&self) -> Result<Vec<LinearEquation>, RelationalIrError> {
        self.validate()?;
        self.relations
            .iter()
            .map(RelationalRelation::to_linear_equation)
            .collect()
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        format!(
            "@{}[{}]: {}",
            self.program_point,
            self.index,
            self.relations
                .iter()
                .map(RelationalRelation::render)
                .collect::<Vec<_>>()
                .join(" ; ")
        )
    }
}

// ---------------------------------------------------------------------------
// The relation union
// ---------------------------------------------------------------------------

/// A canonical arithmetic relation, independent of instruction syntax.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelationalRelation {
    WeightedSum(WeightedLimbSum),
    Carry(CarryRecurrence),
    Congruence(ModularCongruence),
    ProductAccumulator(ProductAccumulator),
    MemoryFrame(MemoryFrameCondition),
    LoopInvariant(LoopInvariant),
}

impl RelationalRelation {
    pub fn kind(&self) -> &'static str {
        match self {
            RelationalRelation::WeightedSum(_) => "weighted-limb-sum",
            RelationalRelation::Carry(_) => "carry-recurrence",
            RelationalRelation::Congruence(_) => "modular-congruence",
            RelationalRelation::ProductAccumulator(_) => "product-accumulator",
            RelationalRelation::MemoryFrame(_) => "memory-frame",
            RelationalRelation::LoopInvariant(_) => "loop-invariant",
        }
    }

    pub fn validate(&self) -> Result<(), RelationalIrError> {
        match self {
            RelationalRelation::WeightedSum(relation) => relation.validate(),
            RelationalRelation::Carry(relation) => relation.validate(),
            RelationalRelation::Congruence(relation) => relation.validate(),
            RelationalRelation::ProductAccumulator(relation) => relation.validate(),
            RelationalRelation::MemoryFrame(condition) => condition.validate(),
            RelationalRelation::LoopInvariant(invariant) => invariant.validate(),
        }
    }

    /// Lower an algebraic relation to its exact `LinearEquation`.  Memory-frame
    /// conditions and loop invariants are not single equations and are refused
    /// with a typed error.
    pub fn to_linear_equation(&self) -> Result<LinearEquation, RelationalIrError> {
        match self {
            RelationalRelation::WeightedSum(relation) => relation.to_linear_equation(),
            RelationalRelation::Carry(relation) => relation.to_linear_equation(),
            RelationalRelation::Congruence(relation) => relation.to_linear_equation(),
            RelationalRelation::ProductAccumulator(relation) => relation.to_linear_equation(),
            RelationalRelation::MemoryFrame(condition) => {
                condition.validate()?;
                Err(RelationalIrError::NotAlgebraic {
                    kind: "memory-frame",
                })
            }
            RelationalRelation::LoopInvariant(invariant) => {
                invariant.validate()?;
                Err(RelationalIrError::NotAlgebraic {
                    kind: "loop-invariant",
                })
            }
        }
    }

    /// Stable canonical text.
    pub fn render(&self) -> String {
        match self {
            RelationalRelation::WeightedSum(relation) => relation.render(),
            RelationalRelation::Carry(relation) => relation.render(),
            RelationalRelation::Congruence(relation) => relation.render(),
            RelationalRelation::ProductAccumulator(relation) => relation.render(),
            RelationalRelation::MemoryFrame(condition) => condition.render(),
            RelationalRelation::LoopInvariant(invariant) => invariant.render(),
        }
    }
}

impl fmt::Display for RelationalRelation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.render())
    }
}

impl TryFrom<&RelationalRelation> for LinearEquation {
    type Error = RelationalIrError;

    fn try_from(relation: &RelationalRelation) -> Result<Self, Self::Error> {
        relation.to_linear_equation()
    }
}

impl TryFrom<RelationalRelation> for LinearEquation {
    type Error = RelationalIrError;

    fn try_from(relation: RelationalRelation) -> Result<Self, Self::Error> {
        relation.to_linear_equation()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(name: &str) -> Quantity {
        Quantity::value(name)
    }

    #[test]
    fn weighted_limb_sum_lowers_and_round_trips() {
        let relation = WeightedLimbSum::new(
            q("Q"),
            q("d"),
            "j",
            "K",
            SymbolicWeight::symbolic("j"),
            0,
            LIMB_BITS,
        )
        .expect("a canonical weighted limb sum");
        assert_eq!(relation.render(), "Q = Σ_{j < K} B^j * d");
        let equation = relation.to_linear_equation().expect("lowers exactly");
        assert_eq!(equation.terms().len(), 2);
        assert_eq!(equation.coefficient(&q("Q")), Some(&BasePoly::constant(1)));
        let lifted =
            WeightedLimbSum::from_linear_equation(&equation, SymbolicWeight::symbolic("j"))
                .expect("round-trips through the linear equation");
        assert_eq!(lifted, relation);
        assert_eq!(lifted.render(), relation.render());

        let shifted = WeightedLimbSum::new(
            q("Q"),
            q("d"),
            "j",
            "K",
            SymbolicWeight::symbolic("j"),
            2,
            LIMB_BITS,
        )
        .expect("a shifted weighted limb sum");
        assert_eq!(shifted.render(), "Q = B^2 * Σ_{j < K} B^j * d");
        let equation = shifted.to_linear_equation().expect("lowers exactly");
        let lifted =
            WeightedLimbSum::from_linear_equation(&equation, SymbolicWeight::symbolic("j"))
                .expect("round-trips with the outer shift");
        assert_eq!(lifted, shifted);
    }

    #[test]
    fn carry_recurrence_lowers_and_round_trips() {
        let relation = CarryRecurrence::new(
            LIMB_BITS,
            Some(q("v")),
            Vec::new(),
            q("c_next"),
            true,
            vec![q("u")],
            Some(q("c_prev")),
        )
        .expect("a carry recurrence");
        assert_eq!(relation.render(), "v + B * c_next = u + c_prev");
        let equation = relation.to_linear_equation().expect("lowers exactly");
        assert_eq!(equation.coefficient(&q("v")), Some(&BasePoly::constant(1)));
        assert_eq!(
            equation.coefficient(&q("c_next")),
            Some(&BasePoly::base_pow(1))
        );
        assert_eq!(equation.coefficient(&q("u")), Some(&BasePoly::constant(-1)));
        assert_eq!(
            equation.coefficient(&q("c_prev")),
            Some(&BasePoly::constant(-1))
        );
        let v = q("v");
        let c_next = q("c_next");
        let c_prev = q("c_prev");
        let roles = CarryRoles {
            result: Some(&v),
            next_carry: &c_next,
            previous_carry: Some(&c_prev),
            base_bits: LIMB_BITS,
        };
        let lifted = CarryRecurrence::from_linear_equation(&equation, &roles)
            .expect("round-trips through the linear equation");
        assert_eq!(lifted, relation);

        // The reversed orientation: z0 + low = B * t.
        let vanishing = CarryRecurrence::new(
            LIMB_BITS,
            Some(q("z0")),
            vec![q("low")],
            q("t"),
            false,
            Vec::new(),
            None,
        )
        .expect("a vanishing low word");
        assert_eq!(vanishing.render(), "z0 + low = B * t");
        let equation = vanishing.to_linear_equation().expect("lowers exactly");
        let z0 = q("z0");
        let t = q("t");
        let roles = CarryRoles {
            result: Some(&z0),
            next_carry: &t,
            previous_carry: None,
            base_bits: LIMB_BITS,
        };
        let lifted = CarryRecurrence::from_linear_equation(&equation, &roles)
            .expect("round-trips with the reversed carry sign");
        assert_eq!(lifted, vanishing);
    }

    #[test]
    fn modular_congruence_lowers_and_round_trips() {
        let relation =
            ModularCongruence::new(q("x"), q("y"), BasePoly::modulus(), q("q"), Some(q("r")))
                .expect("a congruence with witness");
        assert_eq!(
            relation.render(),
            "x ≡ y (mod N) [witness: x = y + N*q + r]"
        );
        let equation = relation.to_linear_equation().expect("lowers exactly");
        assert_eq!(equation.coefficient(&q("x")), Some(&BasePoly::constant(1)));
        assert_eq!(equation.coefficient(&q("y")), Some(&BasePoly::constant(-1)));
        assert_eq!(
            equation.coefficient(&q("q")),
            Some(&BasePoly::modulus().neg())
        );
        let x = q("x");
        let y = q("y");
        let qq = q("q");
        let r = q("r");
        let roles = CongruenceRoles {
            lhs: &x,
            rhs: &y,
            quotient: &qq,
            remainder: Some(&r),
        };
        let lifted = ModularCongruence::from_linear_equation(&equation, &roles)
            .expect("round-trips through the linear equation");
        assert_eq!(lifted, relation);

        let exact = ModularCongruence::new(q("x"), q("y"), BasePoly::base_pow(1), q("q"), None)
            .expect("an exact congruence");
        assert_eq!(exact.render(), "x ≡ y (mod B) [witness: x = y + B*q]");
        let equation = exact.to_linear_equation().expect("lowers exactly");
        let roles = CongruenceRoles {
            lhs: &x,
            rhs: &y,
            quotient: &qq,
            remainder: None,
        };
        let lifted = ModularCongruence::from_linear_equation(&equation, &roles)
            .expect("round-trips without a remainder");
        assert_eq!(lifted, exact);
    }

    #[test]
    fn product_accumulator_lowers_and_round_trips() {
        let relation = ProductAccumulator::of_product(LIMB_BITS, q("hi"), q("lo"), q("x"), q("y"))
            .expect("a product accumulator");
        assert_eq!(relation.render(), "B * hi + lo = x * y");
        let equation = relation.to_linear_equation().expect("lowers exactly");
        assert_eq!(
            equation.coefficient_of(&Monomial::product(&q("x"), &q("y"))),
            Some(&BasePoly::constant(1))
        );
        assert_eq!(
            equation.coefficient(&q("lo")),
            Some(&BasePoly::constant(-1))
        );
        assert_eq!(
            equation.coefficient(&q("hi")),
            Some(&BasePoly::base_pow(1).neg())
        );
        let hi = q("hi");
        let lo = q("lo");
        let roles = ProductRoles {
            high: &hi,
            low: &lo,
            base_bits: LIMB_BITS,
        };
        let lifted = ProductAccumulator::from_linear_equation(&equation, &roles)
            .expect("round-trips through the linear equation");
        assert_eq!(lifted, relation);

        let sum = ProductAccumulator::new(
            LIMB_BITS,
            q("hi"),
            q("lo"),
            vec![ProductOperands::new(q("x"), q("y"))],
            vec![q("z")],
        )
        .expect("a product-sum accumulator");
        assert_eq!(sum.render(), "B * hi + lo = x * y + z");
        let equation = sum.to_linear_equation().expect("lowers exactly");
        let lifted = ProductAccumulator::from_linear_equation(&equation, &roles)
            .expect("round-trips with an addend");
        assert_eq!(lifted, sum);
    }

    #[test]
    fn memory_frame_condition_renders_and_refuses_linear_lowering() {
        let region = MemoryFrameCondition::region("body", ["b", "a", "a"]).expect("a region frame");
        assert_eq!(region.render(), "region body writes [a, b]");
        assert_eq!(
            RelationalRelation::MemoryFrame(region.clone()).to_linear_equation(),
            Err(RelationalIrError::NotAlgebraic {
                kind: "memory-frame"
            })
        );
        let overlap = MemoryFrameCondition::non_overlap("body", "dst", "src", "j", "K")
            .expect("a non-overlap condition");
        assert_eq!(
            overlap.render(),
            "non-overlap(body): dst and src disjoint for j < K"
        );
        let frame = MemoryFrameCondition::frame("body", q("n"), ["x9"]).expect("a preserved frame");
        assert_eq!(frame.render(), "frame(body): n unchanged (writes [x9])");
        let known = RegionWrites::of_written(["x9", "x10"]);
        let lifted = MemoryFrameCondition::from_region_writes("body", &known)
            .expect("a known write set lifts");
        assert_eq!(
            lifted,
            MemoryFrameCondition::Region {
                region: "body".to_string(),
                written: vec!["x10".to_string(), "x9".to_string()],
            }
        );
        assert_eq!(
            MemoryFrameCondition::from_region_writes("body", &RegionWrites::unknown()),
            Err(RelationalIrError::UnknownRegion {
                region: "body".to_string(),
            })
        );
    }

    #[test]
    fn loop_invariant_carries_a_canonical_relation_set() {
        let first = RelationalRelation::WeightedSum(
            WeightedLimbSum::new(
                q("Q"),
                q("d"),
                "j",
                "K",
                SymbolicWeight::symbolic("j"),
                0,
                LIMB_BITS,
            )
            .expect("a weighted limb sum"),
        );
        let second = RelationalRelation::Carry(
            CarryRecurrence::new(
                LIMB_BITS,
                Some(q("v")),
                Vec::new(),
                q("c_next"),
                true,
                vec![q("u")],
                Some(q("c_prev")),
            )
            .expect("a carry recurrence"),
        );
        let invariant = LoopInvariant::new(
            "loop_head",
            "j",
            vec![second.clone(), first.clone(), second.clone()],
        )
        .expect("a canonical invariant");
        assert_eq!(invariant.relations.len(), 2, "duplicates are removed");
        let mut expected_relations = vec![first, second];
        expected_relations.sort_by_key(RelationalRelation::render);
        assert_eq!(invariant.relations, expected_relations);
        let rendered = invariant.render();
        assert!(rendered.starts_with("@loop_head[j]: "));
        assert!(rendered.contains(" ; "));
        let lowered = invariant.lowered_relations().expect("both lower");
        assert_eq!(lowered.len(), 2);
        assert_eq!(
            RelationalRelation::LoopInvariant(invariant.clone()).to_linear_equation(),
            Err(RelationalIrError::NotAlgebraic {
                kind: "loop-invariant"
            })
        );
    }

    #[test]
    fn malformed_inputs_are_typed_refusals() {
        // Weighted sum: empty bound, wrong weight, wrong base, malformed equation.
        let empty_bound = WeightedLimbSum {
            total: q("Q"),
            limb: q("d"),
            index: "j".to_string(),
            bound: " ".to_string(),
            weight: SymbolicWeight::symbolic("j"),
            initial_offset: 0,
            base_bits: LIMB_BITS,
        };
        assert_eq!(
            empty_bound.to_linear_equation(),
            Err(RelationalIrError::EmptyField {
                relation: "weighted-limb-sum",
                field: "bound",
            })
        );
        let wrong_weight = WeightedLimbSum {
            bound: "K".to_string(),
            weight: SymbolicWeight::fixed(1),
            ..empty_bound.clone()
        };
        assert!(matches!(
            wrong_weight.validate(),
            Err(RelationalIrError::WeightMismatch { .. })
        ));
        let wrong_base = WeightedLimbSum {
            bound: "K".to_string(),
            base_bits: 32,
            ..wrong_weight.clone()
        };
        assert!(matches!(
            wrong_base.validate(),
            Err(RelationalIrError::UnsupportedBase { .. })
        ));
        let mut malformed = LinearEquation::zero();
        malformed.add_term(q("Q"), BasePoly::constant(1));
        malformed.add_term(q("d"), BasePoly::constant(-1));
        assert_eq!(
            WeightedLimbSum::from_linear_equation(&malformed, SymbolicWeight::symbolic("j")),
            Err(RelationalIrError::UnsupportedShape {
                relation: "weighted-limb-sum",
                detail: "no weighted partial sum term".to_string(),
            })
        );
        assert_eq!(
            WeightedLimbSum::from_linear_equation(&malformed, SymbolicWeight::fixed(1)),
            Err(RelationalIrError::UnsupportedWeight {
                relation: "weighted-limb-sum",
                weight: "B^1".to_string(),
            })
        );

        // Carry recurrence: wrong coefficient and missing role.
        let mut wrong_carry = LinearEquation::zero();
        wrong_carry.add_term(q("v"), BasePoly::constant(1));
        wrong_carry.add_term(q("c_next"), BasePoly::constant(2));
        wrong_carry.add_term(q("u"), BasePoly::constant(-1));
        let v = q("v");
        let c_next = q("c_next");
        let roles = CarryRoles {
            result: Some(&v),
            next_carry: &c_next,
            previous_carry: None,
            base_bits: LIMB_BITS,
        };
        assert!(matches!(
            CarryRecurrence::from_linear_equation(&wrong_carry, &roles),
            Err(RelationalIrError::WrongCoefficient {
                role: "next_carry",
                ..
            })
        ));
        let empty_carry = LinearEquation::zero();
        assert_eq!(
            CarryRecurrence::from_linear_equation(&empty_carry, &roles),
            Err(RelationalIrError::MissingRole {
                relation: "carry-recurrence",
                role: "next_carry",
            })
        );

        // Modular congruence: zero modulus and unexpected term.
        let zero_modulus = ModularCongruence {
            lhs: q("x"),
            rhs: q("y"),
            modulus: BasePoly::zero(),
            quotient: q("q"),
            remainder: None,
        };
        assert_eq!(zero_modulus.validate(), Err(RelationalIrError::ZeroModulus));
        let mut unexpected = LinearEquation::zero();
        unexpected.add_term(q("x"), BasePoly::constant(1));
        unexpected.add_term(q("y"), BasePoly::constant(-1));
        unexpected.add_term(q("q"), BasePoly::constant(-1));
        unexpected.add_term(q("extra"), BasePoly::constant(1));
        let x = q("x");
        let y = q("y");
        let qq = q("q");
        let roles = CongruenceRoles {
            lhs: &x,
            rhs: &y,
            quotient: &qq,
            remainder: None,
        };
        assert!(matches!(
            ModularCongruence::from_linear_equation(&unexpected, &roles),
            Err(RelationalIrError::UnsupportedShape { .. })
        ));

        // Product accumulator: zero base, missing role, unsorted operands.
        let zero_base = ProductAccumulator {
            base_bits: 0,
            high: q("hi"),
            low: q("lo"),
            products: vec![ProductOperands::new(q("x"), q("y"))],
            addends: Vec::new(),
        };
        assert_eq!(
            zero_base.validate(),
            Err(RelationalIrError::ZeroBase {
                relation: "product-accumulator"
            })
        );
        let mut missing_low = LinearEquation::zero();
        missing_low.add_monomial(Monomial::product(&q("x"), &q("y")), BasePoly::constant(1));
        missing_low.add_term(q("hi"), BasePoly::base_pow(1).neg());
        let hi = q("hi");
        let lo = q("lo");
        let roles = ProductRoles {
            high: &hi,
            low: &lo,
            base_bits: LIMB_BITS,
        };
        assert_eq!(
            ProductAccumulator::from_linear_equation(&missing_low, &roles),
            Err(RelationalIrError::MissingRole {
                relation: "product-accumulator",
                role: "low",
            })
        );
        let unsorted = ProductAccumulator {
            base_bits: LIMB_BITS,
            high: q("hi"),
            low: q("lo"),
            products: vec![ProductOperands {
                left: q("y"),
                right: q("x"),
            }],
            addends: Vec::new(),
        };
        assert!(matches!(
            unsorted.validate(),
            Err(RelationalIrError::UnsupportedShape { .. })
        ));

        // Memory frame and loop invariant: empty fields and nested invariants.
        assert_eq!(
            MemoryFrameCondition::region("", ["a"]),
            Err(RelationalIrError::EmptyField {
                relation: "memory-frame",
                field: "region",
            })
        );
        assert_eq!(
            LoopInvariant::new("head", "j", Vec::new()).map(|_| ()),
            Err(RelationalIrError::EmptyInvariant)
        );
        let inner = LoopInvariant::new(
            "inner",
            "k",
            vec![RelationalRelation::MemoryFrame(
                MemoryFrameCondition::region("body", ["a"]).expect("a region"),
            )],
        )
        .expect("an inner invariant");
        assert_eq!(
            LoopInvariant::new("outer", "j", vec![RelationalRelation::LoopInvariant(inner)],)
                .map(|_| ()),
            Err(RelationalIrError::NestedLoopInvariant)
        );
    }
}
