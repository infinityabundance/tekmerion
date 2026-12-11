//! Composition and exact elimination, including the outer-loop composition.

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::cfg;
use crate::tools::derive::{self, Step};

use super::check::{CertificateEquation, EliminationCertificate, SideCondition};
use super::exact_int::ExactInt;
use super::expr::{
    split_version, Base, BasePoly, CarryValue, IndexVar, IndexedExpr, LinearEquation,
    ProductChannels, Quantity, RegionWrites, ValueTerm, LIMB_BITS,
};
use super::lift::{
    base_register, is_zero_operand, lift_body_events, pair_widening_writes, Arch, BodyLift,
    CarryTerm, LiftRefusal, MemoryRole, Role, StepEquation,
};
use super::sum::{
    classify_counter_update, parse_immediate, KernelLemma, KernelLemmaBinding, LoopBound,
    Summation, SummationCertificate,
};

/// Why a composition cannot be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompositionRefusal {
    /// The quantity to eliminate is absent from one of the equations.
    SymbolAbsent {
        quantity: Quantity,
        equation: usize,
    },
    /// The quantity is not consumed by the second equation.
    NotAnIntermediate {
        quantity: Quantity,
    },
    /// The proposed multipliers do not cancel the quantity.
    InconsistentElimination {
        quantity: Quantity,
    },
    /// A multiplier-like instruction is not a 64x64->128 low/high pair (`madd`,
    /// `msub`, the 32x32 widening forms, multi-operand `imul`).
    WideningProductUnchanneled {
        mnemonic: String,
        operands: Vec<String>,
    },
    /// A low or high word was decoded but no partner reading the same operands
    /// and writing the other word was found.
    WideningProductUnpaired {
        mnemonic: String,
        operands: Vec<String>,
        slot: String,
    },
    /// More than one candidate partner (or an overlapping destination pair):
    /// the pairing is not determined by the decoded operands.
    WideningProductAmbiguous {
        product: String,
        slot: String,
        candidates: usize,
    },
    /// A typed product word was produced but no composed equation consumes it.
    ProductWordUnconsumed {
        word: Quantity,
    },
    /// A product operand is overwritten between the two halves of the widening
    /// pair, so the halves do not read one value (T11.22.3).
    WideningProductInvalidated {
        register: String,
        mnemonic: String,
    },
    /// An unmodelled write clobbers a register between two equations that read
    /// it, so the elimination would join two different values (T11.22.3).
    RegisterInvalidated {
        register: String,
        instruction: usize,
    },
    /// A flag write that is not part of the chain falls between two carry
    /// equations (T11.22.3).
    FlagInvalidated {
        instruction: usize,
    },
    /// A carry read by a composed equation is not produced by any composed
    /// equation (it comes from an instruction outside the chain).
    CarryProducerNotModeled {
        carry: Quantity,
        consumer: String,
    },
    /// The body contains an inner loop whose recurrence must be summed over its
    /// own bound before it can compose with the outer loop.
    NestedRecurrenceNotSummed {
        inner_counter: Option<String>,
    },
    /// The versioned lift refused the body; the reason is carried unchanged so
    /// the composition boundary is as precise as the lift's.
    LiftRefused {
        reason: LiftRefusal,
    },
    /// Fewer than two carry-threading equations: there is no chain to compose.
    NotAChain {
        equations: usize,
    },
    UnsupportedShape,
}

impl std::fmt::Display for CompositionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompositionRefusal::SymbolAbsent { quantity, equation } => write!(
                f,
                "{} is absent from equation {equation}",
                quantity.render()
            ),
            CompositionRefusal::NotAnIntermediate { quantity } => write!(
                f,
                "{} is not consumed by the second write, so it is not an intermediate",
                quantity.render()
            ),
            CompositionRefusal::InconsistentElimination { quantity } => write!(
                f,
                "the multipliers do not cancel {} in both equations",
                quantity.render()
            ),
            CompositionRefusal::WideningProductUnchanneled {
                mnemonic,
                operands,
            } => write!(
                f,
                "the multiplier `{mnemonic} {}` is not a 64x64->128 low/high pair, so it has no typed low/high channels",
                operands.join(" ")
            ),
            CompositionRefusal::WideningProductUnpaired {
                mnemonic,
                operands,
                slot,
            } => write!(
                f,
                "the widening product `{mnemonic} {}` writes the {slot} word but no partner writing the other word over the same operands was decoded",
                operands.join(" ")
            ),
            CompositionRefusal::WideningProductAmbiguous {
                product,
                slot,
                candidates,
            } => write!(
                f,
                "the {slot} word of `{product}` has {candidates} candidate partner(s); the destination pair is not determined by the operands"
            ),
            CompositionRefusal::ProductWordUnconsumed { word } => write!(
                f,
                "the typed product word {} is produced but no composed equation consumes it",
                word.render()
            ),
            CompositionRefusal::WideningProductInvalidated {
                register,
                mnemonic,
            } => write!(
                f,
                "the widening product `{mnemonic}` reads {register} on both halves, but an intervening instruction overwrites it, so the two halves do not read one value"
            ),
            CompositionRefusal::RegisterInvalidated {
                register,
                instruction,
            } => write!(
                f,
                "instruction {instruction} overwrites {register} between two equations that read it, so elimination would join two different values"
            ),
            CompositionRefusal::FlagInvalidated { instruction } => write!(
                f,
                "instruction {instruction} overwrites the flags between two carry equations, so the carry chain is not contiguous"
            ),
            CompositionRefusal::CarryProducerNotModeled { carry, consumer } => write!(
                f,
                "the carry {} entering `{consumer}` is produced by an instruction outside the composed chain",
                carry.render()
            ),
            CompositionRefusal::NestedRecurrenceNotSummed { inner_counter } => write!(
                f,
                "the inner loop recurrence (counter {}) must be summed over its own bound before it can compose with the outer loop",
                inner_counter.as_deref().unwrap_or("?")
            ),
            CompositionRefusal::LiftRefused { reason } => {
                write!(f, "the versioned lift refused the body: {reason}")
            }
            CompositionRefusal::NotAChain { equations } => write!(
                f,
                "the body has {equations} carry-threading equation(s); a composition needs at least two"
            ),
            CompositionRefusal::UnsupportedShape => {
                write!(f, "the decoded body is not a composable carry chain")
            }
        }
    }
}

/// The result of a composition: the relation, its presentation order, and the
/// certificate that replays to exactly that relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition {
    pub relation: LinearEquation,
    pub order: Vec<Quantity>,
    pub certificate: EliminationCertificate,
    /// The decoded load/store roles of the composed body, in program order
    /// (T11.58.5.4).  Each role carries the SSA version of its register value so
    /// a fold summation can match it against `relation` without a register name.
    pub memory: Vec<MemoryRole>,
}

impl Composition {
    pub fn render_with(&self, base: Base) -> String {
        self.relation.render_with(base, &self.order)
    }
}

/// The inputs to one elimination.
pub struct ComposeSpec {
    pub eliminate: Vec<Quantity>,
    pub result: Quantity,
    pub base_bits: u32,
    pub side_conditions: Vec<SideCondition>,
}

/// The presentation order: values (the composed result first, then first
/// appearance), then carries that are not shared between the equations, then
/// the shared carries that folded into a weighted coefficient.
fn display_order(
    relation: &LinearEquation,
    result: &Quantity,
    shared: &[Quantity],
) -> Vec<Quantity> {
    let mut values = Vec::new();
    let mut plain_carries = Vec::new();
    let mut shared_carries = Vec::new();
    for (quantity, _) in relation.quantity_terms() {
        match quantity {
            Quantity::Value(_)
            | Quantity::Product(_)
            | Quantity::Overflow(_)
            | Quantity::ProductSign(_) => {
                if quantity != result && !values.contains(quantity) {
                    values.push(quantity.clone());
                }
            }
            Quantity::Carry(_) | Quantity::CarryLabel(_) => {
                if shared.contains(quantity) {
                    if !shared_carries.contains(quantity) {
                        shared_carries.push(quantity.clone());
                    }
                } else if !plain_carries.contains(quantity) {
                    plain_carries.push(quantity.clone());
                }
            }
        }
    }
    let mut order = Vec::new();
    if relation.coefficient(result).is_some() {
        order.push(result.clone());
    }
    order.extend(values);
    order.extend(plain_carries);
    order.extend(shared_carries);
    for (quantity, _) in relation.quantity_terms() {
        if !order.contains(quantity) {
            order.push(quantity.clone());
        }
    }
    order
}

/// Compose two equations by exact linear elimination of `spec.eliminate`.
/// The multipliers are polynomials in `B`; content is removed and the sign is
/// normalized so the first multiplier is positive.
pub fn compose(
    first: &LinearEquation,
    second: &LinearEquation,
    spec: &ComposeSpec,
) -> Result<Composition, CompositionRefusal> {
    let Some(anchor) = spec.eliminate.first() else {
        return Err(CompositionRefusal::UnsupportedShape);
    };
    let c_first =
        first
            .coefficient(anchor)
            .cloned()
            .ok_or_else(|| CompositionRefusal::SymbolAbsent {
                quantity: anchor.clone(),
                equation: 0,
            })?;
    let c_second =
        second
            .coefficient(anchor)
            .cloned()
            .ok_or_else(|| CompositionRefusal::SymbolAbsent {
                quantity: anchor.clone(),
                equation: 1,
            })?;
    if c_first.is_zero() || c_second.is_zero() {
        return Err(CompositionRefusal::NotAnIntermediate {
            quantity: anchor.clone(),
        });
    }
    // m1 = c_second, m2 = -c_first makes m1*c_first + m2*c_second = 0.
    let mut m_first = c_second.clone();
    let mut m_second = c_first.neg();
    for quantity in &spec.eliminate {
        let a = first.coefficient(quantity).cloned().unwrap_or_default();
        let b = second.coefficient(quantity).cloned().unwrap_or_default();
        let combined = m_first.mul(&a).add(&m_second.mul(&b));
        if !combined.is_zero() {
            return Err(CompositionRefusal::InconsistentElimination {
                quantity: quantity.clone(),
            });
        }
    }
    let content = m_first.content().gcd(&m_second.content());
    if content > ExactInt::one() {
        if let (Some(a), Some(b)) = (
            m_first.divide_exact(&content),
            m_second.divide_exact(&content),
        ) {
            m_first = a;
            m_second = b;
        }
    }
    if m_first.leading_sign() < 0 || (m_first.is_zero() && m_second.leading_sign() < 0) {
        m_first = m_first.neg();
        m_second = m_second.neg();
    }
    let relation = first.scale(&m_first).add(&second.scale(&m_second));
    for quantity in &spec.eliminate {
        if relation.coefficient(quantity).is_some() {
            return Err(CompositionRefusal::InconsistentElimination {
                quantity: quantity.clone(),
            });
        }
    }
    let shared: Vec<Quantity> = first
        .quantity_terms()
        .filter(|(quantity, _)| second.coefficient(quantity).is_some())
        .map(|(quantity, _)| quantity.clone())
        .collect();
    let order = display_order(&relation, &spec.result, &shared);
    let certificate = EliminationCertificate {
        base_bits: spec.base_bits,
        equations: vec![
            CertificateEquation::from_relation("first", first),
            CertificateEquation::from_relation("second", second),
        ],
        multipliers: vec![m_first, m_second],
        eliminated: spec.eliminate.clone(),
        result: CertificateEquation::from_relation("result", &relation),
        side_conditions: spec.side_conditions.clone(),
    };
    certificate
        .check()
        .map_err(|_| CompositionRefusal::UnsupportedShape)?;
    Ok(Composition {
        relation,
        order,
        certificate,
        memory: Vec::new(),
    })
}

/// Compose an already-composed relation with one more *original* equation while
/// keeping the certificate's ancestry (T11.22.4).
///
/// The untrusted constructor may compose incrementally, but the certificate it
/// returns names the original per-instruction equations and a multiplier vector
/// `Λ` with `R = Σ_j λ_j E_j`.  If the prior certificate is
/// `R_prev = Σ_j λ_j E_j`, and the two-equation composition of `R_prev` with
/// `E_next` chose multipliers `(m_prev, m_next)`, then
/// `R = Σ_j (m_prev λ_j) E_j + m_next E_next`.  No accumulated relation is left as
/// an opaque premise: the checker replays the result from the original equations
/// alone.
fn compose_preserving_ancestry(
    previous: &Composition,
    next: &LinearEquation,
    next_label: impl Into<String>,
    spec: &ComposeSpec,
) -> Result<Composition, CompositionRefusal> {
    let step = compose(&previous.relation, next, spec)?;
    let m_prev = step.certificate.multipliers[0].clone();
    let m_next = step.certificate.multipliers[1].clone();
    let mut equations = previous.certificate.equations.clone();
    equations.push(CertificateEquation::from_relation(next_label, next));
    let mut multipliers: Vec<BasePoly> = previous
        .certificate
        .multipliers
        .iter()
        .map(|lambda| lambda.mul(&m_prev))
        .collect();
    multipliers.push(m_next);
    let mut eliminated = previous.certificate.eliminated.clone();
    for quantity in &spec.eliminate {
        if !eliminated.contains(quantity) {
            eliminated.push(quantity.clone());
        }
    }
    let certificate = EliminationCertificate {
        base_bits: spec.base_bits,
        equations,
        multipliers,
        eliminated,
        result: CertificateEquation::from_relation("result", &step.relation),
        side_conditions: spec.side_conditions.clone(),
    };
    certificate
        .check()
        .map_err(|_| CompositionRefusal::UnsupportedShape)?;
    Ok(Composition {
        relation: step.relation,
        order: step.order,
        certificate,
        memory: Vec::new(),
    })
}

impl StepEquation {
    /// The per-iteration equation as a signed linear form over the decoded
    /// operands and *symbolic* carries named by their registers.
    pub fn linear_over_labels(&self) -> LinearEquation {
        self.linear_with(|term| Quantity::CarryLabel(term.register.clone()))
    }

    /// The same linear form with carries typed by their decoded encoding
    /// (`bitval(read CF s)`, ...).
    pub fn linear(&self) -> LinearEquation {
        self.linear_with(|term| Quantity::Carry(CarryValue::from_term(term)))
    }

    fn linear_with(&self, carry: impl Fn(&CarryTerm) -> Quantity) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        let recurrence = self.recurrence();
        let value = |name: &str, sign: i64| -> Option<(Quantity, BasePoly)> {
            if is_zero_operand(name) {
                None
            } else {
                Some((Quantity::value(name), BasePoly::constant(sign)))
            }
        };
        for role in &recurrence.lhs {
            match role {
                Role::Result => {
                    relation.add_term(Quantity::value(&self.result), BasePoly::constant(1))
                }
                Role::Left => {
                    if let Some((quantity, coefficient)) = value(&self.left, 1) {
                        relation.add_term(quantity, coefficient);
                    }
                }
                Role::Right => {
                    if let Some((quantity, coefficient)) = value(&self.right, 1) {
                        relation.add_term(quantity, coefficient);
                    }
                }
                Role::CarryOut => {
                    if let Some(carry_out) = &self.carry_out {
                        relation.add_term(carry(carry_out), BasePoly::base_pow(1));
                    }
                }
                Role::CarryIn => {}
            }
        }
        for role in &recurrence.rhs {
            match role {
                Role::Result => {
                    relation.add_term(Quantity::value(&self.result), BasePoly::constant(-1))
                }
                Role::Left => {
                    if let Some((quantity, coefficient)) = value(&self.left, -1) {
                        relation.add_term(quantity, coefficient);
                    }
                }
                Role::Right => {
                    if let Some((quantity, coefficient)) = value(&self.right, -1) {
                        relation.add_term(quantity, coefficient);
                    }
                }
                Role::CarryIn => {
                    if let Some(carry_in) = &self.carry_in {
                        relation.add_term(carry(carry_in), BasePoly::constant(-1));
                    }
                }
                Role::CarryOut => {}
            }
        }
        relation
    }
}

/// Compose two consecutive writes.  The first write's destination must be
/// consumed by the second; it is the eliminated intermediate.  The shared
/// carry is not dropped: the two surviving coefficients combine in `Z[B]`,
/// which is what produces the `(B-1)*c1` term.
pub fn compose_steps(
    first: &StepEquation,
    second: &StepEquation,
    base_bits: u32,
    initial_established: bool,
) -> Result<Composition, CompositionRefusal> {
    let first_linear = first.linear_over_labels();
    let second_linear = second.linear_over_labels();
    let intermediate = Quantity::value(&first.result);
    if second_linear.coefficient(&intermediate).is_none() {
        return Err(CompositionRefusal::NotAnIntermediate {
            quantity: intermediate,
        });
    }
    let result = Quantity::value(&second.result);
    let initial = first
        .carry_in
        .as_ref()
        .map(|carry_in| Quantity::carry_label(&carry_in.register));
    let mut side_conditions = vec![SideCondition::LimbBase { base_bits }];
    for (quantity, _) in first_linear
        .quantity_terms()
        .chain(second_linear.quantity_terms())
    {
        if matches!(quantity, Quantity::Value(_))
            && !side_conditions.iter().any(|condition| {
                matches!(condition,
                    SideCondition::OperandWidth { quantity: known, .. } if known == quantity)
            })
        {
            side_conditions.push(SideCondition::OperandWidth {
                quantity: quantity.clone(),
                width: base_bits,
            });
        }
    }
    if let Some(initial) = initial {
        side_conditions.push(SideCondition::InitialCarry {
            carry: initial,
            established: initial_established,
        });
    }
    let spec = ComposeSpec {
        eliminate: vec![intermediate],
        result,
        base_bits,
        side_conditions,
    };
    compose(&first_linear, &second_linear, &spec)
}

/// What attempting to compose a decoded loop body found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyComposition {
    Composed(Composition),
    Missing(CompositionRefusal),
}

/// Compose the SSA-versioned equations of a straight-line chain by eliminating
/// each interior version in turn.
///
/// The first two equations compose exactly like [`compose_steps`]: the first
/// write's destination version is the intermediate.  Each further equation
/// consumes the previous equation's destination version, so the accumulated
/// relation is composed with it directly; the accumulated relation is a valid
/// recorded equation in its own certificate, which is why the certificate still
/// replays from its own data.  The `(B-1)` weighting of the shared carry is a
/// consequence of the exact elimination, not a special case.
fn compose_chain(
    equations: &[StepEquation],
    base_bits: u32,
) -> Result<Composition, CompositionRefusal> {
    if equations.is_empty() {
        return Err(CompositionRefusal::NotAChain { equations: 0 });
    }
    // A single carry-threading equation is already a complete per-iteration
    // relation; there is no intermediate to eliminate.  This is what a stored
    // limb carry-propagation loop (one `adc [addr], r` per pass) composes to
    // (T11.77.21).  The certificate replays the equation against itself.
    if equations.len() == 1 {
        return compose_single(&equations[0], base_bits);
    }
    let linears: Vec<LinearEquation> = equations
        .iter()
        .map(|equation| equation.linear_over_labels())
        .collect();

    // Side conditions live on the certificate, so they name every value quantity
    // in the whole chain and the pre-body carry, not just the first pair.
    let initial = equations[0]
        .carry_in
        .as_ref()
        .map(|carry_in| Quantity::carry_label(&carry_in.register));
    let mut side_conditions = vec![SideCondition::LimbBase { base_bits }];
    for linear in &linears {
        for (quantity, _) in linear.quantity_terms() {
            if matches!(quantity, Quantity::Value(_))
                && !side_conditions.iter().any(|condition| {
                    matches!(condition,
                        SideCondition::OperandWidth { quantity: known, .. } if known == quantity)
                })
            {
                side_conditions.push(SideCondition::OperandWidth {
                    quantity: quantity.clone(),
                    width: base_bits,
                });
            }
        }
    }
    if let Some(initial) = initial {
        side_conditions.push(SideCondition::InitialCarry {
            carry: initial,
            established: false,
        });
    }

    let intermediate = Quantity::value(&equations[0].result);
    if linears[1].coefficient(&intermediate).is_none() {
        return Err(CompositionRefusal::NotAnIntermediate {
            quantity: intermediate,
        });
    }
    let spec = ComposeSpec {
        eliminate: vec![intermediate],
        result: Quantity::value(&equations[1].result),
        base_bits,
        side_conditions: side_conditions.clone(),
    };
    let mut composed = compose(&linears[0], &linears[1], &spec)?;

    for index in 2..linears.len() {
        let intermediate = Quantity::value(&equations[index - 1].result);
        if linears[index].coefficient(&intermediate).is_none() {
            return Err(CompositionRefusal::NotAnIntermediate {
                quantity: intermediate,
            });
        }
        let spec = ComposeSpec {
            eliminate: vec![intermediate],
            result: Quantity::value(&equations[index].result),
            base_bits,
            side_conditions: side_conditions.clone(),
        };
        // Keep the ancestry over the original equations: the recorded
        // certificate is `R = Σ_j λ_j E_j`, not a last-pair certificate whose
        // `first` premise is the opaque accumulated relation (T11.22.4).
        composed = compose_preserving_ancestry(
            &composed,
            &linears[index],
            format!("equation {index}"),
            &spec,
        )?;
    }
    Ok(composed)
}

/// Compose a single lifted equation into a certificate-bearing relation.
///
/// There is nothing to eliminate, so the certificate is the equation itself
/// with unit multiplier.  This is the general one-step case of a carry
/// recurrence (the stored-limb tail is its first user), not a special case for
/// a particular routine.
fn compose_single(
    equation: &StepEquation,
    base_bits: u32,
) -> Result<Composition, CompositionRefusal> {
    let relation = equation.linear_over_labels();
    let result = Quantity::value(&equation.result);
    let order = display_order(&relation, &result, &[]);
    let side_conditions = composition_side_conditions(std::slice::from_ref(equation), base_bits);
    let certificate = EliminationCertificate {
        base_bits,
        equations: vec![CertificateEquation::from_relation("equation 0", &relation)],
        multipliers: vec![BasePoly::constant(1)],
        eliminated: Vec::new(),
        result: CertificateEquation::from_relation("result", &relation),
        side_conditions,
    };
    certificate
        .check()
        .map_err(|_| CompositionRefusal::UnsupportedShape)?;
    Ok(Composition {
        relation,
        order,
        certificate,
        memory: Vec::new(),
    })
}

fn equation_mentions(equation: &StepEquation, register: &str) -> bool {
    [&equation.result, &equation.left, &equation.right]
        .iter()
        .any(|name| base_register(name) == register)
}

/// An unmodelled write that falls between an equation reading a register and a
/// later equation reading it again (T11.22.3).
///
/// The versioned lift already gives the later read a fresh SSA name, so the
/// wrong value cannot be substituted silently.  This check makes the refusal
/// explicit: the two equations are separated by a definition the linear system
/// does not model, so eliminating across it would be an unsound continuity
/// assumption.
fn invalidated_across_equations(lifted: &BodyLift) -> Option<CompositionRefusal> {
    for effect in &lifted.effects {
        let Some(invalidation) = &effect.invalidation else {
            continue;
        };
        let position = effect.instruction;
        for register in &invalidation.registers {
            let before = lifted
                .equations
                .iter()
                .zip(&lifted.equation_instructions)
                .any(|(equation, &at)| at < position && equation_mentions(equation, register));
            let after = lifted
                .equations
                .iter()
                .zip(&lifted.equation_instructions)
                .any(|(equation, &at)| at > position && equation_mentions(equation, register));
            if before && after {
                return Some(CompositionRefusal::RegisterInvalidated {
                    register: register.clone(),
                    instruction: position,
                });
            }
        }
        if invalidation.flags && carry_live_across(lifted, position) {
            return Some(CompositionRefusal::FlagInvalidated {
                instruction: position,
            });
        }
    }
    None
}

/// Whether any carry the equations thread is live across `position`.
///
/// A carry is live across a point when a later equation consumes it as a
/// carry-in and its producer is an earlier equation — or, for the loop-entry
/// carry `c0`, sits outside the body.  A carry that is already dead at
/// `position` (defined and consumed before it, or defined only afterwards) is
/// not disturbed by a flag write there, so a `cmp` between two independent carry
/// runs is not a continuity refusal.  Carry names are assigned one per writing
/// step, so each name has at most one producer in the body.
fn carry_live_across(lifted: &BodyLift, position: usize) -> bool {
    for (consumer, &consumer_at) in lifted.equations.iter().zip(&lifted.equation_instructions) {
        if consumer_at <= position {
            continue;
        }
        let Some(carry_in) = &consumer.carry_in else {
            continue;
        };
        let producer_at = lifted
            .equations
            .iter()
            .zip(&lifted.equation_instructions)
            .find_map(|(equation, &at)| {
                equation
                    .carry_out
                    .as_ref()
                    .filter(|carry_out| carry_out.register == carry_in.register)
                    .map(|_| at)
            });
        if producer_at.map(|at| at < position).unwrap_or(true) {
            return true;
        }
    }
    false
}

/// Attempt to compose the arithmetic transitions of a decoded body.
///
/// The path is decoded `Step`s -> SSA-versioned equations ([`lift_body_events`])
/// -> exact elimination.  A straight-line carry chain such as two consecutive
/// `adcs` returns [`BodyComposition::Composed`].  A body that contains a paired
/// widening multiply is composed through the typed product channel: the product
/// `x*y` is one atom, its low and high words are separate channels certified by
/// [`ProductChannels::decomposition`], and the consuming carry equations are
/// eliminated against the decomposition.
///
/// The function stays honest about its boundary.  A loop body that carries an
/// inner recurrence is refused because that recurrence must first be summed
/// over its own bound (T11.21.7); an unpaired widening multiply is refused; the
/// versioned lift's refusal is carried unchanged.  This is the
/// T11.21.3/T11.21.6 boundary, not a fabricated close.
pub fn compose_body(arch: Arch, body: &[Step]) -> BodyComposition {
    if has_backward_branch(body) {
        return BodyComposition::Missing(CompositionRefusal::NestedRecurrenceNotSummed {
            inner_counter: None,
        });
    }
    let lifted = match lift_body_events(arch, body) {
        Ok(lifted) => lifted,
        Err(reason) => return BodyComposition::Missing(CompositionRefusal::LiftRefused { reason }),
    };
    if let Some(refusal) = invalidated_across_equations(&lifted) {
        return BodyComposition::Missing(refusal);
    }
    if let Some((mnemonic, operands)) = lifted.unsupported.first() {
        return BodyComposition::Missing(CompositionRefusal::WideningProductUnchanneled {
            mnemonic: mnemonic.clone(),
            operands: operands.clone(),
        });
    }
    if lifted.flag.is_none()
        && lifted
            .equations
            .iter()
            .any(|equation| equation.carry_in.is_some())
    {
        return BodyComposition::Missing(CompositionRefusal::LiftRefused {
            reason: LiftRefusal::NoCarryFlag,
        });
    }
    let with_memory = |mut composition: Composition| {
        composition.memory = lifted.memory.clone();
        BodyComposition::Composed(composition)
    };
    if lifted.widening.is_empty() {
        return match compose_chain(&lifted.equations, LIMB_BITS) {
            Ok(composition) => with_memory(composition),
            Err(refusal) => BodyComposition::Missing(refusal),
        };
    }
    let pairs = match pair_widening_writes(&lifted.widening, &lifted.effects) {
        Ok(pairs) => pairs,
        Err(refusal) => return BodyComposition::Missing(refusal),
    };
    match compose_product_body(&lifted.equations, &pairs, LIMB_BITS) {
        Ok(composition) => with_memory(composition),
        Err(refusal) => BodyComposition::Missing(refusal),
    }
}

/// A body composition that is not restricted to a linear register chain.
///
/// The relation is produced by eliminating every shared quantity between pairs
/// of lifted equations (a small DAG elimination), so a carry-flag chain
/// (`adcs`/`adc`) composed with a digit add is covered even when the equations do
/// not share a destination register.  The per-step certificates are exact; the
/// flat ancestry of [`compose_body`] is not retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralComposition {
    /// The composed per-pass relation.
    pub relation: LinearEquation,
    /// The presentation order.
    pub order: Vec<Quantity>,
    /// The decoded load/store roles of the composed body.
    pub memory: Vec<MemoryRole>,
}

/// Build the side conditions a composition certificate needs for `equations`.
fn composition_side_conditions(equations: &[StepEquation], base_bits: u32) -> Vec<SideCondition> {
    let mut side_conditions = vec![SideCondition::LimbBase { base_bits }];
    for equation in equations {
        for (quantity, _) in equation.linear_over_labels().quantity_terms() {
            if matches!(quantity, Quantity::Value(_))
                && !side_conditions.iter().any(|condition| {
                    matches!(condition,
                        SideCondition::OperandWidth { quantity: known, .. } if known == quantity)
                })
            {
                side_conditions.push(SideCondition::OperandWidth {
                    quantity: quantity.clone(),
                    width: base_bits,
                });
            }
        }
    }
    if let Some(initial) = equations
        .first()
        .and_then(|equation| equation.carry_in.as_ref())
        .map(|carry_in| Quantity::carry_label(&carry_in.register))
    {
        side_conditions.push(SideCondition::InitialCarry {
            carry: initial,
            established: false,
        });
    }
    side_conditions
}

/// Eliminate shared quantities between pairs of equations until one remains.
fn compose_all(
    mut equations: Vec<LinearEquation>,
    base_bits: u32,
    side_conditions: &[SideCondition],
) -> Result<LinearEquation, CompositionRefusal> {
    while equations.len() > 1 {
        // Prefer a carry label (the flag link) before a register, so a carry
        // chain contracts before its register links are touched.  Any shared
        // quantity is exact, so this only fixes the order.
        let mut chosen: Option<(usize, usize, Quantity)> = None;
        'search: for carry_first in [true, false] {
            for (i, first) in equations.iter().enumerate() {
                for (quantity, _) in first.quantity_terms() {
                    let is_carry = matches!(quantity, Quantity::Carry(_) | Quantity::CarryLabel(_));
                    if is_carry != carry_first {
                        continue;
                    }
                    for (offset, second) in equations[i + 1..].iter().enumerate() {
                        let j = i + 1 + offset;
                        if second.coefficient(quantity).is_some() {
                            chosen = Some((i, j, quantity.clone()));
                            break 'search;
                        }
                    }
                }
            }
        }
        let Some((i, j, quantity)) = chosen else {
            break;
        };
        let second = equations.remove(j);
        let first = equations.remove(i);
        let result = second
            .quantity_terms()
            .next()
            .map(|(quantity, _)| quantity.clone())
            .unwrap_or_else(|| quantity.clone());
        let spec = ComposeSpec {
            eliminate: vec![quantity],
            result,
            base_bits,
            // An intermediate elimination that does not touch the loop-entry
            // carry must not be held to the `InitialCarry` side condition: the
            // sub-chain it produces legitimately does not mention `c0`.  The
            // condition is kept for a pair that actually contains the carry, so
            // a boundary dropped by a cancellation is still a refusal.
            side_conditions: side_conditions
                .iter()
                .filter(|condition| match condition {
                    SideCondition::InitialCarry { carry, .. } => {
                        first.coefficient(carry).is_some() || second.coefficient(carry).is_some()
                    }
                    _ => true,
                })
                .cloned()
                .collect(),
        };
        let composed = compose(&first, &second, &spec)?;
        equations.push(composed.relation);
    }
    let mut relation = LinearEquation::zero();
    for equation in equations {
        relation = relation.add(&equation);
    }
    Ok(relation)
}

