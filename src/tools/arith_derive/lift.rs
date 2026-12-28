//! The machine-state lifter: carry recurrences, SSA versions, and state effects.
//!
//! A [`CarryTerm`] carries a typed [`CarryOrigin`].  A mathematical carry read
//! directly from a machine flag register ([`CarryOrigin::MachineFlag`]) is a
//! *different quantity* from a carry reconstructed from an `SBB r,r` mask word
//! ([`CarryOrigin::MaterialisedMask`]): for `SBB r,r` the machine borrow `beta`
//! and the reconstructed addition carry `q` satisfy `q = c - beta`.  The
//! materialisation is therefore typed as materialised, never as the live flag
//! ([`CarryTerm::is_materialised`]), and a carry label with no machine-flag
//! backing is [`CarryOrigin::Synthetic`].

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::derive::{self, Form, InstructionSemantics, Step};
use crate::tools::proof_ir::{CarryEncoding, Phase, ProofObligation, ValueRef, Weight};
use crate::tools::verdict::CheckedVerdict;

use super::eliminate::CompositionRefusal;
use super::expr::split_version;
use super::expr::{
    Arrays, Atom, CarryValue, Expr, InvariantTerm, LinearEquation, Monomial, ProductChannels,
    ProductSemantics, ProductTerm, Quantity, RegionWrites, ValueTerm, WideningWrite, WordSlot,
    LIMB_BITS,
};
use super::state_transition::{decode_double_shift_step, DoubleShiftDirection};
use super::sum::{Evidence, InitialisationObligation, ObligationRefusal, SemanticContextId};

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
    /// A memory destination is not an addressable stored limb: it is not a
    /// general `base + index*stride` location (T11.77.21).
    StoredLimbAddress { operand: String },
    /// A memory destination is a limb access, but not one 64-bit word (`qword`,
    /// stride 8), so it cannot join the `2^64` carry recurrence (T11.77.21).
    StoredLimbWidth { operand: String },
    /// A stored-limb read-modify-write cannot exclude aliasing between the
    /// value operand and the address or the old limb (T11.77.21).
    StoredLimbAlias { operand: String },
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
            LiftRefusal::StoredLimbAddress { operand } => write!(
                f,
                "the stored-limb address `{operand}` is not a general base + index*stride location"
            ),
            LiftRefusal::StoredLimbWidth { operand } => write!(
                f,
                "the stored-limb access `{operand}` is not one 64-bit limb (qword, stride 8)"
            ),
            LiftRefusal::StoredLimbAlias { operand } => write!(
                f,
                "the stored-limb read-modify-write `{operand}` has a value or address operand it cannot prove disjoint"
            ),
        }
    }
}

/// The stable identity of the typed proof obligation that establishes the
/// initial carry.  Opaque: a caller cannot forge it from an arbitrary string.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObligationId(pub(crate) String);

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

/// Where a [`CarryTerm`]'s mathematical carry comes from.
///
/// The machine borrow flag and the carry reconstructed from an `SBB r,r` mask
/// word are distinct quantities: for `SBB r,r` the machine borrow `beta` and the
/// reconstructed addition carry `q` satisfy `q = c - beta`.  Recording the
/// origin keeps a materialised carry from being confused with a live flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarryOrigin {
    /// The carry is read directly from the machine flag register named `flag`.
    MachineFlag { flag: String },
    /// The carry is reconstructed from an `SBB r,r` mask word.  `flag` names the
    /// machine flag the mask was materialised from and `encoding` is the
    /// reconstructed encoding; this is a distinct quantity from the live flag.
    MaterialisedMask {
        flag: String,
        encoding: CarryEncoding,
    },
    /// A carry label with no machine-flag backing (a test or ghost label).
    Synthetic,
}

/// The register (and its decoded encoding) that holds the mathematical carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarryTerm {
    /// The register or carry label that holds the mathematical carry.
    pub register: String,
    /// The encoding used in the relations.  For a materialised carry this is the
    /// *reconstructed* encoding (also recorded on
    /// [`CarryOrigin::MaterialisedMask`]); the field is kept for compatibility
    /// with consumers that read it directly.
    pub encoding: CarryEncoding,
    /// Where the carry comes from.  A materialised carry is not a live machine
    /// flag and must not be treated as one.
    pub origin: CarryOrigin,
}

impl CarryTerm {
    /// `true` when the carry is a reconstructed quantity materialised from an
    /// `SBB r,r` mask word, not a live machine flag.  A caller that requires a
    /// live machine flag must reject a materialised carry rather than letting it
    /// silently satisfy the check.
    pub fn is_materialised(&self) -> bool {
        matches!(self.origin, CarryOrigin::MaterialisedMask { .. })
    }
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
            origin: CarryOrigin::MachineFlag { flag: flag.clone() },
        }),
        carry_out: Some(CarryTerm {
            register: flag.clone(),
            encoding,
            origin: CarryOrigin::MachineFlag { flag },
        }),
        word,
    })
}

fn hol_register(op: &str) -> String {
    op.trim().trim_start_matches('%').to_ascii_uppercase()
}

/// The register name used in a versioned identity (`x4`, `r9`, ...).
pub(crate) fn versioned_register(operand: &str) -> String {
    operand.trim().trim_start_matches('%').to_ascii_lowercase()
}

/// Whether the decoded step is a true self-carry materialisation.
///
/// The semantics table marks the whole `SBB`/`SBC` mnemonic as
/// `self_carry_materialisation`, but only the operand-equal form
/// (`SBB r,r` = `0 - 0 - CF = -CF`) is the carry encoding; `SBB r,s` with
/// `r != s` is an ordinary subtraction.  The operand equality is checked here
/// from the decoded operands, exactly as [`mask_materialisation`] does for the
/// single-step lifter.
fn is_carry_materialisation(step: &Step, info: &InstructionSemantics) -> bool {
    if !info.self_carry_materialisation {
        return false;
    }
    let Some(dest) = info.dest.and_then(|index| step.operands.get(index)) else {
        return false;
    };
    let dest = hol_register(dest);
    !info.sources.is_empty()
        && info.sources.iter().all(|&index| {
            step.operands
                .get(index)
                .is_some_and(|op| hol_register(op) == dest)
        })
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

/// A typed x86 `lea` address computation, normalised to a 64-bit modular
/// addition: `destination = base + index*scale + displacement (mod 2^64)`
/// (T11.89.3).
///
/// `lea` reads its address registers and writes the destination register; it
/// reads no carry, writes no flag, and touches no memory.  The operands are the
/// SSA versions reaching the instruction, so the write is an ordinary versioned
/// definition and the reads are the same quantities any other instruction sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressAdd {
    /// The SSA version of the written destination register.
    pub destination: String,
    /// The SSA version of the base register.
    pub base: String,
    /// The SSA version of the scaled index register and its scale.
    pub index: Option<(String, usize)>,
    /// The signed displacement the decoder provides.
    pub displacement: i64,
}

