//! One authoritative model of x86-64 instruction flag effects.
//!
//! The two-flag lifter in [`super::multiflag`] used to decide flag identity from
//! a small mnemonic table.  That table could disagree with the ISA: for example
//! it said `ADD`/`SUB`/`NEG` write only `CF`, so an `ADOX` on either side of an
//! intervening `ADD` looked like one uninterrupted `OF` chain, and it had no
//! notion of an architecturally *undefined* flag.  This module is the single
//! source of truth for:
//!
//! * which flag an instruction consumes as an arithmetic carry-in
//!   ([`FlagModel::carry_in`]);
//! * which flags it writes and whether each write is defined, a known zero, or
//!   architecturally undefined ([`FlagEffect`], [`FlagModel::effect`]).
//!
//! The model is deliberately data-driven and total over the mnemonics it knows:
//! [`x86_flag_model`] returns [`FlagModelRefusal::Unsupported`] for anything it
//! does not model, so the lifter refuses an instruction instead of silently
//! treating it as flag-neutral.  Operand width and memory-address identity live
//! here too ([`instruction_width`], [`register_width`], [`MemoryState`]) so no
//! caller has to assume a fixed 64-bit radix or compare memory operands by text.

/// An x86-64 status flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FlagId {
    Cf,
    Of,
    Sf,
    Zf,
    Af,
    Pf,
}

impl FlagId {
    pub fn symbol(self) -> &'static str {
        match self {
            FlagId::Cf => "CF",
            FlagId::Of => "OF",
            FlagId::Sf => "SF",
            FlagId::Zf => "ZF",
            FlagId::Af => "AF",
            FlagId::Pf => "PF",
        }
    }
}

/// The condition a conditional x86 branch tests, as a predicate over flags.
///
/// This is the authority for *what a branch reads*, the counterpart of
/// [`x86_flag_model`] (what an instruction writes).  [`ConditionCode::reads`]
/// lists the flags the branch consumes, and [`ConditionCode::render`] renders
/// the predicate over a caller-named state; neither knows any routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionCode {
    /// `jb`/`jc`/`jnae`: `CF`.
    Below,
    /// `jae`/`jnb`/`jnc`: `~CF`.
    AboveOrEqual,
    /// `jbe`/`jna`: `CF \/ ZF` (unsigned below-or-equal).
    BelowOrEqual,
    /// `ja`/`jnbe`: `~CF /\ ~ZF` (unsigned above).
    Above,
    /// `je`/`jz`: `ZF`.
    Zero,
    /// `jne`/`jnz`: `~ZF`.
    NotZero,
    /// `js`: `SF`.
    Sign,
    /// `jns`: `~SF`.
    NotSign,
    /// `jo`: `OF`.
    Overflow,
    /// `jno`: `~OF`.
    NotOverflow,
    /// `jp`/`jpe`: `PF`.
    Parity,
    /// `jnp`/`jpo`: `~PF`.
    NotParity,
    /// `jl`/`jnge`: `SF <> OF`.
    Less,
    /// `jge`/`jnl`: `SF = OF`.
    GreaterOrEqual,
    /// `jle`/`jng`: `ZF \/ SF <> OF`.
    LessOrEqual,
    /// `jg`/`jnle`: `~ZF /\ SF = OF`.
    Greater,
}

impl ConditionCode {
    /// Decode a conditional-branch mnemonic (case-insensitive).  `jmp` and
    /// non-branch mnemonics return `None`.
    pub fn from_mnemonic(mnemonic: &str) -> Option<ConditionCode> {
        let m = mnemonic.trim().to_ascii_lowercase();
        Some(match m.as_str() {
            "jb" | "jc" | "jnae" => ConditionCode::Below,
            "jae" | "jnb" | "jnc" => ConditionCode::AboveOrEqual,
            "jbe" | "jna" => ConditionCode::BelowOrEqual,
            "ja" | "jnbe" => ConditionCode::Above,
            "je" | "jz" => ConditionCode::Zero,
            "jne" | "jnz" => ConditionCode::NotZero,
            "js" => ConditionCode::Sign,
            "jns" => ConditionCode::NotSign,
            "jo" => ConditionCode::Overflow,
            "jno" => ConditionCode::NotOverflow,
            "jp" | "jpe" => ConditionCode::Parity,
            "jnp" | "jpo" => ConditionCode::NotParity,
            "jl" | "jnge" => ConditionCode::Less,
            "jge" | "jnl" => ConditionCode::GreaterOrEqual,
            "jle" | "jng" => ConditionCode::LessOrEqual,
            "jg" | "jnle" => ConditionCode::Greater,
            _ => return None,
        })
    }

