//! Shared helpers for the native dev-corpus generators (T11.131.6d).
//! **Not on the verdict path.**
//!
//! Provides exact big-integer arithmetic on [`ExactInt`], ARM disassembly
//! parsing and execution simulation, x86 disassembly/layout helpers and the
//! bounded subprocess plumbing used by the six `dev_corpus_*` ports. No Python
//! is executed.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::arith_derive::exact_int::ExactInt;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions, SubprocessOutput};

pub type Ins = (String, String, String);

pub const MASK64: u64 = u64::MAX;

pub fn emit(ins: &mut Vec<Ins>, mnemonic: &str, operands: &str, note: &str) {
    ins.push((mnemonic.to_string(), operands.to_string(), note.to_string()));
}

pub fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn histogram<I>(items: I) -> BTreeMap<String, i64>
where
    I: IntoIterator<Item = String>,
{
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for item in items {
        *counts.entry(item).or_insert(0) += 1;
    }
    counts
}

pub fn histogram_ins<'a, I>(items: I) -> BTreeMap<String, i64>
where
    I: IntoIterator<Item = &'a Ins>,
{
    histogram(items.into_iter().map(|(m, _, _)| m.clone()))
}

pub fn json_histogram(map: &BTreeMap<String, i64>) -> crate::tools::py_json::J {
    crate::tools::py_json::J::obj(
        map.iter()
            .map(|(k, v)| (k.clone(), crate::tools::py_json::J::int(*v))),
    )
}

// ---------------------------------------------------------------------------
// Exact big-integer helpers (backed by `ExactInt`)
// ---------------------------------------------------------------------------

pub fn big_from_u64(value: u64) -> ExactInt {
    ExactInt::from_u128(value as u128)
}

pub fn big_from_usize(value: usize) -> ExactInt {
    big_from_u64(value as u64)
}

pub fn big_pow2(bits: u64) -> ExactInt {
    if bits == 0 {
        ExactInt::one()
    } else {
        ExactInt::one().shl(bits)
    }
}

pub fn big_from_decimal(text: &str) -> Option<ExactInt> {
    ExactInt::from_decimal(text)
}

pub fn big_hex_digits(value: &ExactInt) -> String {
    if value.is_zero() {
        return "0".to_string();
    }
    let mut n = value.abs();
    let sixteen = ExactInt::from_u128(16);
    let mut digits: Vec<u8> = Vec::new();
    while !n.is_zero() {
        let (q, r) = n.div_rem_floor(&sixteen);
        let d = r.to_u64().expect("hex digit fits") as u8;
        let ch = if d < 10 { b'0' + d } else { b'a' + (d - 10) };
        digits.push(ch);
        n = q;
    }
    digits.reverse();
    String::from_utf8(digits).expect("hex is ASCII")
}

pub fn big_hex(value: &ExactInt) -> String {
    format!("0x{}", big_hex_digits(value))
}

pub fn big_mod(a: &ExactInt, m: &ExactInt) -> ExactInt {
    a.floor_mod(m)
}

pub fn big_mod_mul(a: &ExactInt, b: &ExactInt, m: &ExactInt) -> ExactInt {
    a.mul(b).floor_mod(m)
}

pub fn big_mod_inv(a: &ExactInt, m: &ExactInt) -> Result<ExactInt, String> {
    let a = a.floor_mod(m);
    if a.is_zero() {
        return Err("modular inverse of zero".to_string());
    }
    let mut t = ExactInt::zero();
    let mut newt = ExactInt::one();
    let mut r = m.clone();
    let mut newr = a;
    while !newr.is_zero() {
        let (q, rem) = r.div_rem_floor(&newr);
        r = newr;
        newr = rem;
        let next_t = t.sub(&q.mul(&newt));
        t = newt;
        newt = next_t;
    }
    if r != ExactInt::one() {
        return Err("modulus is not invertible".to_string());
    }
    Ok(t.floor_mod(m))
}

pub fn big_is_odd(value: &ExactInt) -> bool {
    !value.floor_mod(&ExactInt::from_u128(2)).is_zero()
}

pub fn big_limbs_u64(value: &ExactInt, n: usize) -> Vec<u64> {
    let base = big_pow2(64);
    let mut cur = value.clone();
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let (q, r) = cur.div_rem_floor(&base);
        out.push(r.to_u64().expect("limb fits"));
        cur = q;
    }
    out
}

