//! Native port of `tools/classify_sealed_targets.py` (T11.131.6b).
//! Classifies frozen sealed targets from object code (disassembly) only.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const PREREGISTRATION_DATE: &str = "2026-12-06";
pub const FROZEN_MANIFEST_PREFIX: &str = "4437f90f";
pub const LARGE_INSTRUCTION_THRESHOLD: usize = 100;
pub const CALL_HEAVY_THRESHOLD: usize = 2;
pub const DEFAULT_DISASSEMBLER: &str = "llvm-objdump";
pub const DISASSEMBLY_FLAGS: [&str; 2] = ["-d", "--no-show-raw-insn"];

#[derive(Debug, Clone)]
pub struct Instruction {
    pub address: u64,
    pub mnemonic: String,
    pub operands: String,
    pub text: String,
    pub symbol: Option<String>,
}

impl Instruction {
    fn as_json(&self) -> PValue {
        PValue::obj(vec![
            ("address", PValue::str(format!("0x{:x}", self.address))),
            ("mnemonic", PValue::str(self.mnemonic.clone())),
            ("operands", PValue::str(self.operands.clone())),
        ])
    }
}

#[derive(Debug, Clone)]
struct LoopEntry {
    start: u64,
    end: u64,
    back_edge: Instruction,
}

fn split_operands(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut depth: i32 = 0;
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
        return operands.split("//").next().unwrap_or("").trim().to_string();
    }
    if let Ok(re) = Regex::new(r"\s+#\s") {
        if let Some(m) = re.find(operands) {
            return operands[..m.start].trim().to_string();
        }
    }
    operands.trim().to_string()
}

fn register_tokens(text: &str, arch: &str) -> Vec<String> {
    let pattern = if arch == "arm" {
        r"\b(x(?:[0-9]+|zr)|w(?:[0-9]+|zr)|sp|lr)\b"
    } else {
        r"%[a-z0-9]+"
    };
    let Ok(re) = Regex::new(pattern) else {
        return Vec::new();
    };
    re.find_iter(text)
        .into_iter()
        .map(|m| text[m.start..m.end].to_string())
        .collect()
}

fn bound_register_tokens(text: &str, arch: &str) -> Vec<String> {
    let special: &[&str] = if arch == "arm" {
        &["xzr", "wzr", "sp", "lr"]
    } else {
        &["%rsp", "%rip", "%esp", "%eip"]
    };
    register_tokens(text, arch)
        .into_iter()
        .filter(|token| !special.contains(&token.as_str()))
        .collect()
}

fn first_register(piece: &str, arch: &str) -> Option<String> {
    let mut piece = piece;
    if piece.contains('(') || piece.contains('[') {
        if arch == "x86" {
            return None;
        }
        piece = piece.split('[').next().unwrap_or(piece);
    }
    register_tokens(piece, arch).into_iter().next()
}

fn is_branch(mnemonic: &str, arch: &str) -> bool {
    if arch == "arm" {
        mnemonic == "b"
            || mnemonic.starts_with("b.")
            || matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
    } else {
        mnemonic == "jmp"
            || (mnemonic.starts_with('j') && mnemonic.len() > 1)
            || matches!(mnemonic, "loop" | "loope" | "loopne")
    }
}

fn is_call(mnemonic: &str, arch: &str) -> bool {
    if arch == "arm" {
        matches!(mnemonic, "bl" | "blr")
    } else {
        matches!(mnemonic, "call" | "callq")
    }
}

fn is_compare(mnemonic: &str, arch: &str) -> bool {
    if arch == "arm" {
        matches!(mnemonic, "cmp" | "sub" | "subs")
    } else {
        matches!(
            mnemonic,
            "cmp" | "cmpq" | "cmpl" | "cmpw" | "cmpb" | "sub" | "subq" | "subl" | "subw" | "subb"
        )
    }
}

fn has_immediate(operands: &str, arch: &str) -> bool {
    if arch == "arm" {
        operands.contains('#')
    } else {
        operands.contains('$')
    }
}

fn branch_target(operands: &str) -> Option<u64> {
    let mut target: Option<u64> = None;
    for token in operands.split(|c: char| c.is_whitespace() || c == ',') {
        if token.starts_with("0x")
            && token.len() > 2
            && token[2..].chars().all(|c| c.is_ascii_hexdigit())
        {
            if let Ok(value) = u64::from_str_radix(&token[2..], 16) {
                target = Some(value);
            }
        }
    }
    target
}

fn arm_implicit_no_write(mnemonic: &str) -> bool {
    if mnemonic.starts_with("st") {
        return true;
    }
    matches!(mnemonic, "cmp" | "cmn" | "tst" | "ret" | "nop" | "prfm")
        || is_branch(mnemonic, "arm")
        || is_call(mnemonic, "arm")
}

