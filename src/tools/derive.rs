//! Derive the accumulating step set from carry dataflow.
//!
//! This module is deliberately blind to any proof script. [`derive_accumulate`]
//! accepts only the parsed machine-code step list and a mnemonic -> semantics
//! table. It has no file I/O, no network, no subprocess, and it cannot see a
//! tactic line, a state-name list, a hand-written accumulate list, or the name
//! of a curve or a theorem. The only inputs are the machine instructions and
//! what those instructions mean.
//!
//! An instruction participates in a carry chain when it computes `d = a +/- b`
//! (optionally plus/minus an incoming carry flag). Such a chain can only be
//! *used* if every carry-in it consumes was produced by an earlier flag write
//! and every carry-out it produces is consumed by a later flag read, so those
//! are the liveness conditions checked here. Two further rules matter:
//!
//!  * the instruction must read at least one real register: one whose sources
//!    are all zero registers or immediates is a carry *materialisation*
//!    (`ADC Xd, XZR, XZR`), not a digit sum.  A multiply-accumulate body that
//!    uses the materialisation as its high word re-admits it through
//!    [`is_top_word_carry_materialisation`] and its known accumulator set;
//!  * the instruction must either write a general-purpose register or be a
//!    *flag-only* add/sub form (`CMP`/`CMN`, or `ADCS`/`SBCS` to `XZR`), and a
//!    flag-only form is a link only if its carry-out is read as a carry-*in* by
//!    a later add/sub that does write a register;
//!  * a flag-only add/sub is itself excluded when it has no real register
//!    source, because then it constrains no word at all.
//!
//! `SP` as a destination is neither a value write for accumulation nor a
//! flag-only form, so it is excluded.
//!
//! The result is a sorted list of 1-based step numbers, matching the numbering
//! the ARM simulation uses (instruction 1 is the first word in the ELF `.text`).

use std::collections::{BTreeMap, BTreeSet};

/// One machine-code instruction, as parsed from an ELF disassembly.
///
/// `index` is 1-based and follows program order. `operands` are lower-cased
/// and stripped but otherwise as the disassembler emitted them (memory
/// operands keep their brackets), so `x4`, `xzr`, `#0x1` and `[x1, #16]` are
/// all distinguishable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub index: usize,
    pub mnemonic: String,
    pub operands: Vec<String>,
    pub raw: String,
    pub address: i64,
}

impl Step {
    pub fn new(index: usize, mnemonic: &str, operands: Vec<String>) -> Step {
        Step {
            index,
            mnemonic: mnemonic.to_string(),
            operands,
            raw: String::new(),
            address: 0,
        }
    }
}

/// The arithmetic form an add/sub instruction takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Add,
    Sub,
}

/// What one mnemonic does to registers and the carry flag.
///
/// `form`          `Add`, `Sub` or `None` (not an add/sub form).
/// `dest`          operand index written, or `None` (flag-only compare).
/// `sources`       operand indices that are read as values.
/// `reads_carry`   consumes the incoming carry flag.
/// `writes_carry`  produces a carry flag.
/// `reads_flags`   consumes flags for a conditional operation or branch.
/// `self_carry_materialisation`
///                 the two-operand form `d = d +/- d +/- carry` copies the
///                 carry into `d` instead of summing two digits (x86 `ADC r,r`
///                 / `SBB r,r`).
/// `always_link`   a value-writing add/sub is a digit sum whether or not its
///                 carry-out is later read (the dead-carry top limb).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstructionSemantics {
    pub form: Option<Form>,
    pub dest: Option<usize>,
    pub sources: &'static [usize],
    pub reads_carry: bool,
    pub writes_carry: bool,
    pub reads_flags: bool,
    pub self_carry_materialisation: bool,
    pub always_link: bool,
}

/// A semantics entry that is not an add/sub form at all.
pub const NO_SEMANTICS: InstructionSemantics = InstructionSemantics {
    form: None,
    dest: None,
    sources: &[],
    reads_carry: false,
    writes_carry: false,
    reads_flags: false,
    self_carry_materialisation: false,
    always_link: false,
};

const fn sem(form: Form) -> InstructionSemantics {
    InstructionSemantics {
        form: Some(form),
        ..NO_SEMANTICS
    }
}

const fn with_dest(mut s: InstructionSemantics, dest: usize) -> InstructionSemantics {
    s.dest = Some(dest);
    s
}

const fn with_sources(
    mut s: InstructionSemantics,
    sources: &'static [usize],
) -> InstructionSemantics {
    s.sources = sources;
    s
}

const fn reads_carry(mut s: InstructionSemantics) -> InstructionSemantics {
    s.reads_carry = true;
    s
}

const fn writes_carry(mut s: InstructionSemantics) -> InstructionSemantics {
    s.writes_carry = true;
    s
}

const fn reads_flags(mut s: InstructionSemantics) -> InstructionSemantics {
    s.reads_flags = true;
    s
}

const fn self_materialising(mut s: InstructionSemantics) -> InstructionSemantics {
    s.self_carry_materialisation = true;
    s
}

const fn always_link(mut s: InstructionSemantics) -> InstructionSemantics {
    s.always_link = true;
    s
}

/// AArch64 add/sub-with-carry semantics.
///
/// Only the ARM64 add/sub-with-carry family is modelled here; every other
/// mnemonic is a non-candidate for accumulation. The table is data, not
/// policy: the policy (liveness, zero-register exclusions) lives in
/// [`derive_accumulate`].
pub fn default_semantics() -> BTreeMap<&'static str, InstructionSemantics> {
    let add2 = with_sources(with_dest(sem(Form::Add), 0), &[1, 2]);
    let sub2 = with_sources(with_dest(sem(Form::Sub), 0), &[1, 2]);
    let sub1 = with_sources(with_dest(sem(Form::Sub), 0), &[1]);
    let cmp2 = with_sources(sem(Form::Sub), &[0, 1]);
    let cmn2 = with_sources(sem(Form::Add), &[0, 1]);
    let mut m = BTreeMap::new();
    // d = a + b            (no carry in, writes C)
    m.insert("adds", writes_carry(add2));
    // d = a + b + C        (carry in; +S writes C out)
    m.insert("adcs", writes_carry(reads_carry(add2)));
    m.insert("adc", reads_carry(add2));
    // d = a - b            (no carry in, writes C)
    m.insert("subs", writes_carry(sub2));
    // d = a - b - C        (carry in; +S writes C out)
    m.insert("sbcs", writes_carry(reads_carry(sub2)));
    m.insert("sbc", reads_carry(sub2));
    // d = 0 - b - C        (the "negate with carry" forms)
    m.insert("ngcs", writes_carry(reads_carry(sub1)));
    m.insert("ngc", reads_carry(sub1));
    // flag-only probes: value written to XZR, so they never contribute a digit
    m.insert("cmp", writes_carry(cmp2));
    m.insert("cmn", writes_carry(cmn2));
    m.insert("ccmp", writes_carry(reads_flags(reads_carry(cmp2))));
    m.insert("ccmn", writes_carry(reads_flags(reads_carry(cmn2))));
    // Non-arithmetic flag writers: they matter only as chain boundaries.
    for name in ["ands", "orrs", "eors", "bics", "negs", "tst"] {
        m.insert(name, writes_carry(NO_SEMANTICS));
    }
    m
}

/// The documented meaning of the x86 CF flag after each arithmetic form.
///
/// Two differences from AArch64 are load-bearing.
///
///  1. The flag semantics are inverted for subtraction. On AArch64 the C flag
///     after SUBS/SBCS is "no borrow"; on x86 the CF flag after SUB/SBB/NEG/CMP
///     is "borrow". The accumulator relation has the same real shape on both,
///     but the meaning of its `carry_sN` bit is the opposite.
///  2. Every x86 ADD/SUB/ADC/SBB writes the flags unconditionally (there is no
///     `S` suffix). The two-operand form is `d = d +/- src`.
pub fn x86_cf_meaning() -> BTreeMap<&'static str, &'static str> {
    let mut m = BTreeMap::new();
    m.insert(
        "add",
        "carry (unsigned overflow): set iff val d + val s + c >= 2^64",
    );
    m.insert(
        "adc",
        "carry (unsigned overflow): set iff val d + val s + c >= 2^64",
    );
    m.insert("sub", "borrow: set iff val d < val s");
    m.insert("sbb", "borrow: set iff val d < val s + c");
    m.insert("neg", "borrow: set iff val d != 0");
    m.insert("cmp", "borrow: set iff val d < val s");
    m
}

