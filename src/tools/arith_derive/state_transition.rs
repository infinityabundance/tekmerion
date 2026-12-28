//! Certified decoded state-transition calculus (T11.111.5, XCII.690).
//!
//! This module extracts the decoded order/state machinery shared by the
//! schedule-robust `madd` and `cmadd` paths into one typed operator layer.  The
//! calculus has the form
//!
//! ```text
//! S_{i+1} = F(S_i, I_i)
//! ```
//!
//! where `S_i` is a typed symbolic snapshot of state atoms and `I_i` is a
//! decoded instruction whose effect is a typed [`TransitionRelation`].  Every
//! transition carries the certified relation it realises, the proof
//! obligations discharged for it, and the invariant it preserves (all atoms
//! not named by the relation are framed).
//!
//! The operator fails closed:
//!
//! * an unmodelled mnemonic is [`TransitionRefusal::UnsupportedSemantics`];
//! * a control-flow instruction is [`TransitionRefusal::ControlFlow`];
//! * a malformed or unparseable operand/zeroing idiom is
//!   [`TransitionRefusal::AmbiguousOperand`] / [`TransitionRefusal::AmbiguousZeroing`];
//! * a nonlinear operation (`mul`, `imul`, `div`, `idiv`) is
//!   [`TransitionRefusal::NonLinearTerm`] rather than being dropped or
//!   approximated;
//! * a decoded architectural effect that disagrees with the claimed relation
//!   is [`TransitionRefusal::EffectRelationMismatch`].
//!
//! **Scope.**  This is a decoded-transition certificate for the supported
//! instruction subset (zeroing idioms, register copies, zero-carried shifts,
//! accumulates, self-borrow materialisation, immediate pointer advances and
//! memory load/store/accumulate).  It is **not** a general translation
//! validator and makes no claim about instructions outside that subset.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::flags::register_width;
use super::schedule::ScheduleObligationClass;
use crate::tools::derive::{instruction_effects, is_general_register, InstructionEffects, Step};

/// The architectural role of a decoded state atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StateRole {
    Register,
    Accumulator,
    Limb,
    Residue,
    Borrow,
    Pointer,
    CarryFlag,
    Memory,
}

impl StateRole {
    pub fn token(self) -> &'static str {
        match self {
            StateRole::Register => "register",
            StateRole::Accumulator => "accumulator",
            StateRole::Limb => "limb",
            StateRole::Residue => "residue",
            StateRole::Borrow => "borrow",
            StateRole::Pointer => "pointer",
            StateRole::CarryFlag => "carry-flag",
            StateRole::Memory => "memory",
        }
    }
}

/// A typed state atom: a general register, the carry flag, or a memory cell.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StateAtom {
    Register(String),
    CarryFlag,
    Memory(String),
}

impl StateAtom {
    pub fn register(name: &str) -> StateAtom {
        StateAtom::Register(name.trim().trim_start_matches('%').to_ascii_lowercase())
    }

    pub fn carry() -> StateAtom {
        StateAtom::CarryFlag
    }

    pub fn memory(location: &str) -> StateAtom {
        StateAtom::Memory(location.trim().to_string())
    }

    pub fn render(&self) -> String {
        match self {
            StateAtom::Register(name) => format!("reg({name})"),
            StateAtom::CarryFlag => "carry".to_string(),
            StateAtom::Memory(location) => format!("mem({location})"),
        }
    }

    pub fn role(&self) -> StateRole {
        match self {
            StateAtom::Register(_) => StateRole::Register,
            StateAtom::CarryFlag => StateRole::CarryFlag,
            StateAtom::Memory(_) => StateRole::Memory,
        }
    }
}

/// The zeroing idioms the shared decoder certifies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroingIdiom {
    /// `xor r, r`
    SelfXor,
    /// `mov r, 0` / `movq r, 0`
    MoveZero,
    /// `and r, 0` / `andq r, 0`
    AndZero,
    /// `sub r, r` / `subq r, r`
    SelfSub,
}

impl ZeroingIdiom {
    pub fn token(self) -> &'static str {
        match self {
            ZeroingIdiom::SelfXor => "self-xor",
            ZeroingIdiom::MoveZero => "move-zero",
            ZeroingIdiom::AndZero => "and-zero",
            ZeroingIdiom::SelfSub => "self-sub",
        }
    }

    /// Whether the idiom writes the carry flag as a defined zero.  `xor r,r`,
    /// `and r,0` and `sub r,r` all clear CF; `mov r,0` touches no flags.
    pub fn clears_carry(self) -> bool {
        !matches!(self, ZeroingIdiom::MoveZero)
    }

    /// Whether the instruction reads its destination operand before writing
    /// it (a read-modify-write zeroing idiom).  `mov r,0` does not.
    pub fn reads_destination(self) -> bool {
        !matches!(self, ZeroingIdiom::MoveZero)
    }
}

/// A decoded zeroing effect.  `target` is the canonical lower-case register
/// name (for register equality across width aliases); `target_operand` is the
/// normalised operand token as written in the decoded instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeroingEffect {
    pub target: String,
    pub target_operand: String,
    pub idiom: ZeroingIdiom,
    pub writes_flags: bool,
}

impl ZeroingEffect {
    pub fn relation(&self) -> TransitionRelation {
        TransitionRelation::Zeroing {
            target: StateAtom::Register(self.target.clone()),
            idiom: self.idiom,
            writes_flags: self.writes_flags,
        }
    }
}

/// A decoded pure register copy (`mov dst, src` with two general registers).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterCopyEffect {
    pub dest: String,
    pub source: String,
}

/// The direction of a certified immediate double-precision shift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoubleShiftDirection {
    /// `shld dst, src, imm`
    Left,
    /// `shrd dst, src, imm`
    Right,
}

impl DoubleShiftDirection {
    pub fn token(self) -> &'static str {
        match self {
            DoubleShiftDirection::Left => "shld",
            DoubleShiftDirection::Right => "shrd",
        }
    }
}

/// A decoded immediate `shld`/`shrd` double-precision shift of two matching-
/// width general registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleShiftEffect {
    pub target: String,
    pub source: String,
    pub direction: DoubleShiftDirection,
    pub width: u8,
    pub count: u8,
}

/// A decoded instruction operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedOperand {
    Register(String),
    Immediate(u64),
    Memory(String),
}

/// The decoded syntactic operation of one transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedOperation {
    ZeroRegister {
        target: StateAtom,
        idiom: ZeroingIdiom,
    },
    RegisterCopy {
        dest: StateAtom,
        source: StateAtom,
    },
    CarryShift {
        target: StateAtom,
    },
    Accumulate {
        target: StateAtom,
        source: StateAtom,
    },
    BorrowMaterialise {
        target: StateAtom,
    },
    ComplementMask {
        target: StateAtom,
    },
    DoubleShift {
        target: StateAtom,
        source: StateAtom,
        direction: DoubleShiftDirection,
        width: u8,
        count: u8,
    },
    PointerAdvance {
        pointer: StateAtom,
        stride: u64,
    },
    MemoryAccumulate {
        location: String,
        value: StateAtom,
    },
    MemoryStore {
        location: String,
        value: StateAtom,
    },
    MemoryLoad {
        target: StateAtom,
        location: String,
    },
}

impl DecodedOperation {
    pub fn token(&self) -> &'static str {
        match self {
            DecodedOperation::ZeroRegister { .. } => "zero-register",
            DecodedOperation::RegisterCopy { .. } => "register-copy",
            DecodedOperation::CarryShift { .. } => "carry-shift",
            DecodedOperation::Accumulate { .. } => "accumulate",
            DecodedOperation::BorrowMaterialise { .. } => "borrow-materialise",
            DecodedOperation::ComplementMask { .. } => "complement-mask",
            DecodedOperation::DoubleShift { .. } => "double-shift",
            DecodedOperation::PointerAdvance { .. } => "pointer-advance",
            DecodedOperation::MemoryAccumulate { .. } => "memory-accumulate",
            DecodedOperation::MemoryStore { .. } => "memory-store",
            DecodedOperation::MemoryLoad { .. } => "memory-load",
        }
    }

    pub fn render(&self) -> String {
        match self {
            DecodedOperation::ZeroRegister { target, idiom } => {
                format!("zero({}, {})", target.render(), idiom.token())
            }
            DecodedOperation::RegisterCopy { dest, source } => {
                format!("copy({} <- {})", dest.render(), source.render())
            }
            DecodedOperation::CarryShift { target } => format!("carry-shift({})", target.render()),
            DecodedOperation::Accumulate { target, source } => {
                format!("accumulate({} += {})", target.render(), source.render())
            }
            DecodedOperation::BorrowMaterialise { target } => {
                format!("borrow-materialise({})", target.render())
            }
            DecodedOperation::ComplementMask { target } => {
                format!("complement-mask({})", target.render())
            }
            DecodedOperation::DoubleShift {
                target,
                source,
                direction,
                width,
                count,
            } => format!(
                "{}({} <- {}, width={width}, count={count})",
                direction.token(),
                target.render(),
                source.render()
            ),
            DecodedOperation::PointerAdvance { pointer, stride } => {
                format!("advance({} += {stride})", pointer.render())
            }
            DecodedOperation::MemoryAccumulate { location, value } => {
                format!("mem-accumulate(mem({location}) += {})", value.render())
            }
            DecodedOperation::MemoryStore { location, value } => {
                format!("mem-store(mem({location}) <- {})", value.render())
            }
            DecodedOperation::MemoryLoad { target, location } => {
                format!("mem-load({} <- mem({location}))", target.render())
            }
        }
    }
}

