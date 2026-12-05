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

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use crate::tools::cfg;
use crate::tools::derive::{self, Form, InstructionSemantics, Step};
use crate::tools::proof_ir::{CarryEncoding, Phase, ProofObligation, ValueRef, Weight};
use crate::tools::verdict::CheckedVerdict;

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

/// The stable identity of the typed proof obligation that establishes the
/// initial carry.  Opaque: a caller cannot forge it from an arbitrary string.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObligationId(String);

impl ObligationId {
    /// The only obligation in the arithmetic lowering that establishes
    /// `c_0 = 0`: the preamble initialisation.
    pub fn preamble_initialization() -> ObligationId {
        ObligationId(ProofObligation::preamble_initialization_id().to_string())
    }

    /// The obligation's stable id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The program point at which the zero carry is established.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProgramPointId(String);

impl ProgramPointId {
    /// The pre-loop preamble entry, where the carry register is cleared.
    pub fn preamble() -> ProgramPointId {
        ProgramPointId("preamble".to_string())
    }

    /// The program point's stable id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The machine-state version the establishment is stated in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StateVersionId(String);

impl StateVersionId {
    /// The initial state `s0` the preamble simulation starts from.
    pub fn initial() -> StateVersionId {
        StateVersionId("s0".to_string())
    }

    /// The state version's stable id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The identity of a theorem that a [`CheckedVerdict`] has established.  It is
/// minted only from a `CheckedVerdict`; its fields are private and there is no
/// public raw constructor, so an identity cannot be asserted by naming it.  A
/// typed obligation that the emitted proof carries is **not** a theorem
/// identity: it is represented by [`Discharge::PendingInProof`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CheckedTheoremId {
    theorem: String,
    conclusion_sha256: String,
    /// The source specification the verdict bound, when it recorded one.  This
    /// lets a discharged obligation check that the theorem was proved in the
    /// same semantic context, not merely of the same conclusion.
    source: Option<String>,
}

impl CheckedTheoremId {
    fn from_verdict(verdict: &CheckedVerdict) -> CheckedTheoremId {
        CheckedTheoremId {
            theorem: verdict.theorem().to_string(),
            conclusion_sha256: verdict.conclusion_sha256().to_string(),
            source: verdict.source().map(str::to_string),
        }
    }

    /// Mint an identity from a kernel-checked verdict (T11.22.1).  This is the
    /// only public way to name a checked theorem: a caller cannot assert an
    /// identity by supplying a string, so a range condition cannot be marked
    /// proved without an actual verdict behind it.
    pub fn from_checked_verdict(verdict: &CheckedVerdict) -> CheckedTheoremId {
        CheckedTheoremId::from_verdict(verdict)
    }

    /// The theorem identity.
    pub fn theorem(&self) -> &str {
        &self.theorem
    }

    /// The checked conclusion digest.
    pub fn conclusion_sha256(&self) -> &str {
        &self.conclusion_sha256
    }

    /// The source specification the verdict bound, if any.
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }
}

/// How the initial-carry obligation is discharged.
///
/// The distinction is structural, not a boolean: a witness either names a
/// kernel-checked theorem (a [`CheckedVerdict`] exists) or names the typed
/// obligation the emitted proof carries.  The latter is not a checked verdict
/// and can never be mistaken for one.
///
/// Both payloads are opaque (`CheckedTheoremId` and `ObligationId` have private
/// constructors), so a caller cannot mint a discharge by naming a string; it
/// must go through [`ZeroCarryWitness::from_checked_verdict`] or
/// [`ZeroCarryWitness::from_preamble_obligation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Discharge {
    /// A `CheckedVerdict` exists, so the kernel has checked the theorem.
    CheckedByKernel(CheckedTheoremId),
    /// The emitted proof carries this obligation; there is no verdict yet.
    PendingInProof(ObligationId),
}

/// Why a zero-carry witness was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZeroCarryRefusal {
    /// The declared obligation is not the preamble initialisation.
    ObligationMismatch { expected: String, found: String },
    /// The verdict's conclusion is not the initialisation proposition.
    PropositionMismatch { expected: String, found: String },
    /// The verdict's source does not bind the declared obligation, boundary and
    /// state.
    SourceMismatch { expected: String, found: String },
    /// The declared value is not a structured theorem identity.
    NotACheckedTheorem,
    /// The typed obligation is not an `Initialization`.
    NotAnInitialization,
    /// The typed obligation is not a preamble initialisation.
    WrongPhase { found: String },
    /// The established relation is not exactly `c_0 = 0`.
    RelationNotZero,
    /// The declared boundary is not the preamble entry.
    PointMismatch { expected: String, found: String },
}

impl std::fmt::Display for ZeroCarryRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ZeroCarryRefusal::ObligationMismatch { expected, found } => write!(
                f,
                "the declared obligation {found:?} is not the preamble initialisation {expected:?}"
            ),
            ZeroCarryRefusal::PropositionMismatch { expected, found } => write!(
                f,
                "the verdict proves conclusion {found:?}, not the initialisation proposition {expected:?}"
            ),
            ZeroCarryRefusal::SourceMismatch { expected, found } => {
                write!(f, "the verdict source {found:?} does not bind {expected:?}")
            }
            ZeroCarryRefusal::NotACheckedTheorem => {
                write!(f, "the theorem identity is not a checked verdict")
            }
            ZeroCarryRefusal::NotAnInitialization => {
                write!(f, "the typed obligation is not an Initialization")
            }
            ZeroCarryRefusal::WrongPhase { found } => {
                write!(f, "the initialisation phase is {found:?}, not preamble")
            }
            ZeroCarryRefusal::RelationNotZero => {
                write!(f, "the established relation is not exactly c_0 = 0")
            }
            ZeroCarryRefusal::PointMismatch { expected, found } => {
                write!(f, "the establishment point {found:?} is not {expected:?}")
            }
        }
    }
}

/// A checked witness that the initial carry `c_0` is zero.
///
/// The fields are private and there is no public raw constructor: the only way
/// to obtain one is [`ZeroCarryWitness::from_checked_verdict`] (a
/// [`CheckedVerdict`]) or [`ZeroCarryWitness::from_preamble_obligation`] (the
/// typed preamble obligation the emitted proof discharges).  Both paths mint the
/// unified [`Evidence`] model over the initialisation proposition, so the
/// initialisation, range and loop-bound obligations share one evidence identity
/// (T11.25.3).  A caller cannot drop the initial boundary term by naming an
/// obligation string.
///
/// ```compile_fail
/// use tekmerion::tools::arith_derive::ZeroCarryWitness;
/// // The fields are private; a witness cannot be hand-constructed.
/// let _ = ZeroCarryWitness {
///     evidence: todo!(),
///     boundary: todo!(),
///     state: todo!(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeroCarryWitness {
    evidence: Evidence,
    boundary: ProgramPointId,
    state: StateVersionId,
}

impl ZeroCarryWitness {
    /// Mint a witness from a kernel-checked verdict (T11.20.1, T11.25.3).  The
    /// verdict is a [`CheckedVerdict`] by type; the declared obligation must be
    /// the preamble initialisation, the verdict must prove the initialisation
    /// proposition, and its source must bind the declared obligation, boundary
    /// and state.
    pub fn from_checked_verdict(
        verdict: &CheckedVerdict,
        obligation: ObligationId,
        boundary: ProgramPointId,
        state: StateVersionId,
    ) -> Result<ZeroCarryWitness, ZeroCarryRefusal> {
        let expected_obligation = ProofObligation::preamble_initialization_id();
        if obligation.as_str() != expected_obligation {
            return Err(ZeroCarryRefusal::ObligationMismatch {
                expected: expected_obligation.to_string(),
                found: obligation.as_str().to_string(),
            });
        }
        if verdict.theorem().is_empty() || !is_hex64(verdict.conclusion_sha256()) {
            return Err(ZeroCarryRefusal::NotACheckedTheorem);
        }
        let init = InitialisationObligation::new(boundary.clone(), state.clone());
        let context = SemanticContextId::of_initialisation(&init);
        let evidence =
            Evidence::checked(verdict, &init, context).map_err(|refusal| match refusal {
                ObligationRefusal::PropositionMismatch { expected, found } => {
                    ZeroCarryRefusal::PropositionMismatch { expected, found }
                }
                ObligationRefusal::ContextMismatch { expected, found } => {
                    ZeroCarryRefusal::SourceMismatch { expected, found }
                }
            })?;
        Ok(ZeroCarryWitness {
            evidence,
            boundary,
            state,
        })
    }

    /// Mint a witness from the typed preamble initialisation obligation that the
    /// renderer emits into the proof.  This is the establishment available at
    /// emit time, before a verdict exists: it validates that the obligation is
    /// `Initialization { phase: Preamble }` and that its established relation is
    /// exactly `c_0 = 0` at weight `1` with index `0`.  The emitted proof still
    /// performs the preamble simulation, which the kernel checks as part of the
    /// whole theorem; this witness records the structural provenance so it is
    /// never confused with a reported verdict.
    pub fn from_preamble_obligation(
        obligation: &ProofObligation,
        boundary: ProgramPointId,
        state: StateVersionId,
    ) -> Result<ZeroCarryWitness, ZeroCarryRefusal> {
        let ProofObligation::Initialization {
            phase, establishes, ..
        } = obligation
        else {
            return Err(ZeroCarryRefusal::NotAnInitialization);
        };
        if *phase != Phase::Preamble {
            return Err(ZeroCarryRefusal::WrongPhase {
                found: phase.to_string(),
            });
        }
        let is_zero = establishes.terms.is_empty()
            && establishes.boundary.is_empty()
            && establishes.initial.len() == 1
            && {
                let term = &establishes.initial[0];
                matches!(term.coefficient, 1 | -1)
                    && term.weight == Weight::One
                    && matches!(&term.value, ValueRef::Carried { index, .. } if index == "0")
            };
        if !is_zero {
            return Err(ZeroCarryRefusal::RelationNotZero);
        }
        if boundary.as_str() != "preamble" {
            return Err(ZeroCarryRefusal::PointMismatch {
                expected: "preamble".to_string(),
                found: boundary.as_str().to_string(),
            });
        }
        let init = InitialisationObligation::new(boundary.clone(), state.clone());
        let context = SemanticContextId::of_initialisation(&init);
        let obligation_id = ObligationId(ProofObligation::preamble_initialization_id().to_string());
        let evidence = Evidence::pending_in_proof(&init, obligation_id, context);
        Ok(ZeroCarryWitness {
            evidence,
            boundary,
            state,
        })
    }

    /// The obligation this witness names.
    pub fn obligation(&self) -> &ObligationId {
        self.evidence.obligation()
    }

    /// How the obligation is discharged: a kernel-checked theorem or the
    /// obligation carried by the emitted proof.
    pub fn discharge(&self) -> &Discharge {
        self.evidence.discharge()
    }

    /// The unified evidence behind this witness.
    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }

    /// The kernel-checked theorem identity, present only for
    /// [`Discharge::CheckedByKernel`].
    pub fn theorem(&self) -> Option<&CheckedTheoremId> {
        self.evidence.checked_theorem()
    }

    /// The program point of the establishment.
    pub fn boundary(&self) -> &ProgramPointId {
        &self.boundary
    }

    /// The state version of the establishment.
    pub fn state(&self) -> &StateVersionId {
        &self.state
    }

    /// Whether the witness came from a kernel-checked verdict rather than the
    /// typed preamble obligation the proof carries.
    pub fn is_kernel_checked(&self) -> bool {
        self.evidence.is_checked()
    }
}

/// `true` when `value` is a 64-character hexadecimal digest.
fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether the initial carry `c_0` has been established to be zero.
///
/// The general telescoped relation is `Z_i + B^i c_i = A_i + D_i + c_0`.  The
/// current anchors zero the flag before the loop, so their `c_0 = 0` and the
/// boundary term drops out; until an initialisation obligation establishes that
/// equality, the term must be retained rather than assumed away (T11.17.3).
///
/// The two variants are deliberately not equal: a caller may not assert a zero
/// initial carry.  It must either carry an opaque, validated
/// [`ZeroCarryWitness`] ([`InitialCarry::Established`]) or leave the boundary
/// term in place ([`InitialCarry::Unestablished`]).  There is no convenience
/// default, so a *requested* zero and a *proved* zero cannot be confused
/// (T11.19.5, T11.20.1).
///
/// ```compile_fail
/// use tekmerion::tools::arith_derive::{InitialCarry, ZeroCarryWitness};
/// // `Established` needs a `ZeroCarryWitness`, whose fields are private and
/// // whose constructors name a discharge: it cannot be forged by naming one.
/// let _ = InitialCarry::Established(ZeroCarryWitness {
///     evidence: todo!(),
///     boundary: todo!(),
///     state: todo!(),
/// });
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialCarry {
    /// `c_0 = 0` is established by a checked witness; the initial boundary term
    /// is omitted.
    Established(ZeroCarryWitness),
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
///
/// `carry_in` is `None` for a fresh accumulating add (`ADDS`) that starts a
/// carry chain instead of consuming one; `carry_out` is `None` for an
/// instruction that consumes the carry but does not write it (`ADC` without the
/// `S` suffix on AArch64).  The recurrence is omitted term-for-term, so a
/// carry-less add is exactly `z = x + y`.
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
    /// The carry entering the digit sum, when the step reads one.
    pub carry_in: Option<CarryTerm>,
    /// The carry leaving the digit sum, when the step writes one.
    pub carry_out: Option<CarryTerm>,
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
        let mut lhs = Vec::new();
        let mut rhs = Vec::new();
        match self.form {
            Form::Add => {
                lhs.push(Role::Result);
                rhs.push(Role::Left);
                rhs.push(Role::Right);
            }
            Form::Sub => {
                lhs.push(Role::Left);
                rhs.push(Role::Result);
                rhs.push(Role::Right);
            }
        }
        if self.carry_out.is_some() {
            lhs.push(Role::CarryOut);
        }
        if self.carry_in.is_some() {
            rhs.push(Role::CarryIn);
        }
        Recurrence { lhs, rhs }
    }

    /// The fixed-`k` invariant at `index` (the boundary `i`), summing the step
    /// equation over `j < i` and telescoping the carries.  The surviving
    /// boundary is `B^i c_i`; whether the initial `c_0` is omitted is decided by
    /// `initial`, never assumed.  There is no default: a caller that has not
    /// established `c_0 = 0` must pass [`InitialCarry::Unestablished`].
    pub fn sum(&self, initial: InitialCarry, index: Expr, arrays: &Arrays) -> InvariantTerm {
        let carry_in = self
            .carry_in
            .as_ref()
            .expect("sum() is the per-limb recurrence and needs a carry input");
        self.sum_with(CarryValue::from_term(carry_in), initial, index, arrays)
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
    /// [`InitialCarry::Established`] the `c_0` term is omitted, which is the
    /// anchor-preserving path justified by a validated witness; when it is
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
        // T11.17.3 / T11.19.5 / T11.20.1: retain the pre-loop boundary term
        // `c_0` unless a validated `ZeroCarryWitness` has established `c_0 = 0`.
        if matches!(initial, InitialCarry::Unestablished) {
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
        carry_in: Some(CarryTerm {
            register: flag.clone(),
            encoding,
        }),
        carry_out: Some(CarryTerm {
            register: flag,
            encoding,
        }),
        word,
    })
}

fn hol_register(op: &str) -> String {
    op.trim().trim_start_matches('%').to_ascii_uppercase()
}

/// The register name used in a versioned identity (`x4`, `r9`, ...).
fn versioned_register(operand: &str) -> String {
    operand.trim().trim_start_matches('%').to_ascii_lowercase()
}

/// Lift a decoded straight-line body into one SSA-versioned [`StepEquation`] per
/// carry-threading instruction (T11.21.2).
///
/// Every write to a general register creates a fresh version (`x4@1`, `x4@2`,
/// ...); version `0` is the incoming value the body reads before any write.
/// Every carry write creates a fresh carry version (`c1`, `c2`, ...); `c0` is
/// the carry entering the body.  A read resolves to the version reaching it, so
/// `adcs x4,x4,x8; adcs x4,x4,x9` becomes two equations over `x4@0`, `x4@1` and
/// `x4@2` instead of two equations both naming `x4`.
///
/// This is the versioned counterpart of [`lift_step`].  `lift_step` refuses a
/// repeated destination because a *single* per-iteration recurrence cannot
/// represent the chain.  [`lift_body`] returns the whole chain so the
/// composition path can eliminate the intermediate version instead.
pub fn lift_body(arch: Arch, body: &[Step]) -> Result<Vec<StepEquation>, LiftRefusal> {
    let lifted = lift_body_events(arch, body)?;
    // The complete lifter records an effect for every instruction.  `lift_body`
    // remains the carry-chain projection: it keeps the equations that consume a
    // carry, drops loop-control arithmetic (recorded by the complete lifter as
    // `Arithmetic { equation: None }`), and leaves product-consuming adds to the
    // widening path.
    let equations: Vec<StepEquation> = lifted
        .equations
        .into_iter()
        .filter(|equation| equation.carry_in.is_some())
        .collect();
    if equations.is_empty() {
        return Err(LiftRefusal::NoArithmeticStep);
    }
    Ok(equations)
}

/// Which word of a widening product a multiply writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordSlot {
    Low,
    High,
}

impl WordSlot {
    pub fn name(self) -> &'static str {
        match self {
            WordSlot::Low => "low",
            WordSlot::High => "high",
        }
    }
}

/// The signedness of a widening product (T11.22.2).
///
/// The low 64 bits of `x * y` are the same under either interpretation, but the
/// high word is not: for the bit pattern of `-1 * 1` the unsigned high word is
/// `0` and the signed high word is `0xffff_ffff_ffff_ffff`.  `umulh`/`mul`/
/// `mulx` are unsigned, `smulh` and one-operand `imul` are signed.  A signed and
/// an unsigned high word are therefore different quantities even for identical
/// operand bits, and the product atom carries this tag so the two can never
/// unify in the linear system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProductSemantics {
    Unsigned { width: u32 },
    Signed { width: u32 },
}

impl ProductSemantics {
    pub fn unsigned(width: u32) -> ProductSemantics {
        ProductSemantics::Unsigned { width }
    }

    pub fn signed(width: u32) -> ProductSemantics {
        ProductSemantics::Signed { width }
    }

    pub fn width(self) -> u32 {
        match self {
            ProductSemantics::Unsigned { width } | ProductSemantics::Signed { width } => width,
        }
    }

    pub fn is_signed(self) -> bool {
        matches!(self, ProductSemantics::Signed { .. })
    }
}

/// The sign correction `sigma` of a signed widening product (T11.24.3).
///
/// For a signed product the exact identity is
/// `left * right = low + B*high - B^2*sigma`, where `sigma = 1` exactly when the
/// 128-bit two's-complement product is negative.  The high word determines it:
/// `sigma` is the high word's sign bit, so the quantity is a function of the
/// high channel and the width alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SignedProductSign {
    high: String,
    width: u32,
}

impl SignedProductSign {
    pub fn new(high: impl Into<String>, width: u32) -> SignedProductSign {
        SignedProductSign {
            high: high.into(),
            width,
        }
    }

    /// The high-word channel the sign is read from.
    pub fn high(&self) -> &str {
        &self.high
    }

    /// The word width.
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn render(&self) -> String {
        format!("sign({})", self.high)
    }
}

/// The value a low/high pair reconstructs under a product interpretation.
/// Unsigned is the exact `low + B*high` (a `u128`); signed is
/// `low + B*high - B^2*sigma` (an `i128`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductReconstruction {
    Unsigned(u128),
    Signed(i128),
}

/// The typed product atom `left * right` with its signedness.
///
/// The product is one quantity in the linear system; the operands are not
/// expanded into cross terms.  Its two machine words are the separate channels
/// [`ProductChannels::low`] and [`ProductChannels::high`], related by
/// `left * right = low + B * high`.  The [`ProductSemantics`] tag is part of the
/// atom's identity, so an unsigned and a signed product over the same operands
/// are distinct quantities.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProductTerm {
    pub left: String,
    pub right: String,
    pub semantics: ProductSemantics,
}

impl ProductTerm {
    /// An unsigned `width`-bit product.  Unsigned is the default because that is
    /// what `ProductTerm::new` historically denoted and what `mul`/`umulh`
    /// produce.
    pub fn new(left: impl Into<String>, right: impl Into<String>) -> ProductTerm {
        ProductTerm::with_semantics(left, right, ProductSemantics::unsigned(LIMB_BITS))
    }

    pub fn with_semantics(
        left: impl Into<String>,
        right: impl Into<String>,
        semantics: ProductSemantics,
    ) -> ProductTerm {
        ProductTerm {
            left: left.into(),
            right: right.into(),
            semantics,
        }
    }

    pub fn render(&self) -> String {
        match self.semantics {
            ProductSemantics::Unsigned { .. } => format!("{}*{}", self.left, self.right),
            ProductSemantics::Signed { .. } => format!("signed({}*{})", self.left, self.right),
        }
    }

    pub fn operands(&self) -> [&str; 2] {
        [&self.left, &self.right]
    }
}

/// A paired widening multiply: the product atom and the two words the decoded
/// instruction pair writes.
///
/// The pairing is established from the operands (the two multiply instructions
/// read the *same* source values) and from the destination pair; it is never
/// inferred from the mnemonic alone.  `low` and `high` are versioned quantity
/// names such as `x13@1` / `x11@1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductChannels {
    pub product: ProductTerm,
    pub low: String,
    pub high: String,
    /// The signedness the pair's high word was decoded with.  It is carried
    /// explicitly as well as inside `product` so the decomposition certificate
    /// records it even if the atom is only inspected structurally.
    pub semantics: ProductSemantics,
}

impl ProductChannels {
    pub fn semantics(&self) -> ProductSemantics {
        self.semantics
    }

    pub fn low_quantity(&self) -> Quantity {
        Quantity::value(self.low.clone())
    }

    pub fn high_quantity(&self) -> Quantity {
        Quantity::value(self.high.clone())
    }

    pub fn product_quantity(&self) -> Quantity {
        Quantity::Product(self.product.clone())
    }

    /// `low + B*high - product = 0` for an unsigned product, i.e.
    /// `product = low + B*high`.  For a signed product the exact identity carries
    /// the sign correction (T11.24.3):
    ///
    /// ```text
    /// product = low + B*high - B^2*sigma,   sigma = sign bit of high
    /// ```
    ///
    /// so the signed relation is
    /// `low + B*high - B^2*sigma - product = 0`.  The correction is a typed
    /// channel, not a rounding: omitting it would reconstruct `B^2 - 1` for
    /// `-1 * 1` instead of `-1`.  The decomposition is linear in the product atom
    /// and the two channels; it never expands the operands.
    pub fn decomposition(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(self.low_quantity(), BasePoly::constant(1));
        relation.add_term(self.high_quantity(), BasePoly::base_pow(1));
        if self.semantics.is_signed() {
            relation.add_term(
                Quantity::ProductSign(SignedProductSign::new(
                    self.high.clone(),
                    self.semantics.width(),
                )),
                BasePoly::base_pow(2).neg(),
            );
        }
        relation.add_term(self.product_quantity(), BasePoly::constant(-1));
        relation
    }

    /// The same decomposition read as a multi-channel conservation: residual
    /// `product`, channels `low` (weight `B^0`) and `high` (weight `B^1`), plus
    /// the signed sign correction (weight `-B^2`) when the product is signed.
    pub fn invariant(&self) -> MultiChannelInvariant {
        let mut channels = vec![
            (BasePoly::constant(1), self.low_quantity()),
            (BasePoly::base_pow(1), self.high_quantity()),
        ];
        if self.semantics.is_signed() {
            channels.push((
                BasePoly::base_pow(2).neg(),
                Quantity::ProductSign(SignedProductSign::new(
                    self.high.clone(),
                    self.semantics.width(),
                )),
            ));
        }
        MultiChannelInvariant {
            residual: self.product_quantity(),
            channels,
        }
    }

    /// Reconstruct the product value from the two machine words under the
    /// recorded interpretation.  This is the decomposition evaluated at concrete
    /// words: unsigned is `low + B*high`; signed is `low + B*high - B^2*sigma`
    /// with `sigma` the high word's sign bit.
    pub fn reconstruct(&self, low: u128, high: u128) -> ProductReconstruction {
        let width = self.semantics.width();
        debug_assert!(width <= 64, "the limb product is at most 64 bits wide");
        let base = 1u128 << width;
        match self.semantics {
            ProductSemantics::Unsigned { .. } => ProductReconstruction::Unsigned(low + high * base),
            ProductSemantics::Signed { .. } => {
                let sigma = (high >> (width - 1)) & 1;
                let signed_high = if sigma == 1 {
                    high.wrapping_sub(base) as i128
                } else {
                    high as i128
                };
                ProductReconstruction::Signed(low as i128 + signed_high * (base as i128))
            }
        }
    }
}

/// One decoded widening-multiply write, before pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WideningWrite {
    pub mnemonic: String,
    pub slot: WordSlot,
    pub product: ProductTerm,
    pub destination: String,
    pub operands: Vec<String>,
    /// Index of the decoded instruction that produced this write (T11.22.3).
    pub instruction: usize,
}

/// A typed machine-state effect contributed by one decoded instruction
/// (T11.22.3).
///
/// The complete lifter gives **every** instruction exactly one effect.  An
/// arithmetic or widening write is modelled directly; a load, store, move or
/// flag write is typed but its value is not added to the linear system; an
/// instruction whose write is not modelled carries an [`Invalidation`] for the
/// live registers/flags/memory it overwrites.  Pairing and elimination refuse
/// across an invalidation instead of silently reading the old value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateEffect {
    /// Index of the instruction in the decoded body.
    pub instruction: usize,
    /// What the instruction does to the modelled machine state.
    pub kind: StateEffectKind,
    /// The live quantities the instruction overwrites without modelling them.
    pub invalidation: Option<Invalidation>,
}

/// The modelled part of one instruction's state change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateEffectKind {
    /// An add/sub equation.  `None` when the form is loop-control arithmetic
    /// that is deliberately kept out of the chain.
    Arithmetic { equation: Option<usize> },
    /// One or more widening-multiply writes (the indices into the write list).
    Widening { writes: Vec<usize> },
    /// A flag/carry write whose value is copied, not summed.
    FlagWrite,
    /// A load; the destinations are the registers it defines.
    Load { destinations: Vec<String> },
    /// A store; it writes memory but no modelled register value.
    Store,
    /// A register move or equivalent value copy.
    Move { destination: String, source: String },
    /// Control flow: no value or flag is written.
    Control,
    /// An instruction whose write is only known through its invalidation.
    Unmodelled,
}

/// The live state an instruction overwrites without contributing a modelled
/// equation (T11.22.3).  Register names are canonical bases (`x11`, `rax`),
/// not SSA versions, because the invalidation is about the architectural value.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Invalidation {
    pub registers: Vec<String>,
    pub flags: bool,
    pub memory: bool,
}

impl Invalidation {
    fn is_empty(&self) -> bool {
        self.registers.is_empty() && !self.flags && !self.memory
    }
}

/// The SSA-versioned event stream of a decoded body: the carry equations, the
/// widening writes, the typed per-instruction effects, and any multiplier-like
/// instruction that is not a 64x64->128 low/high pair.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BodyLift {
    equations: Vec<StepEquation>,
    /// Parallel to `equations`: the decoded instruction index of each equation.
    equation_instructions: Vec<usize>,
    widening: Vec<WideningWrite>,
    unsupported: Vec<(String, Vec<String>)>,
    flag: Option<String>,
    effects: Vec<StateEffect>,
}

enum WideningShape {
    Arm {
        slot: WordSlot,
        destination: usize,
        sources: [usize; 2],
        semantics: ProductSemantics,
    },
    X86Mul {
        semantics: ProductSemantics,
    },
    X86Mulx,
    Unsupported,
    NotWidening,
}

/// The signedness a decoded multiplier writes its high word with.
///
/// The low word of `mul` is the low 64 bits of either interpretation, so its
/// signedness is provisional and is replaced by the paired high word.  `umulh`,
/// x86 `mul` and `mulx` are unsigned; `smulh` and one-operand x86 `imul` are
/// signed.  Multi-operand `imul` and the `madd`/widening families are refused
/// elsewhere rather than guessed.
fn product_semantics(mnemonic: &str) -> ProductSemantics {
    match mnemonic {
        "smulh" | "imul" => ProductSemantics::signed(LIMB_BITS),
        _ => ProductSemantics::unsigned(LIMB_BITS),
    }
}

/// Recognise the instruction shapes that can yield a 64x64->128 product.
///
/// AArch64: `mul` is the low word, `umulh`/`smulh` the high word, both over the
/// same two source operands.  x86: one-operand `mul`/`imul` writes `rdx:rax`;
/// `mulx` names its two destinations.  Every other multiply-like mnemonic
/// (`madd`, `msub`, the 32x32 widening forms, multi-operand `imul`) is not a
/// 64x64->128 low/high pair and is refused rather than guessed.
fn widening_shape(arch: Arch, step: &Step) -> WideningShape {
    let n = step.operands.len();
    match arch {
        Arch::Arm => match step.mnemonic.as_str() {
            "mul" if n == 3 => WideningShape::Arm {
                slot: WordSlot::Low,
                destination: 0,
                sources: [1, 2],
                semantics: product_semantics(&step.mnemonic),
            },
            "umulh" | "smulh" if n == 3 => WideningShape::Arm {
                slot: WordSlot::High,
                destination: 0,
                sources: [1, 2],
                semantics: product_semantics(&step.mnemonic),
            },
            "mul" | "umulh" | "smulh" | "madd" | "msub" | "umull" | "smull" | "umaddl"
            | "smaddl" | "umlal" | "smlal" | "umsub" => WideningShape::Unsupported,
            _ => WideningShape::NotWidening,
        },
        Arch::X86 => match step.mnemonic.as_str() {
            "mul" | "imul" if n == 1 => WideningShape::X86Mul {
                semantics: product_semantics(&step.mnemonic),
            },
            "mulx" if n == 3 => WideningShape::X86Mulx,
            "mulx" | "imul" | "mul" => WideningShape::Unsupported,
            _ => WideningShape::NotWidening,
        },
    }
}

/// `true` when a versioned quantity name denotes an architectural zero register.
fn is_zero_operand(name: &str) -> bool {
    let base = name.split('@').next().unwrap_or(name);
    matches!(base, "xzr" | "wzr")
}

fn versioned_read(versions: &BTreeMap<String, usize>, operand: &str) -> String {
    let register = versioned_register(operand);
    let version = versions.get(&register).copied().unwrap_or(0);
    format!("{register}@{version}")
}

fn versioned_write(versions: &mut BTreeMap<String, usize>, operand: &str) -> String {
    let register = versioned_register(operand);
    let next = versions.get(&register).copied().unwrap_or(0) + 1;
    versions.insert(register.clone(), next);
    format!("{register}@{next}")
}

/// The symbol a read operand denotes.  A general register is resolved to its
/// current SSA version; a memory or immediate operand keeps its decoded text.
fn source_symbol(versions: &BTreeMap<String, usize>, operand: &str) -> String {
    if derive::is_general_register(operand) {
        versioned_read(versions, operand)
    } else {
        operand.trim().trim_start_matches('%').to_ascii_lowercase()
    }
}

/// Canonical architectural base of a register operand (`%X11` -> `x11`), or
/// `None` for a memory/immediate operand.
fn operand_base(operand: &str) -> Option<String> {
    let trimmed = operand.trim().trim_start_matches('%').to_ascii_lowercase();
    if derive::is_general_register(&trimmed) {
        Some(versioned_register(&trimmed))
    } else {
        None
    }
}

/// The base register of an SSA-versioned name (`x11@2` -> `x11`).
fn base_register(name: &str) -> &str {
    name.split('@').next().unwrap_or(name)
}

/// Record that `name` has appeared in the body, so an unmodelled write to it
/// is recognised as overwriting a live value.
fn mention(mentioned: &mut BTreeSet<String>, name: &str) {
    mentioned.insert(base_register(name).to_string());
}

/// The general registers named inside a memory operand (`[x15, x10, lsl #3]`).
fn address_registers(operand: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut Vec<String>| {
        if !token.is_empty() {
            if let Some(register) = operand_base(token) {
                if !out.contains(&register) {
                    out.push(register);
                }
            }
            token.clear();
        }
    };
    for ch in operand.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch.to_ascii_lowercase());
        } else {
            flush(&mut token, &mut out);
        }
    }
    flush(&mut token, &mut out);
    out
}

/// The base register of a bracketed memory operand, if it names one.
fn memory_base(operand: &str) -> Option<String> {
    let lower = operand.to_ascii_lowercase();
    let inner = &lower[lower.find('[')? + 1..];
    let end = inner
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(inner.len());
    operand_base(&inner[..end])
}