    /// The status flags the branch reads.
    pub fn reads(self) -> &'static [FlagId] {
        match self {
            ConditionCode::Below | ConditionCode::AboveOrEqual => &[FlagId::Cf],
            ConditionCode::BelowOrEqual | ConditionCode::Above => &[FlagId::Cf, FlagId::Zf],
            ConditionCode::Zero | ConditionCode::NotZero => &[FlagId::Zf],
            ConditionCode::Sign | ConditionCode::NotSign => &[FlagId::Sf],
            ConditionCode::Overflow | ConditionCode::NotOverflow => &[FlagId::Of],
            ConditionCode::Parity | ConditionCode::NotParity => &[FlagId::Pf],
            ConditionCode::Less
            | ConditionCode::GreaterOrEqual
            | ConditionCode::LessOrEqual
            | ConditionCode::Greater => &[FlagId::Sf, FlagId::Of, FlagId::Zf],
        }
    }

    /// The complementary condition (the other edge of the branch).
    pub fn negate(self) -> ConditionCode {
        match self {
            ConditionCode::Below => ConditionCode::AboveOrEqual,
            ConditionCode::AboveOrEqual => ConditionCode::Below,
            ConditionCode::BelowOrEqual => ConditionCode::Above,
            ConditionCode::Above => ConditionCode::BelowOrEqual,
            ConditionCode::Zero => ConditionCode::NotZero,
            ConditionCode::NotZero => ConditionCode::Zero,
            ConditionCode::Sign => ConditionCode::NotSign,
            ConditionCode::NotSign => ConditionCode::Sign,
            ConditionCode::Overflow => ConditionCode::NotOverflow,
            ConditionCode::NotOverflow => ConditionCode::Overflow,
            ConditionCode::Parity => ConditionCode::NotParity,
            ConditionCode::NotParity => ConditionCode::Parity,
            ConditionCode::Less => ConditionCode::GreaterOrEqual,
            ConditionCode::GreaterOrEqual => ConditionCode::Less,
            ConditionCode::LessOrEqual => ConditionCode::Greater,
            ConditionCode::Greater => ConditionCode::LessOrEqual,
        }
    }

    /// Render the predicate as HOL text over `read FLAG <state>`.
    ///
    /// The result is parenthesised only where the operator precedence requires
    /// it; `state` is the caller's state variable and no register or routine is
    /// named.
    pub fn render(self, state: &str) -> String {
        let flag = |f: FlagId| format!("read {} {}", f.symbol(), state);
        match self {
            ConditionCode::Below => flag(FlagId::Cf),
            ConditionCode::AboveOrEqual => format!("~{}", flag(FlagId::Cf)),
            ConditionCode::BelowOrEqual => {
                format!("({} \\/ {})", flag(FlagId::Cf), flag(FlagId::Zf))
            }
            ConditionCode::Above => {
                format!("(~{} /\\ ~{})", flag(FlagId::Cf), flag(FlagId::Zf))
            }
            ConditionCode::Zero => flag(FlagId::Zf),
            ConditionCode::NotZero => format!("~{}", flag(FlagId::Zf)),
            ConditionCode::Sign => flag(FlagId::Sf),
            ConditionCode::NotSign => format!("~{}", flag(FlagId::Sf)),
            ConditionCode::Overflow => flag(FlagId::Of),
            ConditionCode::NotOverflow => format!("~{}", flag(FlagId::Of)),
            ConditionCode::Parity => flag(FlagId::Pf),
            ConditionCode::NotParity => format!("~{}", flag(FlagId::Pf)),
            ConditionCode::Less => {
                format!("({} <=> ~{})", flag(FlagId::Sf), flag(FlagId::Of))
            }
            ConditionCode::GreaterOrEqual => {
                format!("({} <=> {})", flag(FlagId::Sf), flag(FlagId::Of))
            }
            ConditionCode::LessOrEqual => format!(
                "({} \\/ ({} <=> ~{}))",
                flag(FlagId::Zf),
                flag(FlagId::Sf),
                flag(FlagId::Of)
            ),
            ConditionCode::Greater => format!(
                "(~{} /\\ ({} <=> {}))",
                flag(FlagId::Zf),
                flag(FlagId::Sf),
                flag(FlagId::Of)
            ),
        }
    }
}

