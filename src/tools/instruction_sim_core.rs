//! Native subset of the instruction-effect symbolic simulation used by
//! `acceleration_policy` firing-control (T11.131.7c).
//!
//! This is not the full `tools/instruction_sim_cache.py` port (that file
//! remains pending): it provides the default context digests, objdump parsing,
//! effect decoding, effect-level symbolic simulation and state digests needed
//! for the firing-control command. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::py_json::J;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const PROTOCOL: &str = "tekmerion-instruction-sim-cache/v1";
pub const SCHEMA_VERSION: u64 = 1;
pub const CAP_EFFECT: &str = "generic-instruction-effect";
pub const CAP_PREFIX: &str = "task-local-prefix-simulation";
pub const MODES: [&str; 3] = ["development", "production", "sealed"];
pub const PROHIBITED_PROVENANCE_TERMS: [&str; 10] = [
    "certificate",
    "obstruction",
    "hint",
    "mont_help",
    "dev_moduli",
    "preloaded",
    "target-proof",
    "target_proof",
    "search",
    "answer",
];

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_text(text: &str) -> String {
    sha256_bytes(text.as_bytes())
}

pub fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn normalize_arch(arch: &str) -> Result<String, String> {
    let value = arch.trim().to_lowercase();
    match value.as_str() {
        "arm" | "aarch64" | "arm64" => Ok("arm".to_string()),
        "x86" | "x86_64" | "x86-64" | "amd64" => Ok("x86".to_string()),
        _ => Err(format!(
            "unsupported architecture {}",
            crate::tools::gov_util::py_repr(arch)
        )),
    }
}

#[derive(Debug, Clone)]
pub struct CacheContext {
    pub semantics_digest: String,
    pub decoder_digest: String,
    pub environment_digest: String,
    pub algorithm_digest: String,
}

impl CacheContext {
    pub fn as_dict(&self) -> J {
        J::obj(vec![
            ("semantics_digest", J::str(&self.semantics_digest)),
            ("decoder_digest", J::str(&self.decoder_digest)),
            ("environment_digest", J::str(&self.environment_digest)),
            ("algorithm_digest", J::str(&self.algorithm_digest)),
        ])
    }
}

pub fn default_context(root: &Path) -> Result<CacheContext, String> {
    let sources = [
        ("semantics_digest", "src/tools/derive.rs"),
        ("decoder_digest", "src/tools/disasm.rs"),
        (
            "environment_digest",
            "research/sealed/sealed-clean/allowlist.json",
        ),
        ("algorithm_digest", "src/tools/instruction_sim_cache.rs"),
    ];
    let mut digests: BTreeMap<String, String> = BTreeMap::new();
    for (key, rel) in sources {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!(
                "default context source missing: {}",
                path.display()
            ));
        }
        digests.insert(key.to_string(), sha256::hex_file(&path)?);
    }
    Ok(CacheContext {
        semantics_digest: digests["semantics_digest"].clone(),
        decoder_digest: digests["decoder_digest"].clone(),
        environment_digest: digests["environment_digest"].clone(),
        algorithm_digest: digests["algorithm_digest"].clone(),
    })
}

#[derive(Debug, Clone)]
pub struct Instruction {
    pub address: u64,
    pub raw_bytes: Vec<u8>,
    pub mnemonic: String,
    pub operands: Vec<String>,
}