/// The register a load/store writes back to (pre-index `]!` or a post-index
/// operand following the memory operand).
fn memory_writeback_base(operands: &[String], index: usize) -> Option<String> {
    let operand = operands.get(index)?;
    if !operand.contains('[') {
        return None;
    }
    let pre_index = operand.contains("]!");
    let post_index = operands.len() > index + 1;
    if pre_index || post_index {
        memory_base(operand)
    } else {
        None
    }
}

/// How an instruction without an arithmetic form is classified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum OperandClass {
    Load,
    Store,
    Move,
    FlagWrite,
    Control,
    #[default]
    Unknown,
}

/// The register/flag/memory footprint inferred for one unmodelled instruction.
#[derive(Debug, Default)]
struct OperandAction {
    reads: Vec<String>,
    writes: Vec<String>,
    writes_flags: bool,
    reads_flags: bool,
    writes_memory: bool,
    class: OperandClass,
}

impl OperandAction {
    fn read(&mut self, operand: &str) {
        if operand.contains('[') {
            for register in address_registers(operand) {
                if !self.reads.contains(&register) {
                    self.reads.push(register);
                }
            }
        } else if let Some(register) = operand_base(operand) {
            if !self.reads.contains(&register) {
                self.reads.push(register);
            }
        }
    }

    fn write(&mut self, operand: &str) {
        if let Some(register) = operand_base(operand) {
            if !self.writes.contains(&register) {
                self.writes.push(register);
            }
        }
    }
}

/// Infer the state footprint of an instruction that has no arithmetic form.
///
/// The classification is deliberately conservative: an unknown mnemonic is
/// assumed to write its destination (operand 0 on both supported syntaxes) and
/// to write the flags.  The point is never to let an unmodelled write be
/// invisible; a false invalidation is a refusal, not a wrong pairing.
fn classify_unmodelled(arch: Arch, step: &Step) -> OperandAction {
    let mnemonic = step.mnemonic.as_str();
    let operands = &step.operands;
    let mut action = OperandAction::default();

    match arch {
        Arch::Arm => {
            if mnemonic.starts_with("ld") {
                action.class = OperandClass::Load;
                let destinations = usize::from(mnemonic == "ldp" || mnemonic == "ldnp") + 1;
                for operand in operands.iter().take(destinations) {
                    action.write(operand);
                }
                for (index, operand) in operands.iter().enumerate() {
                    if operand.contains('[') {
                        action.read(operand);
                        if let Some(base) = memory_writeback_base(operands, index) {
                            action.write(&base);
                        }
                    }
                }
                return action;
            }
            if mnemonic.starts_with("st") {
                action.class = OperandClass::Store;
                action.writes_memory = true;
                let values = usize::from(mnemonic == "stp" || mnemonic == "stnp") + 1;
                for operand in operands.iter().take(values) {
                    action.read(operand);
                }
                let mut memory_index = None;
                for (index, operand) in operands.iter().enumerate() {
                    if operand.contains('[') {
                        memory_index = Some(index);
                        action.read(operand);
                    }
                }
                if let Some(index) = memory_index {
                    if let Some(base) = memory_writeback_base(operands, index) {
                        action.write(&base);
                    }
                    for operand in operands.iter().skip(index + 1) {
                        action.read(operand);
                    }
                }
                if mnemonic.starts_with("stxr") || mnemonic.starts_with("stlxr") {
                    if let Some(status) = operands.first() {
                        action.write(status);
                    }
                }
                return action;
            }
            if mnemonic == "mov"
                || mnemonic.starts_with("mov")
                || mnemonic == "mvn"
                || mnemonic == "adr"
                || mnemonic == "adrp"
            {
                action.class = OperandClass::Move;
                if let Some(dest) = operands.first() {
                    action.write(dest);
                }
                if let Some(source) = operands.get(1) {
                    action.read(source);
                }
                return action;
            }
            if matches!(mnemonic, "cmp" | "cmn" | "tst" | "fcmp" | "fccmp") {
                action.class = OperandClass::FlagWrite;
                action.writes_flags = true;
                for operand in operands {
                    action.read(operand);
                }
                return action;
            }
            if matches!(
                mnemonic,
                "csel" | "csinc" | "csinv" | "csneg" | "cset" | "csetm" | "cinc" | "cinv" | "cneg"
            ) {
                // Reads flags, writes a value: a conditional move, not a
                // flag writer.
                action.class = OperandClass::Move;
                action.reads_flags = true;
                if let Some(dest) = operands.first() {
                    action.write(dest);
                }
                for operand in operands.iter().skip(1) {
                    action.read(operand);
                }
                return action;
            }
            if mnemonic == "b"
                || mnemonic.starts_with("b.")
                || matches!(
                    mnemonic,
                    "cbz"
                        | "cbnz"
                        | "tbz"
                        | "tbnz"
                        | "ret"
                        | "br"
                        | "blr"
                        | "bl"
                        | "nop"
                        | "hint"
                        | "svc"
                        | "eret"
                        | "brk"
                        | "udf"
                )
            {
                action.class = OperandClass::Control;
                if matches!(mnemonic, "bl" | "blr") {
                    action.write("x30");
                }
                for operand in operands {
                    action.read(operand);
                }
                return action;
            }
        }
        Arch::X86 => {
            if mnemonic == "mov" {
                let dest_memory = operands.first().is_some_and(|op| op.contains('['));
                let source_memory = operands.get(1).is_some_and(|op| op.contains('['));
                if dest_memory {
                    action.class = OperandClass::Store;
                    action.writes_memory = true;
                    if let Some(dest) = operands.first() {
                        action.read(dest);
                    }
                    if let Some(source) = operands.get(1) {
                        action.read(source);
                    }
                } else if source_memory {
                    action.class = OperandClass::Load;
                    if let Some(dest) = operands.first() {
                        action.write(dest);
                    }
                    if let Some(source) = operands.get(1) {
                        action.read(source);
                    }
                } else {
                    action.class = OperandClass::Move;
                    if let Some(dest) = operands.first() {
                        action.write(dest);
                    }
                    if let Some(source) = operands.get(1) {
                        action.read(source);
                    }
                }
                return action;
            }
            if matches!(mnemonic, "movzx" | "movsx" | "movsxd" | "lea") {
                action.class = OperandClass::Load;
                if let Some(dest) = operands.first() {
                    action.write(dest);
                }
                if let Some(source) = operands.get(1) {
                    action.read(source);
                }
                return action;
            }
            if mnemonic == "pop" {
                action.class = OperandClass::Load;
                if let Some(dest) = operands.first() {
                    action.write(dest);
                }
                return action;
            }
            if mnemonic == "push" {
                action.class = OperandClass::Store;
                action.writes_memory = true;
                if let Some(source) = operands.first() {
                    action.read(source);
                }
                return action;
            }
            if mnemonic.starts_with("cmov") || mnemonic.starts_with("set") {
                action.class = OperandClass::Move;
                action.reads_flags = true;
                if let Some(dest) = operands.first() {
                    action.write(dest);
                }
                for operand in operands.iter().skip(1) {
                    action.read(operand);
                }
                return action;
            }
            if matches!(mnemonic, "cmp" | "test") {
                action.class = OperandClass::FlagWrite;
                action.writes_flags = true;
                for operand in operands {
                    action.read(operand);
                }
                return action;
            }
            if matches!(
                mnemonic,
                "inc"
                    | "dec"
                    | "neg"
                    | "not"
                    | "xor"
                    | "and"
                    | "or"
                    | "shl"
                    | "shr"
                    | "sal"
                    | "sar"
                    | "rol"
                    | "ror"
            ) {
                action.class = OperandClass::FlagWrite;
                action.writes_flags = mnemonic != "not";
                if let Some(dest) = operands.first() {
                    action.write(dest);
                }
                for operand in operands {
                    action.read(operand);
                }
                return action;
            }
            if mnemonic == "jmp"
                || (mnemonic.starts_with('j') && mnemonic.len() > 1)
                || matches!(
                    mnemonic,
                    "call" | "ret" | "nop" | "syscall" | "int3" | "loop"
                )
            {
                action.class = OperandClass::Control;
                for operand in operands {
                    action.read(operand);
                }
                return action;
            }
        }
    }

    // Conservative fallback: destination-first on both architectures, assume
    // the flags are written, and treat a bracketed operand as a memory write.
    action.class = OperandClass::Unknown;
    if let Some(dest) = operands.first() {
        action.write(dest);
    }
    for operand in operands.iter().skip(1) {
        action.read(operand);
    }
    action.writes_flags = true;
    if operands.iter().any(|operand| operand.contains('[')) {
        action.writes_memory = true;
    }
    action
}

/// Version every live register an unmodelled instruction overwrites and
/// return the typed invalidation, if it overwrote anything that was live.
fn apply_unmodelled_writes(
    register_version: &mut BTreeMap<String, usize>,
    mentioned: &mut BTreeSet<String>,
    writes: &[String],
    action: &OperandAction,
    flags_mentioned: &mut bool,
) -> Option<Invalidation> {
    let mut invalidation = Invalidation::default();
    for register in writes {
        if mentioned.contains(register) || register_version.contains_key(register) {
            let next = register_version.get(register).copied().unwrap_or(0) + 1;
            register_version.insert(register.clone(), next);
            if !invalidation.registers.contains(register) {
                invalidation.registers.push(register.clone());
            }
        }
        mentioned.insert(register.clone());
    }
    if action.writes_flags {
        if *flags_mentioned {
            invalidation.flags = true;
        }
        *flags_mentioned = true;
    }
    if action.writes_memory {
        invalidation.memory = true;
    }
    if invalidation.is_empty() {
        None
    } else {
        Some(invalidation)
    }
}

/// The complete machine-state lifter: carry equations, widening multiplies,
/// the non-carry add/sub that consumes their words, and a typed effect for
/// **every** other instruction (T11.22.3).
///
/// The register/carry versioning is the same scheme the old body lifter used.
/// A widening multiply bumps its destination version, so a later read of that
/// register denotes the written word while the multiply itself reads the old
/// version.  A non-carry-reading `adds`/`subs` is included as an equation only
/// when it consumes a product word; loop-control arithmetic is recorded as
/// `Arithmetic { equation: None }`.  An instruction with no arithmetic form is
/// classified (load/store/move/flag/control), its live writes are versioned,
/// and its overwrite of a live register/flag is recorded as an [`Invalidation`]
/// for pairing and elimination to refuse across.
fn lift_body_events(arch: Arch, body: &[Step]) -> Result<BodyLift, LiftRefusal> {
    let sem = arch.semantics();
    let semantic = |step: &Step| {
        sem.get(step.mnemonic.as_str())
            .copied()
            .unwrap_or(derive::NO_SEMANTICS)
    };

    let (mut adds, mut subs, mut candidates) = (false, false, 0usize);
    for step in body {
        let info = semantic(step);
        if info.form.is_none() || !info.reads_carry {
            continue;
        }
        candidates += 1;
        match info.form {
            Some(Form::Add) => adds = true,
            Some(Form::Sub) => subs = true,
            None => {}
        }
    }
    if adds && subs {
        return Err(LiftRefusal::AmbiguousForm { candidates });
    }

    let flag = derive::carried_flag_register(arch.as_str(), body);
    let mut register_version: BTreeMap<String, usize> = BTreeMap::new();
    let mut carry_writes: usize = 0;
    let mut product_words: BTreeSet<String> = BTreeSet::new();
    let mut equations = Vec::new();
    let mut equation_instructions = Vec::new();
    let mut widening = Vec::new();
    let mut unsupported = Vec::new();
    // T11.22.3: every instruction contributes exactly one effect.  `mentioned`
    // records the architectural registers that have appeared (read or written)
    // so an unmodelled write can be recognised as overwriting a live value;
    // `flags_mentioned` does the same for the carry chain.
    let mut effects: Vec<StateEffect> = Vec::new();
    let mut mentioned: BTreeSet<String> = BTreeSet::new();
    let mut flags_mentioned = false;

    for (instruction, step) in body.iter().enumerate() {
        match widening_shape(arch, step) {
            WideningShape::Arm {
                slot,
                destination,
                sources,
                semantics,
            } => {
                let dest = step
                    .operands
                    .get(destination)
                    .cloned()
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                if !derive::is_general_register(&dest) {
                    return Err(LiftRefusal::UnsupportedShape);
                }
                let left_operand = step
                    .operands
                    .get(sources[0])
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                let right_operand = step
                    .operands
                    .get(sources[1])
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                let left = source_symbol(&register_version, left_operand);
                let right = source_symbol(&register_version, right_operand);
                let written = versioned_write(&mut register_version, &dest);
                mention(&mut mentioned, &left);
                mention(&mut mentioned, &right);
                mention(&mut mentioned, &written);
                product_words.insert(written.clone());
                let write = widening.len();
                widening.push(WideningWrite {
                    mnemonic: step.mnemonic.clone(),
                    slot,
                    product: ProductTerm::with_semantics(left, right, semantics),
                    destination: written,
                    operands: step.operands.clone(),
                    instruction,
                });
                effects.push(StateEffect {
                    instruction,
                    kind: StateEffectKind::Widening {
                        writes: vec![write],
                    },
                    invalidation: None,
                });
                continue;
            }
            WideningShape::X86Mul { semantics } => {
                let source_operand = step
                    .operands
                    .first()
                    .cloned()
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                let accumulation = versioned_read(&register_version, "rax");
                let source = source_symbol(&register_version, &source_operand);
                let low = versioned_write(&mut register_version, "rax");
                let high = versioned_write(&mut register_version, "rdx");
                mention(&mut mentioned, &accumulation);
                mention(&mut mentioned, &source);
                mention(&mut mentioned, &low);
                mention(&mut mentioned, &high);
                product_words.insert(low.clone());
                product_words.insert(high.clone());
                let low_write = widening.len();
                widening.push(WideningWrite {
                    mnemonic: step.mnemonic.clone(),
                    slot: WordSlot::Low,
                    product: ProductTerm::with_semantics(
                        accumulation.clone(),
                        source.clone(),
                        semantics,
                    ),
                    destination: low,
                    operands: step.operands.clone(),
                    instruction,
                });
                widening.push(WideningWrite {
                    mnemonic: step.mnemonic.clone(),
                    slot: WordSlot::High,
                    product: ProductTerm::with_semantics(accumulation, source, semantics),
                    destination: high,
                    operands: step.operands.clone(),
                    instruction,
                });
                effects.push(StateEffect {
                    instruction,
                    kind: StateEffectKind::Widening {
                        writes: vec![low_write, low_write + 1],
                    },
                    invalidation: None,
                });
                continue;
            }
            WideningShape::X86Mulx => {
                let high_operand = step
                    .operands
                    .first()
                    .cloned()
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                let low_operand = step
                    .operands
                    .get(1)
                    .cloned()
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                let source_operand = step
                    .operands
                    .get(2)
                    .cloned()
                    .ok_or(LiftRefusal::UnsupportedShape)?;
                if !derive::is_general_register(&high_operand)
                    || !derive::is_general_register(&low_operand)
                {
                    return Err(LiftRefusal::UnsupportedShape);
                }
                let implicit = versioned_read(&register_version, "rdx");
                let source = source_symbol(&register_version, &source_operand);
                let high = versioned_write(&mut register_version, &high_operand);
                let low = versioned_write(&mut register_version, &low_operand);
                mention(&mut mentioned, &implicit);
                mention(&mut mentioned, &source);
                mention(&mut mentioned, &high);
                mention(&mut mentioned, &low);
                product_words.insert(low.clone());
                product_words.insert(high.clone());
                let low_write = widening.len();
                widening.push(WideningWrite {
                    mnemonic: step.mnemonic.clone(),
                    slot: WordSlot::Low,
                    product: ProductTerm::new(implicit.clone(), source.clone()),
                    destination: low,
                    operands: step.operands.clone(),
                    instruction,
                });
                widening.push(WideningWrite {
                    mnemonic: step.mnemonic.clone(),
                    slot: WordSlot::High,
                    product: ProductTerm::new(implicit, source),
                    destination: high,
                    operands: step.operands.clone(),
                    instruction,
                });
                effects.push(StateEffect {
                    instruction,
                    kind: StateEffectKind::Widening {
                        writes: vec![low_write, low_write + 1],
                    },
                    invalidation: None,
                });
                continue;
            }
            WideningShape::Unsupported => {
                unsupported.push((step.mnemonic.clone(), step.operands.clone()));
                effects.push(StateEffect {
                    instruction,
                    kind: StateEffectKind::Unmodelled,
                    invalidation: None,
                });
                continue;
            }
            WideningShape::NotWidening => {}
        }

        let info = semantic(step);
        if info.form.is_none() {
            // T11.22.3: an instruction with no arithmetic form is not skipped.
            // Classify what it writes, version any live register it clobbers,
            // and record a typed invalidation for pairing/elimination to refuse
            // across.
            let action = classify_unmodelled(arch, step);
            for read in &action.reads {
                mentioned.insert(read.clone());
            }
            let invalidation = apply_unmodelled_writes(
                &mut register_version,
                &mut mentioned,
                &action.writes,
                &action,
                &mut flags_mentioned,
            );
            let kind = match action.class {
                OperandClass::Load => StateEffectKind::Load {
                    destinations: action.writes.clone(),
                },
                OperandClass::Store => StateEffectKind::Store,
                OperandClass::Move => StateEffectKind::Move {
                    destination: action.writes.first().cloned().unwrap_or_default(),
                    source: action.reads.first().cloned().unwrap_or_default(),
                },
                OperandClass::FlagWrite => StateEffectKind::FlagWrite,
                OperandClass::Control => StateEffectKind::Control,
                OperandClass::Unknown => StateEffectKind::Unmodelled,
            };
            if action.reads_flags || action.writes_flags {
                flags_mentioned = true;
            }
            effects.push(StateEffect {
                instruction,
                kind,
                invalidation,
            });
            continue;
        }
        if info.self_carry_materialisation {
            if let Some(dest) = info.dest.and_then(|idx| step.operands.get(idx)) {
                let register = versioned_register(dest);
                let next = register_version.get(&register).copied().unwrap_or(0) + 1;
                register_version.insert(register.clone(), next);
                mentioned.insert(register);
            }
            flags_mentioned = true;
            effects.push(StateEffect {
                instruction,
                kind: StateEffectKind::FlagWrite,
                invalidation: None,
            });
            continue;
        }

        let dest = info.dest.ok_or(LiftRefusal::UnsupportedShape)?;
        let (left_ix, right_ix) = match info.sources {
            [left, right] => (*left, *right),
            _ => return Err(LiftRefusal::UnsupportedShape),
        };
        let dest_operand = step
            .operands
            .get(dest)
            .cloned()
            .ok_or(LiftRefusal::UnsupportedShape)?;
        if !derive::is_general_register(&dest_operand) {
            return Err(LiftRefusal::UnsupportedShape);
        }
        let left_operand = step
            .operands
            .get(left_ix)
            .cloned()
            .ok_or(LiftRefusal::UnsupportedShape)?;
        let right_operand = step
            .operands
            .get(right_ix)
            .cloned()
            .ok_or(LiftRefusal::UnsupportedShape)?;
        let left = source_symbol(&register_version, &left_operand);
        let right = source_symbol(&register_version, &right_operand);
        let left_is_zero = is_zero_operand(&left);
        let right_is_zero = is_zero_operand(&right);
        let consumes_product = (!left_is_zero && product_words.contains(&left))
            || (!right_is_zero && product_words.contains(&right));
        let reads_carry = info.reads_carry;
        let writes_carry = info.writes_carry;
        let carry_in_index = carry_writes;
        if writes_carry {
            carry_writes += 1;
        }
        let carry_out_index = carry_writes;
        mention(&mut mentioned, &left);
        mention(&mut mentioned, &right);
        let written = versioned_write(&mut register_version, &dest_operand);
        mention(&mut mentioned, &written);
        if reads_carry || writes_carry {
            flags_mentioned = true;
        }

        if !reads_carry && !consumes_product {
            effects.push(StateEffect {
                instruction,
                kind: StateEffectKind::Arithmetic { equation: None },
                invalidation: None,
            });
            continue;
        }

        let encoding = derive::carry_encoding(
            arch.as_str(),
            info.form == Some(Form::Sub),
            flag.as_deref().unwrap_or("CF"),
            Some(&info),
        );
        let carry_in = if reads_carry {
            Some(CarryTerm {
                register: format!("c{carry_in_index}"),
                encoding,
            })
        } else {
            None
        };
        let carry_out = if writes_carry {
            Some(CarryTerm {
                register: format!("c{carry_out_index}"),
                encoding,
            })
        } else {
            None
        };
        let equation = equations.len();
        equations.push(StepEquation {
            arch,
            form: info.form.expect("checked above"),
            result: written,
            left,
            right,
            carry_in,
            carry_out,
            word: None,
        });
        equation_instructions.push(instruction);
        effects.push(StateEffect {
            instruction,
            kind: StateEffectKind::Arithmetic {
                equation: Some(equation),
            },
            invalidation: None,
        });
    }

    Ok(BodyLift {
        equations,
        equation_instructions,
        widening,
        unsupported,
        flag,
        effects,
    })
}

/// The typed machine-state effect of every instruction in `body` (T11.22.3).
///
/// The returned vector is the same length as `body` and in program order.  It
/// is the complete lifter's account of the body: no instruction is skipped.
pub fn state_effects(arch: Arch, body: &[Step]) -> Result<Vec<StateEffect>, LiftRefusal> {
    Ok(lift_body_events(arch, body)?.effects)
}

/// A register in `low`'s product that an invalidation overwrites between the
/// two halves of the pair (T11.22.3).
fn invalidation_between(
    effects: &[StateEffect],
    low: &WideningWrite,
    high: &WideningWrite,
) -> Option<String> {
    let first = low.instruction.min(high.instruction);
    let last = low.instruction.max(high.instruction);
    let operands = [
        base_register(&low.product.left),
        base_register(&low.product.right),
    ];
    for effect in effects {
        if effect.instruction <= first || effect.instruction >= last {
            continue;
        }
        let Some(invalidation) = &effect.invalidation else {
            continue;
        };
        for register in &invalidation.registers {
            if operands.contains(&register.as_str()) {
                return Some(register.clone());
            }
        }
    }
    None
}

/// Pair the widening writes into low/high channels.
///
/// Two writes pair only when they read the same (versioned) product and write
/// distinct destinations.  A low word without a high word, or a high word
/// without a low word, is refused; it is never completed by guessing.  An
/// invalidation of a product operand between the two writes is a typed refusal:
/// the later half would read a different value than the earlier half
/// (T11.22.3).
fn pair_widening_writes(
    writes: &[WideningWrite],
    effects: &[StateEffect],
) -> Result<Vec<ProductChannels>, CompositionRefusal> {
    let mut used = vec![false; writes.len()];
    let mut pairs = Vec::new();
    for (i, low) in writes.iter().enumerate() {
        if used[i] || low.slot != WordSlot::Low {
            continue;
        }
        // An intervening write to a product operand means the two halves do
        // not read one value.  Check it before matching, so the refusal names
        // the invalidation rather than merely "unpaired".
        for high in writes.iter().filter(|write| write.slot == WordSlot::High) {
            if let Some(register) = invalidation_between(effects, low, high) {
                return Err(CompositionRefusal::WideningProductInvalidated {
                    register,
                    mnemonic: low.mnemonic.clone(),
                });
            }
        }
        let matches: Vec<usize> = writes
            .iter()
            .enumerate()
            .filter(|(j, high)| {
                !used[*j]
                    && high.slot == WordSlot::High
                    && high.product.left == low.product.left
                    && high.product.right == low.product.right
            })
            .map(|(j, _)| j)
            .collect();
        match matches.as_slice() {
            [] => {
                return Err(CompositionRefusal::WideningProductUnpaired {
                    mnemonic: low.mnemonic.clone(),
                    operands: low.operands.clone(),
                    slot: low.slot.name().to_string(),
                });
            }
            [high_index] => {
                let high = &writes[*high_index];
                if high.destination == low.destination {
                    return Err(CompositionRefusal::WideningProductAmbiguous {
                        product: low.product.render(),
                        slot: low.slot.name().to_string(),
                        candidates: 2,
                    });
                }
                used[i] = true;
                used[*high_index] = true;
                // The low word of `mul` is the low 64 bits of either
                // interpretation; the pair's signedness is fixed by the high
                // word.  `mul` pairs with either `umulh` or `smulh` for this
                // reason, and a signed high word never unifies with an unsigned
                // one because the tag is part of the product atom (T11.22.2).
                let product = ProductTerm::with_semantics(
                    low.product.left.clone(),
                    low.product.right.clone(),
                    high.product.semantics,
                );
                pairs.push(ProductChannels {
                    semantics: product.semantics,
                    product,
                    low: low.destination.clone(),
                    high: high.destination.clone(),
                });
            }
            _ => {
                return Err(CompositionRefusal::WideningProductAmbiguous {
                    product: low.product.render(),
                    slot: low.slot.name().to_string(),
                    candidates: matches.len(),
                });
            }
        }
    }
    if let Some((_, write)) = writes.iter().enumerate().find(|(index, _)| !used[*index]) {
        return Err(CompositionRefusal::WideningProductUnpaired {
            mnemonic: write.mnemonic.clone(),
            operands: write.operands.clone(),
            slot: write.slot.name().to_string(),
        });
    }
    Ok(pairs)
}

/// The product channels of a decoded body, or the exact reason the pair is not
/// established.
pub fn widening_products(
    arch: Arch,
    body: &[Step],
) -> Result<Vec<ProductChannels>, CompositionRefusal> {
    let lifted = lift_body_events(arch, body)
        .map_err(|reason| CompositionRefusal::LiftRefused { reason })?;
    if let Some((mnemonic, operands)) = lifted.unsupported.first() {
        return Err(CompositionRefusal::WideningProductUnchanneled {
            mnemonic: mnemonic.clone(),
            operands: operands.clone(),
        });
    }
    pair_widening_writes(&lifted.widening, &lifted.effects)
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

/// A bound iteration index: the variable a summation's summand ranges over
/// (`k` in `\k. ...`).  It is a distinct type from [`Expr`] so a state read's
/// index cannot be confused with an arbitrary index-arithmetic term.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IndexVar(String);

impl IndexVar {
    pub fn new(name: impl Into<String>) -> IndexVar {
        IndexVar(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The recorded justification for rendering a state read unindexed (T11.22.7).
///
/// A summand may omit the binder from a state read only when the decoded loop
/// region provably does not write that value.  The fact is stored on the read,
/// so an unindexed read is never a bare assertion: it names the SSA property
/// that licenses it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvarianceFact {
    /// The decoded region writes no version of `base`, so the value the read
    /// denotes is the same on every iteration.
    NotWrittenInRegion { base: String },
}

/// One read of a machine-state value inside an indexed summand.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StateRead {
    quantity: ValueTerm,
    index: Option<IndexVar>,
    invariance: Option<InvarianceFact>,
}

impl StateRead {
    /// The value read.
    pub fn quantity(&self) -> &ValueTerm {
        &self.quantity
    }

    /// The iteration variable the value is read at, or `None` when invariant.
    pub fn index(&self) -> Option<&IndexVar> {
        self.index.as_ref()
    }

    /// The justification recorded for an unindexed read.
    pub fn invariance(&self) -> Option<&InvarianceFact> {
        self.invariance.as_ref()
    }

    /// Render the read: `base k` when indexed, the versioned symbol otherwise.
    pub fn render(&self) -> String {
        let name = self.quantity.render();
        match &self.index {
            Some(var) => {
                let base = match split_version(&name) {
                    Some((base, _)) => base.to_string(),
                    None => name,
                };
                format!("{base} {}", var.as_str())
            }
            None => name,
        }
    }

    /// A read indexed by `var` (the value changes per iteration).
    fn indexed(quantity: ValueTerm, var: &IndexVar) -> StateRead {
        StateRead {
            quantity,
            index: Some(var.clone()),
            invariance: None,
        }
    }

    /// An unindexed read, with the invariance fact that licenses it.
    fn invariant(quantity: ValueTerm, base: String) -> StateRead {
        StateRead {
            quantity,
            index: None,
            invariance: Some(InvarianceFact::NotWrittenInRegion { base }),
        }
    }
}

/// The value bases a decoded loop region writes, used to decide whether a state
/// read may stay unindexed (T11.22.7).
///
/// [`RegionWrites::unknown`] is conservative: with no SSA summary every read is
/// indexed, so the summand always depends on `k`.  A known region indexes the
/// bases it writes and leaves the rest unindexed *with a recorded
/// [`InvarianceFact`]*.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct RegionWrites {
    known: bool,
    written: BTreeSet<String>,
}

impl RegionWrites {
    /// No SSA summary: every state read is indexed.
    pub fn unknown() -> RegionWrites {
        RegionWrites::default()
    }

    /// A decoded region that writes exactly `bases`.
    pub fn of_written<I, S>(bases: I) -> RegionWrites
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        RegionWrites {
            known: true,
            written: bases.into_iter().map(Into::into).collect(),
        }
    }

    /// The bases a decoded step slice writes, from the instruction semantics'
    /// destination operands plus the widening-multiply and load/move shapes the
    /// arithmetic lifter recognises.  An unrecognised mnemonic contributes no
    /// write, so the only possible error is to over-index (never to claim an
    /// unfounded invariance).
    pub fn from_body(arch: Arch, body: &[Step]) -> RegionWrites {
        let sem = arch.semantics();
        let mut written = BTreeSet::new();
        for step in body {
            let mut destinations: Vec<String> = Vec::new();
            if let Some(info) = sem.get(step.mnemonic.as_str()) {
                if let Some(dest) = info.dest {
                    if let Some(operand) = step.operands.get(dest) {
                        destinations.push(versioned_register(operand));
                    }
                }
            }
            match widening_shape(arch, step) {
                WideningShape::Arm { destination, .. } => {
                    if let Some(operand) = step.operands.get(destination) {
                        destinations.push(versioned_register(operand));
                    }
                }
                WideningShape::X86Mul { .. } => {
                    destinations.push("rax".to_string());
                    destinations.push("rdx".to_string());
                }
                WideningShape::X86Mulx => {
                    for dest in [0usize, 1] {
                        if let Some(operand) = step.operands.get(dest) {
                            destinations.push(versioned_register(operand));
                        }
                    }
                }
                WideningShape::Unsupported | WideningShape::NotWidening => {}
            }
            let mnemonic = step.mnemonic.as_str();
            let load_or_move = mnemonic.starts_with("ldr")
                || matches!(
                    mnemonic,
                    "mov" | "movz" | "movn" | "movk" | "movq" | "movl" | "lea" | "adr" | "adrp"
                );
            if load_or_move {
                if let Some(operand) = step.operands.first() {
                    destinations.push(versioned_register(operand));
                }
            }
            for destination in destinations {
                let base = match destination.split('@').next() {
                    Some(base) => base.to_string(),
                    None => destination,
                };
                if derive::is_general_register(&base) {
                    written.insert(base);
                }
            }
        }
        RegionWrites {
            known: true,
            written,
        }
    }

    /// Whether a value base may change per iteration.  An unknown region answers
    /// `true` for every base.
    pub fn writes(&self, base: &str) -> bool {
        !self.known || self.written.contains(base)
    }

    /// Whether the summary is known (as opposed to conservative).
    pub fn is_known(&self) -> bool {
        self.known
    }

    /// The written bases, when known.
    pub fn written(&self) -> &BTreeSet<String> {
        &self.written
    }
}

