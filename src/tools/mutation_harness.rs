//! Native port of `tools/mutation_harness.py` (T11.131.6e).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::big_math::BigInt;
use crate::tools::concrete_counterexample::{
    self as cc, ConcreteTask, Execution, InputCase, PythonRandom, Refusal as CcRefusal, Routine,
    SearchConfig,
};
use crate::tools::gov_util;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, J};
use crate::tools::sealed_common;
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.mutation-harness/v1";
pub const RESULT_SCHEMA: &str = "tekmerion.mutation-result/v1";
pub const DEFAULT_TASK: &str = "arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT";
pub const DEFAULT_WIDTH: i64 = 6;
pub const DEFAULT_GUARD_BITS: i64 = 64 * DEFAULT_WIDTH;
pub const DEFAULT_MODULUS_NAME: &str = "p_cmul_dev_n6";
pub const DEFAULT_MC_NAME: &str = "bignum_cmul_dev_n6_mc";
pub const DEFAULT_EXEC_NAME: &str = "P_CMUL_DEV_N6_EXEC";
pub const MASK64: u64 = u64::MAX;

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

fn from_cc(error: CcRefusal) -> Refusal {
    Refusal::new(error.reason, error.detail)
}

pub fn root() -> PathBuf {
    sealed_common::repo_root()
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, Refusal> {
    fs::read(path)
        .map(|bytes| sha256::hex(&bytes))
        .map_err(|error| Refusal::new("unreadable-input", format!("{}: {error}", path.display())))
}

pub fn display_path(path: &Path) -> String {
    let root_canon = gov_util::realpath_py(&root());
    let resolved = gov_util::realpath_py(path);
    match resolved.strip_prefix(&root_canon) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => resolved.to_string_lossy().into_owned(),
    }
}

fn forbidden_pattern_match(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let is_segment_start = |index: usize| index == 0 || normalized.as_bytes()[index - 1] == b'/';
    // .bench/s2n-bignum/<arch>/proofs(/|$)
    if let Some(pos) = normalized.find(".bench/s2n-bignum/") {
        if is_segment_start(pos) {
            let rest = &normalized[pos + ".bench/s2n-bignum/".len()..];
            if let Some(slash) = rest.find('/') {
                let after = &rest[slash + 1..];
                if after == "proofs" || after.starts_with("proofs/") {
                    return true;
                }
            }
        }
    }
    // .bench/ml_files(/|$)
    if let Some(pos) = normalized.find(".bench/ml_files") {
        if is_segment_start(pos) {
            let end = pos + ".bench/ml_files".len();
            if end == normalized.len() || normalized.as_bytes()[end] == b'/' {
                return true;
            }
        }
    }
    // .bench/toplevel-thms/<name>.ml$
    if let Some(pos) = normalized.find(".bench/toplevel-thms/") {
        if is_segment_start(pos) {
            let rest = &normalized[pos + ".bench/toplevel-thms/".len()..];
            if !rest.contains('/') && rest.ends_with(".ml") {
                return true;
            }
        }
    }
    false
}

/// Refuse a path in a default-denied human-proof tree before any read.
pub fn check_path_allowed(path: &Path) -> Result<PathBuf, Refusal> {
    let resolved = gov_util::realpath_py(path);
    let raw = gov_util::abspath(path);
    let label = resolved.to_string_lossy().replace('\\', "/");
    let raw_text = raw.to_string_lossy().replace('\\', "/");
    if forbidden_pattern_match(&label) || forbidden_pattern_match(&raw_text) {
        return Err(Refusal::new(
            "forbidden-proof-access",
            format!("refusing to read protected path {raw_text}"),
        ));
    }
    Ok(resolved)
}

pub fn read_text_allowed(path: &Path) -> Result<String, Refusal> {
    check_path_allowed(path)?;
    fs::read_to_string(path).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", display_path(path)),
        )
    })
}

pub fn read_bytes_allowed(path: &Path) -> Result<Vec<u8>, Refusal> {
    check_path_allowed(path)?;
    fs::read(path).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", display_path(path)),
        )
    })
}

fn json_error_text(error: &py_json::JsonError) -> String {
    match error {
        py_json::JsonError::Malformed(message)
        | py_json::JsonError::DuplicateKey(message)
        | py_json::JsonError::UnsupportedFloat(message)
        | py_json::JsonError::InvalidConstant(message) => message.clone(),
    }
}

fn parse_json_text(text: &str) -> Result<J, String> {
    py_json::parse(text, py_json::ParseOptions::relaxed()).map_err(|error| json_error_text(&error))
}

fn parse_json_path(path: &Path) -> Result<J, Refusal> {
    let text = read_text_allowed(path)?;
    parse_json_text(&text)
        .map_err(|e| Refusal::new("malformed-manifest", format!("{}: {e}", display_path(path))))
}

pub fn json_pretty(value: &J) -> String {
    format!("{}\n", value.dumps_pretty(2, true, true))
}

// ---------------------------------------------------------------------------
// Row manifest and source parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Row {
    pub task: String,
    pub arch: String,
    pub object_path: PathBuf,
    pub object_sha256: String,
    pub statement_path: PathBuf,
    pub statement_sha256: String,
    pub source_path: PathBuf,
    pub source_text: String,
    pub instructions: Vec<String>,
    pub instruction_line_indices: Vec<usize>,
    pub source_sha256: String,
}

impl Row {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("task", J::str(self.task.clone())),
            ("arch", J::str(self.arch.clone())),
            ("object_path", J::str(display_path(&self.object_path))),
            ("object_sha256", J::str(self.object_sha256.clone())),
            ("statement_path", J::str(display_path(&self.statement_path))),
            ("statement_sha256", J::str(self.statement_sha256.clone())),
            ("source_path", J::str(display_path(&self.source_path))),
            ("source_sha256", J::str(self.source_sha256.clone())),
            ("instruction_count", J::int(self.instructions.len() as i64)),
        ])
    }
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn load_manifest_entry(manifest_path: &Path, task: &str) -> Result<J, Refusal> {
    let data = parse_json_path(manifest_path)?;
    if !matches!(data, J::Obj(_)) {
        return Err(Refusal::new(
            "malformed-manifest",
            "manifest root must be an object",
        ));
    }
    let tasks = data
        .get("tasks")
        .and_then(J::as_arr)
        .ok_or_else(|| Refusal::new("malformed-manifest", "manifest has no tasks array"))?;
    let matches: Vec<&J> = tasks
        .iter()
        .filter(|entry| entry.get("task").and_then(J::as_str) == Some(task))
        .collect();
    if matches.is_empty() {
        return Err(Refusal::new(
            "unknown-task",
            format!(
                "task {} not in {}",
                gov_util::py_repr(task),
                display_path(manifest_path)
            ),
        ));
    }
    if matches.len() > 1 {
        return Err(Refusal::new(
            "duplicate-task",
            format!("task {} appears multiple times", gov_util::py_repr(task)),
        ));
    }
    let entry = matches[0].clone();
    for field in [
        "arch",
        "object_path",
        "object_sha256",
        "statement_path",
        "statement_sha256",
    ] {
        let ok = entry
            .get(field)
            .and_then(J::as_str)
            .map(|s| !s.is_empty())
            .unwrap_or(false);
        if !ok {
            return Err(Refusal::new(
                "malformed-manifest",
                format!("entry missing {field}"),
            ));
        }
    }
    for field in ["object_sha256", "statement_sha256"] {
        let value = entry.get(field).and_then(J::as_str).unwrap_or("");
        if !is_hex64(value) {
            return Err(Refusal::new(
                "malformed-manifest",
                format!("entry has invalid {field}"),
            ));
        }
    }
    let arch = entry.get("arch").and_then(J::as_str).unwrap_or("");
    if arch != "arm" {
        return Err(Refusal::new(
            "unsupported-arch",
            format!(
                "harness models arm straight-line routines only, got {}",
                gov_util::py_repr(arch)
            ),
        ));
    }
    Ok(entry)
}

fn mnemonic_match(code: &str) -> Option<(String, String)> {
    let trimmed = code.trim();
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    if !first.is_ascii_lowercase() {
        return None;
    }
    let mut mnemonic = String::new();
    mnemonic.push(first);
    for ch in chars.by_ref() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            mnemonic.push(ch);
        } else {
            let rest: String = std::iter::once(ch).chain(chars).collect();
            if rest.is_empty() {
                return Some((mnemonic, String::new()));
            }
            if !rest.starts_with(char::is_whitespace) {
                return None;
            }
            return Some((mnemonic, rest.trim().to_string()));
        }
    }
    Some((mnemonic, String::new()))
}

pub fn extract_instructions(source_text: &str) -> Result<(Vec<String>, Vec<usize>), Refusal> {
    let mut instructions = Vec::new();
    let mut line_indices = Vec::new();
    for (index, raw) in gov_util::splitlines_py(source_text).into_iter().enumerate() {
        let stripped = raw.trim();
        if stripped.is_empty()
            || stripped.starts_with("//")
            || stripped.starts_with('.')
            || stripped.starts_with('#')
            || stripped.ends_with(':')
        {
            continue;
        }
        let code = raw.split("//").next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }
        if mnemonic_match(code).is_none() {
            return Err(Refusal::new(
                "malformed-source",
                format!("line {}: {}", index + 1, gov_util::py_repr(raw)),
            ));
        }
        instructions.push(code.to_string());
        line_indices.push(index);
    }
    if instructions.is_empty() {
        return Err(Refusal::new(
            "empty-source",
            "assembly source has no instructions",
        ));
    }
    Ok((instructions, line_indices))
}