/// What one instruction does to one flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagEffect {
    /// The flag and its reaching-definition version survive the instruction.
    Unchanged,
    /// The flag is written with a defined but otherwise unknown value.
    Written,
    /// The flag is written and is architecturally zero (`XOR`/`AND`/`OR`/`TEST`
    /// clear `CF` and `OF`; `STC`/`CLC` set or clear `CF`).
    Zero,
    /// The flag is written but is architecturally undefined.  It is still a
    /// clobber: a later read cannot be chained to an earlier write across it.
    Undefined,
}

impl FlagEffect {
    /// `true` for any effect that replaces the flag's previous value.
    pub fn is_written(self) -> bool {
        !matches!(self, FlagEffect::Unchanged)
    }
}

/// The flag effect of one instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagModel {
    carry_in: Option<FlagId>,
    writes: Vec<(FlagId, FlagEffect)>,
}

impl FlagModel {
    /// An instruction that neither reads a carry flag nor writes any flag.
    pub fn none() -> FlagModel {
        FlagModel {
            carry_in: None,
            writes: Vec::new(),
        }
    }

    fn new(carry_in: Option<FlagId>, writes: &[(FlagId, FlagEffect)]) -> FlagModel {
        FlagModel {
            carry_in,
            writes: writes.to_vec(),
        }
    }

    /// The flag consumed as an arithmetic carry-in, if any.
    pub fn carry_in(&self) -> Option<FlagId> {
        self.carry_in
    }

    /// The effect on `flag` (`Unchanged` when the instruction leaves it alone).
    pub fn effect(&self, flag: FlagId) -> FlagEffect {
        self.writes
            .iter()
            .find(|(written, _)| *written == flag)
            .map(|(_, effect)| *effect)
            .unwrap_or(FlagEffect::Unchanged)
    }

    /// Every flag this instruction writes, with its effect, in table order.
    pub fn writes(&self) -> impl Iterator<Item = (FlagId, FlagEffect)> + '_ {
        self.writes.iter().copied()
    }

    /// True when the instruction writes at least one modelled flag.
    pub fn writes_any(&self) -> bool {
        !self.writes.is_empty()
    }
}

/// Why [`x86_flag_model`] could not model an instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagModelRefusal {
    /// The mnemonic is not part of the authoritative model.
    Unsupported { mnemonic: String },
}

impl std::fmt::Display for FlagModelRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlagModelRefusal::Unsupported { mnemonic } => {
                write!(f, "no flag model for `{mnemonic}`")
            }
        }
    }
}

impl std::error::Error for FlagModelRefusal {}

const ARITH_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Written),
    (FlagId::Of, FlagEffect::Written),
    (FlagId::Sf, FlagEffect::Written),
    (FlagId::Zf, FlagEffect::Written),
    (FlagId::Af, FlagEffect::Written),
    (FlagId::Pf, FlagEffect::Written),
];

// INC/DEC write every flag except the carry flag.
const INC_DEC_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Of, FlagEffect::Written),
    (FlagId::Sf, FlagEffect::Written),
    (FlagId::Zf, FlagEffect::Written),
    (FlagId::Af, FlagEffect::Written),
    (FlagId::Pf, FlagEffect::Written),
];

// AND/OR/XOR/TEST clear CF and OF; SF/ZF/PF are defined, AF is undefined.
const LOGICAL_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Zero),
    (FlagId::Of, FlagEffect::Zero),
    (FlagId::Sf, FlagEffect::Written),
    (FlagId::Zf, FlagEffect::Written),
    (FlagId::Af, FlagEffect::Undefined),
    (FlagId::Pf, FlagEffect::Written),
];