/// x86-64 add/sub semantics, in Intel operand order (destination first).
///
/// This is the single canonical table. The instruction semantics do not depend on
/// the theorem being proved: `adc r,r` is `r + r + CF` (a doubling step) and is
/// **not** carry materialisation; only `sbb r,r` (`r - r - CF = -CF`) materialises
/// the flag. `bt`/`btr`/`btc`/`bts` set CF to the selected bit, so they are CF
/// writers (the carry consumer that follows them must be accumulated).
pub fn x86_semantics() -> BTreeMap<&'static str, InstructionSemantics> {
    let acc2 = with_sources(with_dest(sem(Form::Add), 0), &[0, 1]);
    let sbb2 = with_sources(with_dest(sem(Form::Sub), 0), &[0, 1]);
    let neg1 = with_sources(with_dest(sem(Form::Sub), 0), &[0]);
    let cmp2 = with_sources(sem(Form::Sub), &[0, 1]);
    let mut m = BTreeMap::new();
    // d = d + s
    m.insert("add", always_link(writes_carry(acc2)));
    // d = d + s + CF. `adc r,r` is 2r + CF, not a copy of CF.
    m.insert("adc", always_link(writes_carry(reads_carry(acc2))));
    // d = d - s
    m.insert("sub", always_link(writes_carry(sbb2)));
    // d = d - s - CF. `sbb r,r` is -CF: this is the carry-materialisation idiom.
    m.insert(
        "sbb",
        always_link(writes_carry(reads_carry(self_materialising(sbb2)))),
    );
    // d = 0 - d  (CF is the borrow, i.e. d != 0)
    m.insert("neg", always_link(writes_carry(neg1)));
    // flag-only forms: no value destination
    m.insert("cmp", writes_carry(cmp2));
    // CF-only writers that are not value adds/subs
    for name in ["stc", "clc", "cmc"] {
        m.insert(name, writes_carry(NO_SEMANTICS));
    }
    // Bit-test forms: CF := selected bit (BTR/BTC/BTS then mutate the bit).
    for name in ["bt", "btr", "btc", "bts"] {
        m.insert(name, writes_carry(NO_SEMANTICS));
    }
    // Logical forms clear CF (and OF), so they kill an earlier carry-out.
    for name in ["and", "or", "xor", "test"] {
        m.insert(name, writes_carry(NO_SEMANTICS));
    }
    // ADCX adds with carry, like ADC (d = d + s + CF); ADOX drives OF, not CF.
    m.insert("adcx", always_link(writes_carry(reads_carry(acc2))));
    // ADOX is the second carry chain: d = d + s + OF. It reads/writes OF (not
    // CF), so it is modelled as a flag reader that is *always* accumulated — the
    // dual-carry (ADCX/ADOX) routines need both chains' relations in the slice,
    // and the single-flag model must not silently drop the OF chain.
    m.insert("adox", always_link(writes_carry(reads_flags(acc2))));
    m
}

/// Mnemonics that consume flags without being add/sub forms.
const FLAG_READERS: &[&str] = &[
    "csel", "csinc", "csinv", "csneg", "cset", "csetm", "cinc", "cinv", "cneg",
];

/// Conditional-branch suffixes.
pub const COND_SUFFIXES: &[&str] = &[
    "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le",
    "al",
];

fn is_conditional_branch(mnemonic: &str) -> bool {
    match mnemonic.strip_prefix("b.") {
        Some(suffix) => COND_SUFFIXES.contains(&suffix),
        None => false,
    }
}

fn is_flag_writer(sem: &InstructionSemantics) -> bool {
    sem.writes_carry
}

fn is_flag_reader(mnemonic: &str, sem: &InstructionSemantics) -> bool {
    sem.reads_flags
        || sem.reads_carry
        || FLAG_READERS.contains(&mnemonic)
        || is_conditional_branch(mnemonic)
}

/// x86-64 general-purpose register names in all widths.
const X86_GPRS: &[&str] = &[
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "eax", "ebx", "ecx", "edx", "esi",
    "edi", "ebp", "esp", "ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "al", "ah", "bl", "bh",
    "cl", "ch", "dl", "dh", "sil", "dil", "bpl", "spl", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15", "r8d", "r9d", "r10d", "r11d", "r12d", "r13d", "r14d", "r15d", "r8w", "r9w",
    "r10w", "r11w", "r12w", "r13w", "r14w", "r15w", "r8b", "r9b", "r10b", "r11b", "r12b", "r13b",
    "r14b", "r15b",
];

/// True for a general-purpose register of either architecture.
///
/// AArch64: `x0..x30` / `w0..w30`; `xzr`/`wzr`/`sp`/`wsp` are not value
/// registers. x86-64: the 64/32/16/8-bit names of RAX..R15, with RSP excluded
/// for the same reason as SP. Memory operands (they contain `[`) and
/// immediates are excluded.
pub fn is_general_register(operand: &str) -> bool {
    if operand.is_empty() {
        return false;
    }
    if operand.contains('[') {
        return false;
    }
    if matches!(operand, "xzr" | "wzr" | "sp" | "wsp") {
        return false;
    }
    // AArch64
    if let Some(first) = operand.chars().next() {
        if first == 'x' || first == 'w' {
            let digits = &operand[1..];
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(n) = digits.parse::<u32>() {
                    if n <= 30 {
                        return true;
                    }
                }
            }
        }
    }
    // x86-64
    if !matches!(operand, "rsp" | "esp" | "sp" | "spl") && X86_GPRS.contains(&operand) {
        return true;
    }
    false
}

/// The architectural effects of one instruction, for write-set reasoning.
///
/// `registers` holds the general registers written, in canonical lower-case:
/// AArch64 `wN` names `xN`, and an x86 32/16/8-bit alias names its 64-bit
/// register.  The three flags record the non-register effects.  An instruction
/// that provably has none of them is an empty effect -- which is *not* what an
/// unmodelled instruction yields: that is [`UnsupportedSemantics`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InstructionEffects {
    /// General registers written (canonical names).
    pub registers: Vec<String>,
    /// The instruction writes architectural flags.
    pub writes_flags: bool,
    /// The instruction writes memory.
    pub writes_memory: bool,
    /// The instruction branches, calls or returns.
    pub control_flow: bool,
}

/// Why [`instruction_effects`] could not classify a step.
///
/// Modelled as an error so that "no known effects" can never be confused with
/// "effects not known": the caller must either model the mnemonic or fail
/// closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnsupportedSemantics {
    Mnemonic(String),
}

impl std::fmt::Display for UnsupportedSemantics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UnsupportedSemantics::Mnemonic(mnemonic) => {
                write!(f, "unknown semantics: {mnemonic}")
            }
        }
    }
}

impl std::error::Error for UnsupportedSemantics {}

/// The architectural registers an instruction writes.
///
/// A thin wrapper over [`instruction_effects`] that keeps only the register
/// set.  Unlike the pre-XCII.266 helper it cannot report an empty set for an
/// unknown mnemonic: the result is `Err`, and every caller handles it.
pub fn written_registers(step: &Step, arch: &str) -> Result<Vec<String>, UnsupportedSemantics> {
    instruction_effects(step, arch).map(|effects| effects.registers)
}

/// The complete typed effect of `step`, or an error naming an unmodelled
/// mnemonic.
///
/// The architecture is an explicit argument, not inferred from register
/// spelling.  Known mnemonics of both families are modelled; an unknown one is
/// [`UnsupportedSemantics::Mnemonic`], never an empty effect.
pub fn instruction_effects(
    step: &Step,
    arch: &str,
) -> Result<InstructionEffects, UnsupportedSemantics> {
    let arch = normalize_arch(arch);
    let mnemonic = canonical_mnemonic(&step.mnemonic, arch);
    if arch == "x86" {
        x86_effects(step, &mnemonic)
    } else {
        arm_effects(step, &mnemonic)
    }
}

fn normalize_arch(arch: &str) -> &'static str {
    if matches!(arch, "x86" | "x86_64" | "x86-64") {
        "x86"
    } else {
        "arm"
    }
}