pub fn big_from_limbs(limbs: &[u64]) -> ExactInt {
    let mut out = ExactInt::zero();
    for limb in limbs.iter().rev() {
        out = out.shl(64).add(&big_from_u64(*limb));
    }
    out
}

pub fn big_to_low_u64(value: &ExactInt) -> u64 {
    value
        .floor_mod(&big_pow2(64))
        .to_u64()
        .expect("low word fits")
}

pub fn big_decimal(value: &ExactInt) -> String {
    value.to_string()
}

// ---------------------------------------------------------------------------
// Deterministic RNG for bounded selfchecks (not cryptographic)
// ---------------------------------------------------------------------------

pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn rand_below_u64(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        self.next_u64() % bound
    }

    pub fn rand_below(&mut self, bound: &ExactInt) -> ExactInt {
        if bound.is_zero() {
            return ExactInt::zero();
        }
        let bits = bound.bit_length().max(1);
        let words = ((bits + 63) / 64) as usize;
        loop {
            let mut value = ExactInt::zero();
            for _ in 0..words {
                value = value.shl(64).add(&big_from_u64(self.next_u64()));
            }
            let excess = (words as u64) * 64 - bits;
            if excess > 0 {
                value = value.shr_floor(excess);
            }
            if value < *bound {
                return value;
            }
        }
    }

    pub fn getrandbits(&mut self, bits: u64) -> ExactInt {
        if bits == 0 {
            return ExactInt::zero();
        }
        let words = ((bits + 63) / 64) as usize;
        let mut value = ExactInt::zero();
        for _ in 0..words {
            value = value.shl(64).add(&big_from_u64(self.next_u64()));
        }
        let excess = (words as u64) * 64 - bits;
        if excess > 0 {
            value = value.shr_floor(excess);
        }
        value
    }
}

// ---------------------------------------------------------------------------
// Subprocess / disassembly helpers
// ---------------------------------------------------------------------------

pub fn run_checked(argv: &[String], cwd: Option<&Path>) -> Result<SubprocessOutput, String> {
    let mut options = SubprocessOptions::default();
    if let Some(cwd) = cwd {
        options.cwd = Some(cwd.to_path_buf());
    }
    let output = subprocess::run(argv, &options).map_err(|e| e.to_string())?;
    if !output.success {
        let mut message = format!("command failed: {}", argv.join(" "));
        let err = output.stderr_lossy();
        if !err.trim().is_empty() {
            message.push_str(": ");
            message.push_str(err.trim());
        }
        return Err(message);
    }
    Ok(output)
}

fn llvm_objdump(args: &[String]) -> Result<String, String> {
    let mut argv = Vec::with_capacity(args.len() + 1);
    argv.push("llvm-objdump".to_string());
    argv.extend_from_slice(args);
    let out = run_checked(&argv, None)?;
    Ok(out.stdout_lossy())
}

/// Python `split_operands`: split on commas outside `[...]`.
pub fn split_operands(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in text.chars() {
        if ch == '[' {
            depth += 1;
        } else if ch == ']' {
            depth -= 1;
        }
        if ch == ',' && depth == 0 {
            parts.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

pub fn parse_imm(tok: &str) -> Result<i64, String> {
    let mut text = tok.trim();
    if let Some(rest) = text.strip_prefix('#') {
        text = rest;
    }
    let (negative, body) = if let Some(rest) = text.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = text.strip_prefix('+') {
        (false, rest)
    } else {
        (false, text)
    };
    let parsed = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|_| format!("invalid integer literal {tok:?}"))?
    } else if let Some(bin) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
        u64::from_str_radix(bin, 2).map_err(|_| format!("invalid integer literal {tok:?}"))?
    } else if let Some(oct) = body.strip_prefix("0o").or_else(|| body.strip_prefix("0O")) {
        u64::from_str_radix(oct, 8).map_err(|_| format!("invalid integer literal {tok:?}"))?
    } else {
        body.parse::<u64>()
            .map_err(|_| format!("invalid integer literal {tok:?}"))?
    };
    if negative {
        Ok(-(parsed as i64))
    } else {
        Ok(parsed as i64)
    }
}