/// The modelled part of one instruction's state change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateEffectKind {
    /// An x86 `lea` address addition.  A typed value definition, not a load: it
    /// carries no carry, flag or memory effect (T11.89.3).
    AddressAdd(AddressAdd),
    /// A certified immediate `shld`/`shrd` double-precision shift.  The
    /// destination is the exact width-marked shift of the old destination and
    /// source; the instruction writes flags as decoded.
    DoubleShift {
        direction: DoubleShiftDirection,
        width: u8,
        count: u8,
        target: String,
        source: String,
        destination: String,
    },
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

/// A decoded load or store of a limb-array element.
///
/// `destination`/`value` is the **SSA version** of the register the load defines
/// or the store writes (e.g. `x11@0`, `x11@2`), so the role can be matched
/// against the composed relation exactly.  `base` and `index` are the decoded
/// address registers (lower case), never a routine or task name.  Both are
/// recorded only for an indexed `lsl #3` limb access; a base-only or write-back
/// access is not a limb-array element and is not recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryRole {
    Load {
        destination: String,
        base: String,
        index: String,
    },
    Store {
        value: String,
        base: String,
        index: String,
    },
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
pub(crate) struct BodyLift {
    pub(crate) equations: Vec<StepEquation>,
    /// Parallel to `equations`: the decoded instruction index of each equation.
    pub(crate) equation_instructions: Vec<usize>,
    pub(crate) widening: Vec<WideningWrite>,
    pub(crate) unsupported: Vec<(String, Vec<String>)>,
    pub(crate) flag: Option<String>,
    pub(crate) effects: Vec<StateEffect>,
    /// The decoded load/store roles, in program order (T11.58.5.4).  Empty when
    /// the body has no indexed limb access.
    pub(crate) memory: Vec<MemoryRole>,
}

pub(crate) enum WideningShape {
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
pub(crate) fn widening_shape(arch: Arch, step: &Step) -> WideningShape {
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

/// `true` when a versioned quantity name denotes a zero contribution: an
/// architectural zero register (`xzr`/`wzr`) or a literal zero immediate.
///
/// The x86 carry chains add a literal zero to the top word (`adc r15, 0x0`);
/// that source contributes nothing to the digit sum, exactly like the ARM
/// `adc x8, xzr, xzr`. Dropping it keeps the typed relation faithful instead of
/// recording a second, zero-valued "contribution" that the accumulator-window
/// operator would have to reject.
pub(crate) fn is_zero_operand(name: &str) -> bool {
    let base = name.split('@').next().unwrap_or(name).trim();
    if matches!(base, "xzr" | "wzr") {
        return true;
    }
    let immediate = base.trim_start_matches('$').trim();
    if immediate == "0" {
        return true;
    }
    immediate
        .strip_prefix("0x")
        .is_some_and(|hex| !hex.is_empty() && hex.bytes().all(|byte| byte == b'0'))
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

/// A deterministic copy-propagation canonicalisation over the decoded register
/// stream (T11.90.10).
///
/// A pure register move (`mov d,s`) makes the destination hold the same value as
/// the source.  While that equivalence lives, a read of `d` resolves to the
/// source's SSA symbol; a write to `d` ends it.  The alias target is always a
/// *fully resolved* symbol, so a chain of copies (`mov a,b; mov c,a`) resolves
/// in one step and there are no cycles; every map is ordered, so the result is
/// deterministic.
///
/// This is the canonicalisation the pattern derivations consult before matching
/// a decoded shape: a copy is transparent to a data dependency (it writes no
/// flag and its value is the source's), so a schedule that interleaves a copy
/// must not be mistaken for a different data flow.  It never changes the
/// decoded instructions themselves; it only names the value a read denotes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyPropagation {
    versions: BTreeMap<String, usize>,
    aliases: BTreeMap<String, CopiedValue>,
}

/// The value a copied register currently holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CopiedValue {
    /// The canonical base register whose value the destination equals.
    register: String,
    /// The canonical SSA symbol of that value.
    symbol: String,
}

impl CopyPropagation {
    /// A fresh pass: every register is at SSA version `0` and no alias exists.
    pub fn new() -> Self {
        Self::default()
    }

    /// The canonical SSA symbol a read of `operand` denotes now.
    ///
    /// An aliased register returns the symbol of the value it was copied from;
    /// an ordinary register returns its current version (`r14@3`, `r14@0`).
    pub fn read(&self, operand: &str) -> String {
        let register = versioned_register(operand);
        match self.aliases.get(&register) {
            Some(copied) => copied.symbol.clone(),
            None => format!(
                "{register}@{}",
                self.versions.get(&register).copied().unwrap_or(0)
            ),
        }
    }

    /// The canonical base register a read of `operand` denotes now.
    pub fn read_register(&self, operand: &str) -> String {
        let register = versioned_register(operand);
        self.aliases
            .get(&register)
            .map(|copied| copied.register.clone())
            .unwrap_or(register)
    }

    /// Record a write to `dest`: a new SSA version, and the alias (if any) is
    /// broken because the destination no longer holds the copied value.
    pub fn write(&mut self, dest: &str) -> String {
        let register = versioned_register(dest);
        let next = self.versions.get(&register).copied().unwrap_or(0) + 1;
        self.versions.insert(register.clone(), next);
        self.aliases.remove(&register);
        format!("{register}@{next}")
    }

    /// Record the pure copy `dest <- source`.
    ///
    /// Returns `true` when both operands are distinct general registers and the
    /// equivalence was recorded.  A move that is not a pure register copy (a
    /// memory operand, a self-move, or an operand that is not a general
    /// register) is refused as an alias: the destination is still treated as a
    /// write, so a later read does not silently resolve through it.
    pub fn copy(&mut self, dest: &str, source: &str) -> bool {
        let dest_register = versioned_register(dest);
        let source_register = versioned_register(source);
        let pure = derive::is_general_register(&dest_register)
            && derive::is_general_register(&source_register)
            && dest_register != source_register;
        if !pure {
            self.write(dest);
            return false;
        }
        // Resolve the source *before* defining the destination, so the alias
        // names the value that was actually read.
        let symbol = self.read(&source_register);
        let register = self.read_register(&source_register);
        let _ = self.write(dest);
        self.aliases
            .insert(dest_register, CopiedValue { register, symbol });
        true
    }

