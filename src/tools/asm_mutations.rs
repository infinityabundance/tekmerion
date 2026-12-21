//! Native Rust port of `research/experiments/xcii464/asm_mutations.py`
//! (T11.131.7f).
//!
//! Conservative assembly mutation helpers for the XCII.464 generator: register,
//! flag and memory effect modelling, pairwise independence, sound reordering
//! and dead-flag-guarded substitutions. Includes a Python-compatible MT19937
//! PRNG so seeded schedules and substitutions match the recorded Python
//! manifest byte-for-byte.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::tools::py_json::J;

pub const REGS64: &[&str] = &[
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];

pub const ALL_FLAGS: &[&str] = &["CF", "PF", "AF", "ZF", "SF", "OF"];

const FULL_FLAG_WRITERS: &[&str] = &[
    "add", "sub", "adc", "sbb", "cmp", "test", "xor", "and", "or", "neg",
];

fn alias(token: &str) -> Option<&'static str> {
    Some(match token {
        "eax" | "ax" | "al" | "ah" => "rax",
        "ebx" | "bx" | "bl" | "bh" => "rbx",
        "ecx" | "cx" | "cl" | "ch" => "rcx",
        "edx" | "dx" | "dl" | "dh" => "rdx",
        "esi" | "si" | "sil" => "rsi",
        "edi" | "di" | "dil" => "rdi",
        "ebp" | "bp" | "bpl" => "rbp",
        "esp" | "sp" | "spl" => "rsp",
        "r8d" | "r8w" | "r8b" => "r8",
        "r9d" | "r9w" | "r9b" => "r9",
        "r10d" | "r10w" | "r10b" => "r10",
        "r11d" | "r11w" | "r11b" => "r11",
        "r12d" | "r12w" | "r12b" => "r12",
        "r13d" | "r13w" | "r13b" => "r13",
        "r14d" | "r14w" | "r14b" => "r14",
        "r15d" | "r15w" | "r15b" => "r15",
        _ => return None,
    })
}

fn cc_flags(cc: &str) -> BTreeSet<String> {
    let flags: &[&str] = match cc {
        "o" | "no" => &["OF"],
        "b" | "c" | "nae" | "ae" | "nb" | "nc" => &["CF"],
        "e" | "z" | "ne" | "nz" => &["ZF"],
        "be" | "na" | "a" | "nbe" => &["CF", "ZF"],
        "s" | "ns" => &["SF"],
        "l" | "nge" | "ge" | "nl" => &["SF", "OF"],
        "le" | "ng" | "g" | "nle" => &["SF", "OF", "ZF"],
        "p" | "pe" | "np" | "po" => &["PF"],
        _ => ALL_FLAGS,
    };
    flags.iter().map(|s| (*s).to_string()).collect()
}

fn all_flags_set() -> BTreeSet<String> {
    ALL_FLAGS.iter().map(|s| (*s).to_string()).collect()
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn word_tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if is_word_char(chars[i]) {
            let start = i;
            while i < chars.len() && is_word_char(chars[i]) {
                i += 1;
            }
            out.push(chars[start..i].iter().collect());
        } else {
            i += 1;
        }
    }
    out
}

fn is_64_reg(token: &str) -> bool {
    REGS64.contains(&token)
}

pub fn regs(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for token in word_tokens(text) {
        if is_64_reg(&token) {
            found.insert(token);
        }
    }
    for token in word_tokens(&text.to_lowercase()) {
        let chars: Vec<char> = token.chars().collect();
        if chars.len() >= 2
            && chars.len() <= 4
            && chars[0].is_ascii_lowercase()
            && chars[1..]
                .iter()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        {
            if let Some(target) = alias(&token) {
                found.insert(target.to_string());
            }
        }
    }
    found
}

fn is_control_mnem(mnem: &str) -> bool {
    mnem.starts_with('j') || matches!(mnem, "call" | "ret" | "retq" | "loop")
}

fn flags_read(mnem: &str) -> BTreeSet<String> {
    if let Some(cc) = mnem.strip_prefix("cmov") {
        return cc_flags(cc);
    }
    if mnem.starts_with('j') && mnem != "jmp" {
        return cc_flags(&mnem[1..]);
    }
    if matches!(mnem, "adc" | "sbb" | "rcl" | "rcr") {
        return ["CF"].iter().map(|s| (*s).to_string()).collect();
    }
    if matches!(mnem, "loope" | "loopne" | "loopz" | "loopnz") {
        return ["ZF"].iter().map(|s| (*s).to_string()).collect();
    }
    BTreeSet::new()
}