/// A symbolic index, count, or indexed summand expression.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expr {
    Var(String),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    StateRead(Box<StateRead>),
    /// A binder `\var. body`, the only binding form an indexed summand can
    /// contain.  It exists so substitution is capture-avoiding under a nested
    /// binder as well as under the sum's own binder.
    Bind(IndexVar, Box<Expr>),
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

    /// A binder `\var. body`.
    pub fn bind(var: IndexVar, body: Expr) -> Expr {
        Expr::Bind(var, Box::new(body))
    }

    /// The expression without surrounding parentheses.
    pub fn bare(&self) -> String {
        match self {
            Expr::Var(name) => name.clone(),
            Expr::Add(left, right) => format!("{} + {}", left.bare(), right.bare()),
            other => other.render(),
        }
    }

    /// Render as a `num` term (schematic HOL text, matching the project's
    /// existing invariant renderer).
    pub fn render(&self) -> String {
        match self {
            Expr::Var(name) => name.clone(),
            Expr::Add(left, right) => format!("{} + {}", left.render(), right.render()),
            Expr::Mul(left, right) => format!("({} * {})", left.render(), right.render()),
            Expr::StateRead(read) => read.render(),
            Expr::Bind(var, body) => format!("\\{}. {}", var.as_str(), body.render()),
        }
    }

    /// The free variables of the expression.
    pub fn free_vars(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        self.collect_free(&mut out);
        out
    }

    fn collect_free(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Var(name) => {
                out.insert(name.clone());
            }
            Expr::Add(left, right) | Expr::Mul(left, right) => {
                left.collect_free(out);
                right.collect_free(out);
            }
            Expr::StateRead(read) => {
                if let Some(var) = &read.index {
                    out.insert(var.as_str().to_string());
                }
            }
            Expr::Bind(binder, body) => {
                let mut inner = BTreeSet::new();
                body.collect_free(&mut inner);
                inner.remove(binder.as_str());
                out.extend(inner);
            }
        }
    }

    fn collect_reads<'a>(&'a self, out: &mut Vec<&'a StateRead>) {
        match self {
            Expr::Var(_) => {}
            Expr::Add(left, right) | Expr::Mul(left, right) => {
                left.collect_reads(out);
                right.collect_reads(out);
            }
            Expr::StateRead(read) => out.push(read),
            Expr::Bind(_, body) => body.collect_reads(out),
        }
    }

    /// Capture-avoiding substitution of `term` for the free variable `var`.
    ///
    /// Substituting under a binder whose name occurs free in `term` renames the
    /// binder (`\k. j + k` substituted with `j := k` becomes `\k'. k + k'`).
    pub fn subst(&self, var: &IndexVar, term: &Expr) -> Expr {
        match self {
            Expr::Var(name) => {
                if name == var.as_str() {
                    term.clone()
                } else {
                    self.clone()
                }
            }
            Expr::Add(left, right) => Expr::Add(
                Box::new(left.subst(var, term)),
                Box::new(right.subst(var, term)),
            ),
            Expr::Mul(left, right) => Expr::Mul(
                Box::new(left.subst(var, term)),
                Box::new(right.subst(var, term)),
            ),
            Expr::StateRead(read) => {
                if read.index.as_ref() == Some(var) {
                    // A state-read index is a variable slot; only a plain
                    // variable term can replace it.
                    if let Expr::Var(name) = term {
                        let mut replaced = (**read).clone();
                        replaced.index = Some(IndexVar::new(name));
                        return Expr::StateRead(Box::new(replaced));
                    }
                }
                self.clone()
            }
            Expr::Bind(binder, body) => {
                if binder == var {
                    // `var` is shadowed here; no free occurrence to replace.
                    return self.clone();
                }
                if term.free_vars().contains(binder.as_str()) {
                    let mut taken = body.free_vars();
                    taken.extend(term.free_vars());
                    taken.insert(var.as_str().to_string());
                    let fresh = fresh_index_var(binder, &taken);
                    let renamed = body.subst(binder, &Expr::Var(fresh.as_str().to_string()));
                    Expr::Bind(fresh, Box::new(renamed.subst(var, term)))
                } else {
                    Expr::Bind(binder.clone(), Box::new(body.subst(var, term)))
                }
            }
        }
    }
}

/// A binder name not occurring in `taken`.
fn fresh_index_var(binder: &IndexVar, taken: &BTreeSet<String>) -> IndexVar {
    let mut suffix = 1usize;
    loop {
        let candidate = format!("{}_f{}", binder.as_str(), suffix);
        if !taken.contains(&candidate) {
            return IndexVar::new(candidate);
        }
        suffix += 1;
    }
}

/// A typed indexed summand: the iteration binder and the expression it ranges
/// over (T11.22.7).  The summand is *not* a rendered string: the state reads it
/// contains are typed, and each one either carries the binder
/// ([`StateRead::index`]) or a recorded invariance fact explaining why it may
/// stay fixed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct IndexedExpr {
    var: IndexVar,
    body: Expr,
}

impl IndexedExpr {
    pub fn new(var: IndexVar, body: Expr) -> IndexedExpr {
        IndexedExpr { var, body }
    }

    /// The binder.
    pub fn index(&self) -> &IndexVar {
        &self.var
    }

    /// The body the binder ranges over.
    pub fn body(&self) -> &Expr {
        &self.body
    }

    /// The typed indexed form of a per-iteration contribution.  A state read
    /// whose base the region writes (or whose region is unknown) is indexed by
    /// `var`; an unindexed read records that the region does not write it.
    pub fn of_quantity(quantity: &Quantity, var: &IndexVar, region: &RegionWrites) -> IndexedExpr {
        IndexedExpr {
            var: var.clone(),
            body: indexed_body(quantity, var, region),
        }
    }

    /// Render as the kernel's `num`-indexed finite sum, matching
    /// `tools/telescope_check.ml`: `seq_sum (\k. body) bound`.
    pub fn render_sum(&self, bound: &str) -> String {
        format!(
            "seq_sum (\\{}. {}) {}",
            self.var.as_str(),
            self.body.render(),
            bound
        )
    }

    /// Render the weighted (schoolbook positional) sum
    /// `seq_sum (\k. 2 EXP (64 * (outer + k)) * body) bound`.
    pub fn render_weighted_sum(&self, bound: &str, outer: &str) -> String {
        format!(
            "seq_sum (\\{k}. 2 EXP (64 * ({outer} + {k})) * {body}) {bound}",
            k = self.var.as_str(),
            outer = outer,
            body = self.body.render(),
            bound = bound
        )
    }

    /// Render a sum weighted by the positional base at its own binder:
    /// `seq_sum (\k. 2 EXP (64 * k) * body) bound` (T11.26.1).
    pub fn render_positional_sum(&self, bound: &str) -> String {
        format!(
            "seq_sum (\\{k}. 2 EXP (64 * {k}) * {body}) {bound}",
            k = self.var.as_str(),
            body = self.body.render(),
            bound = bound
        )
    }

    /// Every state read in the body, in left-to-right order.
    pub fn reads(&self) -> Vec<&StateRead> {
        let mut out = Vec::new();
        self.body.collect_reads(&mut out);
        out
    }
}

/// Build the typed body for a per-iteration contribution.
fn indexed_body(quantity: &Quantity, var: &IndexVar, region: &RegionWrites) -> Expr {
    match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(name.clone()),
            var,
            region,
        ))),
        Quantity::Product(product) => Expr::Mul(
            Box::new(Expr::StateRead(Box::new(state_read(
                ValueTerm::Name(product.left.clone()),
                var,
                region,
            )))),
            Box::new(Expr::StateRead(Box::new(state_read(
                ValueTerm::Name(product.right.clone()),
                var,
                region,
            )))),
        ),
        Quantity::CarryLabel(name) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(name.clone()),
            var,
            region,
        ))),
        Quantity::Overflow(channel) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(channel.label().to_string()),
            var,
            region,
        ))),
        Quantity::ProductSign(sign) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(sign.render()),
            var,
            region,
        ))),
        Quantity::Carry(carry) => Expr::StateRead(Box::new(state_read(
            ValueTerm::Name(carry.render()),
            var,
            region,
        ))),
        Quantity::Value(other) => Expr::Var(other.render()),
    }
}

/// A state read indexed by `var` when the region writes the read's base, and
/// unindexed with a recorded invariance fact otherwise.
fn state_read(quantity: ValueTerm, var: &IndexVar, region: &RegionWrites) -> StateRead {
    let name = quantity.render();
    let base = match split_version(&name) {
        Some((base, _)) => base.to_string(),
        None => name.clone(),
    };
    if region.writes(&base) {
        StateRead::indexed(quantity, var)
    } else {
        StateRead::invariant(quantity, base)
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
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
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

// ---------------------------------------------------------------------------
// Composition and exact elimination (T11.20.3, T11.20.4, T11.6.3)
// ---------------------------------------------------------------------------
//
// A single `InvariantTerm` states one conservation law with non-negative atoms.
// Composing two consecutive writes needs more: the first write's destination
// becomes an intermediate that is *substituted* into the second, and the shared
// carry is folded into a new coefficient.  In a 64-bit limb the shared carry's
// coefficient can be `B - 1`, which is not an integer but a polynomial in the
// positional base `B = 2^64`.
//
// The types below therefore carry a small exact linear system over typed
// quantities with coefficients in `Z[B]`:
//
// ```text
//   t + B*c1 = x + y + c0        (first write)
//   z + B*c2 = t + w + c1        (second write, consumes t and c1)
//   -----------------------------------------------------------
//   z + B*c2 + (B-1)*c1 = x + y + w + c0
// ```
//
// The elimination is exact: the multipliers applied to the two equations are
// polynomials chosen so the eliminated quantity's coefficient cancels.  The
// rendered strings are produced only at the end; the algebra never parses text
// and never uses a fixed template.

/// The positional base as it is printed in a certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// The literal token `B` (synthetic certificates).
    Symbol,
    /// `2 EXP 64` (a decoded 64-bit limb).
    Exp64,
}

impl Base {
    fn render(self) -> &'static str {
        match self {
            Base::Symbol => "B",
            Base::Exp64 => "2 EXP 64",
        }
    }
}

/// A signed arbitrary-precision integer, little-endian `u64` limbs.
///
/// The representation is canonical: `limbs` has no trailing zero limb and a
/// zero value has no limbs and is never negative.  Every operation is exact —
/// there is no wrapping or checked-width path — so a certificate cannot accept
/// an identity that holds only modulo `2^64`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExactInt {
    negative: bool,
    limbs: Vec<u64>,
}

impl ExactInt {
    /// Zero.
    pub fn zero() -> ExactInt {
        ExactInt::default()
    }

    /// One.
    pub fn one() -> ExactInt {
        ExactInt::from_i64(1)
    }

    /// The exact integer equal to `value`.
    pub fn from_i64(value: i64) -> ExactInt {
        ExactInt::new(value < 0, vec![value.unsigned_abs()])
    }

    /// The exact integer equal to `value`.
    pub fn from_u128(value: u128) -> ExactInt {
        ExactInt::new(false, vec![value as u64, (value >> 64) as u64])
    }

    fn new(negative: bool, limbs: Vec<u64>) -> ExactInt {
        let limbs = normalize_limbs(limbs);
        ExactInt {
            negative: negative && !limbs.is_empty(),
            limbs,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.limbs.is_empty()
    }

    /// `-1`, `0` or `1`.
    pub fn sign(&self) -> i8 {
        if self.limbs.is_empty() {
            0
        } else if self.negative {
            -1
        } else {
            1
        }
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    fn is_one(&self) -> bool {
        !self.negative && self.limbs.as_slice() == [1]
    }

    fn is_minus_one(&self) -> bool {
        self.negative && self.limbs.as_slice() == [1]
    }

    /// The magnitude.
    pub fn abs(&self) -> ExactInt {
        ExactInt {
            negative: false,
            limbs: self.limbs.clone(),
        }
    }

    pub fn neg(&self) -> ExactInt {
        ExactInt {
            negative: !self.negative && !self.limbs.is_empty(),
            limbs: self.limbs.clone(),
        }
    }

    pub fn add(&self, other: &ExactInt) -> ExactInt {
        if self.negative == other.negative {
            ExactInt::new(self.negative, add_mag(&self.limbs, &other.limbs))
        } else {
            match cmp_mag(&self.limbs, &other.limbs) {
                Ordering::Equal => ExactInt::zero(),
                Ordering::Greater => {
                    ExactInt::new(self.negative, sub_mag(&self.limbs, &other.limbs))
                }
                Ordering::Less => ExactInt::new(other.negative, sub_mag(&other.limbs, &self.limbs)),
            }
        }
    }

    pub fn sub(&self, other: &ExactInt) -> ExactInt {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &ExactInt) -> ExactInt {
        if self.is_zero() || other.is_zero() {
            return ExactInt::zero();
        }
        ExactInt::new(
            self.negative != other.negative,
            mul_mag(&self.limbs, &other.limbs),
        )
    }

    /// The exact quotient, or `None` when `divisor` does not divide `self`.
    fn div_exact(&self, divisor: &ExactInt) -> Option<ExactInt> {
        if divisor.is_zero() {
            return None;
        }
        let (quotient, remainder) = div_rem_mag(&self.limbs, &divisor.limbs);
        if !remainder.is_empty() {
            return None;
        }
        Some(ExactInt::new(self.negative != divisor.negative, quotient))
    }

    /// The positive greatest common divisor (`0` when both are zero).
    fn gcd(&self, other: &ExactInt) -> ExactInt {
        let mut a = self.abs();
        let mut b = other.abs();
        while !b.is_zero() {
            let (_, remainder) = div_rem_mag(&a.limbs, &b.limbs);
            a = b;
            b = ExactInt::new(false, remainder);
        }
        a
    }
}

impl Ord for ExactInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.sign(), other.sign()) {
            (a, b) if a != b => a.cmp(&b),
            (1, 1) => cmp_mag(&self.limbs, &other.limbs),
            (-1, -1) => cmp_mag(&other.limbs, &self.limbs),
            _ => Ordering::Equal,
        }
    }
}

impl PartialOrd for ExactInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for ExactInt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.limbs.is_empty() {
            return f.write_str("0");
        }
        const CHUNK: u64 = 10_000_000_000_000_000_000;
        let mut limbs = self.limbs.clone();
        let mut chunks = Vec::new();
        while !limbs.is_empty() {
            let (quotient, remainder) = div_rem_u64(&limbs, CHUNK);
            chunks.push(remainder);
            limbs = quotient;
        }
        let mut out = String::new();
        if self.negative {
            out.push('-');
        }
        if let Some((&most, rest)) = chunks.split_last() {
            out.push_str(&most.to_string());
            for chunk in rest.iter().rev() {
                out.push_str(&format!("{chunk:019}"));
            }
        }
        f.write_str(&out)
    }
}

fn stripped(limbs: &[u64]) -> &[u64] {
    let mut len = limbs.len();
    while len > 0 && limbs[len - 1] == 0 {
        len -= 1;
    }
    &limbs[..len]
}

fn normalize_limbs(mut limbs: Vec<u64>) -> Vec<u64> {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
    limbs
}

fn cmp_mag(a: &[u64], b: &[u64]) -> Ordering {
    let (a, b) = (stripped(a), stripped(b));
    if a.len() != b.len() {
        return a.len().cmp(&b.len());
    }
    for i in (0..a.len()).rev() {
        if a[i] != b[i] {
            return a[i].cmp(&b[i]);
        }
    }
    Ordering::Equal
}

fn add_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n + 1);
    let mut carry = 0u128;
    for i in 0..n {
        let sum =
            a.get(i).copied().unwrap_or(0) as u128 + b.get(i).copied().unwrap_or(0) as u128 + carry;
        out.push(sum as u64);
        carry = sum >> 64;
    }
    if carry != 0 {
        out.push(carry as u64);
    }
    normalize_limbs(out)
}

/// `a - b`, requiring `a >= b`.
fn sub_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i128;
    for (i, &limb) in a.iter().enumerate() {
        let difference = limb as i128 - b.get(i).copied().unwrap_or(0) as i128 - borrow;
        if difference < 0 {
            out.push((difference + (1i128 << 64)) as u64);
            borrow = 1;
        } else {
            out.push(difference as u64);
            borrow = 0;
        }
    }
    debug_assert_eq!(borrow, 0, "sub_mag requires a >= b");
    normalize_limbs(out)
}

fn mul_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (a, b) = (stripped(a), stripped(b));
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len() + 1];
    for (i, &left) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &right) in b.iter().enumerate() {
            let sum = out[i + j] as u128 + left as u128 * right as u128 + carry;
            out[i + j] = sum as u64;
            carry = sum >> 64;
        }
        let mut k = i + b.len();
        while carry != 0 {
            let sum = out[k] as u128 + carry;
            out[k] = sum as u64;
            carry = sum >> 64;
            k += 1;
        }
    }
    normalize_limbs(out)
}

/// Divide magnitudes, returning `(quotient, remainder)`.
fn div_rem_mag(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let a = stripped(a);
    let b = stripped(b);
    assert!(!b.is_empty(), "division by zero");
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    let mut quotient = vec![0u64; a.len()];
    let mut remainder: Vec<u64> = Vec::new();
    for bit in (0..a.len() * 64).rev() {
        // remainder = 2 * remainder + bit(a, bit)
        let mut carry = 0u64;
        for limb in remainder.iter_mut() {
            let high = *limb >> 63;
            *limb = (*limb << 1) | carry;
            carry = high;
        }
        if carry != 0 {
            remainder.push(carry);
        }
        if (a[bit / 64] >> (bit % 64)) & 1 == 1 {
            if remainder.is_empty() {
                remainder.push(1);
            } else {
                remainder[0] |= 1;
            }
        }
        if cmp_mag(&remainder, b) != Ordering::Less {
            remainder = sub_mag(&remainder, b);
            quotient[bit / 64] |= 1u64 << (bit % 64);
        }
    }
    (normalize_limbs(quotient), normalize_limbs(remainder))
}

/// Divide a magnitude by a single `u64`, returning `(quotient, remainder)`.
fn div_rem_u64(limbs: &[u64], divisor: u64) -> (Vec<u64>, u64) {
    let mut quotient = vec![0u64; limbs.len()];
    let mut remainder = 0u128;
    for (i, &limb) in limbs.iter().enumerate().rev() {
        let current = (remainder << 64) | limb as u128;
        quotient[i] = (current / divisor as u128) as u64;
        remainder = current % divisor as u128;
    }
    (normalize_limbs(quotient), remainder as u64)
}

/// A coefficient polynomial in the limb base `B`, lowest degree first.
///
/// `B` is `2^64`; the coefficient of `B^k` records a positional weight.  The
/// zero polynomial has no coefficients.  Coefficients are [`ExactInt`]s, so a
/// polynomial such as `B^2 = 2^128` is represented exactly.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BasePoly {
    coeffs: Vec<ExactInt>,
}

impl BasePoly {
    pub fn zero() -> BasePoly {
        BasePoly::default()
    }

    pub fn constant(c: i64) -> BasePoly {
        BasePoly::from_exact_coeffs(vec![ExactInt::from_i64(c)])
    }

    /// `B^degree`.
    pub fn base_pow(degree: usize) -> BasePoly {
        let mut coeffs = vec![ExactInt::zero(); degree + 1];
        coeffs[degree] = ExactInt::one();
        BasePoly::from_exact_coeffs(coeffs)
    }

    pub fn from_coeffs(coeffs: Vec<i64>) -> BasePoly {
        BasePoly::from_exact_coeffs(coeffs.into_iter().map(ExactInt::from_i64).collect())
    }

    /// The exact-coefficient constructor.
    pub fn from_exact_coeffs(coeffs: Vec<ExactInt>) -> BasePoly {
        let mut coeffs = coeffs;
        while matches!(coeffs.last(), Some(c) if c.is_zero()) {
            coeffs.pop();
        }
        BasePoly { coeffs }
    }

    pub fn coeffs(&self) -> &[ExactInt] {
        &self.coeffs
    }

    pub fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    pub fn degree(&self) -> Option<usize> {
        if self.coeffs.is_empty() {
            None
        } else {
            Some(self.coeffs.len() - 1)
        }
    }

    pub fn coefficient(&self, degree: usize) -> ExactInt {
        self.coeffs.get(degree).cloned().unwrap_or_default()
    }

    /// The constant value, if the polynomial has degree zero (including zero).
    pub fn as_constant(&self) -> Option<ExactInt> {
        match self.coeffs.as_slice() {
            [] => Some(ExactInt::zero()),
            [c] => Some(c.clone()),
            _ => None,
        }
    }

    /// The sign of the highest-degree nonzero coefficient (0 for zero).
    pub fn leading_sign(&self) -> i8 {
        match self.coeffs.iter().rev().find(|c| !c.is_zero()) {
            Some(c) => c.sign(),
            None => 0,
        }
    }

    pub fn add(&self, other: &BasePoly) -> BasePoly {
        let n = self.coeffs.len().max(other.coeffs.len());
        let mut coeffs = vec![ExactInt::zero(); n];
        for (i, c) in self.coeffs.iter().enumerate() {
            coeffs[i] = coeffs[i].add(c);
        }
        for (i, c) in other.coeffs.iter().enumerate() {
            coeffs[i] = coeffs[i].add(c);
        }
        BasePoly::from_exact_coeffs(coeffs)
    }

    pub fn neg(&self) -> BasePoly {
        BasePoly::from_exact_coeffs(self.coeffs.iter().map(ExactInt::neg).collect())
    }

    pub fn scale(&self, k: i64) -> BasePoly {
        self.scale_int(&ExactInt::from_i64(k))
    }

    fn scale_int(&self, k: &ExactInt) -> BasePoly {
        if k.is_zero() {
            return BasePoly::zero();
        }
        BasePoly::from_exact_coeffs(self.coeffs.iter().map(|c| c.mul(k)).collect())
    }

    pub fn mul(&self, other: &BasePoly) -> BasePoly {
        if self.is_zero() || other.is_zero() {
            return BasePoly::zero();
        }
        let mut coeffs = vec![ExactInt::zero(); self.coeffs.len() + other.coeffs.len() - 1];
        for (i, a) in self.coeffs.iter().enumerate() {
            for (j, b) in other.coeffs.iter().enumerate() {
                coeffs[i + j] = coeffs[i + j].add(&a.mul(b));
            }
        }
        BasePoly::from_exact_coeffs(coeffs)
    }

    /// The positive gcd of the coefficients (0 for the zero polynomial).
    pub fn content(&self) -> ExactInt {
        self.coeffs.iter().fold(ExactInt::zero(), |g, c| g.gcd(c))
    }

    fn divide_exact(&self, divisor: &ExactInt) -> Option<BasePoly> {
        if divisor.is_zero() {
            return None;
        }
        let mut coeffs = Vec::with_capacity(self.coeffs.len());
        for c in &self.coeffs {
            coeffs.push(c.div_exact(divisor)?);
        }
        Some(BasePoly::from_exact_coeffs(coeffs))
    }

    /// The monomial `coefficient * B^degree`.
    fn monomial(degree: usize, coefficient: ExactInt) -> BasePoly {
        let mut coeffs = vec![ExactInt::zero(); degree + 1];
        coeffs[degree] = coefficient;
        BasePoly::from_exact_coeffs(coeffs)
    }

    /// Exact polynomial division: the quotient `q` such that
    /// `self = q * divisor`, or `None` when the division is not exact in `Z[B]`.
    /// Used by the defect operator's correction solver, which must divide by a
    /// positional weight (a monomial such as `B^3`) exactly.
    fn div_exact_poly(&self, divisor: &BasePoly) -> Option<BasePoly> {
        let divisor_degree = divisor.degree()?;
        let mut remainder = self.clone();
        let mut quotient = if let Some(degree) = remainder.degree() {
            if degree >= divisor_degree {
                vec![ExactInt::zero(); degree - divisor_degree + 1]
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        while let Some(degree) = remainder.degree() {
            if degree < divisor_degree {
                break;
            }
            let shift = degree - divisor_degree;
            let leading = remainder
                .coefficient(degree)
                .div_exact(&divisor.coefficient(divisor_degree))?;
            quotient[shift] = leading.clone();
            let term = BasePoly::monomial(shift, leading).mul(divisor);
            remainder = remainder.add(&term.neg());
        }
        if remainder.is_zero() {
            Some(BasePoly::from_exact_coeffs(quotient))
        } else {
            None
        }
    }

    fn is_one(&self) -> bool {
        self.coeffs.len() == 1 && self.coeffs[0].is_one()
    }

    /// `B`, `B-1`, `2*B`, `B^2-1`, ... (compact, no spaces).
    pub fn render(&self, base: Base) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let b = base.render();
        let mut out = String::new();
        for (degree, coeff) in self.coeffs.iter().enumerate().rev() {
            if coeff.is_zero() {
                continue;
            }
            let magnitude = coeff.abs();
            let body = match degree {
                0 => magnitude.to_string(),
                1 if magnitude.is_one() => b.to_string(),
                1 => format!("{magnitude}*{b}"),
                d if magnitude.is_one() => format!("{b}^{d}"),
                d => format!("{magnitude}*{b}^{d}"),
            };
            if out.is_empty() {
                if coeff.is_negative() {
                    out.push('-');
                }
                out.push_str(&body);
            } else {
                out.push(if coeff.is_negative() { '-' } else { '+' });
                out.push_str(&body);
            }
        }
        out
    }

    /// The multiplicative factor in front of a quantity, or `None` when the
    /// quantity is written bare (coefficient 1).
    fn render_factor(&self, base: Base) -> Option<String> {
        if self.is_one() {
            return None;
        }
        if let Some(c) = self.as_constant() {
            return Some(c.to_string());
        }
        let nonzero: Vec<usize> = self
            .coeffs
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.is_zero())
            .map(|(d, _)| d)
            .collect();
        if let [degree] = nonzero.as_slice() {
            if self.coeffs[*degree].is_one() {
                let b = base.render();
                return Some(match degree {
                    0 => String::new(),
                    1 => b.to_string(),
                    d => format!("{b}^{d}"),
                });
            }
        }
        Some(format!("({})", self.render(base)))
    }
}

/// An explicit overflow channel beyond the top word of a multi-word
/// accumulator (T11.22.1).
///
/// For a three-word accumulator the exact conservation is
/// `A' + B^3 * q = A + x*y`, with `q` the overflow past the top word.  AArch64
/// `ADC` writes no outgoing carry, but that makes the carry *unobservable*, not
/// nonexistent: `A = B^3 - 1`, `x*y = 1` wraps and a carry leaves the window.  The
/// channel is therefore typed and survives into the relation unless a proved
/// range condition (`A + x*y < B^weight`) eliminates it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OverflowChannel {
    label: String,
    /// The positional exponent of the overflow, i.e. the number of words in the
    /// accumulator (`3` for a three-word window).
    weight: usize,
}

impl OverflowChannel {
    /// A channel named `label` overflowing past `B^weight`.
    pub fn new(label: impl Into<String>, weight: usize) -> OverflowChannel {
        OverflowChannel {
            label: label.into(),
            weight,
        }
    }

    /// The channel's label (its rendered name).
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The positional exponent of the overflow (`3` for a three-word window).
    pub fn weight(&self) -> usize {
        self.weight
    }

    fn render(&self) -> String {
        self.label.clone()
    }
}

/// A typed quantity in the composed linear system: a named value, a decoded
/// carry, or a symbolic carry label used while composing (the intermediate
/// `c1`, the pre-loop `c0`, the outgoing `c2`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quantity {
    Value(ValueTerm),
    Product(ProductTerm),
    Carry(CarryValue),
    CarryLabel(String),
    /// The overflow beyond the top word of an accumulator window.  It is a free
    /// channel: the transition carries it, and only a proved range condition may
    /// drop it (T11.22.1).
    Overflow(OverflowChannel),
    /// The sign correction of a signed widening product (T11.24.3).  It is a
    /// free channel with positional weight `-B^2`; omitting it reconstructs the
    /// unsigned value.
    ProductSign(SignedProductSign),
}

impl Quantity {
    /// A named value (`t`, `x`, ...).
    pub fn value(name: impl Into<String>) -> Quantity {
        Quantity::Value(ValueTerm::Name(name.into()))
    }

    /// A symbolic carry named by its decoded register.
    pub fn carry_label(name: impl Into<String>) -> Quantity {
        Quantity::CarryLabel(name.into())
    }

    pub fn render(&self) -> String {
        match self {
            Quantity::Value(value) => value.render(),
            Quantity::Product(product) => product.render(),
            Quantity::Carry(carry) => carry.render(),
            Quantity::CarryLabel(name) => name.clone(),
            Quantity::Overflow(channel) => channel.render(),
            Quantity::ProductSign(sign) => sign.render(),
        }
    }
}

/// A value reference in the linear system, kept typed rather than rendered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueTerm {
    Name(String),
    LowDigits {
        array: String,
        count: Expr,
    },
    BignumFromMemory {
        pointer: String,
        count: Expr,
    },
    /// The aggregate `Σ_{k<bound} body` of a per-iteration contribution
    /// summed over a decoded loop bound (T11.21.7).  The summand is a typed
    /// indexed expression, not a rendered string, so it cannot lose its `k`
    /// dependence (T11.22.7).  `outer` is the schoolbook positional exponent
    /// `i`, present only when the caller has established that each pass advances
    /// the contribution by one limb; absent means the register-level sum.
    PartialSum {
        body: Box<IndexedExpr>,
        bound: String,
        outer: Option<String>,
    },
    /// A contribution summed with the positional weight of its own outer index:
    /// `Σ_{k<bound} B^k * body`.  This is the weight an **outer** loop applies
    /// when it walks product diagonals (`madd`): the exponent is the sum's own
    /// binder, not a schoolbook row offset (T11.26.1).
    WeightedPartialSum {
        body: Box<IndexedExpr>,
        bound: String,
    },
    /// The weighted endpoint `B^bound * name` of a weighted telescope.  The
    /// bound is symbolic, so `B^bound` cannot be a constant `Z[B]` coefficient;
    /// it is carried as a typed atom instead of a fabricated polynomial.
    WeightedBoundary {
        name: String,
        bound: String,
    },
    /// One limb of a decoded array: `array[index]`, with `fresh` distinguishing
    /// the value stored by a pass from the value it replaced.
    MemoryElement {
        array: String,
        index: IndexVar,
        fresh: bool,
    },
}

impl ValueTerm {
    fn render(&self) -> String {
        match self {
            ValueTerm::Name(name) => name.clone(),
            ValueTerm::LowDigits { array, count } => {
                format!("lowdigits {array} ({})", count.bare())
            }
            ValueTerm::BignumFromMemory { pointer, count } => {
                format!("bignum_from_memory({pointer},{}) s", count.bare())
            }
            ValueTerm::PartialSum { body, bound, outer } => match outer {
                Some(outer) => body.render_weighted_sum(bound, outer),
                None => body.render_sum(bound),
            },
            ValueTerm::WeightedPartialSum { body, bound } => body.render_positional_sum(bound),
            ValueTerm::WeightedBoundary { name, bound } => {
                format!("2 EXP (64 * {bound}) * {name}")
            }
            ValueTerm::MemoryElement {
                array,
                index,
                fresh,
            } => format!(
                "{array}[{}]{}",
                index.as_str(),
                if *fresh { "'" } else { "" }
            ),
        }
    }

    /// The typed indexed summand of a sum, if this is one.
    pub fn partial_sum(&self) -> Option<&IndexedExpr> {
        match self {
            ValueTerm::PartialSum { body, .. } | ValueTerm::WeightedPartialSum { body, .. } => {
                Some(body.as_ref())
            }
            _ => None,
        }
    }
}

fn render_weighted(poly: &BasePoly, quantity: &Quantity, base: Base) -> String {
    match poly.render_factor(base) {
        None => quantity.render(),
        Some(factor) => format!("{factor}*{}", quantity.render()),
    }
}

/// A linear form `Σ coefficient(quantity) * quantity = 0` with coefficients in
/// `Z[B]`, preserving first-insertion order for deterministic rendering.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinearEquation {
    terms: Vec<(Quantity, BasePoly)>,
}

impl LinearEquation {
    pub fn zero() -> LinearEquation {
        LinearEquation::default()
    }

    pub fn add_term(&mut self, quantity: Quantity, coefficient: BasePoly) {
        if coefficient.is_zero() {
            return;
        }
        if let Some((_, existing)) = self.terms.iter_mut().find(|(q, _)| *q == quantity) {
            let updated = existing.add(&coefficient);
            *existing = updated;
            if existing.is_zero() {
                self.terms.retain(|(q, _)| *q != quantity);
            }
        } else {
            self.terms.push((quantity, coefficient));
        }
    }

    pub fn coefficient(&self, quantity: &Quantity) -> Option<&BasePoly> {
        self.terms
            .iter()
            .find(|(q, _)| q == quantity)
            .map(|(_, p)| p)
    }

    pub fn terms(&self) -> &[(Quantity, BasePoly)] {
        &self.terms
    }

    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn add(&self, other: &LinearEquation) -> LinearEquation {
        let mut result = self.clone();
        for (quantity, coefficient) in &other.terms {
            result.add_term(quantity.clone(), coefficient.clone());
        }
        result
    }

    pub fn scale(&self, factor: &BasePoly) -> LinearEquation {
        let mut result = LinearEquation::zero();
        for (quantity, coefficient) in &self.terms {
            result.add_term(quantity.clone(), coefficient.mul(factor));
        }
        result
    }

    /// A canonical quantity -> coefficient map, independent of insertion order.
    pub fn canonical(&self) -> BTreeMap<Quantity, BasePoly> {
        let mut map: BTreeMap<Quantity, BasePoly> = BTreeMap::new();
        for (quantity, coefficient) in &self.terms {
            let entry = map.entry(quantity.clone()).or_default();
            let updated = entry.add(coefficient);
            *entry = updated;
        }
        map.retain(|_, coefficient| !coefficient.is_zero());
        map
    }

    pub fn same_as(&self, other: &LinearEquation) -> bool {
        self.canonical() == other.canonical()
    }

