//! Native port of `tools/product_lattice.py` (T11.131.7c).
//!
//! General multiplication/squaring lattice recognition from decoded ARM64/
//! x86_64 assembly fixtures: schedule classification, canonical structural
//! signature, exact deterministic numeric equivalence, Karatsuba certification,
//! fixture report and CLI. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::big_math::BigInt;
use crate::tools::py_json::{self, guard_path_reason, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.product-lattice/v1";
pub const TASK: &str = "T11.116.21";
pub const RECEIPT_ID: &str = "XCII.742";
pub const DEFAULT_RESULTS: &str = "research/receipts/xcii742-product-lattice-results.json";
pub const DEFAULT_FIXTURE_ROOT: &str = "research/dev-corpus/product-lattice";
pub const MASK64: u64 = u64::MAX;
pub const BASE128: u128 = 1u128 << 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub code: String,
    pub detail: Option<J>,
}

impl Refusal {
    pub fn as_json(&self) -> J {
        let mut members = vec![("code".to_string(), J::Str(self.code.clone()))];
        if let Some(detail) = &self.detail {
            members.push(("detail".to_string(), detail.clone()));
        }
        J::Obj(members)
    }
}

pub type R<T> = Result<T, Refusal>;

fn ref_js(code: &str, detail: J) -> Refusal {
    Refusal {
        code: code.to_string(),
        detail: Some(detail),
    }
}

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn guard_path(path: &Path) -> R<()> {
    if let Some(reason) = guard_path_reason(path) {
        return Err(ref_js(
            "ForbiddenInputPath",
            obj(vec![("reason", J::str(reason))]),
        ));
    }
    Ok(())
}

fn path_posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

// ---------- Instruction decoding ----------

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct MemRef {
    base: String,
    offset: i64,
    width: i64,
}

#[derive(Debug, Clone)]
enum Operand {
    Reg(String),
    Imm(i128),
    Mem(MemRef),
}