pub fn parse_mem_arm(tok: &str) -> Result<(String, i64), String> {
    let text = tok.trim();
    if !text.starts_with('[') || !text.ends_with(']') {
        return Err(format!("invalid memory operand {tok:?}"));
    }
    let inner = &text[1..text.len() - 1];
    let pieces: Vec<String> = inner.split(',').map(|p| p.trim().to_string()).collect();
    let base = pieces
        .first()
        .cloned()
        .ok_or_else(|| format!("invalid memory operand {tok:?}"))?;
    let offset = if pieces.len() > 1 {
        parse_imm(&pieces[1])?
    } else {
        0
    };
    Ok((base, offset))
}

fn hex_value(ch: u8) -> Option<u8> {
    match ch {
        b'0'..=b'9' => Some(ch - b'0'),
        b'a'..=b'f' => Some(ch - b'a' + 10),
        _ => None,
    }
}

/// `llvm-objdump -d obj` parsed the way the Python prototypes parse it.
pub fn disassemble_arm(obj: &Path) -> Result<Vec<(String, String)>, String> {
    let out = llvm_objdump(&["-d".to_string(), obj.to_string_lossy().into_owned()])?;
    Ok(parse_arm_disassembly(&out))
}

pub fn parse_arm_disassembly(out: &str) -> Vec<(String, String)> {
    let mut ins = Vec::new();
    for line in out.lines() {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        let addr_start = i;
        while i < bytes.len() && matches!(bytes[i], b'0'..=b'9' | b'a'..=b'f') {
            i += 1;
        }
        if i == addr_start || i >= bytes.len() || bytes[i] != b':' {
            continue;
        }
        i += 1;
        let ws_start = i;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i == ws_start {
            continue;
        }
        let word_start = i;
        while i < bytes.len() && matches!(bytes[i], b'0'..=b'9' | b'a'..=b'f') {
            i += 1;
        }
        if i == word_start {
            continue;
        }
        let ws2_start = i;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i == ws2_start || i >= bytes.len() {
            continue;
        }
        let mn_start = i;
        if !(bytes[i] as char).is_ascii_lowercase() {
            continue;
        }
        i += 1;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' {
                i += 1;
            } else {
                break;
            }
        }
        let mnemonic = line[mn_start..i].to_string();
        let rest = line[i..].trim();
        let operands = match rest.split_once("//") {
            Some((before, _)) => before.trim(),
            None => rest,
        };
        ins.push((mnemonic, operands.to_string()));
    }
    ins
}

#[derive(Debug, Clone)]
pub struct X86Step {
    pub address: u64,
    pub bytes: usize,
    pub mnemonic: String,
    pub operands: String,
}

pub fn disassemble_x86(obj: &Path) -> Result<Vec<X86Step>, String> {
    let out = llvm_objdump(&[
        "-d".to_string(),
        "--x86-asm-syntax=intel".to_string(),
        obj.to_string_lossy().into_owned(),
    ])?;
    Ok(parse_x86_disassembly(&out))
}

pub fn parse_x86_disassembly(out: &str) -> Vec<X86Step> {
    let mut decoded = Vec::new();
    for line in out.lines() {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        let addr_start = i;
        while i < bytes.len() && hex_value(bytes[i]).is_some() {
            i += 1;
        }
        if i == addr_start || i >= bytes.len() || bytes[i] != b':' {
            continue;
        }
        let address = match u64::from_str_radix(&line[addr_start..i], 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        i += 1;
        let ws_after_colon = i;
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i == ws_after_colon {
            continue;
        }
        let mut byte_count = 0usize;
        loop {
            let token_start = i;
            while i < bytes.len() && bytes[i] != b' ' && bytes[i] != b'\t' {
                i += 1;
            }
            let token = &line[token_start..i];
            if token.len() == 2
                && token
                    .as_bytes()
                    .iter()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                byte_count += 1;
            } else {
                i = token_start;
                break;
            }
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
        }
        if byte_count == 0 {
            continue;
        }
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i >= bytes.len() {
            continue;
        }
        let mn_start = i;
        if !(bytes[i] as char).is_ascii_lowercase() {
            continue;
        }
        i += 1;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' {
                i += 1;
            } else {
                break;
            }
        }
        let mnemonic = line[mn_start..i].to_string();
        let rest = line[i..].trim();
        let operands = match rest.split_once("//") {
            Some((before, _)) => before.trim(),
            None => rest,
        };
        decoded.push(X86Step {
            address,
            bytes: byte_count,
            mnemonic,
            operands: operands.to_string(),
        });
    }
    decoded
}

