//! `receipt_lint` — fail on hand-typed repository-state claims and receipt
//! quality errors (T11.131.5 port of `tools/receipt_lint.py`).
//! **Not on the verdict path.**
//!
//! T11.134.5 adds the native-only `uncommitted-claim` rule: a git-tracked
//! receipt may not assert that its changes remain uncommitted unless the whole
//! receipt carries an appended correction marker or the line is fenced,
//! quoted, negated, or clearly historical. If the tracked-path set is
//! unavailable (for example the target is outside a git work tree), the rule
//! does not fire because commitment of the receipt cannot be established.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util::{self, splitlines_py};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

const COUNT_WORDS: &[(&str, i64)] = &[
    ("zero", 0),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("hundred", 100),
];

const ACRONYM_ALLOWLIST: &[(&str, &str)] = &[
    (
        "m-n-c-r-triage.md",
        "e688f5efabb0306d687f8a0d6a5920e74466a4ca92ac082491b5f012bded2e96",
    ),
    (
        "xcii102-admissibility.md",
        "f915413b36d3cc543eb19c1455d98ea846276fad4759483e3a396975a11f519c",
    ),
    (
        "xcii105-live-adjudication.md",
        "2961af600d81350291e0ec10bfeb6b701be431c157abca7555c0331402ddd926",
    ),
    (
        "xcii116-exact-poly.md",
        "c3892803d08019faf02d7132cacc8f10ffb2772cc2429566c85fe9d5ce207e83",
    ),
    (
        "xcii117-compose-body.md",
        "805891616db01b6364c8aaec8b306d06c0364b9e13788af9ff1d92cadd549f8c",
    ),
    (
        "xcii118-widening-product.md",
        "4310bfd1c025170bd26270cc2c8aa9f6c25ce3aa3d113bf05edc4e08b67e6377",
    ),
    (
        "xcii119-inner-sum.md",
        "3060342539b2c8a705d71d2a7e08ecbefb67078879b3fd5bb0c4732d77d49650",
    ),
    (
        "xcii188-literature-positioning.md",
        "7306ca6f06e9380e1744e21a88a5a3dce2a5c0059348ee438607501150ce5e18",
    ),
    (
        "xcii197-coarsening-session.md",
        "22d0b8a6bbdd8845bea7d414db3663590db60c31b274b375a2bb277e1f590c1d",
    ),
    (
        "xcii225-session.md",
        "252be73879fc2114a1f866dc1016bd579dd55c6510b056e2453d18fb3d9483bc",
    ),
    (
        "xcii257-pilot-smoke.md",
        "ae911f335823f05c910d39b2b1d9aaf200f01d9fca18838a29fd6d7534a226ed",
    ),
    (
        "xcii721-sealed-check-profiling.md",
        "1d0e35b110b4eff62c987ef683a0768dae040ff38930eb62d9e1f1a93064376b",
    ),
    (
        "xcii79-release-0.4.0.md",
        "c431b4a9774f1fc4caaf0f1cab7603993212bb3251c1f94ad6ca5ade5127e295",
    ),
];