// MUL/IMUL define CF and OF (high half non-zero) and leave the rest undefined.
const MUL_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Written),
    (FlagId::Of, FlagEffect::Written),
    (FlagId::Sf, FlagEffect::Undefined),
    (FlagId::Zf, FlagEffect::Undefined),
    (FlagId::Af, FlagEffect::Undefined),
    (FlagId::Pf, FlagEffect::Undefined),
];

// Shifts define CF (the shifted-out bit), SF/ZF/PF, and leave OF and AF
// undefined (OF is defined only for a count of one, which the decoded operand
// does not establish here).
const SHIFT_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Written),
    (FlagId::Of, FlagEffect::Undefined),
    (FlagId::Sf, FlagEffect::Written),
    (FlagId::Zf, FlagEffect::Written),
    (FlagId::Af, FlagEffect::Undefined),
    (FlagId::Pf, FlagEffect::Written),
];

// Rotates define CF and leave OF undefined for a general count; they leave
// SF/ZF/AF/PF untouched.
const ROTATE_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Written),
    (FlagId::Of, FlagEffect::Undefined),
];

// Bit-test forms define CF and leave every other flag undefined.
const BIT_MUTATE_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Written),
    (FlagId::Of, FlagEffect::Undefined),
    (FlagId::Sf, FlagEffect::Undefined),
    (FlagId::Zf, FlagEffect::Undefined),
    (FlagId::Af, FlagEffect::Undefined),
    (FlagId::Pf, FlagEffect::Undefined),
];

// DIV/IDIV leave every status flag undefined.
const DIV_WRITES: &[(FlagId, FlagEffect)] = &[
    (FlagId::Cf, FlagEffect::Undefined),
    (FlagId::Of, FlagEffect::Undefined),
    (FlagId::Sf, FlagEffect::Undefined),
    (FlagId::Zf, FlagEffect::Undefined),
    (FlagId::Af, FlagEffect::Undefined),
    (FlagId::Pf, FlagEffect::Undefined),
];

const CF_WRITTEN: &[(FlagId, FlagEffect)] = &[(FlagId::Cf, FlagEffect::Written)];
const CF_ZERO: &[(FlagId, FlagEffect)] = &[(FlagId::Cf, FlagEffect::Zero)];
const OF_WRITTEN: &[(FlagId, FlagEffect)] = &[(FlagId::Of, FlagEffect::Written)];

/// The table body of the model, after mnemonic normalisation.
fn modeled(mnemonic: &str) -> Option<FlagModel> {
    let model = match mnemonic {
        // Add/sub family.  ADC/SBB read CF; ADD/SUB/NEG do not.  All of them
        // write CF *and* OF (OF is where the sign overflow lands).
        "adc" | "sbb" => FlagModel::new(Some(FlagId::Cf), ARITH_WRITES),
        "add" | "sub" | "neg" | "cmp" => FlagModel::new(None, ARITH_WRITES),
        // The dual carry chains: ADCX touches only CF, ADOX only OF.
        "adcx" => FlagModel::new(Some(FlagId::Cf), CF_WRITTEN),
        "adox" => FlagModel::new(Some(FlagId::Of), OF_WRITTEN),
        // INC/DEC write OF but deliberately leave CF alone.
        "inc" | "dec" => FlagModel::new(None, INC_DEC_WRITES),
        // Logical forms clear CF and OF and update (or, for TEST, do not update)
        // their destination.
        "and" | "or" | "xor" | "test" => FlagModel::new(None, LOGICAL_WRITES),
        // MUL/IMUL touch CF and OF; MULX leaves every flag unchanged.
        "mul" | "imul" => FlagModel::new(None, MUL_WRITES),
        "mulx" => FlagModel::none(),
        // Shifts and rotates.  RCL/RCR also consume CF as an input.
        "rcl" | "rcr" => FlagModel::new(Some(FlagId::Cf), ROTATE_WRITES),
        "shl" | "shr" | "sar" | "sal" | "shld" | "shrd" => FlagModel::new(None, SHIFT_WRITES),
        "rol" | "ror" => FlagModel::new(None, ROTATE_WRITES),
        // Bit-test forms.  BT only defines CF; BTR/BTC/BTS also mutate the bit,
        // and all four leave OF/SF/AF/PF undefined.
        "bt" | "btr" | "btc" | "bts" => FlagModel::new(None, BIT_MUTATE_WRITES),
        // Explicit carry-flag stores.
        "stc" | "clc" => FlagModel::new(None, CF_ZERO),
        "cmc" => FlagModel::new(None, CF_WRITTEN),
        // Pure moves and address arithmetic: no flags.  `movabs` is the
        // 64-bit immediate move form of `mov`; `not` writes its destination but
        // leaves every status flag unchanged.
        "mov" | "movabs" | "movzx" | "movsx" | "movsxd" | "lea" | "not" => FlagModel::none(),
        "push" | "pop" => FlagModel::none(),
        // Sign extension into RDX/RAX: no flags.
        "cdq" | "cqo" | "cwd" | "cdqe" | "cwde" | "cbw" => FlagModel::none(),
        // Control flow does not write flags (conditional forms read them, which
        // is not an arithmetic carry-in).
        "call" | "ret" | "syscall" => FlagModel::none(),
        // Fences and no-ops.
        "nop" | "endbr64" | "endbr32" | "hlt" | "ud2" | "pause" | "lfence" | "sfence"
        | "mfence" => FlagModel::none(),
        // DIV/IDIV leave every status flag undefined.
        "div" | "idiv" => FlagModel::new(None, DIV_WRITES),
        // Any other `j...` is a conditional/unconditional branch (no flag write).
        _ if mnemonic.starts_with('j') => FlagModel::none(),
        // Conditional moves and setcc read flags but do not write them.
        _ if mnemonic.starts_with("cmov") => FlagModel::none(),
        _ if mnemonic.starts_with("set") && mnemonic.len() > 3 => FlagModel::none(),
        _ => return None,
    };
    Some(model)
}