#[derive(Debug, Clone, Copy)]
pub struct X86Layout {
    pub entry: usize,
    pub end: usize,
    pub span: usize,
    pub executed: usize,
    pub first_core: usize,
    pub first_epi: usize,
}

pub fn x86_layout(decoded: &[X86Step], ret_error: &str) -> Result<X86Layout, String> {
    if decoded.is_empty() || decoded[0].mnemonic != "endbr64" || decoded[0].bytes != 4 {
        return Err("x86: object must start with a 4-byte endbr64".to_string());
    }
    let mut index = 1usize;
    while index < decoded.len() && decoded[index].mnemonic == "push" {
        index += 1;
    }
    let first_core = index;
    let mut ret_index = None;
    for (i, step) in decoded.iter().enumerate() {
        if step.mnemonic == "ret" {
            ret_index = Some(i);
        }
    }
    let ret_index = ret_index.ok_or_else(|| ret_error.to_string())?;
    let mut first_epi = ret_index;
    let mut j = ret_index;
    while j > first_core {
        j -= 1;
        if decoded[j].mnemonic == "pop"
            || decoded[j].mnemonic == "leave"
            || decoded[j].mnemonic == "nop"
        {
            first_epi = j;
        } else {
            break;
        }
    }
    if first_epi < first_core {
        first_epi = first_core;
    }
    let executed = first_epi.saturating_sub(first_core);
    if executed == 0 {
        return Err("x86: empty executed core".to_string());
    }
    let trim = decoded[0].bytes;
    let untrimmed_end = decoded[first_epi].address as usize;
    let last = decoded.last().expect("nonempty");
    let span = last.address as usize + last.bytes - trim;
    let entry = decoded[first_core].address as usize - trim;
    Ok(X86Layout {
        entry,
        end: untrimmed_end - trim,
        span,
        executed,
        first_core,
        first_epi,
    })
}

// ---------------------------------------------------------------------------
// ARM simulator (superset of the mnemonics used by the six generators)
// ---------------------------------------------------------------------------

pub struct ArmMachine {
    regs: [u64; 31],
    mem: BTreeMap<i64, u64>,
    n: bool,
    z: bool,
    c: bool,
    v: bool,
}

impl ArmMachine {
    pub fn new() -> ArmMachine {
        ArmMachine {
            regs: [0; 31],
            mem: BTreeMap::new(),
            n: false,
            z: false,
            c: false,
            v: false,
        }
    }

    pub fn set_reg(&mut self, index: usize, value: u64) {
        if index < 31 {
            self.regs[index] = value;
        }
    }

    pub fn set_mem(&mut self, addr: i64, value: u64) {
        self.mem.insert(addr, value);
    }

    pub fn load_input(&mut self, in_ptr: i64, value: &ExactInt, n: usize) {
        for (i, limb) in big_limbs_u64(value, n).into_iter().enumerate() {
            self.mem.insert(in_ptr + (8 * i) as i64, limb);
        }
    }

    pub fn output(&self, out_ptr: i64, n: usize) -> ExactInt {
        let mut limbs = Vec::with_capacity(n);
        for i in 0..n {
            limbs.push(
                self.mem
                    .get(&(out_ptr + (8 * i) as i64))
                    .copied()
                    .unwrap_or(0),
            );
        }
        big_from_limbs(&limbs)
    }