fn x86_effects(step: &Step, mnemonic: &str) -> Result<InstructionEffects, UnsupportedSemantics> {
    let att = is_att_syntax(step);
    let destination = x86_destination(step, att);
    let dest_register = destination.and_then(|operand| canonical_effect_register(operand, "x86"));
    let dest_memory = destination.is_some_and(is_memory_operand);

    let read_write = |registers: Vec<String>, writes_flags: bool| InstructionEffects {
        registers,
        writes_flags,
        writes_memory: dest_memory,
        control_flow: false,
    };

    match mnemonic {
        // Two-operand ALU forms: destination only, flags, and possibly memory.
        "add" | "adc" | "sub" | "sbb" | "and" | "or" | "xor" | "adcx" | "adox" => {
            Ok(read_write(dest_register.into_iter().collect(), true))
        }
        // Flag-only compares: no register or memory write.
        "cmp" | "test" => Ok(InstructionEffects {
            writes_flags: true,
            ..Default::default()
        }),
        "mov" | "movzx" | "movsx" | "movsxd" => {
            Ok(read_write(dest_register.into_iter().collect(), false))
        }
        // LEA reads its memory operand; it does not write it.
        "lea" => Ok(InstructionEffects {
            registers: dest_register.into_iter().collect(),
            ..Default::default()
        }),
        "neg" | "inc" | "dec" => Ok(read_write(dest_register.into_iter().collect(), true)),
        // NOT writes its operand but leaves the flags alone.
        "not" => Ok(read_write(dest_register.into_iter().collect(), false)),
        "shl" | "shr" | "sar" | "sal" | "rol" | "ror" | "rcl" | "rcr" => {
            Ok(read_write(dest_register.into_iter().collect(), true))
        }
        // Double-precision shifts write their destination and the flags; the
        // shift count must be an immediate in the certified transition subset.
        "shld" | "shrd" => Ok(read_write(dest_register.into_iter().collect(), true)),
        // One-operand MUL/DIV write RDX:RAX.
        "mul" | "div" | "idiv" => Ok(InstructionEffects {
            registers: vec!["rax".to_string(), "rdx".to_string()],
            writes_flags: true,
            ..Default::default()
        }),
        "imul" => {
            let registers = if step.operands.len() <= 1 {
                vec!["rax".to_string(), "rdx".to_string()]
            } else {
                dest_register.into_iter().collect()
            };
            Ok(read_write(registers, true))
        }
        // MULX names its two destinations and leaves the flags unchanged.
        "mulx" => {
            let dests: [usize; 2] = if att { [1, 2] } else { [0, 1] };
            let registers = dests
                .iter()
                .filter_map(|&index| step.operands.get(index))
                .filter_map(|operand| canonical_effect_register(operand, "x86"))
                .collect();
            Ok(InstructionEffects {
                registers,
                ..Default::default()
            })
        }
        "push" => Ok(InstructionEffects {
            registers: vec!["rsp".to_string()],
            writes_memory: true,
            ..Default::default()
        }),
        "pop" => {
            let mut registers: Vec<String> = dest_register.into_iter().collect();
            registers.push("rsp".to_string());
            registers.dedup();
            Ok(InstructionEffects {
                registers,
                writes_memory: true,
                ..Default::default()
            })
        }
        "call" | "ret" => Ok(InstructionEffects {
            registers: vec!["rsp".to_string()],
            writes_memory: true,
            control_flow: true,
            ..Default::default()
        }),
        "jmp" => Ok(InstructionEffects {
            control_flow: true,
            ..Default::default()
        }),
        "stc" | "clc" | "cmc" | "bt" => Ok(InstructionEffects {
            writes_flags: true,
            ..Default::default()
        }),
        "btr" | "btc" | "bts" => Ok(read_write(dest_register.into_iter().collect(), true)),
        "nop" | "endbr64" | "endbr32" | "hlt" | "ud2" | "pause" | "lfence" | "sfence"
        | "mfence" => Ok(InstructionEffects::default()),
        // Sign extension into RDX or RAX.
        "cdq" | "cqo" | "cwd" => Ok(InstructionEffects {
            registers: vec!["rdx".to_string()],
            ..Default::default()
        }),
        "cdqe" | "cwde" | "cbw" => Ok(InstructionEffects {
            registers: vec!["rax".to_string()],
            ..Default::default()
        }),
        "syscall" => Ok(InstructionEffects {
            registers: vec!["rcx".to_string(), "r11".to_string()],
            control_flow: true,
            ..Default::default()
        }),
        // Conditional moves and sets read flags and write their destination.
        _ if mnemonic.starts_with("cmov") => {
            Ok(read_write(dest_register.into_iter().collect(), false))
        }
        _ if mnemonic.starts_with("set") && mnemonic.len() > 3 => {
            Ok(read_write(dest_register.into_iter().collect(), false))
        }
        // Every remaining `j...` is a conditional branch.
        _ if mnemonic.starts_with('j') => Ok(InstructionEffects {
            control_flow: true,
            ..Default::default()
        }),
        // `canonical_mnemonic` keeps `movabsq` intact because `movabs` is not
        // in the width-suffix table; it is an ordinary move.
        _ if mnemonic.starts_with("movabs") => {
            Ok(read_write(dest_register.into_iter().collect(), false))
        }
        other => Err(UnsupportedSemantics::Mnemonic(other.to_string())),
    }
}

fn x86_destination(step: &Step, att: bool) -> Option<&str> {
    let index = if att {
        step.operands.len().checked_sub(1)
    } else if step.operands.is_empty() {
        None
    } else {
        Some(0)
    };
    index
        .and_then(|index| step.operands.get(index))
        .map(String::as_str)
}

fn is_memory_operand(operand: &str) -> bool {
    operand.contains('[') || operand.contains('(')
}

fn arm_effects(step: &Step, mnemonic: &str) -> Result<InstructionEffects, UnsupportedSemantics> {
    match mnemonic {
        "add" | "adc" | "sub" | "sbc" | "neg" | "ngc" => Ok(arm_dest_effects(step, false)),
        "adds" | "adcs" | "subs" | "sbcs" | "negs" | "ngcs" => Ok(arm_dest_effects(step, true)),
        "and" | "orr" | "eor" | "bic" | "mvn" => Ok(arm_dest_effects(step, false)),
        "ands" | "orrs" | "eors" | "bics" | "mvns" => Ok(arm_dest_effects(step, true)),
        "mov" | "movz" | "movk" | "movn" => Ok(arm_dest_effects(step, false)),
        "lsl" | "lsr" | "asr" | "ror" | "shl" => Ok(arm_dest_effects(step, false)),
        "mul" | "madd" | "msub" | "mneg" | "smulh" | "umulh" | "umull" | "smull" | "umlal"
        | "smlal" | "mla" | "mls" => Ok(arm_dest_effects(step, false)),
        "csel" | "csinc" | "csinv" | "csneg" | "cinc" | "cinv" | "cneg" | "cset" | "csetm" => {
            Ok(arm_dest_effects(step, false))
        }
        "adr" | "adrp" | "bfi" | "bfxil" | "ubfx" | "sbfx" | "extr" | "rbit" | "rev" | "rev16"
        | "rev32" | "clz" | "cls" => Ok(arm_dest_effects(step, false)),
        "cmp" | "cmn" | "tst" | "ccmp" | "ccmn" => Ok(InstructionEffects {
            writes_flags: true,
            ..Default::default()
        }),
        "ldr" | "ldur" | "ldrb" | "ldrh" | "ldrsb" | "ldrsh" | "ldrsw" | "ldar" | "ldaxr" => {
            Ok(arm_load(step, &[0]))
        }
        "ldp" | "ldnp" | "ldpsw" => Ok(arm_load(step, &[0, 1])),
        "str" | "stur" | "strb" | "strh" | "stlr" => Ok(arm_store(step)),
        "stp" | "stnp" => Ok(arm_store(step)),
        "b" | "br" | "ret" | "cbz" | "cbnz" | "tbz" | "tbnz" => Ok(InstructionEffects {
            control_flow: true,
            ..Default::default()
        }),
        // A linker call writes the link register as well as changing control.
        "bl" | "blr" => Ok(InstructionEffects {
            registers: vec!["x30".to_string()],
            control_flow: true,
            ..Default::default()
        }),
        _ if mnemonic.starts_with("b.") => Ok(InstructionEffects {
            control_flow: true,
            ..Default::default()
        }),
        "nop" | "hint" | "dmb" | "dsb" | "isb" | "yield" | "wfe" | "wfi" | "sev" => {
            Ok(InstructionEffects::default())
        }
        other => Err(UnsupportedSemantics::Mnemonic(other.to_string())),
    }
}

/// Destination-operand rule for the AArch64 arithmetic/logical/move forms:
/// operand 0 is the destination, and `wN` names `xN`.
fn arm_dest_effects(step: &Step, writes_flags: bool) -> InstructionEffects {
    let registers = step
        .operands
        .first()
        .and_then(|operand| canonical_effect_register(operand, "arm"))
        .into_iter()
        .collect();
    InstructionEffects {
        registers,
        writes_flags,
        ..Default::default()
    }
}

fn arm_dest_registers(step: &Step, indices: &[usize]) -> Vec<String> {
    indices
        .iter()
        .filter_map(|&index| step.operands.get(index))
        .filter_map(|operand| canonical_effect_register(operand, "arm"))
        .collect()
}

fn arm_load(step: &Step, destinations: &[usize]) -> InstructionEffects {
    let mut registers = arm_dest_registers(step, destinations);
    if let Some(base) = arm_writeback_base(step) {
        registers.push(base);
    }
    registers.dedup();
    InstructionEffects {
        registers,
        ..Default::default()
    }
}

fn arm_store(step: &Step) -> InstructionEffects {
    InstructionEffects {
        registers: arm_writeback_base(step).into_iter().collect(),
        writes_memory: true,
        ..Default::default()
    }
}

/// The base register a load/store updates, when the addressing mode has
/// writeback: `[xN], #imm` / `[xN], xM` (post-index) or `[xN, #imm]!`
/// (pre-index).
fn arm_writeback_base(step: &Step) -> Option<String> {
    let memory_index = step
        .operands
        .iter()
        .position(|operand| operand.contains('['))?;
    let memory = step.operands.get(memory_index)?.trim_end();
    let pre_index = memory.ends_with('!');
    // A load/store has no operand after the memory operand unless the
    // addressing mode is post-index (`[xN], #imm` or `[xN], xM`).
    let post_index = memory_index + 1 < step.operands.len();
    if !pre_index && !post_index {
        return None;
    }
    arm_memory_base(memory)
}

fn arm_memory_base(memory: &str) -> Option<String> {
    let open = memory.find('[')?;
    let rest = &memory[open + 1..];
    let close = rest.find([',', ']'])?;
    canonical_effect_register(rest[..close].trim(), "arm")
}

