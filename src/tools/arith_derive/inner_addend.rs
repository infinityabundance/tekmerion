//! Derive where the destination limb enters the inner accumulator relation from
//! the decoded loop code shape (T11.71.1b, T11.72.8).
//!
//! The `madd` family has two code shapes for the per-pass destination limb, and
//! they place the limb in different parts of the conservation:
//!
//! * **loads-destination** -- the pass loads the destination limb into an
//!   accumulator register and adds it with carry before the products
//!   (AArch64 `ldr x8, [x1, x9, lsl #3]` then `adds`/`adcs`/`adc`).  The pass
//!   accumulator starts at `carried + z[i]`, so the accumulator relation carries
//!   a `val (read (memory ... z+8i))` addend.
//! * **stores-at-end** -- the pass accumulates only into registers and adds the
//!   destination limb at the store (x86 `add qword ptr [rsi], r13` at the inner
//!   end).  The pass accumulator has no destination addend; the limb enters the
//!   conservation at the store, not in the pass relation.
//!
//! ## Contribution provenance
//!
//! A binary "a memory operand reaches an accumulator" flag cannot tell three
//! mathematically different steps apart:
//!
//! ```text
//! add r13, [rsi]   adds the destination limb   (accumulate from destination)
//! add r13, [rcx]   adds a source operand       (accumulate from source)
//! mov r13, [rsi]   replaces the accumulator    (introduce, not accumulate)
//! ```
//!
//! nor can it tell a read-modify-write from an overwrite:
//!
//! ```text
//! add [rsi], r13   read-modify-write: the previous destination value survives
//! mov [rsi], r13   overwrite: it does not
//! ```
//!
//! The classifier therefore produces a typed [`Contribution`] (origin, weight,
//! state, phase, dependencies) and a [`ContributionEffect`], from the decoded
//! instruction semantics:
//!
//!  * **origin** -- the frame the memory operand addresses, by its base
//!    register.  [`MemoryFrames`] supplies the destination frame pointer and the
//!    source-frame pointers; an operand addressed through the destination base is
//!    [`ValueOrigin::DestinationFrame`], through a source base
//!    [`ValueOrigin::SourceFrame`].
//!  * **effect**:
//!    * [`ContributionEffect::Introduce`] -- a pure load (or move) reads a frame
//!      limb into an accumulator register and defines it;
//!    * [`ContributionEffect::Accumulate`] -- an add/sub form accumulates into an
//!      accumulator register, whether from a frame limb or from a register;
//!    * [`ContributionEffect::Transfer`] -- a register-to-register move into an
//!      accumulator;
//!    * [`ContributionEffect::Replace`] -- a store overwrites a frame limb: the
//!      write's value expression does not reference the previous memory value;
//!    * [`ContributionEffect::Emit`] -- a read-modify-write stores the
//!      accumulator into a frame limb: the write's value expression references
//!      the previous memory value, so the destination limb survives.
//!
//! The read-modify-write / overwrite split is decided by the decoded write's
//! value expression: the accumulating ALU forms define `dest := dest OP src`
//! (the expression reads `dest`), while a move/store defines `dest := src` (it
//! does not).
//!
//! A loop that loads the destination limb into the accumulator is
//! [`InnerAccumulatorAddend::LoadsDestination`] even if it also stores at the
//! end (the ARM shape does both).  A loop that accumulates only into registers
//! and emits the accumulator into the destination limb at the end is
//! [`InnerAccumulatorAddend::StoresAtEnd`].  A loop that does neither is refused
//! by name; nothing defaults to an ISA-shaped guess.

use crate::tools::derive::{instruction_effects, Step};

use super::positional::StateRoleMap;

/// Where the destination limb enters the inner accumulator relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InnerAccumulatorAddend {
    /// The loop loads the destination limb into the accumulator before the pass
    /// (the ARM shape): the relation carries a memory-read addend.
    LoadsDestination,
    /// The loop accumulates only into registers and adds the destination limb at
    /// the store (the x86 shape): the pass accumulator has no addend.
    StoresAtEnd,
}

/// A decoded machine-state identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StateId(pub u32);

/// A decoded loop-phase identifier (prologue, inner body, epilogue).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhaseId(pub u32);

/// A decoded-fact identifier: the instruction fact a contribution depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FactId(pub u32);