/// Compose every lifted arithmetic equation of a straight-line body by
/// eliminating shared quantities (a DAG elimination).
///
/// This is the general counterpart of [`compose_body`]: it does not assume the
/// equations form a register-consumption chain, so a carry-flag chain
/// (`adcs`/`adc`) and a loaded-operand digit add compose too.  A body with a
/// backward branch or an unpaired widening product is still refused.
pub fn compose_body_general(
    arch: Arch,
    body: &[Step],
) -> Result<GeneralComposition, CompositionRefusal> {
    if has_backward_branch(body) {
        return Err(CompositionRefusal::NestedRecurrenceNotSummed {
            inner_counter: None,
        });
    }
    let lifted = lift_body_events(arch, body)
        .map_err(|reason| CompositionRefusal::LiftRefused { reason })?;
    if let Some(refusal) = invalidated_across_equations(&lifted) {
        return Err(refusal);
    }
    if let Some((mnemonic, operands)) = lifted.unsupported.first() {
        return Err(CompositionRefusal::WideningProductUnchanneled {
            mnemonic: mnemonic.clone(),
            operands: operands.clone(),
        });
    }
    let side_conditions = composition_side_conditions(&lifted.equations, LIMB_BITS);
    let linears: Vec<LinearEquation> = lifted
        .equations
        .iter()
        .map(StepEquation::linear_over_labels)
        .collect();
    let relation = compose_all(linears, LIMB_BITS, &side_conditions)?;
    let order = relation
        .quantity_terms()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    Ok(GeneralComposition {
        relation,
        order,
        memory: lifted.memory,
    })
}

/// A backward branch inside the slice means the slice contains an inner loop;
/// composing one iteration of it as if it were the whole loop would be wrong.
fn has_backward_branch(body: &[Step]) -> bool {
    body.iter().any(|step| {
        let mnemonic = step.mnemonic.as_str();
        let target_operand = if matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz") {
            step.operands.get(1)
        } else if mnemonic == "b"
            || mnemonic.starts_with("b.")
            || mnemonic == "jmp"
            || (mnemonic.starts_with('j') && mnemonic.len() > 1)
        {
            step.operands.first()
        } else {
            return false;
        };
        let Some(token) = target_operand.and_then(|operand| operand.split_whitespace().next())
        else {
            return false;
        };
        i64::from_str_radix(token.trim_start_matches("0x"), 16)
            .map(|target| target <= step.address)
            .unwrap_or(false)
    })
}

/// Compose a body that contains typed widening products.
///
/// The equations are the product decompositions `low + B*high - product = 0`
/// plus the carry equations, in program order.  Starting from the first
/// decomposition, the accumulator is composed with every equation that shares
/// an eliminable quantity with it (one whose coefficient has the opposite sign);
/// the product atom and the boundary words have only one sign, so they are
/// never eliminated.  The result therefore treats `x*y` as one atom and never
/// expands it into operand cross terms.
fn compose_product_body(
    equations: &[StepEquation],
    pairs: &[ProductChannels],
    base_bits: u32,
) -> Result<Composition, CompositionRefusal> {
    if pairs.is_empty() {
        return Err(CompositionRefusal::UnsupportedShape);
    }
    let linears: Vec<LinearEquation> = equations
        .iter()
        .map(|equation| equation.linear_over_labels())
        .collect();

    for pair in pairs {
        for word in [pair.low_quantity(), pair.high_quantity()] {
            if !linears
                .iter()
                .any(|linear| linear.coefficient(&word).is_some())
            {
                return Err(CompositionRefusal::ProductWordUnconsumed { word });
            }
        }
    }

    let produced: BTreeSet<String> = equations
        .iter()
        .filter_map(|equation| {
            equation
                .carry_out
                .as_ref()
                .map(|carry| carry.register.clone())
        })
        .collect();
    for equation in equations {
        if let Some(carry_in) = &equation.carry_in {
            if carry_in.register != "c0" && !produced.contains(&carry_in.register) {
                return Err(CompositionRefusal::CarryProducerNotModeled {
                    carry: Quantity::carry_label(&carry_in.register),
                    consumer: equation.result.clone(),
                });
            }
        }
    }

    let mut side_conditions = vec![SideCondition::LimbBase { base_bits }];
    let mut seen: BTreeSet<Quantity> = BTreeSet::new();
    let decompositions: Vec<LinearEquation> =
        pairs.iter().map(ProductChannels::decomposition).collect();
    for linear in decompositions.iter().chain(linears.iter()) {
        for (quantity, _) in linear.quantity_terms() {
            if matches!(quantity, Quantity::Value(_)) && seen.insert(quantity.clone()) {
                side_conditions.push(SideCondition::OperandWidth {
                    quantity: quantity.clone(),
                    width: base_bits,
                });
            }
        }
    }
    for pair in pairs {
        side_conditions.push(SideCondition::ProductSemantics {
            product: pair.product.clone(),
            high: pair.high.clone(),
            semantics: pair.semantics,
        });
        for operand in pair.product.operands() {
            let base = operand.split('@').next().unwrap_or(operand);
            if derive::is_general_register(base) {
                let quantity = Quantity::value(operand);
                if seen.insert(quantity.clone()) {
                    side_conditions.push(SideCondition::OperandWidth {
                        quantity,
                        width: base_bits,
                    });
                }
            }
        }
    }

    let result = equations
        .last()
        .map(|equation| Quantity::value(&equation.result))
        .or_else(|| pairs.first().map(ProductChannels::product_quantity))
        .unwrap_or_else(|| Quantity::value("R"));
    let protected: BTreeSet<Quantity> = pairs
        .iter()
        .map(ProductChannels::product_quantity)
        .collect();

    let mut pool: Vec<LinearEquation> = decompositions;
    pool.extend(linears);
    let mut accumulator = pool.remove(0);
    let mut last: Option<Composition> = None;
    loop {
        let mut found: Option<(usize, Quantity)> = None;
        'search: for (index, equation) in pool.iter().enumerate() {
            for (quantity, coefficient) in accumulator.quantity_terms() {
                if protected.contains(quantity) {
                    continue;
                }
                if let Some(other) = equation.coefficient(quantity) {
                    if coefficient.leading_sign() * other.leading_sign() < 0 {
                        found = Some((index, quantity.clone()));
                        break 'search;
                    }
                }
            }
        }
        let Some((index, quantity)) = found else {
            break;
        };
        let spec = ComposeSpec {
            eliminate: vec![quantity],
            result: result.clone(),
            base_bits,
            side_conditions: side_conditions.clone(),
        };
        let composed = match &last {
            None => compose(&accumulator, &pool[index], &spec)?,
            Some(previous) => compose_preserving_ancestry(
                previous,
                &pool[index],
                format!("equation {}", previous.certificate.equations.len()),
                &spec,
            )?,
        };
        accumulator = composed.relation.clone();
        pool.remove(index);
        last = Some(composed);
    }
    if !pool.is_empty() {
        return Err(CompositionRefusal::UnsupportedShape);
    }
    let mut composition = last.ok_or(CompositionRefusal::UnsupportedShape)?;
    let initial = Quantity::carry_label("c0");
    if accumulator.coefficient(&initial).is_some() {
        composition
            .certificate
            .side_conditions
            .push(SideCondition::InitialCarry {
                carry: initial,
                established: false,
            });
        composition
            .certificate
            .check()
            .map_err(|_| CompositionRefusal::UnsupportedShape)?;
    }
    Ok(composition)
}

// ---------------------------------------------------------------------------
// Outer-loop composition: the inner summary inside its enclosing loop (T11.26.1)
// ---------------------------------------------------------------------------
//
// The inner loop of `madd` sums one product diagonal per outer pass.  Composing
// the inner summary into the outer loop needs three decoded facts, none of them
// assumed:
//
//  1. the **outer bound** is the outer counter's CFG cycle (a [`LoopBound`]);
//  2. the **index relationship**: the outer store indexes the destination by the
//     outer counter, and the two inner operand indices sum to that counter
//     (the diagonal `x[i] * y[k-i]`, so the positional weight is `B^k = B^(i+j)`);
//  3. the **outer transition**: between passes the carry `C = lo + B*hi` shifts,
//     `B*C_{k+1} - C_k = z_old[k] + P_k - z_new[k]`.
//
// Weighting that transition by `B^k` and telescoping gives
//
//     B^P * C_P + Σ_{k<P} B^k z_new[k] = C_0 + Σ_{k<P} B^k z_old[k] + Σ_{k<P} B^k P_k,
//
// which is the positional (schoolbook) composition.  The weight `B^k` is carried
// as a typed atom, not a fabricated `Z[B]` polynomial, because the bound is
// symbolic.  Everything that cannot be derived is a typed refusal.

/// An affine limb index `constant + Σ coeff * symbol`.  Used to derive the
/// decoded address relationship without evaluating the symbolic counters.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LimbIndex {
    constant: i64,
    terms: BTreeMap<String, i64>,
}

impl LimbIndex {
    pub fn zero() -> LimbIndex {
        LimbIndex::default()
    }

    pub fn constant(value: i64) -> LimbIndex {
        LimbIndex {
            constant: value,
            terms: BTreeMap::new(),
        }
    }

    pub fn symbol(name: impl Into<String>) -> LimbIndex {
        let mut terms = BTreeMap::new();
        terms.insert(name.into().to_ascii_lowercase(), 1);
        LimbIndex { constant: 0, terms }
    }

    pub fn add(&self, other: &LimbIndex) -> LimbIndex {
        let mut terms = self.terms.clone();
        for (symbol, coefficient) in &other.terms {
            *terms.entry(symbol.clone()).or_insert(0) += coefficient;
        }
        terms.retain(|_, coefficient| *coefficient != 0);
        LimbIndex {
            constant: self.constant + other.constant,
            terms,
        }
    }

    pub fn sub(&self, other: &LimbIndex) -> LimbIndex {
        self.add(&other.scale(-1))
    }

    pub fn scale(&self, factor: i64) -> LimbIndex {
        if factor == 0 {
            return LimbIndex::zero();
        }
        LimbIndex {
            constant: self.constant * factor,
            terms: self
                .terms
                .iter()
                .map(|(symbol, coefficient)| (symbol.clone(), coefficient * factor))
                .collect(),
        }
    }

    /// The index is exactly this symbol (coefficient one, no constant).
    pub fn is_symbol(&self, name: &str) -> bool {
        self.constant == 0
            && self.terms.len() == 1
            && self.terms.get(&name.to_ascii_lowercase()).copied() == Some(1)
    }

    /// The coefficient on `name` (zero when absent).
    pub fn coefficient(&self, name: &str) -> i64 {
        self.terms
            .get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or(0)
    }

    pub fn render(&self) -> String {
        let mut parts = Vec::new();
        if self.constant != 0 {
            parts.push(self.constant.to_string());
        }
        for (symbol, coefficient) in &self.terms {
            let rendered = match *coefficient {
                1 => symbol.clone(),
                -1 => format!("-{symbol}"),
                c => format!("{c}*{symbol}"),
            };
            if parts.is_empty() {
                parts.push(rendered);
            } else if let Some(rest) = rendered.strip_prefix('-') {
                parts.push(format!("- {rest}"));
            } else {
                parts.push(format!("+ {rendered}"));
            }
        }
        if parts.is_empty() {
            "0".to_string()
        } else {
            parts.join(" ")
        }
    }
}

/// Why an outer composition cannot be formed.  Every refusal names the missing
/// decoded fact; none is a generic "unsupported".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OuterCompositionRefusal {
    /// The decoded slice has no loop containing the outer counter's update.
    NoOuterLoop { counter: String },
    /// The decoded slice has no loop containing the inner counter's update.
    NoInnerLoop { counter: String },
    /// The inner loop is not contained in the outer loop's CFG region.
    InnerNotNested { outer: String, inner: String },
    /// No store indexes the destination by the outer counter.
    NoIndexedStore { counter: String },
    /// The two inner operand indices do not have a constant sum.
    IndexSumNotConstant { detail: String },
    /// Their constant sum is not the destination index `counter + offset`.
    IndexSumDoesNotMatchOuter { sum: String, outer: String },
    /// The outer bound cannot be recovered from the decoded counter and CFG.
    UncertifiedBound { counter: String, reason: String },
    /// The inner summary does not describe the outer contract's inner loop.
    InnerSummaryMismatch { detail: String },
    /// The recorded inner summary certificate does not replay.
    InnerSummaryRefused { reason: String },
    /// The outer certificate does not carry the inner summary as a premise.
    InnerSummaryMissing,
    /// The outer certificate does not carry the outer transition as a premise.
    OuterTransitionMissing,
    /// The per-pass outer transition is not the carry recurrence this rule
    /// covers.
    OuterTransitionShape { detail: String },
    /// The positional weight is not the derived outer index.
    PositionalWeightNotDerived { detail: String },
    /// The positional weight is taken at `B^(counter + offset)` with an offset
    /// the shared renderer cannot express as a change of variable (it supports
    /// the bare counter `0` and the pre-increment `-1`).
    PositionalOffsetUnsupported { counter: String, offset: i64 },
    /// No accumulator or carried channel was recorded.
    ChannelsUnrecorded,
    /// The weighted telescope does not replay.
    WeightedShape { detail: String },
}

impl std::fmt::Display for OuterCompositionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OuterCompositionRefusal::NoOuterLoop { counter } => write!(
                f,
                "the decoded slice has no CFG loop containing the update of outer counter {counter}"
            ),
            OuterCompositionRefusal::NoInnerLoop { counter } => write!(
                f,
                "the decoded slice has no CFG loop containing the update of inner counter {counter}"
            ),
            OuterCompositionRefusal::InnerNotNested { outer, inner } => write!(
                f,
                "the {inner} loop is not contained in the {outer} loop's CFG region"
            ),
            OuterCompositionRefusal::NoIndexedStore { counter } => write!(
                f,
                "no destination store is indexed by the outer counter {counter}; the positional weight is not derived"
            ),
            OuterCompositionRefusal::IndexSumNotConstant { detail } => write!(
                f,
                "the two inner operand indices do not have a constant sum: {detail}"
            ),
            OuterCompositionRefusal::IndexSumDoesNotMatchOuter { sum, outer } => write!(
                f,
                "the inner operand indices sum to `{sum}`, not the destination index `{outer}`, so the weight is not B^(i+j)"
            ),
            OuterCompositionRefusal::UncertifiedBound { counter, reason } => write!(
                f,
                "the bound of counter {counter} is not certified from the decoded CFG: {reason}"
            ),
            OuterCompositionRefusal::InnerSummaryMismatch { detail } => {
                write!(f, "the inner summary does not match the contract: {detail}")
            }
            OuterCompositionRefusal::InnerSummaryRefused { reason } => {
                write!(f, "the inner summary certificate does not replay: {reason}")
            }
            OuterCompositionRefusal::InnerSummaryMissing => write!(
                f,
                "the outer certificate has no inner-summary premise"
            ),
            OuterCompositionRefusal::OuterTransitionMissing => write!(
                f,
                "the outer certificate has no outer-transition premise"
            ),
            OuterCompositionRefusal::OuterTransitionShape { detail } => {
                write!(f, "the per-pass outer transition is not covered: {detail}")
            }
            OuterCompositionRefusal::PositionalWeightNotDerived { detail } => {
                write!(f, "the positional weight is not the derived outer index: {detail}")
            }
            OuterCompositionRefusal::PositionalOffsetUnsupported { counter, offset } => {
                let shift = if *offset >= 0 {
                    format!("{counter} + {offset}")
                } else {
                    format!("{counter} - {}", -offset)
                };
                write!(
                    f,
                    "the positional weight is taken at B^({shift}); the renderer cannot express this positional offset safely"
                )
            }
            OuterCompositionRefusal::ChannelsUnrecorded => write!(
                f,
                "the outer certificate records no accumulator or carried channel"
            ),
            OuterCompositionRefusal::WeightedShape { detail } => {
                write!(f, "the weighted telescope does not replay: {detail}")
            }
        }
    }
}

/// A memory operand decoded from a load or store: `[base]`, `[base, index]` or
/// `[base, index, lsl #3]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MemoryOperand {
    base: String,
    index: Option<String>,
    scaled: bool,
}

fn parse_memory_operand(text: &str) -> Option<MemoryOperand> {
    let inner = text.trim().strip_prefix('[')?.strip_suffix(']')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    let base = parts.first()?.to_ascii_lowercase();
    if base.is_empty() {
        return None;
    }
    let (index, scaled) = match parts.get(1) {
        Some(candidate) if !candidate.starts_with('#') && !candidate.is_empty() => (
            Some(candidate.to_ascii_lowercase()),
            parts
                .iter()
                .skip(2)
                .any(|part| part.trim_start().starts_with("lsl")),
        ),
        _ => (None, false),
    };
    Some(MemoryOperand {
        base,
        index,
        scaled,
    })
}

/// A parsed x86-64 (Intel syntax) memory operand: `[base]`,
/// `[base + index*scale]`, `[base + disp]` or `[base + index*scale + disp]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct X86Memory {
    base: String,
    /// `(index register, scale bytes)` when the operand is indexed.
    index: Option<(String, usize)>,
    /// The numeric displacement in bytes (zero when absent).
    displacement: i64,
}

/// Split an additive x86 address expression into `(sign, term)` pairs.
///
/// The expression is a sequence of terms joined by `+`/`-`; a leading sign is
/// allowed.  An empty term between two operators (or a trailing operator) is
/// rejected, so the parser never silently repairs a malformed operand.
pub(crate) fn split_x86_terms(inner: &str) -> Option<Vec<(i32, String)>> {
    let mut terms: Vec<(i32, String)> = Vec::new();
    let mut sign: i32 = 1;
    let mut current = String::new();
    let mut pushed = false;
    for c in inner.chars() {
        if c == '+' || c == '-' {
            let term = current.trim();
            if term.is_empty() {
                if pushed {
                    return None;
                }
            } else {
                terms.push((sign, term.to_string()));
                pushed = true;
            }
            current.clear();
            sign = if c == '-' { -1 } else { 1 };
        } else {
            current.push(c);
        }
    }
    let term = current.trim();
    if term.is_empty() {
        if pushed {
            return None;
        }
    } else {
        terms.push((sign, term.to_string()));
    }
    Some(terms)
}

/// Parse the inside of an x86 memory operand (the text between the brackets).
///
/// The base is the one bare general register; the index is the one
/// `register*scale` (either factor order) whose scale is a positive integer.
/// Numeric terms are folded into the displacement.  Anything else — two bases,
/// two indices, a negative base or index, a comma, or an ARM `lsl` shift — is
/// rejected.
fn parse_x86_memory_core(inner: &str) -> Option<X86Memory> {
    let inner = inner.trim();
    if inner.is_empty() || inner.contains(',') || inner.contains("lsl") {
        return None;
    }
    let mut base: Option<String> = None;
    let mut index: Option<(String, usize)> = None;
    let mut displacement: i64 = 0;
    for (sign, term) in split_x86_terms(inner)? {
        if let Some((left, right)) = term.split_once('*') {
            if left.contains('*') || right.contains('*') || sign < 0 || index.is_some() {
                return None;
            }
            let (register, scale_text) =
                if derive::is_general_register(left) && x86_immediate(right).is_some() {
                    (left, right)
                } else if derive::is_general_register(right) && x86_immediate(left).is_some() {
                    (right, left)
                } else {
                    return None;
                };
            let scale = x86_immediate(scale_text)?;
            index = Some((register.to_ascii_lowercase(), scale));
        } else if derive::is_general_register(&term) {
            if sign < 0 || base.is_some() {
                return None;
            }
            base = Some(term.to_ascii_lowercase());
        } else {
            let value = x86_immediate(&term)? as i64;
            displacement += sign as i64 * value;
        }
    }
    Some(X86Memory {
        base: base?,
        index,
        displacement,
    })
}

/// Parse a load/store memory operand the disassembler emits, `qword ptr [...]`.
///
/// Returns `(base, Some((index, scale bytes)))` for an indexed operand or
/// `(base, None)` for a base-only operand.  A numeric displacement is accepted
/// but ignored: it does not name a limb index.  ARM forms (`[x1, x9, lsl #3]`)
/// and anything without the `qword ptr` prefix are rejected.
fn parse_x86_memory_operand(text: &str) -> Option<(String, Option<(String, usize)>)> {
    let lower = text.trim().to_ascii_lowercase();
    let body = lower.strip_prefix("qword ptr")?.trim();
    let inner = body.strip_prefix('[')?.strip_suffix(']')?;
    let memory = parse_x86_memory_core(inner)?;
    Some((memory.base, memory.index))
}

/// Parse an x86 `lea` address expression, which carries no `qword ptr` prefix.
fn parse_x86_lea_operand(text: &str) -> Option<X86Memory> {
    let lower = text.trim().to_ascii_lowercase();
    let body = lower.strip_prefix("qword ptr").unwrap_or(&lower).trim();
    let inner = body.strip_prefix('[')?.strip_suffix(']')?;
    parse_x86_memory_core(inner)
}

pub(crate) type X86MemoryParts = (String, Option<(String, usize)>, i64);

/// Parse a decoded `qword ptr [...]` load operand into its base, optional
/// `(index, scale)` and byte displacement.  Shared with the operand-pointer
/// derivation in `positional.rs`, which needs the displacement the pointer
/// index relation ignores.
pub(crate) fn parse_x86_memory_full(text: &str) -> Option<X86MemoryParts> {
    let lower = text.trim().to_ascii_lowercase();
    let body = lower.strip_prefix("qword ptr")?.trim();
    let inner = body.strip_prefix('[')?.strip_suffix(']')?;
    let memory = parse_x86_memory_core(inner)?;
    Some((memory.base, memory.index, memory.displacement))
}

/// Parse a decoded `lea` address expression into its base, optional
/// `(index, scale)` and byte displacement.
pub(crate) fn parse_x86_lea_full(text: &str) -> Option<X86MemoryParts> {
    let lower = text.trim().to_ascii_lowercase();
    let body = lower.strip_prefix("qword ptr").unwrap_or(&lower).trim();
    let inner = body.strip_prefix('[')?.strip_suffix(']')?;
    let memory = parse_x86_memory_core(inner)?;
    Some((memory.base, memory.index, memory.displacement))
}

/// The limb stride of the pointer induction `add <base>, <imm>` for `base`,
/// searching the steps that follow the load in the inner body.  The immediate
/// must be a positive multiple of the 8-byte limb; the stride is `imm / 8`.
fn x86_post_increment_stride(body: &[Step], base: &str) -> Option<usize> {
    body.iter().find_map(|step| {
        if step.mnemonic != "add" {
            return None;
        }
        let register = step.operands.first()?.trim();
        if !register.eq_ignore_ascii_case(base) {
            return None;
        }
        let immediate = x86_immediate(step.operands.get(1)?)?;
        (immediate > 0 && immediate % 8 == 0).then_some(immediate / 8)
    })
}

fn register_token(operand: &str) -> Option<String> {
    let token = operand.trim().to_ascii_lowercase();
    if derive::is_general_register(&token) {
        Some(token)
    } else {
        None
    }
}

fn loop_of_counter<'a>(
    graph: &'a cfg::Cfg,
    steps: &[Step],
    arch: &str,
    counter: &str,
) -> Option<&'a cfg::Loop> {
    let update = steps.iter().position(|step| {
        classify_counter_update(step, arch)
            .map(|(register, _, _)| register.eq_ignore_ascii_case(counter))
            .unwrap_or(false)
    })?;
    let block = graph.block_of_step(update);
    // A counter update can lie in several nested regions; the loop it belongs to
    // is the innermost (smallest body) that contains it.
    graph
        .loops
        .iter()
        .filter(|lp| lp.body.contains(&block))
        .min_by_key(|lp| lp.body.len())
}

/// The decoded loops whose region contains an update of `counter`, ordered by
/// body size (smallest first).
///
/// Unlike [`loop_of_counter`], which commits to the first update it finds, this
/// keeps every enclosing loop: an update can sit on several nested cycles, and
/// one register can carry two counters with disjoint live ranges (a schedule
/// that selects the outer trip count into the inner counter's register).
fn loops_containing_counter_update<'a>(
    graph: &'a cfg::Cfg,
    steps: &[Step],
    arch: &str,
    counter: &str,
) -> Vec<&'a cfg::Loop> {
    let mut update_blocks: BTreeSet<usize> = BTreeSet::new();
    for (index, step) in steps.iter().enumerate() {
        if classify_counter_update(step, arch)
            .map(|(register, _, _)| register.eq_ignore_ascii_case(counter))
            .unwrap_or(false)
        {
            update_blocks.insert(graph.block_of_step(index));
        }
    }
    let mut loops: Vec<&cfg::Loop> = graph
        .loops
        .iter()
        .filter(|lp| update_blocks.iter().any(|block| lp.body.contains(block)))
        .collect();
    loops.sort_by_key(|lp| lp.body.len());
    loops
}

/// The best nested `(outer, inner)` loop pair carrying updates of the two
/// counters.
///
/// A counter update can lie on several nested cycles, and the two counters may
/// even name the same register (see [`loops_containing_counter_update`]).  The
/// pair must have a strictly smaller inner region inside the outer region and
/// distinct headers; a pair that merely shares a header is never accepted.  The
/// smallest containing outer loop is preferred, and within it the largest
/// strictly nested inner loop.  When no such pair exists, the same named
/// refusals as before are returned.
fn nested_loops_for_counters<'a>(
    graph: &'a cfg::Cfg,
    steps: &[Step],
    arch: &str,
    outer_counter: &str,
    inner_counter: &str,
) -> Result<(&'a cfg::Loop, &'a cfg::Loop), OuterCompositionRefusal> {
    let outer_loops = loops_containing_counter_update(graph, steps, arch, outer_counter);
    if outer_loops.is_empty() {
        return Err(OuterCompositionRefusal::NoOuterLoop {
            counter: outer_counter.to_ascii_lowercase(),
        });
    }
    let inner_loops = loops_containing_counter_update(graph, steps, arch, inner_counter);
    if inner_loops.is_empty() {
        return Err(OuterCompositionRefusal::NoInnerLoop {
            counter: inner_counter.to_ascii_lowercase(),
        });
    }
    for outer in &outer_loops {
        // `loops_containing_counter_update` sorts ascending; walk it backwards so
        // the largest strictly nested inner loop is selected first.
        for inner in inner_loops.iter().rev() {
            if inner.header != outer.header
                && inner.body != outer.body
                && inner.body.is_subset(&outer.body)
            {
                return Ok((outer, inner));
            }
        }
    }
    Err(OuterCompositionRefusal::InnerNotNested {
        outer: outer_counter.to_ascii_lowercase(),
        inner: inner_counter.to_ascii_lowercase(),
    })
}

/// The outer loop's own induction register: the unit-stride counter update whose
/// block lies in the outer region but not in the inner region.
///
/// The caller's `outer_counter` label can be a register a schedule reused for
/// both loops (it then appears in the inner region too).  The outer loop's own
/// induction is the unit update that only the outer region advances.  When that
/// is unique it is the outer counter; when it is absent or ambiguous (`None`)
/// the caller's label is kept.
fn outer_induction_counter(
    graph: &cfg::Cfg,
    steps: &[Step],
    arch: &str,
    outer: &cfg::Loop,
    inner: &cfg::Loop,
) -> Option<String> {
    let mut found: Option<String> = None;
    for (index, step) in steps.iter().enumerate() {
        let Some((register, _, unit_stride)) = classify_counter_update(step, arch) else {
            continue;
        };
        if !unit_stride {
            continue;
        }
        let block = graph.block_of_step(index);
        // The outer region minus the inner region: the outer loop's own body.
        if !outer.body.contains(&block) || inner.body.contains(&block) {
            continue;
        }
        if found.is_some() {
            // More than one unit update in the outer-only region: ambiguous.
            return None;
        }
        found = Some(register.to_ascii_lowercase());
    }
    found
}

/// The x86 base-only read-modify-write destination write (role X, XCII.253).
///
/// The ARM close selects a `str` whose memory operand is `[base, counter,
/// lsl #3]`.  The x86 `bignum_madd` has no such store: it accumulates into a
/// **base-only** destination with `add qword ptr [base], value`, carries the
/// destination position in a separate pointer induction `add base, 0x8`
/// executed after the write, and advances the outer counter before it with
/// `inc counter`.  This descriptor records that decoded shape so a later close
/// can consume it; every field is decoded from the step stream, never from a
/// task id, a routine name, or a hard-coded register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X86RmwFootprint {
    /// Destination base register of the base-only memory operand (`rsi`).
    pub base: String,
    /// The register added into memory (`r13`), the low accumulator word.
    pub value_register: String,
    /// Byte stride decoded from the pointer induction `add base, 0x8` (`8`).
    pub stride_bytes: usize,
    /// The outer counter advanced by `inc counter` before the write (`r10`).
    pub counter: String,
    /// Decoded step index of the pointer induction `add base, 0x8`.
    pub induction_step: usize,
    /// Decoded step index of the counter induction `inc counter`.
    pub counter_step: usize,
}

