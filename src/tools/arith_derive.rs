//! Derive the conservation invariant from the decoded arithmetic transition.
//!
//! The invariant used to be a formatted string inside the three arithmetic
//! renderers (`arith_close_arm`, `arith_close_x86`, `arith_close_x86_sub`).
//! This module performs the reviewer's *derive rather than render* step:
//!
//!  * [`lift_step`] reads the decoded loop body and produces a typed
//!    [`StepEquation`] -- the per-iteration carry recurrence (T11.6.1).  The
//!    arithmetic form comes from [`crate::tools::derive`]'s instruction
//!    semantics, the operand names from the decoded instruction, and the
//!    carry encoding from [`CarryEncoding`];
//!  * [`StepEquation::sum`] weights the step equation by `B^j`, sums over
//!    `j < i` and telescopes the carries to `B^i c_i - c_0`; with the initial
//!    `c_0 = 0` established, this is the fixed-`k` aggregate (T11.6.2).  When
//!    that equality is not established, [`StepEquation::sum_with_initial`]
//!    retains the `c_0` boundary term instead of assuming it away (T11.17.3).
//!    The result is a typed [`InvariantTerm`], not a string;
//!  * [`InvariantTerm::render_with`] is the single renderer that turns the
//!    typed term into HOL text (T11.6.3).
//!
//! The lift refuses (`LiftRefusal`) rather than guessing: a body with two
//! independent carry-writing instructions does not determine a single stored
//! value (T11.17.1), and a mask materialisation is recognised from operand
//! equality and a reaching definition, never from the mnemonic alone
//! (T11.17.4).
//!
//! Nothing here knows a routine name, a curve, or a theorem.  The only tables
//! consulted are the existing decoded semantics in [`crate::tools::derive`].
//!
//! # Orientation
//!
//! The step equation is *not* selected by "is it subtraction".  A decoded
//! addition computes `z + B*c_out = x + y + c_in`, so the destination limb sits
//! on the left; a decoded subtraction computes `x + B*b_out = z + y + b_in`, so
//! the minuend sits on the left.  Summing with weight `B^j` and telescoping
//! therefore yields, respectively,
//!
//! ```text
//! add:  B^i c_i + Z_i = A_i + B_i + c_0
//! sub:  B^i b_i + A_i = Z_i + B_i + c_0
//! ```
//!
//! where the trailing `c_0` is the pre-loop boundary; it is omitted only when
//! the initialisation obligation has established `c_0 = 0`.  The mathematical
//! carry/borrow is rendered from [`CarryEncoding`] (ARM `SBCS` stores *no
//! borrow*, so the borrow is `bitval(~C)`; ARM `ADCS` and both x86 forms store
//! the carry/borrow directly).

use std::collections::BTreeMap;

use crate::tools::derive::{self, Form, InstructionSemantics, Step};
use crate::tools::proof_ir::CarryEncoding;

/// The limb width: the positional base is `B = 2^64`.
pub const LIMB_BITS: u32 = 64;

/// The architecture whose decoded semantics name the transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    Arm,
    X86,
}

impl Arch {
    /// The architecture token used by [`crate::tools::derive`].
    pub fn as_str(self) -> &'static str {
        match self {
            Arch::Arm => "arm",
            Arch::X86 => "x86",
        }
    }

    fn semantics(self) -> BTreeMap<&'static str, InstructionSemantics> {
        match self {
            Arch::Arm => derive::default_semantics(),
            Arch::X86 => derive::x86_semantics(),
        }
    }
}

/// Why a decoded body does not determine a step equation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiftRefusal {
    /// No add/sub-with-carry instruction occurs in the body.
    NoArithmeticStep,
    /// Two add/sub-with-carry instructions disagree on the form.
    AmbiguousForm { candidates: usize },
    /// More than one independent carry-threading instruction writes the stored
    /// value, so a single recurrence would silently discard one of them.
    AmbiguousCarryWriter { candidates: usize },
    /// Two or more carry-threading instructions write the *same* destination.
    /// The earlier definition is consumed by the later one, so a single
    /// per-iteration recurrence cannot represent the transition: selecting the
    /// last writer would silently drop the earlier equation (T11.19.4).
    RepeatedDestination { register: String, writers: usize },
    /// The carry-reading instruction is not a two-operand digit sum.
    UnsupportedShape,
    /// A carry is read but never written, so no loop-carried recurrence exists.
    NoCarryFlag,
}