    fn get(&self, tok: &str) -> Result<u64, String> {
        let tok = tok.trim();
        if tok == "xzr" || tok == "wzr" {
            return Ok(0);
        }
        if let Some(rest) = tok.strip_prefix('x') {
            if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                let idx: usize = rest
                    .parse()
                    .map_err(|_| format!("invalid register {tok:?}"))?;
                if idx < 31 {
                    return Ok(self.regs[idx]);
                }
            }
        }
        Ok(parse_imm(tok)? as u64)
    }

    fn set(&mut self, tok: &str, value: u64) -> Result<(), String> {
        let tok = tok.trim();
        if tok == "xzr" || tok == "wzr" {
            return Ok(());
        }
        if let Some(rest) = tok.strip_prefix('x') {
            if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                let idx: usize = rest
                    .parse()
                    .map_err(|_| format!("invalid register {tok:?}"))?;
                if idx < 31 {
                    self.regs[idx] = value;
                }
                return Ok(());
            }
        }
        Err(format!("invalid destination register {tok:?}"))
    }

    fn cond_ok(&self, cond: &str) -> Result<bool, String> {
        let value = match cond.trim() {
            "eq" => self.z,
            "ne" => !self.z,
            "cs" | "hs" => self.c,
            "cc" | "lo" => !self.c,
            "mi" => self.n,
            "pl" => !self.n,
            "vs" => self.v,
            "vc" => !self.v,
            "hi" => self.c && !self.z,
            "ls" => !self.c || self.z,
            "ge" => self.n == self.v,
            "lt" => self.n != self.v,
            "gt" => !self.z && self.n == self.v,
            "le" => self.z || self.n != self.v,
            other => return Err(format!("unsupported cond {other:?}")),
        };
        Ok(value)
    }

    fn set_add_flags(&mut self, lhs: u64, rhs: u64, carry_in: u64, res: u64, full: u128) {
        let _ = lhs;
        let _ = rhs;
        self.c = (full >> 64) != 0;
        self.z = res == 0;
        self.n = (res >> 63) != 0;
    }

    fn set_sub_flags(&mut self, lhs: u64, rhs: u64, borrow_in: u64, res: u64) {
        let full = (lhs as i128) - (rhs as i128) - (borrow_in as i128);
        self.c = full >= 0;
        self.z = res == 0;
        self.n = (res >> 63) != 0;
    }

    pub fn execute(&mut self, instructions: &[(String, String)]) -> Result<(), String> {
        for (mnemonic, operand_text) in instructions {
            let ops = split_operands(operand_text);
            let mnemonic = mnemonic.as_str();
            if mnemonic == "ret" || mnemonic == "nop" {
                break;
            }
            match mnemonic {
                "ldp" => {
                    if ops.len() < 3 {
                        return Err(format!("ldp operands {ops:?}"));
                    }
                    let (base, off) = parse_mem_arm(&ops[2])?;
                    let base_val = self.get(&base)? as i64;
                    let v0 = self.mem.get(&(base_val + off)).copied().unwrap_or(0);
                    let v1 = self.mem.get(&(base_val + off + 8)).copied().unwrap_or(0);
                    self.set(&ops[0], v0)?;
                    self.set(&ops[1], v1)?;
                }
                "ldr" => {
                    if ops.len() < 2 {
                        return Err(format!("ldr operands {ops:?}"));
                    }
                    let (base, off) = parse_mem_arm(&ops[1])?;
                    let base_val = self.get(&base)? as i64;
                    let v = self.mem.get(&(base_val + off)).copied().unwrap_or(0);
                    self.set(&ops[0], v)?;
                }
                "stp" => {
                    if ops.len() < 3 {
                        return Err(format!("stp operands {ops:?}"));
                    }
                    let (base, off) = parse_mem_arm(&ops[2])?;
                    let base_val = self.get(&base)? as i64;
                    let v0 = self.get(&ops[0])?;
                    let v1 = self.get(&ops[1])?;
                    self.mem.insert(base_val + off, v0);
                    self.mem.insert(base_val + off + 8, v1);
                }
                "str" => {
                    if ops.len() < 2 {
                        return Err(format!("str operands {ops:?}"));
                    }
                    let (base, off) = parse_mem_arm(&ops[1])?;
                    let base_val = self.get(&base)? as i64;
                    let v = self.get(&ops[0])?;
                    self.mem.insert(base_val + off, v);
                }
                "mov" => {
                    if ops.len() != 2 {
                        return Err(format!("mov operands {ops:?}"));
                    }
                    let src = ops[1].trim();
                    let value = if src == "xzr"
                        || src == "wzr"
                        || src.starts_with('x')
                        || src.starts_with('w')
                    {
                        self.get(src)?
                    } else {
                        parse_imm(src)? as u64
                    };
                    self.set(&ops[0], value)?;
                }
                "movz" => {
                    if ops.len() < 2 {
                        return Err(format!("movz operands {ops:?}"));
                    }
                    let imm = parse_imm(&ops[1])? as u64;
                    let shift = if ops.len() > 2 {
                        parse_shift(&ops[2])?
                    } else {
                        0
                    };
                    self.set(&ops[0], imm.wrapping_shl(shift))?;
                }
                "movk" => {
                    if ops.len() < 2 {
                        return Err(format!("movk operands {ops:?}"));
                    }
                    let imm = parse_imm(&ops[1])? as u64 & 0xFFFF;
                    let shift = if ops.len() > 2 {
                        parse_shift(&ops[2])?
                    } else {
                        0
                    };
                    let cur = self.get(&ops[0])?;
                    let value = (cur & !(0xFFFFu64 << shift)) | (imm << shift);
                    self.set(&ops[0], value)?;
                }
                "mul" => {
                    let v = self.get(&ops[1])?.wrapping_mul(self.get(&ops[2])?);
                    self.set(&ops[0], v)?;
                }
                "umulh" => {
                    let prod = (self.get(&ops[1])? as u128) * (self.get(&ops[2])? as u128);
                    self.set(&ops[0], (prod >> 64) as u64)?;
                }
                "and" => {
                    let rhs = if ops[2].starts_with('x') || ops[2].starts_with('w') {
                        self.get(&ops[2])?
                    } else {
                        parse_imm(&ops[2])? as u64
                    };
                    let v = self.get(&ops[1])? & rhs;
                    self.set(&ops[0], v)?;
                }
                "orr" | "eor" => {
                    let rhs = if ops[2].starts_with('x') || ops[2].starts_with('w') {
                        self.get(&ops[2])?
                    } else {
                        parse_imm(&ops[2])? as u64
                    };
                    let lhs = self.get(&ops[1])?;
                    let v = if mnemonic == "orr" {
                        lhs | rhs
                    } else {
                        lhs ^ rhs
                    };
                    self.set(&ops[0], v)?;
                }
                "bic" => {
                    let v = self.get(&ops[1])? & !self.get(&ops[2])?;
                    self.set(&ops[0], v)?;
                }
                "neg" => {
                    let v = (0u64).wrapping_sub(self.get(&ops[1])?);
                    self.set(&ops[0], v)?;
                }
                "adds" | "adcs" | "add" | "adc" => {
                    let lhs = self.get(&ops[1])?;
                    let rhs = if ops[2].starts_with('x') || ops[2].starts_with('w') {
                        self.get(&ops[2])?
                    } else {
                        parse_imm(&ops[2])? as u64
                    };
                    let cin = if mnemonic == "adcs" || mnemonic == "adc" {
                        if self.c {
                            1
                        } else {
                            0
                        }
                    } else {
                        0
                    };
                    let full = lhs as u128 + rhs as u128 + cin as u128;
                    let res = full as u64;
                    self.set(&ops[0], res)?;
                    if mnemonic == "adds" || mnemonic == "adcs" {
                        self.set_add_flags(lhs, rhs, cin, res, full);
                    }
                }
                "subs" | "sbcs" | "sub" | "sbc" => {
                    let lhs = self.get(&ops[1])?;
                    let rhs = if ops[2].starts_with('x') || ops[2].starts_with('w') {
                        self.get(&ops[2])?
                    } else {
                        parse_imm(&ops[2])? as u64
                    };
                    let borrow = if mnemonic == "sbcs" || mnemonic == "sbc" {
                        if self.c {
                            0
                        } else {
                            1
                        }
                    } else {
                        0
                    };
                    let res = lhs.wrapping_sub(rhs).wrapping_sub(borrow);
                    self.set(&ops[0], res)?;
                    if mnemonic == "subs" || mnemonic == "sbcs" {
                        self.set_sub_flags(lhs, rhs, borrow, res);
                    }
                }
                "cmp" => {
                    let lhs = self.get(&ops[0])?;
                    let rhs = if ops[1].starts_with('x') || ops[1].starts_with('w') {
                        self.get(&ops[1])?
                    } else {
                        parse_imm(&ops[1])? as u64
                    };
                    let res = lhs.wrapping_sub(rhs);
                    self.set_sub_flags(lhs, rhs, 0, res);
                }
                "cmn" => {
                    let lhs = self.get(&ops[0])?;
                    let rhs = if ops[1].starts_with('x') || ops[1].starts_with('w') {
                        self.get(&ops[1])?
                    } else {
                        parse_imm(&ops[1])? as u64
                    };
                    let full = lhs as u128 + rhs as u128;
                    let res = full as u64;
                    self.set_add_flags(lhs, rhs, 0, res, full);
                }
                "csel" => {
                    if ops.len() < 4 {
                        return Err(format!("csel operands {ops:?}"));
                    }
                    let take = self.cond_ok(&ops[3])?;
                    let v = if take {
                        self.get(&ops[1])?
                    } else {
                        self.get(&ops[2])?
                    };
                    self.set(&ops[0], v)?;
                }
                "lsr" => {
                    let sh = parse_imm(&ops[2])? as u32;
                    let v = self.get(&ops[1])? >> sh;
                    self.set(&ops[0], v)?;
                }
                "lsl" => {
                    let sh = parse_imm(&ops[2])? as u32;
                    let v = self.get(&ops[1])?.wrapping_shl(sh);
                    self.set(&ops[0], v)?;
                }
                other => return Err(format!("ARM selfcheck: unsupported instruction {other:?}")),
            }
        }
        Ok(())
    }
}

