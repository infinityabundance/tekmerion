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
//!
//! # Empty input fails closed
//!
//! A scanner that receives no text has not proved that there is nothing to
//! report.  Scanning an empty or whitespace-only text therefore yields a single
//! [`FailOpenKind::EmptyInput`] **violation** and `LintReport::is_clean()` is
//! false.  A file that cannot be read is classified the same way, so a missing
//! evidence file can never make the gate pass vacuously.
//!
//! # The evidence-path allow-list (T11.43.5)
//!
//! A shell `|| true` (or an embedded `with _ -> ()`) is allowed **only** when the
//! same source line carries an inline reason:
//!
//! ```text
//! grep '^unhashed=' "$output" || true  # allow-fail-open: <reason>
//! ```
//!
//! An empty reason is not an allowance.  For HOL, the pre-existing residual
//! markers (`premise identity:`, `carrier construction:`, …) are the reason.
//! There is no blanket allowance and no file-level exception list: every
//! occurrence must be justified at the site, and [`lint_tree`] reports the rest.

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
    /// The input was empty, whitespace-only, unreadable, or absent.  This is a
    /// violation by construction: nothing was scanned, so nothing is proved.
    EmptyInput,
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
    /// The file the site was read from, when the scan came from [`scan_tree`] /
    /// [`lint_tree`].  `None` for a scan of a string supplied directly.
    pub file: Option<String>,
    /// The inline reason that allowed the site, if any.  `Some` only for an
    /// allowed occurrence; a violation never has one.
    pub allowance: Option<String>,
}

/// The classification of every candidate in a scanned text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LintReport {
    /// Every candidate, in source order.
    pub occurrences: Vec<FailOpen>,
    /// Candidates the rules justify (a labelled `TRY`, or an inline reason).
    pub allowed: Vec<FailOpen>,
    /// Candidates the rules reject.
    pub violations: Vec<FailOpen>,
}

impl LintReport {
    /// True only when the scan saw text **and** found no violation.  Empty input
    /// is a violation, so an empty scan never reports clean (T11.43.5).
    pub fn is_clean(&self) -> bool {
        self.violations.is_empty() && !self.occurrences.is_empty()
    }
}

/// Markers that show a `TRY`'s possible failure is an observable residual.
const MARKERS: &[&str] = &[
    "premise identity",
    "carrier construction",
    "construction = discovered",
    "construction=discovered",
    "lifted",
];

/// The inline shell allowance marker.  A site is allowed only when this marker
/// is followed by a non-empty reason on the same line (T11.43.5).
const ALLOW_MARKER: &str = "allow-fail-open:";

/// Context recorded for an empty, whitespace-only, unreadable, or absent input.
const EMPTY_INPUT_CONTEXT: &str = "<empty or whitespace-only input>";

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

fn marker_in(text: &str) -> Option<&'static str> {
    MARKERS.iter().copied().find(|marker| text.contains(marker))
}

/// The marker carried by the contiguous comment(s) immediately before `at`.
fn preceding_marker(text: &str, at: usize) -> Option<&'static str> {
    let bytes = text.as_bytes();
    let mut end = at;
    loop {
        while end > 0 && bytes[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if end < 2 || &bytes[end - 2..end] != b"*)" {
            return None;
        }
        let open = text[..end - 2].rfind("(*")?;
        if let Some(marker) = marker_in(&text[open..end]) {
            return Some(marker);
        }
        end = open;
    }
}