    /// The base register a copy destination currently aliases, if any.
    pub fn aliased_register(&self, dest: &str) -> Option<&str> {
        let register = versioned_register(dest);
        self.aliases
            .get(&register)
            .map(|copied| copied.register.as_str())
    }
}

/// Canonicalise the reads of a decoded body through [`CopyPropagation`].
///
/// The returned stream has the same length and instruction order as `body`; a
/// pure copy is still present (the caller may skip it when matching a data
/// dependency), but every plain-register *read* operand is replaced by the
/// canonical register it aliases at that point.  The explicit destination of a
/// write is left verbatim: rewriting it would move the write to a different
/// physical register, and a write is exactly what ends an alias.  Memory
/// operands and immediates are untouched, so the pass only rewrites the
/// register data flow it can prove.
pub fn copy_propagate_steps(arch: Arch, body: &[Step]) -> Vec<Step> {
    let mut state = CopyPropagation::new();
    let mut out = Vec::with_capacity(body.len());
    for step in body {
        let effects = derive::instruction_effects(step, arch.as_str()).ok();
        let written: BTreeSet<String> = effects
            .as_ref()
            .map(|effects| {
                effects
                    .registers
                    .iter()
                    .map(|register| versioned_register(register))
                    .collect()
            })
            .unwrap_or_default();
        // Intel operands are destination-first; AT&T is destination-last.
        let att = step.operands.iter().any(|operand| {
            let operand = operand.trim_start();
            operand.starts_with('%') || operand.starts_with('$') || operand.starts_with('(')
        });
        let destination_index = if att {
            step.operands.len().checked_sub(1)
        } else {
            Some(0)
        };
        let mut rewritten = step.clone();
        for (index, operand) in step.operands.iter().enumerate() {
            let register = versioned_register(operand);
            if !derive::is_general_register(&register) {
                continue;
            }
            let is_explicit_destination =
                Some(index) == destination_index && written.contains(&register);
            if is_explicit_destination {
                continue;
            }
            rewritten.operands[index] = state.read_register(operand);
        }
        // A pure two-operand register move records the copy equivalence.  Every
        // other write ends the destination's alias.
        let pure_move = step.mnemonic.eq_ignore_ascii_case("mov")
            && step.operands.len() == 2
            && destination_index.is_some();
        if pure_move {
            let dest_index = destination_index.expect("checked above");
            let source_index = 1 - dest_index;
            state.copy(
                &rewritten.operands[dest_index],
                &rewritten.operands[source_index],
            );
        } else {
            for register in &written {
                let _ = state.write(register);
            }
        }
        out.push(rewritten);
    }
    out
}

/// A decoded indexed limb address: a general base plus a general index scaled by
/// a byte stride.  This is the typed key of the stored-limb channel; it is
/// derived from the operand structure, never from a routine name or a fixed
/// register (T11.77.21).
#[derive(Debug, Clone, PartialEq, Eq)]
struct StoredLimbAddress {
    base: String,
    index: String,
    stride: usize,
}

impl StoredLimbAddress {
    /// The channel key at the current SSA versions of the address registers.
    /// Two accesses to the same location in the same phase share the key; a
    /// changed base or index register is a different location.
    fn key(&self, versions: &BTreeMap<String, usize>) -> String {
        let base = versioned_read(versions, &self.base);
        let index = versioned_read(versions, &self.index);
        format!("mem[{base}+{index}*{}]", self.stride)
    }
}

/// Parse a memory destination as a stored-limb address.
///
/// The access must be exactly `base + index*stride` with no displacement, the
/// base and index general registers (distinct), and one 64-bit limb (a `qword`
/// access and an 8-byte stride).  A non-`qword` size prefix or a wrong stride is
/// a width mismatch; anything that is not a general indexed location is an
/// address refusal.  The size prefix is optional so a hand-built step that names
/// only `[base+index*stride]` is accepted.
fn stored_limb_address(operand: &str) -> Result<StoredLimbAddress, LiftRefusal> {
    let text = operand.trim().to_ascii_lowercase();
    let has_ptr = text.split_whitespace().any(|token| token == "ptr");
    let is_qword = text.starts_with("qword ptr");
    if has_ptr && !is_qword {
        return Err(LiftRefusal::StoredLimbWidth {
            operand: operand.trim().to_string(),
        });
    }
    let parsed = if is_qword {
        super::eliminate::parse_x86_memory_full(&text)
    } else {
        super::eliminate::parse_x86_lea_full(&text)
    };
    let Some((base, index, displacement)) = parsed else {
        return Err(LiftRefusal::StoredLimbAddress {
            operand: operand.trim().to_string(),
        });
    };
    let Some((index, stride)) = index else {
        return Err(LiftRefusal::StoredLimbAddress {
            operand: operand.trim().to_string(),
        });
    };
    if displacement != 0
        || !derive::is_general_register(&base)
        || !derive::is_general_register(&index)
        || base == index
    {
        return Err(LiftRefusal::StoredLimbAddress {
            operand: operand.trim().to_string(),
        });
    }
    if stride != (LIMB_BITS / 8) as usize {
        return Err(LiftRefusal::StoredLimbWidth {
            operand: operand.trim().to_string(),
        });
    }
    Ok(StoredLimbAddress {
        base: versioned_register(&base),
        index: versioned_register(&index),
        stride,
    })
}

/// A verified stored-limb store/load correspondence in a straight-line body.
///
/// A plain store `mov [addr], r` writes the cell that a memory-source carry add
/// `adc r', [addr]` read earlier in the same body.  Neither access is a
/// read-modify-write, so the typed lift keeps the read as the raw operand
/// quantity and the store as the register's final SSA value; the cell therefore
/// has no versioned `mem@0`/`mem@1` pair and the summation's `split_front`
/// cannot telescope it.  This function *verifies* that the two operands name the
/// same decoded cell — same base, index and stride, and no write to either
/// address register between the read and the write — and relabels exactly those
/// two quantities to `mem[...]@0` (the loaded word) and `mem[...]@1` (the stored
/// word).  The returned relation then has the consecutive-version front that
/// [`crate::tools::arith_derive::sum_over_bound`] requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLimbFront {
    /// The canonical cell, `mem[base+index*stride]`.
    pub location: String,
    /// The relation quantity naming the loaded (old) word.
    pub loaded: String,
    /// The relation quantity naming the stored (new) word.
    pub stored: String,
    /// The relation with `loaded -> location@0` and `stored -> location@1`.
    pub relation: LinearEquation,
}

/// Why a body does not expose a verified stored-limb front.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredLimbFrontRefusal {
    /// No `mov [addr], r` store with a typed indexed address.
    NoStore,
    /// No memory-source add/sub whose address matches the store.
    NoMatchingLoad { store: String },
    /// A register named by the address is written between the read and the
    /// store, so the two operand spellings are not the same cell.
    AddressMoved { register: String },
    /// The store's source is one of the address registers (aliasing).
    StoreSourceNotRegister { operand: String },
    /// The composed relation does not carry the loaded operand as a quantity.
    LoadAbsent { operand: String },
    /// The composed relation does not carry the stored value as a quantity.
    StoredAbsent { register: String },
    /// The relabelled pair does not carry opposite, non-zero coefficients, so no
    /// front telescopes.
    NotOpposite { location: String },
}

/// A mnemonic that writes its first operand (Intel operand order).
fn writes_first_operand(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "mov"
            | "movq"
            | "movl"
            | "movb"
            | "movw"
            | "movabs"
            | "lea"
            | "add"
            | "addq"
            | "sub"
            | "subq"
            | "adc"
            | "adcq"
            | "sbb"
            | "sbbq"
            | "and"
            | "andq"
            | "or"
            | "orq"
            | "xor"
            | "xorq"
            | "inc"
            | "incq"
            | "dec"
            | "decq"
            | "shl"
            | "shr"
            | "sar"
            | "sal"
            | "shld"
            | "shrd"
            | "rol"
            | "ror"
            | "neg"
            | "not"
            | "imul"
            | "movzx"
            | "movsx"
            | "movsxd"
    )
}