/// The certified semantic relation of one transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionRelation {
    RegisterCopy {
        dest: StateAtom,
        source: StateAtom,
    },
    Zeroing {
        target: StateAtom,
        idiom: ZeroingIdiom,
        writes_flags: bool,
    },
    CarryShift {
        target: StateAtom,
        carry_in: StateAtom,
        carry_out: StateAtom,
    },
    Accumulate {
        target: StateAtom,
        source: StateAtom,
        carry_in: StateAtom,
        carry_out: StateAtom,
    },
    BorrowMaterialise {
        target: StateAtom,
        borrow_in: StateAtom,
        borrow_out: StateAtom,
    },
    ComplementMask {
        target: StateAtom,
    },
    DoubleShift {
        target: StateAtom,
        source: StateAtom,
        direction: DoubleShiftDirection,
        width: u8,
        count: u8,
    },
    PointerAdvance {
        pointer: StateAtom,
        stride: u64,
    },
    MemoryAccumulate {
        location: String,
        value: StateAtom,
    },
    MemoryStore {
        location: String,
        value: StateAtom,
    },
    MemoryLoad {
        target: StateAtom,
        location: String,
    },
}

impl TransitionRelation {
    pub fn token(&self) -> &'static str {
        match self {
            TransitionRelation::RegisterCopy { .. } => "register-copy",
            TransitionRelation::Zeroing { .. } => "zeroing",
            TransitionRelation::CarryShift { .. } => "carry-shift",
            TransitionRelation::Accumulate { .. } => "accumulate",
            TransitionRelation::BorrowMaterialise { .. } => "borrow-materialise",
            TransitionRelation::ComplementMask { .. } => "complement-mask",
            TransitionRelation::DoubleShift { .. } => "double-shift",
            TransitionRelation::PointerAdvance { .. } => "pointer-advance",
            TransitionRelation::MemoryAccumulate { .. } => "memory-accumulate",
            TransitionRelation::MemoryStore { .. } => "memory-store",
            TransitionRelation::MemoryLoad { .. } => "memory-load",
        }
    }

    /// The certified mathematical relation and the frame invariant preserved
    /// by this transition.
    pub fn law(&self) -> &'static str {
        match self {
            TransitionRelation::RegisterCopy { .. } => {
                "dest_after = source_before; every other state atom framed"
            }
            TransitionRelation::Zeroing {
                idiom: ZeroingIdiom::SelfXor,
                writes_flags: true,
                ..
            } => "target_after = 0; xor clears the carry flag to 0; every other state atom framed",
            TransitionRelation::Zeroing {
                idiom,
                writes_flags: true,
                ..
            } if idiom.clears_carry() => {
                "target_after = 0; the zeroing clears the carry flag to 0; every other state atom framed"
            }
            TransitionRelation::Zeroing { .. } => {
                "target_after = 0; every other state atom framed"
            }
            TransitionRelation::CarryShift { .. } => {
                "target_after = target_before + carry_in; carry_out is the addition carry; every other state atom framed"
            }
            TransitionRelation::Accumulate { .. } => {
                "target_after = target_before + source_before + carry_in; carry_out is the addition carry; every other state atom framed"
            }
            TransitionRelation::BorrowMaterialise { .. } => {
                "target_after = target_before - target_before - borrow_in; borrow_out is the subtraction borrow; every other state atom framed"
            }
            TransitionRelation::ComplementMask { .. } => {
                "target_after = mask complement of the immediately preceding self-borrow materialisation; carry and every other state atom framed"
            }
            TransitionRelation::DoubleShift {
                direction: DoubleShiftDirection::Left,
                ..
            } => {
                "target_after = (target_before << count | source_before >> (width - count)) mod 2^width; carry and flags written; every other state atom framed"
            }
            TransitionRelation::DoubleShift {
                direction: DoubleShiftDirection::Right,
                ..
            } => {
                "target_after = (target_before >> count | source_before << (width - count)) mod 2^width; carry and flags written; every other state atom framed"
            }
            TransitionRelation::PointerAdvance { .. } => {
                "pointer_after = pointer_before + stride; carry_out is the addition carry; every other state atom framed"
            }
            TransitionRelation::MemoryAccumulate { .. } => {
                "memory_after = memory_before + value_before; carry_out is the addition carry; every other memory and register atom framed"
            }
            TransitionRelation::MemoryStore { .. } => {
                "memory_after = value_before; every other state atom framed"
            }
            TransitionRelation::MemoryLoad { .. } => {
                "target_after = memory_before; every other state atom framed"
            }
        }
    }

    /// The schedule-obligation classes this relation's certificate discharges.
    pub fn proof_obligation_classes(&self) -> Vec<ScheduleObligationClass> {
        match self {
            TransitionRelation::RegisterCopy { .. } => {
                vec![ScheduleObligationClass::RegisterReadWrite]
            }
            TransitionRelation::Zeroing { .. } => {
                vec![ScheduleObligationClass::RegisterWriteWrite]
            }
            TransitionRelation::CarryShift { .. }
            | TransitionRelation::Accumulate { .. }
            | TransitionRelation::BorrowMaterialise { .. } => {
                vec![ScheduleObligationClass::FlagOrCarry]
            }
            TransitionRelation::ComplementMask { .. } | TransitionRelation::DoubleShift { .. } => {
                vec![
                    ScheduleObligationClass::RegisterReadWrite,
                    ScheduleObligationClass::FlagOrCarry,
                ]
            }
            TransitionRelation::PointerAdvance { .. } => {
                vec![ScheduleObligationClass::RegisterReadWrite]
            }
            TransitionRelation::MemoryAccumulate { .. } => vec![
                ScheduleObligationClass::MemoryAliasing,
                ScheduleObligationClass::FlagOrCarry,
            ],
            TransitionRelation::MemoryStore { .. } | TransitionRelation::MemoryLoad { .. } => {
                vec![ScheduleObligationClass::MemoryAliasing]
            }
        }
    }

    fn writes_flags(&self) -> bool {
        match self {
            TransitionRelation::RegisterCopy { .. }
            | TransitionRelation::ComplementMask { .. }
            | TransitionRelation::MemoryStore { .. }
            | TransitionRelation::MemoryLoad { .. } => false,
            TransitionRelation::Zeroing { writes_flags, .. } => *writes_flags,
            TransitionRelation::CarryShift { .. }
            | TransitionRelation::Accumulate { .. }
            | TransitionRelation::BorrowMaterialise { .. }
            | TransitionRelation::DoubleShift { .. }
            | TransitionRelation::PointerAdvance { .. }
            | TransitionRelation::MemoryAccumulate { .. } => true,
        }
    }

    fn writes_memory(&self) -> bool {
        matches!(
            self,
            TransitionRelation::MemoryAccumulate { .. } | TransitionRelation::MemoryStore { .. }
        )
    }

    fn written_registers(&self) -> Vec<String> {
        match self {
            TransitionRelation::RegisterCopy { dest, .. }
            | TransitionRelation::MemoryLoad { target: dest, .. } => atom_register_name(dest),
            TransitionRelation::Zeroing { target, .. }
            | TransitionRelation::CarryShift { target, .. }
            | TransitionRelation::Accumulate { target, .. }
            | TransitionRelation::BorrowMaterialise { target, .. }
            | TransitionRelation::ComplementMask { target }
            | TransitionRelation::DoubleShift { target, .. } => atom_register_name(target),
            TransitionRelation::PointerAdvance { pointer, .. } => atom_register_name(pointer),
            TransitionRelation::MemoryAccumulate { .. }
            | TransitionRelation::MemoryStore { .. } => Vec::new(),
        }
    }

    /// The typed state atoms read by this relation.
    pub fn reads(&self) -> Vec<StateAtom> {
        let mut atoms = BTreeSet::new();
        match self {
            TransitionRelation::RegisterCopy { source, .. } => {
                atoms.insert(source.clone());
            }
            TransitionRelation::Zeroing {
                target,
                idiom,
                writes_flags,
            } => {
                if idiom.reads_destination() {
                    atoms.insert(target.clone());
                }
                if *writes_flags {
                    // A flag-writing zeroing does not read the incoming carry;
                    // it clears it.
                }
            }
            TransitionRelation::CarryShift {
                target, carry_in, ..
            } => {
                atoms.insert(target.clone());
                atoms.insert(carry_in.clone());
            }
            TransitionRelation::Accumulate {
                target,
                source,
                carry_in,
                ..
            } => {
                atoms.insert(target.clone());
                atoms.insert(source.clone());
                atoms.insert(carry_in.clone());
            }
            TransitionRelation::BorrowMaterialise {
                target, borrow_in, ..
            } => {
                atoms.insert(target.clone());
                atoms.insert(borrow_in.clone());
            }
            TransitionRelation::ComplementMask { target } => {
                atoms.insert(target.clone());
            }
            TransitionRelation::DoubleShift { target, source, .. } => {
                atoms.insert(target.clone());
                atoms.insert(source.clone());
            }
            TransitionRelation::PointerAdvance { pointer, .. } => {
                atoms.insert(pointer.clone());
            }
            TransitionRelation::MemoryAccumulate { location, value } => {
                atoms.insert(StateAtom::memory(location));
                atoms.insert(value.clone());
            }
            TransitionRelation::MemoryStore { value, .. } => {
                atoms.insert(value.clone());
            }
            TransitionRelation::MemoryLoad { location, .. } => {
                atoms.insert(StateAtom::memory(location));
            }
        }
        atoms.into_iter().collect()
    }

    /// The typed state atoms written by this relation.
    pub fn writes(&self) -> Vec<StateAtom> {
        let mut atoms = BTreeSet::new();
        match self {
            TransitionRelation::RegisterCopy { dest, .. } => {
                atoms.insert(dest.clone());
            }
            TransitionRelation::Zeroing {
                target,
                writes_flags,
                ..
            } => {
                atoms.insert(target.clone());
                if *writes_flags {
                    atoms.insert(StateAtom::carry());
                }
            }
            TransitionRelation::CarryShift {
                target, carry_out, ..
            } => {
                atoms.insert(target.clone());
                atoms.insert(carry_out.clone());
            }
            TransitionRelation::Accumulate {
                target, carry_out, ..
            } => {
                atoms.insert(target.clone());
                atoms.insert(carry_out.clone());
            }
            TransitionRelation::BorrowMaterialise {
                target, borrow_out, ..
            } => {
                atoms.insert(target.clone());
                atoms.insert(borrow_out.clone());
            }
            TransitionRelation::ComplementMask { target } => {
                atoms.insert(target.clone());
            }
            TransitionRelation::DoubleShift { target, .. } => {
                atoms.insert(target.clone());
                atoms.insert(StateAtom::carry());
            }
            TransitionRelation::PointerAdvance { pointer, .. } => {
                atoms.insert(pointer.clone());
                atoms.insert(StateAtom::carry());
            }
            TransitionRelation::MemoryAccumulate { location, .. } => {
                atoms.insert(StateAtom::memory(location));
                atoms.insert(StateAtom::carry());
            }
            TransitionRelation::MemoryStore { location, .. } => {
                atoms.insert(StateAtom::memory(location));
            }
            TransitionRelation::MemoryLoad { target, .. } => {
                atoms.insert(target.clone());
            }
        }
        atoms.into_iter().collect()
    }
}