/// The radix weight a contribution carries: `(2^limb_bits)^exponent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadixWeight {
    /// Bit width of one radix limb (64 for a 64-bit bignum limb).
    pub limb_bits: u32,
    /// The limb exponent; the weight is `(2^limb_bits)^exponent`.
    pub exponent: u32,
}

impl RadixWeight {
    /// The base limb weight; the enclosing pass summation supplies the outer
    /// weight, so a single decoded step carries exponent zero.
    pub const fn limb(exponent: u32) -> RadixWeight {
        RadixWeight {
            limb_bits: 64,
            exponent,
        }
    }
}

/// Where a contribution's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueOrigin {
    /// A memory limb addressed through the destination frame pointer.
    DestinationFrame,
    /// A memory limb addressed through a source-frame pointer.
    SourceFrame,
    /// An accumulator register (a register-only step).
    Accumulator,
    /// An immediate (a register-only step whose source is a constant).
    Immediate,
}

/// What a step does to the value it touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContributionEffect {
    /// A pure load or move defines an accumulator register from a frame limb.
    Introduce,
    /// An add/sub form accumulates into an accumulator register.
    Accumulate,
    /// A register-to-register move defines an accumulator register.
    Transfer,
    /// A store overwrites a frame limb (the previous value does not survive).
    Replace,
    /// A read-modify-write emits the accumulator into a frame limb (the previous
    /// value survives).
    Emit,
}

/// A typed contribution of one decoded step to the inner accumulator relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    /// The frame (or register file) the contributed value comes from.
    pub origin: ValueOrigin,
    /// The radix weight of the contributed limb.
    pub weight: RadixWeight,
    /// The decoded state the contribution is read in.
    pub state: StateId,
    /// The decoded loop phase the step belongs to.
    pub phase: PhaseId,
    /// The decoded facts the contribution depends on.
    pub dependencies: Vec<FactId>,
}

/// A contribution together with the effect the step has on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepContribution {
    pub effect: ContributionEffect,
    pub contribution: Contribution,
}

/// The decoded state and phase a step is classified in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContributionContext {
    pub state: StateId,
    pub phase: PhaseId,
}

/// The frame pointers the classifier distinguishes.
///
/// `destination` is the register holding the destination array base; `sources`
/// are the registers holding source-array bases.  A memory operand addressed
/// through `destination` contributes the destination limb; one addressed
/// through a source is a source operand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryFrames {
    pub destination: Option<String>,
    pub sources: Vec<String>,
}

impl MemoryFrames {
    /// An empty frame set: no memory operand can be attributed to a frame.
    pub fn empty() -> MemoryFrames {
        MemoryFrames::default()
    }

    /// Frames with only a destination pointer.
    pub fn with_destination(destination: impl Into<String>) -> MemoryFrames {
        MemoryFrames {
            destination: Some(canonical_register(&destination.into())),
            sources: Vec::new(),
        }
    }

    /// Add a source-frame pointer.
    pub fn with_source(mut self, source: impl Into<String>) -> MemoryFrames {
        self.sources.push(canonical_register(&source.into()));
        self
    }

    /// Build the frames from a decoded role map: the array role with a captured
    /// original value is the destination; the read-only roles with a preserved
    /// source value are the sources.
    pub fn from_roles(roles: &StateRoleMap) -> MemoryFrames {
        let mut destination = None;
        let mut sources = Vec::new();
        for array in roles.arrays.values() {
            let register = canonical_register(&array.register);
            if array.original.is_some() {
                destination = Some(register);
            } else if array.source_value.is_some() {
                sources.push(register);
            }
        }
        MemoryFrames {
            destination,
            sources,
        }
    }

    fn origin_of(&self, memory_operand: &str) -> Option<ValueOrigin> {
        let base = memory_base(memory_operand)?;
        if self.destination.as_deref() == Some(base.as_str()) {
            Some(ValueOrigin::DestinationFrame)
        } else if self.sources.iter().any(|source| source == &base) {
            Some(ValueOrigin::SourceFrame)
        } else {
            None
        }
    }
}