impl Operand {
    fn kind(&self) -> &'static str {
        match self {
            Operand::Reg(_) => "reg",
            Operand::Imm(_) => "imm",
            Operand::Mem(_) => "mem",
        }
    }
    fn name(&self) -> Option<&str> {
        match self {
            Operand::Reg(name) => Some(name),
            _ => None,
        }
    }
    fn value(&self) -> Option<i128> {
        match self {
            Operand::Imm(value) => Some(*value),
            _ => None,
        }
    }
    fn mem(&self) -> Option<&MemRef> {
        match self {
            Operand::Mem(mem) => Some(mem),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct Op {
    index: usize,
    arch: String,
    mnemonic: String,
    raw: String,
    kind: String,
    dst: Option<String>,
    dst2: Option<String>,
    a: Option<Operand>,
    b: Option<Operand>,
    src: Option<Operand>,
    mem: Option<MemRef>,
    imm: Option<i128>,
    with_carry: bool,
    sets_flags: bool,
}

impl Op {
    fn new(index: usize, arch: &str, mnemonic: &str, raw: &str, kind: &str) -> Op {
        Op {
            index,
            arch: arch.to_string(),
            mnemonic: mnemonic.to_string(),
            raw: raw.to_string(),
            kind: kind.to_string(),
            dst: None,
            dst2: None,
            a: None,
            b: None,
            src: None,
            mem: None,
            imm: None,
            with_carry: false,
            sets_flags: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecodedProgram {
    source: String,
    arch: String,
    instructions: usize,
    ops: Vec<Op>,
}

fn strip_comment(line: &str) -> String {
    let mut end = line.len();
    for marker in ["//", ";"] {
        if let Some(idx) = line.find(marker) {
            if idx < end {
                end = idx;
            }
        }
    }
    line[..end].trim().to_string()
}

fn split_operands(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut depth = 0i32;
    for ch in text.chars() {
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth -= 1;
        }
        if ch == ',' && depth == 0 {
            let item = buf.trim().to_string();
            if !item.is_empty() {
                out.push(item);
            }
            buf.clear();
        } else {
            buf.push(ch);
        }
    }
    let item = buf.trim().to_string();
    if !item.is_empty() {
        out.push(item);
    }
    out
}

fn parse_int_text(text: &str) -> Option<i128> {
    let mut t = text.trim().to_lowercase();
    if let Some(rest) = t.strip_prefix('#') {
        t = rest.trim().to_string();
    }
    if t.ends_with('u') {
        t.pop();
    }
    let mut sign = 1i128;
    if let Some(rest) = t.strip_prefix('-') {
        sign = -1;
        t = rest.trim().to_string();
    } else if let Some(rest) = t.strip_prefix('+') {
        t = rest.trim().to_string();
    }
    if t.is_empty() {
        return None;
    }
    let magnitude: u128 = if let Some(hex) = t.strip_prefix("0x") {
        if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u128::from_str_radix(hex, 16).ok()?
    } else if let Some(bin) = t.strip_prefix("0b") {
        if bin.is_empty() || !bin.chars().all(|c| c == '0' || c == '1') {
            return None;
        }
        u128::from_str_radix(bin, 2).ok()?
    } else if let Some(oct) = t.strip_prefix("0o") {
        if oct.is_empty() || !oct.chars().all(|c| ('0'..='7').contains(&c)) {
            return None;
        }
        u128::from_str_radix(oct, 8).ok()?
    } else {
        if !t.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        if t.len() > 1 && t.starts_with('0') {
            return None;
        }
        t.parse::<u128>().ok()?
    };
    let signed = (magnitude as i128) * sign;
    Some(signed)
}

fn is_arm_reg(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some('x') | Some('w') => {}
        _ => return false,
    }
    let rest: String = chars.collect();
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

fn canonical_x86_reg(low: &str) -> Option<String> {
    let canonical = match low {
        "rax" | "eax" | "ax" => "rax",
        "rbx" | "ebx" | "bx" => "rbx",
        "rcx" | "ecx" | "cx" => "rcx",
        "rdx" | "edx" | "dx" => "rdx",
        "rsi" | "esi" | "sil" => "rsi",
        "rdi" | "edi" | "dil" => "rdi",
        "rbp" | "ebp" | "bpl" => "rbp",
        "rsp" | "esp" | "spl" => "rsp",
        _ => {
            if let Some(rest) = low.strip_prefix('r') {
                let digits_end = rest
                    .bytes()
                    .position(|b| !b.is_ascii_digit())
                    .unwrap_or(rest.len());
                if digits_end >= 1 {
                    let digits = &rest[..digits_end];
                    let width = &rest[digits_end..];
                    if matches!(width, "" | "d" | "w" | "b")
                        && digits.parse::<u8>().map(|n| n >= 8) == Ok(true)
                    {
                        return Some(format!("r{digits}"));
                    }
                }
            }
            return None;
        }
    };
    Some(canonical.to_string())
}

fn is_x86_reg(low: &str) -> bool {
    canonical_x86_reg(low).is_some()
}

fn arm_operand(token: &str, index: usize, raw: &str) -> R<Operand> {
    let t = token.trim();
    if t.starts_with('[') {
        if !t.ends_with(']') {
            return Err(ref_js(
                "MalformedInstruction",
                obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
            ));
        }
        let inner = &t[1..t.len() - 1];
        let (base_part, offset_part) = match inner.split_once(',') {
            Some((a, b)) => (a.trim(), Some(b.trim())),
            None => (inner.trim(), None),
        };
        if base_part.is_empty()
            || !base_part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(ref_js(
                "MalformedInstruction",
                obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
            ));
        }
        let offset = match offset_part {
            Some(text) => {
                let stripped = text.trim().trim_start_matches('#').trim();
                parse_int_text(stripped).ok_or_else(|| {
                    ref_js(
                        "MalformedInstruction",
                        obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
                    )
                })? as i64
            }
            None => 0,
        };
        return Ok(Operand::Mem(MemRef {
            base: base_part.to_string(),
            offset,
            width: 8,
        }));
    }
    if t.starts_with('#') {
        return parse_int_text(t).map(Operand::Imm).ok_or_else(|| {
            ref_js(
                "MalformedInstruction",
                obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
            )
        });
    }
    if t == "xzr" || t == "wzr" {
        return Ok(Operand::Imm(0));
    }
    if is_arm_reg(t) {
        return Ok(Operand::Reg(t.to_string()));
    }
    if let Some(value) = parse_int_text(t) {
        return Ok(Operand::Imm(value));
    }
    Ok(Operand::Reg(t.to_string()))
}

fn x86_operand(token: &str, index: usize, raw: &str) -> R<Operand> {
    let original = token.trim();
    let lowered = original.to_lowercase();
    let t = if let Some(rest) = lowered.strip_prefix("qword ptr ") {
        rest.trim()
    } else if let Some(rest) = lowered.strip_prefix("dword ptr ") {
        rest.trim()
    } else if let Some(rest) = lowered.strip_prefix("word ptr ") {
        rest.trim()
    } else if let Some(rest) = lowered.strip_prefix("byte ptr ") {
        rest.trim()
    } else {
        original
    };
    if t.starts_with('[') {
        if !t.ends_with(']') {
            return Err(ref_js(
                "MalformedInstruction",
                obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
            ));
        }
        let inner = &t[1..t.len() - 1];
        let mut chars = inner.char_indices();
        let mut base_end = 0usize;
        for (idx, ch) in chars.by_ref() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                base_end = idx + ch.len_utf8();
            } else {
                break;
            }
        }
        if base_end == 0 {
            return Err(ref_js(
                "MalformedInstruction",
                obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
            ));
        }
        let base = &inner[..base_end];
        let rest = inner[base_end..].trim();
        let mut offset = 0i64;
        if !rest.is_empty() {
            let sign = rest.chars().next().unwrap();
            if sign != '+' && sign != '-' {
                return Err(ref_js(
                    "MalformedInstruction",
                    obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
                ));
            }
            let number = rest[1..].trim();
            let value = parse_int_text(number).ok_or_else(|| {
                ref_js(
                    "MalformedInstruction",
                    obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
                )
            })? as i64;
            offset = if sign == '-' { -value } else { value };
        }
        return Ok(Operand::Mem(MemRef {
            base: base.to_string(),
            offset,
            width: 8,
        }));
    }
    let low = t.to_lowercase();
    if let Some(canonical) = canonical_x86_reg(&low) {
        return Ok(Operand::Reg(canonical));
    }
    if let Some(value) = parse_int_text(t) {
        return Ok(Operand::Imm(value));
    }
    Ok(Operand::Reg(low))
}

fn contains_word(text: &str, word: &str) -> bool {
    let bytes = text.as_bytes();
    let wb = word.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = text[start..].find(word) {
        let idx = start + pos;
        let before =
            idx == 0 || !(bytes[idx - 1].is_ascii_alphanumeric() || bytes[idx - 1] == b'_');
        let end = idx + wb.len();
        let after =
            end >= bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if before && after {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn detect_arch(text: &str) -> String {
    if text.contains(".intel_syntax") {
        return "x86_64".to_string();
    }
    for word in ["rax", "rdi", "rsi", "rdx", "rcx", "r8", "r9", "r10"] {
        if contains_word(text, word) {
            return "x86_64".to_string();
        }
    }
    "arm64".to_string()
}

fn decode_arm_line(line: &str, index: usize, raw: &str) -> R<Vec<Op>> {
    let text = strip_comment(line);
    if text.is_empty() || text.starts_with('.') || text.ends_with(':') {
        return Ok(Vec::new());
    }
    let mut parts = text.splitn(2, char::is_whitespace);
    let mn = parts.next().unwrap_or("").to_lowercase();
    let rest = parts.next().unwrap_or("").trim();
    let toks = split_operands(rest);
    let need = |count: usize, exact: bool| -> R<()> {
        if (exact && toks.len() != count) || (!exact && toks.len() < count) {
            return Err(ref_js(
                "MalformedInstruction",
                obj(vec![
                    ("index", J::Int(index as i64)),
                    ("mnemonic", J::str(&mn)),
                    ("operands", J::Int(toks.len() as i64)),
                ]),
            ));
        }
        Ok(())
    };
    let bad = || {
        ref_js(
            "MalformedInstruction",
            obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
        )
    };
    if mn == "ldr" || mn == "str" {
        need(2, true)?;
        let reg_op = arm_operand(&toks[0], index, raw)?;
        let mem_op = arm_operand(&toks[1], index, raw)?;
        if reg_op.kind() != "reg" || mem_op.kind() != "mem" {
            return Err(bad());
        }
        let mem = mem_op.mem().unwrap().clone();
        if mn == "ldr" {
            let mut op = Op::new(index, "arm64", &mn, raw, "load");
            op.dst = reg_op.name().map(|s| s.to_string());
            op.mem = Some(mem);
            return Ok(vec![op]);
        }
        let mut op = Op::new(index, "arm64", &mn, raw, "store");
        op.src = Some(reg_op);
        op.mem = Some(mem);
        return Ok(vec![op]);
    }
    if mn == "ldp" {
        need(3, true)?;
        let r1 = arm_operand(&toks[0], index, raw)?;
        let r2 = arm_operand(&toks[1], index, raw)?;
        let mem_op = arm_operand(&toks[2], index, raw)?;
        if r1.kind() != "reg" || r2.kind() != "reg" || mem_op.kind() != "mem" {
            return Err(bad());
        }
        let m = mem_op.mem().unwrap().clone();
        let mut op1 = Op::new(index, "arm64", &mn, raw, "load");
        op1.dst = r1.name().map(|s| s.to_string());
        op1.mem = Some(MemRef {
            base: m.base.clone(),
            offset: m.offset,
            width: 8,
        });
        let mut op2 = Op::new(index, "arm64", &mn, raw, "load");
        op2.dst = r2.name().map(|s| s.to_string());
        op2.mem = Some(MemRef {
            base: m.base,
            offset: m.offset + 8,
            width: 8,
        });
        return Ok(vec![op1, op2]);
    }
    if mn == "stp" {
        need(3, true)?;
        let r1 = arm_operand(&toks[0], index, raw)?;
        let r2 = arm_operand(&toks[1], index, raw)?;
        let mem_op = arm_operand(&toks[2], index, raw)?;
        if r1.kind() != "reg" || r2.kind() != "reg" || mem_op.kind() != "mem" {
            return Err(bad());
        }
        let m = mem_op.mem().unwrap().clone();
        let mut op1 = Op::new(index, "arm64", &mn, raw, "store");
        op1.src = Some(r1);
        op1.mem = Some(MemRef {
            base: m.base.clone(),
            offset: m.offset,
            width: 8,
        });
        let mut op2 = Op::new(index, "arm64", &mn, raw, "store");
        op2.src = Some(r2);
        op2.mem = Some(MemRef {
            base: m.base,
            offset: m.offset + 8,
            width: 8,
        });
        return Ok(vec![op1, op2]);
    }
    if mn == "mov" {
        need(2, true)?;
        let dst = arm_operand(&toks[0], index, raw)?;
        let src = arm_operand(&toks[1], index, raw)?;
        if dst.kind() != "reg" {
            return Err(bad());
        }
        if src.kind() == "imm" {
            let mut op = Op::new(index, "arm64", &mn, raw, "const");
            op.dst = dst.name().map(|s| s.to_string());
            op.imm = Some(src.value().unwrap_or(0));
            return Ok(vec![op]);
        }
        let mut op = Op::new(index, "arm64", &mn, raw, "move");
        op.dst = dst.name().map(|s| s.to_string());
        op.src = Some(src);
        return Ok(vec![op]);
    }
    if mn == "movz" || mn == "movk" {
        need(2, false)?;
        let dst = arm_operand(&toks[0], index, raw)?;
        let imm = arm_operand(&toks[1], index, raw)?;
        if dst.kind() != "reg" || imm.kind() != "imm" {
            return Err(bad());
        }
        let mut op = Op::new(index, "arm64", &mn, raw, "const_build");
        op.dst = dst.name().map(|s| s.to_string());
        op.imm = Some(imm.value().unwrap_or(0));
        return Ok(vec![op]);
    }
    if mn == "mul" || mn == "umulh" {
        need(3, true)?;
        let dst = arm_operand(&toks[0], index, raw)?;
        let a = arm_operand(&toks[1], index, raw)?;
        let b = arm_operand(&toks[2], index, raw)?;
        if dst.kind() != "reg" || a.kind() != "reg" || b.kind() != "reg" {
            return Err(bad());
        }
        let mut op = Op::new(
            index,
            "arm64",
            &mn,
            raw,
            if mn == "mul" { "mul_lo" } else { "mul_hi" },
        );
        op.dst = dst.name().map(|s| s.to_string());
        op.a = Some(a);
        op.b = Some(b);
        return Ok(vec![op]);
    }
    if ["adds", "adcs", "adc", "add"].contains(&mn.as_str()) {
        need(3, true)?;
        let dst = arm_operand(&toks[0], index, raw)?;
        let a = arm_operand(&toks[1], index, raw)?;
        let b = arm_operand(&toks[2], index, raw)?;
        if dst.kind() != "reg" {
            return Err(bad());
        }
        let mut op = Op::new(index, "arm64", &mn, raw, "add");
        op.dst = dst.name().map(|s| s.to_string());
        op.a = Some(a);
        op.b = Some(b);
        op.with_carry = mn == "adcs" || mn == "adc";
        op.sets_flags = mn == "adds" || mn == "adcs";
        return Ok(vec![op]);
    }
    if ["subs", "sbcs", "sbc", "sub"].contains(&mn.as_str()) {
        need(3, true)?;
        let dst = arm_operand(&toks[0], index, raw)?;
        let a = arm_operand(&toks[1], index, raw)?;
        let b = arm_operand(&toks[2], index, raw)?;
        if dst.kind() != "reg" {
            return Err(bad());
        }
        let mut op = Op::new(index, "arm64", &mn, raw, "sub");
        op.dst = dst.name().map(|s| s.to_string());
        op.a = Some(a);
        op.b = Some(b);
        op.with_carry = mn == "sbcs" || mn == "sbc";
        op.sets_flags = mn == "subs" || mn == "sbcs";
        return Ok(vec![op]);
    }
    if ["and", "bic", "orr"].contains(&mn.as_str()) {
        need(3, true)?;
        let dst = arm_operand(&toks[0], index, raw)?;
        let a = arm_operand(&toks[1], index, raw)?;
        let b = arm_operand(&toks[2], index, raw)?;
        if dst.kind() != "reg" {
            return Err(bad());
        }
        let mut op = Op::new(index, "arm64", &mn, raw, "logic");
        op.dst = dst.name().map(|s| s.to_string());
        op.a = Some(a);
        op.b = Some(b);
        return Ok(vec![op]);
    }
    if mn == "ret" || mn == "nop" {
        return Ok(vec![Op::new(index, "arm64", &mn, raw, "nop")]);
    }
    Err(ref_js(
        "UnsupportedMnemonic",
        obj(vec![
            ("index", J::Int(index as i64)),
            ("mnemonic", J::str(&mn)),
        ]),
    ))
}

fn decode_x86_line(line: &str, index: usize, raw: &str) -> R<Vec<Op>> {
    let text = strip_comment(line);
    if text.is_empty() || text.starts_with('.') || text.ends_with(':') {
        return Ok(Vec::new());
    }
    let mut parts = text.splitn(2, char::is_whitespace);
    let mn = parts.next().unwrap_or("").to_lowercase();
    let rest = parts.next().unwrap_or("").trim();
    let toks = split_operands(rest);
    let bad = || {
        ref_js(
            "MalformedInstruction",
            obj(vec![("index", J::Int(index as i64)), ("raw", J::str(raw))]),
        )
    };
    let need = |count: usize| -> R<()> {
        if toks.len() != count {
            return Err(ref_js(
                "MalformedInstruction",
                obj(vec![
                    ("index", J::Int(index as i64)),
                    ("mnemonic", J::str(&mn)),
                    ("operands", J::Int(toks.len() as i64)),
                ]),
            ));
        }
        Ok(())
    };
    if ["ret", "endbr64", "nop"].contains(&mn.as_str()) {
        return Ok(vec![Op::new(index, "x86_64", &mn, raw, "nop")]);
    }
    if mn == "mov" {
        need(2)?;
        let dst = x86_operand(&toks[0], index, raw)?;
        let src = x86_operand(&toks[1], index, raw)?;
        if dst.kind() == "mem" {
            if src.kind() != "reg" {
                return Err(bad());
            }
            let mut op = Op::new(index, "x86_64", &mn, raw, "store");
            op.src = Some(src);
            op.mem = dst.mem().cloned();
            return Ok(vec![op]);
        }
        if dst.kind() != "reg" {
            return Err(bad());
        }
        if src.kind() == "mem" {
            let mut op = Op::new(index, "x86_64", &mn, raw, "load");
            op.dst = dst.name().map(|s| s.to_string());
            op.mem = src.mem().cloned();
            return Ok(vec![op]);
        }
        if src.kind() == "imm" {
            let mut op = Op::new(index, "x86_64", &mn, raw, "const");
            op.dst = dst.name().map(|s| s.to_string());
            op.imm = Some(src.value().unwrap_or(0));
            return Ok(vec![op]);
        }
        let mut op = Op::new(index, "x86_64", &mn, raw, "move");
        op.dst = dst.name().map(|s| s.to_string());
        op.src = Some(src);
        return Ok(vec![op]);
    }
    if mn == "mul" {
        need(1)?;
        let src = x86_operand(&toks[0], index, raw)?;
        if src.kind() != "reg" {
            return Err(bad());
        }
        let mut op = Op::new(index, "x86_64", &mn, raw, "mul128");
        op.dst = Some("rax".to_string());
        op.dst2 = Some("rdx".to_string());
        op.a = Some(Operand::Reg("rax".to_string()));
        op.b = Some(src);
        return Ok(vec![op]);
    }
    if ["add", "adc", "sub", "sbb"].contains(&mn.as_str()) {
        need(2)?;
        let dst = x86_operand(&toks[0], index, raw)?;
        let src = x86_operand(&toks[1], index, raw)?;
        if dst.kind() != "reg" {
            return Err(bad());
        }
        let mut op = Op::new(
            index,
            "x86_64",
            &mn,
            raw,
            if mn == "add" || mn == "adc" {
                "add"
            } else {
                "sub"
            },
        );
        let dst_name = dst.name().unwrap().to_string();
        op.dst = Some(dst_name.clone());
        op.a = Some(Operand::Reg(dst_name));
        op.b = Some(src);
        op.with_carry = mn == "adc" || mn == "sbb";
        op.sets_flags = true;
        return Ok(vec![op]);
    }
    if mn == "xor" {
        need(2)?;
        let dst = x86_operand(&toks[0], index, raw)?;
        let src = x86_operand(&toks[1], index, raw)?;
        if dst.kind() == "reg" && src.kind() == "reg" && dst.name() == src.name() {
            let mut op = Op::new(index, "x86_64", &mn, raw, "const");
            op.dst = dst.name().map(|s| s.to_string());
            op.imm = Some(0);
            return Ok(vec![op]);
        }
        return Err(ref_js(
            "UnsupportedMnemonic",
            obj(vec![
                ("index", J::Int(index as i64)),
                ("mnemonic", J::str(&mn)),
            ]),
        ));
    }
    Err(ref_js(
        "UnsupportedMnemonic",
        obj(vec![
            ("index", J::Int(index as i64)),
            ("mnemonic", J::str(&mn)),
        ]),
    ))
}

/// Decode assembly text for an explicit architecture (`arm64` or `x86_64`).
/// Production emitters already know the decoded instruction stream's
/// architecture, so they must not rely on source-text auto-detection.
pub fn decode_text_for_arch(text: &str, source: &str, arch: &str) -> R<DecodedProgram> {
    if arch != "arm64" && arch != "x86_64" {
        return Err(ref_js("UnsupportedArch", obj(vec![("arch", J::str(arch))])));
    }
    let mut ops: Vec<Op> = Vec::new();
    let mut decoded_lines = 0usize;
    for (line_index, line) in text.lines().enumerate() {
        let result = if arch == "arm64" {
            decode_arm_line(line, line_index, line)?
        } else {
            decode_x86_line(line, line_index, line)?
        };
        if !result.is_empty() {
            decoded_lines += 1;
            ops.extend(result);
        }
    }
    if ops.is_empty() {
        return Err(ref_js(
            "EmptyProgram",
            obj(vec![("source", J::str(source))]),
        ));
    }
    Ok(DecodedProgram {
        source: source.to_string(),
        arch: arch.to_string(),
        instructions: decoded_lines,
        ops,
    })
}

pub fn decode_text(text: &str, source: &str) -> R<DecodedProgram> {
    let arch = detect_arch(text);
    decode_text_for_arch(text, source, &arch)
}

fn decode_file(path: &Path) -> R<DecodedProgram> {
    guard_path(path)?;
    let text = fs::read_to_string(path).map_err(|error| {
        ref_js(
            "MalformedInstruction",
            obj(vec![("reason", J::str(error.to_string()))]),
        )
    })?;
    decode_text(&text, &path_posix(path))
}

// ---------- Symbolic positional analysis ----------

#[derive(Debug, Clone)]
struct Sym {
    node: usize,
    kind: String,
    origin: Option<String>,
    family: Option<String>,
    index: Option<usize>,
    position: Option<i64>,
    event: Option<usize>,
    part: Option<String>,
    tokens: BTreeSet<usize>,
    pure: bool,
    concrete: u64,
}

impl Sym {
    fn basic(kind: &str) -> Sym {
        Sym {
            node: 0,
            kind: kind.to_string(),
            origin: None,
            family: None,
            index: None,
            position: None,
            event: None,
            part: None,
            tokens: BTreeSet::new(),
            pure: true,
            concrete: 0,
        }
    }
}

#[derive(Debug, Clone)]
struct ProductEvent {
    event_id: usize,
    order: usize,
    first_index: usize,
    factors: ((String, usize), (String, usize)),
    has_lo: bool,
    has_hi: bool,
    lo_node: Option<usize>,
    hi_node: Option<usize>,
}

#[derive(Debug, Clone)]
struct StoreRecord {
    family: String,
    index: usize,
    node: usize,
    sym: Sym,
}

#[derive(Debug, Clone)]
struct PassResult {
    events: Vec<ProductEvent>,
    non_lattice_multiplies: Vec<J>,
    families_loaded: BTreeMap<String, BTreeSet<usize>>,
    families_stored: BTreeMap<String, BTreeSet<usize>>,
    stores: Vec<StoreRecord>,
    pure_sinks: BTreeMap<i64, Sym>,
    concrete_values: BTreeMap<usize, u64>,
    position_conflicts: Vec<J>,
    limb_add_use: BTreeSet<(String, usize)>,
    early_pure_tokens: Vec<(usize, BTreeSet<usize>)>,
}

struct Pass<'a> {
    program: &'a DecodedProgram,
    limb_value: Box<dyn Fn(&str, usize) -> u64 + 'a>,
    next_node: usize,
    regs: BTreeMap<String, Sym>,
    cf: Option<Sym>,
    events: Vec<ProductEvent>,
    pending: Vec<(((String, usize), (String, usize)), Vec<usize>)>,
    non_lattice_multiplies: Vec<J>,
    families_loaded: BTreeMap<String, BTreeSet<usize>>,
    families_stored: BTreeMap<String, BTreeSet<usize>>,
    stores: Vec<StoreRecord>,
    pure_by_pos: BTreeMap<i64, Sym>,
    concrete_values: BTreeMap<usize, u64>,
    position_conflicts: Vec<J>,
    limb_add_use: BTreeSet<(String, usize)>,
    current_index: i64,
    early_pure_tokens: Vec<(usize, BTreeSet<usize>)>,
}

impl<'a> Pass<'a> {
    fn new(
        program: &'a DecodedProgram,
        limb_value: Box<dyn Fn(&str, usize) -> u64 + 'a>,
    ) -> Pass<'a> {
        Pass {
            program,
            limb_value,
            next_node: 0,
            regs: BTreeMap::new(),
            cf: None,
            events: Vec::new(),
            pending: Vec::new(),
            non_lattice_multiplies: Vec::new(),
            families_loaded: BTreeMap::new(),
            families_stored: BTreeMap::new(),
            stores: Vec::new(),
            pure_by_pos: BTreeMap::new(),
            concrete_values: BTreeMap::new(),
            position_conflicts: Vec::new(),
            limb_add_use: BTreeSet::new(),
            current_index: -1,
            early_pure_tokens: Vec::new(),
        }
    }

    fn new_sym(&mut self, mut sym: Sym) -> Sym {
        let node = self.next_node;
        self.next_node += 1;
        sym.node = node;
        self.concrete_values.insert(node, sym.concrete);
        if sym.pure && sym.position.is_some() && !sym.tokens.is_empty() && sym.kind != "carry" {
            self.pure_by_pos.insert(sym.position.unwrap(), sym.clone());
        }
        if sym.pure
            && sym.position.is_some()
            && sym.tokens.len() >= 2
            && sym.kind != "carry"
            && self.current_index >= 0
        {
            self.early_pure_tokens
                .push((self.current_index as usize, sym.tokens.clone()));
        }
        sym
    }

    fn reg_sym(&mut self, name: &str) -> Sym {
        if let Some(sym) = self.regs.get(name) {
            return sym.clone();
        }
        let mut sym = Sym::basic("arg");
        sym.origin = Some(name.to_string());
        let sym = self.new_sym(sym);
        self.regs.insert(name.to_string(), sym.clone());
        sym
    }

    fn operand_sym(&mut self, op: &Operand) -> R<Sym> {
        match op {
            Operand::Reg(name) => Ok(self.reg_sym(name)),
            Operand::Imm(value) => {
                let value = (*value as i128 & MASK64 as i128) as u64;
                let mut sym = Sym::basic(if value == 0 { "zero" } else { "const" });
                sym.concrete = value;
                sym.pure = value == 0;
                Ok(self.new_sym(sym))
            }
            Operand::Mem(_) => Err(ref_js(
                "MalformedInstruction",
                obj(vec![("reason", J::str("non_register_operand"))]),
            )),
        }
    }

    fn pointer_family(&mut self, base: &str) -> R<String> {
        let sym = self.reg_sym(base);
        if (sym.kind == "arg" || sym.kind == "move") && sym.origin.is_some() {
            return Ok(sym.origin.unwrap());
        }
        Err(ref_js(
            "NonPointerBase",
            obj(vec![("reason", J::str("base_is_not_pointer"))]),
        ))
    }

    fn factor_of(sym: &Sym) -> Option<(String, usize)> {
        if sym.kind == "limb" {
            if let (Some(family), Some(index)) = (&sym.family, sym.index) {
                return Some((family.clone(), index));
            }
        }
        None
    }

    fn event_key(fa: &(String, usize), fb: &(String, usize)) -> ((String, usize), (String, usize)) {
        if fa <= fb {
            (fa.clone(), fb.clone())
        } else {
            (fb.clone(), fa.clone())
        }
    }

    fn attach_product(&mut self, sym_a: &Sym, sym_b: &Sym, op: &Op, part: &str, dst: &str) -> Sym {
        let fa = Self::factor_of(sym_a);
        let fb = Self::factor_of(sym_b);
        if fa.is_none() || fb.is_none() {
            let mut kinds = vec![sym_a.kind.clone(), sym_b.kind.clone()];
            kinds.sort();
            self.non_lattice_multiplies.push(obj(vec![
                ("index", J::Int(op.index as i64)),
                ("part", J::str(part)),
                (
                    "operand_kinds",
                    J::Arr(kinds.into_iter().map(J::Str).collect()),
                ),
            ]));
            let val = if part == "lo" {
                ((sym_a.concrete as u128 * sym_b.concrete as u128) & MASK64 as u128) as u64
            } else {
                ((sym_a.concrete as u128 * sym_b.concrete as u128) >> 64) as u64
            };
            let mut out = Sym::basic("opaque");
            out.concrete = val;
            out.pure = false;
            out.tokens = sym_a.tokens.clone();
            out.tokens.extend(sym_b.tokens.iter().copied());
            let out = self.new_sym(out);
            self.regs.insert(dst.to_string(), out.clone());
            return out;
        }
        let fa = fa.unwrap();
        let fb = fb.unwrap();
        let key = Self::event_key(&fa, &fb);
        let mut event_idx: Option<usize> = None;
        if let Some((_, candidates)) = self.pending.iter().find(|(k, _)| *k == key) {
            for &cand_idx in candidates {
                let cand = &self.events[cand_idx];
                if (part == "lo" && !cand.has_lo) || (part == "hi" && !cand.has_hi) {
                    event_idx = Some(cand_idx);
                    break;
                }
            }
        }
        let ev_idx = match event_idx {
            Some(idx) => idx,
            None => {
                let idx = self.events.len();
                self.events.push(ProductEvent {
                    event_id: idx,
                    order: idx,
                    first_index: op.index,
                    factors: (fa.clone(), fb.clone()),
                    has_lo: false,
                    has_hi: false,
                    lo_node: None,
                    hi_node: None,
                });
                if let Some((_, candidates)) = self.pending.iter_mut().find(|(k, _)| *k == key) {
                    candidates.push(idx);
                } else {
                    self.pending.push((key, vec![idx]));
                }
                idx
            }
        };
        let (position, concrete) = if part == "lo" {
            self.events[ev_idx].has_lo = true;
            (
                fa.1 as i64 + fb.1 as i64,
                ((sym_a.concrete as u128 * sym_b.concrete as u128) & MASK64 as u128) as u64,
            )
        } else {
            self.events[ev_idx].has_hi = true;
            (
                fa.1 as i64 + fb.1 as i64 + 1,
                ((sym_a.concrete as u128 * sym_b.concrete as u128) >> 64) as u64,
            )
        };
        let mut out = Sym::basic("product");
        out.position = Some(position);
        out.event = Some(self.events[ev_idx].event_id);
        out.part = Some(part.to_string());
        out.tokens.insert(self.events[ev_idx].event_id);
        out.pure = true;
        out.concrete = concrete;
        let out = self.new_sym(out);
        if part == "lo" {
            self.events[ev_idx].lo_node = Some(out.node);
        } else {
            self.events[ev_idx].hi_node = Some(out.node);
        }
        self.regs.insert(dst.to_string(), out.clone());
        out
    }

    fn add_or_sub(&mut self, op: &Op) -> R<()> {
        let a = self.operand_sym(op.a.as_ref().unwrap())?;
        let b = self.operand_sym(op.b.as_ref().unwrap())?;
        let carry = if op.with_carry {
            let Some(c) = self.cf.clone() else {
                return Err(ref_js(
                    "MalformedInstruction",
                    obj(vec![("reason", J::str("missing_carry_flag"))]),
                ));
            };
            Some(c)
        } else {
            None
        };
        let va = a.concrete;
        let vb = b.concrete;
        let vc = if op.with_carry && carry.as_ref().map(|c| c.concrete & 1 == 1).unwrap_or(false) {
            1u128
        } else {
            0u128
        };
        let (result_val, carry_val) = if op.kind == "add" {
            let total = va as u128 + vb as u128 + vc;
            (
                (total & MASK64 as u128) as u64,
                if total >= BASE128 { 1u64 } else { 0 },
            )
        } else {
            let total = va as i128 - vb as i128 - vc as i128;
            (
                ((total as u128) & MASK64 as u128) as u64,
                if total < 0 { 1u64 } else { 0 },
            )
        };
        let mut positions: BTreeSet<i64> = BTreeSet::new();
        for s in [&a, &b] {
            if let Some(pos) = s.position {
                if s.kind != "zero" && s.kind != "const" {
                    positions.insert(pos);
                }
            }
        }
        if op.with_carry {
            if let Some(c) = &carry {
                if let Some(pos) = c.position {
                    positions.insert(pos);
                }
            }
        }
        let mut tokens = a.tokens.clone();
        tokens.extend(b.tokens.iter().copied());
        if let Some(c) = &carry {
            tokens.extend(c.tokens.iter().copied());
        }
        let mut pure =
            a.pure && b.pure && (!op.with_carry || carry.as_ref().map(|c| c.pure).unwrap_or(true));
        let mut result_pos: Option<i64> = None;
        if positions.len() > 1 {
            self.position_conflicts.push(obj(vec![
                ("index", J::Int(op.index as i64)),
                (
                    "positions",
                    J::Arr(positions.iter().map(|p| J::Int(*p)).collect()),
                ),
                ("pure_phase", J::Bool(pure && !tokens.is_empty())),
            ]));
            pure = false;
        } else if positions.len() == 1 {
            result_pos = positions.iter().next().copied();
        }
        if result_pos.is_some() && (a.kind == "limb" || b.kind == "limb") {
            for s in [&a, &b] {
                if s.kind == "limb" {
                    if let (Some(family), Some(index)) = (&s.family, s.index) {
                        self.limb_add_use.insert((family.clone(), index));
                    }
                }
            }
        }
        let mut kind = "expr";
        if tokens.is_empty() && !pure {
            kind = "opaque";
        } else if tokens.is_empty() && pure && result_pos.is_none() {
            kind = "opaque";
        } else if result_pos.is_none() && !pure {
            kind = "opaque";
        }
        let mut out = Sym::basic(kind);
        out.position = result_pos;
        out.tokens = tokens.clone();
        out.pure = pure;
        out.concrete = result_val;
        let out = self.new_sym(out);
        self.regs.insert(op.dst.clone().unwrap(), out);
        if op.sets_flags {
            let carry_pos = result_pos.map(|p| p + 1);
            let mut cf = Sym::basic("carry");
            cf.position = carry_pos;
            cf.tokens = tokens;
            cf.pure = pure;
            cf.concrete = carry_val;
            self.cf = Some(self.new_sym(cf));
        }
        Ok(())
    }

    fn run_op(&mut self, op: &Op) -> R<()> {
        match op.kind.as_str() {
            "load" => {
                let mem = op.mem.as_ref().unwrap();
                if mem.offset < 0 || mem.offset % 8 != 0 {
                    return Err(ref_js(
                        "UnalignedLimbAccess",
                        obj(vec![
                            ("index", J::Int(op.index as i64)),
                            ("offset", J::Int(mem.offset)),
                        ]),
                    ));
                }
                let family = self.pointer_family(&mem.base)?;
                let idx = (mem.offset / 8) as usize;
                self.families_loaded
                    .entry(family.clone())
                    .or_default()
                    .insert(idx);
                let value = (self.limb_value)(&family, idx) & MASK64;
                let mut sym = Sym::basic("limb");
                sym.family = Some(family);
                sym.index = Some(idx);
                sym.position = Some(idx as i64);
                sym.concrete = value;
                sym.pure = true;
                let sym = self.new_sym(sym);
                self.regs.insert(op.dst.clone().unwrap(), sym);
            }
            "store" => {
                let mem = op.mem.as_ref().unwrap();
                if mem.offset < 0 || mem.offset % 8 != 0 {
                    return Err(ref_js(
                        "UnalignedLimbAccess",
                        obj(vec![
                            ("index", J::Int(op.index as i64)),
                            ("offset", J::Int(mem.offset)),
                        ]),
                    ));
                }
                let family = self.pointer_family(&mem.base)?;
                let idx = (mem.offset / 8) as usize;
                let sym = self.operand_sym(op.src.as_ref().unwrap())?;
                self.families_stored
                    .entry(family.clone())
                    .or_default()
                    .insert(idx);
                self.stores.push(StoreRecord {
                    family,
                    index: idx,
                    node: sym.node,
                    sym,
                });
            }
            "move" => {
                let src = self.operand_sym(op.src.as_ref().unwrap())?;
                let origin = if src.kind == "arg" || src.kind == "move" {
                    src.origin.clone()
                } else {
                    None
                };
                let mut sym = Sym::basic(if origin.is_some() { "move" } else { &src.kind });
                sym.origin = origin;
                sym.family = src.family.clone();
                sym.index = src.index;
                sym.position = src.position;
                sym.event = src.event;
                sym.part = src.part.clone();
                sym.tokens = src.tokens.clone();
                sym.pure = src.pure;
                sym.concrete = src.concrete;
                let sym = self.new_sym(sym);
                self.regs.insert(op.dst.clone().unwrap(), sym);
            }
            "const" => {
                let val = ((op.imm.unwrap_or(0) as i128) & MASK64 as i128) as u64;
                let mut sym = Sym::basic(if val == 0 { "zero" } else { "const" });
                sym.concrete = val;
                sym.pure = val == 0;
                let sym = self.new_sym(sym);
                self.regs.insert(op.dst.clone().unwrap(), sym);
            }
            "const_build" => {
                let prev = self
                    .regs
                    .get(op.dst.as_ref().unwrap())
                    .map(|s| s.concrete)
                    .unwrap_or(0);
                let imm = ((op.imm.unwrap_or(0) as i128) & MASK64 as i128) as u64;
                let val = (prev | imm) & MASK64;
                let mut sym = Sym::basic(if val == 0 { "zero" } else { "const" });
                sym.concrete = val;
                sym.pure = val == 0;
                let sym = self.new_sym(sym);
                self.regs.insert(op.dst.clone().unwrap(), sym);
            }
            "mul_lo" | "mul_hi" => {
                let sa = self.operand_sym(op.a.as_ref().unwrap())?;
                let sb = self.operand_sym(op.b.as_ref().unwrap())?;
                let part = if op.kind == "mul_lo" { "lo" } else { "hi" };
                self.attach_product(&sa, &sb, op, part, op.dst.as_ref().unwrap());
            }
            "mul128" => {
                let sa = self.operand_sym(op.a.as_ref().unwrap())?;
                let sb = self.operand_sym(op.b.as_ref().unwrap())?;
                self.attach_product(&sa, &sb, op, "lo", op.dst.as_ref().unwrap());
                self.attach_product(&sa, &sb, op, "hi", op.dst2.as_ref().unwrap());
            }
            "add" | "sub" => self.add_or_sub(op)?,
            "logic" => {
                let sa = self.operand_sym(op.a.as_ref().unwrap())?;
                let sb = self.operand_sym(op.b.as_ref().unwrap())?;
                let mut sym = Sym::basic("opaque");
                sym.tokens = sa.tokens.clone();
                sym.tokens.extend(sb.tokens.iter().copied());
                sym.pure = false;
                sym.concrete = 0;
                let sym = self.new_sym(sym);
                self.regs.insert(op.dst.clone().unwrap(), sym);
            }
            "nop" => return Ok(()),
            _ => {
                return Err(ref_js(
                    "UnsupportedMnemonic",
                    obj(vec![("index", J::Int(op.index as i64))]),
                ));
            }
        }
        Ok(())
    }

    fn run(mut self) -> R<PassResult> {
        let ops = self.program.ops.clone();
        for op in &ops {
            self.current_index = op.index as i64;
            self.run_op(op)?;
        }
        Ok(PassResult {
            events: self.events,
            non_lattice_multiplies: self.non_lattice_multiplies,
            families_loaded: self.families_loaded,
            families_stored: self.families_stored,
            stores: self.stores,
            pure_sinks: self.pure_by_pos,
            concrete_values: self.concrete_values,
            position_conflicts: self.position_conflicts,
            limb_add_use: self.limb_add_use,
            early_pure_tokens: self.early_pure_tokens,
        })
    }
}

// ---------- Deterministic vectors ----------

fn splitmix64(state: u64) -> (u64, u64) {
    let state = state.wrapping_add(0x9E37_79B9_7F4A_7C15) & MASK64;
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9) & MASK64;
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB) & MASK64;
    z = (z ^ (z >> 31)) & MASK64;
    (state, z)
}

