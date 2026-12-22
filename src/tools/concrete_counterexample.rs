//! Native port of `tools/concrete_counterexample.py` (T11.131.7d).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;

use crate::tools::big_math::BigInt;
use crate::tools::gov_util;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const MASK64: u64 = u64::MAX;
pub const SCHEMA: &str = "tekmerion.concrete-counterexample-search/v1";
pub const SUPPORTED_CONDS: &[&str] = &[
    "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le",
];
pub const SUPPORTED_MNEMONICS: &[&str] = &[
    "nop", "ret", "mov", "movz", "movk", "add", "adds", "adc", "adcs", "sub", "subs", "sbc",
    "sbcs", "mul", "umulh", "umull", "and", "orr", "eor", "neg", "cmp", "cmn", "csel", "cset",
    "csetm", "cneg", "cinv", "mvn", "clz", "ldr", "str", "ldrb", "strb", "ldp", "stp", "lsl",
    "lsr", "extr",
];

/// Historical straight-line ARM subset used when regenerating the committed
/// XCII.772 sampled-mutation evidence. The current model extends this set, but
/// historical reproducibility checks must keep the original refusals.
pub const SUPPORTED_MNEMONICS_LEGACY: &[&str] = &[
    "nop", "ret", "mov", "movz", "movk", "add", "adds", "adc", "adcs", "sub", "subs", "sbc",
    "sbcs", "mul", "umulh", "and", "orr", "eor", "neg", "cmp", "cmn", "csel", "ldr", "str", "ldp",
    "stp",
];

#[derive(Debug, Clone)]
pub struct Refusal {
    pub reason: String,
    pub detail: String,
}

impl Refusal {
    pub fn new(reason: impl Into<String>, detail: impl Into<String>) -> Self {
        Refusal {
            reason: reason.into(),
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.detail.is_empty() {
            write!(f, "{}", self.reason)
        } else {
            write!(f, "{}: {}", self.reason, self.detail)
        }
    }
}

fn malformed_routine(reason: &str, detail: impl Into<String>) -> Refusal {
    Refusal::new(reason, detail)
}

fn malformed_input(reason: &str, detail: impl Into<String>) -> Refusal {
    Refusal::new(reason, detail)
}

fn unsupported(reason: &str, detail: impl Into<String>) -> Refusal {
    Refusal::new(reason, detail)
}

fn strip_comment(line: &str) -> &str {
    line.split_once("//")
        .map(|(before, _)| before)
        .unwrap_or(line)
        .trim()
}

fn split_operands(text: &str) -> Result<Vec<String>, Refusal> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in text.chars() {
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth -= 1;
            if depth < 0 {
                return Err(malformed_routine("malformed-operand", "unbalanced ']'"));
            }
        }
        if ch == ',' && depth == 0 {
            let piece = current.trim().to_string();
            if piece.is_empty() {
                return Err(malformed_routine("malformed-operand", "empty operand"));
            }
            parts.push(piece);
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if depth != 0 {
        return Err(malformed_routine("malformed-operand", "unbalanced '['"));
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        parts.push(tail);
    }
    Ok(parts)
}

fn parse_reg(token: &str) -> Result<usize, Refusal> {
    let token = token.trim();
    if token == "xzr" {
        return Ok(32);
    }
    if token.starts_with('w') && token.len() <= 3 {
        return Err(unsupported(
            "unsupported-register-width",
            format!(
                "32-bit register {} is not modelled",
                gov_util::py_repr(token)
            ),
        ));
    }
    if token == "sp" {
        return Err(unsupported(
            "unsupported-register",
            "sp is modelled only as a memory base register",
        ));
    }
    let valid = if let Some(rest) = token.strip_prefix('x') {
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
            false
        } else {
            match rest.parse::<usize>() {
                Ok(number) => number <= 30 && number.to_string() == rest,
                Err(_) => false,
            }
        }
    } else {
        false
    };
    if !valid {
        return Err(malformed_routine(
            "malformed-register",
            format!("bad register {}", gov_util::py_repr(token)),
        ));
    }
    Ok(token[1..].parse::<usize>().unwrap_or(0))
}

/// Parse an X/W register for instructions where a 32-bit view is meaningful.
/// Returns (register index, is_32_bit). `xzr`/`wzr` map to the zero sentinel.
fn parse_wide_reg(token: &str) -> Result<(usize, bool), Refusal> {
    let token = token.trim();
    if token == "xzr" || token == "wzr" {
        return Ok((32, token == "wzr"));
    }
    if let Some(rest) = token.strip_prefix('w') {
        if !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit())
            && rest.parse::<usize>().map(|n| n <= 30).unwrap_or(false)
            && rest.parse::<usize>().unwrap().to_string() == rest
        {
            return Ok((rest.parse::<usize>().unwrap(), true));
        }
        return Err(malformed_routine(
            "malformed-register",
            format!("bad register {}", gov_util::py_repr(token)),
        ));
    }
    parse_reg(token).map(|index| (index, false))
}

fn parse_base_reg(token: &str) -> Result<usize, Refusal> {
    let token = token.trim();
    if token == "sp" {
        return Ok(31);
    }
    parse_reg(token)
}

fn int_regex_ok(token: &str) -> bool {
    let rest = token
        .strip_prefix('+')
        .or_else(|| token.strip_prefix('-'))
        .unwrap_or(token);
    if let Some(hex) = rest.strip_prefix("0x") {
        !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit())
    } else {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
    }
}

fn parse_mem_legacy(token: &str, arch_offset: i64) -> Result<MemArg, Refusal> {
    let token = token.trim();
    if !(token.starts_with('[') && token.ends_with(']')) {
        return Err(malformed_routine(
            "malformed-memory",
            format!("bad memory operand {}", gov_util::py_repr(token)),
        ));
    }
    let inner = token[1..token.len() - 1].trim();
    let (base, offset) = if inner.contains(',') {
        let pieces: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if pieces.len() != 2 {
            return Err(malformed_routine(
                "malformed-memory",
                format!("bad memory operand {}", gov_util::py_repr(token)),
            ));
        }
        let base = parse_reg(pieces[0])?;
        if !pieces[1].starts_with('#') {
            return Err(malformed_routine(
                "malformed-memory",
                format!("bad offset {}", gov_util::py_repr(pieces[1])),
            ));
        }
        let raw = parse_imm(pieces[1])?;
        (base, raw as i64)
    } else {
        (parse_reg(inner)?, 0i64)
    };
    if offset % arch_offset != 0 {
        return Err(malformed_routine(
            "malformed-memory",
            format!("offset {offset} is not a multiple of {arch_offset}"),
        ));
    }
    if offset < -(1i64 << 31) || offset > (1i64 << 31) {
        return Err(malformed_routine(
            "malformed-memory",
            format!("offset out of range: {offset}"),
        ));
    }
    Ok(MemArg {
        base,
        offset,
        index: None,
        writeback: None,
    })
}

fn parse_imm(token: &str) -> Result<u64, Refusal> {
    let mut token = token.trim();
    if let Some(rest) = token.strip_prefix('#') {
        token = rest.trim();
    }
    if let Some(rest) = token.strip_prefix('~') {
        let inner = parse_imm(rest)?;
        return Ok(!inner);
    }
    if !int_regex_ok(token) {
        return Err(malformed_routine(
            "malformed-immediate",
            format!("bad immediate {}", gov_util::py_repr(token)),
        ));
    }
    let (negative, rest) = match token.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, token.strip_prefix('+').unwrap_or(token)),
    };
    let parsed: i128 = if let Some(hex) = rest.strip_prefix("0x") {
        match i128::from_str_radix(hex, 16) {
            Ok(v) => {
                if negative {
                    -v
                } else {
                    v
                }
            }
            Err(_) => {
                return Err(malformed_routine(
                    "malformed-immediate",
                    format!("bad immediate {}", gov_util::py_repr(token)),
                ))
            }
        }
    } else {
        let trimmed = rest.trim_start_matches('0');
        if rest.len() > 1 && rest.starts_with('0') && !trimmed.is_empty() {
            return Err(malformed_routine(
                "malformed-immediate",
                format!("bad immediate {}", gov_util::py_repr(token)),
            ));
        }
        let digits = if trimmed.is_empty() { "0" } else { trimmed };
        match digits.parse::<i128>() {
            Ok(v) => {
                if negative {
                    -v
                } else {
                    v
                }
            }
            Err(_) => {
                return Err(malformed_routine(
                    "malformed-immediate",
                    format!("bad immediate {}", gov_util::py_repr(token)),
                ))
            }
        }
    };
    if parsed < -(1i128 << 63) || parsed > MASK64 as i128 {
        return Err(malformed_routine(
            "malformed-immediate",
            format!(
                "immediate out of 64-bit range: {}",
                gov_util::py_repr(token)
            ),
        ));
    }
    Ok(parsed as u64)
}

fn parse_shifted_imm(ops: &[String], index: usize) -> Result<u64, Refusal> {
    if ops.len() <= index {
        return Ok(0);
    }
    let raw = &ops[index];
    let text = raw.trim().to_lowercase();
    if !text.starts_with("lsl") {
        return Err(malformed_routine(
            "malformed-shift",
            format!("unsupported shift {}", gov_util::py_repr(raw)),
        ));
    }
    let rest = text[3..].trim();
    if rest.is_empty() {
        return Err(malformed_routine("malformed-shift", "missing shift amount"));
    }
    if !rest.starts_with('#') {
        return Err(malformed_routine(
            "malformed-shift",
            format!("bad shift {}", gov_util::py_repr(raw)),
        ));
    }
    let shift = parse_imm(rest)?;
    if !matches!(shift, 0 | 16 | 32 | 48) {
        return Err(malformed_routine(
            "malformed-shift",
            format!("bad mov immediate shift {shift}"),
        ));
    }
    Ok(shift)
}

#[derive(Debug, Clone)]
pub struct MemArg {
    pub base: usize,
    pub offset: i64,
    pub index: Option<(usize, u8)>,
    pub writeback: Option<i64>,
}

fn parse_mem(token: &str, arch_offset: i64) -> Result<MemArg, Refusal> {
    let original = token.trim();
    let mut token = original;
    let mut writeback: Option<i64> = None;
    if let Some(stripped) = token.strip_suffix('!') {
        token = stripped.trim();
        // Pre-index writeback: the offset is both the access displacement and
        // the base-register update.
    }
    let mut post_delta: Option<i64> = None;
    if !token.ends_with(']') {
        if let Some(close) = token.find(']') {
            let rest = token[close + 1..].trim();
            if !rest.starts_with(',') {
                return Err(malformed_routine(
                    "malformed-memory",
                    format!("bad memory operand {}", gov_util::py_repr(original)),
                ));
            }
            let raw = parse_imm(rest[1..].trim())?;
            post_delta = Some(raw as i64);
            token = token[..=close].trim();
        }
    }
    if !(token.starts_with('[') && token.ends_with(']')) {
        return Err(malformed_routine(
            "malformed-memory",
            format!("bad memory operand {}", gov_util::py_repr(original)),
        ));
    }
    let inner = token[1..token.len() - 1].trim();
    let mut base = 0usize;
    let mut offset = 0i64;
    let mut index: Option<(usize, u8)> = None;
    if inner.contains(',') {
        let pieces: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if pieces.len() != 2 && pieces.len() != 3 {
            return Err(malformed_routine(
                "malformed-memory",
                format!("bad memory operand {}", gov_util::py_repr(original)),
            ));
        }
        base = parse_base_reg(pieces[0])?;
        let second = pieces[1];
        if second.starts_with('#') {
            if pieces.len() != 2 {
                return Err(malformed_routine(
                    "malformed-memory",
                    format!("bad memory operand {}", gov_util::py_repr(original)),
                ));
            }
            offset = parse_imm(second)? as i64;
        } else {
            let idx = parse_reg(second)?;
            let shift = if pieces.len() == 3 {
                let text = pieces[2].trim().to_lowercase();
                if !text.starts_with("lsl") {
                    return Err(malformed_routine(
                        "malformed-memory",
                        format!("unsupported index shift {}", gov_util::py_repr(pieces[2])),
                    ));
                }
                let rest = text[3..].trim();
                if !rest.starts_with('#') {
                    return Err(malformed_routine(
                        "malformed-memory",
                        format!("bad index shift {}", gov_util::py_repr(pieces[2])),
                    ));
                }
                let amount = parse_imm(rest)? as u8;
                if amount > 63 {
                    return Err(malformed_routine(
                        "malformed-memory",
                        format!("index shift out of range: {amount}"),
                    ));
                }
                amount
            } else {
                0
            };
            index = Some((idx, shift));
        }
    } else {
        base = parse_base_reg(inner)?;
    }
    if offset % arch_offset != 0 {
        return Err(malformed_routine(
            "malformed-memory",
            format!("offset {offset} is not a multiple of {arch_offset}"),
        ));
    }
    if offset < -(1i64 << 31) || offset > (1i64 << 31) {
        return Err(malformed_routine(
            "malformed-memory",
            format!("offset out of range: {offset}"),
        ));
    }
    if let Some(delta) = post_delta {
        if delta % arch_offset != 0 {
            return Err(malformed_routine(
                "malformed-memory",
                format!("post-index offset {delta} is not a multiple of {arch_offset}"),
            ));
        }
        if delta < -(1i64 << 31) || delta > (1i64 << 31) {
            return Err(malformed_routine(
                "malformed-memory",
                format!("post-index offset out of range: {delta}"),
            ));
        }
        writeback = Some(delta);
    } else if original.ends_with('!') {
        writeback = Some(offset);
    }
    Ok(MemArg {
        base,
        offset,
        index,
        writeback,
    })
}