fn parse_shift(tok: &str) -> Result<u32, String> {
    let text = tok.trim();
    if let Some(rest) = text.strip_prefix("lsl") {
        let digits = rest.trim().trim_start_matches('#');
        return digits
            .parse::<u32>()
            .map_err(|_| format!("invalid shift {tok:?}"));
    }
    Err(format!("invalid shift {tok:?}"))
}

pub fn simulate_arm_single(
    instructions: &[(String, String)],
    n: usize,
    a: &ExactInt,
    in_ptr: i64,
    out_ptr: i64,
    with_c: bool,
) -> Result<ExactInt, String> {
    let mut machine = ArmMachine::new();
    machine.set_reg(0, out_ptr as u64);
    if with_c {
        // Caller overwrites x1 with the scalar constant after construction.
        machine.set_reg(1, 0);
    } else {
        machine.set_reg(1, in_ptr as u64);
    }
    machine.set_reg(2, if with_c { in_ptr as u64 } else { 0 });
    machine.load_input(in_ptr, a, n);
    machine.execute(instructions)?;
    Ok(machine.output(out_ptr, n))
}

pub fn simulate_arm_mont(
    instructions: &[(String, String)],
    n: usize,
    a: &ExactInt,
    in_ptr: i64,
    out_ptr: i64,
    b: Option<&ExactInt>,
    in2_ptr: Option<i64>,
    c: Option<&ExactInt>,
    in3_ptr: Option<i64>,
) -> Result<ExactInt, String> {
    let mut machine = ArmMachine::new();
    machine.set_reg(0, out_ptr as u64);
    machine.set_reg(1, in_ptr as u64);
    if let Some(p) = in2_ptr {
        machine.set_reg(2, p as u64);
    }
    if let Some(p) = in3_ptr {
        machine.set_reg(3, p as u64);
    }
    machine.load_input(in_ptr, a, n);
    if let (Some(val), Some(p)) = (b, in2_ptr) {
        machine.load_input(p, val, n);
    }
    if let (Some(val), Some(p)) = (c, in3_ptr) {
        machine.load_input(p, val, n);
    }
    machine.execute(instructions)?;
    Ok(machine.output(out_ptr, n))
}