fn atom_register_name(atom: &StateAtom) -> Vec<String> {
    match atom {
        StateAtom::Register(name) => vec![name.clone()],
        StateAtom::CarryFlag | StateAtom::Memory(_) => Vec::new(),
    }
}

/// One discharged proof obligation recorded in a transition certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionDischarge {
    pub transition_index: usize,
    pub class: ScheduleObligationClass,
    pub relation: String,
    pub statement: String,
}

impl TransitionDischarge {
    pub fn render(&self) -> String {
        format!(
            "t{} class={} relation={} : {}",
            self.transition_index,
            self.class.token(),
            self.relation,
            self.statement
        )
    }
}

/// One certified decoded transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertifiedTransition {
    pub transition_index: usize,
    pub operation: DecodedOperation,
    pub relation: TransitionRelation,
    pub role: StateRole,
    pub obligations: Vec<TransitionDischarge>,
}

/// A symbolic term in a composed state snapshot.  Every term is linear and
/// explicitly constructed from a certified relation; nonlinear instructions
/// are refused before reaching this type instead of being dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolicTerm {
    Initial(StateAtom),
    Zero,
    Constant(u64),
    Add(Vec<SymbolicTerm>),
    Sub(Box<SymbolicTerm>, Box<SymbolicTerm>),
    MaskComplement(Box<SymbolicTerm>),
    DoubleShift {
        direction: DoubleShiftDirection,
        width: u8,
        count: u8,
        target: Box<SymbolicTerm>,
        source: Box<SymbolicTerm>,
    },
    CarryOut {
        transition_index: usize,
        kind: String,
    },
}

impl SymbolicTerm {
    pub fn render(&self) -> String {
        match self {
            SymbolicTerm::Initial(atom) => format!("{}@0", atom.render()),
            SymbolicTerm::Zero => "0".to_string(),
            SymbolicTerm::Constant(value) => value.to_string(),
            SymbolicTerm::Add(terms) => {
                let rendered: Vec<String> = terms.iter().map(SymbolicTerm::render).collect();
                format!("({})", rendered.join(" + "))
            }
            SymbolicTerm::Sub(left, right) => {
                format!("({} - {})", left.render(), right.render())
            }
            SymbolicTerm::MaskComplement(inner) => {
                format!("mask_complement({})", inner.render())
            }
            SymbolicTerm::DoubleShift {
                direction,
                width,
                count,
                target,
                source,
            } => format!(
                "{}(width={width},count={count},{},{})",
                direction.token(),
                target.render(),
                source.render()
            ),
            SymbolicTerm::CarryOut {
                transition_index,
                kind,
            } => format!("{kind}_out@t{transition_index}"),
        }
    }
}

/// Why a decoded transition could not be certified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionRefusal {
    UnsupportedArchitecture { arch: String },
    UnsupportedSemantics { mnemonic: String, detail: String },
    AmbiguousOperand { mnemonic: String, operand: String },
    AmbiguousZeroing { mnemonic: String, detail: String },
    NonLinearTerm { mnemonic: String, detail: String },
    EffectRelationMismatch { mnemonic: String, detail: String },
    ControlFlow { mnemonic: String },
}

impl TransitionRefusal {
    /// The schedule-obligation class this refusal aligns with.
    pub fn class(&self) -> ScheduleObligationClass {
        match self {
            TransitionRefusal::ControlFlow { .. } => ScheduleObligationClass::ControlFlow,
            TransitionRefusal::UnsupportedArchitecture { .. }
            | TransitionRefusal::UnsupportedSemantics { .. }
            | TransitionRefusal::AmbiguousOperand { .. }
            | TransitionRefusal::AmbiguousZeroing { .. }
            | TransitionRefusal::NonLinearTerm { .. }
            | TransitionRefusal::EffectRelationMismatch { .. } => {
                ScheduleObligationClass::UnsupportedSemantics
            }
        }
    }
}

impl fmt::Display for TransitionRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransitionRefusal::UnsupportedArchitecture { arch } => {
                write!(f, "unsupported transition architecture: {arch:?}")
            }
            TransitionRefusal::UnsupportedSemantics { mnemonic, detail } => {
                write!(f, "unsupported semantics for `{mnemonic}`: {detail}")
            }
            TransitionRefusal::AmbiguousOperand { mnemonic, operand } => {
                write!(
                    f,
                    "ambiguous operand `{operand}` in `{mnemonic}`: not a decoded register, immediate or memory operand"
                )
            }
            TransitionRefusal::AmbiguousZeroing { mnemonic, detail } => {
                write!(f, "ambiguous zeroing idiom in `{mnemonic}`: {detail}")
            }
            TransitionRefusal::NonLinearTerm { mnemonic, detail } => {
                write!(f, "nonlinear term in `{mnemonic}`: {detail}")
            }
            TransitionRefusal::EffectRelationMismatch { mnemonic, detail } => {
                write!(
                    f,
                    "decoded effect and certified relation disagree for `{mnemonic}`: {detail}"
                )
            }
            TransitionRefusal::ControlFlow { mnemonic } => {
                write!(f, "control flow `{mnemonic}` is not a certified transition")
            }
        }
    }
}

impl std::error::Error for TransitionRefusal {}

/// The deterministic certificate returned by [`compose_transitions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionCertificate {
    pub arch: String,
    pub transitions: Vec<CertifiedTransition>,
    pub final_state: BTreeMap<StateAtom, SymbolicTerm>,
    pub discharged: Vec<TransitionDischarge>,
}