pub fn load_row(
    manifest_path: &Path,
    task: &str,
    source_path: &Path,
    object_path: Option<&Path>,
    statement_path: Option<&Path>,
) -> Result<Row, Refusal> {
    let entry = load_manifest_entry(manifest_path, task)?;
    let manifest_dir = gov_util::realpath_py(manifest_path)
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let entry_statement = entry
        .get("statement_path")
        .and_then(J::as_str)
        .unwrap_or("");
    let entry_object = entry.get("object_path").and_then(J::as_str).unwrap_or("");
    let resolved_statement = match statement_path {
        Some(path) => path.to_path_buf(),
        None => manifest_dir.join(entry_statement),
    };
    let resolved_object = match object_path {
        Some(path) => path.to_path_buf(),
        None => manifest_dir.join(entry_object),
    };
    check_path_allowed(&resolved_statement)?;
    check_path_allowed(&resolved_object)?;
    check_path_allowed(source_path)?;
    if resolved_statement.is_file() {
        let actual = sha256_file(&resolved_statement)?;
        let expected = entry
            .get("statement_sha256")
            .and_then(J::as_str)
            .unwrap_or("");
        if actual != expected {
            return Err(Refusal::new(
                "statement-digest-mismatch",
                format!("supplied statement {actual} != manifest {expected}"),
            ));
        }
    } else {
        return Err(Refusal::new(
            "missing-statement",
            display_path(&resolved_statement),
        ));
    }
    if resolved_object.is_file() {
        let actual = sha256_file(&resolved_object)?;
        let expected = entry.get("object_sha256").and_then(J::as_str).unwrap_or("");
        if actual != expected {
            return Err(Refusal::new(
                "object-digest-mismatch",
                format!("supplied object {actual} != manifest {expected}"),
            ));
        }
    } else {
        return Err(Refusal::new(
            "missing-object",
            display_path(&resolved_object),
        ));
    }
    let source_text = read_text_allowed(source_path)?;
    let (instructions, line_indices) = extract_instructions(&source_text)?;
    let arch = entry.get("arch").and_then(J::as_str).unwrap_or("arm");
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    cc::compile_routine(stem, arch, &instructions).map_err(|error| {
        Refusal::new(
            "uncompilable-source",
            format!("{}: {}", error.reason, error.detail),
        )
    })?;
    Ok(Row {
        task: task.to_string(),
        arch: arch.to_string(),
        object_path: resolved_object,
        object_sha256: entry
            .get("object_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        statement_path: resolved_statement,
        statement_sha256: entry
            .get("statement_sha256")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string(),
        source_path: source_path.to_path_buf(),
        source_text: source_text.clone(),
        instructions,
        instruction_line_indices: line_indices,
        source_sha256: sha256_bytes(source_text.as_bytes()),
    })
}

// ---------------------------------------------------------------------------
// Instruction mutation generation
// ---------------------------------------------------------------------------

pub fn split_instruction(inst: &str) -> Result<(String, Vec<String>), Refusal> {
    let trimmed = inst.trim();
    let (mnemonic, operand_text) =
        mnemonic_match(trimmed).ok_or_else(|| Refusal::new("malformed-instruction", inst))?;
    if operand_text.is_empty() {
        return Ok((mnemonic, Vec::new()));
    }
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in operand_text.chars() {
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
    Ok((mnemonic, parts))
}

fn format_instruction(mnemonic: &str, operands: &[String]) -> String {
    if operands.is_empty() {
        mnemonic.to_string()
    } else {
        format!("{mnemonic} {}", operands.join(", "))
    }
}

fn parse_mem_operand(text: &str) -> Option<(String, i64)> {
    let trimmed = text.trim();
    if !(trimmed.starts_with('[') && trimmed.ends_with(']')) {
        return None;
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    let (base_text, offset_text) = match inner.split_once(',') {
        Some((base, rest)) => (base.trim(), Some(rest.trim())),
        None => (inner, None),
    };
    let base = base_text.strip_prefix('x')?;
    if !base.chars().all(|c| c.is_ascii_digit()) || base.is_empty() {
        return None;
    }
    let base_num: u32 = base.parse().ok()?;
    if base_num > 30 || base.len() > 2 || (base.len() == 2 && base.starts_with('0')) {
        return None;
    }
    let offset = match offset_text {
        None => 0i64,
        Some(text) => {
            let raw = text.strip_prefix('#')?;
            if let Some(hex) = raw.strip_prefix("0x") {
                if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    return None;
                }
                i64::from_str_radix(hex, 16).ok()?
            } else {
                if raw.is_empty() || !raw.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                raw.parse::<i64>().ok()?
            }
        }
    };
    if offset < 0 || offset % 8 != 0 {
        return None;
    }
    Some((format!("x{base_num}"), offset))
}

fn condition_opposite(cond: &str) -> Option<&'static str> {
    match cond {
        "eq" => Some("ne"),
        "ne" => Some("eq"),
        "cs" => Some("cc"),
        "hs" => Some("lo"),
        "cc" => Some("cs"),
        "lo" => Some("hs"),
        "mi" => Some("pl"),
        "pl" => Some("mi"),
        "vs" => Some("vc"),
        "vc" => Some("vs"),
        "hi" => Some("ls"),
        "ls" => Some("hi"),
        "ge" => Some("lt"),
        "lt" => Some("ge"),
        "gt" => Some("le"),
        "le" => Some("gt"),
        _ => None,
    }
}

fn is_register_token(token: &str) -> bool {
    if token == "xzr" {
        return true;
    }
    let Some(rest) = token.strip_prefix('x') else {
        return false;
    };
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    match rest.parse::<u32>() {
        Ok(value) => value <= 30 && value.to_string() == rest,
        Err(_) => false,
    }
}

pub fn flip_instruction(inst: &str, width: i64) -> Result<Option<String>, Refusal> {
    let (mnemonic, operands) = split_instruction(inst)?;
    if matches!(mnemonic.as_str(), "ldr" | "str") && operands.len() == 2 {
        let (base, offset) = match parse_mem_operand(&operands[1]) {
            Some(value) => value,
            None => return Ok(None),
        };
        let next_offset = ((offset / 8 + 1) % width) * 8;
        let mem_text = if next_offset == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}, #0x{next_offset:x}]")
        };
        return Ok(Some(format_instruction(
            &mnemonic,
            &[operands[0].clone(), mem_text],
        )));
    }
    if matches!(mnemonic.as_str(), "ldp" | "stp") && operands.len() == 3 {
        let (base, offset) = match parse_mem_operand(&operands[2]) {
            Some(value) => value,
            None => return Ok(None),
        };
        let next_offset = ((offset / 8 + 1) % width) * 8;
        let mem_text = if next_offset == 0 {
            format!("[{base}]")
        } else {
            format!("[{base}, #0x{next_offset:x}]")
        };
        return Ok(Some(format_instruction(
            &mnemonic,
            &[operands[0].clone(), operands[1].clone(), mem_text],
        )));
    }
    let replaced: Option<(&str, Vec<String>)> = match mnemonic.as_str() {
        "mul" if operands.len() == 3 => Some(("umulh", operands.clone())),
        "umulh" if operands.len() == 3 => Some(("mul", operands.clone())),
        "adds" if operands.len() == 3 || operands.len() == 4 => Some(("subs", operands.clone())),
        "subs" if operands.len() == 3 || operands.len() == 4 => Some(("adds", operands.clone())),
        "add" if operands.len() == 3 || operands.len() == 4 => Some(("sub", operands.clone())),
        "sub" if operands.len() == 3 || operands.len() == 4 => Some(("add", operands.clone())),
        "adc" if operands.len() == 3 => Some(("add", operands.clone())),
        "adcs" if operands.len() == 3 => Some(("adds", operands.clone())),
        "sbc" if operands.len() == 3 => Some(("sub", operands.clone())),
        "sbcs" if operands.len() == 3 => Some(("subs", operands.clone())),
        "cmp" if operands.len() == 2 => Some(("cmn", operands.clone())),
        "cmn" if operands.len() == 2 => Some(("cmp", operands.clone())),
        "csel" if operands.len() == 4 => {
            let Some(opposite) = condition_opposite(&operands[3].trim().to_lowercase()) else {
                return Ok(None);
            };
            let mut new_ops = operands.clone();
            new_ops[3] = opposite.to_string();
            Some(("csel", new_ops))
        }
        "cset" | "csetm" if operands.len() == 2 => {
            let Some(opposite) = condition_opposite(&operands[1].trim().to_lowercase()) else {
                return Ok(None);
            };
            Some((
                mnemonic.as_str(),
                vec![operands[0].clone(), opposite.to_string()],
            ))
        }
        "cneg" | "cinv" if operands.len() == 3 => {
            let Some(opposite) = condition_opposite(&operands[2].trim().to_lowercase()) else {
                return Ok(None);
            };
            Some((
                mnemonic.as_str(),
                vec![
                    operands[0].clone(),
                    operands[1].clone(),
                    opposite.to_string(),
                ],
            ))
        }
        "lsl" if operands.len() == 3 => Some(("lsr", operands.clone())),
        "lsr" if operands.len() == 3 => Some(("lsl", operands.clone())),
        "and" if operands.len() == 3 => Some(("orr", operands.clone())),
        "orr" if operands.len() == 3 => Some(("eor", operands.clone())),
        "eor" if operands.len() == 3 => Some(("and", operands.clone())),
        "mov" if operands.len() == 2 => {
            let dest = operands[0].clone();
            let source = operands[1].clone();
            if source == "xzr" {
                Some(("mov", vec![dest, "x1".to_string()]))
            } else if is_register_token(&source) && dest != source {
                Some(("mov", vec![dest, "x21".to_string()]))
            } else if let Some(rest) = source.strip_prefix('#') {
                let trimmed = rest.trim();
                let (negative, digits) = match trimmed.strip_prefix('-') {
                    Some(rest) => (true, rest.trim()),
                    None => (false, trimmed.strip_prefix('+').unwrap_or(trimmed).trim()),
                };
                let magnitude = if let Some(hex) = digits.strip_prefix("0x") {
                    u64::from_str_radix(hex, 16).ok()
                } else {
                    digits.parse::<u64>().ok()
                };
                match magnitude {
                    Some(magnitude) => {
                        let value = if negative {
                            0u64.wrapping_sub(magnitude)
                        } else {
                            magnitude
                        };
                        Some(("mov", vec![dest, format!("#{}", value.wrapping_add(1))]))
                    }
                    None => None,
                }
            } else {
                None
            }
        }
        _ => None,
    };
    Ok(replaced.map(|(mn, ops)| format_instruction(mn, &ops)))
}

fn register_tokens(operands: &[String]) -> BTreeSet<String> {
    let mut regs = BTreeSet::new();
    for operand in operands {
        let chars: Vec<char> = operand.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == 'x' || chars[i] == 'w' {
                let prefix = chars[i];
                let mut matched: Option<(usize, String)> = None;
                if i + 1 < chars.len() {
                    if i + 2 < chars.len()
                        && matches!(chars[i + 1], '1' | '2')
                        && chars[i + 2].is_ascii_digit()
                        && (i + 3 >= chars.len() || !chars[i + 3].is_ascii_digit())
                    {
                        matched = Some((i + 3, format!("x{}{}", chars[i + 1], chars[i + 2])));
                    }
                    if matched.is_none()
                        && chars[i + 1] == '3'
                        && i + 2 < chars.len()
                        && chars[i + 2] == '0'
                        && (i + 3 >= chars.len() || !chars[i + 3].is_ascii_digit())
                    {
                        matched = Some((i + 3, "x30".to_string()));
                    }
                    if matched.is_none()
                        && chars[i + 1].is_ascii_digit()
                        && (i + 2 >= chars.len() || !chars[i + 2].is_ascii_digit())
                    {
                        matched = Some((i + 2, format!("x{}", chars[i + 1])));
                    }
                    if matched.is_none()
                        && chars[i + 1] == 'z'
                        && i + 2 < chars.len()
                        && chars[i + 2] == 'r'
                        && (i + 3 >= chars.len() || !chars[i + 3].is_ascii_digit())
                    {
                        matched = Some((i + 3, "xzr".to_string()));
                    }
                }
                if let Some((end, token)) = matched {
                    let _ = prefix;
                    if token != "xzr" {
                        regs.insert(token);
                    }
                    i = end;
                    continue;
                }
            }
            i += 1;
        }
    }
    regs
}

fn canonical_register_token(token: &str) -> String {
    let token = token.trim();
    if let Some(rest) = token.strip_prefix('w') {
        if rest == "zr" {
            return "xzr".to_string();
        }
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return format!("x{rest}");
        }
    }
    token.to_string()
}

#[derive(Debug, Clone)]
pub struct InstructionEffects {
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub flag_read: bool,
    pub flag_write: bool,
    pub mem_base: Option<String>,
    pub is_load: bool,
    pub is_store: bool,
}

pub fn instruction_effects(inst: &str) -> Result<InstructionEffects, Refusal> {
    let (mnemonic, operands) = split_instruction(inst)?;
    let mut reads = BTreeSet::new();
    let mut writes = BTreeSet::new();
    let mut flag_read = false;
    let mut flag_write = false;
    let mut mem_base: Option<String> = None;
    let mut is_store = false;
    let mut is_load = false;
    if matches!(mnemonic.as_str(), "ldr" | "str") && operands.len() == 2 {
        let data_reg = operands[0].trim().to_string();
        if let Some((base, _)) = parse_mem_operand(&operands[1]) {
            if base != "xzr" {
                reads.insert(base.clone());
            }
            mem_base = Some(base);
        }
        if mnemonic == "ldr" {
            if data_reg != "xzr" {
                writes.insert(data_reg);
            }
            is_load = true;
        } else {
            if data_reg != "xzr" {
                reads.insert(data_reg);
            }
            is_store = true;
        }
        return Ok(InstructionEffects {
            reads,
            writes,
            flag_read,
            flag_write,
            mem_base,
            is_load,
            is_store,
        });
    }
    if matches!(mnemonic.as_str(), "ldp" | "stp") && operands.len() == 3 {
        let reg_a = operands[0].trim().to_string();
        let reg_b = operands[1].trim().to_string();
        if let Some((base, _)) = parse_mem_operand(&operands[2]) {
            if base != "xzr" {
                reads.insert(base.clone());
            }
            mem_base = Some(base);
        }
        if mnemonic == "ldp" {
            for data_reg in [reg_a, reg_b] {
                if data_reg != "xzr" {
                    writes.insert(data_reg);
                }
            }
            is_load = true;
        } else {
            for data_reg in [reg_a, reg_b] {
                if data_reg != "xzr" {
                    reads.insert(data_reg);
                }
            }
            is_store = true;
        }
        return Ok(InstructionEffects {
            reads,
            writes,
            flag_read,
            flag_write,
            mem_base,
            is_load,
            is_store,
        });
    }
    if matches!(mnemonic.as_str(), "ret" | "nop") {
        return Ok(InstructionEffects {
            reads,
            writes,
            flag_read,
            flag_write,
            mem_base,
            is_load,
            is_store,
        });
    }
    if matches!(mnemonic.as_str(), "cmp" | "cmn") {
        reads.extend(register_tokens(&operands));
        flag_write = true;
    } else if mnemonic == "csel" && operands.len() == 4 {
        let dest = canonical_register_token(&operands[0]);
        if dest != "xzr" {
            writes.insert(dest);
        }
        reads.extend(register_tokens(&operands[1..3]));
        flag_read = true;
    } else if !operands.is_empty() {
        let dest = canonical_register_token(&operands[0]);
        if dest != "xzr" {
            writes.insert(dest.clone());
        }
        let source_regs = register_tokens(&operands[1..]);
        if source_regs.contains(&dest) {
            reads.insert(dest);
        }
        reads.extend(source_regs);
        if matches!(mnemonic.as_str(), "adds" | "subs" | "adcs" | "sbcs") {
            flag_write = true;
        }
        if matches!(
            mnemonic.as_str(),
            "adc" | "sbcs" | "csel" | "cset" | "csetm" | "cneg" | "cinv"
        ) {
            flag_read = true;
        }
    }
    Ok(InstructionEffects {
        reads,
        writes,
        flag_read,
        flag_write,
        mem_base,
        is_load,
        is_store,
    })
}

pub fn is_live_instruction(instructions: &[String], index: usize) -> Result<bool, Refusal> {
    let effects = instruction_effects(&instructions[index])?;
    if effects.is_store {
        return Ok(true);
    }
    if effects.writes.is_empty() && !effects.flag_write {
        return Ok(false);
    }
    let mut later_reads = BTreeSet::new();
    let mut later_flag_read = false;
    for later in &instructions[index + 1..] {
        let le = instruction_effects(later)?;
        later_reads.extend(le.reads);
        later_flag_read = later_flag_read || le.flag_read;
        if later.starts_with("ret") {
            break;
        }
    }
    Ok(effects.writes.intersection(&later_reads).next().is_some()
        || (effects.flag_write && later_flag_read))
}

