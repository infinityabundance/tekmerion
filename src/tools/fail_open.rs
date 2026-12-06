//! Fail-open detection for proof scripts and shell drivers (T11.42.6).
//!
//! A tactic that reports success even when its obligation was not closed hides
//! exactly the failures a verification project exists to expose.  Three
//! spellings recur:
//!
//! * `TRY t` in HOL Light — runs `t` and keeps the goal unchanged if `t` fails;
//! * `FAIL_TAC "msg"` — always fails, and is dangerous when an enclosing
//!   `TRY`/handler swallows it;
//! * `try f () with _ -> ()` (and the shell `cmd || true`) — a silent catch that
//!   discards the exception and the failing exit status.
//!
//! This module is a **textual, conservative lint, not a parser**.  It reports
//! every candidate site and classifies the ones it cannot justify.  It never
//! edits the source it scans.
//!
//! # The allowance rule
//!
//! `FAIL_TAC` and a silent catch are **never** allowed: their only purpose is to
//! make an obligation disappear.
//!
//! A `TRY` is allowed only when its context carries a recorded marker showing
//! that the failure it would hide is an observable residual: a
//! `premise identity:` comment, a `carrier construction:` comment, or a
//! `lifted` / `construction = discovered` marker.  The check reads the tactic the
//! `TRY` guards (its balanced parenthesised argument) and the comment(s)
//! immediately before it.  If neither records a marker the `TRY` is a violation.
//!
//! The reading is deliberately conservative: a `TRY` nested *inside* a labelled
//! premise but not itself labelled — for example the accumulator attempt inside
//! the `madd` body premise — is reported, because that is precisely the failure
//! this lint exists to surface (T11.42.6: P1's failure was hidden behind `TRY`).

/// What kind of fail-open site a [`FailOpen`] records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailOpenKind {
    /// A HOL Light `TRY` guard.
    Try,
    /// A HOL Light `FAIL_TAC` (always fails; dangerous when swallowed).
    FailTac,
    /// An OCaml/shell silent catch: `with _ -> ()`.
    SilentCatch,
    /// A shell `|| true` that discards a failing exit status.
    ShellOrTrue,
}

/// One detected fail-open site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailOpen {
    /// The detected spelling.
    pub kind: FailOpenKind,
    /// A bounded window of text around the site, for the receipt.
    pub context: String,
    /// 1-based line number of the site.
    pub line: usize,
}

/// The classification of every candidate in a scanned text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LintReport {
    /// Every candidate, in source order.
    pub occurrences: Vec<FailOpen>,
    /// Candidates the rules justify (a labelled `TRY` only).
    pub allowed: Vec<FailOpen>,
    /// Candidates the rules reject.
    pub violations: Vec<FailOpen>,
}

/// Markers that show a `TRY`'s possible failure is an observable residual.
const MARKERS: &[&str] = &[
    "premise identity",
    "carrier construction",
    "construction = discovered",
    "construction=discovered",
    "lifted",
];

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'\''
}

/// Find `word` in `text` at or after `from`, delimited by non-word bytes.
fn find_word(text: &str, word: &str, from: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let needle = word.as_bytes();
    if needle.is_empty() {
        return None;
    }
    let mut index = from;
    while index < bytes.len() {
        let offset = bytes[index..]
            .windows(needle.len())
            .position(|window| window == needle)?;
        let at = index + offset;
        let before_ok = at == 0 || !is_word_byte(bytes[at - 1]);
        let after = at + needle.len();
        let after_ok = after >= bytes.len() || !is_word_byte(bytes[after]);
        if before_ok && after_ok {
            return Some(at);
        }
        index = at + 1;
    }
    None
}

fn skip_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    index
}

/// The offset after the token that starts at `from`: stops at whitespace or a
/// tactic/shell delimiter.
fn token_end(bytes: &[u8], from: usize) -> usize {
    let mut index = from;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() || matches!(byte, b';' | b')' | b']' | b'(') {
            break;
        }
        index += 1;
    }
    index
}