fn x86_written_registers(mnemonic: &str, operands: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if is_branch(mnemonic, "x86") || is_call(mnemonic, "x86") {
        return out;
    }
    if matches!(mnemonic, "ret" | "retq" | "nop" | "endbr64" | "hlt" | "ud2") {
        return out;
    }
    if mnemonic.starts_with("cmp") || mnemonic.starts_with("test") {
        return out;
    }
    if mnemonic.starts_with("push") {
        return out;
    }
    let pieces = split_operands(operands);
    if matches!(
        mnemonic,
        "mul" | "mulq" | "imul" | "imulq" | "div" | "divq" | "idiv" | "idivq"
    ) && pieces.len() <= 1
    {
        out.insert("%rax".to_string());
        out.insert("%rdx".to_string());
        return out;
    }
    if mnemonic.starts_with("mulx") {
        for piece in pieces.iter().skip(1) {
            if !piece.contains('(') && !piece.contains('[') {
                for token in register_tokens(piece, "x86") {
                    out.insert(token);
                }
            }
        }
        return out;
    }
    let Some(destination) = pieces.last() else {
        return out;
    };
    if destination.contains('(') || destination.contains('[') {
        return out;
    }
    for token in register_tokens(destination, "x86") {
        out.insert(token);
    }
    out
}

fn written_registers(instruction: &Instruction, arch: &str) -> BTreeSet<String> {
    if arch == "arm" {
        if arm_implicit_no_write(&instruction.mnemonic) {
            return BTreeSet::new();
        }
        let pieces = split_operands(&instruction.operands);
        let Some(first) = pieces.first() else {
            return BTreeSet::new();
        };
        let mut out = BTreeSet::new();
        if let Some(reg) = first_register(first, arch) {
            out.insert(reg);
        }
        out
    } else {
        x86_written_registers(&instruction.mnemonic, &instruction.operands)
    }
}

fn parse_disassembly(text: &str, arch: &str) -> (Vec<Instruction>, Vec<String>) {
    let instruction_re = Regex::new(r"^\s*([0-9a-f]+):\s+([a-z][a-z0-9._]*)\s*(.*)$").unwrap();
    let symbol_re = Regex::new(r"^([0-9a-f]+)\s+<([^>]+)>:\s*$").unwrap();
    let mut instructions = Vec::new();
    let mut symbols: Vec<String> = Vec::new();
    let mut current_symbol: Option<String> = None;
    for line in crate::tools::gov_util::splitlines_py(text) {
        if let Some(m) = symbol_re.find(line) {
            let sym = m.group(line, 2).unwrap_or("").to_string();
            if !symbols.contains(&sym) {
                symbols.push(sym.clone());
            }
            current_symbol = Some(sym);
            continue;
        }
        let Some(m) = instruction_re.find(line) else {
            continue;
        };
        let address = u64::from_str_radix(m.group(line, 1).unwrap_or("0"), 16).unwrap_or(0);
        let mnemonic = m.group(line, 2).unwrap_or("").to_string();
        let operands = strip_operand_comments(m.group(line, 3).unwrap_or(""), arch);
        instructions.push(Instruction {
            address,
            mnemonic,
            operands,
            text: line.trim().to_string(),
            symbol: current_symbol.clone(),
        });
    }
    (instructions, symbols)
}

fn disassemble(root: &Path, object_path: &Path, tool: &str, arch: &str) -> Result<String, String> {
    let _ = arch;
    let command: Vec<String> = vec![
        tool.to_string(),
        DISASSEMBLY_FLAGS[0].to_string(),
        DISASSEMBLY_FLAGS[1].to_string(),
        object_path.to_string_lossy().into_owned(),
    ];
    let options = SubprocessOptions {
        cwd: Some(root.to_path_buf()),
        envs: vec![
            ("LC_ALL".to_string(), "C".to_string()),
            ("LANG".to_string(), "C".to_string()),
        ],
        ..SubprocessOptions::default()
    };
    let output = match subprocess::run(&command, &options) {
        Ok(output) => output,
        Err(error) => {
            return Err(format!(
                "disassembler {} not found: {error}",
                crate::tools::gov_util::py_repr(tool)
            ))
        }
    };
    if output.exit_code != Some(0) {
        let rc = output.exit_code.unwrap_or(-1);
        return Err(format!(
            "{} failed with status {rc}: {}",
            command.join(" "),
            output.stderr_lossy().trim()
        ));
    }
    let stdout = output.stdout_lossy();
    if stdout.trim().is_empty() {
        return Err(format!("{} produced no output", command.join(" ")));
    }
    Ok(stdout)
}

fn candidate_loops(instructions: &[Instruction], arch: &str) -> Vec<LoopEntry> {
    let mut loops = Vec::new();
    for instruction in instructions {
        if !is_branch(&instruction.mnemonic, arch) {
            continue;
        }
        if let Some(target) = branch_target(&instruction.operands) {
            if target <= instruction.address {
                loops.push(LoopEntry {
                    start: target,
                    end: instruction.address,
                    back_edge: instruction.clone(),
                });
            }
        }
    }
    loops
}

fn nesting(loops: &[LoopEntry]) -> (usize, usize) {
    let mut depths: Vec<usize> = Vec::new();
    for (index, loop_entry) in loops.iter().enumerate() {
        let mut depth = 0usize;
        for (other_index, other) in loops.iter().enumerate() {
            if index == other_index {
                continue;
            }
            if other.start <= loop_entry.start
                && loop_entry.end <= other.end
                && (other.start < loop_entry.start || loop_entry.end < other.end)
            {
                depth += 1;
            }
        }
        depths.push(depth);
    }
    (
        depths.iter().filter(|d| **d > 0).count(),
        depths.iter().copied().max().unwrap_or(0),
    )
}