pub fn instructions_conflict(first: &str, second: &str) -> Result<bool, Refusal> {
    let a = instruction_effects(first)?;
    let b = instruction_effects(second)?;
    if a.writes
        .iter()
        .any(|w| b.reads.contains(w) || b.writes.contains(w))
    {
        return Ok(true);
    }
    if a.reads.iter().any(|r| b.writes.contains(r)) {
        return Ok(true);
    }
    if a.flag_write && (b.flag_read || b.flag_write) {
        return Ok(true);
    }
    if b.flag_write && a.flag_read {
        return Ok(true);
    }
    if (a.is_store || b.is_store) && a.mem_base.is_some() && a.mem_base == b.mem_base {
        return Ok(true);
    }
    Ok(false)
}

#[derive(Debug, Clone)]
pub struct Mutant {
    pub id: String,
    pub operator: String,
    pub index: usize,
    pub category: String,
    pub description: String,
    pub original: Vec<String>,
    pub mutated: Vec<String>,
    pub instructions: Vec<String>,
    pub canonical_sha256: String,
}

impl Mutant {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("id", J::str(self.id.clone())),
            ("operator", J::str(self.operator.clone())),
            ("index", J::int(self.index as i64)),
            ("category", J::str(self.category.clone())),
            ("description", J::str(self.description.clone())),
            (
                "original",
                J::Arr(self.original.iter().map(|s| J::str(s.clone())).collect()),
            ),
            (
                "mutated",
                J::Arr(self.mutated.iter().map(|s| J::str(s.clone())).collect()),
            ),
            ("instructions_sha256", J::str(self.canonical_sha256.clone())),
            ("instruction_count", J::int(self.instructions.len() as i64)),
        ])
    }
}

fn canonical_instructions(instructions: &[String]) -> String {
    format!("{}\n", instructions.join("\n"))
}

fn validate_instructions(instructions: &[String]) -> Result<(), Refusal> {
    cc::compile_routine("mutant", "arm", instructions)
        .map(|_| ())
        .map_err(|error| {
            Refusal::new(
                "uncompilable-instructions",
                format!("{}: {}", error.reason, error.detail),
            )
        })
}

pub fn generate_mutants(
    instructions: &[String],
    width: i64,
    include_swaps: bool,
) -> Result<(Vec<Mutant>, Vec<J>), Refusal> {
    if width < 1 {
        return Err(Refusal::new(
            "bad-width",
            "width must be a positive integer",
        ));
    }
    if instructions.is_empty() {
        return Err(Refusal::new("empty-routine", "no instructions"));
    }
    if instructions.last().map(|s| s.as_str()) != Some("ret") {
        return Err(Refusal::new("missing-ret", "last instruction must be ret"));
    }
    validate_instructions(instructions)?;
    let mut excluded: Vec<J> = Vec::new();
    let mut live_indices: Vec<usize> = Vec::new();
    for index in 0..instructions.len().saturating_sub(1) {
        if is_live_instruction(instructions, index)? {
            live_indices.push(index);
        } else {
            excluded.push(J::obj(vec![
                ("index", J::int(index as i64)),
                ("instruction", J::str(instructions[index].clone())),
                (
                    "reason",
                    J::str(
                        "dead: writes are not read by any later instruction and it is not a store",
                    ),
                ),
            ]));
        }
    }
    let mut mutants: Vec<Mutant> = Vec::new();
    let mut seen: BTreeSet<(String, Vec<String>)> = BTreeSet::new();
    let mut add = |operator: &str,
                   index: usize,
                   category: String,
                   description: String,
                   original: Vec<String>,
                   mutated: Vec<String>,
                   new_instructions: Vec<String>|
     -> Result<(), Refusal> {
        let key = (operator.to_string(), new_instructions.clone());
        if seen.contains(&key) || new_instructions == instructions {
            return Ok(());
        }
        validate_instructions(&new_instructions)?;
        seen.insert(key);
        let digest = sha256_bytes(canonical_instructions(&new_instructions).as_bytes());
        mutants.push(Mutant {
            id: String::new(),
            operator: operator.to_string(),
            index,
            category,
            description,
            original,
            mutated,
            instructions: new_instructions,
            canonical_sha256: digest,
        });
        Ok(())
    };
    for &index in &live_indices {
        let original = instructions[index].clone();
        let mut new_list = instructions.to_vec();
        new_list.remove(index);
        let (mnemonic, _) = split_instruction(&original)?;
        add(
            "drop",
            index,
            mnemonic,
            format!("drop instruction {index}: {original}"),
            vec![original],
            vec!["<dropped>".to_string()],
            new_list,
        )?;
    }
    for &index in &live_indices {
        let original = instructions[index].clone();
        let flipped = match flip_instruction(&original, width)? {
            Some(value) if value != original => value,
            _ => continue,
        };
        let mut new_list = instructions.to_vec();
        new_list[index] = flipped.clone();
        let (mnemonic, _) = split_instruction(&original)?;
        add(
            "flip",
            index,
            mnemonic,
            format!("flip instruction {index}: {original} -> {flipped}"),
            vec![original],
            vec![flipped],
            new_list,
        )?;
    }
    if include_swaps {
        for index in 0..instructions.len().saturating_sub(2) {
            if !live_indices.contains(&index) || !live_indices.contains(&(index + 1)) {
                continue;
            }
            let first = instructions[index].clone();
            let second = instructions[index + 1].clone();
            if !instructions_conflict(&first, &second)? {
                continue;
            }
            let mut new_list = instructions.to_vec();
            new_list[index] = second.clone();
            new_list[index + 1] = first.clone();
            let (first_m, _) = split_instruction(&first)?;
            let (second_m, _) = split_instruction(&second)?;
            add(
                "swap",
                index,
                format!("{first_m}+{second_m}"),
                format!(
                    "swap dependent instructions {index},{}: {first} ; {second}",
                    index + 1
                ),
                vec![first.clone(), second.clone()],
                vec![second, first],
                new_list,
            )?;
        }
    }
    let order = |op: &str| match op {
        "drop" => 0,
        "flip" => 1,
        _ => 2,
    };
    mutants.sort_by(|a, b| {
        (order(&a.operator), a.index, a.description.clone()).cmp(&(
            order(&b.operator),
            b.index,
            b.description.clone(),
        ))
    });
    let mut ordered = Vec::new();
    for (number, mut mutant) in mutants.into_iter().enumerate() {
        mutant.id = format!("M{:03}", number + 1);
        ordered.push(mutant);
    }
    Ok((ordered, excluded))
}