fn parse_lsl_shift(token: &str) -> Result<u8, Refusal> {
    let text = token.trim().to_lowercase();
    if !text.starts_with("lsl") {
        return Err(malformed_routine(
            "malformed-shift",
            format!("unsupported shift {}", gov_util::py_repr(token)),
        ));
    }
    let rest = text[3..].trim();
    if !rest.starts_with('#') {
        return Err(malformed_routine(
            "malformed-shift",
            format!("bad shift {}", gov_util::py_repr(token)),
        ));
    }
    let amount = parse_imm(rest)?;
    if amount > 63 {
        return Err(malformed_routine(
            "malformed-shift",
            format!("shift out of range: {amount}"),
        ));
    }
    Ok(amount as u8)
}

fn parse_reg_or_imm(token: &str) -> Result<(bool, u64), Refusal> {
    let token = token.trim();
    if token == "xzr" || parse_reg(token).is_ok() {
        return Ok((true, parse_reg(token)? as u64));
    }
    Ok((false, parse_imm(token)?))
}

#[derive(Debug, Clone)]
pub enum Op {
    Nop,
    Ret,
    MovReg(usize, usize),
    MovImm(usize, u64),
    Movk(usize, u64, u64),
    AddReg(usize, usize, usize),
    AddRegShift(usize, usize, usize, u8),
    AddImm(usize, usize, u64),
    AddsReg(usize, usize, usize),
    AddsRegShift(usize, usize, usize, u8),
    AddsImm(usize, usize, u64),
    Adc(usize, usize, usize),
    Adcs(usize, usize, usize),
    SubReg(usize, usize, usize),
    SubRegShift(usize, usize, usize, u8),
    SubImm(usize, usize, u64),
    SubsReg(usize, usize, usize),
    SubsRegShift(usize, usize, usize, u8),
    SubsImm(usize, usize, u64),
    Sbc(usize, usize, usize),
    Sbcs(usize, usize, usize),
    Mul(usize, usize, usize),
    Umulh(usize, usize, usize),
    Umull(usize, usize, usize),
    AndReg(usize, usize, usize),
    AndImm(usize, usize, u64),
    OrrReg(usize, usize, usize),
    OrrImm(usize, usize, u64),
    EorReg(usize, usize, usize),
    EorImm(usize, usize, u64),
    Neg(usize, usize),
    CmpReg(usize, usize),
    CmpImm(usize, u64),
    CmnReg(usize, usize),
    CmnImm(usize, u64),
    Csel(usize, usize, usize, String),
    Cset(usize, String),
    Csetm(usize, String),
    Cneg(usize, usize, String),
    Cinv(usize, usize, String),
    Mvn(usize, usize),
    Clz(usize, usize),
    LslImm(usize, usize, u8),
    LsrImm(usize, usize, u8),
    LslReg(usize, usize, usize),
    LsrReg(usize, usize, usize),
    Extr(usize, usize, usize, u8),
    Ldr(usize, MemArg),
    Str(usize, MemArg),
    Ldrb(usize, MemArg),
    Strb(usize, MemArg),
    Ldp(usize, usize, MemArg),
    Stp(usize, usize, MemArg),
}

fn compile_one(line: &str, line_no: usize, legacy: bool) -> Result<Op, Refusal> {
    let text = strip_comment(line);
    if text.is_empty() {
        return Err(malformed_routine(
            "empty-instruction",
            format!("line {line_no} is empty"),
        ));
    }
    let trimmed = text.trim();
    let split_at = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    let mnemonic = trimmed[..split_at].to_lowercase();
    let operand_text = trimmed[split_at..].trim();
    if mnemonic.ends_with(':') {
        return Err(unsupported(
            "unsupported-label",
            format!("line {line_no}: label {}", gov_util::py_repr(&mnemonic)),
        ));
    }
    let allowed = if legacy {
        SUPPORTED_MNEMONICS_LEGACY
    } else {
        SUPPORTED_MNEMONICS
    };
    if !allowed.contains(&mnemonic.as_str()) {
        return Err(unsupported(
            "unsupported-instruction",
            format!(
                "line {line_no}: mnemonic {} not modelled",
                gov_util::py_repr(&mnemonic)
            ),
        ));
    }
    let ops = if operand_text.is_empty() {
        Vec::new()
    } else {
        let raw = split_operands(operand_text)?;
        // Re-join post-index memory operands such as `[sp], #16`, whose
        // separating comma is between the closing bracket and the immediate.
        let mut merged: Vec<String> = Vec::new();
        let mut index = 0usize;
        while index < raw.len() {
            if index + 1 < raw.len()
                && raw[index].trim_end().ends_with(']')
                && raw[index + 1].trim_start().starts_with('#')
            {
                merged.push(format!(
                    "{}, {}",
                    raw[index].trim_end(),
                    raw[index + 1].trim_start()
                ));
                index += 2;
            } else {
                merged.push(raw[index].clone());
                index += 1;
            }
        }
        merged
    };
    let need = |count: usize| -> Result<(), Refusal> {
        if ops.len() != count {
            return Err(malformed_routine(
                "malformed-operand-count",
                format!(
                    "line {line_no}: {mnemonic} expects {count} operand(s), got {}",
                    ops.len()
                ),
            ));
        }
        Ok(())
    };
    let reg = |index: usize| parse_reg(&ops[index]);
    match mnemonic.as_str() {
        "nop" => {
            need(0)?;
            Ok(Op::Nop)
        }
        "ret" => {
            need(0)?;
            Ok(Op::Ret)
        }
        "mov" => {
            need(2)?;
            let d = reg(0)?;
            let (is_reg, value) = parse_reg_or_imm(&ops[1])?;
            if is_reg {
                Ok(Op::MovReg(d, value as usize))
            } else {
                Ok(Op::MovImm(d, value))
            }
        }
        "movz" => {
            if ops.len() != 2 && ops.len() != 3 {
                return Err(malformed_routine(
                    "malformed-operand-count",
                    format!("line {line_no}: movz expects 2 or 3"),
                ));
            }
            let d = reg(0)?;
            let imm = parse_imm(&ops[1])?;
            if imm > 0xFFFF {
                return Err(malformed_routine(
                    "malformed-immediate",
                    format!("line {line_no}: movz imm > 16 bits"),
                ));
            }
            let shift = parse_shifted_imm(&ops, 2)?;
            Ok(Op::MovImm(d, (imm << shift) & MASK64))
        }
        "movk" => {
            if ops.len() != 2 && ops.len() != 3 {
                return Err(malformed_routine(
                    "malformed-operand-count",
                    format!("line {line_no}: movk expects 2 or 3"),
                ));
            }
            let d = reg(0)?;
            let imm = parse_imm(&ops[1])?;
            if imm > 0xFFFF {
                return Err(malformed_routine(
                    "malformed-immediate",
                    format!("line {line_no}: movk imm > 16 bits"),
                ));
            }
            let shift = parse_shifted_imm(&ops, 2)?;
            Ok(Op::Movk(d, imm, shift))
        }
        "add" | "adds" | "sub" | "subs" => {
            if ops.len() != 3 && ops.len() != 4 {
                return Err(malformed_routine(
                    "malformed-operand-count",
                    format!(
                        "line {line_no}: {mnemonic} expects 3 or 4 operand(s), got {}",
                        ops.len()
                    ),
                ));
            }
            let d = reg(0)?;
            let n = reg(1)?;
            let (is_reg, value) = parse_reg_or_imm(&ops[2])?;
            if ops.len() == 4 {
                if !is_reg {
                    return Err(malformed_routine(
                        "malformed-operand",
                        format!("line {line_no}: shifted {mnemonic} requires a register source"),
                    ));
                }
                let shift = parse_lsl_shift(&ops[3])?;
                return Ok(match mnemonic.as_str() {
                    "add" => Op::AddRegShift(d, n, value as usize, shift),
                    "adds" => Op::AddsRegShift(d, n, value as usize, shift),
                    "sub" => Op::SubRegShift(d, n, value as usize, shift),
                    _ => Op::SubsRegShift(d, n, value as usize, shift),
                });
            }
            Ok(match (mnemonic.as_str(), is_reg) {
                ("add", true) => Op::AddReg(d, n, value as usize),
                ("add", false) => Op::AddImm(d, n, value),
                ("adds", true) => Op::AddsReg(d, n, value as usize),
                ("adds", false) => Op::AddsImm(d, n, value),
                ("sub", true) => Op::SubReg(d, n, value as usize),
                ("sub", false) => Op::SubImm(d, n, value),
                ("subs", true) => Op::SubsReg(d, n, value as usize),
                _ => Op::SubsImm(d, n, value),
            })
        }
        "adc" | "adcs" | "sbc" | "sbcs" | "mul" | "umulh" => {
            need(3)?;
            let d = reg(0)?;
            let n = reg(1)?;
            let m = reg(2)?;
            Ok(match mnemonic.as_str() {
                "adc" => Op::Adc(d, n, m),
                "adcs" => Op::Adcs(d, n, m),
                "sbc" => Op::Sbc(d, n, m),
                "sbcs" => Op::Sbcs(d, n, m),
                "mul" => Op::Mul(d, n, m),
                _ => Op::Umulh(d, n, m),
            })
        }
        "and" | "orr" | "eor" => {
            need(3)?;
            let d = reg(0)?;
            let n = reg(1)?;
            let (is_reg, value) = parse_reg_or_imm(&ops[2])?;
            Ok(match (mnemonic.as_str(), is_reg) {
                ("and", true) => Op::AndReg(d, n, value as usize),
                ("and", false) => Op::AndImm(d, n, value),
                ("orr", true) => Op::OrrReg(d, n, value as usize),
                ("orr", false) => Op::OrrImm(d, n, value),
                ("eor", true) => Op::EorReg(d, n, value as usize),
                _ => Op::EorImm(d, n, value),
            })
        }
        "neg" => {
            need(2)?;
            Ok(Op::Neg(reg(0)?, reg(1)?))
        }
        "cmp" | "cmn" => {
            need(2)?;
            let n = reg(0)?;
            let (is_reg, value) = parse_reg_or_imm(&ops[1])?;
            Ok(match (mnemonic.as_str(), is_reg) {
                ("cmp", true) => Op::CmpReg(n, value as usize),
                ("cmp", false) => Op::CmpImm(n, value),
                ("cmn", true) => Op::CmnReg(n, value as usize),
                _ => Op::CmnImm(n, value),
            })
        }
        "csel" => {
            need(4)?;
            let d = reg(0)?;
            let n = reg(1)?;
            let m = reg(2)?;
            let cond = ops[3].trim().to_lowercase();
            if !SUPPORTED_CONDS.contains(&cond.as_str()) {
                return Err(unsupported(
                    "unsupported-condition",
                    format!("line {line_no}: condition {}", gov_util::py_repr(&cond)),
                ));
            }
            Ok(Op::Csel(d, n, m, cond))
        }
        "cset" | "csetm" => {
            need(2)?;
            let d = reg(0)?;
            let cond = ops[1].trim().to_lowercase();
            if !SUPPORTED_CONDS.contains(&cond.as_str()) {
                return Err(unsupported(
                    "unsupported-condition",
                    format!("line {line_no}: condition {}", gov_util::py_repr(&cond)),
                ));
            }
            Ok(if mnemonic == "cset" {
                Op::Cset(d, cond)
            } else {
                Op::Csetm(d, cond)
            })
        }
        "cneg" | "cinv" => {
            need(3)?;
            let d = reg(0)?;
            let n = reg(1)?;
            let cond = ops[2].trim().to_lowercase();
            if !SUPPORTED_CONDS.contains(&cond.as_str()) {
                return Err(unsupported(
                    "unsupported-condition",
                    format!("line {line_no}: condition {}", gov_util::py_repr(&cond)),
                ));
            }
            Ok(if mnemonic == "cneg" {
                Op::Cneg(d, n, cond)
            } else {
                Op::Cinv(d, n, cond)
            })
        }
        "mvn" => {
            need(2)?;
            Ok(Op::Mvn(reg(0)?, reg(1)?))
        }
        "clz" => {
            need(2)?;
            Ok(Op::Clz(reg(0)?, reg(1)?))
        }
        "lsl" | "lsr" => {
            need(3)?;
            let d = reg(0)?;
            let n = reg(1)?;
            let raw = &ops[2];
            let (is_imm, value) = parse_reg_or_imm(raw)?;
            if is_imm {
                Ok(if mnemonic == "lsl" {
                    Op::LslReg(d, n, value as usize)
                } else {
                    Op::LsrReg(d, n, value as usize)
                })
            } else {
                if value > 63 {
                    return Err(malformed_routine(
                        "malformed-shift",
                        format!("line {line_no}: shift out of range: {value}"),
                    ));
                }
                Ok(if mnemonic == "lsl" {
                    Op::LslImm(d, n, value as u8)
                } else {
                    Op::LsrImm(d, n, value as u8)
                })
            }
        }
        "extr" => {
            need(4)?;
            let d = reg(0)?;
            let n = reg(1)?;
            let m = reg(2)?;
            let lsb = parse_imm(&ops[3])?;
            if lsb > 63 {
                return Err(malformed_routine(
                    "malformed-shift",
                    format!("line {line_no}: extr lsb out of range: {lsb}"),
                ));
            }
            Ok(Op::Extr(d, n, m, lsb as u8))
        }
        "umull" => {
            need(3)?;
            let d = reg(0)?;
            let (n, n_w) = parse_wide_reg(&ops[1])?;
            let (m, m_w) = parse_wide_reg(&ops[2])?;
            if !n_w || !m_w {
                return Err(unsupported(
                    "unsupported-operand-form",
                    format!("line {line_no}: umull requires 32-bit w source registers"),
                ));
            }
            Ok(Op::Umull(d, n, m))
        }
        "ldr" | "str" => {
            need(2)?;
            let d = reg(0)?;
            let mem = if legacy {
                parse_mem_legacy(&ops[1], 8)?
            } else {
                parse_mem(&ops[1], 8)?
            };
            Ok(if mnemonic == "ldr" {
                Op::Ldr(d, mem)
            } else {
                Op::Str(d, mem)
            })
        }
        "ldrb" | "strb" => {
            need(2)?;
            let d = parse_wide_reg(&ops[0])?.0;
            let mem = parse_mem(&ops[1], 1)?;
            Ok(if mnemonic == "ldrb" {
                Op::Ldrb(d, mem)
            } else {
                Op::Strb(d, mem)
            })
        }
        "ldp" | "stp" => {
            need(3)?;
            let d1 = reg(0)?;
            let d2 = reg(1)?;
            let mem = if legacy {
                parse_mem_legacy(&ops[2], 8)?
            } else {
                parse_mem(&ops[2], 8)?
            };
            Ok(if mnemonic == "ldp" {
                Op::Ldp(d1, d2, mem)
            } else {
                Op::Stp(d1, d2, mem)
            })
        }
        _ => Err(unsupported(
            "unsupported-instruction",
            format!(
                "line {line_no}: mnemonic {} not modelled",
                gov_util::py_repr(&mnemonic)
            ),
        )),
    }
}