fn last_write_before<'a>(
    instructions: &'a [Instruction],
    register: &str,
    address: u64,
    arch: &str,
) -> Option<&'a Instruction> {
    let mut found: Option<&Instruction> = None;
    for instruction in instructions {
        if instruction.address >= address {
            break;
        }
        if written_registers(instruction, arch).contains(register) {
            found = Some(instruction);
        }
    }
    found
}

#[derive(Debug, Clone)]
struct TraceResult {
    origin: String,
    evidence: Vec<PValue>,
}

fn trace_origin(
    instructions: &[Instruction],
    register: &str,
    address: u64,
    arch: &str,
    arguments: &BTreeSet<String>,
    visited: &BTreeSet<(String, u64)>,
    depth: usize,
) -> TraceResult {
    if depth > 4 || visited.contains(&(register.to_string(), address)) {
        return TraceResult {
            origin: "unknown".to_string(),
            evidence: Vec::new(),
        };
    }
    let mut visited = visited.clone();
    visited.insert((register.to_string(), address));
    let Some(write) = last_write_before(instructions, register, address, arch) else {
        return TraceResult {
            origin: if arguments.contains(register) {
                "argument_at_entry".to_string()
            } else {
                "not_written_before_loop".to_string()
            },
            evidence: Vec::new(),
        };
    };
    let sources: Vec<String> = bound_register_tokens(&write.operands, arch)
        .into_iter()
        .filter(|token| token != register)
        .collect();
    let is_move = ["mov", "ldr", "ldp", "lea", "adr"]
        .iter()
        .any(|prefix| write.mnemonic.starts_with(prefix));
    if sources.is_empty() && !is_move {
        return trace_origin(
            instructions,
            register,
            write.address,
            arch,
            arguments,
            &visited,
            depth + 1,
        );
    }
    for source in &sources {
        let traced = trace_origin(
            instructions,
            source,
            write.address,
            arch,
            arguments,
            &visited,
            depth + 1,
        );
        if traced.origin == "argument_at_entry" || traced.origin == "computed_from_argument" {
            let mut evidence = vec![write.as_json()];
            evidence.extend(traced.evidence);
            return TraceResult {
                origin: "computed_from_argument".to_string(),
                evidence,
            };
        }
    }
    TraceResult {
        origin: "computed_locally".to_string(),
        evidence: vec![write.as_json()],
    }
}

fn counter_register<'a>(body: &[&'a Instruction], arch: &str) -> Option<(String, &'a Instruction)> {
    if body.len() < 2 {
        return None;
    }
    let back = body[body.len() - 1];
    let previous = body[body.len() - 2];
    if arch == "arm" {
        if !matches!(back.mnemonic.as_str(), "cbz" | "cbnz" | "tbz" | "tbnz") {
            return None;
        }
        let tested = bound_register_tokens(&back.operands, arch);
        let register = tested.first()?.clone();
        for instruction in body[..body.len() - 1].iter().rev() {
            let pieces = split_operands(&instruction.operands);
            let Some(first) = pieces.first() else {
                continue;
            };
            if first_register(first, arch).as_deref() != Some(register.as_str()) {
                continue;
            }
            let reads_self = pieces.iter().skip(1).any(|piece| {
                bound_register_tokens(piece, arch)
                    .iter()
                    .any(|token| token == &register)
            });
            if reads_self && has_immediate(&instruction.operands, arch) {
                return Some((register, instruction));
            }
        }
        return None;
    }
    if matches!(back.mnemonic.as_str(), "jmp" | "loop" | "loope" | "loopne") {
        return None;
    }
    let written = x86_written_registers(&previous.mnemonic, &previous.operands);
    let is_step = previous.mnemonic.starts_with("dec")
        || previous.mnemonic.starts_with("inc")
        || ((previous.mnemonic.starts_with("sub") || previous.mnemonic.starts_with("add"))
            && has_immediate(&previous.operands, arch));
    if is_step && written.len() == 1 {
        return Some((written.into_iter().next().unwrap(), previous));
    }
    None
}