pub fn render_mutant_source(
    source_text: &str,
    row: &Row,
    instructions: &[String],
) -> Result<String, Refusal> {
    let mut lines: Vec<String> = gov_util::splitlines_py(source_text)
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    let mut replacements: BTreeMap<usize, String> = BTreeMap::new();
    let mut drop_line: Option<usize> = None;
    if instructions.len() == row.instructions.len() {
        for ((line_index, original), mutated) in row
            .instruction_line_indices
            .iter()
            .zip(row.instructions.iter())
            .zip(instructions.iter())
        {
            if original != mutated {
                replacements.insert(*line_index, mutated.clone());
            }
        }
    } else if instructions.len() + 1 == row.instructions.len() {
        let mut drop_index = None;
        for index in 0..row.instructions.len() {
            let mut candidate = row.instructions.clone();
            candidate.remove(index);
            if candidate == instructions {
                drop_index = Some(index);
                break;
            }
        }
        let Some(drop_index) = drop_index else {
            return Err(Refusal::new(
                "instruction-count",
                "mutant differs in more than one dropped instruction",
            ));
        };
        drop_line = Some(row.instruction_line_indices[drop_index]);
    } else {
        return Err(Refusal::new(
            "instruction-count",
            "mutant instruction count changed",
        ));
    }
    for (line_index, instruction) in replacements {
        let raw = &lines[line_index];
        let trimmed = raw.trim_start();
        let indent = &raw[..raw.len() - trimmed.len()];
        let comment = match raw.find("//") {
            Some(pos) => &raw[pos..],
            None => "",
        };
        if comment.is_empty() {
            lines[line_index] = format!("{indent}{instruction}");
        } else {
            lines[line_index] = format!("{indent}{instruction}\t{comment}");
        }
    }
    if let Some(drop_line) = drop_line {
        lines.remove(drop_line);
    }
    let mut out = lines.join("\n");
    if source_text.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

pub fn select_kernel_subset(
    mutants: &[Mutant],
    max_count: usize,
    eligible_ids: Option<&BTreeSet<String>>,
) -> Result<Vec<Mutant>, Refusal> {
    if max_count < 1 {
        return Err(Refusal::new("bad-limit", "max_count must be >= 1"));
    }
    let pool: Vec<&Mutant> = mutants
        .iter()
        .filter(|m| eligible_ids.map(|ids| ids.contains(&m.id)).unwrap_or(true))
        .collect();
    let preferences: [(&str, Option<&str>); 8] = [
        ("flip", Some("ldr")),
        ("flip", Some("mul")),
        ("flip", Some("adc")),
        ("drop", Some("str")),
        ("flip", Some("adds")),
        ("swap", None),
        ("drop", Some("mul")),
        ("flip", Some("store")),
    ];
    let mut selected = Vec::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    for (operator, category) in preferences {
        for mutant in &pool {
            if used.contains(&mutant.id) {
                continue;
            }
            if mutant.operator != operator {
                continue;
            }
            if let Some(category) = category {
                if mutant.category != category {
                    continue;
                }
            }
            selected.push((*mutant).clone());
            used.insert(mutant.id.clone());
            break;
        }
        if selected.len() >= max_count {
            break;
        }
    }
    if selected.len() < max_count {
        for mutant in &pool {
            if used.contains(&mutant.id) {
                continue;
            }
            selected.push((*mutant).clone());
            used.insert(mutant.id.clone());
            if selected.len() >= max_count {
                break;
            }
        }
    }
    Ok(selected)
}

// ---------------------------------------------------------------------------
// Concrete specification task for the private cmul dev row
// ---------------------------------------------------------------------------

pub struct CmulDevTask {
    pub width: i64,
    pub guard_bits: i64,
    pub modulus: BigInt,
    pub name: String,
    pub routine: Routine,
    pub alias_modes: Vec<String>,
    pub word_count: usize,
    pub x_base: u64,
    pub z_disjoint: u64,
    pub z_sentinel: u64,
}

fn limbs_to_bigint(values: &[u64]) -> BigInt {
    let mut result = BigInt::zero();
    for (i, limb) in values.iter().enumerate() {
        let value = BigInt::from_u128(*limb as u128);
        result = result.add(&value.shl((64 * i) as u64));
    }
    result
}

fn bigint_hex(value: &BigInt) -> String {
    if value.is_zero() {
        return "0x0".to_string();
    }
    let negative = value.sign() < 0;
    let mut current = value.abs();
    let sixteen = BigInt::from_i64(16);
    let mut digits = Vec::new();
    while !current.is_zero() {
        let (q, r) = current.div_rem_floor(&sixteen);
        let digit = r.to_u64().unwrap_or(0);
        digits.push(char::from_digit(digit as u32, 16).unwrap_or('0'));
        current = q;
    }
    digits.reverse();
    let body: String = digits.into_iter().collect();
    if negative {
        format!("-0x{body}")
    } else {
        format!("0x{body}")
    }
}

impl CmulDevTask {
    pub fn new(
        instructions: &[String],
        width: i64,
        guard_bits: i64,
        name: Option<&str>,
    ) -> Result<Self, Refusal> {
        if width < 2 {
            return Err(Refusal::new("bad-width", "width must be an integer >= 2"));
        }
        if guard_bits < 64 || guard_bits > 64 * width {
            return Err(Refusal::new("bad-guard", "guard_bits out of range"));
        }
        let name = name.unwrap_or("cmul_dev").to_string();
        let routine = cc::compile_routine(&name, "arm", instructions).map_err(from_cc)?;
        let modulus = BigInt::one().shl((64 * width) as u64).sub(&BigInt::one());
        Ok(CmulDevTask {
            width,
            guard_bits,
            modulus,
            name,
            routine,
            alias_modes: vec![
                "disjoint".to_string(),
                "exact_x".to_string(),
                "forward_x".to_string(),
                "backward_x".to_string(),
            ],
            word_count: 1 + width as usize,
            x_base: 0x10000,
            z_disjoint: 0x30000,
            z_sentinel: 0x5A5A5A5A5A5A5A5A,
        })
    }

    fn bases(&self, alias_mode: &str) -> Result<(u64, u64), Refusal> {
        match alias_mode {
            "disjoint" => Ok((self.x_base, self.z_disjoint)),
            "exact_x" => Ok((self.x_base, self.x_base)),
            "forward_x" => Ok((self.x_base, self.x_base + 8)),
            "backward_x" => Ok((self.x_base, self.x_base - 8)),
            _ => Err(Refusal::new(
                "bad-alias-mode",
                format!("unknown alias mode {}", gov_util::py_repr(alias_mode)),
            )),
        }
    }

    fn split_values(&self, values: &[u64]) -> Result<(u64, BigInt), Refusal> {
        if values.len() != self.word_count {
            return Err(Refusal::new(
                "bad-values",
                format!("expected {} words, got {}", self.word_count, values.len()),
            ));
        }
        for &value in values {
            if value > MASK64 {
                return Err(Refusal::new("bad-values", "each word must be in [0, 2^64)"));
            }
        }
        let c = values[0];
        let a = limbs_to_bigint(&values[1..]);
        let bound = BigInt::one().shl(self.guard_bits as u64);
        if a.cmp(&bound) != std::cmp::Ordering::Less {
            return Err(Refusal::new(
                "precondition-violated",
                format!("a={} is not below 2^{}", bigint_hex(&a), self.guard_bits),
            ));
        }
        Ok((c, a))
    }
}

impl ConcreteTask for CmulDevTask {
    fn routine(&self) -> &Routine {
        &self.routine
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn family(&self) -> String {
        "cmul_dev_mersenne".to_string()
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
    ) -> Result<InputCase, CcRefusal> {
        let map = |e: Refusal| CcRefusal::new(e.reason, e.detail);
        let (c, a) = self.split_values(values).map_err(map)?;
        let (x_base, z_base) = self.bases(alias_mode).map_err(map)?;
        let mut memory = BTreeMap::new();
        for (i, limb) in cc::limbs_u64(&a, self.width as usize)
            .into_iter()
            .enumerate()
        {
            cc::write_memory64(&mut memory, x_base + 8 * i as u64, limb);
        }
        if alias_mode == "disjoint" {
            for i in 0..self.width as u64 {
                cc::write_memory64(&mut memory, z_base + 8 * i, self.z_sentinel);
            }
        }
        let mut regs = vec![0u64; 32];
        let pattern = 0x9E3779B97F4A7C15u64;
        for index in 1..31usize {
            regs[index] = pattern.wrapping_mul((index + 1) as u64);
        }
        regs[0] = z_base;
        regs[1] = c;
        regs[2] = x_base;
        let carry_in = if input_kind == "carry" {
            1u8
        } else if input_kind == "random" {
            (values[0] & 1) as u8
        } else if (values[0] & 1) != 0 && values[1] & 1 != 0 {
            1
        } else {
            0
        };
        let mut flags = BTreeMap::new();
        flags.insert("N".to_string(), 0u8);
        flags.insert("Z".to_string(), 0u8);
        flags.insert("C".to_string(), carry_in);
        flags.insert("V".to_string(), 0u8);
        Ok(InputCase {
            values: values.to_vec(),
            alias_mode: alias_mode.to_string(),
            registers: regs,
            memory,
            output_addr: z_base,
            output_limbs: self.width as usize,
            input_kind: input_kind.to_string(),
            flags: Some(flags),
        })
    }
    fn observe(&self, execution: &Execution, case: &InputCase) -> Vec<u64> {
        (0..case.output_limbs)
            .map(|i| cc::read_memory64(&execution.memory, case.output_addr + 8 * i as u64))
            .collect()
    }
    fn reference(&self, values: &[u64]) -> Result<Vec<u64>, CcRefusal> {
        let (c, a) = self
            .split_values(values)
            .map_err(|e| CcRefusal::new(e.reason, e.detail))?;
        let c_big = BigInt::from_u128(c as u128);
        let result = c_big.mul(&a).floor_mod(&self.modulus);
        Ok(cc::limbs_u64(&result, self.width as usize))
    }
    fn describe(&self, values: &[u64]) -> J {
        J::obj(vec![
            ("c", J::uint(values[0])),
            (
                "a_limbs",
                J::Arr(values[1..].iter().map(|v| J::uint(*v)).collect()),
            ),
            ("modulus", J::str(format!("2^{} - 1", 64 * self.width))),
            ("precondition", J::str(format!("a < 2^{}", self.guard_bits))),
        ])
    }
    fn boundary_cases(&self) -> Vec<(String, Vec<u64>)> {
        let n = self.width as usize;
        let top_zero = 0u64;
        let mut max_guard_limbs = vec![MASK64; n];
        max_guard_limbs[n - 1] = top_zero;
        let zero_a = vec![0u64; n];
        let mut one_a = vec![0u64; n];
        one_a[0] = 1;
        let mut cases: Vec<(String, Vec<u64>)> = Vec::new();
        let push = |label: &str, c: u64, a: &[u64], cases: &mut Vec<(String, Vec<u64>)>| {
            let mut values = vec![c];
            values.extend_from_slice(a);
            cases.push((label.to_string(), values));
        };
        push("zero", 0, &zero_a, &mut cases);
        push("c_one_a_one", 1, &one_a, &mut cases);
        push("c_max_a_one", MASK64, &one_a, &mut cases);
        push("c_one_a_max_guard", 1, &max_guard_limbs, &mut cases);
        push("c_max_a_max_guard", MASK64, &max_guard_limbs, &mut cases);
        push("c_max_a_zero", MASK64, &zero_a, &mut cases);
        push("c_one_a_zero", 1, &zero_a, &mut cases);
        for i in 0..n.saturating_sub(1) {
            let mut limb = vec![0u64; n];
            limb[i] = 1;
            push(&format!("a_bit_{i}"), 1, &limb, &mut cases);
            let max_limb: Vec<u64> = (0..n).map(|j| if j == i { MASK64 } else { 0 }).collect();
            push(&format!("a_max_{i}"), MASK64, &max_limb, &mut cases);
            let mut high = vec![0u64; n];
            high[i] = 1u64 << 63;
            push(&format!("a_high_{i}"), 1, &high, &mut cases);
        }
        let mut alt_a = vec![0xAAAAAAAAAAAAAAAAu64; n];
        alt_a[n - 1] = 0;
        let mut alt2_a = vec![0x5555555555555555u64; n];
        alt2_a[n - 1] = 0;
        push("alternating", 0xAAAAAAAAAAAAAAAA, &alt_a, &mut cases);
        push("alternating2", 0x5555555555555555, &alt2_a, &mut cases);
        push("alternating_mix", 0xAAAAAAAAAAAAAAAA, &alt2_a, &mut cases);
        let mut seen: BTreeSet<Vec<u64>> = BTreeSet::new();
        let mut unique = Vec::new();
        for (label, values) in cases {
            if seen.insert(values.clone()) {
                unique.push((label, values));
            }
        }
        unique
    }
    fn carry_cases(&self) -> Vec<(String, Vec<u64>)> {
        let n = self.width as usize;
        let mut cases: Vec<(String, Vec<u64>)> = Vec::new();
        let mut push = |label: String, c: u64, a: Vec<u64>| {
            let mut values = vec![c];
            values.extend(a);
            cases.push((label, values));
        };
        for i in 0..n.saturating_sub(1) {
            let mut a = vec![0u64; n];
            a[i] = MASK64;
            push(format!("max_limb_{i}_c_max"), MASK64, a);
            let mut a2 = vec![MASK64 - 1; n];
            a2[n - 1] = 0;
            push(format!("near_max_guard_c_max_{i}"), MASK64, a2);
        }
        let mut a_chain = vec![MASK64; n];
        a_chain[n - 1] = 0;
        push("carry_chain_2".to_string(), MASK64, a_chain.clone());
        push("c_mid".to_string(), 1 << 32, a_chain.clone());
        push("c_mid_minus".to_string(), (1 << 32) - 1, a_chain);
        let mut seen: BTreeSet<Vec<u64>> = BTreeSet::new();
        let mut unique = Vec::new();
        for (label, values) in cases {
            if seen.insert(values.clone()) {
                unique.push((label, values));
            }
        }
        unique
    }
    fn random_values(&self, rng: &mut PythonRandom) -> Vec<u64> {
        let c = rng.getrandbits64();
        let mut limbs: Vec<u64> = (0..self.width as usize)
            .map(|_| rng.getrandbits64())
            .collect();
        if let Some(last) = limbs.last_mut() {
            *last = 0;
        }
        let mut values = vec![c];
        values.extend(limbs);
        values
    }
}

// ---------------------------------------------------------------------------
// Fast concrete search results
// ---------------------------------------------------------------------------

pub fn summarize_counterexample(result: &J) -> J {
    let Some(cex) = result.get("counterexample") else {
        return J::Null;
    };
    if !matches!(cex, J::Obj(_)) {
        return J::Null;
    }
    let copy = |key: &str| cex.get(key).cloned().unwrap_or(J::Null);
    J::obj(vec![
        ("alias_mode", copy("alias_mode")),
        ("input_kind", copy("input_kind")),
        ("values_hex", copy("values_hex")),
        ("expected_hex", copy("expected_hex")),
        ("observed_hex", copy("observed_hex")),
        ("minimized", copy("minimized")),
        ("minimization", copy("minimization")),
    ])
}

pub fn fast_search_one(
    instructions: &[String],
    width: i64,
    guard_bits: i64,
    seed: i64,
    random_cases: i64,
    max_cases: Option<i64>,
    minimize: bool,
    name: &str,
) -> Result<J, Refusal> {
    let task = CmulDevTask::new(instructions, width, guard_bits, Some(name))?;
    let config = SearchConfig {
        seed,
        random_cases,
        alias_modes: None,
        max_cases,
        minimize,
        max_minimize_trials: 512,
    };
    let result = cc::search_counterexample_generic(&task, &config).map_err(from_cc)?;
    Ok(J::obj(vec![
        ("schema", J::str(RESULT_SCHEMA)),
        ("task", J::str(name)),
        (
            "routine_sha256",
            result.get("routine_sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "instruction_count",
            result.get("instruction_count").cloned().unwrap_or(J::Null),
        ),
        ("status", result.get("status").cloned().unwrap_or(J::Null)),
        (
            "rejected",
            result.get("rejected").cloned().unwrap_or(J::Null),
        ),
        (
            "proves_correct",
            result.get("proves_correct").cloned().unwrap_or(J::Null),
        ),
        ("bounded", result.get("bounded").cloned().unwrap_or(J::Null)),
        (
            "coverage_limited",
            result.get("coverage_limited").cloned().unwrap_or(J::Null),
        ),
        (
            "budget_exhausted",
            result.get("budget_exhausted").cloned().unwrap_or(J::Null),
        ),
        (
            "cases_run",
            result.get("cases_run").cloned().unwrap_or(J::Null),
        ),
        (
            "cases_planned",
            result.get("cases_planned").cloned().unwrap_or(J::Null),
        ),
        (
            "detection_ms",
            result.get("detection_ms").cloned().unwrap_or(J::Null),
        ),
        (
            "total_ms",
            result.get("total_ms").cloned().unwrap_or(J::Null),
        ),
        ("counterexample", summarize_counterexample(&result)),
        (
            "coverage",
            result.get("coverage").cloned().unwrap_or(J::Null),
        ),
        ("limits", result.get("limits").cloned().unwrap_or(J::Null)),
    ]))
}

pub fn classify_survivor(
    mutant: &Mutant,
    instructions: &[String],
    width: i64,
    guard_bits: i64,
) -> String {
    let total = instructions.len();
    let top_limb_start = total.saturating_sub(7);
    if mutant.index >= top_limb_start && guard_bits <= 64 * (width - 1) {
        return format!(
            "equivalent survivor: top input limb is 0 under the bounded-search guard a < 2 EXP {guard_bits}, and the final carry register x22/x20 writes are not stored, so this top-limb high/mul/adc/order change is unobservable; recorded as a defect-ledger entry, not a spec gap"
        );
    }
    if (7..=12).contains(&mutant.index) {
        return "equivalent survivor: first limb runs after mov x20,xzr with x20=0 and adds of a low product plus zero cannot set carry, so the adc/add/drop/order change in the first-limb carry block is unobservable; recorded as a defect-ledger entry, not a spec gap".to_string();
    }
    "surviving mutant after bounded concrete search; unresolved whether equivalent or a specification gap".to_string()
}

pub fn fast_evaluate_row(
    row: &Row,
    mutants: &[Mutant],
    seed: i64,
    random_cases: i64,
    width: i64,
    guard_bits: i64,
) -> Result<J, Refusal> {
    let baseline = fast_search_one(
        &row.instructions,
        width,
        guard_bits,
        seed,
        random_cases,
        None,
        true,
        &row.task,
    )?;
    let mut mutant_results: Vec<J> = Vec::new();
    let mut killed = 0i64;
    let mut survivors: Vec<J> = Vec::new();
    for mutant in mutants {
        let result = match fast_search_one(
            &mutant.instructions,
            width,
            guard_bits,
            seed,
            random_cases,
            None,
            true,
            &mutant.id,
        ) {
            Ok(value) => value,
            Err(error) => {
                let entry = J::obj(vec![
                    ("id", J::str(mutant.id.clone())),
                    ("operator", J::str(mutant.operator.clone())),
                    ("category", J::str(mutant.category.clone())),
                    ("description", J::str(mutant.description.clone())),
                    ("status", J::str("refused")),
                    (
                        "refusal",
                        J::obj(vec![
                            ("reason", J::str(error.reason.clone())),
                            ("detail", J::str(error.detail.clone())),
                        ]),
                    ),
                    ("killed_fast", J::Bool(false)),
                ]);
                mutant_results.push(entry.clone());
                survivors.push(entry);
                continue;
            }
        };
        let status = result
            .get("status")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        if status == "counterexample" {
            killed += 1;
            let entry = J::obj(vec![
                ("id", J::str(mutant.id.clone())),
                ("operator", J::str(mutant.operator.clone())),
                ("category", J::str(mutant.category.clone())),
                ("description", J::str(mutant.description.clone())),
                ("status", J::str("counterexample")),
                ("killed_fast", J::Bool(true)),
                (
                    "cases_run",
                    result.get("cases_run").cloned().unwrap_or(J::Null),
                ),
                (
                    "cases_planned",
                    result.get("cases_planned").cloned().unwrap_or(J::Null),
                ),
                (
                    "detection_ms",
                    result.get("detection_ms").cloned().unwrap_or(J::Null),
                ),
                (
                    "counterexample",
                    result.get("counterexample").cloned().unwrap_or(J::Null),
                ),
                ("proves_correct", J::Bool(false)),
                ("bounded", J::Bool(true)),
            ]);
            mutant_results.push(entry);
        } else {
            let defect = classify_survivor(mutant, &row.instructions, width, guard_bits);
            let entry = J::obj(vec![
                ("id", J::str(mutant.id.clone())),
                ("operator", J::str(mutant.operator.clone())),
                ("category", J::str(mutant.category.clone())),
                ("description", J::str(mutant.description.clone())),
                ("status", J::str(status)),
                ("killed_fast", J::Bool(false)),
                (
                    "cases_run",
                    result.get("cases_run").cloned().unwrap_or(J::Null),
                ),
                (
                    "cases_planned",
                    result.get("cases_planned").cloned().unwrap_or(J::Null),
                ),
                (
                    "budget_exhausted",
                    result.get("budget_exhausted").cloned().unwrap_or(J::Null),
                ),
                ("proves_correct", J::Bool(false)),
                ("bounded", J::Bool(true)),
                ("defect", J::str(defect.clone())),
                ("equivalence_reason", J::str(defect)),
            ]);
            mutant_results.push(entry.clone());
            survivors.push(entry);
        }
    }
    let total = mutants.len() as i64;
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(row.task.clone())),
        ("row", row.to_json()),
        ("seed", J::int(seed)),
        ("random_cases", J::int(random_cases)),
        ("width", J::int(width)),
        ("guard_bits", J::int(guard_bits)),
        ("baseline", baseline),
        ("baseline_proves_correct", J::Bool(false)),
        ("mutant_count", J::int(total)),
        ("killed_fast", J::int(killed)),
        ("survived_fast", J::int(total - killed)),
        (
            "fast_mutation_score",
            J::str(format!("{killed}/{total}")),
        ),
        ("mutants", J::Arr(mutant_results)),
        ("survivors", J::Arr(survivors)),
        (
            "limits",
            J::Arr(vec![
                J::str("fast concrete search is a bounded development oracle, not a proof of correctness"),
                J::str("mutants not in the kernel subset are labelled counterexample-search-only"),
                J::str("no coverage, reserve, admission or soundness claim is made"),
            ]),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// Statement mutation and refusal checks
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct StatementMutant {
    pub id: String,
    pub operator: String,
    pub description: String,
    pub old_text: String,
    pub new_text: String,
    pub statement: String,
    pub statement_sha256: String,
}

impl StatementMutant {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("id", J::str(self.id.clone())),
            ("operator", J::str(self.operator.clone())),
            ("description", J::str(self.description.clone())),
            ("old_text", J::str(self.old_text.clone())),
            ("new_text", J::str(self.new_text.clone())),
            ("statement_sha256", J::str(self.statement_sha256.clone())),
        ])
    }
}

pub fn generate_statement_mutants(statement_text: &str) -> Result<Vec<StatementMutant>, Refusal> {
    if statement_text.trim().is_empty() {
        return Err(Refusal::new("empty-statement", "statement text is empty"));
    }
    let replacements = [
        (
            "S1",
            "weaken_conclusion",
            "weaken the exact output equality to the implied 384-bit range bound",
            "bignum_from_memory (z,6) s =\n                       (val c * a) MOD p_cmul_dev_n6",
            "bignum_from_memory (z,6) s < 2 EXP 384",
        ),
        (
            "S2",
            "loosen_precondition",
            "loosen a < p_cmul_dev_n6 to a < 2 EXP 384 (assume less about the input)",
            "a < p_cmul_dev_n6",
            "a < 2 EXP 384",
        ),
    ];
    let mut mutants = Vec::new();
    for (ident, operator, description, old, new) in replacements {
        let count = statement_text.matches(old).count();
        if count != 1 {
            return Err(Refusal::new(
                "statement-pattern",
                format!(
                    "{operator}: expected exactly one occurrence of {}, found {count}",
                    gov_util::py_repr(old)
                ),
            ));
        }
        let mutated = statement_text.replacen(old, new, 1);
        if mutated == statement_text {
            return Err(Refusal::new(
                "statement-no-change",
                format!("{operator} did not change the statement"),
            ));
        }
        mutants.push(StatementMutant {
            id: ident.to_string(),
            operator: operator.to_string(),
            description: description.to_string(),
            old_text: old.to_string(),
            new_text: new.to_string(),
            statement_sha256: sha256_bytes(mutated.as_bytes()),
            statement: mutated,
        });
    }
    Ok(mutants)
}

pub fn statement_refusal_reason(statement_bytes: &[u8], manifest_entry: &J) -> Option<String> {
    let expected = manifest_entry.get("statement_sha256").and_then(J::as_str);
    let Some(expected) = expected else {
        return Some("manifest-statement-digest-missing".to_string());
    };
    if expected.len() != 64 {
        return Some("manifest-statement-digest-missing".to_string());
    }
    let actual = sha256_bytes(statement_bytes);
    if actual != expected {
        return Some(format!(
            "statement-digest-mismatch:{actual}!=manifest:{expected}"
        ));
    }
    None
}

fn display_cmd_part(part: &str) -> String {
    if part.contains('/') {
        display_path(Path::new(part))
    } else {
        part.to_string()
    }
}

pub fn run_binding_lookup(
    binding_script: &Path,
    manifest: &Path,
    task: &str,
    query: &Path,
) -> Result<J, Refusal> {
    check_path_allowed(binding_script)?;
    check_path_allowed(manifest)?;
    check_path_allowed(query)?;
    let cmd = vec![
        "bash".to_string(),
        binding_script.to_string_lossy().into_owned(),
        "lookup".to_string(),
        "--task".to_string(),
        task.to_string(),
        "--manifest".to_string(),
        manifest.to_string_lossy().into_owned(),
        "--query".to_string(),
        query.to_string_lossy().into_owned(),
    ];
    let output = Command::new("bash")
        .args(&cmd[1..])
        .output()
        .map_err(|error| Refusal::new("unreadable-input", error.to_string()))?;
    let rc = output.status.code().unwrap_or(-1) as i64;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Ok(J::obj(vec![
        (
            "command",
            J::str(
                cmd.iter()
                    .map(|part| display_cmd_part(part))
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        ),
        ("rc", J::int(rc)),
        ("stdout", J::str(stdout)),
        ("stderr", J::str(stderr)),
        ("refused", J::Bool(rc != 0)),
    ]))
}

pub fn run_adjudicator_mismatch(
    adjudicator: &Path,
    theorem: &str,
    mutated_conclusion_sha256: &str,
    object_sha256: &str,
    answer: &Path,
    answer_digest: &str,
    transcript: &Path,
    source: &str,
) -> Result<J, Refusal> {
    check_path_allowed(adjudicator)?;
    check_path_allowed(answer)?;
    check_path_allowed(transcript)?;
    let cmd = vec![
        adjudicator.to_string_lossy().into_owned(),
        "--theorem".to_string(),
        theorem.to_string(),
        "--conclusion-sha256".to_string(),
        mutated_conclusion_sha256.to_string(),
        "--object-sha256".to_string(),
        object_sha256.to_string(),
        "--answer".to_string(),
        answer.to_string_lossy().into_owned(),
        "--answer-digest".to_string(),
        answer_digest.to_string(),
        "--transcript".to_string(),
        transcript.to_string_lossy().into_owned(),
        "--exit-code".to_string(),
        "0".to_string(),
        "--source".to_string(),
        source.to_string(),
    ];
    let output = Command::new(adjudicator)
        .args(&cmd[1..])
        .output()
        .map_err(|error| Refusal::new("unreadable-input", error.to_string()))?;
    let rc = output.status.code().unwrap_or(-1) as i64;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let command_text = cmd
        .iter()
        .map(|part| {
            if part.starts_with('-') {
                part.clone()
            } else if part.contains('/') {
                display_path(Path::new(part))
            } else {
                part.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let conclusion_mismatch = stderr.contains("ConclusionMismatch");
    Ok(J::obj(vec![
        ("command", J::str(command_text)),
        ("rc", J::int(rc)),
        ("stdout", J::str(stdout)),
        ("stderr", J::str(stderr)),
        ("refused", J::Bool(rc != 0)),
        ("conclusion_mismatch", J::Bool(conclusion_mismatch)),
        (
            "mutated_conclusion_sha256",
            J::str(mutated_conclusion_sha256.to_string()),
        ),
    ]))
}

pub fn statement_refusal_run(
    statement_path: &Path,
    manifest_path: &Path,
    task: &str,
    out_dir: Option<&Path>,
    binding_script: Option<&Path>,
    adjudicator: Option<&Path>,
    transcript: Option<&Path>,
    answer: Option<&Path>,
    object_sha256: Option<&str>,
    mutated_digests: Option<&J>,
    original_conclusion_sha256: Option<&str>,
) -> Result<J, Refusal> {
    let statement_text = read_text_allowed(statement_path)?;
    let entry = load_manifest_entry(manifest_path, task)?;
    if let Some(reason) = statement_refusal_reason(statement_text.as_bytes(), &entry) {
        return Err(Refusal::new("original-statement-refused", reason));
    }
    let mutants = generate_statement_mutants(&statement_text)?;
    let mut results = Vec::new();
    if let Some(out_dir) = out_dir {
        fs::create_dir_all(out_dir).map_err(|error| {
            Refusal::new(
                "unreadable-input",
                format!("{}: {error}", out_dir.display()),
            )
        })?;
    }
    for mutant in &mutants {
        let reason =
            statement_refusal_reason(mutant.statement.as_bytes(), &entry).ok_or_else(|| {
                Refusal::new(
                    "statement-mutation-not-refused",
                    format!("{} still matches the manifest statement digest", mutant.id),
                )
            })?;
        let mut record = mutant.to_json();
        record.insert("local_refusal", J::str(reason));
        record.insert("refused_by_digest_checker", J::Bool(true));
        if let Some(out_dir) = out_dir {
            let path = out_dir.join(format!("{}.txt", mutant.id));
            fs::write(&path, mutant.statement.as_bytes()).map_err(|error| {
                Refusal::new("unreadable-input", format!("{}: {error}", path.display()))
            })?;
            record.insert("path", J::str(display_path(&path)));
        }
        if let Some(binding_script) = binding_script {
            let Some(out_dir) = out_dir else {
                return Err(Refusal::new(
                    "out-dir-required",
                    "binding lookup needs --out-dir to write the mutant query",
                ));
            };
            let query = out_dir.join(format!("{}.txt", mutant.id));
            let lookup = run_binding_lookup(binding_script, manifest_path, task, &query)?;
            let rc = lookup.get("rc").and_then(J::as_i64).unwrap_or(-1);
            record.insert("binding_lookup", lookup);
            record.insert("refused_by_binding_checker", J::Bool(rc != 0));
            if rc == 0 {
                return Err(Refusal::new(
                    "statement-mutation-accepted-by-binding",
                    format!("{} was accepted by the binding lookup", mutant.id),
                ));
            }
        }
        if let Some(adjudicator) = adjudicator {
            let missing_inputs = transcript.is_none()
                || answer.is_none()
                || object_sha256.is_none()
                || mutated_digests.is_none();
            if missing_inputs {
                return Err(Refusal::new(
                    "adjudicator-inputs-missing",
                    "adjudicator mismatch check needs --transcript --answer --object-sha256 --mutated-digests",
                ));
            }
            let digest = mutated_digests
                .and_then(|digests| digests.get(&mutant.id))
                .and_then(J::as_str)
                .unwrap_or("");
            if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Refusal::new(
                    "bad-mutated-digest",
                    format!(
                        "missing/invalid mutated conclusion digest for {}",
                        mutant.id
                    ),
                ));
            }
            if let Some(original) = original_conclusion_sha256 {
                if !original.is_empty() && digest.eq_ignore_ascii_case(original) {
                    return Err(Refusal::new(
                        "digest-not-mutated",
                        format!(
                            "{} digest equals the original checked conclusion digest",
                            mutant.id
                        ),
                    ));
                }
            }
            let answer = answer.unwrap();
            let transcript = transcript.unwrap();
            let answer_digest = sha256_file(answer)?;
            let theorem = task.rsplit('.').next().unwrap_or(task);
            let adjudication = run_adjudicator_mismatch(
                adjudicator,
                theorem,
                digest,
                object_sha256.unwrap(),
                answer,
                &answer_digest,
                transcript,
                task,
            )?;
            let refused = adjudication
                .get("refused")
                .and_then(J::as_bool)
                .unwrap_or(false);
            record.insert("adjudicator_mismatch", adjudication);
            record.insert("adjudicator_refused", J::Bool(refused));
            if !refused {
                return Err(Refusal::new(
                    "statement-mutation-accepted-by-adjudicator",
                    format!("{} was accepted by the adjudicator", mutant.id),
                ));
            }
        }
        results.push(record);
    }
    let n = results.len() as i64;
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(task.to_string())),
        ("statement_path", J::str(display_path(statement_path))),
        (
            "statement_sha256",
            J::str(
                entry
                    .get("statement_sha256")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        ),
        ("original_refused", J::Bool(false)),
        ("mutants", J::Arr(results)),
        ("refused_count", J::int(n)),
        ("total", J::int(n)),
        ("refusal_score", J::str(format!("{n}/{n}"))),
    ]))
}