/// The matching close parenthesis for the `open` position (which must hold `(`).
/// The matching close parenthesis for the `open` position (which holds `(`).
/// Parentheses inside `(* ... *)` comments are skipped so a comment cannot shift
/// the depth.
fn matching_paren(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open;
    while index < bytes.len() {
        if bytes[index] == b'(' && bytes.get(index + 1) == Some(&b'*') {
            index = skip_comment(bytes, index);
            continue;
        }
        match bytes[index] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// Skip a (possibly nested) `(* ... *)` comment that starts at `open`.
fn skip_comment(bytes: &[u8], open: usize) -> usize {
    let mut nesting = 0usize;
    let mut index = open;
    while index + 1 < bytes.len() {
        if bytes[index] == b'(' && bytes[index + 1] == b'*' {
            nesting += 1;
            index += 2;
        } else if bytes[index] == b'*' && bytes[index + 1] == b')' {
            nesting = nesting.saturating_sub(1);
            index += 2;
            if nesting == 0 {
                return index;
            }
        } else {
            index += 1;
        }
    }
    bytes.len()
}

/// The tactic a `TRY` guards: its balanced argument, or the following token.
fn guarded_argument(text: &str, try_at: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    let after = try_at + "TRY".len();
    if after > bytes.len() {
        return None;
    }
    let start = skip_whitespace(bytes, after);
    let starts_argument = bytes.get(start) == Some(&b'(') && bytes.get(start + 1) != Some(&b'*');
    if starts_argument {
        let close = matching_paren(bytes, start)?;
        Some(&text[start..=close])
    } else {
        let end = token_end(bytes, start);
        if end > start {
            Some(&text[start..end])
        } else {
            None
        }
    }
}

fn carries_marker(text: &str) -> bool {
    MARKERS.iter().any(|marker| text.contains(marker))
}

/// True when the contiguous comment(s) immediately before `at` carry a marker.
fn preceding_comments_carry_marker(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let mut end = at;
    loop {
        while end > 0 && bytes[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if end < 2 || &bytes[end - 2..end] != b"*)" {
            return false;
        }
        let Some(open) = text[..end - 2].rfind("(*") else {
            return false;
        };
        if carries_marker(&text[open..end]) {
            return true;
        }
        end = open;
    }
}

/// A `TRY` is allowed only when a marker justifies the residual it may leave.
fn try_is_allowed(text: &str, at: usize) -> bool {
    if let Some(argument) = guarded_argument(text, at) {
        if carries_marker(argument) {
            return true;
        }
    }
    preceding_comments_carry_marker(text, at)
}

/// Offsets of every `with _ -> ()` silent catch, reported at the `with`.
fn silent_catch_offsets(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut offsets = Vec::new();
    let mut start = 0;
    while let Some(at) = find_word(text, "with", start) {
        if is_silent_catch(bytes, at) {
            offsets.push(at);
        }
        start = at + "with".len();
    }
    offsets
}

fn is_silent_catch(bytes: &[u8], at: usize) -> bool {
    let mut index = skip_whitespace(bytes, at + "with".len());
    if bytes.get(index) != Some(&b'_') {
        return false;
    }
    index += 1;
    if bytes.get(index).is_some_and(|byte| is_word_byte(*byte)) {
        return false;
    }
    index = skip_whitespace(bytes, index);
    if bytes.get(index) != Some(&b'-') || bytes.get(index + 1) != Some(&b'>') {
        return false;
    }
    index = skip_whitespace(bytes, index + 2);
    if bytes.get(index) != Some(&b'(') {
        return false;
    }
    index = skip_whitespace(bytes, index + 1);
    bytes.get(index) == Some(&b')')
}

/// Offsets of every shell `|| true`, reported at the `||`.
fn shell_or_true_offsets(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut offsets = Vec::new();
    let mut start = 0;
    while let Some(offset) = text[start..].find("||") {
        let at = start + offset;
        let mut index = at + 2;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if text[index..].starts_with("true") {
            let after = index + "true".len();
            let after_ok = after >= bytes.len() || !is_word_byte(bytes[after]);
            if after_ok {
                offsets.push(at);
            }
        }
        start = at + 2;
    }
    offsets
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at].bytes().filter(|byte| *byte == b'\n').count() + 1
}

fn floor_char_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn ceil_char_boundary(text: &str, mut index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

/// A bounded, single-line window around `at` for reporting.  The window is
/// clipped to the occurrence's line so a receipt quote stays readable even when
/// the emitted tactic is one long line.
fn context_at(text: &str, at: usize) -> String {
    const BEFORE: usize = 80;
    const AFTER: usize = 120;
    let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let line_end = text[at..]
        .find('\n')
        .map(|index| at + index)
        .unwrap_or(text.len());
    let start = floor_char_boundary(text, at.saturating_sub(BEFORE).max(line_start));
    let end = ceil_char_boundary(text, (at + AFTER).min(line_end));
    let mut window = String::new();
    if start > line_start {
        window.push('…');
    }
    window.push_str(text[start..end].trim());
    if end < line_end {
        window.push('…');
    }
    window
}

fn fail_open(text: &str, at: usize, kind: FailOpenKind) -> FailOpen {
    FailOpen {
        kind,
        context: context_at(text, at),
        line: line_of(text, at),
    }
}

fn report(
    text: &str,
    positions: &[(usize, FailOpenKind)],
    allow: impl Fn(usize, FailOpenKind) -> bool,
) -> LintReport {
    let mut lint = LintReport::default();
    for &(at, kind) in positions {
        let entry = fail_open(text, at, kind);
        if allow(at, kind) {
            lint.allowed.push(entry.clone());
        } else {
            lint.violations.push(entry.clone());
        }
        lint.occurrences.push(entry);
    }
    lint
}

/// Spans of `(* ... *)` comments (OCaml/HOL nesting supported).
fn comment_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut depth = 0usize;
    let mut open = 0usize;
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'(' && bytes[index + 1] == b'*' {
            if depth == 0 {
                open = index;
            }
            depth += 1;
            index += 2;
        } else if bytes[index] == b'*' && bytes[index + 1] == b')' {
            if depth > 0 {
                depth -= 1;
                if depth == 0 {
                    spans.push((open, index + 2));
                }
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    spans
}

fn in_comment(spans: &[(usize, usize)], at: usize) -> bool {
    spans.iter().any(|&(start, end)| at >= start && at < end)
}

fn hol_positions(text: &str) -> Vec<(usize, FailOpenKind)> {
    let comments = comment_spans(text);
    let mut positions = Vec::new();
    for (word, kind) in [
        ("TRY", FailOpenKind::Try),
        ("FAIL_TAC", FailOpenKind::FailTac),
    ] {
        let mut start = 0;
        while let Some(at) = find_word(text, word, start) {
            // A word inside `(* ... *)` is prose, not a tactic.
            if !in_comment(&comments, at) {
                positions.push((at, kind));
            }
            start = at + word.len();
        }
    }
    for at in silent_catch_offsets(text) {
        positions.push((at, FailOpenKind::SilentCatch));
    }
    positions.sort_by_key(|(at, _)| *at);
    positions
}

fn shell_positions(text: &str) -> Vec<(usize, FailOpenKind)> {
    let mut positions: Vec<(usize, FailOpenKind)> = shell_or_true_offsets(text)
        .into_iter()
        .map(|at| (at, FailOpenKind::ShellOrTrue))
        .collect();
    for at in silent_catch_offsets(text) {
        positions.push((at, FailOpenKind::SilentCatch));
    }
    positions.sort_by_key(|(at, _)| *at);
    positions
}

/// Scan a HOL Light script for `TRY`, `FAIL_TAC` and `with _ -> ()`.
pub fn scan_hol(text: &str) -> Vec<FailOpen> {
    hol_positions(text)
        .into_iter()
        .map(|(at, kind)| fail_open(text, at, kind))
        .collect()
}

/// Scan a shell driver for `|| true` and `with _ -> ()`.
pub fn scan_shell(text: &str) -> Vec<FailOpen> {
    shell_positions(text)
        .into_iter()
        .map(|(at, kind)| fail_open(text, at, kind))
        .collect()
}

/// Classify a HOL Light script's fail-open sites.
///
/// A `TRY` is allowed only when its guarded tactic or the comment immediately
/// before it carries a recorded residual marker.  `FAIL_TAC` and silent catches
/// are always violations.
pub fn lint_hol(text: &str) -> LintReport {
    let positions = hol_positions(text);
    report(text, &positions, |at, kind| {
        kind == FailOpenKind::Try && try_is_allowed(text, at)
    })
}

/// Classify a shell driver's fail-open sites.
///
/// Both `|| true` and silent catches are always violations.
pub fn lint_shell(text: &str) -> LintReport {
    let positions = shell_positions(text);
    report(text, &positions, |_, _| false)
}