/// Decode the x86 pointer-stride RMW destination role from the decoded steps.
///
/// Structural, fail-closed selection: the slice must contain exactly one
/// base-only read-modify-write `add qword ptr [base], reg`, exactly one pointer
/// induction `add base, 0x8` on that same base after the write, exactly one
/// `inc counter` on `outer_counter` before the write, and no other memory
/// write.  Any other shape returns `None`.
pub fn decode_x86_rmw_footprint(steps: &[Step], outer_counter: &str) -> Option<X86RmwFootprint> {
    // 1. Exactly one base-only RMW `add qword ptr [base], reg`.
    let mut rmws = steps.iter().filter_map(|step| {
        if !step.mnemonic.eq_ignore_ascii_case("add") {
            return None;
        }
        let base = base_only_x86_memory(step.operands.first()?)?;
        let value = step.operands.get(1)?;
        derive::is_general_register(value).then(|| (step, base, value.trim().to_string()))
    });
    let (rmw, base, value_register) = rmws.next()?;
    if rmws.next().is_some() {
        return None;
    }

    // 2. Exactly one pointer induction `add base, 0x8` on the same base, after
    //    the RMW.
    let mut inductions = steps.iter().filter_map(|step| {
        if !step.mnemonic.eq_ignore_ascii_case("add") || step.index <= rmw.index {
            return None;
        }
        let register = step.operands.first()?.trim();
        if !register.eq_ignore_ascii_case(&base) {
            return None;
        }
        let stride = x86_immediate(step.operands.get(1)?)?;
        (stride > 0).then_some((step, stride))
    });
    let (induction, stride_bytes) = inductions.next()?;
    if inductions.next().is_some() {
        return None;
    }

    // 3. Exactly one `inc counter` on the outer counter, before the RMW.
    let mut counter_updates = steps.iter().filter_map(|step| {
        if !step.mnemonic.eq_ignore_ascii_case("inc") || step.index >= rmw.index {
            return None;
        }
        let register = step.operands.first()?.trim();
        register
            .eq_ignore_ascii_case(outer_counter)
            .then(|| (step, register.to_ascii_lowercase()))
    });
    let (counter_step, counter) = counter_updates.next()?;
    if counter_updates.next().is_some() {
        return None;
    }

    // 4. No other memory write in the routine.
    for step in steps {
        if step.index != rmw.index && x86_writes_memory(step) {
            return None;
        }
    }

    Some(X86RmwFootprint {
        base,
        value_register,
        stride_bytes,
        counter,
        induction_step: induction.index,
        counter_step: counter_step.index,
    })
}

/// The canonical full-width lower-case name of a register operand, when the
/// operand is one.  A thin wrapper over [`derive::canonical_register`] that
/// keeps the 32/16/8-bit aliases (`r9d`, `rax`, ...) collapsed to one name.
fn canon_reg(token: &str) -> Option<String> {
    derive::canonical_register(token).map(|(register, _)| register)
}

/// The canonical name of a **whole 64-bit** register operand (`None` for a
/// partial-width alias such as `eax`, `r9d`, `ax`, `al`, or for a
/// non-register).  A limb load, store or `mul` operand names a whole word; the
/// decoder refuses a partial register where a 64-bit limb is required.
fn canon_limb_reg(token: &str) -> Option<String> {
    derive::canonical_register(token)
        .and_then(|(register, width)| (width == 64).then_some(register))
}

/// Whether `step` writes the canonical register `register`.
///
/// Uses the typed effect model ([`derive::written_registers`]).  An unmodelled
/// mnemonic is treated as a write (fail closed): the decoder must never admit a
/// stream whose clobber set it cannot account for.
pub(super) fn step_writes_register(step: &Step, arch: &str, register: &str) -> bool {
    match derive::written_registers(step, arch) {
        Ok(registers) => registers.iter().any(|written| written == register),
        Err(_) => true,
    }
}

/// Whether `step` writes architectural flags.
fn step_writes_flags(step: &Step, arch: &str) -> bool {
    derive::instruction_effects(step, arch)
        .map(|effects| effects.writes_flags)
        .unwrap_or(true)
}

/// The byte width of one 64-bit limb.
const X86_LIMB_BYTES: usize = 8;

/// The upper-case HOL spelling of a canonical lower-case register name.
fn hol_reg_name(register: &str) -> String {
    register.to_ascii_uppercase()
}

/// Whether `mnemonic` is the x86 unsigned-below conditional branch (`jb` and
/// its aliases `jc`, `jnae`).
///
/// An up-counted `cmp <counter>, <bound>; jb` loop continues exactly while
/// `counter < bound`.  `jbe`/`jne`/`jle` and the rest name a different
/// comparison (an off-by-one bound or a different condition), so the decoder
/// accepts only this family.
fn is_unsigned_below_branch(mnemonic: &str) -> bool {
    matches!(mnemonic, "jb" | "jc" | "jnae")
}

/// Parse the leading hex address of a decoded branch operand (`11 <label>`)
/// into its numeric target.
fn branch_target(token: &str) -> Option<i64> {
    let head = token.split_whitespace().next()?;
    let body = head.trim_start_matches("0x");
    i64::from_str_radix(body, 16).ok()
}

/// Whether `mnemonic` is the x86 unsigned-not-below conditional branch (`jae`
/// and its aliases `jnb`, `jnc`).
///
/// A guarded unrolled body exits early when the up-counted counter has reached
/// the bound: `cmp <counter>, <bound>; jae <shared test>`.  The family is the
/// exact complement of [`is_unsigned_below_branch`] and is the only guard form
/// the decoder accepts between copies.
fn is_unsigned_not_below_branch(mnemonic: &str) -> bool {
    matches!(mnemonic, "jae" | "jnb" | "jnc")
}

/// An indexed x86 limb load `mov <acc>, qword ptr [<base> + <index>*<scale>]`
/// with whole 64-bit registers.  Returns the canonical lower-case accumulator,
/// base and index and the byte scale.  The scale is returned unfiltered so the
/// caller can report a wrong stride precisely rather than silently dropping the
/// load from the copy anchors.
fn x86_indexed_limb_load(step: &Step) -> Option<(String, String, String, usize)> {
    if step.mnemonic != "mov" {
        return None;
    }
    let accumulator = canon_limb_reg(step.operands.first()?)?;
    let (base, index) = parse_x86_memory_operand(step.operands.get(1)?)?;
    let (index, scale) = index?;
    let base = canon_limb_reg(&base)?;
    let index = canon_limb_reg(&index)?;
    Some((accumulator, base, index, scale))
}

/// One decoded unrolled x86 loop body: `k` copies of the per-limb step, with an
/// optional guard between copies (`cmp <counter>, <bound>; jae <shared test>`).
struct X86Unroll {
    /// Positions of each copy's limb load, in execution order.
    copies: Vec<usize>,
    /// Number of arithmetic steps in one copy (load through the trailing `inc`).
    step_len: usize,
}

/// Split the loop body `[head, test)` into `k` copies of one limb step.
///
/// A copy is the contiguous arithmetic block `load, mul, add, store, adc,
/// mov carry, inc`.  Between two copies a guarded unroll may place exactly one
/// two-step guard `cmp <counter>, <bound>; jae <shared test>`; a clean unroll
/// places nothing.  Any other gap, a truncated block, or a copy whose
/// instruction signature differs from copy 0 is refused with the offending copy
/// and relative step named.
fn split_x86_unroll(steps: &[Step], head: usize, test: usize) -> Result<X86Unroll, String> {
    let copies: Vec<usize> = (head..test)
        .filter(|&i| x86_indexed_limb_load(&steps[i]).is_some())
        .collect();
    if copies.is_empty() {
        return Err("the loop body has no indexed limb load".to_string());
    }
    let k = copies.len();
    let last = *copies.last().expect("non-empty");
    let step_len = test - last;
    if step_len == 0 {
        return Err("the last unrolled copy has no steps before the shared loop test".to_string());
    }

    let first = copies[0];
    for (i, &copy) in copies.iter().enumerate() {
        if copy + step_len > test {
            return Err(format!(
                "unrolled copy {i} is truncated: {} steps before the shared loop test, but one copy needs {step_len}",
                test - copy
            ));
        }
        for r in 0..step_len {
            let reference = &steps[first + r];
            let candidate = &steps[copy + r];
            if reference.mnemonic != candidate.mnemonic || reference.operands != candidate.operands
            {
                return Err(format!(
                    "unrolled copy {i} differs from copy 0 at relative step {r} (`{} {:?}` vs `{} {:?}`); the body is not a clean repetition",
                    candidate.mnemonic,
                    candidate.operands,
                    reference.mnemonic,
                    reference.operands
                ));
            }
        }
        if i + 1 < k {
            let next = copies[i + 1];
            let gap_start = copy + step_len;
            if next < gap_start {
                return Err(format!(
                    "unrolled copy {} overlaps copy {i}; partial or misaligned copy",
                    i + 1
                ));
            }
            let gap = next - gap_start;
            match gap {
                0 => {}
                2 => {
                    let cmp_step = &steps[gap_start];
                    let guard_branch = &steps[gap_start + 1];
                    if cmp_step.mnemonic != "cmp" || cmp_step.operands != steps[test].operands {
                        return Err(format!(
                            "the guard after unrolled copy {i} is not `cmp` with the shared test's operands"
                        ));
                    }
                    if !is_unsigned_not_below_branch(&guard_branch.mnemonic) {
                        return Err(format!(
                            "the guard after unrolled copy {i} is `{}`, not the unsigned-not-below exit branch",
                            guard_branch.mnemonic
                        ));
                    }
                    let target = guard_branch
                        .operands
                        .first()
                        .and_then(|operand| branch_target(operand))
                        .ok_or_else(|| {
                            format!("the guard after unrolled copy {i} has no branch target")
                        })?;
                    if target != steps[test].address
                        && target != steps[test].address + crate::tools::disasm::X86_TRIM_BYTES
                    {
                        return Err(format!(
                            "the guard after unrolled copy {i} does not target the shared loop test"
                        ));
                    }
                }
                other => {
                    return Err(format!(
                        "unrolled copy {} starts {other} steps after copy {i}; expected {step_len} (clean) or {} (guarded) — partial or misaligned copy",
                        i + 1,
                        step_len + 2
                    ));
                }
            }
        }
    }

    Ok(X86Unroll { copies, step_len })
}

/// The decoded plan of the x86 `bignum_muladd10` exposed analogue: a per-limb
/// multiply-by-small-constant plus addend with a high-digits carry return.
///
/// Every field is recovered from the decoded step stream, never from a task id
/// or a routine name: the counter from the `inc`/`cmp`/loop-back branch, the
/// base and stride from the indexed load and store, the multiplier from the
/// `mov <reg>, <imm>` that seeds the `mul`, the carry from the `add` that
/// consumes it, the addend from the pre-loop `mov <carry>, <addend>`, and the
/// return register from the post-loop `mov <result>, <carry>`.  A `mov`-only
/// body (no `mul`, `add`, `adc` or induction) decodes to `None`.
///
/// The body may be unrolled: `k` identical copies of the limb step with the
/// counter stepped once per copy.  A guarded partial unroll may place a
/// `cmp <counter>, <bound>; jae <shared test>` gap between copies so a short
/// tail executes fewer than `k` copies.  The shared invariant then advances the
/// limb index by `k` (`B^k`) per full iteration: [`Self::unroll_factor`],
/// [`Self::copy_offsets`] and [`Self::limb_stride`] expose that contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MulAddConstPlan {
    /// Loop counter advanced by `inc` and tested by `cmp` (HOL spelling, `R8`).
    pub counter: String,
    /// The bound the counter is compared against (HOL spelling, `RDI`).
    pub bound: String,
    /// Source/destination base of the indexed limb access (`RSI`).
    pub base: String,
    /// Byte stride of the limb index (`8`).
    pub stride: usize,
    /// The small constant multiplier (`10`), decoded from the seeding `mov`.
    pub multiplier: usize,
    /// The register holding the multiplier (`R9`).
    pub multiplier_register: String,
    /// The running carry register (`RCX`).
    pub carry: String,
    /// The low accumulator / stored limb register (`RAX`).
    pub accumulator: String,
    /// The high word register written by the carry-propagating `adc` (`RDX`).
    pub high: String,
    /// The register the final `mov <result>, <carry>` returns (`RAX`).
    pub result: String,
    /// The register the addend arrives in (`RDX`), copied into `carry` pre-loop.
    pub addend: String,
    /// Decoded step indices, for the receipt and cross-checks.
    pub load_step: usize,
    pub store_step: usize,
    pub mul_step: usize,
    pub inc_step: usize,
    pub test_step: usize,
    pub branch_step: usize,
    /// Number of identical copies of the per-limb step in one loop body (`k`).
    pub unroll_factor: usize,
    /// Per-copy step-index offsets from the loop head (`0`, `unit`, ...).
    pub copy_offsets: Vec<usize>,
    /// Decoded step index of each copy's limb load, in execution order.
    pub copy_load_steps: Vec<usize>,
    /// Decoded step index of each copy's indexed store, in execution order.
    pub copy_store_steps: Vec<usize>,
    /// The shared invariant advances the limb index by this many limbs per full
    /// iteration (`k = unroll_factor`), i.e. its positional weight is `B^k`.
    pub limb_stride: usize,
}

/// Decode the x86 `bignum_muladd10` limb loop from the decoded steps.
///
/// The slice must carry one indexed limb load and its matching store, one `mul`
/// seeded by an immediate `mov`, an `add` consuming the carry into the
/// accumulator, an `adc <high>, 0`, a `mov <carry>, <high>`, an `inc`/`cmp`
/// induction whose loop-back branch targets the load, a pre-loop `mov <carry>,
/// <addend>` and a post-loop `mov <result>, <carry>`.
///
/// The decode is hardened so it fails closed before a route is promoted: limb
/// accesses are whole 64-bit (`qword ptr`) with an exact one-limb stride; the
/// `mul` operand and both consumers are whole registers; the low/high consumers
/// read the x86 `mul` halves RDX:RAX; and the reaching definitions are checked
/// (the multiplier is written only by its pre-head seed, the counter only by its
/// pre-head initialisation and the per-copy `inc`, the pointer base is never
/// written, and neither the bound nor the carry is clobbered in the body).
/// Any deviation returns `None` (fail closed).
pub fn decode_muladd_const(steps: &[Step]) -> Option<MulAddConstPlan> {
    decode_muladd_const_detailed(steps).ok()
}

/// The detailed decoder behind [`decode_muladd_const`].  On refusal the error
/// names the offending step or copy, so a malformed unroll is reported rather
/// than silently collapsed to `None`.
pub fn decode_muladd_const_detailed(steps: &[Step]) -> Result<MulAddConstPlan, String> {
    // (0) Locate the loop-back branch and its head: the unsigned-below branch
    //     whose target is an indexed limb load, with a shared `cmp` before it.
    let mut found = None;
    for (branch, step) in steps.iter().enumerate() {
        if !is_unsigned_below_branch(&step.mnemonic) {
            continue;
        }
        let Some(target) = step
            .operands
            .first()
            .and_then(|operand| branch_target(operand))
        else {
            continue;
        };
        let head = steps[..branch].iter().position(|candidate| {
            x86_indexed_limb_load(candidate).is_some()
                && (candidate.address == target
                    || candidate.address + crate::tools::disasm::X86_TRIM_BYTES == target)
        });
        let Some(head) = head else {
            continue;
        };
        let test = (head..branch).rev().find(|&i| steps[i].mnemonic == "cmp");
        if let Some(test) = test {
            found = Some((head, test, branch));
            break;
        }
    }
    let (head, test, branch) = found.ok_or_else(|| {
        "no unsigned-below loop-back branch targets an indexed limb load".to_string()
    })?;

    // (1) Split the body into `k` identical copies (optional guards between).
    let unroll = split_x86_unroll(steps, head, test)?;
    let k = unroll.copies.len();
    let unit = &steps[head..head + unroll.step_len];

    // (a) The canonical copy starts with the indexed limb load and uses exactly
    //     one 8-byte limb stride.
    let (accumulator, base, counter, stride) =
        x86_indexed_limb_load(&unit[0]).ok_or_else(|| {
            "the first unrolled copy does not start with an indexed limb load".to_string()
        })?;
    if stride != X86_LIMB_BYTES {
        return Err(format!(
            "the indexed limb load stride {stride} is not one 8-byte limb"
        ));
    }

    // (b) Exactly one matching indexed store in the copy.
    let mut stores = unit.iter().enumerate().filter_map(|(position, step)| {
        if position == 0 || step.mnemonic != "mov" {
            return None;
        }
        let (store_base, store_index) = parse_x86_memory_operand(step.operands.first()?)?;
        let (store_index, store_scale) = store_index?;
        if store_base != base || store_index != counter || store_scale != stride {
            return None;
        }
        (canon_limb_reg(step.operands.get(1)?)? == accumulator).then_some(position)
    });
    let store_position = stores
        .next()
        .ok_or_else(|| "the unrolled copy has no matching indexed limb store".to_string())?;
    if stores.next().is_some() {
        return Err("the unrolled copy has more than one matching indexed limb store".to_string());
    }

    // (c) Exactly one `mul` after the load, with a single pre-loop immediate seed.
    let muls: Vec<usize> = (1..unit.len())
        .filter(|&position| unit[position].mnemonic == "mul")
        .collect();
    if muls.len() != 1 {
        return Err(format!(
            "the unrolled copy has {} `mul` steps; expected exactly one",
            muls.len()
        ));
    }
    let mul_position = muls[0];
    let multiplier_register = unit[mul_position]
        .operands
        .first()
        .and_then(|operand| canon_limb_reg(operand))
        .ok_or_else(|| "the copy `mul` operand is not a whole 64-bit register".to_string())?;
    let seed_writes: Vec<usize> = steps
        .iter()
        .enumerate()
        .filter(|(_, step)| step_writes_register(step, "x86", &multiplier_register))
        .map(|(position, _)| position)
        .collect();
    if seed_writes.len() != 1 {
        return Err(format!(
            "the multiplier register is written {} times; expected one pre-loop seed",
            seed_writes.len()
        ));
    }
    let seed_position = seed_writes[0];
    if seed_position >= head || steps[seed_position].mnemonic != "mov" {
        return Err(
            "the multiplier is not seeded by a single `mov` before the loop head".to_string(),
        );
    }
    let multiplier = steps[seed_position]
        .operands
        .get(1)
        .and_then(|operand| x86_immediate(operand))
        .ok_or_else(|| "the multiplier seed is not an immediate".to_string())?;

    // (d) Exactly one `add <acc>, <carry>` after the mul.
    let mut adds = (mul_position + 1..unit.len()).filter_map(|position| {
        let step = &unit[position];
        if step.mnemonic != "add" || canon_limb_reg(step.operands.first()?)? != accumulator {
            return None;
        }
        canon_limb_reg(step.operands.get(1)?).map(|carry| (position, carry))
    });
    let (add_position, carry) = adds
        .next()
        .ok_or_else(|| "the unrolled copy has no `add <accumulator>, <carry>`".to_string())?;
    if adds.next().is_some() {
        return Err("the unrolled copy has more than one `add <accumulator>, <carry>`".to_string());
    }

    // (e) Exactly one `adc <high>, 0` after the store.
    let mut adcs = (store_position + 1..unit.len()).filter_map(|position| {
        let step = &unit[position];
        if step.mnemonic != "adc" || x86_immediate(step.operands.get(1)?)? != 0 {
            return None;
        }
        canon_limb_reg(step.operands.first()?).map(|high| (position, high))
    });
    let (adc_position, high) = adcs
        .next()
        .ok_or_else(|| "the unrolled copy has no `adc <high>, 0`".to_string())?;
    if adcs.next().is_some() {
        return Err("the unrolled copy has more than one `adc <high>, 0`".to_string());
    }

    // (f) Exactly one `mov <carry>, <high>` after the adc.
    let mut updates = (adc_position + 1..unit.len()).filter_map(|position| {
        let step = &unit[position];
        if step.mnemonic != "mov" || canon_limb_reg(step.operands.first()?)? != carry {
            return None;
        }
        (canon_limb_reg(step.operands.get(1)?)? == high).then_some(position)
    });
    let update_position = updates
        .next()
        .ok_or_else(|| "the unrolled copy has no `mov <carry>, <high>`".to_string())?;
    if updates.next().is_some() {
        return Err("the unrolled copy has more than one `mov <carry>, <high>`".to_string());
    }

    // (f1) x86 `mul` semantics: RDX:RAX halves; no flag writer between the
    //      carry `add` and the folding `adc` in the copy.
    if accumulator != "rax" || high != "rdx" {
        return Err(format!(
            "the copy does not consume the x86 `mul` halves RDX:RAX (accumulator {accumulator}, high {high})"
        ));
    }
    if unit.iter().enumerate().any(|(position, step)| {
        position > add_position && position < adc_position && step_writes_flags(step, "x86")
    }) {
        return Err("a flag-writing step lies between the carry `add` and the `adc`".to_string());
    }

    // (g) Exactly one trailing `inc <counter>` in the copy, then the shared
    //     `cmp <counter>, <bound>` and the unsigned-below loop-back.
    let mut incs = (update_position + 1..unit.len()).filter(|&position| {
        let step = &unit[position];
        step.mnemonic == "inc"
            && step
                .operands
                .first()
                .and_then(|operand| canon_limb_reg(operand))
                .as_deref()
                == Some(counter.as_str())
    });
    let inc_position = incs
        .next()
        .ok_or_else(|| "the unrolled copy has no trailing `inc <counter>`".to_string())?;
    if incs.next().is_some() {
        return Err("the unrolled copy has more than one trailing `inc <counter>`".to_string());
    }
    let test_step = &steps[test];
    if test_step.mnemonic != "cmp" {
        return Err("the shared loop test is not a `cmp`".to_string());
    }
    if test_step
        .operands
        .first()
        .and_then(|operand| canon_limb_reg(operand))
        .as_deref()
        != Some(counter.as_str())
    {
        return Err("the shared loop test does not compare the decoded counter".to_string());
    }
    let bound = test_step
        .operands
        .get(1)
        .and_then(|operand| canon_limb_reg(operand))
        .ok_or_else(|| "the shared loop test bound is not a whole register".to_string())?;
    if bound == counter {
        return Err("the shared loop test compares the counter with itself".to_string());
    }
    if !is_unsigned_below_branch(&steps[branch].mnemonic) {
        return Err("the loop-back branch is not the unsigned-below family".to_string());
    }
    let target = steps[branch]
        .operands
        .first()
        .and_then(|operand| branch_target(operand))
        .ok_or_else(|| "the loop-back branch has no target".to_string())?;
    if target != steps[head].address
        && target != steps[head].address + crate::tools::disasm::X86_TRIM_BYTES
    {
        return Err("the loop-back branch does not target the first limb load".to_string());
    }

    // (h) The addend is the source of the single pre-loop `mov <carry>, <addend>`.
    let mut inits = (0..head).filter_map(|position| {
        let step = &steps[position];
        if step.mnemonic != "mov" || canon_limb_reg(step.operands.first()?)? != carry {
            return None;
        }
        canon_limb_reg(step.operands.get(1)?)
    });
    let addend = inits
        .next()
        .ok_or_else(|| "the carry has no pre-loop `mov <carry>, <addend>`".to_string())?;
    if inits.next().is_some() {
        return Err("the routine has more than one pre-loop `mov <carry>, <addend>`".to_string());
    }

    // (i) The return `mov <result>, <carry>` after the loop.
    let result = (branch + 1..steps.len())
        .find_map(|position| {
            let step = &steps[position];
            if step.mnemonic != "mov" {
                return None;
            }
            let destination = canon_limb_reg(step.operands.first()?)?;
            (canon_limb_reg(step.operands.get(1)?)? == carry).then_some(destination)
        })
        .ok_or_else(|| "the loop has no post-loop `mov <result>, <carry>`".to_string())?;

    // (j) Reaching definitions.  The base is never written; the counter has one
    //     pre-head initialisation and exactly one trailing `inc` per copy; the
    //     bound and carry are not clobbered except by the per-copy carry update.
    if steps
        .iter()
        .any(|step| step_writes_register(step, "x86", &base))
    {
        return Err("the decoded pointer base is written".to_string());
    }
    let pre_init = (0..head)
        .filter(|&position| step_writes_register(&steps[position], "x86", &counter))
        .count();
    if pre_init != 1 {
        return Err(format!(
            "the counter has {pre_init} pre-loop writes; expected exactly one"
        ));
    }
    let counter_writes: Vec<usize> = (head..=branch)
        .filter(|&position| step_writes_register(&steps[position], "x86", &counter))
        .collect();
    if counter_writes.len() != k {
        return Err(format!(
            "the loop has {} counter writes for {k} unrolled copies",
            counter_writes.len()
        ));
    }
    for (copy, &position) in counter_writes.iter().enumerate() {
        if position != unroll.copies[copy] + inc_position {
            return Err(format!(
                "unrolled copy {copy}'s counter write is not its trailing `inc`"
            ));
        }
    }
    let carry_updates: Vec<usize> = unroll
        .copies
        .iter()
        .map(|&copy| copy + update_position)
        .collect();
    for (position, step) in steps.iter().enumerate().take(branch + 1).skip(head) {
        if step_writes_register(step, "x86", &bound) {
            return Err("the loop bound is written inside the loop".to_string());
        }
        if step_writes_register(step, "x86", &carry) && !carry_updates.contains(&position) {
            return Err(
                "the carry is written inside the loop outside the per-copy update".to_string(),
            );
        }
    }

    // (k) The decoded roles name distinct registers.
    let roles = [
        &counter,
        &base,
        &accumulator,
        &multiplier_register,
        &carry,
        &high,
    ];
    for (position, first) in roles.iter().enumerate() {
        for second in roles.iter().skip(position + 1) {
            if first == second {
                return Err("two decoded roles name the same register".to_string());
            }
        }
    }

    let copy_offsets: Vec<usize> = unroll
        .copies
        .iter()
        .map(|&copy| steps[copy].index - steps[head].index)
        .collect();
    let copy_load_steps: Vec<usize> = unroll
        .copies
        .iter()
        .map(|&copy| steps[copy].index)
        .collect();
    let copy_store_steps: Vec<usize> = unroll
        .copies
        .iter()
        .map(|&copy| steps[copy + store_position].index)
        .collect();

    Ok(MulAddConstPlan {
        counter: hol_reg_name(&counter),
        bound: hol_reg_name(&bound),
        base: hol_reg_name(&base),
        stride,
        multiplier,
        multiplier_register: hol_reg_name(&multiplier_register),
        carry: hol_reg_name(&carry),
        accumulator: hol_reg_name(&accumulator),
        high: hol_reg_name(&high),
        result: hol_reg_name(&result),
        addend: hol_reg_name(&addend),
        load_step: steps[head].index,
        store_step: steps[unroll.copies[0] + store_position].index,
        mul_step: steps[unroll.copies[0] + mul_position].index,
        inc_step: steps[unroll.copies[0] + inc_position].index,
        test_step: steps[test].index,
        branch_step: steps[branch].index,
        unroll_factor: k,
        copy_offsets,
        copy_load_steps,
        copy_store_steps,
        limb_stride: k,
    })
}

/// XCII.321: the fail-closed answer-shape gate for the decoded `muladd_const`
/// plan.
///
/// [`decode_muladd_const`] already refuses a missing role (a body without the
/// indexed load/store, the seeded `mul`, the carry `add`/`adc`, the induction or
/// the loop-back branch).  The answer path additionally requires the routine to
/// write memory only at the decoded destination stores: an unexpected memory
/// write or a store outside the decoded copies returns `None`.  Only a plan that
/// satisfies both decodes and passes this footprint check is admitted.
pub fn decode_muladd_const_answer(steps: &[Step]) -> Option<MulAddConstPlan> {
    let plan = decode_muladd_const(steps)?;
    let writes: Vec<&Step> = steps
        .iter()
        .filter(|step| x86_writes_memory(step))
        .collect();
    if writes.len() != plan.unroll_factor {
        return None;
    }
    if !writes
        .iter()
        .all(|write| plan.copy_store_steps.contains(&write.index))
    {
        return None;
    }
    Some(plan)
}

/// The decoded plan of the ARM `bignum_montredc` exposed analogue: a Montgomery
/// reduction with a preamble copy/pad, a nested outer/inner loop whose inner body
/// consumes a shifted read-modify-write window, and a final conditional subtract
/// driven by a compare loop and a masked subtract loop.
///
/// Every field is recovered from the decoded step stream, never from a task id or
/// a routine name.  The inner Montgomery loop is the backward branch whose head is
/// an indexed limb load `[modulus, inner_counter, lsl #3]` and whose body carries a
/// `umulh` and a shifted indexed store `[dest, inner_counter - 1, lsl #3]`.  The
/// outer loop is the smallest backward-branch body that strictly contains the
/// inner loop; its tail branch is tested by the nearest preceding `cmp`.  The
/// multiplier is read from the `mul <d>, <z0>, <inverse>` whose first operand is
/// the destination's limb-zero load, and the top carry from the
/// `adc <carry>, xzr, xzr` inside the outer body.  A stream missing any role
/// returns `None` (fail closed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MontRedcPlan {
    /// The outer loop counter advanced by `add <c>, <c>, #1` (`X7`).
    pub outer_counter: String,
    /// The register the outer `cmp` compares against (`X5`).
    pub outer_bound: String,
    /// The inner loop counter indexing the modulus load (`X8`).
    pub inner_counter: String,
    /// The limb count subtracted from the inner counter at the test (`X0`).
    pub length: String,
    /// Destination array base of the shifted store (`X1`).
    pub dest_base: String,
    /// Source array base of the preamble copy (`X3`).
    pub source_base: String,
    /// Modulus array base of the inner indexed load (`X4`).
    pub modulus_base: String,
    /// The top carry accumulated across outer iterations (`X14`).
    pub carry: String,
    /// The Montgomery multiplier `d = z_0 * w` (`X9`).
    pub multiplier: String,
    /// The Montgomery inverse `w = -m_0^{-1}` (`X6`).
    pub inverse: String,
    /// The high product word `umulh` destination (`X10`).
    pub high: String,
    /// The limb accumulator written by the shifted store (`X11`).
    pub accumulator: String,
    /// Outer loop head (the branch target) and test (the `cmp`) addresses.
    pub outer_head: i64,
    pub outer_test: i64,
    /// Address of the outer top-word store.
    pub outer_store_address: i64,
    /// Inner loop head (the modulus load) and test (the count `sub`) addresses.
    pub inner_head: i64,
    pub inner_test: i64,
    /// Address of the shifted inner store.
    pub inner_store_address: i64,
    /// Copy-loop head/test addresses (preamble).
    pub copy_head: i64,
    pub copy_test: i64,
    /// Pad-loop head/test addresses (preamble).
    pub pad_head: i64,
    pub pad_test: i64,
    /// Corrective compare-loop head and its test address.
    pub corrective_head: i64,
    pub corrective_test: i64,
    /// Number of identical copies of the inner window in one loop body (`k`).
    pub unroll_factor: usize,
    /// Per-copy step-index offsets from the inner loop head (`0`, `unit`, ...).
    pub copy_offsets: Vec<usize>,
    /// Decoded step index of each copy's modulus load, in execution order.
    pub copy_load_steps: Vec<usize>,
    /// The shared inner invariant advances the limb index by this many limbs per
    /// full iteration (`k = unroll_factor`), i.e. its positional weight is `B^k`.
    pub limb_stride: usize,
}