fn flags_written(mnem: &str) -> BTreeSet<String> {
    if FULL_FLAG_WRITERS.contains(&mnem) {
        return all_flags_set();
    }
    if matches!(mnem, "inc" | "dec") {
        let mut set = all_flags_set();
        set.remove("CF");
        return set;
    }
    if matches!(mnem, "mul" | "imul") {
        return all_flags_set();
    }
    if matches!(
        mnem,
        "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcl" | "rcr"
    ) {
        return all_flags_set();
    }
    BTreeSet::new()
}

fn split_operands(rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in rest.chars() {
        if ch == '[' || ch == '(' {
            depth += 1;
        } else if ch == ']' || ch == ')' {
            depth -= 1;
        }
        if ch == ',' && depth == 0 {
            out.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemParts {
    pub base: Option<String>,
    pub index: Option<String>,
    pub scale: i64,
    pub disp: i64,
}

fn fullmatch_64_reg(text: &str) -> bool {
    is_64_reg(text)
}

fn parse_int_auto(text: &str) -> Option<i64> {
    if let Some(hex) = text.strip_prefix("0x") {
        i64::from_str_radix(hex, 16).ok()
    } else if let Some(hex) = text.strip_prefix("0X") {
        i64::from_str_radix(hex, 16).ok()
    } else {
        text.parse::<i64>().ok()
    }
}

fn mem_parts(operand: &str) -> Option<MemParts> {
    let open = operand.find('[')?;
    let close = operand[open..].find(']')? + open;
    let inner: String = operand[open + 1..close]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let mut base: Option<String> = None;
    let mut index: Option<String> = None;
    let mut scale: i64 = 1;
    let mut disp: i64 = 0;

    let chars: Vec<char> = inner.chars().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let start = i;
        if chars[i] == '+' || chars[i] == '-' {
            i += 1;
        }
        while i < chars.len() && chars[i] != '+' && chars[i] != '-' {
            i += 1;
        }
        if i > start {
            tokens.push(chars[start..i].iter().collect());
        }
    }
    for token in tokens {
        if token.is_empty() {
            continue;
        }
        let sign: i64 = if token.starts_with('-') { -1 } else { 1 };
        let body = token.trim_start_matches(|c| c == '+' || c == '-');
        if body.contains('*') {
            let mut split = body.splitn(2, '*');
            let a = split.next().unwrap_or("");
            let b = split.next().unwrap_or("");
            if !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) {
                scale = sign * a.parse::<i64>().ok()?;
                index = Some(b.to_string());
            } else if !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()) {
                scale = sign * b.parse::<i64>().ok()?;
                index = Some(a.to_string());
            } else {
                return None;
            }
        } else if fullmatch_64_reg(body) || alias(&body.to_lowercase()).is_some() {
            let reg = alias(&body.to_lowercase())
                .map(|s| s.to_string())
                .unwrap_or_else(|| body.to_string());
            if base.is_none() {
                base = Some(reg);
            } else if index.is_none() {
                index = Some(reg);
            } else {
                return None;
            }
        } else if (body.starts_with("0x")
            && body.len() > 2
            && body[2..].chars().all(|c| c.is_ascii_hexdigit()))
            || (!body.is_empty() && body.chars().all(|c| c.is_ascii_digit()))
        {
            disp += sign * parse_int_auto(body)?;
        } else {
            return None;
        }
    }
    Some(MemParts {
        base,
        index,
        scale,
        disp,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub instr: bool,
    pub text: String,
    pub mnem: String,
    pub operands: Vec<String>,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub reads_flags: BTreeSet<String>,
    pub writes_flags: BTreeSet<String>,
    pub mem_read: bool,
    pub mem_write: bool,
    pub control: bool,
    pub site: Option<String>,
}

impl Instruction {
    fn fixed(text: &str) -> Self {
        Instruction {
            instr: false,
            text: text.to_string(),
            mnem: String::new(),
            operands: Vec::new(),
            reads: BTreeSet::new(),
            writes: BTreeSet::new(),
            reads_flags: BTreeSet::new(),
            writes_flags: BTreeSet::new(),
            mem_read: false,
            mem_write: false,
            control: false,
            site: None,
        }
    }
}

pub fn analyze(text: &str) -> Instruction {
    let stripped = text.trim();
    if stripped.is_empty()
        || stripped.starts_with('#')
        || stripped.starts_with("//")
        || stripped.starts_with('.')
        || (stripped.ends_with(':') && !stripped[..stripped.len().saturating_sub(1)].contains(':'))
        || stripped.contains(';')
    {
        return Instruction::fixed(text);
    }
    let mut parts = stripped.splitn(2, |c: char| c.is_whitespace());
    let mnem = parts.next().unwrap_or("").to_lowercase();
    let rest = parts.next().unwrap_or("");
    let operands = if rest.is_empty() {
        Vec::new()
    } else {
        split_operands(rest)
    };
    let mut info = Instruction {
        instr: true,
        text: text.to_string(),
        mnem: mnem.clone(),
        operands: operands.clone(),
        reads: BTreeSet::new(),
        writes: BTreeSet::new(),
        reads_flags: flags_read(&mnem),
        writes_flags: flags_written(&mnem),
        mem_read: false,
        mem_write: false,
        control: is_control_mnem(&mnem),
        site: None,
    };
    let read = |info: &mut Instruction, op: &str| {
        info.reads.extend(regs(op));
        if op.contains('[') {
            info.mem_read = true;
        }
    };
    let write = |info: &mut Instruction, op: &str| {
        info.writes.extend(regs(op));
        if op.contains('[') {
            info.mem_write = true;
        }
    };
    if matches!(mnem.as_str(), "mov" | "movabs") {
        if operands.len() >= 2 {
            write(&mut info, &operands[0]);
            read(&mut info, &operands[1]);
        }
    } else if matches!(
        mnem.as_str(),
        "add" | "sub" | "adc" | "sbb" | "and" | "or" | "xor"
    ) {
        if operands.len() >= 2 {
            read(&mut info, &operands[0]);
            write(&mut info, &operands[0]);
            read(&mut info, &operands[1]);
        }
    } else if matches!(mnem.as_str(), "cmp" | "test") {
        for op in operands.iter().take(2) {
            read(&mut info, op);
        }
    } else if matches!(mnem.as_str(), "inc" | "dec" | "neg" | "not") {
        if let Some(op) = operands.first() {
            read(&mut info, op);
            write(&mut info, op);
        }
    } else if mnem == "lea" {
        if operands.len() >= 2 {
            write(&mut info, &operands[0]);
            read(&mut info, &operands[1]);
            info.mem_read = false;
            info.mem_write = false;
        }
    } else if matches!(mnem.as_str(), "mul" | "imul") {
        info.reads.insert("rax".to_string());
        info.writes.insert("rax".to_string());
        info.writes.insert("rdx".to_string());
        if let Some(op) = operands.last() {
            read(&mut info, op);
        }
    } else if mnem == "push" {
        if let Some(op) = operands.first() {
            read(&mut info, op);
        }
        info.reads.insert("rsp".to_string());
        info.writes.insert("rsp".to_string());
        info.mem_write = true;
    } else if mnem == "pop" {
        if let Some(op) = operands.first() {
            write(&mut info, op);
        }
        info.reads.insert("rsp".to_string());
        info.writes.insert("rsp".to_string());
        info.mem_read = true;
    } else if mnem.starts_with("cmov") {
        if operands.len() >= 2 {
            read(&mut info, &operands[0]);
            write(&mut info, &operands[0]);
            read(&mut info, &operands[1]);
        }
    } else if matches!(mnem.as_str(), "call" | "ret" | "retq" | "loop") || mnem.starts_with('j') {
        info.control = true;
        info.reads.insert("rsp".to_string());
        info.writes.insert("rsp".to_string());
        if mnem == "call" {
            info.mem_write = true;
        }
        if matches!(mnem.as_str(), "ret" | "retq") {
            info.mem_read = true;
        }
    } else if matches!(
        mnem.as_str(),
        "shl" | "sal" | "shr" | "sar" | "rol" | "ror" | "rcl" | "rcr"
    ) {
        if let Some(op) = operands.first() {
            read(&mut info, op);
            write(&mut info, op);
        }
        if operands.len() >= 2 {
            read(&mut info, &operands[1]);
        }
    } else {
        info.control = true;
    }
    info
}

/// Drop GNU cpp line markers and blank lines.
pub fn clean_preprocessed(text: &str) -> String {
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    format!("{}\n", kept.join("\n"))
}

pub fn parse(text: &str) -> Vec<Instruction> {
    text.lines().map(analyze).collect()
}

pub fn independent(a: &Instruction, b: &Instruction) -> bool {
    if !a.instr || !b.instr {
        return false;
    }
    if a.control || b.control {
        return false;
    }
    let b_reads_writes: BTreeSet<&String> = b.reads.iter().chain(b.writes.iter()).collect();
    if a.writes.iter().any(|x| b_reads_writes.contains(x)) {
        return false;
    }
    if b.writes.iter().any(|x| a.reads.contains(x)) {
        return false;
    }
    let b_flags: BTreeSet<&String> = b.reads_flags.iter().chain(b.writes_flags.iter()).collect();
    if a.writes_flags.iter().any(|x| b_flags.contains(x)) {
        return false;
    }
    if b.writes_flags.iter().any(|x| a.reads_flags.contains(x)) {
        return false;
    }
    if a.mem_write && (b.mem_read || b.mem_write) {
        return false;
    }
    if b.mem_write && (a.mem_read || a.mem_write) {
        return false;
    }
    true
}

fn runs(items: &[Instruction]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, item) in items.iter().enumerate() {
        let ok = item.instr && !item.control;
        if ok && start.is_none() {
            start = Some(i);
        } else if !ok {
            if let Some(s) = start.take() {
                out.push((s, i));
            }
        }
    }
    if let Some(s) = start {
        out.push((s, items.len()));
    }
    out
}

/// Enumerate sound (run_start, run_len, i, j) moves on the current items.
pub fn safe_moves(items: &[Instruction], window: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut moves = Vec::new();
    for (start, end) in runs(items) {
        let run = &items[start..end];
        let n = run.len();
        for i in 0..n {
            let upper = n.min(i + window + 1);
            for j in (i + 1)..upper {
                if ((i + 1)..=j).all(|k| independent(&run[i], &run[k])) {
                    moves.push((start, n, i, j));
                }
            }
            let lower = i.saturating_sub(window);
            for j in lower..i {
                if (j..i).all(|k| independent(&run[i], &run[k])) {
                    moves.push((start, n, i, j));
                }
            }
        }
    }
    moves
}

pub fn apply_move(items: &[Instruction], m: (usize, usize, usize, usize)) -> Vec<Instruction> {
    let (start, n, i, j) = m;
    let mut run: Vec<Instruction> = items[start..start + n].to_vec();
    let item = run.remove(i);
    run.insert(j, item);
    let mut out = Vec::with_capacity(items.len());
    out.extend_from_slice(&items[..start]);
    out.extend(run);
    out.extend_from_slice(&items[start + n..]);
    out
}

pub fn render(items: &[Instruction]) -> String {
    let mut out = String::new();
    for item in items {
        out.push_str(&item.text);
        out.push('\n');
    }
    out
}

pub fn deadness_ok(items: &[Instruction], after_index: usize) -> bool {
    for item in items.iter().skip(after_index) {
        if !item.instr {
            continue;
        }
        if item.control {
            return false;
        }
        if !item.reads_flags.is_empty() {
            return false;
        }
        if FULL_FLAG_WRITERS.contains(&item.mnem.as_str()) {
            return true;
        }
    }
    false
}

fn indent_of(text: &str) -> String {
    let trimmed = text.trim_start();
    text[..text.len() - trimmed.len()].to_string()
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubstitutionSite {
    pub id: String,
    pub kind: String,
    pub index: usize,
    pub original: String,
    pub replacement: Vec<String>,
    pub reg: Option<String>,
    pub dest: Option<String>,
    pub base: Option<String>,
    pub index_reg: Option<String>,
    pub scale: Option<i64>,
    pub disp: Option<i64>,
    pub base_present: bool,
}

/// Return the conservatively safe substitution sites on `items`.
pub fn substitution_sites(items: &[Instruction]) -> Vec<SubstitutionSite> {
    let mut sites = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if !item.instr || item.control {
            continue;
        }
        let mnem = item.mnem.as_str();
        let ops = &item.operands;
        let indent = indent_of(&item.text);
        if mnem == "xor" && ops.len() == 2 {
            let a = ops[0].trim().to_lowercase();
            let b = ops[1].trim().to_lowercase();
            if a == b && fullmatch_64_reg(&a) && a != "rsp" {
                let reg = alias(&a).map(|s| s.to_string()).unwrap_or(a.clone());
                if deadness_ok(items, index + 1) {
                    sites.push(SubstitutionSite {
                        id: format!("xor_to_mov:{index}"),
                        kind: "xor_to_mov".to_string(),
                        index,
                        original: item.text.clone(),
                        replacement: vec![format!("{indent}mov {reg}, 0")],
                        reg: Some(reg),
                        dest: None,
                        base: None,
                        index_reg: None,
                        scale: None,
                        disp: None,
                        base_present: false,
                    });
                }
            }
        } else if mnem == "mov" && ops.len() == 2 {
            let dst = ops[0].trim().to_lowercase();
            let src = ops[1].trim();
            if fullmatch_64_reg(&dst) && (src == "0" || src == "0x0") && dst != "rsp" {
                let reg = alias(&dst).map(|s| s.to_string()).unwrap_or(dst.clone());
                if deadness_ok(items, index + 1) {
                    sites.push(SubstitutionSite {
                        id: format!("mov_to_xor:{index}"),
                        kind: "mov_to_xor".to_string(),
                        index,
                        original: item.text.clone(),
                        replacement: vec![format!("{indent}xor {reg}, {reg}")],
                        reg: Some(reg),
                        dest: None,
                        base: None,
                        index_reg: None,
                        scale: None,
                        disp: None,
                        base_present: false,
                    });
                }
            }
        } else if mnem == "lea" && ops.len() == 2 {
            let dst_raw = ops[0].trim().to_lowercase();
            let mem = match mem_parts(&ops[1]) {
                Some(value) => value,
                None => continue,
            };
            if !fullmatch_64_reg(&dst_raw) {
                continue;
            }
            let dst = alias(&dst_raw)
                .map(|s| s.to_string())
                .unwrap_or(dst_raw.clone());
            if dst == "rsp"
                || mem.base.as_deref() == Some(dst.as_str())
                || mem.index.as_deref() == Some(dst.as_str())
            {
                continue;
            }
            if !matches!(mem.scale, 1 | 2 | 4 | 8) || mem.scale <= 0 || mem.index.is_none() {
                continue;
            }
            let index_reg = mem.index.clone().unwrap();
            let mut replacement = vec![format!("{indent}mov {dst}, {index_reg}")];
            let scale_bits = (mem.scale as u64).count_ones() as usize;
            // Python `scale.bit_length() - 1` equals floor(log2(scale)).
            let shifts = (63 - (mem.scale as u64).leading_zeros() as usize) as usize;
            let _ = scale_bits;
            for _ in 0..shifts {
                replacement.push(format!("{indent}add {dst}, {dst}"));
            }
            if let Some(base) = &mem.base {
                replacement.push(format!("{indent}add {dst}, {base}"));
            }
            if mem.disp != 0 {
                replacement.push(format!("{indent}add {dst}, {}", mem.disp));
            }
            if deadness_ok(items, index + 1) {
                sites.push(SubstitutionSite {
                    id: format!("lea_to_movadd:{index}"),
                    kind: "lea_to_movadd".to_string(),
                    index,
                    original: item.text.clone(),
                    replacement,
                    reg: None,
                    dest: Some(dst),
                    base: mem.base.clone(),
                    index_reg: Some(index_reg),
                    scale: Some(mem.scale),
                    disp: Some(mem.disp),
                    base_present: true,
                });
            }
        }
    }
    sites
}

/// Apply chosen sites, tagging replacement items with their site id.
pub fn apply_substitutions(
    items: &[Instruction],
    chosen: &[&SubstitutionSite],
) -> Vec<Instruction> {
    let by_index: BTreeMap<usize, &SubstitutionSite> =
        chosen.iter().map(|site| (site.index, *site)).collect();
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match by_index.get(&index) {
            None => out.push(item.clone()),
            Some(site) => {
                for line in &site.replacement {
                    let mut new = analyze(line);
                    new.site = Some(site.id.clone());
                    out.push(new);
                }
            }
        }
    }
    out
}