#[derive(Debug, Clone)]
pub struct Routine {
    pub name: String,
    pub arch: String,
    pub source_lines: Vec<String>,
    pub ops: Vec<Op>,
    pub sha256: String,
}

fn normalize_arch(arch: &str) -> Result<String, Refusal> {
    let value = arch.trim().to_lowercase();
    if matches!(value.as_str(), "arm" | "aarch64" | "arm64") {
        Ok("arm".to_string())
    } else {
        Err(unsupported(
            "unsupported-arch",
            format!(
                "architecture {} is not modelled (supported: arm)",
                gov_util::py_repr(arch)
            ),
        ))
    }
}

pub fn compile_routine(
    name: &str,
    arch: &str,
    instructions: &[String],
) -> Result<Routine, Refusal> {
    compile_routine_with_profile(name, arch, instructions, false)
}

/// Compile with the historical subset used to regenerate committed XCII.772
/// evidence. New mnemonics/memory forms are refused exactly as before.
pub fn compile_routine_legacy(
    name: &str,
    arch: &str,
    instructions: &[String],
) -> Result<Routine, Refusal> {
    compile_routine_with_profile(name, arch, instructions, true)
}

fn compile_routine_with_profile(
    name: &str,
    arch: &str,
    instructions: &[String],
    legacy: bool,
) -> Result<Routine, Refusal> {
    if name.trim().is_empty() {
        return Err(malformed_routine(
            "malformed-routine",
            "routine name must be non-empty",
        ));
    }
    let arch_norm = normalize_arch(arch)?;
    let mut cleaned: Vec<String> = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    for (index, line) in instructions.iter().enumerate() {
        let line_no = index + 1;
        let text = strip_comment(line);
        if text.is_empty() {
            continue;
        }
        cleaned.push(text.to_string());
        ops.push(compile_one(text, line_no, legacy)?);
    }
    if ops.is_empty() {
        return Err(malformed_routine(
            "empty-routine",
            "routine has no instructions",
        ));
    }
    if !matches!(ops.last(), Some(Op::Ret)) {
        return Err(malformed_routine(
            "missing-ret",
            "last instruction must be ret",
        ));
    }
    for (index, op) in ops[..ops.len() - 1].iter().enumerate() {
        if matches!(op, Op::Ret) {
            return Err(malformed_routine(
                "instruction-after-ret",
                format!("ret appears before the end (instruction {})", index + 1),
            ));
        }
    }
    let canonical = format!("{}\n", cleaned.join("\n"));
    let digest = sha256::hex(canonical.as_bytes());
    Ok(Routine {
        name: name.trim().to_string(),
        arch: arch_norm,
        source_lines: cleaned,
        ops,
        sha256: digest,
    })
}

#[derive(Debug, Clone)]
pub struct Execution {
    pub registers: Vec<u64>,
    pub flags: BTreeMap<String, u8>,
    pub memory: BTreeMap<u64, u8>,
    pub steps: usize,
    pub terminated_by: String,
}

fn read64(mem: &BTreeMap<u64, u8>, addr: u64) -> u64 {
    let mut value = 0u64;
    for k in 0..8u64 {
        let byte = *mem.get(&addr.wrapping_add(k)).unwrap_or(&0) as u64;
        value |= byte << (8 * k);
    }
    value
}

fn write64(mem: &mut BTreeMap<u64, u8>, addr: u64, value: u64) {
    for k in 0..8u64 {
        mem.insert(addr.wrapping_add(k), ((value >> (8 * k)) & 0xFF) as u8);
    }
}

/// Public memory helpers for ported concrete tasks.
pub fn write_memory64(mem: &mut BTreeMap<u64, u8>, addr: u64, value: u64) {
    write64(mem, addr, value);
}

pub fn read_memory64(mem: &BTreeMap<u64, u8>, addr: u64) -> u64 {
    read64(mem, addr)
}

pub fn limbs_u64(value: &BigInt, n: usize) -> Vec<u64> {
    limbs_big(value, n)
}

fn cond_holds(cond: &str, flags: &BTreeMap<String, u8>) -> bool {
    let n = flags.get("N").copied().unwrap_or(0);
    let z = flags.get("Z").copied().unwrap_or(0);
    let c = flags.get("C").copied().unwrap_or(0);
    let v = flags.get("V").copied().unwrap_or(0);
    match cond {
        "eq" => z == 1,
        "ne" => z == 0,
        "cs" | "hs" => c == 1,
        "cc" | "lo" => c == 0,
        "mi" => n == 1,
        "pl" => n == 0,
        "vs" => v == 1,
        "vc" => v == 0,
        "hi" => c == 1 && z == 0,
        "ls" => c == 0 || z == 1,
        "ge" => n == v,
        "lt" => n != v,
        "gt" => z == 0 && n == v,
        "le" => z == 1 || n != v,
        _ => false,
    }
}