pub fn split_operands(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    for ch in text.chars() {
        if ch == '(' || ch == '[' {
            depth += 1;
        } else if ch == ')' || ch == ']' {
            depth = (depth - 1).max(0);
        }
        if ch == ',' && depth == 0 {
            pieces.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        pieces.push(current.trim().to_string());
    }
    pieces.into_iter().filter(|p| !p.is_empty()).collect()
}

fn strip_operand_comments(operands: &str, arch: &str) -> String {
    if arch == "arm" {
        operands
            .split_once("//")
            .map(|(before, _)| before)
            .unwrap_or(operands)
            .trim()
            .to_string()
    } else {
        operands
            .split_once('#')
            .map(|(before, _)| before)
            .unwrap_or(operands)
            .trim()
            .to_string()
    }
}

fn is_hex_digit(ch: char) -> bool {
    ch.is_ascii_hexdigit()
}

fn parse_objdump_with_bytes(text: &str, arch: &str) -> Result<Vec<Instruction>, String> {
    let arch = normalize_arch(arch)?;
    let mut instructions = Vec::new();
    for line in text.lines() {
        // Skip symbol lines: ^([0-9a-f]+)\s+<([^>]+)>:\s*$
        {
            let trimmed = line; // symbol regex anchored at start, no leading space
            let mut idx = 0usize;
            while idx < trimmed.len() && is_hex_digit(trimmed.as_bytes()[idx] as char) {
                idx += 1;
            }
            if idx > 0 {
                let mut j = idx;
                while j < trimmed.len() && (trimmed.as_bytes()[j] as char).is_whitespace() {
                    j += 1;
                }
                if j > idx && trimmed[j..].starts_with('<') {
                    if let Some(end) = trimmed[j..].find(">:") {
                        let tail = &trimmed[j + end + 2..];
                        if tail.trim().is_empty() {
                            continue;
                        }
                    }
                }
            }
        }
        let trimmed_start = line.trim_start();
        let mut idx = 0usize;
        while idx < trimmed_start.len() && is_hex_digit(trimmed_start.as_bytes()[idx] as char) {
            idx += 1;
        }
        if idx == 0 || idx >= trimmed_start.len() || trimmed_start.as_bytes()[idx] != b':' {
            continue;
        }
        let address = match u64::from_str_radix(&trimmed_start[..idx], 16) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let after_colon = &trimmed_start[idx + 1..];
        let after_ws = after_colon.trim_start();
        if after_colon.len() == after_ws.len() {
            continue;
        }
        let body = after_ws.trim_end();
        let (raw_hex, tail) = if arch == "arm" {
            // ^([0-9a-f]{8})\s+(.+)$
            if body.len() < 9 {
                continue;
            }
            let candidate = &body[..8];
            if !candidate
                .chars()
                .all(|c| matches!(c, '0'..='9' | 'a'..='f'))
            {
                continue;
            }
            let ch_after = body.as_bytes()[8] as char;
            if !ch_after.is_whitespace() {
                continue;
            }
            let tail = body[8..].trim_start();
            if tail.is_empty() {
                continue;
            }
            (candidate.to_string(), tail.to_string())
        } else {
            // ^((?:[0-9a-f]{2}(?:[ \t]+|$))+)(.*)$
            let bytes = body.as_bytes();
            let mut pos = 0usize;
            let mut hex_parts: Vec<String> = Vec::new();
            while pos + 2 <= body.len() {
                let two = &body[pos..pos + 2];
                if !two.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')) {
                    break;
                }
                let after = pos + 2;
                if after == body.len() {
                    hex_parts.push(two.to_string());
                    pos = after;
                    break;
                }
                let sep = bytes[after] as char;
                if sep == ' ' || sep == '\t' {
                    hex_parts.push(two.to_string());
                    let mut next = after;
                    while next < body.len()
                        && (bytes[next] as char == ' ' || bytes[next] as char == '\t')
                    {
                        next += 1;
                    }
                    pos = next;
                } else {
                    break;
                }
            }
            if hex_parts.is_empty() {
                continue;
            }
            let tail = body[pos..].trim().to_string();
            (hex_parts.join(""), tail)
        };
        let raw_bytes = match decode_hex(&raw_hex) {
            Some(bytes) if !bytes.is_empty() => bytes,
            _ => continue,
        };
        let tail = tail.trim().to_string();
        // mnemonic regex ^([A-Za-z][A-Za-z0-9._]*)\s*(.*)$
        let mut chars = tail.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        if !first.is_ascii_alphabetic() {
            continue;
        }
        let mut mn_len = first.len_utf8();
        for ch in tail[mn_len..].chars() {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' {
                mn_len += ch.len_utf8();
            } else {
                break;
            }
        }
        let mnemonic = tail[..mn_len].to_lowercase();
        let operand_text = strip_operand_comments(&tail[mn_len..], &arch);
        let operands = split_operands(&operand_text);
        instructions.push(Instruction {
            address,
            raw_bytes,
            mnemonic,
            operands,
        });
    }
    Ok(instructions)
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in text.as_bytes().chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