/// Why the accumulator addend could not be placed from the decoded shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InnerAddendRefusal {
    /// No accumulator register was supplied to classify against.
    NoAccumulator,
    /// A decoded instruction has no modelled effect, so the write set is
    /// unknown and the shape cannot be attributed.
    UnknownSemantics(String),
    /// A declared instruction index (1-based) lies outside the decoded stream.
    InstructionIndexOutOfRange { index: usize, len: usize },
    /// The decoded loop neither loads the destination limb into the accumulator
    /// nor emits the accumulator into memory.
    UnrecognizedShape,
}

impl std::fmt::Display for InnerAddendRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InnerAddendRefusal::NoAccumulator => {
                write!(f, "no accumulator register was supplied")
            }
            InnerAddendRefusal::UnknownSemantics(mnemonic) => {
                write!(f, "unknown semantics: {mnemonic}")
            }
            InnerAddendRefusal::InstructionIndexOutOfRange { index, len } => write!(
                f,
                "instruction index {index} is outside the decoded stream of {len} step(s)"
            ),
            InnerAddendRefusal::UnrecognizedShape => write!(
                f,
                "the decoded loop neither loads the destination into the accumulator \
                 nor emits the accumulator at the end"
            ),
        }
    }
}

impl std::error::Error for InnerAddendRefusal {}

/// Canonicalise an operand spelling for register comparison.
fn canonical_register(token: &str) -> String {
    let token = token.trim().trim_start_matches('%').to_ascii_lowercase();
    // AArch64 `wN` names `xN`.
    if let Some(digits) = token.strip_prefix('w') {
        if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return format!("x{digits}");
        }
    }
    token
}

/// A memory operand in either decoded syntax (`[..]` AArch64/Intel, `(..)`
/// AT&T).
fn is_memory_operand(operand: &str) -> bool {
    operand.contains('[') || operand.contains('(')
}

/// The base register a memory operand addresses.
///
/// The bracket/parenthesis content is scanned left to right; the first
/// register-like token is the base:
///
/// ```text
/// [rsi]                 -> rsi
/// qword ptr [rsi + 8]   -> rsi
/// [rsi + rcx*8]         -> rsi
/// [x1, x9, lsl #3]      -> x1
/// (%rsi,%rcx,8)         -> rsi
/// ```
///
/// Addressing keywords and immediates are skipped; an operand with no base
/// register (a bare immediate address) yields `None`.
fn memory_base(operand: &str) -> Option<String> {
    let lowered = operand.trim().to_ascii_lowercase();
    let (open, close) = match (lowered.find('['), lowered.find('(')) {
        (Some(open), _) => (open, ']'),
        (None, Some(open)) => (open, ')'),
        (None, None) => return None,
    };
    let rest = &lowered[open + 1..];
    let end = rest.find(close)?;
    for raw in rest[..end]
        .split(|c: char| c == ',' || c == '+' || c == '-' || c == '*' || c.is_ascii_whitespace())
    {
        let token = raw.trim();
        if token.is_empty() || token.starts_with('#') || token.starts_with("0x") {
            continue;
        }
        if matches!(
            token,
            "lsl" | "lsr" | "asr" | "ror" | "ptr" | "qword" | "dword" | "word" | "byte"
        ) {
            continue;
        }
        if token
            .bytes()
            .next()
            .map(|byte| byte.is_ascii_alphabetic())
            .unwrap_or(false)
        {
            return Some(canonical_register(token));
        }
    }
    None
}

/// Whether the decoded instruction is a pure load or move (as opposed to an
/// accumulating add/sub form).
fn is_plain_load(mnemonic: &str) -> bool {
    let mnemonic = mnemonic.to_ascii_lowercase();
    mnemonic.starts_with("ldr")
        || mnemonic.starts_with("ldur")
        || mnemonic.starts_with("ldar")
        || mnemonic.starts_with("ldax")
        || matches!(mnemonic.as_str(), "ldp" | "ldnp" | "ldpsw")
        || matches!(mnemonic.as_str(), "mov" | "movz" | "movk" | "movn")
        || mnemonic.starts_with("movabs")
        || mnemonic.starts_with("movzx")
        || mnemonic.starts_with("movsx")
        || mnemonic.starts_with("movsxd")
}

