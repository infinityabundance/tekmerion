//! Native Rust port of `tools/template_provenance.py` (T11.131.6f).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Builds the deterministic template provenance map and row-level exposure
//! view from the scanned Rust template sources, committed ledgers and
//! read-only git history; supports `--write`, `--check` and `--apply-tags`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::evidence_construction;
use crate::tools::evidence_metrics;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::Json;
use crate::tools::measurement_util::{py_float_repr, PValue};
use crate::tools::sealed_common::{read_json_json, read_json_pv_ordered, root_abs};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};
use crate::tools::template_provenance_registry as reg;

pub const EMIT_REL: &str = "src/tools/emit.rs";
pub const SCAN_FILES: [&str; 7] = [
    "src/tools/emit.rs",
    "src/tools/arith_derive/exit_frame.rs",
    "src/tools/arith_derive/pass_conservation.rs",
    "src/tools/arith_derive/pass_close.rs",
    "src/tools/arith_derive/mont_unguarded_primitives.rs",
    "src/tools/mod_loop_templates.rs",
    "src/tools/inline_answer.rs",
];
pub const TAG_FILES: [&str; 7] = SCAN_FILES;
pub const MAP_JSON_REL: &str = "research/axis-a/template-provenance.json";
pub const MAP_MD_REL: &str = "research/axis-a/template-provenance.md";
pub const ROWS_JSON_REL: &str = "research/axis-a/template-provenance-rows.json";
pub const ROWS_MD_REL: &str = "research/axis-a/template-provenance-rows.md";
pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const SCANNER_REPORT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const RECORDS_DIR_REL: &str = "research/axis-a/construction-records";
pub const HAND_CHOICES_REL: &str = "research/axis-a/construction-records/hand-choices.csv";
pub const SCHEMA_REL: &str = "research/axis-a/construction-records/schema.json";
pub const CURRENT_EMISSION_REL: &str = "research/axis-a/current-emission.csv";
pub const DECISION_0002_REL: &str =
    "research/decisions/0002-constructor-development-without-human-proofs.md";
pub const CONSTRUCTION_EXPOSURE_REL: &str = "research/axis-a/construction-exposure.json";
pub const DISCLOSED_ALLOWLIST_REL: &str = "research/axis-a/disclosed-development-allowlist.json";

pub const SCHEMA_ID: &str = "tekmerion.template-provenance.v1";
pub const ROWS_SCHEMA_ID: &str = "tekmerion.template-provenance-rows.v1";
pub const CONSTRUCTION_TAG_SCHEMA: &str = "tekmerion.template-provenance-tag/1";

pub const ORIGIN_EXPOSURE_CLASSES: [&str; 5] = [
    "consulted-proof-derived",
    "pre-lock-unknown",
    "pre-lock-local-source",
    "post-lock-no-human-proof-recorded",
    "unknown-needs-review",
];
pub const LEGACY_EXPOSURE_CLASSES: [&str; 3] =
    ["development-exposed", "candidate-clean", "unknown"];

pub fn legacy_by_origin(class: &str) -> &'static str {
    match class {
        "consulted-proof-derived" => "development-exposed",
        "pre-lock-unknown" => "unknown",
        "pre-lock-local-source" => "unknown",
        "post-lock-no-human-proof-recorded" => "candidate-clean",
        "unknown-needs-review" => "unknown",
        _ => "unknown",
    }
}

pub const KNOWN_HELPERS: [&str; 14] = [
    "ADK_36_TAC",
    "BIGNUM_FROMBEBYTES_4_CORRECT",
    "BIGNUM_FROMBEBYTES_6_CORRECT",
    "BIGNUM_FROMLEBYTES_4_CORRECT",
    "BIGNUM_FROMLEBYTES_6_CORRECT",
    "BIGNUM_FROM_MEMORY_LT_P521",
    "WORD_NEGMODINV_SEED_LEMMA_16",
    "lemma1",
    "lemma2",
    "mmlemma",
    "mmlemma_comm",
    "p256k1redlemma",
    "swlemma",
    "trivsublemma",
];

pub const PROOF_MARKERS: [&str; 11] = [
    "prove",
    "TAC",
    "THEN",
    "MAP_EVERY",
    "REWRITE",
    "SUBGOAL_THEN",
    "MATCH_MP_TAC",
    "GEN_TAC",
    "DISCH",
    "CONJ_TAC",
    "ARITH_TAC",
];

fn sha_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn line_of(chars: &[char], index: usize) -> usize {
    let mut count = 0usize;
    let limit = index.min(chars.len());
    for ch in &chars[..limit] {
        if *ch == '\n' {
            count += 1;
        }
    }
    count + 1
}