impl TransitionCertificate {
    pub fn render(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "arch={} transitions={}",
            self.arch,
            self.transitions.len()
        ));
        for transition in &self.transitions {
            lines.push(format!(
                "t{} op={} relation={} role={}",
                transition.transition_index,
                transition.operation.render(),
                transition.relation.token(),
                transition.role.token()
            ));
        }
        for obligation in &self.discharged {
            lines.push(obligation.render());
        }
        for (atom, term) in &self.final_state {
            lines.push(format!("state {} = {}", atom.render(), term.render()));
        }
        lines.join("\n")
    }

    /// A deterministic 64-bit FNV-1a fingerprint of [`Self::render`].
    pub fn fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in self.render().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("{hash:016x}")
    }
}

fn canonical_x86_register_token(token: &str) -> Option<String> {
    let canonical = match token {
        "rax" | "eax" | "ax" | "al" | "ah" => "rax",
        "rbx" | "ebx" | "bx" | "bl" | "bh" => "rbx",
        "rcx" | "ecx" | "cx" | "cl" | "ch" => "rcx",
        "rdx" | "edx" | "dx" | "dl" | "dh" => "rdx",
        "rsi" | "esi" | "si" | "sil" => "rsi",
        "rdi" | "edi" | "di" | "dil" => "rdi",
        "rbp" | "ebp" | "bp" | "bpl" => "rbp",
        "rsp" | "esp" | "sp" | "spl" => "rsp",
        _ => {
            let rest = token.strip_prefix('r')?;
            let digits: String = rest.chars().take_while(|ch| ch.is_ascii_digit()).collect();
            if digits.is_empty() {
                return None;
            }
            let suffix = rest.get(digits.len()..)?;
            let number: u32 = digits.parse().ok()?;
            if !(8..=15).contains(&number) || !matches!(suffix, "" | "d" | "w" | "b") {
                return None;
            }
            return Some(format!("r{number}"));
        }
    };
    Some(canonical.to_string())
}

fn canonical_arm_register_token(token: &str) -> Option<String> {
    if matches!(token, "sp" | "wsp") {
        return None;
    }
    if matches!(token, "xzr" | "wzr") {
        return None;
    }
    let digits = token
        .strip_prefix('x')
        .or_else(|| token.strip_prefix('w'))?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u32 = digits.parse().ok()?;
    (number <= 30).then(|| format!("x{number}"))
}

/// Decode one general-register operand using the existing decoded-register
/// predicate (`derive::is_general_register`) and a canonical name.
///
/// This is the shared operand decoder for the madd path: it accepts exactly
/// the operands `is_general_register` accepts and returns `None` otherwise
/// (fail closed, never guessing).
pub fn decode_general_register_operand(operand: &str) -> Option<String> {
    let raw = operand.trim().trim_start_matches('%');
    if !is_general_register(raw) {
        return None;
    }
    let token = raw.to_ascii_lowercase();
    canonical_x86_register_token(&token).or_else(|| canonical_arm_register_token(&token))
}

fn decode_x86_general_register(operand: &str) -> Option<String> {
    let raw = operand.trim().trim_start_matches('%').to_ascii_lowercase();
    decode_general_register_operand(&raw)
        .filter(|name| canonical_x86_register_token(name.as_str()).is_some())
}

fn parse_zero_literal(text: &str) -> Option<bool> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value = if let Some(hex) = trimmed.strip_prefix("0x") {
        if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(hex, 16).ok()?
    } else {
        if !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        trimmed.parse::<u64>().ok()?
    };
    Some(value == 0)
}

fn parse_immediate_literal(text: &str) -> Option<u64> {
    let trimmed = text.trim().trim_start_matches('$').trim_start_matches('#');
    if trimmed.is_empty() {
        return None;
    }
    if let Some(hex) = trimmed.strip_prefix("0x") {
        if hex.is_empty() || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(hex, 16).ok()
    } else {
        if !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        trimmed.parse::<u64>().ok()
    }
}

enum ParsedZeroingOperand {
    Register { canonical: String, token: String },
    Immediate { is_zero: bool },
    Memory,
}

fn parse_zeroing_operand(
    operand: &str,
    mnemonic: &str,
) -> Result<ParsedZeroingOperand, TransitionRefusal> {
    let raw = operand.trim().trim_start_matches('%');
    if raw.is_empty() {
        return Err(TransitionRefusal::AmbiguousZeroing {
            mnemonic: mnemonic.to_string(),
            detail: "empty operand".to_string(),
        });
    }
    if raw.contains('[') || raw.contains('(') {
        return Ok(ParsedZeroingOperand::Memory);
    }
    let token = raw.to_ascii_lowercase();
    if let Some(canonical) = decode_general_register_operand(&token) {
        return Ok(ParsedZeroingOperand::Register { canonical, token });
    }
    if let Some(is_zero) = parse_zero_literal(raw) {
        return Ok(ParsedZeroingOperand::Immediate { is_zero });
    }
    Err(TransitionRefusal::AmbiguousZeroing {
        mnemonic: mnemonic.to_string(),
        detail: format!(
            "operand `{raw}` is not a general register, immediate literal or memory operand"
        ),
    })
}