/// A branch target address in an ARM step, if the step is a branch.  The target
/// is the first operand that parses as a bare hex address (register and `#imm`
/// operands are skipped; `cbz`/`cbnz` put the target second).
fn arm_branch_target(step: &Step) -> Option<i64> {
    let mnemonic = step.mnemonic.as_str();
    if !(mnemonic.starts_with('b') || mnemonic == "cbz" || mnemonic == "cbnz") {
        return None;
    }
    step.operands.iter().find_map(|operand| {
        let head = operand.split_whitespace().next()?;
        if head.starts_with('#') {
            return None;
        }
        let body = head.strip_prefix("0x")?;
        i64::from_str_radix(body, 16).ok()
    })
}

/// Parse an ARM indexed limb memory operand `[base, index, lsl #3]` into the
/// `(base, index)` register names in their upper-case HOL spelling.  A base-only
/// operand, a non-`lsl #3` shift, or any other form returns `None`.
fn arm_indexed_limb_operand(text: &str) -> Option<(String, String)> {
    let memory = parse_memory_operand(text)?;
    let index = memory.index?;
    if !memory.scaled {
        return None;
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if !compact.contains("lsl#3") {
        return None;
    }
    // A limb array is an array of whole 64-bit words.  A `w`-width base or
    // index (`[w1, w8, lsl #3]`) is not such an access and is refused.
    if derive::canonical_register(&memory.base)?.1 != 64
        || derive::canonical_register(&index)?.1 != 64
    {
        return None;
    }
    Some((hol_reg_name(&memory.base), hol_reg_name(&index)))
}

/// The address of the nearest `cmp` before `tail` that compares two registers,
/// together with the two register names.  This is the loop test an up-counted
/// ARM loop uses; a `sub`-based test is a different (counted) form.
fn nearest_register_cmp(steps: &[Step], head: usize, tail: usize) -> Option<(i64, String, String)> {
    (head..tail).rev().find_map(|i| {
        let step = &steps[i];
        if step.mnemonic != "cmp" || step.operands.len() != 2 {
            return None;
        }
        let lhs = canon_reg(&step.operands[0])?;
        let rhs = canon_reg(&step.operands[1])?;
        Some((step.address, hol_reg_name(&lhs), hol_reg_name(&rhs)))
    })
}

/// The shifted `j - 1` store inside an inner Montgomery loop: the `str <acc>,
/// [<dest>, <shift>, lsl #3]` whose index is the `sub <shift>, <inner_counter>,
/// #1` result.  Returns `(dest_base, accumulator, address)`.
fn mont_shifted_store(steps: &[Step], head: usize, tail: usize) -> Option<(String, String, i64)> {
    let body = &steps[head..=tail];
    let inner_counter = arm_indexed_limb_operand(steps[head].operands.get(1)?)?.1;
    let counter = inner_counter.to_ascii_lowercase();
    let shift = body.iter().find_map(|s| {
        if s.mnemonic != "sub" {
            return None;
        }
        let dest = canon_limb_reg(s.operands.first()?)?;
        let source = canon_limb_reg(s.operands.get(1)?)?;
        let immediate = parse_immediate(s.operands.get(2)?)?;
        // The index is `inner_counter - 1`.  The shift destination must not
        // alias the counter itself, or the `sub` would step the loop variable.
        (source == counter && immediate == 1 && dest != counter).then_some(hol_reg_name(&dest))
    })?;
    body.iter().find_map(|s| {
        if s.mnemonic != "str" {
            return None;
        }
        let (base, index) = arm_indexed_limb_operand(s.operands.get(1)?)?;
        if index != shift {
            return None;
        }
        let value = canon_limb_reg(s.operands.first()?)?;
        Some((base, hol_reg_name(&value), s.address))
    })
}

/// The decoded inner Montgomery loop, including its unroll factor.
struct MontInnerLoop {
    head: usize,
    tail: usize,
    modulus_base: String,
    inner_counter: String,
    dest_base: String,
    accumulator: String,
    length: String,
    unroll_factor: usize,
    copy_offsets: Vec<usize>,
    copy_load_steps: Vec<usize>,
}

/// The three-way result of testing a backward-branch body as the inner
/// Montgomery window.  `NotInner` means the body does not have the window's
/// leading indexed modulus load or its `umulh`; `Invalid` carries a precise
/// refusal reason for a body that does claim the shape but is malformed.
enum MontInnerLoopCheck {
    Match(MontInnerLoop),
    NotInner,
    Invalid(String),
}

/// Whether `step` is the copy-head modulus load `ldr <whole>, [<modulus_base>,
/// <inner_counter>, lsl #3]`.
fn mont_modulus_load(step: &Step, modulus_base: &str, inner_counter: &str) -> bool {
    if step.mnemonic != "ldr" {
        return false;
    }
    let Some(destination) = step.operands.first() else {
        return false;
    };
    if canon_limb_reg(destination).is_none() {
        return false;
    }
    let Some(operand) = step.operands.get(1) else {
        return false;
    };
    match arm_indexed_limb_operand(operand) {
        Some((base, index)) => base == modulus_base && index == inner_counter,
        None => false,
    }
}

/// Recognize an inner Montgomery loop `[head, tail]`:
/// an indexed modulus load at the head, a `umulh` and a shifted store in the
/// body, and a `sub <tmp>, <inner_counter>, <length>` test.
///
/// The body may be unrolled: `k` identical copies of the window, each ending in
/// `add <inner_counter>, <inner_counter>, #1`, with one shared count test after
/// the last copy.  A misaligned or disagreeing copy is refused with the copy
/// index and the offending relative step.
fn mont_inner_loop_detailed(steps: &[Step], head: usize, tail: usize) -> MontInnerLoopCheck {
    if steps[head].mnemonic != "ldr" {
        return MontInnerLoopCheck::NotInner;
    }
    let Some(destination) = steps[head].operands.first() else {
        return MontInnerLoopCheck::NotInner;
    };
    if canon_limb_reg(destination).is_none() {
        return MontInnerLoopCheck::NotInner;
    }
    let Some(operand) = steps[head].operands.get(1) else {
        return MontInnerLoopCheck::NotInner;
    };
    let Some((modulus_base, inner_counter)) = arm_indexed_limb_operand(operand) else {
        return MontInnerLoopCheck::NotInner;
    };
    let counter = inner_counter.to_ascii_lowercase();
    let body = &steps[head..=tail];
    if !body.iter().any(|step| step.mnemonic == "umulh") {
        return MontInnerLoopCheck::NotInner;
    }
    let Some((dest_base, accumulator, _address)) = mont_shifted_store(steps, head, tail) else {
        return MontInnerLoopCheck::NotInner;
    };
    // The counted test `sub <tmp>, <inner_counter>, <length>` and the tail
    // branch that loops while `<tmp> != 0`.  A different branch condition (or a
    // branch on a different register) changes the trip count and is refused.
    let Some((test_index, test_dest, length)) = (head..tail).rev().find_map(|i| {
        let s = &steps[i];
        if s.mnemonic != "sub" {
            return None;
        }
        let dest = canon_limb_reg(s.operands.first()?)?;
        let source = canon_limb_reg(s.operands.get(1)?)?;
        let length = canon_limb_reg(s.operands.get(2)?)?;
        (source == counter).then_some((i, dest, hol_reg_name(&length)))
    }) else {
        return MontInnerLoopCheck::NotInner;
    };
    let tail_step = &steps[tail];
    let tests_test_register = tail_step
        .operands
        .first()
        .and_then(|operand| canon_limb_reg(operand))
        .as_deref()
        == Some(test_dest.as_str());
    if !tests_test_register || !matches!(tail_step.mnemonic.as_str(), "cbnz" | "b.ne" | "b.nz") {
        return MontInnerLoopCheck::Invalid(
            "the inner loop-back does not test the `sub` result with a not-equal branch"
                .to_string(),
        );
    }

    // (unroll) Split `[head, test_index)` into identical copies.  Each copy is
    // anchored by its leading indexed modulus load; the gap between copies must
    // be empty, so a partial or misaligned copy is named rather than collapsed.
    let copies: Vec<usize> = (head..test_index)
        .filter(|&i| mont_modulus_load(&steps[i], &modulus_base, &inner_counter))
        .collect();
    if copies.is_empty() {
        return MontInnerLoopCheck::Invalid("the inner loop body has no modulus load".to_string());
    }
    let k = copies.len();
    let last = *copies.last().expect("non-empty");
    let unit_len = test_index - last;
    if unit_len == 0 {
        return MontInnerLoopCheck::Invalid(
            "the last inner window has no steps before the count test".to_string(),
        );
    }
    let first = copies[0];
    for (i, &copy) in copies.iter().enumerate() {
        if copy + unit_len > test_index {
            return MontInnerLoopCheck::Invalid(format!(
                "inner window {i} is truncated: {} steps before the count test, but one window needs {unit_len}",
                test_index - copy
            ));
        }
        for r in 0..unit_len {
            let reference = &steps[first + r];
            let candidate = &steps[copy + r];
            if reference.mnemonic != candidate.mnemonic || reference.operands != candidate.operands
            {
                return MontInnerLoopCheck::Invalid(format!(
                    "inner window {i} differs from window 0 at relative step {r} (`{} {:?}` vs `{} {:?}`); the body is not a clean repetition",
                    candidate.mnemonic,
                    candidate.operands,
                    reference.mnemonic,
                    reference.operands
                ));
            }
        }
        if i + 1 < k {
            let next = copies[i + 1];
            let gap_start = copy + unit_len;
            if next < gap_start {
                return MontInnerLoopCheck::Invalid(format!(
                    "inner window {} overlaps window {i}; partial or misaligned copy",
                    i + 1
                ));
            }
            let gap = next - gap_start;
            if gap != 0 {
                return MontInnerLoopCheck::Invalid(format!(
                    "inner window {} starts {gap} steps after window {i}; expected {unit_len} — partial or misaligned copy",
                    i + 1
                ));
            }
        }
    }
    // The window must end with the single counter increment.
    let increment = &steps[first + unit_len - 1];
    let increments = increment.mnemonic == "add"
        && increment
            .operands
            .first()
            .and_then(|operand| canon_limb_reg(operand))
            .as_deref()
            == Some(counter.as_str())
        && increment
            .operands
            .get(1)
            .and_then(|operand| canon_limb_reg(operand))
            .as_deref()
            == Some(counter.as_str())
        && increment.operands.get(2).and_then(|o| parse_immediate(o)) == Some(1);
    if !increments {
        return MontInnerLoopCheck::Invalid(
            "the inner window does not end with `add <counter>, <counter>, #1`".to_string(),
        );
    }
    let counter_steps: Vec<usize> = (head..test_index)
        .filter(|&i| step_writes_register(&steps[i], "arm", &counter))
        .collect();
    if counter_steps.len() != k {
        return MontInnerLoopCheck::Invalid(format!(
            "the inner body has {} counter writes for {k} unrolled windows",
            counter_steps.len()
        ));
    }
    for (i, &position) in counter_steps.iter().enumerate() {
        if position != copies[i] + unit_len - 1 {
            return MontInnerLoopCheck::Invalid(format!(
                "inner window {i}'s counter write is not its trailing `add`"
            ));
        }
    }
    // The loop variable is initialised before the head (a preamble write).
    if !steps[..head]
        .iter()
        .any(|s| step_writes_register(s, "arm", &counter))
    {
        return MontInnerLoopCheck::Invalid(
            "the inner counter has no pre-loop initialisation".to_string(),
        );
    }
    // The length bound is not clobbered inside the loop.
    let length_reg = length.to_ascii_lowercase();
    if (head..=tail).any(|i| step_writes_register(&steps[i], "arm", &length_reg)) {
        return MontInnerLoopCheck::Invalid(
            "the length bound is clobbered inside the inner loop".to_string(),
        );
    }
    let copy_offsets: Vec<usize> = copies
        .iter()
        .map(|&copy| steps[copy].index - steps[head].index)
        .collect();
    let copy_load_steps: Vec<usize> = copies.iter().map(|&copy| steps[copy].index).collect();
    MontInnerLoopCheck::Match(MontInnerLoop {
        head,
        tail,
        modulus_base,
        inner_counter,
        dest_base,
        accumulator,
        length,
        unroll_factor: k,
        copy_offsets,
        copy_load_steps,
    })
}

/// Decode the ARM `bignum_montredc` shape from the decoded steps.
///
/// Structural and fail closed: the stream must carry a nested pair of loops (the
/// inner Montgomery window and the outer reduction loop), the shifted `j - 1`
/// store, the Montgomery `mul`/`inverse`/`umulh` chain, the top carry `adc` and the
/// preamble copy that names the source array.  Any deviation returns `None`.
pub fn decode_montredc(steps: &[Step]) -> Option<MontRedcPlan> {
    decode_montredc_detailed(steps).ok()
}

/// The detailed decoder behind [`decode_montredc`].  A malformed unrolled inner
/// window is reported with its copy index and relative step rather than
/// collapsed to `None`.
pub fn decode_montredc_detailed(steps: &[Step]) -> Result<MontRedcPlan, String> {
    // (a) Every backward branch delimits a loop body `[head, tail]`.
    let mut loops: Vec<(usize, usize)> = Vec::new();
    for (idx, step) in steps.iter().enumerate() {
        let Some(target) = arm_branch_target(step) else {
            continue;
        };
        if target >= step.address {
            continue;
        }
        let Some(head) = steps.iter().position(|s| s.address == target) else {
            continue;
        };
        loops.push((head, idx));
    }
    if loops.len() < 4 {
        return Err(format!(
            "the stream has {} backward-branch loops; the Montgomery reduction needs at least four",
            loops.len()
        ));
    }

    // (b) The inner Montgomery loop.
    let mut inner: Option<MontInnerLoop> = None;
    let mut invalid: Option<String> = None;
    for &(head, tail) in &loops {
        match mont_inner_loop_detailed(steps, head, tail) {
            MontInnerLoopCheck::Match(found) => {
                inner = Some(found);
                break;
            }
            MontInnerLoopCheck::Invalid(reason) => {
                if invalid.is_none() {
                    invalid = Some(reason);
                }
            }
            MontInnerLoopCheck::NotInner => {}
        }
    }
    let inner = inner
        .ok_or_else(|| invalid.unwrap_or_else(|| "no inner Montgomery window loop".to_string()))?;
    let MontInnerLoop {
        head: in_head,
        tail: in_tail,
        modulus_base,
        inner_counter,
        dest_base,
        accumulator,
        length,
        unroll_factor,
        copy_offsets,
        copy_load_steps,
    } = inner;
    let inner_store_address = mont_shifted_store(steps, in_head, in_tail)
        .map(|(_, _, address)| address)
        .ok_or_else(|| "the inner loop has no shifted `j - 1` store".to_string())?;
    let inner_test = (in_head..in_tail)
        .rev()
        .find(|&i| matches!(steps[i].mnemonic.as_str(), "sub" | "subs" | "cmp"))
        .map(|i| steps[i].address)
        .ok_or_else(|| "the inner loop has no count test".to_string())?;

    // (c) The outer loop: the smallest loop body that strictly contains the inner.
    let (out_head, out_tail) = loops
        .iter()
        .copied()
        .filter(|&(h, t)| h < in_head && t > in_tail)
        .min_by_key(|&(h, t)| t - h)
        .ok_or_else(|| "no outer loop contains the inner Montgomery loop".to_string())?;
    let (outer_test, outer_counter, outer_bound) = nearest_register_cmp(steps, out_head, out_tail)
        .ok_or_else(|| "the outer loop has no register `cmp` test".to_string())?;
    let outer_head = steps[out_head].address;

    // (c1) Outer-loop semantics.  The bound is a distinct register and is not
    //      clobbered in the body; the counter is initialised before the head and
    //      stepped exactly once, by `add <counter>, <counter>, #1`, at the tail;
    //      the loop-back branch is the unsigned-below family.
    if outer_bound == outer_counter {
        return Err("the outer loop compares its counter with itself".to_string());
    }
    let outer_counter_reg = outer_counter.to_ascii_lowercase();
    let outer_bound_reg = outer_bound.to_ascii_lowercase();
    let outer_counter_steps: Vec<usize> = (out_head..=out_tail)
        .filter(|&i| step_writes_register(&steps[i], "arm", &outer_counter_reg))
        .collect();
    if outer_counter_steps.len() != 1 {
        return Err(format!(
            "the outer counter is written {} times in the body; expected one",
            outer_counter_steps.len()
        ));
    }
    let outer_step = &steps[outer_counter_steps[0]];
    let outer_increments = outer_step.mnemonic == "add"
        && outer_step
            .operands
            .first()
            .and_then(|operand| canon_limb_reg(operand))
            .as_deref()
            == Some(outer_counter_reg.as_str())
        && outer_step
            .operands
            .get(1)
            .and_then(|operand| canon_limb_reg(operand))
            .as_deref()
            == Some(outer_counter_reg.as_str())
        && outer_step.operands.get(2).and_then(|o| parse_immediate(o)) == Some(1);
    if !outer_increments {
        return Err(
            "the outer counter is not stepped by `add <counter>, <counter>, #1`".to_string(),
        );
    }
    if !steps[..out_head]
        .iter()
        .any(|s| step_writes_register(s, "arm", &outer_counter_reg))
    {
        return Err("the outer counter has no pre-loop initialisation".to_string());
    }
    if (out_head..=out_tail).any(|i| step_writes_register(&steps[i], "arm", &outer_bound_reg)) {
        return Err("the outer bound is clobbered inside the loop".to_string());
    }
    if !matches!(steps[out_tail].mnemonic.as_str(), "b.lo" | "b.cc") {
        return Err("the outer loop-back is not the unsigned-below family".to_string());
    }

    // (d) The top carry: `adc <carry>, xzr, xzr` in the outer body.
    let carry = (out_head..=out_tail)
        .find_map(|i| {
            let s = &steps[i];
            if s.mnemonic != "adc" || s.operands.len() != 3 {
                return None;
            }
            if s.operands[1].trim() != "xzr" || s.operands[2].trim() != "xzr" {
                return None;
            }
            canon_limb_reg(&s.operands[0]).map(|r| hol_reg_name(&r))
        })
        .ok_or_else(|| "the outer body has no `adc <carry>, xzr, xzr`".to_string())?;

    // (e) The multiplier `d = z_0 * w`: a base-only `ldr <z0>, [<dest>]` then
    //     `mul <d>, <z0>, <inverse>`.
    let z0 = (out_head..in_head)
        .find_map(|i| {
            let s = &steps[i];
            if s.mnemonic != "ldr" {
                return None;
            }
            let memory = parse_memory_operand(s.operands.get(1)?)?;
            if memory.index.is_some() || hol_reg_name(&memory.base) != dest_base {
                return None;
            }
            canon_limb_reg(s.operands.first()?)
        })
        .ok_or_else(|| "the outer body has no base-only `ldr <z0>, [<dest>]`".to_string())?;
    let (multiplier, inverse) = (out_head..=out_tail)
        .find_map(|i| {
            let s = &steps[i];
            if s.mnemonic != "mul" {
                return None;
            }
            let dest = canon_limb_reg(s.operands.first()?)?;
            let first = canon_limb_reg(s.operands.get(1)?)?;
            let second = canon_limb_reg(s.operands.get(2)?)?;
            (first == z0).then(|| (hol_reg_name(&dest), hol_reg_name(&second)))
        })
        .ok_or_else(|| "the outer body has no `mul <d>, <z0>, <inverse>`".to_string())?;

    // (f) The high product word `umulh <high>, <d>, <m_i>` in the inner body.
    let high = (in_head..=in_tail)
        .find_map(|i| {
            let s = &steps[i];
            if s.mnemonic != "umulh" {
                return None;
            }
            let dest = canon_limb_reg(s.operands.first()?)?;
            let first = canon_limb_reg(s.operands.get(1)?)?;
            (hol_reg_name(&first) == multiplier).then(|| hol_reg_name(&dest))
        })
        .ok_or_else(|| "the inner body has no `umulh <high>, <d>, <m_i>`".to_string())?;

    // (f1) The Montgomery inverse `w` is a precomputed constant: it has a
    //      reaching definition before the outer head and is not clobbered
    //      inside the outer body.  The per-pass multiplier `d` is produced
    //      exactly once.
    let inverse_reg = inverse.to_ascii_lowercase();
    if !steps[..out_head]
        .iter()
        .any(|s| step_writes_register(s, "arm", &inverse_reg))
    {
        return Err("the Montgomery inverse has no pre-loop definition".to_string());
    }
    if (out_head..=out_tail).any(|i| step_writes_register(&steps[i], "arm", &inverse_reg)) {
        return Err("the Montgomery inverse is clobbered inside the outer loop".to_string());
    }
    let multiplier_writes = (out_head..=out_tail)
        .filter(|&i| step_writes_register(&steps[i], "arm", &multiplier.to_ascii_lowercase()))
        .count();
    if multiplier_writes != 1 {
        return Err(format!(
            "the per-pass multiplier is written {multiplier_writes} times; expected one"
        ));
    }

    // (g) The outer top-word store `str <high>, [<dest>, <k-1>, lsl #3]`.
    let outer_store_address = (out_head..=out_tail)
        .find(|&i| {
            let s = &steps[i];
            if s.mnemonic != "str" || s.operands.len() != 2 {
                return false;
            }
            match (
                canon_limb_reg(&s.operands[0]),
                arm_indexed_limb_operand(&s.operands[1]),
            ) {
                (Some(value), Some((base, _))) => hol_reg_name(&value) == high && base == dest_base,
                _ => false,
            }
        })
        .map(|i| steps[i].address)
        .ok_or_else(|| "the outer body has no shifted top-word store".to_string())?;

    // (h) The source array from the preamble copy loop: `ldr <tmp>, [<src>, i, lsl #3]`
    //     and `str <tmp>, [<dest>, i, lsl #3]` sharing the index and value.
    let source_base = loops
        .iter()
        .find_map(|&(h, t)| {
            let head = &steps[h];
            if head.mnemonic != "ldr" {
                return None;
            }
            let (source, index) = arm_indexed_limb_operand(head.operands.get(1)?)?;
            if source == dest_base {
                return None;
            }
            let value = canon_reg(head.operands.first()?)?;
            let matched = (h..=t).any(|i| {
                let s = &steps[i];
                if s.mnemonic != "str" || s.operands.len() != 2 {
                    return false;
                }
                match (
                    canon_reg(&s.operands[0]),
                    arm_indexed_limb_operand(&s.operands[1]),
                ) {
                    (Some(stored), Some((base, stored_index))) => {
                        stored == value && base == dest_base && stored_index == index
                    }
                    _ => false,
                }
            });
            matched.then_some(source)
        })
        .ok_or_else(|| "the preamble has no copy loop naming the source array".to_string())?;

    // (h1) The three array roles name distinct registers.
    if dest_base == source_base || dest_base == modulus_base || source_base == modulus_base {
        return Err(
            "the destination, source and modulus arrays do not name distinct registers".to_string(),
        );
    }

    // (i) The preamble copy and pad loops (before the outer loop), and the
    //     corrective compare loop (after it).
    let (copy_head, copy_tail) = loops
        .iter()
        .copied()
        .filter(|&(h, t)| t < out_head && steps[h].mnemonic == "ldr")
        .max_by_key(|&(h, _)| h)
        .ok_or_else(|| "the preamble has no copy loop".to_string())?;
    let copy_test = nearest_register_cmp(steps, copy_head, copy_tail)
        .map(|(address, _, _)| address)
        .unwrap_or(steps[copy_tail].address);
    let (pad_head, pad_tail) = loops
        .iter()
        .copied()
        .filter(|&(h, t)| t < out_head && steps[h].mnemonic == "str")
        .max_by_key(|&(h, _)| h)
        .ok_or_else(|| "the preamble has no pad loop".to_string())?;
    let pad_test = nearest_register_cmp(steps, pad_head, pad_tail)
        .map(|(address, _, _)| address)
        .unwrap_or(steps[pad_tail].address);
    let (corr_head, corr_tail) = loops
        .iter()
        .copied()
        .filter(|&(h, t)| t > out_tail && steps[h..=t].iter().any(|s| s.mnemonic == "sbcs"))
        .min_by_key(|&(h, _)| h)
        .ok_or_else(|| "no corrective compare loop follows the outer loop".to_string())?;
    let corrective_head = steps[corr_head].address;
    let corrective_test = (corr_head..corr_tail)
        .rev()
        .find(|&i| matches!(steps[i].mnemonic.as_str(), "sub" | "cmp"))
        .map(|i| steps[i].address)
        .unwrap_or(steps[corr_tail].address);

    Ok(MontRedcPlan {
        outer_counter,
        outer_bound,
        inner_counter,
        length,
        dest_base,
        source_base,
        modulus_base,
        carry,
        multiplier,
        inverse,
        high,
        accumulator,
        outer_head,
        outer_test,
        outer_store_address,
        inner_head: steps[in_head].address,
        inner_test,
        inner_store_address,
        copy_head: steps[copy_head].address,
        copy_test,
        pad_head: steps[pad_head].address,
        pad_test,
        corrective_head,
        corrective_test,
        unroll_factor,
        copy_offsets,
        copy_load_steps,
        limb_stride: unroll_factor,
    })
}

/// Parse a **base-only** x86 memory operand `qword ptr [base]` into `base`.
/// A displacement, index, scale, comma or non-64-bit width is not the role-X
/// destination operand and returns `None`.
fn base_only_x86_memory(text: &str) -> Option<String> {
    let inner = text.trim().strip_prefix("qword ptr")?.trim();
    let inner = inner.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty()
        || inner.starts_with('#')
        || inner.contains('+')
        || inner.contains('-')
        || inner.contains('*')
        || inner.contains(',')
    {
        return None;
    }
    let base = inner.to_ascii_lowercase();
    derive::is_general_register(&base).then_some(base)
}

/// Parse an x86 immediate (`0x8`, `8`) into its value.
pub(crate) fn x86_immediate(text: &str) -> Option<usize> {
    let body = text.trim().strip_prefix('#').unwrap_or(text.trim());
    match body.strip_prefix("0x") {
        Some(hex) => usize::from_str_radix(hex, 16).ok(),
        None => body.parse::<usize>().ok(),
    }
}

/// Whether a decoded x86 step writes memory through its first operand.
///
/// In Intel syntax the destination is operand 0.  The compare/test forms and
/// the multiply/divide forms only *read* their memory operand.  An unknown
/// mnemonic with a memory first operand is treated as a write so the footprint
/// decoder fails closed.
fn x86_writes_memory(step: &Step) -> bool {
    let Some(first) = step.operands.first() else {
        return false;
    };
    if !first.contains('[') || !first.contains(']') {
        return false;
    }
    !matches!(
        step.mnemonic.as_str(),
        "cmp" | "test" | "mul" | "imul" | "div" | "idiv" | "lea" | "nop"
    )
}

/// The derived index relationship of the outer loop: the destination is indexed
/// by the outer counter, and the two inner operand indices sum to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterIndexRelation {
    /// The outer induction counter (`x9`).
    pub outer_counter: String,
    /// The inner induction counter (`x10`).
    pub inner_counter: String,
    /// The register that indexes the destination at the outer store (`x9`).
    pub dest_index: String,
    /// The destination array base register (`x1`).
    pub store_base: String,
    /// The first inner operand index, in limbs (`x12 - x10`).
    pub operand_left: LimbIndex,
    /// The second inner operand index, in limbs (`x9 - x12 + x10`).
    pub operand_right: LimbIndex,
    /// Their sum: the destination index `counter + positional_offset` (the
    /// diagonal `i + j = k + offset`).
    pub sum: LimbIndex,
    /// The positional exponent the weight is taken at, as the atomic outer
    /// counter (`x9`, i.e. `B^x9`).  The full weight is
    /// `B^(positional_exponent + positional_offset)`.
    pub positional_exponent: String,
    /// The integer offset of the destination limb and the diagonal relative to
    /// the outer counter.  `0` for the ARM indexed store, `-1` for the x86
    /// role-X pointer-stride RMW (the counter is incremented before the store
    /// and the pointer advances after it, so the written limb is `counter - 1`).
    pub positional_offset: i64,
    /// The number of CFG blocks in the outer and inner cycles.
    pub outer_region_blocks: usize,
    pub inner_region_blocks: usize,
}