pub fn elf_arch(path: &Path) -> Option<String> {
    let data = fs::read(path).ok()?;
    if data.len() < 20 || &data[..4] != b"\x7fELF" || data[5] != 1 {
        return None;
    }
    let machine = u16::from_le_bytes([data[18], data[19]]);
    match machine {
        0xB7 => Some("arm".to_string()),
        0x3E | 0x03 => Some("x86".to_string()),
        _ => None,
    }
}

pub fn disassemble_object(
    path: &Path,
    arch: Option<&str>,
    objdump: &str,
) -> Result<(String, Vec<Instruction>, String), String> {
    if !path.is_file() {
        return Err(format!("object not found: {}", path.display()));
    }
    let detected = elf_arch(path);
    let mut resolved = match arch {
        Some(a) => a.to_string(),
        None => match detected.clone() {
            Some(d) => d,
            None => {
                return Err(format!(
                    "cannot detect ELF architecture for {}",
                    path.display()
                ))
            }
        },
    };
    resolved = normalize_arch(&resolved)?;
    if let Some(detected) = &detected {
        if *detected != resolved {
            return Err(format!(
                "{} is a {detected} object but {resolved} was requested",
                path.display()
            ));
        }
    }
    let mut command = vec![objdump.to_string(), "-d".to_string()];
    if resolved == "x86" {
        command.push("--x86-asm-syntax=intel".to_string());
    }
    command.push(path.to_string_lossy().replace('\\', "/"));
    let options = SubprocessOptions {
        timeout_ms: Some(120_000),
        envs: vec![
            ("LC_ALL".to_string(), "C".to_string()),
            ("LANG".to_string(), "C".to_string()),
        ],
        ..SubprocessOptions::default()
    };
    let completed = subprocess::run(&command, &options)
        .map_err(|error| format!("{} failed: {}", command.join(" "), error.message))?;
    if completed.exit_code != Some(0) {
        return Err(format!(
            "{} failed rc={}: {}",
            command.join(" "),
            completed.exit_code.unwrap_or(-1),
            completed.stderr_lossy().trim()
        ));
    }
    let stdout = completed.stdout_lossy();
    if stdout.trim().is_empty() {
        return Err(format!("{} produced no output", command.join(" ")));
    }
    let instructions = parse_objdump_with_bytes(&stdout, &resolved)?;
    if instructions.is_empty() {
        return Err(format!("{} decoded no instructions", command.join(" ")));
    }
    Ok((resolved, instructions, stdout))
}

// ---------- Effect decoding ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effect {
    pub registers: Vec<String>,
    pub writes_flags: bool,
    pub writes_memory: bool,
    pub control_flow: bool,
}

impl Effect {
    pub(crate) fn new(
        registers: Vec<String>,
        writes_flags: bool,
        writes_memory: bool,
        control_flow: bool,
    ) -> Effect {
        let mut clean: Vec<String> = registers
            .into_iter()
            .map(|r| r.trim().to_lowercase())
            .filter(|r| !r.is_empty())
            .collect();
        clean.sort();
        clean.dedup();
        Effect {
            registers: clean,
            writes_flags,
            writes_memory,
            control_flow,
        }
    }

    fn empty() -> Effect {
        Effect::new(Vec::new(), false, false, false)
    }

    pub fn to_json(&self) -> J {
        J::obj(vec![
            (
                "registers",
                J::Arr(self.registers.iter().cloned().map(J::Str).collect()),
            ),
            ("writes_flags", J::Bool(self.writes_flags)),
            ("writes_memory", J::Bool(self.writes_memory)),
            ("control_flow", J::Bool(self.control_flow)),
        ])
    }
}