/// The authoritative flag effect model for one x86-64 instruction.
///
/// `mnemonic` is matched case-insensitively.  A GNU `objdump` width suffix
/// (`addq`, `cmpb`, `xorl`, …) is stripped when the bare mnemonic is modelled.
/// An instruction whose mnemonic is not modelled is refused rather than treated
/// as flag-neutral.
pub fn x86_flag_model(mnemonic: &str, _operands: &[String]) -> Result<FlagModel, FlagModelRefusal> {
    let lower = mnemonic.trim().to_ascii_lowercase();
    if let Some(model) = modeled(&lower) {
        return Ok(model);
    }
    if let Some(last) = lower.chars().last() {
        if matches!(last, 'b' | 'w' | 'l' | 'q') {
            let stem = &lower[..lower.len() - 1];
            if let Some(model) = modeled(stem) {
                return Ok(model);
            }
        }
    }
    Err(FlagModelRefusal::Unsupported { mnemonic: lower })
}

/// The width in bits of an x86-64 general-purpose register name, or `None`.
pub fn register_width(operand: &str) -> Option<u32> {
    let name = operand.trim().trim_start_matches('%').to_ascii_lowercase();
    const W64: &[&str] = &[
        "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "rip", "r8", "r9", "r10", "r11",
        "r12", "r13", "r14", "r15",
    ];
    const W32: &[&str] = &[
        "eax", "ebx", "ecx", "edx", "esi", "edi", "ebp", "esp", "eip", "r8d", "r9d", "r10d",
        "r11d", "r12d", "r13d", "r14d", "r15d",
    ];
    const W16: &[&str] = &[
        "ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "ip", "r8w", "r9w", "r10w", "r11w", "r12w",
        "r13w", "r14w", "r15w",
    ];
    const W8: &[&str] = &[
        "al", "ah", "bl", "bh", "cl", "ch", "dl", "dh", "sil", "dil", "bpl", "spl", "r8b", "r9b",
        "r10b", "r11b", "r12b", "r13b", "r14b", "r15b",
    ];
    if W64.contains(&name.as_str()) {
        Some(64)
    } else if W32.contains(&name.as_str()) {
        Some(32)
    } else if W16.contains(&name.as_str()) {
        Some(16)
    } else if W8.contains(&name.as_str()) {
        Some(8)
    } else {
        None
    }
}