/// A `TRY` is allowed only when a marker justifies the residual it may leave.
fn try_allowance(text: &str, at: usize) -> Option<String> {
    if let Some(argument) = guarded_argument(text, at) {
        if let Some(marker) = marker_in(argument) {
            return Some(format!("HOL marker `{marker}` in the guarded tactic"));
        }
    }
    preceding_marker(text, at).map(|marker| format!("HOL marker `{marker}` in the leading comment"))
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

fn shell_allowance(text: &str, at: usize) -> Option<String> {
    let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let line_end = text[at..]
        .find('\n')
        .map(|index| at + index)
        .unwrap_or(text.len());
    allow_reason_in(&text[line_start..line_end])
}

/// The non-empty reason after `# allow-fail-open:` in `line`, if any.
fn allow_reason_in(line: &str) -> Option<String> {
    let comment = line.find('#')?;
    let rest = &line[comment + 1..];
    let marker = rest.find(ALLOW_MARKER)?;
    let reason = rest[marker + ALLOW_MARKER.len()..].trim();
    if reason.is_empty() {
        None
    } else {
        Some(reason.to_string())
    }
}

fn fail_open(text: &str, at: usize, kind: FailOpenKind) -> FailOpen {
    FailOpen {
        kind,
        context: context_at(text, at),
        line: line_of(text, at),
        file: None,
        allowance: None,
    }
}

fn report(
    text: &str,
    positions: &[(usize, FailOpenKind)],
    allow: impl Fn(usize, FailOpenKind) -> Option<String>,
) -> LintReport {
    let mut lint = LintReport::default();
    for &(at, kind) in positions {
        let mut entry = fail_open(text, at, kind);
        match allow(at, kind) {
            Some(reason) if !reason.trim().is_empty() => {
                entry.allowance = Some(reason);
                lint.allowed.push(entry.clone());
            }
            _ => lint.violations.push(entry.clone()),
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
    if text.trim().is_empty() {
        return vec![empty_input(None)];
    }
    hol_positions(text)
        .into_iter()
        .map(|(at, kind)| fail_open(text, at, kind))
        .collect()
}

/// Scan a shell driver for `|| true` and `with _ -> ()`.
pub fn scan_shell(text: &str) -> Vec<FailOpen> {
    if text.trim().is_empty() {
        return vec![empty_input(None)];
    }
    shell_positions(text)
        .into_iter()
        .map(|(at, kind)| fail_open(text, at, kind))
        .collect()
}

fn empty_input(file: Option<&str>) -> FailOpen {
    FailOpen {
        kind: FailOpenKind::EmptyInput,
        context: EMPTY_INPUT_CONTEXT.to_string(),
        line: 1,
        file: file.map(str::to_string),
        allowance: None,
    }
}

fn empty_input_report(file: Option<&str>) -> LintReport {
    let site = empty_input(file);
    LintReport {
        occurrences: vec![site.clone()],
        allowed: Vec::new(),
        violations: vec![site],
    }
}

fn unreadable_report(path: &str, error: &std::io::Error) -> LintReport {
    let site = FailOpen {
        kind: FailOpenKind::EmptyInput,
        context: format!("<unreadable input: {error}>"),
        line: 1,
        file: Some(path.to_string()),
        allowance: None,
    };
    LintReport {
        occurrences: vec![site.clone()],
        allowed: Vec::new(),
        violations: vec![site],
    }
}

/// Classify a HOL Light script's fail-open sites.
///
/// A `TRY` is allowed only when its guarded tactic or the comment immediately
/// before it carries a recorded residual marker.  `FAIL_TAC` and silent catches
/// are always violations.  Empty input is an `EmptyInput` violation.
pub fn lint_hol(text: &str) -> LintReport {
    if text.trim().is_empty() {
        return empty_input_report(None);
    }
    let positions = hol_positions(text);
    report(text, &positions, |at, _| try_allowance(text, at))
}

/// Classify a shell driver's fail-open sites.
///
/// A `|| true` or silent catch is allowed only when the same line carries
/// `# allow-fail-open: <non-empty reason>`.  Empty input is an `EmptyInput`
/// violation.
pub fn lint_shell(text: &str) -> LintReport {
    if text.trim().is_empty() {
        return empty_input_report(None);
    }
    let positions = shell_positions(text);
    report(text, &positions, |at, _| shell_allowance(text, at))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scanner {
    Hol,
    Shell,
    Rust,
}

fn scanner_for(path: &str) -> Scanner {
    if path.ends_with(".ml") {
        Scanner::Hol
    } else if path.ends_with(".sh") || path.ends_with(".bash") {
        Scanner::Shell
    } else if path.ends_with(".rs") {
        Scanner::Rust
    } else {
        // Unknown extensions are read as shell text: that is the conservative
        // choice for a driver-shaped file and never excuses a missing scan.
        Scanner::Shell
    }
}

/// Spans of Rust `//` and (nested) `/* … */` comments.  A spelling inside prose
/// is documentation, not a live fail-open, exactly as for HOL `(* … *)`.
fn rust_comment_spans(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'/') {
            let start = index;
            index += 2;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            spans.push((start, index));
        } else if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
            let start = index;
            let mut depth = 0usize;
            while index + 1 < bytes.len() {
                if bytes[index] == b'/' && bytes[index + 1] == b'*' {
                    depth += 1;
                    index += 2;
                } else if bytes[index] == b'*' && bytes[index + 1] == b'/' {
                    depth = depth.saturating_sub(1);
                    index += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    index += 1;
                }
            }
            spans.push((start, index));
        } else {
            index += 1;
        }
    }
    spans
}

/// Rust fail-open sites.  Only a silent catch is a site: `|| true` in Rust is a
/// closure that returns `true`, not a discarded exit status.
fn rust_positions(text: &str) -> Vec<(usize, FailOpenKind)> {
    let comments = rust_comment_spans(text);
    let mut positions: Vec<(usize, FailOpenKind)> = silent_catch_offsets(text)
        .into_iter()
        .filter(|at| !in_comment(&comments, *at))
        .map(|at| (at, FailOpenKind::SilentCatch))
        .collect();
    positions.sort_by_key(|(at, _)| *at);
    positions
}

fn positions_for(path: &str, text: &str) -> Vec<(usize, FailOpenKind)> {
    match scanner_for(path) {
        Scanner::Hol => hol_positions(text),
        Scanner::Shell => shell_positions(text),
        Scanner::Rust => rust_positions(text),
    }
}

/// Classify one file's fail-open sites.  The file's path is attached to every
/// recorded site so a gate can report `file:line`.
pub fn lint_file(path: &str, text: &str) -> LintReport {
    if text.trim().is_empty() {
        return empty_input_report(Some(path));
    }
    let positions = positions_for(path, text);
    let mut report = match scanner_for(path) {
        Scanner::Hol => report(text, &positions, |at, _| try_allowance(text, at)),
        Scanner::Shell => report(text, &positions, |at, _| shell_allowance(text, at)),
        Scanner::Rust => report(text, &positions, |_, _| None),
    };
    for site in report
        .occurrences
        .iter_mut()
        .chain(report.allowed.iter_mut())
        .chain(report.violations.iter_mut())
    {
        site.file = Some(path.to_string());
    }
    report
}

/// Scan every file and return all occurrences, with `file` attribution.
///
/// An empty path list, an unreadable file, or an empty/whitespace-only file
/// contributes an [`FailOpenKind::EmptyInput`] occurrence: the scan fails closed
/// rather than passing vacuously.
pub fn scan_tree(paths: &[&str]) -> Vec<FailOpen> {
    lint_tree(paths).occurrences
}

/// Classify every file in `paths` and merge the reports.  See [`scan_tree`] for
/// the empty/unreadable-input rule.
pub fn lint_tree(paths: &[&str]) -> LintReport {
    if paths.is_empty() {
        return empty_input_report(None);
    }
    let mut merged = LintReport::default();
    for path in paths {
        let report = match std::fs::read_to_string(path) {
            Ok(text) => lint_file(path, &text),
            Err(error) => unreadable_report(path, &error),
        };
        merged.occurrences.extend(report.occurrences);
        merged.allowed.extend(report.allowed);
        merged.violations.extend(report.violations);
    }
    merged
}