fn canonical_arm_register(token: &str) -> Option<String> {
    let token = token.trim().to_lowercase();
    if token == "sp" || token == "wsp" {
        return Some("sp".to_string());
    }
    if token == "xzr" || token == "wzr" {
        return None;
    }
    let digits = token
        .strip_prefix('x')
        .or_else(|| token.strip_prefix('w'))?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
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
    let mapped = match token {
        "rax" | "eax" | "ax" | "al" | "ah" => Some("rax"),
        "rbx" | "ebx" | "bx" | "bl" | "bh" => Some("rbx"),
        "rcx" | "ecx" | "cx" | "cl" | "ch" => Some("rcx"),
        "rdx" | "edx" | "dx" | "dl" | "dh" => Some("rdx"),
        "rsi" | "esi" | "si" | "sil" => Some("rsi"),
        "rdi" | "edi" | "di" | "dil" => Some("rdi"),
        "rbp" | "ebp" | "bp" | "bpl" => Some("rbp"),
        "rsp" | "esp" | "sp" | "spl" => Some("rsp"),
        _ => None,
    };
    if let Some(reg) = mapped {
        return Some(reg.to_string());
    }
    if let Some(rest) = token.strip_prefix('r') {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        let suffix = &rest[digits.len()..];
        let number: u32 = digits.parse().ok()?;
        if (8..=15).contains(&number) && matches!(suffix, "" | "d" | "w" | "b") {
            return Some(format!("r{number}"));
        }
    }
    None
}

fn canonical_effect_register(operand: &str, arch: &str) -> Option<String> {
    let token = operand.trim().trim_start_matches('%').to_lowercase();
    if arch == "x86" {
        canonical_x86_register(&token)
    } else {
        canonical_arm_register(&token)
    }
}

fn is_att_syntax(operands: &[String]) -> bool {
    operands.iter().any(|operand| {
        let token = operand.trim_start();
        token.starts_with('%')
            || token.starts_with('$')
            || token.starts_with('(')
            || token.contains("(%")
    })
}

fn is_memory_operand(operand: &str) -> bool {
    operand.contains('[') || operand.contains('(')
}

fn canonical_x86_mnemonic(mnemonic: &str) -> String {
    let value = mnemonic.trim().to_lowercase();
    const BASE: &[&str] = &[
        "add", "adc", "sub", "sbb", "and", "or", "xor", "adcx", "adox", "cmp", "test", "mov",
        "movzx", "movsx", "movsxd", "lea", "neg", "inc", "dec", "not", "shl", "shr", "sar", "sal",
        "rol", "ror", "rcl", "rcr", "mul", "div", "idiv", "imul", "mulx", "push", "pop", "call",
        "ret", "jmp", "stc", "clc", "cmc", "bt", "btr", "btc", "bts", "nop", "endbr64", "endbr32",
        "hlt", "ud2", "pause", "lfence", "sfence", "mfence", "cdq", "cqo", "cwd", "cdqe", "cwde",
        "cbw", "syscall", "movabs",
    ];
    const WIDTH_SUFFIXED: &[&str] = &[
        "add", "adc", "sub", "sbb", "cmp", "neg", "inc", "dec", "not", "test", "xor", "and", "or",
        "shl", "shr", "sal", "sar", "rol", "ror", "mov",
    ];
    if BASE.contains(&value.as_str()) {
        return value;
    }
    for suffix in ["b", "w", "l", "q"] {
        if let Some(stem) = value.strip_suffix(suffix) {
            if BASE.contains(&stem) || WIDTH_SUFFIXED.contains(&stem) {
                return stem.to_string();
            }
        }
    }
    value
}