/// Canonicalise a general-register operand for write-set purposes.
///
/// AArch64 `wN` -> `xN`, `sp`/`wsp` -> `sp`; the zero registers are not value
/// registers and map to `None`.  x86 32/16/8-bit aliases map to their 64-bit
/// register.  Memory operands and immediates map to `None`.
fn canonical_effect_register(operand: &str, arch: &str) -> Option<String> {
    let token = operand.trim().trim_start_matches('%').to_ascii_lowercase();
    if normalize_arch(arch) == "x86" {
        canonical_x86_register(&token)
    } else {
        canonical_arm_register(&token)
    }
}

fn canonical_arm_register(token: &str) -> Option<String> {
    if matches!(token, "sp" | "wsp") {
        return Some("sp".to_string());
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
    if number <= 30 {
        Some(format!("x{number}"))
    } else {
        None
    }
}

fn canonical_x86_register(token: &str) -> Option<String> {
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

/// `true` when the operands are written in x86 AT&T order (`%reg`, `$imm`).
fn is_att_syntax(step: &Step) -> bool {
    step.operands.iter().any(|operand| {
        let operand = operand.trim_start();
        operand.starts_with('%')
            || operand.starts_with('$')
            || operand.starts_with('(')
            || operand.contains("(%")
    })
}

/// The x86-64 mnemonics whose AT&T suffix is a width, not part of the name.
fn is_x86_width_suffixed(stem: &str) -> bool {
    matches!(
        stem,
        "add"
            | "adc"
            | "sub"
            | "sbb"
            | "cmp"
            | "neg"
            | "inc"
            | "dec"
            | "not"
            | "test"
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
            | "mov"
            | "movzx"
            | "movsx"
            | "movsxd"
            | "lea"
            | "mul"
            | "imul"
            | "div"
            | "idiv"
            | "mulx"
            | "push"
            | "pop"
            | "call"
            | "ret"
            | "jmp"
            | "nop"
            | "syscall"
    )
}

/// Drop an AT&T operand-width suffix (`addq` -> `add`, `mulq` -> `mul`).
///
/// The semantics and effect tables are keyed by the unsuffixed mnemonic.  Only
/// a known stem is stripped: an unrecognised spelling is passed through so it
/// cannot be silently reinterpreted as a different instruction.
fn canonical_mnemonic(mnemonic: &str, arch: &str) -> String {
    let mnemonic = mnemonic.trim().to_ascii_lowercase();
    if arch != "x86" {
        return mnemonic;
    }
    let semantics = x86_semantics();
    if semantics.contains_key(mnemonic.as_str()) {
        return mnemonic;
    }
    for suffix in ['b', 'w', 'l', 'q'] {
        if let Some(stem) = mnemonic.strip_suffix(suffix) {
            if semantics.contains_key(stem) || is_x86_width_suffixed(stem) {
                return stem.to_string();
            }
        }
    }
    mnemonic
}

const ZERO_REGISTERS: &[&str] = &["xzr", "wzr"];

fn dest_operand<'a>(step: &'a Step, sem: &InstructionSemantics) -> Option<&'a str> {
    let i = sem.dest?;
    step.operands.get(i).map(String::as_str)
}

fn writes_value(step: &Step, sem: &InstructionSemantics) -> bool {
    match dest_operand(step, sem) {
        Some(dest) => is_general_register(dest),
        None => false,
    }
}

fn is_flag_only(step: &Step, sem: &InstructionSemantics) -> bool {
    match dest_operand(step, sem) {
        None => true,
        Some(dest) => ZERO_REGISTERS.contains(&dest),
    }
}

fn source_operands<'a>(step: &'a Step, sem: &InstructionSemantics) -> Vec<&'a str> {
    sem.sources
        .iter()
        .filter_map(|&k| step.operands.get(k).map(String::as_str))
        .collect()
}

fn is_self_carry_materialisation(step: &Step, sem: &InstructionSemantics) -> bool {
    if !sem.self_carry_materialisation {
        return false;
    }
    let dest = match dest_operand(step, sem) {
        Some(d) => d,
        None => return false,
    };
    let sources = source_operands(step, sem);
    !sources.is_empty() && sources.iter().all(|o| *o == dest)
}

/// Is the step the top-word carry materialisation `adc d, xzr, xzr`?
///
/// It writes a general register from the incoming carry alone (both value
/// sources are zero registers) and consumes the carry, so it belongs to a
/// multi-word carry chain even though it has no ordinary register source.  The
/// generic [`derive_accumulate`] still drops it (a lone materialisation whose
/// destination is never consumed is not a digit sum); a multiply-accumulate
/// body re-admits it when its destination is one of the accumulator words, via
/// [`crate::tools::emit::decoded_madd_accumulate`].  On `bignum_madd` this is
/// the `adc x8,xzr,xzr` at `pc+0x1c` that the old set silently dropped, giving
/// `[2;3]` where the decoded prologue is `[2;3;4]` (T11.29.6).
pub fn is_top_word_carry_materialisation(step: &Step) -> bool {
    let sem = default_semantics();
    let s = match sem.get(step.mnemonic.as_str()) {
        Some(s) => s,
        None => return false,
    };
    if !s.reads_carry || !writes_value(step, s) {
        return false;
    }
    let sources = source_operands(step, s);
    !sources.is_empty() && sources.iter().all(|o| ZERO_REGISTERS.contains(o))
}

/// Is the incoming flag of step `i` produced by an earlier flag write?
///
/// A flag writer starts a new definition and therefore grounds the carry-in; a
/// flag reader is transparent to the definition, so the search continues past
/// `ADDS; ADC; ADCS`. Only running off the start of the program leaves the
/// carry-in ungrounded.
fn carry_in_is_live(sem: &[InstructionSemantics], i: usize) -> bool {
    (0..i).rev().any(|j| is_flag_writer(&sem[j]))
}

/// Is the flag produced by step `i` consumed later before being overwritten?
///
/// A reader is checked before a writer: the `S` forms both consume the incoming
/// flag as carry-in and produce a new one, so an `ADCS` directly after an
/// `ADDS` does consume the `ADDS` carry-out.
fn carry_out_is_live(steps: &[Step], sem: &[InstructionSemantics], i: usize) -> bool {
    for j in (i + 1)..steps.len() {
        if is_flag_reader(&steps[j].mnemonic, &sem[j]) {
            return true;
        }
        if is_flag_writer(&sem[j]) {
            return false;
        }
    }
    false
}

/// Does step `i`'s carry-out reach a later add/sub that writes a register?
///
/// This is the liveness condition for a *flag-only* form. A bare flag reader
/// (`CSEL`/`CSETM`) is not counted: it consumes the flag as a predicate, so
/// relating the flag to a word buys nothing. The chain continues through
/// flag-only add/sub forms and is killed by any other flag writer.
fn carry_out_feeds_chain(steps: &[Step], sem: &[InstructionSemantics], i: usize) -> bool {
    for j in (i + 1)..steps.len() {
        let s = &sem[j];
        if matches!(s.form, Some(Form::Add | Form::Sub)) && s.reads_carry {
            if writes_value(&steps[j], s) {
                return true;
            }
            if s.writes_carry {
                continue;
            }
            return false;
        }
        if is_flag_writer(s) {
            return false;
        }
    }
    false
}

/// Return the sorted 1-based accumulating step numbers for `exec_steps` under
/// the AArch64 semantics table.
pub fn derive_accumulate(exec_steps: &[Step]) -> Vec<usize> {
    derive_accumulate_with(exec_steps, &default_semantics())
}

/// Return the sorted 1-based accumulating step numbers for `exec_steps`.
///
/// The decision procedure is described in the module docstring. It is total:
/// every step list yields a list (possibly empty), and an unknown mnemonic is
/// simply not an add/sub form.
pub fn derive_accumulate_with(
    exec_steps: &[Step],
    semantics: &BTreeMap<&'static str, InstructionSemantics>,
) -> Vec<usize> {
    let steps = exec_steps;
    let sem: Vec<InstructionSemantics> = steps
        .iter()
        .map(|s| {
            semantics
                .get(s.mnemonic.as_str())
                .copied()
                .unwrap_or(NO_SEMANTICS)
        })
        .collect();

    let mut derived = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        let s = &sem[i];
        if !matches!(s.form, Some(Form::Add | Form::Sub)) {
            continue;
        }

        // 1. Either it writes a general-purpose register, or it is a flag-only
        //    form (whose own claim to a relation is checked in 3).
        let val = writes_value(step, s);
        let flag_only = is_flag_only(step, s);
        if !(val || flag_only) {
            continue;
        }

        // 2. It must have at least one real register source.
        if is_self_carry_materialisation(step, s) {
            continue;
        }
        if !source_operands(step, s)
            .iter()
            .any(|o| is_general_register(o))
        {
            continue;
        }

        // 3. Carry/flag dataflow must justify taking an accumulator relation.
        if s.reads_carry && !carry_in_is_live(&sem, i) {
            continue;
        }
        if flag_only {
            if !carry_out_feeds_chain(steps, &sem, i) {
                continue;
            }
        } else if s.writes_carry && !s.always_link && !carry_out_is_live(steps, &sem, i) {
            continue;
        }

        derived.push(step.index);
    }

    derived.sort_unstable();
    derived
}