pub fn execute(
    routine: &Routine,
    registers: &[u64],
    memory: &BTreeMap<u64, u8>,
    max_steps: Option<usize>,
    initial_flags: Option<&BTreeMap<String, u8>>,
) -> Result<Execution, Refusal> {
    let mut regs = if registers.len() == 31 {
        let mut v = registers.to_vec();
        v.push(0);
        v
    } else if registers.len() == 32 {
        registers.to_vec()
    } else {
        return Err(malformed_input(
            "malformed-input",
            "registers list must have 31 or 32 entries",
        ));
    };
    // Index 31 is the stack pointer (SP), initialised to zero for the
    // straight-line concrete model; index 32 is the XZR/WZR zero sentinel.
    regs[31] = 0;
    let mut mem = memory.clone();
    let mut flags = BTreeMap::new();
    for name in ["N", "Z", "C", "V"] {
        flags.insert(name.to_string(), 0u8);
    }
    if let Some(initial) = initial_flags {
        for (name, value) in initial {
            if !flags.contains_key(name) {
                return Err(malformed_input(
                    "malformed-flags",
                    format!("unknown flag(s): {name}"),
                ));
            }
            if !matches!(*value, 0 | 1) {
                return Err(malformed_input(
                    "malformed-flags",
                    format!("flag {name} must be 0 or 1"),
                ));
            }
            flags.insert(name.clone(), *value);
        }
    }
    let limit = (routine.ops.len() + 1).max(max_steps.unwrap_or(0));
    let get = |reg: usize, regs: &Vec<u64>| -> u64 {
        if reg == 32 {
            0
        } else {
            regs[reg]
        }
    };
    let put = |reg: usize, value: u64, regs: &mut Vec<u64>| {
        if reg != 32 {
            regs[reg] = value;
        }
    };
    let mem_address = |m: &MemArg, regs: &Vec<u64>| -> u64 {
        let mut addr = get(m.base, regs).wrapping_add(m.offset as u64);
        if let Some((index_reg, shift)) = m.index {
            addr = addr.wrapping_add(get(index_reg, regs) << shift);
        }
        addr
    };
    let set_add_flags =
        |flags: &mut BTreeMap<String, u8>, lhs: u64, rhs: u64, result: u64, full: u128| {
            flags.insert("C".to_string(), ((full >> 64) & 1) as u8);
            flags.insert("N".to_string(), ((result >> 63) & 1) as u8);
            flags.insert("Z".to_string(), if result == 0 { 1 } else { 0 });
            flags.insert(
                "V".to_string(),
                (((!(lhs ^ rhs) & (lhs ^ result)) >> 63) & 1) as u8,
            );
        };
    let set_sub_flags =
        |flags: &mut BTreeMap<String, u8>, lhs: u64, rhs: u64, bin: u64, result: u64| {
            flags.insert(
                "C".to_string(),
                if (lhs as u128) >= (rhs as u128 + bin as u128) {
                    1
                } else {
                    0
                },
            );
            flags.insert("N".to_string(), ((result >> 63) & 1) as u8);
            flags.insert("Z".to_string(), if result == 0 { 1 } else { 0 });
            flags.insert(
                "V".to_string(),
                ((((lhs ^ rhs) & (lhs ^ result)) >> 63) & 1) as u8,
            );
        };
    let mut steps = 0usize;
    for op in &routine.ops {
        steps += 1;
        if steps > limit {
            return Err(Refusal::new(
                "step-limit",
                format!("exceeded {limit} instructions"),
            ));
        }
        match op {
            Op::Nop => {}
            Op::Ret => {
                return Ok(Execution {
                    registers: regs,
                    flags,
                    memory: mem,
                    steps,
                    terminated_by: "ret".to_string(),
                })
            }
            Op::MovReg(d, n) => {
                let v = get(*n, &regs);
                put(*d, v, &mut regs);
            }
            Op::MovImm(d, imm) => put(*d, *imm, &mut regs),
            Op::Movk(d, imm, shift) => {
                let current = get(*d, &regs);
                let mask = !(0xFFFFu64 << shift);
                put(*d, (current & mask) | ((*imm & 0xFFFF) << shift), &mut regs);
            }
            Op::AddReg(d, n, m) => {
                let v = get(*n, &regs).wrapping_add(get(*m, &regs));
                put(*d, v, &mut regs);
            }
            Op::AddRegShift(d, n, m, shift) => {
                let v = get(*n, &regs).wrapping_add(get(*m, &regs) << *shift);
                put(*d, v, &mut regs);
            }
            Op::AddImm(d, n, imm) => {
                let v = get(*n, &regs).wrapping_add(*imm);
                put(*d, v, &mut regs);
            }
            Op::AddsReg(d, n, m) => {
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs);
                let full = lhs as u128 + rhs as u128;
                let result = full as u64;
                set_add_flags(&mut flags, lhs, rhs, result, full);
                put(*d, result, &mut regs);
            }
            Op::AddsRegShift(d, n, m, shift) => {
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs) << *shift;
                let full = lhs as u128 + rhs as u128;
                let result = full as u64;
                set_add_flags(&mut flags, lhs, rhs, result, full);
                put(*d, result, &mut regs);
            }
            Op::AddsImm(d, n, imm) => {
                let lhs = get(*n, &regs);
                let rhs = *imm;
                let full = lhs as u128 + rhs as u128;
                let result = full as u64;
                set_add_flags(&mut flags, lhs, rhs, result, full);
                put(*d, result, &mut regs);
            }
            Op::Adc(d, n, m) => {
                let c = *flags.get("C").unwrap_or(&0) as u64;
                let v = get(*n, &regs).wrapping_add(get(*m, &regs)).wrapping_add(c);
                put(*d, v, &mut regs);
            }
            Op::Adcs(d, n, m) => {
                let c = *flags.get("C").unwrap_or(&0) as u64;
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs);
                let full = lhs as u128 + rhs as u128 + c as u128;
                let result = full as u64;
                set_add_flags(&mut flags, lhs, rhs, result, full);
                put(*d, result, &mut regs);
            }
            Op::SubReg(d, n, m) => {
                let v = get(*n, &regs).wrapping_sub(get(*m, &regs));
                put(*d, v, &mut regs);
            }
            Op::SubRegShift(d, n, m, shift) => {
                let v = get(*n, &regs).wrapping_sub(get(*m, &regs) << *shift);
                put(*d, v, &mut regs);
            }
            Op::SubImm(d, n, imm) => {
                let v = get(*n, &regs).wrapping_sub(*imm);
                put(*d, v, &mut regs);
            }
            Op::SubsReg(d, n, m) => {
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs);
                let result = lhs.wrapping_sub(rhs);
                set_sub_flags(&mut flags, lhs, rhs, 0, result);
                put(*d, result, &mut regs);
            }
            Op::SubsRegShift(d, n, m, shift) => {
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs) << *shift;
                let result = lhs.wrapping_sub(rhs);
                set_sub_flags(&mut flags, lhs, rhs, 0, result);
                put(*d, result, &mut regs);
            }
            Op::SubsImm(d, n, imm) => {
                let lhs = get(*n, &regs);
                let rhs = *imm;
                let result = lhs.wrapping_sub(rhs);
                set_sub_flags(&mut flags, lhs, rhs, 0, result);
                put(*d, result, &mut regs);
            }
            Op::Sbc(d, n, m) => {
                let bin = if *flags.get("C").unwrap_or(&0) == 0 {
                    1
                } else {
                    0
                };
                let v = get(*n, &regs)
                    .wrapping_sub(get(*m, &regs))
                    .wrapping_sub(bin);
                put(*d, v, &mut regs);
            }
            Op::Sbcs(d, n, m) => {
                let bin = if *flags.get("C").unwrap_or(&0) == 0 {
                    1
                } else {
                    0
                };
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs);
                let result = lhs.wrapping_sub(rhs).wrapping_sub(bin);
                set_sub_flags(&mut flags, lhs, rhs, bin, result);
                put(*d, result, &mut regs);
            }
            Op::Mul(d, n, m) => {
                let v = get(*n, &regs).wrapping_mul(get(*m, &regs));
                put(*d, v, &mut regs);
            }
            Op::Umulh(d, n, m) => {
                let v = ((get(*n, &regs) as u128 * get(*m, &regs) as u128) >> 64) as u64;
                put(*d, v, &mut regs);
            }
            Op::Umull(d, n, m) => {
                let lhs = get(*n, &regs) & 0xFFFF_FFFF;
                let rhs = get(*m, &regs) & 0xFFFF_FFFF;
                put(*d, lhs.wrapping_mul(rhs), &mut regs);
            }
            Op::AndReg(d, n, m) => {
                let v = get(*n, &regs) & get(*m, &regs);
                put(*d, v, &mut regs);
            }
            Op::AndImm(d, n, imm) => {
                let v = get(*n, &regs) & *imm;
                put(*d, v, &mut regs);
            }
            Op::OrrReg(d, n, m) => {
                let v = get(*n, &regs) | get(*m, &regs);
                put(*d, v, &mut regs);
            }
            Op::OrrImm(d, n, imm) => {
                let v = get(*n, &regs) | *imm;
                put(*d, v, &mut regs);
            }
            Op::EorReg(d, n, m) => {
                let v = get(*n, &regs) ^ get(*m, &regs);
                put(*d, v, &mut regs);
            }
            Op::EorImm(d, n, imm) => {
                let v = get(*n, &regs) ^ *imm;
                put(*d, v, &mut regs);
            }
            Op::Neg(d, n) => put(*d, 0u64.wrapping_sub(get(*n, &regs)), &mut regs),
            Op::CmpReg(n, m) => {
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs);
                let result = lhs.wrapping_sub(rhs);
                set_sub_flags(&mut flags, lhs, rhs, 0, result);
            }
            Op::CmpImm(n, imm) => {
                let lhs = get(*n, &regs);
                let rhs = *imm;
                let result = lhs.wrapping_sub(rhs);
                set_sub_flags(&mut flags, lhs, rhs, 0, result);
            }
            Op::CmnReg(n, m) => {
                let lhs = get(*n, &regs);
                let rhs = get(*m, &regs);
                let full = lhs as u128 + rhs as u128;
                let result = full as u64;
                set_add_flags(&mut flags, lhs, rhs, result, full);
            }
            Op::CmnImm(n, imm) => {
                let lhs = get(*n, &regs);
                let rhs = *imm;
                let full = lhs as u128 + rhs as u128;
                let result = full as u64;
                set_add_flags(&mut flags, lhs, rhs, result, full);
            }
            Op::Csel(d, n, m, cond) => {
                let v = if cond_holds(cond, &flags) {
                    get(*n, &regs)
                } else {
                    get(*m, &regs)
                };
                put(*d, v, &mut regs);
            }
            Op::Cset(d, cond) => {
                let v = if cond_holds(cond, &flags) { 1 } else { 0 };
                put(*d, v, &mut regs);
            }
            Op::Csetm(d, cond) => {
                let v = if cond_holds(cond, &flags) { MASK64 } else { 0 };
                put(*d, v, &mut regs);
            }
            Op::Cneg(d, n, cond) => {
                let v = get(*n, &regs);
                let out = if cond_holds(cond, &flags) {
                    0u64.wrapping_sub(v)
                } else {
                    v
                };
                put(*d, out, &mut regs);
            }
            Op::Cinv(d, n, cond) => {
                let v = get(*n, &regs);
                let out = if cond_holds(cond, &flags) { !v } else { v };
                put(*d, out, &mut regs);
            }
            Op::Mvn(d, n) => put(*d, !get(*n, &regs), &mut regs),
            Op::Clz(d, n) => put(*d, get(*n, &regs).leading_zeros() as u64, &mut regs),
            Op::LslImm(d, n, shift) => {
                let v = get(*n, &regs);
                let out = if *shift == 0 { v } else { v << *shift };
                put(*d, out, &mut regs);
            }
            Op::LsrImm(d, n, shift) => {
                let v = get(*n, &regs);
                let out = if *shift == 0 { v } else { v >> *shift };
                put(*d, out, &mut regs);
            }
            Op::LslReg(d, n, m) => {
                let v = get(*n, &regs);
                let shift = (get(*m, &regs) & 63) as u32;
                let out = if shift == 0 { v } else { v << shift };
                put(*d, out, &mut regs);
            }
            Op::LsrReg(d, n, m) => {
                let v = get(*n, &regs);
                let shift = (get(*m, &regs) & 63) as u32;
                let out = if shift == 0 { v } else { v >> shift };
                put(*d, out, &mut regs);
            }
            Op::Extr(d, n, m, lsb) => {
                let high = get(*n, &regs);
                let low = get(*m, &regs);
                let out = if *lsb == 0 {
                    low
                } else {
                    (high << (64 - *lsb)) | (low >> *lsb)
                };
                put(*d, out, &mut regs);
            }
            Op::Ldr(d, m) => {
                let addr = mem_address(m, &regs);
                let base_old = get(m.base, &regs);
                let v = read64(&mem, addr);
                put(*d, v, &mut regs);
                if let Some(delta) = m.writeback {
                    put(m.base, base_old.wrapping_add(delta as u64), &mut regs);
                }
            }
            Op::Str(t, m) => {
                let addr = mem_address(m, &regs);
                let base_old = get(m.base, &regs);
                let v = get(*t, &regs);
                write64(&mut mem, addr, v);
                if let Some(delta) = m.writeback {
                    put(m.base, base_old.wrapping_add(delta as u64), &mut regs);
                }
            }
            Op::Ldrb(d, m) => {
                let addr = mem_address(m, &regs);
                let base_old = get(m.base, &regs);
                let v = *mem.get(&addr).unwrap_or(&0) as u64;
                put(*d, v, &mut regs);
                if let Some(delta) = m.writeback {
                    put(m.base, base_old.wrapping_add(delta as u64), &mut regs);
                }
            }
            Op::Strb(t, m) => {
                let addr = mem_address(m, &regs);
                let base_old = get(m.base, &regs);
                mem.insert(addr, (get(*t, &regs) & 0xFF) as u8);
                if let Some(delta) = m.writeback {
                    put(m.base, base_old.wrapping_add(delta as u64), &mut regs);
                }
            }
            Op::Ldp(d1, d2, m) => {
                let addr = mem_address(m, &regs);
                let base_old = get(m.base, &regs);
                let v1 = read64(&mem, addr);
                let v2 = read64(&mem, addr.wrapping_add(8));
                put(*d1, v1, &mut regs);
                put(*d2, v2, &mut regs);
                if let Some(delta) = m.writeback {
                    put(m.base, base_old.wrapping_add(delta as u64), &mut regs);
                }
            }
            Op::Stp(t1, t2, m) => {
                let addr = mem_address(m, &regs);
                let base_old = get(m.base, &regs);
                let v1 = get(*t1, &regs);
                let v2 = get(*t2, &regs);
                write64(&mut mem, addr, v1);
                write64(&mut mem, addr.wrapping_add(8), v2);
                if let Some(delta) = m.writeback {
                    put(m.base, base_old.wrapping_add(delta as u64), &mut regs);
                }
            }
        }
    }
    Ok(Execution {
        registers: regs,
        flags,
        memory: mem,
        steps,
        terminated_by: "end".to_string(),
    })
}