impl std::fmt::Display for LiftRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LiftRefusal::NoArithmeticStep => {
                write!(f, "the decoded body contains no add/sub-with-carry step")
            }
            LiftRefusal::AmbiguousForm { candidates } => write!(
                f,
                "the decoded body contains {candidates} add/sub-with-carry steps with \
                 conflicting forms"
            ),
            LiftRefusal::AmbiguousCarryWriter { candidates } => write!(
                f,
                "the decoded body contains {candidates} independent carry-threading steps, \
                 so no single stored value is determined"
            ),
            LiftRefusal::RepeatedDestination { register, writers } => write!(
                f,
                "the decoded body writes {register} from {writers} carry-threading steps, \
                 so the earlier equations cannot be dropped in favour of the last"
            ),
            LiftRefusal::UnsupportedShape => {
                write!(
                    f,
                    "the decoded add/sub-with-carry step is not a two-operand digit sum"
                )
            }
            LiftRefusal::NoCarryFlag => {
                write!(
                    f,
                    "the decoded body reads a carry but threads no carry flag"
                )
            }
        }
    }
}

/// Whether the initial carry `c_0` has been established to be zero.
///
/// The general telescoped relation is `Z_i + B^i c_i = A_i + D_i + c_0`.  The
/// current anchors zero the flag before the loop, so their `c_0 = 0` and the
/// boundary term drops out; until an initialisation obligation establishes that
/// equality, the term must be retained rather than assumed away (T11.17.3).
///
/// The two variants are deliberately not equal: a caller may not assert a zero
/// initial carry.  It must either name the obligation that establishes it
/// ([`InitialCarry::ProvedZero`]) or leave the boundary term in place
/// ([`InitialCarry::Unestablished`]).  There is no convenience default, so a
/// *requested* zero and a *proved* zero cannot be confused (T11.19.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialCarry {
    /// `c_0 = 0` is established by the named initialisation obligation; the
    /// initial boundary term is omitted.  The `obligation` id names the typed
    /// obligation whose discharge installs the zero carry (the preamble
    /// initialisation), so the omission is justified by a receipt, not a wish.
    ProvedZero { obligation: String },
    /// `c_0 = 0` is not established; the boundary term `c_0` is retained and the
    /// caller must discharge it.
    Unestablished,
}

/// The register (and its decoded encoding) that holds the mathematical carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryTerm {
    pub register: String,
    pub encoding: CarryEncoding,
}

/// The typed per-iteration step equation.
///
/// Addition: `z + B*c_out = x + y + c_in`.
/// Subtraction: `x + B*b_out = z + y + b_in`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepEquation {
    pub arch: Arch,
    pub form: Form,
    /// The decoded destination operand.
    pub result: String,
    /// The decoded first source operand.
    pub left: String,
    /// The decoded second source operand.
    pub right: String,
    /// The carry entering the digit sum.
    pub carry_in: CarryTerm,
    /// The carry leaving the digit sum.
    pub carry_out: CarryTerm,
    /// The mask word when the body contains a self-carry materialisation
    /// (`SBB r,r`), whose mathematical borrow is `MaskThenNegate`.
    pub word: Option<CarryTerm>,
}

/// One side of the per-iteration recurrence, before the positional weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Result,
    Left,
    Right,
    CarryIn,
    CarryOut,
}

/// The two sides of the per-iteration recurrence in operand roles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recurrence {
    pub lhs: Vec<Role>,
    pub rhs: Vec<Role>,
}

impl StepEquation {
    /// The per-iteration recurrence, in the orientation implied by the decoded
    /// transition: the destination is on the left for addition, the minuend for
    /// subtraction.  Carry-out is a term of the left side, carry-in of the right.
    pub fn recurrence(&self) -> Recurrence {
        match self.form {
            Form::Add => Recurrence {
                lhs: vec![Role::Result, Role::CarryOut],
                rhs: vec![Role::Left, Role::Right, Role::CarryIn],
            },
            Form::Sub => Recurrence {
                lhs: vec![Role::Left, Role::CarryOut],
                rhs: vec![Role::Result, Role::Right, Role::CarryIn],
            },
        }
    }