    /// Render as `lhs = rhs`.  The leading coefficient of each quantity decides
    /// its side; `order` decides the presentation sequence.
    pub fn render_with(&self, base: Base, order: &[Quantity]) -> String {
        let mut lhs = Vec::new();
        let mut rhs = Vec::new();
        for quantity in order {
            let Some(coefficient) = self.coefficient(quantity) else {
                continue;
            };
            match coefficient.leading_sign() {
                1 => lhs.push(render_weighted(coefficient, quantity, base)),
                -1 => rhs.push(render_weighted(&coefficient.neg(), quantity, base)),
                _ => {}
            }
        }
        format!("{} = {}", lhs.join(" + "), rhs.join(" + "))
    }
}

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
    fn from_relation(label: impl Into<String>, relation: &LinearEquation) -> CertificateEquation {
        CertificateEquation {
            label: label.into(),
            terms: relation
                .terms()
                .iter()
                .map(|(quantity, coefficient)| CertificateTerm {
                    quantity: quantity.clone(),
                    coefficient: coefficient.clone(),
                })
                .collect(),
        }
    }

    fn to_relation(&self) -> LinearEquation {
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
    for (quantity, _) in relation.terms() {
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
    for (quantity, _) in relation.terms() {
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
        .terms()
        .iter()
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
    for (quantity, _) in first_linear.terms().iter().chain(second_linear.terms()) {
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

/// A multi-channel conservation `R = Σ_k w_k * q_k`, with `m` and the weights
/// read from a composed relation rather than chosen by a routine name
/// (T11.6.3).  The low-word and high-word boundaries of a 64x64->128 accumulate
/// are the `B^0` and `B^1` channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiChannelInvariant {
    pub residual: Quantity,
    pub channels: Vec<(BasePoly, Quantity)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiChannelRefusal {
    ResidualAbsent {
        residual: Quantity,
    },
    ResidualNotUnit {
        residual: Quantity,
        coefficient: BasePoly,
    },
    Empty,
}

impl MultiChannelInvariant {
    /// Read the channel count and weights directly from `relation`.  The
    /// residual's coefficient must be `+1` or `-1`; every other term becomes a
    /// channel whose coefficient is its weight.
    pub fn read_from(
        relation: &LinearEquation,
        residual: &Quantity,
    ) -> Result<MultiChannelInvariant, MultiChannelRefusal> {
        let coefficient = relation.coefficient(residual).cloned().ok_or_else(|| {
            MultiChannelRefusal::ResidualAbsent {
                residual: residual.clone(),
            }
        })?;
        let unit = coefficient
            .as_constant()
            .filter(|c| c.is_one() || c.is_minus_one())
            .ok_or_else(|| MultiChannelRefusal::ResidualNotUnit {
                residual: residual.clone(),
                coefficient: coefficient.clone(),
            })?;
        let unit_negated = unit.neg();
        let channels: Vec<(BasePoly, Quantity)> = relation
            .terms()
            .iter()
            .filter(|(quantity, _)| quantity != residual)
            .map(|(quantity, weight)| (weight.scale_int(&unit_negated), quantity.clone()))
            .filter(|(weight, _)| !weight.is_zero())
            .collect();
        if channels.is_empty() {
            return Err(MultiChannelRefusal::Empty);
        }
        Ok(MultiChannelInvariant {
            residual: residual.clone(),
            channels,
        })
    }

    pub fn m(&self) -> usize {
        self.channels.len()
    }

    pub fn weights(&self) -> Vec<BasePoly> {
        self.channels
            .iter()
            .map(|(weight, _)| weight.clone())
            .collect()
    }

    pub fn render_with(&self, base: Base) -> String {
        let rhs: Vec<String> = self
            .channels
            .iter()
            .map(|(weight, quantity)| render_weighted(weight, quantity, base))
            .collect();
        format!("{} = {}", self.residual.render(), rhs.join(" + "))
    }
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
    if equations.len() < 2 {
        return Err(CompositionRefusal::NotAChain {
            equations: equations.len(),
        });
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
        for (quantity, _) in linear.terms() {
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
        if invalidation.flags {
            let carries_before = lifted
                .equations
                .iter()
                .zip(&lifted.equation_instructions)
                .any(|(equation, &at)| {
                    at < position && (equation.carry_in.is_some() || equation.carry_out.is_some())
                });
            let carries_after = lifted
                .equations
                .iter()
                .zip(&lifted.equation_instructions)
                .any(|(equation, &at)| at > position && equation.carry_in.is_some());
            if carries_before && carries_after {
                return Some(CompositionRefusal::FlagInvalidated {
                    instruction: position,
                });
            }
        }
    }
    None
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
    if lifted.widening.is_empty() {
        return match compose_chain(&lifted.equations, LIMB_BITS) {
            Ok(composition) => BodyComposition::Composed(composition),
            Err(refusal) => BodyComposition::Missing(refusal),
        };
    }
    let pairs = match pair_widening_writes(&lifted.widening, &lifted.effects) {
        Ok(pairs) => pairs,
        Err(refusal) => return BodyComposition::Missing(refusal),
    };
    match compose_product_body(&lifted.equations, &pairs, LIMB_BITS) {
        Ok(composition) => BodyComposition::Composed(composition),
        Err(refusal) => BodyComposition::Missing(refusal),
    }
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
        for (quantity, _) in linear.terms() {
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
            for (quantity, coefficient) in accumulator.terms() {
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
// Symbolic summation over a decoded loop bound (T11.21.7)
// ---------------------------------------------------------------------------
//
// The composition layer derives the *per-iteration* recurrence of a decoded
// loop body.  A loop is not one iteration: the recurrence has to be summed over
// the loop's own bound before it can be composed with the enclosing loop.  This
// layer provides that step for the accumulator-window shape the bignum inner
// loop uses:
//
//     after = before + contribution                 (one iteration)
//     after_N = before_0 + Σ_{k<N} contribution_k   (summed)
//
// The telescope is exact.  The interior accumulator state -- the value after
// iteration `k` and before iteration `k + 1` -- cancels in `Z[B]`, so summing
// two consecutive instances leaves only the entry and exit boundaries and the
// accumulated contributions.  The bound `N` is taken from the decoded loop
// counter and its CFG cycle region, never from a literal constant.
//
// Scope.  This sums the *register-level* recurrence: the per-iteration relation
// names the accumulator window by its SSA versions and the contribution as one
// atom, and the sum is `Σ contribution`.  The schoolbook positional reading
// `P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j` and the composition of that sum with the
// outer loop are *not* claimed here; `PartialSum::outer` is left `None` unless
// a caller has established the per-pass positional advance, and the outer
// composition is the next obstruction (reported, not fabricated).

/// Whether a decoded counter advances up or down each pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundDirection {
    Up,
    Down,
}

impl BoundDirection {
    pub fn token(self) -> &'static str {
        match self {
            BoundDirection::Up => "up",
            BoundDirection::Down => "down",
        }
    }
}

/// A loop bound recovered from the decoded loop counter and the CFG cycle that
/// contains its induction update (T11.21.7).  The extent is a symbolic variable
/// such as `N`, never a literal: the counter's termination test supplies the
/// bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopBound {
    /// The decoded counter register in HOL spelling (`X10`, `X13`, ...).
    pub counter: String,
    /// The direction the counter advances each pass.
    pub direction: BoundDirection,
    /// The symbolic extent `N` such that the loop body runs for `k < N`.
    pub extent: String,
    /// The number of CFG basic blocks on the loop's cycle (the decoded region).
    pub region_blocks: usize,
    /// Byte offset of the decoded induction update.
    pub update_offset: i64,
}

/// The identity of the program an obligation is stated about (T11.25.4).
///
/// A loop *shape* -- base width, counter, direction, extent and block count --
/// is shared by many binaries.  The semantic context therefore also binds the
/// binary/object digest, the verification region (span and entry), the entry
/// assumptions, the ISA model and version, the dependency identities, and the
/// state mapping (the role of each register, flag and memory region).  Two
/// programs that differ in any of these have different contexts, so evidence
/// for one cannot discharge an obligation of the other.
///
/// The fields are data, not prose: `canonical()` is the deterministic
/// serialization the [`SemanticContextId`] hashes.  Set-like fields are sorted
/// so insertion order cannot change the context.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProgramIdentity {
    /// SHA-256 of the binary or object being verified, lowercase hex.
    pub binary_digest: String,
    /// Start byte offset of the verification region.
    pub region_start: u64,
    /// Exclusive end byte offset of the verification region.
    pub region_end: u64,
    /// Entry byte offset of the verification region.
    pub region_entry: u64,
    /// The entry assumptions (preconditions) the proof is allowed to assume.
    pub entry_assumptions: Vec<String>,
    /// The ISA model id the machine semantics were decoded under.
    pub isa_model: String,
    /// The ISA model version.
    pub isa_version: String,
    /// The dependency identities (lemma/decode ids and their digests).
    pub dependencies: Vec<String>,
    /// The register/flag/memory role map: `(role, symbol)` pairs.
    pub state_mapping: Vec<(String, String)>,
}

impl ProgramIdentity {
    /// An identity with no program bound yet.  This is the conservative
    /// placeholder used when the caller has not supplied a binary; it is
    /// explicitly named, never silently treated as a real program.
    pub fn unknown() -> ProgramIdentity {
        ProgramIdentity {
            binary_digest: "unknown".to_string(),
            ..ProgramIdentity::default()
        }
    }

    /// The identity of `binary_digest` with no other binding recorded.
    pub fn of_binary(binary_digest: impl Into<String>) -> ProgramIdentity {
        ProgramIdentity {
            binary_digest: binary_digest.into(),
            ..ProgramIdentity::default()
        }
    }

    /// The deterministic serialization that identifies the program.
    pub fn canonical(&self) -> String {
        let mut assumptions = self.entry_assumptions.clone();
        assumptions.sort();
        let mut dependencies = self.dependencies.clone();
        dependencies.sort();
        let mut mapping = self.state_mapping.clone();
        mapping.sort();
        let state = mapping
            .iter()
            .map(|(role, symbol)| format!("{role}:{symbol}"))
            .collect::<Vec<_>>()
            .join("|");
        format!(
            "binary={};region={}..{}@{};assumptions={};isa={}/{};deps={};state={}",
            self.binary_digest,
            self.region_start,
            self.region_end,
            self.region_entry,
            assumptions.join("|"),
            self.isa_model,
            self.isa_version,
            dependencies.join("|"),
            state
        )
    }
}

/// Why a decoded loop bound cannot be recovered.  The refusals are typed, not a
/// generic "no bound": an unbounded or non-monotone counter is refused rather
/// than silently treated as a constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundRefusal {
    /// The decoded slice has no loop: no backward branch lies on a cycle.
    NoLoop { counter: String },
    /// The counter is advanced by a non-unit or non-constant step, so it is not
    /// a monotone induction variable of unit stride.
    NonMonotone { counter: String, detail: String },
    /// The counter is never advanced in the decoded slice.
    CounterNotAdvanced { counter: String },
    /// The loop has no conditional exit that tests a bound (T11.22.6).
    NoConditionalExit { counter: String, detail: String },
    /// The counter is advanced in both directions (T11.22.6).
    OpposingUpdates {
        counter: String,
        up: usize,
        down: usize,
    },
    /// The conditional exit tests an unrelated register (T11.22.6).
    ExitPredicateUnrelatedToCounter { counter: String, tested: String },
    /// The loop can terminate only by wraparound (T11.22.6).
    PossibleWraparound { counter: String, detail: String },
}

impl From<LoopDomainRefusal> for BoundRefusal {
    fn from(refusal: LoopDomainRefusal) -> BoundRefusal {
        match refusal {
            LoopDomainRefusal::NoLoop { counter } => BoundRefusal::NoLoop { counter },
            LoopDomainRefusal::CounterNotAdvanced { counter } => {
                BoundRefusal::CounterNotAdvanced { counter }
            }
            LoopDomainRefusal::NonMonotone { counter, detail } => {
                BoundRefusal::NonMonotone { counter, detail }
            }
            LoopDomainRefusal::NoConditionalExit { counter, detail } => {
                BoundRefusal::NoConditionalExit { counter, detail }
            }
            LoopDomainRefusal::OpposingUpdates { counter, up, down } => {
                BoundRefusal::OpposingUpdates { counter, up, down }
            }
            LoopDomainRefusal::ExitPredicateUnrelatedToCounter { counter, tested } => {
                BoundRefusal::ExitPredicateUnrelatedToCounter { counter, tested }
            }
            LoopDomainRefusal::PossibleWraparound { counter, detail } => {
                BoundRefusal::PossibleWraparound { counter, detail }
            }
        }
    }
}

impl std::fmt::Display for BoundRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoundRefusal::NoLoop { counter } => write!(
                f,
                "the decoded slice has no loop containing the update of counter {counter}, so it has no symbolic bound"
            ),
            BoundRefusal::NonMonotone { counter, detail } => write!(
                f,
                "the counter {counter} is not a monotone unit-stride induction variable: {detail}"
            ),
            BoundRefusal::CounterNotAdvanced { counter } => write!(
                f,
                "the counter {counter} is never advanced in the decoded slice"
            ),
            BoundRefusal::NoConditionalExit { counter, detail } => write!(
                f,
                "the loop on {counter} has no conditional exit that tests a bound: {detail}"
            ),
            BoundRefusal::OpposingUpdates { counter, up, down } => write!(
                f,
                "the counter {counter} is advanced in both directions ({up} upward update(s), {down} downward update(s))"
            ),
            BoundRefusal::ExitPredicateUnrelatedToCounter { counter, tested } => write!(
                f,
                "the exit predicate tests {tested}, not the counter {counter} (or a copy of it)"
            ),
            BoundRefusal::PossibleWraparound { counter, detail } => write!(
                f,
                "the loop on {counter} may terminate by wraparound rather than at its bound: {detail}"
            ),
        }
    }
}

/// Strip an optional immediate prefix and parse a small integer.
fn parse_immediate(op: &str) -> Option<i64> {
    let text = op.trim();
    let text = text
        .strip_prefix('#')
        .or_else(|| text.strip_prefix('$'))
        .unwrap_or(text);
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => i64::from_str_radix(hex, 16).ok(),
        None => text.parse::<i64>().ok(),
    }
}

/// Recognise a counter update: `add/sub r,r,#imm`, `adds/subs r,r,#imm`, or the
/// x86 `inc`/`dec`/`add r,#imm`/`sub r,#imm`.  The third field is `true` when the
/// step is a unit stride, so the caller can distinguish a monotone induction
/// variable from an arbitrary arithmetic update of the same register.
fn classify_counter_update(step: &Step, arch: &str) -> Option<(String, BoundDirection, bool)> {
    if arch == "x86" {
        match step.mnemonic.as_str() {
            "dec" => {
                return step
                    .operands
                    .first()
                    .map(|reg| (reg.to_ascii_uppercase(), BoundDirection::Down, true))
            }
            "inc" => {
                return step
                    .operands
                    .first()
                    .map(|reg| (reg.to_ascii_uppercase(), BoundDirection::Up, true))
            }
            "add" | "addq" | "sub" | "subq" => {
                if step.operands.len() != 2 {
                    return None;
                }
                let immediate = parse_immediate(&step.operands[1])?;
                let direction = if step.mnemonic.starts_with("sub") {
                    BoundDirection::Down
                } else {
                    BoundDirection::Up
                };
                return Some((
                    step.operands[0].to_ascii_uppercase(),
                    direction,
                    immediate == 1,
                ));
            }
            _ => return None,
        }
    }
    let down = matches!(step.mnemonic.as_str(), "sub" | "subs");
    let up = matches!(step.mnemonic.as_str(), "add" | "adds");
    if !down && !up {
        return None;
    }
    if step.operands.len() != 3 || step.operands[0] != step.operands[1] {
        return None;
    }
    let immediate = parse_immediate(&step.operands[2])?;
    let direction = if down {
        BoundDirection::Down
    } else {
        BoundDirection::Up
    };
    Some((
        step.operands[0].to_ascii_uppercase(),
        direction,
        immediate == 1,
    ))
}

impl LoopBound {
    /// Recover the bound of the loop whose cycle contains the induction update of
    /// `counter`.  The region comes from [`crate::tools::cfg`]: the number of
    /// basic blocks on the loop's cycle.  A slice with no loop, or a counter that
    /// is not advanced monotonically by one per pass, is refused rather than
    /// assigned a constant.
    ///
    /// The bound is no longer established here: the loop domain is certified by
    /// [`LoopDomainCertificate::from_decoded`], which requires a conditional exit
    /// that tests the counter, a transition on every path and the absence of a
    /// provable wraparound.  The caller's `extent` is only the *name* of the
    /// symbolic bound used by the renderers; it cannot make a non-terminating
    /// loop terminate, because a loop the certificate refuses is refused here.
    pub fn from_decoded(
        steps: &[Step],
        arch: &str,
        counter: &str,
        extent: impl Into<String>,
    ) -> Result<LoopBound, BoundRefusal> {
        let certificate = LoopDomainCertificate::from_decoded(steps, arch, counter)?;
        Ok(certificate.bound_with(extent))
    }
}

// ---------------------------------------------------------------------------
// A certified loop domain (T11.22.6)
// ---------------------------------------------------------------------------
//
// `LoopBound` used to take the iteration count from its caller and check only
// that a unit update lay on a CFG cycle.  That accepts `sub x10,x10,#1; b loop`
// (a unit update on a cycle with no termination) and two opposing unit updates
// (the first is kept).  The certificate below establishes the domain from the
// decoded region instead:
//
//   1. the counter's initial value at region entry (a constant from the
//      preamble, or the symbolic entry value `N`);
//   2. the transition on every path (exactly one monotone unit update that
//      dominates the latch, else refuse);
//   3. the exit predicate tests the counter (or a copy of it) against a bound;
//   4. no wraparound (direction against the exit relation and the concrete
//      initial/bound when both are known);
//   5. termination: the iteration count is the distance from the initial value
//      to the exit value, symbolic only when the relation is recorded.
//
// The five conditions are recorded as pending kernel obligations in the same
// `SummationObligation` vocabulary the summation certificate derives.  No
// discharge is minted: only a kernel-checked verdict could clear one, and none
// is available here.

/// The value of the loop counter at region entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CounterInitial {
    /// The preamble establishes a constant entry value.
    Concrete(i64),
    /// The entry value is a free parameter of the decoded region.
    Symbolic(String),
}

impl CounterInitial {
    /// The canonical token used in the termination relation and the context.
    pub fn token(&self) -> String {
        match self {
            CounterInitial::Concrete(value) => value.to_string(),
            CounterInitial::Symbolic(name) => name.clone(),
        }
    }
}

/// The value the exit predicate tests the counter against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitBound {
    /// Exit when the counter reaches zero (`cbnz`/`b.ne` on the update flags).
    Zero,
    /// Exit when the counter reaches an immediate.
    Immediate(i64),
    /// Exit when the counter reaches the value in another register.
    Register(String),
}

impl ExitBound {
    /// The canonical token used in the termination relation and the context.
    pub fn token(&self) -> String {
        match self {
            ExitBound::Zero => "0".to_string(),
            ExitBound::Immediate(value) => value.to_string(),
            ExitBound::Register(name) => name.clone(),
        }
    }
}

/// The relation the latch's conditional branch expresses, read as "continue
/// while ..." (the branch returns to the header and the fallthrough is the
/// exit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitTest {
    /// Continue while the counter is nonzero (exit at zero).
    NonZero,
    /// Continue while the tested value is below the bound.
    Below,
    /// Continue while the tested value is at most the bound.
    AtMost,
    /// Continue while the tested value is above the bound.
    Above,
    /// Continue while the tested value is at least the bound.
    AtLeast,
    /// Continue while the tested value differs from the bound.
    NotEqual,
}

impl ExitTest {
    fn token(self) -> &'static str {
        match self {
            ExitTest::NonZero => "nonzero",
            ExitTest::Below => "below",
            ExitTest::AtMost => "at_most",
            ExitTest::Above => "above",
            ExitTest::AtLeast => "at_least",
            ExitTest::NotEqual => "not_equal",
        }
    }
}

/// Why a loop domain cannot be certified.  The refusals are typed: a loop with
/// no conditional exit, opposing updates, an exit on an unrelated register, or
/// a provable wraparound is refused rather than assigned a bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopDomainRefusal {
    /// No loop region contains the counter's update.
    NoLoop { counter: String },
    /// The counter is never advanced in the decoded slice.
    CounterNotAdvanced { counter: String },
    /// The counter is advanced by a non-unit step or more than once per pass.
    NonMonotone { counter: String, detail: String },
    /// The latch has no conditional exit that tests a bound.
    NoConditionalExit { counter: String, detail: String },
    /// The counter is advanced in both directions.
    OpposingUpdates {
        counter: String,
        up: usize,
        down: usize,
    },
    /// The conditional exit tests a register that is neither the counter nor a
    /// copy of it.
    ExitPredicateUnrelatedToCounter { counter: String, tested: String },
    /// The direction, initial value and bound admit a wraparound.
    PossibleWraparound { counter: String, detail: String },
}

impl std::fmt::Display for LoopDomainRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoopDomainRefusal::NoLoop { counter } => write!(
                f,
                "no decoded loop region contains the update of counter {counter}"
            ),
            LoopDomainRefusal::CounterNotAdvanced { counter } => write!(
                f,
                "the counter {counter} is never advanced in the decoded slice"
            ),
            LoopDomainRefusal::NonMonotone { counter, detail } => write!(
                f,
                "the counter {counter} is not a single monotone unit-stride induction variable: {detail}"
            ),
            LoopDomainRefusal::NoConditionalExit { counter, detail } => write!(
                f,
                "the loop on {counter} has no conditional exit that tests a bound: {detail}"
            ),
            LoopDomainRefusal::OpposingUpdates { counter, up, down } => write!(
                f,
                "the counter {counter} is advanced in both directions ({up} upward update(s), {down} downward update(s))"
            ),
            LoopDomainRefusal::ExitPredicateUnrelatedToCounter { counter, tested } => write!(
                f,
                "the exit predicate tests {tested}, not the counter {counter} (or a copy of it)"
            ),
            LoopDomainRefusal::PossibleWraparound { counter, detail } => write!(
                f,
                "the loop on {counter} may terminate by wraparound rather than at its bound: {detail}"
            ),
        }
    }
}

/// A loop domain established from the decoded CFG region and the decoded steps
/// (T11.22.6).
///
/// This is the certified replacement for a caller-supplied extent.  It records
/// the counter's initial value, the direction and transition, the exit predicate
/// and bound, the iteration relation, and the CFG region.  The five termination
/// conditions are derived as [`SummationObligation`]s and remain pending: this
/// type mints no [`DischargedObligation`], so `is_fully_checked` is false until a
/// kernel verdict discharges each one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopDomainCertificate {
    /// The decoded counter register, in the casing the caller supplied.
    pub counter: String,
    /// The direction the counter moves each pass.
    pub direction: BoundDirection,
    /// The counter's value at region entry (a preamble constant or symbolic).
    pub initial: CounterInitial,
    /// The value the exit predicate tests the counter against.
    pub exit: ExitBound,
    /// The exit relation, read as "continue while ..." (the branch returns to
    /// the header and the fallthrough exits).
    pub exit_relation: String,
    /// The register the exit predicate actually tests (the counter or a copy).
    pub test_register: String,
    /// The derived iteration relation: the distance from `initial` to `exit`.
    /// Symbolic (`N`) only when the relation is recorded, never a caller value.
    pub iterations: String,
    /// The number of CFG basic blocks on the loop's cycle.
    pub region_blocks: usize,
    /// Byte offset of the decoded induction update.
    pub update_offset: i64,
    /// Byte offset of the conditional exit test.
    pub exit_offset: i64,
    /// The counter word width (64 for `x`/`r` registers, 32 for `w`/`e`).
    pub width: u32,
    /// The five termination conditions, recorded as pending obligations.  This
    /// is a producer record; the required set is recomputed from the fields.
    pub pending: Vec<SummationObligation>,
    /// Evidence that could clear a pending obligation.  Empty: no condition is
    /// discharged here, and only a kernel-checked witness could clear one.
    pub witnesses: Vec<DischargedObligation>,
}

impl LoopDomainCertificate {
    /// Establish the loop domain of `counter` from the decoded steps and the
    /// CFG region.  The extent is derived from the exit relation, never supplied.
    pub fn from_decoded(
        steps: &[Step],
        arch: &str,
        counter: &str,
    ) -> Result<LoopDomainCertificate, LoopDomainRefusal> {
        let counter_text = counter.to_string();
        let graph = cfg::build(steps, arch);

        // (2) The counter transition: exactly one monotone unit update.
        let mut updates: Vec<(usize, BoundDirection)> = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            if let Some((register, direction, unit)) = classify_counter_update(step, arch) {
                if !register.eq_ignore_ascii_case(counter) {
                    continue;
                }
                if !unit {
                    return Err(LoopDomainRefusal::NonMonotone {
                        counter: counter_text,
                        detail: "the counter is advanced by a non-unit or non-constant step"
                            .to_string(),
                    });
                }
                updates.push((index, direction));
            }
        }
        if updates.is_empty() {
            return Err(LoopDomainRefusal::CounterNotAdvanced {
                counter: counter_text,
            });
        }
        let up = updates
            .iter()
            .filter(|(_, direction)| *direction == BoundDirection::Up)
            .count();
        let down = updates.len() - up;
        if up > 0 && down > 0 {
            return Err(LoopDomainRefusal::OpposingUpdates {
                counter: counter_text,
                up,
                down,
            });
        }
        if updates.len() > 1 {
            return Err(LoopDomainRefusal::NonMonotone {
                counter: counter_text,
                detail: format!(
                    "the counter is updated {} times in the decoded slice; one update per pass is required",
                    updates.len()
                ),
            });
        }
        let (update_step, direction) = updates[0];
        let update_block = graph.block_of_step(update_step);

        // The innermost CFG region that contains the update.
        let Some(loop_) = graph
            .loops
            .iter()
            .filter(|loop_| loop_.body.contains(&update_block))
            .min_by_key(|loop_| loop_.body.len())
        else {
            return Err(LoopDomainRefusal::NoLoop {
                counter: counter_text,
            });
        };
        if loop_.latches.len() != 1 {
            return Err(LoopDomainRefusal::NonMonotone {
                counter: counter_text,
                detail: format!(
                    "the loop has {} latches; a single conditional exit is required",
                    loop_.latches.len()
                ),
            });
        }
        let latch = loop_.latches[0];
        // The update must be on every path from the header to the latch.
        if !graph.dominates_in(&loop_.body, loop_.header, update_block, latch) {
            return Err(LoopDomainRefusal::NonMonotone {
                counter: counter_text,
                detail: "the counter update is not on every path to the latch".to_string(),
            });
        }
        let latch_block = &graph.blocks[latch];
        let term = &steps[latch_block.end - 1];
        // The latch's conditional branch must return to the header, so the
        // fallthrough is the exit and the branch condition is "continue while".
        if !is_conditional_exit_branch(&term.mnemonic) {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter_text,
                detail: format!(
                    "the latch terminator `{}` is not a conditional exit test",
                    term.mnemonic
                ),
            });
        }
        if !graph.edges.iter().any(|edge| {
            edge.from == latch && edge.to == loop_.header && edge.kind == cfg::EdgeKind::BackEdge
        }) {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter_text,
                detail: "the latch branch does not return to the loop header".to_string(),
            });
        }

        // (3) The exit predicate tests the counter (or a copy) against a bound.
        let (test_register, exit, test) =
            exit_predicate(steps, &graph, loop_, latch, counter, arch)?;

        // (1) The counter's initial value at region entry.
        let header_address = steps[graph.blocks[loop_.header].start].address;
        let initial = initial_value(steps, arch, counter, header_address);

        // (4) No wraparound.
        if let Some(detail) = wraparound(direction, &initial, &exit, test) {
            return Err(LoopDomainRefusal::PossibleWraparound {
                counter: counter_text,
                detail,
            });
        }

        // (5) Termination: the distance from the initial value to the exit value.
        let iterations = iteration_extent(direction, &initial, &exit);
        let width = counter_width(arch, counter);
        let region_blocks = loop_.body.len();
        let update_offset = steps[update_step].address;
        let exit_offset = term.address;
        let pending =
            derived_bound_obligations(&counter_text, direction, region_blocks, width, &iterations);
        Ok(LoopDomainCertificate {
            counter: counter_text,
            direction,
            initial,
            exit,
            exit_relation: test.token().to_string(),
            test_register,
            iterations,
            region_blocks,
            update_offset,
            exit_offset,
            width,
            pending,
            witnesses: Vec::new(),
        })
    }

    /// The derived symbolic (or concrete) extent of the loop.
    pub fn extent(&self) -> &str {
        &self.iterations
    }

    /// The five conditions the rule requires, derived from the certificate's
    /// fields.  This is the same set [`SummationCertificate::required_obligations`]
    /// derives for the same loop shape.
    pub fn required_obligations(&self) -> Vec<SummationObligation> {
        derived_bound_obligations(
            &self.counter,
            self.direction,
            self.region_blocks,
            self.width,
            &self.iterations,
        )
    }

    /// The context the obligations are stated in.  A discharge must be checked
    /// in this context; it cannot move between loop domains.
    pub fn semantic_context(&self) -> SemanticContextId {
        SemanticContextId::of_loop_domain(self)
    }

    /// The required obligations with no matching discharge.  No discharge is
    /// minted here, so every required obligation is pending.
    pub fn pending_obligations(&self) -> Vec<SummationObligation> {
        let context = self.semantic_context();
        self.required_obligations()
            .into_iter()
            .filter(|obligation| {
                !self
                    .witnesses
                    .iter()
                    .any(|witness| witness.matches(obligation, &context))
            })
            .collect()
    }

    /// `true` only when every required obligation is discharged by matching
    /// kernel-checked evidence.  A freshly certified domain is never checked.
    pub fn is_fully_checked(&self) -> bool {
        self.pending_obligations().is_empty()
    }

    /// Present this certified domain as a [`LoopBound`], using `extent` only as
    /// the symbolic label the renderers print.  The relation itself is the
    /// certified `iterations`, not the label.
    pub fn bound_with(&self, extent: impl Into<String>) -> LoopBound {
        LoopBound {
            counter: self.counter.clone(),
            direction: self.direction,
            extent: extent.into(),
            region_blocks: self.region_blocks,
            update_offset: self.update_offset,
        }
    }

    /// Present this certified domain as a [`LoopBound`] whose extent is the
    /// derived iteration relation.
    pub fn derived_bound(&self) -> LoopBound {
        self.bound_with(self.iterations.clone())
    }
}

/// Whether `mnemonic` is a conditional branch with an exit value (ARM `b.<cond>`,
/// `cbz`/`cbnz`; x86 `j<cc>`).  Unconditional `b`/`jmp`, the `loop` macro and the
/// bit tests are excluded.
fn is_conditional_exit_branch(mnemonic: &str) -> bool {
    mnemonic.starts_with("b.")
        || matches!(mnemonic, "cbz" | "cbnz")
        || (mnemonic.starts_with('j') && mnemonic != "jmp")
}

/// Whether `mnemonic` is a magnitude compare (`cmp`/`cmpq`); bit tests and the
/// add-compare `cmn` are not bounds.
fn is_bound_compare(mnemonic: &str) -> bool {
    matches!(mnemonic, "cmp" | "cmpq")
}

/// The canonical register spelling: no `%` prefix, upper case.
fn register_upper(name: &str) -> String {
    name.trim().trim_start_matches('%').to_ascii_uppercase()
}

/// The exit relation a compare branch expresses, read as "continue while".
fn compare_condition(mnemonic: &str) -> Option<ExitTest> {
    let cond = if let Some(suffix) = mnemonic.strip_prefix("b.") {
        suffix
    } else if mnemonic.starts_with('j') && mnemonic.len() > 1 {
        &mnemonic[1..]
    } else {
        return None;
    };
    match cond {
        "ne" | "nz" => Some(ExitTest::NotEqual),
        "lo" | "cc" | "c" | "b" | "lt" | "nae" | "nge" => Some(ExitTest::Below),
        "ls" | "le" | "na" | "ng" => Some(ExitTest::AtMost),
        "hs" | "cs" | "ae" | "ge" | "nb" | "nc" | "nl" => Some(ExitTest::AtLeast),
        "hi" | "gt" | "nbe" | "nle" => Some(ExitTest::Above),
        _ => None,
    }
}

/// The exit relation a branch on the update's own flags expresses: only the
/// nonzero test (`b.ne`/`b.nz`) is a single bound (zero).
fn zero_condition(mnemonic: &str) -> Option<ExitTest> {
    let cond = if let Some(suffix) = mnemonic.strip_prefix("b.") {
        suffix
    } else if mnemonic.starts_with('j') && mnemonic.len() > 1 {
        &mnemonic[1..]
    } else {
        return None;
    };
    match cond {
        "ne" | "nz" => Some(ExitTest::NonZero),
        _ => None,
    }
}

/// Parse the bound operand of a compare: an immediate or a register.
fn parse_exit_bound(operand: &str) -> ExitBound {
    match parse_immediate(operand) {
        Some(value) => ExitBound::Immediate(value),
        None => ExitBound::Register(register_upper(operand)),
    }
}

