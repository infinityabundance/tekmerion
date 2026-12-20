//! Native Rust port of `dev/todo_tracker/parser.py` (T11.131.7e).
//!
//! Census and reconciliation parser for TODO.md (development-only). Reads the
//! document sequentially and records checkbox items, numbered requirements
//! (including nested lists), and actionable prose with an explicit cue.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::sha256;

pub type Row = BTreeMap<String, crate::tools::py_json::J>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub slug: String,
    pub heading: String,
    pub path: String,
    pub level: usize,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub original_id: Option<String>,
    pub kind: String,
    pub section_slug: String,
    pub section_path: String,
    pub heading: String,
    pub document_order: i64,
    pub line_start: usize,
    pub line_end: usize,
    pub indent: usize,
    pub checkbox: Option<String>,
    pub text: String,
    pub title: String,
    pub acceptance: String,
    pub requirement_digest: String,
    pub dependencies: Vec<String>,
    pub parent_id: Option<String>,
    pub duplicate_of: Option<String>,
    pub uncertain: bool,
    pub removed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProseBlock {
    pub id: String,
    pub section_slug: String,
    pub section_path: String,
    pub heading: String,
    pub line_start: usize,
    pub line_end: usize,
    pub text: String,
    pub digest: String,
    pub cue: bool,
    pub captured: bool,
}

#[derive(Debug, Clone)]
pub struct Census {
    pub todo_path: String,
    pub todo_digest: String,
    pub line_count: usize,
    pub sections: Vec<Section>,
    pub items: Vec<Item>,
    pub checkbox_markers: usize,
    pub prose_blocks_total: usize,
    pub prose_captured: usize,
    pub prose_unaccounted: usize,
    pub duplicates: Vec<Duplicate>,
    pub prose_blocks: Vec<ProseBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duplicate {
    pub id: String,
    pub duplicate_of: String,
    pub kind: String,
    pub original_id: Option<String>,
    pub line: usize,
}

impl Census {
    pub fn counts(&self) -> BTreeMap<String, crate::tools::py_json::J> {
        use crate::tools::py_json::J;
        let mut by_kind: BTreeMap<String, i64> = BTreeMap::new();
        let mut by_checkbox: BTreeMap<String, i64> = BTreeMap::new();
        for item in &self.items {
            *by_kind.entry(item.kind.clone()).or_insert(0) += 1;
            if item.kind == "checkbox" {
                let key = item.checkbox.clone().unwrap_or_else(|| "?".into());
                *by_checkbox.entry(key).or_insert(0) += 1;
            }
        }
        let mut out: BTreeMap<String, J> = BTreeMap::new();
        out.insert("total".into(), J::int(self.items.len() as i64));
        out.insert(
            "by_kind".into(),
            J::Obj(
                by_kind
                    .iter()
                    .map(|(k, v)| (k.clone(), J::int(*v)))
                    .collect(),
            ),
        );
        out.insert(
            "by_checkbox".into(),
            J::Obj(
                by_checkbox
                    .iter()
                    .map(|(k, v)| (k.clone(), J::int(*v)))
                    .collect(),
            ),
        );
        out.insert(
            "checkbox_markers".into(),
            J::int(self.checkbox_markers as i64),
        );
        out.insert(
            "checkbox_items".into(),
            J::int(*by_kind.get("checkbox").unwrap_or(&0)),
        );
        out.insert(
            "numbered_items".into(),
            J::int(*by_kind.get("numbered").unwrap_or(&0)),
        );
        out.insert(
            "prose_items".into(),
            J::int(*by_kind.get("prose").unwrap_or(&0)),
        );
        out.insert(
            "prose_blocks_total".into(),
            J::int(self.prose_blocks_total as i64),
        );
        out.insert("prose_captured".into(), J::int(self.prose_captured as i64));
        out.insert(
            "prose_unaccounted".into(),
            J::int(self.prose_unaccounted as i64),
        );
        out.insert("duplicates".into(), J::int(self.duplicates.len() as i64));
        out.insert("sections".into(), J::int(self.sections.len() as i64));
        out
    }
}

pub fn normalize(text: &str) -> String {
    crate::tools::gov_util::collapse_whitespace(text)
}

pub fn digest12(text: &str) -> String {
    sha256::hex(text.as_bytes()).chars().take(12).collect()
}

pub fn sha256_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

pub fn slugify(text: &str, limit: usize) -> String {
    let lower: String = text.to_lowercase().replace('`', "");
    let mut out = String::new();
    let mut last_dash = false;
    for ch in lower.chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let mut limited: String = trimmed.chars().take(limit).collect();
    limited = limited.trim_matches('-').to_string();
    if limited.is_empty() {
        "untitled".into()
    } else {
        limited
    }
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub fn is_identifier(token: &str) -> bool {
    let token = token.trim_end_matches(['.', '-', '_']);
    if token.is_empty() {
        return false;
    }
    let chars: Vec<char> = token.chars().collect();
    if chars.len() == 3
        && chars[0].is_ascii_uppercase()
        && chars[1] == '-'
        && chars[2].is_ascii_uppercase()
    {
        return true;
    }
    if token.starts_with('T') {
        let rest = &token[1..];
        let mut parts = rest.split('.');
        if let Some(first) = parts.next() {
            if !first.is_empty() && first.chars().all(|c| c.is_ascii_digit()) {
                let mut count = 0usize;
                let mut ok = true;
                for part in parts {
                    if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
                        ok = false;
                        break;
                    }
                    count += 1;
                }
                if ok && count >= 1 {
                    return true;
                }
            }
        }
    }
    if chars.len() >= 2
        && chars[0].is_ascii_alphabetic()
        && chars
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        && chars.iter().any(|c| c.is_ascii_digit())
    {
        return true;
    }
    false
}

fn leading_ws(line: &str) -> (&str, &str) {
    let idx = line
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    (&line[..idx], &line[idx..])
}

fn parse_checkbox(line: &str) -> Option<(usize, char, String)> {
    let (ws, rest) = leading_ws(line);
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' {
        return None;
    }
    let rest = chars.as_str();
    let rest = rest.strip_prefix(' ')?;
    let rest = rest.strip_prefix('[')?;
    let state = rest.chars().next()?;
    if !matches!(state, ' ' | 'x' | 'X' | '~' | '!') {
        return None;
    }
    let rest = &rest[state.len_utf8()..];
    let rest = rest.strip_prefix(']')?;
    let ws_count = rest
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    if ws_count == 0 {
        return None;
    }
    Some((ws.chars().count(), state, rest[ws_count..].to_string()))
}