/// The width in bits named by a memory-size prefix (`qword ptr` → 64), if any.
pub fn memory_width(operand: &str) -> Option<u32> {
    let lower = operand.trim().to_ascii_lowercase();
    if lower.starts_with("qword") {
        Some(64)
    } else if lower.starts_with("dword") {
        Some(32)
    } else if lower.starts_with("word") {
        Some(16)
    } else if lower.starts_with("byte") {
        Some(8)
    } else if lower.starts_with("tbyte") {
        Some(80)
    } else if lower.starts_with("xmmword") || lower.starts_with("oword") {
        Some(128)
    } else {
        None
    }
}

/// The width an operand names, from a register name or a memory-size prefix.
pub fn operand_width(operand: &str) -> Option<u32> {
    register_width(operand).or_else(|| memory_width(operand))
}

/// The operand width of an instruction in bits, decoded from its operands.
///
/// The first operand that names a width decides it (engine operand order puts
/// the destination first); an instruction with no explicitly sized operand is
/// modelled at the 64-bit default.  This is what the lifter reports as the
/// radix exponent, so a `32`-bit form is never silently treated as 64-bit.
pub fn instruction_width(operands: &[String]) -> u32 {
    operands
        .iter()
        .find_map(|operand| operand_width(operand))
        .unwrap_or(64)
}

/// A structured memory-operand identity.
///
/// Two operands that denote the same width and address decompose to equal
/// values even when their text differs (`qword ptr [rbx+0x8]` vs `[rbx + 0x8]`);
/// two different displacements do not.  The identity is the tuple of fields, not
/// the source text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MemoryState {
    pub width: u32,
    pub base: Option<String>,
    pub index: Option<String>,
    pub scale: u32,
    pub disp: i64,
}

impl MemoryState {
    /// Decompose a bracketed operand.  The width comes from a size prefix, or
    /// from `fallback_width` when the operand has none.  Returns `None` when the
    /// operand is not a bracketed memory reference this parser understands.
    pub fn parse(operand: &str, fallback_width: u32) -> Option<MemoryState> {
        let lower = operand.trim().to_ascii_lowercase();
        let width = memory_width(&lower).unwrap_or(fallback_width);
        let open = lower.find('[')?;
        let close = lower.rfind(']')?;
        if close <= open + 1 {
            return None;
        }
        let (base, index, scale, disp) = parse_address(&lower[open + 1..close])?;
        Some(MemoryState {
            width,
            base,
            index,
            scale,
            disp,
        })
    }

    /// Canonical rendering.  For the decoded Go fixtures this reproduces the
    /// lower-cased source text (`qword ptr [rax+0x8]`) so relations stay stable,
    /// while the identity above is structural.
    pub fn symbol(&self) -> String {
        let mut out = String::from(match self.width {
            8 => "byte ptr ",
            16 => "word ptr ",
            32 => "dword ptr ",
            64 => "qword ptr ",
            80 => "tbyte ptr ",
            128 => "xmmword ptr ",
            _ => "",
        });
        out.push('[');
        if let Some(base) = &self.base {
            out.push_str(base);
        }
        if let Some(index) = &self.index {
            if self.base.is_some() {
                out.push('+');
            }
            out.push_str(index);
            if self.scale != 1 {
                out.push_str(&format!("*{}", self.scale));
            }
        }
        if self.disp > 0 {
            out.push_str(&format!("+0x{:x}", self.disp));
        } else if self.disp < 0 {
            out.push_str(&format!("-0x{:x}", -self.disp));
        }
        out.push(']');
        out
    }
}

fn parse_address(inner: &str) -> Option<(Option<String>, Option<String>, u32, i64)> {
    let mut tokens: Vec<(i64, String)> = Vec::new();
    let mut token = String::new();
    let mut sign = 1i64;
    for ch in inner.chars() {
        match ch {
            '+' => {
                push_token(sign, &mut token, &mut tokens);
                sign = 1;
            }
            '-' => {
                push_token(sign, &mut token, &mut tokens);
                sign = -1;
            }
            _ if ch.is_whitespace() => push_token(sign, &mut token, &mut tokens),
            _ => token.push(ch),
        }
    }
    push_token(sign, &mut token, &mut tokens);

    let mut base = None;
    let mut index = None;
    let mut scale = 1u32;
    let mut disp = 0i64;
    for (sign, token) in tokens {
        if let Some((register, factor)) = token.split_once('*') {
            let register = address_register(register)?;
            if index.is_some() {
                return None;
            }
            let factor = parse_number(factor)?;
            if factor <= 0 || factor > i64::from(u32::MAX) {
                return None;
            }
            index = Some(register);
            scale = factor as u32;
        } else if let Some(register) = address_register(&token) {
            if base.is_none() {
                base = Some(register);
            } else if index.is_none() && scale == 1 {
                index = Some(register);
            } else {
                return None;
            }
        } else {
            let value = parse_number(&token)?;
            disp = disp.checked_add(sign.checked_mul(value)?)?;
        }
    }
    Some((base, index, scale, disp))
}

