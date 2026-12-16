//! Typed kept-read frame for the `cmadd` answer library (XCII.692).
//!
//! The committed library declares `CMADD_REGS`, the register/flag list that
//! `X86_STEP_KEEP_TAC` keeps read equalities for while stepping.  The XCII.621
//! library hard-coded that list as the classic free roles (`R10`, `R11`,
//! `RBX`) plus the statement/body registers; widened register-role permutations
//! that use `R12`-`R15` therefore left the newly written registers outside the
//! kept-read frame.
//!
//! This module replaces the fixed list with a typed operator:
//!
//! * [`CmaddFrameRegister`] is the typed x86-64 general-register set with a
//!   canonical HOL rendering and a typed parse of decoded operands (64/32/16/8
//!   bit aliases).  Unsupported or reserved registers fail closed;
//! * [`CmaddKeptReadFrame`] derives the frame membership from the decoded
//!   [`CmaddRegisterRoles`] and the decoded instruction stream (operands and
//!   [`instruction_effects`]), so any allocatable role register used by the
//!   answer is included;
//! * rendering emits the exact committed `let CMADD_REGS = [...] ;;` phrase for
//!   the original role assignment, preserving byte identity, while widening the
//!   list for other assignments.
//!
//! No routine name, task id or object path is consulted: every input is a
//! typed role or a decoded instruction.

use std::collections::BTreeSet;

use super::cmadd::CmaddRegisterRoles;
use crate::tools::derive::{instruction_effects, Step};

/// The flags the `cmadd` route template assumes through the kept-read frame.
/// They are not general registers; the template reads `CF` and `ZF` at fixed
/// checkpoints, so both are always kept and rendered last.
const KEPT_READ_FLAGS: &[&str] = &["CF", "ZF"];

/// A typed x86-64 general register that may appear in the kept-read frame.
///
/// Declaration order is the canonical rendering order.  It deliberately matches
/// the committed original list (`RAX`, `RBX`, `RCX`, `RDX`, `RDI`, `RSI`,
/// `R8`..`R15`) so the original answer remains byte-identical.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CmaddFrameRegister {
    Rax,
    Rbx,
    Rcx,
    Rdx,
    Rdi,
    Rsi,
    R8,
    R9,
    R10,
    R11,
    R12,
    R13,
    R14,
    R15,
}

impl CmaddFrameRegister {
    /// Parse an exact canonical HOL register name (`RAX`..`R15`).
    ///
    /// Reserved/pointer registers (`RSP`, `RBP`, `RIP`) and names outside the
    /// x86-64 general-register file are refused; they are never silently
    /// dropped from a role or a decoded operand.
    pub fn parse_hol_name(name: &str) -> Result<Self, String> {
        match name {
            "RAX" => Ok(Self::Rax),
            "RBX" => Ok(Self::Rbx),
            "RCX" => Ok(Self::Rcx),
            "RDX" => Ok(Self::Rdx),
            "RDI" => Ok(Self::Rdi),
            "RSI" => Ok(Self::Rsi),
            "R8" => Ok(Self::R8),
            "R9" => Ok(Self::R9),
            "R10" => Ok(Self::R10),
            "R11" => Ok(Self::R11),
            "R12" => Ok(Self::R12),
            "R13" => Ok(Self::R13),
            "R14" => Ok(Self::R14),
            "R15" => Ok(Self::R15),
            "RSP" | "RBP" | "RIP" => Err(format!(
                "the cmadd kept-read frame refuses reserved register {name}"
            )),
            other => Err(format!(
                "the cmadd kept-read frame refuses unsupported register {other:?}"
            )),
        }
    }