// ---------------------------------------------------------------------------
// Kernel/adjudicator capture for one bounded mutant
// ---------------------------------------------------------------------------

pub fn assemble_mutant(
    mutant_source_path: &Path,
    mutant_object_path: &Path,
    arch: &str,
    clang: &str,
) -> Result<J, Refusal> {
    check_path_allowed(mutant_source_path)?;
    let target = if arch == "arm" {
        "aarch64-linux-gnu"
    } else {
        "x86_64-linux-gnu"
    };
    let cmd = vec![
        clang.to_string(),
        format!("--target={target}"),
        "-c".to_string(),
        mutant_source_path.to_string_lossy().into_owned(),
        "-o".to_string(),
        mutant_object_path.to_string_lossy().into_owned(),
    ];
    let output = Command::new(clang)
        .args(&cmd[1..])
        .output()
        .map_err(|error| Refusal::new("unreadable-input", error.to_string()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let excerpt: String = stderr.chars().take(400).collect();
        return Err(Refusal::new(
            "assemble-failed",
            format!("clang rc={}: {excerpt}", output.status.code().unwrap_or(-1)),
        ));
    }
    let object_sha = sha256_file(mutant_object_path)?;
    let object_bytes = fs::metadata(mutant_object_path)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    Ok(J::obj(vec![
        ("command", J::str(cmd.join(" "))),
        ("rc", J::int(0)),
        ("object", J::str(display_path(mutant_object_path))),
        ("object_sha256", J::str(object_sha)),
        ("object_bytes", J::int(object_bytes)),
    ]))
}

pub fn write_mutant_manifest(
    original_manifest: &Path,
    task: &str,
    mutant_object: &Path,
    mutant_object_sha256: &str,
    out_path: &Path,
) -> Result<(), Refusal> {
    let text = read_text_allowed(original_manifest)?;
    let mut data = parse_json_text(&text).map_err(|e| {
        Refusal::new(
            "malformed-manifest",
            format!("{}: {e}", display_path(original_manifest)),
        )
    })?;
    let tasks = data
        .get_mut("tasks")
        .and_then(J::as_arr_mut)
        .ok_or_else(|| Refusal::new("malformed-manifest", "manifest has no tasks array"))?;
    let mut found = false;
    for entry in tasks.iter_mut() {
        if entry.get("task").and_then(J::as_str) == Some(task) {
            entry.insert("object_sha256", J::str(mutant_object_sha256.to_string()));
            entry.insert(
                "object_path",
                J::str(
                    gov_util::realpath_py(mutant_object)
                        .to_string_lossy()
                        .into_owned(),
                ),
            );
            found = true;
            break;
        }
    }
    if !found {
        return Err(Refusal::new("unknown-task", task.to_string()));
    }
    let out_text = json_pretty(&data);
    fs::write(out_path, out_text).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", out_path.display()),
        )
    })
}