/// Re-check each substituted site's forward flag deadness in the result.
pub fn substitutions_still_safe(
    items: &[Instruction],
    chosen: &[&SubstitutionSite],
) -> (bool, Option<String>) {
    let mut last: BTreeMap<String, usize> = BTreeMap::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(tag) = &item.site {
            if !tag.is_empty() {
                last.insert(tag.clone(), index);
            }
        }
    }
    for site in chosen {
        match last.get(&site.id) {
            None => return (false, Some(site.id.clone())),
            Some(&pos) => {
                if !deadness_ok(items, pos + 1) {
                    return (false, Some(site.id.clone()));
                }
            }
        }
    }
    (true, None)
}

/// A small JSON-safe description of a substitution site.
pub fn site_metadata(site: &SubstitutionSite) -> J {
    let mut members: Vec<(String, J)> = vec![
        ("id".to_string(), J::str(&site.id)),
        ("kind".to_string(), J::str(&site.kind)),
        ("index".to_string(), J::uint(site.index as u64)),
        ("original".to_string(), J::str(site.original.trim())),
        (
            "replacement".to_string(),
            J::arr(
                site.replacement
                    .iter()
                    .map(|line| J::str(line.trim()))
                    .collect(),
            ),
        ),
    ];
    if let Some(reg) = &site.reg {
        members.push(("reg".to_string(), J::str(reg)));
    }
    if let Some(dest) = &site.dest {
        members.push(("dest".to_string(), J::str(dest)));
    }
    if site.base_present {
        members.push((
            "base".to_string(),
            site.base.clone().map(J::str).unwrap_or(J::Null),
        ));
    }
    if let Some(index_reg) = &site.index_reg {
        members.push(("index_reg".to_string(), J::str(index_reg)));
    }
    if let Some(scale) = site.scale {
        members.push(("scale".to_string(), J::int(scale)));
    }
    if let Some(disp) = site.disp {
        members.push(("disp".to_string(), J::int(disp)));
    }
    J::obj(members)
}