/// Decode a zeroing idiom from a decoded step, failing closed on ambiguity.
///
/// The certified forms are:
///
/// * `xor r, r` -> [`ZeroingIdiom::SelfXor`] (canonical register equality
///   across width aliases), writing flags;
/// * `mov r, 0` / `movq r, 0` (any all-zero decimal/hex immediate literal) ->
///   [`ZeroingIdiom::MoveZero`], not writing flags;
/// * `and r, 0` / `andq r, 0` -> [`ZeroingIdiom::AndZero`], writing the flags
///   with CF = 0 and ZF = 1 (an equivalent cleared-register idiom);
/// * `sub r, r` / `subq r, r` -> [`ZeroingIdiom::SelfSub`] (canonical register
///   equality across width aliases), writing the flags with CF = 0 and ZF = 1.
///
/// A different-operand `xor`/`sub`, a non-zero `mov`, or an `and` whose source
/// is not the zero immediate is `Ok(None)` (it is not a zeroing idiom).  A
/// malformed or unparseable zeroing candidate is a typed
/// [`TransitionRefusal::AmbiguousZeroing`].
pub fn decode_zeroing_step(step: &Step) -> Result<Option<ZeroingEffect>, TransitionRefusal> {
    let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
    match mnemonic.as_str() {
        "xor" | "xorq" => {
            if step.operands.len() != 2 {
                return Err(TransitionRefusal::AmbiguousZeroing {
                    mnemonic,
                    detail: format!("xor takes two operands, found {}", step.operands.len()),
                });
            }
            let left = parse_zeroing_operand(&step.operands[0], &mnemonic)?;
            let right = parse_zeroing_operand(&step.operands[1], &mnemonic)?;
            match (left, right) {
                (
                    ParsedZeroingOperand::Register {
                        canonical: left_canonical,
                        token: left_token,
                    },
                    ParsedZeroingOperand::Register {
                        canonical: right_canonical,
                        ..
                    },
                ) if left_canonical == right_canonical => Ok(Some(ZeroingEffect {
                    target: left_canonical,
                    target_operand: left_token,
                    idiom: ZeroingIdiom::SelfXor,
                    writes_flags: true,
                })),
                _ => Ok(None),
            }
        }
        "mov" | "movq" => {
            if step.operands.len() != 2 {
                return Err(TransitionRefusal::AmbiguousZeroing {
                    mnemonic,
                    detail: format!("mov takes two operands, found {}", step.operands.len()),
                });
            }
            let dest = parse_zeroing_operand(&step.operands[0], &mnemonic)?;
            let source = parse_zeroing_operand(&step.operands[1], &mnemonic)?;
            match (dest, source) {
                (
                    ParsedZeroingOperand::Register { canonical, token },
                    ParsedZeroingOperand::Immediate { is_zero: true },
                ) => Ok(Some(ZeroingEffect {
                    target: canonical,
                    target_operand: token,
                    idiom: ZeroingIdiom::MoveZero,
                    writes_flags: false,
                })),
                _ => Ok(None),
            }
        }
        "and" | "andq" => {
            if step.operands.len() != 2 {
                return Err(TransitionRefusal::AmbiguousZeroing {
                    mnemonic,
                    detail: format!("and takes two operands, found {}", step.operands.len()),
                });
            }
            let dest = parse_zeroing_operand(&step.operands[0], &mnemonic)?;
            let source = parse_zeroing_operand(&step.operands[1], &mnemonic)?;
            match (dest, source) {
                (
                    ParsedZeroingOperand::Register { canonical, token },
                    ParsedZeroingOperand::Immediate { is_zero: true },
                ) => Ok(Some(ZeroingEffect {
                    target: canonical,
                    target_operand: token,
                    idiom: ZeroingIdiom::AndZero,
                    writes_flags: true,
                })),
                _ => Ok(None),
            }
        }
        "sub" | "subq" => {
            if step.operands.len() != 2 {
                return Err(TransitionRefusal::AmbiguousZeroing {
                    mnemonic,
                    detail: format!("sub takes two operands, found {}", step.operands.len()),
                });
            }
            let left = parse_zeroing_operand(&step.operands[0], &mnemonic)?;
            let right = parse_zeroing_operand(&step.operands[1], &mnemonic)?;
            match (left, right) {
                (
                    ParsedZeroingOperand::Register {
                        canonical: left_canonical,
                        token: left_token,
                    },
                    ParsedZeroingOperand::Register {
                        canonical: right_canonical,
                        ..
                    },
                ) if left_canonical == right_canonical => Ok(Some(ZeroingEffect {
                    target: left_canonical,
                    target_operand: left_token,
                    idiom: ZeroingIdiom::SelfSub,
                    writes_flags: true,
                })),
                _ => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

/// Decode a pure register copy (`mov`/`movq dst, src` with two general
/// registers).  Non-copy `mov` forms return `Ok(None)`; a malformed operand
/// count is a typed refusal.
pub fn decode_register_copy_step(
    step: &Step,
) -> Result<Option<RegisterCopyEffect>, TransitionRefusal> {
    let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
    if !matches!(mnemonic.as_str(), "mov" | "movq") {
        return Ok(None);
    }
    if step.operands.len() != 2 {
        return Err(TransitionRefusal::AmbiguousOperand {
            mnemonic,
            operand: step.operands.join(","),
        });
    }
    match (
        decode_x86_general_register(&step.operands[0]),
        decode_x86_general_register(&step.operands[1]),
    ) {
        (Some(dest), Some(source)) => Ok(Some(RegisterCopyEffect { dest, source })),
        _ => Ok(None),
    }
}

/// Decode an immediate `shld`/`shrd` double-precision shift, failing closed on
/// every unsupported form.
///
/// The certified form is Intel-order `shld dst, src, imm` / `shrd dst, src,
/// imm` where `dst` and `src` are matching 16/32/64-bit general registers and
/// the immediate count is in `1..width`.  Register counts (`cl`), memory or
/// immediate source operands, mismatched widths, out-of-range counts, a
/// zero count and malformed operand lists are typed refusals.
pub fn decode_double_shift_step(
    step: &Step,
) -> Result<Option<DoubleShiftEffect>, TransitionRefusal> {
    let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
    let direction = match mnemonic.as_str() {
        "shld" | "shldq" | "shldl" | "shldw" => DoubleShiftDirection::Left,
        "shrd" | "shrdq" | "shrdl" | "shrdw" => DoubleShiftDirection::Right,
        _ => return Ok(None),
    };
    let canonical = direction.token().to_string();
    if step.operands.len() != 3 {
        return Err(TransitionRefusal::AmbiguousOperand {
            mnemonic: canonical,
            operand: step.operands.join(","),
        });
    }
    let dest_text = step.operands[0].trim();
    let source_text = step.operands[1].trim();
    let count_text = step.operands[2].trim();
    if dest_text.contains('[')
        || dest_text.contains('(')
        || source_text.contains('[')
        || source_text.contains('(')
    {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic: canonical,
            detail:
                "double shift is certified only for register-register `shld/shrd dst, src, imm`; memory operands are refused"
                    .to_string(),
        });
    }
    let dest = decode_x86_general_register(dest_text).ok_or_else(|| {
        TransitionRefusal::AmbiguousOperand {
            mnemonic: canonical.clone(),
            operand: dest_text.to_string(),
        }
    })?;
    let source = decode_x86_general_register(source_text).ok_or_else(|| {
        TransitionRefusal::AmbiguousOperand {
            mnemonic: canonical.clone(),
            operand: source_text.to_string(),
        }
    })?;
    let dest_width =
        register_width(dest_text).ok_or_else(|| TransitionRefusal::AmbiguousOperand {
            mnemonic: canonical.clone(),
            operand: dest_text.to_string(),
        })?;
    let source_width =
        register_width(source_text).ok_or_else(|| TransitionRefusal::AmbiguousOperand {
            mnemonic: canonical.clone(),
            operand: source_text.to_string(),
        })?;
    if dest_width != source_width || !matches!(dest_width, 16 | 32 | 64) {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic: canonical,
            detail: "double shift is certified only for matching 16/32/64-bit general registers"
                .to_string(),
        });
    }
    let count_raw = match parse_immediate_literal(count_text) {
        Some(value) => value,
        None => {
            if decode_x86_general_register(count_text).is_some()
                || count_text.eq_ignore_ascii_case("cl")
            {
                return Err(TransitionRefusal::UnsupportedSemantics {
                    mnemonic: canonical,
                    detail:
                        "register shift counts are refused; only an immediate count is certified"
                            .to_string(),
                });
            }
            return Err(TransitionRefusal::AmbiguousOperand {
                mnemonic: canonical,
                operand: count_text.to_string(),
            });
        }
    };
    if count_raw == 0 || count_raw >= u64::from(dest_width) {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic: canonical,
            detail: format!(
                "double-shift immediate count {count_raw} is outside the certified range 1..={} for width {dest_width}",
                dest_width - 1
            ),
        });
    }
    Ok(Some(DoubleShiftEffect {
        target: dest,
        source,
        direction,
        width: dest_width as u8,
        count: count_raw as u8,
    }))
}

fn decode_x86_operand(operand: &str, mnemonic: &str) -> Result<DecodedOperand, TransitionRefusal> {
    let text = operand.trim();
    if text.is_empty() {
        return Err(TransitionRefusal::AmbiguousOperand {
            mnemonic: mnemonic.to_string(),
            operand: text.to_string(),
        });
    }
    if text.contains('[') || text.contains('(') {
        return Ok(DecodedOperand::Memory(text.to_string()));
    }
    if let Some(register) = decode_x86_general_register(text) {
        return Ok(DecodedOperand::Register(register));
    }
    if let Some(value) = parse_immediate_literal(text) {
        return Ok(DecodedOperand::Immediate(value));
    }
    Err(TransitionRefusal::AmbiguousOperand {
        mnemonic: mnemonic.to_string(),
        operand: text.to_string(),
    })
}

fn certify(
    transition_index: usize,
    step: &Step,
    operation: DecodedOperation,
    relation: TransitionRelation,
    role: StateRole,
    effects: &InstructionEffects,
) -> Result<CertifiedTransition, TransitionRefusal> {
    let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
    let expected_registers: BTreeSet<String> = relation.written_registers().into_iter().collect();
    let actual_registers: BTreeSet<String> = effects
        .registers
        .iter()
        .map(|register| register.to_ascii_lowercase())
        .collect();
    if expected_registers != actual_registers {
        return Err(TransitionRefusal::EffectRelationMismatch {
            mnemonic,
            detail: format!(
                "relation writes registers {:?}, decoded effect writes {:?}",
                expected_registers, actual_registers
            ),
        });
    }
    if relation.writes_flags() != effects.writes_flags {
        return Err(TransitionRefusal::EffectRelationMismatch {
            mnemonic,
            detail: format!(
                "relation writes_flags={} but decoded effect writes_flags={}",
                relation.writes_flags(),
                effects.writes_flags
            ),
        });
    }
    if relation.writes_memory() != effects.writes_memory {
        return Err(TransitionRefusal::EffectRelationMismatch {
            mnemonic,
            detail: format!(
                "relation writes_memory={} but decoded effect writes_memory={}",
                relation.writes_memory(),
                effects.writes_memory
            ),
        });
    }
    if effects.control_flow {
        return Err(TransitionRefusal::ControlFlow { mnemonic });
    }
    let obligations = relation
        .proof_obligation_classes()
        .into_iter()
        .map(|class| TransitionDischarge {
            transition_index,
            class,
            relation: relation.token().to_string(),
            statement: relation.law().to_string(),
        })
        .collect();
    Ok(CertifiedTransition {
        transition_index,
        operation,
        relation,
        role,
        obligations,
    })
}

fn is_complement_mask_mnemonic(step: &Step) -> bool {
    matches!(
        step.mnemonic.trim().to_ascii_lowercase().as_str(),
        "not" | "notb" | "notw" | "notl" | "notq"
    )
}