fn x86_effects(mnemonic: &str, operands: &[String]) -> Result<Effect, String> {
    let att = is_att_syntax(operands);
    let destination = if att {
        operands.last().map(|s| s.as_str())
    } else {
        operands.first().map(|s| s.as_str())
    };
    let dest_register = destination.and_then(|d| canonical_effect_register(d, "x86"));
    let dest_memory = destination.map(is_memory_operand).unwrap_or(false);
    let read_write = |registers: Vec<String>, writes_flags: bool| {
        Effect::new(registers, writes_flags, dest_memory, false)
    };
    let dest_regs = || dest_register.iter().cloned().collect::<Vec<String>>();
    match mnemonic {
        "add" | "adc" | "sub" | "sbb" | "and" | "or" | "xor" | "adcx" | "adox" => {
            Ok(read_write(dest_regs(), true))
        }
        "cmp" | "test" => Ok(Effect::new(Vec::new(), true, false, false)),
        "mov" | "movzx" | "movsx" | "movsxd" => Ok(read_write(dest_regs(), false)),
        "lea" => Ok(Effect::new(dest_regs(), false, false, false)),
        "neg" | "inc" | "dec" => Ok(read_write(dest_regs(), true)),
        "not" => Ok(read_write(dest_regs(), false)),
        "shl" | "shr" | "sar" | "sal" | "rol" | "ror" | "rcl" | "rcr" => {
            Ok(read_write(dest_regs(), true))
        }
        "mul" | "div" | "idiv" => Ok(Effect::new(
            vec!["rax".to_string(), "rdx".to_string()],
            true,
            false,
            false,
        )),
        "imul" => {
            let registers = if operands.len() <= 1 {
                vec!["rax".to_string(), "rdx".to_string()]
            } else {
                dest_regs()
            };
            Ok(read_write(registers, true))
        }
        "mulx" => {
            let indices = if att {
                (1usize, 2usize)
            } else {
                (0usize, 1usize)
            };
            let mut registers = Vec::new();
            for index in [indices.0, indices.1] {
                if index < operands.len() {
                    if let Some(reg) = canonical_effect_register(&operands[index], "x86") {
                        registers.push(reg);
                    }
                }
            }
            Ok(Effect::new(registers, false, false, false))
        }
        "push" => Ok(Effect::new(vec!["rsp".to_string()], false, true, false)),
        "pop" => {
            let mut registers = vec!["rsp".to_string()];
            if let Some(reg) = &dest_register {
                registers.push(reg.clone());
            }
            Ok(Effect::new(registers, false, true, false))
        }
        "call" | "ret" => Ok(Effect::new(vec!["rsp".to_string()], false, true, true)),
        "jmp" => Ok(Effect::new(Vec::new(), false, false, true)),
        "stc" | "clc" | "cmc" | "bt" => Ok(Effect::new(Vec::new(), true, false, false)),
        "btr" | "btc" | "bts" => Ok(read_write(dest_regs(), true)),
        "nop" | "endbr64" | "endbr32" | "hlt" | "ud2" | "pause" | "lfence" | "sfence"
        | "mfence" => Ok(Effect::empty()),
        "cdq" | "cqo" | "cwd" => Ok(Effect::new(vec!["rdx".to_string()], false, false, false)),
        "cdqe" | "cwde" | "cbw" => Ok(Effect::new(vec!["rax".to_string()], false, false, false)),
        "syscall" => Ok(Effect::new(
            vec!["rcx".to_string(), "r11".to_string()],
            false,
            false,
            true,
        )),
        _ if mnemonic.starts_with("cmov") => Ok(read_write(dest_regs(), false)),
        _ if mnemonic.starts_with("set") && mnemonic.len() > 3 => {
            Ok(read_write(dest_regs(), false))
        }
        _ if mnemonic.starts_with('j') => Ok(Effect::new(Vec::new(), false, false, true)),
        _ if mnemonic.starts_with("movabs") => Ok(read_write(dest_regs(), false)),
        _ => Err(format!("unknown x86 mnemonic: {mnemonic}")),
    }
}

fn arm_dest_effects(operands: &[String], writes_flags: bool) -> Effect {
    let mut registers = Vec::new();
    if let Some(first) = operands.first() {
        if let Some(reg) = canonical_effect_register(first, "arm") {
            registers.push(reg);
        }
    }
    Effect::new(registers, writes_flags, false, false)
}

fn arm_memory_base(memory: &str) -> Option<String> {
    let open = memory.find('[')?;
    let rest = &memory[open + 1..];
    let candidates: Vec<usize> = [rest.find(','), rest.find(']')]
        .into_iter()
        .flatten()
        .collect();
    let close = *candidates.iter().min()?;
    canonical_effect_register(rest[..close].trim(), "arm")
}

fn arm_writeback_base(operands: &[String]) -> Option<String> {
    let memory_index = operands.iter().position(|op| op.contains('['))?;
    let memory = operands[memory_index].trim_end();
    let pre_index = memory.ends_with('!');
    let post_index = memory_index + 1 < operands.len();
    if !pre_index && !post_index {
        return None;
    }
    arm_memory_base(memory)
}

fn arm_load(operands: &[String], destinations: &[usize]) -> Effect {
    let mut registers = Vec::new();
    for index in destinations {
        if let Some(operand) = operands.get(*index) {
            if let Some(reg) = canonical_effect_register(operand, "arm") {
                registers.push(reg);
            }
        }
    }
    if let Some(writeback) = arm_writeback_base(operands) {
        registers.push(writeback);
    }
    Effect::new(registers, false, false, false)
}