/// Verify and expose a stored-limb store/load correspondence (T11.89.22
/// follow-up).  The body must contain a plain `mov [addr], r` store and an
/// earlier `adc/adcx/add/sbb/sbc/sub r', [addr]` that reads the same decoded
/// cell.  Nothing is keyed to a register, routine or step index.
pub fn expose_stored_limb_front(
    body: &[Step],
    arch: Arch,
    relation: &LinearEquation,
) -> Result<StoredLimbFront, StoredLimbFrontRefusal> {
    // Only the x86 decoder emits the `qword ptr [base+index*stride]` operand
    // grammar this correspondence needs.
    if arch != Arch::X86 {
        return Err(StoredLimbFrontRefusal::NoStore);
    }
    let mut store: Option<(usize, StoredLimbAddress, String)> = None;
    for (index, step) in body.iter().enumerate() {
        let mnemonic = step.mnemonic.to_ascii_lowercase();
        if !matches!(mnemonic.as_str(), "mov" | "movq") || step.operands.len() != 2 {
            continue;
        }
        let Ok(address) = stored_limb_address(&step.operands[0]) else {
            continue;
        };
        let source = step.operands[1].trim();
        if !derive::is_general_register(source) {
            // An immediate or memory-source store does not define a limb from a
            // carried register; skip it and keep looking.
            continue;
        }
        let source_token = versioned_register(source);
        if source_token == address.base || source_token == address.index {
            return Err(StoredLimbFrontRefusal::StoreSourceNotRegister {
                operand: step.operands[0].trim().to_string(),
            });
        }
        store = Some((index, address, source_token));
        break;
    }
    let Some((store_index, address, stored_register)) = store else {
        return Err(StoredLimbFrontRefusal::NoStore);
    };
    let location = format!("mem[{}+{}*{}]", address.base, address.index, address.stride);
    let mut load: Option<(usize, String)> = None;
    for (index, step) in body.iter().enumerate() {
        if index >= store_index {
            break;
        }
        let mnemonic = step.mnemonic.to_ascii_lowercase();
        if !matches!(
            mnemonic.as_str(),
            "adc" | "adcq" | "adcx" | "adox" | "add" | "addq" | "sbb" | "sbc" | "sub" | "subq"
        ) || step.operands.len() != 2
        {
            continue;
        }
        // Intel operand order: the memory source is the second operand.
        let Ok(source_address) = stored_limb_address(&step.operands[1]) else {
            continue;
        };
        if source_address != address {
            continue;
        }
        // A memory destination is the existing read-modify-write channel, not
        // this plain-store correspondence.
        if !derive::is_general_register(&step.operands[0]) {
            continue;
        }
        load = Some((
            index,
            step.operands[1]
                .trim()
                .trim_start_matches('%')
                .to_ascii_lowercase(),
        ));
        break;
    }
    let Some((load_index, loaded)) = load else {
        return Err(StoredLimbFrontRefusal::NoMatchingLoad { store: location });
    };
    // The two operand spellings name the same cell only if neither address
    // register is written between the read and the write.
    for step in &body[load_index + 1..store_index] {
        let Some(destination) = step.operands.first() else {
            continue;
        };
        let token = versioned_register(destination);
        if (token == address.base || token == address.index)
            && writes_first_operand(&step.mnemonic.to_ascii_lowercase())
        {
            return Err(StoredLimbFrontRefusal::AddressMoved { register: token });
        }
    }
    // The loaded word and the stored value must both occur in the relation.
    let loaded_quantity = Quantity::value(loaded.clone());
    if !relation
        .quantity_terms()
        .any(|(quantity, _)| *quantity == loaded_quantity)
    {
        return Err(StoredLimbFrontRefusal::LoadAbsent { operand: loaded });
    }
    let mut stored: Option<(usize, String)> = None;
    for (quantity, _) in relation.quantity_terms() {
        if let Quantity::Value(ValueTerm::Name(name)) = quantity {
            if let Some((base, version)) = split_version(name) {
                if base.eq_ignore_ascii_case(&stored_register)
                    && stored
                        .as_ref()
                        .map(|(seen, _)| version > *seen)
                        .unwrap_or(true)
                {
                    stored = Some((version, name.clone()));
                }
            }
        }
    }
    let Some((_, stored)) = stored else {
        return Err(StoredLimbFrontRefusal::StoredAbsent {
            register: stored_register,
        });
    };
    let before_name = format!("{location}@0");
    let after_name = format!("{location}@1");
    let stored_quantity = Quantity::value(stored.clone());
    let before_quantity = Quantity::value(before_name);
    let after_quantity = Quantity::value(after_name);
    let mut rewritten = LinearEquation::zero();
    for (monomial, coefficient) in relation.terms() {
        let factors: Vec<Quantity> = monomial
            .factors()
            .iter()
            .map(|factor| {
                if *factor == loaded_quantity {
                    before_quantity.clone()
                } else if *factor == stored_quantity {
                    after_quantity.clone()
                } else {
                    factor.clone()
                }
            })
            .collect();
        rewritten.add_monomial(Monomial::from_factors(factors), coefficient.clone());
    }
    let before = rewritten.coefficient(&before_quantity);
    let after = rewritten.coefficient(&after_quantity);
    match (before, after) {
        (Some(before), Some(after))
            if !before.is_zero() && !after.is_zero() && before.add(after).is_zero() => {}
        _ => return Err(StoredLimbFrontRefusal::NotOpposite { location }),
    }
    Ok(StoredLimbFront {
        location,
        loaded,
        stored,
        relation: rewritten,
    })
}

/// A decoded x86 `lea` address expression, normalised to a 64-bit modular
/// addition.  The fields are the decoder's `base + index*scale + displacement`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct LeaAddress {
    base: String,
    index: Option<(String, usize)>,
    displacement: i64,
}

/// Parse a `lea` address operand into `base + index*scale + displacement`
/// (T11.89.3).
///
/// The common forms — one bare base register, an optional `register*scale` and a
/// numeric displacement — are exactly what [`super::eliminate::parse_x86_lea_full`]
/// returns.  That decoder requires the index to be written `register*scale`, so
/// the one remaining substitution form, two bare registers written `[base+index]`,
/// is recovered here from the same additive term grammar.  Anything else (a
/// RIP-relative or segment-qualified operand, a comma, an ARM `lsl`, a third
/// register, or a scale outside the decoded `{1,2,4,8}`) is refused so the
/// caller keeps the conservative classification rather than guessing.
fn lea_address_operand(operand: &str) -> Option<LeaAddress> {
    let lower = operand.trim().to_ascii_lowercase();
    if let Some((base, index, displacement)) = super::eliminate::parse_x86_lea_full(&lower) {
        let index = match index {
            Some((index, scale)) if matches!(scale, 1 | 2 | 4 | 8) => Some((index, scale)),
            Some(_) => return None,
            None => None,
        };
        return Some(LeaAddress {
            base,
            index,
            displacement,
        });
    }
    let body = lower.strip_prefix("qword ptr").unwrap_or(&lower).trim();
    let inner = body.strip_prefix('[')?.strip_suffix(']')?;
    if inner.contains(',') || inner.contains("lsl") {
        return None;
    }
    let mut base: Option<String> = None;
    let mut index: Option<(String, usize)> = None;
    let mut displacement: i64 = 0;
    for (sign, term) in super::eliminate::split_x86_terms(inner)? {
        if let Some((left, right)) = term.split_once('*') {
            if left.contains('*') || right.contains('*') || sign < 0 || index.is_some() {
                return None;
            }
            let (register, scale_text) = if derive::is_general_register(left)
                && super::eliminate::x86_immediate(right).is_some()
            {
                (left, right)
            } else if derive::is_general_register(right)
                && super::eliminate::x86_immediate(left).is_some()
            {
                (right, left)
            } else {
                return None;
            };
            let scale = super::eliminate::x86_immediate(scale_text)?;
            if !matches!(scale, 1 | 2 | 4 | 8) {
                return None;
            }
            index = Some((register.to_string(), scale));
        } else if derive::is_general_register(&term) {
            if sign < 0 {
                return None;
            }
            if base.is_none() {
                base = Some(term);
            } else if index.is_none() {
                index = Some((term, 1));
            } else {
                return None;
            }
        } else {
            let value = super::eliminate::x86_immediate(&term)? as i64;
            displacement += sign as i64 * value;
        }
    }
    Some(LeaAddress {
        base: base?,
        index,
        displacement,
    })
}