    /// Parse a decoded x86 operand/register name including width aliases, as
    /// emitted by the Intel-syntax disassembler (`r13d`, `rax`, `r10`, ...).
    ///
    /// Returns `Ok(None)` only for a non-register immediate/target token (the
    /// caller has already stripped memory operands).  An identifier that looks
    /// like a register but is unknown is refused fail-closed.
    fn parse_operand_token(token: &str) -> Result<Option<Self>, String> {
        let raw = token.trim().trim_start_matches('%').to_ascii_lowercase();
        if raw.is_empty() {
            return Ok(None);
        }
        let reg = match raw.as_str() {
            "rax" | "eax" | "ax" | "al" | "ah" => Some(Self::Rax),
            "rbx" | "ebx" | "bx" | "bl" | "bh" => Some(Self::Rbx),
            "rcx" | "ecx" | "cx" | "cl" | "ch" => Some(Self::Rcx),
            "rdx" | "edx" | "dx" | "dl" | "dh" => Some(Self::Rdx),
            "rdi" | "edi" | "di" | "dil" => Some(Self::Rdi),
            "rsi" | "esi" | "si" | "sil" => Some(Self::Rsi),
            "r8" | "r8d" | "r8w" | "r8b" => Some(Self::R8),
            "r9" | "r9d" | "r9w" | "r9b" => Some(Self::R9),
            "r10" | "r10d" | "r10w" | "r10b" => Some(Self::R10),
            "r11" | "r11d" | "r11w" | "r11b" => Some(Self::R11),
            "r12" | "r12d" | "r12w" | "r12b" => Some(Self::R12),
            "r13" | "r13d" | "r13w" | "r13b" => Some(Self::R13),
            "r14" | "r14d" | "r14w" | "r14b" => Some(Self::R14),
            "r15" | "r15d" | "r15w" | "r15b" => Some(Self::R15),
            "rsp" | "esp" | "sp" | "spl" | "rip" | "eip" | "ip" => return Ok(None),
            "rbp" | "ebp" | "bp" | "bpl" => {
                return Err(format!(
                    "the cmadd kept-read frame refuses reserved register token {token:?}"
                ))
            }
            _ => {
                if looks_like_register_identifier(&raw) {
                    return Err(format!(
                        "the cmadd kept-read frame refuses unsupported register token {token:?}"
                    ));
                }
                return Ok(None);
            }
        };
        Ok(reg)
    }

    /// The canonical uppercase HOL name of this register.
    pub fn hol_name(self) -> &'static str {
        match self {
            Self::Rax => "RAX",
            Self::Rbx => "RBX",
            Self::Rcx => "RCX",
            Self::Rdx => "RDX",
            Self::Rdi => "RDI",
            Self::Rsi => "RSI",
            Self::R8 => "R8",
            Self::R9 => "R9",
            Self::R10 => "R10",
            Self::R11 => "R11",
            Self::R12 => "R12",
            Self::R13 => "R13",
            Self::R14 => "R14",
            Self::R15 => "R15",
        }
    }
}

/// True for a token that looks like an x86 register identifier (`r16`, `ymm0`,
/// `foo`) rather than an immediate or branch target.  Used only to choose the
/// fail-closed diagnostic for an unparseable operand.  The caller has already
/// removed numeric and symbol-target operands.
fn looks_like_register_identifier(token: &str) -> bool {
    let bytes = token.as_bytes();
    let first = match bytes.first() {
        Some(b) => *b,
        None => return false,
    };
    if !first.is_ascii_alphabetic() && first != b'%' {
        return false;
    }
    if token.starts_with('%') {
        return true;
    }
    // Branch targets and symbols contain punctuation such as `<...>`; these are
    // not registers.  Bare alphabetic identifiers are potential registers.
    token
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// True for a numeric literal (decimal or hex) possibly signed or `$`-prefixed.
fn is_numeric_literal(text: &str) -> bool {
    let t = text.trim().trim_start_matches('$');
    let t = t
        .strip_prefix('-')
        .or_else(|| t.strip_prefix('+'))
        .unwrap_or(t);
    if t.is_empty() {
        return false;
    }
    let (digits, radix) = if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        (hex, 16)
    } else {
        (t, 10)
    };
    !digits.is_empty() && digits.bytes().all(|b| (b as char).is_digit(radix))
}