/// Order accumulator register tokens by the carry dependency graph.
///
/// A word's significance is a fact of the decoded carry chain, not of the order
/// in which registers happen to be written first: a schedule may initialise the
/// high word early and only fold it into the chain later.  The chain starts at
/// the unique link that writes the carry without reading it (the `adds`); each
/// later link reads that carry and -- when it writes the flag -- produces the
/// carry for the next link (the `adcs`), until the final link materialises the
/// incoming carry into the top word (the plain `adc`).  Ordering the words by
/// their position in that chain gives their significance order.
///
/// `tokens` are accumulator register spellings in either architecture's case;
/// the result is a permutation of exactly those spellings.  The function returns
/// `None` -- never a guess -- when the tokens do not form a single chain: no
/// unique start, a link whose destination is not one of the tokens, a flag write
/// that clobbers the carried flag before the next consumer, a repeated word, or
/// tokens left over when the chain terminates.
pub fn carry_chain_order(steps: &[Step], arch: &str, tokens: &[String]) -> Option<Vec<String>> {
    if tokens.is_empty() {
        return Some(Vec::new());
    }
    let arch = normalize_arch(arch);
    let table = if arch == "x86" {
        x86_semantics()
    } else {
        default_semantics()
    };
    let semantics: Vec<InstructionSemantics> = steps
        .iter()
        .map(|step| {
            table
                .get(canonical_mnemonic(&step.mnemonic, arch).as_str())
                .copied()
                .unwrap_or(NO_SEMANTICS)
        })
        .collect();
    // The canonical destination register of a value-writing add/sub form.
    let dest = |i: usize| -> Option<String> {
        let sem = &semantics[i];
        sem.form?;
        canonical_register(dest_operand(&steps[i], sem)?).map(|(register, _)| register)
    };
    // Canonical token -> its position in the caller's list.  A non-register or a
    // repeated token cannot be part of a single chain.
    let mut index_by_token: BTreeMap<String, usize> = BTreeMap::new();
    for (position, token) in tokens.iter().enumerate() {
        let canonical = canonical_register(token)?.0;
        if index_by_token.insert(canonical, position).is_some() {
            return None;
        }
    }
    // The chain starts at the unique link that writes the carry without reading
    // it and whose destination is one of the accumulator words.
    let mut start = None;
    for (i, sem) in semantics.iter().enumerate() {
        if !(sem.writes_carry && !sem.reads_carry) {
            continue;
        }
        let Some(register) = dest(i) else { continue };
        if !index_by_token.contains_key(&register) {
            continue;
        }
        if start.is_some() {
            return None;
        }
        start = Some(i);
    }
    let mut producer = start?;
    let mut order = Vec::with_capacity(tokens.len());
    let mut seen = BTreeSet::new();
    let first = dest(producer)?;
    order.push(tokens[index_by_token[&first]].clone());
    seen.insert(first);
    while order.len() < tokens.len() {
        // The next consumer is the first later step that reads the carry.  A
        // flag *writer* before it would overwrite the carry being followed.
        let mut consumer = None;
        for (j, sem) in semantics.iter().enumerate().skip(producer + 1) {
            if sem.reads_carry {
                consumer = Some(j);
                break;
            }
            if sem.writes_carry {
                return None;
            }
        }
        let consumer = consumer?;
        let register = dest(consumer)?;
        let &position = index_by_token.get(&register)?;
        if !seen.insert(register) {
            return None;
        }
        order.push(tokens[position].clone());
        if !semantics[consumer].writes_carry {
            // The chain terminates here; it must have covered every token.
            return (order.len() == tokens.len()).then_some(order);
        }
        producer = consumer;
    }
    Some(order)
}

/// Canonicalise a register operand to its full-width architectural name and
/// the width of the value the spelling refers to.
///
/// AArch64: `x3` → (`x3`, 64), `w3` → (`x3`, 32). x86-64: `rax`/`eax`/`ax`/`al`
/// all canonicalise to `rax`, with the corresponding width. Non-registers
/// (memory, immediates, zero registers, `sp`/`rsp`) are rejected.
pub(crate) fn canonical_register(op: &str) -> Option<(String, u8)> {
    let t = op.trim().trim_start_matches('%').to_ascii_lowercase();
    if !is_general_register(&t) {
        return None;
    }
    // AArch64
    if let Some(rest) = t.strip_prefix('x') {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Some((format!("x{rest}"), 64));
        }
    }
    if let Some(rest) = t.strip_prefix('w') {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Some((format!("x{rest}"), 32));
        }
    }
    x86_canonical(&t)
}

/// The canonical register name alone, when `op` is a register.
fn canonical_base(op: &str) -> Option<String> {
    canonical_register(op).map(|(register, _)| register)
}

fn x86_canonical(t: &str) -> Option<(String, u8)> {
    const B64: [&str; 16] = [
        "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11", "r12",
        "r13", "r14", "r15",
    ];
    const B32: [&str; 16] = [
        "eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp", "r8d", "r9d", "r10d", "r11d",
        "r12d", "r13d", "r14d", "r15d",
    ];
    const B16: [&str; 16] = [
        "ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "r8w", "r9w", "r10w", "r11w", "r12w",
        "r13w", "r14w", "r15w",
    ];
    const B8: [&str; 16] = [
        "al", "bl", "cl", "dl", "sil", "dil", "bpl", "spl", "r8b", "r9b", "r10b", "r11b", "r12b",
        "r13b", "r14b", "r15b",
    ];
    const HIGH8: [(&str, &str); 4] = [("ah", "rax"), ("bh", "rbx"), ("ch", "rcx"), ("dh", "rdx")];
    if let Some(i) = B64.iter().position(|r| *r == t) {
        return Some((B64[i].to_string(), 64));
    }
    if let Some(i) = B32.iter().position(|r| *r == t) {
        return Some((B64[i].to_string(), 32));
    }
    if let Some(i) = B16.iter().position(|r| *r == t) {
        return Some((B64[i].to_string(), 16));
    }
    if let Some(i) = B8.iter().position(|r| *r == t) {
        return Some((B64[i].to_string(), 8));
    }
    for (high, base) in HIGH8 {
        if t == high {
            return Some((base.to_string(), 8));
        }
    }
    None
}

/// The base register of a memory operand (`[x2, x4, lsl #3]` → `x2`,
/// `qword ptr [rsi+rax*8]` → `rsi`), in lower case, or `None`.
fn memory_base(operand: &str) -> Option<String> {
    let open = operand.find('[')?;
    let close = operand.rfind(']')?;
    if close <= open {
        return None;
    }
    operand[open + 1..close]
        .split(['+', ','])
        .map(str::trim)
        .find(|part| {
            !part.is_empty()
                && !part.contains('*')
                && !part.starts_with('#')
                && part.parse::<i64>().is_err()
                && !part.starts_with("0x")
        })
        .map(|part| part.trim_start_matches('%').to_ascii_lowercase())
}

/// The base register of the memory a store writes through, in lower case, or
/// `None` for a load / non-store.
fn store_target(step: &Step, arch: &str) -> Option<String> {
    if arch == "x86" {
        // Intel syntax: a plain move to a memory destination (the same store
        // form `shape::x86_is_store` recognises).
        if matches!(step.mnemonic.as_str(), "mov" | "movabs") {
            step.operands.first().and_then(|o| memory_base(o))
        } else {
            None
        }
    } else if matches!(step.mnemonic.as_str(), "str" | "stp") {
        step.operands.iter().find_map(|o| memory_base(o))
    } else {
        None
    }
}

/// The register a store writes into memory, its canonical name and the width of
/// the stored value, or `None`.
fn stored_register(step: &Step, arch: &str) -> Option<(String, u8)> {
    // Intel syntax names the stored value after the memory destination; ARM
    // names it first.
    let skip = usize::from(arch == "x86");
    step.operands
        .iter()
        .skip(skip)
        .find_map(|o| canonical_register(o))
}

/// Every register definition a step performs, in the sense relevant to a
/// backward value slice.
fn step_definitions(step: &Step, sem: &InstructionSemantics, arch: &str) -> Vec<Definition> {
    if let Some(definition) = arithmetic_definition(step, sem) {
        return vec![definition];
    }
    let loads = load_definitions(step, arch);
    if !loads.is_empty() {
        return loads;
    }
    if is_store_like(step, arch)
        || is_control_branch(&step.mnemonic)
        || is_unconditional_branch(&step.mnemonic)
        || is_compare_or_test(&step.mnemonic)
    {
        return Vec::new();
    }
    operand0_definition(step).into_iter().collect()
}

fn arithmetic_definition(step: &Step, sem: &InstructionSemantics) -> Option<Definition> {
    let form = sem.form?;
    let (register, width) = canonical_register(dest_operand(step, sem)?)?;
    Some(Definition {
        register,
        width,
        kind: DefinitionKind::Arithmetic(form),
    })
}