fn canonical_transition_mnemonic(mnemonic: &str) -> String {
    let mnemonic = mnemonic.trim().to_ascii_lowercase();
    let semantics = crate::tools::derive::x86_semantics();
    if semantics.contains_key(mnemonic.as_str()) {
        return mnemonic;
    }
    for suffix in ['b', 'w', 'l', 'q'] {
        if let Some(stem) = mnemonic.strip_suffix(suffix) {
            if semantics.contains_key(stem) {
                return stem.to_string();
            }
        }
    }
    mnemonic
}

/// Whether the carry flag written by a `sbb r,r` pair remains live after the
/// `not r` at `position`: a later carry/flag reader before any clobber makes
/// the complement-mask encoding ambiguous and is refused.
fn carry_is_live_after(steps: &[Step], position: usize) -> bool {
    let semantics = crate::tools::derive::x86_semantics();
    for later in steps.iter().skip(position + 1) {
        let mnemonic = canonical_transition_mnemonic(&later.mnemonic);
        if let Some(info) = semantics.get(mnemonic.as_str()) {
            if info.reads_carry || info.reads_flags {
                return true;
            }
            if info.writes_carry {
                return false;
            }
            continue;
        }
        match instruction_effects(later, "x86") {
            Ok(effects) => {
                if effects.control_flow {
                    return false;
                }
                if effects.writes_flags {
                    return true;
                }
            }
            Err(_) => return false,
        }
    }
    false
}

/// Decode `not r` only when it immediately complements the materialised borrow
/// mask of the preceding `sbb r,r`.  A live carry or an unknown value is
/// refused rather than guessed.
fn decode_complement_mask_at(
    step: &Step,
    steps: &[Step],
    transition_index: usize,
    previous: Option<&CertifiedTransition>,
) -> Result<CertifiedTransition, TransitionRefusal> {
    let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
    if !is_complement_mask_mnemonic(step) {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic,
            detail: "internal: not a complement-mask candidate".to_string(),
        });
    }
    if step.operands.len() != 1 {
        return Err(TransitionRefusal::AmbiguousOperand {
            mnemonic,
            operand: step.operands.join(","),
        });
    }
    let target_name = decode_x86_general_register(&step.operands[0]).ok_or_else(|| {
        TransitionRefusal::UnsupportedSemantics {
            mnemonic: mnemonic.clone(),
            detail: "not is certified only for a single general register operand".to_string(),
        }
    })?;
    let target = StateAtom::Register(target_name);
    let materialised = matches!(
        previous.map(|transition| &transition.relation),
        Some(TransitionRelation::BorrowMaterialise {
            target: previous_target,
            ..
        }) if previous_target == &target
    );
    if !materialised {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic,
            detail:
                "not is certified only immediately after `sbb r, r` as the complement mask; the complement of an unknown value is refused"
                    .to_string(),
        });
    }
    if carry_is_live_after(steps, transition_index) {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic,
            detail:
                "the carry written by the preceding `sbb r, r` is live after `not r`; the complement-mask encoding is ambiguous and refused"
                    .to_string(),
        });
    }
    let effects = instruction_effects(step, "x86").map_err(|error| {
        TransitionRefusal::UnsupportedSemantics {
            mnemonic: mnemonic.clone(),
            detail: error.to_string(),
        }
    })?;
    let relation = TransitionRelation::ComplementMask {
        target: target.clone(),
    };
    let operation = DecodedOperation::ComplementMask { target };
    certify(
        transition_index,
        step,
        operation,
        relation,
        StateRole::Borrow,
        &effects,
    )
}

fn decode_step_transition_at(
    arch: &str,
    step: &Step,
    transition_index: usize,
) -> Result<CertifiedTransition, TransitionRefusal> {
    let arch_token = arch.trim().to_ascii_lowercase();
    if !matches!(arch_token.as_str(), "x86" | "x86_64" | "x86-64") {
        return Err(TransitionRefusal::UnsupportedArchitecture {
            arch: arch.to_string(),
        });
    }
    let mnemonic = step.mnemonic.trim().to_ascii_lowercase();
    let effects = instruction_effects(step, "x86").map_err(|error| {
        TransitionRefusal::UnsupportedSemantics {
            mnemonic: mnemonic.clone(),
            detail: error.to_string(),
        }
    })?;
    if effects.control_flow {
        return Err(TransitionRefusal::ControlFlow {
            mnemonic: mnemonic.clone(),
        });
    }
    if matches!(mnemonic.as_str(), "mul" | "imul" | "div" | "idiv") {
        return Err(TransitionRefusal::NonLinearTerm {
            mnemonic: mnemonic.clone(),
            detail:
                "multiplicative/division terms are nonlinear and are not dropped or approximated"
                    .to_string(),
        });
    }

    if let Some(zeroing) = decode_zeroing_step(step)? {
        let target = StateAtom::Register(zeroing.target.clone());
        let relation = TransitionRelation::Zeroing {
            target: target.clone(),
            idiom: zeroing.idiom,
            writes_flags: zeroing.writes_flags,
        };
        let operation = DecodedOperation::ZeroRegister {
            target,
            idiom: zeroing.idiom,
        };
        return certify(
            transition_index,
            step,
            operation,
            relation,
            StateRole::Register,
            &effects,
        );
    }

    if let Some(copy) = decode_register_copy_step(step)? {
        let dest = StateAtom::Register(copy.dest);
        let source = StateAtom::Register(copy.source);
        let relation = TransitionRelation::RegisterCopy {
            dest: dest.clone(),
            source: source.clone(),
        };
        let operation = DecodedOperation::RegisterCopy { dest, source };
        return certify(
            transition_index,
            step,
            operation,
            relation,
            StateRole::Register,
            &effects,
        );
    }

    if let Some(shift) = decode_double_shift_step(step)? {
        let target = StateAtom::Register(shift.target);
        let source = StateAtom::Register(shift.source);
        let relation = TransitionRelation::DoubleShift {
            target: target.clone(),
            source: source.clone(),
            direction: shift.direction,
            width: shift.width,
            count: shift.count,
        };
        let operation = DecodedOperation::DoubleShift {
            target,
            source,
            direction: shift.direction,
            width: shift.width,
            count: shift.count,
        };
        return certify(
            transition_index,
            step,
            operation,
            relation,
            StateRole::Limb,
            &effects,
        );
    }

    if step.operands.len() != 2 {
        return Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic,
            detail: format!(
                "supported decoded transitions take two operands, found {}",
                step.operands.len()
            ),
        });
    }
    let destination = decode_x86_operand(&step.operands[0], &mnemonic)?;
    let source = decode_x86_operand(&step.operands[1], &mnemonic)?;

    match mnemonic.as_str() {
        "adc" | "adcq" => match (destination, source) {
            (DecodedOperand::Register(target_name), DecodedOperand::Immediate(0)) => {
                let target = StateAtom::Register(target_name);
                let relation = TransitionRelation::CarryShift {
                    target: target.clone(),
                    carry_in: StateAtom::carry(),
                    carry_out: StateAtom::carry(),
                };
                let operation = DecodedOperation::CarryShift { target };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Limb,
                    &effects,
                )
            }
            (DecodedOperand::Register(target_name), DecodedOperand::Register(source_name)) => {
                let target = StateAtom::Register(target_name);
                let source_atom = StateAtom::Register(source_name);
                let relation = TransitionRelation::Accumulate {
                    target: target.clone(),
                    source: source_atom.clone(),
                    carry_in: StateAtom::carry(),
                    carry_out: StateAtom::carry(),
                };
                let operation = DecodedOperation::Accumulate {
                    target,
                    source: source_atom,
                };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Accumulator,
                    &effects,
                )
            }
            (DecodedOperand::Register(target_name), DecodedOperand::Memory(location)) => {
                let target = StateAtom::Register(target_name);
                let source_atom = StateAtom::memory(&location);
                let relation = TransitionRelation::Accumulate {
                    target: target.clone(),
                    source: source_atom.clone(),
                    carry_in: StateAtom::carry(),
                    carry_out: StateAtom::carry(),
                };
                let operation = DecodedOperation::Accumulate {
                    target,
                    source: source_atom,
                };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Accumulator,
                    &effects,
                )
            }
            _ => Err(TransitionRefusal::UnsupportedSemantics {
                mnemonic,
                detail:
                    "adc is certified only for `adc reg, 0`, `adc reg, reg` or `adc reg, [mem]`"
                        .to_string(),
            }),
        },
        "sbb" | "sbbq" => match (destination, source) {
            (DecodedOperand::Register(left), DecodedOperand::Register(right)) if left == right => {
                let target = StateAtom::Register(left);
                let relation = TransitionRelation::BorrowMaterialise {
                    target: target.clone(),
                    borrow_in: StateAtom::carry(),
                    borrow_out: StateAtom::carry(),
                };
                let operation = DecodedOperation::BorrowMaterialise { target };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Borrow,
                    &effects,
                )
            }
            _ => Err(TransitionRefusal::UnsupportedSemantics {
                mnemonic,
                detail: "sbb is certified only as self-borrow materialisation `sbb r, r`"
                    .to_string(),
            }),
        },
        "add" | "addq" => match (destination, source) {
            (DecodedOperand::Register(pointer_name), DecodedOperand::Immediate(stride)) => {
                let pointer = StateAtom::Register(pointer_name);
                let relation = TransitionRelation::PointerAdvance {
                    pointer: pointer.clone(),
                    stride,
                };
                let operation = DecodedOperation::PointerAdvance { pointer, stride };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Pointer,
                    &effects,
                )
            }
            (DecodedOperand::Memory(location), DecodedOperand::Register(value_name)) => {
                let value = StateAtom::Register(value_name);
                let relation = TransitionRelation::MemoryAccumulate {
                    location: location.clone(),
                    value: value.clone(),
                };
                let operation = DecodedOperation::MemoryAccumulate { location, value };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Memory,
                    &effects,
                )
            }
            _ => Err(TransitionRefusal::UnsupportedSemantics {
                mnemonic,
                detail: "add is certified only for `add reg, imm` and `add [mem], reg`".to_string(),
            }),
        },
        "mov" | "movq" => match (destination, source) {
            (DecodedOperand::Memory(location), DecodedOperand::Register(value_name)) => {
                let value = StateAtom::Register(value_name);
                let relation = TransitionRelation::MemoryStore {
                    location: location.clone(),
                    value: value.clone(),
                };
                let operation = DecodedOperation::MemoryStore { location, value };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Memory,
                    &effects,
                )
            }
            (DecodedOperand::Register(target_name), DecodedOperand::Memory(location)) => {
                let target = StateAtom::Register(target_name);
                let relation = TransitionRelation::MemoryLoad {
                    target: target.clone(),
                    location: location.clone(),
                };
                let operation = DecodedOperation::MemoryLoad { target, location };
                certify(
                    transition_index,
                    step,
                    operation,
                    relation,
                    StateRole::Register,
                    &effects,
                )
            }
            _ => Err(TransitionRefusal::UnsupportedSemantics {
                mnemonic,
                detail: "mov is certified only for pure register copies, loads and stores"
                    .to_string(),
            }),
        },
        _ => Err(TransitionRefusal::UnsupportedSemantics {
            mnemonic,
            detail: "mnemonic is outside the certified decoded transition subset".to_string(),
        }),
    }
}