// ---------------------------------------------------------------------------
// Built-in add-mod-Mersenne task
// ---------------------------------------------------------------------------

fn limbs_big(value: &BigInt, n: usize) -> Vec<u64> {
    let base = BigInt::one().shl(64);
    let mut current = value.clone();
    let mut out = Vec::new();
    for _ in 0..n {
        let (q, r) = current.div_rem_floor(&base);
        out.push(r.to_u64().unwrap_or(0));
        current = q;
    }
    out
}

fn mov64(reg: &str, value: u64) -> Vec<String> {
    let chunks: Vec<u64> = (0..4).map(|k| (value >> (16 * k)) & 0xFFFF).collect();
    let mut lines = vec![format!("movz {reg}, #0x{:04x}, lsl #0", chunks[0])];
    for k in 1..4 {
        lines.push(format!("movk {reg}, #0x{:04x}, lsl #{}", chunks[k], 16 * k));
    }
    lines
}

pub fn build_add_mod_mersenne_routine(width: i64, variant: &str) -> Result<Vec<String>, Refusal> {
    if !(1..=4).contains(&width) {
        return Err(malformed_routine(
            "bad-width",
            "width must be an integer in 1..4",
        ));
    }
    if !matches!(variant, "correct" | "missing_carry" | "interleaved") {
        return Err(malformed_routine(
            "bad-variant",
            format!("unknown variant {}", gov_util::py_repr(variant)),
        ));
    }
    if variant == "missing_carry" && width < 2 {
        return Err(malformed_routine(
            "bad-variant",
            "missing_carry needs width >= 2",
        ));
    }
    let n = width as usize;
    let load_base = 3usize;
    let a: Vec<String> = (0..n).map(|i| format!("x{}", load_base + i)).collect();
    let b: Vec<String> = (0..n).map(|i| format!("x{}", load_base + n + i)).collect();
    let t: Vec<String> = (0..n)
        .map(|i| format!("x{}", load_base + 2 * n + i))
        .collect();
    let carry = format!("x{}", load_base + 3 * n);
    let p: Vec<String> = (0..n)
        .map(|i| format!("x{}", load_base + 3 * n + 1 + i))
        .collect();
    let d: Vec<String> = (0..n)
        .map(|i| format!("x{}", load_base + 4 * n + 1 + i))
        .collect();
    let max_reg = load_base + 4 * n + n;
    if max_reg > 30 {
        return Err(malformed_routine(
            "register-exhaustion",
            format!("width {n} exceeds register pool"),
        ));
    }
    let mut lines: Vec<String> = Vec::new();
    if variant == "interleaved" {
        for i in 0..n {
            lines.push(format!("ldr {}, [x1, #0x{:x}]", a[i], 8 * i));
            lines.push(format!("ldr {}, [x2, #0x{:x}]", b[i], 8 * i));
            if i == 0 {
                lines.push(format!("adds {}, {}, {}", t[i], a[i], b[i]));
            } else {
                lines.push(format!("adcs {}, {}, {}", t[i], a[i], b[i]));
            }
            lines.push(format!("str {}, [x0, #0x{:x}]", t[i], 8 * i));
        }
    } else {
        for i in 0..n {
            lines.push(format!("ldr {}, [x1, #0x{:x}]", a[i], 8 * i));
        }
        for i in 0..n {
            lines.push(format!("ldr {}, [x2, #0x{:x}]", b[i], 8 * i));
        }
        if n >= 1 {
            lines.push(format!("adds {}, {}, {}", t[0], a[0], b[0]));
        }
        for i in 1..n {
            if variant == "missing_carry" && i == n - 1 {
                lines.push(format!("adds {}, {}, {}", t[i], a[i], b[i]));
            } else {
                lines.push(format!("adcs {}, {}, {}", t[i], a[i], b[i]));
            }
        }
    }
    lines.push(format!("adc {carry}, xzr, xzr"));
    lines.push(format!("adds {}, {}, {carry}", t[0], t[0]));
    for i in 1..n {
        lines.push(format!("adcs {}, {}, xzr", t[i], t[i]));
    }
    for i in 0..n {
        lines.extend(mov64(&p[i], MASK64));
    }
    lines.push(format!("subs {}, {}, {}", d[0], t[0], p[0]));
    for i in 1..n {
        lines.push(format!("sbcs {}, {}, {}", d[i], t[i], p[i]));
    }
    for i in 0..n {
        lines.push(format!("csel {}, {}, {}, cs", t[i], d[i], t[i]));
    }
    for i in 0..n {
        lines.push(format!("str {}, [x0, #0x{:x}]", t[i], 8 * i));
    }
    lines.push("ret".to_string());
    Ok(lines)
}

#[derive(Debug, Clone)]
pub struct InputCase {
    pub values: Vec<u64>,
    pub alias_mode: String,
    pub registers: Vec<u64>,
    pub memory: BTreeMap<u64, u8>,
    pub output_addr: u64,
    pub output_limbs: usize,
    pub input_kind: String,
    /// Optional initial condition flags (Python `InputCase.flags`).
    pub flags: Option<BTreeMap<String, u8>>,
}

/// Generic concrete task interface mirroring the Python duck-typed task objects.
pub trait ConcreteTask {
    fn routine(&self) -> &Routine;
    fn name(&self) -> String;
    fn family(&self) -> String;
    fn word_count(&self) -> usize;
    fn alias_modes(&self) -> Vec<String>;
    fn build_case(
        &self,
        values: &[u64],
        alias_mode: &str,
        input_kind: &str,
    ) -> Result<InputCase, Refusal>;
    fn observe(&self, execution: &Execution, case: &InputCase) -> Vec<u64>;
    fn reference(&self, values: &[u64]) -> Result<Vec<u64>, Refusal>;
    fn describe(&self, values: &[u64]) -> J;
    fn boundary_cases(&self) -> Vec<(String, Vec<u64>)>;
    fn carry_cases(&self) -> Vec<(String, Vec<u64>)>;
    fn random_values(&self, rng: &mut PythonRandom) -> Vec<u64>;
    fn alias_complexity(&self, mode: &str) -> i64 {
        match mode {
            "disjoint" => 0,
            "exact_a" | "exact_b" => 1,
            "backward_a" | "backward_b" => 2,
            "forward_a" | "forward_b" => 3,
            _ => 9,
        }
    }
}

pub struct AddModMersenneTask {
    pub width: usize,
    pub variant: String,
    pub reference_kind: String,
    pub name: String,
    pub routine: Routine,
    pub word_count: usize,
    pub alias_modes: Vec<String>,
    pub a_base: u64,
    pub b_base: u64,
    pub z_disjoint: u64,
}

impl AddModMersenneTask {
    pub fn new(
        width: i64,
        variant: &str,
        reference_kind: &str,
        name: Option<&str>,
    ) -> Result<Self, Refusal> {
        if !(1..=4).contains(&width) {
            return Err(malformed_routine(
                "bad-width",
                "width must be an integer in 1..4",
            ));
        }
        if !matches!(reference_kind, "true" | "no_reduction") {
            return Err(malformed_routine(
                "bad-reference",
                format!("unknown reference {}", gov_util::py_repr(reference_kind)),
            ));
        }
        let width_u = width as usize;
        let name = name
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("add_mod_mersenne_n{width}_{variant}_{reference_kind}"));
        let routine = compile_routine(
            &name,
            "arm",
            &build_add_mod_mersenne_routine(width, variant)?,
        )?;
        Ok(AddModMersenneTask {
            width: width_u,
            variant: variant.to_string(),
            reference_kind: reference_kind.to_string(),
            name,
            routine,
            word_count: 2 * width_u,
            alias_modes: vec![
                "disjoint".to_string(),
                "exact_a".to_string(),
                "exact_b".to_string(),
                "forward_a".to_string(),
                "forward_b".to_string(),
                "backward_a".to_string(),
                "backward_b".to_string(),
            ],
            a_base: 0x10000,
            b_base: 0x20000,
            z_disjoint: 0x30000,
        })
    }

    fn bases(&self, alias_mode: &str) -> Result<(u64, u64, u64), Refusal> {
        let (a, b) = (self.a_base, self.b_base);
        match alias_mode {
            "disjoint" => Ok((a, b, self.z_disjoint)),
            "exact_a" => Ok((a, b, a)),
            "exact_b" => Ok((a, b, b)),
            "forward_a" => Ok((a, b, a + 8)),
            "forward_b" => Ok((a, b, b + 8)),
            "backward_a" => Ok((a, b, a - 8)),
            "backward_b" => Ok((a, b, b - 8)),
            _ => Err(malformed_input(
                "bad-alias-mode",
                format!("unknown alias mode {}", gov_util::py_repr(alias_mode)),
            )),
        }
    }

    pub fn build_case(
        &self,
        values: &[u64],
        alias_mode: &str,
        input_kind: &str,
    ) -> Result<InputCase, Refusal> {
        if values.len() != self.word_count {
            return Err(malformed_input(
                "bad-values",
                format!("expected {} words, got {}", self.word_count, values.len()),
            ));
        }
        let (a_base, b_base, z_base) = self.bases(alias_mode)?;
        let mut memory = BTreeMap::new();
        for i in 0..self.width {
            write64(&mut memory, a_base + 8 * i as u64, values[i]);
            write64(&mut memory, b_base + 8 * i as u64, values[self.width + i]);
        }
        let mut regs = vec![0u64; 32];
        regs[0] = z_base;
        regs[1] = a_base;
        regs[2] = b_base;
        Ok(InputCase {
            values: values.to_vec(),
            alias_mode: alias_mode.to_string(),
            registers: regs,
            memory,
            output_addr: z_base,
            output_limbs: self.width,
            input_kind: input_kind.to_string(),
            flags: None,
        })
    }

    pub fn reference(&self, values: &[u64]) -> Vec<u64> {
        let mut a_val = BigInt::zero();
        let mut b_val = BigInt::zero();
        for i in 0..self.width {
            let shift = 64 * i as u64;
            let a_limb = BigInt::from_decimal(&values[i].to_string()).unwrap_or_else(BigInt::zero);
            let b_limb = BigInt::from_decimal(&values[self.width + i].to_string())
                .unwrap_or_else(BigInt::zero);
            a_val = a_val.add(&a_limb.shl(shift));
            b_val = b_val.add(&b_limb.shl(shift));
        }
        let sum = a_val.add(&b_val);
        let bits = 64 * self.width as u64;
        let result = if self.reference_kind == "true" {
            let p = BigInt::one().shl(bits).sub(&BigInt::one());
            sum.floor_mod(&p)
        } else {
            let base = BigInt::one().shl(bits);
            sum.floor_mod(&base)
        };
        limbs_big(&result, self.width)
    }

    pub fn observe(&self, execution: &Execution, case: &InputCase) -> Vec<u64> {
        (0..case.output_limbs)
            .map(|i| read64(&execution.memory, case.output_addr + 8 * i as u64))
            .collect()
    }

    pub fn describe(&self, values: &[u64]) -> J {
        J::obj(vec![
            (
                "a_limbs",
                J::Arr(values[..self.width].iter().map(|v| J::uint(*v)).collect()),
            ),
            (
                "b_limbs",
                J::Arr(values[self.width..].iter().map(|v| J::uint(*v)).collect()),
            ),
            ("modulus", J::str(format!("2^{} - 1", 64 * self.width))),
            ("reference_kind", J::str(self.reference_kind.clone())),
        ])
    }

    pub fn boundary_cases(&self) -> Vec<(String, Vec<u64>)> {
        let n = self.width;
        let zero = vec![0u64; n];
        let mut one = vec![0u64; n];
        one[0] = 1;
        let p = vec![MASK64; n];
        let mut p_minus_1 = vec![MASK64; n];
        p_minus_1[0] = MASK64 - 1;
        let mut cases: Vec<(String, Vec<u64>)> = Vec::new();
        let mut push = |label: &str, a: &[u64], b: &[u64]| {
            let mut values = a.to_vec();
            values.extend_from_slice(b);
            cases.push((label.to_string(), values));
        };
        push("zero", &zero, &zero);
        push("a_one", &one, &zero);
        push("b_one", &zero, &one);
        push("both_one", &one, &one);
        push("a_p", &p, &zero);
        push("b_p", &zero, &p);
        push("both_p", &p, &p);
        push("a_p_minus_1_b_one", &p_minus_1, &one);
        push("a_p_b_one", &p, &one);
        push("a_one_b_p_minus_1", &one, &p_minus_1);
        for i in 0..n {
            let mut single = vec![0u64; n];
            single[i] = 1;
            let mut single_hi = vec![0u64; n];
            single_hi[i] = 1u64 << 63;
            let mut single_max = vec![0u64; n];
            single_max[i] = MASK64;
            push(&format!("a_bit_{i}"), &single, &zero);
            push(&format!("b_bit_{i}"), &zero, &single);
            push(&format!("a_high_bit_{i}"), &single_hi, &zero);
            push(&format!("a_limb_max_{i}"), &single_max, &zero);
            push(&format!("b_limb_max_{i}"), &zero, &single_max);
            push(&format!("both_limb_max_{i}"), &single_max, &single_max);
        }
        let alt = vec![0xAAAAAAAAAAAAAAAAu64; n];
        let alt2 = vec![0x5555555555555555u64; n];
        push("alternating_a", &alt, &zero);
        push("alternating_both", &alt, &alt2);
        let mut seen: HashSet<Vec<u64>> = HashSet::new();
        let mut unique = Vec::new();
        for (label, values) in cases {
            if seen.insert(values.clone()) {
                unique.push((label, values));
            }
        }
        unique
    }

    pub fn carry_cases(&self) -> Vec<(String, Vec<u64>)> {
        let n = self.width;
        let zero = vec![0u64; n];
        let mut cases: Vec<(String, Vec<u64>)> = Vec::new();
        for i in 0..n {
            let mut a = vec![0u64; n];
            let mut b = vec![0u64; n];
            a[i] = MASK64;
            b[i] = 1;
            for j in (i + 1)..n {
                a[j] = MASK64;
            }
            let mut values = a.clone();
            values.extend_from_slice(&b);
            cases.push((format!("carry_from_limb_{i}"), values));
            let mut a2 = vec![0u64; n];
            let mut b2 = vec![0u64; n];
            a2[i] = MASK64;
            b2[i] = MASK64;
            let mut values2 = a2;
            values2.extend_from_slice(&b2);
            cases.push((format!("double_max_limb_{i}"), values2));
        }
        let mut a_top = vec![0u64; n];
        let mut b_top = vec![0u64; n];
        a_top[n - 1] = MASK64;
        b_top[n - 1] = 1;
        let mut values = a_top;
        values.extend_from_slice(&b_top);
        cases.push(("carry_out_of_top".to_string(), values));
        let p = vec![MASK64; n];
        let mut one = vec![0u64; n];
        one[0] = 1;
        let mut p_minus_1 = vec![MASK64; n];
        p_minus_1[0] = MASK64 - 1;
        let mut vals = p_minus_1;
        vals.extend_from_slice(&one);
        cases.push(("sum_equals_p".to_string(), vals));
        let mut vals = p;
        vals.extend_from_slice(&one);
        cases.push(("sum_equals_base".to_string(), vals));
        let _ = zero;
        let mut seen: HashSet<Vec<u64>> = HashSet::new();
        let mut unique = Vec::new();
        for (label, values) in cases {
            if seen.insert(values.clone()) {
                unique.push((label, values));
            }
        }
        unique
    }

    pub fn random_values(&self, rng: &mut PythonRandom) -> Vec<u64> {
        (0..self.word_count).map(|_| rng.getrandbits64()).collect()
    }
}