fn arm_store(operands: &[String]) -> Effect {
    let writeback = arm_writeback_base(operands);
    Effect::new(writeback.into_iter().collect(), false, true, false)
}

fn arm_effects(mnemonic: &str, operands: &[String]) -> Result<Effect, String> {
    match mnemonic {
        "add" | "adc" | "sub" | "sbc" | "neg" | "ngc" => Ok(arm_dest_effects(operands, false)),
        "adds" | "adcs" | "subs" | "sbcs" | "negs" | "ngcs" => Ok(arm_dest_effects(operands, true)),
        "and" | "orr" | "eor" | "bic" | "mvn" => Ok(arm_dest_effects(operands, false)),
        "ands" | "orrs" | "eors" | "bics" | "mvns" => Ok(arm_dest_effects(operands, true)),
        "mov" | "movz" | "movk" | "movn" => Ok(arm_dest_effects(operands, false)),
        "lsl" | "lsr" | "asr" | "ror" | "shl" => Ok(arm_dest_effects(operands, false)),
        "mul" | "madd" | "msub" | "mneg" | "smulh" | "umulh" | "umull" | "smull" | "umlal"
        | "smlal" | "mla" | "mls" => Ok(arm_dest_effects(operands, false)),
        "csel" | "csinc" | "csinv" | "csneg" | "cinc" | "cinv" | "cneg" | "cset" | "csetm" => {
            Ok(arm_dest_effects(operands, false))
        }
        "adr" | "adrp" | "bfi" | "bfxil" | "ubfx" | "sbfx" | "extr" | "rbit" | "rev" | "rev16"
        | "rev32" | "clz" | "cls" => Ok(arm_dest_effects(operands, false)),
        "cmp" | "cmn" | "tst" | "ccmp" | "ccmn" => Ok(Effect::new(Vec::new(), true, false, false)),
        "ldr" | "ldur" | "ldrb" | "ldrh" | "ldrsb" | "ldrsh" | "ldrsw" | "ldar" | "ldaxr" => {
            Ok(arm_load(operands, &[0]))
        }
        "ldp" | "ldnp" | "ldpsw" => Ok(arm_load(operands, &[0, 1])),
        "str" | "stur" | "strb" | "strh" | "stlr" | "stp" | "stnp" => Ok(arm_store(operands)),
        "b" | "br" | "ret" | "cbz" | "cbnz" | "tbz" | "tbnz" => {
            Ok(Effect::new(Vec::new(), false, false, true))
        }
        "bl" | "blr" => Ok(Effect::new(vec!["x30".to_string()], false, false, true)),
        _ if mnemonic.starts_with("b.") => Ok(Effect::new(Vec::new(), false, false, true)),
        "nop" | "hint" | "dmb" | "dsb" | "isb" | "yield" | "wfe" | "wfi" | "sev" => {
            Ok(Effect::empty())
        }
        _ => Err(format!("unknown ARM mnemonic: {mnemonic}")),
    }
}

pub fn decode_instruction_effect(
    arch: &str,
    mnemonic: &str,
    operands: &[String],
) -> Result<Effect, String> {
    let normalized = normalize_arch(arch)?;
    let mnemonic = mnemonic.trim().to_lowercase();
    let clean_operands: Vec<String> = operands
        .iter()
        .map(|o| o.trim().to_string())
        .filter(|o| !o.is_empty())
        .collect();
    if normalized == "x86" {
        x86_effects(&canonical_x86_mnemonic(&mnemonic), &clean_operands)
    } else {
        arm_effects(&mnemonic, &clean_operands)
    }
}

// ---------- Symbolic state simulation ----------

#[derive(Debug, Clone)]
pub struct State {
    pub arch: String,
    pub step: u64,
    pub registers: BTreeMap<String, String>,
    pub flags: Option<String>,
    pub memory: String,
    pub control_flow: bool,
    pub effect_chain_sha256: String,
}