fn lower_ascii(text: &str) -> String {
    text.to_ascii_lowercase()
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    lower_ascii(haystack).contains(&lower_ascii(needle))
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_ascii_hex_lower(ch: char) -> bool {
    ch.is_ascii_digit() || ('a'..='f').contains(&ch)
}

fn word_boundary_find_ci(haystack_lower: &str, needle_lower: &str) -> bool {
    let mut offset = 0usize;
    while let Some(found) = haystack_lower[offset..].find(needle_lower) {
        let start = offset + found;
        let end = start + needle_lower.len();
        let prev_ok = start == 0
            || !haystack_lower[..start]
                .chars()
                .next_back()
                .map(is_word_char)
                .unwrap_or(false);
        let next_ok = end >= haystack_lower.len()
            || !haystack_lower[end..]
                .chars()
                .next()
                .map(is_word_char)
                .unwrap_or(false);
        if prev_ok && next_ok {
            return true;
        }
        offset = start
            + haystack_lower[start..]
                .chars()
                .next()
                .map(|c| c.len_utf8())
                .unwrap_or(1);
    }
    false
}

fn canonical_state_match(plain: &str) -> bool {
    let mut offset = 0usize;
    while let Some(found) = plain[offset..].find("base=") {
        let start = offset + found + 5;
        let mut i = start;
        while i < plain.len() {
            let ch = plain[i..].chars().next().unwrap();
            if is_ascii_hex_lower(ch) {
                i += 1;
            } else {
                break;
            }
        }
        if i - start >= 6 {
            let mut ok = true;
            for prefix in ["branch=", "remote=", "worktree="] {
                // require whitespace then prefix
                let ws_start = i;
                while i < plain.len() {
                    let ch = plain[i..].chars().next().unwrap();
                    if ch.is_whitespace() {
                        i += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if i == ws_start || !plain[i..].starts_with(prefix) {
                    ok = false;
                    break;
                }
                i += prefix.len();
                if prefix == "worktree=" {
                    if plain[i..].starts_with("clean") {
                        return true;
                    }
                    if plain[i..].starts_with("dirty") {
                        return true;
                    }
                    ok = false;
                    break;
                }
                let val_start = i;
                while i < plain.len() {
                    let ch = plain[i..].chars().next().unwrap();
                    if ch.is_whitespace() {
                        break;
                    }
                    i += ch.len_utf8();
                }
                if i == val_start {
                    ok = false;
                    break;
                }
            }
            if ok {
                return true;
            }
        }
        offset += found + 1;
    }
    false
}

fn head_state_match(plain: &str) -> bool {
    let mut offset = 0usize;
    while let Some(found) = plain[offset..].find("head=") {
        let start = offset + found;
        let prev_ok = start == 0
            || !plain[..start]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if prev_ok {
            let mut i = start + 5;
            let hex_start = i;
            while i < plain.len() {
                let ch = plain[i..].chars().next().unwrap();
                if is_ascii_hex_lower(ch) {
                    i += 1;
                } else {
                    break;
                }
            }
            if i - hex_start >= 6 {
                return true;
            }
        }
        offset = start + 1;
    }
    false
}

fn worktree_state_match(plain: &str) -> bool {
    let mut offset = 0usize;
    while let Some(found) = plain[offset..].find("worktree=") {
        let after = &plain[offset + found + "worktree=".len()..];
        if after.starts_with("clean") || after.starts_with("dirty") {
            return true;
        }
        offset += found + 1;
    }
    false
}

fn untracked_match(plain: &str) -> bool {
    word_boundary_find_ci(&lower_ascii(plain), "untracked")
}

fn commit_sha_match(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if is_ascii_hex_lower(bytes[i] as char) {
            let start = i;
            while i < bytes.len() && is_ascii_hex_lower(bytes[i] as char) {
                i += 1;
            }
            let len = i - start;
            if (7..=40).contains(&len) {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

fn git_add_match(text: &str) -> bool {
    let lower = lower_ascii(text);
    let mut offset = 0usize;
    while let Some(found) = lower[offset..].find("git") {
        let start = offset + found;
        let prev_ok = start == 0
            || !lower[..start]
                .chars()
                .next_back()
                .map(is_word_char)
                .unwrap_or(false);
        if prev_ok {
            let mut i = start + 3;
            let ws_start = i;
            while i < lower.len() {
                let ch = lower[i..].chars().next().unwrap();
                if ch.is_whitespace() {
                    i += ch.len_utf8();
                } else {
                    break;
                }
            }
            if i > ws_start && lower[i..].starts_with("add") {
                let end = i + 3;
                let next_ok = end >= lower.len()
                    || !lower[end..]
                        .chars()
                        .next()
                        .map(is_word_char)
                        .unwrap_or(false);
                if next_ok {
                    return true;
                }
            }
        }
        offset = start + 1;
    }
    false
}

fn strip_inline_code(line: &str) -> String {
    let mut out = String::new();
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            if let Some(rel) = line[i + 1..].find('`') {
                out.push(' ');
                i = i + 1 + rel + 1;
                continue;
            }
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn historical_match(plain: &str) -> bool {
    let lower = lower_ascii(plain);
    for needle in [
        "at diff time",
        "not shown by git diff",
        "appears as untracked",
        "as expected",
        "committed",
        "at write time",
        "at the time",
        "was untracked",
        "at commit time",
        "before commit",
        "then showed",
        "showed only",
        "in the diff",
        "not in the diff",
        "git status",
        "git diff",
        "git show",
        "git-ignored",
        "ignored",
        "additions",
        "addition",
        "written",
        "created",
        "introduced",
        "this file",
    ] {
        if needle == "committed" {
            if lower.contains("once committed") || lower.contains("once it is committed") {
                return true;
            }
            continue;
        }
        if needle == "was untracked" || needle == "appears as untracked" {
            if lower.contains(needle) {
                return true;
            }
            continue;
        }
        if needle == "written" || needle == "created" || needle == "introduced" {
            if word_boundary_find_ci(&lower, needle) {
                return true;
            }
            continue;
        }
        if lower.contains(needle) {
            return true;
        }
    }
    if word_boundary_find_ci(&lower, "new")
        || lower.contains("were new")
        || lower.contains("were untracked")
    {
        return true;
    }
    false
}

fn correction_match(text: &str) -> bool {
    let lower = lower_ascii(text);
    if let Some(found) = lower.find("receipt-state-lint:") {
        let after = &lower[found + "receipt-state-lint:".len()..];
        let trimmed = after.trim_start();
        if trimmed.starts_with("corrected") {
            return true;
        }
    }
    for needle in [
        "were true when written",
        "not the current state",
        "superseded by",
        "correction:",
    ] {
        if lower.contains(needle) {
            return true;
        }
    }
    false
}

const CORRECTION_MARKER: &str = "<!-- receipt-state-lint: corrected -->";

fn quality_correction_match(text: &str) -> bool {
    let lower = lower_ascii(text);
    let mut offset = 0usize;
    while let Some(found) = lower[offset..].find("receipt-quality-lint:") {
        let after = &lower[offset + found + "receipt-quality-lint:".len()..];
        if after.trim_start().starts_with("corrected") {
            return true;
        }
        offset += found + 1;
    }
    lower.contains("<!-- receipt-quality-lint: corrected -->")
}

fn is_fence(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

fn is_git_quoting(text: &str) -> bool {
    [
        "--untracked-files",
        "git-ignored",
        "git diff",
        "git show",
        "git log",
        "git status",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

fn backtick_paths(line: &str) -> Vec<String> {
    const EXTENSIONS: &[&str] = &[
        ".rs", ".ml", ".py", ".sh", ".txt", ".ots", ".json", ".md", ".toml", ".yml", ".yaml",
        ".lock", ".log",
    ];
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('`') else {
            break;
        };
        let content = &after[..end];
        if !content.is_empty()
            && content
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-'))
        {
            if EXTENSIONS.iter().any(|ext| content.ends_with(ext)) && content.len() > 2 {
                out.push(content.to_string());
            }
        }
        rest = &after[end + 1..];
    }
    out
}

fn uncommitted_claim_match(plain: &str) -> bool {
    let trimmed = plain.trim_start();
    if trimmed.starts_with('>') {
        return false;
    }
    let lower = lower_ascii(plain);
    if !lower.contains("uncommitted") {
        return false;
    }
    for negation in [
        "no uncommitted",
        "not uncommitted",
        "without uncommitted",
        "zero uncommitted",
        "0 uncommitted",
        "never uncommitted",
        "non-uncommitted",
    ] {
        if lower.contains(negation) {
            return false;
        }
    }
    if is_git_quoting(&lower) {
        return false;
    }
    for historical in [
        "at the time",
        "at write time",
        "at diff time",
        "at run time",
        "when written",
        "were true when written",
        "not the current state",
        "superseded by",
        "orchestrator committed",
        "committed it afterwards",
        "committed afterwards",
        "subsequently committed",
        "since been committed",
        "was committed",
        "were committed",
        "now committed",
        "later committed",
        "once committed",
        "pre-existing",
        "preexisting",
        "historical",
    ] {
        if lower.contains(historical) {
            return false;
        }
    }
    [
        "remain uncommitted",
        "remains uncommitted",
        "remained uncommitted",
        "remaining uncommitted",
        "left uncommitted",
        "leave uncommitted",
        "leaves uncommitted",
        "leaving uncommitted",
        "are uncommitted",
        "is uncommitted",
        "were uncommitted",
        "was uncommitted",
        "still uncommitted",
        "kept uncommitted",
        "keep uncommitted",
        "stays uncommitted",
        "stay uncommitted",
        "tree uncommitted",
        "work uncommitted",
        "uncommitted for the orchestrator",
        "uncommitted for orchestrator",
        "uncommitted in the working tree",
        "uncommitted in the worktree",
        "uncommitted on the working tree",
    ]
    .iter()
    .any(|needle| word_boundary_find_ci(&lower, needle))
}

fn claim_kind(line: &str, tracked: Option<&BTreeSet<String>>) -> Option<String> {
    let plain = line.replace('`', "");
    if canonical_state_match(&plain) {
        return None;
    }
    if head_state_match(&plain) || worktree_state_match(&plain) {
        return Some("state-line".to_string());
    }
    if contains_ci(&plain, "no commit or push") || contains_ci(&plain, "was not committed") {
        return Some("no-commit-claim".to_string());
    }
    if uncommitted_claim_match(&plain) {
        return Some("uncommitted-claim".to_string());
    }
    if untracked_match(&plain) {
        if is_git_quoting(&plain) || historical_match(&plain) {
            return None;
        }
        let tracked = tracked?;
        for path in backtick_paths(line) {
            let p = path.trim_start_matches(['.', '/']);
            if tracked.contains(p) {
                return Some(format!("untracked-but-tracked:{p}"));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Count breakdowns and acronyms
// ---------------------------------------------------------------------------

fn parse_count_number(token: &str) -> Option<i64> {
    let lower = token.to_ascii_lowercase();
    if !lower.is_empty() && lower.chars().all(|c| c.is_ascii_digit()) {
        return lower.parse::<i64>().ok();
    }
    COUNT_WORDS
        .iter()
        .find(|(word, _)| *word == lower)
        .map(|(_, value)| *value)
}

fn words_sorted_by_len() -> Vec<&'static str> {
    let mut words: Vec<&'static str> = COUNT_WORDS.iter().map(|(w, _)| *w).collect();
    words.sort_by(|a, b| b.len().cmp(&a.len()));
    words
}

fn parse_num_token(text: &str, start: usize) -> Option<(usize, String)> {
    let bytes = text.as_bytes();
    if start < bytes.len() && bytes[start].is_ascii_digit() {
        let mut i = start;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        return Some((i, text[start..i].to_string()));
    }
    for word in words_sorted_by_len() {
        let end = start + word.len();
        if end <= text.len()
            && text.as_bytes()[start..end]
                .iter()
                .zip(word.as_bytes())
                .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return Some((end, text[start..end].to_string()));
        }
    }
    None
}

fn skip_ws(text: &str, mut i: usize) -> usize {
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        if ch.is_whitespace() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    i
}

fn try_count_head_at(body: &str, start: usize) -> Option<(String, String)> {
    let (mut i, token) = parse_num_token(body, start)?;
    let after_ws = skip_ws(body, i);
    if after_ws == i {
        return None;
    }
    i = after_ws;
    // Greedy quantization: try 3..=0 middle words, matching Python's {0,3}.
    fn parse_middle(text: &str, pos: usize) -> Option<usize> {
        let mut i = pos;
        if i >= text.len() {
            return None;
        }
        let first = text[i..].chars().next()?;
        if !first.is_ascii_alphabetic() {
            return None;
        }
        i += 1;
        let run_start = i;
        while i < text.len() {
            let ch = text[i..].chars().next().unwrap();
            if ch.is_ascii_alphabetic() || ch == '/' || ch == '-' {
                i += 1;
            } else {
                break;
            }
        }
        if i == run_start {
            return None;
        }
        let ws = skip_ws(text, i);
        if ws == i {
            return None;
        }
        Some(ws)
    }
    // Build all positions reachable by 0..=3 middle words, in greedy order.
    let mut positions: Vec<usize> = Vec::new();
    let mut frontier = vec![i];
    positions.push(i);
    for _ in 0..3 {
        let mut next = Vec::new();
        for pos in &frontier {
            if let Some(after) = parse_middle(body, *pos) {
                next.push(after);
            }
        }
        for pos in &next {
            positions.push(*pos);
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    // Greedy order: 3,2,1,0. `positions` currently grouped by count [0, 1s, 2s, 3s].
    positions.sort_by(|a, b| b.cmp(a));
    for pos in positions {
        let mut j = pos;
        if j >= body.len() {
            continue;
        }
        let first = body[j..].chars().next().unwrap();
        if !first.is_ascii_alphabetic() {
            continue;
        }
        j += first.len_utf8();
        while j < body.len() {
            let ch = body[j..].chars().next().unwrap();
            if ch.is_ascii_alphabetic() || ch == '-' {
                j += 1;
            } else {
                break;
            }
        }
        // Noun must end in 's' (regex [A-Za-z][A-Za-z-]*s).
        if j <= pos + 1 || !body[..j].ends_with('s') {
            continue;
        }
        let k = skip_ws(body, j);
        if !body[k..].starts_with(':') {
            continue;
        }
        let mut rest_start = skip_ws(body, k + 1);
        if rest_start >= body.len() {
            // Python `.+` requires at least one char; allow trailing whitespace to backtrack.
            if k + 1 < body.len() {
                rest_start = body.len() - 1;
            } else {
                continue;
            }
        }
        return Some((token, body[rest_start..].to_string()));
    }
    None
}

fn match_count_head(body: &str) -> Option<(String, String)> {
    let chars: Vec<(usize, char)> = body.char_indices().collect();
    for (idx, (start, _)) in chars.iter().enumerate() {
        let prev_bad = if *start == 0 {
            false
        } else {
            let prev = chars[idx - 1].1;
            is_word_char(prev) || matches!(prev, '/' | '.' | '-')
        };
        if prev_bad {
            continue;
        }
        if let Some(result) = try_count_head_at(body, *start) {
            return Some(result);
        }
    }
    None
}

fn strip_parentheticals(text: &str) -> String {
    let mut out = String::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            if let Some(rel) = text[i + 1..].find(')') {
                i = i + 1 + rel + 1;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn split_count_parts(rest: &str) -> Vec<String> {
    let lower = lower_ascii(rest);
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut i = 0usize;
    while i < rest.len() {
        let ch = rest[i..].chars().next().unwrap();
        if matches!(ch, ',' | ';' | '+') {
            parts.push(std::mem::take(&mut current));
            i += ch.len_utf8();
            continue;
        }
        if lower[i..].starts_with("and") {
            let prev_ok = i == 0
                || !lower[..i]
                    .chars()
                    .next_back()
                    .map(is_word_char)
                    .unwrap_or(false);
            let end = i + 3;
            let next_ok = end >= lower.len()
                || !lower[end..]
                    .chars()
                    .next()
                    .map(is_word_char)
                    .unwrap_or(false);
            if prev_ok && next_ok {
                parts.push(std::mem::take(&mut current));
                i = end;
                continue;
            }
        }
        current.push(ch);
        i += ch.len_utf8();
    }
    parts.push(current);
    parts
        .into_iter()
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn match_count_item(part: &str) -> Option<i64> {
    let (mut i, token) = parse_num_token(part, 0)?;
    let after_ws = skip_ws(part, i);
    if after_ws == i {
        return None;
    }
    i = after_ws;
    if i >= part.len() {
        return None;
    }
    let first = part[i..].chars().next().unwrap();
    if !first.is_ascii_alphabetic() {
        return None;
    }
    i += first.len_utf8();
    while i < part.len() {
        let ch = part[i..].chars().next().unwrap();
        if ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '/' | '(' | ')' | '.' | '_' | '-') {
            i += ch.len_utf8();
        } else {
            return None;
        }
    }
    parse_count_number(&token)
}

fn strip_bullets(mut body: &str) -> &str {
    let trimmed = body.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes
        .first()
        .map(|b| matches!(b, b'-' | b'*' | b'>'))
        .unwrap_or(false)
    {
        let mut i = 0usize;
        while i < trimmed.len() {
            let ch = trimmed[i..].chars().next().unwrap();
            if matches!(ch, '-' | '*' | '>') {
                i += 1;
                i = skip_ws(trimmed, i);
            } else {
                break;
            }
        }
        body = &trimmed[i..];
    } else {
        body = trimmed;
    }
    body.trim()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offence {
    pub line: usize,
    pub kind: String,
    pub snippet: String,
}

fn take_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

pub fn count_offences(text: &str) -> Vec<Offence> {
    let mut offences = Vec::new();
    let mut in_fence = false;
    for (offset, line) in splitlines_py(text).iter().enumerate() {
        let number = offset + 1;
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let plain = strip_inline_code(line);
        if plain.trim().is_empty() {
            continue;
        }
        let candidates: Vec<String> = if plain.trim().starts_with('|') {
            plain
                .trim()
                .trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_string())
                .collect()
        } else {
            vec![plain.clone()]
        };
        let mut checked: BTreeSet<String> = BTreeSet::new();
        for candidate in candidates {
            let mut body = candidate.trim().to_string();
            if body.is_empty() || checked.contains(&body) {
                continue;
            }
            checked.insert(body.clone());
            body = strip_bullets(&body).to_string();
            let Some((total_token, rest)) = match_count_head(&body) else {
                continue;
            };
            let total = parse_count_number(&total_token);
            let rest = strip_parentheticals(&rest);
            let rest = rest.trim();
            let rest = rest.trim_end_matches(['.', ';', ' ']).trim();
            let parts = split_count_parts(rest);
            if total.is_none() || parts.len() < 2 {
                continue;
            }
            let mut values = Vec::new();
            let mut valid = true;
            for part in &parts {
                match match_count_item(part) {
                    Some(value) => values.push(value),
                    None => {
                        valid = false;
                        break;
                    }
                }
            }
            if !valid || values.is_empty() {
                continue;
            }
            let total = total.unwrap();
            let max_value = *values.iter().max().unwrap();
            if total < max_value {
                continue;
            }
            let got: i64 = values.iter().sum();
            if got != total {
                offences.push(Offence {
                    line: number,
                    kind: format!("count-sum:{total}!={got}"),
                    snippet: take_chars(line.trim(), 120),
                });
            }
        }
    }
    offences
}

pub fn acronym_offences(text: &str, allowlisted: bool) -> Vec<Offence> {
    if allowlisted || quality_correction_match(text) {
        return Vec::new();
    }
    let mut in_fence = false;
    let mut previous = String::new();
    for (offset, line) in splitlines_py(text).iter().enumerate() {
        let number = offset + 1;
        if is_fence(line) {
            in_fence = !in_fence;
            previous.clear();
            continue;
        }
        if in_fence {
            previous.clear();
            continue;
        }
        let plain = strip_inline_code(line);
        if has_dsfb_token(&plain) {
            let window = lower_ascii(&format!("{previous}\n{plain}"));
            if !window.contains("residual-directed discovery") {
                return vec![Offence {
                    line: number,
                    kind: "acronym-undefined:DSFB".to_string(),
                    snippet: take_chars(line.trim(), 120),
                }];
            }
            return Vec::new();
        }
        previous = plain;
    }
    Vec::new()
}

fn has_dsfb_token(text: &str) -> bool {
    let mut offset = 0usize;
    while let Some(found) = text[offset..].find("DSFB") {
        let start = offset + found;
        let end = start + 4;
        let prev_ok = start == 0
            || !text[..start]
                .chars()
                .next_back()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        let next_ok = end >= text.len()
            || !text[end..]
                .chars()
                .next()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if prev_ok && next_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

pub fn quality_offences(text: &str, allowlisted: bool) -> Vec<Offence> {
    if quality_correction_match(text) {
        return Vec::new();
    }
    let mut out = count_offences(text);
    out.extend(acronym_offences(text, allowlisted));
    out
}

// ---------------------------------------------------------------------------
// Files and git
// ---------------------------------------------------------------------------

fn git_output(args: &[String]) -> Option<String> {
    let output = subprocess::run(
        args,
        &SubprocessOptions {
            max_output_bytes: 64 * 1024 * 1024,
            new_process_group: false,
            ..SubprocessOptions::default()
        },
    )
    .ok()?;
    if !output.success {
        return None;
    }
    Some(output.stdout_lossy())
}

fn git_tracked(root: &Path) -> Option<BTreeSet<String>> {
    let root_str = root.to_string_lossy().into_owned();
    let top = git_output(&[
        "git".into(),
        "--no-optional-locks".into(),
        "-C".into(),
        root_str.clone(),
        "rev-parse".into(),
        "--show-toplevel".into(),
    ])?;
    let top = top.trim().to_string();
    let ls = git_output(&[
        "git".into(),
        "--no-optional-locks".into(),
        "-C".into(),
        top,
        "ls-files".into(),
    ])?;
    Some(
        splitlines_py(&ls)
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
    )
}

pub fn find_git_root(root: &Path) -> Option<String> {
    let root_str = root.to_string_lossy().into_owned();
    git_output(&[
        "git".into(),
        "--no-optional-locks".into(),
        "-C".into(),
        root_str,
        "rev-parse".into(),
        "--show-toplevel".into(),
    ])
    .map(|s| s.trim().to_string())
}

fn ignored_scratch_claim(line: &str, previous: &str) -> bool {
    let lower = lower_ascii(line);
    let prev_lower = lower_ascii(previous);
    let ignored_context = ["git-ignored", ".bench/", "scratch"]
        .iter()
        .any(|needle| lower.contains(needle) || prev_lower.contains(needle));
    if !ignored_context {
        return false;
    }
    ![
        "changes",
        "edits",
        "this receipt",
        "follow-up",
        "this task",
        "the work is left",
        "tree is left",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn path_is_tracked(path: &Path, tracked: &BTreeSet<String>) -> bool {
    let normalized = path.to_string_lossy().replace('\\', "/");
    tracked.iter().any(|entry| {
        if entry == &normalized {
            return true;
        }
        !entry.is_empty() && normalized.ends_with(&format!("/{entry}"))
    })
}

pub fn scan_file(path: &Path, tracked: Option<&BTreeSet<String>>) -> (Vec<Offence>, bool) {
    let raw = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&raw).into_owned();
    let corrected = correction_match(&text) || text.contains(CORRECTION_MARKER);
    let has_commit_evidence = commit_sha_match(&text) || git_add_match(&text);
    let receipt_tracked = tracked
        .map(|set| path_is_tracked(path, set))
        .unwrap_or(false);
    let mut offences = Vec::new();
    let mut in_fence = false;
    let lines = splitlines_py(&text);
    for (offset, line) in lines.iter().enumerate() {
        let number = offset + 1;
        if is_fence(line) {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let Some(kind) = claim_kind(line, tracked) else {
            continue;
        };
        if kind == "no-commit-claim" && !has_commit_evidence {
            continue;
        }
        if kind == "uncommitted-claim" {
            if !receipt_tracked {
                continue;
            }
            let previous = if offset > 0 { lines[offset - 1] } else { "" };
            if ignored_scratch_claim(line, previous) {
                continue;
            }
        }
        offences.push(Offence {
            line: number,
            kind,
            snippet: take_chars(line.trim(), 120),
        });
    }
    if !quality_correction_match(&text) {
        let digest = sha256::hex(&raw);
        let allowlisted = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| {
                ACRONYM_ALLOWLIST
                    .iter()
                    .any(|(file, hash)| *file == name && *hash == digest)
            })
            .unwrap_or(false);
        offences.extend(count_offences(&text));
        offences.extend(acronym_offences(&text, allowlisted));
    }
    (offences, corrected)
}

pub fn scan_dir(target: &Path) -> (Vec<(PathBuf, Vec<Offence>)>, Vec<PathBuf>) {
    let tracked = git_tracked(target);
    let mut offenders = Vec::new();
    let mut corrected = Vec::new();
    let mut names: Vec<String> = fs::read_dir(target)
        .map(|read| {
            read.filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in names {
        if !name.ends_with(".md") || name == "README.md" {
            continue;
        }
        let path = target.join(&name);
        if !path.is_file() {
            continue;
        }
        let (offences, was_corrected) = scan_file(&path, tracked.as_ref());
        if !offences.is_empty() && !was_corrected {
            offenders.push((path, offences));
        } else if !offences.is_empty() && was_corrected {
            corrected.push(path);
        }
    }
    (offenders, corrected)
}

// ---------------------------------------------------------------------------
// Self-test and CLI
// ---------------------------------------------------------------------------

const SELF_TEST_CASES: &[(&str, &str, bool)] = &[
    (
        "canonical-line-is-exempt",
        "state:\n```\nbase=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n```\n",
        false,
    ),
    (
        "canonical-line-inline-is-exempt",
        "base=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\n",
        false,
    ),
    (
        "self-referential-head-line-is-flagged",
        "head=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean\ncommit fedcba9876543210\n",
        true,
    ),
    (
        "decimal-base-is-not-a-state-line",
        "AGGREGATE limbs=4 base=18446744073709551616 premises=4\ncommit fedcba9876543210\n",
        false,
    ),
    (
        "hand-typed-head-is-flagged",
        "HEAD before the task: head=abcdef123\ncommit fedcba9876543210\n",
        true,
    ),
    (
        "worktree-line-is-flagged",
        "worktree=dirty\ncommit fedcba9876543210\n",
        true,
    ),
    (
        "no-commit-with-commit-evidence-is-flagged",
        "No commit or push was made.\nSee commit fedcba9876543210.\n",
        true,
    ),
    (
        "no-commit-without-evidence-is-not-flagged",
        "No commit or push was made.\n",
        false,
    ),
    (
        "fenced-output-is-exempt",
        "```\nNo commit or push was made.\n```\ncommit fedcba9876543210\n",
        false,
    ),
    (
        "historical-untracked-is-not-flagged",
        "The new file `src/x.rs` was untracked at diff time.\ncommit fedcba9876543210\n",
        false,
    ),
    (
        "correction-marker-exempts",
        "No commit or push was made.\n<!-- receipt-state-lint: corrected -->\ncommit fedcba9876543210\n",
        false,
    ),
];

const QUALITY_SELF_TEST_CASES: &[(&str, &str, bool, bool)] = &[
    (
        "count-sum-match-is-accepted",
        "15 typed candidates: 5 required, 4 refused, 6 irrelevant.\n",
        false,
        false,
    ),
    (
        "count-sum-mismatch-is-refused",
        "15 typed candidates: 5 required, 4 refused, 5 irrelevant.\n",
        true,
        false,
    ),
    (
        "count-word-match-is-accepted",
        "ten non-accepted candidates: 1 false, 1 not-entailed, 2 irrelevant, 6 refused.\n",
        false,
        false,
    ),
    (
        "acronym-defined-is-accepted",
        "residual-directed discovery (DSFB) is used here.\n",
        false,
        false,
    ),
    (
        "acronym-undefined-is-refused",
        "DSFB is used here.\n",
        true,
        false,
    ),
    (
        "acronym-errata-marker-is-accepted",
        "DSFB is used here.\n<!-- receipt-quality-lint: corrected -->\n",
        false,
        false,
    ),
    (
        "acronym-in-inline-code-is-ignored",
        "See `research/16-DSFB-FRONTIER.md`.\n",
        false,
        false,
    ),
    (
        "acronym-allowlisted-is-accepted",
        "DSFB is used here.\n",
        false,
        true,
    ),
];

pub fn self_test() -> i32 {
    let mut failures = 0usize;
    let mut tracked = BTreeSet::new();
    tracked.insert("src/x.rs".to_string());
    for (name, body, expect) in SELF_TEST_CASES {
        let mut offences: Vec<Offence> = Vec::new();
        let corrected = correction_match(body) || body.contains(CORRECTION_MARKER);
        let mut in_fence = false;
        for (offset, line) in splitlines_py(body).iter().enumerate() {
            if is_fence(line) {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            let Some(kind) = claim_kind(line, Some(&tracked)) else {
                continue;
            };
            if kind == "no-commit-claim" && !(commit_sha_match(body) || git_add_match(body)) {
                continue;
            }
            offences.push(Offence {
                line: offset + 1,
                kind,
                snippet: line.trim().to_string(),
            });
        }
        let got = !offences.is_empty() && !corrected;
        let ok = got == *expect;
        println!(
            "receipt_lint self-test {} {}",
            if ok { "ok" } else { "FAIL" },
            name
        );
        if !ok {
            failures += 1;
        }
    }
    for (name, body, expect, allowlisted) in QUALITY_SELF_TEST_CASES {
        let got = !quality_offences(body, *allowlisted).is_empty();
        let ok = got == *expect;
        println!(
            "receipt_lint self-test {} {}",
            if ok { "ok" } else { "FAIL" },
            name
        );
        if !ok {
            failures += 1;
        }
    }
    if failures > 0 {
        println!("receipt_lint self-test FAILED: {failures} case(s)");
        return 1;
    }
    println!(
        "receipt_lint self-test ok: {} cases",
        SELF_TEST_CASES.len() + QUALITY_SELF_TEST_CASES.len()
    );
    0
}

fn default_directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("research/receipts")
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut directory: Option<String> = None;
    let mut self_test_flag = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--list" => i += 1,
            "--self-test" => {
                self_test_flag = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: receipt_lint [-h] [--list] [--self-test] [directory]");
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("receipt_lint: error: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                if directory.is_some() {
                    eprintln!("receipt_lint: error: unrecognized arguments: {other}");
                    return 2;
                }
                directory = Some(other.to_string());
                i += 1;
            }
        }
    }
    if self_test_flag {
        return self_test();
    }
    let target = gov_util::abspath(
        &directory
            .map(PathBuf::from)
            .unwrap_or_else(default_directory),
    );
    if !target.is_dir() {
        eprintln!("receipt_lint: not a directory: {}", target.display());
        return 2;
    }
    let (offenders, corrected) = scan_dir(&target);
    let base = target
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    for (path, offences) in &offenders {
        let rel = gov_util::relpath(path, &base);
        println!("REFUSED {}", rel.display());
        for offence in offences {
            println!("  {}: [{}] {}", offence.line, offence.kind, offence.snippet);
        }
    }
    if !corrected.is_empty() {
        println!(
            "receipt_lint: {} receipt(s) carry an appended correction (historical claims acknowledged):",
            corrected.len()
        );
        for path in &corrected {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                println!("  corrected {name}");
            }
        }
    }
    println!(
        "receipt_lint: {} offender(s), {} corrected receipt(s) in {}",
        offenders.len(),
        corrected.len(),
        target.display()
    );
    if offenders.is_empty() {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_breakdown_detects_mismatch_and_accepts_match() {
        assert!(
            count_offences("15 typed candidates: 5 required, 4 refused, 6 irrelevant.\n")
                .is_empty()
        );
        let offences =
            count_offences("15 typed candidates: 5 required, 4 refused, 5 irrelevant.\n");
        assert_eq!(offences.len(), 1);
        assert_eq!(offences[0].kind, "count-sum:15!=14");
        assert!(count_offences(
            "ten non-accepted candidates: 1 false, 1 not-entailed, 2 irrelevant, 6 refused.\n"
        )
        .is_empty());
        assert!(count_offences("Two numbers are listed: 217 lemmas and 72 lemmas.\n").is_empty());
    }

    #[test]
    fn acronym_and_allowlist_rules() {
        assert!(
            acronym_offences("residual-directed discovery (DSFB) is used here.\n", false)
                .is_empty()
        );
        assert_eq!(acronym_offences("DSFB is used here.\n", false).len(), 1);
        assert!(acronym_offences("See `research/16-DSFB-FRONTIER.md`.\n", false).is_empty());
        assert!(acronym_offences("DSFB is used here.\n", true).is_empty());
    }

    #[test]
    fn state_claim_detection_matches_self_test_shapes() {
        let plain = "base=abcdef1234567890 branch=staging remote=abcdef1234567890 worktree=clean";
        assert!(canonical_state_match(plain));
        assert!(head_state_match("head=abcdef123"));
        assert!(worktree_state_match("worktree=dirty"));
        assert!(untracked_match("is untracked"));
        assert!(commit_sha_match("commit fedcba9876543210"));
        assert!(!commit_sha_match(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        ));
        assert!(git_add_match("run git add x"));
    }

    #[test]
    fn uncommitted_claim_matches_only_current_assertions() {
        for line in [
            "All changes remain uncommitted in the working tree.",
            "Changes remain uncommitted.",
            "Changes are uncommitted.",
            "The work is left uncommitted for the orchestrator.",
            "The subagent left the tree uncommitted.",
        ] {
            assert!(uncommitted_claim_match(line), "should flag: {line}");
        }
        for line in [
            "No uncommitted tracked changes; the working tree was clean.",
            "This work is uncommitted at the time of writing.",
            "The subagent left the tree uncommitted; the orchestrator committed it afterwards.",
            "> Changes remain uncommitted for the orchestrator.",
            "pre-existing uncommitted work in another file",
            "release binaries are uncommitted at run time.",
            "Git-ignored scratch under `.bench/` is uncommitted.",
        ] {
            assert!(!uncommitted_claim_match(line), "should exempt: {line}");
        }
    }

    #[test]
    fn uncommitted_claim_requires_a_tracked_receipt_and_correction_exemption() {
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-receipt-lint-unit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let rel = "research/receipts/unit-fixture.md";
        let path = dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "All changes remain uncommitted in the working tree.\n",
        )
        .unwrap();
        let mut tracked = BTreeSet::new();
        tracked.insert(rel.to_string());
        let (offences, corrected) = scan_file(&path, Some(&tracked));
        assert!(!corrected);
        assert_eq!(offences.len(), 1);
        assert_eq!(offences[0].kind, "uncommitted-claim");
        let (untracked_offences, _) = scan_file(&path, None);
        assert!(untracked_offences.is_empty());
        let (not_in_set, _) = scan_file(&path, Some(&BTreeSet::new()));
        assert!(not_in_set.is_empty());

        fs::write(
            &path,
            "All changes remain uncommitted in the working tree.\n\
             <!-- receipt-state-lint: corrected -->\n",
        )
        .unwrap();
        let (_, corrected) = scan_file(&path, Some(&tracked));
        assert!(corrected);

        fs::write(
            &path,
            "Git-ignored scratch under `.bench/x/`\n(logs and work) is uncommitted.\n",
        )
        .unwrap();
        let (scratch_offences, _) = scan_file(&path, Some(&tracked));
        assert!(scratch_offences.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