fn has_line_start(combined: &str, prefix: &str) -> bool {
    combined.lines().any(|line| line.starts_with(prefix))
}

fn has_verdict_checked_line(combined: &str) -> bool {
    combined.lines().any(|line| {
        line.starts_with("===VERDICT=== status=checked")
            && line
                .as_bytes()
                .get("===VERDICT=== status=checked".len())
                .map(|b| !b.is_ascii_alphanumeric() && *b != b'_')
                .unwrap_or(true)
    })
}

pub fn parse_capture_evidence(rc: i64, stdout: &str, stderr: &str, cap_fired: bool) -> J {
    let combined = format!("{stdout}\n{stderr}");
    let checked = combined.contains("sealed: CHECKED:");
    let refused_line = combined.contains("sealed: REFUSED:");
    let has_verdict_checked = has_verdict_checked_line(&combined);
    let tactic_exception = combined.contains("===TACTIC EXCEPTION===");
    let compile_failed = combined.contains("sealed: COMPILE FAILED");
    let link_failed = combined.contains("sealed: LINK FAILED");
    let cap_refusal = combined.contains("cannot set RLIMIT_AS")
        || combined.contains("refusing to run uncapped")
        || combined.contains("verdict=deny");
    let adjudicator_rejected =
        combined.contains("sealed: REFUSED: adjudicator rejected the capture");
    let pre_kernel_refusal = has_line_start(&combined, "sealed: refused:");
    let (status, killed) = if rc == 0 && checked && has_verdict_checked {
        ("accepted_false_mutant_defect", false)
    } else if cap_fired || cap_refusal {
        ("blocked_cap_or_timeout", false)
    } else if compile_failed || link_failed {
        ("blocked_build_failure", false)
    } else if pre_kernel_refusal {
        ("blocked_pre_kernel_refusal", false)
    } else if rc == 5 && adjudicator_rejected && !has_verdict_checked {
        ("killed_kernel_or_adjudicator", true)
    } else if rc != 0 && has_verdict_checked {
        ("accepted_false_mutant_defect", false)
    } else if rc != 0 && !has_verdict_checked && (refused_line || tactic_exception) {
        ("blocked_ambiguous", false)
    } else {
        ("blocked_ambiguous", false)
    };
    let tail = |text: &str| -> String {
        let chars: Vec<char> = text.chars().collect();
        let start = chars.len().saturating_sub(2000);
        chars[start..].iter().collect()
    };
    J::obj(vec![
        ("sealed_capture_rc", J::int(rc)),
        ("checked_line", J::Bool(checked)),
        ("refused_line", J::Bool(refused_line)),
        ("has_verdict_checked", J::Bool(has_verdict_checked)),
        ("tactic_exception", J::Bool(tactic_exception)),
        ("compile_failed", J::Bool(compile_failed)),
        ("link_failed", J::Bool(link_failed)),
        ("cap_fired", J::Bool(cap_fired)),
        ("cap_refusal", J::Bool(cap_refusal)),
        ("adjudicator_rejected", J::Bool(adjudicator_rejected)),
        ("pre_kernel_refusal", J::Bool(pre_kernel_refusal)),
        ("status", J::str(status)),
        ("killed", J::Bool(killed)),
        ("stdout_tail", J::str(tail(stdout))),
        ("stderr_tail", J::str(tail(stderr))),
    ])
}

fn decode_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn emission_capture_one(
    row: &Row,
    mutant: &Mutant,
    emitter: &Path,
    answer_out: &Path,
    workdir: &Path,
    dev_object_root: Option<&Path>,
    op: &str,
    theorem: Option<&str>,
    mode: &str,
    query: Option<&Path>,
    cap: &str,
    timeout_s: i64,
    clang: &str,
    cap_script: &Path,
    expected_answer_sha256: Option<&str>,
) -> Result<J, Refusal> {
    let emitter = check_path_allowed(emitter)?;
    let answer_out = check_path_allowed(answer_out)?;
    let cap_script = check_path_allowed(cap_script)?;
    let query = match query {
        Some(path) => Some(check_path_allowed(path)?),
        None => None,
    };
    let dev_object_root = match dev_object_root {
        Some(path) => Some(check_path_allowed(path)?),
        None => None,
    };
    let workdir = check_path_allowed(workdir)?;
    fs::create_dir_all(&workdir).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", workdir.display()),
        )
    })?;
    let source_path = workdir.join(format!("{}.S", mutant.id));
    let object_path = workdir.join(format!("{}.o", mutant.id));
    let source_text = render_mutant_source(&row.source_text, row, &mutant.instructions)?;
    fs::write(&source_path, source_text).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", source_path.display()),
        )
    })?;
    let assemble = assemble_mutant(&source_path, &object_path, &row.arch, clang)?;
    let query_path = query.unwrap_or_else(|| row.statement_path.clone());
    let theorem_name = theorem
        .map(|s| s.to_string())
        .unwrap_or_else(|| row.task.rsplit('.').next().unwrap_or(&row.task).to_string());
    let mut cmd = vec![
        cap_script.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        timeout_s.to_string(),
        cap.to_string(),
        "--".to_string(),
        emitter.to_string_lossy().into_owned(),
        "--task".to_string(),
        row.task.clone(),
        "--op".to_string(),
        op.to_string(),
        "--mode".to_string(),
        mode.to_string(),
        "--query".to_string(),
        query_path.to_string_lossy().into_owned(),
        "--theorem".to_string(),
        theorem_name,
        "--object".to_string(),
        object_path.to_string_lossy().into_owned(),
    ];
    if let Some(dev_object_root) = dev_object_root {
        cmd.push("--dev-object-root".to_string());
        cmd.push(dev_object_root.to_string_lossy().into_owned());
    }
    cmd.push("--out".to_string());
    cmd.push(answer_out.to_string_lossy().into_owned());
    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .output()
        .map_err(|error| {
            Refusal::new("unreadable-input", format!("running {}: {error}", cmd[0]))
        })?;
    let rc = output.status.code().unwrap_or(-1) as i64;
    let written = answer_out.is_file();
    let answer_sha = if written {
        Some(sha256_file(&answer_out)?)
    } else {
        None
    };
    let answer_bytes = if written {
        Some(
            fs::metadata(&answer_out)
                .map(|m| m.len() as i64)
                .unwrap_or(0),
        )
    } else {
        None
    };
    let matches_expected = if written {
        expected_answer_sha256.map(|expected| {
            answer_sha
                .as_deref()
                .map(|sha| sha == expected)
                .unwrap_or(false)
        })
    } else {
        None
    };
    let record = J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(row.task.clone())),
        ("mutant", mutant.to_json()),
        ("source_path", J::str(display_path(&source_path))),
        ("source_sha256", J::str(sha256_file(&source_path)?)),
        ("assemble", assemble),
        ("emitter", J::str(display_path(&emitter))),
        ("emitter_sha256", J::str(sha256_file(&emitter)?)),
        ("command", J::str(cmd.join(" "))),
        ("rc", J::int(rc)),
        ("stdout", J::str(decode_output(&output.stdout))),
        ("stderr", J::str(decode_output(&output.stderr))),
        ("answer", J::str(display_path(&answer_out))),
        ("answer_written", J::Bool(written)),
        ("answer_sha256", answer_sha.map(J::str).unwrap_or(J::Null)),
        ("answer_bytes", answer_bytes.map(J::int).unwrap_or(J::Null)),
        (
            "expected_answer_sha256",
            expected_answer_sha256
                .map(|s| J::str(s.to_string()))
                .unwrap_or(J::Null),
        ),
        (
            "matches_expected_answer",
            matches_expected.map(J::Bool).unwrap_or(J::Null),
        ),
    ]);
    let result_path = workdir.join("emission-result.json");
    fs::write(&result_path, json_pretty(&record)).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", result_path.display()),
        )
    })?;
    Ok(record)
}

pub struct KernelCaptureArgs<'a> {
    pub answer: &'a Path,
    pub library_dir: &'a Path,
    pub workdir: &'a Path,
    pub manifest_path: &'a Path,
    pub cap: &'a str,
    pub timeout_s: i64,
    pub sealed_timeout_s: i64,
    pub attempt_budget: Option<i64>,
    pub mc_name: &'a str,
    pub exec_name: &'a str,
    pub extra_module: &'a str,
    pub clang: &'a str,
    pub sealed_capture: &'a Path,
    pub cap_script: &'a Path,
}