    /// The fixed-`k` invariant at `index` (the boundary `i`), summing the step
    /// equation over `j < i` and telescoping the carries.  The surviving
    /// boundary is `B^i c_i`; whether the initial `c_0` is omitted is decided by
    /// `initial`, never assumed.  There is no default: a caller that has not
    /// established `c_0 = 0` must pass [`InitialCarry::Unestablished`].
    pub fn sum(&self, initial: InitialCarry, index: Expr, arrays: &Arrays) -> InvariantTerm {
        self.sum_with(
            CarryValue::from_term(&self.carry_in),
            initial,
            index,
            arrays,
        )
    }

    /// The same aggregate with the carry held in a 0/1 word register (the
    /// postcondition boundary, where the routine has materialised the value).
    pub fn sum_word(
        &self,
        initial: InitialCarry,
        index: Expr,
        arrays: &Arrays,
        word_register: &str,
    ) -> InvariantTerm {
        self.sum_with(
            CarryValue::Word {
                register: word_register.to_string(),
            },
            initial,
            index,
            arrays,
        )
    }

    /// The aggregate with an explicit carry encoding (used by the pad/fill
    /// invariants, whose carry is a ghost boolean) and an explicit statement
    /// about the initial carry.  No zero default: see [`InitialCarry`].
    pub fn sum_with(
        &self,
        carry: CarryValue,
        initial: InitialCarry,
        index: Expr,
        arrays: &Arrays,
    ) -> InvariantTerm {
        self.sum_with_initial(carry, initial, index, arrays)
    }

    /// The aggregate with explicit carry encoding *and* an explicit statement
    /// about the initial carry.
    ///
    /// The telescoped relation is `Z_i + B^i c_i = A_i + D_i + c_0` (and its
    /// subtraction counterpart).  When `initial` is
    /// [`InitialCarry::ProvedZero`] the `c_0` term is omitted, which is the
    /// anchor-preserving path justified by the named obligation; when it is
    /// [`InitialCarry::Unestablished`] the term is retained so the caller must
    /// discharge `c_0 = 0` rather than having it silently assumed.
    pub fn sum_with_initial(
        &self,
        carry: CarryValue,
        initial: InitialCarry,
        index: Expr,
        arrays: &Arrays,
    ) -> InvariantTerm {
        let recurrence = self.recurrence();
        let mut body = Vec::new();
        let mut boundary = None;
        for role in recurrence.lhs {
            match role {
                Role::Result => body.push(Atom::BignumFromMemory {
                    pointer: arrays.z.to_string(),
                    count: index.clone(),
                }),
                Role::Left => body.push(Atom::LowDigits {
                    array: arrays.a.to_string(),
                    count: index.clone(),
                }),
                Role::Right => body.push(Atom::LowDigits {
                    array: arrays.b.to_string(),
                    count: index.clone(),
                }),
                Role::CarryOut => {
                    boundary = Some(Atom::WeightedCarry {
                        exponent: index.clone(),
                        carry: carry.clone(),
                    });
                }
                // Telescoping cancels every interior carry; `c_0 = 0`.
                Role::CarryIn => {}
            }
        }
        // The boundary `B^i c_i` is rendered first, the order the archived text
        // uses.
        let mut lhs = Vec::new();
        if let Some(boundary) = boundary {
            lhs.push(boundary);
        }
        lhs.extend(body);
        let mut rhs: Vec<Atom> = recurrence
            .rhs
            .into_iter()
            .filter_map(|role| match role {
                Role::Result => Some(Atom::BignumFromMemory {
                    pointer: arrays.z.to_string(),
                    count: index.clone(),
                }),
                Role::Left => Some(Atom::LowDigits {
                    array: arrays.a.to_string(),
                    count: index.clone(),
                }),
                Role::Right => Some(Atom::LowDigits {
                    array: arrays.b.to_string(),
                    count: index.clone(),
                }),
                Role::CarryIn | Role::CarryOut => None,
            })
            .collect();
        // T11.17.3 / T11.19.5: retain the pre-loop boundary term `c_0` unless a
        // named initialisation obligation has established `c_0 = 0`.
        if !matches!(initial, InitialCarry::ProvedZero { .. }) {
            rhs.push(Atom::InitialCarry { carry });
        }
        InvariantTerm { lhs, rhs }
    }
}