impl OuterIndexRelation {
    /// Derive the relationship from the decoded addresses.  The outer store must
    /// index the destination by the outer counter; the two inner loads must read
    /// the operands whose indices sum to that counter.  No order is assumed.
    pub fn derive(
        steps: &[Step],
        arch: &str,
        outer_counter: &str,
        inner_counter: &str,
    ) -> Result<OuterIndexRelation, OuterCompositionRefusal> {
        let outer_counter = outer_counter.to_ascii_lowercase();
        let inner_counter = inner_counter.to_ascii_lowercase();
        let graph = cfg::build(steps, arch);
        // A counter update can lie on several nested cycles, and the schedule
        // may reuse one register for both counters.  Select the nested
        // (outer, inner) loop pair by CFG containment rather than the first
        // update the linear scan meets.
        let (outer_loop, inner_loop) =
            nested_loops_for_counters(&graph, steps, arch, &outer_counter, &inner_counter)?;
        // The caller's outer label may be a register a schedule reused for the
        // inner counter.  The outer loop's own unit-stride induction governs the
        // destination index and the positional weight; keep the caller's label
        // only when no unique outer-only induction update is decoded.
        let outer_counter = outer_induction_counter(&graph, steps, arch, outer_loop, inner_loop)
            .unwrap_or(outer_counter);
        // The outer store: `str data, [base, <outer>, lsl #3]` outside the inner
        // region.  The positional weight comes from the store's index, never from
        // an assumed schoolbook order.
        let indexed_store = steps
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                outer_loop.body.contains(&graph.block_of_step(*index))
                    && !inner_loop.body.contains(&graph.block_of_step(*index))
            })
            .find_map(|(_, step)| {
                if !step.mnemonic.starts_with("str") {
                    return None;
                }
                let memory = parse_memory_operand(step.operands.get(1)?)?;
                if memory.index.as_deref() == Some(outer_counter.as_str()) && memory.scaled {
                    Some(memory)
                } else {
                    None
                }
            });
        // The destination base, destination index, positional exponent and its
        // integer offset.  The indexed `str` supplies the base and index
        // directly and takes the weight at the bare counter (offset 0).  When it
        // is absent, the x86 role-X pointer-stride RMW destination write
        // (XCII.253) supplies them from its decoded inductions.  The counter is
        // incremented before the write and the pointer advances after it, so the
        // destination limb and the diagonal are `counter - 1` (offset -1), not
        // `counter`.  The fallback is x86-specific: ARM keeps the
        // indexed-store-only path and stays at offset 0.
        let (store_base, dest_index, positional_exponent, positional_offset) = match indexed_store {
            Some(memory) => (
                memory.base,
                memory.index.unwrap_or_default(),
                outer_counter.clone(),
                0i64,
            ),
            None => {
                let footprint = if arch == "arm" {
                    None
                } else {
                    decode_x86_rmw_footprint(steps, &outer_counter)
                };
                match footprint {
                    Some(footprint) => (
                        footprint.base,
                        footprint.counter,
                        outer_counter.clone(),
                        -1i64,
                    ),
                    None => {
                        return Err(OuterCompositionRefusal::NoIndexedStore {
                            counter: outer_counter.clone(),
                        })
                    }
                }
            }
        };
        // The destination index the diagonal must equal: `counter + offset`.
        let expected_dest_index =
            LimbIndex::symbol(outer_counter.clone()).add(&LimbIndex::constant(positional_offset));

        let inner_header = graph.blocks[inner_loop.header].start;
        let outer_header = graph.blocks[outer_loop.header].start;

        // Straight-line setup between the outer header and the inner header.
        let mut tracker = IndexTracker::default();
        tracker.indices.insert(
            outer_counter.clone(),
            LimbIndex::symbol(outer_counter.clone()),
        );
        for step in &steps[outer_header..inner_header] {
            tracker.apply_setup(step);
        }
        let inner_entry = tracker.index_of(&inner_counter);
        let pointers = tracker.pointers.clone();

        // The inner loop: two operands, one post-incremented pointer and one
        // indexed by the inner counter.  The index at counter `t` is the entry
        // base plus the accumulated post-increment, plus the indexed term.
        let inner_start = inner_loop
            .body
            .iter()
            .map(|&block| graph.blocks[block].start)
            .min()
            .unwrap_or(inner_header);
        let inner_end = inner_loop
            .body
            .iter()
            .map(|&block| graph.blocks[block].end)
            .max()
            .unwrap_or(inner_header);
        let inner_body = &steps[inner_start..inner_end];
        let mut loads: Vec<InnerIndexLoad> = Vec::new();
        for (position, step) in inner_body.iter().enumerate() {
            // ARM: `ldr` with a `[base, index, lsl #n]` memory operand and an
            // optional register post-increment (`operands[2]` starts with `#`).
            if arch == "arm" {
                if !step.mnemonic.starts_with("ldr") {
                    continue;
                }
                let Some(memory) = step.operands.get(1).and_then(|op| parse_memory_operand(op))
                else {
                    continue;
                };
                let Some((_, pointer_limb)) = pointers.get(&memory.base) else {
                    continue;
                };
                let post_increment = step
                    .operands
                    .get(2)
                    .map(|op| op.trim_start().starts_with('#'))
                    .unwrap_or(false);
                let indexed_term = match &memory.index {
                    // The inner counter is the loop variable: inside the body it is
                    // the binder, not the value it held at loop entry.
                    Some(index) if index.eq_ignore_ascii_case(&inner_counter) => {
                        LimbIndex::symbol(inner_counter.clone())
                    }
                    Some(index) => tracker.index_of(index),
                    None => LimbIndex::zero(),
                };
                let mut base_limb = pointer_limb.clone();
                let mut inner_coefficient = indexed_term.coefficient(&inner_counter);
                let without_inner = indexed_term
                    .sub(&LimbIndex::symbol(inner_counter.clone()).scale(inner_coefficient));
                if post_increment {
                    // The pointer advances by one limb per pass.  With a downward
                    // counter the passes so far are `entry - t`, so the index is
                    // `base + (entry - t)`.
                    let stride = 1i64;
                    base_limb = base_limb.add(&inner_entry.scale(stride));
                    inner_coefficient -= stride;
                }
                loads.push(InnerIndexLoad {
                    base_limb,
                    other_terms: without_inner,
                    inner_coefficient,
                    post_increment,
                });
                continue;
            }

            // x86 (Intel syntax, destination first): a load is `mov reg,
            // <memory>` or `mul`/`imul <memory>`.  A scale of 8 is one limb; a
            // base-only load is advanced by a separate `add base, 0x8` that
            // appears after the load in the inner body.
            let memory_text = match step.mnemonic.as_str() {
                "mov" => {
                    let Some(destination) = step.operands.first() else {
                        continue;
                    };
                    if !derive::is_general_register(destination.trim()) {
                        continue;
                    }
                    let Some(source) = step.operands.get(1) else {
                        continue;
                    };
                    source
                }
                "mul" | "imul" => {
                    let Some(source) = step.operands.first() else {
                        continue;
                    };
                    source
                }
                _ => continue,
            };
            let Some((base, index)) = parse_x86_memory_operand(memory_text) else {
                continue;
            };
            let Some((_, pointer_limb)) = pointers.get(&base) else {
                continue;
            };
            let indexed_term = match index {
                Some((index, 8)) => {
                    if index.eq_ignore_ascii_case(&inner_counter) {
                        LimbIndex::symbol(inner_counter.clone())
                    } else {
                        tracker.index_of(&index)
                    }
                }
                // A scale other than one limb is not a limb index.
                Some(_) => continue,
                None => LimbIndex::zero(),
            };
            let stride = x86_post_increment_stride(&inner_body[position + 1..], &base)
                .map(|stride| stride as i64)
                .unwrap_or(0);
            let post_increment = stride > 0;
            let mut base_limb = pointer_limb.clone();
            let mut inner_coefficient = indexed_term.coefficient(&inner_counter);
            let without_inner = indexed_term
                .sub(&LimbIndex::symbol(inner_counter.clone()).scale(inner_coefficient));
            if post_increment {
                // The pointer advances by `stride` limbs per pass.  With a
                // downward counter the passes so far are `entry - t`.
                base_limb = base_limb.add(&inner_entry.scale(stride));
                inner_coefficient -= stride;
            }
            loads.push(InnerIndexLoad {
                base_limb,
                other_terms: without_inner,
                inner_coefficient,
                post_increment,
            });
        }
        let loads: Vec<InnerIndexLoad> = loads
            .into_iter()
            .filter(|load| {
                load.post_increment
                    || load.other_terms != LimbIndex::zero()
                    || load.inner_coefficient != 0
            })
            .collect();
        if loads.len() != 2 {
            return Err(OuterCompositionRefusal::IndexSumNotConstant {
                detail: format!("expected two inner operand loads, decoded {}", loads.len()),
            });
        }
        let coefficient_sum: i64 = loads.iter().map(|load| load.inner_coefficient).sum();
        if coefficient_sum != 0 {
            return Err(OuterCompositionRefusal::IndexSumNotConstant {
                detail: format!(
                    "the inner counter coefficient does not cancel (sum {coefficient_sum})"
                ),
            });
        }
        let base_sum = loads
            .iter()
            .fold(LimbIndex::zero(), |acc, load| acc.add(&load.base_limb));
        if base_sum != expected_dest_index {
            return Err(OuterCompositionRefusal::IndexSumDoesNotMatchOuter {
                sum: base_sum.render(),
                outer: expected_dest_index.render(),
            });
        }
        let operand_left = loads[0]
            .base_limb
            .add(&LimbIndex::symbol(inner_counter.clone()).scale(loads[0].inner_coefficient))
            .add(&loads[0].other_terms);
        let operand_right = loads[1]
            .base_limb
            .add(&LimbIndex::symbol(inner_counter.clone()).scale(loads[1].inner_coefficient))
            .add(&loads[1].other_terms);
        let sum = operand_left.add(&operand_right);
        if sum != expected_dest_index {
            return Err(OuterCompositionRefusal::IndexSumDoesNotMatchOuter {
                sum: sum.render(),
                outer: expected_dest_index.render(),
            });
        }
        Ok(OuterIndexRelation {
            positional_exponent,
            positional_offset,
            outer_counter,
            inner_counter,
            dest_index,
            store_base,
            operand_left,
            operand_right,
            sum,
            outer_region_blocks: outer_loop.body.len(),
            inner_region_blocks: inner_loop.body.len(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InnerIndexLoad {
    base_limb: LimbIndex,
    other_terms: LimbIndex,
    inner_coefficient: i64,
    post_increment: bool,
}

/// A register value being accumulated as an x86 address expression
/// `dst = source + Σ adds`.  This is the two-operand counterpart of the `lea`
/// branch: the substitution replaces `lea dst,[base+index*scale+disp]` with
/// `mov dst,index` followed by `log2(scale)` doublings `add dst,dst`, then
/// `add dst,base`, then `add dst,disp`.  The fields are the same affine address
/// the `lea` decoder produces, so a fully accumulated build yields the identical
/// `(base, offset)` pointer entry.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AddressBuild {
    /// The register the `mov` read, with its limb expression frozen at that
    /// instruction (so a later redefinition of the source cannot change the
    /// value the sequence actually read), and the register name itself, used as
    /// the base when no separate base register is added.
    source: Option<(String, LimbIndex)>,
    /// The raw constant accumulated by immediate `add`s (bytes once the value is
    /// an address; `add dst,dst` doubles it along with the scaled source).
    constant: i64,
    /// The number of in-place doublings (`add dst,dst`); the raw multiplier is
    /// `2^doublings`.
    doublings: u32,
    /// The base register added by a register `add` after the scaling.
    base: Option<String>,
    /// How many in-place updates have been folded in; a bare `mov` is a copy,
    /// not yet an address computation.
    updates: u32,
}

/// A minimal affine tracker over the straight-line setup and the inner body.
#[derive(Debug, Clone, Default)]
struct IndexTracker {
    indices: BTreeMap<String, LimbIndex>,
    scaled: BTreeMap<String, LimbIndex>,
    pointers: BTreeMap<String, (String, LimbIndex)>,
    /// In-progress two-operand address computations, by destination register.
    builds: BTreeMap<String, AddressBuild>,
}

impl IndexTracker {
    fn index_of(&self, register: &str) -> LimbIndex {
        let register = register.to_ascii_lowercase();
        self.indices
            .get(&register)
            .cloned()
            .unwrap_or_else(|| LimbIndex::symbol(register))
    }

    /// Start an address build from `mov dst, src`; the source limb expression is
    /// frozen here, exactly where the equivalent `lea` would have read it.
    fn start_build_register(&mut self, dest: &str, source: &str) {
        let index = self.index_of(source);
        self.builds.insert(
            dest.to_string(),
            AddressBuild {
                source: Some((source.to_string(), index)),
                constant: 0,
                doublings: 0,
                base: None,
                updates: 0,
            },
        );
    }

    /// Start an address build from `mov dst, imm`.
    fn start_build_immediate(&mut self, dest: &str, immediate: i64) {
        self.builds.insert(
            dest.to_string(),
            AddressBuild {
                source: None,
                constant: immediate,
                doublings: 0,
                base: None,
                updates: 0,
            },
        );
    }

    /// Fold one in-place `add dst, x` into an active build.  Returns `true` when
    /// a build for `dst` existed and consumed the operand (including the case
    /// where the update is not modelled and the build is dropped); `false` when
    /// there is no active build and the caller should keep the old handling.
    fn apply_build_add(&mut self, dest: &str, operand: &str) -> bool {
        let Some(build) = self.builds.get(dest).cloned() else {
            return false;
        };
        let register = register_token(operand);
        let immediate = x86_immediate(operand);
        // A second base register, a doubling after the base, or an operand that
        // is neither a register nor an immediate is not one of the address forms
        // this rule models; refuse rather than guess.
        let unsupported = match &register {
            Some(_) => build.base.is_some(),
            None => immediate.is_none(),
        };
        if unsupported {
            self.builds.remove(dest);
            self.clear_derived(dest);
            return true;
        }
        if let Some(build) = self.builds.get_mut(dest) {
            match register {
                Some(reg) if reg == dest => {
                    // `add dst, dst`: the raw value doubles.
                    build.doublings = build.doublings.saturating_add(1);
                    build.constant = build.constant.wrapping_mul(2);
                }
                Some(reg) => build.base = Some(reg),
                None => {
                    build.constant = build
                        .constant
                        .wrapping_add(immediate.expect("checked above") as i64);
                }
            }
            build.updates = build.updates.saturating_add(1);
        }
        true
    }

    /// Publish a build as a pointer when it has reached the affine form the
    /// `lea` branch produces; otherwise drop any stale pointer for `dest`.
    fn resolve_build_pointer(&mut self, dest: &str) {
        let Some(build) = self.builds.get(dest).cloned() else {
            return;
        };
        if build.updates == 0 {
            return;
        }
        match self.pointer_of(&build) {
            Some((base, offset)) => {
                self.scaled.remove(dest);
                self.indices.insert(dest.to_string(), LimbIndex::zero());
                self.pointers.insert(dest.to_string(), (base, offset));
            }
            None => {
                // The computation has begun, so any earlier value is gone.
                self.pointers.remove(dest);
                self.indices.remove(dest);
            }
        }
    }

    /// The `(base, offset)` pointer a completed build denotes, or `None` when
    /// the accumulated expression is not a limb address.  Only the same shapes
    /// the `lea` branch accepts (scale 8, whole-limb displacement) become
    /// pointers; the rest keep the conservative classification.
    fn pointer_of(&self, build: &AddressBuild) -> Option<(String, LimbIndex)> {
        let displacement = if build.constant % 8 == 0 {
            LimbIndex::constant(build.constant / 8)
        } else {
            return None;
        };
        match (&build.base, &build.source) {
            (Some(base), Some((source_register, index))) => {
                // `mov dst,index; add dst,dst ×3; add dst,base`: the
                // two-operand counterpart of `lea [base+index*8]`.
                if build.doublings != 3 || self.pointers.contains_key(source_register) {
                    return None;
                }
                Some((base.clone(), index.add(&displacement)))
            }
            (Some(base), None) => {
                // `mov dst,imm; add dst,base`: the constant is the displacement.
                Some((base.clone(), displacement))
            }
            (None, Some((source_register, _index))) => {
                // `mov dst,base; add dst,imm`: the source register is the base.
                if build.doublings != 0 {
                    return None;
                }
                match self.pointers.get(source_register) {
                    Some((base, offset)) => Some((base.clone(), offset.add(&displacement))),
                    None if self.indices.contains_key(source_register) => None,
                    None => Some((source_register.clone(), displacement)),
                }
            }
            (None, None) => None,
        }
    }

    /// Drop every derived fact about `dest` (but not its in-progress build).
    fn clear_derived(&mut self, dest: &str) {
        self.scaled.remove(dest);
        self.pointers.remove(dest);
        self.indices.remove(dest);
    }

    fn apply_setup(&mut self, step: &Step) {
        let mnemonic = step.mnemonic.as_str();
        let operands = &step.operands;
        match mnemonic {
            "lsl" => {
                if operands.len() >= 3 {
                    let dest = operands[0].to_ascii_lowercase();
                    self.builds.remove(&dest);
                    self.scaled.insert(dest, self.index_of(&operands[1]));
                }
            }
            "sub" | "subs" => {
                if operands.len() == 2 {
                    // x86 in-place form: `d = d - s`.
                    let dest = operands[0].to_ascii_lowercase();
                    // A subtraction ends any in-progress address build; the
                    // existing in-place index handling takes over.
                    self.builds.remove(&dest);
                    let rhs = match x86_immediate(&operands[1]) {
                        Some(immediate) => LimbIndex::constant(immediate as i64),
                        None => self.index_of(&operands[1]),
                    };
                    let value = self.index_of(&dest).sub(&rhs);
                    self.scaled.remove(&dest);
                    self.pointers.remove(&dest);
                    self.indices.insert(dest, value);
                    return;
                }
                if operands.len() != 3 {
                    self.clobber(operands.first());
                    return;
                }
                let dest = operands[0].to_ascii_lowercase();
                self.builds.remove(&dest);
                let value = match parse_immediate(&operands[2]) {
                    Some(immediate) => self
                        .index_of(&operands[1])
                        .sub(&LimbIndex::constant(immediate)),
                    None => self
                        .index_of(&operands[1])
                        .sub(&self.index_of(&operands[2])),
                };
                self.scaled.remove(&dest);
                self.pointers.remove(&dest);
                self.indices.insert(dest, value);
            }
            "lea" => {
                // x86 address form: `lea dest, [base + index*scale + disp]`.
                // The pointer's base limb is the index term (one limb at scale
                // 8) plus the displacement converted to limbs.  A form the
                // limb tracker cannot represent is clobbered, not guessed.
                let Some(destination) = operands.first() else {
                    return;
                };
                let Some(memory) = operands.get(1).and_then(|op| parse_x86_lea_operand(op)) else {
                    self.clobber(operands.first());
                    return;
                };
                let index = match memory.index.as_ref() {
                    Some((index, 8)) => self.index_of(index),
                    Some(_) => {
                        self.clobber(operands.first());
                        return;
                    }
                    None => LimbIndex::zero(),
                };
                if memory.displacement % 8 != 0 {
                    self.clobber(operands.first());
                    return;
                }
                let offset = index.add(&LimbIndex::constant(memory.displacement / 8));
                let dest = destination.to_ascii_lowercase();
                self.builds.remove(&dest);
                self.scaled.remove(&dest);
                self.indices.insert(dest.clone(), LimbIndex::zero());
                self.pointers.insert(dest, (memory.base, offset));
            }
            "add" | "adds" => {
                if operands.len() == 2 {
                    // The two-operand in-place `add`: the counterpart of the
                    // `lea` address form when it is the tail of a `mov`/`add`
                    // chain.  Fold it into the active build; otherwise it is an
                    // ordinary read-modify-write the tracker does not model.
                    let dest = operands[0].to_ascii_lowercase();
                    if self.apply_build_add(&dest, &operands[1]) {
                        self.resolve_build_pointer(&dest);
                    } else {
                        self.clobber(operands.first());
                    }
                    return;
                }
                if operands.len() != 3 {
                    self.clobber(operands.first());
                    return;
                }
                let dest = operands[0].to_ascii_lowercase();
                self.builds.remove(&dest);
                match parse_immediate(&operands[2]) {
                    Some(immediate) => {
                        self.scaled.remove(&dest);
                        self.pointers.remove(&dest);
                        self.indices.insert(
                            dest,
                            self.index_of(&operands[1])
                                .add(&LimbIndex::constant(immediate)),
                        );
                    }
                    None => {
                        let left = operands[1].to_ascii_lowercase();
                        let right = operands[2].to_ascii_lowercase();
                        if let Some(offset) = self.scaled.get(&left).cloned() {
                            self.pointers.insert(dest.clone(), (right, offset));
                            self.indices.insert(dest, LimbIndex::zero());
                        } else {
                            self.scaled.remove(&dest);
                            self.pointers.remove(&dest);
                            self.indices
                                .insert(dest, self.index_of(&left).add(&self.index_of(&right)));
                        }
                    }
                }
            }
            "mov" => {
                if operands.len() >= 2 {
                    let dest = operands[0].to_ascii_lowercase();
                    self.builds.remove(&dest);
                    if let Some(source) = register_token(&operands[1]) {
                        self.scaled.remove(&dest);
                        self.pointers.remove(&dest);
                        self.indices.insert(dest.clone(), self.index_of(&source));
                        if source != dest {
                            // A register copy can begin an x86 address
                            // computation (`mov dst,index; add dst,...`).
                            self.start_build_register(&dest, &source);
                        }
                    } else if operands[1].trim().eq_ignore_ascii_case("xzr") {
                        self.indices.insert(dest, LimbIndex::zero());
                    } else if let Some(immediate) = x86_immediate(&operands[1]) {
                        // A constant can be the start of `mov dst,imm; add ...`.
                        self.start_build_immediate(&dest, immediate as i64);
                    }
                }
            }
            // A conditional select discards the incoming value: keep an opaque
            // symbol for the destination, which is exactly what the decoded
            // value is.
            "csel" | "csinc" | "csinv" | "csneg" => {
                self.clobber(operands.first());
            }
            "cmp" | "cmn" | "tst" => {}
            _ => {
                if !mnemonic.starts_with("ldr") && !mnemonic.starts_with("str") {
                    self.clobber(operands.first());
                }
            }
        }
    }

    fn clobber(&mut self, operand: Option<&String>) {
        if let Some(register) = operand.and_then(|op| register_token(op)) {
            self.scaled.remove(&register);
            self.pointers.remove(&register);
            self.indices.remove(&register);
            self.builds.remove(&register);
        }
    }
}

/// The pointer registers the decoded straight-line `setup` establishes, each
/// mapped to the **base register** of the limb address it holds.
///
/// This is the shared address recogniser: it runs the same [`IndexTracker`] the
/// outer-index derivation uses, so a `lea dst,[base+index*8+disp]` and the
/// equivalent two-operand substitution sequence
/// `mov dst,index; add dst,dst ×3; add dst,base; add dst,disp` publish the
/// identical `(base, offset)` pointer.  Only pointers whose base is one of
/// `array_bases` (the decoded array tokens) are returned; an address build the
/// tracker does not model contributes no entry, so every caller keeps its own
/// conservative refusal when the map is incomplete.
///
/// The emitter's inner-operand role assignment is the other caller: it needs
/// the same map the derivation computed, without re-implementing the address
/// grammar or special-casing any routine, register or task.
pub(crate) fn x86_setup_pointers<'a, I>(
    setup: I,
    array_bases: &BTreeSet<String>,
) -> BTreeMap<String, String>
where
    I: IntoIterator<Item = &'a Step>,
{
    let mut tracker = IndexTracker::default();
    for step in setup {
        tracker.apply_setup(step);
    }
    tracker
        .pointers
        .into_iter()
        .filter_map(|(pointer, (base, _offset))| {
            array_bases.contains(&base).then_some((pointer, base))
        })
        .collect()
}

/// The decoded outer-loop contract: bounds, index relationship and the state
/// carried across the outer back edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterLoopContract {
    /// The outer loop's decoded bound.
    pub outer: LoopBound,
    /// The inner loop's decoded bound.
    pub inner: LoopBound,
    /// The derived index relationship (positional weight `B^outer`).
    pub index: OuterIndexRelation,
    /// The accumulator words the inner carry chain writes (`x6`, `x7`, `x8`).
    pub accumulator: Vec<String>,
    /// The state read before being written across one outer pass (`x6`, `x7`,
    /// `x9`): the accumulator carry and the outer index.
    pub carried: Vec<String>,
}

impl OuterLoopContract {
    /// Recover the outer contract from the decoded slice.  Both bounds come from
    /// the decoded counters and their CFG cycles; the index relationship comes
    /// from the decoded addresses.  If any is unavailable, refuse.
    pub fn from_decoded(
        steps: &[Step],
        arch: &str,
        outer_counter: &str,
        inner_counter: &str,
        outer_extent: impl Into<String>,
        inner_extent: impl Into<String>,
    ) -> Result<OuterLoopContract, OuterCompositionRefusal> {
        let outer_counter = outer_counter.to_ascii_lowercase();
        let inner_counter = inner_counter.to_ascii_lowercase();
        let outer_extent = outer_extent.into();
        let inner_extent = inner_extent.into();
        let outer = LoopBound::from_decoded(steps, arch, &outer_counter, outer_extent.clone())
            .map_err(|reason| OuterCompositionRefusal::UncertifiedBound {
                counter: outer_counter.clone(),
                reason: reason.to_string(),
            })?;
        let inner = LoopBound::from_decoded(steps, arch, &inner_counter, inner_extent).map_err(
            |reason| OuterCompositionRefusal::UncertifiedBound {
                counter: inner_counter.clone(),
                reason: reason.to_string(),
            },
        )?;
        let index = OuterIndexRelation::derive(steps, arch, &outer_counter, &inner_counter)?;
        // The caller's outer label may be a register a schedule reused for the
        // inner counter; `derive` recovers the outer loop's own induction.  When
        // the two differ, rebuild the outer bound under the decoded register so
        // the bound, the positional weight and the carried-state scan name one
        // counter.  (The first bound above already certified termination; this
        // re-decode only re-labels it for the recovered loop.)
        let outer = if index.outer_counter.eq_ignore_ascii_case(&outer_counter) {
            outer
        } else {
            LoopBound::from_decoded(steps, arch, &index.outer_counter, outer_extent).map_err(
                |reason| OuterCompositionRefusal::UncertifiedBound {
                    counter: index.outer_counter.clone(),
                    reason: reason.to_string(),
                },
            )?
        };
        let (accumulator, carried) =
            carried_state(steps, arch, &index.outer_counter, &inner_counter)?;
        Ok(OuterLoopContract {
            outer,
            inner,
            index,
            accumulator,
            carried,
        })
    }

    /// The accumulator words carried across the outer back edge (the carry
    /// pair), in accumulator order.
    pub fn carry_words(&self) -> Vec<String> {
        self.accumulator
            .iter()
            .filter(|word| self.carried.contains(word))
            .cloned()
            .collect()
    }
}

/// Whether the destination operand (`operands[0]`) is also read by `step`.
///
/// ARM uses the three-operand read-modify-write convention: `adds x6, x6, x8`
/// reads `x6` because it is repeated as a source, while `add x11, x9, #1`
/// writes `x11` without reading it.
///
/// x86 uses the two-operand convention: `adc r14, rdx` means
/// `r14 = r14 + rdx + CF`, so the destination of a read-modify-write ALU form
/// is read even though it is not repeated.  Pure writes (`mov`, `movabs`,
/// `lea`, `pop`, `set*`, `movzx`, `movsx`) do not read their destination.
fn destination_is_read(step: &Step, arch: &str) -> bool {
    let Some(destination) = step.operands.first().and_then(|op| register_token(op)) else {
        return false;
    };
    if arch == "x86" {
        let mnemonic = step.mnemonic.as_str();
        // A one-operand `imul` reads the implicit accumulator, not `operands[0]`.
        if mnemonic.starts_with("imul") {
            return step.operands.len() >= 2;
        }
        // The zeroing idiom `xor r, r` writes a constant zero without depending
        // on the old value, so it is a pure write for the carried-state scan.
        // (XCII.324: once the chain's low word `r13` is decoded below, the
        // accumulator words are `r13`/`r14`; the zeroed top word `r15` must not
        // be counted as carried, matching the ARM `x8` top.)
        if is_x86_zeroing_idiom(step) {
            return false;
        }
        return x86_read_modify_write(mnemonic);
    }
    step.operands
        .iter()
        .skip(1)
        .filter_map(|operand| register_token(operand))
        .any(|source| source == destination)
}

/// The x86 ALU forms whose first operand is both a source and the destination.
/// `mov`/`movabs`/`lea`/`pop`/`set*`/`movzx`/`movsx` are pure writes and are
/// deliberately absent.  Mnemonics are the decoded names, never task ids.
fn x86_read_modify_write(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "add" | "addb" | "addw" | "addl" | "addq" |
        "adc" | "adcb" | "adcw" | "adcl" | "adcq" |
        "sub" | "subb" | "subw" | "subl" | "subq" |
        "sbb" | "sbbb" | "sbbw" | "sbbl" | "sbbq" |
        "and" | "andb" | "andw" | "andl" | "andq" |
        "or" | "orb" | "orw" | "orl" | "orq" |
        "xor" | "xorb" | "xorw" | "xorl" | "xorq" |
        "shl" | "shlb" | "shlw" | "shll" | "shlq" |
        "shr" | "shrb" | "shrw" | "shrl" | "shrq" |
        "sal" | "salb" | "salw" | "sall" | "salq" |
        "sar" | "sarb" | "sarw" | "sarl" | "sarq" |
        "rol" | "rolb" | "rolw" | "roll" | "rolq" |
        "ror" | "rorb" | "rorw" | "rorl" | "rorq" |
        "inc" | "incb" | "incw" | "incl" | "incq" |
        "dec" | "decb" | "decw" | "decl" | "decq" |
        "neg" | "negb" | "negw" | "negl" | "negq" |
        "not" | "notb" | "notw" | "notl" | "notq" |
        // x86 carry-threading forms whose destination is the accumulator.
        "adcx" | "adox"
    )
}

/// The x86 zeroing idiom `xor r, r` (and its suffixed spellings).
///
/// It writes zero without a dependency on the previous value, so the
/// carried-state scan must not treat its destination as read-before-write.
fn is_x86_zeroing_idiom(step: &Step) -> bool {
    let mnemonic = step.mnemonic.as_str();
    let zeroing = matches!(mnemonic, "xor" | "xorb" | "xorw" | "xorl" | "xorq");
    zeroing
        && step.operands.len() >= 2
        && step.operands[0]
            .trim()
            .eq_ignore_ascii_case(step.operands[1].trim())
}

/// The x86 carry chain's low word is written by a plain `add` (the x86 encoding
/// of the ARM `adds` link): the instruction sets the carry flag and the
/// immediately following `adc` consumes it into a different register.  This is
/// the adc-triple shape, decoded from the instruction stream; it is not a
/// register-name convention.
fn is_x86_carry_chain_low_word(
    steps: &[Step],
    position: usize,
    graph: &cfg::Cfg,
    inner: &cfg::Loop,
) -> bool {
    let Some(step) = steps.get(position) else {
        return false;
    };
    if !matches!(
        step.mnemonic.as_str(),
        "add" | "addb" | "addw" | "addl" | "addq"
    ) {
        return false;
    }
    let Some(low) = step
        .operands
        .first()
        .and_then(|operand| register_token(operand))
    else {
        return false;
    };
    let next_position = position + 1;
    let Some(next) = steps.get(next_position) else {
        return false;
    };
    if !inner.body.contains(&graph.block_of_step(next_position)) {
        return false;
    }
    if !matches!(
        next.mnemonic.as_str(),
        "adc" | "adcb" | "adcw" | "adcl" | "adcq" | "adcx" | "adox"
    ) {
        return false;
    }
    next.operands
        .first()
        .and_then(|operand| register_token(operand))
        .is_some_and(|high| high != low)
}