/// Decode one step into a certified transition without composing it.
pub fn decode_step_transition(
    arch: &str,
    step: &Step,
) -> Result<CertifiedTransition, TransitionRefusal> {
    decode_step_transition_at(arch, step, 0)
}

fn read_state(state: &BTreeMap<StateAtom, SymbolicTerm>, atom: &StateAtom) -> SymbolicTerm {
    state
        .get(atom)
        .cloned()
        .unwrap_or_else(|| SymbolicTerm::Initial(atom.clone()))
}

fn add_terms(terms: Vec<SymbolicTerm>) -> SymbolicTerm {
    let mut flat = Vec::new();
    for term in terms {
        match term {
            SymbolicTerm::Add(inner) => flat.extend(inner),
            other => flat.push(other),
        }
    }
    if flat.len() == 1 {
        flat.pop().expect("a one-element add has an element")
    } else {
        SymbolicTerm::Add(flat)
    }
}

fn apply_relation(
    state: &mut BTreeMap<StateAtom, SymbolicTerm>,
    relation: &TransitionRelation,
    transition_index: usize,
) {
    let carry = StateAtom::carry();
    match relation {
        TransitionRelation::RegisterCopy { dest, source } => {
            let value = read_state(state, source);
            state.insert(dest.clone(), value);
        }
        TransitionRelation::Zeroing {
            target,
            idiom,
            writes_flags,
        } => {
            state.insert(target.clone(), SymbolicTerm::Zero);
            if *writes_flags && idiom.clears_carry() {
                state.insert(carry, SymbolicTerm::Zero);
            }
        }
        TransitionRelation::CarryShift {
            target, carry_in, ..
        } => {
            let old = read_state(state, target);
            let carry_in = read_state(state, carry_in);
            state.insert(target.clone(), add_terms(vec![old, carry_in]));
            state.insert(
                carry,
                SymbolicTerm::CarryOut {
                    transition_index,
                    kind: "carry-shift".to_string(),
                },
            );
        }
        TransitionRelation::Accumulate {
            target,
            source,
            carry_in,
            ..
        } => {
            let old = read_state(state, target);
            let source = read_state(state, source);
            let carry_in = read_state(state, carry_in);
            state.insert(target.clone(), add_terms(vec![old, source, carry_in]));
            state.insert(
                carry,
                SymbolicTerm::CarryOut {
                    transition_index,
                    kind: "accumulate".to_string(),
                },
            );
        }
        TransitionRelation::BorrowMaterialise {
            target, borrow_in, ..
        } => {
            let old = read_state(state, target);
            let borrow_in = read_state(state, borrow_in);
            let cancelled = SymbolicTerm::Sub(Box::new(old.clone()), Box::new(old));
            state.insert(
                target.clone(),
                SymbolicTerm::Sub(Box::new(cancelled), Box::new(borrow_in)),
            );
            state.insert(
                carry,
                SymbolicTerm::CarryOut {
                    transition_index,
                    kind: "borrow".to_string(),
                },
            );
        }
        TransitionRelation::ComplementMask { target } => {
            let old = read_state(state, target);
            state.insert(target.clone(), SymbolicTerm::MaskComplement(Box::new(old)));
        }
        TransitionRelation::DoubleShift {
            target,
            source,
            direction,
            width,
            count,
        } => {
            let old = read_state(state, target);
            let source_value = read_state(state, source);
            state.insert(
                target.clone(),
                SymbolicTerm::DoubleShift {
                    direction: *direction,
                    width: *width,
                    count: *count,
                    target: Box::new(old),
                    source: Box::new(source_value),
                },
            );
            state.insert(
                carry,
                SymbolicTerm::CarryOut {
                    transition_index,
                    kind: direction.token().to_string(),
                },
            );
        }
        TransitionRelation::PointerAdvance { pointer, stride } => {
            let old = read_state(state, pointer);
            state.insert(
                pointer.clone(),
                add_terms(vec![old, SymbolicTerm::Constant(*stride)]),
            );
            state.insert(
                carry,
                SymbolicTerm::CarryOut {
                    transition_index,
                    kind: "pointer-advance".to_string(),
                },
            );
        }
        TransitionRelation::MemoryAccumulate { location, value } => {
            let memory_atom = StateAtom::memory(location);
            let old = read_state(state, &memory_atom);
            let value = read_state(state, value);
            state.insert(memory_atom, add_terms(vec![old, value]));
            state.insert(
                carry,
                SymbolicTerm::CarryOut {
                    transition_index,
                    kind: "memory-accumulate".to_string(),
                },
            );
        }
        TransitionRelation::MemoryStore { location, value } => {
            let value = read_state(state, value);
            state.insert(StateAtom::memory(location), value);
        }
        TransitionRelation::MemoryLoad { target, location } => {
            let memory_atom = StateAtom::memory(location);
            let value = read_state(state, &memory_atom);
            state.insert(target.clone(), value);
        }
    }
}

fn atom_class(atom: &StateAtom, write_write: bool) -> ScheduleObligationClass {
    match atom {
        StateAtom::Register(_) => {
            if write_write {
                ScheduleObligationClass::RegisterWriteWrite
            } else {
                ScheduleObligationClass::RegisterReadWrite
            }
        }
        StateAtom::CarryFlag => ScheduleObligationClass::FlagOrCarry,
        StateAtom::Memory(_) => ScheduleObligationClass::MemoryAliasing,
    }
}

fn pair_obligations(
    prior: &CertifiedTransition,
    current: &CertifiedTransition,
) -> Vec<TransitionDischarge> {
    let prior_reads = prior.relation.reads();
    let prior_writes = prior.relation.writes();
    let current_reads = current.relation.reads();
    let current_writes = current.relation.writes();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut record = |class: ScheduleObligationClass, statement: String| {
        let key = format!("{}|{}", class.token(), statement);
        if seen.insert(key) {
            out.push(TransitionDischarge {
                transition_index: current.transition_index,
                class,
                relation: current.relation.token().to_string(),
                statement,
            });
        }
    };
    for written in &prior_writes {
        for read in &current_reads {
            if written == read {
                let class = atom_class(written, false);
                record(
                    class,
                    format!(
                        "ordered RAW dependency: t{} writes {} before t{} reads it",
                        prior.transition_index,
                        written.render(),
                        current.transition_index
                    ),
                );
            }
        }
        for written_again in &current_writes {
            if written == written_again {
                let class = atom_class(written, true);
                record(
                    class,
                    format!(
                        "ordered WAW overwrite: t{} writes {} before t{} rewrites it",
                        prior.transition_index,
                        written.render(),
                        current.transition_index
                    ),
                );
            }
        }
    }
    for read in &prior_reads {
        for written in &current_writes {
            if read == written {
                let class = atom_class(read, false);
                record(
                    class,
                    format!(
                        "ordered WAR dependency: t{} reads {} before t{} rewrites it",
                        prior.transition_index,
                        read.render(),
                        current.transition_index
                    ),
                );
            }
        }
    }
    out
}

