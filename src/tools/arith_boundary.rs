//! Native Rust port of `tools/arith_boundary.py` (T11.131.7e).
//!
//! Deterministic offline audit of where arithmetic proof recipes and tactic
//! text live. Reads `src/tools/emit.rs` and `src/tools/arith_derive/*.rs`,
//! measures proof-string blocks, and enforces the recorded baseline policy.
//! No Python runtime, no network, no build.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.arith-boundary/1";
pub const PROOF_BLOCK_MIN_BYTES: usize = 1024;
pub const PROOF_MARKERS: &[&str] = &[
    "prove",
    "REWRITE_TAC",
    "MESON_TAC",
    "CONV_TAC",
    "TAUT",
    "SUBGOAL_THEN",
    "MATCH_MP_TAC",
    "ARITH_TAC",
];
pub const EMIT_REL: &str = "src/tools/emit.rs";
pub const ARITH_DIR_REL: &str = "src/tools/arith_derive";
pub const MOD_REL: &str = "src/tools/arith_derive/mod.rs";
pub const DEDICATED_MODULES: &[&str] = &[
    "src/tools/arith_derive/mont_unguarded_primitives.rs",
    "src/tools/arith_derive/carry_graph.rs",
    "src/tools/arith_derive/compact_certificate.rs",
    "src/tools/arith_derive/cmadd_primitives.rs",
    "src/tools/arith_derive/state_transition.rs",
    "src/tools/arith_derive/pass_close_primitives.rs",
    "src/tools/arith_derive/linear_certificate.rs",
    "src/tools/arith_derive/check.rs",
];
pub const PROOF_EXTENSIONS: &[&str] = &[".ml", ".tactic", ".proof"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Literal {
    pub kind: &'static str,
    pub line: usize,
    pub content: String,
    pub bytes: usize,
    pub lines: usize,
}

fn advance_line(line: usize, text: &[char], start: usize, end: usize) -> usize {
    let mut out = line;
    for ch in &text[start.min(text.len())..end.min(text.len())] {
        if *ch == '\n' {
            out += 1;
        }
    }
    out
}

fn starts_with(text: &[char], index: usize, pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    if index + chars.len() > text.len() {
        return false;
    }
    text[index..index + chars.len()] == chars[..]
}

fn find_char(text: &[char], start: usize, needle: char) -> Option<usize> {
    (start..text.len()).find(|&i| text[i] == needle)
}

fn find_closing(text: &[char], start: usize, closing: &[char]) -> Option<usize> {
    if closing.is_empty() {
        return None;
    }
    if start + closing.len() > text.len() {
        return None;
    }
    for i in start..=text.len() - closing.len() {
        if text[i..i + closing.len()] == closing[..] {
            return Some(i);
        }
    }
    None
}

/// Return deterministic records for every Rust string literal. Comments and
/// character literals are skipped so braces/quotes in prose do not become
/// blocks. Raw and normal string literals are returned.
pub fn scan_string_literals(text: &str) -> Vec<Literal> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut records = Vec::new();
    let mut i = 0usize;
    let mut line = 1usize;
    while i < n {
        let c = chars[i];
        if starts_with(&chars, i, "//") {
            match find_char(&chars, i, '\n') {
                Some(j) => {
                    line += 1;
                    i = j + 1;
                    continue;
                }
                None => break,
            }
        }
        if starts_with(&chars, i, "/*") {
            let start = i;
            i += 2;
            let mut depth = 1usize;
            while i < n && depth > 0 {
                if starts_with(&chars, i, "/*") {
                    depth += 1;
                    i += 2;
                } else if starts_with(&chars, i, "*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            line = advance_line(line, &chars, start, i);
            continue;
        }
        if c == '\'' {
            if i + 1 < n && chars[i + 1] == '\\' {
                let mut j = i + 2;
                while j < n && chars[j] != '\'' {
                    if chars[j] == '\\' {
                        j += 2;
                    } else {
                        j += 1;
                    }
                }
                i = (j + 1).min(n);
                continue;
            }
            if i + 2 < n && chars[i + 2] == '\'' {
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }
        let mut raw_start: Option<usize> = None;
        let mut prefix_len = 0usize;
        if c == 'r' {
            raw_start = Some(i);
            prefix_len = 1;
        } else if c == 'b' && i + 1 < n && chars[i + 1] == 'r' {
            raw_start = Some(i);
            prefix_len = 2;
        }
        if let Some(rs) = raw_start {
            let mut j = rs + prefix_len;
            let mut hashes = 0usize;
            while j < n && chars[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < n && chars[j] == '"' {
                let content_start = j + 1;
                let mut closing = vec!['"'];
                for _ in 0..hashes {
                    closing.push('#');
                }
                let (content, end) = match find_closing(&chars, content_start, &closing) {
                    Some(end) => {
                        let content: String = chars[content_start..end].iter().collect();
                        i = end + closing.len();
                        (content, end)
                    }
                    None => {
                        let content: String = chars[content_start..].iter().collect();
                        i = n;
                        (content, n)
                    }
                };
                let _ = end;
                records.push(Literal {
                    kind: "raw",
                    line,
                    bytes: content.as_bytes().len(),
                    lines: content.chars().filter(|ch| *ch == '\n').count(),
                    content,
                });
                line = advance_line(line, &chars, rs, i);
                continue;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            let start = i;
            let mut j = i + 1;
            while j < n {
                if chars[j] == '\\' {
                    j += 2;
                    continue;
                }
                if chars[j] == '"' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let content: String = if j <= n {
                let upper = j.saturating_sub(1);
                chars[(start + 1).min(upper)..upper].iter().collect()
            } else {
                chars[start + 1..].iter().collect()
            };
            records.push(Literal {
                kind: "normal",
                line,
                bytes: content.as_bytes().len(),
                lines: content.chars().filter(|ch| *ch == '\n').count(),
                content,
            });
            line = advance_line(line, &chars, start, j);
            i = j;
            continue;
        }
        if c == 'b' && i + 1 < n && chars[i + 1] == '"' {
            let start = i + 1;
            let mut j = i + 2;
            while j < n {
                if chars[j] == '\\' {
                    j += 2;
                    continue;
                }
                if chars[j] == '"' {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let content: String = if j <= n {
                let upper = j.saturating_sub(1);
                chars[(start + 1).min(upper)..upper].iter().collect()
            } else {
                chars[start + 1..].iter().collect()
            };
            records.push(Literal {
                kind: "normal",
                line,
                bytes: content.as_bytes().len(),
                lines: content.chars().filter(|ch| *ch == '\n').count(),
                content,
            });
            line = advance_line(line, &chars, start, j);
            i = j;
            continue;
        }
        if c == '\n' {
            line += 1;
        }
        i += 1;
    }
    records
}

fn is_proof_text(content: &str) -> bool {
    PROOF_MARKERS.iter().any(|marker| content.contains(marker))
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn count_macro_rules(text: &str) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let needle: Vec<char> = "macro_rules!".chars().collect();
    let mut count = 0usize;
    let mut i = 0usize;
    while i + needle.len() <= chars.len() {
        if chars[i..i + needle.len()] == needle[..] {
            let boundary = i == 0 || !is_word_char(chars[i - 1]);
            if boundary {
                // Regex requires `macro_rules!\s*[A-Za-z0-9_]+`
                let mut j = i + needle.len();
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    count += 1;
                }
            }
            i += needle.len();
        } else {
            i += 1;
        }
    }
    count
}

fn count_pub_const_str(text: &str) -> usize {
    let mut count = 0usize;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("pub const ") {
            continue;
        }
        let rest = &trimmed["pub const ".len()..];
        let name_end = rest
            .find(|ch: char| !(ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'))
            .unwrap_or(rest.len());
        if name_end == 0 {
            continue;
        }
        let after = &rest[name_end..];
        let after = after.trim_start();
        if let Some(rest) = after.strip_prefix(':') {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix("&str") {
                let rest = rest.trim_start();
                if rest.starts_with('=') {
                    count += 1;
                }
            }
        }
    }
    count
}

/// Find `include_str!("...")` / `include_bytes!("...")` targets.
fn find_includes(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    for prefix in ["include_str!", "include_bytes!"] {
        let needle: Vec<char> = prefix.chars().collect();
        let mut i = 0usize;
        while i + needle.len() <= chars.len() {
            if chars[i..i + needle.len()] == needle[..] {
                let mut j = i + needle.len();
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '(' {
                    j += 1;
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                    if j < chars.len() && chars[j] == '"' {
                        let start = j + 1;
                        let mut end = start;
                        while end < chars.len() && chars[end] != '"' {
                            end += 1;
                        }
                        if end < chars.len() {
                            let target: String = chars[start..end].iter().collect();
                            out.push(target);
                            i = end + 1;
                            continue;
                        }
                    }
                }
                i += needle.len();
            } else {
                i += 1;
            }
        }
    }
    out
}

fn find_mod_decls(text: &str) -> BTreeSet<String> {
    let mut declared = BTreeSet::new();
    for line in text.lines() {
        let mut rest = line.trim_start();
        if let Some(after) = rest.strip_prefix("pub") {
            if let Some(inner) = after.strip_prefix('(') {
                // Restricted visibility (`pub(crate) mod foo;`) is a valid
                // Rust module declaration and must count as registered.
                if let Some(close) = inner.find(')') {
                    rest = inner[close + 1..].trim_start();
                } else {
                    continue;
                }
            } else if after.starts_with(|c: char| c.is_whitespace()) {
                rest = after.trim_start();
            } else {
                continue;
            }
        }
        if let Some(after) = rest.strip_prefix("mod") {
            if !after.starts_with(|c: char| c.is_whitespace()) {
                continue;
            }
            let after = after.trim_start();
            let name_len = after
                .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                .unwrap_or(after.len());
            if name_len == 0 {
                continue;
            }
            let name = &after[..name_len];
            let tail = after[name_len..].trim();
            if tail.starts_with(';') {
                declared.insert(name.to_string());
            }
        }
    }
    declared
}

fn splitlines_count(text: &str) -> usize {
    crate::tools::gov_util::splitlines_py(text).len()
}

fn proof_block_json(block: &ProofBlock) -> J {
    J::obj(vec![
        ("line", J::int(block.line as i64)),
        ("bytes", J::int(block.bytes as i64)),
        ("lines", J::int(block.lines as i64)),
        ("sha256", J::str(block.sha256.clone())),
    ])
}

#[derive(Clone, Debug)]
pub struct ProofBlock {
    pub line: usize,
    pub bytes: usize,
    pub lines: usize,
    pub sha256: String,
}

pub fn audit_file(root: &Path, rel: &str) -> J {
    let path = root.join(rel);
    if !path.is_file() {
        return J::obj(vec![("path", J::str(rel)), ("present", J::bool(false))]);
    }
    let raw = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(_) => return J::obj(vec![("path", J::str(rel)), ("present", J::bool(false))]),
    };
    let text = String::from_utf8_lossy(&raw).into_owned();
    let literals = scan_string_literals(&text);
    let raw_literals: Vec<&Literal> = literals.iter().filter(|lit| lit.kind == "raw").collect();
    let mut proof_blocks: Vec<ProofBlock> = Vec::new();
    for lit in &raw_literals {
        if lit.bytes >= PROOF_BLOCK_MIN_BYTES && is_proof_text(&lit.content) {
            proof_blocks.push(ProofBlock {
                line: lit.line,
                bytes: lit.bytes,
                lines: lit.lines,
                sha256: sha256::hex(lit.content.as_bytes()),
            });
        }
    }
    proof_blocks.sort_by(|a, b| (a.line, &a.sha256, a.bytes).cmp(&(b.line, &b.sha256, b.bytes)));
    let mut foreign: Vec<String> = find_includes(&text)
        .into_iter()
        .filter(|target| PROOF_EXTENSIONS.iter().any(|ext| target.ends_with(ext)))
        .collect();
    foreign.sort();
    let raw_bytes: usize = raw_literals.iter().map(|lit| lit.bytes).sum();
    let raw_lines: usize = raw_literals.iter().map(|lit| lit.lines).sum();
    let literal_bytes: usize = literals.iter().map(|lit| lit.bytes).sum();
    let proof_bytes: usize = proof_blocks.iter().map(|block| block.bytes).sum();
    J::obj(vec![
        ("path", J::str(rel)),
        ("present", J::bool(true)),
        ("bytes", J::int(raw.len() as i64)),
        ("lines", J::int(splitlines_count(&text) as i64)),
        ("raw_string_blocks", J::int(raw_literals.len() as i64)),
        ("raw_string_bytes", J::int(raw_bytes as i64)),
        ("raw_string_lines", J::int(raw_lines as i64)),
        ("string_literals", J::int(literals.len() as i64)),
        ("string_literal_bytes", J::int(literal_bytes as i64)),
        ("proof_string_blocks", J::int(proof_blocks.len() as i64)),
        ("proof_string_bytes", J::int(proof_bytes as i64)),
        (
            "proof_blocks",
            J::arr(proof_blocks.iter().map(proof_block_json).collect()),
        ),
        ("pub_const_str", J::int(count_pub_const_str(&text) as i64)),
        ("macro_rules", J::int(count_macro_rules(&text) as i64)),
        (
            "foreign_proof_includes",
            J::arr(foreign.into_iter().map(J::str).collect()),
        ),
        ("sha256", J::str(sha256::hex(&raw))),
    ])
}

fn module_registration(root: &Path) -> (Vec<String>, bool) {
    let arith_dir = root.join(ARITH_DIR_REL);
    if !arith_dir.is_dir() {
        return (Vec::new(), false);
    }
    let mod_path = root.join(MOD_REL);
    let rs_files = |dir: &Path, skip_mod: bool| -> Vec<String> {
        let mut stems = Vec::new();
        let Ok(entries) = fs::read_dir(dir) else {
            return stems;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_string();
                if skip_mod && stem == "mod" {
                    continue;
                }
                stems.push(stem);
            }
        }
        stems.sort();
        stems
    };
    if !mod_path.is_file() {
        return (rs_files(&arith_dir, false), false);
    }
    let mod_text = fs::read_to_string(&mod_path).unwrap_or_default();
    let declared = find_mod_decls(&mod_text);
    let files = rs_files(&arith_dir, true);
    let unregistered = files
        .into_iter()
        .filter(|stem| !declared.contains(stem))
        .collect();
    (unregistered, true)
}

pub fn audit(root: &Path) -> J {
    let emit = audit_file(root, EMIT_REL);
    let mut dedicated_members = Vec::new();
    for rel in DEDICATED_MODULES {
        dedicated_members.push(((*rel).to_string(), audit_file(root, rel)));
    }
    let dedicated = J::Obj(dedicated_members);
    let arith_dir = root.join(ARITH_DIR_REL);
    let mut arith_files: Vec<(String, J)> = Vec::new();
    if arith_dir.is_dir() {
        let mut paths: Vec<PathBuf> = Vec::new();
        if let Ok(entries) = fs::read_dir(&arith_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("rs") && path.is_file() {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        for path in paths {
            let rel = path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
            let report = audit_file(root, &rel);
            arith_files.push((rel, report));
        }
    }
    let file_count = arith_files.len();
    let mut bytes = 0i64;
    let mut lines = 0i64;
    let mut proof_blocks = 0i64;
    let mut proof_bytes = 0i64;
    for (_, item) in &arith_files {
        let present = item.get("present").and_then(J::as_bool).unwrap_or(false);
        if present {
            bytes += item.get("bytes").and_then(J::as_i64).unwrap_or(0);
            lines += item.get("lines").and_then(J::as_i64).unwrap_or(0);
            proof_blocks += item
                .get("proof_string_blocks")
                .and_then(J::as_i64)
                .unwrap_or(0);
            proof_bytes += item
                .get("proof_string_bytes")
                .and_then(J::as_i64)
                .unwrap_or(0);
        }
    }
    let (unregistered, mod_present) = module_registration(root);
    let policy = J::obj(vec![
        (
            "proof_block_min_bytes",
            J::int(PROOF_BLOCK_MIN_BYTES as i64),
        ),
        (
            "proof_markers",
            J::arr(PROOF_MARKERS.iter().map(|m| J::str(*m)).collect()),
        ),
        (
            "proof_extensions",
            J::arr(PROOF_EXTENSIONS.iter().map(|e| J::str(*e)).collect()),
        ),
    ]);
    J::obj(vec![
        ("schema", J::str(SCHEMA)),
        ("policy", policy),
        ("emit", emit),
        ("dedicated_modules", dedicated),
        (
            "arith_derive_all",
            J::obj(vec![
                ("files", J::int(file_count as i64)),
                ("bytes", J::int(bytes)),
                ("lines", J::int(lines)),
                ("proof_string_blocks", J::int(proof_blocks)),
                ("proof_string_bytes", J::int(proof_bytes)),
            ]),
        ),
        (
            "registration",
            J::obj(vec![
                ("mod_present", J::bool(mod_present)),
                (
                    "unregistered_modules",
                    J::arr(unregistered.into_iter().map(J::str).collect()),
                ),
            ]),
        ),
    ])
}

fn copy_field(src: &J, dst: &mut J, key: &str) {
    if let Some(value) = src.get(key) {
        dst.insert(key, value.clone());
    } else {
        dst.insert(key, J::Null);
    }
}

pub fn build_baseline(report: &J, commit: Option<&str>) -> Result<J, String> {
    let emit = report.get("emit").cloned().unwrap_or(J::Null);
    if !emit.get("present").and_then(J::as_bool).unwrap_or(false) {
        return Err(format!("arith_boundary: missing {EMIT_REL}"));
    }
    let mut emit_record = J::obj(vec![("path", J::str(EMIT_REL))]);
    for key in [
        "bytes",
        "lines",
        "raw_string_blocks",
        "raw_string_bytes",
        "proof_string_blocks",
        "proof_string_bytes",
        "macro_rules",
        "foreign_proof_includes",
    ] {
        copy_field(&emit, &mut emit_record, key);
    }
    let blocks: Vec<J> = emit
        .get("proof_blocks")
        .and_then(J::as_arr)
        .map(|arr| {
            arr.iter()
                .map(|block| {
                    J::obj(vec![
                        ("line", block.get("line").cloned().unwrap_or(J::Null)),
                        ("bytes", block.get("bytes").cloned().unwrap_or(J::Null)),
                        ("sha256", block.get("sha256").cloned().unwrap_or(J::Null)),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    emit_record.insert("proof_blocks", J::arr(blocks));

    let mut dedicated = Vec::new();
    if let Some(J::Obj(members)) = report.get("dedicated_modules") {
        for (rel, item) in members {
            let present = item.get("present").and_then(J::as_bool).unwrap_or(false);
            let mut entry = J::Obj(Vec::new());
            if present {
                for key in [
                    "bytes",
                    "lines",
                    "proof_string_blocks",
                    "proof_string_bytes",
                ] {
                    copy_field(item, &mut entry, key);
                }
            } else {
                for key in [
                    "bytes",
                    "lines",
                    "proof_string_blocks",
                    "proof_string_bytes",
                ] {
                    entry.insert(key, J::Null);
                }
            }
            dedicated.push((rel.clone(), entry));
        }
    }
    Ok(J::obj(vec![
        ("schema", J::str(SCHEMA)),
        (
            "measured_at_base_commit",
            commit.map(J::str).unwrap_or(J::Null),
        ),
        ("policy", report.get("policy").cloned().unwrap_or(J::Null)),
        ("emit", emit_record),
        ("dedicated_modules_at_baseline", J::Obj(dedicated)),
    ]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: String,
    pub detail: String,
}

impl Refusal {
    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("code", J::str(self.code.clone())),
            ("detail", J::str(self.detail.clone())),
        ])
    }
}

fn j_i64(value: Option<&J>) -> i64 {
    value.and_then(J::as_i64).unwrap_or(0)
}

pub fn evaluate(root: &Path, baseline: Option<&J>) -> (J, Vec<Refusal>) {
    let report = audit(root);
    let mut refusals = Vec::new();
    let emit = report.get("emit").cloned().unwrap_or(J::Null);
    let emit_present = emit.get("present").and_then(J::as_bool).unwrap_or(false);
    if !emit_present {
        refusals.push(Refusal {
            code: "missing-emit".into(),
            detail: EMIT_REL.into(),
        });
    }
    let Some(baseline) = baseline else {
        refusals.push(Refusal {
            code: "missing-baseline".into(),
            detail: "no baseline file supplied".into(),
        });
        return (report, refusals);
    };
    let policy = baseline.get("policy").cloned().unwrap_or(J::Null);
    let min_ok = policy.get("proof_block_min_bytes").and_then(J::as_i64)
        == Some(PROOF_BLOCK_MIN_BYTES as i64);
    let markers_ok = match policy.get("proof_markers").and_then(J::as_arr) {
        Some(items) => {
            items.len() == PROOF_MARKERS.len()
                && items
                    .iter()
                    .zip(PROOF_MARKERS.iter())
                    .all(|(item, want)| item.as_str() == Some(*want))
        }
        None => false,
    };
    if !min_ok || !markers_ok {
        refusals.push(Refusal {
            code: "baseline-policy-mismatch".into(),
            detail: "baseline proof-block policy differs from this tool".into(),
        });
    }
    let baseline_emit = match baseline.get("emit") {
        Some(value @ J::Obj(_)) => value.clone(),
        _ => {
            refusals.push(Refusal {
                code: "baseline-invalid".into(),
                detail: "baseline has no emit record".into(),
            });
            return (report, refusals);
        }
    };
    if emit_present {
        let base_blocks = baseline_emit
            .get("proof_blocks")
            .and_then(J::as_arr)
            .unwrap_or(&[]);
        let mut allowlist: BTreeSet<(String, i64)> = BTreeSet::new();
        let mut allowed_digests: BTreeSet<String> = BTreeSet::new();
        for block in base_blocks {
            let sha = block.get("sha256").and_then(J::as_str).unwrap_or("");
            let bytes = j_i64(block.get("bytes"));
            allowlist.insert((sha.to_string(), bytes));
            allowed_digests.insert(sha.to_string());
        }
        let current_blocks = j_i64(emit.get("proof_string_blocks"));
        let current_bytes = j_i64(emit.get("proof_string_bytes"));
        let base_blocks_count = j_i64(baseline_emit.get("proof_string_blocks"));
        let base_bytes = j_i64(baseline_emit.get("proof_string_bytes"));
        if current_blocks > base_blocks_count {
            refusals.push(Refusal {
                code: "emit-proof-block-count-growth".into(),
                detail: format!("current={current_blocks} baseline={base_blocks_count}"),
            });
        }
        if current_bytes > base_bytes {
            refusals.push(Refusal {
                code: "emit-proof-block-bytes-growth".into(),
                detail: format!("current={current_bytes} baseline={base_bytes}"),
            });
        }
        if let Some(blocks) = emit.get("proof_blocks").and_then(J::as_arr) {
            for block in blocks {
                let sha = block.get("sha256").and_then(J::as_str).unwrap_or("");
                let bytes = j_i64(block.get("bytes"));
                let line = j_i64(block.get("line"));
                if !(allowed_digests.contains(sha) && allowlist.contains(&(sha.to_string(), bytes)))
                {
                    refusals.push(Refusal {
                        code: "emit-new-opaque-proof-block".into(),
                        detail: format!("line={line} bytes={bytes} sha256={sha}"),
                    });
                }
            }
        }
        let current_macros = j_i64(emit.get("macro_rules"));
        let base_macros = j_i64(baseline_emit.get("macro_rules"));
        if current_macros > base_macros {
            refusals.push(Refusal {
                code: "emit-macro-rules-growth".into(),
                detail: format!("current={current_macros} baseline={base_macros}"),
            });
        }
        let current_foreign = emit
            .get("foreign_proof_includes")
            .and_then(J::as_arr)
            .map(|a| a.len())
            .unwrap_or(0);
        let base_foreign = baseline_emit
            .get("foreign_proof_includes")
            .and_then(J::as_arr)
            .map(|a| a.len())
            .unwrap_or(0);
        if current_foreign > base_foreign {
            let detail = emit
                .get("foreign_proof_includes")
                .and_then(J::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .map(|v| v.as_str().unwrap_or("").to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default();
            refusals.push(Refusal {
                code: "emit-foreign-proof-include".into(),
                detail,
            });
        }
    }
    if let Some(J::Obj(dedicated)) = report.get("dedicated_modules") {
        for rel in DEDICATED_MODULES {
            let present = dedicated
                .iter()
                .find(|(key, _)| key == rel)
                .and_then(|(_, item)| item.get("present"))
                .and_then(J::as_bool)
                .unwrap_or(false);
            if !present {
                refusals.push(Refusal {
                    code: "missing-typed-module".into(),
                    detail: (*rel).to_string(),
                });
            }
        }
    }
    let registration = report.get("registration").cloned().unwrap_or(J::Null);
    if !registration
        .get("mod_present")
        .and_then(J::as_bool)
        .unwrap_or(false)
    {
        refusals.push(Refusal {
            code: "missing-arith-mod".into(),
            detail: "src/tools/arith_derive/mod.rs".into(),
        });
    }
    if let Some(stems) = registration.get("unregistered_modules").and_then(J::as_arr) {
        for stem in stems {
            let stem = stem.as_str().unwrap_or("");
            refusals.push(Refusal {
                code: "unregistered-arith-module".into(),
                detail: format!("src/tools/arith_derive/{stem}.rs is not declared in mod.rs"),
            });
        }
    }
    (report, refusals)
}

fn fmt_opt(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".into(),
        Some(v) => v.py_str(),
    }
}

pub fn render_summary(report: &J, baseline: Option<&J>, refusals: &[Refusal]) -> String {
    let mut lines: Vec<String> = Vec::new();
    let emit = report.get("emit").cloned().unwrap_or(J::Null);
    let foreign_count = emit
        .get("foreign_proof_includes")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    lines.push(format!(
        "arith_boundary: emit.rs lines={} bytes={} raw_string_blocks={} raw_string_bytes={} proof_string_blocks={} proof_string_bytes={} macro_rules={} foreign_proof_includes={}",
        fmt_opt(emit.get("lines")),
        fmt_opt(emit.get("bytes")),
        fmt_opt(emit.get("raw_string_blocks")),
        fmt_opt(emit.get("raw_string_bytes")),
        fmt_opt(emit.get("proof_string_blocks")),
        fmt_opt(emit.get("proof_string_bytes")),
        fmt_opt(emit.get("macro_rules")),
        foreign_count
    ));
    let dedicated = report.get("dedicated_modules").cloned().unwrap_or(J::Null);
    let mut present: Vec<&J> = Vec::new();
    if let Some(members) = dedicated.as_obj_or_none() {
        for (_, item) in members {
            if item.get("present").and_then(J::as_bool).unwrap_or(false) {
                present.push(item);
            }
        }
    }
    let sum = |items: &[&J], key: &str| -> i64 {
        items
            .iter()
            .map(|item| item.get(key).and_then(J::as_i64).unwrap_or(0))
            .sum()
    };
    lines.push(format!(
        "arith_boundary: dedicated_modules count={}/{} lines={} bytes={} proof_string_blocks={} proof_string_bytes={}",
        present.len(),
        DEDICATED_MODULES.len(),
        sum(&present, "lines"),
        sum(&present, "bytes"),
        sum(&present, "proof_string_blocks"),
        sum(&present, "proof_string_bytes")
    ));
    for rel in DEDICATED_MODULES {
        let item = dedicated
            .as_obj()
            .and_then(|members| members.iter().find(|(k, _)| k == rel))
            .map(|(_, v)| v.clone())
            .unwrap_or(J::Null);
        if !item.get("present").and_then(J::as_bool).unwrap_or(false) {
            lines.push(format!("arith_boundary: module={rel} present=false"));
            continue;
        }
        lines.push(format!(
            "arith_boundary: module={rel} lines={} bytes={} raw_string_blocks={} proof_string_blocks={} proof_string_bytes={} pub_const_str={} macro_rules={}",
            fmt_opt(item.get("lines")),
            fmt_opt(item.get("bytes")),
            fmt_opt(item.get("raw_string_blocks")),
            fmt_opt(item.get("proof_string_blocks")),
            fmt_opt(item.get("proof_string_bytes")),
            fmt_opt(item.get("pub_const_str")),
            fmt_opt(item.get("macro_rules"))
        ));
    }
    let all_arith = report.get("arith_derive_all").cloned().unwrap_or(J::Null);
    lines.push(format!(
        "arith_boundary: arith_derive_all files={} lines={} bytes={} proof_string_blocks={} proof_string_bytes={}",
        fmt_opt(all_arith.get("files")),
        fmt_opt(all_arith.get("lines")),
        fmt_opt(all_arith.get("bytes")),
        fmt_opt(all_arith.get("proof_string_blocks")),
        fmt_opt(all_arith.get("proof_string_bytes"))
    ));
    if let Some(base) = baseline {
        let base_emit = base.get("emit").cloned().unwrap_or(J::Null);
        let delta_lines = j_i64(emit.get("lines")) - j_i64(base_emit.get("lines"));
        let delta_bytes = j_i64(emit.get("bytes")) - j_i64(base_emit.get("bytes"));
        lines.push(format!(
            "arith_boundary: baseline proof_string_blocks={} proof_string_bytes={} emit_lines={} emit_bytes={} delta_lines={} delta_bytes={}",
            fmt_opt(base_emit.get("proof_string_blocks")),
            fmt_opt(base_emit.get("proof_string_bytes")),
            fmt_opt(base_emit.get("lines")),
            fmt_opt(base_emit.get("bytes")),
            delta_lines,
            delta_bytes
        ));
    }
    lines.push(format!("arith_boundary: refusals={}", refusals.len()));
    for refusal in refusals {
        lines.push(format!(
            "arith_boundary: REFUSED {}: {}",
            refusal.code, refusal.detail
        ));
    }
    let status = if refusals.is_empty() { "ok" } else { "FAILED" };
    lines.push(format!("arith_boundary: check={status}"));
    lines.join("\n")
}

trait JExt {
    fn as_obj_or_none(&self) -> Option<&[(String, J)]>;
}

impl JExt for J {
    fn as_obj_or_none(&self) -> Option<&[(String, J)]> {
        self.as_obj()
    }
}

pub fn load_baseline(path: &Path) -> Option<J> {
    if !path.is_file() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    py_json::parse(&text, ParseOptions::relaxed()).ok()
}

fn resolve_path(raw: &str) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

fn resolve_repo_dir(raw: &str) -> PathBuf {
    let path = resolve_path(raw);
    fs::canonicalize(&path).unwrap_or(path)
}

fn json_text(value: &J, indent: usize, sort_keys: bool) -> String {
    value.dumps_pretty(indent, sort_keys, true)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root_arg = ".".to_string();
    let mut baseline_arg: Option<String> = None;
    let mut check = false;
    let mut json_out = false;
    let mut write_baseline = false;
    let mut commit: Option<String> = None;
    let mut index = 0usize;
    while index < argv.len() {
        match argv[index].as_str() {
            "--root" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("arith_boundary: error: argument --root: expected one argument");
                    return 2;
                }
                root_arg = argv[index].clone();
            }
            "--baseline" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("arith_boundary: error: argument --baseline: expected one argument");
                    return 2;
                }
                baseline_arg = Some(argv[index].clone());
            }
            "--commit" => {
                index += 1;
                if index >= argv.len() {
                    eprintln!("arith_boundary: error: argument --commit: expected one argument");
                    return 2;
                }
                commit = Some(argv[index].clone());
            }
            "--check" => check = true,
            "--json" => json_out = true,
            "--write-baseline" => write_baseline = true,
            "-h" | "--help" => {
                println!("usage: arith_boundary [--root DIR] [--baseline PATH] [--check] [--json] [--write-baseline] [--commit SHA]");
                return 0;
            }
            other => {
                eprintln!("arith_boundary: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        index += 1;
    }
    let root = resolve_repo_dir(&root_arg);
    let baseline_path = match &baseline_arg {
        Some(value) => resolve_path(value),
        None => root.join("tools").join("arith_boundary_baseline.json"),
    };

    if write_baseline {
        let report = audit(&root);
        match build_baseline(&report, commit.as_deref()) {
            Ok(baseline) => {
                if let Some(parent) = baseline_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let text = format!("{}\n", json_text(&baseline, 2, true));
                if let Err(error) = fs::write(&baseline_path, text) {
                    eprintln!(
                        "arith_boundary: cannot write {}: {error}",
                        baseline_path.display()
                    );
                    return 1;
                }
                println!("arith_boundary: wrote {}", baseline_path.display());
                return 0;
            }
            Err(message) => {
                eprintln!("{message}");
                return 1;
            }
        }
    }

    let baseline = load_baseline(&baseline_path);
    let (report, refusals) = evaluate(&root, baseline.as_ref());
    if json_out {
        let baseline_display = if let Ok(rel) = baseline_path.strip_prefix(&root) {
            rel.to_string_lossy().replace('\\', "/")
        } else {
            baseline_path.to_string_lossy().into_owned()
        };
        let payload = J::obj(vec![
            ("report", report),
            ("baseline_loaded", J::bool(baseline.is_some())),
            ("baseline_path", J::str(baseline_display)),
            (
                "refusals",
                J::arr(refusals.iter().map(|r| r.to_json()).collect()),
            ),
            (
                "check",
                J::str(if refusals.is_empty() { "ok" } else { "failed" }),
            ),
        ]);
        println!("{}", json_text(&payload, 2, true));
    } else {
        println!("{}", render_summary(&report, baseline.as_ref(), &refusals));
    }
    if check && !refusals.is_empty() {
        1
    } else {
        0
    }
}