/// The accumulator words (inner carry-chain destinations) and the state read
/// before it is written over one outer pass.
fn carried_state(
    steps: &[Step],
    arch: &str,
    outer_counter: &str,
    inner_counter: &str,
) -> Result<(Vec<String>, Vec<String>), OuterCompositionRefusal> {
    let graph = cfg::build(steps, arch);
    let outer_loop = loop_of_counter(&graph, steps, arch, outer_counter).ok_or(
        OuterCompositionRefusal::NoOuterLoop {
            counter: outer_counter.to_string(),
        },
    )?;
    let inner_loop = loop_of_counter(&graph, steps, arch, inner_counter).ok_or(
        OuterCompositionRefusal::NoInnerLoop {
            counter: inner_counter.to_string(),
        },
    )?;
    // Program order over the outer region.
    let mut outer_steps: Vec<(usize, &Step)> = steps
        .iter()
        .enumerate()
        .filter(|(position, _)| {
            let block = graph.block_of_step(*position);
            outer_loop.body.contains(&block)
        })
        .collect();
    outer_steps.sort_by_key(|(_, step)| step.address);

    // Accumulator words: the destination of every carry-threading instruction in
    // the inner region.
    let mut accumulator: Vec<String> = Vec::new();
    for (position, step) in steps.iter().enumerate() {
        let block = graph.block_of_step(position);
        if !inner_loop.body.contains(&block) {
            continue;
        }
        let carries = matches!(
            step.mnemonic.as_str(),
            "adds" | "adcs" | "adc" | "adcx" | "adox"
        ) || (arch != "arm"
            && is_x86_carry_chain_low_word(steps, position, &graph, inner_loop));
        if carries {
            if let Some(register) = step.operands.first().and_then(|op| register_token(op)) {
                if !accumulator.contains(&register) {
                    accumulator.push(register);
                }
            }
        }
    }

    // Read before first write within one outer pass, and written somewhere in
    // the pass: the loop-carried state.
    let mut written: BTreeSet<String> = BTreeSet::new();
    let mut read_first: Vec<String> = Vec::new();
    let mut read_before_write: BTreeSet<String> = BTreeSet::new();
    for (_, step) in &outer_steps {
        let mnemonic = step.mnemonic.as_str();
        let is_store = mnemonic.starts_with("str");
        let is_load = mnemonic.starts_with("ldr");
        let is_branch = mnemonic == "ret" || mnemonic.starts_with('b') || mnemonic.starts_with('j');
        if is_branch {
            continue;
        }
        let mut reads: Vec<String> = Vec::new();
        let mut write: Option<String> = None;
        // A zeroing idiom is a pure write; its repeated source is not a read.
        let zeroing = arch == "x86" && is_x86_zeroing_idiom(step);
        for (position, operand) in step.operands.iter().enumerate() {
            if let Some(register) = register_token(operand) {
                if position == 0 && !is_store {
                    write = Some(register.clone());
                    // The destination is a read only for a read-modify-write:
                    // the ARM repeated-source form (`adds x6, x6, x8`) or the
                    // x86 two-operand form (`adc r14, rdx`).  `add x11, x9, #1`
                    // and `mov r14, rdx` write without reading.
                    if !is_load && !zeroing && destination_is_read(step, arch) {
                        reads.push(register);
                    }
                } else if !zeroing {
                    reads.push(register);
                }
            }
        }
        for register in reads {
            if !read_before_write.contains(&register) {
                if !read_first.contains(&register) {
                    read_first.push(register.clone());
                }
                if !written.contains(&register) {
                    read_before_write.insert(register);
                }
            }
        }
        if let Some(register) = write {
            written.insert(register);
        }
    }
    let mut carried: Vec<String> = Vec::new();
    for word in &accumulator {
        if read_before_write.contains(word) && written.contains(word) && !carried.contains(word) {
            carried.push(word.clone());
        }
    }
    for register in read_first {
        if read_before_write.contains(&register)
            && written.contains(&register)
            && !carried.contains(&register)
        {
            carried.push(register);
        }
    }
    Ok((accumulator, carried))
}

/// A per-pass weighted front: `c_self * q@0` and `c_next * q@1` with
/// `c_next + B*c_self = 0`, so `Σ_k B^k (c_next q@(k+1) + c_self q@k)` telescopes
/// to `c_self q@0 - c_self B^N q@N`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WeightedFront {
    base: String,
    self_quantity: Quantity,
    self_coefficient: BasePoly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WeightedSplit {
    fronts: Vec<WeightedFront>,
    contribution: Vec<(BasePoly, Quantity)>,
}

fn split_weighted_front(
    relation: &LinearEquation,
) -> Result<WeightedSplit, OuterCompositionRefusal> {
    let mut groups: BTreeMap<String, Vec<(usize, BasePoly, Quantity)>> = BTreeMap::new();
    let mut others: Vec<(BasePoly, Quantity)> = Vec::new();
    for (quantity, coefficient) in relation.quantity_terms() {
        match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, version)) if version <= 1 => groups
                    .entry(base.to_string())
                    .or_default()
                    .push((version, coefficient.clone(), quantity.clone())),
                _ => others.push((coefficient.clone(), quantity.clone())),
            },
            _ => others.push((coefficient.clone(), quantity.clone())),
        }
    }
    let base_factor = BasePoly::base_pow(1);
    let mut fronts = Vec::new();
    for (base, entries) in groups {
        if entries.len() == 2 {
            let has_zero = entries.iter().any(|(version, _, _)| *version == 0);
            let has_one = entries.iter().any(|(version, _, _)| *version == 1);
            if has_zero && has_one {
                let (_, self_coefficient, self_quantity) = entries
                    .iter()
                    .find(|(version, _, _)| *version == 0)
                    .cloned()
                    .expect("the zero version");
                let (_, next_coefficient, _next_quantity) = entries
                    .iter()
                    .find(|(version, _, _)| *version == 1)
                    .cloned()
                    .expect("the one version");
                // The weighted telescope needs `c_next + B*c_self = 0`.
                if next_coefficient
                    .add(&self_coefficient.mul(&base_factor))
                    .is_zero()
                {
                    fronts.push(WeightedFront {
                        base,
                        self_quantity,
                        self_coefficient,
                    });
                    continue;
                }
            }
        }
        for (_, coefficient, quantity) in entries {
            others.push((coefficient, quantity));
        }
    }
    if fronts.is_empty() {
        return Err(OuterCompositionRefusal::OuterTransitionShape {
            detail: "the transition has no weighted carry front".to_string(),
        });
    }
    if others.is_empty() {
        return Err(OuterCompositionRefusal::OuterTransitionShape {
            detail: "the transition has no contributing term".to_string(),
        });
    }
    Ok(WeightedSplit {
        fronts,
        contribution: others,
    })
}

fn build_weighted_summed(
    split: &WeightedSplit,
    extent: &str,
    index: &IndexVar,
    region: &RegionWrites,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for front in &split.fronts {
        relation.add_term(front.self_quantity.clone(), front.self_coefficient.clone());
        let boundary = Quantity::Value(ValueTerm::WeightedBoundary {
            name: format!("{}@{extent}", front.base),
            bound: extent.to_string(),
        });
        relation.add_term(boundary, front.self_coefficient.neg());
    }
    for (coefficient, quantity) in &split.contribution {
        let atom = Quantity::Value(ValueTerm::WeightedPartialSum {
            body: Box::new(IndexedExpr::of_quantity(quantity, index, region)),
            bound: extent.to_string(),
        });
        relation.add_term(atom, coefficient.clone());
    }
    relation
}

/// The checkable record of a weighted (positional) telescope over an outer loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSummationCertificate {
    pub base_bits: u32,
    pub step: CertificateEquation,
    pub result: CertificateEquation,
    pub bound: LoopBound,
    pub index: IndexVar,
    /// The carry bases that telescope (`x6`, `x7`).
    pub fronts: Vec<String>,
    /// The weighted contribution atoms.
    pub contributions: Vec<Quantity>,
    /// The positional exponent the weight is taken at (the bare outer counter).
    pub positional_exponent: String,
    /// The integer offset of the positional weight: `0` for the ARM indexed
    /// store, `-1` for the x86 role-X pointer-stride RMW.
    pub positional_offset: i64,
    pub lemma: KernelLemmaBinding,
}

impl WeightedSummationCertificate {
    pub fn check(&self, expected_offset: i64) -> Result<(), OuterCompositionRefusal> {
        if self.base_bits == 0 {
            return Err(OuterCompositionRefusal::WeightedShape {
                detail: "the certificate records a zero limb base".to_string(),
            });
        }
        if self.bound.region_blocks == 0 || self.bound.extent.is_empty() {
            return Err(OuterCompositionRefusal::WeightedShape {
                detail: "the outer bound names no CFG region or extent".to_string(),
            });
        }
        let split = split_weighted_front(&self.step.to_relation())?;
        let expected = build_weighted_summed(
            &split,
            &self.bound.extent,
            &self.index,
            &RegionWrites::unknown(),
        );
        if !self.result.to_relation().same_as(&expected) {
            return Err(OuterCompositionRefusal::WeightedShape {
                detail: "the recorded result is not the weighted telescope of the step".to_string(),
            });
        }
        let mut recorded = self.fronts.clone();
        recorded.sort();
        let mut derived: Vec<String> = split
            .fronts
            .iter()
            .map(|front| front.base.clone())
            .collect();
        derived.sort();
        if recorded != derived {
            return Err(OuterCompositionRefusal::WeightedShape {
                detail: format!("recorded fronts {recorded:?} but derived {derived:?}"),
            });
        }
        if self.positional_exponent != self.bound.counter {
            return Err(OuterCompositionRefusal::PositionalWeightNotDerived {
                detail: format!(
                    "the weight exponent {} is not the bound counter {}",
                    self.positional_exponent, self.bound.counter
                ),
            });
        }
        if self.positional_offset != expected_offset {
            return Err(OuterCompositionRefusal::PositionalWeightNotDerived {
                detail: format!(
                    "the recorded positional offset {} is not the derived {expected_offset}",
                    self.positional_offset
                ),
            });
        }
        Ok(())
    }
}

/// A weighted (positional) telescope over an outer bound, analogous to
/// [`Summation`] for the inner register sum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSummation {
    pub relation: LinearEquation,
    pub order: Vec<Quantity>,
    pub bound: LoopBound,
    pub certificate: WeightedSummationCertificate,
}

impl WeightedSummation {
    pub fn render_with(&self, base: Base) -> String {
        self.relation.render_with(base, &self.order)
    }
}

fn sum_weighted_bound(
    relation: &LinearEquation,
    bound: &LoopBound,
    index: &IndexVar,
    positional_offset: i64,
) -> Result<WeightedSummation, OuterCompositionRefusal> {
    let split = split_weighted_front(relation)?;
    let region = RegionWrites::unknown();
    let result = build_weighted_summed(&split, &bound.extent, index, &region);
    let order: Vec<Quantity> = result
        .quantity_terms()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    let certificate = WeightedSummationCertificate {
        base_bits: LIMB_BITS,
        step: CertificateEquation::from_relation("outer-step", relation),
        result: CertificateEquation::from_relation("outer-result", &result),
        bound: bound.clone(),
        index: index.clone(),
        fronts: split
            .fronts
            .iter()
            .map(|front| front.base.clone())
            .collect(),
        contributions: split
            .contribution
            .iter()
            .map(|(_, quantity)| quantity.clone())
            .collect(),
        positional_exponent: bound.counter.clone(),
        positional_offset,
        lemma: KernelLemma::IntTelescope.binding(),
    };
    certificate.check(positional_offset)?;
    // The shared positional renderer expresses `offset = -1` as the change of
    // variable `j = counter - 1` (binder `j`, weight `B^j`, body index `j`).
    // Any other offset has no supported body substitution, so refuse after the
    // offset has been threaded and checked rather than emit a weight that is
    // silently off by `offset` limbs.
    if positional_offset != 0 && positional_offset != -1 {
        return Err(OuterCompositionRefusal::PositionalOffsetUnsupported {
            counter: bound.counter.clone(),
            offset: positional_offset,
        });
    }
    Ok(WeightedSummation {
        relation: result,
        order,
        bound: bound.clone(),
        certificate,
    })
}

/// The positional weight the outer loop applies: `B^exponent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionalWeight {
    /// The outer index register the weight is taken at (`x9`).
    pub outer_index: String,
    /// The exponent (`x9`), so the weight is `B^x9` (`B^(i+j)`).
    pub exponent: String,
    /// The rendered sum of the two operand indices (the diagonal).
    pub operand_sum: String,
}

impl PositionalWeight {
    pub fn render(&self) -> String {
        format!("B^{}", self.exponent)
    }
}

/// A premise of the outer certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OuterPremise {
    /// (a) the inner loop summary, summed over the inner counter.
    InnerSummary {
        counter: String,
        extent: String,
        relation: CertificateEquation,
    },
    /// (b) the per-pass outer transition.
    OuterTransition {
        counter: String,
        extent: String,
        relation: CertificateEquation,
    },
}

/// The outer certificate: its premises are the inner summary and the outer
/// transition; it records the positional weight and the accumulator channels.
/// `check` replays the premises and the weighted telescope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterCompositionCertificate {
    pub base_bits: u32,
    pub contract: OuterLoopContract,
    pub inner_summary: SummationCertificate,
    pub inner_relation: LinearEquation,
    pub transition_relation: LinearEquation,
    pub weighted: WeightedSummationCertificate,
    pub premises: Vec<OuterPremise>,
    pub positional: PositionalWeight,
    /// The accumulator words the inner chain writes (`x6`, `x7`, `x8`).
    pub accumulator: Vec<Quantity>,
    /// The state carried across the outer back edge (`x6`, `x7`, `x9`).
    pub carried: Vec<Quantity>,
}

impl OuterCompositionCertificate {
    pub fn check(&self) -> Result<(), OuterCompositionRefusal> {
        // (a) the inner summary must replay and be recorded as a premise.
        self.inner_summary.check().map_err(|reason| {
            OuterCompositionRefusal::InnerSummaryRefused {
                reason: reason.to_string(),
            }
        })?;
        if !self
            .inner_relation
            .same_as(&self.inner_summary.result.to_relation())
        {
            return Err(OuterCompositionRefusal::InnerSummaryMismatch {
                detail: "the recorded inner relation is not the summary's result".to_string(),
            });
        }
        let inner_present = self.premises.iter().any(|premise| match premise {
            OuterPremise::InnerSummary { relation, .. } => {
                relation.to_relation().same_as(&self.inner_relation)
            }
            _ => false,
        });
        if !inner_present {
            return Err(OuterCompositionRefusal::InnerSummaryMissing);
        }
        // (b) the outer transition must be recorded as a premise.
        let outer_present = self.premises.iter().any(|premise| match premise {
            OuterPremise::OuterTransition { relation, .. } => {
                relation.to_relation().same_as(&self.transition_relation)
            }
            _ => false,
        });
        if !outer_present {
            return Err(OuterCompositionRefusal::OuterTransitionMissing);
        }
        // The weighted telescope replays, and its weight is the derived index.
        self.weighted.check(self.contract.index.positional_offset)?;
        let expected_dest_index = LimbIndex::symbol(self.contract.outer.counter.clone())
            .add(&LimbIndex::constant(self.contract.index.positional_offset));
        if self.contract.index.sum != expected_dest_index {
            return Err(OuterCompositionRefusal::PositionalWeightNotDerived {
                detail: format!(
                    "the operand indices sum to `{}`, not the destination index `{}`",
                    self.contract.index.sum.render(),
                    expected_dest_index.render()
                ),
            });
        }
        if self.positional.exponent != self.contract.index.positional_exponent {
            return Err(OuterCompositionRefusal::PositionalWeightNotDerived {
                detail: format!(
                    "the recorded exponent {} is not the derived {}",
                    self.positional.exponent, self.contract.index.positional_exponent
                ),
            });
        }
        if self.accumulator.is_empty() || self.carried.is_empty() {
            return Err(OuterCompositionRefusal::ChannelsUnrecorded);
        }
        Ok(())
    }
}

/// The composed outer relation: the inner summary, the per-pass transition, the
/// weighted telescope, and the certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterComposition {
    pub inner: Summation,
    pub transition: LinearEquation,
    pub weighted: WeightedSummation,
    pub certificate: OuterCompositionCertificate,
}

/// The propagated carried value of the `madd` outer loop.
///
/// After each pass the destination word is stored and the pair of moves
/// `mov x6,x7; mov x7,x8` promotes the inner accumulator's top word `c` to the
/// high word of the pair.  The carried value is therefore
/// `V_k = c*B + h = A_k div B`, consumed by the next pass rather than required
/// to be zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropagatedCarry {
    /// The low word `h` at the outer back edge (`x6`).
    pub low: String,
    /// The high word `c` at the outer back edge (`x7`, promoted from `top`).
    pub high: String,
    /// The inner accumulator's top word (`x8`) that the moves promote.
    pub top: String,
}

impl PropagatedCarry {
    /// `V_k = c*B + h`, rendered in the `2 EXP 64` base.
    pub fn render(&self) -> String {
        format!("2 EXP 64*{} + {}", self.high, self.low)
    }
}

impl OuterComposition {
    pub fn render_relation(&self, base: Base) -> String {
        self.weighted.render_with(base)
    }

    pub fn check(&self) -> Result<(), OuterCompositionRefusal> {
        self.certificate.check()
    }

    /// The propagated carry, when the contract carries exactly two accumulator
    /// words (`x6`, `x7`) and the inner chain writes one further top word
    /// (`x8`).  This is the promotion `mov l,h; mov h,c`, recovered from the
    /// decoded register roles rather than assumed.  The weighted relation then
    /// contains `B^P * V_{p-1}` as its carried endpoint.
    pub fn propagated_carry(&self) -> Option<PropagatedCarry> {
        let carried = self.certificate.contract.carry_words();
        let accumulator = &self.certificate.contract.accumulator;
        if carried.len() != 2 {
            return None;
        }
        let top = accumulator
            .iter()
            .find(|word| !carried.iter().any(|carried_word| carried_word == *word))?
            .clone();
        Some(PropagatedCarry {
            low: carried[0].clone(),
            high: carried[1].clone(),
            top,
        })
    }
}