/// Lift the per-iteration carry recurrence out of a decoded loop body.
///
/// The link is the add/sub-with-carry instruction that threads the flag: the
/// semantics of [`crate::tools::derive`] say which mnemonics read the carry, and
/// the decoded operands name the result and the two sources.  A body that reads
/// a carry but never writes one cannot be a recurrence and is refused.
pub fn lift_step(arch: Arch, body: &[Step]) -> Result<StepEquation, LiftRefusal> {
    let sem = arch.semantics();
    let semantic = |step: &Step| {
        sem.get(step.mnemonic.as_str())
            .copied()
            .unwrap_or(derive::NO_SEMANTICS)
    };
    // The borrow-mask materialisation (`SBB r,r`) is the carry *encoding*, not a
    // digit-sum recurrence; it is accounted for as `word` below, so it is not a
    // recurrence writer.  Recognise it first so it cannot masquerade as a
    // repeated destination (T11.17.4, T11.19.4).
    let materialisation = mask_materialisation(arch, body, &sem);
    let mask_index = materialisation.as_ref().map(|(index, _)| *index);
    let word = materialisation.map(|(_, term)| term);

    let mut candidates = Vec::new();
    let mut writers = Vec::new();
    let (mut adds, mut subs) = (false, false);
    for (i, step) in body.iter().enumerate() {
        let info = semantic(step);
        let Some(form) = info.form else { continue };
        if !info.reads_carry {
            continue;
        }
        candidates.push(i);
        match form {
            Form::Add => adds = true,
            Form::Sub => subs = true,
        }
        if info.writes_carry && info.dest.is_some() && Some(i) != mask_index {
            writers.push(i);
        }
    }
    if adds && subs {
        return Err(LiftRefusal::AmbiguousForm {
            candidates: candidates.len(),
        });
    }
    // T11.17.1: two writers with distinct destinations are independent output
    // limbs; collapsing them to one recurrence would silently drop an equation,
    // so refuse instead of picking the first.
    // T11.19.4: two writers of the *same* destination are a chain, not one
    // transition -- the later consumes the earlier, so selecting the last would
    // silently drop the earlier equation.  Refuse rather than guess.
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for &i in &writers {
        let info = semantic(&body[i]);
        if let Some(operand) = info.dest.and_then(|dest| body[i].operands.get(dest)) {
            *counts.entry(hol_register(operand)).or_insert(0) += 1;
        }
    }
    for (register, &count) in &counts {
        if count > 1 {
            return Err(LiftRefusal::RepeatedDestination {
                register: register.clone(),
                writers: count,
            });
        }
    }
    if counts.len() > 1 {
        return Err(LiftRefusal::AmbiguousCarryWriter {
            candidates: writers.len(),
        });
    }
    let Some(first) = candidates.first().copied() else {
        return Err(LiftRefusal::NoArithmeticStep);
    };
    // A single writer of the stored value is the recurrence link.
    let link = writers.last().copied().unwrap_or(first);
    let step = &body[link];
    let info = semantic(step);
    let form = info.form.ok_or(LiftRefusal::NoArithmeticStep)?;
    let dest = info.dest.ok_or(LiftRefusal::UnsupportedShape)?;
    let (left_ix, right_ix) = match info.sources {
        [left, right] => (*left, *right),
        _ => return Err(LiftRefusal::UnsupportedShape),
    };
    let operand = |idx: usize| {
        step.operands
            .get(idx)
            .cloned()
            .ok_or(LiftRefusal::UnsupportedShape)
    };
    let result = operand(dest)?;
    let left = operand(left_ix)?;
    let right = operand(right_ix)?;

    let flag =
        derive::carried_flag_register(arch.as_str(), body).ok_or(LiftRefusal::NoCarryFlag)?;
    let encoding = derive::carry_encoding(arch.as_str(), form == Form::Sub, &flag, Some(&info));

    Ok(StepEquation {
        arch,
        form,
        result,
        left,
        right,
        carry_in: CarryTerm {
            register: flag.clone(),
            encoding,
        },
        carry_out: CarryTerm {
            register: flag,
            encoding,
        },
        word,
    })
}

fn hol_register(op: &str) -> String {
    op.trim().trim_start_matches('%').to_ascii_uppercase()
}