// ---------------------------------------------------------------------------
// Python-compatible Mersenne Twister (random.Random)
// ---------------------------------------------------------------------------

const MT_N: usize = 624;
const MT_M: usize = 397;

pub struct PyRandom {
    mt: [u32; MT_N],
    mti: usize,
}

impl PyRandom {
    pub fn new(seed: i64) -> Self {
        let mut state = [0u32; MT_N];
        let magnitude: u128 = if seed < 0 {
            (-(seed as i128)) as u128
        } else {
            seed as u128
        };
        let mut key: Vec<u32> = Vec::new();
        let mut value = magnitude;
        if value == 0 {
            key.push(0);
        } else {
            while value > 0 {
                key.push((value & 0xffff_ffff) as u32);
                value >>= 32;
            }
        }
        // init_genrand(19650218)
        state[0] = 19650218u32;
        for i in 1..MT_N {
            state[i] = 1812433253u32
                .wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        let mut i = 1usize;
        let mut j = 0usize;
        let mut k = if MT_N > key.len() { MT_N } else { key.len() };
        while k > 0 {
            state[i] = (state[i] ^ ((state[i - 1] ^ (state[i - 1] >> 30)).wrapping_mul(1664525)))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= MT_N {
                state[0] = state[MT_N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            k -= 1;
        }
        let mut k = MT_N - 1;
        while k > 0 {
            state[i] = (state[i]
                ^ ((state[i - 1] ^ (state[i - 1] >> 30)).wrapping_mul(1566083941)))
            .wrapping_sub(i as u32);
            i += 1;
            if i >= MT_N {
                state[0] = state[MT_N - 1];
                i = 1;
            }
            k -= 1;
        }
        state[0] = 0x8000_0000;
        PyRandom {
            mt: state,
            mti: MT_N,
        }
    }

    fn next_u32(&mut self) -> u32 {
        if self.mti >= MT_N {
            const UPPER: u32 = 0x8000_0000;
            const LOWER: u32 = 0x7fff_ffff;
            const MATRIX_A: u32 = 0x9908_b0df;
            for kk in 0..MT_N {
                let y = (self.mt[kk] & UPPER) | (self.mt[(kk + 1) % MT_N] & LOWER);
                let mag = if y & 1 != 0 { MATRIX_A } else { 0 };
                self.mt[kk] = self.mt[(kk + MT_M) % MT_N] ^ (y >> 1) ^ mag;
            }
            self.mti = 0;
        }
        let mut y = self.mt[self.mti];
        self.mti += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }

    pub fn random(&mut self) -> f64 {
        let a = (self.next_u32() >> 5) as f64;
        let b = (self.next_u32() >> 6) as f64;
        (a * 67108864.0 + b) * (1.0 / 9007199254740992.0)
    }

    fn getrandbits(&mut self, k: u32) -> u64 {
        if k == 0 {
            return 0;
        }
        if k <= 32 {
            return (self.next_u32() >> (32 - k)) as u64;
        }
        let mut result = 0u64;
        let mut shift = 0u32;
        let mut remaining = k;
        while remaining > 0 {
            let take = remaining.min(32);
            let word = self.next_u32() as u64;
            result |= (word >> (32 - take)) << shift;
            shift += take;
            remaining -= take;
        }
        result
    }

    fn randbelow(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        let k = (usize::BITS - n.leading_zeros()) as u32;
        loop {
            let r = self.getrandbits(k) as usize;
            if r < n {
                return r;
            }
        }
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        let n = items.len();
        if n < 2 {
            return;
        }
        for i in (1..n).rev() {
            let j = self.randbelow(i + 1);
            items.swap(i, j);
        }
    }

    pub fn choice<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let index = self.randbelow(items.len());
        &items[index]
    }
}

/// Yield deterministic, sound schedules as JSON `{"source", "meta"}` objects.
pub fn generate_reorders(
    items: &[Instruction],
    seed: i64,
    n_target: usize,
    window: usize,
) -> Vec<J> {
    let base_text = render(items);
    let mut seen: HashSet<String> = HashSet::new();
    seen.insert(base_text);
    let mut out: Vec<J> = Vec::new();

    let mut level1: Vec<J> = Vec::new();
    let mut level1_texts: Vec<String> = Vec::new();
    for m in safe_moves(items, window) {
        let (start, n, i, j) = m;
        let run = &items[start..start + n];
        let text = render(&apply_move(items, m));
        if seen.contains(&text) {
            continue;
        }
        seen.insert(text.clone());
        let meta = J::obj(vec![
            ("kind", J::str("single")),
            (
                "operations",
                J::arr(vec![J::obj(vec![
                    ("run_start", J::uint(start as u64)),
                    ("from", J::uint(i as u64)),
                    ("to", J::uint(j as u64)),
                    ("instruction", J::str(run[i].text.trim())),
                ])]),
            ),
        ]);
        level1_texts.push(text.clone());
        level1.push(J::obj(vec![("source", J::str(text)), ("meta", meta)]));
    }
    // Shuffle texts and specs together to preserve the pairing.
    let mut indexed: Vec<(String, J)> = level1_texts.into_iter().zip(level1).collect();
    PyRandom::new(seed).shuffle(&mut indexed);
    for (_, spec) in indexed {
        out.push(spec);
    }
    if out.len() >= n_target {
        return out;
    }

    let mut rng = PyRandom::new(seed ^ 0x9E37_79B9);
    let mut current: Vec<Instruction> = items.to_vec();
    let mut history: Vec<J> = Vec::new();
    let mut attempts = 0usize;
    while out.len() < n_target && attempts < 50000 {
        attempts += 1;
        let moves = safe_moves(&current, window);
        if moves.is_empty() {
            current = items.to_vec();
            history.clear();
            continue;
        }
        let m = *rng.choice(&moves);
        let (start, n, i, j) = m;
        let run = &current[start..start + n];
        let instruction = run[i].text.trim().to_string();
        current = apply_move(&current, m);
        history.push(J::obj(vec![
            ("run_start", J::uint(start as u64)),
            ("from", J::uint(i as u64)),
            ("to", J::uint(j as u64)),
            ("instruction", J::str(instruction)),
        ]));
        let text = render(&current);
        if seen.contains(&text) {
            continue;
        }
        seen.insert(text.clone());
        out.push(J::obj(vec![
            ("source", J::str(text)),
            (
                "meta",
                J::obj(vec![
                    ("kind", J::str("walk")),
                    ("operations", J::arr(history.clone())),
                ]),
            ),
        ]));
        if rng.random() < 0.10 {
            current = items.to_vec();
            history.clear();
        }
    }
    out
}

/// Yield deterministic safe substitution variants as JSON `{"source", "meta"}`.
pub fn generate_substitutions(items: &[Instruction], seed: i64, _n_target: usize) -> Vec<J> {
    let sites = substitution_sites(items);
    let mut candidates: Vec<J> = Vec::new();
    if sites.len() >= 31 {
        // Python `1 << len(sites)` would be enormous; refuse to enumerate.
        return candidates;
    }
    let total_masks = 1u64 << sites.len();
    for mask in 1..total_masks {
        let chosen: Vec<&SubstitutionSite> = sites
            .iter()
            .enumerate()
            .filter(|(k, _)| mask & (1u64 << k) != 0)
            .map(|(_, site)| site)
            .collect();
        let candidate = apply_substitutions(items, &chosen);
        let (ok, _bad) = substitutions_still_safe(&candidate, &chosen);
        if !ok {
            continue;
        }
        let meta = J::obj(vec![
            ("kind", J::str("substitution")),
            ("mask", J::uint(mask)),
            (
                "sites",
                J::arr(chosen.iter().map(|site| site_metadata(site)).collect()),
            ),
            (
                "kinds",
                J::arr(chosen.iter().map(|site| J::str(&site.kind)).collect()),
            ),
        ]);
        candidates.push(J::obj(vec![
            ("source", J::str(render(&candidate))),
            ("meta", meta),
        ]));
    }
    PyRandom::new(seed).shuffle(&mut candidates);
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_random_matches_recorded_values() {
        let mut rng = PyRandom::new(464);
        let values: Vec<usize> = (0..5).map(|_| rng.randbelow(1000)).collect();
        assert_eq!(values, vec![278, 168, 560, 878, 632]);
        let mut rng = PyRandom::new(464);
        let mut items = vec![0, 1, 2, 3, 4, 5, 6, 7];
        rng.shuffle(&mut items);
        assert_eq!(items, vec![2, 3, 0, 6, 5, 7, 1, 4]);
        let mut rng = PyRandom::new(4641);
        assert!((rng.random() - 0.5706034964615726).abs() < 1e-15);
        assert_eq!(*rng.choice(&[1, 2, 3, 4, 5]), 1);
    }

    #[test]
    fn analyze_flags_and_memory_conservatively() {
        let a = analyze("add rax, [rbx+rcx*4+8]");
        assert!(a.instr);
        assert!(a.mem_read);
        assert!(!a.mem_write);
        assert!(a.reads.contains("rax"));
        assert!(a.reads.contains("rbx"));
        assert!(a.reads.contains("rcx"));
        assert!(a.writes.contains("rax"));
        assert_eq!(a.writes_flags.len(), 6);

        let b = analyze("mov rdx, 0x10");
        assert!(b.writes.contains("rdx"));
        assert!(!b.mem_read);
        assert!(!independent(&a, &analyze("mov rbx, 1")));
        assert!(independent(&analyze("mov rdx, 1"), &analyze("mov rcx, 2")));
        let l = analyze("lea rdx, [rbx+rcx*4+8]");
        assert!(!l.mem_read && !l.mem_write);
    }

    #[test]
    fn substitution_requires_dead_flags() {
        let items = parse("  xor rax, rax\n  add rbx, 1\n");
        let sites = substitution_sites(&items);
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].id, "xor_to_mov:0");
        let chosen: Vec<&SubstitutionSite> = sites.iter().collect();
        let candidate = apply_substitutions(&items, &chosen);
        assert_eq!(render(&candidate), "  mov rax, 0\n  add rbx, 1\n");
        assert!(substitutions_still_safe(&candidate, &chosen).0);

        // `cmp` overwrites flags rather than reading them, so deadness still
        // holds; `adc` reads CF before writing and therefore blocks the site.
        let cmp_next = parse("  xor rax, rax\n  cmp rax, rbx\n");
        assert_eq!(substitution_sites(&cmp_next).len(), 1);
        let live = parse("  xor rax, rax\n  adc rbx, 1\n");
        assert!(substitution_sites(&live).is_empty());
    }
}