fn parse_numbered(line: &str) -> Option<(usize, String, String)> {
    let (ws, rest) = leading_ws(line);
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || digits.len() > 3 {
        return None;
    }
    let rest = &rest[digits.len()..];
    let mut chars = rest.chars();
    let sep = chars.next()?;
    if sep != '.' && sep != ')' {
        return None;
    }
    let rest = chars.as_str();
    let ws_count = rest
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    if ws_count == 0 {
        return None;
    }
    Some((ws.chars().count(), digits, rest[ws_count..].to_string()))
}

pub fn parse_heading(line: &str) -> Option<(usize, String)> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if hashes == 0 {
        return None;
    }
    let take = hashes.min(6);
    let rest = &line[take..];
    let rest = rest.trim_matches(|c: char| c.is_whitespace());
    Some((take, rest.to_string()))
}

fn is_fence(line: &str) -> bool {
    let (_, rest) = leading_ws(line);
    rest.starts_with("```") || rest.starts_with("~~~")
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.chars().count() < 3 {
        return false;
    }
    let first = trimmed.chars().next().unwrap();
    (first == '-' || first == '*' || first == '_') && trimmed.chars().all(|c| c == first)
}

fn is_table(line: &str) -> bool {
    leading_ws(line).1.starts_with('|')
}

fn is_quote(line: &str) -> bool {
    leading_ws(line).1.starts_with('>')
}

fn parse_bullet(line: &str) -> Option<(usize, String)> {
    let (ws, rest) = leading_ws(line);
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' {
        return None;
    }
    let rest = chars.as_str();
    let ws_count = rest
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    if ws_count == 0 {
        return None;
    }
    Some((ws.chars().count(), rest[ws_count..].to_string()))
}

fn after_bullet_bracket_prefix(first_line: &str) -> Option<&str> {
    let mut rest = first_line;
    // ^\s*
    let idx = rest
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    rest = &rest[idx..];
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' {
        return None;
    }
    rest = chars.as_str();
    rest = rest.strip_prefix(' ')?;
    rest = rest.strip_prefix('[')?;
    let close = rest.find(']')?;
    rest = &rest[close + 1..];
    let ws_count = rest
        .chars()
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    if ws_count == 0 {
        return None;
    }
    Some(&rest[ws_count..])
}