fn deterministic_vectors(n: usize, trials: usize, seed: u64) -> Vec<Vec<u64>> {
    let mut out: Vec<Vec<u64>> = Vec::new();
    out.push(vec![0u64; n]);
    out.push(vec![MASK64; n]);
    out.push(
        (0..n)
            .map(|i| {
                if i % 2 == 0 {
                    0x5555_5555_5555_5555
                } else {
                    0xAAAA_AAAA_AAAA_AAAA
                }
            })
            .collect(),
    );
    out.push(vec![0x8000_0000_0000_0000u64; n]);
    out.push((0..n).map(|i| (i + 1) as u64).collect());
    out.push(
        (0..n)
            .map(|i| ((i + 1) as u64).wrapping_mul(0x0123_4567_89AB_CDEF) & MASK64)
            .collect(),
    );
    let mut state = seed & MASK64;
    while out.len() < trials {
        let mut vec = Vec::with_capacity(n);
        for _ in 0..n {
            let (next, z) = splitmix64(state);
            state = next;
            vec.push(z);
        }
        out.push(vec);
    }
    out.truncate(trials);
    out
}

// ---------- Recognition ----------

fn contiguous(indices: &BTreeSet<usize>) -> Option<usize> {
    if indices.is_empty() {
        return None;
    }
    let sorted: Vec<usize> = indices.iter().copied().collect();
    for (pos, value) in sorted.iter().enumerate() {
        if *value != pos {
            return None;
        }
    }
    Some(sorted.len())
}