/// The reaching stored-limb symbol at the current phase, and the new symbol a
/// store defines.  Phases are per-location SSA versions, the memory counterpart
/// of the register versions, so the old and new values of an `adc [addr],r` are
/// distinct quantities.
fn stored_limb_read(phases: &BTreeMap<String, usize>, key: &str) -> String {
    let phase = phases.get(key).copied().unwrap_or(0);
    format!("{key}@{phase}")
}

fn stored_limb_write(phases: &mut BTreeMap<String, usize>, key: &str) -> String {
    let next = phases.get(key).copied().unwrap_or(0) + 1;
    phases.insert(key.to_string(), next);
    format!("{key}@{next}")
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
pub(crate) fn base_register(name: &str) -> &str {
    name.split('@').next().unwrap_or(name)
}

/// Record that `name` has appeared in the body, so an unmodelled write to it
/// is recognised as overwriting a live value.
pub(crate) fn mention(mentioned: &mut BTreeSet<String>, name: &str) {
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
                    | "shld"
                    | "shrd"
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

/// Parse an indexed limb operand `[base, index, lsl #3]` into `(base, index)`.
///
/// A base-only access, a post/pre-index write-back (`[x], #8`), or any other
/// shift is not a limb-array element and returns `None`.
fn indexed_limb_operand(text: &str) -> Option<(String, String)> {
    let inner = text.trim().strip_prefix('[')?.strip_suffix(']')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.len() < 3 {
        return None;
    }
    let shift: String = parts[2].chars().filter(|c| !c.is_whitespace()).collect();
    if shift != "lsl#3" {
        return None;
    }
    let base = versioned_register(parts[0]);
    let index = versioned_register(parts[1]);
    if !derive::is_general_register(&base) || !derive::is_general_register(&index) {
        return None;
    }
    Some((base, index))
}

/// The memory role of an indexed limb load/store, if the instruction is one.
///
/// The destination/value is recorded at its SSA version so it can be matched
/// against the composed relation exactly.  Only the structural shape is used:
/// the mnemonic, the first operand and the `[base, index, lsl #3]` address.
fn memory_role_of(
    arch: Arch,
    step: &Step,
    versions: &BTreeMap<String, usize>,
    action: &OperandAction,
) -> Option<MemoryRole> {
    if arch != Arch::Arm {
        return None;
    }
    match action.class {
        OperandClass::Load if step.mnemonic == "ldr" => {
            let destination = step.operands.first()?;
            let (base, index) = indexed_limb_operand(step.operands.get(1)?)?;
            let register = versioned_register(destination);
            if !derive::is_general_register(&register) {
                return None;
            }
            let version = versions.get(&register).copied().unwrap_or(0);
            Some(MemoryRole::Load {
                destination: format!("{register}@{version}"),
                base,
                index,
            })
        }
        OperandClass::Store if step.mnemonic == "str" => {
            let value = step.operands.first()?;
            let (base, index) = indexed_limb_operand(step.operands.get(1)?)?;
            if !derive::is_general_register(value) {
                return None;
            }
            Some(MemoryRole::Store {
                value: versioned_read(versions, value),
                base,
                index,
            })
        }
        _ => None,
    }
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
pub(crate) fn lift_body_events(arch: Arch, body: &[Step]) -> Result<BodyLift, LiftRefusal> {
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
        // A self-carry materialisation (`SBB r,r` / `SBC r,r`) computes
        // `r - r - CF = -CF`: it encodes the borrow flag as a mask word, it is
        // not a digit-sum recurrence (see `derive::x86_semantics` and
        // `mask_materialisation`).  It must not be counted as a conflicting
        // add/sub form here, exactly as `lift_step` excludes it from the
        // recurrence writers; otherwise a body that materialises the carry
        // between two genuine digit adds is refused as ambiguous.  The
        // materialisation is still recorded as a typed `FlagWrite` effect
        // below, so a later read of the mask version is a distinct SSA value.
        if is_carry_materialisation(step, &info) {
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

    // Carry-flag liveness over the body (generic, decoded from the semantics).
    // An arithmetic instruction that writes the carry flag is *carry-live* when
    // a later carry-reading instruction consumes that flag before any intervening
    // write clobbers it.  This decides whether a non-carry, product-free
    // `adds`/`subs` is a digit add in an accumulator chain (its carry is
    // threaded into a following `adc`) or loop-control arithmetic that must be
    // kept out of the chain.  A `cmp`/`cmn` and an unmodelled flag writer clobber
    // the flag; a widening multiply writes no carry and is not a clobber (it is
    // accounted for by its own channel).
    let writes_carry_flag: Vec<bool> = body
        .iter()
        .map(|step| {
            if !matches!(widening_shape(arch, step), WideningShape::NotWidening) {
                return false;
            }
            let info = semantic(step);
            if info.form.is_some() {
                info.writes_carry
            } else {
                classify_unmodelled(arch, step).writes_flags
            }
        })
        .collect();
    let reads_carry_flag: Vec<bool> = body.iter().map(|step| semantic(step).reads_carry).collect();
    let mut carry_live = vec![false; body.len()];
    for i in 0..body.len() {
        if !writes_carry_flag[i] {
            continue;
        }
        for j in (i + 1)..body.len() {
            if reads_carry_flag[j] {
                carry_live[i] = true;
                break;
            }
            if writes_carry_flag[j] {
                break;
            }
        }
    }

    let flag = derive::carried_flag_register(arch.as_str(), body);
    let mut register_version: BTreeMap<String, usize> = BTreeMap::new();
    // Per-stored-location SSA phase, keyed by the typed limb address.  This is
    // the memory counterpart of `register_version`: a read sees the reaching
    // phase, a write defines the next one (T11.77.21).
    let mut stored_limb_versions: BTreeMap<String, usize> = BTreeMap::new();
    let mut carry_writes: usize = 0;
    let mut product_words: BTreeSet<String> = BTreeSet::new();
    // The reaching definition of each self-carry materialisation, keyed by the
    // mask register's SSA version (`rbx@1`) and carrying the carry label it
    // encodes (`c1`).  A later arithmetic step that reads the mask as a source
    // can then fold `-c` into its own equation instead of treating the mask as
    // an unconstrained word (T11.77.18).
    let mut materialised: BTreeMap<String, CarryTerm> = BTreeMap::new();
    // The positive carry word produced by negating a materialised mask
    // (`sbb r,r; neg r` makes r hold the 0/1 carry instead of its two's
    // complement).  Keyed by the SSA version of r.
    let mut positive_carries: BTreeMap<String, CarryTerm> = BTreeMap::new();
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
    let mut memory: Vec<MemoryRole> = Vec::new();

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

        // T11.89.3: an x86 `lea` is a 64-bit modular addition of its address
        // expression, not a load.  It reads the base/index registers, writes the
        // destination (versioned like any other write), and touches neither the
        // carry nor any flag or memory.  A shape the address decoder cannot
        // represent falls through to the conservative classification below.
        if arch == Arch::X86 && step.mnemonic == "lea" {
            if let Some(address) = step.operands.get(1).and_then(|op| lea_address_operand(op)) {
                let destination_is_register = step
                    .operands
                    .first()
                    .is_some_and(|dest| derive::is_general_register(dest.trim()));
                if destination_is_register {
                    let dest_operand = step.operands.first().expect("checked above");
                    let base_read = versioned_read(&register_version, &address.base);
                    let index_read = address
                        .index
                        .as_ref()
                        .map(|(index, scale)| (versioned_read(&register_version, index), *scale));
                    mention(&mut mentioned, &base_read);
                    if let Some((index, _)) = &index_read {
                        mention(&mut mentioned, index);
                    }
                    let written = versioned_write(&mut register_version, dest_operand);
                    mention(&mut mentioned, &written);
                    effects.push(StateEffect {
                        instruction,
                        kind: StateEffectKind::AddressAdd(AddressAdd {
                            destination: written,
                            base: base_read,
                            index: index_read,
                            displacement: address.displacement,
                        }),
                        invalidation: None,
                    });
                    continue;
                }
            }
        }

        if arch == Arch::X86 {
            match decode_double_shift_step(step) {
                Ok(Some(shift)) => {
                    let dest_operand = step
                        .operands
                        .first()
                        .cloned()
                        .ok_or(LiftRefusal::UnsupportedShape)?;
                    let source_operand = step
                        .operands
                        .get(1)
                        .cloned()
                        .ok_or(LiftRefusal::UnsupportedShape)?;
                    let target = source_symbol(&register_version, &dest_operand);
                    let source = source_symbol(&register_version, &source_operand);
                    mention(&mut mentioned, &target);
                    mention(&mut mentioned, &source);
                    let written = versioned_write(&mut register_version, &dest_operand);
                    mention(&mut mentioned, &written);
                    flags_mentioned = true;
                    effects.push(StateEffect {
                        instruction,
                        kind: StateEffectKind::DoubleShift {
                            direction: shift.direction,
                            width: shift.width,
                            count: shift.count,
                            target,
                            source,
                            destination: written,
                        },
                        invalidation: None,
                    });
                    continue;
                }
                Ok(None) => {}
                Err(_) => return Err(LiftRefusal::UnsupportedShape),
            }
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
            // Record the indexed limb access, if any.  A load defines its
            // destination at the post-write SSA version; a store reads its value
            // at the current version.  The parser is structural (`[b,i,lsl #3]`).
            if let Some(role) = memory_role_of(arch, step, &register_version, &action) {
                memory.push(role);
            }
            effects.push(StateEffect {
                instruction,
                kind,
                invalidation,
            });
            continue;
        }
        if is_carry_materialisation(step, &info) {
            if let Some(dest) = info.dest.and_then(|idx| step.operands.get(idx)) {
                let written = versioned_write(&mut register_version, dest);
                // The mask holds `-c` where `c` is the carry reaching this step.
                // Carry labels are `c0` (entry), then `c1`, ... after each
                // modelled carry write, so the reaching label is `c{carry_writes}`.
                // This is the reconstructed mathematical carry, not the live flag:
                // `SBB r,r` materialises it from CF and the addition carry `q`
                // relates to the machine borrow by `q = c - beta`.  Type it as
                // materialised so no consumer mistakes it for the machine flag.
                let mask_flag = flag.as_deref().unwrap_or("CF").to_string();
                let mask_encoding = derive::carry_encoding(arch.as_str(), false, &mask_flag, None);
                materialised.insert(
                    written,
                    CarryTerm {
                        register: format!("c{carry_writes}"),
                        encoding: mask_encoding,
                        origin: CarryOrigin::MaterialisedMask {
                            flag: mask_flag,
                            encoding: mask_encoding,
                        },
                    },
                );
                mention(&mut mentioned, &versioned_register(dest));
            }
            flags_mentioned = true;
            effects.push(StateEffect {
                instruction,
                kind: StateEffectKind::FlagWrite,
                invalidation: None,
            });
            continue;
        }
        // T11.112.5: `neg r` of a self-carry mask (`sbb r,r` produced `-c`)
        // yields the positive 0/1 carry word.  The next arithmetic step consumes
        // that versioned word as the digit's carry input.  A live machine CF
        // would differ from the original borrow, so refuse rather than guess.
        if arch == Arch::X86 && step.mnemonic == "neg" && step.operands.len() == 1 {
            let source = source_symbol(&register_version, &step.operands[0]);
            if let Some(carry) = materialised.get(&source).cloned() {
                if carry.is_materialised()
                    && !carry_live[instruction]
                    && writes_carry_flag[instruction]
                {
                    let written = versioned_write(&mut register_version, &step.operands[0]);
                    mention(&mut mentioned, &source);
                    mention(&mut mentioned, &written);
                    positive_carries.insert(written, carry);
                    flags_mentioned = true;
                    effects.push(StateEffect {
                        instruction,
                        kind: StateEffectKind::Arithmetic { equation: None },
                        invalidation: None,
                    });
                    continue;
                }
                return Err(LiftRefusal::UnsupportedShape);
            }
        }

        let Some(dest) = info.dest else {
            // A flag-only arithmetic form: `cmp`/`cmn` (and the `ccmp`/`ccmn`
            // conditionals).  It reads its sources and writes the carry flag but
            // produces no value, so it is a chain boundary, not a digit sum.  Its
            // write is recorded so a carry that is actually live across it is a
            // typed refusal rather than a silently joined chain; a dead carry is
            // not disturbed (the invalidation is checked for liveness in
            // `invalidated_across_equations`).
            for &idx in info.sources {
                if let Some(operand) = step.operands.get(idx) {
                    let read = source_symbol(&register_version, operand);
                    mention(&mut mentioned, &read);
                }
            }
            let invalidation = flags_mentioned.then(|| Invalidation {
                flags: true,
                ..Invalidation::default()
            });
            flags_mentioned = true;
            effects.push(StateEffect {
                instruction,
                kind: StateEffectKind::FlagWrite,
                invalidation,
            });
            continue;
        };

        let (left_ix, right_ix) = match info.sources {
            [left, right] => (*left, *right),
            _ => return Err(LiftRefusal::UnsupportedShape),
        };
        let dest_operand = step
            .operands
            .get(dest)
            .cloned()
            .ok_or(LiftRefusal::UnsupportedShape)?;
        let destination_is_register = derive::is_general_register(&dest_operand);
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
        // A memory destination is a stored limb (T11.77.21): the same typed
        // address names the old value (the read side) and the new value (the
        // write side), distinguished by the location's SSA phase.  A register
        // destination keeps the existing register-version channel.
        let (left, right, stored_key) = if destination_is_register {
            let left = source_symbol(&register_version, &left_operand);
            let right = source_symbol(&register_version, &right_operand);
            (left, right, None)
        } else {
            let address = stored_limb_address(&dest_operand)?;
            // The read-modify-write reads the destination location as its first
            // source.  A different source address would be a memory-to-memory
            // operation this channel does not model, so refuse it by name.
            let read_address = stored_limb_address(&left_operand)?;
            if read_address != address {
                return Err(LiftRefusal::StoredLimbAddress {
                    operand: dest_operand.trim().to_string(),
                });
            }
            if right_operand.contains('[') {
                return Err(LiftRefusal::StoredLimbAlias {
                    operand: dest_operand.trim().to_string(),
                });
            }
            if derive::is_general_register(&right_operand) {
                let value = versioned_register(&right_operand);
                if value == address.base || value == address.index {
                    return Err(LiftRefusal::StoredLimbAlias {
                        operand: dest_operand.trim().to_string(),
                    });
                }
            }
            let key = address.key(&register_version);
            let left = stored_limb_read(&stored_limb_versions, &key);
            let right = source_symbol(&register_version, &right_operand);
            (left, right, Some(key))
        };
        let left_is_zero = is_zero_operand(&left);
        let right_is_zero = is_zero_operand(&right);
        let consumes_product = (!left_is_zero && product_words.contains(&left))
            || (!right_is_zero && product_words.contains(&right));
        // T11.77.18: a source that is the reaching definition of a self-carry
        // materialisation (`SBB r,r`) carries the word `-c` (the all-ones
        // mask), not an unconstrained value.  Fold the encoded carry into the
        // consuming equation instead of leaving the mask word free: `d - (-c)`
        // is the add of `c`, and `d + (-c)` is the subtract of `c`, represented
        // by putting the materialised carry in the equation's carry-input slot.
        let mask_left = materialised.get(&left).cloned();
        let mask_right = materialised.get(&right).cloned();
        if mask_left.is_some() && mask_right.is_some() {
            return Err(LiftRefusal::UnsupportedShape);
        }
        let positive_left = positive_carries.get(&left).cloned();
        let positive_right = positive_carries.get(&right).cloned();
        if positive_left.is_some() && positive_right.is_some() {
            return Err(LiftRefusal::UnsupportedShape);
        }
        if (mask_left.is_some() || mask_right.is_some())
            && (positive_left.is_some() || positive_right.is_some())
        {
            return Err(LiftRefusal::UnsupportedShape);
        }
        let mask = mask_left.clone().or_else(|| mask_right.clone());
        let positive = positive_left.clone().or_else(|| positive_right.clone());
        let consumes_materialisation = mask.is_some() || positive.is_some();
        let reads_carry = info.reads_carry;
        let writes_carry = info.writes_carry;
        let carry_in_index = carry_writes;
        if writes_carry {
            carry_writes += 1;
        }
        let carry_out_index = carry_writes;
        mention(&mut mentioned, &right);
        let written = match stored_key {
            Some(key) => stored_limb_write(&mut stored_limb_versions, &key),
            None => {
                mention(&mut mentioned, &left);
                versioned_write(&mut register_version, &dest_operand)
            }
        };
        if destination_is_register {
            mention(&mut mentioned, &written);
        }
        if reads_carry || writes_carry {
            flags_mentioned = true;
        }

        if !reads_carry
            && !consumes_product
            && !consumes_materialisation
            && !carry_live[instruction]
        {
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
        // A carry label names the mathematical value of the machine flag: it is
        // a direct flag read when the body threads a carried flag register, and
        // plain synthetic when no flag backs the label.
        let carry_origin = match flag.as_deref() {
            Some(flag) => CarryOrigin::MachineFlag {
                flag: flag.to_string(),
            },
            None => CarryOrigin::Synthetic,
        };
        let carry_in = if reads_carry {
            Some(CarryTerm {
                register: format!("c{carry_in_index}"),
                encoding,
                origin: carry_origin.clone(),
            })
        } else {
            None
        };
        let carry_out = if writes_carry {
            Some(CarryTerm {
                register: format!("c{carry_out_index}"),
                encoding,
                origin: carry_origin,
            })
        } else {
            None
        };
        // The mask rewrite is exact only when this step's own machine flag is
        // dead: the CF after `SUB d, mask` is the *complement* of the rewritten
        // add's carry, so a live CF would need the inverted encoding.  Refuse
        // rather than guess.
        let (form, left, right, carry_in, carry_out) = match (mask, positive) {
            (Some(mask_carry), None) => {
                // The fold only applies to a term that really is the reconstructed
                // mask carry.  A live machine flag must not silently satisfy this
                // materialisation path; it must carry the materialised origin.
                if !mask_carry.is_materialised() || reads_carry || carry_live[instruction] {
                    return Err(LiftRefusal::UnsupportedShape);
                }
                let other = if mask_left.is_some() { right } else { left };
                let rewritten = match (info.form, mask_left.is_some()) {
                    // d - (-c) = d + c
                    (Some(Form::Sub), false) => Form::Add,
                    // d + (-c) = d - c  (addition commutes)
                    (Some(Form::Add), _) => Form::Sub,
                    _ => return Err(LiftRefusal::UnsupportedShape),
                };
                flags_mentioned = true;
                (
                    rewritten,
                    other,
                    "0".to_string(),
                    Some(CarryTerm {
                        register: mask_carry.register,
                        encoding: mask_carry.encoding,
                        origin: mask_carry.origin,
                    }),
                    carry_out,
                )
            }
            (None, Some(positive_carry)) => {
                // `neg r` of the mask materialised the positive carry c, and
                // `add d, r` computes d + c.  Only the addition form is exact;
                // a live machine flag on the add would be a different encoding.
                if !positive_carry.is_materialised()
                    || info.form != Some(Form::Add)
                    || reads_carry
                    || carry_live[instruction]
                {
                    return Err(LiftRefusal::UnsupportedShape);
                }
                let other = if positive_left.is_some() { right } else { left };
                flags_mentioned = true;
                (
                    Form::Add,
                    other,
                    "0".to_string(),
                    Some(CarryTerm {
                        register: positive_carry.register,
                        encoding: positive_carry.encoding,
                        origin: positive_carry.origin,
                    }),
                    carry_out,
                )
            }
            (None, None) => (
                info.form.expect("checked above"),
                left,
                right,
                carry_in,
                carry_out,
            ),
            _ => return Err(LiftRefusal::UnsupportedShape),
        };
        let equation = equations.len();
        equations.push(StepEquation {
            arch,
            form,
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
        memory,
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
pub(crate) fn pair_widening_writes(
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
    // The mask word holds `-c`; the mathematical borrow it reconstructs is a
    // distinct quantity from the live machine flag, so type it as materialised.
    let encoding = derive::carry_encoding(arch.as_str(), true, &register, Some(&info));
    let flag =
        derive::carried_flag_register(arch.as_str(), body).unwrap_or_else(|| "CF".to_string());
    Some((
        index,
        CarryTerm {
            register: register.clone(),
            encoding,
            origin: CarryOrigin::MaterialisedMask { flag, encoding },
        },
    ))
}

impl CarryValue {
    /// The mathematical carry of a decoded flag register.
    ///
    /// A materialised carry (`SBB r,r` mask) is reconstructed, not read from a
    /// live flag, so its encoding is taken from the typed origin.  Both encodings
    /// coincide today, so the rendered relation is unchanged; the distinction is
    /// carried by [`CarryOrigin`] for a caller that must require a live flag.
    pub fn from_term(term: &CarryTerm) -> CarryValue {
        let encoding = if term.is_materialised() {
            match &term.origin {
                CarryOrigin::MaterialisedMask { encoding, .. } => *encoding,
                _ => term.encoding,
            }
        } else {
            term.encoding
        };
        CarryValue::Encoded {
            register: term.register.clone(),
            encoding,
        }
    }
}

impl RegionWrites {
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
}

#[cfg(test)]
mod copy_propagation_tests {
    use super::*;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    #[test]
    fn a_copy_resolves_later_reads_through_its_source() {
        let mut pass = CopyPropagation::new();
        assert_eq!(pass.read("r14"), "r14@0");
        assert!(pass.copy("r14", "r15"));
        assert_eq!(pass.aliased_register("r14"), Some("r15"));
        // The value `r14` now holds is the value `r15` held at the copy.
        assert_eq!(pass.read("r14"), "r15@0");
        assert_eq!(pass.read_register("r14"), "r15");
        // The source is unchanged by the copy.
        assert_eq!(pass.read("r15"), "r15@0");
    }

    #[test]
    fn a_write_to_the_copy_destination_breaks_the_alias() {
        let mut pass = CopyPropagation::new();
        assert!(pass.copy("r14", "r15"));
        // The copy itself defines `r14@1`; the explicit write is `r14@2`.
        let written = pass.write("r14");
        assert_eq!(written, "r14@2");
        assert_eq!(pass.aliased_register("r14"), None);
        assert_eq!(pass.read("r14"), "r14@2");
    }

    #[test]
    fn a_copy_chain_resolves_to_the_original_source() {
        let mut pass = CopyPropagation::new();
        assert!(pass.copy("r13", "r14"));
        assert!(pass.copy("r15", "r13"));
        // `r15` aliases the value `r13` held, which was `r14@0`.
        assert_eq!(pass.read("r15"), "r14@0");
        assert_eq!(pass.read_register("r15"), "r14");
    }

    #[test]
    fn a_self_move_or_memory_move_is_not_an_alias() {
        let mut pass = CopyPropagation::new();
        assert!(!pass.copy("r13", "r13"));
        assert_eq!(pass.aliased_register("r13"), None);
        assert!(!pass.copy("r13", "[r11]"));
        assert_eq!(pass.aliased_register("r13"), None);
        // A genuine register-to-register copy is accepted.
        assert!(pass.copy("r13", "rax"));
        assert_eq!(pass.aliased_register("r13"), Some("rax"));
    }

    #[test]
    fn copy_propagate_steps_rewrites_a_read_after_a_move() {
        let body = vec![
            step(1, "mov", &["r14", "r15"]),
            step(2, "add", &["r13", "r14"]),
        ];
        let out = copy_propagate_steps(Arch::X86, &body);
        // The move keeps its operands; the add's source resolves through it.
        assert_eq!(out[0].operands, ["r14", "r15"]);
        assert_eq!(out[1].operands, ["r13", "r15"]);
    }

    #[test]
    fn copy_propagate_steps_leaves_an_overwritten_destination_alone() {
        let body = vec![
            step(1, "mov", &["r14", "r15"]),
            step(2, "add", &["r14", "rbx"]),
            step(3, "add", &["r13", "r14"]),
        ];
        let out = copy_propagate_steps(Arch::X86, &body);
        // The `add` overwrites r14, breaking the copy alias, so the final add
        // still reads r14 rather than resolving to r15.
        assert_eq!(out[2].operands, ["r13", "r14"]);
    }
}

#[cfg(test)]
mod positive_carry_tests {
    use super::*;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|operand| operand.to_string()).collect(),
        )
    }

    #[test]
    fn neg_of_a_materialised_mask_folds_into_the_next_add_as_a_positive_carry() {
        let body = vec![
            step(0, "sbb", &["rbx", "rbx"]),
            step(1, "neg", &["rbx"]),
            step(2, "add", &["rdx", "rbx"]),
        ];
        let lifted = lift_body_events(Arch::X86, &body).expect("the positive carry folds");
        assert_eq!(lifted.equations.len(), 1);
        let equation = &lifted.equations[0];
        assert_eq!(equation.form, Form::Add);
        assert_eq!(equation.result, "rdx@1");
        assert_eq!(equation.left, "rdx@0");
        assert_eq!(equation.right, "0");
        let carry_in = equation.carry_in.as_ref().expect("folded carry input");
        assert_eq!(carry_in.register, "c0");
        assert!(carry_in.is_materialised());
        let carry_out = equation.carry_out.as_ref().expect("carry output");
        assert_eq!(carry_out.register, "c1");
        // The negating instruction is recorded as a typed arithmetic effect
        // without a digit equation; only the consuming add is an equation.
        assert!(lifted.effects.iter().any(|effect| {
            effect.instruction == 1
                && matches!(effect.kind, StateEffectKind::Arithmetic { equation: None })
        }));
        assert!(lifted.effects.iter().any(|effect| {
            effect.instruction == 2
                && matches!(
                    effect.kind,
                    StateEffectKind::Arithmetic { equation: Some(0) }
                )
        }));
    }

    #[test]
    fn a_live_carry_flag_on_the_neg_or_non_add_consumer_is_refused() {
        // The neg writes CF; a following carry-reading adc makes that flag live,
        // so the materialisation is not dead and must be refused rather than
        // guessed.
        let live = vec![
            step(0, "sbb", &["rbx", "rbx"]),
            step(1, "neg", &["rbx"]),
            step(2, "adc", &["rdx", "rbx"]),
        ];
        assert_eq!(
            lift_body_events(Arch::X86, &live),
            Err(LiftRefusal::UnsupportedShape)
        );
        // The positive carry word is only exact as an addition; a subtraction
        // consumer is refused.
        let subtract = vec![
            step(0, "sbb", &["rbx", "rbx"]),
            step(1, "neg", &["rbx"]),
            step(2, "sub", &["rdx", "rbx"]),
        ];
        assert_eq!(
            lift_body_events(Arch::X86, &subtract),
            Err(LiftRefusal::UnsupportedShape)
        );
    }
}