/// Whether `step` is the counter's own unit update, whose flags the latch branch
/// tests (the `subs x10,x10,#1; b.ne` shape).
fn is_zero_test_update(step: &Step, arch: &str, counter: &str) -> bool {
    classify_counter_update(step, arch)
        .map(|(register, _, unit)| unit && register.eq_ignore_ascii_case(counter))
        .unwrap_or(false)
}

/// Extract the tested register, exit bound and exit relation from the latch's
/// conditional branch.  The branch returns to the header, so its condition is
/// "continue while" and the fallthrough is the exit.
fn exit_predicate(
    steps: &[Step],
    graph: &cfg::Cfg,
    region: &cfg::Loop,
    latch: usize,
    counter: &str,
    arch: &str,
) -> Result<(String, ExitBound, ExitTest), LoopDomainRefusal> {
    let block = &graph.blocks[latch];
    let term_index = block.end - 1;
    let term = &steps[term_index];
    let counter_upper = register_upper(counter);

    // Registers that hold a copy of the counter inside the region.
    let mut copies: BTreeSet<String> = BTreeSet::new();
    let mut indices: Vec<usize> = Vec::new();
    for &body_block in &region.body {
        indices.extend(graph.blocks[body_block].start..graph.blocks[body_block].end);
    }
    indices.sort_unstable();
    for &index in &indices {
        let step = &steps[index];
        if step.mnemonic == "mov" && step.operands.len() >= 2 {
            let dest = register_upper(&step.operands[0]);
            let source = register_upper(&step.operands[1]);
            if source == counter_upper || copies.contains(&source) {
                copies.insert(dest);
            }
        }
    }
    let related = |register: &str| {
        let upper = register_upper(register);
        upper == counter_upper || copies.contains(&upper)
    };

    if matches!(term.mnemonic.as_str(), "cbz" | "cbnz") {
        let tested = term
            .operands
            .first()
            .ok_or_else(|| LoopDomainRefusal::NoConditionalExit {
                counter: counter.to_string(),
                detail: "the conditional branch names no tested register".to_string(),
            })?;
        if term.mnemonic == "cbz" {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter.to_string(),
                detail: "a branch taken while the counter is zero has no single exit value"
                    .to_string(),
            });
        }
        if !related(tested) {
            return Err(LoopDomainRefusal::ExitPredicateUnrelatedToCounter {
                counter: counter.to_string(),
                tested: register_upper(tested),
            });
        }
        return Ok((register_upper(tested), ExitBound::Zero, ExitTest::NonZero));
    }

    // A magnitude test: the last flag-setting step before the branch names the
    // tested value and its bound.
    let mut found: Option<(String, ExitBound, ExitTest)> = None;
    if term_index > block.start {
        let previous = &steps[term_index - 1];
        if is_bound_compare(&previous.mnemonic) {
            let tested =
                previous
                    .operands
                    .first()
                    .ok_or_else(|| LoopDomainRefusal::NoConditionalExit {
                        counter: counter.to_string(),
                        detail: "the compare names no tested register".to_string(),
                    })?;
            let Some(bound_operand) = previous.operands.get(1) else {
                return Err(LoopDomainRefusal::NoConditionalExit {
                    counter: counter.to_string(),
                    detail: "the compare names no bound".to_string(),
                });
            };
            let Some(test) = compare_condition(&term.mnemonic) else {
                return Err(LoopDomainRefusal::NoConditionalExit {
                    counter: counter.to_string(),
                    detail: format!(
                        "the conditional `{}` is not a magnitude bound test",
                        term.mnemonic
                    ),
                });
            };
            found = Some((
                register_upper(tested),
                parse_exit_bound(bound_operand),
                test,
            ));
        } else if is_zero_test_update(previous, arch, counter) {
            let Some(test) = zero_condition(&term.mnemonic) else {
                return Err(LoopDomainRefusal::NoConditionalExit {
                    counter: counter.to_string(),
                    detail: format!(
                        "the conditional `{}` does not test the updated counter against zero",
                        term.mnemonic
                    ),
                });
            };
            found = Some((counter_upper.clone(), ExitBound::Zero, test));
        }
    }
    let Some((tested, bound, test)) = found else {
        return Err(LoopDomainRefusal::NoConditionalExit {
            counter: counter.to_string(),
            detail: format!(
                "the conditional `{}` does not compare the counter against a bound",
                term.mnemonic
            ),
        });
    };
    if !related(&tested) {
        return Err(LoopDomainRefusal::ExitPredicateUnrelatedToCounter {
            counter: counter.to_string(),
            tested,
        });
    }
    if let ExitBound::Register(register) = &bound {
        if register.eq_ignore_ascii_case(&tested) {
            return Err(LoopDomainRefusal::NoConditionalExit {
                counter: counter.to_string(),
                detail: "the exit test compares the counter with itself".to_string(),
            });
        }
    }
    Ok((tested, bound, test))
}

/// The counter's value at region entry: the last constant assignment before the
/// header, or the symbolic entry value `N` when the preamble does not establish
/// one.  A preamble load or arithmetic is symbolic, never assumed.
fn initial_value(steps: &[Step], arch: &str, counter: &str, header_address: i64) -> CounterInitial {
    let mut value = CounterInitial::Symbolic("N".to_string());
    for step in steps.iter().filter(|step| step.address < header_address) {
        if let Some(next) = assignment_value(step, arch, counter) {
            value = next;
        }
    }
    value
}

/// A constant assignment to the counter, if `step` is one.
fn assignment_value(step: &Step, arch: &str, counter: &str) -> Option<CounterInitial> {
    let dest = step.operands.first()?;
    if !dest.eq_ignore_ascii_case(counter) {
        return None;
    }
    match step.mnemonic.as_str() {
        "mov" => {
            let source = step.operands.get(1)?;
            if source.trim().eq_ignore_ascii_case("xzr")
                || source.trim() == "0"
                || source.trim() == "0x0"
            {
                Some(CounterInitial::Concrete(0))
            } else if let Some(immediate) = parse_immediate(source) {
                Some(CounterInitial::Concrete(immediate))
            } else {
                Some(CounterInitial::Symbolic("N".to_string()))
            }
        }
        "add"
            if arch == "arm"
                && step.operands.len() == 3
                && step.operands[1].trim().eq_ignore_ascii_case("xzr") =>
        {
            Some(
                parse_immediate(&step.operands[2])
                    .map(CounterInitial::Concrete)
                    .unwrap_or(CounterInitial::Symbolic("N".to_string())),
            )
        }
        "xor"
            if arch == "x86"
                && step.operands.len() >= 2
                && step.operands[0].eq_ignore_ascii_case(&step.operands[1]) =>
        {
            Some(CounterInitial::Concrete(0))
        }
        "ldr" | "adr" => Some(CounterInitial::Symbolic("N".to_string())),
        _ => None,
    }
}

/// The iteration relation: the distance from the initial value to the exit
/// value.  Symbolic only when one endpoint is symbolic; the relation is always
/// recorded in the certificate.
fn iteration_extent(
    direction: BoundDirection,
    initial: &CounterInitial,
    exit: &ExitBound,
) -> String {
    let start = initial.token();
    match direction {
        BoundDirection::Down => match exit {
            ExitBound::Zero => start,
            bound => format!("({start} - {})", bound.token()),
        },
        BoundDirection::Up => match exit {
            ExitBound::Zero => start,
            bound => {
                let end = bound.token();
                if matches!(initial, CounterInitial::Concrete(0)) {
                    end
                } else {
                    format!("({end} - {start})")
                }
            }
        },
    }
}

/// A provable wraparound, from the direction against the exit relation and from
/// a known initial value against a known immediate bound.  A symbolic endpoint
/// is not refused here: the relation is recorded as an obligation instead.
fn wraparound(
    direction: BoundDirection,
    initial: &CounterInitial,
    exit: &ExitBound,
    test: ExitTest,
) -> Option<String> {
    match test {
        ExitTest::Below | ExitTest::AtMost if direction == BoundDirection::Down => {
            return Some(
                "the counter decreases while the test keeps it below the bound".to_string(),
            )
        }
        ExitTest::Above | ExitTest::AtLeast if direction == BoundDirection::Up => {
            return Some(
                "the counter increases while the test keeps it above the bound".to_string(),
            )
        }
        _ => {}
    }
    if direction == BoundDirection::Up && matches!(exit, ExitBound::Zero) {
        return Some("an increasing counter reaches zero only by wrapping".to_string());
    }
    match (direction, initial, exit) {
        (BoundDirection::Down, CounterInitial::Concrete(value), ExitBound::Zero) if *value < 0 => {
            Some("a negative initial counter decreases away from zero".to_string())
        }
        (BoundDirection::Down, CounterInitial::Concrete(value), ExitBound::Immediate(bound))
            if value < bound =>
        {
            Some(format!(
                "the counter starts at {value} below the exit bound {bound} and decreases"
            ))
        }
        (BoundDirection::Up, CounterInitial::Concrete(value), ExitBound::Immediate(bound))
            if value > bound =>
        {
            Some(format!(
                "the counter starts at {value} above the exit bound {bound} and increases"
            ))
        }
        _ => None,
    }
}

/// The decoded counter width: 32 for `w`/`e`-named registers, 64 otherwise.
fn counter_width(arch: &str, counter: &str) -> u32 {
    let lower = register_upper(counter).to_ascii_lowercase();
    if arch == "arm" {
        if lower.starts_with('w') {
            32
        } else {
            64
        }
    } else if lower.starts_with('e') || (lower.starts_with('r') && lower.ends_with('d')) {
        32
    } else {
        64
    }
}

/// The five obligations the loop-bound rule requires, derived from the loop's
/// shape.  Shared by [`LoopDomainCertificate`] and [`SummationCertificate`] so
/// the two cannot drift.
fn derived_bound_obligations(
    counter: &str,
    direction: BoundDirection,
    region_blocks: usize,
    width: u32,
    extent: &str,
) -> Vec<SummationObligation> {
    let counter = counter.to_string();
    vec![
        SummationObligation::BoundMonotone {
            counter: counter.clone(),
            direction,
        },
        SummationObligation::BoundBounded {
            counter: counter.clone(),
            region_blocks,
        },
        SummationObligation::CounterAdvanced {
            counter: counter.clone(),
        },
        SummationObligation::NoWraparound {
            counter: counter.clone(),
            width,
        },
        SummationObligation::TerminationAtBound {
            counter,
            extent: extent.to_string(),
        },
    ]
}

/// Why a symbolic summation cannot be formed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummationRefusal {
    /// The relation has no accumulator front: no value with two consecutive
    /// versions of opposite coefficient.
    NoTelescopingFront,
    /// A quantity shared by consecutive iterations does not cancel.
    InteriorNotCancelled { quantity: Quantity },
    /// The relation has no contribution term to accumulate (everything either
    /// telescopes or is a boundary).
    NoContribution,
    /// The relation is not the accumulator-window shape this summation covers.
    ShapeNotCovered { detail: String },
    /// The certificate omits a required obligation: it is neither recorded as
    /// pending nor discharged by a witness.  The required set is derived from
    /// the rule and its inputs, so dropping the obligation from both recorded
    /// lists does not remove it (T11.24.2).
    MissingRequiredObligation { obligation: SummationObligation },
    /// The certificate records a pending obligation the summation rule does not
    /// require.
    UnexpectedObligation { obligation: SummationObligation },
    /// The certificate calls the sum natural although a contribution coefficient
    /// is structurally negative (T11.25.5).
    NaturalDomainWithSignedContribution { quantity: Option<Quantity> },
    /// A signed sum named the natural-number telescoping lemma (T11.25.5).
    NaturalLemmaForSignedSum { lemma: &'static str },
    /// The certificate's lemma id/digest is not the committed theorem for the
    /// rule and domain it runs (T11.25.5).
    LemmaMismatch {
        expected: &'static str,
        expected_digest: &'static str,
        found: &'static str,
        found_digest: &'static str,
    },
}

impl std::fmt::Display for SummationRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SummationRefusal::NoTelescopingFront => write!(
                f,
                "the relation has no accumulator front with two consecutive versions of opposite coefficient to sum"
            ),
            SummationRefusal::InteriorNotCancelled { quantity } => write!(
                f,
                "the interior accumulator state {} does not cancel, so the sum is not exact",
                quantity.render()
            ),
            SummationRefusal::NoContribution => write!(
                f,
                "the relation has no contribution term to accumulate over the bound"
            ),
            SummationRefusal::ShapeNotCovered { detail } => {
                write!(f, "the summation does not cover this shape: {detail}")
            }
            SummationRefusal::MissingRequiredObligation { obligation } => write!(
                f,
                "the certificate does not record the required obligation: {}",
                obligation.render()
            ),
            SummationRefusal::UnexpectedObligation { obligation } => write!(
                f,
                "the certificate records an obligation the rule does not require: {}",
                obligation.render()
            ),
            SummationRefusal::NaturalDomainWithSignedContribution { quantity } => {
                let which = quantity
                    .as_ref()
                    .map(|quantity| quantity.render())
                    .unwrap_or_else(|| "a contribution".to_string());
                write!(
                    f,
                    "the certificate calls the sum natural, but {which} has a negative coefficient; a signed sum must use the integer telescoping lemma"
                )
            }
            SummationRefusal::NaturalLemmaForSignedSum { lemma } => write!(
                f,
                "a signed sum cannot use the natural-number telescoping lemma `{lemma}`; it must use the integer-valued theorem"
            ),
            SummationRefusal::LemmaMismatch {
                expected,
                expected_digest,
                found,
                found_digest,
            } => write!(
                f,
                "the certificate names lemma `{found}` ({found_digest}), but the rule requires the committed `{expected}` ({expected_digest})"
            ),
        }
    }
}

/// A side condition the summed certificate carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummationSideCondition {
    /// The positional base is `2^base_bits`.
    LimbBase { base_bits: u32 },
    /// The loop enters with its accumulator boundary present (the entry version
    /// of every front is retained in the result).
    InitialAccumulator,
    /// The counter advances monotonically by one per pass.
    BoundMonotone {
        counter: String,
        direction: BoundDirection,
    },
    /// The counter's control flow is a bounded cycle (the decoded CFG region).
    BoundBounded {
        counter: String,
        region_blocks: usize,
    },
}

/// A canonical typed formal statement of one obligation proposition
/// (T11.25.4).  The digest is the SHA-256 of [`Self::canonical_statement`],
/// never of [`Self::render`].
///
/// The serialization is a schema-versioned record whose fields are named and
/// whose set-like parts are canonically ordered.  The human sentence in
/// `render` is descriptive and is **not** hashed, so changing prose cannot
/// change a proposition identity and changing a typed field must.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormalProposition {
    /// The counter advances monotonically by one per pass.
    BoundMonotone {
        counter: String,
        direction: BoundDirection,
    },
    /// The counter's control flow is a bounded cycle.
    BoundBounded {
        counter: String,
        region_blocks: usize,
    },
    /// The counter is advanced on every pass.
    CounterAdvanced { counter: String },
    /// The counter's arithmetic does not wrap within the word width.
    NoWraparound { counter: String, width: u32 },
    /// The loop terminates exactly at the decoded extent.
    TerminationAtBound { counter: String, extent: String },
    /// The accumulator `lhs` stays below `B^exponent` in the loop region.
    RangeWithin {
        lhs: BTreeMap<Quantity, BasePoly>,
        exponent: usize,
    },
    /// The preamble establishes the initial carry `c_0 = 0`.
    InitialCarryZero { boundary: String, state: String },
}

impl FormalProposition {
    /// The canonical, versioned serialization that is hashed.
    pub fn canonical_statement(&self) -> String {
        match self {
            FormalProposition::BoundMonotone { counter, direction } => format!(
                "ob.monotone.v1{{counter={counter},direction={}}}",
                direction.token()
            ),
            FormalProposition::BoundBounded {
                counter,
                region_blocks,
            } => format!("ob.bounded.v1{{counter={counter},blocks={region_blocks}}}"),
            FormalProposition::CounterAdvanced { counter } => {
                format!("ob.advanced.v1{{counter={counter}}}")
            }
            FormalProposition::NoWraparound { counter, width } => {
                format!("ob.no_wrap.v1{{counter={counter},width={width}}}")
            }
            FormalProposition::TerminationAtBound { counter, extent } => {
                format!("ob.terminates.v1{{counter={counter},extent={extent}}}")
            }
            FormalProposition::RangeWithin { lhs, exponent } => {
                let terms = lhs
                    .iter()
                    .map(|(quantity, coefficient)| {
                        let poly = coefficient
                            .coeffs()
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(",");
                        format!("[{}]({poly})", canonical_quantity(quantity))
                    })
                    .collect::<Vec<_>>()
                    .join(";");
                format!("ob.range.v1{{lhs={{{terms}}},exponent={exponent}}}")
            }
            FormalProposition::InitialCarryZero { boundary, state } => {
                format!("ob.init_zero.v1{{boundary={boundary},state={state}}}")
            }
        }
    }

    /// The digest of the canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        PropositionDigest::of_statement(&self.canonical_statement())
    }

    /// The descriptive human rendering.  It is intentionally not part of the
    /// digest.
    pub fn render(&self) -> String {
        match self {
            FormalProposition::BoundMonotone { counter, direction } => format!(
                "the counter {counter} advances monotonically ({}) by one per pass",
                direction.token()
            ),
            FormalProposition::BoundBounded {
                counter,
                region_blocks,
            } => format!("the counter {counter}'s cycle is bounded ({region_blocks} CFG block(s))"),
            FormalProposition::CounterAdvanced { counter } => {
                format!("the counter {counter} is advanced by one every pass")
            }
            FormalProposition::NoWraparound { counter, width } => {
                format!("the counter {counter}'s arithmetic does not wrap in a {width}-bit word")
            }
            FormalProposition::TerminationAtBound { counter, extent } => {
                format!("the loop on {counter} terminates exactly after {extent} pass(es)")
            }
            FormalProposition::RangeWithin { lhs, exponent } => {
                let terms = lhs
                    .iter()
                    .map(|(quantity, coefficient)| {
                        let poly = coefficient
                            .coeffs()
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(",");
                        format!("{poly}*{}", canonical_quantity(quantity))
                    })
                    .collect::<Vec<_>>()
                    .join(" + ");
                format!("the range condition {terms} < B^{exponent} holds")
            }
            FormalProposition::InitialCarryZero { boundary, state } => {
                format!("at {boundary} in state {state} the initial carry is zero")
            }
        }
    }
}

/// A typed obligation that can be the proposition behind evidence.
///
/// The trait is the single bridge between an obligation's typed data and the
/// unified [`Evidence`] model: every obligation kind (initialisation, range,
/// loop bound, semantic lifting and induction) mints evidence through the same
/// proposition digest and semantic context.
pub trait PropositionSource {
    /// The canonical typed formal statement of this obligation.
    fn formal_proposition(&self) -> FormalProposition;

    /// The stable identity of the obligation.  It is derived from the typed
    /// statement, never named by a caller.
    fn obligation_id(&self) -> ObligationId {
        ObligationId(format!(
            "proposition:{}",
            self.formal_proposition().canonical_statement()
        ))
    }
}

/// The canonical serialization of a linear-system quantity.  It uses the
/// existing typed renderer, which is deterministic for a given typed value.
fn canonical_quantity(quantity: &Quantity) -> String {
    quantity.render()
}

/// The typed proposition of the preamble initialisation obligation
/// (`c_0 = 0`) (T11.25.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitialisationObligation {
    /// The program point where the initial carry is established.
    pub boundary: ProgramPointId,
    /// The state version the establishment is stated at.
    pub state: StateVersionId,
}

impl InitialisationObligation {
    pub fn new(boundary: ProgramPointId, state: StateVersionId) -> InitialisationObligation {
        InitialisationObligation { boundary, state }
    }

    /// The canonical typed formal statement of the initialisation obligation.
    pub fn formal_proposition(&self) -> FormalProposition {
        FormalProposition::InitialCarryZero {
            boundary: self.boundary.as_str().to_string(),
            state: self.state.as_str().to_string(),
        }
    }

    /// The digest of the canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        self.formal_proposition().proposition_digest()
    }
}

impl PropositionSource for InitialisationObligation {
    fn formal_proposition(&self) -> FormalProposition {
        InitialisationObligation::formal_proposition(self)
    }

    fn obligation_id(&self) -> ObligationId {
        ObligationId(ProofObligation::preamble_initialization_id().to_string())
    }
}

/// A summation side condition that structural replay cannot establish by
/// itself: that the counter advances monotonically by one, that its control
/// flow is a bounded cycle, that the counter is advanced, that its arithmetic
/// does not wrap, and that it terminates exactly at the bound (T11.22.8,
/// T11.24.2).
///
/// These are the obligations the summation *rule* requires.  They are derived
/// from the rule and its inputs by
/// [`SummationCertificate::required_obligations`], never selected by the
/// certificate: a producer records them as pending and may propose evidence,
/// but the checker recomputes the complete set and refuses an incomplete record.
/// Only an explicit [`DischargedObligation`] discharges one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SummationObligation {
    /// The counter advances monotonically by one per pass.
    BoundMonotone {
        counter: String,
        direction: BoundDirection,
    },
    /// The counter's control flow is a bounded cycle (the decoded CFG region).
    BoundBounded {
        counter: String,
        region_blocks: usize,
    },
    /// The counter is advanced at all on every pass (unit stride).
    CounterAdvanced { counter: String },
    /// The counter's arithmetic does not wrap within the window width.
    NoWraparound { counter: String, width: u32 },
    /// The loop terminates exactly at the decoded bound `extent`.
    TerminationAtBound { counter: String, extent: String },
}

impl SummationObligation {
    /// The pending obligation a side condition states, if it is structural.
    /// `LimbBase` and `InitialAccumulator` are replayed directly and are not
    /// pending.
    pub fn from_condition(condition: &SummationSideCondition) -> Option<SummationObligation> {
        match condition {
            SummationSideCondition::BoundMonotone { counter, direction } => {
                Some(SummationObligation::BoundMonotone {
                    counter: counter.clone(),
                    direction: *direction,
                })
            }
            SummationSideCondition::BoundBounded {
                counter,
                region_blocks,
            } => Some(SummationObligation::BoundBounded {
                counter: counter.clone(),
                region_blocks: *region_blocks,
            }),
            _ => None,
        }
    }

    /// The canonical formal statement of the obligation.  This is the
    /// proposition a kernel verdict must prove; its SHA-256 is the
    /// [`PropositionDigest`].  The descriptive sentence is [`Self::render`]
    /// and is not hashed.
    pub fn statement(&self) -> String {
        self.formal_proposition().canonical_statement()
    }

    /// The digest of the obligation's canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        self.formal_proposition().proposition_digest()
    }

    /// The stable identity of the obligation.  It is derived from the typed
    /// obligation, not named by a caller, so two different obligations cannot
    /// share an id.
    pub fn obligation_id(&self) -> ObligationId {
        ObligationId(format!("summation:{}", self.statement()))
    }

    /// The descriptive human rendering, kept separate from the digest.
    pub fn render(&self) -> String {
        self.formal_proposition().render()
    }
}

impl PropositionSource for SummationObligation {
    fn formal_proposition(&self) -> FormalProposition {
        match self {
            SummationObligation::BoundMonotone { counter, direction } => {
                FormalProposition::BoundMonotone {
                    counter: counter.clone(),
                    direction: *direction,
                }
            }
            SummationObligation::BoundBounded {
                counter,
                region_blocks,
            } => FormalProposition::BoundBounded {
                counter: counter.clone(),
                region_blocks: *region_blocks,
            },
            SummationObligation::CounterAdvanced { counter } => {
                FormalProposition::CounterAdvanced {
                    counter: counter.clone(),
                }
            }
            SummationObligation::NoWraparound { counter, width } => {
                FormalProposition::NoWraparound {
                    counter: counter.clone(),
                    width: *width,
                }
            }
            SummationObligation::TerminationAtBound { counter, extent } => {
                FormalProposition::TerminationAtBound {
                    counter: counter.clone(),
                    extent: extent.clone(),
                }
            }
        }
    }

    fn obligation_id(&self) -> ObligationId {
        ObligationId(format!("summation:{}", self.statement()))
    }
}

/// The digest identity of a proposition.  It is opaque: a caller cannot assert
/// a proposition by naming a string, and the only public ways to obtain one are
/// the typed [`FormalProposition::proposition_digest`],
/// [`SummationObligation::proposition_digest`] and
/// [`RangeCondition::proposition_digest`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PropositionDigest(String);

impl PropositionDigest {
    fn of_statement(statement: &str) -> PropositionDigest {
        let mut hasher = Sha256::new();
        hasher.update(statement.as_bytes());
        let digest = hasher.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
            out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
        }
        PropositionDigest(out)
    }

    /// The lowercase hex SHA-256 digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The semantic context an obligation is stated in (T11.25.4): the limb base,
/// the decoded loop shape, and the identity of the program.  A verdict binds
/// this context through its source, so a theorem for the same conclusion in a
/// different context does not discharge the obligation.
///
/// The program identity is not optional: two binaries can share a base width,
/// counter, direction, extent and block count.  The context also records the
/// binary/object digest, the verification region (span and entry), the entry
/// assumptions, the ISA model and version, the dependency identities and the
/// state mapping, so evidence cannot move between distinct programs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticContextId(String);

impl SemanticContextId {
    /// The context of a summation over `bound` in a `base_bits`-bit limb base
    /// for the program described by `program`.
    pub fn of_bound(
        base_bits: u32,
        bound: &LoopBound,
        program: &ProgramIdentity,
    ) -> SemanticContextId {
        SemanticContextId(format!(
            "base={base_bits};counter={};direction={};extent={};region_blocks={};update={};{}",
            bound.counter,
            bound.direction.token(),
            bound.extent,
            bound.region_blocks,
            bound.update_offset,
            program.canonical()
        ))
    }

    /// The context of a preamble initialisation at `boundary` in `state`.  It is
    /// exactly the source convention `obligation/boundary@state`.
    pub fn of_initialisation(obligation: &InitialisationObligation) -> SemanticContextId {
        SemanticContextId(format!(
            "{}/{}@{}",
            obligation.obligation_id().as_str(),
            obligation.boundary.as_str(),
            obligation.state.as_str()
        ))
    }

    /// The context of a certified loop domain (T11.22.6).  Every field that
    /// defines the domain is serialized, so evidence for one loop cannot
    /// discharge the same-shaped obligation of another.
    pub fn of_loop_domain(certificate: &LoopDomainCertificate) -> SemanticContextId {
        SemanticContextId(format!(
            "loop-domain.v1{{counter={};direction={};initial={};exit={};exit_test={};test_register={};iterations={};region_blocks={};update={};exit_at={};width={}}}",
            certificate.counter,
            certificate.direction.token(),
            certificate.initial.token(),
            certificate.exit.token(),
            certificate.exit_relation,
            certificate.test_register,
            certificate.iterations,
            certificate.region_blocks,
            certificate.update_offset,
            certificate.exit_offset,
            certificate.width
        ))
    }

    /// The context's stable id.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a [`DischargedObligation`] or [`Evidence`] could not be minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObligationRefusal {
    /// The verdict's theorem does not prove the obligation's proposition.
    PropositionMismatch { expected: String, found: String },
    /// The verdict was proved in a different semantic context.
    ContextMismatch { expected: String, found: String },
}

impl std::fmt::Display for ObligationRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ObligationRefusal::PropositionMismatch { expected, found } => write!(
                f,
                "the verdict proves conclusion {found:?}, not the obligation's proposition {expected:?}"
            ),
            ObligationRefusal::ContextMismatch { expected, found } => write!(
                f,
                "the verdict is stated in context {found:?}, not the obligation's context {expected:?}"
            ),
        }
    }
}

/// The single evidence model (T11.25.3): a canonical proposition digest, the
/// semantic context it was established in, and how it was established.
///
/// Initialisation, range, loop-bound, semantic-lifting and induction evidence
/// all use this record.  The fields are private and the only constructors
/// verify the proposition and the context, so a caller cannot assert a
/// discharge by naming one.
///
/// ```compile_fail
/// use tekmerion::tools::arith_derive::Evidence;
/// // The fields are private; evidence cannot be hand-constructed.
/// let _ = Evidence {
///     obligation: todo!(),
///     proposition: todo!(),
///     context: todo!(),
///     discharge: todo!(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    obligation: ObligationId,
    proposition: PropositionDigest,
    context: SemanticContextId,
    discharge: Discharge,
}