/// Whether the decoded instruction's write value expression references the
/// previous memory value.
///
/// The accumulating ALU forms are decoded as `dest := dest OP src`, so their
/// value expression reads `dest`; a move or store is `dest := src` and does not.
fn write_combines_with_previous(mnemonic: &str) -> bool {
    matches!(
        mnemonic.to_ascii_lowercase().as_str(),
        "add"
            | "adc"
            | "sub"
            | "sbb"
            | "and"
            | "or"
            | "xor"
            | "adcx"
            | "adox"
            | "neg"
            | "inc"
            | "dec"
            | "not"
            | "shl"
            | "shr"
            | "sar"
            | "sal"
            | "rol"
            | "ror"
            | "rcl"
            | "rcr"
            | "btr"
            | "btc"
            | "bts"
            | "adds"
            | "adcs"
            | "subs"
            | "sbcs"
            | "ands"
            | "orrs"
            | "eors"
            | "bics"
    )
}

fn is_x86(arch: &str) -> bool {
    matches!(arch, "x86" | "x86_64" | "x86-64")
}

/// AT&T spellings start operands with `%`/`$`/`(`, or contain `(%`.
fn is_att_syntax(step: &Step) -> bool {
    step.operands.iter().any(|operand| {
        let operand = operand.trim_start();
        operand.starts_with('%')
            || operand.starts_with('$')
            || operand.starts_with('(')
            || operand.contains("(%")
    })
}

fn names_accumulator(operand: &str, accumulator: &[String]) -> bool {
    let token = canonical_register(operand);
    accumulator.iter().any(|register| register == &token)
}

fn is_immediate(operand: &str) -> bool {
    let token = operand.trim().trim_start_matches('$');
    token.starts_with('#')
        || token.starts_with("0x")
        || token
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_digit())
}

/// Classify one decoded step as a contribution to the accumulator relation.
///
/// The result is `Ok(None)` when the step neither touches an accumulator nor a
/// classified frame, and a named refusal when the step's semantics are not
/// modelled.  The destination/source split uses the memory operand's base
/// register against [`MemoryFrames`]; the read-modify-write/overwrite split uses
/// the decoded write value expression.
pub fn classify_contribution(
    step: &Step,
    frames: &MemoryFrames,
    accumulator: &[String],
    arch: &str,
    context: ContributionContext,
) -> Result<Option<StepContribution>, InnerAddendRefusal> {
    let effects = instruction_effects(step, arch)
        .map_err(|error| InnerAddendRefusal::UnknownSemantics(error.to_string()))?;

    let accumulator: Vec<String> = accumulator.iter().map(|r| canonical_register(r)).collect();
    let accumulator_written = effects
        .registers
        .iter()
        .any(|register| names_accumulator(register, &accumulator));

    // The memory operand an instruction writes, if any.
    let written_memory: Option<&str> = if effects.writes_memory {
        if is_x86(arch) {
            let index = if is_att_syntax(step) {
                step.operands.len().checked_sub(1)
            } else {
                Some(0)
            };
            index
                .and_then(|index| step.operands.get(index))
                .map(String::as_str)
                .filter(|operand| is_memory_operand(operand))
        } else {
            step.operands
                .iter()
                .find(|operand| operand.contains('['))
                .map(String::as_str)
        }
    } else {
        None
    };

    // `lea` names memory but computes an address; it reads no data, so its
    // bracketed operand is not a frame read.
    let is_address_computation = step.mnemonic.eq_ignore_ascii_case("lea");
    let memory_reads: Vec<&str> = if is_address_computation {
        Vec::new()
    } else {
        step.operands
            .iter()
            .map(String::as_str)
            .filter(|operand| is_memory_operand(operand))
            .filter(|operand| Some(*operand) != written_memory)
            .collect()
    };

    let value_operands: Vec<&str> = step
        .operands
        .iter()
        .map(String::as_str)
        .filter(|operand| !is_memory_operand(operand))
        .collect();
    let source_operands: Vec<&str> = value_operands.iter().copied().skip(1).collect();

    let make = |origin: ValueOrigin, effect: ContributionEffect| StepContribution {
        effect,
        contribution: Contribution {
            origin,
            weight: RadixWeight::limb(0),
            state: context.state,
            phase: context.phase,
            dependencies: vec![FactId(step.index as u32)],
        },
    };

    // A destination that is an accumulator register: the step reads a frame
    // limb (or only registers) and writes the accumulator.
    if !effects.writes_memory && accumulator_written {
        for memory in &memory_reads {
            if let Some(origin) = frames.origin_of(memory) {
                let effect = if is_plain_load(&step.mnemonic) {
                    ContributionEffect::Introduce
                } else {
                    ContributionEffect::Accumulate
                };
                return Ok(Some(make(origin, effect)));
            }
        }
        // A memory-reading step whose base is not a classified frame cannot be
        // placed; it is not a register-only transfer.
        if !memory_reads.is_empty() {
            return Ok(None);
        }
        let origin = if !source_operands.is_empty()
            && source_operands.iter().all(|operand| is_immediate(operand))
        {
            ValueOrigin::Immediate
        } else {
            ValueOrigin::Accumulator
        };
        let effect = if is_plain_load(&step.mnemonic) {
            ContributionEffect::Transfer
        } else {
            ContributionEffect::Accumulate
        };
        return Ok(Some(make(origin, effect)));
    }

    // A memory write: the destination is a frame limb and the step stores the
    // accumulator into it.  Read-modify-write versus overwrite is decided by the
    // write's value expression.
    if let Some(memory) = written_memory {
        if let Some(origin) = frames.origin_of(memory) {
            let stores_accumulator = value_operands
                .iter()
                .any(|operand| names_accumulator(operand, &accumulator));
            if stores_accumulator {
                let effect = if write_combines_with_previous(&step.mnemonic) {
                    ContributionEffect::Emit
                } else {
                    ContributionEffect::Replace
                };
                return Ok(Some(make(origin, effect)));
            }
        }
    }

    Ok(None)
}