/// Loads: the destination register(s) are defined from memory. AArch64 load
/// mnemonics begin with `ld`; the x86 moves that read memory name their
/// destination first. `lea` computes an address and is left to the generic
/// operand-0 definition rule.
fn load_definitions(step: &Step, arch: &str) -> Vec<Definition> {
    let mut definitions = Vec::new();
    if arch == "x86" {
        if !matches!(
            step.mnemonic.as_str(),
            "mov" | "movabs" | "movzx" | "movsx" | "movsxd"
        ) {
            return definitions;
        }
        let Some(destination) = step.operands.first() else {
            return definitions;
        };
        let Some(memory) = step.operands.iter().skip(1).find(|o| o.contains('[')) else {
            return definitions;
        };
        if let Some((register, width)) = canonical_register(destination) {
            definitions.push(Definition {
                register,
                width,
                kind: DefinitionKind::Load {
                    base: memory_base(memory),
                },
            });
        }
        return definitions;
    }
    if !step.mnemonic.starts_with("ld") {
        return definitions;
    }
    let base = step
        .operands
        .iter()
        .find(|o| o.contains('['))
        .and_then(|o| memory_base(o));
    for operand in &step.operands {
        if operand.contains('[') || operand.starts_with('{') {
            break;
        }
        if let Some((register, width)) = canonical_register(operand) {
            definitions.push(Definition {
                register,
                width,
                kind: DefinitionKind::Load { base: base.clone() },
            });
        }
    }
    definitions
}

/// A first-operand write by an instruction the slice does not model. This is
/// deliberately structural (both ISAs are destination-first) rather than a
/// second mnemonic table: stores, branches and compares are excluded, and a
/// non-register first operand yields nothing.
fn operand0_definition(step: &Step) -> Option<Definition> {
    let (register, width) = canonical_register(step.operands.first()?)?;
    Some(Definition {
        register,
        width,
        kind: DefinitionKind::Unsupported,
    })
}

fn is_store_like(step: &Step, arch: &str) -> bool {
    if arch == "x86" {
        let writes_memory = step
            .operands
            .first()
            .map(|o| o.contains('['))
            .unwrap_or(false);
        (matches!(
            step.mnemonic.as_str(),
            "mov" | "movabs" | "movzx" | "movsx" | "movsxd"
        ) && writes_memory)
            || matches!(
                step.mnemonic.as_str(),
                "push" | "pushq" | "stos" | "stosb" | "stosw" | "stosd" | "stosq"
            )
    } else {
        step.mnemonic.starts_with("st")
    }
}

fn is_unconditional_branch(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "b" | "br" | "blr" | "bl" | "blx" | "ret" | "retq" | "call" | "callq" | "jmp"
    )
}

fn is_compare_or_test(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "cmp" | "cmn" | "ccmp" | "ccmn" | "tst" | "test" | "cmpq" | "testq" | "bt" | "ptest"
    )
}

/// One register definition found while walking a chain backwards.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Definition {
    /// Canonical architectural register (`x3` for both `x3` and `w3`).
    register: String,
    /// Width in bits of the value this step actually defines.
    width: u8,
    /// How the value was defined.
    kind: DefinitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DefinitionKind {
    /// A modelled add/sub form.
    Arithmetic(Form),
    /// A load from memory, with the memory base when one could be read.
    Load { base: Option<String> },
    /// Any other write: an unmodelled instruction, a flag-only form, or a
    /// modelled form that is not a digit sum (carry materialisation).
    Unsupported,
}

/// Why a chain could not be classified.
///
/// `arith_chain_form` collapses this to `None`; callers that need to explain a
/// refusal use [`arith_chain_diagnosis`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainIssue {
    /// No store into the destination region anchors the chain.
    NoStore,
    /// The anchoring store has no readable value register.
    NoStoredRegister,
    /// A needed value was defined by a load; the slice does not follow memory.
    MemoryDefinition,
    /// A needed value was reloaded through the destination pointer itself.
    AliasedMemory,
    /// A needed value was written by an instruction the slice cannot model.
    UnsupportedDefinition,
    /// A needed value was written at a different register width.
    WidthMismatch,
    /// A control-flow join makes the value path-dependent.
    AmbiguousPath,
    /// A carry-consuming form has no definition for the flag it reads.
    UngroundedFlag,
    /// Classified steps disagree (both add and subtract forms).
    ConflictingForms,
    /// The chain contains no classified add/sub step.
    NoArithmeticStep,
}

/// The result of a dependency slice: a form when one is decidable, and the
/// reason a form was refused otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainDiagnosis {
    pub form: Option<Form>,
    pub issue: Option<ChainIssue>,
}

/// The form of the add/sub chain that produces the limb stored to `dest`.
///
/// `body` is the decoded body of the loop phase that writes the destination
/// region (`shape::LoopPlan::principal`); `dest` is the destination pointer
/// register in either spelling. The chain is followed backwards from the store
/// into that region as a slice over *definitions*, not merely over written
/// registers:
///
///  * a needed value is traced to the nearest preceding instruction that defines
///    it; the sources of a classified add/sub are traced in turn;
///  * a load defines its destination from memory, so it terminates the slice for
///    that value instead of being attributed to an earlier add/sub;
///  * an unmodelled write, a narrower write, or a carry materialisation
///    (`ADC Xd,XZR,XZR`, x86 `SBB r,r`) also terminates the slice for that value;
///  * a form that reads the carry without writing it (`adc`/`sbc`) is followed to
///    its nearest preceding flag definition; with no definition it is refused
///    rather than attributed through register flow alone;
///  * a conditional branch before the anchoring store whose fallthrough defines a
///    needed value is refused as ambiguous, because the value depends on the path.
///
/// Only add/sub forms on that chain are classified. Loop-control updates and
/// comparisons never define a value on the chain, so they cannot influence the
/// result. This makes the decision cross-architecture: the AArch64 table
/// (`adcs`/`adc` vs `sbcs`/`sbc`) and the x86-64 table (`adc` vs `sbb`) both map
/// onto `Form`.
///
/// Returns `Some(Form::Add)`/`Some(Form::Sub)` when every classified step on the
/// chain has that form, and `None` when the chain has no classified step or the
/// forms disagree.
pub fn arith_chain_form(
    body: &[Step],
    semantics: &BTreeMap<&'static str, InstructionSemantics>,
    arch: &str,
    dest: &str,
) -> Option<Form> {
    arith_chain_diagnosis(body, semantics, arch, dest).form
}

/// The dependency slice behind [`arith_chain_form`], retaining the reason a form
/// was refused.
pub fn arith_chain_diagnosis(
    body: &[Step],
    semantics: &BTreeMap<&'static str, InstructionSemantics>,
    arch: &str,
    dest: &str,
) -> ChainDiagnosis {
    let sem: Vec<InstructionSemantics> = body
        .iter()
        .map(|s| {
            semantics
                .get(s.mnemonic.as_str())
                .copied()
                .unwrap_or(NO_SEMANTICS)
        })
        .collect();
    let dest = canonical_base(dest)
        .unwrap_or_else(|| dest.trim().trim_start_matches('%').to_ascii_lowercase());
    // The last store into the destination region anchors the chain.
    let seed = (0..body.len()).rev().find(|&i| {
        store_target(&body[i], arch)
            .and_then(|base| canonical_base(&base))
            .map(|base| base == dest)
            .unwrap_or(false)
    });
    let Some(seed) = seed else {
        return ChainDiagnosis {
            form: None,
            issue: Some(ChainIssue::NoStore),
        };
    };
    let Some((stored, stored_width)) = stored_register(&body[seed], arch) else {
        return ChainDiagnosis {
            form: None,
            issue: Some(ChainIssue::NoStoredRegister),
        };
    };
    let mut needed: BTreeMap<String, u8> = BTreeMap::new();
    needed.insert(stored, stored_width);

    // A conditional branch before the store whose fallthrough defines a needed
    // value makes the stored value path-dependent. Refuse rather than pick the
    // fallthrough silently.
    if branch_makes_value_ambiguous(body, &sem, arch, seed, &needed) {
        return ChainDiagnosis {
            form: None,
            issue: Some(ChainIssue::AmbiguousPath),
        };
    }

    let (mut adds, mut subs) = (false, false);
    let mut terminations: Vec<ChainIssue> = Vec::new();
    for i in (0..seed).rev() {
        let step = &body[i];
        let s = &sem[i];
        for definition in step_definitions(step, s, arch) {
            let Some(&required_width) = needed.get(&definition.register) else {
                continue;
            };
            let width_ok = match definition.kind {
                DefinitionKind::Arithmetic(_) => definition.width == required_width,
                _ => definition.width >= required_width,
            };
            if !width_ok {
                needed.remove(&definition.register);
                terminations.push(ChainIssue::WidthMismatch);
                continue;
            }
            match definition.kind {
                DefinitionKind::Arithmetic(form) => {
                    let sources = source_operands(step, s);
                    let has_real_source = sources.iter().any(|o| canonical_register(o).is_some());
                    if !has_real_source || is_self_carry_materialisation(step, s) {
                        needed.remove(&definition.register);
                        terminations.push(ChainIssue::UnsupportedDefinition);
                        continue;
                    }
                    // A form that reads the carry without writing it needs a
                    // preceding flag definition. `adcs`/`sbcs` (and every x86
                    // arithmetic form) write the flag, so they ground themselves
                    // across the loop back-edge.
                    if s.reads_carry && !s.writes_carry {
                        match nearest_flag_writer(&sem, i) {
                            Some(j) => {
                                if sem[j].form.is_some() && writes_value(&body[j], &sem[j]) {
                                    match sem[j].form {
                                        Some(Form::Add) => adds = true,
                                        Some(Form::Sub) => subs = true,
                                        None => {}
                                    }
                                }
                            }
                            None => {
                                needed.remove(&definition.register);
                                terminations.push(ChainIssue::UngroundedFlag);
                                continue;
                            }
                        }
                    }
                    match form {
                        Form::Add => adds = true,
                        Form::Sub => subs = true,
                    }
                    let mut reads_own = false;
                    for src in sources {
                        if let Some((src, width)) = canonical_register(src) {
                            reads_own |= src == definition.register;
                            let entry = needed.entry(src).or_insert(width);
                            if *entry < width {
                                *entry = width;
                            }
                        }
                    }
                    if !reads_own {
                        needed.remove(&definition.register);
                    }
                }
                DefinitionKind::Load { base } => {
                    let aliased = base
                        .and_then(|b| canonical_base(&b))
                        .map(|b| b == dest)
                        .unwrap_or(false);
                    needed.remove(&definition.register);
                    terminations.push(if aliased {
                        ChainIssue::AliasedMemory
                    } else {
                        ChainIssue::MemoryDefinition
                    });
                }
                DefinitionKind::Unsupported => {
                    needed.remove(&definition.register);
                    terminations.push(ChainIssue::UnsupportedDefinition);
                }
            }
        }
    }
    match (adds, subs) {
        (true, false) => ChainDiagnosis {
            form: Some(Form::Add),
            issue: None,
        },
        (false, true) => ChainDiagnosis {
            form: Some(Form::Sub),
            issue: None,
        },
        (true, true) => ChainDiagnosis {
            form: None,
            issue: Some(ChainIssue::ConflictingForms),
        },
        (false, false) => ChainDiagnosis {
            form: None,
            issue: Some(
                terminations
                    .into_iter()
                    .next()
                    .unwrap_or(ChainIssue::NoArithmeticStep),
            ),
        },
    }
}