impl Evidence {
    /// Mint evidence from a kernel-checked verdict.  The verdict's conclusion
    /// digest must be exactly the obligation's canonical proposition digest and
    /// its source must bind the obligation's semantic context.
    pub fn checked<P: PropositionSource>(
        verdict: &CheckedVerdict,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<Evidence, ObligationRefusal> {
        let proposition = obligation.formal_proposition().proposition_digest();
        if verdict.conclusion_sha256() != proposition.as_str() {
            return Err(ObligationRefusal::PropositionMismatch {
                expected: proposition.as_str().to_string(),
                found: verdict.conclusion_sha256().to_string(),
            });
        }
        match verdict.source() {
            Some(source) if source == context.as_str() => {}
            other => {
                return Err(ObligationRefusal::ContextMismatch {
                    expected: context.as_str().to_string(),
                    found: other.unwrap_or("-").to_string(),
                });
            }
        }
        Ok(Evidence {
            obligation: obligation.obligation_id(),
            proposition,
            context,
            discharge: Discharge::CheckedByKernel(CheckedTheoremId::from_checked_verdict(verdict)),
        })
    }

    /// Mint evidence from an already-minted theorem identity.  The theorem's
    /// checked conclusion must be the obligation's canonical proposition digest
    /// and its source must bind the context.
    pub fn from_checked_theorem<P: PropositionSource>(
        theorem: &CheckedTheoremId,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<Evidence, ObligationRefusal> {
        let proposition = obligation.formal_proposition().proposition_digest();
        if theorem.conclusion_sha256() != proposition.as_str() {
            return Err(ObligationRefusal::PropositionMismatch {
                expected: proposition.as_str().to_string(),
                found: theorem.conclusion_sha256().to_string(),
            });
        }
        match theorem.source() {
            Some(source) if source == context.as_str() => {}
            other => {
                return Err(ObligationRefusal::ContextMismatch {
                    expected: context.as_str().to_string(),
                    found: other.unwrap_or("-").to_string(),
                });
            }
        }
        Ok(Evidence {
            obligation: obligation.obligation_id(),
            proposition,
            context,
            discharge: Discharge::CheckedByKernel(theorem.clone()),
        })
    }

    /// Record an obligation that the emitted proof carries but that has no
    /// kernel verdict yet.  This is the pending half of the same model: it is
    /// structurally distinct from checked evidence and cannot eliminate
    /// anything that requires a checked verdict.
    pub fn pending_in_proof<P: PropositionSource>(
        obligation: &P,
        proof_obligation: ObligationId,
        context: SemanticContextId,
    ) -> Evidence {
        Evidence {
            obligation: obligation.obligation_id(),
            proposition: obligation.formal_proposition().proposition_digest(),
            context,
            discharge: Discharge::PendingInProof(proof_obligation),
        }
    }

    /// The obligation identity this evidence covers.
    pub fn obligation(&self) -> &ObligationId {
        &self.obligation
    }

    /// The canonical proposition the evidence establishes.
    pub fn proposition(&self) -> &PropositionDigest {
        &self.proposition
    }

    /// The semantic context the evidence was established in.
    pub fn context(&self) -> &SemanticContextId {
        &self.context
    }

    /// How the obligation is discharged.
    pub fn discharge(&self) -> &Discharge {
        &self.discharge
    }

    /// The checked theorem, present only for [`Discharge::CheckedByKernel`].
    pub fn checked_theorem(&self) -> Option<&CheckedTheoremId> {
        match &self.discharge {
            Discharge::CheckedByKernel(id) => Some(id),
            Discharge::PendingInProof(_) => None,
        }
    }

    /// Whether the evidence is kernel-checked.
    pub fn is_checked(&self) -> bool {
        matches!(self.discharge, Discharge::CheckedByKernel(_))
    }

    /// Whether this evidence establishes exactly `obligation`'s canonical
    /// proposition in `context`.
    fn matches<P: PropositionSource>(&self, obligation: &P, context: &SemanticContextId) -> bool {
        self.obligation == obligation.obligation_id()
            && self.proposition == obligation.formal_proposition().proposition_digest()
            && &self.context == context
    }
}

/// An unforgeable, kernel-checked discharge of one obligation (T11.24.1,
/// T11.25.3).
///
/// The fields are private and there is no raw constructor: the only ways to
/// obtain one are [`DischargedObligation::from_checked_verdict`] and
/// [`DischargedObligation::from_checked_theorem`], both of which verify that the
/// evidence proves exactly the obligation's canonical proposition in the given
/// semantic context.  A caller cannot mark an obligation discharged by naming
/// it.
///
/// ```compile_fail
/// use tekmerion::tools::arith_derive::DischargedObligation;
/// // The fields are private; a discharge cannot be hand-constructed.
/// let _ = DischargedObligation {
///     evidence: todo!(),
/// };
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DischargedObligation {
    evidence: Evidence,
}

impl DischargedObligation {
    /// Mint a discharge from a kernel-checked verdict.  The verdict's conclusion
    /// digest must be exactly the obligation's canonical proposition digest, and
    /// its source must bind the obligation's semantic context.
    pub fn from_checked_verdict<P: PropositionSource>(
        verdict: &CheckedVerdict,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<DischargedObligation, ObligationRefusal> {
        let evidence = Evidence::checked(verdict, obligation, context)?;
        Ok(DischargedObligation { evidence })
    }

    /// Mint a discharge from an already-minted theorem identity.  The theorem's
    /// checked conclusion must be the obligation's canonical proposition digest
    /// and its source must bind the context.
    pub fn from_checked_theorem<P: PropositionSource>(
        theorem: &CheckedTheoremId,
        obligation: &P,
        context: SemanticContextId,
    ) -> Result<DischargedObligation, ObligationRefusal> {
        let evidence = Evidence::from_checked_theorem(theorem, obligation, context)?;
        Ok(DischargedObligation { evidence })
    }

    /// The obligation identity this discharge covers.
    pub fn obligation(&self) -> &ObligationId {
        self.evidence.obligation()
    }

    /// The canonical proposition the evidence proves.
    pub fn proposition(&self) -> &PropositionDigest {
        self.evidence.proposition()
    }

    /// The checked theorem behind the discharge.
    pub fn evidence(&self) -> &CheckedTheoremId {
        self.evidence
            .checked_theorem()
            .expect("a discharge is minted only from a checked theorem")
    }

    /// The semantic context the evidence was checked in.
    pub fn context(&self) -> &SemanticContextId {
        self.evidence.context()
    }

    /// Whether this discharge covers exactly `obligation` in `context`.
    fn matches<P: PropositionSource>(&self, obligation: &P, context: &SemanticContextId) -> bool {
        self.evidence.matches(obligation, context)
    }
}

/// The obligations still outstanding after replaying a summation certificate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutstandingObligations {
    pending: Vec<SummationObligation>,
}

impl OutstandingObligations {
    pub fn pending(&self) -> &[SummationObligation] {
        &self.pending
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// A certificate is fully checked only when every pending obligation has an
    /// explicit witness.
    pub fn is_fully_checked(&self) -> bool {
        self.pending.is_empty()
    }
}

/// One telescoping front: a base register whose two consecutive SSA versions
/// carry opposite coefficients, so the interior state cancels when summed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Front {
    base: String,
    before: (BasePoly, Quantity),
    after: (BasePoly, Quantity),
}

/// The split of a per-iteration relation into telescoping fronts and the
/// contribution that accumulates.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FrontSplit {
    fronts: Vec<Front>,
    contribution: Vec<(BasePoly, Quantity)>,
}

/// Split a value name `base@n` into the base and the version `n`.
fn split_version(name: &str) -> Option<(&str, usize)> {
    let at = name.rfind('@')?;
    let (base, rest) = name.split_at(at);
    if base.is_empty() {
        return None;
    }
    let version = rest[1..].parse::<usize>().ok()?;
    Some((base, version))
}

/// Split a per-iteration relation into its telescoping fronts and the
/// contribution.  A front is a value base with exactly two consecutive SSA
/// versions whose coefficients are exact negatives in `Z[B]`; everything else is
/// the contribution.  This is the exact `after = before + contribution` shape.
fn split_front(relation: &LinearEquation) -> Result<FrontSplit, SummationRefusal> {
    let mut groups: BTreeMap<String, Vec<(usize, BasePoly, Quantity)>> = BTreeMap::new();
    let mut others: Vec<(BasePoly, Quantity)> = Vec::new();
    for (quantity, coefficient) in relation.terms() {
        match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, version)) => groups.entry(base.to_string()).or_default().push((
                    version,
                    coefficient.clone(),
                    quantity.clone(),
                )),
                None => others.push((coefficient.clone(), quantity.clone())),
            },
            _ => others.push((coefficient.clone(), quantity.clone())),
        }
    }
    let mut fronts = Vec::new();
    for (base, mut entries) in groups {
        entries.sort_by_key(|(version, _, _)| *version);
        if entries.len() == 2 && entries[1].0 == entries[0].0 + 1 {
            let (_, before_coefficient, before_quantity) = entries[0].clone();
            let (_, after_coefficient, after_quantity) = entries[1].clone();
            if before_coefficient.add(&after_coefficient).is_zero() {
                fronts.push(Front {
                    base,
                    before: (before_coefficient, before_quantity),
                    after: (after_coefficient, after_quantity),
                });
                continue;
            }
        }
        for (_, coefficient, quantity) in entries {
            others.push((coefficient, quantity));
        }
    }
    if fronts.is_empty() {
        return Err(SummationRefusal::NoTelescopingFront);
    }
    if others.is_empty() {
        return Err(SummationRefusal::NoContribution);
    }
    Ok(FrontSplit {
        fronts,
        contribution: others,
    })
}

/// Build the summed relation at a given exit version: the after-front at
/// `after_version`, the before-front at `@0`, and the contribution replaced by
/// its `PartialSum` atom bounded by `sum_bound`.  The algebra stays exact: every
/// coefficient is a `BasePoly`.
/// Build the summed relation at a given exit version: the after-front at
/// `after_version`, the before-front at `@0`, and the contribution replaced by
/// its `PartialSum` atom bounded by `sum_bound`.  Each contribution term becomes
/// a typed [`IndexedExpr`] under the binder `var`, using `region` to decide which
/// state reads may stay unindexed.  The algebra stays exact: every coefficient
/// is a `BasePoly`.
fn build_summed(
    split: &FrontSplit,
    after_version: &str,
    sum_bound: &str,
    var: &IndexVar,
    region: &RegionWrites,
) -> LinearEquation {
    let mut relation = LinearEquation::zero();
    for front in &split.fronts {
        relation.add_term(
            Quantity::value(format!("{}@{after_version}", front.base)),
            front.after.0.clone(),
        );
        relation.add_term(
            Quantity::value(format!("{}@0", front.base)),
            front.before.0.clone(),
        );
    }
    for (coefficient, quantity) in &split.contribution {
        relation.add_term(
            Quantity::Value(ValueTerm::PartialSum {
                body: Box::new(IndexedExpr::of_quantity(quantity, var, region)),
                bound: sum_bound.to_string(),
                outer: None,
            }),
            coefficient.clone(),
        );
    }
    relation
}

/// Bump the SSA version of every front quantity by one, leaving the contribution
/// untouched (the operands a front reads do not advance with the accumulator).
fn bump_front_versions(relation: &LinearEquation, split: &FrontSplit) -> LinearEquation {
    let names: BTreeSet<String> = split
        .fronts
        .iter()
        .flat_map(|front| {
            [
                value_name(&front.before.1).map(str::to_string),
                value_name(&front.after.1).map(str::to_string),
            ]
        })
        .flatten()
        .collect();
    let mut out = LinearEquation::zero();
    for (quantity, coefficient) in relation.terms() {
        let bumped = match quantity {
            Quantity::Value(ValueTerm::Name(name)) if names.contains(name) => {
                match split_version(name) {
                    Some((base, version)) => Quantity::value(format!("{base}@{}", version + 1)),
                    None => quantity.clone(),
                }
            }
            _ => quantity.clone(),
        };
        out.add_term(bumped, coefficient.clone());
    }
    out
}

fn value_name(quantity: &Quantity) -> Option<&str> {
    match quantity {
        Quantity::Value(ValueTerm::Name(name)) => Some(name.as_str()),
        _ => None,
    }
}

/// The kernel theorem a summation certificate instantiates (T11.22.9).
///
/// This is not a prose assertion of the summation rule: it names the theorem
/// proved once in `tools/telescope_check.ml` and the SHA-256 of that theorem's
/// kernel statement.  The general identity is
///
/// ```text
/// TELESCOPE_STEP:
///   (!n. A (SUC n) = A n + p n) ==> (!N. A N = A 0 + sum p N)
/// ```
///
/// The certificate's recurrence is exactly the hypothesis, with `p` the signed
/// (possibly multi-term) contribution, so `TELESCOPE_STEP` is the fact this rule
/// instantiates.  `TELESCOPE_WEIGHTED` (the same identity with `p := \k. w k * p k`)
/// is a corollary of it and is recorded alongside it in
/// `research/axis-a/kernel-lemmas.json`; the certificate carries the general one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelLemmaBinding {
    /// The theorem id in `tools/telescope_check.ml`.
    pub id: &'static str,
    /// SHA-256 of the canonical printed statement (the project's statement digest).
    pub statement_digest: &'static str,
}

/// The general telescoping identity the summation rule instantiates.
pub const TELESCOPE_STEP_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "TELESCOPE_STEP",
    statement_digest: "4390d2c1d9b7c8f0d9740ee67ea6dfcb9dbaee51d3dbd3cadab3dddba05f66ed",
};

/// The weighted corollary, recorded in the binding file for completeness.
pub const TELESCOPE_WEIGHTED_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "TELESCOPE_WEIGHTED",
    statement_digest: "f781f654b1af17fa35087c30966f426d29e73a261e216d9c2b8e9059b661066a",
};

/// The integer-valued telescoping identity, the committed theorem for a signed
/// sum (T11.25.5).  The statement is `forall A w p. (!n. A (SUC n) = A n + w n *
/// p n) ==> (!N. A N = A 0 + iseq_sum (\k. w k * p k) N)` over `int`.
pub const INT_TELESCOPE_WEIGHTED_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "INT_TELESCOPE_WEIGHTED",
    statement_digest: "4232502923f6e843745e3e44696b2f17cdbce12c327f32cc715463320a506da0",
};

/// The unweighted integer identity `INT_TELESCOPE_STEP`, recorded so a
/// certificate or checker can name it directly.
pub const INT_TELESCOPE_STEP_LEMMA: KernelLemmaBinding = KernelLemmaBinding {
    id: "INT_TELESCOPE_STEP",
    statement_digest: "c2874b5e36f8d3cf84adca5ada475f14e64458da2a1bc564faeafef7b5b7aec1",
};

/// The carrier a summation lives on (T11.25.5).
///
/// The IR's coefficients are exact integers in `Z[B]`, so a summand may be
/// negative even though the natural-number telescoping theorem is proved over
/// `num`.  The certificate records which carrier it is summing on, and
/// [`SummationCertificate::check`] refuses a natural-number lemma for a signed
/// sum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SumDomain {
    /// Nonnegative weights and nonnegative contributions: the natural-number
    /// identity applies.
    Natural,
    /// Signed integer weights or contributions: the integer-valued identity
    /// applies.
    Signed,
}

impl SumDomain {
    /// The domain implied by the structural signs of the summed contribution.
    ///
    /// A negative coefficient anywhere makes the sum signed.  Only an
    /// all-nonnegative contribution may be called natural; the symbolic
    /// quantities themselves are not proved nonnegative here, so the natural
    /// declaration is the producer's claim that they are.
    pub fn of_contribution(contribution: &[(BasePoly, Quantity)]) -> SumDomain {
        let nonnegative = contribution
            .iter()
            .all(|(coefficient, _)| coefficient.coeffs().iter().all(|c| c.sign() >= 0));
        if nonnegative {
            SumDomain::Natural
        } else {
            SumDomain::Signed
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            SumDomain::Natural => "natural",
            SumDomain::Signed => "signed",
        }
    }
}

/// The committed kernel theorem a summation certificate instantiates
/// (T11.25.5).  Each variant is bound to the exact statement proved in
/// `tools/telescope_check.ml` and recorded in
/// `research/axis-a/kernel-lemmas.json`.  The binding is checked in
/// [`SummationCertificate::check`]: the id and the statement digest must be the
/// committed ones for the certificate's domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KernelLemma {
    /// The natural-number weighted identity `TELESCOPE_WEIGHTED` (carrier `num`).
    NatTelescope,
    /// The integer-valued weighted identity `INT_TELESCOPE_WEIGHTED` (carrier `int`).
    IntTelescope,
}

impl KernelLemma {
    /// The committed binding (id and statement digest) of this theorem.
    pub fn binding(self) -> KernelLemmaBinding {
        match self {
            KernelLemma::NatTelescope => TELESCOPE_WEIGHTED_LEMMA,
            KernelLemma::IntTelescope => INT_TELESCOPE_WEIGHTED_LEMMA,
        }
    }

    /// The theorem that is valid for a sum over `domain`.
    pub fn for_domain(domain: SumDomain) -> KernelLemma {
        match domain {
            SumDomain::Natural => KernelLemma::NatTelescope,
            SumDomain::Signed => KernelLemma::IntTelescope,
        }
    }

    pub fn id(self) -> &'static str {
        self.binding().id
    }

    pub fn statement_digest(self) -> &'static str {
        self.binding().statement_digest
    }
}

/// A checkable record of a symbolic summation: the per-iteration step, the
/// induction hypothesis at `k`, the telescoped result at the decoded bound, and
/// the side conditions (initial accumulator, bound monotonicity and boundedness).
/// The checker replays it from its own data and also telescopes two consecutive
/// concrete instances to confirm the interior state cancels exactly.  The bound
/// conditions it cannot discharge structurally are recorded as `pending`
/// obligations and are only cleared by an explicit `witnesses` entry (T11.22.8).
///
/// The summand itself is typed: `index` is the binder the contribution ranges
/// over and `region` is the SSA summary that licenses each unindexed read, so a
/// checker can rebuild the exact summand rather than trusting rendered text
/// (T11.22.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummationCertificate {
    pub base_bits: u32,
    pub step: CertificateEquation,
    pub hypothesis: CertificateEquation,
    pub result: CertificateEquation,
    pub bound: LoopBound,
    /// The iteration binder of the summand (`k`).
    pub index: IndexVar,
    /// The value bases the decoded region writes: the fact that licenses an
    /// unindexed state read, and the reason every other read is indexed.
    pub region: RegionWrites,
    /// The identity of the program the recurrence was decoded from (T11.25.4).
    /// It is part of the semantic context, so evidence for an obligation of one
    /// binary does not discharge the same-shaped obligation of another.
    pub program: ProgramIdentity,
    /// The kernel theorem the summation rule instantiates (T11.22.9).
    pub lemma: KernelLemmaBinding,
    /// Whether the sum is over naturals or signed integers (T11.25.5).  The
    /// checker refuses a natural-number lemma for a signed sum.
    pub domain: SumDomain,
    pub side_conditions: Vec<SummationSideCondition>,
    /// The bound obligations the producer records as not yet discharged.  This is
    /// a proposal: the checker derives the required set itself.
    pub pending: Vec<SummationObligation>,
    /// Evidence for a subset of the required obligations.  Only a
    /// [`DischargedObligation`] clears an obligation.
    pub witnesses: Vec<DischargedObligation>,
}

impl SummationCertificate {
    /// The complete set of obligations the summation rule requires for this
    /// recurrence and decoded bound (T11.24.2).
    ///
    /// It is derived from the rule and its inputs — the recurrence must have a
    /// telescoping front and a contribution, and the bound supplies the counter,
    /// direction, extent and CFG region — never from the certificate's recorded
    /// `side_conditions` or `pending` lists.  The five obligations are: the
    /// counter advances monotonically, its control flow is bounded, it is
    /// advanced on every pass, its arithmetic does not wrap, and it terminates
    /// exactly at the bound.
    pub fn required_obligations(&self) -> Result<Vec<SummationObligation>, SummationRefusal> {
        if self.base_bits == 0 {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the certificate records a zero limb base".to_string(),
            });
        }
        if self.bound.region_blocks == 0 {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the decoded bound names no CFG block".to_string(),
            });
        }
        if self.bound.extent.is_empty() {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the decoded bound has no symbolic extent".to_string(),
            });
        }
        // The rule is conditional on the recurrence having a telescoping front
        // and a contribution; an input of another shape is not summed.
        let step = self.step.to_relation();
        split_front(&step)?;
        Ok(derived_bound_obligations(
            &self.bound.counter,
            self.bound.direction,
            self.bound.region_blocks,
            self.base_bits,
            &self.bound.extent,
        ))
    }

    /// The semantic context the obligations are stated in.  A discharge must be
    /// checked in this context, not merely of the same conclusion.  The context
    /// includes the program identity, not only the loop shape (T11.25.4).
    pub fn semantic_context(&self) -> SemanticContextId {
        SemanticContextId::of_bound(self.base_bits, &self.bound, &self.program)
    }

    /// Bind the certificate to the program it was decoded from.  Consumers that
    /// hold the binary/object digest, region, entry assumptions, ISA model,
    /// dependencies and state mapping set it here; until they do, the context
    /// carries the explicit `unknown` program marker.
    pub fn with_program(mut self, program: ProgramIdentity) -> SummationCertificate {
        self.program = program;
        self
    }

    /// The obligations still outstanding: every required obligation for which no
    /// matching discharge was supplied.  This is derived from the rule, so it
    /// cannot be shrunk by deleting entries from the recorded lists.
    pub fn pending_obligations(&self) -> Vec<SummationObligation> {
        let Ok(required) = self.required_obligations() else {
            return Vec::new();
        };
        let context = self.semantic_context();
        required
            .into_iter()
            .filter(|obligation| {
                !self
                    .witnesses
                    .iter()
                    .any(|witness| witness.matches(obligation, &context))
            })
            .collect()
    }

    /// `true` only when the certificate replays and every required obligation is
    /// discharged by matching evidence.
    pub fn is_fully_checked(&self) -> bool {
        matches!(self.check(), Ok(outstanding) if outstanding.is_empty())
    }

    /// Replay the certificate: re-derive the fronts, rebuild the hypothesis and
    /// result, telescope two concrete instances to confirm the interior state
    /// cancels in `Z[B]`, derive the complete required obligation set from the
    /// rule and its inputs, and return the obligations still undischarged.  A
    /// certificate that does not even record a required obligation is refused;
    /// an `Ok` value with a non-empty outstanding set is *not* fully checked.
    pub fn check(&self) -> Result<OutstandingObligations, SummationRefusal> {
        if self.base_bits == 0 {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the certificate records a zero limb base".to_string(),
            });
        }
        let step = self.step.to_relation();
        let split = split_front(&step)?;
        // T11.25.5: the lemma is not metadata.  The declared domain must agree
        // with the structural signs of the contribution, and the named theorem
        // must be exactly the committed one for that domain -- id and digest.
        let inferred = SumDomain::of_contribution(&split.contribution);
        if self.domain == SumDomain::Natural && inferred == SumDomain::Signed {
            let quantity = split
                .contribution
                .iter()
                .find(|(coefficient, _)| coefficient.coeffs().iter().any(|c| c.sign() < 0))
                .map(|(_, quantity)| quantity.clone());
            return Err(SummationRefusal::NaturalDomainWithSignedContribution { quantity });
        }
        if self.domain == SumDomain::Signed && self.lemma.id == KernelLemma::NatTelescope.id() {
            return Err(SummationRefusal::NaturalLemmaForSignedSum {
                lemma: self.lemma.id,
            });
        }
        let required_lemma = KernelLemma::for_domain(self.domain);
        if self.lemma.id != required_lemma.id()
            || self.lemma.statement_digest != required_lemma.statement_digest()
        {
            return Err(SummationRefusal::LemmaMismatch {
                expected: required_lemma.id(),
                expected_digest: required_lemma.statement_digest(),
                found: self.lemma.id,
                found_digest: self.lemma.statement_digest,
            });
        }
        let expected_hypothesis = build_summed(&split, "k", "k", &self.index, &self.region);
        let expected_result = build_summed(
            &split,
            &self.bound.extent,
            &self.bound.extent,
            &self.index,
            &self.region,
        );
        if !self.hypothesis.to_relation().same_as(&expected_hypothesis) {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the recorded induction hypothesis is not the summed recurrence at k"
                    .to_string(),
            });
        }
        if !self.result.to_relation().same_as(&expected_result) {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the recorded result is not the summed recurrence at the decoded bound"
                    .to_string(),
            });
        }
        // Two concrete consecutive instances: the after-front of the first is the
        // before-front of the second, so the interior cancels exactly.
        let instance0 = step.clone();
        let instance1 = bump_front_versions(&step, &split);
        let total = instance0.add(&instance1);
        for front in &split.fronts {
            if total.coefficient(&front.after.1).is_some() {
                return Err(SummationRefusal::InteriorNotCancelled {
                    quantity: front.after.1.clone(),
                });
            }
        }
        for condition in &self.side_conditions {
            match condition {
                SummationSideCondition::LimbBase { base_bits } => {
                    if *base_bits != self.base_bits || *base_bits == 0 {
                        return Err(SummationRefusal::ShapeNotCovered {
                            detail: "the recorded limb base disagrees with the certificate"
                                .to_string(),
                        });
                    }
                }
                SummationSideCondition::InitialAccumulator => {
                    let result = self.result.to_relation();
                    for front in &split.fronts {
                        let entry = Quantity::value(format!("{}@0", front.base));
                        if result.coefficient(&entry).is_none() {
                            return Err(SummationRefusal::ShapeNotCovered {
                                detail: format!(
                                    "the entry accumulator {} was dropped from the result",
                                    entry.render()
                                ),
                            });
                        }
                    }
                }
                SummationSideCondition::BoundMonotone { .. }
                | SummationSideCondition::BoundBounded { .. } => {
                    // Recorded as an obligation; it is not discharged by the
                    // algebraic replay.  Matching evidence clears it.
                }
            }
        }
        // T11.24.2: derive the complete required set from the rule and its
        // inputs.  The recorded `side_conditions`/`pending` lists are a proposal;
        // deleting a condition from both of them does not remove the obligation.
        let required = self.required_obligations()?;
        let context = self.semantic_context();
        for obligation in &required {
            let recorded = self
                .pending
                .iter()
                .any(|pending| pending.obligation_id() == obligation.obligation_id());
            let witnessed = self
                .witnesses
                .iter()
                .any(|witness| witness.matches(obligation, &context));
            if !recorded && !witnessed {
                return Err(SummationRefusal::MissingRequiredObligation {
                    obligation: obligation.clone(),
                });
            }
        }
        for recorded in &self.pending {
            if !required
                .iter()
                .any(|obligation| obligation.obligation_id() == recorded.obligation_id())
            {
                return Err(SummationRefusal::UnexpectedObligation {
                    obligation: recorded.clone(),
                });
            }
        }
        let pending = required
            .into_iter()
            .filter(|obligation| {
                !self
                    .witnesses
                    .iter()
                    .any(|witness| witness.matches(obligation, &context))
            })
            .collect();
        Ok(OutstandingObligations { pending })
    }
}

/// A symbolic summation: the telescoped relation, its presentation order, the
/// decoded bound, and the certificate that replays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summation {
    pub relation: LinearEquation,
    pub order: Vec<Quantity>,
    pub bound: LoopBound,
    pub certificate: SummationCertificate,
}

impl Summation {
    pub fn render_with(&self, base: Base) -> String {
        self.relation.render_with(base, &self.order)
    }

    /// One sentence naming exactly what was summed, for a refusal report.
    pub fn scope_note(&self) -> String {
        format!(
            "summed over the decoded counter {} ({}, {} CFG block(s)): the register-window recurrence telescopes; the schoolbook positional weight and the outer composition are not part of this sum",
            self.bound.counter,
            self.bound.direction.token(),
            self.bound.region_blocks
        )
    }
}

/// Sum a per-iteration accumulator recurrence over a decoded loop bound.  The
/// result is `after_N = before_0 + Σ_{k<N} contribution`; the interior state
/// telescopes exactly and the certificate replays.
///
/// With no SSA summary the summand indexes every state read (the conservative
/// direction: the sum always depends on `k`).  Callers that know the decoded
/// region use [`sum_over_bound_with_region`] so a genuinely loop-invariant
/// operand renders unindexed with a recorded invariance fact (T11.22.7).
pub fn sum_over_bound(
    recurrence: &LinearEquation,
    bound: &LoopBound,
) -> Result<Summation, SummationRefusal> {
    sum_over_bound_with_region(recurrence, bound, &RegionWrites::unknown())
}

/// Sum a recurrence with an explicit SSA summary of the decoded region's writes.
/// Reads of bases the region does not write are rendered unindexed, with the
/// [`InvarianceFact`] stored on each such read.
pub fn sum_over_bound_with_region(
    recurrence: &LinearEquation,
    bound: &LoopBound,
    region: &RegionWrites,
) -> Result<Summation, SummationRefusal> {
    let index = IndexVar::new("k");
    let split = split_front(recurrence)?;
    // The carrier is decided by the structural signs of the contribution: a
    // negative coefficient makes the sum signed, and a signed sum must name the
    // integer-valued theorem (T11.25.5).
    let domain = SumDomain::of_contribution(&split.contribution);
    let lemma = KernelLemma::for_domain(domain).binding();
    let result_relation = build_summed(&split, &bound.extent, &bound.extent, &index, region);
    let hypothesis = build_summed(&split, "k", "k", &index, region);
    let side_conditions = vec![
        SummationSideCondition::LimbBase {
            base_bits: LIMB_BITS,
        },
        SummationSideCondition::InitialAccumulator,
        SummationSideCondition::BoundMonotone {
            counter: bound.counter.clone(),
            direction: bound.direction,
        },
        SummationSideCondition::BoundBounded {
            counter: bound.counter.clone(),
            region_blocks: bound.region_blocks,
        },
    ];
    let mut certificate = SummationCertificate {
        base_bits: LIMB_BITS,
        step: CertificateEquation::from_relation("step", recurrence),
        hypothesis: CertificateEquation::from_relation("hypothesis", &hypothesis),
        result: CertificateEquation::from_relation("result", &result_relation),
        bound: bound.clone(),
        index,
        region: region.clone(),
        program: ProgramIdentity::unknown(),
        lemma,
        domain,
        side_conditions,
        pending: Vec::new(),
        witnesses: Vec::new(),
    };
    // The constructor records the obligations the rule derives from its inputs;
    // it does not decide which are required.  No evidence is supplied here, so
    // `check` returns the full outstanding set rather than reporting the
    // certificate as fully checked.
    certificate.pending = certificate.required_obligations()?;
    certificate.check()?;
    let order: Vec<Quantity> = result_relation
        .terms()
        .iter()
        .map(|(quantity, _)| quantity.clone())
        .collect();
    Ok(Summation {
        relation: result_relation,
        order,
        bound: bound.clone(),
        certificate,
    })
}

/// A finite telescoping of a list of per-iteration relations.  Summing them in
/// the exact linear system must cancel every quantity shared by two consecutive
/// iterations; a shared quantity that does not cancel is a refusal, not a
/// rounding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Telescoped {
    pub relation: LinearEquation,
    pub cancelled: Vec<Quantity>,
    pub certificate: TelescopingCertificate,
}

/// The checkable record of a finite telescoping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelescopingCertificate {
    pub base_bits: u32,
    pub iterations: Vec<CertificateEquation>,
    pub interior: Vec<Quantity>,
    pub result: CertificateEquation,
}

impl TelescopingCertificate {
    pub fn check(&self) -> Result<(), SummationRefusal> {
        if self.iterations.is_empty() {
            return Err(SummationRefusal::NoContribution);
        }
        let relations: Vec<LinearEquation> = self
            .iterations
            .iter()
            .map(CertificateEquation::to_relation)
            .collect();
        let mut combined = LinearEquation::zero();
        for relation in &relations {
            combined = combined.add(relation);
        }
        if !combined.same_as(&self.result.to_relation()) {
            return Err(SummationRefusal::ShapeNotCovered {
                detail: "the summed iterations do not reproduce the recorded result".to_string(),
            });
        }
        for quantity in &self.interior {
            let appearances = relations
                .iter()
                .filter(|relation| relation.coefficient(quantity).is_some())
                .count();
            if appearances < 2 {
                return Err(SummationRefusal::InteriorNotCancelled {
                    quantity: quantity.clone(),
                });
            }
            if combined.coefficient(quantity).is_some() {
                return Err(SummationRefusal::InteriorNotCancelled {
                    quantity: quantity.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Sum an explicit list of per-iteration relations exactly.
///
/// The distinction is the accumulator boundary versus a persistent contribution
/// (T11.22.10).  A quantity that appears in two or more iterations with a zero
/// total is interior accumulator state: it cancels and is reported in
/// `cancelled`.  A quantity that appears in two or more iterations with a single
/// sign is a persistent parameter/repeated contribution: it does not cancel and
/// accumulates in `relation` (so `A1 - A0 = p`, `A2 - A1 = p` yields
/// `A2 - A0 = 2p`).  Only a quantity that takes *both* signs across the
/// iterations (so it was expected to telescope) and still fails to cancel is
/// refused.
pub fn telescope_iterations(iterations: &[LinearEquation]) -> Result<Telescoped, SummationRefusal> {
    if iterations.is_empty() {
        return Err(SummationRefusal::NoContribution);
    }
    let mut total = LinearEquation::zero();
    for iteration in iterations {
        total = total.add(iteration);
    }
    let mut quantities: BTreeSet<Quantity> = BTreeSet::new();
    for iteration in iterations {
        for (quantity, _) in iteration.terms() {
            quantities.insert(quantity.clone());
        }
    }
    let mut interior = Vec::new();
    for quantity in quantities {
        let coefficients: Vec<&BasePoly> = iterations
            .iter()
            .filter_map(|iteration| iteration.coefficient(&quantity))
            .collect();
        if coefficients.len() < 2 {
            continue;
        }
        let mut sum = BasePoly::zero();
        for coefficient in &coefficients {
            sum = sum.add(coefficient);
        }
        if sum.is_zero() {
            interior.push(quantity);
            continue;
        }
        // A non-zero total is either a persistent contribution (one sign
        // throughout, so it legitimately accumulates) or a failed telescoping
        // (both signs present, so the interior state was expected to cancel).
        let mut positive = false;
        let mut negative = false;
        for coefficient in &coefficients {
            let sign = coefficient.leading_sign();
            if sign > 0 {
                positive = true;
            } else if sign < 0 {
                negative = true;
            }
        }
        if positive && negative {
            return Err(SummationRefusal::InteriorNotCancelled { quantity });
        }
    }
    let certificate = TelescopingCertificate {
        base_bits: LIMB_BITS,
        iterations: iterations
            .iter()
            .enumerate()
            .map(|(index, relation)| {
                CertificateEquation::from_relation(format!("iteration {index}"), relation)
            })
            .collect(),
        interior: interior.clone(),
        result: CertificateEquation::from_relation("result", &total),
    };
    certificate.check()?;
    Ok(Telescoped {
        relation: total,
        cancelled: interior,
        certificate,
    })
}

// ---------------------------------------------------------------------------
// The overflow channel and the defect operator (T11.22.1, T11.23.4, T11.23.5)
// ---------------------------------------------------------------------------
//
// A three-word accumulator obeys `A' + B^3*q = A + x*y`, not `A' = A + x*y`.
// AArch64 `ADC` writes no outgoing carry, but the carry is merely unobservable;
// it is still a real degree of freedom.  The channel `q` is typed below and is
// eliminated only against a *checked* range condition `A + x*y < B^3`.
//
// The defect operator acts on the same typed linear forms:
//
//   D_T F = F(s') - F(s)
//
// For a conservation expression (a form that is meant to vanish) this is its
// **residual modulo the certified transition**.  Writing the transition as
// `R = R_out + R_in = 0`, with `R_out` the part over the post-state outputs, the
// defect of `F = F_out + F_in` is `F_in - α*R_in`, where `α` is the scalar with
// `F_out = α*R_out`.  Thus `D_T R = 0`, and the accumulator relation that drops
// the overflow (`F = R - B^3*q`) has defect `-B^3*q`: exactly the missing channel.
//
// The derivation step then solves `D_T F = Σ_j λ_j D_T G_j` exactly in `Z[B]`
// and forms `I = F - Σ_j λ_j G_j`, which has zero defect by linearity.

/// Why a defect cannot be formed or a correction cannot be solved.  Every
/// variant is a typed refusal; none is a silent zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefectRefusal {
    /// The transition names no post-state output, so nothing can be substituted.
    NoOutputs,
    /// A declared output does not occur in the transition relation.
    OutputAbsent { quantity: Quantity },
    /// The candidate's output part is not a scalar multiple of the transition's
    /// output part, so `F(s') - F(s)` is not reducible to input quantities.
    NonUniformOutput { candidate: LinearEquation },
    /// The correction defects do not span the candidate defect over `Z[B]` with
    /// exact divisions only.
    NotExactlySolvable { detail: String },
    /// The corrected expression still has a nonzero defect.
    ResidualNotZero { defect: LinearEquation },
    /// A summation needed to carry the channel over the loop bound refused.
    Summation(SummationRefusal),
    /// The relation is not the accumulator-window shape this operator covers.
    UnsupportedShape { detail: String },
    /// A range condition names a different positional weight than the channel.
    OverflowWeightMismatch { expected: usize, found: usize },
    /// The range evidence does not establish the condition's canonical
    /// proposition (an unrelated checked theorem cannot eliminate overflow).
    RangeEvidenceMismatch { expected: String, found: String },
    /// The requested channel does not occur in the transition relation.
    ChannelAbsent { channel: OverflowChannel },
    /// The fact set is not the admitted triangular system (a unit pivot per fact,
    /// primitive per-instruction relations only), so it cannot be reduced.
    FactSetRefused { detail: String },
}

impl std::fmt::Display for DefectRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DefectRefusal::NoOutputs => {
                write!(f, "the transition names no post-state output to substitute")
            }
            DefectRefusal::OutputAbsent { quantity } => write!(
                f,
                "the declared output {} does not occur in the transition relation",
                quantity.render()
            ),
            DefectRefusal::NonUniformOutput { candidate } => write!(
                f,
                "the candidate's post-state part is not a scalar multiple of the transition's output part: `{}`",
                candidate.render_with(Base::Symbol, &[])
            ),
            DefectRefusal::NotExactlySolvable { detail } => {
                write!(f, "the correction system has no exact solution in Z[B]: {detail}")
            }
            DefectRefusal::ResidualNotZero { defect } => write!(
                f,
                "the corrected invariant still has the nonzero defect `{}`",
                defect.render_with(Base::Symbol, &[])
            ),
            DefectRefusal::Summation(reason) => write!(f, "the loop summation refused: {reason}"),
            DefectRefusal::UnsupportedShape { detail } => {
                write!(f, "the relation is not a covered accumulator window: {detail}")
            }
            DefectRefusal::OverflowWeightMismatch { expected, found } => write!(
                f,
                "the range condition bounds B^{found} but the overflow channel is B^{expected}"
            ),
            DefectRefusal::RangeEvidenceMismatch { expected, found } => write!(
                f,
                "the range evidence establishes proposition {found:?}, not the range condition {expected:?}"
            ),
            DefectRefusal::ChannelAbsent { channel } => write!(
                f,
                "the overflow channel `{}` does not occur in the transition relation",
                channel.label()
            ),
            DefectRefusal::FactSetRefused { detail } => {
                write!(f, "the fact set is not admissible: {detail}")
            }
        }
    }
}

/// Split a linear form into its post-state (output) part and the rest.
fn split_outputs(
    relation: &LinearEquation,
    outputs: &[Quantity],
) -> (LinearEquation, LinearEquation) {
    let mut output_part = LinearEquation::zero();
    let mut rest = LinearEquation::zero();
    for (quantity, coefficient) in relation.terms() {
        if outputs.contains(quantity) {
            output_part.add_term(quantity.clone(), coefficient.clone());
        } else {
            rest.add_term(quantity.clone(), coefficient.clone());
        }
    }
    (output_part, rest)
}

/// The exact `α` with `target = α * basis` in `Z[B]`, or `None`.
fn scalar_multiple(target: &LinearEquation, basis: &LinearEquation) -> Option<BasePoly> {
    if basis.is_zero() {
        return if target.is_zero() {
            Some(BasePoly::zero())
        } else {
            None
        };
    }
    let mut alpha: Option<BasePoly> = None;
    for (quantity, coefficient) in basis.terms() {
        if coefficient.is_zero() {
            continue;
        }
        let value = target.coefficient(quantity).cloned().unwrap_or_default();
        alpha = Some(value.div_exact_poly(coefficient)?);
        break;
    }
    let alpha = alpha?;
    let mut quantities: BTreeSet<Quantity> = BTreeSet::new();
    for (quantity, _) in target.terms() {
        quantities.insert(quantity.clone());
    }
    for (quantity, _) in basis.terms() {
        quantities.insert(quantity.clone());
    }
    for quantity in quantities {
        let value = target.coefficient(&quantity).cloned().unwrap_or_default();
        let expected = alpha.mul(&basis.coefficient(&quantity).cloned().unwrap_or_default());
        if value != expected {
            return None;
        }
    }
    Some(alpha)
}

/// Rename every `base@from` state value to `base@to`; other quantities are
/// unchanged.  This is the `F(s')` half of the literal `F(s') - F(s)`.
fn bump_state(relation: &LinearEquation, from: usize, to: usize) -> LinearEquation {
    let mut out = LinearEquation::zero();
    for (quantity, coefficient) in relation.terms() {
        let renamed = match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, version)) if version == from => Quantity::value(format!("{base}@{to}")),
                _ => quantity.clone(),
            },
            _ => quantity.clone(),
        };
        out.add_term(renamed, coefficient.clone());
    }
    out
}