fn schedule_features(
    events: &[ProductEvent],
    factor_families: &[String],
    kind: &str,
    pass_result: &PassResult,
) -> J {
    let coords: Vec<(usize, usize)> = if kind == "rectangular" {
        let mut sorted = factor_families.to_vec();
        sorted.sort();
        let fa = &sorted[0];
        let fb = &sorted[1];
        events
            .iter()
            .map(|ev| {
                let (f1, i1) = &ev.factors.0;
                let (f2, i2) = &ev.factors.1;
                if f1 == fa && f2 == fb {
                    (*i1, *i2)
                } else if f1 == fb && f2 == fa {
                    (*i2, *i1)
                } else {
                    (*i1, *i2)
                }
            })
            .collect()
    } else {
        events
            .iter()
            .map(|ev| (ev.factors.0 .1, ev.factors.1 .1))
            .collect()
    };
    let pair_set = coords.clone();
    let runs_for_axis = |axis_fixed: usize| -> Option<Vec<Vec<usize>>> {
        if coords.is_empty() {
            return None;
        }
        let varying = 1 - axis_fixed;
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let mut keys: Vec<usize> = Vec::new();
        for (seq_idx, pair) in coords.iter().enumerate() {
            let key = if axis_fixed == 0 { pair.0 } else { pair.1 };
            if keys.is_empty() || *keys.last().unwrap() != key {
                keys.push(key);
                runs.push(Vec::new());
            }
            runs.last_mut().unwrap().push(seq_idx);
        }
        for (key, run) in keys.iter().zip(runs.iter()) {
            let expected: BTreeSet<usize> = pair_set
                .iter()
                .filter(|pair| (if axis_fixed == 0 { pair.0 } else { pair.1 }) == *key)
                .map(|pair| if varying == 0 { pair.0 } else { pair.1 })
                .collect();
            let got: Vec<usize> = run
                .iter()
                .map(|&idx| {
                    let pair = coords[idx];
                    if varying == 0 {
                        pair.0
                    } else {
                        pair.1
                    }
                })
                .collect();
            let got_set: BTreeSet<usize> = got.iter().copied().collect();
            if got.len() != expected.len() || got_set != expected {
                return None;
            }
        }
        Some(runs)
    };
    let row_runs = runs_for_axis(0).or_else(|| runs_for_axis(1));
    let row_major = row_runs.is_some();
    let diagonal_runs = || -> Option<Vec<Vec<usize>>> {
        if coords.is_empty() {
            return None;
        }
        let mut runs: Vec<Vec<usize>> = Vec::new();
        let mut sums: Vec<usize> = Vec::new();
        for (seq_idx, pair) in coords.iter().enumerate() {
            let s = pair.0 + pair.1;
            if sums.is_empty() || *sums.last().unwrap() != s {
                sums.push(s);
                runs.push(Vec::new());
            }
            runs.last_mut().unwrap().push(seq_idx);
        }
        let unique: BTreeSet<usize> = sums.iter().copied().collect();
        if sums.len() != unique.len() {
            return None;
        }
        let mut sorted_sums = sums.clone();
        sorted_sums.sort();
        let mut sorted_desc = sorted_sums.clone();
        sorted_desc.reverse();
        if sums != sorted_sums && sums != sorted_desc {
            return None;
        }
        for (s, run) in sums.iter().zip(runs.iter()) {
            let expected: BTreeSet<(usize, usize)> = pair_set
                .iter()
                .filter(|pair| pair.0 + pair.1 == *s)
                .copied()
                .collect();
            let got: Vec<(usize, usize)> = run.iter().map(|&idx| coords[idx]).collect();
            let got_set: BTreeSet<(usize, usize)> = got.iter().copied().collect();
            if got.len() != expected.len() || got_set != expected {
                return None;
            }
        }
        Some(runs)
    };
    let diag_runs = diagonal_runs();
    let diagonal_major = diag_runs.is_some();
    let groups: Option<&Vec<Vec<usize>>> = if diagonal_major && !row_major {
        diag_runs.as_ref()
    } else if row_major {
        row_runs.as_ref()
    } else if diagonal_major {
        diag_runs.as_ref()
    } else {
        None
    };
    let mut independent_partials = false;
    let mut pre_final_components = 1usize;
    if let Some(groups) = groups {
        if groups.len() >= 2 {
            let mut event_to_group: BTreeMap<usize, usize> = BTreeMap::new();
            for (gid, run) in groups.iter().enumerate() {
                for seq_idx in run {
                    event_to_group.insert(*seq_idx, gid);
                }
            }
            let boundary = groups
                .last()
                .unwrap()
                .iter()
                .map(|seq_idx| events[*seq_idx].first_index)
                .min()
                .unwrap();
            let mut cross_group_early = false;
            for (op_index, tokens) in &pass_result.early_pure_tokens {
                if *op_index >= boundary {
                    continue;
                }
                let gids: BTreeSet<usize> = tokens
                    .iter()
                    .filter_map(|t| event_to_group.get(t).copied())
                    .collect();
                if gids.len() >= 2 {
                    cross_group_early = true;
                    break;
                }
            }
            independent_partials = !cross_group_early;
            pre_final_components = if independent_partials {
                groups.len()
            } else {
                1
            };
        }
    }
    let schedule_class = if independent_partials {
        "independent_carry"
    } else if diagonal_major && !row_major {
        "comba"
    } else if row_major && !diagonal_major {
        "schoolbook"
    } else if diagonal_major && row_major {
        "comba"
    } else {
        "interleaved"
    };
    obj(vec![
        ("class", J::str(schedule_class)),
        (
            "features",
            obj(vec![
                ("row_major", J::Bool(row_major)),
                ("diagonal_major", J::Bool(diagonal_major)),
                ("independent_partials", J::Bool(independent_partials)),
                (
                    "pre_final_merge_components",
                    J::Int(pre_final_components as i64),
                ),
                (
                    "schedule_groups",
                    J::Int(groups.map(|g| g.len()).unwrap_or(0) as i64),
                ),
                ("product_order_length", J::Int(coords.len() as i64)),
            ]),
        ),
        (
            "product_order",
            J::Arr(
                coords
                    .iter()
                    .map(|(i, j)| J::Arr(vec![J::Int(*i as i64), J::Int(*j as i64)]))
                    .collect(),
            ),
        ),
    ])
}