pub fn extract_identifier(first_line: &str) -> Option<String> {
    let rest = after_bullet_bracket_prefix(first_line)?;
    // BOLD_ID_RE
    if let Some(after_stars) = rest.strip_prefix("**") {
        let token: String = after_stars
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
            .collect();
        if !token.is_empty() && token.chars().next().unwrap().is_ascii_alphabetic() {
            let _ = &token;
            // Note: Python regex requires [A-Za-z] first then [A-Za-z0-9._-]*
            let cleaned = token.trim_end_matches(['.', '-', '_']);
            if is_identifier(cleaned) {
                return Some(cleaned.to_string());
            }
        }
    }
    // PLAIN_ID_RE
    let rest = rest.strip_prefix("**").unwrap_or(rest);
    let chars: Vec<char> = rest.chars().collect();
    if chars.is_empty() || !chars[0].is_ascii_alphabetic() {
        return None;
    }
    let mut id_len = 0usize;
    while id_len < chars.len()
        && (chars[id_len].is_ascii_alphanumeric()
            || chars[id_len] == '.'
            || chars[id_len] == '_'
            || chars[id_len] == '-')
    {
        id_len += 1;
    }
    for end in (1..=id_len).rev() {
        let candidate: String = chars[..end].iter().collect();
        if !candidate.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }
        let lookahead = chars.get(end).copied();
        let ok = match lookahead {
            None => true,
            Some(c) => c.is_whitespace() || matches!(c, '.' | ':' | '\u{2014}' | '\u{2013}' | '*'),
        };
        if ok {
            let cleaned = candidate.trim_end_matches(['.', '-', '_']);
            if is_identifier(cleaned) {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

/// True iff the acceptance regex matches anywhere in `text`.
pub fn has_acceptance(text: &str) -> bool {
    let lower: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
    let target: Vec<char> = "acceptance:".chars().collect();
    if target.len() > lower.len() {
        return false;
    }
    for start in 0..=lower.len() - target.len() {
        if lower[start..start + target.len()] == target[..] {
            return true;
        }
    }
    false
}

pub fn extract_acceptance(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let target: Vec<char> = "acceptance:".chars().collect();
    let mut match_end: Option<usize> = None;
    'outer: for start in 0..n {
        // optional 1-2 '*' before
        let mut star_counts = Vec::new();
        let mut limit = 0usize;
        while limit < 2 && start + limit < n && chars[start + limit] == '*' {
            limit += 1;
        }
        for c in (0..=limit).rev() {
            star_counts.push(c);
        }
        for pre in star_counts {
            let mut idx = start + pre;
            if idx + target.len() > n {
                continue;
            }
            let substring: String = chars[idx..idx + target.len()].iter().collect();
            if substring.to_lowercase() != "acceptance:" {
                continue;
            }
            idx += target.len();
            let mut post = 0usize;
            while post < 2 && idx + post < n && chars[idx + post] == '*' {
                post += 1;
            }
            match_end = Some(idx + post);
            break 'outer;
        }
    }
    let Some(end) = match_end else {
        return String::new();
    };
    let rest: String = chars[end..].iter().collect();
    let stop = acceptance_stop(&rest);
    let slice = match stop {
        Some(pos) => rest.chars().take(pos).collect(),
        None => rest,
    };
    normalize(&slice)
}

fn acceptance_stop(text: &str) -> Option<usize> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    while i < n {
        if chars[i] != '\n' {
            i += 1;
            continue;
        }
        let newline_pos = i;
        let mut j = i + 1;
        while j < n && chars[j].is_whitespace() {
            j += 1;
        }
        if j + 2 >= n || chars[j] != '*' || chars[j + 1] != '*' {
            i += 1;
            continue;
        }
        j += 2;
        if j >= n || !chars[j].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        j += 1;
        let max_end = (j + 50).min(n);
        let mut found = false;
        for k in j..=max_end {
            if k >= n {
                break;
            }
            if chars[k] == '*' || chars[k] == '\n' {
                break;
            }
            if chars[k] == ':' {
                if k + 2 < n && chars[k + 1] == '*' && chars[k + 2] == '*' {
                    found = true;
                }
                break;
            }
        }
        if found {
            return Some(newline_pos);
        }
        i += 1;
    }
    None
}

pub fn extract_blocker(text: &str) -> String {
    let normalized = normalize(text);
    // In the original text, look for BLOCKED line.
    if let Some(pos) = text.find("BLOCKED") {
        let start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
        if pos >= start {
            let end = text[pos..].find('\n').map(|i| pos + i);
            let line = &text[start..end.unwrap_or(text.len())];
            let result = normalize(line);
            return result.chars().take(400).collect();
        }
    }
    // sentence split: (?<=[.!?])\s+
    let chars: Vec<char> = normalized.chars().collect();
    let mut sentences: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        current.push(ch);
        i += 1;
        if ch == '.' || ch == '!' || ch == '?' {
            let mut j = i;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j > i {
                sentences.push(current.clone());
                current.clear();
                i = j;
            }
        }
    }
    if !current.is_empty() {
        sentences.push(current);
    }
    for sentence in sentences {
        if contains_word_ci(&sentence, "blocked") {
            return sentence.chars().take(400).collect();
        }
    }
    String::new()
}