/// A certified transition (T11.23.4): the relation that holds between the
/// pre-state and the post-state, plus the post-state output quantities that the
/// defect operator substitutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    relation: LinearEquation,
    outputs: Vec<Quantity>,
}

impl Transition {
    /// Build a transition from its relation and its post-state outputs.
    pub fn new(
        relation: LinearEquation,
        outputs: Vec<Quantity>,
    ) -> Result<Transition, DefectRefusal> {
        if outputs.is_empty() {
            return Err(DefectRefusal::NoOutputs);
        }
        for quantity in &outputs {
            if relation.coefficient(quantity).is_none() {
                return Err(DefectRefusal::OutputAbsent {
                    quantity: quantity.clone(),
                });
            }
        }
        Ok(Transition { relation, outputs })
    }

    /// The certified relation.
    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    /// The post-state outputs.
    pub fn outputs(&self) -> &[Quantity] {
        &self.outputs
    }

    /// The literal `F(s') - F(s)` for a state expression, as a two-state form.
    pub fn difference(&self, state: &LinearEquation) -> LinearEquation {
        let post = bump_state(state, 0, 1);
        post.add(&state.scale(&BasePoly::constant(-1)))
    }

    /// The defect `D_T F = F(s') - F(s)` reduced modulo the transition to a
    /// form over pre-state/input quantities.
    pub fn defect(&self, candidate: &LinearEquation) -> Result<LinearEquation, DefectRefusal> {
        if self.outputs.is_empty() {
            return Err(DefectRefusal::NoOutputs);
        }
        let mut output_expr = LinearEquation::zero();
        for quantity in &self.outputs {
            let coefficient = self
                .relation
                .coefficient(quantity)
                .cloned()
                .ok_or_else(|| DefectRefusal::OutputAbsent {
                    quantity: quantity.clone(),
                })?;
            output_expr.add_term(quantity.clone(), coefficient);
        }
        // relation = output_expr + rest = 0, so output_expr = -rest.
        // `rhs` is that solved output expression.
        let rhs = output_expr.add(&self.relation.scale(&BasePoly::constant(-1)));
        let (candidate_output, candidate_rest) = split_outputs(candidate, &self.outputs);
        let alpha = scalar_multiple(&candidate_output, &output_expr).ok_or_else(|| {
            DefectRefusal::NonUniformOutput {
                candidate: candidate_output.clone(),
            }
        })?;
        // D_T F = F_in - α * R_in = F_in + α * rhs.
        Ok(rhs.scale(&alpha).add(&candidate_rest))
    }

    /// The derivation step: solve `D_T F = Σ_j λ_j D_T G_j` exactly in `Z[B]`,
    /// form `I = F - Σ_j λ_j G_j`, and certify that `D_T I = 0`.
    pub fn correct(
        &self,
        candidate: &LinearEquation,
        offered: &[Correction],
    ) -> Result<CorrectionCertificate, DefectRefusal> {
        let defect = self.defect(candidate)?;
        let columns: Vec<LinearEquation> = offered
            .iter()
            .map(|correction| correction.defect.clone())
            .collect();
        let coefficients = solve_correction(&defect, &columns)?;
        let mut correction = LinearEquation::zero();
        for (offered_j, lambda) in offered.iter().zip(&coefficients) {
            correction = correction.add(&offered_j.expression.scale(lambda));
        }
        let invariant = candidate.add(&correction.scale(&BasePoly::constant(-1)));
        let residual = self.defect(&invariant)?;
        if !residual.is_zero() {
            return Err(DefectRefusal::ResidualNotZero { defect: residual });
        }
        Ok(CorrectionCertificate {
            candidate: candidate.clone(),
            defect,
            offered: offered.to_vec(),
            coefficients,
            correction,
            invariant,
            residual,
        })
    }

    /// Drop the overflow channel only on *checked* range evidence whose
    /// proposition is the range condition's canonical proposition.  With a
    /// pending condition the channel survives and the relation is unchanged;
    /// with checked evidence the term `B^w*q` is removed.
    ///
    /// The evidence is re-checked here: a discharge for an unrelated
    /// proposition (even a valid checked theorem) is refused with
    /// [`DefectRefusal::RangeEvidenceMismatch`] (T11.25.3).
    pub fn eliminate_overflow(
        &self,
        channel: &OverflowChannel,
        evidence: RangeEvidence,
    ) -> Result<(Transition, OverflowElimination), DefectRefusal> {
        let condition = evidence.condition().clone();
        if condition.exponent != channel.weight() {
            return Err(DefectRefusal::OverflowWeightMismatch {
                expected: channel.weight(),
                found: condition.exponent,
            });
        }
        let overflow = Quantity::Overflow(channel.clone());
        if !evidence.is_checked() {
            return Ok((
                self.clone(),
                OverflowElimination::Survives {
                    channel: channel.clone(),
                    condition,
                },
            ));
        }
        let theorem = evidence.checked_discharge()?.evidence().clone();
        let coefficient = self
            .relation
            .coefficient(&overflow)
            .cloned()
            .ok_or_else(|| DefectRefusal::ChannelAbsent {
                channel: channel.clone(),
            })?;
        let mut relation = self.relation.clone();
        relation.add_term(overflow, coefficient.neg());
        let transition = Transition::new(relation, self.outputs.clone())?;
        Ok((
            transition,
            OverflowElimination::Eliminated {
                channel: channel.clone(),
                condition,
                theorem,
            },
        ))
    }
}

/// A candidate correction quantity `G_j` and its defect `D_T G_j`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    /// Where the candidate came from (a typed label, e.g. the overflow edge).
    pub source: String,
    /// The correction expression `G_j`.
    pub expression: LinearEquation,
    /// `D_T G_j`.
    pub defect: LinearEquation,
}

impl Correction {
    /// Offer `expression` as a correction, computing its defect under `transition`.
    pub fn of(
        transition: &Transition,
        source: impl Into<String>,
        expression: LinearEquation,
    ) -> Result<Correction, DefectRefusal> {
        let defect = transition.defect(&expression)?;
        Ok(Correction {
            source: source.into(),
            expression,
            defect,
        })
    }
}

/// The certificate of a derivation step (T11.23.4): the candidate, its defect,
/// the offered corrections, the exact coefficients, and the corrected invariant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionCertificate {
    pub candidate: LinearEquation,
    pub defect: LinearEquation,
    pub offered: Vec<Correction>,
    pub coefficients: Vec<BasePoly>,
    pub correction: LinearEquation,
    pub invariant: LinearEquation,
    pub residual: LinearEquation,
}

impl CorrectionCertificate {
    /// The corrections actually used (nonzero coefficient), with their λ.
    pub fn chosen(&self) -> Vec<(&Correction, &BasePoly)> {
        self.offered
            .iter()
            .zip(&self.coefficients)
            .filter(|(_, coefficient)| !coefficient.is_zero())
            .collect()
    }

    /// `true` when the corrected invariant has zero defect.
    pub fn is_conserved(&self) -> bool {
        self.residual.is_zero()
    }

    /// Replay the certificate from its own data.
    pub fn check(&self, transition: &Transition) -> Result<(), DefectRefusal> {
        let defect = transition.defect(&self.candidate)?;
        if !defect.same_as(&self.defect) {
            return Err(DefectRefusal::ResidualNotZero { defect });
        }
        let mut combined = LinearEquation::zero();
        for (correction, coefficient) in self.offered.iter().zip(&self.coefficients) {
            combined = combined.add(&correction.defect.scale(coefficient));
        }
        if !combined.same_as(&self.defect) {
            return Err(DefectRefusal::ResidualNotZero { defect: combined });
        }
        let mut expected = LinearEquation::zero();
        for (correction, coefficient) in self.offered.iter().zip(&self.coefficients) {
            expected = expected.add(&correction.expression.scale(coefficient));
        }
        if !expected.same_as(&self.correction) {
            return Err(DefectRefusal::ResidualNotZero { defect: expected });
        }
        let invariant = self
            .candidate
            .add(&self.correction.scale(&BasePoly::constant(-1)));
        if !invariant.same_as(&self.invariant) {
            return Err(DefectRefusal::ResidualNotZero {
                defect: self.invariant.clone(),
            });
        }
        let residual = transition.defect(&self.invariant)?;
        if !residual.is_zero() {
            return Err(DefectRefusal::ResidualNotZero { defect: residual });
        }
        Ok(())
    }
}

/// Solve `target = Σ_j λ_j column_j` exactly over `Z[B]` by triangular
/// back-substitution: each correction is used at a quantity that no other
/// unused correction touches, so every division is exact or the system is
/// refused.  The natural basis from the dependency graph (the overflow channel
/// and the product contribution) is such a triangular basis.
fn solve_correction(
    target: &LinearEquation,
    columns: &[LinearEquation],
) -> Result<Vec<BasePoly>, DefectRefusal> {
    let mut lambda = vec![BasePoly::zero(); columns.len()];
    let mut used = vec![false; columns.len()];
    let mut remaining = target.clone();
    loop {
        if remaining.is_zero() {
            break;
        }
        let mut progress = false;
        'candidate: for j in 0..columns.len() {
            if used[j] {
                continue;
            }
            for (quantity, coefficient) in columns[j].terms() {
                if coefficient.is_zero() {
                    continue;
                }
                let shared = (0..columns.len())
                    .any(|k| k != j && !used[k] && columns[k].coefficient(quantity).is_some());
                if shared {
                    continue;
                }
                let residual = remaining.coefficient(quantity).cloned().unwrap_or_default();
                if residual.is_zero() {
                    continue;
                }
                if let Some(factor) = residual.div_exact_poly(coefficient) {
                    lambda[j] = factor.clone();
                    used[j] = true;
                    remaining = remaining.add(&columns[j].scale(&factor.neg()));
                    progress = true;
                    break 'candidate;
                }
            }
        }
        if !progress {
            return Err(DefectRefusal::NotExactlySolvable {
                detail: format!(
                    "the residual `{}` has no triangular exact match among {} correction defect(s)",
                    remaining.render_with(Base::Symbol, &[]),
                    columns.len()
                ),
            });
        }
    }
    let mut combined = LinearEquation::zero();
    for (j, column) in columns.iter().enumerate() {
        combined = combined.add(&column.scale(&lambda[j]));
    }
    if !combined.same_as(target) {
        return Err(DefectRefusal::NotExactlySolvable {
            detail: "the solved coefficients do not reproduce the defect".to_string(),
        });
    }
    Ok(lambda)
}

// ---------------------------------------------------------------------------
// The split defect operator and discovery from primitive facts
// (T11.25.1, T11.25.2, T11.25.6)
// ---------------------------------------------------------------------------
//
// `Transition::defect` fuses two operations: it substitutes the post-state
// outputs (the literal two-state difference) and reduces the result modulo the
// certified facts.  They are separated here.
//
//   * `transition_difference(F, T)` is the literal `F(s') - F(s)`.  It keeps
//     both state versions and performs no reduction.
//   * `reduce_residual(D, facts)` eliminates the facts' defined quantities
//     (the post-state outputs first, then the intermediates) exactly in `Z[B]`,
//     leaving a residual over the channels the facts do not determine.
//
// The discovery path starts from *primitive per-instruction facts only* -- each
// equation is one instruction's semantic relation and carries its overflow/CF
// effect.  Reducing the naive invariant against those facts leaves the
// unresolvable channel with its positional weight; the solver then *selects*
// that channel as the correction.  No constructor inserts a corrected relation:
// the overflow quantity is a carry variable that already occurs in the primitive
// facts, not a channel supplied by the caller.

/// A state expression `F`: a linear form over typed quantities.  `F(state)`
/// substitutes the state's version; nothing here decides pre or post.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateExpression {
    relation: LinearEquation,
}

impl StateExpression {
    pub fn new(relation: LinearEquation) -> StateExpression {
        StateExpression { relation }
    }

    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }
}

/// A semantic transition `T`: its certified relation between the pre- and the
/// post-state, plus the post-state outputs it solves for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticTransition {
    relation: LinearEquation,
    outputs: Vec<Quantity>,
}

impl SemanticTransition {
    pub fn new(
        relation: LinearEquation,
        outputs: Vec<Quantity>,
    ) -> Result<SemanticTransition, DefectRefusal> {
        if outputs.is_empty() {
            return Err(DefectRefusal::NoOutputs);
        }
        for quantity in &outputs {
            if relation.coefficient(quantity).is_none() {
                return Err(DefectRefusal::OutputAbsent {
                    quantity: quantity.clone(),
                });
            }
        }
        Ok(SemanticTransition { relation, outputs })
    }

    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    pub fn outputs(&self) -> &[Quantity] {
        &self.outputs
    }
}

/// The literal `F(s') - F(s)`, with both state versions kept and no reduction.
///
/// `expression()` is the combined two-state form.  `post()` is `F(s')` and
/// `pre()` is `F(s)`; they are empty when the expression was stated directly in
/// two-state form with [`TwoStateExpression::from_relation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoStateExpression {
    expression: LinearEquation,
    post: LinearEquation,
    pre: LinearEquation,
    outputs: Vec<Quantity>,
}

impl TwoStateExpression {
    /// Wrap a relation that is already stated over two state versions (the naive
    /// invariant `A' - A - x*y`) without inventing a substitution.
    pub fn from_relation(relation: LinearEquation) -> TwoStateExpression {
        TwoStateExpression {
            expression: relation,
            post: LinearEquation::zero(),
            pre: LinearEquation::zero(),
            outputs: Vec::new(),
        }
    }

    /// The combined two-state form.
    pub fn expression(&self) -> &LinearEquation {
        &self.expression
    }

    /// `F(s')` alone (empty for a directly stated two-state relation).
    pub fn post(&self) -> &LinearEquation {
        &self.post
    }

    /// `F(s)` alone (empty for a directly stated two-state relation).
    pub fn pre(&self) -> &LinearEquation {
        &self.pre
    }

    /// The transition outputs this expression was taken with respect to.
    pub fn outputs(&self) -> &[Quantity] {
        &self.outputs
    }

    pub fn is_zero(&self) -> bool {
        self.expression.is_zero()
    }

    /// Whether the unreduced form still names both a `@0` and a `@1` value.
    pub fn retains_state_versions(&self) -> bool {
        let mut pre = false;
        let mut post = false;
        for (quantity, _) in self.expression.terms() {
            if let Quantity::Value(ValueTerm::Name(name)) = quantity {
                match split_version(name) {
                    Some((_, 0)) => pre = true,
                    Some((_, 1)) => post = true,
                    _ => {}
                }
            }
        }
        pre && post
    }

    /// Whether any *state-valued* term (a versioned `Quantity::Value`) survives.
    pub fn mentions_state_version(&self) -> bool {
        self.expression.terms().iter().any(|(quantity, _)| {
            matches!(
                quantity,
                Quantity::Value(ValueTerm::Name(name)) if split_version(name).is_some()
            )
        })
    }
}

/// Where a certified fact came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactOrigin {
    /// One instruction's semantic relation for the slice, e.g. `adc`, `sbc`, `mul`.
    Instruction { mnemonic: String },
    /// Any other certified fact (a composition, a simplified identity).
    Derived,
}

/// One certified equation `relation = 0` and, optionally, the quantity it
/// defines.  A fact with `defines = Some(pivot)` may be substituted during
/// [`reduce_residual`]; the admitted triangular systems give each pivot a unit
/// coefficient, so the substitution is exact in `Z[B]` without division.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedFact {
    pub origin: FactOrigin,
    pub relation: LinearEquation,
    pub defines: Option<Quantity>,
}

/// A set of certified facts used to reduce a two-state expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedFactSet {
    facts: Vec<CertifiedFact>,
}

impl CertifiedFactSet {
    /// Admit a fact set only when every pivot has a unit coefficient, which is
    /// the restricted triangular class this operator covers.
    pub fn new(facts: Vec<CertifiedFact>) -> Result<CertifiedFactSet, DefectRefusal> {
        for fact in &facts {
            if let Some(pivot) = &fact.defines {
                let coefficient = fact.relation.coefficient(pivot).ok_or_else(|| {
                    DefectRefusal::FactSetRefused {
                        detail: format!(
                            "the fact defines {} but does not mention it",
                            pivot.render()
                        ),
                    }
                })?;
                if !is_unit(coefficient) {
                    return Err(DefectRefusal::FactSetRefused {
                        detail: format!(
                            "the pivot {} does not have a unit coefficient (the admitted triangular system requires unit pivots)",
                            pivot.render()
                        ),
                    });
                }
            }
        }
        Ok(CertifiedFactSet { facts })
    }

    pub fn facts(&self) -> &[CertifiedFact] {
        &self.facts
    }

    pub fn len(&self) -> usize {
        self.facts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// True when every fact is one instruction's semantic relation.
    pub fn all_instruction_relations(&self) -> bool {
        self.facts
            .iter()
            .all(|fact| matches!(fact.origin, FactOrigin::Instruction { .. }))
    }

    /// The quantities the facts solve for.
    pub fn pivots(&self) -> Vec<Quantity> {
        self.facts
            .iter()
            .filter_map(|fact| fact.defines.clone())
            .collect()
    }

    /// The quantities the facts mention but do not determine: the candidate
    /// correction directions.
    pub fn undetermined_quantities(&self) -> Vec<Quantity> {
        let pivots: BTreeSet<Quantity> = self.pivots().into_iter().collect();
        let mut seen: BTreeSet<Quantity> = BTreeSet::new();
        for fact in &self.facts {
            for (quantity, coefficient) in fact.relation.terms() {
                if !coefficient.is_zero() && !pivots.contains(quantity) {
                    seen.insert(quantity.clone());
                }
            }
        }
        seen.into_iter().collect()
    }
}

/// The reduced residual `D = F` modulo the certified facts, canonical.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgebraicResidual {
    relation: LinearEquation,
}

impl AlgebraicResidual {
    pub fn relation(&self) -> &LinearEquation {
        &self.relation
    }

    pub fn is_zero(&self) -> bool {
        self.relation.is_zero()
    }

    /// The undetermined directions of the residual (its support).
    pub fn free_quantities(&self) -> Vec<Quantity> {
        self.relation
            .terms()
            .iter()
            .map(|(quantity, _)| quantity.clone())
            .collect()
    }

    /// Whether any versioned state value (`@0`/`@1`) survives in the residual.
    pub fn mentions_state_version(&self) -> bool {
        self.relation.terms().iter().any(|(quantity, _)| {
            matches!(
                quantity,
                Quantity::Value(ValueTerm::Name(name)) if split_version(name).is_some()
            )
        })
    }
}

/// The literal `F(s') - F(s)` of `invariant` under `transition`: rename the
/// `@0` state values to `@1`, subtract the original, keep everything else.  No
/// output substitution and no reduction happen here (T11.25.2).
pub fn transition_difference(
    invariant: &StateExpression,
    transition: &SemanticTransition,
) -> TwoStateExpression {
    let pre = invariant.relation().clone();
    let post = bump_state(invariant.relation(), 0, 1);
    let expression = post.add(&pre.scale(&BasePoly::constant(-1)));
    TwoStateExpression {
        expression,
        post,
        pre,
        outputs: transition.outputs().to_vec(),
    }
}

/// Reduce a two-state expression modulo the certified facts (T11.25.2).
///
/// Each fact `c*pivot + rest = 0` with a unit `c` is used to substitute
/// `pivot = -rest/c`; the substitution repeats to a fixed point so a pivot
/// introduced by an earlier fact is itself eliminated.  Unit pivots keep the
/// operation exact and total on the admitted triangular systems.
pub fn reduce_residual(
    expression: &TwoStateExpression,
    facts: &CertifiedFactSet,
) -> AlgebraicResidual {
    let mut residual = expression.expression().clone();
    let mut changed = true;
    let mut guard = 0usize;
    let limit = facts.len() * facts.len() + facts.len() + 1;
    while changed && guard < limit {
        changed = false;
        guard += 1;
        for fact in facts.facts() {
            let Some(pivot) = &fact.defines else { continue };
            let Some(pivot_coefficient) = fact.relation.coefficient(pivot).cloned() else {
                continue;
            };
            let Some(residual_coefficient) = residual.coefficient(pivot).cloned() else {
                continue;
            };
            if residual_coefficient.is_zero() {
                continue;
            }
            // fact = c*pivot + rest = 0, so pivot = -rest/c.  A unit c inverts to
            // itself, hence -1/c = -c.
            let mut rest = fact.relation.clone();
            rest.add_term(pivot.clone(), pivot_coefficient.neg());
            let solution = rest.scale(&pivot_coefficient.neg());
            let mut next = residual.clone();
            next.add_term(pivot.clone(), residual_coefficient.neg());
            next = next.add(&solution.scale(&residual_coefficient));
            if !next.same_as(&residual) {
                residual = next;
                changed = true;
            }
        }
    }
    AlgebraicResidual { relation: residual }
}

/// A correction channel `G_j` offered to the solver and its defect `D_T G_j`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionChannel {
    /// The correction expression `G_j` (for discovery, the free quantity itself).
    pub quantity: Quantity,
    /// `D_T G_j`.
    pub defect: LinearEquation,
}

/// The solver's classification of `M lambda = d` over `Z[B]` (T11.25.6).
///
/// `NoCorrection` when the defect is not in the image of `M` (including a
/// coefficient that does not divide exactly: a non-exact solution is refused,
/// never rounded).  `NonUnique` when an exact solution exists but `ker M` is not
/// `{0}`; `free` names the shared directions.  `Discovered` otherwise, with the
/// selected channels and their exact coefficients.
///
/// **Restricted completeness.**  This decides exact solvability only for the
/// admitted triangular systems: a correction basis whose defect columns each own
/// a pivot quantity in `Z[B]` with a unit coefficient.  It does *not* decide the
/// general completeness question, and it does **not** claim that every residual
/// is correctable.  A residual outside `im M` (`NoCorrection`) leaves the basis
/// to be expanded: which channels to add, and whether a finite complete basis
/// exists for the admitted transitions, is the open basis-expansion question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrectionOutcome {
    NoCorrection,
    NonUnique {
        free: Vec<Quantity>,
    },
    Discovered {
        coefficients: Vec<BasePoly>,
        corrections: Vec<Quantity>,
    },
}

/// Solve `d = sum_j lambda_j * defect_j` exactly over `Z[B]` and classify the
/// result (see [`CorrectionOutcome`] for the restricted completeness claim).
pub fn solve_correction_channels(
    target: &LinearEquation,
    channels: &[CorrectionChannel],
) -> CorrectionOutcome {
    let Some(coefficients) = solve_channels_exact(target, channels) else {
        return CorrectionOutcome::NoCorrection;
    };
    let (_, stuck) = peel_columns(channels);
    if !stuck.is_empty() {
        return CorrectionOutcome::NonUnique {
            free: stuck_quantities(channels, &stuck),
        };
    }
    let mut chosen_coefficients = Vec::new();
    let mut chosen = Vec::new();
    for (channel, coefficient) in channels.iter().zip(&coefficients) {
        if !coefficient.is_zero() {
            chosen_coefficients.push(coefficient.clone());
            chosen.push(channel.quantity.clone());
        }
    }
    CorrectionOutcome::Discovered {
        coefficients: chosen_coefficients,
        corrections: chosen,
    }
}

/// A discovery run, reporting the defect the primitive facts left and the
/// solver's classification.  `invariant` and `residual` are present only when
/// the solver discovered a correction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionDiscovery {
    pub defect: LinearEquation,
    pub outcome: CorrectionOutcome,
    pub invariant: Option<LinearEquation>,
    pub residual: Option<LinearEquation>,
}

/// Discover a correction from primitive per-instruction facts (T11.25.1).
///
/// The path takes only the naive invariant `F` and the primitive fact set: there
/// is no parameter for, and no constructor of, a pre-built corrected relation.
/// It reduces `F` modulo the facts to the defect `D_T F`, offers every fact-set
/// quantity the facts do not determine as a correction channel, and lets the
/// solver select the one that matches.  For the `madd` slice this is the top
/// carry `q` with coefficient `-B^3`; the corrected invariant has zero residual.
pub fn discover_primitive_correction(
    naive: &StateExpression,
    facts: &CertifiedFactSet,
) -> Result<CorrectionDiscovery, DefectRefusal> {
    if !facts.all_instruction_relations() {
        return Err(DefectRefusal::FactSetRefused {
            detail: "the discovery path starts from primitive per-instruction facts; \
                     the fact set carries a derived relation"
                .to_string(),
        });
    }
    let defect = reduce_residual(
        &TwoStateExpression::from_relation(naive.relation().clone()),
        facts,
    )
    .relation()
    .clone();
    let channels: Vec<CorrectionChannel> = facts
        .undetermined_quantities()
        .into_iter()
        .map(|quantity| {
            let mut term = LinearEquation::zero();
            term.add_term(quantity.clone(), BasePoly::constant(1));
            let defect = reduce_residual(&TwoStateExpression::from_relation(term), facts)
                .relation()
                .clone();
            CorrectionChannel { quantity, defect }
        })
        .collect();
    let outcome = solve_correction_channels(&defect, &channels);
    match &outcome {
        CorrectionOutcome::Discovered {
            coefficients,
            corrections,
        } => {
            let mut correction = LinearEquation::zero();
            for (quantity, coefficient) in corrections.iter().zip(coefficients) {
                let mut term = LinearEquation::zero();
                term.add_term(quantity.clone(), BasePoly::constant(1));
                correction = correction.add(&term.scale(coefficient));
            }
            let invariant = naive
                .relation()
                .add(&correction.scale(&BasePoly::constant(-1)));
            let residual =
                reduce_residual(&TwoStateExpression::from_relation(invariant.clone()), facts)
                    .relation()
                    .clone();
            Ok(CorrectionDiscovery {
                defect,
                outcome,
                invariant: Some(invariant),
                residual: Some(residual),
            })
        }
        _ => Ok(CorrectionDiscovery {
            defect,
            outcome,
            invariant: None,
            residual: None,
        }),
    }
}

/// A pivot coefficient is a unit when it is the constant `+1` or `-1`.
fn is_unit(coefficient: &BasePoly) -> bool {
    matches!(coefficient.as_constant(), Some(value)
        if value == ExactInt::one() || value == ExactInt::from_i64(-1))
}

/// Exact triangular solve over `Z[B]`: pick the quantity with the fewest provider
/// columns, divide exactly, and subtract.  Returns `None` on a non-exact division
/// or when a residual quantity has no provider.
fn solve_channels_exact(
    target: &LinearEquation,
    channels: &[CorrectionChannel],
) -> Option<Vec<BasePoly>> {
    let mut remaining = target.clone();
    let mut coefficients = vec![BasePoly::zero(); channels.len()];
    let mut used: BTreeSet<Quantity> = BTreeSet::new();
    let mut guard = 0usize;
    let limit = target.terms().len()
        + channels
            .iter()
            .map(|channel| channel.defect.terms().len())
            .sum::<usize>()
        + channels.len()
        + 1;
    while !remaining.is_zero() {
        guard += 1;
        if guard > limit {
            return None;
        }
        let mut best: Option<(usize, usize, Quantity)> = None;
        for (quantity, _) in remaining.terms() {
            if used.contains(quantity) {
                continue;
            }
            let providers: Vec<usize> = channels
                .iter()
                .enumerate()
                .filter(|(_, channel)| {
                    channel
                        .defect
                        .coefficient(quantity)
                        .map(|coefficient| !coefficient.is_zero())
                        .unwrap_or(false)
                })
                .map(|(index, _)| index)
                .collect();
            if providers.is_empty() {
                continue;
            }
            let count = providers.len();
            let index = providers[0];
            if best
                .as_ref()
                .map(|(fewest, _, _)| count < *fewest)
                .unwrap_or(true)
            {
                best = Some((count, index, quantity.clone()));
            }
        }
        let (_, index, quantity) = best?;
        let pivot = channels[index]
            .defect
            .coefficient(&quantity)
            .cloned()
            .expect("the provider contains the quantity");
        let residual = remaining
            .coefficient(&quantity)
            .cloned()
            .unwrap_or_default();
        let factor = residual.div_exact_poly(&pivot)?;
        coefficients[index] = coefficients[index].add(&factor);
        remaining = remaining.add(&channels[index].defect.scale(&factor.neg()));
        used.insert(quantity);
    }
    let mut combined = LinearEquation::zero();
    for (channel, coefficient) in channels.iter().zip(&coefficients) {
        combined = combined.add(&channel.defect.scale(coefficient));
    }
    if combined.same_as(target) {
        Some(coefficients)
    } else {
        None
    }
}