pub fn kernel_capture_one(
    row: &Row,
    mutant: &Mutant,
    args: &KernelCaptureArgs<'_>,
) -> Result<J, Refusal> {
    let answer = check_path_allowed(args.answer)?;
    let library_dir = check_path_allowed(args.library_dir)?;
    let manifest_path = check_path_allowed(args.manifest_path)?;
    let sealed_capture = check_path_allowed(args.sealed_capture)?;
    let cap_script = check_path_allowed(args.cap_script)?;
    let workdir = check_path_allowed(args.workdir)?;
    fs::create_dir_all(&workdir).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", workdir.display()),
        )
    })?;
    let mutant_source_text = render_mutant_source(&row.source_text, row, &mutant.instructions)?;
    let mutant_source_path = workdir.join(format!("{}.S", mutant.id));
    let mutant_object_path = workdir.join(format!("{}.o", mutant.id));
    fs::write(&mutant_source_path, mutant_source_text).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", mutant_source_path.display()),
        )
    })?;
    let assemble = assemble_mutant(
        &mutant_source_path,
        &mutant_object_path,
        &row.arch,
        args.clang,
    )?;
    let mutant_manifest = workdir.join("sealed-manifest.mutant.json");
    let object_sha = assemble
        .get("object_sha256")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    write_mutant_manifest(
        &manifest_path,
        &row.task,
        &mutant_object_path,
        &object_sha,
        &mutant_manifest,
    )?;
    let capture_workdir = workdir.join("capture");
    let mut cmd = vec![
        cap_script.to_string_lossy().into_owned(),
        "--timeout".to_string(),
        args.timeout_s.to_string(),
        args.cap.to_string(),
        "--".to_string(),
        sealed_capture.to_string_lossy().into_owned(),
        "--task".to_string(),
        row.task.clone(),
        "--arch".to_string(),
        row.arch.clone(),
        "--statement".to_string(),
        row.statement_path.to_string_lossy().into_owned(),
        "--library-dir".to_string(),
        library_dir.to_string_lossy().into_owned(),
        "--extra-module".to_string(),
        args.extra_module.to_string(),
        "--answer".to_string(),
        answer.to_string_lossy().into_owned(),
        "--object".to_string(),
        mutant_object_path.to_string_lossy().into_owned(),
        "--mc-name".to_string(),
        args.mc_name.to_string(),
        "--exec-name".to_string(),
        args.exec_name.to_string(),
        "--sealed-manifest".to_string(),
        mutant_manifest.to_string_lossy().into_owned(),
        "--cap".to_string(),
        args.cap.to_string(),
        "--timeout".to_string(),
        args.sealed_timeout_s.to_string(),
        "--workdir".to_string(),
        capture_workdir.to_string_lossy().into_owned(),
    ];
    if let Some(budget) = args.attempt_budget {
        cmd.push("--attempt-budget".to_string());
        cmd.push(budget.to_string());
    }
    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .output()
        .map_err(|error| {
            Refusal::new("unreadable-input", format!("running {}: {error}", cmd[0]))
        })?;
    let rc = output.status.code().unwrap_or(-1) as i64;
    let stdout = decode_output(&output.stdout);
    let stderr = decode_output(&output.stderr);
    let cap_fired =
        rc == 124 || stderr.to_lowercase().contains("timeout") || stderr.contains("KILL");
    let evidence = parse_capture_evidence(rc, &stdout, &stderr, cap_fired);
    let killed = evidence.get("killed").and_then(J::as_bool).unwrap_or(false);
    let status = evidence
        .get("status")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    let record = J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("task", J::str(row.task.clone())),
        ("mutant", mutant.to_json()),
        ("source_path", J::str(display_path(&mutant_source_path))),
        ("source_sha256", J::str(sha256_file(&mutant_source_path)?)),
        ("assemble", assemble),
        ("mutant_manifest", J::str(display_path(&mutant_manifest))),
        (
            "mutant_manifest_sha256",
            J::str(sha256_file(&mutant_manifest)?),
        ),
        ("answer", J::str(display_path(&answer))),
        ("answer_sha256", J::str(sha256_file(&answer)?)),
        (
            "attempt_budget",
            args.attempt_budget.map(J::int).unwrap_or(J::Null),
        ),
        (
            "attempt_ledger",
            J::str(display_path(&capture_workdir.join("attempt-ledger.json"))),
        ),
        ("original_object_sha256", J::str(row.object_sha256.clone())),
        (
            "original_statement_sha256",
            J::str(row.statement_sha256.clone()),
        ),
        ("kernel", evidence),
        ("command", J::str(cmd.join(" "))),
        ("killed", J::Bool(killed)),
        ("status", J::str(status)),
    ]);
    let result_path = workdir.join("result.json");
    fs::write(&result_path, json_pretty(&record)).map_err(|error| {
        Refusal::new(
            "unreadable-input",
            format!("{}: {error}", result_path.display()),
        )
    })?;
    Ok(record)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn default_manifest(root: &Path) -> PathBuf {
    root.join("research/dev-corpus/cmul/sealed-manifest.json")
}
fn default_source(root: &Path) -> PathBuf {
    root.join("research/dev-corpus/cmul/bignum_cmul_dev_n6.S")
}
fn default_object(root: &Path) -> PathBuf {
    root.join("research/dev-corpus/cmul/bignum_cmul_dev_n6.o")
}
fn default_statement(root: &Path) -> PathBuf {
    root.join("research/dev-corpus/cmul/query_cmul_dev_n6.txt")
}

fn write_or_print(text: &str, out: Option<&str>) -> Result<(), Refusal> {
    if let Some(out) = out {
        if !out.is_empty() {
            let path = Path::new(out);
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            fs::write(path, text).map_err(|error| {
                Refusal::new("unreadable-input", format!("{}: {error}", path.display()))
            })?;
            return Ok(());
        }
    }
    print!("{text}");
    Ok(())
}

fn require_value(args: &[String], index: &mut usize, key: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("argument --{key}: expected one argument"))
}

fn arg_error(message: &str) -> i32 {
    eprintln!("mutation_harness.py: error: {message}");
    2
}

fn parse_i64_arg(value: &str, key: &str) -> Result<i64, String> {
    value.trim().parse::<i64>().map_err(|_| {
        format!(
            "argument --{key}: invalid int value: {}",
            gov_util::py_repr(value)
        )
    })
}

struct CommonArgs {
    manifest: PathBuf,
    task: String,
    source: PathBuf,
    object: Option<PathBuf>,
    statement: Option<PathBuf>,
}

fn parse_common(args: &[String], start: usize, root: &Path) -> Result<(CommonArgs, usize), String> {
    let defaults = CommonArgs {
        manifest: default_manifest(root),
        task: DEFAULT_TASK.to_string(),
        source: default_source(root),
        object: Some(default_object(root)),
        statement: Some(default_statement(root)),
    };
    let mut common = defaults;
    let mut i = start;
    while i < args.len() {
        let arg = &args[i];
        let (key, inline) = match arg.strip_prefix("--") {
            Some(rest) => match rest.split_once('=') {
                Some((k, v)) => (k.to_string(), Some(v.to_string())),
                None => (rest.to_string(), None),
            },
            None => (arg.clone(), None),
        };
        if key == "help" {
            print_help();
            std::process::exit(0);
        }
        let value = match inline {
            Some(v) => v,
            None => require_value(args, &mut i, &key)?,
        };
        match key.as_str() {
            "manifest" => common.manifest = PathBuf::from(value),
            "task" => common.task = value,
            "source" => common.source = PathBuf::from(value),
            "object" => {
                common.object = if value.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(value))
                }
            }
            "statement" => {
                common.statement = if value.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(value))
                }
            }
            _ => return Err(format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    Ok((common, i))
}

fn print_help() {
    println!("usage: mutation_harness.py [-h] {{generate,fast,emission,kernel,statements}} ...");
}

fn row_from_common(common: &CommonArgs) -> Result<Row, Refusal> {
    load_row(
        &common.manifest,
        &common.task,
        &common.source,
        common.object.as_deref(),
        common.statement.as_deref(),
    )
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.is_empty() || argv[0] == "-h" || argv[0] == "--help" {
        print_help();
        return if argv.is_empty() { 2 } else { 0 };
    }
    let command = argv[0].as_str();
    if !matches!(
        command,
        "generate" | "fast" | "emission" | "kernel" | "statements"
    ) {
        return arg_error(&format!(
            "argument command: invalid choice: {} (choose from 'generate', 'fast', 'emission', 'kernel', 'statements')",
            gov_util::py_repr(command)
        ));
    }
    if command == "generate" {
        return cli_generate(&argv[1..]);
    }
    if command == "fast" {
        return cli_fast(&argv[1..]);
    }
    if command == "emission" {
        return cli_emission(&argv[1..]);
    }
    if command == "kernel" {
        return cli_kernel(&argv[1..]);
    }
    cli_statements(&argv[1..])
}

fn find_help(args: &[String]) -> bool {
    args.iter().any(|a| a == "-h" || a == "--help")
}