fn contains_word_ci(text: &str, word: &str) -> bool {
    let lower = text.to_lowercase();
    let needle = word.to_lowercase();
    let bytes = lower.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = lower[start..].find(&needle) {
        let abs = start + pos;
        let before_ok = abs == 0 || !is_word(bytes[abs - 1] as char);
        let after = abs + needle.len();
        let after_ok = after == lower.len() || !is_word(bytes[after] as char);
        if before_ok && after_ok {
            return true;
        }
        start = abs + needle.len();
        if start >= lower.len() {
            break;
        }
    }
    false
}

pub fn has_cue(text: &str) -> bool {
    let mut token = String::new();
    let mut tokens: Vec<String> = Vec::new();
    for ch in text.chars() {
        if is_word(ch) {
            token.push(ch);
        } else if !token.is_empty() {
            tokens.push(token.clone());
            token.clear();
        }
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    for token in tokens {
        let lower = token.to_lowercase();
        if matches!(
            lower.as_str(),
            "must"
                | "should"
                | "add"
                | "adds"
                | "added"
                | "adding"
                | "implement"
                | "implements"
                | "implemented"
                | "implementing"
                | "implementation"
                | "build"
                | "builds"
                | "building"
                | "built"
                | "next"
        ) {
            return true;
        }
    }
    false
}

pub fn requirement_digest(text: &str, acceptance: &str) -> String {
    sha256_text(&format!("{}\n\n{}", normalize(text), normalize(acceptance)))
}

fn is_content_heading(text: &str) -> bool {
    let stripped = text.trim();
    !stripped.is_empty()
        && !stripped
            .chars()
            .all(|c| matches!(c, '=' | '-' | '*' | '#' | '_') || c.is_whitespace())
}

fn is_rule_line(line: &str) -> bool {
    is_rule(line)
}

fn trim_block(lines: &mut Vec<(usize, String)>) {
    while let Some((_, last)) = lines.last() {
        if last.trim().is_empty() || is_rule_line(last) {
            lines.pop();
        } else {
            break;
        }
    }
    while let Some((_, first)) = lines.first() {
        if first.trim().is_empty() {
            lines.remove(0);
        } else {
            break;
        }
    }
}

fn block_text(lines: &[(usize, String)]) -> String {
    let joined = lines
        .iter()
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    joined.trim_matches('\n').to_string()
}

fn marker_title(line: &str) -> String {
    if let Some((_, _, rest)) = parse_checkbox(line) {
        return normalize(&rest);
    }
    if let Some((_, _, rest)) = parse_numbered(line) {
        return normalize(&rest);
    }
    if let Some((_, rest)) = parse_bullet(line) {
        return normalize(&rest);
    }
    normalize(line)
}

struct SectionTracker {
    stack: Vec<Section>,
    sections: Vec<Section>,
    seen: BTreeMap<String, usize>,
}

impl SectionTracker {
    fn new() -> Self {
        SectionTracker {
            stack: Vec::new(),
            sections: Vec::new(),
            seen: BTreeMap::new(),
        }
    }

    fn push(&mut self, level: usize, heading: String, line: usize) -> Section {
        while let Some(last) = self.stack.last() {
            if last.level >= level {
                self.stack.pop();
            } else {
                break;
            }
        }
        let base = slugify(&heading, 60);
        let count = self.seen.get(&base).copied().unwrap_or(0) + 1;
        self.seen.insert(base.clone(), count);
        let slug = if count == 1 {
            base
        } else {
            format!("{base}-{count}")
        };
        let mut path_parts: Vec<String> = self
            .stack
            .iter()
            .map(|s| {
                if s.heading.is_empty() {
                    "untitled".into()
                } else {
                    s.heading.clone()
                }
            })
            .collect();
        path_parts.push(if heading.is_empty() {
            "untitled".into()
        } else {
            heading.clone()
        });
        let path = path_parts.join(" > ");
        let section = Section {
            slug,
            heading,
            path,
            level,
            line,
        };
        self.stack.push(section.clone());
        self.sections.push(section.clone());
        section
    }

    fn current(&self) -> (String, String, String) {
        match self.stack.last() {
            Some(section) => (
                section.slug.clone(),
                section.path.clone(),
                section.heading.clone(),
            ),
            None => ("preamble".into(), "preamble".into(), "preamble".into()),
        }
    }
}

#[derive(Clone)]
struct Raw {
    kind: String,
    lines: Vec<(usize, String)>,
    section_slug: String,
    section_path: String,
    heading: String,
    line_start: usize,
    line_end: usize,
    indent: usize,
    checkbox: Option<String>,
    parent: Option<usize>, // index into raw_blocks
    parent_id: Option<String>,
    base_uid: String,
    uid: String,
    original_id: Option<String>,
}

fn extract_nested(block: &Raw, parent_index: usize) -> Vec<Raw> {
    let mut nested = Vec::new();
    let lines = &block.lines;
    let mut in_fence = false;
    let mut index = 0usize;
    while index < lines.len() {
        let line = &lines[index].1;
        if is_fence(line) {
            in_fence = !in_fence;
            index += 1;
            continue;
        }
        if in_fence {
            index += 1;
            continue;
        }
        let Some((indent, _, _)) = parse_numbered(line) else {
            index += 1;
            continue;
        };
        if indent < 2 {
            index += 1;
            continue;
        }
        // group1 is whitespace; Python len counts chars; parse_numbered returns count.
        let mut gathered = vec![lines[index].clone()];
        let mut end = index + 1;
        while end < lines.len() {
            let text = &lines[end].1;
            if !text.trim().is_empty() && !is_fence(text) {
                let sub = parse_numbered(text);
                let sub_indent = text.chars().take_while(|c| *c == ' ').count();
                if let Some((sub_ws, _, _)) = sub {
                    if sub_ws >= 2 && sub_indent <= indent {
                        break;
                    }
                } else if sub_indent <= indent {
                    break;
                }
            }
            gathered.push(lines[end].clone());
            end += 1;
        }
        trim_block(&mut gathered);
        if !gathered.is_empty() {
            let line_start = gathered[0].0;
            let line_end = gathered.last().unwrap().0;
            nested.push(Raw {
                kind: "numbered".into(),
                lines: gathered,
                section_slug: block.section_slug.clone(),
                section_path: block.section_path.clone(),
                heading: block.heading.clone(),
                line_start,
                line_end,
                indent,
                checkbox: None,
                parent: Some(parent_index),
                parent_id: None,
                base_uid: String::new(),
                uid: String::new(),
                original_id: None,
            });
        }
        index = end;
    }
    nested
}

pub fn parse_todo(path: &Path) -> Result<Census, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    parse_todo_text(&text, &path.to_string_lossy())
}