fn classify_loop(
    instructions: &[Instruction],
    loop_entry: &LoopEntry,
    arch: &str,
    _arguments: &BTreeSet<String>,
) -> PValue {
    let body: Vec<&Instruction> = instructions
        .iter()
        .filter(|i| loop_entry.start <= i.address && i.address <= loop_entry.end)
        .collect();
    let mut written_in_loop: BTreeSet<String> = BTreeSet::new();
    for instruction in &body {
        written_in_loop.extend(written_registers(instruction, arch));
    }
    let base = |bound_kind: &str,
                bound_register: PValue,
                bound_registers: Vec<PValue>,
                evidence: Vec<PValue>,
                why: &str| {
        PValue::obj(vec![
            ("start", PValue::str(format!("0x{:x}", loop_entry.start))),
            ("end", PValue::str(format!("0x{:x}", loop_entry.end))),
            ("back_edge", loop_entry.back_edge.as_json()),
            ("bound_kind", PValue::str(bound_kind)),
            ("bound_register", bound_register),
            ("bound_registers", PValue::Arr(bound_registers)),
            ("evidence", PValue::Arr(evidence)),
            ("why", PValue::str(why)),
        ])
    };
    if let Some((register, evidence)) = counter_register(&body, arch) {
        return base(
            "register",
            PValue::str(register.clone()),
            vec![PValue::str(register)],
            vec![evidence.as_json(), loop_entry.back_edge.as_json()],
            "the back-edge tests a register counter stepped by an immediate",
        );
    }
    let compares: Vec<&Instruction> = body
        .iter()
        .copied()
        .filter(|i| is_compare(&i.mnemonic, arch))
        .collect();
    let mut register_bounds: Vec<String> = Vec::new();
    let mut immediate_evidence: Vec<PValue> = Vec::new();
    for compare in &compares {
        if has_immediate(&compare.operands, arch) {
            immediate_evidence.push(compare.as_json());
            continue;
        }
        for register in bound_register_tokens(&compare.operands, arch) {
            if !written_in_loop.contains(&register) && !register_bounds.contains(&register) {
                register_bounds.push(register);
            }
        }
    }
    if !register_bounds.is_empty() {
        let evidence: Vec<PValue> = compares
            .iter()
            .filter(|c| !has_immediate(&c.operands, arch))
            .map(|c| c.as_json())
            .collect();
        return base(
            "register",
            PValue::str(register_bounds[0].clone()),
            register_bounds
                .iter()
                .map(|r| PValue::str(r.clone()))
                .collect(),
            evidence,
            "a compare inside the loop uses a register not written in the loop",
        );
    }
    if !immediate_evidence.is_empty() {
        return base(
            "immediate",
            PValue::Null,
            Vec::new(),
            immediate_evidence,
            "only immediate compares were found inside the loop",
        );
    }
    base(
        "unknown",
        PValue::Null,
        Vec::new(),
        Vec::new(),
        "no compare or counter step in the loop decides the bound",
    )
}

fn classify_shape(
    instruction_count: usize,
    loops: usize,
    nested: usize,
    calls: usize,
) -> &'static str {
    let _ = instruction_count;
    if calls >= CALL_HEAVY_THRESHOLD {
        return "call_heavy";
    }
    if nested >= 1 {
        return "nested_loop";
    }
    if loops >= 2 {
        return "multiple_loops";
    }
    if loops == 1 {
        return "single_loop";
    }
    "straight_line"
}

fn assign_stratum(shape: &str, large: bool) -> &'static str {
    if shape == "call_heavy" {
        return "S4";
    }
    if shape == "nested_loop" || shape == "multiple_loops" || large {
        return "S3";
    }
    if shape == "single_loop" {
        return "S2";
    }
    "S1"
}

fn unique_ordered(values: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ordered = Vec::new();
    for value in values {
        if seen.insert(value.clone()) {
            ordered.push(value);
        }
    }
    ordered
}

fn call_targets(instructions: &[Instruction], arch: &str) -> Vec<String> {
    let mut targets: Vec<String> = Vec::new();
    let re = Regex::new(r"<([^>]+)>").unwrap();
    for instruction in instructions {
        if !is_call(&instruction.mnemonic, arch) {
            continue;
        }
        let target = re
            .find(&instruction.operands)
            .and_then(|m| m.group(&instruction.operands, 1))
            .unwrap_or(&instruction.operands)
            .to_string();
        targets.push(target);
    }
    unique_ordered(targets)
}