fn push_token(sign: i64, token: &mut String, tokens: &mut Vec<(i64, String)>) {
    if !token.is_empty() {
        tokens.push((sign, std::mem::take(token)));
    }
}

fn address_register(name: &str) -> Option<String> {
    let register = name.trim().trim_start_matches('%').to_ascii_lowercase();
    if register_width(&register).is_some() {
        Some(register)
    } else {
        None
    }
}

fn parse_number(text: &str) -> Option<i64> {
    let text = text.trim().trim_start_matches('$');
    if let Some(hex) = text.strip_prefix("0x") {
        i64::from_str_radix(hex, 16).ok()
    } else {
        text.parse::<i64>().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(mnemonic: &str) -> FlagModel {
        x86_flag_model(mnemonic, &[]).expect("the mnemonic is modelled")
    }

    fn reg_width(operand: &str) -> Option<u32> {
        register_width(operand)
    }

    #[test]
    fn adc_reads_and_writes_cf_and_also_writes_of() {
        let adc = model("adc");
        assert_eq!(adc.carry_in(), Some(FlagId::Cf));
        assert_eq!(adc.effect(FlagId::Cf), FlagEffect::Written);
        assert_eq!(adc.effect(FlagId::Of), FlagEffect::Written);
        let adcx = model("adcx");
        assert_eq!(adcx.carry_in(), Some(FlagId::Cf));
        assert_eq!(adcx.effect(FlagId::Cf), FlagEffect::Written);
        assert_eq!(adcx.effect(FlagId::Of), FlagEffect::Unchanged);
    }

    #[test]
    fn add_sub_neg_write_of_as_well_as_cf() {
        for mnemonic in ["add", "sub", "neg", "cmp"] {
            let effect = model(mnemonic);
            assert_eq!(effect.carry_in(), None, "{mnemonic} reads no carry");
            assert_eq!(
                effect.effect(FlagId::Cf),
                FlagEffect::Written,
                "{mnemonic} writes CF"
            );
            assert_eq!(
                effect.effect(FlagId::Of),
                FlagEffect::Written,
                "{mnemonic} writes OF"
            );
        }
    }

    #[test]
    fn inc_dec_write_of_and_leave_cf_alone() {
        for mnemonic in ["inc", "dec"] {
            let effect = model(mnemonic);
            assert_eq!(effect.effect(FlagId::Of), FlagEffect::Written);
            assert_eq!(effect.effect(FlagId::Cf), FlagEffect::Unchanged);
        }
    }

    #[test]
    fn logical_forms_clear_cf_and_of() {
        for mnemonic in ["and", "or", "xor", "test"] {
            let effect = model(mnemonic);
            assert_eq!(effect.effect(FlagId::Cf), FlagEffect::Zero);
            assert_eq!(effect.effect(FlagId::Of), FlagEffect::Zero);
            assert_eq!(effect.effect(FlagId::Af), FlagEffect::Undefined);
        }
    }

    #[test]
    fn mulx_touches_no_flags_and_mul_defines_cf_of() {
        let mulx = model("mulx");
        for flag in [FlagId::Cf, FlagId::Of, FlagId::Sf, FlagId::Zf] {
            assert_eq!(mulx.effect(flag), FlagEffect::Unchanged);
        }
        let mul = model("mul");
        assert_eq!(mul.effect(FlagId::Cf), FlagEffect::Written);
        assert_eq!(mul.effect(FlagId::Of), FlagEffect::Written);
        assert_eq!(mul.effect(FlagId::Sf), FlagEffect::Undefined);
    }

    #[test]
    fn shifts_define_cf_and_leave_of_undefined() {
        for mnemonic in ["shl", "shr", "sar"] {
            let effect = model(mnemonic);
            assert_eq!(effect.effect(FlagId::Cf), FlagEffect::Written);
            assert_eq!(effect.effect(FlagId::Of), FlagEffect::Undefined);
        }
    }

    #[test]
    fn unknown_and_width_suffixed_mnemonics() {
        assert!(matches!(
            x86_flag_model("vfmadd132ps", &[]),
            Err(FlagModelRefusal::Unsupported { .. })
        ));
        // GNU width suffixes are stripped onto the modelled stem.
        assert_eq!(model("adcq").carry_in(), Some(FlagId::Cf));
        assert_eq!(model("incq").effect(FlagId::Of), FlagEffect::Written);
        assert_eq!(model("cmpb").effect(FlagId::Of), FlagEffect::Written);
        // `sbb`/`sub` must not be mistaken for a suffixed form.
        assert_eq!(model("sbb").carry_in(), Some(FlagId::Cf));
    }

    #[test]
    fn operand_widths_are_decoded_and_not_fixed_at_64() {
        assert_eq!(reg_width("rax"), Some(64));
        assert_eq!(reg_width("eax"), Some(32));
        assert_eq!(reg_width("ax"), Some(16));
        assert_eq!(reg_width("al"), Some(8));
        assert_eq!(instruction_width(&["eax".into(), "ebx".into()]), 32);
        assert_eq!(instruction_width(&["rdx".into(), "0x0".into()]), 64);
        assert_eq!(
            instruction_width(&["qword ptr [rax]".into(), "rax".into()]),
            64
        );
        assert_eq!(instruction_width(&["dword ptr [rax]".into()]), 32);
    }

    #[test]
    fn branch_conditions_decode_and_negate() {
        assert_eq!(
            ConditionCode::from_mnemonic("JBE"),
            Some(ConditionCode::BelowOrEqual)
        );
        assert_eq!(
            ConditionCode::from_mnemonic("jnz"),
            Some(ConditionCode::NotZero)
        );
        assert_eq!(ConditionCode::from_mnemonic("jmp"), None);
        assert_eq!(ConditionCode::from_mnemonic("mov"), None);
        // `jbe` reads both flags; `jb` reads only CF.
        assert_eq!(
            ConditionCode::BelowOrEqual.reads(),
            &[FlagId::Cf, FlagId::Zf]
        );
        assert_eq!(ConditionCode::Below.reads(), &[FlagId::Cf]);
        // Negation is an involution and pairs the unsigned forms.
        assert_eq!(ConditionCode::BelowOrEqual.negate(), ConditionCode::Above);
        for code in [
            ConditionCode::BelowOrEqual,
            ConditionCode::Less,
            ConditionCode::Greater,
        ] {
            assert_eq!(code.negate().negate(), code);
        }
        assert_eq!(
            ConditionCode::BelowOrEqual.render("s11"),
            "(read CF s11 \\/ read ZF s11)"
        );
    }

    #[test]
    fn memory_operands_have_structural_identity() {
        let a = MemoryState::parse("qword ptr [rbx+0x8]", 64).expect("parsed");
        let b = MemoryState::parse("[rbx + 0x8]", 64).expect("parsed");
        assert_eq!(a, b, "equal address, equal identity");
        assert_eq!(a.symbol(), "qword ptr [rbx+0x8]");
        let c = MemoryState::parse("qword ptr [rbx+0x10]", 64).expect("parsed");
        assert_ne!(a, c, "different displacement, different identity");
        let d = MemoryState::parse("qword ptr [rbx]", 64).expect("parsed");
        assert_eq!(d.disp, 0);
        assert_eq!(d.base.as_deref(), Some("rbx"));
        assert_eq!(d.width, 64);
        let scaled = MemoryState::parse("qword ptr [rax+rbx*8+0x10]", 64).expect("parsed");
        assert_eq!(scaled.scale, 8);
        assert_eq!(scaled.disp, 0x10);
        let negative = MemoryState::parse("qword ptr [rbp-0x8]", 64).expect("parsed");
        assert_eq!(negative.disp, -8);
    }
}