pub fn parse_todo_text(text: &str, path_label: &str) -> Result<Census, String> {
    let lines: Vec<String> = crate::tools::gov_util::splitlines_py(text)
        .into_iter()
        .map(str::to_string)
        .collect();
    let mut tracker = SectionTracker::new();
    let mut raw_blocks: Vec<Raw> = Vec::new();
    let mut raw_prose: Vec<Raw> = Vec::new();
    let mut in_fence = false;
    let mut current: Option<Raw> = None;
    let mut prose: Vec<(usize, String)> = Vec::new();

    let flush_prose =
        |prose: &mut Vec<(usize, String)>, tracker: &SectionTracker, raw_prose: &mut Vec<Raw>| {
            trim_block(prose);
            if !prose.is_empty() {
                let (slug, spath, heading) = tracker.current();
                let line_start = prose[0].0;
                let line_end = prose.last().unwrap().0;
                raw_prose.push(Raw {
                    kind: "prose".into(),
                    lines: prose.clone(),
                    section_slug: slug,
                    section_path: spath,
                    heading,
                    line_start,
                    line_end,
                    indent: 0,
                    checkbox: None,
                    parent: None,
                    parent_id: None,
                    base_uid: String::new(),
                    uid: String::new(),
                    original_id: None,
                });
            }
            prose.clear();
        };
    let flush_block = |current: &mut Option<Raw>, raw_blocks: &mut Vec<Raw>| {
        if let Some(mut block) = current.take() {
            trim_block(&mut block.lines);
            if !block.lines.is_empty() {
                block.line_end = block.lines.last().unwrap().0;
                raw_blocks.push(block);
            }
        }
    };

    for (idx, line) in lines.iter().enumerate() {
        let idx = idx + 1;
        if is_fence(line) {
            if let Some(block) = current.as_mut() {
                block.lines.push((idx, line.clone()));
            } else {
                flush_prose(&mut prose, &tracker, &mut raw_prose);
            }
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            if let Some(block) = current.as_mut() {
                block.lines.push((idx, line.clone()));
            }
            continue;
        }
        if let Some((level, heading)) = parse_heading(line) {
            if is_content_heading(&heading) {
                flush_block(&mut current, &mut raw_blocks);
                flush_prose(&mut prose, &tracker, &mut raw_prose);
                tracker.push(level, normalize(&heading), idx);
                continue;
            }
        }
        if let Some((indent, state, _)) = parse_checkbox(line) {
            flush_block(&mut current, &mut raw_blocks);
            flush_prose(&mut prose, &tracker, &mut raw_prose);
            let (slug, spath, head) = tracker.current();
            let state = if state == 'X' {
                "x".to_string()
            } else {
                state.to_string()
            };
            current = Some(Raw {
                kind: "checkbox".into(),
                lines: vec![(idx, line.clone())],
                section_slug: slug,
                section_path: spath,
                heading: head,
                line_start: idx,
                line_end: idx,
                indent,
                checkbox: Some(state),
                parent: None,
                parent_id: None,
                base_uid: String::new(),
                uid: String::new(),
                original_id: None,
            });
            continue;
        }
        if let Some((indent, _, _)) = parse_numbered(line) {
            if current.is_none() || indent <= current.as_ref().unwrap().indent {
                flush_block(&mut current, &mut raw_blocks);
                flush_prose(&mut prose, &tracker, &mut raw_prose);
                let (slug, spath, head) = tracker.current();
                current = Some(Raw {
                    kind: "numbered".into(),
                    lines: vec![(idx, line.clone())],
                    section_slug: slug,
                    section_path: spath,
                    heading: head,
                    line_start: idx,
                    line_end: idx,
                    indent,
                    checkbox: None,
                    parent: None,
                    parent_id: None,
                    base_uid: String::new(),
                    uid: String::new(),
                    original_id: None,
                });
            } else if let Some(block) = current.as_mut() {
                block.lines.push((idx, line.clone()));
            }
            continue;
        }
        if let Some(block) = current.as_mut() {
            block.lines.push((idx, line.clone()));
            continue;
        }
        if line.trim().is_empty() {
            flush_prose(&mut prose, &tracker, &mut raw_prose);
            continue;
        }
        if is_table(line) || is_rule(line) || is_quote(line) {
            flush_prose(&mut prose, &tracker, &mut raw_prose);
            continue;
        }
        if parse_bullet(line).is_some() {
            flush_prose(&mut prose, &tracker, &mut raw_prose);
            prose.push((idx, line.clone()));
            continue;
        }
        prose.push((idx, line.clone()));
    }
    flush_block(&mut current, &mut raw_blocks);
    flush_prose(&mut prose, &tracker, &mut raw_prose);

    let mut nested_blocks: Vec<Raw> = Vec::new();
    for (block_index, block) in raw_blocks.iter().enumerate() {
        nested_blocks.extend(extract_nested(block, block_index));
    }
    let mut numbered_blocks: Vec<Raw> = raw_blocks
        .iter()
        .filter(|b| b.kind == "numbered")
        .cloned()
        .collect();
    numbered_blocks.extend(nested_blocks);
    let mut checkbox_blocks: Vec<Raw> = raw_blocks
        .iter()
        .filter(|b| b.kind == "checkbox")
        .cloned()
        .collect();
    numbered_blocks.sort_by_key(|b| (b.line_start, b.line_end));
    let mut counters: BTreeMap<String, usize> = BTreeMap::new();
    for block in &mut numbered_blocks {
        let count = counters.get(&block.section_slug).copied().unwrap_or(0) + 1;
        counters.insert(block.section_slug.clone(), count);
        block.base_uid = format!("sec:{}:{}", block.section_slug, count);
        block.uid = block.base_uid.clone();
    }
    for block in &mut checkbox_blocks {
        let body = block_text(&block.lines);
        let acceptance = extract_acceptance(&body);
        let original = extract_identifier(&block.lines[0].1);
        block.original_id = original.clone();
        block.base_uid = original.unwrap_or_else(|| {
            format!(
                "cb:{}:{}",
                block.section_slug,
                digest12(&format!("{}|{}", normalize(&body), acceptance))
            )
        });
        block.uid = block.base_uid.clone();
    }
    let prose_blocks_total = raw_prose.len();
    let mut prose_seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut prose_bodies: Vec<String> = Vec::with_capacity(raw_prose.len());
    let mut prose_ids: Vec<String> = Vec::with_capacity(raw_prose.len());
    for block in &mut raw_prose {
        let body = block_text(&block.lines);
        prose_bodies.push(body.clone());
        let base = format!(
            "prose:{}:{}",
            block.section_slug,
            digest12(&normalize(&body))
        );
        let count = prose_seen.get(&base).copied().unwrap_or(0) + 1;
        prose_seen.insert(base.clone(), count);
        block.uid = if count == 1 {
            base
        } else {
            format!("{base}#{count}")
        };
        prose_ids.push(block.uid.clone());
    }
    let mut prose_captured_idx: BTreeSet<usize> = BTreeSet::new();
    for (idx, block) in raw_prose.iter_mut().enumerate() {
        if has_cue(&prose_bodies[idx]) {
            block.base_uid = block.uid.clone();
            prose_captured_idx.insert(idx);
        }
    }
    // Build combined all_raw list with stable identity: kind + source index.
    #[derive(Clone)]
    enum Source {
        Checkbox(usize),
        Numbered(usize),
        Prose(usize),
    }
    // We need parent uid lookup for nested numbered blocks. Map nested blocks
    // back to their parent raw block index in `raw_blocks`.
    let mut all_raw: Vec<(Raw, Source)> = Vec::new();
    for (i, b) in checkbox_blocks.iter().enumerate() {
        all_raw.push((b.clone(), Source::Checkbox(i)));
    }
    for (i, b) in numbered_blocks.iter().enumerate() {
        all_raw.push((b.clone(), Source::Numbered(i)));
    }
    for idx in &prose_captured_idx {
        all_raw.push((raw_prose[*idx].clone(), Source::Prose(*idx)));
    }
    // Determine parent uids: parent indexes point into raw_blocks. Build a map
    // from the raw block (by matching its uid later) to computed uid.
    // For checkbox parents, checkbox_blocks carry uid; for numbered parents,
    // find matching block in numbered_blocks by line_start/line_end/kind.
    let parent_uid_for = |parent_idx: usize,
                          raw_blocks: &[Raw],
                          checkbox_blocks: &[Raw],
                          numbered_blocks: &[Raw]|
     -> Option<String> {
        let parent = &raw_blocks[parent_idx];
        if parent.kind == "checkbox" {
            checkbox_blocks
                .iter()
                .find(|b| {
                    b.line_start == parent.line_start
                        && b.line_end == parent.line_end
                        && b.kind == "checkbox"
                })
                .map(|b| b.uid.clone())
        } else if parent.kind == "numbered" {
            numbered_blocks
                .iter()
                .find(|b| {
                    b.line_start == parent.line_start
                        && b.line_end == parent.line_end
                        && b.kind == "numbered"
                        && b.parent.is_none()
                })
                .or_else(|| {
                    numbered_blocks.iter().find(|b| {
                        b.line_start == parent.line_start
                            && b.line_end == parent.line_end
                            && b.kind == "numbered"
                    })
                })
                .map(|b| b.uid.clone())
        } else {
            None
        }
    };
    // Sort all_raw by (line_start, kind != checkbox, kind != numbered, line_end)
    all_raw.sort_by(|a, b| {
        let key = |raw: &Raw| {
            (
                raw.line_start,
                raw.kind != "checkbox",
                raw.kind != "numbered",
                raw.line_end,
            )
        };
        key(&a.0).cmp(&key(&b.0))
    });
    let mut used: BTreeMap<String, String> = BTreeMap::new();
    let mut duplicate_counter: BTreeMap<String, usize> = BTreeMap::new();
    let mut duplicates: Vec<Duplicate> = Vec::new();
    for (raw, _) in all_raw.iter_mut() {
        let base = raw.uid.clone();
        if !used.contains_key(&base) {
            used.insert(base.clone(), base);
            continue;
        }
        let counter = duplicate_counter.get(&base).copied().unwrap_or(1) + 1;
        duplicate_counter.insert(base.clone(), counter);
        raw.uid = format!("{base}#{counter}");
        if raw.original_id.is_none() && raw.kind == "checkbox" {
            raw.original_id = Some(base.clone());
        }
        duplicates.push(Duplicate {
            id: raw.uid.clone(),
            duplicate_of: base,
            kind: raw.kind.clone(),
            original_id: raw.original_id.clone(),
            line: raw.line_start,
        });
    }
    let duplicate_map: BTreeMap<String, String> = duplicates
        .iter()
        .map(|d| (d.id.clone(), d.duplicate_of.clone()))
        .collect();
    // Fill parent ids
    for (raw, _) in all_raw.iter_mut() {
        raw.parent_id = raw
            .parent
            .and_then(|p| parent_uid_for(p, &raw_blocks, &checkbox_blocks, &numbered_blocks));
    }
    let dep_re = |body: &str| -> Vec<String> {
        // \bT\d+(?:\.\d+){1,4}\b
        let chars: Vec<char> = body.chars().collect();
        let mut out: BTreeSet<String> = BTreeSet::new();
        let mut i = 0usize;
        while i < chars.len() {
            let boundary_before = i == 0 || !is_word(chars[i - 1]);
            if boundary_before && chars[i] == 'T' {
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j > i + 1 {
                    let mut groups = 0usize;
                    let mut end = j;
                    while groups < 4
                        && end < chars.len()
                        && chars[end] == '.'
                        && end + 1 < chars.len()
                        && chars[end + 1].is_ascii_digit()
                    {
                        let mut k = end + 1;
                        while k < chars.len() && chars[k].is_ascii_digit() {
                            k += 1;
                        }
                        end = k;
                        groups += 1;
                    }
                    if groups >= 1 {
                        let boundary_after = end == chars.len() || !is_word(chars[end]);
                        if boundary_after {
                            out.insert(chars[i..end].iter().collect());
                            i = end;
                            continue;
                        }
                    }
                }
            }
            i += 1;
        }
        out.into_iter().collect()
    };
    let mut items: Vec<Item> = Vec::new();
    for (order, (raw, _)) in all_raw.iter().enumerate() {
        let body = block_text(&raw.lines);
        let acceptance = if raw.kind == "checkbox" || raw.kind == "numbered" {
            extract_acceptance(&body)
        } else {
            String::new()
        };
        let title = if raw.kind != "prose" {
            marker_title(&raw.lines[0].1)
        } else {
            normalize(&raw.lines[0].1)
        };
        items.push(Item {
            id: raw.uid.clone(),
            original_id: if raw.kind == "checkbox" {
                raw.original_id.clone()
            } else {
                None
            },
            kind: raw.kind.clone(),
            section_slug: raw.section_slug.clone(),
            section_path: raw.section_path.clone(),
            heading: raw.heading.clone(),
            document_order: order as i64,
            line_start: raw.line_start,
            line_end: raw.line_end,
            indent: raw.indent,
            checkbox: raw.checkbox.clone(),
            title,
            acceptance: acceptance.clone(),
            requirement_digest: requirement_digest(&body, &acceptance),
            dependencies: dep_re(&body),
            parent_id: raw.parent_id.clone(),
            duplicate_of: duplicate_map.get(&raw.uid).cloned(),
            uncertain: raw.kind == "prose",
            removed: false,
            text: body,
        });
    }
    let prose_blocks: Vec<ProseBlock> = raw_prose
        .iter()
        .enumerate()
        .map(|(idx, block)| {
            let body = prose_bodies[idx].clone();
            let cue = has_cue(&body);
            ProseBlock {
                id: prose_ids[idx].clone(),
                section_slug: block.section_slug.clone(),
                section_path: block.section_path.clone(),
                heading: block.heading.clone(),
                line_start: block.line_start,
                line_end: block.line_end,
                digest: digest12(&body),
                cue,
                captured: prose_captured_idx.contains(&idx),
                text: body,
            }
        })
        .collect();
    let checkbox_markers = lines
        .iter()
        .filter(|line| parse_checkbox(line).is_some())
        .count();
    Ok(Census {
        todo_path: path_label.to_string(),
        todo_digest: sha256_text(text),
        line_count: lines.len(),
        sections: tracker.sections,
        items,
        checkbox_markers,
        prose_blocks_total,
        prose_captured: prose_captured_idx.len(),
        prose_unaccounted: prose_blocks_total - prose_captured_idx.len(),
        duplicates,
        prose_blocks,
    })
}