fn skip_trivia(chars: &[char], mut i: usize) -> usize {
    let n = chars.len();
    while i < n {
        if matches!(chars[i], ' ' | '\t' | '\r' | '\n') {
            i += 1;
        } else if i + 1 < n && chars[i] == '/' && chars[i + 1] == '/' {
            match chars[i..].iter().position(|c| *c == '\n') {
                Some(offset) => i += offset + 1,
                None => i = n,
            }
        } else if i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
            let mut depth = 1usize;
            i += 2;
            while i < n && depth > 0 {
                if i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < n && chars[i] == '*' && chars[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else {
            break;
        }
    }
    i
}

fn starts_with_chars(chars: &[char], i: usize, pattern: &str) -> bool {
    let pchars: Vec<char> = pattern.chars().collect();
    i + pchars.len() <= chars.len() && chars[i..i + pchars.len()] == pchars[..]
}

fn scan_rust_string(chars: &[char], i: usize) -> Result<(Option<String>, usize), String> {
    let n = chars.len();
    if i < n && chars[i] == 'r' {
        let mut j = i + 1;
        let mut hashes = 0usize;
        while j < n && chars[j] == '#' {
            hashes += 1;
            j += 1;
        }
        if j < n && chars[j] == '"' {
            let start = j + 1;
            let end_marker = format!("\"{}", "#".repeat(hashes));
            let end_chars: Vec<char> = end_marker.chars().collect();
            let mut k = start;
            while k + end_chars.len() <= n {
                if chars[k..k + end_chars.len()] == end_chars[..] {
                    return Ok((Some(chars[start..k].iter().collect()), k + end_chars.len()));
                }
                k += 1;
            }
            return Err("unterminated raw string".to_string());
        }
    }
    if i < n && chars[i] == '"' {
        let mut j = i + 1;
        let mut out = String::new();
        while j < n {
            let c = chars[j];
            if c == '\\' {
                let nxt = if j + 1 < n { chars[j + 1] } else { '\0' };
                let mapped = match nxt {
                    'n' => "\n",
                    't' => "\t",
                    'r' => "\r",
                    '"' => "\"",
                    '\'' => "'",
                    '\\' => "\\",
                    '\n' => "",
                    '\0' => "",
                    other => {
                        out.push(other);
                        j += 2;
                        continue;
                    }
                };
                out.push_str(mapped);
                j += 2;
            } else if c == '"' {
                return Ok((Some(out), j + 1));
            } else {
                out.push(c);
                j += 1;
            }
        }
        return Err("unterminated string".to_string());
    }
    Ok((None, i))
}

fn find_statement_end(chars: &[char], start: usize) -> Result<usize, String> {
    let n = chars.len();
    let mut i = start;
    let mut depth = 0i64;
    while i < n {
        if i + 1 < n && chars[i] == '/' && chars[i + 1] == '/' {
            match chars[i..].iter().position(|c| *c == '\n') {
                Some(offset) => {
                    i += offset + 1;
                    continue;
                }
                None => return Err("unterminated statement".to_string()),
            }
        }
        if i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
            let mut depth_comment = 1usize;
            i += 2;
            while i < n && depth_comment > 0 {
                if i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
                    depth_comment += 1;
                    i += 2;
                } else if i + 1 < n && chars[i] == '*' && chars[i + 1] == '/' {
                    depth_comment -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if chars[i] == 'r' && i + 1 < n && (chars[i + 1] == '"' || chars[i + 1] == '#') {
            let (_, nxt) = scan_rust_string(chars, i)?;
            i = nxt;
            continue;
        }
        if chars[i] == '"' {
            let (_, nxt) = scan_rust_string(chars, i)?;
            i = nxt;
            continue;
        }
        let c = chars[i];
        if matches!(c, '(' | '[' | '{') {
            depth += 1;
        } else if matches!(c, ')' | ']' | '}') {
            depth = (depth - 1).max(0);
        } else if c == ';' && depth == 0 {
            return Ok(i);
        }
        i += 1;
    }
    Err("unterminated statement".to_string())
}

fn is_proof_string(name: &str, value: Option<&str>, kind: &str, expr_src: &str) -> bool {
    if name.ends_with("_QUERY") || matches!(name, "ML" | "UNOPT_QUERY" | "OPT_QUERY") {
        return false;
    }
    if matches!(
        name,
        "PHASE_PREFIX"
            | "INIT_MARK"
            | "MEASURE_PREAMBLE_PORTABLE"
            | "MEASURE_PREAMBLE_INSTRUMENTED"
    ) {
        return true;
    }
    if let Some(value) = value {
        if value.trim_start().starts_with("`!") {
            return false;
        }
        if kind == "raw" && value.contains('\n') {
            return true;
        }
        return PROOF_MARKERS.iter().any(|marker| value.contains(marker));
    }
    if matches!(
        name,
        "PASS_CLOSE_TACTIC"
            | "PASS_CLOSE_TACTIC_DIAGNOSTIC"
            | "MONT_UNGUARDED_MASK_TACTIC"
            | "MONT_UNGUARDED_CONDITIONAL_TACTIC"
    ) {
        return true;
    }
    PROOF_MARKERS.iter().any(|marker| expr_src.contains(marker))
}

fn enclosing_fn(lines: &[String], line_no: usize) -> Option<String> {
    if line_no < 2 {
        return None;
    }
    for j in (0..line_no - 1).rev() {
        let line = &lines[j];
        let trimmed = line.trim_start_matches([' ', '\t']);
        if !trimmed.starts_with("fn") {
            continue;
        }
        let after = &trimmed[2..];
        if after.starts_with([' ', '\t']) {
            let name_start = after.trim_start_matches([' ', '\t']);
            let name: String = name_start
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                let rest = &name_start[name.len()..];
                let boundary = rest
                    .chars()
                    .next()
                    .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(true);
                if boundary {
                    return Some(name);
                }
            }
        }
    }
    None
}

struct ConstMatch {
    start: usize,
    end: usize,
    indent: String,
    name: String,
}

fn find_const_matches(chars: &[char]) -> Vec<ConstMatch> {
    let n = chars.len();
    let mut out = Vec::new();
    let mut line_start = 0usize;
    while line_start < n {
        let line_end = chars[line_start..]
            .iter()
            .position(|c| *c == '\n')
            .map(|offset| line_start + offset)
            .unwrap_or(n);
        let mut i = line_start;
        let indent_start = i;
        while i < line_end && matches!(chars[i], ' ' | '\t') {
            i += 1;
        }
        let indent_end = i;
        // Optional `pub[ \t]+`
        let pub_pos = i;
        if starts_with_chars(chars, i, "pub") {
            let mut j = i + 3;
            let ws_start = j;
            while j < line_end && matches!(chars[j], ' ' | '\t') {
                j += 1;
            }
            if j > ws_start {
                i = j;
            } else {
                i = pub_pos;
            }
        }
        let matched = {
            let mut j = i;
            if starts_with_chars(chars, j, "const") {
                j += 5;
                let ws_start = j;
                while j < line_end && matches!(chars[j], ' ' | '\t') {
                    j += 1;
                }
                if j > ws_start {
                    let name_start = j;
                    while j < line_end && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                        j += 1;
                    }
                    if j > name_start {
                        let name: String = chars[name_start..j].iter().collect();
                        while j < line_end && matches!(chars[j], ' ' | '\t') {
                            j += 1;
                        }
                        if j < line_end && chars[j] == ':' {
                            j += 1;
                            while j < line_end && matches!(chars[j], ' ' | '\t') {
                                j += 1;
                            }
                            if starts_with_chars(chars, j, "&str") {
                                j += 4;
                                while j < line_end && matches!(chars[j], ' ' | '\t') {
                                    j += 1;
                                }
                                if j < line_end && chars[j] == '=' {
                                    j += 1;
                                    while j < line_end && matches!(chars[j], ' ' | '\t') {
                                        j += 1;
                                    }
                                    Some((j, name))
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some((end, name)) = matched {
            out.push(ConstMatch {
                start: line_start,
                end,
                indent: chars[indent_start..indent_end].iter().collect(),
                name,
            });
        }
        line_start = if line_end < n { line_end + 1 } else { n };
    }
    out
}

#[derive(Debug, Clone)]
pub struct ScannedEntry {
    pub id: Option<String>,
    pub name: String,
    pub file: String,
    pub kind: String,
    pub owner: Option<String>,
    pub symbol: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub bytes: usize,
    pub text_sha256: String,
    pub hash_kind: String,
    pub source_span_sha256: String,
    pub source_literal: Option<String>,
}

pub fn scan_file_templates(root: &Path, rel: &str) -> Result<Vec<ScannedEntry>, String> {
    let path = root.join(rel);
    let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let lines: Vec<String> = gov_util::splitlines_py(&text)
        .into_iter()
        .map(str::to_string)
        .collect();
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    for m in find_const_matches(&chars) {
        let start_line = line_of(&chars, m.start);
        let value_start = skip_trivia(&chars, m.end);
        let (decoded, after_literal) = scan_rust_string(&chars, value_start)?;
        let kind = if value_start < chars.len() && chars[value_start] == 'r' {
            "raw"
        } else {
            "normal"
        };
        let entry = if decoded.is_none() {
            let stmt_end = find_statement_end(&chars, value_start)?;
            let expr_src: String = chars[value_start..stmt_end].iter().collect();
            if !is_proof_string(&m.name, None, "expr", &expr_src) {
                continue;
            }
            let end_line = line_of(&chars, stmt_end);
            let span: String = chars[m.start..=stmt_end].iter().collect();
            let span_sha = sha_text(&span);
            ScannedEntry {
                id: None,
                name: m.name.clone(),
                file: rel.to_string(),
                kind: "const".into(),
                owner: if m.indent.is_empty() {
                    None
                } else {
                    enclosing_fn(&lines, start_line)
                },
                symbol: None,
                start_line,
                end_line,
                bytes: span.as_bytes().len(),
                text_sha256: span_sha.clone(),
                hash_kind: "source-span".into(),
                source_span_sha256: span_sha,
                source_literal: None,
            }
        } else {
            let decoded = decoded.unwrap();
            let stmt_end = find_statement_end(&chars, after_literal)?;
            let end_line = line_of(&chars, stmt_end);
            if !is_proof_string(&m.name, Some(&decoded), kind, "") {
                continue;
            }
            let span: String = chars[m.start..=stmt_end].iter().collect();
            ScannedEntry {
                id: None,
                name: m.name.clone(),
                file: rel.to_string(),
                kind: "const".into(),
                owner: if m.indent.is_empty() {
                    None
                } else {
                    enclosing_fn(&lines, start_line)
                },
                symbol: None,
                start_line,
                end_line,
                bytes: decoded.as_bytes().len(),
                text_sha256: sha_text(&decoded),
                hash_kind: "decoded-literal".into(),
                source_span_sha256: sha_text(&span),
                source_literal: Some(decoded),
            }
        };
        found.push(entry);
    }
    Ok(found)
}

fn brace_end(lines: &[String], start_line: usize) -> Result<usize, String> {
    let mut depth = 0i64;
    let mut seen = false;
    let mut in_block_comment = false;
    let line_chars: Vec<Vec<char>> = lines.iter().map(|line| line.chars().collect()).collect();
    for idx in start_line.saturating_sub(1)..line_chars.len() {
        let line = &line_chars[idx];
        let mut i = 0usize;
        while i < line.len() {
            if in_block_comment {
                let mut end_found = None;
                let mut k = i;
                while k + 1 < line.len() {
                    if line[k] == '*' && line[k + 1] == '/' {
                        end_found = Some(k);
                        break;
                    }
                    k += 1;
                }
                if let Some(end) = end_found {
                    in_block_comment = false;
                    i = end + 2;
                    continue;
                }
                break;
            }
            if i + 1 < line.len() && line[i] == '/' && line[i + 1] == '/' {
                break;
            }
            if i + 1 < line.len() && line[i] == '/' && line[i + 1] == '*' {
                in_block_comment = true;
                i += 2;
                continue;
            }
            let c = line[i];
            if c == '"' {
                i += 1;
                while i < line.len() {
                    if line[i] == '\\' {
                        i += 2;
                    } else if line[i] == '"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                continue;
            }
            if c == '{' {
                depth += 1;
                seen = true;
            } else if c == '}' {
                depth -= 1;
                if seen && depth == 0 {
                    return Ok(idx + 1);
                }
            }
            i += 1;
        }
    }
    Err(format!("unterminated function at line {start_line}"))
}

pub fn scan_dynamic_templates(
    root: &Path,
    dynamic_specs: &BTreeMap<String, reg::DynamicSpec>,
) -> Result<Vec<ScannedEntry>, String> {
    let text = fs::read_to_string(root.join(EMIT_REL)).map_err(|error| error.to_string())?;
    let lines: Vec<String> = gov_util::splitlines_py(&text)
        .into_iter()
        .map(str::to_string)
        .collect();
    let mut found = Vec::new();
    for (tid, spec) in dynamic_specs {
        let symbol = &spec.symbol;
        let mut hit = None;
        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start_matches([' ', '\t']);
            if !trimmed.starts_with("fn") {
                continue;
            }
            let after = &trimmed[2..];
            if !after.starts_with([' ', '\t']) {
                continue;
            }
            let rest = after.trim_start_matches([' ', '\t']);
            if let Some(suffix) = rest.strip_prefix(symbol) {
                let boundary = suffix
                    .chars()
                    .next()
                    .map(|c| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(true);
                if boundary {
                    hit = Some(idx + 1);
                    break;
                }
            }
        }
        let Some(hit) = hit else {
            return Err(format!(
                "template_provenance: dynamic symbol missing: {symbol}"
            ));
        };
        let end_line = brace_end(&lines, hit)?;
        let span = format!("{}\n", lines[hit - 1..end_line].join("\n"));
        let span_sha = sha_text(&span);
        found.push(ScannedEntry {
            id: Some(tid.clone()),
            name: spec.name.to_string(),
            file: EMIT_REL.to_string(),
            kind: "dynamic-template-fn".into(),
            owner: None,
            symbol: Some(symbol.to_string()),
            start_line: hit,
            end_line,
            bytes: span.as_bytes().len(),
            text_sha256: span_sha.clone(),
            hash_kind: "function-source-span".into(),
            source_span_sha256: span_sha,
            source_literal: None,
        });
    }
    Ok(found)
}

pub fn template_id_for(entry: &ScannedEntry) -> String {
    if entry.kind == "dynamic-template-fn" {
        return entry.id.clone().unwrap_or_default();
    }
    if let Some(id) = &entry.id {
        return id.clone();
    }
    let rel = if entry.file == EMIT_REL {
        "emit.rs".to_string()
    } else {
        entry.file.clone()
    };
    if let Some(owner) = &entry.owner {
        format!("{rel}::{}#{owner}", entry.name)
    } else {
        format!("{rel}::{}", entry.name)
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub fn helpers_in(text: &str) -> (Vec<String>, Vec<String>) {
    let chars: Vec<char> = text.chars().collect();
    let mut refs: Vec<String> = Vec::new();
    for helper in KNOWN_HELPERS {
        let hchars: Vec<char> = helper.chars().collect();
        let mut found = false;
        let mut i = 0usize;
        while i + hchars.len() <= chars.len() {
            if chars[i..i + hchars.len()] == hchars[..] {
                let before_ok = i == 0 || !is_word_char(chars[i - 1]);
                let after_ok =
                    i + hchars.len() == chars.len() || !is_word_char(chars[i + hchars.len()]);
                if before_ok && after_ok {
                    found = true;
                    break;
                }
            }
            i += 1;
        }
        if found {
            refs.push(helper.to_string());
        }
    }
    refs.sort();
    // Definitions: let <name> = (prove|WORD_RULE)
    let mut defs_set: BTreeSet<String> = BTreeSet::new();
    let mut i = 0usize;
    while i + 3 <= chars.len() {
        if chars[i] == 'l' && chars[i + 1] == 'e' && chars[i + 2] == 't' {
            let mut j = i + 3;
            let ws_start = j;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j > ws_start {
                if j < chars.len() && (chars[j].is_ascii_alphabetic() || chars[j] == '_') {
                    let name_start = j;
                    j += 1;
                    while j < chars.len()
                        && (chars[j].is_ascii_alphanumeric() || chars[j] == '_' || chars[j] == '\'')
                    {
                        j += 1;
                    }
                    let name: String = chars[name_start..j].iter().collect();
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                    if j < chars.len() && chars[j] == '=' {
                        j += 1;
                        while j < chars.len() && chars[j].is_whitespace() {
                            j += 1;
                        }
                        if starts_with_chars(&chars, j, "prove")
                            || starts_with_chars(&chars, j, "WORD_RULE")
                        {
                            if KNOWN_HELPERS.contains(&name.as_str()) {
                                defs_set.insert(name);
                            }
                        }
                    }
                }
            }
        }
        i += 1;
    }
    (refs, defs_set.into_iter().collect())
}

#[derive(Debug, Clone)]
pub struct History {
    pub commit: String,
    pub timestamp: String,
    pub date: String,
    pub subject: String,
    pub method: String,
    pub output: String,
    pub history_status: String,
}

impl History {
    fn unknown(method: String, output: String) -> Self {
        History {
            commit: "unknown".into(),
            timestamp: "unknown".into(),
            date: "unknown".into(),
            subject: "unknown".into(),
            method,
            output,
            history_status: "unknown".into(),
        }
    }
}

fn run_git(
    root: &Path,
    argv: &[String],
    timeout_secs: u64,
) -> Result<(i32, String, String), String> {
    let options = SubprocessOptions {
        cwd: Some(root.to_path_buf()),
        timeout_ms: Some(timeout_secs * 1000),
        ..SubprocessOptions::default()
    };
    let output = subprocess::run(argv, &options).map_err(|error| error.message)?;
    if output.timed_out {
        return Err("timed out".to_string());
    }
    let code = output.exit_code.unwrap_or(-1);
    Ok((code, output.stdout_lossy(), output.stderr_lossy()))
}

fn git_method_join(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| {
            if arg.chars().any(|ch| " []'\"()&|;".contains(ch)) {
                gov_util::py_repr(arg)
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_git_lines(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect()
}

fn git_output_on_failure(stderr: &str, stdout: &str) -> String {
    let chosen = if !stderr.is_empty() { stderr } else { stdout };
    let trimmed = chosen.trim();
    if trimmed.is_empty() {
        "(no output)".to_string()
    } else {
        trimmed.to_string()
    }
}

fn full_commit(commit: &str) -> bool {
    commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn git_introducing(root: &Path, token: &str, paths: &[String]) -> History {
    let mut argv: Vec<String> = vec![
        "git".into(),
        "--no-pager".into(),
        "log".into(),
        "--reverse".into(),
        "--format=%H|%ad|%s".into(),
        "--date=short".into(),
        "-S".into(),
        token.to_string(),
        "--".into(),
    ];
    for path in paths {
        argv.push(path.clone());
    }
    let method = git_method_join(&argv);
    match run_git(root, &argv, 60) {
        Err(error) => History::unknown(method, format!("error: {error}")),
        Ok((code, stdout, stderr)) => {
            let lines = parse_git_lines(&stdout);
            if code != 0 || lines.is_empty() {
                return History::unknown(method, git_output_on_failure(&stderr, &stdout));
            }
            let first = &lines[0];
            let parts: Vec<&str> = first.splitn(3, '|').collect();
            let commit = parts.first().copied().unwrap_or("unknown").to_string();
            let date = parts.get(1).copied().unwrap_or("unknown").to_string();
            let subject = parts.get(2).copied().unwrap_or("unknown").to_string();
            History {
                history_status: if full_commit(&commit) {
                    "determined".into()
                } else {
                    "unknown".into()
                },
                commit,
                timestamp: "unknown".into(),
                date,
                subject,
                method,
                output: first.clone(),
            }
        }
    }
}

pub fn git_introducing_file_iso(root: &Path, rel: &str) -> History {
    let argv: Vec<String> = vec![
        "git".into(),
        "--no-pager".into(),
        "log".into(),
        "--reverse".into(),
        "--format=%H|%cI|%s".into(),
        "--diff-filter=A".into(),
        "--".into(),
        rel.to_string(),
    ];
    let method = argv.join(" ");
    match run_git(root, &argv, 60) {
        Err(error) => History::unknown(method, format!("error: {error}")),
        Ok((code, stdout, stderr)) => {
            let lines = parse_git_lines(&stdout);
            if code != 0 || lines.is_empty() {
                return History::unknown(method, git_output_on_failure(&stderr, &stdout));
            }
            let first = &lines[0];
            let parts: Vec<&str> = first.splitn(3, '|').collect();
            let commit = parts.first().copied().unwrap_or("unknown").to_string();
            let timestamp = parts.get(1).copied().unwrap_or("unknown").to_string();
            let date = if timestamp.len() >= 10 {
                timestamp[..10].to_string()
            } else {
                "unknown".to_string()
            };
            let subject = parts.get(2).copied().unwrap_or("unknown").to_string();
            History {
                history_status: if full_commit(&commit) {
                    "determined".into()
                } else {
                    "unknown".into()
                },
                commit,
                timestamp,
                date,
                subject,
                method,
                output: first.clone(),
            }
        }
    }
}

pub fn git_introducing_token_iso(root: &Path, token: &str, paths: &[String]) -> History {
    let mut argv: Vec<String> = vec![
        "git".into(),
        "--no-pager".into(),
        "log".into(),
        "--reverse".into(),
        "--format=%H|%cI|%s".into(),
        "-S".into(),
        token.to_string(),
        "--".into(),
    ];
    for path in paths {
        argv.push(path.clone());
    }
    let method = git_method_join(&argv);
    match run_git(root, &argv, 120) {
        Err(error) => History::unknown(method, format!("error: {error}")),
        Ok((code, stdout, stderr)) => {
            let lines = parse_git_lines(&stdout);
            if code != 0 || lines.is_empty() {
                return History::unknown(method, git_output_on_failure(&stderr, &stdout));
            }
            let first = &lines[0];
            let parts: Vec<&str> = first.splitn(3, '|').collect();
            let commit = parts.first().copied().unwrap_or("unknown").to_string();
            let timestamp = parts.get(1).copied().unwrap_or("unknown").to_string();
            let date = if timestamp.len() >= 10 {
                timestamp[..10].to_string()
            } else {
                "unknown".to_string()
            };
            let subject = parts.get(2).copied().unwrap_or("unknown").to_string();
            History {
                history_status: if full_commit(&commit) {
                    "determined".into()
                } else {
                    "unknown".into()
                },
                commit,
                timestamp,
                date,
                subject,
                method,
                output: first.clone(),
            }
        }
    }
}

pub fn git_introducing_file(root: &Path, rel: &str) -> History {
    let argv: Vec<String> = vec![
        "git".into(),
        "--no-pager".into(),
        "log".into(),
        "--reverse".into(),
        "--format=%H|%ad|%s".into(),
        "--date=short".into(),
        "--diff-filter=A".into(),
        "--".into(),
        rel.to_string(),
    ];
    let method = argv.join(" ");
    match run_git(root, &argv, 60) {
        Err(error) => History::unknown(method, format!("error: {error}")),
        Ok((code, stdout, stderr)) => {
            let lines = parse_git_lines(&stdout);
            if code != 0 || lines.is_empty() {
                return History::unknown(method, git_output_on_failure(&stderr, &stdout));
            }
            let first = &lines[0];
            let parts: Vec<&str> = first.splitn(3, '|').collect();
            let commit = parts.first().copied().unwrap_or("unknown").to_string();
            let date = parts.get(1).copied().unwrap_or("unknown").to_string();
            let subject = parts.get(2).copied().unwrap_or("unknown").to_string();
            History {
                history_status: if full_commit(&commit) {
                    "determined".into()
                } else {
                    "unknown".into()
                },
                commit,
                timestamp: "unknown".into(),
                date,
                subject,
                method,
                output: first.clone(),
            }
        }
    }
}

fn evidence_pvalue(evs: &[reg::EvidenceRef]) -> PValue {
    PValue::Arr(
        evs.iter()
            .map(|e| {
                PValue::obj(vec![
                    ("path", PValue::Str(e.path.to_string())),
                    ("role", PValue::Str(e.role.to_string())),
                ])
            })
            .collect(),
    )
}

fn str_vec(items: &[&str]) -> PValue {
    PValue::Arr(
        items
            .iter()
            .map(|s| PValue::Str((*s).to_string()))
            .collect(),
    )
}

fn registry_maps() -> (
    BTreeMap<(String, String, Option<String>), reg::ConstSpec>,
    BTreeMap<String, reg::DynamicSpec>,
    BTreeMap<String, reg::FileGroupSpec>,
) {
    let mut consts = BTreeMap::new();
    for spec in reg::const_specs() {
        consts.insert(
            (
                spec.file.to_string(),
                spec.name.to_string(),
                spec.owner.map(str::to_string),
            ),
            spec,
        );
    }
    let mut dynamics = BTreeMap::new();
    for spec in reg::dynamic_specs() {
        dynamics.insert(spec.id.to_string(), spec);
    }
    let mut groups = BTreeMap::new();
    for spec in reg::file_groups() {
        groups.insert(spec.id.to_string(), spec);
    }
    (consts, dynamics, groups)
}

fn format_missing_specs(keys: &[(String, String, Option<String>)]) -> String {
    let mut items = Vec::new();
    for (file, name, owner) in keys {
        let owner_repr = match owner {
            Some(owner) => gov_util::py_repr(owner),
            None => "None".to_string(),
        };
        items.push(format!(
            "({}, {}, {owner_repr})",
            gov_util::py_repr(file),
            gov_util::py_repr(name)
        ));
    }
    format!("[{}]", items.join(", "))
}

pub fn build_map(root: &Path) -> Result<PValue, String> {
    let (const_specs, dynamic_specs, file_groups) = registry_maps();
    let mut scanned: Vec<ScannedEntry> = Vec::new();
    for rel in SCAN_FILES {
        scanned.extend(
            scan_file_templates(root, rel)
                .map_err(|error| format!("template_provenance: scan error in {rel}: {error}"))?,
        );
    }
    scanned.extend(scan_dynamic_templates(root, &dynamic_specs)?);
    let mut used_keys: BTreeSet<(String, String, Option<String>)> = BTreeSet::new();
    let mut templates: Vec<PValue> = Vec::new();
    for entry in &scanned {
        let (tid, dynamic_spec, const_spec) = if entry.kind == "dynamic-template-fn" {
            let tid = entry.id.clone().unwrap_or_default();
            let spec = dynamic_specs.get(&tid);
            (tid, spec, None)
        } else {
            let key = (entry.file.clone(), entry.name.clone(), entry.owner.clone());
            let tid = template_id_for(entry);
            let spec = const_specs.get(&key);
            if spec.is_some() {
                used_keys.insert(key.clone());
            }
            (tid, None, spec)
        };
        let (token, paths, exposure_spec, human, evidence, spec_notes) =
            if let Some(spec) = dynamic_spec {
                (
                    spec.introducing_token.to_string(),
                    spec.introducing_paths
                        .iter()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>(),
                    spec.exposure_class.to_string(),
                    spec.human_proof_consulted.to_string(),
                    spec.evidence.as_slice(),
                    spec.notes.to_string(),
                )
            } else if let Some(spec) = const_spec {
                (
                    spec.introducing_token.to_string(),
                    spec.introducing_paths
                        .iter()
                        .map(|s| s.to_string())
                        .collect::<Vec<_>>(),
                    spec.exposure_class.to_string(),
                    spec.human_proof_consulted.to_string(),
                    spec.evidence.as_slice(),
                    spec.notes.to_string(),
                )
            } else {
                let id = template_id_for(entry);
                return Err(format!(
                    "template_provenance: unmapped template in scanned source: {id} at {}:{}",
                    entry.file, entry.start_line
                ));
            };
        let history = git_introducing(root, &token, &paths);
        if !ORIGIN_EXPOSURE_CLASSES.contains(&exposure_spec.as_str()) {
            return Err(format!(
                "template_provenance: bad exposure class {}",
                gov_util::py_repr(&exposure_spec)
            ));
        }
        let (exposure, notes) = if history.history_status == "unknown" {
            (
                "unknown-needs-review".to_string(),
                format!(
                    "{spec_notes} Exposure downgraded to unknown-needs-review because the introducing commit could not be determined."
                ),
            )
        } else {
            (exposure_spec, spec_notes)
        };
        let source_text = match &entry.source_literal {
            Some(text) if !text.is_empty() => text.clone(),
            _ => {
                let text = fs::read_to_string(root.join(&entry.file))
                    .map_err(|error| error.to_string())?;
                let lines: Vec<&str> = gov_util::splitlines_py(&text);
                let start = entry.start_line.saturating_sub(1);
                let end = entry.end_line.min(lines.len());
                lines[start..end].join("\n")
            }
        };
        let (refs, defs) = helpers_in(&source_text);
        let source_tagging = if TAG_FILES.contains(&entry.file.as_str()) {
            "comment"
        } else {
            "not-tagged-content-addressed"
        };
        let mut item = PValue::obj(vec![
            ("id", PValue::Str(tid)),
            ("name", PValue::Str(entry.name.clone())),
            ("file", PValue::Str(entry.file.clone())),
            ("kind", PValue::Str(entry.kind.clone())),
            (
                "owner",
                match &entry.owner {
                    Some(owner) => PValue::Str(owner.clone()),
                    None => PValue::Null,
                },
            ),
            (
                "symbol",
                match &entry.symbol {
                    Some(symbol) => PValue::Str(symbol.clone()),
                    None => PValue::Null,
                },
            ),
            ("start_line", PValue::Int(entry.start_line as i64)),
            ("end_line", PValue::Int(entry.end_line as i64)),
            ("bytes", PValue::Int(entry.bytes as i64)),
            ("text_sha256", PValue::Str(entry.text_sha256.clone())),
            ("hash_kind", PValue::Str(entry.hash_kind.clone())),
            (
                "source_span_sha256",
                PValue::Str(entry.source_span_sha256.clone()),
            ),
            ("introducing_commit", PValue::Str(history.commit)),
            ("introducing_commit_date", PValue::Str(history.date)),
            ("introducing_subject", PValue::Str(history.subject)),
            ("introducing_method", PValue::Str(history.method)),
            ("introducing_output", PValue::Str(history.output)),
            ("history_status", PValue::Str(history.history_status)),
            ("exposure_class", PValue::Str(exposure.clone())),
            (
                "legacy_exposure_class",
                PValue::Str(legacy_by_origin(&exposure).to_string()),
            ),
            ("human_proof_consulted", PValue::Str(human)),
            ("independently_built", PValue::Bool(false)),
            ("source_tagging", PValue::Str(source_tagging.to_string())),
            (
                "proof_local_helpers",
                PValue::Arr(refs.into_iter().map(PValue::Str).collect()),
            ),
            (
                "proof_local_helper_defs",
                PValue::Arr(defs.into_iter().map(PValue::Str).collect()),
            ),
            ("evidence", evidence_pvalue(evidence)),
            ("notes", PValue::Str(notes)),
        ]);
        let _ = &mut item;
        templates.push(item);
    }
    let mut missing: Vec<(String, String, Option<String>)> = const_specs
        .keys()
        .filter(|key| !used_keys.contains(*key))
        .cloned()
        .collect();
    missing.sort();
    if !missing.is_empty() {
        return Err(format!(
            "template_provenance: curated template not found in source: {}",
            format_missing_specs(&missing)
        ));
    }
    let mut related: Vec<PValue> = Vec::new();
    for (gid, spec) in &file_groups {
        let path = root.join(spec.path);
        if !path.is_file() {
            return Err(format!(
                "template_provenance: missing related source {}",
                spec.path
            ));
        }
        let data = fs::read(&path).map_err(|error| error.to_string())?;
        let history = git_introducing_file(root, spec.path);
        let exposure = if history.history_status == "unknown" {
            "unknown-needs-review".to_string()
        } else {
            spec.exposure_class.to_string()
        };
        let name = spec.path.split('/').next_back().unwrap_or(spec.path);
        related.push(PValue::obj(vec![
            ("id", PValue::Str(gid.clone())),
            ("name", PValue::Str(name.to_string())),
            ("path", PValue::Str(spec.path.to_string())),
            ("kind", PValue::Str("file-group".into())),
            ("bytes", PValue::Int(data.len() as i64)),
            ("sha256", PValue::Str(sha256::hex(&data))),
            ("introducing_commit", PValue::Str(history.commit)),
            ("introducing_commit_date", PValue::Str(history.date)),
            ("introducing_subject", PValue::Str(history.subject)),
            ("introducing_method", PValue::Str(history.method)),
            ("introducing_output", PValue::Str(history.output)),
            ("history_status", PValue::Str(history.history_status)),
            ("exposure_class", PValue::Str(exposure.clone())),
            (
                "legacy_exposure_class",
                PValue::Str(legacy_by_origin(&exposure).to_string()),
            ),
            (
                "human_proof_consulted",
                PValue::Str(spec.human_proof_consulted.to_string()),
            ),
            ("independently_built", PValue::Bool(false)),
            (
                "source_tagging",
                PValue::Str("not-tagged-content-addressed".into()),
            ),
            ("evidence", evidence_pvalue(&spec.evidence)),
            ("notes", PValue::Str(spec.notes.to_string())),
        ]));
    }
    templates.sort_by(|a, b| {
        let ka = (
            a.get_str("file").unwrap_or("").to_string(),
            a.get_i64("start_line").unwrap_or(0),
            a.get_str("id").unwrap_or("").to_string(),
        );
        let kb = (
            b.get_str("file").unwrap_or("").to_string(),
            b.get_i64("start_line").unwrap_or(0),
            b.get_str("id").unwrap_or("").to_string(),
        );
        ka.cmp(&kb)
    });
    related.sort_by(|a, b| {
        a.get_str("id")
            .unwrap_or("")
            .cmp(b.get_str("id").unwrap_or(""))
    });
    for item in templates.iter().chain(related.iter()) {
        let evidence = item
            .get("evidence")
            .and_then(PValue::as_arr)
            .map(|items| items.to_vec())
            .unwrap_or_default();
        let id = item.get_str("id").unwrap_or("");
        if evidence.is_empty() {
            return Err(format!("template_provenance: empty evidence for {id}"));
        }
        for ev in evidence {
            let rel = ev.get_str("path").unwrap_or("");
            if rel.starts_with(".bench/") || rel.contains("/proofs/") || rel.contains("/ml_files/")
            {
                return Err(format!(
                    "template_provenance: forbidden evidence path {} for {id}",
                    gov_util::py_repr(rel)
                ));
            }
            if !root.join(rel).exists() {
                return Err(format!(
                    "template_provenance: missing evidence path {} for {id}",
                    gov_util::py_repr(rel)
                ));
            }
        }
    }
    let exposure_classes = PValue::Obj(
        ORIGIN_EXPOSURE_CLASSES
            .iter()
            .map(|name| {
                (
                    (*name).to_string(),
                    PValue::Str(legacy_by_origin(name).to_string()),
                )
            })
            .collect(),
    );
    Ok(PValue::obj(vec![
        ("schema", PValue::Str(SCHEMA_ID.into())),
        ("generated_by", PValue::Str("tools/template_provenance.py".into())),
        (
            "scope",
            PValue::obj(vec![
                ("scanned_files", str_vec(&SCAN_FILES)),
                ("tagged_files", str_vec(&TAG_FILES)),
                (
                    "template_definition",
                    PValue::Str(
                        "every const &str in the scanned files that is a multiline raw proof/template string, a proof/tactic-bearing string, or a known explicit template macro/concat constant; plus the dynamic template functions in src/tools/emit.rs; queries/statements and plain config strings are excluded".into(),
                    ),
                ),
                (
                    "hash_definition",
                    PValue::Str(
                        "text_sha256 is the SHA-256 of the decoded literal text for literal constants and of the declaration/function source span for macro/concat/dynamic templates; bytes is the decoded literal length or the source-span length".into(),
                    ),
                ),
            ]),
        ),
        ("exposure_classes", exposure_classes),
        ("counts", PValue::obj(vec![])),
        ("templates", PValue::Arr(templates)),
        ("related_lemma_sources", PValue::Arr(related)),
        (
            "accepted_rows_by_template",
            PValue::obj(vec![]),
        ),
        ("unknown_or_mixed", PValue::obj(vec![])),
    ]))
}

// ---------------------------------------------------------------------------
// Row-level propagation
// ---------------------------------------------------------------------------

fn route_spec(
    route_id: &str,
    source_files: &[&str],
    token: &str,
    token_paths: &[&str],
    exposure: &str,
    human: &str,
    receipt: &str,
    notes: &str,
    extra: &[(&str, &str)],
) -> PValue {
    let mut evidence = vec![PValue::obj(vec![
        ("path", PValue::Str(receipt.to_string())),
        (
            "role",
            PValue::Str("construction receipt for the row".into()),
        ),
    ])];
    for (path, role) in extra {
        evidence.push(PValue::obj(vec![
            ("path", PValue::Str((*path).to_string())),
            ("role", PValue::Str((*role).to_string())),
        ]));
    }
    evidence.push(PValue::obj(vec![
        ("path", PValue::Str(DECISION_0002_REL.into())),
        (
            "role",
            PValue::Str("standing rule: XCII.667 is the last consulted case; pre-lock has no withholding record; post-lock clean means no human proof recorded".into()),
        ),
    ]));
    PValue::obj(vec![
        ("route_id", PValue::Str(route_id.to_string())),
        ("source_files", str_vec(source_files)),
        ("introducing_token", PValue::Str(token.to_string())),
        ("introducing_paths", str_vec(token_paths)),
        ("exposure_class", PValue::Str(exposure.to_string())),
        ("human_proof_consulted", PValue::Str(human.to_string())),
        ("evidence", PValue::Arr(evidence)),
        ("notes", PValue::Str(notes.to_string())),
    ])
}

fn unresolved_route_spec(receipt: &str) -> PValue {
    PValue::obj(vec![
        ("route_id", PValue::Str("unresolved".into())),
        ("source_files", PValue::Arr(Vec::new())),
        ("introducing_token", PValue::Null),
        ("introducing_paths", PValue::Arr(Vec::new())),
        ("exposure_class", PValue::Str("unknown-needs-review".into())),
        ("human_proof_consulted", PValue::Str("unknown".into())),
        ("evidence", PValue::Arr(Vec::new())),
        (
            "notes",
            PValue::Str(format!(
                "No deterministic route mapping for construction receipt {}.",
                gov_util::py_repr(receipt)
            )),
        ),
        (
            "unresolved_reason",
            PValue::Str(format!(
                "no route mapping for receipt {}",
                gov_util::py_repr(receipt)
            )),
        ),
    ])
}

pub fn unmatched_route_spec(
    _root: &Path,
    _task: &str,
    arch: &str,
    op: &str,
    base: &str,
    construction: &str,
) -> PValue {
    let receipt = construction
        .split_once(':')
        .map(|(_, rest)| rest)
        .unwrap_or(construction);
    let emit = "src/tools/emit.rs";
    let shape = "src/tools/shape.rs";
    let notes_unrecorded = "Pre-lock construction route; no committed receipt records human-proof consultation and no withholding protocol existed before decision 0002 (2026-12-16), so exposure stays unknown rather than clean.";
    let bridge_half = "tools/bridge_half_ref.ml";
    let bridge_triple = "tools/bridge_triple_ref.ml";
    let bridge_half_exec = "BRIDGE_HALF_REF_TAC";
    let bridge_triple_exec = "BRIDGE_TRIPLE_REF_TAC";
    if receipt == "research/receipts/xcii1-official-eval-48.md" {
        if op == "double" {
            return route_spec(
                "src/tools/shape.rs::x86_route::doubling -> emit.rs::build_x86",
                &[emit, shape],
                "x86_route",
                &[shape],
                "pre-lock-unknown",
                "unknown",
                receipt,
                &format!(
                    "XCII.1 x86 doubling D1-D4 structure route; the official-eval batch re-generated existing answers from the current compiler. {notes_unrecorded}"
                ),
                &[(
                    "research/receipts/xcii1-doubling-cost-ledger.md",
                    "XCII.1 doubling cost ledger",
                )],
            );
        }
        return route_spec(
            "src/tools/emit.rs::build_x86::fixed-width bridge residue close",
            &[emit],
            "build_x86",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "Early fixed-width add/sub/neg bridge-residue route in build_x86; XCII.1 verified the already-accepted 48-task corpus with the current compiler. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if matches!(
        receipt,
        "research/receipts/xcii2-official-eval-half.md"
            | "research/receipts/xcii2-official-eval-heldout.md"
    ) && op == "half"
    {
        return route_spec(
            "tools/bridge_half_ref.ml::BRIDGE_HALF_REF_TAC",
            &[bridge_half, emit],
            bridge_half_exec,
            &[bridge_half],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "Reusable halving reference route (TELOS.032); no human-proof consultation recorded. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if matches!(
        receipt,
        "research/receipts/xcii2-official-eval-triple.md"
            | "research/receipts/xcii2-official-eval-heldout.md"
            | "research/receipts/xcii2-official-eval-dualc.md"
    ) {
        let mut extra: Vec<(&str, &str)> = Vec::new();
        let mut note = format!(
            "Reusable tripling reference route (TELOS.032); no human-proof consultation recorded. {notes_unrecorded}"
        );
        if receipt == "research/receipts/xcii2-official-eval-dualc.md" {
            extra.push((
                "src/tools/derive.rs",
                "x86 semantics table: adox added by a9848ffd (TELOS.032b)",
            ));
            note = format!(
                "Reusable tripling reference route with the TELOS.032b x86 ADCX/ADOX dual-carry semantics fix. {notes_unrecorded}"
            );
        }
        return route_spec(
            "tools/bridge_triple_ref.ml::BRIDGE_TRIPLE_REF_TAC",
            &[bridge_triple, emit],
            bridge_triple_exec,
            &[bridge_triple],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &note,
            &extra,
        );
    }
    if receipt == "research/receipts/xcii7-x86-schoolbook.md" {
        return route_spec(
            "src/tools/shape.rs::classify_mul_x86 -> emit.rs x86 column-sum schoolbook close",
            &[emit, shape],
            "classify_mul_x86",
            &[shape],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "Recogniser-gated x86 schoolbook close; the receipt records the relation rule and upstream x86 ACCSTEPS idiom, with no human-proof consultation recorded for construction. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii9-x86-p521-triple-close.md" {
        return route_spec(
            "tools/bridge_triple_ref.ml::BRIDGE_TRIPLE_RAW_REF_SEED_TAC (p521 overflow-bit lemma)",
            &[bridge_triple, emit],
            "BRIDGE_TRIPLE_RAW_REF_SEED_TAC",
            &[bridge_triple],
            "consulted-proof-derived",
            "yes: upstream overflowbit8lemma ported verbatim into tools/bridge_triple_ref.ml (XCII.9 §1)",
            receipt,
            "XCII.9 §1 states the lemma is ported verbatim from the upstream human proof; both p521 siblings inline that support file. Permanent consulted-proof-derived exposure.",
            &[],
        );
    }
    if receipt == "research/receipts/xcii15-x86-karatsuba.md" {
        return route_spec(
            "src/tools/shape.rs::classify_mulx_dual_carry -> x86 mulx dual-carry close",
            &[emit, shape],
            "classify_mulx_dual_carry",
            &[shape],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.15 states the close is recogniser-gated and structural, not a port; no human-proof consultation recorded. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii32-x86-mod-condsub.md" {
        return route_spec(
            "src/tools/emit.rs::mod_condsub_x86_close",
            &[emit, shape],
            "mod_condsub_x86_close",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "x86 fixed-width modular reduction by decoded mask; receipt reports long upstream run 8 and no consultation. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii33-byte-order.md" {
        if base == "bignum_tolebytes_p521" {
            return route_spec(
                "src/tools/emit.rs::byte_order_partial_to_arm/x86 (p521 tolebytes)",
                &[emit],
                "byte_order_partial_to_arm",
                &[emit],
                "consulted-proof-derived",
                "yes: receipt §9 states the p521 tolebytes close reuses the upstream residue argument (re-laid-out), not an independent derivation",
                receipt,
                "XCII.33 §9 explicitly reports the p521 tolebytes number-theoretic argument as reusing the upstream argument, not an independent derivation.",
                &[],
            );
        }
        let token = if base.contains("TO") || base.contains("ENDIAN") {
            "byte_order_derive"
        } else {
            "byte_order_from_arm"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token} (byte-order conversion)"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.33 byte-order recogniser/close generated from the decoded permutation; maximum own-upstream run 9 (below threshold 15). {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii35-word-functional.md" {
        let negmodinv = base.contains("negmodinv");
        let human = if negmodinv {
            "yes: receipt §6/§9 states the two negmodinv closes reproduce the upstream two-phase structure and are a port of that argument, not an independent derivation"
        } else {
            "unknown"
        };
        let notes = if negmodinv {
            "XCII.35 negmodinv close is explicitly reported as a port of the upstream argument (max own run 13/14).".to_string()
        } else {
            format!("XCII.35 reports the word-functional closes share at most a simulation call or single rewrite line with upstream; no human-proof consultation recorded. {notes_unrecorded}")
        };
        let token = format!("word_{arch}_tactic");
        return route_spec(
            &format!("src/tools/emit.rs::{token} ({op})"),
            &[emit, shape],
            &token,
            &[emit],
            if negmodinv {
                "consulted-proof-derived"
            } else {
                "pre-lock-unknown"
            },
            human,
            receipt,
            &notes,
            &[],
        );
    }
    if receipt == "research/receipts/xcii36-fixed-width-select.md" {
        if base.contains("optneg") {
            return route_spec(
                "src/tools/emit.rs::fixed_width_neg_complement_close (optneg)",
                &[emit, shape],
                "fixed_width_neg_complement_close",
                &[emit],
                "consulted-proof-derived",
                "yes: receipt §6 states the six optneg closes are a port of the upstream argument (line-for-line upstream proof before line regroup)",
                receipt,
                "XCII.36 §6 explicitly reports the six optneg closes as a port of the upstream argument, not an independent derivation.",
                &[],
            );
        }
        let token = if op == "nonzero" {
            "fixed_width_nonzero_close"
        } else {
            "fixed_width_select_close"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token} ({op})"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.36 mux/nonzero fixed-width closes; receipt reports token overlap as mixed but no human-proof consultation recorded. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii41-loop-invariants.md" {
        let token = if op == "odd" || op == "even" {
            "parity_tactic"
        } else {
            "zero_test_tactic"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token} ({op})"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.41 synthesized loop invariant close (parity/zero-test); lcs_coverage 0.795-0.864. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii42-loop-extensions.md" {
        let token = match op {
            "digit" => "digit_tactic",
            "of_word" => "from_word_tactic",
            "mux" => "select_tactic",
            _ => "select_tactic",
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token} ({op})"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.42 synthesized short-loop close (digit/of_word/mux); receipt reports lcs_coverage < 0.86. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii43-copy-compare.md" {
        return route_spec(
            "src/tools/emit.rs::copy_tactic",
            &[emit, shape],
            "copy_tactic",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.43 multi-phase copy close; lcs_coverage 0.74-0.76, no upstream tactic text quoted. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii46-comparison-fix.md" {
        let token = if op == "eq" {
            "eq_tactic"
        } else {
            "order_tactic"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token} ({op})"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.46 comparison close; lcs_coverage 0.819613-0.879359 (<0.88). {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii48-variable-arithmetic.md" {
        let token = if arch == "x86" {
            "opt_add_x86_tactic"
        } else {
            "opt_add_tactic"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token}"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!("XCII.48 length-parametric optional-add close. {notes_unrecorded}"),
            &[],
        );
    }
    if receipt == "research/receipts/xcii50-borrow-invariants.md" {
        let token = if op == "optsub" {
            if arch == "x86" {
                "opt_sub_x86_tactic"
            } else {
                "opt_sub_tactic"
            }
        } else if arch == "x86" {
            "opt_neg_x86_tactic"
        } else {
            "opt_neg_tactic"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token}"),
            &[emit, shape],
            token,
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.50 borrow-threaded optsub/optneg close; x86 optneg is measured mixed but no human-proof consultation recorded. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii52-scan-family.md" {
        return route_spec(
            "src/tools/emit.rs::pow2_tactic",
            &[emit, shape],
            "pow2_tactic",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.52 power-of-two scan close; lcs_coverage 0.9698-0.9714 (mixed), synthesised from the decoded plan. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii55-scan-witnesses.md" {
        return route_spec(
            "src/tools/emit.rs::scan_tactic",
            &[emit, shape],
            "scan_tactic",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.55 recovered witness pair and emitted scan induction; receipt flags lcs 0.982759-0.994595 as mixed/effectively template-equivalent but states no upstream body is transcribed or read at emit time. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii65-shift-close.md" {
        let token = if arch == "x86" {
            "shift_small_x86_tactic"
        } else {
            "shift_small_tactic"
        };
        return route_spec(
            &format!("src/tools/emit.rs::{token} (shl_small)"),
            &[emit],
            token,
            &[emit],
            "consulted-proof-derived",
            "yes: receipt §6(b) states construction consulted the target human proof (not as an extraction), proof skeleton mirrors the library proof, lcs coverage 0.975 reported ported-like not independent",
            receipt,
            "XCII.65 §6(b) discloses consultation of the target human proof and reports the 0.975 ported-like coverage; not an independent derivation.",
            &[],
        );
    }
    if receipt == "research/receipts/xcii67-shr-add-sub.md" {
        return route_spec(
            "src/tools/emit.rs::shift_small_shr_tactic (shr_small)",
            &[emit, "src/tools/lowering.rs"],
            "shift_small_shr_tactic",
            &[emit],
            "consulted-proof-derived",
            "yes: receipt §5(b) states the upstream human bignum_shr_small.ml was read to understand the mathematics (disclosed), lcs coverage 0.976-0.988 reported ported-like",
            receipt,
            "XCII.67 §5(b) explicitly discloses reading the upstream human bignum_shr_small.ml for the mathematics; reported ported-like, not independent.",
            &[],
        );
    }
    if receipt == "research/receipts/xcii85-add-close.md" {
        return route_spec(
            "src/tools/emit.rs::arith_add_close_arm",
            &[emit],
            "arith_add_close_arm",
            &[emit],
            "consulted-proof-derived",
            "yes: receipt §5.2 states the ARM generic slice bignum_add.ml was read to cross-check loop counts and flag conventions",
            receipt,
            "XCII.85 §5.2 explicitly records reading the ARM generic bignum_add human slice to cross-check counts and flag conventions.",
            &[],
        );
    }
    if receipt == "research/receipts/xcii88-arm-sub-close.md" {
        return route_spec(
            "src/tools/emit.rs::arith_close_arm (shared add/sub)",
            &[emit, "src/tools/proof_ir.rs"],
            "arith_close_arm",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.88 shared ARM arithmetic close; receipt records no human-proof consultation for subtraction. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii95-x86-arith-close.md" {
        return route_spec(
            "src/tools/emit.rs::arith_close_x86",
            &[emit],
            "arith_close_x86",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.95 x86 generic addition close; receipt records no human-proof consultation. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii97-x86-sub-close.md" {
        return route_spec(
            "src/tools/emit.rs::arith_close_x86_sub",
            &[emit, "src/tools/proof_ir.rs"],
            "arith_close_x86_sub",
            &[emit],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.97 x86 subtraction close; receipt records no human-proof consultation. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii99-windows-regions.md" {
        return route_spec(
            "src/tools/shape.rs::verify_region -> emit.rs::arith_close_x86(_sub) Windows region",
            &[emit, shape],
            "verify_region",
            &[shape],
            "pre-lock-unknown",
            "unknown",
            receipt,
            &format!(
                "XCII.99 Windows x64 verification region derived from decoded prologue/epilogue and the statement; no human-proof consultation recorded. {notes_unrecorded}"
            ),
            &[],
        );
    }
    if receipt == "research/receipts/xcii558-montgomery-family.md" {
        return route_spec(
            "src/tools/emit.rs::mont_reduction_tactic / mont_reduction_close",
            &[emit],
            "mont_reduction_tactic",
            &[emit],
            "consulted-proof-derived",
            "yes: construction-exposure.json records this target human_proof_consulted=yes, exposure_class=development-exposed (XCII.552 §2 hand-proof accumulator ranges compared; XCII.558 §1)",
            receipt,
            "XCII.558 §1 states the ARM demont targets are development-exposed and construction-exposure.json records human_proof_consulted=yes, exposure_class=development-exposed.",
            &[(
                CONSTRUCTION_EXPOSURE_REL,
                "construction-exposure ledger: arm demont target human_proof_consulted=yes, development-exposed",
            )],
        );
    }
    if receipt == "research/receipts/xcii561-p521-montgomery.md" {
        return route_spec(
            "src/tools/emit.rs::decode_mont_shift_fold -> mont_shift_fold_close",
            &[emit],
            "decode_mont_shift_fold",
            &[emit],
            "consulted-proof-derived",
            "yes: construction-exposure.json records arm.bignum_demont_p521 human_proof_consulted=yes, exposure_class=development-exposed (XCII.552 §2)",
            receipt,
            "XCII.561 adds the shift-fold close; construction-exposure.json permanently records the ARM demont target development-exposed (human proof consulted).",
            &[(
                CONSTRUCTION_EXPOSURE_REL,
                "construction-exposure ledger: arm.bignum_demont_p521 human_proof_consulted=yes, development-exposed",
            )],
        );
    }
    if receipt == "research/receipts/xcii570-x86-montgomery.md" {
        return route_spec(
            "src/tools/emit.rs::mont_reduction_simulation x86 neg/cmov per-step route",
            &[emit],
            "x86_neg_fold_uses_the_per_step_accumulator_loop",
            &[emit],
            "pre-lock-unknown",
            "unknown: receipt §5 and construction-exposure.json keep exposure=unknown, not clean",
            receipt,
            &format!(
                "XCII.570 §5 keeps human_proof_consulted=unknown, exposure_class=unknown, not clean; measured coverage provenance=ported is token overlap only. {notes_unrecorded}"
            ),
            &[(
                CONSTRUCTION_EXPOSURE_REL,
                "construction-exposure ledger: x86.bignum_demont_p256_alt exposure_class=unknown",
            )],
        );
    }
    if receipt == "research/receipts/xcii583-benchmark-folds.md" {
        return route_spec(
            "src/tools/emit.rs::mont_multiplier_fold_close",
            &[emit],
            "mont_multiplier_fold_close",
            &[emit],
            "consulted-proof-derived",
            "yes: construction-exposure.json records arm.bignum_demont_p256k1 human_proof_consulted=yes, exposure_class=development-exposed; XCII.583 §1 names the target development-exposed",
            receipt,
            "XCII.583 §1 states the ARM demont_p256k1 target is development-exposed; the certified-recurrence close does not remove that permanent exposure.",
            &[(
                CONSTRUCTION_EXPOSURE_REL,
                "construction-exposure ledger: arm.bignum_demont_p256k1 human_proof_consulted=yes, development-exposed",
            )],
        );
    }
    if receipt == "research/receipts/xcii591-disclosed-dev.md" {
        if op == "optneg" {
            return route_spec(
                "src/tools/emit.rs::fixed_width_neg_complement_close (optneg)",
                &[emit, shape],
                "fixed_width_neg_complement_close",
                &[emit],
                "consulted-proof-derived",
                "inherited: the optneg route close is the XCII.36 upstream-argument port (line-for-line upstream proof before regroup); XCII.591 says proof text stayed unreadable and the target is also disclosed development-exposed",
                receipt,
                "XCII.591/XCII.592/XCII.593 emitted and admitted the optneg targets as development-exposed through the disclosed allow-list; the close template itself is the XCII.36 upstream-argument port.",
                &[
                    (
                        "research/receipts/xcii36-fixed-width-select.md",
                        "XCII.36 §6: the optneg close is a port of the upstream argument",
                    ),
                    (
                        DISCLOSED_ALLOWLIST_REL,
                        "disclosed development allow-list: target is development-exposed",
                    ),
                ],
            );
        }
        if op == "mod" {
            return route_spec(
                "src/tools/emit.rs::mod_condsub_x86_close (x86 modular reduction)",
                &[emit, shape],
                "mod_condsub_x86_close",
                &[emit],
                "pre-lock-unknown",
                "unknown: XCII.591 receipt records no human-proof read and the disclosed allow-list marks the target development-exposed",
                receipt,
                &format!(
                    "XCII.591 emitted the x86 mod closes under a disclosed development allow-list (proof text unreadable); origin route human-proof exposure is not recorded. {notes_unrecorded}"
                ),
                &[(
                    DISCLOSED_ALLOWLIST_REL,
                    "disclosed development allow-list: target is development-exposed",
                )],
            );
        }
        return route_spec(
            "src/tools/emit.rs::mont_reduction_simulation / mont_reduction_close (x86 demont)",
            &[emit],
            "mont_reduction_close",
            &[emit],
            "pre-lock-unknown",
            "unknown: XCII.591 receipt records no human-proof read and the disclosed allow-list marks the target development-exposed",
            receipt,
            &format!(
                "XCII.591 emitted x86 demont_sm2 under a disclosed development allow-list (proof text unreadable); construction-exposure.json records exposure_class development-exposed with human_proof_consulted=unknown. {notes_unrecorded}"
            ),
            &[(
                DISCLOSED_ALLOWLIST_REL,
                "disclosed development allow-list: target is development-exposed",
            )],
        );
    }
    if receipt == "research/receipts/xcii649-demont-p256-coverage.md" {
        return route_spec(
            "src/tools/emit.rs::mont_reduction_tactic / mont_reduction_close (x86 demont)",
            &[emit],
            "mont_reduction_close",
            &[emit],
            "pre-lock-unknown",
            "unknown: receipt §5 records exposure=unknown and construction-exposure.json keeps the x86 demont target unknown, not clean",
            receipt,
            &format!(
                "XCII.649 §5 records exposure=unknown (not clean) and measured coverage provenance=mixed; no human-proof consultation is established either way. {notes_unrecorded}"
            ),
            &[(
                CONSTRUCTION_EXPOSURE_REL,
                "construction-exposure ledger: x86 demont census targets remain unknown, not clean",
            )],
        );
    }
    unresolved_route_spec(receipt)
}

fn parse_task(task: &str) -> (String, String, String) {
    let parts: Vec<&str> = task.splitn(3, '.').collect();
    if parts.len() != 3 {
        return (String::new(), String::new(), task.to_string());
    }
    (
        parts[0].to_string(),
        parts[1].to_string(),
        parts[2].to_string(),
    )
}

fn answer_path(root: &Path, task: &str) -> PathBuf {
    let (arch, base, theorem) = parse_task(task);
    root.join("research/axis-a/observations")
        .join(format!("{arch}__{base}__{theorem}"))
        .join("answer.fed")
}

fn row_templates(
    task: &str,
    answer_text: &str,
    known_ids: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let (arch, base, theorem) = parse_task(task);
    let _op = if (base.starts_with("bignum_") || base.starts_with("word_")) && base.contains('_') {
        base.split_once('_').map(|(_, rest)| rest).unwrap_or("")
    } else {
        ""
    };
    let mut matches: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |tid: &str, why: &str| {
        if known_ids.contains(tid) {
            matches
                .entry(tid.to_string())
                .or_default()
                .push(why.to_string());
        }
    };
    let construction_templates: Vec<(&str, Vec<(&str, &str)>)> = vec![
        (
            "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT",
            vec![
                ("tools/cmadd_tactic_template.ml", "construction-record hand-authored-text CMADD_TACTIC_TEMPLATE"),
                ("tools/cmadd_library_check.ml", "construction-record hand-authored-text CMADD_LIBRARY_CHECK"),
                ("tools/cmadd_m1_library_check.ml", "construction-record hand-authored-text CMADD_M1_LIBRARY_CHECK"),
                ("src/tools/arith_derive/cmadd_primitives.rs", "construction-record hand-authored-text CMADD_M1_LIBRARY_CHECK"),
                ("src/tools/arith_derive/structured_answer.rs", "construction-record hand-authored-text CMADD_ANSWER_ASSEMBLY"),
                ("src/tools/arith_derive/cmadd.rs", "construction-record evidence emitter assembly module"),
            ],
        ),
        (
            "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT",
            vec![
                ("src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_CONDITIONAL_TACTIC", "construction-record hand-authored-text MONT_UNGUARDED_CONDITIONAL_TACTIC"),
                ("emit.rs::dynamic::MONT_UNGUARDED_CLOSE", "emitter dispatch mont_reduction_close_unguarded"),
            ],
        ),
        (
            "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
            vec![
                ("src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC", "construction-record hand-authored-text MONT_UNGUARDED_MASK_TACTIC"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
                ("emit.rs::dynamic::MONT_UNGUARDED_CLOSE", "emitter dispatch mont_reduction_close_unguarded"),
            ],
        ),
        (
            "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
            vec![
                ("src/tools/arith_derive/mont_unguarded_primitives.rs::MONT_UNGUARDED_MASK_TACTIC", "construction-record hand-authored-text MONT_UNGUARDED_MASK_TACTIC"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
                ("emit.rs::dynamic::MONT_UNGUARDED_CLOSE", "emitter dispatch mont_reduction_close_unguarded"),
            ],
        ),
        (
            "x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT",
            vec![
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE", "construction-record hand-authored-text MONT_SHIFT_CANCEL_CLOSE"),
            ],
        ),
        (
            "x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT",
            vec![
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS", "construction-record hand-authored-text MONT_SHIFT_CANCEL_LEMMAS"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION", "construction-record hand-authored-text MONT_SHIFT_CANCEL_SIMULATION"),
                ("emit.rs::dynamic::MONT_SHIFT_CANCEL_CLOSE", "construction-record hand-authored-text MONT_SHIFT_CANCEL_CLOSE"),
            ],
        ),
        (
            "x86.bignum_madd.BIGNUM_MADD_CORRECT",
            vec![
                ("src/tools/arith_derive/pass_close.rs::PASS_CLOSE_TACTIC", "construction-record hand-authored-text PASS_CLOSE_TACTIC"),
                ("src/tools/arith_derive/pass_close_primitives.rs", "construction-record hand-authored-text PASS_CLOSE_PRIMITIVES"),
                ("emit.rs::MADD_PROLOGUE_BRANCH_HELPERS", "answer helper marker MADD_VAL_CSEL_MIN"),
                ("emit.rs::MADD_ZERO_TRIP_HELPERS", "answer helper marker ZT_FOLD/NSUM_APPEND_I"),
                ("emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE", "answer marker STORE_FRAME_CONSERVATION"),
                ("emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE", "answer comment marker normalise the two carry bits"),
                ("emit.rs::EXIT_BITVAL_CONG_LEMMA", "answer marker let BITVAL_CONG = prove"),
                ("emit.rs::EXIT_STORE_CARRY_LEMMA", "answer marker let STORE_FRAME_CARRY = prove"),
                ("emit.rs::EXIT_SHIFT_CARRY_LEMMA", "answer marker let STORE_FRAME_SHIFT_CARRY = prove"),
                ("emit.rs::EXIT_SHIFT_NO_TOP_LEMMA", "answer marker let MADD_SHIFT_NO_TOP = prove"),
                ("emit.rs::EXIT_TOP_BOUND_LEMMA", "answer marker let MADD_EXIT_TOP_BOUND_X = prove"),
                ("emit.rs::EXIT_SUM_BOUND_LEMMA", "answer marker let MADD_EXIT_SUM_BOUND = prove"),
                ("emit.rs::MADD_X86_INIT_HELPERS", "answer marker INNER_INIT_WORD_ADD/INNER_INIT_RBX"),
                ("emit.rs::X86_PADOWN_BRANCH_HELPERS", "answer marker INNER_JBE_WORD"),
            ],
        ),
    ];
    if let Some((_, entries)) = construction_templates.iter().find(|(t, _)| *t == task) {
        for (tid, why) in entries {
            add(tid, why);
        }
    }
    let mont_arm: &[(&str, &str, &str)] = &[
        (
            "arm",
            "BIGNUM_MONTMUL_P256_ALT_CORRECT",
            "emit.rs::MONT_P256_MUL_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_AMONTMUL_P256_ALT_CORRECT",
            "emit.rs::MONT_AMONTMUL_P256_ALT_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_MONTMUL_P384_ALT_CORRECT",
            "emit.rs::MONT_P384_MUL_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_AMONTMUL_P384_ALT_CORRECT",
            "emit.rs::MONT_AMONTMUL_P384_ALT_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_MONTMUL_P521_ALT_CORRECT",
            "emit.rs::MONT_P521_MUL_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_MONTSQR_P256_ALT_CORRECT",
            "emit.rs::MONT_P256_SQR_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_MONTSQR_P384_ALT_CORRECT",
            "emit.rs::MONT_P384_SQR_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_MONTSQR_P521_ALT_CORRECT",
            "emit.rs::MONT_P521_SQR_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_AMONTSQR_P256_ALT_CORRECT",
            "emit.rs::MONT_AMONTSQR_P256_ALT_CLOSE",
        ),
        (
            "arm",
            "BIGNUM_AMONTSQR_P384_ALT_CORRECT",
            "emit.rs::MONT_AMONTSQR_P384_ALT_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTMUL_P256_CORRECT",
            "emit.rs::MONT_X86_MULX_P256_MONTMUL_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTSQR_P256_CORRECT",
            "emit.rs::MONT_X86_MULX_P256_MONTSQR_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTMUL_P384_CORRECT",
            "emit.rs::MONT_X86_MULX_P384_MONTMUL_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTSQR_P384_CORRECT",
            "emit.rs::MONT_X86_MULX_P384_MONTSQR_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTMUL_P521_CORRECT",
            "emit.rs::MONT_X86_MULX_P521_MONTMUL_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTSQR_P521_CORRECT",
            "emit.rs::MONT_X86_MULX_P521_MONTSQR_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTMUL_P256_ALT_CORRECT",
            "emit.rs::MONT_X86_P256_MUL_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTSQR_P256_ALT_CORRECT",
            "emit.rs::MONT_X86_P256_SQR_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_AMONTMUL_P256_ALT_CORRECT",
            "emit.rs::MONT_X86_AMONTMUL_P256_ALT_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_AMONTSQR_P256_ALT_CORRECT",
            "emit.rs::MONT_X86_AMONTSQR_P256_ALT_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTMUL_P384_ALT_CORRECT",
            "emit.rs::MONT_X86_P384_MUL_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTSQR_P384_ALT_CORRECT",
            "emit.rs::MONT_X86_P384_SQR_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_AMONTMUL_P384_ALT_CORRECT",
            "emit.rs::MONT_X86_AMONTMUL_P384_ALT_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_AMONTSQR_P384_ALT_CORRECT",
            "emit.rs::MONT_X86_AMONTSQR_P384_ALT_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTMUL_P521_ALT_CORRECT",
            "emit.rs::MONT_X86_P521_MUL_CLOSE",
        ),
        (
            "x86",
            "BIGNUM_MONTSQR_P521_ALT_CORRECT",
            "emit.rs::MONT_X86_P521_SQR_CLOSE",
        ),
    ];
    for (mt_arch, mt_theorem, tid) in mont_arm {
        if *mt_arch == arch && *mt_theorem == theorem {
            add(tid, &format!("task dispatch arch={arch} theorem={theorem}"));
        }
    }
    for (mt_task, tid) in [
        (
            "arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT",
            "emit.rs::MODMUL_P256K1_MUL_CLOSE",
        ),
        (
            "arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT",
            "emit.rs::MODMUL_P256K1_SQR_CLOSE",
        ),
        (
            "arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT",
            "emit.rs::MODMUL_P521_MUL_CLOSE",
        ),
        (
            "arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT",
            "emit.rs::MODMUL_P521_SQR_CLOSE",
        ),
    ] {
        if task == mt_task {
            add(tid, "task dispatch MODMUL_ARM_RULES");
        }
    }
    if matches!(
        task,
        "arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT" | "arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT"
    ) {
        add(
            "emit.rs::KARATSUBA_MUL_6_12_CLOSE",
            "task dispatch arm Karatsuba mul close",
        );
    }
    if base.starts_with("word_") {
        if arch == "arm"
            && answer_text.contains(
                "REWRITE_TAC[BIT_WORD_OR; BIT_WORD_AND; BIT_WORD_SUBWORD; BIT_WORD_JOIN] THEN",
            )
        {
            add(
                "emit.rs::WORD_BYTE_REVERSE_ARM_CLOSE",
                "answer marker word byte-reverse ARM close",
            );
        }
        if arch == "x86"
            && answer_text.contains("CONV_TAC(TOP_DEPTH_CONV BIT_WORD_CONV) THEN REFL_TAC")
        {
            add(
                "emit.rs::WORD_BYTE_REVERSE_X86_CLOSE",
                "answer marker word byte-reverse x86 close",
            );
        }
    }
    if matches!(
        base.as_str(),
        "bignum_modadd" | "bignum_modsub" | "bignum_moddouble" | "bignum_modoptneg"
    ) {
        let form = &base["bignum_".len()..];
        let tid = match (form, arch.as_str()) {
            ("modadd", "arm") => Some("src/tools/mod_loop_templates.rs::ARM_MODADD"),
            ("modadd", "x86") => Some("src/tools/mod_loop_templates.rs::X86_MODADD"),
            ("modsub", "arm") => Some("src/tools/mod_loop_templates.rs::ARM_MODSUB"),
            ("modsub", "x86") => Some("src/tools/mod_loop_templates.rs::X86_MODSUB"),
            ("moddouble", "arm") => Some("src/tools/mod_loop_templates.rs::ARM_MODDOUBLE"),
            ("moddouble", "x86") => Some("src/tools/mod_loop_templates.rs::X86_MODDOUBLE"),
            ("modoptneg", "arm") => Some("src/tools/mod_loop_templates.rs::ARM_MODOPTNEG"),
            ("modoptneg", "x86") => Some("src/tools/mod_loop_templates.rs::X86_MODOPTNEG"),
            _ => None,
        };
        if let Some(tid) = tid {
            add(
                tid,
                &format!("task dispatch modular loop arch={arch} form={form}"),
            );
        }
    }
    if answer_text.contains("TEKMERION_ARM_XACCSTEP_TAC") {
        add(
            "emit.rs::TEKMERION_ARM_TACTIC",
            "answer marker TEKMERION_ARM_XACCSTEP_TAC",
        );
    }
    if answer_text.contains("TEKMERION_ARM_ACCSTEPS_TAC") {
        add(
            "emit.rs::TEKMERION_ARM_SIMULATION",
            "answer marker TEKMERION_ARM_ACCSTEPS_TAC",
        );
    }
    if answer_text.contains("RULE_ASSUM_TAC(REWRITE_RULE[WORD_NEG_EQ_0; WORD_BITVAL_EQ_0])") {
        add(
            "emit.rs::NEG_CF_REWRITE",
            "answer exact marker NEG_CF_REWRITE",
        );
    }
    if answer_text.contains("let MULADD_FOLD_N = prove") {
        add(
            "emit.rs::MULADD_FOLD_N_HELPER",
            "answer marker let MULADD_FOLD_N = prove",
        );
    }
    for (marker, tid, why) in [
        (
            "let MADD_VAL_CSEL_MIN = prove",
            "emit.rs::MADD_PROLOGUE_BRANCH_HELPERS",
            "answer helper marker MADD_VAL_CSEL_MIN",
        ),
        (
            "let MADD_ADC_CARRY = prove",
            "emit.rs::MADD_ACC_CLOSE_HELPERS",
            "answer helper marker MADD_ADC_CARRY",
        ),
        (
            "let ZT_FOLD = prove",
            "emit.rs::MADD_ZERO_TRIP_HELPERS",
            "answer helper marker ZT_FOLD",
        ),
        (
            "(* zero-trip: define the complement ghost at the pre-store state *)",
            "emit.rs::MADD_ZERO_TRIP_CLOSE_TEMPLATE",
            "answer comment marker zero-trip",
        ),
        (
            "let STORE_FRAME_CONSERVATION = prove",
            "emit.rs::MADD_ZERO_TRIP_X86_CLOSE_TEMPLATE",
            "answer marker let STORE_FRAME_CONSERVATION = prove",
        ),
        (
            "(* normalise the two carry bits to the decoded flags *)",
            "emit.rs::X86_EXIT_CONSERVATION_CLOSE_TEMPLATE",
            "answer comment marker normalise the two carry bits",
        ),
        (
            "let BITVAL_CONG = prove",
            "emit.rs::EXIT_BITVAL_CONG_LEMMA",
            "answer marker let BITVAL_CONG = prove",
        ),
        (
            "let STORE_FRAME_CARRY = prove",
            "emit.rs::EXIT_STORE_CARRY_LEMMA",
            "answer marker let STORE_FRAME_CARRY = prove",
        ),
        (
            "let STORE_FRAME_SHIFT_CARRY = prove",
            "emit.rs::EXIT_SHIFT_CARRY_LEMMA",
            "answer marker let STORE_FRAME_SHIFT_CARRY = prove",
        ),
        (
            "let MADD_SHIFT_NO_TOP = prove",
            "emit.rs::EXIT_SHIFT_NO_TOP_LEMMA",
            "answer marker let MADD_SHIFT_NO_TOP = prove",
        ),
        (
            "let MADD_EXIT_TOP_BOUND_X = prove",
            "emit.rs::EXIT_TOP_BOUND_LEMMA",
            "answer marker let MADD_EXIT_TOP_BOUND_X = prove",
        ),
        (
            "let MADD_EXIT_SUM_BOUND = prove",
            "emit.rs::EXIT_SUM_BOUND_LEMMA",
            "answer marker let MADD_EXIT_SUM_BOUND = prove",
        ),
        (
            "let INNER_INIT_WORD_ADD = prove",
            "emit.rs::MADD_X86_INIT_HELPERS",
            "answer helper marker INNER_INIT_WORD_ADD",
        ),
        (
            "let INNER_JBE_WORD = prove",
            "emit.rs::X86_PADOWN_BRANCH_HELPERS",
            "answer helper marker INNER_JBE_WORD",
        ),
    ] {
        if answer_text.contains(marker) {
            add(tid, why);
        }
    }
    if answer_text.contains("let mmlemma_comm = prove") {
        add(
            "emit.rs::dynamic::MONT_SHIFT_CANCEL_LEMMAS",
            "answer marker let mmlemma_comm = prove",
        );
    }
    if answer_text.contains("REWRITE_RULE[trivsublemma]") {
        add(
            "emit.rs::dynamic::MONT_SHIFT_CANCEL_SIMULATION",
            "answer marker REWRITE_RULE[trivsublemma]",
        );
    }
    matches
        .into_iter()
        .map(|(tid, whys)| {
            let unique: BTreeSet<String> = whys.into_iter().collect();
            (tid, unique.into_iter().collect::<Vec<_>>().join("; "))
        })
        .collect()
}

pub fn exposure_summary(classes: &[String]) -> (String, String) {
    if classes.is_empty() {
        return ("unknown-needs-review".to_string(), "unknown".to_string());
    }
    let unique: BTreeSet<String> = classes.iter().cloned().collect();
    let unique_vec: Vec<String> = unique.iter().cloned().collect();
    let summary = if unique_vec.len() == 1 {
        unique_vec[0].clone()
    } else {
        "mixed".to_string()
    };
    let legacy = if unique.contains("consulted-proof-derived") {
        "development-exposed"
    } else if unique.iter().any(|c| {
        c == "pre-lock-unknown" || c == "pre-lock-local-source" || c == "unknown-needs-review"
    }) {
        "unknown"
    } else {
        "candidate-clean"
    };
    (summary, legacy.to_string())
}

fn pv_obj_get_str<'a>(value: &'a PValue, key: &str) -> Option<&'a str> {
    value.get(key).and_then(PValue::as_str)
}

fn pv_obj_bool(value: &PValue, key: &str) -> Option<bool> {
    value.get(key).and_then(PValue::as_bool)
}

fn exposure_overrides(root: &Path) -> BTreeMap<String, PValue> {
    let mut overrides: BTreeMap<String, PValue> = BTreeMap::new();
    let ledger_path = root.join(CONSTRUCTION_EXPOSURE_REL);
    if ledger_path.is_file() {
        let doc = read_json_pv_ordered(&ledger_path).unwrap_or_else(|_| PValue::obj(vec![]));
        if let Some(targets) = doc.get("targets").and_then(PValue::as_arr) {
            for target in targets {
                let Some(task) = target.get_str("task") else {
                    continue;
                };
                let Some(exposure) = target.get_str("exposure_class") else {
                    continue;
                };
                if LEGACY_EXPOSURE_CLASSES.contains(&exposure) {
                    overrides.insert(
                        task.to_string(),
                        PValue::obj(vec![
                            ("exposure_class", PValue::Str(exposure.to_string())),
                            ("source", PValue::Str(CONSTRUCTION_EXPOSURE_REL.into())),
                            (
                                "human_proof_consulted",
                                target
                                    .get("human_proof_consulted")
                                    .cloned()
                                    .unwrap_or_else(|| PValue::Str("unknown".into())),
                            ),
                            (
                                "reason",
                                PValue::Str("construction-exposure ledger target entry".into()),
                            ),
                        ]),
                    );
                }
            }
        }
    }
    let allow_path = root.join(DISCLOSED_ALLOWLIST_REL);
    if allow_path.is_file() {
        let doc = read_json_pv_ordered(&allow_path).unwrap_or_else(|_| PValue::obj(vec![]));
        if let Some(spent) = doc.get("spent").and_then(|v| match v {
            PValue::Obj(members) => Some(members.clone()),
            _ => None,
        }) {
            for (task, _) in spent {
                overrides.entry(task).or_insert_with(|| {
                    PValue::obj(vec![
                        ("exposure_class", PValue::Str("development-exposed".into())),
                        ("source", PValue::Str(DISCLOSED_ALLOWLIST_REL.into())),
                        (
                            "human_proof_consulted",
                            PValue::Str("unknown".into()),
                        ),
                        (
                            "reason",
                            PValue::Str(
                                "disclosed development allow-list entry (permanent development-exposed)"
                                    .into(),
                            ),
                        ),
                    ])
                });
            }
        }
    }
    overrides
}

fn lock_meta(root: &Path) -> PValue {
    let decision = git_introducing_file_iso(root, DECISION_0002_REL);
    PValue::obj(vec![
        ("decision_record", PValue::Str(DECISION_0002_REL.into())),
        ("commit", PValue::Str(decision.commit)),
        ("timestamp", PValue::Str(decision.timestamp)),
        ("date", PValue::Str(decision.date)),
        ("subject", PValue::Str(decision.subject)),
        ("history_status", PValue::Str(decision.history_status)),
        (
            "rule",
            PValue::Str(
                "Decision 0002 standing rule: constructors are developed without human-proof consultation; XCII.667 is the last consulted case; a consulted constructor is permanently development-exposed. Pre-lock rows have no withholding record. The lock boundary used here is the decision-record commit timestamp."
                    .into(),
            ),
        ),
    ])
}

fn str_sorted_pvalue(items: &BTreeMap<String, i64>) -> PValue {
    PValue::Obj(
        items
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Int(*v)))
            .collect(),
    )
}

fn value_as_sorted_str(value: Option<&PValue>) -> Option<String> {
    value
        .filter(|v| !v.is_null())
        .and_then(|v| v.as_str().map(str::to_string))
}

pub fn build_rows(root: &Path, map_doc: &PValue) -> Result<PValue, String> {
    let mut entries: BTreeMap<String, PValue> = BTreeMap::new();
    for item in map_doc
        .get("templates")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
    {
        if let Some(id) = item.get_str("id") {
            entries.insert(id.to_string(), item.clone());
        }
    }
    for item in map_doc
        .get("related_lemma_sources")
        .and_then(PValue::as_arr)
        .unwrap_or(&[])
    {
        if let Some(id) = item.get_str("id") {
            entries.insert(id.to_string(), item.clone());
        }
    }
    let known_ids: BTreeSet<String> = entries.keys().cloned().collect();
    let coverage_path = root.join(COVERAGE_REL);
    if !coverage_path.is_file() {
        return Err(format!(
            "template_provenance: missing coverage ledger {COVERAGE_REL}"
        ));
    }
    let coverage_text = fs::read_to_string(&coverage_path).map_err(|error| error.to_string())?;
    let coverage_rows = csv::parse_dicts(&coverage_text)?;
    let accepted: Vec<BTreeMap<String, String>> = coverage_rows
        .into_iter()
        .filter(|row| {
            row.get("status")
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
                == "official_accepted"
        })
        .collect();
    let mut scan_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    let scanner_path = root.join(SCANNER_REPORT_REL);
    if scanner_path.is_file() {
        let doc = read_json_pv_ordered(&scanner_path)?;
        if let Some(rows) = doc.get("rows").and_then(PValue::as_arr) {
            for row in rows {
                if let Some(task) = row.get("task").and_then(PValue::as_str) {
                    if !task.is_empty() {
                        let mut unbound: Vec<String> = row
                            .get("unbound_identifiers")
                            .and_then(PValue::as_arr)
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(|u| u.get_str("name").map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        unbound.sort();
                        let unbound_count = match row.get("unbound_count") {
                            Some(value) if !value.is_null() => value.clone(),
                            _ => PValue::Int(unbound.len() as i64),
                        };
                        scan_by_task.insert(
                            task.to_string(),
                            PValue::obj(vec![
                                ("status", row.get("status").cloned().unwrap_or(PValue::Null)),
                                ("unbound_count", unbound_count),
                                (
                                    "unbound_identifiers",
                                    PValue::Arr(unbound.into_iter().map(PValue::Str).collect()),
                                ),
                            ]),
                        );
                    }
                }
            }
        }
    }
    let record_dir = root.join(RECORDS_DIR_REL);
    let mut record_names: Vec<String> = fs::read_dir(&record_dir)
        .map(|read| {
            read.flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".construction.json"))
                .collect()
        })
        .unwrap_or_default();
    record_names.sort();
    let mut records_by_task: BTreeMap<String, PValue> = BTreeMap::new();
    for name in record_names {
        let path = record_dir.join(&name);
        let Ok(rec) = read_json_pv_ordered(&path) else {
            continue;
        };
        let Some(task) = rec
            .get("task")
            .map(|v| pv_str_like(v))
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let rel = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| name.clone());
        let exposure_class = rec
            .get("exposure")
            .and_then(|e| e.get("exposure_class"))
            .cloned()
            .unwrap_or(PValue::Null);
        let method = rec.get("method").cloned().unwrap_or(PValue::Null);
        records_by_task.insert(
            task,
            PValue::obj(vec![
                ("path", PValue::Str(rel)),
                ("exposure_class", exposure_class),
                ("method", method),
            ]),
        );
    }
    let lock = lock_meta(root);
    let overrides = exposure_overrides(root);
    let mut receipt_meta_cache: BTreeMap<String, History> = BTreeMap::new();
    let mut route_meta_cache: BTreeMap<(String, Vec<String>), History> = BTreeMap::new();
    let mut rows: Vec<PValue> = Vec::new();
    let lock_timestamp = pv_obj_get_str(&lock, "timestamp")
        .unwrap_or("unknown")
        .to_string();
    let lock_relation = |timestamp: &str| -> String {
        if lock_timestamp == "unknown" || timestamp == "unknown" {
            "unknown".to_string()
        } else if timestamp > lock_timestamp.as_str() {
            "post-lock".to_string()
        } else {
            "pre-lock".to_string()
        }
    };
    for r in &accepted {
        let task = r
            .get("task")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let (arch, base, theorem) = parse_task(&task);
        let op = r.get("op").cloned().unwrap_or_default().trim().to_string();
        let construction = r
            .get("construction")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_string();
        let (construction_kind, construction_receipt) = match construction.split_once(':') {
            Some((kind, receipt)) => (kind.to_string(), receipt.to_string()),
            None => ("unrecorded".to_string(), construction.clone()),
        };
        let rmeta = if construction_receipt.is_empty() {
            History::unknown(String::new(), "(no output)".into())
        } else {
            if !receipt_meta_cache.contains_key(&construction_receipt) {
                receipt_meta_cache.insert(
                    construction_receipt.clone(),
                    git_introducing_file_iso(root, &construction_receipt),
                );
            }
            receipt_meta_cache[&construction_receipt].clone()
        };
        let ans_path = answer_path(root, &task);
        let answer_text = if ans_path.is_file() {
            String::from_utf8_lossy(&fs::read(&ans_path).unwrap_or_default()).into_owned()
        } else {
            String::new()
        };
        let matches = row_templates(&task, &answer_text, &known_ids);
        let template_ids: Vec<String> = matches.iter().map(|(tid, _)| tid.clone()).collect();
        let mut classes: Vec<String> = template_ids
            .iter()
            .filter_map(|tid| {
                entries
                    .get(tid)
                    .and_then(|e| e.get_str("exposure_class"))
                    .map(str::to_string)
            })
            .collect();
        let (mut summary, mut legacy) = exposure_summary(&classes);
        let record = records_by_task.get(&task);
        let mut origin_classification: Option<PValue> = None;
        if template_ids.is_empty() {
            let spec = unmatched_route_spec(root, &task, &arch, &op, &base, &construction);
            let token = value_as_sorted_str(spec.get("introducing_token"));
            let mut unresolved_reason = value_as_sorted_str(spec.get("unresolved_reason"));
            let introducing_paths: Vec<String> = spec
                .get("introducing_paths")
                .and_then(PValue::as_arr)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(PValue::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let smeta = if token.is_some() && unresolved_reason.is_none() {
                let key = (token.clone().unwrap(), introducing_paths.clone());
                let meta = if let Some(found) = route_meta_cache.get(&key) {
                    found.clone()
                } else {
                    let computed = git_introducing_token_iso(root, &key.0, &introducing_paths);
                    route_meta_cache.insert(key, computed.clone());
                    computed
                };
                if meta.history_status != "determined" {
                    unresolved_reason = Some(format!(
                        "route token {} in {} has no determined introducing commit in git history",
                        gov_util::py_repr(token.as_deref().unwrap_or("")),
                        gov_util::py_list_repr(&introducing_paths)
                    ));
                }
                meta
            } else {
                History::unknown(String::new(), String::new())
            };
            if let Some(reason) = unresolved_reason {
                summary = "unknown-needs-review".to_string();
                legacy = "unknown".to_string();
                classes.clear();
                origin_classification = Some(PValue::obj(vec![
                    ("status", PValue::Str("unresolved".into())),
                    ("unresolved_reason", PValue::Str(reason)),
                    ("route_id", PValue::Str("unresolved".into())),
                    (
                        "source_files",
                        spec.get("source_files")
                            .cloned()
                            .unwrap_or_else(|| PValue::Arr(Vec::new())),
                    ),
                    ("introducing_commit", PValue::Str("unknown".into())),
                    ("introducing_commit_date", PValue::Str("unknown".into())),
                    ("build_date", PValue::Str(rmeta.date.clone())),
                    (
                        "lock_relation",
                        PValue::Str(lock_relation(&rmeta.timestamp)),
                    ),
                    ("exposure_class", PValue::Str("unknown-needs-review".into())),
                    ("human_proof_consulted", PValue::Str("unknown".into())),
                    (
                        "evidence",
                        spec.get("evidence")
                            .cloned()
                            .unwrap_or_else(|| PValue::Arr(Vec::new())),
                    ),
                    (
                        "notes",
                        spec.get("notes")
                            .cloned()
                            .unwrap_or_else(|| PValue::Str(String::new())),
                    ),
                ]));
            } else {
                summary = pv_obj_get_str(&spec, "exposure_class")
                    .unwrap_or("unknown-needs-review")
                    .to_string();
                legacy = legacy_by_origin(&summary).to_string();
                classes.clear();
                classes.push(summary.clone());
                origin_classification = Some(PValue::obj(vec![
                    ("status", PValue::Str("classified".into())),
                    (
                        "route_id",
                        spec.get("route_id").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "source_files",
                        spec.get("source_files")
                            .cloned()
                            .unwrap_or_else(|| PValue::Arr(Vec::new())),
                    ),
                    (
                        "introducing_token",
                        spec.get("introducing_token")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "introducing_paths",
                        spec.get("introducing_paths")
                            .cloned()
                            .unwrap_or_else(|| PValue::Arr(Vec::new())),
                    ),
                    ("introducing_commit", PValue::Str(smeta.commit.clone())),
                    (
                        "introducing_commit_timestamp",
                        PValue::Str(smeta.timestamp.clone()),
                    ),
                    ("introducing_commit_date", PValue::Str(smeta.date.clone())),
                    ("introducing_subject", PValue::Str(smeta.subject.clone())),
                    ("introducing_method", PValue::Str(smeta.method.clone())),
                    ("build_commit", PValue::Str(rmeta.commit.clone())),
                    ("build_date", PValue::Str(rmeta.date.clone())),
                    ("build_timestamp", PValue::Str(rmeta.timestamp.clone())),
                    (
                        "lock_relation",
                        PValue::Str(lock_relation(&rmeta.timestamp)),
                    ),
                    ("exposure_class", PValue::Str(summary.clone())),
                    (
                        "human_proof_consulted",
                        spec.get("human_proof_consulted")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "evidence",
                        spec.get("evidence")
                            .cloned()
                            .unwrap_or_else(|| PValue::Arr(Vec::new())),
                    ),
                    (
                        "notes",
                        spec.get("notes")
                            .cloned()
                            .unwrap_or_else(|| PValue::Str(String::new())),
                    ),
                ]));
            }
        }
        let record_exposure = record
            .and_then(|rec| rec.get_str("exposure_class"))
            .map(str::to_string);
        let construction_exposure = if let Some(exposure) = record_exposure
            .as_deref()
            .filter(|e| LEGACY_EXPOSURE_CLASSES.contains(e))
        {
            exposure.to_string()
        } else if template_ids.is_empty() && overrides.contains_key(&task) {
            overrides[&task]
                .get_str("exposure_class")
                .unwrap_or("unknown")
                .to_string()
        } else {
            legacy.clone()
        };
        if template_ids.is_empty() && overrides.contains_key(&task) {
            if let (Some(classification), Some(ov)) =
                (origin_classification.as_mut(), overrides.get(&task))
            {
                classification.set(
                    "construction_exposure_override",
                    PValue::obj(vec![
                        (
                            "exposure_class",
                            ov.get("exposure_class").cloned().unwrap_or(PValue::Null),
                        ),
                        ("source", ov.get("source").cloned().unwrap_or(PValue::Null)),
                        (
                            "human_proof_consulted",
                            ov.get("human_proof_consulted")
                                .cloned()
                                .unwrap_or(PValue::Null),
                        ),
                        ("reason", ov.get("reason").cloned().unwrap_or(PValue::Null)),
                    ]),
                );
                let mut evidence: Vec<PValue> = classification
                    .get("evidence")
                    .and_then(PValue::as_arr)
                    .map(|items| items.to_vec())
                    .unwrap_or_default();
                evidence.push(PValue::obj(vec![
                    ("path", ov.get("source").cloned().unwrap_or(PValue::Null)),
                    ("role", ov.get("reason").cloned().unwrap_or(PValue::Null)),
                ]));
                classification.set("evidence", PValue::Arr(evidence));
            }
        }
        let scan = scan_by_task.get(&task);
        let self_contained_status = match scan {
            Some(scan) => scan.get("status").cloned().unwrap_or(PValue::Null),
            None => PValue::Str("unknown".into()),
        };
        let strict_eligible = scan
            .and_then(|s| s.get_str("status"))
            .map(|s| s == "self_contained")
            .unwrap_or(false);
        let unbound_identifiers = scan
            .and_then(|s| s.get("unbound_identifiers"))
            .cloned()
            .unwrap_or_else(|| PValue::Arr(Vec::new()));
        let template_tags: Vec<PValue> = matches
            .iter()
            .map(|(tid, why)| {
                let item = &entries[tid];
                let file = item
                    .get("file")
                    .filter(|v| !v.is_null())
                    .or_else(|| item.get("path"))
                    .cloned()
                    .unwrap_or(PValue::Null);
                PValue::obj(vec![
                    ("id", PValue::Str(tid.clone())),
                    ("name", item.get("name").cloned().unwrap_or(PValue::Null)),
                    ("file", file),
                    (
                        "introducing_commit",
                        item.get("introducing_commit")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "exposure_class",
                        item.get("exposure_class").cloned().unwrap_or(PValue::Null),
                    ),
                    (
                        "legacy_exposure_class",
                        item.get("legacy_exposure_class")
                            .cloned()
                            .unwrap_or(PValue::Null),
                    ),
                    (
                        "proof_local_helpers",
                        item.get("proof_local_helpers")
                            .cloned()
                            .unwrap_or_else(|| PValue::Arr(Vec::new())),
                    ),
                    ("matched_by", PValue::Str(why.clone())),
                ])
            })
            .collect();
        let mut classes_sorted = classes.clone();
        classes_sorted.sort();
        classes_sorted.dedup();
        let answer_rel = if ans_path.is_file() {
            ans_path
                .strip_prefix(root)
                .map(|p| PValue::Str(p.to_string_lossy().replace('\\', "/")))
                .unwrap_or(PValue::Null)
        } else {
            PValue::Null
        };
        let answer_sha = if ans_path.is_file() {
            PValue::Str(sha256_file(&ans_path).unwrap_or_default())
        } else {
            PValue::Null
        };
        let construction_receipt_value = if construction_receipt.is_empty() {
            PValue::Null
        } else {
            PValue::Str(construction_receipt.clone())
        };
        let origin_resolution = if !template_ids.is_empty() {
            "matched-template"
        } else if summary == "unknown-needs-review" {
            "unresolved"
        } else {
            "classified-from-construction-receipt"
        };
        rows.push(PValue::obj(vec![
            ("task", PValue::Str(task.clone())),
            ("arch", PValue::Str(arch)),
            ("base", PValue::Str(base)),
            ("theorem", PValue::Str(theorem)),
            ("op", PValue::Str(op)),
            (
                "family",
                PValue::Str(
                    r.get("family")
                        .cloned()
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                ),
            ),
            ("construction_kind", PValue::Str(construction_kind)),
            ("construction_receipt", construction_receipt_value),
            (
                "construction_receipt_commit",
                PValue::Str(rmeta.commit.clone()),
            ),
            (
                "construction_receipt_timestamp",
                PValue::Str(rmeta.timestamp.clone()),
            ),
            ("construction_receipt_date", PValue::Str(rmeta.date.clone())),
            (
                "construction_receipt_subject",
                PValue::Str(rmeta.subject.clone()),
            ),
            (
                "construction_lock_relation",
                PValue::Str(lock_relation(&rmeta.timestamp)),
            ),
            ("answer_path", answer_rel),
            ("answer_sha256", answer_sha),
            (
                "template_ids",
                PValue::Arr(
                    template_ids
                        .iter()
                        .map(|t| PValue::Str(t.clone()))
                        .collect(),
                ),
            ),
            ("template_tags", PValue::Arr(template_tags)),
            (
                "template_origin_exposure_classes",
                PValue::Arr(classes_sorted.into_iter().map(PValue::Str).collect()),
            ),
            (
                "template_origin_exposure_summary",
                PValue::Str(summary.clone()),
            ),
            (
                "template_origin_legacy_exposure_class",
                PValue::Str(legacy.clone()),
            ),
            (
                "origin_classification",
                origin_classification.unwrap_or(PValue::Null),
            ),
            ("origin_resolution", PValue::Str(origin_resolution.into())),
            (
                "construction_record",
                record
                    .and_then(|rec| rec.get("path").cloned())
                    .unwrap_or(PValue::Null),
            ),
            (
                "row_construction_exposure_class",
                PValue::Str(construction_exposure),
            ),
            ("independently_constructed_claim", PValue::Bool(false)),
            ("self_contained_status", self_contained_status),
            ("strict_admission_eligible", PValue::Bool(strict_eligible)),
            ("unbound_identifiers", unbound_identifiers),
        ]));
    }
    rows.sort_by(|a, b| {
        a.get_str("task")
            .unwrap_or("")
            .cmp(b.get_str("task").unwrap_or(""))
    });
    let mut by_template: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in &rows {
        let task = row.get_str("task").unwrap_or("");
        for tid in row.get_arr("template_ids").unwrap_or(&[]) {
            if let Some(tid) = tid.as_str() {
                by_template
                    .entry(tid.to_string())
                    .or_default()
                    .insert(task.to_string());
            }
        }
    }
    let mut class_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut summary_counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        let key = row
            .get_str("template_origin_exposure_summary")
            .unwrap_or("");
        *summary_counts.entry(key.to_string()).or_insert(0) += 1;
        for class in row
            .get_arr("template_origin_exposure_classes")
            .unwrap_or(&[])
        {
            if let Some(name) = class.as_str() {
                *class_counts.entry(name.to_string()).or_insert(0) += 1;
            }
        }
    }
    let mut resolution_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut lock_counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut unmatched_counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        *resolution_counts
            .entry(row.get_str("origin_resolution").unwrap_or("").to_string())
            .or_insert(0) += 1;
        *lock_counts
            .entry(
                row.get_str("construction_lock_relation")
                    .unwrap_or("")
                    .to_string(),
            )
            .or_insert(0) += 1;
        if row
            .get_arr("template_ids")
            .map(|arr| arr.is_empty())
            .unwrap_or(true)
        {
            *unmatched_counts
                .entry(
                    row.get_str("template_origin_exposure_summary")
                        .unwrap_or("")
                        .to_string(),
                )
                .or_insert(0) += 1;
        }
    }
    let mut by_row_exposure: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        *by_row_exposure
            .entry(
                row.get_str("row_construction_exposure_class")
                    .unwrap_or("")
                    .to_string(),
            )
            .or_insert(0) += 1;
    }
    let mut by_self_status: BTreeMap<String, i64> = BTreeMap::new();
    for row in &rows {
        *by_self_status
            .entry(
                row.get("self_contained_status")
                    .map(|v| pv_str_like(v))
                    .unwrap_or_else(|| "None".into()),
            )
            .or_insert(0) += 1;
    }
    let rows_with_match = rows
        .iter()
        .filter(|r| {
            r.get_arr("template_ids")
                .map(|a| !a.is_empty())
                .unwrap_or(false)
        })
        .count() as i64;
    let accepted_rows = rows.len() as i64;
    let by_template_out = PValue::Obj(
        by_template
            .iter()
            .map(|(tid, tasks)| {
                (
                    tid.clone(),
                    PValue::Arr(tasks.iter().cloned().map(PValue::Str).collect()),
                )
            })
            .collect(),
    );
    Ok(PValue::obj(vec![
        ("schema", PValue::Str(ROWS_SCHEMA_ID.into())),
        (
            "generated_by",
            PValue::Str("tools/template_provenance.py".into()),
        ),
        (
            "scope",
            PValue::obj(vec![
                ("accepted_rows", PValue::Int(accepted_rows)),
                ("source_ledger", PValue::Str(COVERAGE_REL.into())),
                (
                    "self_containment_source",
                    PValue::Str(SCANNER_REPORT_REL.into()),
                ),
                ("lock", lock),
                (
                    "note",
                    PValue::Str(
                        "Row-level construction-provenance view.  template_ids are matched from the template map by structural task dispatch, committed construction-record hand choices, and exact answer markers.  Rows with no scanned template match are classified from their committed construction receipt, source route and read-only git history; a genuine unknown stays unknown-needs-review with an explicit reason.  independently_constructed_claim is false for every row; self-containment is reported separately and does not imply independent construction."
                            .into(),
                    ),
                ),
            ]),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("accepted_rows", PValue::Int(accepted_rows)),
                (
                    "rows_with_template_match",
                    PValue::Int(rows_with_match),
                ),
                (
                    "rows_without_template_match",
                    PValue::Int(accepted_rows - rows_with_match),
                ),
                (
                    "rows_by_origin_resolution",
                    str_sorted_pvalue(&resolution_counts),
                ),
                (
                    "rows_by_construction_lock_relation",
                    str_sorted_pvalue(&lock_counts),
                ),
                (
                    "rows_without_template_match_by_origin_exposure",
                    str_sorted_pvalue(&unmatched_counts),
                ),
                (
                    "rows_by_template_origin_exposure_summary",
                    str_sorted_pvalue(&summary_counts),
                ),
                (
                    "rows_by_template_origin_exposure_class",
                    str_sorted_pvalue(&class_counts),
                ),
                (
                    "rows_by_row_construction_exposure_class",
                    str_sorted_pvalue(&by_row_exposure),
                ),
                (
                    "rows_by_self_contained_status",
                    str_sorted_pvalue(&by_self_status),
                ),
                (
                    "templates_with_accepted_rows",
                    PValue::Int(by_template.len() as i64),
                ),
            ]),
        ),
        ("accepted_rows_by_template", by_template_out),
        ("rows", PValue::Arr(rows)),
    ]))
}

fn pv_str_like(value: &PValue) -> String {
    match value {
        PValue::Null => String::new(),
        PValue::Bool(true) => "True".into(),
        PValue::Bool(false) => "False".into(),
        PValue::Int(n) => n.to_string(),
        PValue::UInt(n) => n.to_string(),
        PValue::Float(n) => py_float_repr(*n),
        PValue::Str(text) => text.clone(),
        other => format!("{other:?}"),
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

// ---------------------------------------------------------------------------
// Renderers
// ---------------------------------------------------------------------------

pub fn render_json_sorted(doc: &PValue) -> String {
    format!("{}\n", doc.dumps_pretty(2, true, false))
}

pub fn render_map_md(doc: &PValue) -> String {
    let scope = doc.get("scope").cloned().unwrap_or(PValue::Null);
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Template provenance map (T11.119.6)".into());
    lines.push(String::new());
    lines.push(
        "Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.".into(),
    );
    lines.push(String::new());
    lines.push(
        "Exposure classes are origin-exposure classes over the emitter template text. They".into(),
    );
    lines.push(
        "are separate from answer self-containment and from any independent-synthesis".into(),
    );
    lines.push("claim: `independently_built` is `false` for every template and every row.".into());
    lines.push(String::new());
    lines.push("## Scope and definition".into());
    lines.push(String::new());
    let scanned = scope
        .get_arr("scanned_files")
        .map(|items| {
            items
                .iter()
                .filter_map(PValue::as_str)
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let tagged = scope
        .get_arr("tagged_files")
        .map(|items| {
            items
                .iter()
                .filter_map(PValue::as_str)
                .map(|p| format!("`{p}`"))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    lines.push(format!("- Scanned files: {scanned}"));
    lines.push(format!("- Tagged Rust files: {tagged}"));
    lines.push(format!(
        "- {}",
        scope.get_str("template_definition").unwrap_or("")
    ));
    lines.push(format!(
        "- {}",
        scope.get_str("hash_definition").unwrap_or("")
    ));
    lines.push(String::new());
    let counts = doc.get("counts").cloned().unwrap_or(PValue::Null);
    lines.push("## Counts".into());
    lines.push(String::new());
    lines.push(format!(
        "- templates: **{}**",
        counts.get_i64("templates_total").unwrap_or(0)
    ));
    lines.push(format!(
        "- constants: **{}**; dynamic template functions: **{}**",
        counts.get_i64("const_templates").unwrap_or(0),
        counts.get_i64("dynamic_templates").unwrap_or(0)
    ));
    lines.push(format!(
        "- related lemma/template source groups: **{}**",
        counts.get_i64("related_lemma_sources").unwrap_or(0)
    ));
    lines.push(format!(
        "- unknown-needs-review templates: **{}**; pre-lock-unknown templates: **{}**",
        counts.get_i64("unknown_needs_review").unwrap_or(0),
        counts.get_i64("pre_lock_unknown").unwrap_or(0)
    ));
    if let Some(PValue::Obj(members)) = doc.get("row_origin_resolution_counts") {
        if !members.is_empty() {
            let mut sorted = members.clone();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            let rendered = sorted
                .iter()
                .map(|(k, v)| format!("`{k}`={}", pv_str_like(v)))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!("- row origin resolution: {rendered}"));
        }
    }
    let render_counts_map = |name: &str| -> String {
        let mut out = String::new();
        if let Some(PValue::Obj(members)) = counts.get(name) {
            let mut sorted = members.clone();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out = sorted
                .iter()
                .map(|(k, v)| format!("`{k}`={}", pv_str_like(v)))
                .collect::<Vec<_>>()
                .join(", ");
        }
        out
    };
    lines.push(format!(
        "- exposure classes: {}",
        render_counts_map("by_exposure_class")
    ));
    lines.push(format!(
        "- legacy exposure classes: {}",
        render_counts_map("by_legacy_exposure_class")
    ));
    lines.push(format!(
        "- template rows with proof-local helper names: {}",
        counts.get_i64("with_proof_local_helpers").unwrap_or(0)
    ));
    lines.push(String::new());
    lines.push("## Complete template table".into());
    lines.push(String::new());
    lines.push("| id | file | lines | bytes | introducing commit | date | exposure | legacy | proof-local helpers |".into());
    lines.push("|---|---|---|---:|---|---|---|---|---|".into());
    let templates = doc.get_arr("templates").unwrap_or(&[]);
    for item in templates {
        let helpers = item
            .get_arr("proof_local_helpers")
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_str)
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "none".into());
        lines.push(format!(
            "| `{}` | `{}` | {}-{} | {} | `{}` | {} | `{}` | `{}` | {} |",
            item.get_str("id").unwrap_or(""),
            item.get_str("file").unwrap_or(""),
            item.get_i64("start_line").unwrap_or(0),
            item.get_i64("end_line").unwrap_or(0),
            item.get_i64("bytes").unwrap_or(0),
            item.get_str("introducing_commit").unwrap_or("unknown"),
            item.get_str("introducing_commit_date").unwrap_or("unknown"),
            item.get_str("exposure_class").unwrap_or(""),
            item.get_str("legacy_exposure_class").unwrap_or(""),
            helpers
        ));
    }
    lines.push(String::new());
    lines.push("## Related lemma/template source groups".into());
    lines.push(String::new());
    lines.push(
        "| id | bytes | sha256 | introducing commit | date | exposure | legacy | tagging |".into(),
    );
    lines.push("|---|---:|---|---|---|---|---|---|".into());
    for item in doc.get_arr("related_lemma_sources").unwrap_or(&[]) {
        lines.push(format!(
            "| `{}` | {} | `{}` | `{}` | {} | `{}` | `{}` | {} |",
            item.get_str("id").unwrap_or(""),
            item.get_i64("bytes").unwrap_or(0),
            item.get_str("sha256").unwrap_or(""),
            item.get_str("introducing_commit").unwrap_or("unknown"),
            item.get_str("introducing_commit_date").unwrap_or("unknown"),
            item.get_str("exposure_class").unwrap_or(""),
            item.get_str("legacy_exposure_class").unwrap_or(""),
            item.get_str("source_tagging").unwrap_or("")
        ));
    }
    lines.push(String::new());
    lines.push("## Template-to-accepted-row counts".into());
    lines.push(String::new());
    lines.push("| template | accepted rows | rows sample |".into());
    lines.push("|---|---:|---|".into());
    let by_template = doc
        .get("accepted_rows_by_template")
        .and_then(|v| match v {
            PValue::Obj(members) => Some(members.clone()),
            _ => None,
        })
        .unwrap_or_default();
    for item in templates {
        let tid = item.get_str("id").unwrap_or("");
        let rows: Vec<String> = by_template
            .iter()
            .find(|(k, _)| k == tid)
            .and_then(|(_, v)| v.as_arr())
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let sample = if rows.len() > 4 {
            format!("{} …", rows[..4].join(", "))
        } else {
            rows.join(", ")
        };
        lines.push(format!(
            "| `{tid}` | {} | {} |",
            rows.len(),
            if sample.is_empty() {
                "—"
            } else {
                sample.as_str()
            }
        ));
    }
    lines.push(String::new());
    lines.push("## Provenance evidence and notes".into());
    lines.push(String::new());
    for item in templates {
        lines.push(format!("### `{}`", item.get_str("id").unwrap_or("")));
        lines.push(String::new());
        lines.push(format!(
            "- introducing commit: `{}` ({}): {}",
            item.get_str("introducing_commit").unwrap_or("unknown"),
            item.get_str("introducing_commit_date").unwrap_or("unknown"),
            item.get_str("introducing_subject").unwrap_or("unknown")
        ));
        lines.push(format!(
            "- discovery: `{}` in {}",
            item.get_str("introducing_method").unwrap_or(""),
            item.get("introducing_paths")
                .map(|v| pv_str_like(v))
                .unwrap_or_else(|| item.get_str("file").unwrap_or("").to_string())
        ));
        lines.push(format!(
            "- origin exposure: `{}` (legacy `{}`); human_proof_consulted: {}",
            item.get_str("exposure_class").unwrap_or(""),
            item.get_str("legacy_exposure_class").unwrap_or(""),
            item.get_str("human_proof_consulted").unwrap_or("")
        ));
        let helpers = item
            .get_arr("proof_local_helpers")
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "none".into());
        lines.push(format!("- proof-local helpers: {helpers}"));
        let evidence = item
            .get_arr("evidence")
            .map(|items| {
                items
                    .iter()
                    .map(|e| {
                        format!(
                            "`{}` ({})",
                            e.get_str("path").unwrap_or(""),
                            e.get_str("role").unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        lines.push(format!("- evidence: {evidence}"));
        lines.push(format!("- notes: {}", item.get_str("notes").unwrap_or("")));
        lines.push(String::new());
    }
    format!("{}\n", lines.join("\n"))
}

pub fn render_rows_md(doc: &PValue) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Template provenance by accepted row (T11.119.6)".into());
    lines.push(String::new());
    lines.push(
        "Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.".into(),
    );
    lines.push(String::new());
    lines.push(
        "Self-containment and template-origin exposure are separate questions. No row is".into(),
    );
    lines.push(
        "claimed independently constructed (`independently_constructed_claim=false`).".into(),
    );
    lines.push(String::new());
    let c = doc.get("counts").cloned().unwrap_or(PValue::Null);
    lines.push("## Counts".into());
    lines.push(String::new());
    lines.push(format!(
        "- accepted rows: **{}**",
        c.get_i64("accepted_rows").unwrap_or(0)
    ));
    lines.push(format!(
        "- rows with a scanned-template match: **{}**",
        c.get_i64("rows_with_template_match").unwrap_or(0)
    ));
    lines.push(format!(
        "- rows without a scanned-template match: **{}**",
        c.get_i64("rows_without_template_match").unwrap_or(0)
    ));
    let render_map = |name: &str| -> String {
        let mut out = String::new();
        if let Some(PValue::Obj(members)) = c.get(name) {
            let mut sorted = members.clone();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out = sorted
                .iter()
                .map(|(k, v)| format!("`{k}`={}", pv_str_like(v)))
                .collect::<Vec<_>>()
                .join(", ");
        }
        out
    };
    lines.push(format!(
        "- rows by origin resolution: {}",
        render_map("rows_by_origin_resolution")
    ));
    lines.push(format!(
        "- rows by construction-receipt lock relation: {}",
        render_map("rows_by_construction_lock_relation")
    ));
    lines.push(format!(
        "- unmatched rows by origin exposure: {}",
        render_map("rows_without_template_match_by_origin_exposure")
    ));
    lines.push(format!(
        "- rows by template-origin exposure summary: {}",
        render_map("rows_by_template_origin_exposure_summary")
    ));
    lines.push(format!(
        "- rows by template-origin exposure class: {}",
        render_map("rows_by_template_origin_exposure_class")
    ));
    lines.push(format!(
        "- rows by row construction exposure class: {}",
        render_map("rows_by_row_construction_exposure_class")
    ));
    lines.push(format!(
        "- rows by self-containment status: {}",
        render_map("rows_by_self_contained_status")
    ));
    lines.push(String::new());
    if let Some(lock) = doc
        .get("scope")
        .and_then(|s| s.get("lock"))
        .filter(|v| matches!(v, PValue::Obj(m) if !m.is_empty()))
    {
        lines.push("## Post-lock rule boundary".into());
        lines.push(String::new());
        lines.push(format!(
            "- lock decision: `{}` at commit `{}` ({})",
            lock.get_str("decision_record").unwrap_or(""),
            lock.get_str("commit").unwrap_or(""),
            lock.get_str("timestamp").unwrap_or("")
        ));
        lines.push(format!("- {}", lock.get_str("rule").unwrap_or("")));
        lines.push(String::new());
    }
    lines.push("## Per-row table".into());
    lines.push(String::new());
    lines.push("| task | origin exposure | classes | construction exposure | self-contained | resolution | route / templates | route commit | build date | lock |".into());
    lines.push("|---|---|---|---|---|---|---|---|---|---|".into());
    let rows = doc.get_arr("rows").unwrap_or(&[]);
    for row in rows {
        let template_ids = row.get_arr("template_ids").unwrap_or(&[]);
        let templates_rendered = template_ids
            .iter()
            .filter_map(PValue::as_str)
            .map(|t| format!("`{t}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let oc = row.get("origin_classification").filter(|v| !v.is_null());
        let (route, route_commit) = if !template_ids.is_empty() {
            (templates_rendered.clone(), "—".to_string())
        } else if let Some(oc) = oc {
            if oc.get_str("status") == Some("classified") {
                (
                    format!("`{}`", oc.get_str("route_id").unwrap_or("")),
                    format!(
                        "`{}`",
                        oc.get_str("introducing_commit").unwrap_or("unknown")
                    ),
                )
            } else {
                (
                    oc.get_str("unresolved_reason").unwrap_or("—").to_string(),
                    "—".to_string(),
                )
            }
        } else {
            ("—".to_string(), "—".to_string())
        };
        let route_display = if !template_ids.is_empty() {
            if templates_rendered.is_empty() {
                "—".to_string()
            } else {
                templates_rendered
            }
        } else {
            route
        };
        let classes = row
            .get_arr("template_origin_exposure_classes")
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_str)
                    .map(|cl| format!("`{cl}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "—".into());
        lines.push(format!(
            "| `{}` | `{}` | {classes} | `{}` | `{}` | `{}` | {route_display} | {route_commit} | `{}` | `{}` |",
            row.get_str("task").unwrap_or(""),
            row.get_str("template_origin_exposure_summary").unwrap_or(""),
            row.get_str("row_construction_exposure_class").unwrap_or(""),
            row.get_str("self_contained_status").unwrap_or(""),
            row.get_str("origin_resolution").unwrap_or(""),
            row.get_str("construction_receipt_date").unwrap_or("unknown"),
            row.get_str("construction_lock_relation").unwrap_or("unknown")
        ));
    }
    lines.push(String::new());
    lines.push("## Unmatched-row classification detail".into());
    lines.push(String::new());
    lines.push("| task | route | source files | route introducing commit | route date | build receipt | build date | lock | exposure | human proof consulted | evidence |".into());
    lines.push("|---|---|---|---|---|---|---|---|---|---|---|".into());
    for row in rows {
        let template_ids = row.get_arr("template_ids").unwrap_or(&[]);
        if !template_ids.is_empty() {
            continue;
        }
        let oc = row
            .get("origin_classification")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| PValue::obj(vec![]));
        let evidence = oc
            .get_arr("evidence")
            .map(|items| {
                items
                    .iter()
                    .map(|e| format!("`{}`", e.get_str("path").unwrap_or("")))
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "—".into());
        let source_files = oc
            .get_arr("source_files")
            .map(|items| {
                items
                    .iter()
                    .filter_map(PValue::as_str)
                    .map(|p| format!("`{p}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "—".into());
        let receipt = pv_py_str(row.get("construction_receipt"));
        lines.push(format!(
            "| `{}` | `{}` | {source_files} | `{}` | `{}` | `{}` | `{}` | `{}` | `{}` | {} | {evidence} |",
            row.get_str("task").unwrap_or(""),
            oc.get_str("route_id").unwrap_or("unresolved"),
            oc.get_str("introducing_commit").unwrap_or("unknown"),
            oc.get_str("introducing_commit_date").unwrap_or("unknown"),
            receipt,
            row.get_str("construction_receipt_date").unwrap_or("unknown"),
            oc.get_str("lock_relation").unwrap_or("unknown"),
            oc.get_str("exposure_class").unwrap_or("unknown"),
            oc.get_str("human_proof_consulted").unwrap_or("unknown")
        ));
    }
    lines.push(String::new());
    format!("{}\n", lines.join("\n"))
}

pub fn finalize_map(map_doc: &mut PValue, rows_doc: &PValue) {
    let templates: Vec<PValue> = map_doc
        .get_arr("templates")
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let related_len = map_doc
        .get_arr("related_lemma_sources")
        .map(|items| items.len())
        .unwrap_or(0) as i64;
    let mut by_class: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_legacy: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_file: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_commit: BTreeMap<String, i64> = BTreeMap::new();
    for item in &templates {
        let exposure = item.get_str("exposure_class").unwrap_or("");
        *by_class.entry(exposure.to_string()).or_insert(0) += 1;
        let legacy = item.get_str("legacy_exposure_class").unwrap_or("");
        *by_legacy.entry(legacy.to_string()).or_insert(0) += 1;
        let file = item.get_str("file").unwrap_or("");
        *by_file.entry(file.to_string()).or_insert(0) += 1;
        let commit = item.get_str("introducing_commit").unwrap_or("");
        *by_commit.entry(commit.to_string()).or_insert(0) += 1;
    }
    let count_kind = |kind: &str| -> i64 {
        templates
            .iter()
            .filter(|t| t.get_str("kind") == Some(kind))
            .count() as i64
    };
    let unknown_commit = templates
        .iter()
        .filter(|t| t.get_str("history_status") != Some("determined"))
        .count() as i64;
    let with_helpers = templates
        .iter()
        .filter(|t| {
            t.get_arr("proof_local_helpers")
                .map(|a| !a.is_empty())
                .unwrap_or(false)
        })
        .count() as i64;
    let counts = PValue::obj(vec![
        ("templates_total", PValue::Int(templates.len() as i64)),
        ("const_templates", PValue::Int(count_kind("const"))),
        (
            "dynamic_templates",
            PValue::Int(count_kind("dynamic-template-fn")),
        ),
        ("related_lemma_sources", PValue::Int(related_len)),
        ("by_exposure_class", str_sorted_pvalue(&by_class)),
        ("by_legacy_exposure_class", str_sorted_pvalue(&by_legacy)),
        ("by_file", str_sorted_pvalue(&by_file)),
        ("by_introducing_commit", str_sorted_pvalue(&by_commit)),
        (
            "unknown_needs_review",
            PValue::Int(*by_class.get("unknown-needs-review").unwrap_or(&0)),
        ),
        (
            "pre_lock_unknown",
            PValue::Int(*by_class.get("pre-lock-unknown").unwrap_or(&0)),
        ),
        (
            "consulted_proof_derived",
            PValue::Int(*by_class.get("consulted-proof-derived").unwrap_or(&0)),
        ),
        (
            "pre_lock_local_source",
            PValue::Int(*by_class.get("pre-lock-local-source").unwrap_or(&0)),
        ),
        (
            "post_lock_no_human_proof_recorded",
            PValue::Int(
                *by_class
                    .get("post-lock-no-human-proof-recorded")
                    .unwrap_or(&0),
            ),
        ),
        ("with_proof_local_helpers", PValue::Int(with_helpers)),
        ("unknown_introducing_commit", PValue::Int(unknown_commit)),
    ]);
    map_doc.set("counts", counts);
    let accepted = rows_doc
        .get("accepted_rows_by_template")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    map_doc.set("accepted_rows_by_template", accepted);
    let rows_counts = rows_doc.get("counts").cloned().unwrap_or(PValue::Null);
    let resolution_counts = rows_counts
        .get("rows_by_origin_resolution")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    map_doc.set("row_origin_resolution_counts", resolution_counts.clone());
    let summary = rows_counts
        .get("rows_by_template_origin_exposure_summary")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let rows = rows_doc.get_arr("rows").unwrap_or(&[]);
    let mut unmatched_lock: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        if row
            .get_arr("template_ids")
            .map(|a| a.is_empty())
            .unwrap_or(true)
        {
            let key = row.get_str("construction_lock_relation").unwrap_or("");
            *unmatched_lock.entry(key.to_string()).or_insert(0) += 1;
        }
    }
    let unknown_ids: Vec<PValue> = templates
        .iter()
        .filter(|t| t.get_str("exposure_class") == Some("unknown-needs-review"))
        .filter_map(|t| t.get_str("id").map(|s| PValue::Str(s.to_string())))
        .collect();
    let pre_lock_ids: Vec<PValue> = templates
        .iter()
        .filter(|t| t.get_str("exposure_class") == Some("pre-lock-unknown"))
        .filter_map(|t| t.get_str("id").map(|s| PValue::Str(s.to_string())))
        .collect();
    map_doc.set(
        "unknown_or_mixed",
        PValue::obj(vec![
            ("row_exposure_summary_counts", summary),
            ("row_origin_resolution_counts", resolution_counts),
            (
                "row_unmatched_lock_relation_counts",
                str_sorted_pvalue(&unmatched_lock),
            ),
            ("templates_unknown_needs_review", PValue::Arr(unknown_ids)),
            ("templates_pre_lock_unknown", PValue::Arr(pre_lock_ids)),
            (
                "note",
                PValue::Str(
                    "Rows with a scanned-template match carry the template origin class; rows without a scanned-template match are classified from their committed construction receipt, source route and read-only git history. Genuine unknowns stay unknown-needs-review with an explicit reason. No row is implied independent."
                        .into(),
                ),
            ),
        ]),
    );
}

// ---------------------------------------------------------------------------
// Source tagging
// ---------------------------------------------------------------------------

fn tag_line(indent: &str, item: &PValue) -> String {
    let helpers = item
        .get_arr("proof_local_helpers")
        .map(|items| {
            items
                .iter()
                .filter_map(PValue::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "none".into());
    let evidence = item
        .get_arr("evidence")
        .and_then(|items| items.first())
        .and_then(|e| e.get_str("path"))
        .unwrap_or("none");
    format!(
        "{indent}// TEMPLATE_PROVENANCE id={} commit={} exposure={} proof_local_helpers={helpers} source={evidence}",
        item.get_str("id").unwrap_or(""),
        item.get_str("introducing_commit").unwrap_or("unknown"),
        item.get_str("exposure_class").unwrap_or("")
    )
}

fn is_tag_line(line: &str) -> bool {
    let trimmed = line.trim_start_matches([' ', '\t']);
    trimmed.starts_with("// TEMPLATE_PROVENANCE")
        && trimmed["// TEMPLATE_PROVENANCE".len()..]
            .chars()
            .next()
            .map(|c| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(true)
}

pub fn apply_tags(root: &Path) -> Result<i32, String> {
    let map_doc = build_map(root)?;
    let mut by_loc: BTreeMap<String, Vec<PValue>> = BTreeMap::new();
    for item in map_doc.get_arr("templates").unwrap_or(&[]) {
        if item.get_str("source_tagging") != Some("comment") {
            continue;
        }
        by_loc
            .entry(item.get_str("file").unwrap_or("").to_string())
            .or_default()
            .push(item.clone());
    }
    let mut changed_files = 0;
    for rel in TAG_FILES {
        let mut items = by_loc.get(rel).cloned().unwrap_or_default();
        items.sort_by(|a, b| {
            b.get_i64("start_line")
                .unwrap_or(0)
                .cmp(&a.get_i64("start_line").unwrap_or(0))
        });
        let path = root.join(rel);
        let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let mut lines: Vec<String> = gov_util::splitlines_py(&text)
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut changed = false;
        for item in &items {
            let line_idx = (item.get_i64("start_line").unwrap_or(1) - 1) as usize;
            if line_idx >= lines.len() {
                return Err(format!(
                    "template_provenance: tag line out of range for {} at {}",
                    item.get_str("id").unwrap_or(""),
                    rel
                ));
            }
            let decl_line = lines[line_idx].clone();
            let indent: String = decl_line
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect();
            let new_tag = tag_line(&indent, item);
            if line_idx > 0 && is_tag_line(&lines[line_idx - 1]) {
                if lines[line_idx - 1] != new_tag {
                    lines[line_idx - 1] = new_tag;
                    changed = true;
                }
            } else {
                lines.insert(line_idx, new_tag);
                changed = true;
            }
        }
        if changed {
            write_text_file(&path, &format!("{}\n", lines.join("\n")))?;
            changed_files += 1;
            println!(
                "template_provenance: tagged {rel} ({} template(s))",
                items.len()
            );
        }
    }
    println!("template_provenance: apply-tags changed_files={changed_files}");
    Ok(0)
}

fn write_text_file(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
    }
    fs::write(path, text.as_bytes()).map_err(|error| error.to_string())
}

pub fn check_tags(root: &Path, map_doc: &PValue) -> i32 {
    let mut problems: Vec<String> = Vec::new();
    let mut by_file: BTreeMap<String, Vec<PValue>> = BTreeMap::new();
    for item in map_doc.get_arr("templates").unwrap_or(&[]) {
        if item.get_str("source_tagging") == Some("comment") {
            by_file
                .entry(item.get_str("file").unwrap_or("").to_string())
                .or_default()
                .push(item.clone());
        }
    }
    for (rel, items) in by_file {
        let path = root.join(&rel);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                problems.push(format!("{rel}: unreadable: {error}"));
                continue;
            }
        };
        let lines: Vec<String> = gov_util::splitlines_py(&text)
            .into_iter()
            .map(str::to_string)
            .collect();
        for item in &items {
            let idx = (item.get_i64("start_line").unwrap_or(1) - 1) as usize;
            let id = item.get_str("id").unwrap_or("");
            if idx == 0 || idx >= lines.len() {
                problems.push(format!(
                    "{rel}:{}: missing tag line above {id}",
                    item.get_i64("start_line").unwrap_or(0)
                ));
                continue;
            }
            let prev = &lines[idx - 1];
            let helpers = item
                .get_arr("proof_local_helpers")
                .map(|items| {
                    items
                        .iter()
                        .filter_map(PValue::as_str)
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "none".into());
            let expected_prefix = format!(
                "// TEMPLATE_PROVENANCE id={id} commit={} exposure={} proof_local_helpers={helpers} ",
                item.get_str("introducing_commit").unwrap_or("unknown"),
                item.get_str("exposure_class").unwrap_or("")
            );
            if !prev.contains(&expected_prefix) {
                problems.push(format!(
                    "{rel}:{}: tag mismatch for {id}: {}",
                    item.get_i64("start_line").unwrap_or(0),
                    gov_util::py_repr(prev.trim())
                ));
            }
            let decl = &lines[idx];
            if !decl.starts_with([' ', '\t'])
                && !decl.starts_with("const ")
                && !decl.starts_with("pub const ")
            {
                let const_line = lines[idx..(idx + 3).min(lines.len())].iter().any(|ln| {
                    let trimmed = ln.trim_start_matches([' ', '\t']);
                    if let Some(rest) = trimmed.strip_prefix("pub") {
                        let rest = rest.trim_start_matches([' ', '\t']);
                        rest.starts_with("const")
                            && rest
                                .chars()
                                .nth(5)
                                .map(|c| c == ' ' || c == '\t')
                                .unwrap_or(false)
                    } else {
                        trimmed.starts_with("const")
                            && trimmed
                                .chars()
                                .nth(5)
                                .map(|c| c == ' ' || c == '\t')
                                .unwrap_or(false)
                    }
                });
                let is_fn = {
                    let trimmed = decl.trim_start_matches([' ', '\t']);
                    trimmed.starts_with("fn")
                        && trimmed
                            .chars()
                            .nth(2)
                            .map(|c| c == ' ' || c == '\t')
                            .unwrap_or(false)
                };
                if !const_line && !is_fn {
                    problems.push(format!(
                        "{rel}:{}: declaration not found for {id}",
                        item.get_i64("start_line").unwrap_or(0)
                    ));
                }
            }
        }
    }
    if !problems.is_empty() {
        for problem in problems {
            eprintln!("template_provenance: TAG ERROR {problem}");
        }
        return 1;
    }
    0
}

pub fn check_schema(root: &Path) -> i32 {
    let path = root.join(SCHEMA_REL);
    if !path.is_file() {
        eprintln!("template_provenance: missing schema {SCHEMA_REL}");
        return 1;
    }
    let schema = match read_json_pv_ordered(&path) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("template_provenance: unreadable schema: {error}");
            return 1;
        }
    };
    let props = schema
        .get("properties")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let tp = props.get("template_provenance");
    if tp.is_none() {
        eprintln!("template_provenance: schema missing template_provenance property");
        return 1;
    }
    if tp.and_then(|v| v.get_str("type")) != Some("object") {
        eprintln!("template_provenance: schema template_provenance is not an object");
        return 1;
    }
    0
}

// ---------------------------------------------------------------------------
// Construction records
// ---------------------------------------------------------------------------

fn record_template_entries(rows_doc: &PValue, map_doc: &PValue) -> BTreeMap<String, Vec<PValue>> {
    let mut entries: BTreeMap<String, PValue> = BTreeMap::new();
    for item in map_doc.get_arr("templates").unwrap_or(&[]) {
        if let Some(id) = item.get_str("id") {
            entries.insert(id.to_string(), item.clone());
        }
    }
    for item in map_doc.get_arr("related_lemma_sources").unwrap_or(&[]) {
        if let Some(id) = item.get_str("id") {
            entries.insert(id.to_string(), item.clone());
        }
    }
    let mut out = BTreeMap::new();
    for row in rows_doc.get_arr("rows").unwrap_or(&[]) {
        let Some(record) = row.get("construction_record") else {
            continue;
        };
        if record.is_null() {
            continue;
        }
        let Some(task) = row.get_str("task") else {
            continue;
        };
        let mut tags = Vec::new();
        for tid in row.get_arr("template_ids").unwrap_or(&[]) {
            let Some(tid) = tid.as_str() else { continue };
            let Some(item) = entries.get(tid) else {
                continue;
            };
            tags.push(PValue::obj(vec![
                ("id", item.get("id").cloned().unwrap_or(PValue::Null)),
                ("name", item.get("name").cloned().unwrap_or(PValue::Null)),
                (
                    "source",
                    item.get("file")
                        .filter(|v| !v.is_null())
                        .or_else(|| item.get("path"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                ("kind", item.get("kind").cloned().unwrap_or(PValue::Null)),
                (
                    "introducing_commit",
                    item.get("introducing_commit")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "introducing_commit_date",
                    item.get("introducing_commit_date")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "introducing_subject",
                    item.get("introducing_subject")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "exposure_class",
                    item.get("exposure_class").cloned().unwrap_or(PValue::Null),
                ),
                (
                    "legacy_exposure_class",
                    item.get("legacy_exposure_class")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "human_proof_consulted",
                    item.get("human_proof_consulted")
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "proof_local_helpers",
                    item.get("proof_local_helpers")
                        .cloned()
                        .unwrap_or_else(|| PValue::Arr(Vec::new())),
                ),
                (
                    "source_sha256",
                    item.get("text_sha256")
                        .filter(|v| !v.is_null())
                        .or_else(|| item.get("sha256"))
                        .cloned()
                        .unwrap_or(PValue::Null),
                ),
                (
                    "evidence",
                    item.get("evidence")
                        .cloned()
                        .unwrap_or_else(|| PValue::Arr(Vec::new())),
                ),
                (
                    "notes",
                    item.get("notes")
                        .cloned()
                        .unwrap_or_else(|| PValue::Str(String::new())),
                ),
            ]));
        }
        out.insert(task.to_string(), tags);
    }
    out
}

fn tag_object(task: &str, tags: &[PValue], record: &PValue, map_sha256: &str) -> PValue {
    let _ = task;
    let mut classes: Vec<String> = tags
        .iter()
        .filter_map(|t| t.get_str("exposure_class").map(str::to_string))
        .collect();
    classes.sort();
    classes.dedup();
    let (summary, legacy) = exposure_summary(&classes);
    let existing = record
        .get("exposure")
        .filter(|v| matches!(v, PValue::Obj(m) if !m.is_empty()))
        .and_then(|e| e.get_str("exposure_class"));
    let row_construction =
        if let Some(value) = existing.filter(|e| LEGACY_EXPOSURE_CLASSES.contains(e)) {
            value.to_string()
        } else {
            legacy.clone()
        };
    PValue::obj(vec![
        ("schema", PValue::Str(CONSTRUCTION_TAG_SCHEMA.into())),
        ("map", PValue::Str(MAP_JSON_REL.into())),
        ("map_sha256", PValue::Str(map_sha256.to_string())),
        ("templates", PValue::Arr(tags.to_vec())),
        (
            "origin_exposure_classes",
            PValue::Arr(classes.into_iter().map(PValue::Str).collect()),
        ),
        ("origin_exposure_summary", PValue::Str(summary)),
        (
            "legacy_template_exposure_class",
            PValue::Str(legacy),
        ),
        (
            "row_construction_exposure_class",
            PValue::Str(row_construction),
        ),
        ("self_contained_claim_separate", PValue::Bool(true)),
        ("independently_built_claim", PValue::Bool(false)),
        (
            "notes",
            PValue::Str(
                "Template-origin exposure carried into the construction level. Self-containment is a separate audit (research/axis-a/answer-self-containment.json). No row is claimed independently constructed; no coverage/admission change is made."
                    .into(),
            ),
        ),
    ])
}

fn pv_get_none<'a>(value: &'a PValue, key: &str) -> Option<&'a PValue> {
    value.get(key).filter(|v| !v.is_null())
}

fn pv_py_eq(a: Option<&PValue>, b: Option<&PValue>) -> bool {
    match (a.filter(|v| !v.is_null()), b.filter(|v| !v.is_null())) {
        (None, None) => true,
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

fn pv_py_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => py_float_repr(*n),
        Some(PValue::Str(text)) => text.clone(),
        Some(other) => format!("{other:?}"),
    }
}

fn copy_path_dir(root: &Path, rel: &str) -> Result<(), String> {
    let path = root.join(rel);
    fs::create_dir_all(path).map_err(|error| error.to_string())
}

pub fn write_construction_records(
    root: &Path,
    map_doc: &PValue,
    rows_doc: &PValue,
    map_sha256: &str,
) -> Result<i32, String> {
    let tags_by_task = record_template_entries(rows_doc, map_doc);
    let record_dir = root.join(RECORDS_DIR_REL);
    let mut names: Vec<String> = fs::read_dir(&record_dir)
        .map(|read| {
            read.flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".construction.json"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut updated = 0i64;
    for name in &names {
        let path = record_dir.join(name);
        let original_text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let mut record = read_json_pv_ordered(&path)?;
        let task = record
            .get("task")
            .map(|v| pv_str_like(v))
            .unwrap_or_default();
        let tags = tags_by_task.get(&task).filter(|tags| !tags.is_empty());
        let mut changed_evidence = false;
        if let Some(PValue::Arr(items)) = record.get_mut("evidence") {
            for item in items.iter_mut() {
                let rel = item.get("path").map(|v| pv_str_like(v)).unwrap_or_default();
                if TAG_FILES.contains(&rel.as_str()) {
                    let current = sha256_file(&root.join(&rel))?;
                    let recorded = item.get("sha256").cloned();
                    if recorded.as_ref().and_then(PValue::as_str) != Some(current.as_str()) {
                        item.set("sha256", PValue::Str(current));
                        changed_evidence = true;
                    }
                }
            }
        }
        if let Some(tags) = tags {
            let tag = tag_object(&task, tags, &record, map_sha256);
            record.set("template_provenance", tag);
        } else if let Some(members) = record.as_obj_mut() {
            // An unresolved row has no matched template tags; the construction
            // record schema requires a non-empty templates array when the tag
            // is present, so the honest state is to omit the tag entirely.
            let before = members.len();
            members.retain(|(key, _)| key != "template_provenance");
            if members.len() != before {
                changed_evidence = true;
            }
        }
        let text = format!("{}\n", record.dumps_pretty(2, false, false));
        if original_text != text {
            fs::write(&path, text.as_bytes()).map_err(|error| error.to_string())?;
            updated += 1;
            println!("template_provenance: updated construction record {name}");
        } else if changed_evidence {
            println!("template_provenance: refreshed evidence digest in {name}");
        }
    }
    regenerate_hand_choices_ledger(&record_dir, &record_dir.join("hand-choices.csv"))?;
    println!("template_provenance: regenerated {HAND_CHOICES_REL}; records updated={updated}");
    Ok(0)
}

/// Rebind the recorded `sha256` of an explicitly named evidence path in every
/// construction record that cites it, then regenerate `hand-choices.csv`.
/// This is an explicit, audited rebinding mode: `--write`/`--check` do not call
/// it, so a receipt or ledger digest cannot drift silently.
pub fn refresh_evidence_paths(root: &Path, rel_paths: &[String]) -> Result<usize, String> {
    if rel_paths.is_empty() {
        return Err("no evidence path given to refresh".to_string());
    }
    let mut digests: BTreeMap<String, String> = BTreeMap::new();
    for rel in rel_paths {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!("evidence path not found: {rel}"));
        }
        digests.insert(rel.clone(), sha256_file(&path)?);
    }
    let record_dir = root.join(RECORDS_DIR_REL);
    let mut names: Vec<String> = fs::read_dir(&record_dir)
        .map(|read| {
            read.flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".construction.json"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut updated = 0usize;
    for name in &names {
        let path = record_dir.join(name);
        let original_text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
        let mut record = read_json_pv_ordered(&path)?;
        let mut changed_evidence = false;
        if let Some(PValue::Arr(items)) = record.get_mut("evidence") {
            for item in items.iter_mut() {
                let rel = item.get("path").map(|v| pv_str_like(v)).unwrap_or_default();
                if let Some(current) = digests.get(&rel) {
                    let recorded = item.get("sha256").cloned();
                    if recorded.as_ref().and_then(PValue::as_str) != Some(current.as_str()) {
                        item.set("sha256", PValue::Str(current.clone()));
                        changed_evidence = true;
                    }
                }
            }
        }
        if !changed_evidence {
            continue;
        }
        let text = format!("{}\n", record.dumps_pretty(2, false, false));
        if original_text != text {
            fs::write(&path, text.as_bytes()).map_err(|error| error.to_string())?;
            updated += 1;
            println!("template_provenance: refreshed evidence digest in {name}");
        }
    }
    regenerate_hand_choices_ledger(&record_dir, &record_dir.join("hand-choices.csv"))?;
    for rel in rel_paths {
        let digest = digests.get(rel).cloned().unwrap_or_default();
        println!("template_provenance: refreshed evidence {rel} sha256={digest}");
    }
    println!("template_provenance: regenerated {HAND_CHOICES_REL}; records updated={updated}");
    Ok(updated)
}

fn csv_cell(value: &PValue) -> String {
    match value {
        PValue::Null => String::new(),
        other => pv_py_str(Some(other)),
    }
}

fn regenerate_hand_choices_ledger(directory: &Path, out_path: &Path) -> Result<(), String> {
    let header = vec![
        "task",
        "emitter_reproduces",
        "count",
        "historical_premises",
        "historical_terminal_stitch_facts",
        "derived",
        "no_longer_needed",
        "still_hand_supplied",
        "routine_specific_hand_authored_texts",
        "item_count",
        "record_sha256",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    let mut names: Vec<String> = fs::read_dir(directory)
        .map_err(|error| error.to_string())?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for name in names {
        if !name.ends_with(".json") || name == "schema.json" {
            continue;
        }
        let path = directory.join(&name);
        let data = fs::read(&path).map_err(|error| error.to_string())?;
        let record = match read_json_json(&path) {
            Ok(doc) => doc,
            Err(_) => continue,
        };
        let choices = match record.get("hand_choices") {
            Some(Json::Obj(map)) => map,
            _ => continue,
        };
        let counted = evidence_construction::hand_authored_text_counts(&Json::Obj(choices.clone()))
            .1
            .len();
        let items = choices.get("items").and_then(Json::as_array);
        let (counts, item_count, count_value) = if let Some(items) = items {
            let mut counts = BTreeMap::new();
            for state in ["derived", "no_longer_needed", "still_hand_supplied"] {
                counts.insert(
                    state,
                    items
                        .iter()
                        .filter(|item| item.get_str("state") == Some(state))
                        .count(),
                );
            }
            (
                counts,
                Json::Int(items.len() as i64),
                choices.get("count").cloned().unwrap_or(Json::Null),
            )
        } else {
            let mut counts = BTreeMap::new();
            for state in ["derived", "no_longer_needed", "still_hand_supplied"] {
                counts.insert(state, 0);
            }
            (
                counts,
                Json::Str(String::new()),
                choices.get("count").cloned().unwrap_or(Json::Null),
            )
        };
        let emitter = record
            .get("emitter_reproduces")
            .map(eu::py_str)
            .unwrap_or_else(|| "None".into())
            .to_lowercase();
        let premises_len = choices
            .get("premises")
            .and_then(Json::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        let terminal_len = choices
            .get("terminal_stitch_facts")
            .and_then(Json::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        rows.push(vec![
            record
                .get("task")
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
            emitter,
            csv_cell(&PValue::from_json(&count_value)),
            premises_len.to_string(),
            terminal_len.to_string(),
            counts["derived"].to_string(),
            counts["no_longer_needed"].to_string(),
            counts["still_hand_supplied"].to_string(),
            counted.to_string(),
            csv_cell(&PValue::from_json(&item_count)),
            sha256::hex(&data),
        ]);
    }
    let mut text = String::new();
    let mut push_row = |row: &[String]| {
        let escaped: Vec<String> = row.iter().map(|field| csv::escape_field(field)).collect();
        text.push_str(&escaped.join(","));
        text.push_str("\r\n");
    };
    push_row(&header);
    for row in &rows {
        push_row(row);
    }
    write_text_file(out_path, &text)
}

pub fn check_construction_records(
    root: &Path,
    map_doc: &PValue,
    rows_doc: &PValue,
    map_sha256: &str,
) -> i32 {
    let tags_by_task = record_template_entries(rows_doc, map_doc);
    let record_dir = root.join(RECORDS_DIR_REL);
    let mut problems: Vec<String> = Vec::new();
    let mut record_digests: BTreeMap<String, String> = BTreeMap::new();
    let mut names: Vec<String> = fs::read_dir(&record_dir)
        .map(|read| {
            read.flatten()
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".construction.json"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in &names {
        let path = record_dir.join(name);
        let data = match fs::read(&path) {
            Ok(data) => data,
            Err(error) => {
                problems.push(format!("{name}: unreadable: {error}"));
                continue;
            }
        };
        let record = match read_json_pv_ordered(&path) {
            Ok(doc) => doc,
            Err(error) => {
                problems.push(format!("{name}: unreadable: {error}"));
                continue;
            }
        };
        let task = record
            .get("task")
            .map(|v| pv_str_like(v))
            .unwrap_or_default();
        record_digests.insert(task.clone(), sha256::hex(&data));
        let tags = tags_by_task.get(&task).filter(|tags| !tags.is_empty());
        if let Some(tags) = tags {
            let expected = tag_object(&task, tags, &record, map_sha256);
            let actual = record.get("template_provenance");
            if let Some(actual) = actual.filter(|v| matches!(v, PValue::Obj(_))) {
                if !pv_py_eq(Some(&expected), Some(actual)) {
                    let mut keys: BTreeSet<String> = BTreeSet::new();
                    if let PValue::Obj(members) = &expected {
                        for (k, _) in members {
                            keys.insert(k.clone());
                        }
                    }
                    if let PValue::Obj(members) = actual {
                        for (k, _) in members {
                            keys.insert(k.clone());
                        }
                    }
                    for key in keys {
                        if !pv_py_eq(expected.get(&key), actual.get(&key)) {
                            problems
                                .push(format!("{name}: template_provenance.{key} stale/mismatch"));
                        }
                    }
                }
            } else {
                problems.push(format!("{name}: missing template_provenance"));
            }
        } else if record.get("template_provenance").is_some() {
            problems.push(format!(
                "{name}: template_provenance present for an unresolved row with no matched template tags"
            ));
        }
        if let Some(PValue::Arr(items)) = record.get("evidence") {
            for item in items {
                let rel = item.get("path").map(|v| pv_str_like(v)).unwrap_or_default();
                if TAG_FILES.contains(&rel.as_str()) {
                    let current = sha256_file(&root.join(&rel)).unwrap_or_default();
                    let recorded = item.get("sha256").cloned();
                    if recorded.as_ref().and_then(PValue::as_str) != Some(current.as_str()) {
                        problems.push(format!(
                            "{name}: evidence {rel} sha256 stale (recorded={}, current={current})",
                            pv_py_str(recorded.as_ref())
                        ));
                    }
                }
            }
        }
    }
    let ledger_path = root.join(HAND_CHOICES_REL);
    if !ledger_path.is_file() {
        problems.push("hand-choices.csv missing".into());
    } else if let Ok(rows) = eu::csv_rows(&ledger_path) {
        for row in rows {
            let task = row.get("task").cloned().unwrap_or_default();
            if !record_digests.contains_key(&task) {
                problems.push(format!("hand-choices.csv: unknown task {task}"));
            } else if row.get("record_sha256") != record_digests.get(&task) {
                problems.push(format!("hand-choices.csv: record_sha256 stale for {task}"));
            }
        }
    }
    if !problems.is_empty() {
        for problem in problems {
            eprintln!("template_provenance: RECORD ERROR {problem}");
        }
        return 1;
    }
    0
}

pub fn census_freshness_problems(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let census_path = root.join(CURRENT_EMISSION_REL);
    if !census_path.is_file() {
        return vec!["current-emission.csv missing".into()];
    }
    let ctx = eu::EvidenceContext::new(root.to_path_buf());
    let current_source = evidence_metrics::emitter_source_identity(&ctx);
    let rows = match eu::csv_rows(&census_path) {
        Ok(rows) => rows,
        Err(error) => return vec![format!("cannot read current-emission.csv: {error}")],
    };
    let values: BTreeSet<String> = rows
        .iter()
        .map(|row| {
            row.get("emitter_source_sha256")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_lowercase()
        })
        .collect();
    if values != {
        let mut expected = BTreeSet::new();
        expected.insert(current_source.clone());
        expected
    } {
        let recorded: Vec<String> = values.into_iter().collect();
        problems.push(format!(
            "current-emission.csv emitter_source_sha256 is stale: recorded={} current={current_source}",
            gov_util::py_list_repr(&recorded)
        ));
    }
    problems
}

fn write_report_file(path: &Path, text: &str) -> Result<(), String> {
    write_text_file(path, text)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root_default = root_abs();
    let mut root = root_default.clone();
    let mut apply_tags_flag = false;
    let mut write = false;
    let mut check = false;
    let mut refresh_evidence: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!("usage: template_provenance.py [-h] [--root ROOT] [--apply-tags] [--refresh-evidence PATH]... [--write | --check]");
            return 0;
        }
        if arg == "--refresh-evidence" {
            if i + 1 >= argv.len() {
                eprintln!("template_provenance: error: argument --refresh-evidence: expected one argument");
                return 2;
            }
            refresh_evidence.push(argv[i + 1].clone());
            i += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--refresh-evidence=") {
            refresh_evidence.push(value.to_string());
            i += 1;
            continue;
        }
        if arg == "--apply-tags" {
            apply_tags_flag = true;
            i += 1;
            continue;
        }
        if arg == "--write" {
            write = true;
            i += 1;
            continue;
        }
        if arg == "--check" {
            check = true;
            i += 1;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--root=") {
            root = gov_util::realpath_py(Path::new(value));
            i += 1;
            continue;
        }
        if arg == "--root" {
            if i + 1 >= argv.len() {
                eprintln!("template_provenance: error: argument --root: expected one argument");
                return 2;
            }
            root = gov_util::realpath_py(Path::new(&argv[i + 1]));
            i += 2;
            continue;
        }
        eprintln!("template_provenance: error: unrecognized arguments: {arg}");
        return 2;
    }
    if write && check {
        eprintln!(
            "template_provenance: error: argument --check: not allowed with argument --write"
        );
        return 2;
    }
    if !refresh_evidence.is_empty() {
        if write || check || apply_tags_flag {
            eprintln!(
                "template_provenance: error: --refresh-evidence cannot be combined with --write, --check or --apply-tags"
            );
            return 2;
        }
        return match refresh_evidence_paths(&root, &refresh_evidence) {
            Ok(_) => 0,
            Err(error) => {
                eprintln!("template_provenance: {error}");
                1
            }
        };
    }
    if apply_tags_flag {
        return match apply_tags(&root) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    let mut map_doc = match build_map(&root) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let rows_doc = match build_rows(&root, &map_doc) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    finalize_map(&mut map_doc, &rows_doc);
    let map_json = render_json_sorted(&map_doc);
    let map_md = render_map_md(&map_doc);
    let rows_json = render_json_sorted(&rows_doc);
    let rows_md = render_rows_md(&rows_doc);
    let map_sha = sha_text(&map_json);
    if write {
        for (rel, text) in [
            (MAP_JSON_REL, &map_json),
            (MAP_MD_REL, &map_md),
            (ROWS_JSON_REL, &rows_json),
            (ROWS_MD_REL, &rows_md),
        ] {
            if let Err(error) = write_report_file(&root.join(rel), text) {
                eprintln!("template_provenance: {error}");
                return 1;
            }
        }
        if let Err(error) = write_construction_records(&root, &map_doc, &rows_doc, &map_sha) {
            eprintln!("{error}");
            return 1;
        }
        let counts = map_doc.get("counts").cloned().unwrap_or(PValue::Null);
        let rcounts = rows_doc.get("counts").cloned().unwrap_or(PValue::Null);
        let resolution = rcounts
            .get("rows_by_origin_resolution")
            .cloned()
            .unwrap_or(PValue::Null);
        println!(
            "template_provenance: wrote {MAP_JSON_REL} ({} bytes), {MAP_MD_REL} ({} bytes), {ROWS_JSON_REL} ({} bytes), {ROWS_MD_REL} ({} bytes); templates={} consulted={} pre_lock_unknown={} unknown_needs_review={} rows={} rows_matched={} rows_classified={} rows_unresolved={}",
            map_json.as_bytes().len(),
            map_md.as_bytes().len(),
            rows_json.as_bytes().len(),
            rows_md.as_bytes().len(),
            counts.get_i64("templates_total").unwrap_or(0),
            counts.get_i64("consulted_proof_derived").unwrap_or(0),
            counts.get_i64("pre_lock_unknown").unwrap_or(0),
            counts.get_i64("unknown_needs_review").unwrap_or(0),
            rcounts.get_i64("accepted_rows").unwrap_or(0),
            rcounts.get_i64("rows_with_template_match").unwrap_or(0),
            resolution.get_i64("classified-from-construction-receipt").unwrap_or(0),
            resolution.get_i64("unresolved").unwrap_or(0)
        );
        return 0;
    }
    if check {
        let mut ok = true;
        for (rel, expected) in [
            (MAP_JSON_REL, &map_json),
            (MAP_MD_REL, &map_md),
            (ROWS_JSON_REL, &rows_json),
            (ROWS_MD_REL, &rows_md),
        ] {
            let path = root.join(rel);
            if !path.is_file() {
                eprintln!("template_provenance: missing report {rel}");
                ok = false;
                continue;
            }
            let actual = fs::read_to_string(&path).unwrap_or_default();
            if &actual != expected {
                eprintln!("template_provenance: stale report {rel}");
                ok = false;
            }
        }
        if check_tags(&root, &map_doc) != 0 {
            ok = false;
        }
        if check_schema(&root) != 0 {
            ok = false;
        }
        if check_construction_records(&root, &map_doc, &rows_doc, &map_sha) != 0 {
            ok = false;
        }
        for problem in census_freshness_problems(&root) {
            eprintln!("template_provenance: CENSUS ERROR {problem}");
            ok = false;
        }
        if !ok {
            return 1;
        }
        let counts = map_doc.get("counts").cloned().unwrap_or(PValue::Null);
        let rcounts = rows_doc.get("counts").cloned().unwrap_or(PValue::Null);
        let resolution = rcounts
            .get("rows_by_origin_resolution")
            .cloned()
            .unwrap_or(PValue::Null);
        println!(
            "template_provenance: OK templates={} consulted={} pre_lock_unknown={} unknown_needs_review={} rows={} rows_matched={} rows_classified={} rows_unresolved={} tags=ok schema=ok records=ok census=ok",
            counts.get_i64("templates_total").unwrap_or(0),
            counts.get_i64("consulted_proof_derived").unwrap_or(0),
            counts.get_i64("pre_lock_unknown").unwrap_or(0),
            counts.get_i64("unknown_needs_review").unwrap_or(0),
            rcounts.get_i64("accepted_rows").unwrap_or(0),
            rcounts.get_i64("rows_with_template_match").unwrap_or(0),
            resolution.get_i64("classified-from-construction-receipt").unwrap_or(0),
            resolution.get_i64("unresolved").unwrap_or(0)
        );
        return 0;
    }
    eprintln!("template_provenance: error: use --write, --check or --apply-tags");
    2
}