impl State {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("arch", J::str(&self.arch)),
            ("step", J::Int(self.step as i64)),
            (
                "registers",
                J::Obj(
                    self.registers
                        .iter()
                        .map(|(k, v)| (k.clone(), J::str(v)))
                        .collect(),
                ),
            ),
            (
                "flags",
                match &self.flags {
                    Some(value) => J::str(value),
                    None => J::Null,
                },
            ),
            ("memory", J::str(&self.memory)),
            ("control_flow", J::Bool(self.control_flow)),
            ("effect_chain_sha256", J::str(&self.effect_chain_sha256)),
        ])
    }
}

pub fn initial_state(arch: &str) -> Result<State, String> {
    let arch = normalize_arch(arch)?;
    Ok(State {
        effect_chain_sha256: sha256_text(&format!("initial|{arch}")),
        arch,
        step: 0,
        registers: BTreeMap::new(),
        flags: None,
        memory: "initial".to_string(),
        control_flow: false,
    })
}

pub fn state_digest(state: &State) -> String {
    sha256_text(&canonical_json(&state.to_json()))
}

pub fn apply_instruction(
    state: &State,
    arch: &str,
    raw_bytes: &[u8],
    effect: &Effect,
) -> Result<State, String> {
    let arch = normalize_arch(arch)?;
    let canonical = Effect::new(
        effect.registers.clone(),
        effect.writes_flags,
        effect.writes_memory,
        effect.control_flow,
    );
    let step = state.step + 1;
    let raw_hex: String = raw_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let chain = sha256_text(&format!(
        "{}|{}|{}|{}",
        state.effect_chain_sha256,
        arch,
        raw_hex,
        canonical_json(&canonical.to_json())
    ));
    let mut registers = state.registers.clone();
    for register in &canonical.registers {
        registers.insert(
            register.clone(),
            sha256_text(&format!("{chain}|{step}|{register}")),
        );
    }
    let flags = if canonical.writes_flags {
        Some(chain.clone())
    } else {
        state.flags.clone()
    };
    let memory = if canonical.writes_memory {
        chain.clone()
    } else {
        state.memory.clone()
    };
    let control_flow = state.control_flow || canonical.control_flow;
    Ok(State {
        arch,
        step,
        registers,
        flags,
        memory,
        control_flow,
        effect_chain_sha256: chain,
    })
}

pub fn simulate_uncached(arch: &str, instructions: &[Instruction]) -> Result<State, String> {
    let mut state = initial_state(arch)?;
    for instruction in instructions {
        let effect = decode_instruction_effect(arch, &instruction.mnemonic, &instruction.operands)?;
        state = apply_instruction(&state, arch, &instruction.raw_bytes, &effect)?;
    }
    Ok(state)
}

/// Minimal in-memory effect cache used by firing-control (persistent cache
/// entry format remains the pending `instruction_sim_cache` port).
pub struct SimCache {
    effects: BTreeMap<(String, Vec<u8>), Effect>,
}

impl SimCache {
    pub fn new() -> SimCache {
        SimCache {
            effects: BTreeMap::new(),
        }
    }

    pub fn simulate_routine(
        &mut self,
        arch: &str,
        instructions: &[Instruction],
    ) -> Result<State, String> {
        let normalized = normalize_arch(arch)?;
        let mut state = initial_state(&normalized)?;
        for instruction in instructions {
            let key = (normalized.clone(), instruction.raw_bytes.clone());
            let effect = if let Some(effect) = self.effects.get(&key) {
                effect.clone()
            } else {
                let effect = decode_instruction_effect(
                    &normalized,
                    &instruction.mnemonic,
                    &instruction.operands,
                )?;
                self.effects.insert(key, effect.clone());
                effect
            };
            state = apply_instruction(&state, &normalized, &instruction.raw_bytes, &effect)?;
        }
        Ok(state)
    }
}

/// Cache entry metadata helper retained for future full cache port.
pub fn namespace_identity(mode: &str, namespace: &str, task_id: &str) -> J {
    J::obj(vec![
        ("protocol", J::str(PROTOCOL)),
        ("schema_version", J::Int(SCHEMA_VERSION as i64)),
        ("mode", J::str(mode)),
        ("namespace", J::str(namespace)),
        ("task_id", J::str(task_id)),
    ])
}

#[allow(dead_code)]
fn _unused_set_marker(_: &BTreeSet<String>) {}