/// Compose an inner loop summary into its enclosing outer loop.
///
/// The outer transition is the decoded carry recurrence
/// `B*C_{k+1} - C_k - z_old[k] - P_k + z_new[k] = 0` with `C = lo + B*hi`; the
/// inner summary supplies `P_k`; the index relationship supplies the weight
/// `B^k`.  Weighting by `B^k` and telescoping gives the positional composition.
/// If the contract's carry pair or the inner contribution cannot be identified,
/// refuse rather than fabricate a transition.
pub fn compose_outer(
    inner: &Summation,
    contract: &OuterLoopContract,
) -> Result<OuterComposition, OuterCompositionRefusal> {
    if !inner
        .bound
        .counter
        .eq_ignore_ascii_case(&contract.inner.counter)
    {
        return Err(OuterCompositionRefusal::InnerSummaryMismatch {
            detail: format!(
                "the summary is summed over {} but the contract's inner counter is {}",
                inner.bound.counter, contract.inner.counter
            ),
        });
    }
    let carry = contract.carry_words();
    if carry.len() != 2 {
        return Err(OuterCompositionRefusal::OuterTransitionShape {
            detail: format!(
                "expected two carried accumulator words, decoded accumulator {:?} carried {:?}",
                contract.accumulator, contract.carried
            ),
        });
    }
    let (lo, hi) = (carry[0].clone(), carry[1].clone());
    let contribution = inner
        .relation
        .quantity_terms()
        .find_map(|(quantity, _)| match quantity {
            Quantity::Value(ValueTerm::PartialSum { .. }) => Some(quantity.clone()),
            _ => None,
        })
        .ok_or_else(|| OuterCompositionRefusal::InnerSummaryMismatch {
            detail: "the inner summary has no summed contribution atom".to_string(),
        })?;
    let index = IndexVar::new(contract.outer.counter.to_ascii_lowercase());
    let mut transition = LinearEquation::zero();
    // -C_k
    transition.add_term(Quantity::value(format!("{lo}@0")), BasePoly::constant(-1));
    transition.add_term(
        Quantity::value(format!("{hi}@0")),
        BasePoly::base_pow(1).neg(),
    );
    // +B*C_{k+1}
    transition.add_term(Quantity::value(format!("{lo}@1")), BasePoly::base_pow(1));
    transition.add_term(Quantity::value(format!("{hi}@1")), BasePoly::base_pow(2));
    // -z_old[k] + z_new[k]
    transition.add_term(
        Quantity::Value(ValueTerm::MemoryElement {
            array: contract.index.store_base.clone(),
            index: index.clone(),
            fresh: false,
        }),
        BasePoly::constant(-1),
    );
    transition.add_term(
        Quantity::Value(ValueTerm::MemoryElement {
            array: contract.index.store_base.clone(),
            index: index.clone(),
            fresh: true,
        }),
        BasePoly::constant(1),
    );
    // -P_k (the inner summary's contribution)
    transition.add_term(contribution, BasePoly::constant(-1));

    let weighted = sum_weighted_bound(
        &transition,
        &contract.outer,
        &index,
        contract.index.positional_offset,
    )?;
    let positional = PositionalWeight {
        outer_index: contract.outer.counter.clone(),
        exponent: contract.outer.counter.clone(),
        operand_sum: contract.index.sum.render(),
    };
    let inner_relation = inner.relation.clone();
    let premises = vec![
        OuterPremise::InnerSummary {
            counter: inner.bound.counter.clone(),
            extent: inner.bound.extent.clone(),
            relation: CertificateEquation::from_relation("inner-summary", &inner_relation),
        },
        OuterPremise::OuterTransition {
            counter: contract.outer.counter.clone(),
            extent: contract.outer.extent.clone(),
            relation: CertificateEquation::from_relation("outer-transition", &transition),
        },
    ];
    let certificate = OuterCompositionCertificate {
        base_bits: LIMB_BITS,
        contract: contract.clone(),
        inner_summary: inner.certificate.clone(),
        inner_relation,
        transition_relation: transition.clone(),
        weighted: weighted.certificate.clone(),
        premises,
        positional,
        accumulator: contract
            .accumulator
            .iter()
            .map(|word| Quantity::value(word.clone()))
            .collect(),
        carried: contract
            .carried
            .iter()
            .map(|word| Quantity::value(word.clone()))
            .collect(),
    };
    let composition = OuterComposition {
        inner: inner.clone(),
        transition,
        weighted,
        certificate,
    };
    composition.check()?;
    Ok(composition)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::disasm::{disassemble, parse_disassembly};

    fn dstep(i: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            i,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    // --- XCII.288 role-X decoder tests, moved here with the decoder. --------

    #[test]
    fn the_x86_pointer_stride_rmw_footprint_is_decoded() {
        // The x86 `bignum_madd` destination write is a base-only RMW `add
        // qword ptr [rsi], r13`, advanced by `add rsi, 0x8` after the write,
        // with the outer counter advanced by `inc r10` before it.  A load is
        // present and must not be mistaken for a second write.
        let steps = [
            dstep(1, "inc", &["r10"]),
            dstep(2, "mov", &["rax", "qword ptr [r11]"]),
            dstep(3, "add", &["qword ptr [rsi]", "r13"]),
            dstep(4, "add", &["rsi", "0x8"]),
        ];
        let footprint =
            decode_x86_rmw_footprint(&steps, "R10").expect("the x86 madd shape decodes");
        assert_eq!(footprint.base, "rsi");
        assert_eq!(footprint.value_register, "r13");
        assert_eq!(footprint.stride_bytes, 8);
        assert_eq!(footprint.counter, "r10");
        assert_eq!(footprint.induction_step, 4);
        assert_eq!(footprint.counter_step, 1);
    }

    #[test]
    fn an_indexed_arm_store_is_not_the_x86_rmw_role() {
        // ARM-shaped: a plain `str` indexed by the outer counter, with no
        // base-only RMW add at all.
        let steps = [
            dstep(1, "add", &["x9", "x9", "#0x1"]),
            dstep(2, "str", &["x6", "[x1, x9, lsl #3]"]),
        ];
        assert_eq!(decode_x86_rmw_footprint(&steps, "x9"), None);
    }

    #[test]
    fn a_second_memory_write_refuses_the_x86_rmw_role() {
        let steps = [
            dstep(1, "inc", &["r10"]),
            dstep(2, "add", &["qword ptr [rsi]", "r13"]),
            dstep(3, "mov", &["qword ptr [rdx]", "rax"]),
            dstep(4, "add", &["rsi", "0x8"]),
        ];
        assert_eq!(decode_x86_rmw_footprint(&steps, "r10"), None);
    }

    #[test]
    fn a_missing_pointer_induction_refuses_the_x86_rmw_role() {
        let steps = [
            dstep(1, "inc", &["r10"]),
            dstep(2, "add", &["qword ptr [rsi]", "r13"]),
        ];
        assert_eq!(decode_x86_rmw_footprint(&steps, "r10"), None);
    }

    #[test]
    fn a_mov_to_the_base_only_operand_is_not_an_rmw_add() {
        // A plain overwrite `mov qword ptr [rsi], r13` is not the RMW role.
        let steps = [
            dstep(1, "inc", &["r10"]),
            dstep(2, "mov", &["qword ptr [rsi]", "r13"]),
            dstep(3, "add", &["rsi", "0x8"]),
        ];
        assert_eq!(decode_x86_rmw_footprint(&steps, "r10"), None);
    }

    #[test]
    fn the_x86_madd_object_decodes_if_the_bench_is_present() {
        // Optional integration check: hermetic when `.bench` is absent (a
        // bench-free checkout) and asserts the decoded role when it is present.
        let path =
            crate::tools::guard::repo_root().join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let footprint = decode_x86_rmw_footprint(&steps, "R10")
            .expect("the x86 bignum_madd destination role must decode");
        assert_eq!(footprint.base, "rsi");
        assert_eq!(footprint.value_register, "r13");
        assert_eq!(footprint.stride_bytes, 8);
        assert_eq!(footprint.counter, "r10");
        let induction = &steps[footprint.induction_step - 1];
        assert_eq!(induction.mnemonic, "add");
        assert_eq!(
            induction.operands,
            vec!["rsi".to_string(), "0x8".to_string()]
        );
        let counter = &steps[footprint.counter_step - 1];
        assert_eq!(counter.mnemonic, "inc");
        assert_eq!(counter.operands, vec!["r10".to_string()]);
    }

    // --- XCII.318 muladd_const decoder tests --------------------------------

    fn astep(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address,
        }
    }

    /// The trimmed `bignum_muladd10` limb loop, matching the exposed analogue
    /// object (`mov r9d, 0xa`; loop head at 0x11, test at 0x29, branch to
    /// 0x11).  This is a synthetic step stream: the test needs no `.bench`.
    fn muladd10_steps() -> Vec<Step> {
        vec![
            astep(1, 0x0, "mov", &["rcx", "rdx"]),
            astep(2, 0x3, "test", &["rdi", "rdi"]),
            astep(3, 0x6, "je", &["22 <lbignum_muladd10_end>"]),
            astep(4, 0x8, "xor", &["r8", "r8"]),
            astep(5, 0xb, "mov", &["r9d", "0xa"]),
            astep(6, 0x11, "mov", &["rax", "qword ptr [rsi+r8*8]"]),
            astep(7, 0x15, "mul", &["r9"]),
            astep(8, 0x18, "add", &["rax", "rcx"]),
            astep(9, 0x1b, "mov", &["qword ptr [rsi+r8*8]", "rax"]),
            astep(10, 0x1f, "adc", &["rdx", "0x0"]),
            astep(11, 0x23, "mov", &["rcx", "rdx"]),
            astep(12, 0x26, "inc", &["r8"]),
            astep(13, 0x29, "cmp", &["r8", "rdi"]),
            astep(14, 0x2c, "jb", &["11 <lbignum_muladd10_loop>"]),
            astep(15, 0x2e, "mov", &["rax", "rcx"]),
            astep(16, 0x31, "ret", &[]),
        ]
    }

    #[test]
    fn the_muladd_const_plan_is_decoded_from_the_step_stream() {
        let steps = muladd10_steps();
        let plan = decode_muladd_const(&steps).expect("the muladd10 loop decodes");
        assert_eq!(plan.counter, "R8");
        assert_eq!(plan.base, "RSI");
        assert_eq!(plan.stride, 8);
        assert_eq!(plan.multiplier, 10);
        assert_eq!(plan.multiplier_register, "R9");
        assert_eq!(plan.carry, "RCX");
        assert_eq!(plan.accumulator, "RAX");
        assert_eq!(plan.high, "RDX");
        assert_eq!(plan.addend, "RDX");
        assert_eq!(plan.result, "RAX");
        assert_eq!(plan.load_step, 6);
        assert_eq!(plan.store_step, 9);
        assert_eq!(plan.mul_step, 7);
        assert_eq!(plan.inc_step, 12);
        assert_eq!(plan.test_step, 13);
        assert_eq!(plan.branch_step, 14);
    }

    #[test]
    fn the_multiplier_is_read_from_the_seeding_mov() {
        // A different small constant must be decoded, not assumed to be 10.
        let mut steps = muladd10_steps();
        steps[4].operands = vec!["r9".to_string(), "0x3".to_string()];
        let plan = decode_muladd_const(&steps).expect("the seed is read");
        assert_eq!(plan.multiplier, 3);
    }

    #[test]
    fn a_mov_only_body_refuses_the_muladd_const_plan() {
        // A bare load/store copy has no `mul`/`add`/`adc`: it must not decode.
        let steps = vec![
            astep(1, 0x0, "mov", &["rcx", "rdx"]),
            astep(2, 0x4, "mov", &["rax", "qword ptr [rsi+r8*8]"]),
            astep(3, 0x8, "mov", &["qword ptr [rsi+r8*8]", "rax"]),
            astep(4, 0xc, "mov", &["rax", "rcx"]),
            astep(5, 0xf, "ret", &[]),
        ];
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_missing_loop_back_branch_refuses_the_muladd_const_plan() {
        // The induction is present but the branch does not close the loop.
        let mut steps = muladd10_steps();
        steps.retain(|step| step.mnemonic != "jb");
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn the_x86_muladd10_object_decodes_if_the_bench_is_present() {
        // Optional integration check: hermetic without `.bench`, exact when it
        // is present.  The decoder must match the real trimmed object.
        let path = crate::tools::guard::repo_root()
            .join(".bench/s2n-bignum/x86/generic/bignum_muladd10.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let plan =
            decode_muladd_const(&steps).expect("the x86 bignum_muladd10 limb loop must decode");
        assert_eq!(plan.counter, "R8");
        assert_eq!(plan.base, "RSI");
        assert_eq!(plan.stride, 8);
        assert_eq!(plan.multiplier, 10);
        assert_eq!(plan.multiplier_register, "R9");
        assert_eq!(plan.carry, "RCX");
        assert_eq!(plan.addend, "RDX");
        assert_eq!(plan.result, "RAX");
        // XCII.321: the answer gate accepts the real object's single-store
        // footprint.
        assert_eq!(decode_muladd_const_answer(&steps), Some(plan));
    }

    #[test]
    fn the_muladd_answer_gate_accepts_the_single_store_footprint() {
        let plan = decode_muladd_const_answer(&muladd10_steps())
            .expect("one decoded destination store is the answer shape");
        assert_eq!(plan.store_step, 9);
    }

    #[test]
    fn the_muladd_answer_gate_refuses_an_unexpected_memory_write() {
        // A write to a different region, outside the loop, decodes as the limb
        // loop but is not the single destination store the answer path requires.
        // It is placed after the loop so it does not disturb the inner carry
        // chain; the answer gate must still refuse the two-write footprint.
        let mut steps = muladd10_steps();
        steps.push(astep(17, 0x33, "add", &["qword ptr [rdi]", "rax"]));
        assert!(
            decode_muladd_const(&steps).is_some(),
            "the limb loop still decodes"
        );
        assert_eq!(decode_muladd_const_answer(&steps), None);
    }

    #[test]
    fn the_muladd_decoder_refuses_a_stride_mismatch() {
        // XCII.342 negative control: the limb load names stride 8 but the
        // destination store names stride 4.  The decoder requires the store to
        // reuse the load's index and scale, so this is not the per-limb shape;
        // the answer gate must refuse it too.
        let mut steps = muladd10_steps();
        let load = steps
            .iter_mut()
            .find(|step| step.index == 6)
            .expect("the limb load is step 6");
        load.operands[1] = "qword ptr [rsi+r8*4]".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
        assert_eq!(decode_muladd_const_answer(&steps), None);
    }

    #[test]
    fn the_muladd_answer_gate_refuses_a_second_destination_store() {
        // A second store to the same indexed destination is refused by the
        // decoder; the answer gate must not admit it either.
        let mut steps = muladd10_steps();
        steps.insert(10, astep(10, 0x1f, "mov", &["qword ptr [rsi+r8*8]", "rax"]));
        assert_eq!(decode_muladd_const(&steps), None);
        assert_eq!(decode_muladd_const_answer(&steps), None);
    }

    // --- XCII.346 adversarial mutations: the decoder must fail closed -------

    fn find_step_mut(steps: &mut [Step], index: usize) -> &mut Step {
        steps
            .iter_mut()
            .find(|step| step.index == index)
            .expect("the step is present")
    }

    #[test]
    fn an_intervening_write_to_the_multiplier_refuses_the_muladd_plan() {
        // The multiplier register is written exactly once, by its pre-head seed;
        // an extra write inside the loop is a clobber.
        let mut steps = muladd10_steps();
        steps.insert(7, astep(7, 0x17, "mov", &["r9", "r8"]));
        assert_eq!(decode_muladd_const(&steps), None);
        assert_eq!(decode_muladd_const_answer(&steps), None);
    }

    #[test]
    fn a_wrong_stride_limb_load_refuses_the_muladd_plan() {
        // A positive-but-wrong stride (`*4`) is not one 8-byte limb.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 6).operands[1] = "qword ptr [rsi+r8*4]".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_partial_width_limb_load_refuses_the_muladd_plan() {
        // `eax` loads only half of the limb register RAX.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 6).operands[0] = "eax".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_partial_width_limb_store_refuses_the_muladd_plan() {
        // `eax` stores only half of the limb register RAX.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 9).operands[1] = "eax".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn an_off_by_one_loop_bound_refuses_the_muladd_plan() {
        // `jbe` continues while `counter <= bound`: one extra iteration.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 14).mnemonic = "jbe".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_non_below_loop_branch_refuses_the_muladd_plan() {
        // A non-equality / non-below branch names a different loop condition.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 14).mnemonic = "jne".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_wrong_carry_source_refuses_the_muladd_plan() {
        // The low `add` must read the running carry; reading the high word
        // leaves the carry update `mov rcx, rdx` unmatched.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 8).operands[1] = "rdx".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_wrong_adc_consumer_refuses_the_muladd_plan() {
        // The high consumer no longer reads RDX: the `mul` halves are wrong.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 10).operands[0] = "rbx".to_string();
        find_step_mut(&mut steps, 11).operands[1] = "rbx".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_second_destination_store_refuses_the_muladd_plan() {
        // A second store to the same indexed destination is two stores, not the
        // single per-limb write.
        let mut steps = muladd10_steps();
        steps.insert(11, astep(11, 0x23, "mov", &["qword ptr [rsi+r8*8]", "rax"]));
        assert_eq!(decode_muladd_const(&steps), None);
        assert_eq!(decode_muladd_const_answer(&steps), None);
    }

    #[test]
    fn a_non_rdx_rax_low_half_refuses_the_muladd_plan() {
        // The low consumer reads RBX, not the `mul` low half RAX.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 6).operands[0] = "rbx".to_string();
        find_step_mut(&mut steps, 8).operands[0] = "rbx".to_string();
        find_step_mut(&mut steps, 9).operands[1] = "rbx".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn consuming_rax_as_the_high_word_refuses_the_muladd_plan() {
        // The high consumer reads RAX (the low half), not the `mul` high half.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 10).operands[0] = "rax".to_string();
        find_step_mut(&mut steps, 11).operands[1] = "rax".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_clobbered_pointer_base_refuses_the_muladd_plan() {
        // The indexed base is never written between setup and the limb access.
        let mut steps = muladd10_steps();
        steps.insert(6, astep(6, 0x11, "mov", &["rsi", "r8"]));
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_counter_stepped_outside_the_tail_refuses_the_muladd_plan() {
        // The counter is stepped only by the tail `inc`; a second `inc` inside
        // the body is a different induction.
        let mut steps = muladd10_steps();
        steps.insert(6, astep(6, 0x11, "inc", &["r8"]));
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_bound_clobbered_inside_the_loop_refuses_the_muladd_plan() {
        // The compare bound is not written inside the loop.
        let mut steps = muladd10_steps();
        steps.insert(7, astep(7, 0x17, "mov", &["rdi", "r8"]));
        assert_eq!(decode_muladd_const(&steps), None);
    }

    // --- XCII.344 ARM Montgomery-reduction decoder --------------------------

    /// The ARM `bignum_montredc` step stream, transcribed from the object's
    /// disassembly (addresses and operands verbatim, branch labels elided to the
    /// hex target the decoder reads).
    #[allow(clippy::vec_init_then_push)]
    fn montredc_steps() -> Vec<Step> {
        let mut steps: Vec<Step> = Vec::new();
        let mut push = |i: usize, a: i64, m: &str, o: &[&str]| {
            steps.push(astep(i, a, m, o));
        };
        push(1, 0x0, "cbz", &["x0", "0x150 <lbignum_montredc_end>"]);
        push(2, 0x4, "ldr", &["x13", "[x4]"]);
        push(3, 0x8, "lsl", &["x6", "x13", "#0x2"]);
        push(4, 0xc, "sub", &["x6", "x13", "x6"]);
        push(5, 0x10, "eor", &["x6", "x6", "#0x2"]);
        push(6, 0x14, "mov", &["x7", "#0x1"]);
        push(7, 0x18, "madd", &["x7", "x13", "x6", "x7"]);
        push(8, 0x1c, "mul", &["x8", "x7", "x7"]);
        push(9, 0x20, "madd", &["x6", "x7", "x6", "x6"]);
        push(10, 0x24, "mul", &["x7", "x8", "x8"]);
        push(11, 0x28, "madd", &["x6", "x8", "x6", "x6"]);
        push(12, 0x2c, "mul", &["x8", "x7", "x7"]);
        push(13, 0x30, "madd", &["x6", "x7", "x6", "x6"]);
        push(14, 0x34, "madd", &["x6", "x8", "x6", "x6"]);
        push(15, 0x38, "cmp", &["x2", "x0"]);
        push(16, 0x3c, "csel", &["x8", "x0", "x2", "hs"]);
        push(17, 0x40, "mov", &["x7", "xzr"]);
        push(18, 0x44, "cbz", &["x8", "0x64 <lbignum_montredc_padloop>"]);
        push(19, 0x48, "ldr", &["x13", "[x3, x7, lsl #3]"]);
        push(20, 0x4c, "str", &["x13", "[x1, x7, lsl #3]"]);
        push(21, 0x50, "add", &["x7", "x7", "#0x1"]);
        push(22, 0x54, "cmp", &["x7", "x8"]);
        push(23, 0x58, "b.lo", &["0x48 <lbignum_montredc_copyloop>"]);
        push(24, 0x5c, "cmp", &["x7", "x0"]);
        push(25, 0x60, "b.hs", &["0x74 <lbignum_montredc_initialized>"]);
        push(26, 0x64, "str", &["xzr", "[x1, x7, lsl #3]"]);
        push(27, 0x68, "add", &["x7", "x7", "#0x1"]);
        push(28, 0x6c, "cmp", &["x7", "x0"]);
        push(29, 0x70, "b.lo", &["0x64 <lbignum_montredc_padloop>"]);
        push(30, 0x74, "mov", &["x14", "xzr"]);
        push(
            31,
            0x78,
            "cbz",
            &["x5", "0x108 <lbignum_montredc_corrective>"],
        );
        push(32, 0x7c, "mov", &["x7", "xzr"]);
        push(33, 0x80, "ldr", &["x11", "[x1]"]);
        push(34, 0x84, "mul", &["x9", "x11", "x6"]);
        push(35, 0x88, "ldr", &["x13", "[x4]"]);
        push(36, 0x8c, "mul", &["x12", "x9", "x13"]);
        push(37, 0x90, "umulh", &["x10", "x9", "x13"]);
        push(38, 0x94, "adds", &["x11", "x11", "x12"]);
        push(39, 0x98, "mov", &["x8", "#0x1"]);
        push(40, 0x9c, "sub", &["x13", "x0", "#0x1"]);
        push(41, 0xa0, "cbz", &["x13", "0xd4 <lbignum_montredc_montend>"]);
        push(42, 0xa4, "ldr", &["x13", "[x4, x8, lsl #3]"]);
        push(43, 0xa8, "ldr", &["x11", "[x1, x8, lsl #3]"]);
        push(44, 0xac, "mul", &["x12", "x9", "x13"]);
        push(45, 0xb0, "adcs", &["x11", "x11", "x10"]);
        push(46, 0xb4, "umulh", &["x10", "x9", "x13"]);
        push(47, 0xb8, "adc", &["x10", "x10", "xzr"]);
        push(48, 0xbc, "adds", &["x11", "x11", "x12"]);
        push(49, 0xc0, "sub", &["x12", "x8", "#0x1"]);
        push(50, 0xc4, "str", &["x11", "[x1, x12, lsl #3]"]);
        push(51, 0xc8, "add", &["x8", "x8", "#0x1"]);
        push(52, 0xcc, "sub", &["x13", "x8", "x0"]);
        push(
            53,
            0xd0,
            "cbnz",
            &["x13", "0xa4 <lbignum_montredc_montloop>"],
        );
        push(54, 0xd4, "adcs", &["x10", "x10", "x14"]);
        push(55, 0xd8, "adc", &["x14", "xzr", "xzr"]);
        push(56, 0xdc, "add", &["x8", "x8", "x7"]);
        push(57, 0xe0, "cmp", &["x8", "x2"]);
        push(58, 0xe4, "b.hs", &["0xf4 <lbignum_montredc_offtheend>"]);
        push(59, 0xe8, "ldr", &["x13", "[x3, x8, lsl #3]"]);
        push(60, 0xec, "adds", &["x10", "x10", "x13"]);
        push(61, 0xf0, "adc", &["x14", "x14", "xzr"]);
        push(62, 0xf4, "sub", &["x8", "x0", "#0x1"]);
        push(63, 0xf8, "str", &["x10", "[x1, x8, lsl #3]"]);
        push(64, 0xfc, "add", &["x7", "x7", "#0x1"]);
        push(65, 0x100, "cmp", &["x7", "x5"]);
        push(66, 0x104, "b.lo", &["0x80 <lbignum_montredc_outerloop>"]);
        push(67, 0x108, "negs", &["x8", "xzr"]);
        push(68, 0x10c, "ldr", &["x13", "[x1, x8, lsl #3]"]);
        push(69, 0x110, "ldr", &["x11", "[x4, x8, lsl #3]"]);
        push(70, 0x114, "sbcs", &["xzr", "x13", "x11"]);
        push(71, 0x118, "add", &["x8", "x8", "#0x1"]);
        push(72, 0x11c, "sub", &["x13", "x8", "x0"]);
        push(
            73,
            0x120,
            "cbnz",
            &["x13", "0x10c <lbignum_montredc_cmploop>"],
        );
        push(74, 0x124, "sbcs", &["xzr", "x14", "xzr"]);
        push(75, 0x128, "csetm", &["x14", "hs"]);
        push(76, 0x12c, "negs", &["x8", "xzr"]);
        push(77, 0x130, "ldr", &["x13", "[x1, x8, lsl #3]"]);
        push(78, 0x134, "ldr", &["x11", "[x4, x8, lsl #3]"]);
        push(79, 0x138, "and", &["x11", "x11", "x14"]);
        push(80, 0x13c, "sbcs", &["x13", "x13", "x11"]);
        push(81, 0x140, "str", &["x13", "[x1, x8, lsl #3]"]);
        push(82, 0x144, "add", &["x8", "x8", "#0x1"]);
        push(83, 0x148, "sub", &["x13", "x8", "x0"]);
        push(
            84,
            0x14c,
            "cbnz",
            &["x13", "0x130 <lbignum_montredc_corrloop>"],
        );
        push(85, 0x150, "ret", &[]);
        steps
    }

    #[test]
    fn the_montredc_plan_is_decoded_from_the_step_stream() {
        let steps = montredc_steps();
        let plan = decode_montredc(&steps).expect("the ARM montredc shape decodes");
        assert_eq!(plan.outer_counter, "X7");
        assert_eq!(plan.outer_bound, "X5");
        assert_eq!(plan.inner_counter, "X8");
        assert_eq!(plan.length, "X0");
        assert_eq!(plan.dest_base, "X1");
        assert_eq!(plan.source_base, "X3");
        assert_eq!(plan.modulus_base, "X4");
        assert_eq!(plan.carry, "X14");
        assert_eq!(plan.multiplier, "X9");
        assert_eq!(plan.inverse, "X6");
        assert_eq!(plan.high, "X10");
        assert_eq!(plan.accumulator, "X11");
        assert_eq!(plan.outer_head, 0x80);
        assert_eq!(plan.outer_test, 0x100);
        assert_eq!(plan.outer_store_address, 0xf8);
        assert_eq!(plan.inner_head, 0xa4);
        assert_eq!(plan.inner_test, 0xcc);
        assert_eq!(plan.inner_store_address, 0xc4);
        assert_eq!(plan.copy_head, 0x48);
        assert_eq!(plan.copy_test, 0x54);
        assert_eq!(plan.pad_head, 0x64);
        assert_eq!(plan.pad_test, 0x6c);
        assert_eq!(plan.corrective_head, 0x10c);
        assert_eq!(plan.corrective_test, 0x11c);
    }

    #[test]
    fn a_stream_without_the_shifted_store_refuses_the_montredc_plan() {
        // Move the shifted store's index onto the inner counter: the `j - 1`
        // window is the role the decoder keys on, so this is not the shape.
        let mut steps = montredc_steps();
        let store = steps
            .iter_mut()
            .find(|s| {
                s.mnemonic == "str" && s.operands.get(1) == Some(&"[x1, x12, lsl #3]".to_string())
            })
            .expect("the shifted store is present");
        store.operands[1] = "[x1, x8, lsl #3]".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_stream_without_the_outer_loop_refuses_the_montredc_plan() {
        // Remove the outer loop-back branch: the inner Montgomery loop remains,
        // but nothing nests it, so the reduction shape is not decoded.
        let mut steps = montredc_steps();
        steps.retain(|s| !(s.mnemonic == "b.lo" && s.address == 0x104));
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_flat_copy_body_refuses_the_montredc_plan() {
        // A bare copy loop with no `umulh`/Montgomery window must not decode.
        let steps = vec![
            astep(1, 0x0, "ldr", &["x13", "[x3, x7, lsl #3]"]),
            astep(2, 0x4, "str", &["x13", "[x1, x7, lsl #3]"]),
            astep(3, 0x8, "add", &["x7", "x7", "#0x1"]),
            astep(4, 0xc, "cmp", &["x7", "x0"]),
            astep(5, 0x10, "b.lo", &["0x0 <copy>"]),
            astep(6, 0x14, "ret", &[]),
        ];
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn the_arm_montredc_object_decodes_if_the_bench_is_present() {
        // Optional integration check: hermetic without `.bench`, exact when it is
        // present.  The decoder must match the real ARM object.
        let path = crate::tools::guard::repo_root()
            .join(".bench/s2n-bignum/arm/generic/bignum_montredc.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("arm")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let plan =
            decode_montredc(&steps).expect("the ARM bignum_montredc Montgomery shape must decode");
        assert_eq!(plan.outer_counter, "X7");
        assert_eq!(plan.outer_bound, "X5");
        assert_eq!(plan.length, "X0");
        assert_eq!(plan.dest_base, "X1");
        assert_eq!(plan.source_base, "X3");
        assert_eq!(plan.modulus_base, "X4");
        assert_eq!(plan.carry, "X14");
        assert_eq!(plan.multiplier, "X9");
        assert_eq!(plan.inverse, "X6");
        assert_eq!(plan.outer_head, 0x80);
        assert_eq!(plan.outer_test, 0x100);
    }

    // --- XCII.346 adversarial mutations: the Montgomery decode fails closed ---

    fn find_mont_step_mut<'a>(steps: &'a mut [Step], address: i64, mnemonic: &str) -> &'a mut Step {
        steps
            .iter_mut()
            .find(|step| step.address == address && step.mnemonic == mnemonic)
            .expect("the step is present")
    }

    #[test]
    fn an_intervening_write_to_the_montgomery_inverse_refuses_the_plan() {
        // The inverse `w` is a precomputed constant; a write inside the outer
        // body breaks its reaching definition.
        let mut steps = montredc_steps();
        steps.insert(34, astep(86, 0x84, "mov", &["x6", "x9"]));
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_wrong_shift_amount_refuses_the_montredc_plan() {
        // The shifted store index is `inner_counter - 1`, not `- 2`.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0xc0, "sub").operands[2] = "#0x2".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_wrong_stride_limb_access_refuses_the_montredc_plan() {
        // `lsl #2` is not one 8-byte limb.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0xa4, "ldr").operands[1] = "[x4, x8, lsl #2]".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_w_width_limb_access_refuses_the_montredc_plan() {
        // `w13` loads only 32 bits of a 64-bit limb.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0xa4, "ldr").operands[0] = "w13".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn an_inverted_inner_branch_refuses_the_montredc_plan() {
        // `cbz` instead of `cbnz` changes the counted-loop trip condition.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0xd0, "cbnz").mnemonic = "cbz".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_wrong_outer_branch_refuses_the_montredc_plan() {
        // The up-counted outer loop is `b.lo`; `b.hs` is a different condition.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0x104, "b.lo").mnemonic = "b.hs".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_modulus_aliasing_the_destination_refuses_the_montredc_plan() {
        // The modulus, source and destination must be distinct arrays.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0xa4, "ldr").operands[1] = "[x1, x8, lsl #3]".to_string();
        assert_eq!(decode_montredc(&steps), None);
    }

    #[test]
    fn a_bound_clobbered_inside_the_outer_loop_refuses_the_montredc_plan() {
        // The outer compare bound is not written inside the body.
        let mut steps = montredc_steps();
        steps.insert(34, astep(86, 0x84, "mov", &["x5", "x7"]));
        assert_eq!(decode_montredc(&steps), None);
    }

    // --- XCII.291 role-X fallback tests ------------------------------------

    /// A nested ARM `bignum_madd`-shaped decode whose only destination write is
    /// base-only (`str x6, [x1]`), i.e. with no indexed store at all.
    fn arm_stream_with_base_only_store() -> Vec<Step> {
        let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, x8, xzr\n\
  6c: subs x10, x10, #0x1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
        parse_disassembly(text)
    }

    // --- XCII.482 loop identity when a register carries two counters ------

    /// A nested x86 loop where the same register (`rbx`) is updated by a
    /// unit step in both the enclosing outer loop and the contained inner loop.
    /// This is the schedule shape that made `loop_of_counter` return the same
    /// (innermost) loop for both counters.
    fn reused_register_nested_steps() -> Vec<Step> {
        // x86 branch operands name the pre-trim address, so each target is the
        // decoded address plus `X86_TRIM_BYTES` (4).
        vec![
            astep(1, 0x0, "mov", &["rbx", "rdi"]),
            astep(2, 0x3, "xor", &["rax", "rax"]),
            astep(3, 0x6, "xor", &["rdx", "rdx"]), // outer header
            astep(4, 0x9, "dec", &["rbx"]),        // outer unit update
            astep(5, 0xc, "mov", &["rcx", "rbx"]),
            astep(6, 0xf, "add", &["rax", "rcx"]), // inner header
            astep(7, 0x12, "dec", &["rbx"]),       // inner unit update
            astep(8, 0x15, "jne", &["0x13 <inner>"]),
            astep(9, 0x17, "cmp", &["rbx", "rsi"]),
            astep(10, 0x1a, "jb", &["0xa <outer>"]),
            astep(11, 0x1d, "ret", &[]),
        ]
    }

    #[test]
    fn a_reused_counter_register_selects_the_nested_loop_pair() {
        // `rbx` advances both loops.  The pair must be chosen by CFG region
        // containment: a strictly smaller inner body inside the outer body, with
        // distinct headers -- never the same innermost loop for both.
        let steps = reused_register_nested_steps();
        let graph = crate::tools::cfg::build(&steps, "x86");
        let (outer, inner) = nested_loops_for_counters(&graph, &steps, "x86", "rbx", "rbx")
            .expect("the nested pair is present");
        assert_ne!(outer.header, inner.header, "the headers must differ");
        assert_ne!(inner.body, outer.body, "the inner body must be strict");
        assert!(
            inner.body.is_subset(&outer.body),
            "the inner body must lie inside the outer body"
        );
        assert!(
            outer.body.len() > inner.body.len(),
            "the outer region must be the larger one"
        );
        // The selected regions are the decoded outer header (step 3) and inner
        // header (step 6), not the same loop twice.
        assert_eq!(graph.blocks[outer.header].start, 2);
        assert_eq!(graph.blocks[inner.header].start, 5);
    }

    /// Two disjoint self-loops, each updating `rbx`; neither contains the other.
    fn disjoint_reused_counter_steps() -> Vec<Step> {
        vec![
            astep(1, 0x0, "dec", &["rbx"]),
            astep(2, 0x3, "jne", &["0x4 <a>"]),
            astep(3, 0x6, "dec", &["rbx"]),
            astep(4, 0x9, "jne", &["0xa <b>"]),
            astep(5, 0xc, "ret", &[]),
        ]
    }

    #[test]
    fn a_reused_counter_register_without_nesting_is_refused() {
        // Both loops update the same register but neither region contains the
        // other, so there is no (outer, inner) pair and no shared header may be
        // accepted in its place.
        let steps = disjoint_reused_counter_steps();
        match OuterIndexRelation::derive(&steps, "x86", "rbx", "rbx") {
            Err(OuterCompositionRefusal::InnerNotNested { outer, inner }) => {
                assert_eq!(outer, "rbx");
                assert_eq!(inner, "rbx");
            }
            other => panic!("disjoint loops must refuse with InnerNotNested, got {other:?}"),
        }
    }

    #[test]
    fn a_reused_counter_label_is_recovered_from_the_outer_loop_induction() {
        // The caller labels both counters `rbx`, but only the inner loop advances
        // `rbx`; the outer loop's own unit-stride induction is `inc r10`.  The
        // recovery must return the outer loop's actual induction, not the reused
        // label.
        let steps = vec![
            astep(1, 0x0, "mov", &["rbx", "rdi"]),
            astep(2, 0x3, "xor", &["rax", "rax"]),
            astep(3, 0x6, "inc", &["r10"]), // outer header + unit update
            astep(4, 0x9, "xor", &["rdx", "rdx"]),
            astep(5, 0xc, "mov", &["rcx", "r10"]),
            astep(6, 0xf, "add", &["rax", "rcx"]), // inner header
            astep(7, 0x12, "dec", &["rbx"]),       // inner unit update
            astep(8, 0x15, "jne", &["0x13 <inner>"]),
            astep(9, 0x17, "cmp", &["r10", "rsi"]),
            astep(10, 0x1a, "jb", &["0xa <outer>"]),
            astep(11, 0x1d, "ret", &[]),
        ];
        let graph = crate::tools::cfg::build(&steps, "x86");
        let (outer, inner) = nested_loops_for_counters(&graph, &steps, "x86", "rbx", "rbx")
            .expect("the nested pair is present");
        assert_eq!(
            outer_induction_counter(&graph, &steps, "x86", outer, inner),
            Some("r10".to_string())
        );
    }

    #[test]
    fn an_arm_stream_with_a_base_only_store_still_refuses_the_indexed_store() {
        // The role-X fallback is x86-specific.  An ARM-shaped nested loop whose
        // destination write is base-only must still refuse at the store stage;
        // it must not fall through to the x86 pointer-stride decoder.
        let steps = arm_stream_with_base_only_store();
        match OuterIndexRelation::derive(&steps, "arm", "x9", "x10") {
            Err(OuterCompositionRefusal::NoIndexedStore { counter }) => {
                assert_eq!(counter, "x9");
            }
            other => panic!("the ARM path must refuse with NoIndexedStore, got {other:?}"),
        }
    }

    #[test]
    fn the_x86_madd_object_reaches_past_the_store_stage_if_the_bench_is_present() {
        // Decode the live x86 object and drive the outer-index derivation with
        // the route's counters.  The role-X fallback must move the refusal past
        // the store stage; a later named gap (e.g. `IndexSumNotConstant`) is the
        // expected outcome.  Skips cleanly when `.bench` is absent.
        let path =
            crate::tools::guard::repo_root().join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let result = OuterIndexRelation::derive(&steps, "x86", "r10", "rbx");
        assert!(
            !matches!(result, Err(OuterCompositionRefusal::NoIndexedStore { .. })),
            "the role-X fallback must move the refusal past the store stage, got {result:?}"
        );
    }

    // --- XCII.292 x86 inner operand loads and post-increment -----------------

    #[test]
    fn the_x86_indexed_inner_load_exposes_its_base_index_and_scale() {
        assert_eq!(
            parse_x86_memory_operand("qword ptr [r11 + rbx*8]"),
            Some(("r11".to_string(), Some(("rbx".to_string(), 8))))
        );
        // The disassembler may emit the scale first (`8*rbx`).
        assert_eq!(
            parse_x86_memory_operand("qword ptr [r11 + 8*rbx]"),
            Some(("r11".to_string(), Some(("rbx".to_string(), 8))))
        );
    }

    #[test]
    fn the_x86_base_only_inner_load_has_no_index() {
        assert_eq!(
            parse_x86_memory_operand("qword ptr [r12]"),
            Some(("r12".to_string(), None))
        );
    }

    #[test]
    fn the_x86_memory_parser_ignores_displacement_and_rejects_other_forms() {
        // A numeric displacement does not name a limb index.
        assert_eq!(
            parse_x86_memory_operand("qword ptr [r11 + 8*rbx + 0x10]"),
            Some(("r11".to_string(), Some(("rbx".to_string(), 8))))
        );
        assert_eq!(
            parse_x86_memory_operand("qword ptr [r12 + 0x8]"),
            Some(("r12".to_string(), None))
        );
        // ARM memory syntax and non-`qword ptr` operands are rejected.
        assert_eq!(parse_x86_memory_operand("[x1, x9, lsl #3]"), None);
        assert_eq!(parse_x86_memory_operand("rbx*8"), None);
        assert_eq!(parse_x86_memory_operand("qword ptr [rax + rbx]"), None);
    }

    #[test]
    fn a_separate_add_is_recognised_as_the_x86_pointer_post_increment() {
        let body = [
            dstep(1, "add", &["r13", "rax"]),
            dstep(2, "add", &["r12", "0x8"]),
            dstep(3, "dec", &["rbx"]),
        ];
        assert_eq!(x86_post_increment_stride(&body, "r12"), Some(1));
        assert_eq!(x86_post_increment_stride(&body, "r13"), None);
        // A non-limb stride is not a post-increment.
        let odd = [dstep(1, "add", &["r12", "0x4"])];
        assert_eq!(x86_post_increment_stride(&odd, "r12"), None);
    }

    #[test]
    fn the_arm_inner_loads_are_not_parsed_as_x86_memory() {
        // The x86 parser must not accept the ARM memory form, and the ARM path
        // must keep working: the existing ARM stream still refuses at the store.
        assert_eq!(parse_x86_memory_operand("[x14]"), None);
        let steps = arm_stream_with_base_only_store();
        assert!(matches!(
            OuterIndexRelation::derive(&steps, "arm", "x9", "x10"),
            Err(OuterCompositionRefusal::NoIndexedStore { .. })
        ));
    }

    #[test]
    fn the_x86_madd_object_recognises_the_two_inner_loads_if_the_bench_is_present() {
        // After the x86 load forms are recognised the inner body has two operand
        // loads, so the "decoded 0" refusal must be gone.  A later named gap is
        // the expected outcome.  Skips cleanly when `.bench` is absent.
        let path =
            crate::tools::guard::repo_root().join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let result = OuterIndexRelation::derive(&steps, "x86", "r10", "rbx");
        assert!(
            !matches!(
                result,
                Err(OuterCompositionRefusal::IndexSumNotConstant { .. })
            ),
            "the two inner operand loads must be decoded, got {result:?}"
        );
    }

    // --- T11.89.23 two-operand address sequence ------------------------------

    /// The exact `mov`/`add` sequence the substitution operator emits in place
    /// of `lea x,[rcx+8*a]` and `lea y,[r9+8*d-8]` (`log2(8) = 3` doublings).
    fn substitution_address_sequence() -> Vec<Step> {
        vec![
            dstep(1, "mov", &["rax", "r10"]),
            dstep(2, "sub", &["rax", "r8"]),
            dstep(3, "cmovc", &["rax", "r15"]),
            dstep(4, "mov", &["rbx", "rbp"]),
            dstep(5, "cmp", &["r10", "rbp"]),
            dstep(6, "cmovc", &["rbx", "r10"]),
            dstep(7, "mov", &["rdx", "r10"]),
            dstep(8, "sub", &["rdx", "rbx"]),
            dstep(9, "sub", &["rbx", "rax"]),
            // `lea x,[rcx+8*a]` -> mov x,a; add x,x ×3; add x,rcx
            dstep(10, "mov", &["r12", "rax"]),
            dstep(11, "add", &["r12", "r12"]),
            dstep(12, "add", &["r12", "r12"]),
            dstep(13, "add", &["r12", "r12"]),
            dstep(14, "add", &["r12", "rcx"]),
            // `lea y,[r9+8*d-8]` -> mov y,d; add y,y ×3; add y,r9; add y,-8
            dstep(15, "mov", &["r11", "rdx"]),
            dstep(16, "add", &["r11", "r11"]),
            dstep(17, "add", &["r11", "r11"]),
            dstep(18, "add", &["r11", "r11"]),
            dstep(19, "add", &["r11", "r9"]),
            dstep(20, "add", &["r11", "0xfffffffffffffff8"]),
        ]
    }

    fn tracker_over(setup: &[Step]) -> IndexTracker {
        let mut tracker = IndexTracker::default();
        tracker
            .indices
            .insert("r10".to_string(), LimbIndex::symbol("r10"));
        for step in setup {
            tracker.apply_setup(step);
        }
        tracker
    }

    #[test]
    fn the_two_operand_address_sequence_builds_the_same_lea_pointer() {
        let tracker = tracker_over(&substitution_address_sequence());
        // x = rcx + 8*a.  `a` (`rax`) is opaque after the `cmovc`, so the offset
        // is the frozen symbol, exactly what `lea x,[rcx+8*rax]` records.
        assert_eq!(
            tracker.pointers.get("r12"),
            Some(&("rcx".to_string(), LimbIndex::symbol("rax"))),
            "mov/add builds the `lea [rcx+8*a]` pointer"
        );
        // y = r9 + 8*d - 8, with d frozen at the `mov` as `r10 - rbx`.
        let expected_y = LimbIndex::symbol("r10")
            .sub(&LimbIndex::symbol("rbx"))
            .add(&LimbIndex::constant(-1));
        assert_eq!(
            tracker.pointers.get("r11"),
            Some(&("r9".to_string(), expected_y)),
            "mov/add builds the `lea [r9+8*d-8]` pointer"
        );
        assert_eq!(tracker.indices.get("r12"), Some(&LimbIndex::zero()));
        assert_eq!(tracker.indices.get("r11"), Some(&LimbIndex::zero()));
    }

    #[test]
    fn a_mov_prefix_and_an_immediate_add_are_recognised() {
        // `mov dst,src; add dst,imm`: src is the base, the immediate the byte
        // displacement (two limbs).
        let mut tracker = IndexTracker::default();
        for step in [
            dstep(1, "mov", &["r12", "rax"]),
            dstep(2, "add", &["r12", "0x10"]),
        ] {
            tracker.apply_setup(&step);
        }
        assert_eq!(
            tracker.pointers.get("r12"),
            Some(&("rax".to_string(), LimbIndex::constant(2))),
            "the immediate is the displacement in limbs"
        );
        // A non-limb displacement is not a representable pointer.
        let mut odd = IndexTracker::default();
        for step in [
            dstep(1, "mov", &["r12", "rax"]),
            dstep(2, "add", &["r12", "0x4"]),
        ] {
            odd.apply_setup(&step);
        }
        assert!(
            !odd.pointers.contains_key("r12"),
            "a sub-limb displacement keeps the conservative refusal"
        );
    }

    #[test]
    fn an_intervening_write_breaks_the_two_operand_chain() {
        // Three doublings then a partial base would form `lea`; but an
        // intervening write to the destination is not modelled, so no pointer
        // may be published.
        let mut tracker = IndexTracker::default();
        for step in [
            dstep(1, "mov", &["r12", "rax"]),
            dstep(2, "add", &["r12", "r12"]),
            dstep(3, "add", &["r12", "r12"]),
            dstep(4, "add", &["r12", "r12"]),
            dstep(5, "cmovc", &["r12", "r15"]),
            dstep(6, "add", &["r12", "rcx"]),
        ] {
            tracker.apply_setup(&step);
        }
        assert!(
            !tracker.pointers.contains_key("r12"),
            "an intervening write to the destination must break the chain"
        );
        // A second base register after the scaling is likewise refused.
        let mut two_base = IndexTracker::default();
        for step in [
            dstep(1, "mov", &["r12", "rax"]),
            dstep(2, "add", &["r12", "r12"]),
            dstep(3, "add", &["r12", "r12"]),
            dstep(4, "add", &["r12", "r12"]),
            dstep(5, "add", &["r12", "rcx"]),
            dstep(6, "add", &["r12", "r9"]),
        ] {
            two_base.apply_setup(&step);
        }
        assert!(
            !two_base.pointers.contains_key("r12"),
            "a second base register is not modelled"
        );
    }

    #[test]
    fn the_two_operand_substitution_object_derives_the_diagonal_if_the_bench_is_present() {
        // The end-to-end counterpart: the real substituted object (both `lea`s
        // replaced by `mov`/`add`) must let the outer relation see the two inner
        // operand loads and derive the same diagonal as the `lea` form. Skips
        // cleanly when `.bench` is absent.
        let path = crate::tools::guard::repo_root()
            .join(".bench/xcii464/obj/instruction_substitution_000.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let relation = OuterIndexRelation::derive(&steps, "x86", "r10", "rbx")
            .expect("the two-operand address sequence must yield the same inner operand loads");
        assert_eq!(
            relation.sum,
            LimbIndex::symbol("r10").add(&LimbIndex::constant(-1)),
            "the diagonal is the destination index `r10 - 1`"
        );
    }

    // --- XCII.306 positional offset -----------------------------------------

    #[test]
    fn the_x86_madd_object_derives_the_offset_diagonal_if_the_bench_is_present() {
        // XCII.306: the x86 role-X destination write lands at `r10 - 1`, so the
        // operand-index sum `r10 - 1` is accepted against the destination index,
        // not the bare counter.  The relation records the offset explicitly.
        // Skips cleanly when `.bench` is absent.
        let path =
            crate::tools::guard::repo_root().join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        match OuterIndexRelation::derive(&steps, "x86", "r10", "rbx") {
            Ok(relation) => {
                assert_eq!(relation.positional_exponent, "r10");
                assert_eq!(relation.positional_offset, -1);
                assert_eq!(
                    relation.sum,
                    LimbIndex::symbol("r10").add(&LimbIndex::constant(-1)),
                    "the diagonal is the destination index `r10 - 1`"
                );
            }
            other => assert!(
                !matches!(
                    other,
                    Err(OuterCompositionRefusal::IndexSumDoesNotMatchOuter { .. })
                ),
                "the `r10 - 1` diagonal must be accepted against the destination index, got {other:?}"
            ),
        }
    }

    // --- XCII.307 implicit x86 destination read ------------------------------

    #[test]
    fn an_x86_two_operand_alu_form_reads_its_destination() {
        for mnemonic in [
            "add", "adc", "sub", "sbb", "and", "or", "xor", "shl", "shr", "sar", "rol", "ror",
            "inc", "dec", "neg", "not",
        ] {
            assert!(
                destination_is_read(&dstep(1, mnemonic, &["r14", "rdx"]), "x86"),
                "x86 `{mnemonic}` reads its destination"
            );
        }
        assert!(destination_is_read(
            &dstep(1, "imul", &["r14", "rdx"]),
            "x86"
        ));
        assert!(!destination_is_read(
            &dstep(1, "imul", &["qword ptr [r12]"]),
            "x86"
        ));
    }

    #[test]
    fn an_x86_pure_write_does_not_read_its_destination() {
        for mnemonic in ["mov", "movabs", "lea", "pop", "movzx", "movsx", "setne"] {
            assert!(
                !destination_is_read(&dstep(1, mnemonic, &["r14", "rdx"]), "x86"),
                "x86 `{mnemonic}` writes its destination without reading it"
            );
        }
        // A repeated destination does not turn a pure write into a read on x86.
        assert!(!destination_is_read(
            &dstep(1, "mov", &["r14", "r14"]),
            "x86"
        ));
    }

    #[test]
    fn the_arm_repeated_source_still_marks_the_destination_read() {
        // ARM keeps the three-operand rule: read only when repeated as a source.
        assert!(destination_is_read(
            &dstep(1, "adcs", &["x6", "x6", "x8"]),
            "arm"
        ));
        assert!(!destination_is_read(
            &dstep(1, "add", &["x11", "x9", "#0x1"]),
            "arm"
        ));
        assert!(!destination_is_read(
            &dstep(1, "mov", &["x14", "x13"]),
            "arm"
        ));
    }

    #[test]
    fn the_x86_zeroing_idiom_is_a_pure_write_for_the_carried_scan() {
        // Decision (XCII.324): `xor r, r` writes zero without reading the old
        // value, so it is a pure write in the carried-state scan.  XCII.307 had
        // classified it as a read to keep the accumulator top word `r15` in the
        // carried pair; once the x86 chain's low word `r13` is decoded from the
        // `add`/`adc` triple the accumulator words are `r13`/`r14` and the
        // zeroed top `r15` is correctly excluded, matching the ARM `x8` top.
        // This does not conflict with the counter path: `classify_counter_update`
        // does not treat `xor` as a counter update, and `assignment_value`
        // independently records the zeroing idiom as assigning zero.
        let zeroing = dstep(1, "xor", &["r10", "r10"]);
        assert!(!destination_is_read(&zeroing, "x86"));
        assert!(
            crate::tools::arith_derive::sum::classify_counter_update(&zeroing, "x86").is_none(),
            "xor is not a classified counter update"
        );
    }

    #[test]
    fn the_x86_madd_decodes_the_three_word_accumulator_and_its_carried_pair_if_the_bench_is_present(
    ) {
        // XCII.324: the inner `add r13, rax` / `adc r14, rdx` / `adc r15, 0x0`
        // is a three-word x86 carry chain.  The low word `r13` is decoded from
        // the `add`/`adc` shape, not from the register spelling.  The carried
        // pair across the outer back edge is `r13`/`r14`; the top `r15` is
        // zeroed at the head and is not carried.  Skips cleanly when `.bench`
        // is absent.
        let path =
            crate::tools::guard::repo_root().join(".bench/s2n-bignum/x86/generic/bignum_madd.o");
        if !path.is_file() {
            return;
        }
        let steps = match disassemble(&path, None, Some("x86")) {
            Ok(steps) => steps,
            Err(_) => return,
        };
        let (accumulator, carried) = carried_state(&steps, "x86", "r10", "rbx")
            .expect("the x86 madd outer contract is decodable");
        assert_eq!(
            accumulator,
            vec!["r13".to_string(), "r14".to_string(), "r15".to_string()],
            "the inner carry-chain words, low to high"
        );
        let pair: Vec<String> = accumulator
            .iter()
            .filter(|word| carried.contains(word))
            .cloned()
            .collect();
        assert_eq!(pair, vec!["r13".to_string(), "r14".to_string()]);
        assert!(
            !carried.contains(&"r15".to_string()),
            "the zeroed top word is not carried, got {carried:?}"
        );
    }

    /// The `bignum_madd`-shaped ARM stream with the destination store changed
    /// from the base-only `str x6, [x1]` to the indexed `str x6, [x1, x9, lsl #3]`.
    fn arm_stream_with_indexed_store() -> Vec<Step> {
        let text = "\
0000000000000000 <bignum_madd>:\n\
   0: cbz x0, 0x90 <Lbignum_madd_end>\n\
   4: mov x6, xzr\n\
   8: mov x7, xzr\n\
   c: mov x9, xzr\n\
  10: ldr x8, [x1, x9, lsl #3]\n\
  14: adds x6, x6, x8\n\
  18: adcs x7, x7, xzr\n\
  1c: adc x8, xzr, xzr\n\
  20: add x11, x9, #0x1\n\
  24: cmp x11, x2\n\
  28: csel x12, x11, x2, lo\n\
  2c: subs x11, x11, x4\n\
  30: csel x11, x11, xzr, hs\n\
  34: subs x10, x12, x11\n\
  38: b.ls 0x74 <Lbignum_madd_innerend>\n\
  3c: lsl x14, x11, #3\n\
  40: add x14, x14, x3\n\
  44: sub x15, x9, x12\n\
  48: lsl x15, x15, #3\n\
  4c: add x15, x15, x5\n\
  50: ldr x11, [x14], #0x8\n\
  54: ldr x12, [x15, x10, lsl #3]\n\
  58: mul x13, x11, x12\n\
  5c: umulh x11, x11, x12\n\
  60: adds x6, x6, x13\n\
  64: adcs x7, x7, x11\n\
  68: adc x8, xzr, xzr\n\
  6c: subs x10, x10, #1\n\
  70: b.ne 0x50 <Lbignum_madd_innerloop>\n\
  74: str x6, [x1, x9, lsl #3]\n\
  78: mov x6, x7\n\
  7c: mov x7, x8\n\
  80: add x9, x9, #0x1\n\
  84: cmp x9, x0\n\
  88: b.lo 0x10 <Lbignum_madd_outerloop>\n\
  8c: mov x0, x6\n\
  90: ret\n";
        parse_disassembly(text)
    }

    #[test]
    fn the_arm_indexed_store_derives_a_zero_positional_offset() {
        // ARM regression: the indexed `str` writes `B^x9`, so the offset stays 0
        // and the exponent remains the atomic counter.
        let steps = arm_stream_with_indexed_store();
        let relation = OuterIndexRelation::derive(&steps, "arm", "x9", "x10")
            .expect("the ARM indexed store derives the diagonal");
        assert_eq!(relation.positional_exponent, "x9");
        assert_eq!(relation.positional_offset, 0);
        assert_eq!(relation.sum, LimbIndex::symbol("x9"));
    }

    #[test]
    fn an_inner_index_sum_that_misses_the_destination_is_refused() {
        // Perturb the `sub x15, x9, x12` pointer setup into an addition: the
        // operand indices now sum to `2*x12 + x9` while the destination index is
        // `x9`, so the refined check must still refuse with the exact mismatch.
        let mut steps = arm_stream_with_indexed_store();
        let step = steps
            .iter_mut()
            .find(|step| {
                step.mnemonic == "sub" && step.operands.first().map(String::as_str) == Some("x15")
            })
            .expect("the pointer-setup sub is present");
        step.mnemonic = "add".to_string();
        match OuterIndexRelation::derive(&steps, "arm", "x9", "x10") {
            Err(OuterCompositionRefusal::IndexSumDoesNotMatchOuter { sum, outer }) => {
                assert_eq!(sum, "2*x12 + x9");
                assert_eq!(outer, "x9");
            }
            other => panic!("an unmatched sum must be refused, got {other:?}"),
        }
    }

    // --- XCII.364 mutation acceptance: semantics-preserving variants ---------
    //
    // The refusal suite above proves the decoders fail closed on broken streams.
    // That metric alone is satisfied by a decoder that refuses everything, so
    // these tests drive the *same* `decode_*` entry points with
    // semantics-preserving transformations of a known-good stream and assert
    // acceptance.  Two transformations that are genuinely out of the decoders'
    // documented form are kept as negative results (refused, not weakened).

    /// Replace whole identifier tokens in an operand string.  A register
    /// permutation must rewrite the memory operands too, and a token match (not
    /// a substring match) keeps `r1` from rewriting `r10` or `r9` from
    /// rewriting `r9d`.
    fn renamed_operand(text: &str, map: &[(&str, &str)]) -> String {
        let mut out = String::with_capacity(text.len());
        let mut token = String::new();
        for c in text.chars() {
            if c.is_ascii_alphanumeric() {
                token.push(c);
            } else {
                if !token.is_empty() {
                    out.push_str(
                        map.iter()
                            .find(|(from, _)| *from == token.as_str())
                            .map(|(_, to)| *to)
                            .unwrap_or(token.as_str()),
                    );
                    token.clear();
                }
                out.push(c);
            }
        }
        if !token.is_empty() {
            out.push_str(
                map.iter()
                    .find(|(from, _)| *from == token.as_str())
                    .map(|(_, to)| *to)
                    .unwrap_or(token.as_str()),
            );
        }
        out
    }

    /// Apply one consistent register permutation to every operand of a stream.
    fn rename_registers(steps: &mut [Step], map: &[(&str, &str)]) {
        for step in steps.iter_mut() {
            for operand in step.operands.iter_mut() {
                *operand = renamed_operand(operand, map);
            }
        }
    }

    /// Renumber `index` to the stream position, as a real re-layout would.
    fn renumber(steps: Vec<Step>) -> Vec<Step> {
        steps
            .into_iter()
            .enumerate()
            .map(|(position, mut step)| {
                step.index = position + 1;
                step
            })
            .collect()
    }

    #[test]
    fn a_register_permutation_of_the_muladd_stream_is_accepted() {
        // Consistently rename every free register: counter, base, multiplier,
        // carry and bound.  The x86 `mul` fixes the accumulator to RAX and the
        // high half to RDX, so those are left alone, as is the addend source
        // RDX.  The renamed stream is the same limb loop.
        let mut steps = muladd10_steps();
        rename_registers(
            &mut steps,
            &[
                ("r8", "r10"),
                ("rsi", "r11"),
                ("r9", "r12"),
                ("r9d", "r12d"),
                ("rcx", "rbx"),
                ("rdi", "r13"),
            ],
        );
        let plan = decode_muladd_const(&steps)
            .expect("a consistent rename of the free registers is the same limb loop");
        assert_eq!(plan.counter, "R10");
        assert_eq!(plan.bound, "R13");
        assert_eq!(plan.base, "R11");
        assert_eq!(plan.multiplier_register, "R12");
        assert_eq!(plan.carry, "RBX");
        assert_eq!(plan.multiplier, 10);
        assert_eq!(plan.stride, 8);
        // The fixed roles the x86 `mul` requires are not renamed.
        assert_eq!(plan.accumulator, "RAX");
        assert_eq!(plan.high, "RDX");
        assert_eq!(plan.addend, "RDX");
        assert_eq!(plan.result, "RAX");
        assert_eq!(plan.load_step, 6);
        assert_eq!(plan.mul_step, 7);
        assert_eq!(plan.store_step, 9);
        // The answer gate admits the renamed single-store footprint too.
        assert_eq!(decode_muladd_const_answer(&steps), Some(plan));
    }

    #[test]
    fn a_register_permutation_of_the_montredc_stream_is_accepted() {
        // Consistently rename the array bases, the outer/inner counters, the
        // bound, the multiplier, the inverse and the carrying register.  Every
        // structural relationship (z0 loaded from the destination, the
        // `mul d, z0, w` chain, the shifted `j - 1` store) is preserved by an
        // injective rename, so the Montgomery shape decodes to the renamed
        // plan.
        let mut steps = montredc_steps();
        rename_registers(
            &mut steps,
            &[
                ("x1", "x19"),
                ("x3", "x20"),
                ("x4", "x21"),
                ("x5", "x22"),
                ("x7", "x23"),
                ("x8", "x24"),
                ("x9", "x25"),
                ("x6", "x26"),
                ("x14", "x27"),
            ],
        );
        let plan = decode_montredc(&steps)
            .expect("a consistent rename of the free registers is the same Montgomery shape");
        assert_eq!(plan.dest_base, "X19");
        assert_eq!(plan.source_base, "X20");
        assert_eq!(plan.modulus_base, "X21");
        assert_eq!(plan.outer_bound, "X22");
        assert_eq!(plan.outer_counter, "X23");
        assert_eq!(plan.inner_counter, "X24");
        assert_eq!(plan.multiplier, "X25");
        assert_eq!(plan.inverse, "X26");
        assert_eq!(plan.carry, "X27");
        // The unrenamed roles keep their names, and the loop addresses are the
        // same instructions.
        assert_eq!(plan.length, "X0");
        assert_eq!(plan.high, "X10");
        assert_eq!(plan.accumulator, "X11");
        assert_eq!(plan.outer_head, 0x80);
        assert_eq!(plan.inner_head, 0xa4);
        assert_eq!(plan.outer_test, 0x100);
    }

    #[test]
    fn an_independent_mov_rescheduled_across_the_counter_clear_is_accepted() {
        // Move the multiplier seed `mov r9d, 0xa` ahead of the counter clear
        // `xor r8, r8`.  Both run unconditionally on the loop path after the
        // `test`/`je` guard, use disjoint registers, and neither reads the flags
        // the other writes; the dataflow is unchanged, so the plan is identical.
        let mut steps = muladd10_steps();
        let clear = steps
            .iter()
            .position(|step| step.mnemonic == "xor")
            .expect("the counter clear is present");
        let seed = steps
            .iter()
            .position(|step| {
                step.mnemonic == "mov" && step.operands.first().map(String::as_str) == Some("r9d")
            })
            .expect("the multiplier seed is present");
        assert_eq!(
            seed,
            clear + 1,
            "the seed follows the clear in the base stream"
        );
        steps.swap(clear, seed);
        // Lay the swapped pair out at consecutive addresses; the loop head stays
        // at 0x11 so the `jb` target still names the load.
        steps[clear].address = 0x8;
        steps[seed].address = 0xc;
        let steps = renumber(steps);

        let plan = decode_muladd_const(&steps)
            .expect("reordering two independent pre-loop instructions keeps the limb loop");
        assert_eq!(plan.counter, "R8");
        assert_eq!(plan.multiplier, 10);
        assert_eq!(plan.multiplier_register, "R9");
        assert_eq!(plan.base, "RSI");
        assert_eq!(plan.stride, 8);
        assert_eq!(plan.load_step, 6);
        assert_eq!(
            Some(plan),
            decode_muladd_const(&muladd10_steps()),
            "the rescheduled stream decodes to exactly the base plan"
        );
    }

    #[test]
    fn the_jb_alias_jc_is_accepted_by_the_muladd_decoder() {
        // `jc` is the same unsigned-below condition as `jb` (the `jb`/`jc`/`jnae`
        // family the decoder documents), so the loop is unchanged.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 14).mnemonic = "jc".to_string();
        let plan =
            decode_muladd_const(&steps).expect("`jc` is the same unsigned-below loop-back as `jb`");
        assert_eq!(plan.counter, "R8");
        assert_eq!(plan.multiplier, 10);
        assert_eq!(plan.branch_step, 14);
        assert_eq!(Some(plan), decode_muladd_const(&muladd10_steps()));
    }

    #[test]
    fn the_montredc_equivalent_carry_clear_branch_form_is_accepted() {
        // `b.cc` is the architectural carry-clear alias of `b.lo`: the same
        // unsigned-below loop-back the decoder documents for the outer loop.
        let mut steps = montredc_steps();
        find_mont_step_mut(&mut steps, 0x104, "b.lo").mnemonic = "b.cc".to_string();
        let plan =
            decode_montredc(&steps).expect("`b.cc` is the same unsigned-below loop-back as `b.lo`");
        assert_eq!(plan.outer_counter, "X7");
        assert_eq!(plan.outer_bound, "X5");
        assert_eq!(plan.outer_head, 0x80);
        assert_eq!(plan.outer_test, 0x100);
        assert_eq!(Some(plan), decode_montredc(&montredc_steps()));
    }

    /// A guarded partial-unroll-by-two `muladd10` body: two limb windows per
    /// back edge, a `jae` guard after the first window that skips the second on
    /// a short tail, and the counter stepped after each window.  The zero-trip
    /// `je` targets the final `mov rax, rcx`, so every trip count (including
    /// zero) returns the same addend/limb result.
    fn muladd10_unrolled_steps() -> Vec<Step> {
        vec![
            astep(1, 0x0, "mov", &["rcx", "rdx"]),
            astep(2, 0x3, "test", &["rdi", "rdi"]),
            astep(3, 0x6, "je", &["0x49 <lbignum_muladd10_return>"]),
            astep(4, 0x8, "xor", &["r8", "r8"]),
            astep(5, 0xb, "mov", &["r9d", "0xa"]),
            // first window
            astep(6, 0x11, "mov", &["rax", "qword ptr [rsi+r8*8]"]),
            astep(7, 0x15, "mul", &["r9"]),
            astep(8, 0x18, "add", &["rax", "rcx"]),
            astep(9, 0x1b, "mov", &["qword ptr [rsi+r8*8]", "rax"]),
            astep(10, 0x1f, "adc", &["rdx", "0x0"]),
            astep(11, 0x23, "mov", &["rcx", "rdx"]),
            astep(12, 0x26, "inc", &["r8"]),
            astep(13, 0x29, "cmp", &["r8", "rdi"]),
            astep(14, 0x2c, "jae", &["0x44 <lbignum_muladd10_second>"]),
            // second window
            astep(15, 0x2e, "mov", &["rax", "qword ptr [rsi+r8*8]"]),
            astep(16, 0x32, "mul", &["r9"]),
            astep(17, 0x35, "add", &["rax", "rcx"]),
            astep(18, 0x38, "mov", &["qword ptr [rsi+r8*8]", "rax"]),
            astep(19, 0x3c, "adc", &["rdx", "0x0"]),
            astep(20, 0x3f, "mov", &["rcx", "rdx"]),
            astep(21, 0x42, "inc", &["r8"]),
            astep(22, 0x44, "cmp", &["r8", "rdi"]),
            astep(23, 0x47, "jb", &["11 <lbignum_muladd10_loop>"]),
            astep(24, 0x49, "mov", &["rax", "rcx"]),
            astep(25, 0x4c, "ret", &[]),
        ]
    }

    #[test]
    fn a_partially_unrolled_muladd_body_is_accepted() {
        // The guarded unroll is a semantics-preserving transformation for every
        // trip count: the zero test reaches the return move, the guard skips the
        // second window on a short tail, and the shared test loops back.  The
        // zero-trip exit target is the return move, not an interior address.
        let steps = muladd10_unrolled_steps();
        assert_eq!(
            branch_target(&steps[2].operands[0]),
            Some(0x49),
            "the zero-trip `je` targets the return move at 0x49"
        );
        let plan =
            decode_muladd_const(&steps).expect("the guarded two-copy unroll is a clean repetition");
        assert_eq!(plan.counter, "R8");
        assert_eq!(plan.unroll_factor, 2);
        assert_eq!(plan.limb_stride, 2, "the invariant steps by B^2, not B");
        assert_eq!(plan.copy_offsets, vec![0, 9]);
        assert_eq!(plan.copy_load_steps, vec![6, 15]);
        assert_eq!(plan.copy_store_steps, vec![9, 18]);
        assert_eq!(plan.load_step, 6);
        assert_eq!(plan.store_step, 9);
        assert_eq!(plan.test_step, 22);
        assert_eq!(plan.branch_step, 23);
        let answer = decode_muladd_const_answer(&steps)
            .expect("the two decoded destination stores are the answer footprint");
        assert_eq!(answer.unroll_factor, 2);
        // The un-unrolled stream is still the accepted single-copy shape.
        let single = decode_muladd_const(&muladd10_steps()).expect("single copy decodes");
        assert_eq!(single.unroll_factor, 1);
        assert_eq!(single.limb_stride, 1);
    }

    #[test]
    fn a_malformed_unrolled_copy_is_refused() {
        // A second window that disagrees with the first is not a clean
        // repetition; the detailed decoder names the copy and relative step.
        let mut steps = muladd10_unrolled_steps();
        find_step_mut(&mut steps, 16).operands[0] = "r10".to_string();
        let reason =
            decode_muladd_const_detailed(&steps).expect_err("a disagreeing copy must be refused");
        assert!(
            reason.contains("unrolled copy 1 differs from copy 0"),
            "the refusal names the copy: {reason}"
        );
        assert_eq!(decode_muladd_const(&steps), None);
        assert_eq!(decode_muladd_const_answer(&steps), None);

        // A gap that is neither a clean copy boundary nor a two-step guard is a
        // partial/misaligned copy and is refused with a precise reason.
        let mut steps = muladd10_unrolled_steps();
        steps.insert(14, astep(14, 0x2d, "nop", &[]));
        let reason =
            decode_muladd_const_detailed(&steps).expect_err("a misaligned copy must be refused");
        assert!(
            reason.contains("partial or misaligned copy"),
            "the refusal names the misalignment: {reason}"
        );
        assert_eq!(decode_muladd_const(&steps), None);
    }

    #[test]
    fn a_cmp_operand_swap_with_the_inverted_branch_is_refused() {
        // Negative acceptance result: `cmp r8, rdi; jb` and `cmp rdi, r8; ja`
        // test the same condition (`counter < bound`), but the decoder recovers
        // the counter from the compare's *left* operand, so the swapped form is
        // outside its documented shape.  It is refused, and the refusal is kept
        // as a negative result rather than weakened to admit the variant.
        let mut steps = muladd10_steps();
        find_step_mut(&mut steps, 13).operands = vec!["rdi".to_string(), "r8".to_string()];
        find_step_mut(&mut steps, 14).mnemonic = "ja".to_string();
        assert_eq!(decode_muladd_const(&steps), None);
        assert_eq!(decode_muladd_const_answer(&steps), None);
    }
}