/// The nearest earlier instruction that writes the carry flag.
fn nearest_flag_writer(sem: &[InstructionSemantics], i: usize) -> Option<usize> {
    (0..i).rev().find(|&j| is_flag_writer(&sem[j]))
}

/// Would a conditional branch before the seed make a needed value
/// path-dependent? The fallthrough block `(branch, target)` is the only arm a
/// linear backward walk can see, so a definition there of a value the store
/// needs is a join the slice cannot resolve.
fn branch_makes_value_ambiguous(
    body: &[Step],
    sem: &[InstructionSemantics],
    arch: &str,
    seed: usize,
    needed: &BTreeMap<String, u8>,
) -> bool {
    for i in 0..seed {
        if !is_control_branch(&body[i].mnemonic) {
            continue;
        }
        let Some(target) = branch_target_index(body, arch, i) else {
            continue;
        };
        if target <= i + 1 || target >= seed {
            continue;
        }
        for k in (i + 1)..target {
            if step_definitions(&body[k], &sem[k], arch)
                .iter()
                .any(|d| needed.contains_key(&d.register))
            {
                return true;
            }
        }
    }
    false
}

fn is_control_branch(mnemonic: &str) -> bool {
    mnemonic.starts_with("b.")
        || matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
        || (mnemonic.starts_with('j') && mnemonic != "jmp")
}

/// Parse a branch target operand. objdump prints ARM targets with a `0x`
/// prefix and x86 targets as bare hex; the `<label>` suffix is discarded.
fn parse_branch_target(operand: &str) -> Option<i64> {
    let head = operand.split_whitespace().next()?.trim();
    let body = head.strip_prefix("0x").unwrap_or(head);
    i64::from_str_radix(body, 16).ok()
}

fn branch_target_index(body: &[Step], arch: &str, i: usize) -> Option<usize> {
    let target = parse_branch_target(body.get(i)?.operands.last()?)?;
    // The x86 disassembler trims the leading 4-byte `endbr64`; branch operands
    // keep their pre-trim value.
    let target = if arch == "x86" && target >= 4 {
        target - 4
    } else {
        target
    };
    body.iter().position(|s| s.address == target)
}

/// The architectural carry-flag name threaded by the decoded principal loop.
///
/// The flag is identified by dataflow, not by a hard-coded spelling: a link in
/// the chain both reads and writes the carry, and the architectural flag that
/// plays that role on ARM and x86 is `CF` in the HOL machine state.  Returns
/// `None` when no step threads a carry, so a caller refuses instead of guessing.
pub fn carried_flag_register(arch: &str, body: &[Step]) -> Option<String> {
    let sem = if arch == "x86" {
        x86_semantics()
    } else {
        default_semantics()
    };
    let threads = body.iter().any(|s| {
        sem.get(s.mnemonic.as_str())
            .is_some_and(|x| x.reads_carry && x.writes_carry)
    });
    threads.then(|| "CF".to_string())
}

/// How the carried register encodes the mathematical carry/borrow (T9.1.3).
///
/// Derived from the decoded instruction semantics of the step that writes the
/// carried value, never from a mnemonic table:
///
///  * the architectural flag is a one-bit boolean, inverted after ARM `SBCS`
///    (which stores *no borrow* in `C`);
///  * a word produced by a self-carry-materialisation (`SBB r,r`) holds the
///    all-ones *mask* (`0` or `2^64 - 1`), which the routine's final `NEG`
///    turns into the 0/1 borrow value (`MaskThenNegate`);
///  * any other word holds the 0/1 *value*.
pub fn carry_encoding(
    arch: &str,
    subtracts: bool,
    register: &str,
    writer: Option<&InstructionSemantics>,
) -> crate::tools::proof_ir::CarryEncoding {
    use crate::tools::proof_ir::CarryEncoding;
    let reg = register.trim().trim_start_matches('%').to_ascii_uppercase();
    if reg == "CF" {
        if arch == "arm" && subtracts {
            CarryEncoding::InvertedBooleanFlag
        } else {
            CarryEncoding::BooleanFlag
        }
    } else if writer.is_some_and(|w| w.self_carry_materialisation) {
        CarryEncoding::MaskThenNegate { width: 64 }
    } else {
        CarryEncoding::WordValue { width: 64 }
    }
}

#[cfg(test)]
mod carry_encoding_tests {
    use super::*;
    use crate::tools::proof_ir::CarryEncoding;

    fn step(mnemonic: &str) -> Step {
        Step::new(1, mnemonic, Vec::new())
    }

    #[test]
    fn arm_add_carry_is_a_boolean_flag() {
        assert_eq!(
            carry_encoding("arm", false, "CF", Some(&default_semantics()["adcs"])),
            CarryEncoding::BooleanFlag
        );
    }

    #[test]
    fn arm_sbcs_stores_no_borrow_so_the_borrow_is_inverted() {
        assert_eq!(
            carry_encoding("arm", true, "CF", Some(&default_semantics()["sbcs"])),
            CarryEncoding::InvertedBooleanFlag
        );
    }

    #[test]
    fn x86_sbb_self_materialisation_is_a_mask_not_a_value() {
        let sem = x86_semantics();
        assert!(sem["sbb"].self_carry_materialisation);
        assert_eq!(
            carry_encoding("x86", true, "RAX", Some(&sem["sbb"])),
            CarryEncoding::MaskThenNegate { width: 64 }
        );
        // The value case (e.g. `NEG` leaving 0/1 in RAX) is a different word.
        assert_eq!(
            carry_encoding("x86", true, "RAX", Some(&sem["neg"])),
            CarryEncoding::WordValue { width: 64 }
        );
        assert_ne!(
            CarryEncoding::MaskThenNegate { width: 64 },
            CarryEncoding::WordValue { width: 64 }
        );
    }

    #[test]
    fn the_carried_flag_is_identified_by_dataflow() {
        // A `sbcs` link both reads and writes the carry flag.
        assert_eq!(
            carried_flag_register("arm", &[step("ldr"), step("sbcs"), step("str")]),
            Some("CF".to_string())
        );
        // No read+write-carry step means no threaded flag: refuse, don't guess.
        assert_eq!(
            carried_flag_register("arm", &[step("ldr"), step("str")]),
            None
        );
    }
}

/// Adversarial dependency tests for the backward arithmetic slice (T10.2.1 /
/// T10.2.2). Each test exercises one dimension the review named: memory
/// definitions, flag-only consumers, aliasing, control-flow joins, register
/// width, and unsupported writes.
#[cfg(test)]
mod dependency_slice_tests {
    use super::*;