// ---------------------------------------------------------------------------
// Python MT19937 (random.Random integer seeding)
// ---------------------------------------------------------------------------

pub struct PythonRandom {
    mt: [u32; 624],
    index: usize,
}

impl PythonRandom {
    pub fn new(seed: i64) -> PythonRandom {
        let mut rng = PythonRandom {
            mt: [0u32; 624],
            index: 624,
        };
        let n: u128 = if seed < 0 {
            (-(seed as i128)) as u128
        } else {
            seed as u128
        };
        let mut key: Vec<u32> = Vec::new();
        let mut value = n;
        if value == 0 {
            key.push(0);
        } else {
            while value > 0 {
                key.push((value & 0xffff_ffff) as u32);
                value >>= 32;
            }
        }
        rng.init_by_array(&key);
        rng
    }

    fn init_genrand(&mut self, seed: u32) {
        self.mt[0] = seed;
        for i in 1..624 {
            let prev = self.mt[i - 1];
            self.mt[i] = 1812433253u32
                .wrapping_mul(prev ^ (prev >> 30))
                .wrapping_add(i as u32);
        }
        self.index = 624;
    }

    fn init_by_array(&mut self, key: &[u32]) {
        self.init_genrand(19650218);
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = 624usize.max(key.len());
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1664525))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= 624 {
                self.mt[0] = self.mt[623];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        let mut k = 623usize;
        while k > 0 {
            let prev = self.mt[i - 1];
            self.mt[i] = (self.mt[i] ^ (prev ^ (prev >> 30)).wrapping_mul(1566083941))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                self.mt[0] = self.mt[623];
                i = 1;
            }
            k -= 1;
        }
        self.mt[0] = 0x80000000;
        self.index = 624;
    }

    fn twist(&mut self) {
        const MATRIX_A: u32 = 0x9908b0df;
        const UPPER: u32 = 0x80000000;
        const LOWER: u32 = 0x7fffffff;
        for i in 0..624 {
            let y = (self.mt[i] & UPPER) | (self.mt[(i + 1) % 624] & LOWER);
            self.mt[i] =
                self.mt[(i + 397) % 624] ^ (y >> 1) ^ if y & 1 != 0 { MATRIX_A } else { 0 };
        }
        self.index = 0;
    }

    pub fn next_u32(&mut self) -> u32 {
        if self.index >= 624 {
            self.twist();
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        y ^= y >> 18;
        y
    }

    pub fn getrandbits64(&mut self) -> u64 {
        let low = self.next_u32() as u64;
        let high = self.next_u32() as u64;
        low | (high << 32)
    }

    /// Python `random.Random.getrandbits(k)` for arbitrary bit widths.
    pub fn getrandbits(&mut self, bits: u64) -> BigInt {
        if bits == 0 {
            return BigInt::zero();
        }
        let words = (bits + 31) / 32;
        let mut result = BigInt::zero();
        for i in 0..words {
            let mut r = self.next_u32() as u128;
            if i + 1 == words {
                let rem = bits % 32;
                if rem > 0 {
                    r >>= 32 - rem;
                }
            }
            result = result.add(&BigInt::from_u128(r).shl(32 * i));
        }
        result
    }

    /// Python `random.Random._randbelow_with_getrandbits(n)`.
    pub fn randbelow(&mut self, n: &BigInt) -> BigInt {
        let k = n.bit_length();
        loop {
            let r = self.getrandbits(k);
            if r.cmp(n) == std::cmp::Ordering::Less {
                return r;
            }
        }
    }
}

impl ConcreteTask for AddModMersenneTask {
    fn routine(&self) -> &Routine {
        &self.routine
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn family(&self) -> String {
        "add_mod_mersenne".to_string()
    }
    fn word_count(&self) -> usize {
        self.word_count
    }
    fn alias_modes(&self) -> Vec<String> {
        self.alias_modes.clone()
    }
    fn build_case(
        &self,
        values: &[u64],
        alias_mode: &str,
        input_kind: &str,
    ) -> Result<InputCase, Refusal> {
        AddModMersenneTask::build_case(self, values, alias_mode, input_kind)
    }
    fn observe(&self, execution: &Execution, case: &InputCase) -> Vec<u64> {
        AddModMersenneTask::observe(self, execution, case)
    }
    fn reference(&self, values: &[u64]) -> Result<Vec<u64>, Refusal> {
        Ok(AddModMersenneTask::reference(self, values))
    }
    fn describe(&self, values: &[u64]) -> J {
        AddModMersenneTask::describe(self, values)
    }
    fn boundary_cases(&self) -> Vec<(String, Vec<u64>)> {
        AddModMersenneTask::boundary_cases(self)
    }
    fn carry_cases(&self) -> Vec<(String, Vec<u64>)> {
        AddModMersenneTask::carry_cases(self)
    }
    fn random_values(&self, rng: &mut PythonRandom) -> Vec<u64> {
        AddModMersenneTask::random_values(self, rng)
    }
}

// ---------------------------------------------------------------------------
// Search and bounded greedy minimisation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SearchConfig {
    pub seed: i64,
    pub random_cases: i64,
    pub alias_modes: Option<Vec<String>>,
    pub max_cases: Option<i64>,
    pub minimize: bool,
    pub max_minimize_trials: i64,
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig {
            seed: 11609,
            random_cases: 32,
            alias_modes: None,
            max_cases: None,
            minimize: true,
            max_minimize_trials: 512,
        }
    }
}

fn invoke<T: ConcreteTask + ?Sized>(
    task: &T,
    values: &[u64],
    alias_mode: &str,
    input_kind: &str,
) -> Result<(InputCase, Vec<u64>, Vec<u64>, Execution), Refusal> {
    let case = task.build_case(values, alias_mode, input_kind)?;
    let execution = execute(
        task.routine(),
        &case.registers,
        &case.memory,
        None,
        case.flags.as_ref(),
    )?;
    let observed = task.observe(&execution, &case);
    let expected = task.reference(values)?;
    Ok((case, observed, expected, execution))
}

fn case_json<T: ConcreteTask + ?Sized>(
    task: &T,
    values: &[u64],
    alias_mode: &str,
    input_kind: &str,
    expected: &[u64],
    observed: &[u64],
) -> J {
    let u64_arr = |items: &[u64]| J::Arr(items.iter().map(|v| J::uint(*v)).collect());
    let hex_arr = |items: &[u64]| {
        J::Arr(
            items
                .iter()
                .map(|v| J::str(format!("0x{v:016x}")))
                .collect(),
        )
    };
    J::obj(vec![
        ("alias_mode", J::str(alias_mode)),
        ("input_kind", J::str(input_kind)),
        ("values_u64", u64_arr(values)),
        ("values_hex", hex_arr(values)),
        ("expected_u64", u64_arr(expected)),
        ("observed_u64", u64_arr(observed)),
        ("expected_hex", hex_arr(expected)),
        ("observed_hex", hex_arr(observed)),
        ("spec", task.describe(values)),
    ])
}

struct MinState<'a, T: ConcreteTask + ?Sized> {
    task: &'a T,
    config: &'a SearchConfig,
    trials: i64,
    exhausted: bool,
    cache: HashMap<(Vec<u64>, String), bool>,
}

impl<'a, T: ConcreteTask + ?Sized> MinState<'a, T> {
    fn still_fails(&mut self, candidate: &[u64], mode: &str, kind: &str) -> bool {
        let key = (candidate.to_vec(), mode.to_string());
        if let Some(value) = self.cache.get(&key) {
            return *value;
        }
        if self.trials >= self.config.max_minimize_trials {
            self.exhausted = true;
            return false;
        }
        self.trials += 1;
        let fails = match invoke(self.task, candidate, mode, kind) {
            Ok((_, observed, expected, _)) => observed != expected,
            Err(_) => false,
        };
        self.cache.insert(key, fails);
        fails
    }
}