/// The borrow-mask materialisation `SBB r,r` in `body`, if it is the reaching
/// definition of `r`.
///
/// The mnemonic metadata (`self_carry_materialisation`) only says the form
/// *can* copy the carry into its destination.  `SBB r,r` computes `r - r - CF`,
/// i.e. `-CF`, the all-ones mask, whereas `SBB r,s` with `r != s` is an ordinary
/// subtraction; the two are indistinguishable from the mnemonic, so operand
/// equality after normalisation is required (T11.17.4).  The instruction is
/// accepted only when it is the reaching definition of the mask register within
/// the decoded body.
fn mask_materialisation(
    arch: Arch,
    body: &[Step],
    sem: &BTreeMap<&'static str, InstructionSemantics>,
) -> Option<(usize, CarryTerm)> {
    let semantic = |step: &Step| {
        sem.get(step.mnemonic.as_str())
            .copied()
            .unwrap_or(derive::NO_SEMANTICS)
    };
    let mut reaching: Option<(usize, String, InstructionSemantics)> = None;
    for (i, candidate) in body.iter().enumerate() {
        let info = semantic(candidate);
        if !info.self_carry_materialisation {
            continue;
        }
        let Some(dest) = info.dest else { continue };
        let Some(dest_operand) = candidate.operands.get(dest) else {
            continue;
        };
        let dest_register = hol_register(dest_operand);
        let all_same = !info.sources.is_empty()
            && info.sources.iter().all(|&ix| {
                candidate
                    .operands
                    .get(ix)
                    .is_some_and(|operand| hol_register(operand) == dest_register)
            });
        if all_same {
            reaching = Some((i, dest_register, info));
        }
    }
    let (index, register, info) = reaching?;
    // Reaching definition: no later decoded instruction may redefine the mask
    // register.  Only forms with a modelled destination are visible here, so
    // this errs towards refusal.
    let redefined = body[index + 1..].iter().any(|later| {
        semantic(later)
            .dest
            .and_then(|dest| later.operands.get(dest))
            .is_some_and(|operand| hol_register(operand) == register)
    });
    if redefined {
        return None;
    }
    Some((
        index,
        CarryTerm {
            register: register.clone(),
            encoding: derive::carry_encoding(arch.as_str(), true, &register, Some(&info)),
        },
    ))
}

/// The statement arrays the invariant is stated over.
#[derive(Debug, Clone, Copy)]
pub struct Arrays<'a> {
    pub a: &'a str,
    pub b: &'a str,
    pub z: &'a str,
}

/// A symbolic index or count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Var(String),
    Add(Box<Expr>, Box<Expr>),
}

impl Expr {
    /// A single symbolic variable.
    pub fn var(name: impl Into<String>) -> Expr {
        Expr::Var(name.into())
    }

    /// The symbolic sum of two variables (`n + i`).
    pub fn add(left: impl Into<String>, right: impl Into<String>) -> Expr {
        Expr::Add(Box::new(Expr::var(left)), Box::new(Expr::var(right)))
    }

    /// The expression without surrounding parentheses.
    pub fn bare(&self) -> String {
        match self {
            Expr::Var(name) => name.clone(),
            Expr::Add(left, right) => format!("{} + {}", left.bare(), right.bare()),
        }
    }
}

/// A typed invariant equation `lhs = rhs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantTerm {
    pub lhs: Vec<Atom>,
    pub rhs: Vec<Atom>,
}

/// One non-negative atom of the conservation relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atom {
    /// `B^exponent * carry`.
    WeightedCarry { exponent: Expr, carry: CarryValue },
    /// `lowdigits array count`.
    LowDigits { array: String, count: Expr },
    /// `bignum_from_memory(pointer,count) s`.
    BignumFromMemory { pointer: String, count: Expr },
    /// The pre-loop carry `c_0`, retained only when `c_0 = 0` is not
    /// established.  It is a pre-state value, so it is rendered symbolically
    /// (`c_0`) rather than through the current state `s`.
    InitialCarry { carry: CarryValue },
}

/// The value a weighted term multiplies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarryValue {
    /// The mathematical carry the machine flag encodes (`bitval(read CF s)`,
    /// `bitval(~read CF s)`).
    Encoded {
        register: String,
        encoding: CarryEncoding,
    },
    /// A ghost boolean introduced by `GHOST_INTRO_TAC` (the pad/fill loops).
    Bool { name: String, negated: bool },
    /// A general-purpose word holding the borrow as a 0/1 value
    /// (`val(read RAX s)`).
    Word { register: String },
}

impl CarryValue {
    /// The mathematical carry of a decoded flag register.
    pub fn from_term(term: &CarryTerm) -> CarryValue {
        CarryValue::Encoded {
            register: term.register.clone(),
            encoding: term.encoding,
        }
    }