// ---------------------------------------------------------------------------
// x86 harness helpers
// ---------------------------------------------------------------------------

pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub fn build_and_run_c(
    workdir: &Path,
    c_name: &str,
    c_body: &str,
    wrapper: Option<(&str, &str)>,
    objects: &[String],
    exe_name: &str,
    run_args: &[String],
) -> Result<SubprocessOutput, String> {
    fs::create_dir_all(workdir).map_err(|e| format!("cannot create {}: {e}", workdir.display()))?;
    let harness = workdir.join(c_name);
    write_text(&harness, c_body)?;
    let exe = workdir.join(exe_name);
    let mut argv = vec![
        "clang".to_string(),
        "-O2".to_string(),
        "-o".to_string(),
        exe.to_string_lossy().into_owned(),
        harness.to_string_lossy().into_owned(),
    ];
    if let Some((w_name, w_body)) = wrapper {
        let wrapper_path = workdir.join(w_name);
        write_text(&wrapper_path, w_body)?;
        argv.push(wrapper_path.to_string_lossy().into_owned());
    }
    argv.extend(objects.iter().cloned());
    run_checked(&argv, None)?;
    let mut run_argv = vec![exe.to_string_lossy().into_owned()];
    run_argv.extend(run_args.iter().cloned());
    let mut options = SubprocessOptions::default();
    options.new_process_group = true;
    let output = subprocess::run(&run_argv, &options).map_err(|e| e.to_string())?;
    Ok(output)
}