    fn dstep(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    fn dstep_at(index: usize, address: i64, mnemonic: &str, operands: &[&str]) -> Step {
        let mut step = dstep(index, mnemonic, operands);
        step.address = address;
        step
    }

    fn diagnose(body: &[Step]) -> ChainDiagnosis {
        arith_chain_diagnosis(body, &default_semantics(), "arm", "x2")
    }

    #[test]
    fn a_store_of_a_loaded_value_is_not_attributed_to_an_earlier_add() {
        let body = [
            dstep(1, "adcs", &["x3", "x3", "x4"]),
            dstep(2, "ldr", &["x3", "[x5]"]),
            dstep(3, "str", &["x3", "[x2]"]),
        ];
        let got = arith_chain_form(&body, &default_semantics(), "arm", "x2");
        assert_eq!(
            got, None,
            "the stored value comes from the load, not from adcs: {got:?}"
        );
        assert_eq!(diagnose(&body).issue, Some(ChainIssue::MemoryDefinition));
    }

    #[test]
    fn a_flag_only_consumer_is_followed() {
        // `adc` consumes the carry produced by the earlier `adds`. The slice
        // must follow that flag edge, not just the register edge.
        let followed = [
            dstep(1, "adds", &["x6", "x3", "x4"]),
            dstep(2, "adc", &["x7", "x1", "x2"]),
            dstep(3, "str", &["x7", "[x2]"]),
        ];
        assert_eq!(
            arith_chain_form(&followed, &default_semantics(), "arm", "x2"),
            Some(Form::Add),
            "adc follows the carry written by adds"
        );
        // With no flag definition, the same `adc` cannot be attributed through
        // the register flow alone.
        let ungrounded = [
            dstep(1, "adc", &["x7", "x1", "x2"]),
            dstep(2, "str", &["x7", "[x2]"]),
        ];
        let got = arith_chain_form(&ungrounded, &default_semantics(), "arm", "x2");
        assert_eq!(
            got, None,
            "an adc with no earlier flag definition is not attributed: {got:?}"
        );
        assert_eq!(
            diagnose(&ungrounded).issue,
            Some(ChainIssue::UngroundedFlag)
        );
        // A subtract flag definition makes the carried chain ambiguous rather
        // than silently taking the adc's register form.
        let conflicting = [
            dstep(1, "subs", &["x6", "x3", "x4"]),
            dstep(2, "adc", &["x7", "x1", "x2"]),
            dstep(3, "str", &["x7", "[x2]"]),
        ];
        let got = arith_chain_form(&conflicting, &default_semantics(), "arm", "x2");
        assert_eq!(
            got, None,
            "a subtract flag producer conflicts with the adc: {got:?}"
        );
        assert_eq!(
            diagnose(&conflicting).issue,
            Some(ChainIssue::ConflictingForms)
        );
    }

    #[test]
    fn an_aliased_store_and_load_breaks_the_chain() {
        let body = [
            dstep(1, "adcs", &["x3", "x3", "x4"]),
            dstep(2, "str", &["x3", "[x2]"]),
            dstep(3, "ldr", &["x3", "[x2]"]),
            dstep(4, "str", &["x3", "[x2]"]),
        ];
        let got = arith_chain_form(&body, &default_semantics(), "arm", "x2");
        assert_eq!(
            got, None,
            "a reload through the destination pointer breaks the register slice: {got:?}"
        );
        assert_eq!(diagnose(&body).issue, Some(ChainIssue::AliasedMemory));
    }

    #[test]
    fn a_join_where_one_arm_writes_the_destination_is_ambiguous() {
        // b.eq jumps over the load; the fallthrough overwrites x3, the target
        // does not, and both reach the store. The value is path-dependent.
        let body = [
            dstep_at(1, 0x00, "adcs", &["x3", "x3", "x4"]),
            dstep_at(2, 0x04, "b.eq", &["0x0c"]),
            dstep_at(3, 0x08, "ldr", &["x3", "[x5]"]),
            dstep_at(4, 0x0c, "mov", &["x6", "x1"]),
            dstep_at(5, 0x10, "str", &["x3", "[x2]"]),
        ];
        let diagnosis = diagnose(&body);
        assert_eq!(
            diagnosis.form, None,
            "one arm overwrites the stored value and the other does not: {diagnosis:?}"
        );
        assert_eq!(diagnosis.issue, Some(ChainIssue::AmbiguousPath));
    }

    #[test]
    fn a_narrower_write_terminates_the_chain() {
        let body = [
            dstep(1, "adcs", &["x3", "x3", "x4"]),
            dstep(2, "add", &["w3", "w3", "w4"]),
            dstep(3, "str", &["x3", "[x2]"]),
        ];
        let got = arith_chain_form(&body, &default_semantics(), "arm", "x2");
        assert_eq!(
            got, None,
            "a 32-bit write does not define the 64-bit stored value: {got:?}"
        );
        assert_eq!(diagnose(&body).issue, Some(ChainIssue::WidthMismatch));
    }

    #[test]
    fn an_unsupported_write_to_a_needed_register_terminates_the_chain() {
        let body = [
            dstep(1, "adcs", &["x3", "x3", "x4"]),
            dstep(2, "and", &["x3", "x3", "#1"]),
            dstep(3, "str", &["x3", "[x2]"]),
        ];
        let got = arith_chain_form(&body, &default_semantics(), "arm", "x2");
        assert_eq!(
            got, None,
            "an unmodelled write to the stored register cuts the slice: {got:?}"
        );
        assert_eq!(
            diagnose(&body).issue,
            Some(ChainIssue::UnsupportedDefinition)
        );
    }

    /// A load that merely feeds the add is not a termination: this is the real
    /// bignum-add shape and must keep its form.
    #[test]
    fn a_load_feeding_the_add_does_not_break_the_chain() {
        let body = [
            dstep(1, "ldr", &["x3", "[x0]"]),
            dstep(2, "ldr", &["x4", "[x5]"]),
            dstep(3, "adcs", &["x3", "x3", "x4"]),
            dstep(4, "str", &["x3", "[x2]"]),
        ];
        assert_eq!(
            arith_chain_form(&body, &default_semantics(), "arm", "x2"),
            Some(Form::Add)
        );
    }

    #[test]
    fn an_x86_narrower_write_terminates_the_chain() {
        let body = [
            dstep(1, "adc", &["rax", "qword ptr [rcx]"]),
            dstep(2, "mov", &["eax", "dword ptr [rdx]"]),
            dstep(3, "mov", &["qword ptr [rsi]", "rax"]),
        ];
        let got = arith_chain_form(&body, &x86_semantics(), "x86", "rsi");
        assert_eq!(
            got, None,
            "a 32-bit write does not define the 64-bit stored value: {got:?}"
        );
        assert_eq!(
            arith_chain_diagnosis(&body, &x86_semantics(), "x86", "rsi").issue,
            Some(ChainIssue::WidthMismatch)
        );
    }
}

/// The carry-graph ordering (T11.50.4 / XCII.267).  Significance follows the
/// producer-to-consumer carry chain, not the program order of first writes.
#[cfg(test)]
mod carry_chain_order_tests {
    use super::*;

    fn cstep(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|s| s.to_string()).collect(),
        )
    }

    /// A crude first-write scan (destination operand first) used only to show
    /// that the two orders genuinely disagree in this test.
    fn first_write_order(steps: &[Step], tokens: &[&str]) -> Vec<String> {
        let mut ordered: Vec<(usize, String)> = tokens
            .iter()
            .map(|token| {
                let position = steps
                    .iter()
                    .position(|step| {
                        step.operands
                            .first()
                            .is_some_and(|operand| operand.eq_ignore_ascii_case(token))
                    })
                    .unwrap_or(steps.len());
                (position, token.to_string())
            })
            .collect();
        ordered.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        ordered.into_iter().map(|(_, token)| token).collect()
    }

    /// The high word is first written early (`mov x8, xzr`) but only joins the
    /// carry chain at the final `adc`.  First-write order says `x8, x6, x7`;
    /// the carry graph says `x6, x7, x8`, and the graph must win.
    #[test]
    fn the_carry_graph_outranks_the_first_write() {
        let steps = [
            cstep(1, "mov", &["x8", "xzr"]),
            cstep(2, "adds", &["x6", "x3", "x4"]),
            cstep(3, "adcs", &["x7", "x3", "x4"]),
            cstep(4, "adc", &["x8", "xzr", "xzr"]),
        ];
        let tokens = ["X6", "X7", "X8"];
        assert_eq!(
            first_write_order(&steps, &tokens),
            vec!["X8", "X6", "X7"],
            "the first-write order must disagree for this test to mean anything"
        );
        assert_eq!(
            carry_chain_order(&steps, "arm", &tokens.map(str::to_string)),
            Some(vec!["X6".to_string(), "X7".to_string(), "X8".to_string()])
        );
    }

    /// Two words each start a carry chain (`adds` writing the flag without
    /// reading it): there is no single chain, so the helper refuses.
    #[test]
    fn two_chain_starts_are_not_a_single_chain() {
        let steps = [
            cstep(1, "adds", &["x6", "x3", "x4"]),
            cstep(2, "adds", &["x7", "x3", "x4"]),
            cstep(3, "adc", &["x8", "xzr", "xzr"]),
        ];
        let tokens = ["X6".to_string(), "X7".to_string(), "X8".to_string()];
        assert_eq!(carry_chain_order(&steps, "arm", &tokens), None);
    }

    /// A plain `add` between the links does not read the carry, so the chain is
    /// broken: the remaining token is unreachable and the helper refuses.
    #[test]
    fn a_broken_link_is_not_a_single_chain() {
        let steps = [
            cstep(1, "adds", &["x19", "x3", "x4"]),
            cstep(2, "add", &["x7", "x3", "x4"]),
            cstep(3, "adc", &["x3", "xzr", "xzr"]),
        ];
        let tokens = ["X19".to_string(), "X7".to_string(), "X3".to_string()];
        assert_eq!(carry_chain_order(&steps, "arm", &tokens), None);
    }
}