/// Peel columns that own a quantity unique among the remaining columns.  Returns
/// the peel order and the columns that stayed stuck (the candidate kernel
/// directions).  Success (empty `stuck`) certifies full column rank for the
/// admitted triangular systems.
fn peel_columns(channels: &[CorrectionChannel]) -> (Vec<(usize, Quantity)>, Vec<usize>) {
    let mut remaining: BTreeSet<usize> = (0..channels.len()).collect();
    let mut order = Vec::new();
    loop {
        let mut provider_counts: BTreeMap<Quantity, Vec<usize>> = BTreeMap::new();
        for &index in &remaining {
            for (quantity, coefficient) in channels[index].defect.terms() {
                if coefficient.is_zero() {
                    continue;
                }
                provider_counts
                    .entry(quantity.clone())
                    .or_default()
                    .push(index);
            }
        }
        let found = provider_counts
            .into_iter()
            .find(|(_, providers)| providers.len() == 1)
            .map(|(quantity, providers)| (providers[0], quantity));
        let Some((index, quantity)) = found else {
            break;
        };
        order.push((index, quantity));
        remaining.remove(&index);
    }
    (order, remaining.into_iter().collect())
}

/// The shared quantities of a set of stuck columns, reported as free directions.
fn stuck_quantities(channels: &[CorrectionChannel], stuck: &[usize]) -> Vec<Quantity> {
    let mut free: BTreeSet<Quantity> = BTreeSet::new();
    for &index in stuck {
        for (quantity, coefficient) in channels[index].defect.terms() {
            if !coefficient.is_zero() {
                free.insert(quantity.clone());
            }
        }
    }
    free.into_iter().collect()
}

/// A positional accumulator window: the entry and exit words with their `B`
/// weights, the per-step contribution, and the overflow channel past the top
/// word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccumulatorWindow {
    pub post: Vec<(BasePoly, Quantity)>,
    pub pre: Vec<(BasePoly, Quantity)>,
    pub contribution: Quantity,
    pub overflow: OverflowChannel,
}

impl AccumulatorWindow {
    /// Recover the window from a per-iteration recurrence of the shape
    /// `A' - A - contribution = 0` (`@0` entry, `@1` exit, contiguous positional
    /// weights `B^0..B^d`).  Anything else is refused, not guessed.
    pub fn from_recurrence(relation: &LinearEquation) -> Result<AccumulatorWindow, DefectRefusal> {
        let mut groups: BTreeMap<String, Vec<(usize, BasePoly, Quantity)>> = BTreeMap::new();
        let mut others: Vec<(BasePoly, Quantity)> = Vec::new();
        for (quantity, coefficient) in relation.terms() {
            match quantity {
                Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                    Some((base, version)) => groups.entry(base.to_string()).or_default().push((
                        version,
                        coefficient.clone(),
                        quantity.clone(),
                    )),
                    None => others.push((coefficient.clone(), quantity.clone())),
                },
                _ => others.push((coefficient.clone(), quantity.clone())),
            }
        }
        let mut post: Vec<(BasePoly, Quantity)> = Vec::new();
        let mut pre: Vec<(BasePoly, Quantity)> = Vec::new();
        for (base, mut entries) in groups {
            entries.sort_by_key(|(version, _, _)| *version);
            if entries.len() != 2 || entries[0].0 != 0 || entries[1].0 != 1 {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!("`{base}` is not a single `@0`/`@1` front"),
                });
            }
            let before = entries[0].1.clone();
            let after = entries[1].1.clone();
            if !before.add(&after).is_zero() {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!("the front `{base}` does not have opposite coefficients"),
                });
            }
            post.push((after, entries[1].2.clone()));
            pre.push((before, entries[0].2.clone()));
        }
        if post.is_empty() {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the recurrence has no accumulator front".to_string(),
            });
        }
        // The exit weights must be exactly B^0, B^1, ..., B^d.
        let mut degrees: Vec<usize> = Vec::new();
        for (weight, quantity) in &post {
            let nonzero: Vec<usize> = weight
                .coeffs()
                .iter()
                .enumerate()
                .filter(|(_, coefficient)| !coefficient.is_zero())
                .map(|(degree, _)| degree)
                .collect();
            let [degree] = nonzero.as_slice() else {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!(
                        "the weight of {} is not a single positional monomial",
                        quantity.render()
                    ),
                });
            };
            if !weight.coefficient(*degree).is_one() {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: format!(
                        "the weight of {} is not a unit positional monomial",
                        quantity.render()
                    ),
                });
            }
            degrees.push(*degree);
        }
        degrees.sort_unstable();
        for (index, degree) in degrees.iter().enumerate() {
            if *degree != index {
                return Err(DefectRefusal::UnsupportedShape {
                    detail: "the positional weights are not contiguous from B^0".to_string(),
                });
            }
        }
        let top = *degrees.last().expect("a nonempty window");
        // Exactly one contribution, with coefficient -1.
        let contributions: Vec<&(BasePoly, Quantity)> = others
            .iter()
            .filter(|(coefficient, _)| coefficient.leading_sign() < 0)
            .collect();
        let positives: Vec<&(BasePoly, Quantity)> = others
            .iter()
            .filter(|(coefficient, _)| coefficient.leading_sign() > 0)
            .collect();
        if contributions.len() != 1 || !positives.is_empty() {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the recurrence must have exactly one negative contribution".to_string(),
            });
        }
        let (coefficient, contribution) = contributions[0];
        if !matches!(coefficient.as_constant(), Some(value) if value == ExactInt::from_i64(-1)) {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the contribution's coefficient is not -1".to_string(),
            });
        }
        let window = AccumulatorWindow {
            post,
            pre,
            contribution: contribution.clone(),
            overflow: OverflowChannel::new("q", top + 1),
        };
        if !window.naive_relation().same_as(relation) {
            return Err(DefectRefusal::UnsupportedShape {
                detail: "the recurrence carries terms the window does not name".to_string(),
            });
        }
        Ok(window)
    }

    /// `A' = A + contribution` (the relation that drops the overflow).
    pub fn naive_relation(&self) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        for (weight, quantity) in &self.post {
            relation.add_term(quantity.clone(), weight.clone());
        }
        for (weight, quantity) in &self.pre {
            relation.add_term(quantity.clone(), weight.clone());
        }
        relation.add_term(self.contribution.clone(), BasePoly::constant(-1));
        relation
    }

    /// `A' + B^w*q = A + contribution` (the exact relation).
    pub fn true_relation(&self) -> LinearEquation {
        let mut relation = self.naive_relation();
        relation.add_term(
            Quantity::Overflow(self.overflow.clone()),
            BasePoly::base_pow(self.overflow.weight()),
        );
        relation
    }

    /// The certified transition with the exit words as post-state outputs.
    pub fn transition(&self) -> Result<Transition, DefectRefusal> {
        Transition::new(
            self.true_relation(),
            self.post
                .iter()
                .map(|(_, quantity)| quantity.clone())
                .collect(),
        )
    }

    /// The range obligation that would eliminate the overflow channel:
    /// `A + contribution < B^w`.
    pub fn range_condition(&self) -> RangeCondition {
        let mut lhs = LinearEquation::zero();
        for (weight, quantity) in &self.pre {
            lhs.add_term(quantity.clone(), weight.neg());
        }
        lhs.add_term(self.contribution.clone(), BasePoly::constant(1));
        RangeCondition {
            lhs,
            exponent: self.overflow.weight(),
        }
    }

    /// Render the accumulator `A = Σ_k B^k * word_k` in the exit state.
    pub fn render_accumulator(&self, base: Base) -> String {
        self.post
            .iter()
            .map(|(weight, quantity)| render_weighted(weight, quantity, base))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

/// A range condition `lhs < B^exponent` that would let an overflow channel be
/// eliminated.  It is a *statement*; whether it is discharged is carried by
/// [`RangeEvidence`], not by this struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeCondition {
    pub lhs: LinearEquation,
    pub exponent: usize,
}

impl RangeCondition {
    pub fn render_with(&self, base: Base) -> String {
        let lhs = self
            .lhs
            .terms()
            .iter()
            .map(|(quantity, coefficient)| render_weighted(coefficient, quantity, base))
            .collect::<Vec<_>>()
            .join(" + ");
        format!("{lhs} < {}", BasePoly::base_pow(self.exponent).render(base))
    }

    /// The canonical typed formal statement of the range proposition.  It is
    /// the normal form of `lhs < B^exponent`: the left-hand side is reduced to
    /// a typed map and the terms are ordered by [`Quantity`]'s total order, so
    /// insertion order cannot change the proposition.
    pub fn formal_proposition(&self) -> FormalProposition {
        FormalProposition::RangeWithin {
            lhs: self.lhs.canonical(),
            exponent: self.exponent,
        }
    }

    /// The digest of the canonical formal statement.
    pub fn proposition_digest(&self) -> PropositionDigest {
        self.formal_proposition().proposition_digest()
    }

    /// Whether this condition names the same positional weight as `channel`.
    pub fn is_well_formed_for(&self, channel: &OverflowChannel) -> bool {
        self.exponent == channel.weight() && !self.lhs.is_zero()
    }
}

impl PropositionSource for RangeCondition {
    fn formal_proposition(&self) -> FormalProposition {
        RangeCondition::formal_proposition(self)
    }

    fn obligation_id(&self) -> ObligationId {
        ObligationId(format!(
            "range:{}",
            self.formal_proposition().canonical_statement()
        ))
    }
}

/// Evidence for a [`RangeCondition`], using the unified evidence model.
///
/// `Pending` records only the stated condition; `Checked` holds a
/// [`DischargedObligation`] minted over the condition's canonical proposition.
/// Only `Checked` may eliminate an overflow channel, and only when the
/// discharge's proposition digest is exactly the condition's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RangeEvidence {
    condition: RangeCondition,
    discharge: Option<DischargedObligation>,
}

impl RangeEvidence {
    pub fn pending(condition: RangeCondition) -> RangeEvidence {
        RangeEvidence {
            condition,
            discharge: None,
        }
    }

    /// Discharge the condition with a kernel-checked verdict.  The verdict's
    /// conclusion must be the condition's canonical proposition digest and its
    /// source must bind `context`; otherwise the evidence is refused.
    pub fn checked(
        condition: RangeCondition,
        verdict: &CheckedVerdict,
        context: SemanticContextId,
    ) -> Result<RangeEvidence, ObligationRefusal> {
        let discharge = DischargedObligation::from_checked_verdict(verdict, &condition, context)?;
        Ok(RangeEvidence {
            condition,
            discharge: Some(discharge),
        })
    }

    /// Attach an already-minted discharge, rejecting one whose proposition is
    /// not the condition's.  This is the only way to combine a separately minted
    /// discharge with a condition, and it re-checks the proposition digest.
    pub fn from_discharge(
        condition: RangeCondition,
        discharge: DischargedObligation,
    ) -> Result<RangeEvidence, ObligationRefusal> {
        let expected = condition.proposition_digest();
        if discharge.proposition() != &expected
            || discharge.obligation() != &condition.obligation_id()
        {
            return Err(ObligationRefusal::PropositionMismatch {
                expected: expected.as_str().to_string(),
                found: discharge.proposition().as_str().to_string(),
            });
        }
        Ok(RangeEvidence {
            condition,
            discharge: Some(discharge),
        })
    }

    pub fn condition(&self) -> &RangeCondition {
        &self.condition
    }

    pub fn is_checked(&self) -> bool {
        self.discharge.is_some()
    }

    /// The checked discharge, when present.
    pub fn discharge(&self) -> Option<&DischargedObligation> {
        self.discharge.as_ref()
    }

    /// The checked discharge, refusing evidence whose proposition is not the
    /// condition's canonical proposition.
    fn checked_discharge(&self) -> Result<&DischargedObligation, DefectRefusal> {
        let discharge = self
            .discharge
            .as_ref()
            .ok_or(DefectRefusal::RangeEvidenceMismatch {
                expected: self.condition.proposition_digest().as_str().to_string(),
                found: "pending".to_string(),
            })?;
        let expected = self.condition.proposition_digest();
        if discharge.proposition() != &expected
            || discharge.obligation() != &self.condition.obligation_id()
        {
            return Err(DefectRefusal::RangeEvidenceMismatch {
                expected: expected.as_str().to_string(),
                found: discharge.proposition().as_str().to_string(),
            });
        }
        Ok(discharge)
    }
}

/// What happened to an overflow channel under the available range evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverflowElimination {
    /// No checked range evidence: the channel survives into the relation.
    Survives {
        channel: OverflowChannel,
        condition: RangeCondition,
    },
    /// The range condition is checked, so `q = 0` and the term is dropped.
    Eliminated {
        channel: OverflowChannel,
        condition: RangeCondition,
        theorem: CheckedTheoremId,
    },
}

impl OverflowElimination {
    pub fn channel(&self) -> &OverflowChannel {
        match self {
            OverflowElimination::Survives { channel, .. }
            | OverflowElimination::Eliminated { channel, .. } => channel,
        }
    }

    pub fn is_eliminated(&self) -> bool {
        matches!(self, OverflowElimination::Eliminated { .. })
    }

    pub fn condition(&self) -> &RangeCondition {
        match self {
            OverflowElimination::Survives { condition, .. }
            | OverflowElimination::Eliminated { condition, .. } => condition,
        }
    }
}

/// The full derivation for a loop accumulator: the per-step window, the naive
/// and exact recurrences, both summations over the decoded bound, the transition,
/// the correction certificate, and the range obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverflowDerivation {
    pub window: AccumulatorWindow,
    pub step_naive: LinearEquation,
    pub step_true: LinearEquation,
    pub summed_naive: Summation,
    pub summed_true: Summation,
    pub transition: Transition,
    pub certificate: CorrectionCertificate,
    pub range: RangeCondition,
}

impl OverflowDerivation {
    /// The defect of the composed (overflow-dropping) relation.
    pub fn defect(&self) -> &LinearEquation {
        &self.certificate.defect
    }

    /// The corrected invariant `I`, with zero defect.
    pub fn invariant(&self) -> &LinearEquation {
        &self.certificate.invariant
    }

    /// The corrections actually used, with their exact coefficients.
    pub fn chosen(&self) -> Vec<(&Correction, &BasePoly)> {
        self.certificate.chosen()
    }

    /// Replay the derivation's correction certificate.
    pub fn check(&self) -> Result<(), DefectRefusal> {
        self.certificate.check(&self.transition)
    }
}

/// Run the defect operator on a per-iteration accumulator recurrence and sum the
/// result over the decoded loop bound (T11.23.4/T11.23.5).
///
/// The naive recurrence `A' = A + contribution` has defect `-B^w*q` under the
/// exact transition; the correction solver selects the overflow channel and
/// forms the exact invariant.  The returned range obligation is *stated*, not
/// proved: callers must supply checked evidence to drop the channel.
pub fn derive_overflow_correction(
    step_naive: &LinearEquation,
    bound: &LoopBound,
) -> Result<OverflowDerivation, DefectRefusal> {
    let window = AccumulatorWindow::from_recurrence(step_naive)?;
    let step_true = window.true_relation();
    let summed_naive = sum_over_bound(step_naive, bound).map_err(DefectRefusal::Summation)?;
    let summed_true = sum_over_bound(&step_true, bound).map_err(DefectRefusal::Summation)?;
    let outputs: Vec<Quantity> = window
        .post
        .iter()
        .map(|(_, quantity)| match quantity {
            Quantity::Value(ValueTerm::Name(name)) => match split_version(name) {
                Some((base, _)) => Quantity::value(format!("{base}@{}", bound.extent)),
                None => quantity.clone(),
            },
            _ => quantity.clone(),
        })
        .collect();
    let transition = Transition::new(summed_true.relation.clone(), outputs)?;
    let index = IndexVar::new("k");
    // The summed relations used the conservative region (every read indexed);
    // the offered correction atoms must name exactly the same typed summands.
    let region = RegionWrites::unknown();
    let mut offered = Vec::new();
    for (source, contribution) in [
        ("overflow", Quantity::Overflow(window.overflow.clone())),
        ("contribution", window.contribution.clone()),
    ] {
        let quantity = Quantity::Value(ValueTerm::PartialSum {
            body: Box::new(IndexedExpr::of_quantity(&contribution, &index, &region)),
            bound: bound.extent.clone(),
            outer: None,
        });
        let mut expression = LinearEquation::zero();
        expression.add_term(quantity, BasePoly::constant(1));
        offered.push(Correction::of(&transition, source, expression)?);
    }
    let certificate = transition.correct(&summed_naive.relation, &offered)?;
    certificate.check(&transition)?;
    let range = window.range_condition();
    Ok(OverflowDerivation {
        window,
        step_naive: step_naive.clone(),
        step_true,
        summed_naive,
        summed_true,
        transition,
        certificate,
        range,
    })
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
    /// Their constant sum is not the outer counter.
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
                "the inner operand indices sum to `{sum}`, not the outer counter `{outer}`, so the weight is not B^(i+j)"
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
    /// Their sum: the outer counter (the diagonal `i + j = k`).
    pub sum: LimbIndex,
    /// The positional exponent the weight is taken at (`x9`, i.e. `B^9`).
    pub positional_exponent: String,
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
        let outer_loop = loop_of_counter(&graph, steps, arch, &outer_counter).ok_or(
            OuterCompositionRefusal::NoOuterLoop {
                counter: outer_counter.clone(),
            },
        )?;
        let inner_loop = loop_of_counter(&graph, steps, arch, &inner_counter).ok_or(
            OuterCompositionRefusal::NoInnerLoop {
                counter: inner_counter.clone(),
            },
        )?;
        if outer_loop.header == inner_loop.header || !inner_loop.body.is_subset(&outer_loop.body) {
            return Err(OuterCompositionRefusal::InnerNotNested {
                outer: outer_counter,
                inner: inner_counter,
            });
        }
        // The outer store: `str data, [base, <outer>, lsl #3]` outside the inner
        // region.  The positional weight comes from the store's index, never from
        // an assumed schoolbook order.
        let store = steps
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
            })
            .ok_or(OuterCompositionRefusal::NoIndexedStore {
                counter: outer_counter.clone(),
            })?;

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
        for step in inner_body {
            if !step.mnemonic.starts_with("ldr") {
                continue;
            }
            let Some(memory) = step.operands.get(1).and_then(|op| parse_memory_operand(op)) else {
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
        if !base_sum.is_symbol(&outer_counter) {
            return Err(OuterCompositionRefusal::IndexSumDoesNotMatchOuter {
                sum: base_sum.render(),
                outer: outer_counter,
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
        if !sum.is_symbol(&outer_counter) {
            return Err(OuterCompositionRefusal::IndexSumDoesNotMatchOuter {
                sum: sum.render(),
                outer: outer_counter,
            });
        }
        Ok(OuterIndexRelation {
            positional_exponent: outer_counter.clone(),
            outer_counter,
            inner_counter,
            dest_index: store.index.unwrap_or_default(),
            store_base: store.base,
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

/// A minimal affine tracker over the straight-line setup and the inner body.
#[derive(Debug, Clone, Default)]
struct IndexTracker {
    indices: BTreeMap<String, LimbIndex>,
    scaled: BTreeMap<String, LimbIndex>,
    pointers: BTreeMap<String, (String, LimbIndex)>,
}

impl IndexTracker {
    fn index_of(&self, register: &str) -> LimbIndex {
        let register = register.to_ascii_lowercase();
        self.indices
            .get(&register)
            .cloned()
            .unwrap_or_else(|| LimbIndex::symbol(register))
    }

    fn apply_setup(&mut self, step: &Step) {
        let mnemonic = step.mnemonic.as_str();
        let operands = &step.operands;
        match mnemonic {
            "lsl" => {
                if operands.len() >= 3 {
                    let dest = operands[0].to_ascii_lowercase();
                    self.scaled.insert(dest, self.index_of(&operands[1]));
                }
            }
            "sub" | "subs" => {
                if operands.len() != 3 {
                    self.clobber(operands.first());
                    return;
                }
                let dest = operands[0].to_ascii_lowercase();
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
            "add" | "adds" => {
                if operands.len() != 3 {
                    self.clobber(operands.first());
                    return;
                }
                let dest = operands[0].to_ascii_lowercase();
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
                    if let Some(source) = register_token(&operands[1]) {
                        self.scaled.remove(&dest);
                        self.pointers.remove(&dest);
                        self.indices.insert(dest, self.index_of(&source));
                    } else if operands[1].trim().eq_ignore_ascii_case("xzr") {
                        self.indices.insert(dest, LimbIndex::zero());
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
        }
    }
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
        let outer = LoopBound::from_decoded(steps, arch, &outer_counter, outer_extent).map_err(
            |reason| OuterCompositionRefusal::UncertifiedBound {
                counter: outer_counter.clone(),
                reason: reason.to_string(),
            },
        )?;
        let inner = LoopBound::from_decoded(steps, arch, &inner_counter, inner_extent).map_err(
            |reason| OuterCompositionRefusal::UncertifiedBound {
                counter: inner_counter.clone(),
                reason: reason.to_string(),
            },
        )?;
        let index = OuterIndexRelation::derive(steps, arch, &outer_counter, &inner_counter)?;
        let (accumulator, carried) = carried_state(steps, arch, &outer_counter, &inner_counter)?;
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
        );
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
        let sources: Vec<String> = step
            .operands
            .iter()
            .skip(1)
            .filter_map(|operand| register_token(operand))
            .collect();
        for (position, operand) in step.operands.iter().enumerate() {
            if let Some(register) = register_token(operand) {
                if position == 0 && !is_store {
                    write = Some(register.clone());
                    // A destination is a read of the previous value only when it
                    // is also a source (a read-modify-write): `adds x6, x6, x8`.
                    // `add x11, x9, #1` writes x11 without reading it.
                    if !is_load && sources.contains(&register) {
                        reads.push(register);
                    }
                } else {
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
    for (quantity, coefficient) in relation.terms() {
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
    /// The positional exponent the weight is taken at.
    pub positional_exponent: String,
    pub lemma: KernelLemmaBinding,
}

impl WeightedSummationCertificate {
    pub fn check(&self) -> Result<(), OuterCompositionRefusal> {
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
) -> Result<WeightedSummation, OuterCompositionRefusal> {
    let split = split_weighted_front(relation)?;
    let region = RegionWrites::unknown();
    let result = build_weighted_summed(&split, &bound.extent, index, &region);
    let order: Vec<Quantity> = result
        .terms()
        .iter()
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
        lemma: KernelLemma::IntTelescope.binding(),
    };
    certificate.check()?;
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
        self.weighted.check()?;
        if !self
            .contract
            .index
            .sum
            .is_symbol(&self.contract.outer.counter)
        {
            return Err(OuterCompositionRefusal::PositionalWeightNotDerived {
                detail: format!(
                    "the operand indices sum to `{}`, not the outer counter `{}`",
                    self.contract.index.sum.render(),
                    self.contract.outer.counter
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

impl OuterComposition {
    pub fn render_relation(&self, base: Base) -> String {
        self.weighted.render_with(base)
    }

    pub fn check(&self) -> Result<(), OuterCompositionRefusal> {
        self.certificate.check()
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
        .terms()
        .iter()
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

    let weighted = sum_weighted_bound(&transition, &contract.outer, &index)?;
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
    use crate::tools::proof_ir::{Bound, MemoryRegion};
    use crate::tools::verdict::{adjudicate, ExpectedTheorem};

    fn step(mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            1,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    fn arrays() -> Arrays<'static> {
        Arrays {
            a: "a",
            b: "b",
            z: "z",
        }
    }

    fn preamble_witness() -> ZeroCarryWitness {
        let obligation =
            ProofObligation::preamble_zero_carry("CF", 1, MemoryRegion::limbs("z", Bound::Zero));
        ZeroCarryWitness::from_preamble_obligation(
            &obligation,
            ProgramPointId::preamble(),
            StateVersionId::initial(),
        )
        .expect("the typed preamble obligation establishes c_0 = 0")
    }

    const KERNEL_OBJECT: &str = "69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1";

    fn kernel_witness() -> ZeroCarryWitness {
        let boundary = ProgramPointId::preamble();
        let state = StateVersionId::initial();
        let obligation = ObligationId::preamble_initialization();
        let init = InitialisationObligation::new(boundary.clone(), state.clone());
        let source = SemanticContextId::of_initialisation(&init);
        let conclusion = init.proposition_digest();
        let transcript = format!(
            "===VERDICT=== status=checked theorem=PREAMBLE_ZERO_CONFIRMED \
             conclusion_sha256={} hyp=0 frees=0 axiom_mask=1,2,3 \
             object_sha256={KERNEL_OBJECT}\n",
            conclusion.as_str()
        );
        let expected = ExpectedTheorem::new(
            "PREAMBLE_ZERO_CONFIRMED",
            conclusion.as_str(),
            KERNEL_OBJECT,
        )
        .with_source(source.as_str());
        let verdict = adjudicate(Some(0), true, &transcript, &expected, b"preamble answer")
            .expect("a checked verdict");
        ZeroCarryWitness::from_checked_verdict(&verdict, obligation, boundary, state)
            .expect("the verdict binds the declared obligation/boundary/state")
    }

    fn arm_add() -> StepEquation {
        lift_step(Arch::Arm, &[step("adcs", &["x4", "x4", "x8"])]).expect("adcs lifts")
    }

    fn two_write_chain() -> (StepEquation, StepEquation) {
        let carry = |name: &str| CarryTerm {
            register: name.to_string(),
            encoding: CarryEncoding::BooleanFlag,
        };
        let first = StepEquation {
            arch: Arch::Arm,
            form: Form::Add,
            result: "t".to_string(),
            left: "x".to_string(),
            right: "y".to_string(),
            carry_in: Some(carry("c0")),
            carry_out: Some(carry("c1")),
            word: None,
        };
        let second = StepEquation {
            arch: Arch::Arm,
            form: Form::Add,
            result: "z".to_string(),
            left: "t".to_string(),
            right: "w".to_string(),
            carry_in: Some(carry("c1")),
            carry_out: Some(carry("c2")),
            word: None,
        };
        (first, second)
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
        let carry_in = equation
            .carry_in
            .as_ref()
            .expect("adcs reads and writes CF");
        assert_eq!(carry_in.register, "CF");
        assert_eq!(carry_in.encoding, CarryEncoding::BooleanFlag);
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

    // T11.21.1: a 32-bit operand squared is 2^64, exactly.  In `i64` this is the
    // wrapping zero; the exact coefficient must be neither zero nor negative.
    #[test]
    fn the_square_of_two_to_the_thirty_two_is_exact() {
        let root = BasePoly::constant(1 << 32);
        let square = root.mul(&root);
        assert!(!square.is_zero(), "2^32 squared must not wrap to zero");
        assert_eq!(square.leading_sign(), 1, "the square is positive");
        assert_eq!(
            square.coefficient(0).to_string(),
            "18446744073709551616",
            "2^64 is 18446744073709551616, not 0 and not negative"
        );
    }

    // T11.21.1: `B = 2^64`, so `B^2 = 2^128`.  The coefficient type must
    // represent it exactly; `madd`'s product channel needs coefficients this
    // large.
    #[test]
    fn b_squared_is_two_to_the_128() {
        let b = ExactInt::from_u128(1u128 << 64);
        let b_squared = b.mul(&b);
        assert_eq!(
            b_squared.to_string(),
            "340282366920938463463374607431768211456",
            "B^2 = 2^128 must be exact"
        );
        let polynomial = BasePoly::from_exact_coeffs(vec![b_squared.clone()]);
        assert_eq!(polynomial.coefficient(0), b_squared);
        assert_eq!(polynomial.leading_sign(), 1);
        // The same representation handles signs and comparison exactly.
        assert_eq!(
            ExactInt::from_i64(5)
                .sub(&ExactInt::from_i64(7))
                .to_string(),
            "-2"
        );
        assert!(ExactInt::from_i64(-3) < ExactInt::from_i64(2));
    }

    // T11.21.1: the two-write composition's `B-1` coefficient is the polynomial
    // `[-1, +1]`; evaluated at `B = 2^64` it is `2^64 - 1`, which is larger than
    // `i64::MAX`, so it cannot be a wrapped fixed-width value.
    #[test]
    fn the_composed_coefficient_b_minus_one_is_exact() {
        let (first, second) = two_write_chain();
        let composed = compose_steps(&first, &second, 64, false).expect("the two writes compose");
        let coefficient = composed
            .relation
            .coefficient(&Quantity::carry_label("c1"))
            .expect("the shared carry has a combined coefficient");
        assert_eq!(
            coefficient.coeffs(),
            [ExactInt::from_i64(-1), ExactInt::from_i64(1)],
            "the coefficient is the polynomial B-1"
        );
        let b = ExactInt::from_u128(1u128 << 64);
        let evaluated = coefficient.coeffs()[0].add(&coefficient.coeffs()[1].mul(&b));
        assert_eq!(
            evaluated.to_string(),
            "18446744073709551615",
            "(B-1) = 2^64 - 1 is exact"
        );
        assert_eq!(coefficient.leading_sign(), 1);
        assert!(!coefficient.is_zero());
    }

    // T11.21.1: a coefficient larger than `i64::MAX` round-trips through the
    // certificate.  The checker recomputes with the exact integers and accepts
    // only when the large value is reproduced exactly.
    #[test]
    fn a_polynomial_larger_than_i64_round_trips_through_the_certificate() {
        let b = ExactInt::from_u128(1u128 << 64);
        let huge = b.mul(&b); // 2^128 > i64::MAX
        let quantity = Quantity::value("x");
        let equation = CertificateEquation {
            label: "first".to_string(),
            terms: vec![CertificateTerm {
                quantity: quantity.clone(),
                coefficient: BasePoly::from_exact_coeffs(vec![huge.clone()]),
            }],
        };
        let multiplier = BasePoly::constant(2);
        let result = CertificateEquation {
            label: "result".to_string(),
            terms: vec![CertificateTerm {
                quantity,
                coefficient: BasePoly::from_exact_coeffs(vec![huge.mul(&ExactInt::from_i64(2))]),
            }],
        };
        let certificate = EliminationCertificate {
            base_bits: 64,
            equations: vec![equation],
            multipliers: vec![multiplier],
            eliminated: Vec::new(),
            result,
            side_conditions: vec![SideCondition::LimbBase { base_bits: 64 }],
        };
        certificate
            .check()
            .expect("the exact coefficient replays through the certificate");
        assert_eq!(
            certificate.result.terms[0]
                .coefficient
                .coefficient(0)
                .to_string(),
            "680564733841876926926749214863536422912",
            "2^129 round-trips exactly"
        );
    }

    // T11.21.5: pending in the proof and checked by the kernel are distinct
    // variants, not a `kernel_checked = false` field on one witness.
    #[test]
    fn a_pending_in_proof_witness_is_distinguishable_from_a_checked_by_kernel_witness() {
        let pending = preamble_witness();
        assert!(!pending.is_kernel_checked());
        assert!(pending.theorem().is_none());
        match pending.discharge() {
            Discharge::PendingInProof(obligation) => {
                assert_eq!(obligation.as_str(), "initialization/preamble")
            }
            other => panic!("expected a pending obligation, got {other:?}"),
        }

        let checked = kernel_witness();
        assert!(checked.is_kernel_checked());
        assert!(matches!(checked.discharge(), Discharge::CheckedByKernel(_)));
        assert_eq!(
            checked
                .theorem()
                .expect("the verdict mints a theorem identity")
                .theorem(),
            "PREAMBLE_ZERO_CONFIRMED"
        );
        assert_ne!(pending.discharge(), checked.discharge());
    }

    // T11.21.5: `Established` takes the opaque witness, which names its
    // discharge; the negative half (a hand-built `Established` is a compile
    // error) is pinned by the `compile_fail` doctest on `InitialCarry`.  The
    // positive half omits `c_0`, exactly like the anchor path.
    #[test]
    fn an_established_carry_names_its_discharge_and_omits_c_0() {
        let witness = preamble_witness();
        assert!(matches!(witness.discharge(), Discharge::PendingInProof(_)));
        let equation = arm_add();
        let rendered = equation
            .sum_with_initial(
                CarryValue::from_term(
                    equation
                        .carry_in
                        .as_ref()
                        .expect("the recurrence reads a carry"),
                ),
                InitialCarry::Established(witness),
                Expr::var("i"),
                &arrays(),
            )
            .render();
        assert!(
            !rendered.contains("c_0"),
            "the discharge omits c_0: {rendered}"
        );
    }

    // T11.21.5: `Unestablished` names no discharge, so the boundary term stays
    // and has to be discharged by the caller.
    #[test]
    fn unestablished_retains_c_0() {
        let equation = arm_add();
        let rendered = equation
            .sum_with_initial(
                CarryValue::from_term(
                    equation
                        .carry_in
                        .as_ref()
                        .expect("the recurrence reads a carry"),
                ),
                InitialCarry::Unestablished,
                Expr::var("i"),
                &arrays(),
            )
            .render();
        assert!(
            rendered.contains("c_0"),
            "an unestablished initial carry must retain c_0: {rendered}"
        );
    }
}