    fn render(&self) -> String {
        match self {
            CarryValue::Encoded { register, encoding } => encoding.to_hol_in(register, "s"),
            CarryValue::Bool { name, negated } => {
                if *negated {
                    format!("bitval(~{name})")
                } else {
                    format!("bitval {name}")
                }
            }
            CarryValue::Word { register } => format!("val(read {register} s)"),
        }
    }
}

/// How the typed term is laid out as HOL text.
///
/// The three styles differ only in whitespace and the parenthesisation of the
/// index; they preserve the exact text each archived close uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderStyle {
    /// Parenthesise the index (`(i)`) rather than leaving it bare (`p`).
    pub paren_index: bool,
    /// Put a space between the memory function name and its argument (`(...)`).
    pub bignum_space: bool,
}

impl RenderStyle {
    /// The loop invariant: `2 EXP (64 * (i)) * …`.
    pub const INVARIANT: RenderStyle = RenderStyle {
        paren_index: true,
        bignum_space: false,
    };
    /// The postcondition boundary: `2 EXP (64 * p) * …`, `bignum_from_memory (…)`.
    pub const POSTCONDITION: RenderStyle = RenderStyle {
        paren_index: false,
        bignum_space: true,
    };
    /// The pad/fill invariant: parenthesised index, spaced memory function.
    pub const GHOST_FILL: RenderStyle = RenderStyle {
        paren_index: true,
        bignum_space: true,
    };
}

impl InvariantTerm {
    /// Render in the canonical loop-invariant style.
    pub fn render(&self) -> String {
        self.render_with(RenderStyle::INVARIANT)
    }

    /// Render in `style`.
    pub fn render_with(&self, style: RenderStyle) -> String {
        format!("{} = {}", self.render_lhs(style), self.render_rhs(style))
    }

    /// Render the left side alone (a template may place the line break itself).
    pub fn render_lhs(&self, style: RenderStyle) -> String {
        render_side(&self.lhs, style)
    }

    /// Render the right side alone.
    pub fn render_rhs(&self, style: RenderStyle) -> String {
        render_side(&self.rhs, style)
    }
}

fn render_side(atoms: &[Atom], style: RenderStyle) -> String {
    atoms
        .iter()
        .map(|atom| atom.render(style))
        .collect::<Vec<_>>()
        .join(" + ")
}

impl Atom {
    fn render(&self, style: RenderStyle) -> String {
        match self {
            Atom::WeightedCarry { exponent, carry } => {
                let weight = if style.paren_index {
                    format!("2 EXP (64 * ({}))", exponent.bare())
                } else {
                    format!("2 EXP (64 * {})", exponent.bare())
                };
                format!("{weight} * {}", carry.render())
            }
            Atom::LowDigits { array, count } => {
                let count = if style.paren_index {
                    format!("({})", count.bare())
                } else {
                    count.bare()
                };
                format!("lowdigits {array} {count}")
            }
            Atom::BignumFromMemory { pointer, count } => {
                let space = if style.bignum_space { " " } else { "" };
                format!("bignum_from_memory{space}({pointer},{}) s", count.bare())
            }
            Atom::InitialCarry { .. } => "c_0".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    #[test]
    fn an_adcs_lifts_to_the_add_recurrence() {
        let body = vec![step("adcs", &["x4", "x4", "x8"])];
        let equation = lift_step(Arch::Arm, &body).expect("adcs lifts");
        assert_eq!(equation.form, Form::Add);
        assert_eq!(
            equation.recurrence().lhs,
            vec![Role::Result, Role::CarryOut]
        );
        assert_eq!(
            equation.recurrence().rhs,
            vec![Role::Left, Role::Right, Role::CarryIn]
        );
        assert_eq!(equation.carry_in.register, "CF");
        assert_eq!(equation.carry_in.encoding, CarryEncoding::BooleanFlag);
    }

    #[test]
    fn a_chain_without_a_carry_is_refused() {
        let body = vec![step("add", &["x4", "x4", "x8"])];
        assert_eq!(
            lift_step(Arch::Arm, &body),
            Err(LiftRefusal::NoArithmeticStep)
        );
    }

    #[test]
    fn conflicting_forms_are_refused() {
        let body = vec![
            step("adcs", &["x4", "x4", "x8"]),
            step("sbcs", &["x5", "x5", "x9"]),
        ];
        assert_eq!(
            lift_step(Arch::Arm, &body),
            Err(LiftRefusal::AmbiguousForm { candidates: 2 })
        );
    }
}