fn canonical_signature(
    kind: &str,
    sizes: &[usize],
    canonical_terms: &[J],
    addend_indices: &BTreeMap<String, Vec<usize>>,
) -> J {
    let mut addends: Vec<(usize, Vec<usize>)> = addend_indices
        .values()
        .map(|idx| (idx.len(), idx.clone()))
        .collect();
    addends.sort();
    let mut sorted_sizes = sizes.to_vec();
    sorted_sizes.sort();
    obj(vec![
        ("schema", J::str(SCHEMA)),
        ("kind", J::str(kind)),
        (
            "sizes",
            J::Arr(sorted_sizes.into_iter().map(|s| J::Int(s as i64)).collect()),
        ),
        ("terms", J::Arr(canonical_terms.to_vec())),
        (
            "addends",
            J::Arr(
                addends
                    .into_iter()
                    .map(|(limbs, indices)| {
                        obj(vec![
                            ("limbs", J::Int(limbs as i64)),
                            (
                                "indices",
                                J::Arr(indices.into_iter().map(|i| J::Int(i as i64)).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

pub fn recognize_program(program: &DecodedProgram) -> J {
    match recognize_program_inner(program) {
        Ok(mut result) => {
            result.insert("status", J::str("recognized"));
            result
        }
        Err(exc) => obj(vec![
            ("status", J::str("refused")),
            ("refusal", exc.as_json()),
            ("arch", J::str(&program.arch)),
            ("instructions_decoded", J::Int(program.instructions as i64)),
        ]),
    }
}

fn recognize_program_inner(program: &DecodedProgram) -> R<J> {
    let probe = Pass::new(program, Box::new(|_, _| 0u64)).run()?;
    if probe.events.is_empty() {
        return Err(ref_js(
            "NoLatticeProduct",
            obj(vec![(
                "non_lattice_multiplies",
                J::Int(probe.non_lattice_multiplies.len() as i64),
            )]),
        ));
    }
    for ev in &probe.events {
        if !(ev.has_lo && ev.has_hi) {
            return Err(ref_js(
                "PartialProductWord",
                obj(vec![
                    ("event", J::Int(ev.event_id as i64)),
                    ("has_lo", J::Bool(ev.has_lo)),
                    ("has_hi", J::Bool(ev.has_hi)),
                ]),
            ));
        }
    }
    let mut factor_set: BTreeSet<String> = BTreeSet::new();
    for ev in &probe.events {
        factor_set.insert(ev.factors.0 .0.clone());
        factor_set.insert(ev.factors.1 .0.clone());
    }
    if factor_set.len() > 2 {
        return Err(ref_js(
            "MixedFamilies",
            obj(vec![("factor_families", J::Int(factor_set.len() as i64))]),
        ));
    }
    let factor_families: Vec<String> = factor_set.iter().cloned().collect();
    let loaded_keys: BTreeSet<String> = probe.families_loaded.keys().cloned().collect();
    let stored_keys: BTreeSet<String> = probe.families_stored.keys().cloned().collect();
    let input_families: BTreeSet<String> = loaded_keys.difference(&stored_keys).cloned().collect();
    let deleted_output: BTreeSet<String> =
        loaded_keys.intersection(&stored_keys).cloned().collect();
    if !deleted_output.is_empty() {
        return Err(ref_js(
            "InPlaceOrMixedPointer",
            obj(vec![(
                "overlap_families",
                J::Int(deleted_output.len() as i64),
            )]),
        ));
    }
    if factor_families.iter().any(|f| !input_families.contains(f)) {
        return Err(ref_js(
            "FactorNotLoadedFromInput",
            obj(vec![("count", J::Int(factor_families.len() as i64))]),
        ));
    }
    let mut factor_indices: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for fam in &factor_families {
        let loaded = probe.families_loaded.get(fam).cloned().unwrap_or_default();
        let idxs: Vec<usize> = loaded.iter().copied().collect();
        if contiguous(&loaded).is_none() {
            return Err(ref_js(
                "NonContiguousFamilyIndices",
                obj(vec![
                    ("role", J::str("factor")),
                    (
                        "loaded",
                        J::Arr(idxs.into_iter().map(|i| J::Int(i as i64)).collect()),
                    ),
                ]),
            ));
        }
        factor_indices.insert(fam.clone(), idxs);
    }
    let addend_families: Vec<String> = input_families
        .iter()
        .filter(|f| !factor_set.contains(*f))
        .cloned()
        .collect();
    let mut addend_indices: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for fam in &addend_families {
        let loaded = probe.families_loaded.get(fam).cloned().unwrap_or_default();
        let idxs: Vec<usize> = loaded.iter().copied().collect();
        if contiguous(&loaded).is_none() {
            return Err(ref_js(
                "NonContiguousFamilyIndices",
                obj(vec![
                    ("role", J::str("addend")),
                    (
                        "loaded",
                        J::Arr(idxs.into_iter().map(|i| J::Int(i as i64)).collect()),
                    ),
                ]),
            ));
        }
        if !idxs
            .iter()
            .any(|i| probe.limb_add_use.contains(&(fam.clone(), *i)))
        {
            return Err(ref_js(
                "UnusedInputFamily",
                obj(vec![
                    ("role", J::str("addend")),
                    (
                        "loaded",
                        J::Arr(idxs.into_iter().map(|i| J::Int(i as i64)).collect()),
                    ),
                ]),
            ));
        }
        addend_indices.insert(fam.clone(), idxs);
    }
    let (kind, sizes, canonical_terms, square_representation): (
        String,
        Vec<usize>,
        Vec<J>,
        Option<J>,
    );
    if factor_families.len() == 1 {
        let fam = &factor_families[0];
        let n = factor_indices[fam].len();
        if n < 1 {
            return Err(ref_js(
                "NoLatticeProduct",
                obj(vec![("reason", J::str("empty_family"))]),
            ));
        }
        let mut counts: BTreeMap<(usize, usize), i64> = BTreeMap::new();
        for ev in &probe.events {
            let (f1, i1) = &ev.factors.0;
            let (f2, i2) = &ev.factors.1;
            if f1 != fam || f2 != fam {
                return Err(ref_js(
                    "MixedFamilies",
                    obj(vec![("event", J::Int(ev.event_id as i64))]),
                ));
            }
            if *i1 >= n || *i2 >= n {
                return Err(ref_js(
                    "UnexpectedTerm",
                    obj(vec![("event", J::Int(ev.event_id as i64))]),
                ));
            }
            let key = if i1 <= i2 { (*i1, *i2) } else { (*i2, *i1) };
            *counts.entry(key).or_insert(0) += 1;
        }
        let mut missing = 0usize;
        for i in 0..n {
            for j in i..n {
                if !counts.contains_key(&(i, j)) {
                    missing += 1;
                }
            }
        }
        if missing > 0 {
            return Err(ref_js(
                "IncompleteLattice",
                obj(vec![
                    ("kind", J::str("square")),
                    ("missing_count", J::Int(missing as i64)),
                ]),
            ));
        }
        let mut cross_multiplicity: Vec<i64> = Vec::new();
        for ((i, j), c) in &counts {
            if i == j {
                if *c != 1 {
                    return Err(ref_js(
                        "SquareDiagonalMultiplicity",
                        obj(vec![
                            ("pair", J::Arr(vec![J::Int(*i as i64), J::Int(*j as i64)])),
                            ("count", J::Int(*c)),
                        ]),
                    ));
                }
            } else {
                if *c != 1 && *c != 2 {
                    return Err(ref_js(
                        "SquareCrossMultiplicity",
                        obj(vec![
                            ("pair", J::Arr(vec![J::Int(*i as i64), J::Int(*j as i64)])),
                            ("count", J::Int(*c)),
                        ]),
                    ));
                }
                cross_multiplicity.push(*c);
            }
        }
        let unique_cross: BTreeSet<i64> = cross_multiplicity.iter().copied().collect();
        if cross_multiplicity.len() > 1 && unique_cross.len() > 1 {
            return Err(ref_js(
                "SquareCrossMultiplicity",
                obj(vec![
                    ("reason", J::str("mixed_count")),
                    (
                        "counts",
                        J::Arr(unique_cross.into_iter().map(J::Int).collect()),
                    ),
                ]),
            ));
        }
        let cross_source = if !cross_multiplicity.is_empty() && unique_cross == BTreeSet::from([1])
        {
            "single_product_doubled"
        } else if !cross_multiplicity.is_empty() && unique_cross == BTreeSet::from([2]) {
            "two_ordered_products"
        } else {
            "none"
        };
        kind = "square".to_string();
        sizes = vec![n];
        let mut terms: Vec<(i64, Vec<usize>, String, J)> = Vec::new();
        for i in 0..n {
            terms.push((
                2 * i as i64,
                vec![i, i],
                "diagonal".to_string(),
                obj(vec![
                    ("exponent", J::Int(2 * i as i64)),
                    ("factors", J::Arr(vec![J::Int(i as i64), J::Int(i as i64)])),
                    ("weight", J::Int(1)),
                    ("kind", J::str("diagonal")),
                ]),
            ));
        }
        for i in 0..n {
            for j in (i + 1)..n {
                terms.push((
                    (i + j) as i64,
                    vec![i, j],
                    "cross".to_string(),
                    obj(vec![
                        ("exponent", J::Int((i + j) as i64)),
                        ("factors", J::Arr(vec![J::Int(i as i64), J::Int(j as i64)])),
                        ("weight", J::Int(2)),
                        ("kind", J::str("cross")),
                    ]),
                ));
            }
        }
        terms.sort_by(|a, b| (a.0, &a.1, &a.2).cmp(&(b.0, &b.1, &b.2)));
        canonical_terms = terms.into_iter().map(|(_, _, _, j)| j).collect();
        square_representation = Some(obj(vec![
            (
                "diagonal_terms",
                J::Arr(
                    (0..n)
                        .map(|i| {
                            obj(vec![
                                ("exponent", J::Int(2 * i as i64)),
                                ("factors", J::Arr(vec![J::Int(i as i64), J::Int(i as i64)])),
                                ("weight", J::Int(1)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "doubled_cross_terms",
                J::Arr(
                    (0..n)
                        .flat_map(|i| ((i + 1)..n).map(move |j| (i, j)))
                        .map(|(i, j)| {
                            obj(vec![
                                ("exponent", J::Int((i + j) as i64)),
                                ("factors", J::Arr(vec![J::Int(i as i64), J::Int(j as i64)])),
                                ("weight", J::Int(2)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("cross_source", J::str(cross_source)),
            (
                "event_pair_counts",
                J::Obj(
                    counts
                        .iter()
                        .map(|((i, j), c)| (format!("{i},{j}"), J::Int(*c)))
                        .collect(),
                ),
            ),
        ]));
    } else {
        let fa = &factor_families[0];
        let fb = &factor_families[1];
        let n_a = factor_indices[fa].len();
        let n_b = factor_indices[fb].len();
        let mut seen: BTreeMap<(usize, usize), i64> = BTreeMap::new();
        for ev in &probe.events {
            let (f1, i1) = &ev.factors.0;
            let (f2, i2) = &ev.factors.1;
            let same = (f1 == fa && f2 == fb) || (f1 == fb && f2 == fa);
            if !same {
                return Err(ref_js(
                    "MixedFamilies",
                    obj(vec![("event", J::Int(ev.event_id as i64))]),
                ));
            }
            let key = if f1 == fa { (*i1, *i2) } else { (*i2, *i1) };
            if key.0 >= n_a || key.1 >= n_b {
                return Err(ref_js(
                    "UnexpectedTerm",
                    obj(vec![("event", J::Int(ev.event_id as i64))]),
                ));
            }
            *seen.entry(key).or_insert(0) += 1;
        }
        let duplicates: Vec<((usize, usize), i64)> = seen
            .iter()
            .filter(|(_, c)| **c > 1)
            .map(|(k, c)| (*k, *c))
            .collect();
        if let Some(((i, j), c)) = duplicates.first().copied() {
            return Err(ref_js(
                "DuplicateTerm",
                obj(vec![
                    ("duplicate_count", J::Int(duplicates.len() as i64)),
                    (
                        "first",
                        obj(vec![
                            ("pair", J::Arr(vec![J::Int(i as i64), J::Int(j as i64)])),
                            ("count", J::Int(c)),
                        ]),
                    ),
                ]),
            ));
        }
        let mut missing = 0usize;
        for i in 0..n_a {
            for j in 0..n_b {
                if !seen.contains_key(&(i, j)) {
                    missing += 1;
                }
            }
        }
        if missing > 0 {
            return Err(ref_js(
                "IncompleteLattice",
                obj(vec![
                    ("kind", J::str("rectangular")),
                    ("missing_count", J::Int(missing as i64)),
                ]),
            ));
        }
        kind = "rectangular".to_string();
        let (sizes_v, mut terms_pairs): (Vec<usize>, Vec<Vec<usize>>) = if n_a <= n_b {
            (
                vec![n_a, n_b],
                (0..n_a)
                    .flat_map(|i| (0..n_b).map(move |j| vec![i, j]))
                    .collect(),
            )
        } else {
            (
                vec![n_b, n_a],
                (0..n_a)
                    .flat_map(|i| (0..n_b).map(move |j| vec![j, i]))
                    .collect(),
            )
        };
        sizes = sizes_v;
        terms_pairs.sort_by_key(|p| (p[0] + p[1], p[0], p[1]));
        canonical_terms = terms_pairs
            .iter()
            .map(|p| {
                obj(vec![
                    ("exponent", J::Int((p[0] + p[1]) as i64)),
                    (
                        "factors",
                        J::Arr(vec![J::Int(p[0] as i64), J::Int(p[1] as i64)]),
                    ),
                    ("weight", J::Int(1)),
                    ("kind", J::str("product")),
                ])
            })
            .collect();
        square_representation = None;
    }
    let pure_conflicts: Vec<J> = probe
        .position_conflicts
        .iter()
        .filter(|c| c.get("pure_phase").and_then(J::as_bool) == Some(true))
        .cloned()
        .collect();
    if let Some(first) = pure_conflicts.first() {
        return Err(ref_js("PositionConflict", first.clone()));
    }
    let width: usize = sizes.iter().sum();
    let missing_positions: Vec<i64> = (0..width as i64)
        .filter(|p| !probe.pure_sinks.contains_key(p))
        .collect();
    if !missing_positions.is_empty() {
        return Err(ref_js(
            "MissingProductAccumulator",
            obj(vec![(
                "missing_positions",
                J::Arr(missing_positions.into_iter().map(J::Int).collect()),
            )]),
        ));
    }
    let schedules = schedule_features(&probe.events, &factor_families, &kind, &probe);
    let signature_payload = canonical_signature(&kind, &sizes, &canonical_terms, &addend_indices);
    let signature_sha = sha256::hex(signature_payload.dumps_canonical(true).as_bytes());
    let trials = 16usize;
    let seed = 0x742u64;
    let mut vec_sizes: BTreeMap<String, usize> = BTreeMap::new();
    for fam in &factor_families {
        vec_sizes.insert(fam.clone(), factor_indices[fam].len());
    }
    for fam in &addend_families {
        vec_sizes.insert(fam.clone(), addend_indices[fam].len());
    }
    let mut vectors_by_family: BTreeMap<String, Vec<Vec<u64>>> = BTreeMap::new();
    for (fam_idx, (fam, n)) in vec_sizes.iter().enumerate() {
        vectors_by_family.insert(
            fam.clone(),
            deterministic_vectors(
                *n,
                trials,
                seed.wrapping_add(1009u64.wrapping_mul(fam_idx as u64)),
            ),
        );
    }
    let mut passed = 0i64;
    let mut failed = 0i64;
    let mut first_failure: Option<J> = None;
    let mut output_checked = false;
    let mut output_words_checked = 0usize;
    let sink_positions: Vec<i64> = probe.pure_sinks.keys().copied().collect();
    let vector_families: Vec<String> = vec_sizes.keys().cloned().collect();
    for trial in 0..trials {
        let vectors_ref = &vectors_by_family;
        let provider = move |fam: &str, idx: usize| -> u64 {
            vectors_ref
                .get(fam)
                .and_then(|vecs| vecs.get(trial))
                .and_then(|vec| vec.get(idx))
                .copied()
                .unwrap_or(0)
        };
        let trial_pass = Pass::new(program, Box::new(provider)).run()?;
        let mut fam_values: BTreeMap<String, BigInt> = BTreeMap::new();
        for fam in &vector_families {
            let mut val = BigInt::zero();
            for (idx, limb) in vectors_by_family[fam][trial].iter().enumerate() {
                val = val.add(&BigInt::from_u128(*limb as u128).shl(64 * idx as u64));
            }
            fam_values.insert(fam.clone(), val);
        }
        let expected_product = if kind == "rectangular" {
            fam_values[&factor_families[0]].mul(&fam_values[&factor_families[1]])
        } else {
            let fam = &factor_families[0];
            fam_values[fam].mul(&fam_values[fam])
        };
        let mut expected_addend = BigInt::zero();
        for fam in &addend_families {
            expected_addend = expected_addend.add(&fam_values[fam]);
        }
        let expected_total = expected_product.add(&expected_addend);
        let mut sink_sum = BigInt::zero();
        for (pos, sym) in &trial_pass.pure_sinks {
            if *pos >= 0 {
                sink_sum = sink_sum.add(
                    &BigInt::from_u128(trial_pass.concrete_values[&sym.node] as u128)
                        .shl(64 * (*pos as u64)),
                );
            }
        }
        let mut ok = sink_sum == expected_total;
        let mut trial_output_checked = false;
        let mut trial_output_words = 0usize;
        if ok {
            for store in &trial_pass.stores {
                if store.sym.pure && !store.sym.tokens.is_empty() {
                    trial_output_checked = true;
                    trial_output_words += 1;
                    let shifted = expected_total.shr_floor(64 * store.index as u64);
                    let want = shifted
                        .floor_mod(&BigInt::one().shl(64))
                        .to_u64()
                        .unwrap_or(0);
                    let got = trial_pass.concrete_values[&store.node] & MASK64;
                    if got != want {
                        ok = false;
                        first_failure = Some(obj(vec![
                            ("trial", J::Int(trial as i64)),
                            ("store_index", J::Int(store.index as i64)),
                            ("got", J::Int(got as i64)),
                            ("want", J::Int(want as i64)),
                        ]));
                        break;
                    }
                }
            }
        }
        if ok {
            passed += 1;
            if trial_output_checked {
                output_checked = true;
                output_words_checked = output_words_checked.max(trial_output_words);
            }
        } else {
            failed += 1;
            if first_failure.is_none() {
                first_failure = Some(obj(vec![
                    ("trial", J::Int(trial as i64)),
                    ("kind", J::str("sink_or_output_mismatch")),
                ]));
            }
        }
    }
    if failed > 0 {
        return Err(ref_js(
            "NumericEquivalenceFailed",
            first_failure.unwrap_or(J::Null),
        ));
    }
    let output_family_indices: BTreeMap<String, Vec<usize>> = probe
        .families_stored
        .iter()
        .map(|(fam, idxs)| (fam.clone(), idxs.iter().copied().collect()))
        .collect();
    let mut notes = Vec::new();
    if !output_checked {
        notes.push("stores are outside the pure product phase (e.g. later reduction); numeric equivalence verified on the structurally isolated pure sinks".to_string());
    }
    let mut exponent_counts: BTreeMap<i64, i64> = BTreeMap::new();
    for term in &canonical_terms {
        if let Some(exp) = term.get("exponent").and_then(J::as_i64) {
            *exponent_counts.entry(exp).or_insert(0) += 1;
        }
    }
    let addends_json = addend_families
        .iter()
        .map(|fam| {
            let idxs = &addend_indices[fam];
            obj(vec![
                ("limbs", J::Int(idxs.len() as i64)),
                (
                    "indices",
                    J::Arr(idxs.iter().map(|i| J::Int(*i as i64)).collect()),
                ),
            ])
        })
        .collect();
    let mut loaded_counts: Vec<usize> = probe.families_loaded.values().map(|v| v.len()).collect();
    loaded_counts.sort();
    let weight_sum: i64 = canonical_terms
        .iter()
        .map(|t| t.get("weight").and_then(J::as_i64).unwrap_or(0))
        .sum();
    Ok(obj(vec![
        ("arch", J::str(&program.arch)),
        ("instructions_decoded", J::Int(program.instructions as i64)),
        ("ops_decoded", J::Int(program.ops.len() as i64)),
        (
            "lattice",
            obj(vec![
                ("kind", J::str(&kind)),
                (
                    "sizes",
                    J::Arr(sizes.iter().map(|s| J::Int(*s as i64)).collect()),
                ),
                ("term_count", J::Int(canonical_terms.len() as i64)),
                ("product_event_count", J::Int(probe.events.len() as i64)),
                ("weighted_term_count", J::Int(weight_sum)),
                ("canonical_terms", J::Arr(canonical_terms)),
                (
                    "exponents",
                    J::IntKeyObj(
                        exponent_counts
                            .into_iter()
                            .map(|(k, v)| (k, J::Int(v)))
                            .collect(),
                    ),
                ),
                (
                    "square_representation",
                    square_representation.unwrap_or(J::Null),
                ),
                ("addends", J::Arr(addends_json)),
            ]),
        ),
        ("schedule", schedules),
        (
            "structure_signature",
            obj(vec![
                ("sha256", J::str(signature_sha)),
                ("payload", signature_payload),
            ]),
        ),
        (
            "equivalence",
            obj(vec![
                (
                    "exact_numeric",
                    obj(vec![
                        ("vectors", J::Int(trials as i64)),
                        ("passed", J::Int(passed)),
                        ("failed", J::Int(failed)),
                        ("seed", J::Int(seed as i64)),
                        (
                            "method",
                            J::str("deterministic splitmix64 limbs; exact Python integers"),
                        ),
                    ]),
                ),
                (
                    "structural",
                    obj(vec![
                        ("lattice_complete", J::Bool(true)),
                        (
                            "positions_consistent",
                            J::Bool(probe.position_conflicts.is_empty()),
                        ),
                        (
                            "pure_sink_positions",
                            J::Arr(sink_positions.into_iter().map(J::Int).collect()),
                        ),
                        ("output_checked", J::Bool(output_checked)),
                        ("output_words_checked", J::Int(output_words_checked as i64)),
                    ]),
                ),
                (
                    "output_stores",
                    obj(vec![
                        ("families", J::Int(output_family_indices.len() as i64)),
                        (
                            "words",
                            J::Int(
                                output_family_indices
                                    .values()
                                    .map(|v| v.len())
                                    .sum::<usize>() as i64,
                            ),
                        ),
                    ]),
                ),
            ]),
        ),
        (
            "evidence",
            obj(vec![
                ("product_events", J::Int(probe.events.len() as i64)),
                (
                    "non_lattice_multiplies",
                    J::Int(probe.non_lattice_multiplies.len() as i64),
                ),
                (
                    "loaded_family_limb_counts",
                    J::Arr(
                        loaded_counts
                            .into_iter()
                            .map(|n| J::Int(n as i64))
                            .collect(),
                    ),
                ),
                ("addend_family_count", J::Int(addend_families.len() as i64)),
                (
                    "position_conflicts",
                    J::Int(probe.position_conflicts.len() as i64),
                ),
                ("notes", J::Arr(notes.into_iter().map(J::Str).collect())),
            ]),
        ),
    ]))
}

// ---------- Karatsuba ----------

pub fn certify_karatsuba(width_bits: i64, n: i64, split: i64, trials: usize, seed: u64) -> R<J> {
    if width_bits <= 0 || width_bits > 64 {
        return Err(ref_js(
            "InvalidWidth",
            obj(vec![("width_bits", J::Int(width_bits))]),
        ));
    }
    if n < 2 {
        return Err(ref_js("InvalidLimbCount", obj(vec![("n", J::Int(n))])));
    }
    if split <= 0 || split >= n {
        return Err(ref_js(
            "InvalidSplit",
            obj(vec![("n", J::Int(n)), ("split", J::Int(split))]),
        ));
    }
    let width = width_bits as u64;
    let mask = if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    let split_u = split as usize;
    let n_u = n as usize;
    let high = n_u - split_u;
    let vectors_lo = deterministic_vectors(split_u, trials, seed);
    let vectors_hi = deterministic_vectors(high, trials, seed.wrapping_add(1));
    let to_int = |vec: &[u64]| -> BigInt {
        let mut v = BigInt::zero();
        for (i, limb) in vec.iter().enumerate() {
            let lim = (*limb & mask) as u128;
            v = v.add(&BigInt::from_u128(lim).shl((width_bits as u64) * i as u64));
        }
        v
    };
    let mut passed = 0i64;
    let mut failures: Vec<J> = Vec::new();
    for t in 0..trials {
        let a0 = to_int(&vectors_lo[t]);
        let a1 = to_int(&vectors_hi[t]);
        let b0 = to_int(&vectors_lo[(t + 3) % trials]);
        let b1 = to_int(&vectors_hi[(t + 5) % trials]);
        let a = a0.add(&a1.shl((width_bits as u64) * split as u64));
        let b = b0.add(&b1.shl((width_bits as u64) * split as u64));
        let z0 = a0.mul(&b0);
        let z2 = a1.mul(&b1);
        let sum_prod = a0.add(&a1).mul(&b0.add(&b1));
        let z1 = sum_prod.sub(&z0).sub(&z2);
        let cross = a0.mul(&b1).add(&a1.mul(&b0));
        let recomposed = z0
            .add(&z1.shl((width_bits as u64) * split as u64))
            .add(&z2.shl(2 * (width_bits as u64) * split as u64));
        let exact = a.mul(&b);
        let ok = z1 == cross
            && sum_prod == z0.add(&z2).add(&z1)
            && recomposed == exact
            && z0 == a0.mul(&b0)
            && z2 == a1.mul(&b1);
        if ok {
            passed += 1;
        } else {
            failures.push(obj(vec![("trial", J::Int(t as i64))]));
        }
    }
    if let Some(first) = failures.first() {
        return Err(ref_js("KaratsubaCertificationFailed", first.clone()));
    }
    Ok(obj(vec![
        ("width_bits", J::Int(width_bits)),
        ("n", J::Int(n)),
        ("split", J::Int(split)),
        ("low_limbs", J::Int(split)),
        ("high_limbs", J::Int(high as i64)),
        ("vectors", J::Int(trials as i64)),
        ("passed", J::Int(passed)),
        ("failed", J::Int(0)),
        (
            "identities",
            obj(vec![
                ("decomposition", J::str("A = A0 + B^split * A1")),
                (
                    "cross_product",
                    J::str("z1 = (A0+A1)(B0+B1) - z0 - z2 = A0*B1 + A1*B0"),
                ),
                (
                    "recomposition",
                    J::str("Z = z0 + B^split * z1 + B^(2*split) * z2"),
                ),
            ]),
        ),
        ("certified", J::Bool(true)),
    ]))
}

fn karatsuba_report() -> J {
    let mut cases = Vec::new();
    for (width, n, split) in [(64, 2, 1), (64, 3, 1), (64, 4, 2), (64, 6, 3), (32, 4, 2)] {
        cases.push(certify_karatsuba(width, n, split, 16, 0x742).unwrap());
    }
    let mut refusals = Vec::new();
    for (width, n, split) in [(0, 2, 1), (65, 2, 1), (64, 1, 1), (64, 2, 0), (64, 2, 2)] {
        match certify_karatsuba(width, n, split, 16, 0x742) {
            Ok(_) => refusals.push(obj(vec![
                ("width_bits", J::Int(width)),
                ("n", J::Int(n)),
                ("split", J::Int(split)),
                ("status", J::str("unexpected_accept")),
            ])),
            Err(exc) => refusals.push(obj(vec![
                ("width_bits", J::Int(width)),
                ("n", J::Int(n)),
                ("split", J::Int(split)),
                ("status", J::str("refused")),
                ("refusal", exc.as_json()),
            ])),
        }
    }
    obj(vec![
        ("cases", J::Arr(cases)),
        ("refusals", J::Arr(refusals)),
        ("status", J::str("certified")),
    ])
}

// ---------- Fixtures / report / CLI ----------

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            walk_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn fixture_paths(root: &Path, fixture_root: &Path) -> Vec<PathBuf> {
    let base = if fixture_root.is_absolute() {
        fixture_root.to_path_buf()
    } else {
        root.join(fixture_root)
    };
    let mut paths: Vec<PathBuf> = Vec::new();
    if base.exists() {
        let mut all = Vec::new();
        walk_files(&base, &mut all);
        for p in all {
            if p.extension().and_then(|e| e.to_str()) == Some("S") {
                paths.push(p);
            }
        }
    }
    let mont = root.join("research/dev-corpus/mont");
    if mont.exists() {
        let mut all = Vec::new();
        walk_files(&mont, &mut all);
        for p in all {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let is_madd = name.starts_with("bignum_madd_dev_n") && name.ends_with(".S");
                let is_mont = name.starts_with("bignum_montmul_dev_n") && name.ends_with(".S");
                if is_madd || is_mont {
                    paths.push(p);
                }
            }
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

pub fn recognize_file(path: &Path) -> J {
    let mut entry = obj(vec![("path", J::Null)]);
    if guard_path(path).is_err() {
        let exc = guard_path(path).err().unwrap();
        entry.insert("status", J::str("refused"));
        entry.insert("refusal", exc.as_json());
        entry.insert("sha256", J::Null);
        return entry;
    }
    let data = fs::read(path).unwrap_or_default();
    entry.insert("sha256", J::str(sha256::hex(&data)));
    match decode_file(path) {
        Err(exc) => {
            let text = String::from_utf8_lossy(&data);
            entry.insert("status", J::str("refused"));
            entry.insert("refusal", exc.as_json());
            entry.insert("arch", J::str(detect_arch(&text)));
            entry.insert("instructions_decoded", J::Null);
            entry
        }
        Ok(program) => {
            let result = recognize_program(&program);
            if let J::Obj(members) = result {
                for (key, value) in members {
                    entry.insert(&key, value);
                }
            }
            entry.insert("arch", J::str(&program.arch));
            entry.insert("instructions_decoded", J::Int(program.instructions as i64));
            entry
        }
    }
}

fn build_report(root: &Path, fixture_root: &Path) -> J {
    let paths = fixture_paths(root, fixture_root);
    let mut records: Vec<J> = Vec::new();
    for path in &paths {
        let rel = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| path_posix(path));
        let mut record = recognize_file(path);
        record.insert("path", J::str(&rel));
        records.push(record);
    }
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rec in &records {
        if rec.get("status").and_then(J::as_str) == Some("recognized") {
            if let Some(sha) = rec
                .get("structure_signature")
                .and_then(|s| s.get("sha256"))
                .and_then(J::as_str)
            {
                groups.entry(sha.to_string()).or_default().push(
                    rec.get("path")
                        .and_then(J::as_str)
                        .unwrap_or("")
                        .to_string(),
                );
            }
        }
    }
    let equivalent_groups: Vec<J> = groups
        .iter()
        .map(|(sha, fixtures)| {
            let mut fixtures = fixtures.clone();
            fixtures.sort();
            obj(vec![
                ("signature_sha256", J::str(sha)),
                (
                    "fixtures",
                    J::Arr(fixtures.iter().cloned().map(J::Str).collect()),
                ),
            ])
        })
        .collect();
    let count_map = |keys: Vec<String>| -> J {
        let mut counts: BTreeMap<String, i64> = BTreeMap::new();
        for key in keys {
            *counts.entry(key).or_insert(0) += 1;
        }
        J::Obj(counts.into_iter().map(|(k, v)| (k, J::Int(v))).collect())
    };
    let recognized: Vec<&J> = records
        .iter()
        .filter(|r| r.get("status").and_then(J::as_str) == Some("recognized"))
        .collect();
    let refused: Vec<&J> = records
        .iter()
        .filter(|r| r.get("status").and_then(J::as_str) == Some("refused"))
        .collect();
    let schedules = count_map(
        recognized
            .iter()
            .map(|r| {
                r.get("schedule")
                    .and_then(|s| s.get("class"))
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string()
            })
            .collect(),
    );
    let architectures = count_map(
        recognized
            .iter()
            .map(|r| r.get("arch").and_then(J::as_str).unwrap_or("").to_string())
            .collect(),
    );
    let lattice_kinds = count_map(
        recognized
            .iter()
            .map(|r| {
                r.get("lattice")
                    .and_then(|l| l.get("kind"))
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string()
            })
            .collect(),
    );
    let refusal_codes = count_map(
        refused
            .iter()
            .map(|r| {
                r.get("refusal")
                    .and_then(|f| f.get("code"))
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string()
            })
            .collect(),
    );
    let summary = obj(vec![
        ("fixtures_total", J::Int(records.len() as i64)),
        ("recognized", J::Int(recognized.len() as i64)),
        ("refused", J::Int(refused.len() as i64)),
        ("schedules", schedules),
        ("architectures", architectures),
        ("lattice_kinds", lattice_kinds),
        ("refusal_codes", refusal_codes),
        ("equivalent_groups", J::Int(equivalent_groups.len() as i64)),
    ]);
    obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(TASK)),
        ("receipt", J::str(RECEIPT_ID)),
        ("fixture_root", J::str(path_posix(fixture_root))),
        ("fixtures", J::Arr(records)),
        ("equivalent_groups", J::Arr(equivalent_groups)),
        ("karatsuba", karatsuba_report()),
        ("summary", summary),
    ])
}

fn report_bytes(report: &J) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut fixture_root = PathBuf::from(DEFAULT_FIXTURE_ROOT);
    let mut write_results: Option<String> = None;
    let mut check = false;
    let mut command: Option<String> = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                root = PathBuf::from(&argv[i]);
            }
            "--fixture-root" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                fixture_root = PathBuf::from(&argv[i]);
            }
            "--write-results" => {
                if i + 1 < argv.len() && !argv[i + 1].starts_with('-') {
                    i += 1;
                    write_results = Some(argv[i].clone());
                } else {
                    write_results = Some(DEFAULT_RESULTS.to_string());
                }
            }
            "--check" => check = true,
            other if other.starts_with('-') => {
                eprintln!("product_lattice: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                if command.is_none() && other == "recognize" {
                    command = Some(other.to_string());
                } else {
                    positionals.push(other.to_string());
                }
            }
        }
        i += 1;
    }
    let root = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    if command.as_deref() == Some("recognize") {
        let Some(path) = positionals.first() else {
            return 2;
        };
        let result = recognize_file(Path::new(path));
        println!("{}", result.dumps_pretty(2, true, true));
        return if result.get("status").and_then(J::as_str) == Some("recognized") {
            0
        } else {
            1
        };
    }
    let report = build_report(&root, &fixture_root);
    if check {
        let target = root.join(DEFAULT_RESULTS);
        if !target.is_file() {
            eprintln!("product_lattice: missing {DEFAULT_RESULTS}");
            return 2;
        }
        let committed = fs::read(&target).unwrap_or_default();
        let generated = report_bytes(&report);
        if committed != generated.as_bytes() {
            eprintln!("product_lattice: STALE (regenerate with --write-results)");
            return 1;
        }
        let s = report.get("summary").unwrap();
        println!(
            "product_lattice: OK (fixtures={} recognized={} refused={} schedules={} architectures={} kinds={})",
            s.get("fixtures_total").and_then(J::as_i64).unwrap(),
            s.get("recognized").and_then(J::as_i64).unwrap(),
            s.get("refused").and_then(J::as_i64).unwrap(),
            s.get("schedules").unwrap().py_repr(),
            s.get("architectures").unwrap().py_repr(),
            s.get("lattice_kinds").unwrap().py_repr(),
        );
        return 0;
    }
    if let Some(write_arg) = write_results {
        let target = root.join(&write_arg);
        let _ = py_json::write_text(&target, &report_bytes(&report));
        println!("product_lattice: wrote {write_arg}");
        return 0;
    }
    println!("{}", report.dumps_pretty(2, true, true));
    0
}