fn format_loops(loops: &[PValue]) -> String {
    loops
        .iter()
        .map(|loop_value| {
            format!(
                "[{},{}]",
                loop_value.get_str("start").unwrap_or(""),
                loop_value.get_str("end").unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse_hex(value: &str) -> u64 {
    u64::from_str_radix(value.trim_start_matches("0x"), 16).unwrap_or(0)
}

fn make_rationale(features: &PValue, stratum: &str) -> String {
    let count = features.get_i64("instruction_count").unwrap_or(0);
    let loops = features
        .get("loop_bounds")
        .and_then(PValue::as_arr)
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let calls = features.get_i64("calls").unwrap_or(0);
    if stratum == "S4" {
        let names = features
            .get("call_targets")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str())
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        return format!(
            "{calls} direct calls ({names}) require composing callee summaries; the sealed construction path has no composition rule for multiple callees, so Refuse is pre-registered."
        );
    }
    if stratum == "S3" {
        let nested = features.get_i64("nested_loop_count").unwrap_or(0);
        if nested > 0 {
            let mut inner_index: Option<usize> = None;
            for (i, loop_value) in loops.iter().enumerate() {
                let start = parse_hex(loop_value.get_str("start").unwrap_or("0"));
                let end = parse_hex(loop_value.get_str("end").unwrap_or("0"));
                let is_inner = loops.iter().enumerate().any(|(j, other)| {
                    if j == i {
                        return false;
                    }
                    let o_start = parse_hex(other.get_str("start").unwrap_or("0"));
                    let o_end = parse_hex(other.get_str("end").unwrap_or("0"));
                    o_start != start
                        && o_start <= start
                        && end <= o_end
                        && (o_start < start || end < o_end)
                });
                if is_inner {
                    inner_index = Some(i);
                    break;
                }
            }
            if let Some(inner_index) = inner_index {
                let inner = &loops[inner_index];
                let inner_start = parse_hex(inner.get_str("start").unwrap_or("0"));
                let inner_end = parse_hex(inner.get_str("end").unwrap_or("0"));
                let outer = loops
                    .iter()
                    .enumerate()
                    .find(|(j, other)| {
                        if *j == inner_index {
                            return false;
                        }
                        let o_start = parse_hex(other.get_str("start").unwrap_or("0"));
                        let o_end = parse_hex(other.get_str("end").unwrap_or("0"));
                        o_start <= inner_start && inner_end <= o_end
                    })
                    .map(|(_, v)| v)
                    .unwrap_or(inner);
                return format!(
                    "{} candidate loops with {nested} nested; inner loop [{},{}] lies inside outer [{},{}], so the nested invariant obligations are expected to remain as Residual.",
                    loops.len(),
                    inner.get_str("start").unwrap_or(""),
                    inner.get_str("end").unwrap_or(""),
                    outer.get_str("start").unwrap_or(""),
                    outer.get_str("end").unwrap_or("")
                );
            }
        }
        if loops.len() >= 2 {
            return format!(
                "{} disjoint loops ({}) with no containment; each is a separate loop obligation, so Residual is pre-registered.",
                loops.len(),
                format_loops(&loops)
            );
        }
        let loop_phrase = if loops.is_empty() {
            "with no candidate loop".to_string()
        } else {
            format!("with {} candidate loop(s)", loops.len())
        };
        return format!(
            "{count} instructions is at or above the {LARGE_INSTRUCTION_THRESHOLD} large-routine threshold {loop_phrase}; the obligation set is large, so Residual is pre-registered rather than a one-pass Close."
        );
    }
    if stratum == "S2" {
        let loop_value = loops.first();
        let bound = loop_value
            .and_then(|l| l.get_str("bound_register"))
            .map(|s| s.to_string())
            .unwrap_or_else(|| "an immediate".to_string());
        let kind = loop_value
            .and_then(|l| l.get_str("bound_kind"))
            .unwrap_or("");
        let (start, end) = loop_value
            .map(|l| {
                (
                    l.get_str("start").unwrap_or(""),
                    l.get_str("end").unwrap_or(""),
                )
            })
            .unwrap_or(("", ""));
        return format!(
            "one candidate loop [{start},{end}] with a {kind} bound ({bound}); the loop invariant obligation remains open after a single-pass attempt, so Residual is pre-registered."
        );
    }
    format!(
        "{count} instructions with no backward branch; a straight-line body has no loop obligation, so Close is plausible if the arithmetic mechanism fits."
    )
}

fn strata_document() -> PValue {
    PValue::obj(vec![
        (
            "S1",
            PValue::obj(vec![
                ("name", PValue::str("straight-line / small")),
                ("expected_outcome", PValue::str("Close")),
                (
                    "criterion",
                    PValue::str("shape == straight_line and not large"),
                ),
                (
                    "prediction",
                    PValue::str(format!(
                        "A straight-line body with no backward branch and fewer than {LARGE_INSTRUCTION_THRESHOLD} instructions has no loop obligation; closure is plausible if the arithmetic mechanism fits."
                    )),
                ),
            ]),
        ),
        (
            "S2",
            PValue::obj(vec![
                ("name", PValue::str("single loop")),
                ("expected_outcome", PValue::str("Residual")),
                (
                    "criterion",
                    PValue::str("shape == single_loop and not large"),
                ),
                (
                    "prediction",
                    PValue::str(
                        "One candidate loop leaves an invariant obligation.  The pass predicts Residual at that obligation; Close is possible only if a matching mechanism is already present.",
                    ),
                ),
            ]),
        ),
        (
            "S3",
            PValue::obj(vec![
                ("name", PValue::str("nested loop / large")),
                ("expected_outcome", PValue::str("Residual")),
                (
                    "criterion",
                    PValue::str(format!(
                        "shape in {{nested_loop, multiple_loops}} or instruction_count >= {LARGE_INSTRUCTION_THRESHOLD}"
                    )),
                ),
                (
                    "prediction",
                    PValue::str(
                        "Nested or multiple loop obligations, or a body at/above the large threshold, are expected to leave residual subgoals (Residual) rather than close in one pass; Refuse is reserved for unsupported composition.",
                    ),
                ),
            ]),
        ),
        (
            "S4",
            PValue::obj(vec![
                ("name", PValue::str("call-heavy")),
                ("expected_outcome", PValue::str("Refuse")),
                (
                    "criterion",
                    PValue::str(format!(
                        "calls >= {CALL_HEAVY_THRESHOLD}"
                    )),
                ),
                (
                    "prediction",
                    PValue::str(
                        "Two or more direct calls require composing callee summaries, which the sealed construction path does not support; Refuse is predicted.",
                    ),
                ),
            ]),
        ),
    ])
}

fn load_manifest(root: &Path) -> Result<(PValue, String), String> {
    let manifest_path = root.join("research/sealed/targets.json");
    if !manifest_path.is_file() {
        return Err(format!("manifest not found: {}", manifest_path.display()));
    }
    let raw = read_bytes(&manifest_path)?;
    let digest = sha256::hex(&raw);
    if !digest.starts_with(FROZEN_MANIFEST_PREFIX) {
        return Err(format!(
            "manifest hash {digest} does not start with frozen prefix {FROZEN_MANIFEST_PREFIX}; refusing to classify a changed target set"
        ));
    }
    let doc = crate::tools::json::parse_exact(&raw)
        .map(|doc| PValue::from_json(&doc))
        .map_err(|error| format!("manifest is not valid JSON: {error}"))?;
    Ok((doc, digest))
}

fn classify_target(root: &Path, target: &PValue, tool: &str) -> Result<PValue, String> {
    let arch = target
        .get_str("arch")
        .ok_or_else(|| "target missing arch".to_string())?
        .to_string();
    let task = target.get_str("task").unwrap_or("").to_string();
    if arch != "arm" && arch != "x86" {
        return Err(format!(
            "{task}: unknown arch {}",
            crate::tools::gov_util::py_repr(&arch)
        ));
    }
    let object_rel = target
        .get_str("object")
        .ok_or_else(|| format!("{task}: object path missing"))?
        .to_string();
    let object_path = root.join(&object_rel);
    if !object_path.is_file() {
        return Err(format!(
            "{task}: object {} is absent",
            object_path.display()
        ));
    }
    let actual_digest = sha256_file(&object_path)?;
    let expected_digest = target.get_str("object_sha256").unwrap_or("");
    if actual_digest != expected_digest {
        return Err(format!(
            "{task}: object digest {actual_digest} != manifest {expected_digest}"
        ));
    }
    let disassembly = disassemble(root, &object_path, tool, &arch)?;
    let (instructions, _symbols) = parse_disassembly(&disassembly, &arch);
    if instructions.is_empty() {
        return Err(format!("{task}: no instructions decoded"));
    }
    let loops = candidate_loops(&instructions, &arch);
    let (nested_count, max_depth) = nesting(&loops);
    let calls = instructions
        .iter()
        .filter(|i| is_call(&i.mnemonic, &arch))
        .count();
    let arguments: BTreeSet<String> = if arch == "arm" {
        (0..8).map(|i| format!("x{i}")).collect()
    } else {
        ["%rdi", "%rsi", "%rdx", "%rcx", "%r8", "%r9"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    };
    let loop_bounds: Vec<PValue> = loops
        .iter()
        .map(|loop_entry| classify_loop(&instructions, loop_entry, &arch, &arguments))
        .collect();
    let register_kinds: Vec<&str> = loop_bounds
        .iter()
        .filter_map(|l| l.get_str("bound_kind"))
        .collect();
    let bound_value = if loop_bounds.is_empty() {
        "not_applicable"
    } else if register_kinds.contains(&"register") {
        "yes"
    } else if register_kinds.contains(&"immediate") {
        "no"
    } else {
        "unknown"
    };
    let mut bound_origins: Vec<PValue> = Vec::new();
    for loop_value in &loop_bounds {
        let start = loop_value.get_str("start").unwrap_or("0").to_string();
        let end = loop_value.get_str("end").unwrap_or("0").to_string();
        if let Some(registers) = loop_value.get("bound_registers").and_then(PValue::as_arr) {
            for register_value in registers {
                let register = register_value.as_str().unwrap_or("");
                let traced = trace_origin(
                    &instructions,
                    register,
                    parse_hex(&start),
                    &arch,
                    &arguments,
                    &BTreeSet::new(),
                    0,
                );
                bound_origins.push(PValue::obj(vec![
                    (
                        "loop",
                        PValue::Arr(vec![PValue::str(start.clone()), PValue::str(end.clone())]),
                    ),
                    ("register", PValue::str(register)),
                    ("origin", PValue::str(traced.origin)),
                    ("evidence", PValue::Arr(traced.evidence)),
                ]));
            }
        }
    }
    let argument_bound = bound_origins.iter().any(|item| {
        matches!(
            item.get_str("origin"),
            Some("argument_at_entry") | Some("computed_from_argument")
        )
    });
    let (heuristic_value, heuristic_statement) = if bound_value == "yes" && argument_bound {
        (
            "yes",
            "A candidate loop bound is a register that traces to an ABI argument register at entry (directly or through a short copy/arithmetic chain); the trip count is therefore held in a parameter, not an immediate. This pass does not decide which argument is the length.",
        )
    } else if bound_value == "yes" {
        (
            "unknown",
            "A candidate loop bound is a register held outside the loop, but its origin was not traced to an ABI argument register in this pass.",
        )
    } else if bound_value == "no" {
        (
            "no",
            "Loop bounds are immediates; no register-held trip count was found.",
        )
    } else if bound_value == "unknown" {
        (
            "unknown",
            "The disassembly does not decide whether a loop bound is a register parameter.",
        )
    } else {
        (
            "not_applicable",
            "No candidate loop, so there is no loop-bound parameter.",
        )
    };
    let shape = classify_shape(instructions.len(), loops.len(), nested_count, calls);
    let large = instructions.len() >= LARGE_INSTRUCTION_THRESHOLD;
    let stratum = assign_stratum(shape, large);
    let expected = match stratum {
        "S4" => "Refuse",
        "S1" => "Close",
        _ => "Residual",
    };
    let stratum_name = match stratum {
        "S1" => "straight-line / small",
        "S2" => "single loop",
        "S3" => "nested loop / large",
        _ => "call-heavy",
    };
    let mut function_counts: BTreeMap<String, i64> = BTreeMap::new();
    for instruction in &instructions {
        let symbol = instruction
            .symbol
            .clone()
            .unwrap_or_else(|| "<no-symbol>".to_string());
        *function_counts.entry(symbol).or_insert(0) += 1;
    }
    let function_counts_pv = PValue::Obj(
        function_counts
            .iter()
            .map(|(k, v)| (k.clone(), PValue::int(*v)))
            .collect(),
    );
    let features = PValue::obj(vec![
        ("instruction_count", PValue::int(instructions.len() as i64)),
        ("function_instruction_counts", function_counts_pv),
        ("backward_branch_count", PValue::int(loops.len() as i64)),
        ("loop_count", PValue::int(loops.len() as i64)),
        ("nested_loop_count", PValue::int(nested_count as i64)),
        ("max_loop_nesting_depth", PValue::int(max_depth as i64)),
        ("calls", PValue::int(calls as i64)),
        (
            "call_targets",
            PValue::Arr(
                call_targets(&instructions, &arch)
                    .into_iter()
                    .map(PValue::str)
                    .collect(),
            ),
        ),
        ("shape", PValue::str(shape)),
        ("large", PValue::Bool(large)),
        ("loop_bound_register_parameter", PValue::str(bound_value)),
        ("loop_bounds", PValue::Arr(loop_bounds)),
        (
            "parameter_length_heuristic",
            PValue::obj(vec![
                ("value", PValue::str(heuristic_value)),
                ("statement", PValue::str(heuristic_statement)),
                ("bound_origins", PValue::Arr(bound_origins)),
            ]),
        ),
    ]);
    let rationale = make_rationale(&features, stratum);
    let command = format!(
        "{} {} {} {}",
        tool, DISASSEMBLY_FLAGS[0], DISASSEMBLY_FLAGS[1], object_rel
    );
    Ok(PValue::obj(vec![
        ("task", PValue::str(task)),
        ("arch", PValue::str(arch)),
        (
            "op",
            PValue::str(target.get_str("op").unwrap_or("").to_string()),
        ),
        (
            "family",
            PValue::str(target.get_str("family").unwrap_or("").to_string()),
        ),
        ("object", PValue::str(object_rel)),
        ("object_sha256", PValue::str(expected_digest.to_string())),
        ("object_sha256_verified", PValue::Bool(true)),
        ("disassembly_command", PValue::str(command)),
        ("features", features),
        ("stratum", PValue::str(stratum)),
        ("stratum_name", PValue::str(stratum_name)),
        ("expected_outcome", PValue::str(expected)),
        ("rationale", PValue::str(rationale)),
    ]))
}

fn build_document(root: &Path, tool: &str) -> Result<PValue, String> {
    let (manifest, digest) = load_manifest(root)?;
    let targets = match manifest.get("targets").and_then(PValue::as_arr) {
        Some(items) if items.len() == 12 => items,
        Some(items) => {
            return Err(format!(
                "manifest must contain exactly 12 targets, found {}",
                items.len()
            ))
        }
        None => return Err("manifest must contain exactly 12 targets, found none".to_string()),
    };
    let mut classified: Vec<PValue> = Vec::new();
    for target in targets {
        classified.push(classify_target(root, target, tool)?);
    }
    classified.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for name in ["S1", "S2", "S3", "S4"] {
        counts.insert(name.to_string(), 0);
    }
    for item in &classified {
        let stratum = item.get_str("stratum").unwrap_or("").to_string();
        *counts.entry(stratum).or_insert(0) += 1;
    }
    let audit = PValue::obj(vec![
        (
            "object_code_only",
            PValue::Bool(true),
        ),
        ("upstream_proofs_opened", PValue::Bool(false)),
        ("upstream_spec_content_read", PValue::Bool(false)),
        (
            "statement",
            PValue::str(
                "Every feature and outcome below was derived from the ELF object code only. The upstream .ml proof/spec files recorded in the manifest were not opened, parsed, or read; only the .o files were disassembled. Object bytes were hashed for identity. The target set was not changed.",
            ),
        ),
        ("disassembler", PValue::str(tool)),
        (
            "disassembly_flags",
            PValue::Arr(
                DISASSEMBLY_FLAGS
                    .iter()
                    .map(|f| PValue::str(*f))
                    .collect(),
            ),
        ),
    ]);
    let document = PValue::obj(vec![
        (
            "generated_by",
            PValue::str("tools/classify_sealed_targets.py"),
        ),
        (
            "preregistration_date",
            PValue::str(PREREGISTRATION_DATE),
        ),
        (
            "note",
            PValue::str(
                "The expected_outcome values are pre-registered predictions for the pilot, not claims about the engine or about any theorem.",
            ),
        ),
        (
            "manifest_path",
            PValue::str("research/sealed/targets.json"),
        ),
        ("manifest_sha256", PValue::str(digest)),
        (
            "classification_command",
            PValue::str(format!(
                "{} {} {} <object>",
                tool, DISASSEMBLY_FLAGS[0], DISASSEMBLY_FLAGS[1]
            )),
        ),
        (
            "classification_features",
            PValue::Arr(
                [
                    "instruction_count",
                    "backward_branch_count",
                    "nested_loop_count",
                    "calls",
                    "shape",
                    "large",
                    "loop_bound_register_parameter",
                    "parameter_length_heuristic",
                ]
                .iter()
                .map(|s| PValue::str(*s))
                .collect(),
            ),
        ),
        (
            "decision_rules",
            PValue::obj(vec![
                (
                    "large_instruction_threshold",
                    PValue::int(LARGE_INSTRUCTION_THRESHOLD as i64),
                ),
                (
                    "call_heavy_threshold",
                    PValue::int(CALL_HEAVY_THRESHOLD as i64),
                ),
                (
                    "shape_precedence",
                    PValue::Arr(
                        [
                            "call_heavy if calls >= threshold",
                            "nested_loop if nested_loop_count >= 1",
                            "multiple_loops if loop_count >= 2",
                            "single_loop if loop_count == 1",
                            "straight_line otherwise",
                        ]
                        .iter()
                        .map(|s| PValue::str(*s))
                        .collect(),
                    ),
                ),
                (
                    "stratum_assignment",
                    PValue::Arr(
                        [
                            "S4 if shape == call_heavy",
                            "S3 if shape in {nested_loop, multiple_loops} or large",
                            "S2 if shape == single_loop",
                            "S1 if shape == straight_line and not large",
                        ]
                        .iter()
                        .map(|s| PValue::str(*s))
                        .collect(),
                    ),
                ),
            ]),
        ),
        ("strata", strata_document()),
        (
            "stratum_counts",
            PValue::Obj(
                counts
                    .iter()
                    .map(|(k, v)| (k.clone(), PValue::int(*v)))
                    .collect(),
            ),
        ),
        ("attestation", audit),
        ("targets", PValue::Arr(classified)),
    ]);
    Ok(document)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut out = root.join("research/sealed/strata.json");
    let mut tool = DEFAULT_DISASSEMBLER.to_string();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("classify_sealed_targets: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "--disassembler" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("classify_sealed_targets: error: --disassembler requires a value");
                    return 2;
                }
                tool = argv[i].clone();
            }
            "-h" | "--help" => {
                println!("usage: classify_sealed_targets [-h] [--out OUT] [--disassembler TOOL]");
                return 0;
            }
            other => {
                eprintln!("classify_sealed_targets: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let document = match build_document(&root, &tool) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("classify_sealed_targets: {error}");
            return 2;
        }
    };
    let text = json_indent2_sorted(&document);
    if let Some(parent) = out.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Err(error) = fs::write(&out, text.as_bytes()) {
        eprintln!("classify_sealed_targets: {error}");
        return 2;
    }
    let displayed = if out.is_absolute() {
        let real = crate::tools::gov_util::realpath_py(&out);
        let root_real = crate::tools::gov_util::realpath_py(&root);
        match real.strip_prefix(&root_real) {
            Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
            Err(_) => out.to_string_lossy().into_owned(),
        }
    } else {
        out.to_string_lossy().replace('\\', "/")
    };
    println!("wrote {displayed}");
    let counts = document.get("stratum_counts");
    let summary = ["S1", "S2", "S3", "S4"]
        .iter()
        .map(|name| {
            format!(
                "{name}={}",
                counts.and_then(|c| c.get_i64(name)).unwrap_or(0)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    println!("stratum counts: {summary}");
    if let Some(targets) = document.get("targets").and_then(PValue::as_arr) {
        for target in targets {
            let features = target.get("features");
            let shape = features.and_then(|f| f.get_str("shape")).unwrap_or("");
            let n = features
                .and_then(|f| f.get_i64("instruction_count"))
                .unwrap_or(0);
            let loops = features.and_then(|f| f.get_i64("loop_count")).unwrap_or(0);
            let nested = features
                .and_then(|f| f.get_i64("nested_loop_count"))
                .unwrap_or(0);
            let calls = features.and_then(|f| f.get_i64("calls")).unwrap_or(0);
            let outcome = target.get_str("expected_outcome").unwrap_or("");
            println!(
                "  {} {:<8} {} ({shape}, n={n}, loops={loops}, nested={nested}, calls={calls})",
                target.get_str("stratum").unwrap_or(""),
                outcome,
                target.get_str("task").unwrap_or("")
            );
        }
    }
    0
}