fn minimize_failure<T: ConcreteTask + ?Sized>(
    task: &T,
    failing_values: &[u64],
    failing_mode: &str,
    failing_kind: &str,
    config: &SearchConfig,
) -> (Vec<u64>, String, i64, bool) {
    let mut values = failing_values.to_vec();
    let mut mode = failing_mode.to_string();
    let mut state = MinState {
        task,
        config,
        trials: 0,
        exhausted: false,
        cache: HashMap::new(),
    };
    let modes = task.alias_modes();
    let mode_index = modes.iter().position(|m| m == &mode).unwrap_or(0);
    let mut candidates: Vec<String> = modes
        .iter()
        .filter(|m| **m != mode && task.alias_complexity(m) < task.alias_complexity(&mode))
        .cloned()
        .collect();
    candidates.sort_by_key(|m| {
        (
            task.alias_complexity(m),
            modes.iter().position(|x| x == m).unwrap_or(0),
        )
    });
    let _ = mode_index;
    for candidate_mode in candidates {
        if state.exhausted {
            break;
        }
        if state.still_fails(&values, &candidate_mode, failing_kind) {
            mode = candidate_mode;
            break;
        }
    }
    for index in 0..values.len() {
        if state.exhausted {
            break;
        }
        let original = values[index];
        if original == 0 {
            continue;
        }
        let mut changed = false;
        for small in [0u64, 1, 2, 3] {
            if small >= original {
                continue;
            }
            let mut candidate = values.clone();
            candidate[index] = small;
            if state.still_fails(&candidate, &mode, failing_kind) {
                values = candidate;
                changed = true;
                break;
            }
        }
        if !changed {
            let mut current = values[index];
            for bit in (0..64).rev() {
                if state.exhausted {
                    break;
                }
                if current & (1u64 << bit) != 0 {
                    let mut candidate = values.clone();
                    candidate[index] = current & !(1u64 << bit);
                    if state.still_fails(&candidate, &mode, failing_kind) {
                        values = candidate;
                        current = values[index];
                        changed = true;
                    }
                }
            }
        }
        if !changed && values[index] != 0 {
            for small in [0u64, 1] {
                if state.exhausted {
                    break;
                }
                let mut candidate = values.clone();
                candidate[index] = small;
                if state.still_fails(&candidate, &mode, failing_kind) {
                    values = candidate;
                    break;
                }
            }
        }
    }
    (values, mode, state.trials, state.exhausted)
}

fn round4(value: f64) -> J {
    J::Float(py_round(value, 4))
}

pub fn search_counterexample(
    task: &AddModMersenneTask,
    config: &SearchConfig,
) -> Result<J, Refusal> {
    search_counterexample_generic(task, config)
}

pub fn search_counterexample_generic<T: ConcreteTask + ?Sized>(
    task: &T,
    config: &SearchConfig,
) -> Result<J, Refusal> {
    let start = Instant::now();
    if config.random_cases < 0 {
        return Err(malformed_input(
            "bad-config",
            "random_cases must be non-negative",
        ));
    }
    if let Some(max_cases) = config.max_cases {
        if max_cases < 1 {
            return Err(malformed_input("bad-config", "max_cases must be >= 1"));
        }
    }
    let alias_modes: Vec<String> = config
        .alias_modes
        .clone()
        .unwrap_or_else(|| task.alias_modes());
    for mode in &alias_modes {
        task.build_case(&vec![0u64; task.word_count()], mode, "constructed")?;
    }
    let mut rng = PythonRandom::new(config.seed);
    let random_cases: Vec<Vec<u64>> = (0..config.random_cases)
        .map(|_| task.random_values(&mut rng))
        .collect();
    let boundary = task.boundary_cases();
    let carry = task.carry_cases();
    let mut scheduled: Vec<(String, String, Vec<u64>, String)> = Vec::new();
    for (kind, cases) in [("boundary", &boundary), ("carry", &carry)] {
        for mode in &alias_modes {
            for (label, values) in cases {
                scheduled.push((
                    kind.to_string(),
                    mode.clone(),
                    values.clone(),
                    label.clone(),
                ));
            }
        }
    }
    for mode in &alias_modes {
        for (index, values) in random_cases.iter().enumerate() {
            scheduled.push((
                "random".to_string(),
                mode.clone(),
                values.clone(),
                format!("random_{index}"),
            ));
        }
    }
    let mut by_input_kind: BTreeMap<String, i64> = BTreeMap::new();
    for key in ["boundary", "carry", "random"] {
        by_input_kind.insert(key.to_string(), 0);
    }
    let mut by_alias_mode: BTreeMap<String, i64> = BTreeMap::new();
    for mode in &alias_modes {
        by_alias_mode.insert(mode.clone(), 0);
    }
    let mut total_steps = 0usize;
    let mut cases_run = 0i64;
    let mut budget_exhausted = false;
    let mut failure: Option<(Vec<u64>, String, String, Vec<u64>, Vec<u64>)> = None;
    let mut detection_ms: Option<f64> = None;
    let planned = scheduled.len() as i64;
    for (kind, mode, values, _label) in &scheduled {
        if let Some(max_cases) = config.max_cases {
            if cases_run >= max_cases {
                budget_exhausted = true;
                break;
            }
        }
        let (_, observed, expected, execution) = invoke(task, values, mode, kind)?;
        cases_run += 1;
        total_steps += execution.steps;
        *by_input_kind.entry(kind.clone()).or_insert(0) += 1;
        *by_alias_mode.entry(mode.clone()).or_insert(0) += 1;
        if observed != expected {
            failure = Some((
                values.clone(),
                mode.clone(),
                kind.clone(),
                expected,
                observed,
            ));
            detection_ms = Some(start.elapsed().as_secs_f64() * 1000.0);
            break;
        }
    }
    if cases_run < planned && !budget_exhausted && failure.is_none() {
        budget_exhausted = true;
    }
    let search_end = start.elapsed().as_secs_f64() * 1000.0;
    let non_disjoint: i64 = by_alias_mode
        .iter()
        .filter(|(mode, _)| mode.as_str() != "disjoint")
        .map(|(_, count)| *count)
        .sum();
    let alt_modes_j: Vec<J> = alias_modes.iter().map(|m| J::str(m.clone())).collect();
    let by_kind_j = J::obj(
        ["boundary", "carry", "random"]
            .iter()
            .map(|k| {
                (
                    (*k).to_string(),
                    J::int(*by_input_kind.get(*k).unwrap_or(&0)),
                )
            })
            .collect::<Vec<_>>(),
    );
    let by_mode_j = J::obj(
        alias_modes
            .iter()
            .map(|m| (m.clone(), J::int(*by_alias_mode.get(m).unwrap_or(&0))))
            .collect::<Vec<_>>(),
    );
    let limits = [
        "bounded concrete search only; proves_correct is always false",
        "supported instruction set is a straight-line ARM64 subset (no branches)",
        "random cases are deterministic from the recorded seed; no coverage guarantee",
        "minimisation is a bounded greedy reduction, not a global minimum",
    ];
    let mut result = J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(task.name())),
        ("family", J::str(task.family())),
        ("arch", J::str(task.routine().arch.clone())),
        ("routine_sha256", J::str(task.routine().sha256.clone())),
        ("instruction_count", J::int(task.routine().ops.len() as i64)),
        ("seed", J::int(config.seed)),
        ("status", J::str("no_counterexample_found")),
        ("rejected", J::Bool(false)),
        ("proves_correct", J::Bool(false)),
        ("bounded", J::Bool(true)),
        ("coverage_limited", J::Bool(true)),
        ("budget_exhausted", J::Bool(budget_exhausted)),
        ("cases_run", J::int(cases_run)),
        ("cases_planned", J::int(planned)),
        ("elapsed_ms", round4(search_end)),
        ("detection_ms", J::Null),
        ("minimization_ms", J::Null),
        ("total_ms", J::Null),
        (
            "coverage",
            J::obj(vec![
                ("alias_modes", J::Arr(alt_modes_j)),
                (
                    "boundary_cases_per_alias_mode",
                    J::int(boundary.len() as i64),
                ),
                ("carry_cases_per_alias_mode", J::int(carry.len() as i64)),
                (
                    "random_cases_per_alias_mode",
                    J::int(random_cases.len() as i64),
                ),
                ("by_input_kind", by_kind_j),
                ("by_alias_mode", by_mode_j),
                ("non_disjoint_alias_cases", J::int(non_disjoint)),
                ("instructions_executed", J::int(total_steps as i64)),
                ("max_cases", config.max_cases.map(J::int).unwrap_or(J::Null)),
            ]),
        ),
        ("counterexample", J::Null),
        (
            "limits",
            J::Arr(limits.iter().map(|s| J::str(*s)).collect()),
        ),
    ]);
    if let Some((
        failing_values_orig,
        failing_mode_orig,
        failing_kind,
        expected_orig,
        observed_orig,
    )) = failure
    {
        let original_json = case_json(
            task,
            &failing_values_orig,
            &failing_mode_orig,
            &failing_kind,
            &expected_orig,
            &observed_orig,
        );
        let mut failing_values = failing_values_orig;
        let mut failing_mode = failing_mode_orig;
        let mut expected = expected_orig;
        let mut observed = observed_orig;
        let mut minimization_ms: Option<f64> = None;
        let counterexample = if config.minimize {
            let min_start = Instant::now();
            let (min_values, min_mode, min_trials, min_exhausted) =
                minimize_failure(task, &failing_values, &failing_mode, &failing_kind, config);
            let min_ns = min_start.elapsed().as_secs_f64() * 1000.0;
            minimization_ms = Some(min_ns);
            let (_, min_observed, min_expected2, _) =
                invoke(task, &min_values, &min_mode, &failing_kind)?;
            let minimized = if min_observed != min_expected2 {
                failing_values = min_values;
                failing_mode = min_mode;
                expected = min_expected2;
                observed = min_observed;
                true
            } else {
                false
            };
            let case_min = case_json(
                task,
                &failing_values,
                &failing_mode,
                &failing_kind,
                &expected,
                &observed,
            );
            let spread = match case_min {
                J::Obj(members) => members,
                _ => Vec::new(),
            };
            let mut fields = vec![
                ("minimized".to_string(), J::Bool(minimized)),
                (
                    "minimization".to_string(),
                    J::obj(vec![
                        (
                            "method",
                            J::str("bounded-greedy-word-zero/small/msb-bit-clear/alias-simplify"),
                        ),
                        ("trials", J::int(min_trials)),
                        ("budget", J::int(config.max_minimize_trials)),
                        ("budget_exhausted", J::Bool(min_exhausted)),
                        ("global_minimum_claimed", J::Bool(false)),
                    ]),
                ),
                ("original".to_string(), original_json),
                (
                    "minimized_case".to_string(),
                    case_json(
                        task,
                        &failing_values,
                        &failing_mode,
                        &failing_kind,
                        &expected,
                        &observed,
                    ),
                ),
            ];
            fields.extend(spread);
            J::Obj(fields)
        } else {
            let case_min = case_json(
                task,
                &failing_values,
                &failing_mode,
                &failing_kind,
                &expected,
                &observed,
            );
            let spread = match case_min {
                J::Obj(members) => members,
                _ => Vec::new(),
            };
            let mut fields = vec![
                ("minimized".to_string(), J::Bool(false)),
                ("minimization".to_string(), J::Null),
                ("original".to_string(), original_json),
                ("minimized_case".to_string(), J::Null),
            ];
            fields.extend(spread);
            J::Obj(fields)
        };
        if let Some(members) = result.as_obj_mut() {
            for (key, value) in members.iter_mut() {
                match key.as_str() {
                    "status" => *value = J::str("counterexample"),
                    "rejected" => *value = J::Bool(true),
                    "detection_ms" => {
                        *value = detection_ms.map(round4).unwrap_or(J::Null);
                    }
                    "minimization_ms" => {
                        *value = minimization_ms.map(round4).unwrap_or(J::Null);
                    }
                    "counterexample" => *value = counterexample.clone(),
                    _ => {}
                }
            }
        }
    }
    let total_ms = start.elapsed().as_secs_f64() * 1000.0;
    if let Some(members) = result.as_obj_mut() {
        for (key, value) in members.iter_mut() {
            if key == "total_ms" {
                *value = round4(total_ms);
            }
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn dump_json(value: &J) -> String {
    value.dumps_pretty(2, true, true) + "\n"
}

fn refusal_json(error: &Refusal) -> String {
    dump_json(&J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("refused", J::Bool(true)),
        ("reason", J::str(error.reason.clone())),
        ("detail", J::str(error.detail.clone())),
    ]))
}