/// Compose a decoded step sequence into the state-transition calculus
/// `S_{i+1} = F(S_i, I_i)`.
///
/// Each step is decoded into a certified [`TransitionRelation`]; its
/// architectural effect is cross-checked against the claimed relation, the
/// relation-specific proof obligations are recorded, cross-transition ordered
/// dependencies (RAW/WAW/WAR on registers, flags/carry or memory) are
/// discharged, and the symbolic state snapshot is advanced deterministically.
/// Any unmodelled, ambiguous, control-flow or nonlinear step refuses the whole
/// composition with a typed [`TransitionRefusal`].
pub fn compose_transitions(
    arch: &str,
    steps: &[Step],
) -> Result<TransitionCertificate, TransitionRefusal> {
    let arch_token = arch.trim().to_ascii_lowercase();
    if !matches!(arch_token.as_str(), "x86" | "x86_64" | "x86-64") {
        return Err(TransitionRefusal::UnsupportedArchitecture {
            arch: arch.to_string(),
        });
    }
    let mut transitions: Vec<CertifiedTransition> = Vec::new();
    let mut discharged: Vec<TransitionDischarge> = Vec::new();
    let mut state: BTreeMap<StateAtom, SymbolicTerm> = BTreeMap::new();
    for (position, step) in steps.iter().enumerate() {
        let mut certified = if is_complement_mask_mnemonic(step) {
            decode_complement_mask_at(step, steps, position, transitions.last())?
        } else {
            decode_step_transition_at("x86", step, position)?
        };
        for prior in &transitions {
            certified
                .obligations
                .extend(pair_obligations(prior, &certified));
        }
        discharged.extend(certified.obligations.iter().cloned());
        apply_relation(&mut state, &certified.relation, position);
        transitions.push(certified);
    }
    let mut touched = BTreeSet::new();
    for transition in &transitions {
        touched.extend(transition.relation.reads());
        touched.extend(transition.relation.writes());
    }
    for atom in touched {
        state
            .entry(atom.clone())
            .or_insert_with(|| SymbolicTerm::Initial(atom));
    }
    Ok(TransitionCertificate {
        arch: "x86".to_string(),
        transitions,
        final_state: state,
        discharged,
    })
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
    fn zeroing_decoder_accepts_both_idioms_and_canonicalises_aliases() {
        let xor = decode_zeroing_step(&step("xor", &["r15", "r15"]))
            .expect("self-xor decodes")
            .expect("self-xor is zeroing");
        assert_eq!(xor.idiom, ZeroingIdiom::SelfXor);
        assert_eq!(xor.target, "r15");
        assert_eq!(xor.target_operand, "r15");
        assert!(xor.writes_flags);

        let alias = decode_zeroing_step(&step("xor", &["eax", "rax"]))
            .expect("alias self-xor decodes")
            .expect("aliases name the same register");
        assert_eq!(alias.target, "rax");
        assert_eq!(alias.idiom, ZeroingIdiom::SelfXor);

        let mov = decode_zeroing_step(&step("mov", &["r11", "0x000"]))
            .expect("mov zero decodes")
            .expect("mov zero is zeroing");
        assert_eq!(mov.idiom, ZeroingIdiom::MoveZero);
        assert_eq!(mov.target, "r11");
        assert!(!mov.writes_flags);

        let movq = decode_zeroing_step(&step("movq", &["r11", "0"]))
            .expect("movq zero decodes")
            .expect("movq zero is zeroing");
        assert_eq!(movq.idiom, ZeroingIdiom::MoveZero);

        let different = decode_zeroing_step(&step("xor", &["rax", "rbx"]))
            .expect("ordinary xor is well formed");
        assert!(different.is_none());
        let nonzero =
            decode_zeroing_step(&step("mov", &["rax", "4"])).expect("nonzero mov is well formed");
        assert!(nonzero.is_none());

        let and_zero = decode_zeroing_step(&step("and", &["r11", "0"]))
            .expect("and-zero decodes")
            .expect("and-zero is zeroing");
        assert_eq!(and_zero.idiom, ZeroingIdiom::AndZero);
        assert_eq!(and_zero.target, "r11");
        assert!(and_zero.writes_flags);
        assert!(and_zero.idiom.clears_carry());

        let and_nonzero = decode_zeroing_step(&step("and", &["r11", "0xff"]))
            .expect("nonzero and is well formed");
        assert!(and_nonzero.is_none());
        let and_regs = decode_zeroing_step(&step("and", &["rcx", "rcx"]))
            .expect("self-and is not a zeroing idiom");
        assert!(and_regs.is_none());

        let self_sub = decode_zeroing_step(&step("sub", &["r11", "r11"]))
            .expect("self-sub decodes")
            .expect("self-sub is zeroing");
        assert_eq!(self_sub.idiom, ZeroingIdiom::SelfSub);
        assert_eq!(self_sub.target, "r11");
        assert!(self_sub.writes_flags);
        let sub_diff = decode_zeroing_step(&step("sub", &["rdx", "rbx"]))
            .expect("ordinary sub is well formed");
        assert!(sub_diff.is_none());
    }

    #[test]
    fn zeroing_decoder_refuses_malformed_candidates() {
        let one_operand =
            decode_zeroing_step(&step("xor", &["rax"])).expect_err("one-operand xor is ambiguous");
        assert_eq!(
            one_operand.class(),
            ScheduleObligationClass::UnsupportedSemantics
        );
        assert!(matches!(
            one_operand,
            TransitionRefusal::AmbiguousZeroing { .. }
        ));
        let weird = decode_zeroing_step(&step("xor", &["rax", "@bad"]))
            .expect_err("unparseable operand is ambiguous");
        assert!(matches!(weird, TransitionRefusal::AmbiguousZeroing { .. }));
        let three = decode_zeroing_step(&step("mov", &["rax", "0", "extra"]))
            .expect_err("three-operand mov is ambiguous");
        assert!(matches!(three, TransitionRefusal::AmbiguousZeroing { .. }));
    }

    #[test]
    fn composition_is_deterministic_and_records_discharged_obligations() {
        let steps = vec![
            step("xor", &["r15", "r15"]),
            step("adc", &["r14", "0x0"]),
            step("mov", &["r14", "r13"]),
            step("add", &["rsi", "0x8"]),
        ];
        let first = compose_transitions("x86", &steps).expect("fixture composes");
        let second = compose_transitions("x86", &steps).expect("fixture composes");
        assert_eq!(first, second);
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.transitions.len(), 4);
        assert_eq!(
            first.final_state[&StateAtom::register("r15")],
            SymbolicTerm::Zero
        );
        assert_eq!(
            first.final_state[&StateAtom::register("r14")],
            SymbolicTerm::Initial(StateAtom::register("r13"))
        );
        assert!(first
            .discharged
            .iter()
            .any(|obligation| obligation.class == ScheduleObligationClass::FlagOrCarry));
        assert!(first
            .discharged
            .iter()
            .any(|obligation| obligation.class == ScheduleObligationClass::RegisterReadWrite));
    }

    #[test]
    fn composition_refuses_nonlinear_control_flow_and_unmodelled_steps() {
        let nonlinear =
            compose_transitions("x86", &[step("mul", &["r10"])]).expect_err("mul is nonlinear");
        assert!(matches!(nonlinear, TransitionRefusal::NonLinearTerm { .. }));
        assert_eq!(
            nonlinear.class(),
            ScheduleObligationClass::UnsupportedSemantics
        );
        let branch = compose_transitions("x86", &[step("jbe", &["0x6b"])])
            .expect_err("branch is control flow");
        assert!(matches!(branch, TransitionRefusal::ControlFlow { .. }));
        assert_eq!(branch.class(), ScheduleObligationClass::ControlFlow);
        let unsupported =
            compose_transitions("x86", &[step("hlt", &[])]).expect_err("hlt is unmodelled");
        assert!(matches!(
            unsupported,
            TransitionRefusal::UnsupportedSemantics { .. }
        ));
        let arm = compose_transitions("arm", &[step("mov", &["x0", "x1"])])
            .expect_err("only x86 decoded transitions are modelled");
        assert!(matches!(
            arm,
            TransitionRefusal::UnsupportedArchitecture { .. }
        ));
    }
}