/// Classify the per-pass destination-limb placement from the decoded body.
///
/// The three ranges are 1-based, inclusive step numbers exactly as the emitter's
/// [`super::BodyDecomposition`] states them.  An index outside the decoded
/// stream is a named refusal, not a skip; an instruction with no modelled effect
/// is a named refusal rather than an unknown write set.
pub fn derive_inner_addend(
    steps: &[Step],
    prologue: (usize, usize),
    inner: (usize, usize),
    epilogue: (usize, usize),
    accumulator: &[String],
    frames: &MemoryFrames,
    arch: &str,
) -> Result<InnerAccumulatorAddend, InnerAddendRefusal> {
    if accumulator.is_empty() {
        return Err(InnerAddendRefusal::NoAccumulator);
    }
    let mut loads = false;
    let mut stores = false;
    for (phase, range) in [(0u32, prologue), (1, inner), (2, epilogue)] {
        let (lo, hi) = range;
        if lo > hi {
            continue;
        }
        for abs in lo..=hi {
            if abs == 0 || abs > steps.len() {
                return Err(InnerAddendRefusal::InstructionIndexOutOfRange {
                    index: abs,
                    len: steps.len(),
                });
            }
            let step = &steps[abs - 1];
            let context = ContributionContext {
                state: StateId(phase),
                phase: PhaseId(phase),
            };
            let Some(record) = classify_contribution(step, frames, accumulator, arch, context)?
            else {
                continue;
            };
            match (record.effect, record.contribution.origin) {
                // The destination limb enters the accumulator: a load/accumulate
                // of the destination frame into an accumulator register.
                (
                    ContributionEffect::Introduce | ContributionEffect::Accumulate,
                    ValueOrigin::DestinationFrame,
                ) => loads = true,
                // The accumulator is emitted into the destination limb at a
                // read-modify-write store: the destination value survives.
                (ContributionEffect::Emit, ValueOrigin::DestinationFrame) => stores = true,
                _ => {}
            }
        }
    }
    match (loads, stores) {
        (true, _) => Ok(InnerAccumulatorAddend::LoadsDestination),
        (false, true) => Ok(InnerAccumulatorAddend::StoresAtEnd),
        (false, false) => Err(InnerAddendRefusal::UnrecognizedShape),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step {
            index,
            mnemonic: mnemonic.to_string(),
            operands: operands.iter().map(|s| s.to_string()).collect(),
            raw: String::new(),
            address: index as i64 * 4,
        }
    }

    fn acc() -> Vec<String> {
        vec!["r13".to_string(), "r14".to_string(), "r15".to_string()]
    }

    fn context() -> ContributionContext {
        ContributionContext {
            state: StateId(0),
            phase: PhaseId(0),
        }
    }

    fn classify(
        mnemonic: &str,
        operands: &[&str],
        frames: &MemoryFrames,
    ) -> Option<StepContribution> {
        classify_contribution(
            &step(0, mnemonic, operands),
            frames,
            &acc(),
            "x86",
            context(),
        )
        .expect("the step is modelled")
    }

    #[test]
    fn adding_the_destination_limb_accumulates_from_the_destination_frame() {
        let frames = MemoryFrames::with_destination("rsi").with_source("rcx");
        let record = classify("add", &["r13", "qword ptr [rsi]"], &frames).unwrap();
        assert_eq!(record.effect, ContributionEffect::Accumulate);
        assert_eq!(record.contribution.origin, ValueOrigin::DestinationFrame);
    }

    #[test]
    fn adding_a_source_operand_accumulates_from_the_source_frame() {
        let frames = MemoryFrames::with_destination("rsi").with_source("rcx");
        let record = classify("add", &["r13", "qword ptr [rcx]"], &frames).unwrap();
        assert_eq!(record.effect, ContributionEffect::Accumulate);
        assert_eq!(record.contribution.origin, ValueOrigin::SourceFrame);
    }

    #[test]
    fn moving_from_the_destination_introduces_rather_than_accumulates() {
        let frames = MemoryFrames::with_destination("rsi").with_source("rcx");
        let record = classify("mov", &["r13", "qword ptr [rsi]"], &frames).unwrap();
        assert_eq!(record.effect, ContributionEffect::Introduce);
        assert_eq!(record.contribution.origin, ValueOrigin::DestinationFrame);
    }

    #[test]
    fn a_read_modify_write_store_emits_the_accumulator() {
        let frames = MemoryFrames::with_destination("rsi");
        let record = classify("add", &["qword ptr [rsi]", "r13"], &frames).unwrap();
        assert_eq!(record.effect, ContributionEffect::Emit);
        assert_eq!(record.contribution.origin, ValueOrigin::DestinationFrame);
    }

    #[test]
    fn an_overwriting_store_replaces_the_limb() {
        let frames = MemoryFrames::with_destination("rsi");
        let record = classify("mov", &["qword ptr [rsi]", "r13"], &frames).unwrap();
        assert_eq!(record.effect, ContributionEffect::Replace);
        assert_eq!(record.contribution.origin, ValueOrigin::DestinationFrame);
    }

    #[test]
    fn the_five_forms_have_distinct_classifications() {
        let frames = MemoryFrames::with_destination("rsi").with_source("rcx");
        let add_destination = classify("add", &["r13", "qword ptr [rsi]"], &frames).unwrap();
        let add_source = classify("add", &["r13", "qword ptr [rcx]"], &frames).unwrap();
        let mov_destination = classify("mov", &["r13", "qword ptr [rsi]"], &frames).unwrap();
        let rmw_store = classify("add", &["qword ptr [rsi]", "r13"], &frames).unwrap();
        let overwrite_store = classify("mov", &["qword ptr [rsi]", "r13"], &frames).unwrap();
        let distinct = |a: &StepContribution, b: &StepContribution| {
            (a.effect, a.contribution.origin) != (b.effect, b.contribution.origin)
        };
        assert!(distinct(&add_destination, &add_source));
        assert!(distinct(&add_destination, &mov_destination));
        assert!(distinct(&add_source, &mov_destination));
        assert!(distinct(&rmw_store, &overwrite_store));
    }

    #[test]
    fn a_load_into_the_accumulator_carries_a_memory_addend() {
        // The ARM prologue: `ldr x8, [x1, x9, lsl #3]` into the high word.
        let steps = vec![
            step(0, "ldr", &["x8", "[x1, x9, lsl #3]"]),
            step(1, "adds", &["x6", "x6", "x8"]),
            step(2, "str", &["x6", "[x1, x9, lsl #3]"]),
        ];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (2, 2),
                (3, 3),
                &["x6".to_string(), "x7".to_string(), "x8".to_string()],
                &MemoryFrames::with_destination("x1"),
                "arm"
            ),
            Ok(InnerAccumulatorAddend::LoadsDestination)
        );
    }

    #[test]
    fn a_store_of_the_accumulator_at_the_end_has_no_addend() {
        // The x86 body: accumulate registers, then `add qword ptr [rsi], r13`.
        let steps = vec![
            step(0, "add", &["r13", "rax"]),
            step(1, "adc", &["r14", "rdx"]),
            step(2, "adc", &["r15", "0x0"]),
            step(3, "add", &["qword ptr [rsi]", "r13"]),
        ];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 3),
                (4, 4),
                &acc(),
                &MemoryFrames::with_destination("rsi"),
                "x86"
            ),
            Ok(InnerAccumulatorAddend::StoresAtEnd)
        );
    }

    #[test]
    fn a_loop_with_neither_access_is_refused_by_name() {
        let steps = vec![step(0, "add", &["r13", "rax"])];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (1, 1),
                &acc(),
                &MemoryFrames::empty(),
                "x86"
            ),
            Err(InnerAddendRefusal::UnrecognizedShape)
        );
    }

    #[test]
    fn no_accumulator_is_refused_by_name() {
        let steps = vec![step(0, "add", &["qword ptr [rsi]", "r13"])];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (1, 1),
                &[],
                &MemoryFrames::with_destination("rsi"),
                "x86"
            ),
            Err(InnerAddendRefusal::NoAccumulator)
        );
    }

    #[test]
    fn an_unmodelled_instruction_is_refused_by_name() {
        let steps = vec![step(0, "frobnicate", &["r13", "r14"])];
        assert!(matches!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (1, 1),
                &acc(),
                &MemoryFrames::empty(),
                "x86"
            ),
            Err(InnerAddendRefusal::UnknownSemantics(_))
        ));
    }

    #[test]
    fn an_out_of_range_instruction_index_is_refused_by_name() {
        let steps = vec![step(0, "add", &["r13", "rax"])];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 2),
                (1, 1),
                &acc(),
                &MemoryFrames::empty(),
                "x86"
            ),
            Err(InnerAddendRefusal::InstructionIndexOutOfRange { index: 2, len: 1 })
        );
        // The refusal names the index.
        let refusal = InnerAddendRefusal::InstructionIndexOutOfRange { index: 2, len: 1 };
        assert!(refusal.to_string().contains("index 2"));
    }

    #[test]
    fn a_lea_naming_memory_is_not_a_load_into_the_accumulator() {
        // `lea` computes an address; it must not be read as a destination load.
        let frames = MemoryFrames::with_destination("rsi").with_source("rcx");
        let record = classify("lea", &["r13", "[rcx + rax*8]"], &frames).unwrap();
        assert_ne!(record.contribution.origin, ValueOrigin::SourceFrame);
        assert_ne!(record.contribution.origin, ValueOrigin::DestinationFrame);
        let steps = vec![step(0, "lea", &["r13", "[rcx + rax*8]"])];
        assert_eq!(
            derive_inner_addend(&steps, (1, 1), (1, 1), (1, 1), &acc(), &frames, "x86"),
            Err(InnerAddendRefusal::UnrecognizedShape)
        );
    }

    #[test]
    fn a_load_that_still_stores_at_the_end_is_loads_destination() {
        // The ARM shape does both; the load dominates the classification.
        let steps = vec![
            step(0, "ldr", &["x8", "[x1, x9, lsl #3]"]),
            step(1, "str", &["x6", "[x1, x9, lsl #3]"]),
        ];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (2, 2),
                &["x6".to_string(), "x7".to_string(), "x8".to_string()],
                &MemoryFrames::with_destination("x1"),
                "arm"
            ),
            Ok(InnerAccumulatorAddend::LoadsDestination)
        );
    }

    #[test]
    fn an_overwriting_store_is_not_a_stores_at_end_shape() {
        // `mov [rsi], r13` does not preserve the destination limb.
        let steps = vec![step(0, "mov", &["qword ptr [rsi]", "r13"])];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (1, 1),
                &acc(),
                &MemoryFrames::with_destination("rsi"),
                "x86"
            ),
            Err(InnerAddendRefusal::UnrecognizedShape)
        );
    }

    #[test]
    fn a_source_operand_load_does_not_count_as_the_destination() {
        // `add r13, [rcx]` adds a source operand, not the destination limb.
        let steps = vec![step(0, "add", &["r13", "qword ptr [rcx]"])];
        assert_eq!(
            derive_inner_addend(
                &steps,
                (1, 1),
                (1, 1),
                (1, 1),
                &acc(),
                &MemoryFrames::with_destination("rsi").with_source("rcx"),
                "x86"
            ),
            Err(InnerAddendRefusal::UnrecognizedShape)
        );
    }
}