/// Split a memory-addressing expression into leaf terms on `+`/`-`.
fn memory_terms(expr: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (idx, ch) in expr.char_indices() {
        if ch == '+' || ch == '-' {
            let term = expr[start..idx].trim();
            if !term.is_empty() {
                out.push(term);
            }
            start = idx + ch.len_utf8();
        }
    }
    let tail = expr[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

/// Collect every supported general register referenced by one decoded operand.
///
/// Memory operands (`QWORD PTR [rsi+r10*8]`) contribute their base/index
/// registers; immediates and branch targets contribute none.  A malformed
/// memory expression or an unsupported register is a typed error.
fn collect_operand_registers(
    operand: &str,
    set: &mut BTreeSet<CmaddFrameRegister>,
) -> Result<(), String> {
    let text = operand.trim();
    if text.is_empty() {
        return Ok(());
    }
    if let Some(open) = text.find('[') {
        let close = text[open + 1..]
            .find(']')
            .map(|i| open + 1 + i)
            .ok_or_else(|| {
                format!("the cmadd kept-read frame refuses malformed memory operand {operand:?}")
            })?;
        let expr = &text[open + 1..close];
        for term in memory_terms(expr) {
            if term.contains('*') {
                let factors: Vec<&str> = term.split('*').map(str::trim).collect();
                if factors.len() != 2 {
                    return Err(format!(
                        "the cmadd kept-read frame refuses ambiguous scaled index {term:?} in {operand:?}"
                    ));
                }
                let mut regs_seen = 0usize;
                for factor in factors {
                    if is_numeric_literal(factor) {
                        continue;
                    }
                    match CmaddFrameRegister::parse_operand_token(factor)? {
                        Some(reg) => {
                            regs_seen += 1;
                            set.insert(reg);
                        }
                        None => {
                            return Err(format!(
                                "the cmadd kept-read frame refuses unsupported memory term {factor:?} in {operand:?}"
                            ))
                        }
                    }
                }
                if regs_seen != 1 {
                    return Err(format!(
                        "the cmadd kept-read frame requires one register in scaled index {term:?} of {operand:?}"
                    ));
                }
            } else if is_numeric_literal(term) {
                continue;
            } else if let Some(reg) = CmaddFrameRegister::parse_operand_token(term)? {
                set.insert(reg);
            } else {
                return Err(format!(
                    "the cmadd kept-read frame refuses unsupported memory term {term:?} in {operand:?}"
                ));
            }
        }
        return Ok(());
    }
    if text.contains('(') && text.contains(',') {
        return Err(format!(
            "the cmadd kept-read frame refuses non-Intel memory operand {operand:?}"
        ));
    }
    if is_numeric_literal(text)
        || text.starts_with('$')
        || text.starts_with('<')
        || text.starts_with('"')
    {
        return Ok(());
    }
    // A branch target is rendered as `<hex> <symbol>`; anything whose first
    // character is a digit is an address/immediate, not a register.
    if text.as_bytes()[0].is_ascii_digit() {
        return Ok(());
    }
    if let Some(reg) = CmaddFrameRegister::parse_operand_token(text)? {
        set.insert(reg);
    } else if !text.contains('<') && !text.contains('>') {
        // An alphabetic token that did not parse as a register is ambiguous.
        if looks_like_register_identifier(text.trim_start_matches('%')) {
            return Err(format!(
                "the cmadd kept-read frame refuses ambiguous operand {operand:?}"
            ));
        }
    }
    Ok(())
}

/// The typed kept-read register/flag frame of the `cmadd` answer library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmaddKeptReadFrame {
    registers: Vec<CmaddFrameRegister>,
}

impl CmaddKeptReadFrame {
    /// Construct and validate a frame from an explicit canonical register list.
    pub fn new<S: AsRef<str>>(registers: &[S]) -> Result<Self, String> {
        let mut set = BTreeSet::new();
        for name in registers {
            set.insert(CmaddFrameRegister::parse_hol_name(name.as_ref())?);
        }
        if set.is_empty() {
            return Err("the cmadd kept-read frame is empty".to_string());
        }
        Ok(Self {
            registers: set.into_iter().collect(),
        })
    }

    /// Derive the frame from the decoded register roles and the decoded
    /// instruction effect/operand stream.
    ///
    /// Every role register is included, and every general register named by a
    /// decoded operand or written by a decoded instruction effect is included.
    /// Stack/instruction-pointer registers (`RSP`, `RIP`) are not kept-read
    /// state components; a reserved frame register (`RBP`) or an unmodelled
    /// instruction/operand is a typed error.
    pub fn from_decoded(roles: &CmaddRegisterRoles, steps: &[Step]) -> Result<Self, String> {
        roles.validate()?;
        let mut set = BTreeSet::new();
        for name in [&roles.i, &roles.h, &roles.r] {
            set.insert(CmaddFrameRegister::parse_hol_name(name)?);
        }
        for step in steps {
            let effects = instruction_effects(step, "x86").map_err(|error| {
                format!(
                    "the cmadd kept-read frame cannot classify decoded step {:?}: {error}",
                    step.raw
                )
            })?;
            for reg in &effects.registers {
                match reg.as_str() {
                    "rsp" | "rip" => continue,
                    lower => match CmaddFrameRegister::parse_operand_token(lower)? {
                        Some(typed) => {
                            set.insert(typed);
                        }
                        None => {
                            return Err(format!(
                                "the cmadd kept-read frame refuses effect register {reg:?} on step {:?}",
                                step.raw
                            ))
                        }
                    },
                }
            }
            for operand in &step.operands {
                collect_operand_registers(operand, &mut set)?;
            }
        }
        if set.is_empty() {
            return Err("the cmadd kept-read frame decoded no registers".to_string());
        }
        Ok(Self {
            registers: set.into_iter().collect(),
        })
    }

    /// Derive a frame from the canonical register tokens appearing in an
    /// expanded tactic expression.
    ///
    /// This compatibility operator exists for callers that only hold the
    /// expanded tactic (the legacy 4-argument answer assembly); the production
    /// emitter uses [`Self::from_decoded`].  Only exact canonical HOL register
    /// tokens are accepted, so tactic labels such as `R10ONE` are not mistaken
    /// for registers.  No unparseable token is silently treated as a register.
    pub fn from_tactic_tokens(tactic: &str) -> Result<Self, String> {
        let mut set = BTreeSet::new();
        let bytes = tactic.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if !(bytes[i].is_ascii_uppercase() || bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_uppercase() || bytes[i].is_ascii_digit() || bytes[i] == b'_')
            {
                i += 1;
            }
            let token = &tactic[start..i];
            if matches!(token, "RSP" | "RBP" | "RIP") {
                continue;
            }
            if let Ok(reg) = CmaddFrameRegister::parse_hol_name(token) {
                set.insert(reg);
            }
        }
        if set.is_empty() {
            return Err(
                "the cmadd kept-read frame found no register tokens in the tactic".to_string(),
            );
        }
        Ok(Self {
            registers: set.into_iter().collect(),
        })
    }

    /// The typed, canonically ordered general registers in the frame.
    pub fn registers(&self) -> &[CmaddFrameRegister] {
        &self.registers
    }

    /// Fail closed unless the frame contains every free role register.
    pub fn validate_for(&self, roles: &CmaddRegisterRoles) -> Result<(), String> {
        roles.validate()?;
        for (role, name) in [("i", &roles.i), ("h", &roles.h), ("r", &roles.r)] {
            let reg = CmaddFrameRegister::parse_hol_name(name)?;
            if !self.registers.contains(&reg) {
                return Err(format!(
                    "the cmadd kept-read frame omits the `{role}` role register {name}"
                ));
            }
        }
        Ok(())
    }

    /// Render the `let CMADD_REGS = [...] ;;` script phrase.
    ///
    /// The registers are emitted in canonical typed order followed by the two
    /// kept flags.  For the original role assignment this is byte-identical to
    /// the committed library phrase.
    pub fn render_definition(&self) -> Result<String, String> {
        if self.registers.is_empty() {
            return Err("the cmadd kept-read frame is empty".to_string());
        }
        let mut parts: Vec<String> = self
            .registers
            .iter()
            .map(|reg| format!("`{}`", reg.hol_name()))
            .collect();
        for flag in KEPT_READ_FLAGS {
            parts.push(format!("`{flag}`"));
        }
        Ok(format!("let CMADD_REGS = [{}];;", parts.join("; ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::derive::Step;

    fn step(index: usize, mnemonic: &str, operands: &[&str]) -> Step {
        Step::new(
            index,
            mnemonic,
            operands.iter().map(|op| op.to_string()).collect(),
        )
    }

    fn roles(i: &str, h: &str, r: &str) -> CmaddRegisterRoles {
        CmaddRegisterRoles {
            i: i.to_string(),
            h: h.to_string(),
            r: r.to_string(),
        }
    }

    #[test]
    fn original_roles_render_the_committed_kept_read_frame_byte_for_byte() {
        let roles = roles("R10", "R11", "RBX");
        let steps = vec![
            step(1, "push", &["rbx"]),
            step(2, "cmp", &["rdi", "rcx"]),
            step(3, "xor", &["r11", "r11"]),
            step(4, "mov", &["r9", "rdx"]),
            step(5, "mov", &["rax", "QWORD PTR [r8]"]),
            step(6, "mul", &["r9"]),
            step(7, "mov", &["r10d", "0x1"]),
            step(8, "adc", &["r11", "QWORD PTR [rsi+r10*8]"]),
            step(9, "sbb", &["rbx", "rbx"]),
            step(10, "pop", &["rbx"]),
        ];
        let frame = CmaddKeptReadFrame::from_decoded(&roles, &steps)
            .expect("the original roles decode a typed frame");
        assert_eq!(
            frame.render_definition().unwrap(),
            "let CMADD_REGS = [`RAX`; `RBX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `CF`; `ZF`];;"
        );
        frame
            .validate_for(&roles)
            .expect("all original role regs kept");
    }

    #[test]
    fn widened_roles_are_derived_from_decoded_roles_and_effects() {
        let roles = roles("R10", "R13", "R11");
        let steps = vec![
            step(1, "push", &["r13"]),
            step(2, "cmp", &["rdi", "rcx"]),
            step(3, "xor", &["r11", "r11"]),
            step(4, "mov", &["r9", "rdx"]),
            step(5, "mov", &["rax", "QWORD PTR [r8]"]),
            step(6, "mul", &["r9"]),
            step(7, "mov", &["r10d", "0x1"]),
            step(8, "adc", &["r11", "QWORD PTR [rsi+r12*8]"]),
            step(9, "sbb", &["r11", "r11"]),
            step(10, "mov", &["r13", "rdx"]),
            step(11, "pop", &["r13"]),
        ];
        let frame = CmaddKeptReadFrame::from_decoded(&roles, &steps)
            .expect("widened roles decode a typed frame");
        let rendered = frame.render_definition().unwrap();
        for reg in ["R10", "R11", "R12", "R13"] {
            assert!(
                rendered.contains(&format!("`{reg}`")),
                "widened frame must keep {reg}: {rendered}"
            );
        }
        assert!(
            !rendered.contains("`RBX`"),
            "RBX is not used by the widened decoded steps: {rendered}"
        );
        assert_eq!(
            rendered,
            "let CMADD_REGS = [`RAX`; `RCX`; `RDX`; `RDI`; `RSI`; `R8`; `R9`; `R10`; `R11`; `R12`; `R13`; `CF`; `ZF`];;"
        );
        frame
            .validate_for(&roles)
            .expect("all widened role regs kept");
    }

    #[test]
    fn frame_operator_refuses_unsupported_or_ambiguous_registers() {
        let bad_role = roles("R16", "R11", "RBX");
        assert!(bad_role
            .validate()
            .unwrap_err()
            .contains("unsupported register"));
        let reserved_role = roles("RBP", "R11", "RBX");
        assert!(reserved_role.validate().unwrap_err().contains("fixed ABI"));
        let good = roles("R10", "R13", "R11");
        let bad_memory = vec![step(1, "mov", &["rax", "QWORD PTR [r13*]"])];
        assert!(CmaddKeptReadFrame::from_decoded(&good, &bad_memory).is_err());
        let reserved_memory = vec![step(1, "mov", &["rax", "QWORD PTR [rbp]"])];
        assert!(CmaddKeptReadFrame::from_decoded(&good, &reserved_memory).is_err());
        let unknown_operand = vec![step(1, "add", &["rax", "ymm0"])];
        assert!(CmaddKeptReadFrame::from_decoded(&good, &unknown_operand).is_err());
        let mut frame = CmaddKeptReadFrame::new(&["RAX", "R13"]).unwrap();
        assert!(frame.validate_for(&good).is_err());
        frame = CmaddKeptReadFrame::new(&["RAX", "R10", "R11", "R13"]).unwrap();
        frame.validate_for(&good).expect("all role regs present");
    }

    #[test]
    fn tactic_token_frame_ignores_labels_and_extracts_exact_registers() {
        let tactic = "read R10 s0; SUBGOAL `R10ONE R0`; read R13 s1; read RIP s1";
        let frame = CmaddKeptReadFrame::from_tactic_tokens(tactic).unwrap();
        assert_eq!(
            frame.render_definition().unwrap(),
            "let CMADD_REGS = [`R10`; `R13`; `CF`; `ZF`];;"
        );
    }
}