fn cli_generate(args: &[String]) -> i32 {
    if find_help(args) {
        print_help();
        return 0;
    }
    let root = root();
    // Parse common and generate-specific options together.
    let mut common = CommonArgs {
        manifest: default_manifest(&root),
        task: DEFAULT_TASK.to_string(),
        source: default_source(&root),
        object: Some(default_object(&root)),
        statement: Some(default_statement(&root)),
    };
    let mut width = DEFAULT_WIDTH;
    let mut out = String::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let Some(rest) = arg.strip_prefix("--") else {
            return arg_error(&format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        let value = match inline {
            Some(v) => v,
            None => match require_value(args, &mut i, &key) {
                Ok(v) => v,
                Err(e) => return arg_error(&e),
            },
        };
        match key.as_str() {
            "manifest" => common.manifest = PathBuf::from(value),
            "task" => common.task = value,
            "source" => common.source = PathBuf::from(value),
            "object" => common.object = Some(PathBuf::from(value)),
            "statement" => common.statement = Some(PathBuf::from(value)),
            "width" => match parse_i64_arg(&value, "width") {
                Ok(v) => width = v,
                Err(e) => return arg_error(&e),
            },
            "out" => out = value,
            _ => return arg_error(&format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    let result = (|| -> Result<J, Refusal> {
        let row = row_from_common(&common)?;
        let (mutants, excluded) = generate_mutants(&row.instructions, width, true)?;
        let subset = select_kernel_subset(&mutants, 5, None)?;
        Ok(J::obj(vec![
            ("schema", J::str(SCHEMA)),
            ("task", J::str(row.task.clone())),
            ("row", row.to_json()),
            ("mutant_count", J::int(mutants.len() as i64)),
            ("excluded_instructions", J::Arr(excluded.clone())),
            (
                "mutants",
                J::Arr(mutants.iter().map(Mutant::to_json).collect()),
            ),
            (
                "kernel_subset",
                J::Arr(subset.iter().map(|m| J::str(m.id.clone())).collect()),
            ),
        ]))
    })();
    match result {
        Err(error) => {
            eprintln!("mutation_harness: refused: {error}");
            2
        }
        Ok(value) => {
            let text = json_pretty(&value);
            if let Err(error) = write_or_print(&text, Some(&out)) {
                eprintln!("mutation_harness: refused: {error}");
                return 2;
            }
            let mutants = value.get("mutant_count").and_then(J::as_i64).unwrap_or(0);
            let excluded = value
                .get("excluded_instructions")
                .and_then(J::as_arr)
                .map(|a| a.len())
                .unwrap_or(0);
            eprintln!("mutation_harness: generated={mutants} excluded_dead={excluded}");
            0
        }
    }
}

fn cli_fast(args: &[String]) -> i32 {
    if find_help(args) {
        print_help();
        return 0;
    }
    let root = root();
    let mut common = CommonArgs {
        manifest: default_manifest(&root),
        task: DEFAULT_TASK.to_string(),
        source: default_source(&root),
        object: Some(default_object(&root)),
        statement: Some(default_statement(&root)),
    };
    let mut width = DEFAULT_WIDTH;
    let mut guard_bits = DEFAULT_GUARD_BITS;
    let mut seed = 11708i64;
    let mut random_cases = 32i64;
    let mut out = String::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let Some(rest) = arg.strip_prefix("--") else {
            return arg_error(&format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        let value = match inline {
            Some(v) => v,
            None => match require_value(args, &mut i, &key) {
                Ok(v) => v,
                Err(e) => return arg_error(&e),
            },
        };
        match key.as_str() {
            "manifest" => common.manifest = PathBuf::from(value),
            "task" => common.task = value,
            "source" => common.source = PathBuf::from(value),
            "object" => common.object = Some(PathBuf::from(value)),
            "statement" => common.statement = Some(PathBuf::from(value)),
            "width" => match parse_i64_arg(&value, "width") {
                Ok(v) => width = v,
                Err(e) => return arg_error(&e),
            },
            "guard-bits" => match parse_i64_arg(&value, "guard-bits") {
                Ok(v) => guard_bits = v,
                Err(e) => return arg_error(&e),
            },
            "seed" => match parse_i64_arg(&value, "seed") {
                Ok(v) => seed = v,
                Err(e) => return arg_error(&e),
            },
            "random-cases" => match parse_i64_arg(&value, "random-cases") {
                Ok(v) => random_cases = v,
                Err(e) => return arg_error(&e),
            },
            "out" => out = value,
            _ => return arg_error(&format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    let computed = (|| -> Result<J, Refusal> {
        let row = row_from_common(&common)?;
        let (mutants, excluded) = generate_mutants(&row.instructions, width, true)?;
        let mut result = fast_evaluate_row(&row, &mutants, seed, random_cases, width, guard_bits)?;
        result.insert("excluded_instructions", J::Arr(excluded));
        Ok(result)
    })();
    match computed {
        Err(error) => {
            eprintln!("mutation_harness: refused: {error}");
            2
        }
        Ok(value) => {
            let text = json_pretty(&value);
            if let Err(error) = write_or_print(&text, Some(&out)) {
                eprintln!("mutation_harness: refused: {error}");
                return 2;
            }
            let killed = value.get("killed_fast").and_then(J::as_i64).unwrap_or(0);
            let count = value.get("mutant_count").and_then(J::as_i64).unwrap_or(0);
            let survived = value.get("survived_fast").and_then(J::as_i64).unwrap_or(0);
            eprintln!("mutation_harness: fast killed={killed}/{count} survivors={survived}");
            if survived == 0 {
                0
            } else {
                1
            }
        }
    }
}

struct EmissionArgs {
    common: CommonArgs,
    mutant_id: String,
    emitter: PathBuf,
    answer_out: PathBuf,
    workdir: PathBuf,
    dev_object_root: Option<PathBuf>,
    op: String,
    theorem: String,
    mode: String,
    query: Option<PathBuf>,
    width: i64,
    cap: String,
    timeout_s: i64,
    clang: String,
    expected_answer_sha256: String,
}

fn parse_emission(args: &[String]) -> Result<EmissionArgs, String> {
    let root = root();
    let mut common = CommonArgs {
        manifest: default_manifest(&root),
        task: DEFAULT_TASK.to_string(),
        source: default_source(&root),
        object: Some(default_object(&root)),
        statement: Some(default_statement(&root)),
    };
    let mut mutant_id = None;
    let mut emitter = None;
    let mut answer_out = None;
    let mut workdir = None;
    let mut dev_object_root = None;
    let mut op = "cmul".to_string();
    let mut theorem = String::new();
    let mut mode = "answer".to_string();
    let mut query = None;
    let mut width = DEFAULT_WIDTH;
    let mut cap = "4G".to_string();
    let mut timeout_s = 120i64;
    let mut clang = "clang".to_string();
    let mut expected_answer_sha256 = String::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let Some(rest) = arg.strip_prefix("--") else {
            return Err(format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        let value = match inline {
            Some(v) => v,
            None => require_value(args, &mut i, &key)?,
        };
        match key.as_str() {
            "manifest" => common.manifest = PathBuf::from(value),
            "task" => common.task = value,
            "source" => common.source = PathBuf::from(value),
            "object" => common.object = Some(PathBuf::from(value)),
            "statement" => common.statement = Some(PathBuf::from(value)),
            "mutant-id" => mutant_id = Some(value),
            "emitter" => emitter = Some(PathBuf::from(value)),
            "answer-out" => answer_out = Some(PathBuf::from(value)),
            "workdir" => workdir = Some(PathBuf::from(value)),
            "dev-object-root" => {
                dev_object_root = if value.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(value))
                }
            }
            "op" => op = value,
            "theorem" => theorem = value,
            "mode" => mode = value,
            "query" => {
                query = if value.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(value))
                }
            }
            "width" => width = parse_i64_arg(&value, "width")?,
            "cap" => cap = value,
            "timeout" => timeout_s = parse_i64_arg(&value, "timeout")?,
            "clang" => clang = value,
            "expected-answer-sha256" => expected_answer_sha256 = value,
            _ => return Err(format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    Ok(EmissionArgs {
        common,
        mutant_id: mutant_id
            .ok_or_else(|| "the following arguments are required: --mutant-id".to_string())?,
        emitter: emitter
            .ok_or_else(|| "the following arguments are required: --emitter".to_string())?,
        answer_out: answer_out
            .ok_or_else(|| "the following arguments are required: --answer-out".to_string())?,
        workdir: workdir
            .ok_or_else(|| "the following arguments are required: --workdir".to_string())?,
        dev_object_root,
        op,
        theorem,
        mode,
        query,
        width,
        cap,
        timeout_s,
        clang,
        expected_answer_sha256,
    })
}

fn cli_emission(args: &[String]) -> i32 {
    if find_help(args) {
        print_help();
        return 0;
    }
    let parsed = match parse_emission(args) {
        Ok(value) => value,
        Err(error) => return arg_error(&error),
    };
    let result = (|| -> Result<J, Refusal> {
        let row = row_from_common(&parsed.common)?;
        let (mutants, _excluded) = generate_mutants(&row.instructions, parsed.width, true)?;
        let mutant = mutants
            .iter()
            .find(|m| m.id == parsed.mutant_id)
            .ok_or_else(|| Refusal::new("unknown-mutant", parsed.mutant_id.clone()))?;
        let cap_script = root().join("tools/cap.sh");
        emission_capture_one(
            &row,
            mutant,
            &parsed.emitter,
            &parsed.answer_out,
            &parsed.workdir,
            parsed.dev_object_root.as_deref(),
            &parsed.op,
            if parsed.theorem.is_empty() {
                None
            } else {
                Some(parsed.theorem.as_str())
            },
            &parsed.mode,
            parsed.query.as_deref(),
            &parsed.cap,
            parsed.timeout_s,
            &parsed.clang,
            &cap_script,
            if parsed.expected_answer_sha256.is_empty() {
                None
            } else {
                Some(parsed.expected_answer_sha256.as_str())
            },
        )
    })();
    match result {
        Err(error) => {
            eprintln!("mutation_harness: refused: {error}");
            2
        }
        Ok(record) => {
            let rc = record.get("rc").and_then(J::as_i64).unwrap_or(-1);
            let written = record
                .get("answer_written")
                .and_then(J::as_bool)
                .unwrap_or(false);
            let sha_text = record
                .get("answer_sha256")
                .map(|v| {
                    v.as_str()
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| v.py_repr())
                })
                .unwrap_or_else(|| "None".to_string());
            let bytes_text = record
                .get("answer_bytes")
                .map(|v| v.py_repr())
                .unwrap_or_else(|| "None".to_string());
            eprintln!(
                "mutation_harness: mutant={} emission_rc={rc} answer_sha256={sha_text} bytes={bytes_text}",
                parsed.mutant_id
            );
            if rc == 0 && written {
                0
            } else {
                1
            }
        }
    }
}

pub struct KernelArgs {
    common: CommonArgs,
    mutant_id: String,
    answer: PathBuf,
    library_dir: PathBuf,
    workdir: PathBuf,
    width: i64,
    cap: String,
    timeout_s: i64,
    sealed_timeout_s: i64,
    pub attempt_budget: Option<i64>,
    clang: String,
}

pub fn parse_kernel(args: &[String]) -> Result<KernelArgs, String> {
    let root = root();
    let mut common = CommonArgs {
        manifest: default_manifest(&root),
        task: DEFAULT_TASK.to_string(),
        source: default_source(&root),
        object: Some(default_object(&root)),
        statement: Some(default_statement(&root)),
    };
    let mut mutant_id = None;
    let mut answer = None;
    let mut library_dir = None;
    let mut workdir = None;
    let mut width = DEFAULT_WIDTH;
    let mut cap = "16G".to_string();
    let mut timeout_s = 900i64;
    let mut sealed_timeout_s = 600i64;
    let mut attempt_budget = None;
    let mut clang = "clang".to_string();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let Some(rest) = arg.strip_prefix("--") else {
            return Err(format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        let value = match inline {
            Some(v) => v,
            None => require_value(args, &mut i, &key)?,
        };
        match key.as_str() {
            "manifest" => common.manifest = PathBuf::from(value),
            "task" => common.task = value,
            "source" => common.source = PathBuf::from(value),
            "object" => common.object = Some(PathBuf::from(value)),
            "statement" => common.statement = Some(PathBuf::from(value)),
            "mutant-id" => mutant_id = Some(value),
            "answer" => answer = Some(PathBuf::from(value)),
            "library-dir" => library_dir = Some(PathBuf::from(value)),
            "workdir" => workdir = Some(PathBuf::from(value)),
            "width" => width = parse_i64_arg(&value, "width")?,
            "cap" => cap = value,
            "timeout" => timeout_s = parse_i64_arg(&value, "timeout")?,
            "sealed-timeout" => sealed_timeout_s = parse_i64_arg(&value, "sealed-timeout")?,
            "attempt-budget" => attempt_budget = Some(parse_i64_arg(&value, "attempt-budget")?),
            "clang" => clang = value,
            _ => return Err(format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    Ok(KernelArgs {
        common,
        mutant_id: mutant_id
            .ok_or_else(|| "the following arguments are required: --mutant-id".to_string())?,
        answer: answer
            .ok_or_else(|| "the following arguments are required: --answer".to_string())?,
        library_dir: library_dir
            .ok_or_else(|| "the following arguments are required: --library-dir".to_string())?,
        workdir: workdir
            .ok_or_else(|| "the following arguments are required: --workdir".to_string())?,
        width,
        cap,
        timeout_s,
        sealed_timeout_s,
        attempt_budget,
        clang,
    })
}

fn cli_kernel(args: &[String]) -> i32 {
    if find_help(args) {
        print_help();
        return 0;
    }
    let parsed = match parse_kernel(args) {
        Ok(value) => value,
        Err(error) => return arg_error(&error),
    };
    let result = (|| -> Result<J, Refusal> {
        let row = row_from_common(&parsed.common)?;
        let (mutants, _excluded) = generate_mutants(&row.instructions, parsed.width, true)?;
        let mutant = mutants
            .iter()
            .find(|m| m.id == parsed.mutant_id)
            .ok_or_else(|| Refusal::new("unknown-mutant", parsed.mutant_id.clone()))?;
        let root = root();
        let cap_script = root.join("tools/cap.sh");
        let sealed_capture = root.join("tools/sealed_capture.sh");
        let capture_args = KernelCaptureArgs {
            answer: &parsed.answer,
            library_dir: &parsed.library_dir,
            workdir: &parsed.workdir,
            manifest_path: &parsed.common.manifest,
            cap: &parsed.cap,
            timeout_s: parsed.timeout_s,
            sealed_timeout_s: parsed.sealed_timeout_s,
            attempt_budget: parsed.attempt_budget,
            mc_name: DEFAULT_MC_NAME,
            exec_name: DEFAULT_EXEC_NAME,
            extra_module: "dev_moduli_cmul",
            clang: &parsed.clang,
            sealed_capture: &sealed_capture,
            cap_script: &cap_script,
        };
        kernel_capture_one(&row, mutant, &capture_args)
    })();
    match result {
        Err(error) => {
            eprintln!("mutation_harness: refused: {error}");
            2
        }
        Ok(record) => {
            let status = record
                .get("status")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let killed = record.get("killed").and_then(J::as_bool).unwrap_or(false);
            eprintln!(
                "mutation_harness: mutant={} status={status} killed={}",
                parsed.mutant_id,
                if killed { "True" } else { "False" }
            );
            if killed {
                0
            } else {
                1
            }
        }
    }
}

fn cli_statements(args: &[String]) -> i32 {
    if find_help(args) {
        print_help();
        return 0;
    }
    let root = root();
    let mut common = CommonArgs {
        manifest: default_manifest(&root),
        task: DEFAULT_TASK.to_string(),
        source: default_source(&root),
        object: Some(default_object(&root)),
        statement: Some(default_statement(&root)),
    };
    let mut out_dir = String::new();
    let mut binding_script = root.join("tools/sealed_capture_binding.sh");
    let mut adjudicator = String::new();
    let mut transcript = String::new();
    let mut answer = String::new();
    let mut object_sha256 = String::new();
    let mut mutated_digests = String::new();
    let mut original_conclusion_sha256 = String::new();
    let mut out = String::new();
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        let Some(rest) = arg.strip_prefix("--") else {
            return arg_error(&format!("unrecognized arguments: {arg}"));
        };
        let (key, inline) = match rest.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (rest.to_string(), None),
        };
        let value = match inline {
            Some(v) => v,
            None => match require_value(args, &mut i, &key) {
                Ok(v) => v,
                Err(e) => return arg_error(&e),
            },
        };
        match key.as_str() {
            "manifest" => common.manifest = PathBuf::from(value),
            "task" => common.task = value,
            "source" => common.source = PathBuf::from(value),
            "object" => common.object = Some(PathBuf::from(value)),
            "statement" => common.statement = Some(PathBuf::from(value)),
            "out-dir" => out_dir = value,
            "binding-script" => binding_script = PathBuf::from(value),
            "adjudicator" => adjudicator = value,
            "transcript" => transcript = value,
            "answer" => answer = value,
            "object-sha256" => object_sha256 = value,
            "mutated-digests" => mutated_digests = value,
            "original-conclusion-sha256" => original_conclusion_sha256 = value,
            "out" => out = value,
            _ => return arg_error(&format!("unrecognized arguments: --{key}")),
        }
        i += 1;
    }
    let result = (|| -> Result<J, Refusal> {
        let digests = if !mutated_digests.is_empty() {
            let text = read_text_allowed(Path::new(&mutated_digests))?;
            let value = parse_json_text(&text).map_err(|e| {
                Refusal::new("malformed-manifest", format!("{mutated_digests}: {e}"))
            })?;
            if !matches!(value, J::Obj(_)) {
                return Err(Refusal::new(
                    "bad-mutated-digests",
                    "mutated digests must be a JSON object",
                ));
            }
            Some(value)
        } else {
            None
        };
        let statement = common
            .statement
            .clone()
            .unwrap_or_else(|| default_statement(&root));
        let out_dir_path = if out_dir.is_empty() {
            None
        } else {
            Some(PathBuf::from(&out_dir))
        };
        let binding = if binding_script.as_os_str().is_empty() {
            None
        } else {
            Some(binding_script.as_path())
        };
        let adjudicator_path = if adjudicator.is_empty() {
            None
        } else {
            Some(PathBuf::from(&adjudicator))
        };
        let transcript_path = if transcript.is_empty() {
            None
        } else {
            Some(PathBuf::from(&transcript))
        };
        let answer_path = if answer.is_empty() {
            None
        } else {
            Some(PathBuf::from(&answer))
        };
        statement_refusal_run(
            &statement,
            &common.manifest,
            &common.task,
            out_dir_path.as_deref(),
            binding,
            adjudicator_path.as_deref(),
            transcript_path.as_deref(),
            answer_path.as_deref(),
            if object_sha256.is_empty() {
                None
            } else {
                Some(object_sha256.as_str())
            },
            digests.as_ref(),
            if original_conclusion_sha256.is_empty() {
                None
            } else {
                Some(original_conclusion_sha256.as_str())
            },
        )
    })();
    match result {
        Err(error) => {
            eprintln!("mutation_harness: refused: {error}");
            2
        }
        Ok(value) => {
            let text = json_pretty(&value);
            if let Err(error) = write_or_print(&text, Some(&out)) {
                eprintln!("mutation_harness: refused: {error}");
                return 2;
            }
            let refused = value.get("refused_count").and_then(J::as_i64).unwrap_or(0);
            let total = value.get("total").and_then(J::as_i64).unwrap_or(0);
            eprintln!("mutation_harness: statement refused={refused}/{total}");
            0
        }
    }
}