fn demo_scenarios(width: i64, seed: i64, random_cases: i64) -> Result<J, Refusal> {
    let scenarios = [
        ("correct", "correct", "true"),
        ("missing_carry", "missing_carry", "true"),
        ("interleaved_alias", "interleaved", "true"),
        ("false_lemma_no_reduction", "correct", "no_reduction"),
    ];
    let mut results = Vec::new();
    for (label, variant, reference) in scenarios {
        let task = AddModMersenneTask::new(width, variant, reference, None)?;
        let result = search_counterexample(
            &task,
            &SearchConfig {
                seed,
                random_cases,
                ..SearchConfig::default()
            },
        )?;
        results.push(J::obj(vec![
            ("scenario", J::str(label)),
            ("result", result),
        ]));
    }
    let refusal_cases: [(&str, &str, &[&str]); 5] = [
        ("empty_routine", "arm", &[]),
        ("missing_ret", "arm", &["mov x0, #1"]),
        ("unsupported_mnemonic", "arm", &["sdiv x0, x1, x2", "ret"]),
        ("unsupported_arch", "x86", &["mov x0, #1", "ret"]),
        ("malformed_operand", "arm", &["ldr x0", "ret"]),
    ];
    let mut refused = Vec::new();
    for (label, arch, lines) in refusal_cases {
        let instruction_list: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        match compile_routine(label, arch, &instruction_list) {
            Ok(_) => refused.push(J::obj(vec![
                ("scenario", J::str(label)),
                ("refused", J::Bool(false)),
                ("reason", J::Null),
            ])),
            Err(error) => refused.push(J::obj(vec![
                ("scenario", J::str(label)),
                ("refused", J::Bool(true)),
                ("reason", J::str(error.reason)),
            ])),
        }
    }
    let statuses: Vec<String> = results
        .iter()
        .map(|item| {
            item.get("result")
                .and_then(|r| r.get("status"))
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string()
        })
        .collect();
    let all_refused = refused
        .iter()
        .all(|item| matches!(item.get("refused"), Some(J::Bool(true))));
    let expectations_ok = statuses
        == vec![
            "no_counterexample_found".to_string(),
            "counterexample".to_string(),
            "counterexample".to_string(),
            "counterexample".to_string(),
        ]
        && all_refused;
    Ok(J::obj(vec![
        ("scenarios", J::Arr(results)),
        ("refusals", J::Arr(refused)),
        ("all_expectations_met", J::Bool(expectations_ok)),
    ]))
}

fn percentile(sorted_values: &[f64], fraction: f64) -> f64 {
    if sorted_values.is_empty() {
        return 0.0;
    }
    let raw = py_round(fraction * (sorted_values.len() - 1) as f64, 0) as i64;
    let index = raw.clamp(0, sorted_values.len() as i64 - 1) as usize;
    sorted_values[index]
}

fn stats(values: &[f64]) -> J {
    let mut ordered = values.to_vec();
    ordered.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = ordered.len();
    let sum: f64 = ordered.iter().sum();
    J::obj(vec![
        ("n", J::int(n as i64)),
        ("min_ms", round4(ordered[0])),
        ("median_ms", round4(percentile(&ordered, 0.5))),
        ("mean_ms", round4(sum / n as f64)),
        ("p95_ms", round4(percentile(&ordered, 0.95))),
        ("max_ms", round4(ordered[n - 1])),
    ])
}

fn benchmark_one(
    width: i64,
    variant: &str,
    reference_kind: &str,
    seed: i64,
    random_cases: i64,
    repeats: i64,
) -> Result<J, Refusal> {
    let task = AddModMersenneTask::new(width, variant, reference_kind, None)?;
    let mut detection_ms: Vec<f64> = Vec::new();
    let mut total_ms: Vec<f64> = Vec::new();
    let mut statuses: HashSet<String> = HashSet::new();
    for _ in 0..repeats {
        let result = search_counterexample(
            &task,
            &SearchConfig {
                seed,
                random_cases,
                ..SearchConfig::default()
            },
        )?;
        statuses.insert(
            result
                .get("status")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string(),
        );
        total_ms.push(result.get("total_ms").and_then(J::as_f64).unwrap_or(0.0));
        let timing = match result.get("detection_ms") {
            Some(J::Null) | None => result.get("elapsed_ms").and_then(J::as_f64).unwrap_or(0.0),
            Some(value) => value.as_f64().unwrap_or(0.0),
        };
        detection_ms.push(timing);
    }
    let mut sorted_statuses: Vec<String> = statuses.into_iter().collect();
    sorted_statuses.sort();
    Ok(J::obj(vec![
        ("width", J::int(width)),
        ("variant", J::str(variant)),
        ("reference", J::str(reference_kind)),
        ("seed", J::int(seed)),
        ("random_cases", J::int(random_cases)),
        (
            "statuses",
            J::Arr(sorted_statuses.into_iter().map(J::str).collect()),
        ),
        (
            "timer",
            J::str("time.perf_counter_ns (python, wall clock in-process)"),
        ),
        ("first_failure_or_full_search", stats(&detection_ms)),
        ("total_including_minimisation", stats(&total_ms)),
    ]))
}

fn parse_int_arg(text: &str, name: &str) -> Result<i64, String> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| format!("argument {name}: invalid int value: {text:?}"))
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.is_empty() {
        eprintln!("usage: concrete_counterexample.py [-h] {{demo,search,benchmark}} ...");
        return 2;
    }
    let command = argv[0].as_str();
    if !matches!(command, "demo" | "search" | "benchmark") {
        eprintln!(
            "concrete_counterexample.py: error: argument command: invalid choice: {command:?}"
        );
        return 2;
    }
    let mut width = 2i64;
    let mut seed = 11609i64;
    let mut random_cases = 32i64;
    let mut variant = "correct".to_string();
    let mut reference = "true".to_string();
    let mut name: Option<String> = None;
    let mut alias_modes: Option<String> = None;
    let mut max_cases: Option<i64> = None;
    let mut no_minimize = false;
    let mut max_minimize_trials = 512i64;
    let mut repeats = 100i64;
    let mut i = 1usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (key, inline) = match arg.strip_prefix("--") {
            Some(rest) => match rest.split_once('=') {
                Some((k, v)) => (k.to_string(), Some(v.to_string())),
                None => (rest.to_string(), None),
            },
            None => {
                eprintln!("concrete_counterexample.py: error: unrecognized arguments: {arg}");
                return 2;
            }
        };
        if key == "no-minimize" && command == "search" {
            no_minimize = true;
            i += 1;
            continue;
        }
        let allowed = match command {
            "demo" => ["width", "seed", "random-cases"].contains(&key.as_str()),
            "benchmark" => ["width", "seed", "random-cases", "repeats"].contains(&key.as_str()),
            "search" => [
                "width",
                "seed",
                "random-cases",
                "variant",
                "reference",
                "name",
                "alias-modes",
                "max-cases",
                "max-minimize-trials",
            ]
            .contains(&key.as_str()),
            _ => false,
        };
        if !allowed {
            eprintln!("concrete_counterexample.py: error: unrecognized arguments: --{key}");
            return 2;
        }
        let value = match inline {
            Some(v) => v,
            None => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("concrete_counterexample.py: error: argument --{key}: expected one argument");
                    return 2;
                }
                argv[i].clone()
            }
        };
        let parsed = match key.as_str() {
            "width" => parse_int_arg(&value, "--width"),
            "seed" => parse_int_arg(&value, "--seed"),
            "random-cases" => parse_int_arg(&value, "--random-cases"),
            "repeats" => parse_int_arg(&value, "--repeats"),
            "max-cases" => parse_int_arg(&value, "--max-cases"),
            "max-minimize-trials" => parse_int_arg(&value, "--max-minimize-trials"),
            _ => Ok(0),
        };
        if key != "variant" && key != "reference" && key != "name" && key != "alias-modes" {
            match parsed {
                Ok(n) => match key.as_str() {
                    "width" => width = n,
                    "seed" => seed = n,
                    "random-cases" => random_cases = n,
                    "repeats" => repeats = n,
                    "max-cases" => max_cases = Some(n),
                    "max-minimize-trials" => max_minimize_trials = n,
                    _ => {}
                },
                Err(error) => {
                    eprintln!("concrete_counterexample.py: error: {error}");
                    return 2;
                }
            }
        } else {
            match key.as_str() {
                "variant" => {
                    if !matches!(value.as_str(), "correct" | "missing_carry" | "interleaved") {
                        eprintln!("concrete_counterexample.py: error: argument --variant: invalid choice: {value:?}");
                        return 2;
                    }
                    variant = value;
                }
                "reference" => {
                    if !matches!(value.as_str(), "true" | "no_reduction") {
                        eprintln!("concrete_counterexample.py: error: argument --reference: invalid choice: {value:?}");
                        return 2;
                    }
                    reference = value;
                }
                "name" => name = Some(value),
                "alias-modes" => alias_modes = Some(value),
                _ => {}
            }
        }
        i += 1;
    }
    match command {
        "search" => {
            let alias_list = match alias_modes {
                Some(text) => {
                    let list: Vec<String> = text
                        .split(',')
                        .map(|p| p.trim().to_string())
                        .filter(|p| !p.is_empty())
                        .collect();
                    if list.is_empty() {
                        let error = Refusal::new("bad-config", "alias_modes list is empty");
                        print!("{}", refusal_json(&error));
                        return 2;
                    }
                    Some(list)
                }
                None => None,
            };
            let config = SearchConfig {
                seed,
                random_cases,
                alias_modes: alias_list,
                max_cases,
                minimize: !no_minimize,
                max_minimize_trials,
            };
            let result = AddModMersenneTask::new(width, &variant, &reference, name.as_deref())
                .and_then(|task| search_counterexample(&task, &config));
            match result {
                Ok(value) => {
                    print!("{}", dump_json(&value));
                    if value.get("status").and_then(J::as_str) == Some("counterexample") {
                        1
                    } else {
                        0
                    }
                }
                Err(error) => {
                    print!("{}", refusal_json(&error));
                    2
                }
            }
        }
        "demo" => {
            if width < 2 {
                let error = Refusal::new(
                    "bad-width",
                    "demo needs width >= 2 for the missing_carry mutant",
                );
                print!("{}", refusal_json(&error));
                return 2;
            }
            match demo_scenarios(width, seed, random_cases) {
                Ok(payload) => {
                    let ok = matches!(payload.get("all_expectations_met"), Some(J::Bool(true)));
                    let body = J::obj(vec![
                        ("schema", J::str(SCHEMA)),
                        ("tool", J::str("tools/concrete_counterexample.py")),
                        ("seed", J::int(seed)),
                        ("width", J::int(width)),
                        ("random_cases_per_alias_mode", J::int(random_cases)),
                        ("all_expectations_met", J::Bool(ok)),
                        (
                            "scenarios",
                            payload
                                .get("scenarios")
                                .cloned()
                                .unwrap_or(J::Arr(Vec::new())),
                        ),
                        (
                            "refusals",
                            payload
                                .get("refusals")
                                .cloned()
                                .unwrap_or(J::Arr(Vec::new())),
                        ),
                    ]);
                    print!("{}", dump_json(&body));
                    if ok {
                        0
                    } else {
                        1
                    }
                }
                Err(error) => {
                    print!("{}", refusal_json(&error));
                    2
                }
            }
        }
        _ => {
            if width < 2 {
                let error = Refusal::new("bad-width", "benchmark needs width >= 2");
                print!("{}", refusal_json(&error));
                return 2;
            }
            let scenarios = [
                ("correct", "true"),
                ("missing_carry", "true"),
                ("interleaved", "true"),
                ("correct", "no_reduction"),
            ];
            let mut rows = Vec::new();
            let mut failed: Option<Refusal> = None;
            for (variant_name, reference_name) in scenarios {
                match benchmark_one(
                    width,
                    variant_name,
                    reference_name,
                    seed,
                    random_cases,
                    repeats,
                ) {
                    Ok(row) => rows.push(row),
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = failed {
                print!("{}", refusal_json(&error));
                return 2;
            }
            let body = J::obj(vec![
                ("schema", J::str(SCHEMA)),
                ("tool", J::str("tools/concrete_counterexample.py")),
                ("repeats", J::int(repeats)),
                ("scenarios", J::Arr(rows)),
            ]);
            print!("{}", dump_json(&body));
            0
        }
    }
}
