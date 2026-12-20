//! Native Rust port of `dev/todo_tracker/tracker.py` (T11.131.7e).
//!
//! Standalone exhaustive TODO tracker (development-only). Observes TODO.md and
//! repository receipts; writes only to its own state/exports.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::dev_todo_tracker_parser as census_parser;
use crate::tools::dev_todo_tracker_parser::{Census, Duplicate, Item, Row};
use crate::tools::dev_todo_tracker_review as review;
use crate::tools::dev_todo_tracker_storage as storage;
use crate::tools::dev_todo_tracker_storage::{Db, SqlVal};
use crate::tools::py_json::{self, ParseOptions, J};

pub const SCHEMA_VERSION: i64 = 2;

const CLOSED_STATUSES: &[&str] = &[
    "completed_with_evidence",
    "duplicate",
    "superseded",
    "standing",
];

const AUDIT_DISPOSITIONS: &[&str] = &[
    "open",
    "in_progress",
    "partial",
    "blocked",
    "completed_with_evidence",
    "historically_complete_unverified",
    "stale",
    "regressed",
    "superseded",
    "standing",
];

fn next_action(status: &str) -> &'static str {
    match status {
        "open" => "begin requirement",
        "in_progress" => "resume in-progress requirement",
        "partial" => "complete the remaining work",
        "blocked" => "clear the recorded blocker",
        "stale" => "re-audit after the text change",
        "regressed" => "re-verify after the regression",
        "duplicate" => "reconcile with the canonical item",
        "superseded" => "no action; superseded",
        "standing" => "standing obligation; observe only",
        "completed_with_evidence" => "",
        "historically_complete_unverified" => {
            "verify the acceptance criteria and record the verification; a pointer is not verification"
        }
        "unaudited" => "audit requirement",
        _ => "",
    }
}

fn default_repo_root() -> PathBuf {
    if let Ok(value) = std::env::var("TEKMERION_REPO_ROOT") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if manifest.is_dir() {
        manifest
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }
}

fn default_module_dir() -> PathBuf {
    default_repo_root().join("dev/todo_tracker")
}

fn resolve_path(raw: &str) -> PathBuf {
    let path = Path::new(raw);
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    fs::canonicalize(&absolute).unwrap_or(absolute)
}

fn resolve_repo_dir(raw: &str) -> PathBuf {
    let path = resolve_path(raw);
    fs::canonicalize(&path).unwrap_or(path)
}

// ---------------------------------------------------------------------------
// Mechanical tick lint
// ---------------------------------------------------------------------------

fn strip_leading_spaces_tabs(line: &str) -> &str {
    line.trim_start_matches([' ', '\t'])
}

fn split_opening_emphasis(text: &str) -> (&str, &str) {
    if let Some(rest) = text.strip_prefix("**") {
        ("**", rest)
    } else if let Some(rest) = text.strip_prefix('*') {
        ("*", rest)
    } else if let Some(rest) = text.strip_prefix("__") {
        ("__", rest)
    } else if let Some(rest) = text.strip_prefix('_') {
        ("_", rest)
    } else {
        ("", text)
    }
}

fn split_closing_emphasis(text: &str) -> (&str, &str) {
    if let Some(rest) = text.strip_prefix("**") {
        ("**", rest)
    } else if let Some(rest) = text.strip_prefix('*') {
        ("*", rest)
    } else if let Some(rest) = text.strip_prefix("__") {
        ("__", rest)
    } else if let Some(rest) = text.strip_prefix('_') {
        ("_", rest)
    } else {
        ("", text)
    }
}

fn lookahead_ok(text: &str, chars: &str, allow_end: bool) -> bool {
    match text.chars().next() {
        None => allow_end,
        Some(ch) => chars.contains(ch),
    }
}

fn has_partial_marker(text: &str) -> bool {
    text.lines().any(|line| {
        let line = strip_leading_spaces_tabs(line);
        let (_, rest) = split_opening_emphasis(line);
        if rest.len() < 7 || !rest[..7].eq_ignore_ascii_case("partial") {
            return false;
        }
        let after = &rest[7..];
        let (_, remainder) = split_closing_emphasis(after);
        lookahead_ok(remainder, " \t:\u{2014}\u{2013},.", true)
    })
}

fn has_done_marker(text: &str) -> bool {
    text.lines().any(|line| {
        let line = strip_leading_spaces_tabs(line);
        let (_, rest) = split_opening_emphasis(line);
        if rest.len() < 4 || !rest[..4].eq_ignore_ascii_case("done") {
            return false;
        }
        let after = &rest[4..];
        let (_, remainder) = split_closing_emphasis(after);
        lookahead_ok(remainder, " \t:\u{2014}\u{2013},.;(", true)
    })
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn emphasis_verdict_anywhere(line: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let words = ["done", "verified", "completed"];
    for i in 0..chars.len() {
        let markers: &[&str] = if chars[i] == '*' {
            if i + 1 < chars.len() && chars[i + 1] == '*' {
                &["**", "*"]
            } else {
                &["*"]
            }
        } else if chars[i] == '_' {
            if i + 1 < chars.len() && chars[i + 1] == '_' {
                &["__", "_"]
            } else {
                &["_"]
            }
        } else {
            continue;
        };
        for marker in markers {
            let mlen = marker.chars().count();
            if i + mlen > chars.len() {
                continue;
            }
            let after_marker: String = chars[i + mlen..].iter().collect();
            let lower = after_marker.to_lowercase();
            for word in words {
                if lower.starts_with(word) {
                    let after_word: String = after_marker[word.len()..].to_string();
                    // optional closing emphasis: try present (2,1/ __, _) and absent
                    let mut possibilities: Vec<String> = Vec::new();
                    let (_, rem) = split_closing_emphasis(&after_word);
                    if rem.len() != after_word.len() {
                        possibilities.push(rem.to_string());
                    }
                    possibilities.push(after_word.clone());
                    for candidate in possibilities {
                        if lookahead_ok(&candidate, " \t:\u{2014}\u{2013},.;(", true) {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

fn substring_verdict_colon(line: &str) -> bool {
    let lower = line.to_lowercase();
    lower.contains("done:") || lower.contains("verified:") || lower.contains("completed:")
}

fn word_and_year(line: &str) -> bool {
    let lower = line.to_lowercase();
    for word in ["done", "verified", "completed"] {
        let mut start = 0usize;
        while let Some(pos) = lower[start..].find(word) {
            let abs = start + pos + word.len();
            let rest = &lower[abs..];
            let ws_bytes: usize = rest
                .chars()
                .take_while(|c| c.is_whitespace())
                .map(char::len_utf8)
                .sum();
            if ws_bytes > 0 {
                let after_ws = &rest[ws_bytes..];
                let digits: String = after_ws
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if digits.len() == 4 {
                    return true;
                }
            }
            start = abs;
            if start >= lower.len() {
                break;
            }
        }
    }
    false
}

fn has_verdict_evidence(text: &str) -> bool {
    text.lines().any(|line| {
        let stripped = strip_leading_spaces_tabs(line);
        let (_, rest) = split_opening_emphasis(stripped);
        let lower = rest.to_lowercase();
        for word in ["done", "verified", "completed"] {
            if lower.starts_with(word) {
                let remainder = &rest[word.len()..];
                let boundary = match remainder.chars().next() {
                    None => true,
                    Some(ch) => !is_word_char(ch),
                };
                if boundary {
                    return true;
                }
            }
        }
        emphasis_verdict_anywhere(line) || substring_verdict_colon(line) || word_and_year(line)
    })
}

fn parse_remaining_number(text: &str) -> Option<(usize, i64, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    // Find case-insensitive "remaining"
    let lower: String = text.to_lowercase();
    let mut search_byte = 0usize;
    while let Some(rel) = lower[search_byte..].find("remaining") {
        let byte_pos = search_byte + rel;
        // Convert byte pos to char index: build prefix char map lazily
        let char_start = lower[..byte_pos].chars().count();
        let mut idx = char_start + "remaining".chars().count();
        while idx < n && chars[idx].is_whitespace() {
            idx += 1;
        }
        let mut stars = 0usize;
        while stars < 2 && idx + stars < n && chars[idx + stars] == '*' {
            stars += 1;
        }
        // Greedy but must leave number; try star counts descending.
        let mut parsed = None;
        for s in (0..=stars).rev() {
            let start = idx + s;
            if start >= n || !chars[start].is_ascii_digit() {
                continue;
            }
            // Try comma-thousands first
            let mut end = start;
            let mut first_len = 0usize;
            while end < n && chars[end].is_ascii_digit() && first_len < 3 {
                first_len += 1;
                end += 1;
            }
            // continue digits beyond 3 for fallback
            let mut first_end = start;
            while first_end < n && chars[first_end].is_ascii_digit() {
                first_end += 1;
            }
            let mut best_comma: Option<(usize, String)> = None;
            if first_len >= 1 && first_len <= 3 {
                let mut comma_end = start + first_len;
                let mut groups = 0usize;
                while comma_end + 3 < n + 1
                    && comma_end < n
                    && chars[comma_end] == ','
                    && comma_end + 3 < n + 1
                    && comma_end + 3 <= n
                    && chars[comma_end + 1..(comma_end + 4).min(n)]
                        .iter()
                        .all(|c| c.is_ascii_digit())
                    && comma_end + 4 <= n
                {
                    let digits_ok = chars[comma_end + 1..comma_end + 4]
                        .iter()
                        .all(|c| c.is_ascii_digit());
                    if !digits_ok {
                        break;
                    }
                    comma_end += 4;
                    groups += 1;
                }
                if groups > 0 {
                    let next_is_digit = comma_end < n && chars[comma_end].is_ascii_digit();
                    if !next_is_digit {
                        let token: String = chars[start..comma_end].iter().collect();
                        best_comma = Some((comma_end, token));
                    }
                }
            }
            let (num_end, token) = match best_comma {
                Some((end, token)) => (end, token),
                None => {
                    if first_end > start {
                        (
                            first_end,
                            chars[start..first_end].iter().collect::<String>(),
                        )
                    } else {
                        continue;
                    }
                }
            };
            let mut end = num_end;
            let mut trailing = 0usize;
            while trailing < 2 && end < n && chars[end] == '*' {
                trailing += 1;
                end += 1;
            }
            let declared: i64 = token.replace(',', "").parse().unwrap_or(0);
            parsed = Some((end, declared, char_start));
            break;
        }
        if let Some(found) = parsed {
            return Some(found);
        }
        search_byte = byte_pos + "remaining".len();
        if search_byte >= lower.len() {
            break;
        }
    }
    None
}

fn remaining_count_mismatch(text: &str) -> Option<String> {
    let (end_idx, declared, _) = parse_remaining_number(text)?;
    let chars: Vec<char> = text.chars().collect();
    let rest: String = chars[end_idx..].iter().collect();
    // Find first (...) with no nested parens
    let rchars: Vec<char> = rest.chars().collect();
    let mut content: Option<String> = None;
    for i in 0..rchars.len() {
        if rchars[i] != '(' {
            continue;
        }
        let mut j = i + 1;
        let mut ok = false;
        while j < rchars.len() {
            if rchars[j] == ')' {
                ok = true;
                break;
            }
            if rchars[j] == '(' {
                break;
            }
            j += 1;
        }
        if ok {
            let s: String = rchars[i + 1..j].iter().collect();
            content = Some(s);
            break;
        }
    }
    let content = content?;
    let numbers = integers(&content);
    if numbers.len() != 2 {
        return None;
    }
    let total = numbers[0] + numbers[1];
    if total != declared {
        return Some(format!(
            "remaining {} but the parenthetical lists {} + {} = {}",
            declared, numbers[0], numbers[1], total
        ));
    }
    None
}

fn integers(text: &str) -> Vec<i64> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < n {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        // try comma-thousands: 1-3 digits then (,ddd)+ not followed by digit
        let start = i;
        let mut j = i;
        while j < n && chars[j].is_ascii_digit() && j - start < 3 {
            j += 1;
        }
        let first_len = j - start;
        let mut matched: Option<usize> = None;
        if first_len >= 1 {
            let mut k = j;
            let mut groups = 0usize;
            while k < n
                && chars[k] == ','
                && k + 3 < n
                && chars[k + 1].is_ascii_digit()
                && chars[k + 2].is_ascii_digit()
                && chars[k + 3].is_ascii_digit()
            {
                k += 4;
                groups += 1;
            }
            if groups > 0 {
                // backtrack groups if next char is digit
                let mut kk = k;
                while kk > j {
                    let next_digit = kk < n && chars[kk].is_ascii_digit();
                    if !next_digit {
                        matched = Some(kk);
                        break;
                    }
                    kk -= 4;
                }
            }
        }
        if let Some(end) = matched {
            let token: String = chars[start..end].iter().collect();
            out.push(token.replace(',', "").parse().unwrap_or(0));
            i = end;
        } else {
            let mut end = start;
            while end < n && chars[end].is_ascii_digit() {
                end += 1;
            }
            let token: String = chars[start..end].iter().collect();
            out.push(token.parse().unwrap_or(0));
            i = end;
        }
    }
    out
}

fn lint_census(census: &Census) -> Vec<J> {
    let mut violations: Vec<J> = Vec::new();
    let push = |violations: &mut Vec<J>, item: &Item, reason: &str, detail: String| {
        violations.push(J::obj(vec![
            ("id", J::str(item.id.clone())),
            ("reason", J::str(reason)),
            ("line", J::int(item.line_start as i64)),
            ("title", J::str(item.title.clone())),
            ("detail", J::str(detail)),
        ]));
    };
    for item in &census.items {
        if item.kind != "checkbox" {
            continue;
        }
        let checkbox = item.checkbox.as_deref().unwrap_or("");
        if checkbox == " " && has_done_marker(&item.text) {
            push(
                &mut violations,
                item,
                "open-with-done",
                "checkbox is open but a note line begins with a Done marker".into(),
            );
        }
        if let Some(mismatch) = remaining_count_mismatch(&item.text) {
            push(&mut violations, item, "count-disagreement", mismatch);
        }
        if checkbox != "x" {
            continue;
        }
        if has_partial_marker(&item.text) {
            push(
                &mut violations,
                item,
                "ticked-partial",
                "checkbox is [x] but a note line begins with a Partial marker".into(),
            );
        }
        if !census_parser::has_acceptance(&item.text) && !has_verdict_evidence(&item.text) {
            push(
                &mut violations,
                item,
                "ticked-without-verdict",
                "checkbox is [x] with no *Acceptance:* clause and no Done/Verified/Completed line"
                    .into(),
            );
        }
    }
    violations
}

fn lint_payload(census: &Census) -> J {
    let violations = lint_census(census);
    let mut by_reason: BTreeMap<String, i64> = BTreeMap::new();
    for violation in &violations {
        let reason = violation
            .get("reason")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        *by_reason.entry(reason).or_insert(0) += 1;
    }
    J::obj(vec![
        ("count", J::int(violations.len() as i64)),
        (
            "by_reason",
            J::Obj(by_reason.into_iter().map(|(k, v)| (k, J::int(v))).collect()),
        ),
        ("violations", J::arr(violations)),
    ])
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn dump_json(value: &J) -> String {
    format!("{}\n", value.dumps_pretty(2, true, false))
}

fn j_truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Int(v)) => *v != 0,
        Some(J::UInt(v)) => *v != 0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        Some(J::Float(f)) => *f != 0.0,
        _ => true,
    }
}

fn row_str(row: &Row, key: &str) -> String {
    match row.get(key) {
        Some(J::Str(text)) => text.clone(),
        Some(J::Null) | None => String::new(),
        Some(other) => other.py_str(),
    }
}

fn row_bool(row: &Row, key: &str) -> bool {
    j_truthy(row.get(key))
}

fn row_i64(row: &Row, key: &str) -> i64 {
    row.get(key).and_then(J::as_i64).unwrap_or(0)
}

fn row_strings(row: &Row, key: &str) -> Vec<String> {
    match row.get(key) {
        Some(J::Arr(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

fn opt_str_j(value: Option<&String>) -> J {
    value.map(|v| J::str(v.clone())).unwrap_or(J::Null)
}

fn row_to_j(row: &Row) -> J {
    J::Obj(row.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

fn git_revision(repo: &Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "HEAD"])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.is_empty() {
                "local".into()
            } else {
                text
            }
        }
        _ => "local".into(),
    }
}

fn rel_str(repo: &Path, path: &Path) -> String {
    match path.strip_prefix(repo) {
        Ok(rel) => rel.to_string_lossy().into_owned(),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn prose_summary(db: &Db) -> Result<J, String> {
    let get = |key: &str| -> Result<i64, String> {
        let value = storage::get_meta(db, key, Some("0"))?.unwrap_or_else(|| "0".into());
        Ok(value.trim().parse::<i64>().unwrap_or(0))
    };
    Ok(J::obj(vec![
        ("blocks_total", J::int(get("prose_blocks_total")?)),
        ("captured", J::int(get("prose_captured")?)),
        ("classified", J::int(get("prose_classified")?)),
        ("unaccounted", J::int(get("prose_unaccounted")?)),
        ("informational", J::int(get("prose_informational")?)),
        ("actionable", J::int(get("prose_actionable")?)),
        (
            "uncertain_actionable",
            J::int(get("prose_uncertain_actionable")?),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// Evidence pointers
// ---------------------------------------------------------------------------

fn token_matches(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric()
                    || chars[i] == '.'
                    || chars[i] == '_'
                    || chars[i] == '-')
            {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            tokens.push(token.trim_end_matches(['.', '-', '_']).to_string());
        } else {
            i += 1;
        }
    }
    tokens
}

fn evidence_cue(line: &str) -> bool {
    // Same vocabulary as EVIDENCE_CUE_RE.
    let mut token = String::new();
    let mut finish = |token: &mut String, matched: &mut bool| {
        if token.is_empty() {
            return;
        }
        let lower = token.to_lowercase();
        if matches!(
            lower.as_str(),
            "todo"
                | "requirement"
                | "requirements"
                | "item"
                | "items"
                | "task"
                | "tasks"
                | "acceptance"
                | "done"
                | "closed"
                | "outstanding"
                | "blocked"
                | "partial"
                | "superseded"
                | "regressed"
                | "status"
        ) || lower.starts_with("complet")
            || lower.starts_with("resolv")
            || lower.starts_with("verif")
        {
            *matched = true;
        }
        token.clear();
    };
    let mut matched = false;
    for ch in line.chars() {
        if is_word_char(ch) {
            token.push(ch);
        } else {
            finish(&mut token, &mut matched);
            if matched {
                return true;
            }
        }
    }
    finish(&mut token, &mut matched);
    matched
}

fn collect_files_sorted(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.is_file() {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    files
}

fn build_evidence_index(
    repo: &Path,
    candidate_ids: &BTreeSet<String>,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut index: BTreeMap<String, BTreeSet<String>> = candidate_ids
        .iter()
        .map(|id| (id.clone(), BTreeSet::new()))
        .collect();
    let receipts = repo.join("research/receipts");
    if receipts.is_dir() {
        for path in collect_files_sorted(&receipts) {
            let rel = rel_str(repo, &path);
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let text = String::from_utf8_lossy(&bytes);
            let mut in_fence = false;
            for (lineno, line) in crate::tools::gov_util::splitlines_py(&text)
                .into_iter()
                .enumerate()
            {
                let lineno = lineno + 1;
                let stripped = line.trim_start();
                if stripped.starts_with("```") || stripped.starts_with("~~~") {
                    in_fence = !in_fence;
                    continue;
                }
                if in_fence || stripped.starts_with('|') {
                    continue;
                }
                if !evidence_cue(line) {
                    continue;
                }
                for token in token_matches(line) {
                    if let Some(entry) = index.get_mut(&token) {
                        entry.insert(format!("{rel}:{lineno}"));
                    }
                }
            }
        }
    }
    if let Ok(output) = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["log", "--all", "--format=%h%x09%s"])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in crate::tools::gov_util::splitlines_py(&text) {
                let (sha, subject) = match line.split_once('\t') {
                    Some((sha, subject)) => (sha, subject),
                    None => (line, ""),
                };
                for token in token_matches(subject) {
                    if let Some(entry) = index.get_mut(&token) {
                        entry.insert(format!("commit:{sha}:{subject}"));
                    }
                }
            }
        }
    }
    let mut result: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (key, values) in index {
        if !values.is_empty() {
            let mut sorted: Vec<String> = values.into_iter().collect();
            sorted.sort();
            sorted.truncate(5);
            result.insert(key, sorted);
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// Status derivation
// ---------------------------------------------------------------------------

fn blank_flags() -> Row {
    let mut row = Row::new();
    row.insert("historical_marked_complete".into(), J::bool(false));
    row.insert("evidence_located".into(), J::bool(false));
    row.insert("acceptance_verified".into(), J::bool(false));
    row.insert("verification_note".into(), J::str(""));
    row
}

fn derive_initial(item: &Item, evidence: &BTreeMap<String, Vec<String>>) -> Row {
    let mut row = Row::new();
    if item.duplicate_of.is_some() {
        row.insert("status".into(), J::str("duplicate"));
        row.insert("disposition".into(), J::str("duplicate"));
        row.insert("evidence".into(), J::Arr(Vec::new()));
        row.insert("blocker".into(), J::str(""));
        row.insert("next_action".into(), J::str(next_action("duplicate")));
        row.extend(blank_flags());
        return row;
    }
    if item.kind != "checkbox" {
        row.insert("status".into(), J::str("unaudited"));
        row.insert("disposition".into(), J::str("unaudited"));
        row.insert("evidence".into(), J::Arr(Vec::new()));
        row.insert("blocker".into(), J::str(""));
        row.insert("next_action".into(), J::str(next_action("unaudited")));
        row.extend(blank_flags());
        return row;
    }
    if item.checkbox.as_deref() == Some("x") {
        let pointers = item
            .original_id
            .as_ref()
            .and_then(|id| evidence.get(id))
            .cloned()
            .unwrap_or_default();
        row.insert("status".into(), J::str("historically_complete_unverified"));
        row.insert(
            "disposition".into(),
            J::str("historically_complete_unverified"),
        );
        row.insert(
            "evidence".into(),
            J::Arr(pointers.iter().map(|s| J::str(s.clone())).collect()),
        );
        row.insert("blocker".into(), J::str(""));
        row.insert(
            "next_action".into(),
            J::str(next_action("historically_complete_unverified")),
        );
        row.insert("historical_marked_complete".into(), J::bool(true));
        row.insert("evidence_located".into(), J::bool(!pointers.is_empty()));
        row.insert("acceptance_verified".into(), J::bool(false));
        row.insert("verification_note".into(), J::str(""));
        return row;
    }
    let status = match item.checkbox.as_deref() {
        Some("~") => "in_progress",
        Some("!") => "blocked",
        _ => "open",
    };
    let blocker = if status == "blocked" {
        let extracted = census_parser::extract_blocker(&item.text);
        if extracted.is_empty() {
            "blocked by TODO.md state".to_string()
        } else {
            extracted
        }
    } else {
        String::new()
    };
    row.insert("status".into(), J::str(status));
    row.insert("disposition".into(), J::str(status));
    row.insert("evidence".into(), J::Arr(Vec::new()));
    row.insert("blocker".into(), J::str(blocker));
    row.insert("next_action".into(), J::str(next_action(status)));
    row.extend(blank_flags());
    row
}

fn get_or<'a>(old: &'a Row, key: &str, default: &'a J) -> J {
    old.get(key).cloned().unwrap_or_else(|| default.clone())
}

fn get_bool_or(old: &Row, key: &str, default: bool) -> bool {
    match old.get(key) {
        Some(value) => j_truthy(Some(value)),
        None => default,
    }
}

fn get_arr_or(old: &Row, key: &str, default: &J) -> J {
    match old.get(key) {
        Some(J::Arr(_)) => old.get(key).cloned().unwrap(),
        Some(_) => default.clone(),
        None => default.clone(),
    }
}

fn row_for(item: &Item, derived: &Row, revision: &str, old_opt: Option<&Row>) -> Row {
    let empty = Row::new();
    let old = old_opt.unwrap_or(&empty);
    let mut locked = row_bool(old, "status_locked");
    let derived_status = derived
        .get("status")
        .cloned()
        .unwrap_or(J::str("unaudited"));
    let derived_evidence = derived
        .get("evidence")
        .cloned()
        .unwrap_or_else(|| J::Arr(Vec::new()));
    let derived_blocker = derived.get("blocker").cloned().unwrap_or(J::str(""));
    let derived_next = derived.get("next_action").cloned().unwrap_or(J::str(""));
    let derived_disposition = derived
        .get("disposition")
        .cloned()
        .unwrap_or(J::str("unaudited"));
    let mut status = old.get("status").cloned().unwrap_or(derived_status.clone());
    let mut evidence = get_arr_or(old, "evidence", &derived_evidence);
    let mut blocker = old
        .get("blocker")
        .cloned()
        .unwrap_or(derived_blocker.clone());
    let mut next = old
        .get("next_action")
        .cloned()
        .unwrap_or(derived_next.clone());
    let mut disposition = old
        .get("disposition")
        .cloned()
        .unwrap_or(derived_disposition.clone());
    let mut audited = row_bool(old, "audited");
    let mut audit_note = old.get("audit_note").cloned().unwrap_or(J::str(""));
    let old_audited_at = old.get("audited_at_revision").cloned().unwrap_or(J::Null);
    let mut audited_at = if audited {
        old_audited_at.clone()
    } else {
        J::Null
    };
    let derived_hist = derived
        .get("historical_marked_complete")
        .and_then(J::as_bool)
        .unwrap_or(false);
    let derived_located = derived
        .get("evidence_located")
        .and_then(J::as_bool)
        .unwrap_or(false);
    let derived_verified = derived
        .get("acceptance_verified")
        .and_then(J::as_bool)
        .unwrap_or(false);
    let mut historical = get_bool_or(old, "historical_marked_complete", derived_hist);
    let mut located = get_bool_or(old, "evidence_located", derived_located);
    let mut verified = get_bool_or(old, "acceptance_verified", derived_verified);
    let mut verification_note = old.get("verification_note").cloned().unwrap_or(J::str(""));
    let checkbox = item.checkbox.clone();
    if checkbox.as_deref() != Some("x") {
        historical = false;
    } else if old.get("checkbox").and_then(J::as_str).map(str::to_string) != checkbox || !audited {
        historical = true;
    }
    let has_old = old_opt.is_some();
    if has_old {
        let digest_changed = old.get("requirement_digest").and_then(J::as_str)
            != Some(item.requirement_digest.as_str());
        let checkbox_changed =
            old.get("checkbox").and_then(J::as_str).map(str::to_string) != checkbox;
        if digest_changed || checkbox_changed {
            audited = false;
            audit_note = J::str("");
            audited_at = J::Null;
            locked = false;
            verified = false;
            verification_note = J::str("");
            located = false;
        }
        let reset = (row_bool(old, "removed") || checkbox_changed) && !locked;
        if reset {
            status = derived_status.clone();
            evidence = derived_evidence.clone();
            blocker = derived_blocker.clone();
            historical = derived_hist;
            located = derived_located;
        }
        let item_kind_checkbox = item.kind == "checkbox";
        if item_kind_checkbox && !audited && !locked {
            disposition = derived_disposition.clone();
        }
        let old_status = old.get("status").and_then(J::as_str).unwrap_or("");
        if digest_changed && storage::COMPLETED_STATUSES.contains(&old_status) && !locked {
            status = J::str("stale");
        }
        if !audited {
            if old_status == "duplicate"
                && item.duplicate_of.as_deref() != old.get("duplicate_of").and_then(J::as_str)
                && !locked
            {
                status = derived_status.clone();
                evidence = derived_evidence.clone();
                blocker = derived_blocker.clone();
            }
            if storage::HISTORICAL_UNVERIFIED.contains(&old_status)
                && checkbox.as_deref() == Some("x")
                && !verified
                && !locked
            {
                status = J::str("historically_complete_unverified");
            }
        }
        if status.as_str() == Some("completed_with_evidence") && !verified {
            status = J::str(if checkbox.as_deref() == Some("x") {
                "historically_complete_unverified"
            } else {
                "open"
            });
        }
        if status.as_str() == Some("blocked") && row_str_from_j(&blocker).is_empty() {
            blocker = derived_blocker.clone();
        }
        if status.as_str() == Some("historically_complete_unverified") && !audited {
            next = J::str(next_action("historically_complete_unverified"));
        }
        if row_str_from_j(&next).is_empty() {
            let status_text = status.as_str().unwrap_or("");
            next = J::str(next_action(status_text));
        }
    }
    let evidence_located = located || row_strings_from_j(&evidence).len() > 0;
    let mut row = Row::new();
    row.insert("id".into(), J::str(item.id.clone()));
    row.insert("original_id".into(), opt_str_j(item.original_id.as_ref()));
    row.insert("kind".into(), J::str(item.kind.clone()));
    row.insert("section_slug".into(), J::str(item.section_slug.clone()));
    row.insert("section_path".into(), J::str(item.section_path.clone()));
    row.insert("heading".into(), J::str(item.heading.clone()));
    row.insert("document_order".into(), J::int(item.document_order));
    row.insert("line_start".into(), J::int(item.line_start as i64));
    row.insert("line_end".into(), J::int(item.line_end as i64));
    row.insert("indent".into(), J::int(item.indent as i64));
    row.insert("checkbox".into(), opt_str_j(item.checkbox.as_ref()));
    row.insert("text".into(), J::str(item.text.clone()));
    row.insert("title".into(), J::str(item.title.clone()));
    row.insert("acceptance".into(), J::str(item.acceptance.clone()));
    row.insert(
        "requirement_digest".into(),
        J::str(item.requirement_digest.clone()),
    );
    row.insert("status".into(), status);
    row.insert("disposition".into(), disposition);
    row.insert(
        "dependencies".into(),
        J::arr(
            item.dependencies
                .iter()
                .map(|d| J::str(d.clone()))
                .collect(),
        ),
    );
    row.insert("parent_id".into(), opt_str_j(item.parent_id.as_ref()));
    row.insert("duplicate_of".into(), opt_str_j(item.duplicate_of.as_ref()));
    row.insert("uncertain".into(), J::bool(item.uncertain));
    let removed = if row_bool(old, "removed") {
        false
    } else {
        item.removed
    };
    row.insert("removed".into(), J::bool(removed));
    row.insert("evidence".into(), evidence);
    row.insert("blocker".into(), blocker);
    row.insert("next_action".into(), next);
    row.insert("status_locked".into(), J::bool(locked));
    row.insert("audited".into(), J::bool(audited));
    row.insert("audit_note".into(), audit_note);
    row.insert(
        "audit_revision".into(),
        old.get("audit_revision").cloned().unwrap_or(J::Null),
    );
    row.insert("audited_at_revision".into(), audited_at);
    row.insert(
        "created_revision".into(),
        old.get("created_revision")
            .cloned()
            .unwrap_or_else(|| J::str(revision)),
    );
    row.insert("updated_revision".into(), J::str(revision));
    row.insert("historical_marked_complete".into(), J::bool(historical));
    row.insert("evidence_located".into(), J::bool(evidence_located));
    row.insert("acceptance_verified".into(), J::bool(verified));
    row.insert("verification_note".into(), verification_note);
    row
}

fn row_str_from_j(value: &J) -> String {
    match value {
        J::Str(text) => text.clone(),
        J::Null => String::new(),
        other => other.py_str(),
    }
}

fn row_strings_from_j(value: &J) -> Vec<String> {
    match value {
        J::Arr(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Synchronisation
// ---------------------------------------------------------------------------

fn new_reconcile_result(census: &Census, renames: &[(String, String)]) -> Row {
    let mut result = Row::new();
    for key in [
        "added",
        "removed",
        "revived",
        "text_changed",
        "acceptance_changed",
        "checkbox_changed",
        "reordered",
        "split",
        "merge",
    ] {
        result.insert(key.into(), J::Arr(Vec::new()));
    }
    result.insert(
        "duplicates".into(),
        J::arr(
            census
                .duplicates
                .iter()
                .map(|d| {
                    J::obj(vec![
                        ("id", J::str(d.id.clone())),
                        ("duplicate_of", J::str(d.duplicate_of.clone())),
                        ("kind", J::str(d.kind.clone())),
                        (
                            "original_id",
                            d.original_id.clone().map(J::str).unwrap_or(J::Null),
                        ),
                        ("line", J::int(d.line as i64)),
                    ])
                })
                .collect(),
        ),
    );
    result.insert("unchanged".into(), J::int(0));
    result.insert(
        "renamed".into(),
        J::arr(
            renames
                .iter()
                .map(|(a, b)| J::arr(vec![J::str(a.clone()), J::str(b.clone())]))
                .collect(),
        ),
    );
    result
}

fn push_result(result: &mut Row, key: &str, value: J) {
    if let Some(J::Arr(items)) = result.get_mut(key) {
        items.push(value);
    }
}

fn item_to_row(item: &Item) -> Row {
    let mut row = Row::new();
    row.insert("id".into(), J::str(item.id.clone()));
    row.insert("original_id".into(), opt_str_j(item.original_id.as_ref()));
    row.insert("kind".into(), J::str(item.kind.clone()));
    row.insert("section_slug".into(), J::str(item.section_slug.clone()));
    row.insert("section_path".into(), J::str(item.section_path.clone()));
    row.insert("heading".into(), J::str(item.heading.clone()));
    row.insert("document_order".into(), J::int(item.document_order));
    row.insert("line_start".into(), J::int(item.line_start as i64));
    row.insert("line_end".into(), J::int(item.line_end as i64));
    row.insert("indent".into(), J::int(item.indent as i64));
    row.insert("checkbox".into(), opt_str_j(item.checkbox.as_ref()));
    row.insert("text".into(), J::str(item.text.clone()));
    row.insert("title".into(), J::str(item.title.clone()));
    row.insert("acceptance".into(), J::str(item.acceptance.clone()));
    row.insert(
        "requirement_digest".into(),
        J::str(item.requirement_digest.clone()),
    );
    row.insert("status".into(), J::str("unaudited"));
    row.insert("disposition".into(), J::str("unaudited"));
    row.insert(
        "dependencies".into(),
        J::arr(
            item.dependencies
                .iter()
                .map(|d| J::str(d.clone()))
                .collect(),
        ),
    );
    row.insert("parent_id".into(), opt_str_j(item.parent_id.as_ref()));
    row.insert("duplicate_of".into(), opt_str_j(item.duplicate_of.as_ref()));
    row.insert("uncertain".into(), J::bool(item.uncertain));
    row.insert("removed".into(), J::bool(item.removed));
    row.insert("evidence".into(), J::Arr(Vec::new()));
    row.insert("blocker".into(), J::str(""));
    row.insert("next_action".into(), J::str(""));
    row.insert("status_locked".into(), J::bool(false));
    row.insert("audited".into(), J::bool(false));
    row.insert("audit_note".into(), J::str(""));
    row.insert("audit_revision".into(), J::Null);
    row.insert("audited_at_revision".into(), J::Null);
    row.insert("created_revision".into(), J::Null);
    row.insert("updated_revision".into(), J::Null);
    row.insert("historical_marked_complete".into(), J::bool(false));
    row.insert("evidence_located".into(), J::bool(false));
    row.insert("acceptance_verified".into(), J::bool(false));
    row.insert("verification_note".into(), J::str(""));
    row
}

fn section_to_row(section: &census_parser::Section) -> Row {
    let mut row = Row::new();
    row.insert("slug".into(), J::str(section.slug.clone()));
    row.insert("heading".into(), J::str(section.heading.clone()));
    row.insert("path".into(), J::str(section.path.clone()));
    row.insert("level".into(), J::int(section.level as i64));
    row.insert("line".into(), J::int(section.line as i64));
    row
}

fn sync_census(
    db: &Db,
    census: &Census,
    revision: &str,
    evidence_index: &BTreeMap<String, Vec<String>>,
    id_mappings: &[(String, String)],
    duplicate_reviews: Option<&[Row]>,
    prose_reviews: Option<&[Row]>,
) -> Result<Row, String> {
    let mut result = new_reconcile_result(census, id_mappings);
    let existing_items = storage::list_requirements(db, true)?;
    let mut existing: BTreeMap<String, Row> = BTreeMap::new();
    for item in &existing_items {
        existing.insert(row_str(item, "id"), item.clone());
    }
    db.with_transaction(|db| {
        for (old_id, new_id) in id_mappings.iter() {
            if existing.contains_key(old_id) && !existing.contains_key(new_id) {
                if storage::rename_requirement(db, old_id, new_id)? {
                    if let Some(mut row) = existing.remove(old_id) {
                        row.insert("id".into(), J::str(new_id.clone()));
                        existing.insert(new_id.clone(), row);
                    }
                }
            }
        }
        for (order, section) in census.sections.iter().enumerate() {
            storage::save_section(db, &section_to_row(section), order as i64)?;
        }
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for item in &census.items {
            seen.insert(item.id.clone());
            let derived = derive_initial(item, evidence_index);
            let old = existing.get(&item.id).cloned();
            if old.is_none() {
                push_result(&mut result, "added", J::str(item.id.clone()));
                let mut snap = Row::new();
                snap.insert("id".into(), J::str(item.id.clone()));
                storage::history_add(db, &item.id, revision, "added", &row_to_j(&snap))?;
            } else {
                let old = old.as_ref().unwrap();
                if row_bool(old, "removed") {
                    push_result(&mut result, "revived", J::str(item.id.clone()));
                    let mut snap = Row::new();
                    snap.insert("id".into(), J::str(item.id.clone()));
                    storage::history_add(db, &item.id, revision, "revived", &row_to_j(&snap))?;
                }
                let changed = old.get("requirement_digest").and_then(J::as_str)
                    != Some(item.requirement_digest.as_str());
                if changed {
                    let kind = if old.get("acceptance").and_then(J::as_str)
                        != Some(item.acceptance.as_str())
                    {
                        "acceptance_changed"
                    } else {
                        "text_changed"
                    };
                    push_result(&mut result, kind, J::str(item.id.clone()));
                    let mut snap = Row::new();
                    snap.insert("id".into(), J::str(item.id.clone()));
                    snap.insert("text".into(), J::str(item.text.clone()));
                    snap.insert("acceptance".into(), J::str(item.acceptance.clone()));
                    storage::history_add(db, &item.id, revision, kind, &row_to_j(&snap))?;
                }
                let old_checkbox = old.get("checkbox").and_then(J::as_str).map(str::to_string);
                if old_checkbox.as_deref() != item.checkbox.as_deref() {
                    push_result(&mut result, "checkbox_changed", J::str(item.id.clone()));
                    let mut snap = Row::new();
                    snap.insert("id".into(), J::str(item.id.clone()));
                    snap.insert(
                        "checkbox".into(),
                        item.checkbox.clone().map(J::str).unwrap_or(J::Null),
                    );
                    storage::history_add(
                        db,
                        &item.id,
                        revision,
                        "checkbox_changed",
                        &row_to_j(&snap),
                    )?;
                }
                if old.get("document_order").and_then(J::as_i64) != Some(item.document_order) {
                    push_result(&mut result, "reordered", J::str(item.id.clone()));
                }
                if !changed
                    && old_checkbox.as_deref() == item.checkbox.as_deref()
                    && !row_bool(old, "removed")
                {
                    let unchanged = result.get("unchanged").and_then(J::as_i64).unwrap_or(0) + 1;
                    result.insert("unchanged".into(), J::int(unchanged));
                }
            }
            let row = row_for(item, &derived, revision, old.as_ref());
            storage::upsert_requirement(db, &row)?;
        }
        let current_ids: BTreeSet<String> =
            census.items.iter().map(|item| item.id.clone()).collect();
        for old in &existing_items {
            let old_id = row_str(old, "id");
            if !current_ids.contains(&old_id) && !row_bool(old, "removed") {
                storage::mark_removed(db, &old_id, revision)?;
                let mut snap = Row::new();
                snap.insert("id".into(), J::str(old_id.clone()));
                storage::history_add(db, &old_id, revision, "removed", &row_to_j(&snap))?;
                push_result(&mut result, "removed", J::str(old_id));
            }
        }
        let added_ids: Vec<String> = match result.get("added") {
            Some(J::Arr(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        let mut added_rows: Vec<Option<Row>> = Vec::new();
        for rid in &added_ids {
            added_rows.push(storage::get_requirement(db, rid)?);
        }
        let removed_ids: Vec<String> = match result.get("removed") {
            Some(J::Arr(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        };
        for rid in &removed_ids {
            if let Some(old) = existing.get(rid) {
                let old_norm = census_parser::normalize(&row_str(old, "text"));
                if old_norm.chars().count() < 40 {
                    continue;
                }
                let old_prefix: String = old_norm.chars().take(120).collect();
                for item in added_rows.iter().flatten() {
                    let new_norm = census_parser::normalize(&row_str(item, "text"));
                    let new_prefix: String = new_norm.chars().take(120).collect();
                    if !old_prefix.is_empty() && new_norm.contains(&old_prefix) {
                        push_result(
                            &mut result,
                            "merge",
                            J::obj(vec![
                                ("from", J::str(rid.clone())),
                                ("to", J::str(row_str(item, "id"))),
                            ]),
                        );
                    } else if !new_prefix.is_empty() && old_norm.contains(&new_prefix) {
                        push_result(
                            &mut result,
                            "split",
                            J::obj(vec![
                                ("from", J::str(rid.clone())),
                                ("to", J::str(row_str(item, "id"))),
                            ]),
                        );
                    }
                }
            }
        }
        let meta = [
            ("revision", revision.to_string()),
            ("todo_digest", census.todo_digest.clone()),
            ("todo_path", census.todo_path.clone()),
            ("prose_blocks_total", census.prose_blocks_total.to_string()),
            ("prose_captured", census.prose_captured.to_string()),
            ("schema_version", SCHEMA_VERSION.to_string()),
        ];
        for (key, value) in meta {
            storage::set_meta(db, key, Some(&value))?;
        }
        if let Some(reviews) = prose_reviews {
            for row in reviews {
                storage::prose_review_upsert(db, row)?;
            }
            let counts = storage::prose_review_counts(db)?;
            let get = |key: &str| counts.get(key).cloned().unwrap_or(J::int(0));
            storage::set_meta(db, "prose_classified", Some(&get("classified").py_str()))?;
            storage::set_meta(db, "prose_unaccounted", Some(&get("unaccounted").py_str()))?;
            let by_class = counts.get("by_classification");
            let class_count = |name: &str| {
                by_class
                    .and_then(|v| v.get(name))
                    .map(J::py_str)
                    .unwrap_or_else(|| "0".into())
            };
            storage::set_meta(
                db,
                "prose_informational",
                Some(&class_count("informational")),
            )?;
            storage::set_meta(db, "prose_actionable", Some(&class_count("actionable")))?;
            storage::set_meta(
                db,
                "prose_uncertain_actionable",
                Some(&class_count("uncertain-actionable")),
            )?;
        }
        if let Some(reviews) = duplicate_reviews {
            for row in reviews {
                storage::duplicate_review_upsert(db, row)?;
            }
        }
        Ok(())
    })?;
    Ok(result)
}

fn cursor_position(item: Option<&Row>) -> J {
    let Some(item) = item else {
        return J::Null;
    };
    J::obj(vec![
        ("id", item.get("id").cloned().unwrap_or(J::Null)),
        (
            "original_id",
            item.get("original_id").cloned().unwrap_or(J::Null),
        ),
        (
            "line_start",
            item.get("line_start").cloned().unwrap_or(J::Null),
        ),
        (
            "section_path",
            item.get("section_path").cloned().unwrap_or(J::Null),
        ),
        ("status", item.get("status").cloned().unwrap_or(J::Null)),
        ("title", item.get("title").cloned().unwrap_or(J::Null)),
        (
            "next_action",
            item.get("next_action").cloned().unwrap_or(J::Null),
        ),
        (
            "dependencies",
            item.get("dependencies").cloned().unwrap_or(J::Null),
        ),
        (
            "document_order",
            item.get("document_order").cloned().unwrap_or(J::Null),
        ),
    ])
}

fn compute_cursors(db: &Db) -> Result<Row, String> {
    let items: Vec<Row> = storage::list_requirements(db, false)?
        .into_iter()
        .filter(|item| !row_bool(item, "removed"))
        .collect();
    let mut by_id: BTreeMap<String, Row> = BTreeMap::new();
    for item in &items {
        by_id.insert(row_str(item, "id"), item.clone());
    }
    // Preserve insertion order for manual deferrals (later entries override).
    let mut manual: Vec<(String, Row)> = Vec::new();
    for deferral in storage::defer_list(db, false)? {
        let rid = row_str(&deferral, "requirement_id");
        if let Some(existing) = manual.iter_mut().find(|(id, _)| *id == rid) {
            existing.1 = deferral;
        } else {
            manual.push((rid, deferral));
        }
    }
    let manual_map: BTreeMap<String, Row> = manual.iter().cloned().collect();
    let mut deferrals: Vec<J> = Vec::new();
    let mut execution: Option<Row> = None;
    for item in &items {
        let status = row_str(item, "status");
        let rid = row_str(item, "id");
        if status == "blocked" {
            let blocker = row_str(item, "blocker");
            deferrals.push(J::obj(vec![
                ("id", J::str(rid)),
                ("reason", J::str("blocked")),
                (
                    "detail",
                    J::str(if blocker.is_empty() {
                        "recorded blocker".to_string()
                    } else {
                        blocker
                    }),
                ),
            ]));
            continue;
        }
        if !storage::EXECUTABLE_STATUSES.contains(&status.as_str()) {
            continue;
        }
        if let Some(deferral) = manual_map.get(&rid) {
            deferrals.push(J::obj(vec![
                ("id", J::str(rid)),
                ("reason", J::str("manual")),
                ("detail", J::str(row_str(deferral, "reason"))),
            ]));
            continue;
        }
        let mut unmet: Vec<String> = Vec::new();
        for dep in row_strings(item, "dependencies") {
            if let Some(dep_item) = by_id.get(&dep) {
                let dep_status = row_str(dep_item, "status");
                if !CLOSED_STATUSES.contains(&dep_status.as_str()) {
                    unmet.push(format!("{dep}={dep_status}"));
                }
            }
        }
        if !unmet.is_empty() {
            deferrals.push(J::obj(vec![
                ("id", J::str(rid)),
                ("reason", J::str("dependency")),
                ("detail", J::str(unmet.join(", "))),
            ]));
            continue;
        }
        execution = Some(item.clone());
        break;
    }
    let reported: BTreeSet<String> = deferrals
        .iter()
        .filter_map(|d| d.get("id").and_then(J::as_str).map(str::to_string))
        .collect();
    for (rid, deferral) in &manual {
        if !reported.contains(rid) {
            deferrals.push(J::obj(vec![
                ("id", J::str(rid.clone())),
                ("reason", J::str("manual")),
                ("detail", J::str(row_str(deferral, "reason"))),
            ]));
        }
    }
    let audit_cursor = items
        .iter()
        .find(|item| !row_bool(item, "audited"))
        .cloned();
    let earliest_outstanding = items
        .iter()
        .find(|item| storage::OUTSTANDING_STATUSES.contains(&row_str(item, "status").as_str()))
        .cloned();
    let next = execution
        .as_ref()
        .map(|item| row_str(item, "next_action"))
        .unwrap_or_default();
    let mut cursors = Row::new();
    cursors.insert(
        "audit_cursor".into(),
        audit_cursor.map(|r| row_to_j(&r)).unwrap_or(J::Null),
    );
    cursors.insert(
        "execution_cursor".into(),
        execution.map(|r| row_to_j(&r)).unwrap_or(J::Null),
    );
    cursors.insert(
        "earliest_outstanding".into(),
        earliest_outstanding
            .map(|r| row_to_j(&r))
            .unwrap_or(J::Null),
    );
    cursors.insert("deferrals".into(), J::Arr(deferrals));
    cursors.insert(
        "manual_deferrals".into(),
        J::Arr(manual.iter().map(|(_, row)| row_to_j(row)).collect()),
    );
    cursors.insert("next_action".into(), J::str(next));
    Ok(cursors)
}

fn cursor_j_to_row(value: Option<&J>) -> Option<Row> {
    match value {
        Some(J::Obj(members)) => {
            let mut row = Row::new();
            for (k, v) in members {
                row.insert(k.clone(), v.clone());
            }
            Some(row)
        }
        _ => None,
    }
}

fn persist_cursors(db: &Db, cursors: &Row) -> Result<(), String> {
    db.with_transaction(|db| {
        for key in ["audit_cursor", "execution_cursor"] {
            let _value = match cursors.get(key).and_then(|v| cursor_j_to_row(Some(v))) {
                Some(row) => row_str(&row, "id"),
                None => String::new(),
            };
            {
                let id = cursors
                    .get(key)
                    .and_then(|v| cursor_j_to_row(Some(v)))
                    .map(|row| row_str(&row, "id"))
                    .unwrap_or_default();
                if id.is_empty() {
                    storage::set_meta(db, key, None)?;
                } else {
                    storage::set_meta(db, key, Some(&id))?;
                }
            }
        }
        Ok(())
    })
}

fn status_payload(db: &Db, cursors: &Row) -> Result<J, String> {
    let execution = cursor_j_to_row(cursors.get("execution_cursor"));
    let audit = cursor_j_to_row(cursors.get("audit_cursor"));
    let current = execution.clone().or(audit.clone());
    let revision =
        storage::get_meta(db, "revision", Some("local"))?.unwrap_or_else(|| "local".into());
    let todo_path =
        storage::get_meta(db, "todo_path", Some("TODO.md"))?.unwrap_or_else(|| "TODO.md".into());
    let todo_digest = storage::get_meta(db, "todo_digest", Some(""))?.unwrap_or_default();
    let counts = storage::summary_counts(db, false)?;
    let historical = storage::historical_counts(db)?;
    let duplicates_review = storage::duplicate_review_counts(db)?;
    let removed = storage::list_requirements(db, true)?
        .into_iter()
        .filter(|item| row_bool(item, "removed"))
        .count() as i64;
    let prose = prose_summary(db)?;
    let earliest = cursor_j_to_row(cursors.get("earliest_outstanding"));
    let last_audited =
        storage::get_meta(db, "last_audited_revision", Some(""))?.unwrap_or_default();
    let consistency = storage::consistency_check(db)?;
    Ok(J::obj(vec![
        ("schema", J::int(SCHEMA_VERSION)),
        ("revision", J::str(revision)),
        ("todo_path", J::str(todo_path)),
        ("todo_digest", J::str(todo_digest)),
        ("counts", counts),
        ("historical", historical.clone()),
        ("historical_evidence", historical),
        ("duplicates_review", duplicates_review),
        ("removed", J::int(removed)),
        ("prose", prose),
        ("audit_cursor", cursor_position(audit.as_ref())),
        ("execution_cursor", cursor_position(execution.as_ref())),
        (
            "current_document_position",
            cursor_position(current.as_ref()),
        ),
        ("earliest_outstanding", cursor_position(earliest.as_ref())),
        (
            "next_executable_action",
            J::str(
                execution
                    .as_ref()
                    .map(|row| row_str(row, "next_action"))
                    .unwrap_or_default(),
            ),
        ),
        ("last_audited_revision", J::str(last_audited)),
        (
            "deferrals",
            cursors
                .get("deferrals")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new())),
        ),
        ("consistency_issues", J::arr(consistency)),
        ("benchmark_or_assurance_counts", J::Null),
    ]))
}

// ---------------------------------------------------------------------------
// Exports and report
// ---------------------------------------------------------------------------

fn write_json_file(out_dir: &Path, name: &str, payload: &J) -> Result<PathBuf, String> {
    fs::create_dir_all(out_dir)
        .map_err(|error| format!("cannot create {}: {error}", out_dir.display()))?;
    let path = out_dir.join(name);
    fs::write(&path, dump_json(payload))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(path)
}

fn export_inventory(db: &Db, out_dir: &Path, cursors: &Row) -> Result<PathBuf, String> {
    let items = storage::list_requirements(db, true)?;
    let meta_keys = [
        "revision",
        "todo_path",
        "todo_digest",
        "last_audited_revision",
        "schema_version",
        "prose_blocks_total",
        "prose_captured",
        "prose_classified",
        "prose_unaccounted",
        "prose_informational",
        "prose_actionable",
        "prose_uncertain_actionable",
    ];
    let mut meta = BTreeMap::new();
    for key in meta_keys {
        let value = storage::get_meta(db, key, Some(""))?.unwrap_or_default();
        meta.insert(key.to_string(), J::str(value));
    }
    let removed = items
        .iter()
        .filter(|item| row_bool(item, "removed"))
        .count() as i64;
    let revision =
        storage::get_meta(db, "revision", Some("local"))?.unwrap_or_else(|| "local".into());
    let todo_path =
        storage::get_meta(db, "todo_path", Some("TODO.md"))?.unwrap_or_else(|| "TODO.md".into());
    let todo_digest = storage::get_meta(db, "todo_digest", Some(""))?.unwrap_or_default();
    let historical = storage::historical_counts(db)?;
    let count_items = items
        .iter()
        .map(|item| {
            J::Obj(
                storage::FIELDS
                    .iter()
                    .map(|field| {
                        (
                            (*field).to_string(),
                            item.get(*field).cloned().unwrap_or(J::Null),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let meta_obj = J::Obj(meta.into_iter().collect());
    let sections = db.query("SELECT * FROM sections ORDER BY document_order", &[])?;
    let prose_review = storage::prose_review_list(db)?;
    let duplicate_review = storage::duplicate_review_list(db)?;
    let payload = J::obj(vec![
        ("schema", J::int(SCHEMA_VERSION)),
        ("revision", J::str(revision)),
        ("todo_path", J::str(todo_path)),
        ("todo_digest", J::str(todo_digest)),
        ("counts", storage::summary_counts(db, false)?),
        ("historical", historical.clone()),
        ("historical_evidence", historical),
        ("removed", J::int(removed)),
        ("prose", prose_summary(db)?),
        ("duplicates_review", storage::duplicate_review_counts(db)?),
        ("meta", meta_obj),
        (
            "cursors",
            J::obj(vec![
                (
                    "audit_cursor",
                    cursor_position(cursor_j_to_row(cursors.get("audit_cursor")).as_ref()),
                ),
                (
                    "execution_cursor",
                    cursor_position(cursor_j_to_row(cursors.get("execution_cursor")).as_ref()),
                ),
                (
                    "earliest_outstanding",
                    cursor_position(cursor_j_to_row(cursors.get("earliest_outstanding")).as_ref()),
                ),
            ]),
        ),
        (
            "sections",
            J::arr(sections.into_iter().map(|r| row_to_j(&r)).collect()),
        ),
        ("items", J::Arr(count_items)),
        (
            "prose_review",
            J::arr(prose_review.iter().map(row_to_j).collect()),
        ),
        (
            "duplicate_review",
            J::arr(duplicate_review.iter().map(row_to_j).collect()),
        ),
    ]);
    write_json_file(out_dir, "inventory.json", &payload)
}

fn export_ledger(db: &Db, out_dir: &Path) -> Result<PathBuf, String> {
    let items = storage::list_requirements(db, true)?;
    let mut order: BTreeMap<String, i64> = BTreeMap::new();
    for item in &items {
        order.insert(row_str(item, "id"), row_i64(item, "document_order"));
    }
    let mut attempts = storage::attempt_list(db, None)?;
    attempts.sort_by_key(|a| {
        (
            order
                .get(&row_str(a, "requirement_id"))
                .copied()
                .unwrap_or(1_000_000_000),
            row_i64(a, "attempt_no"),
        )
    });
    let item_rows: Vec<J> = items
        .iter()
        .map(|item| {
            let fields = [
                "id",
                "original_id",
                "kind",
                "removed",
                "status",
                "disposition",
                "evidence",
                "blocker",
                "next_action",
                "audited",
                "audit_note",
                "audit_revision",
            ];
            J::Obj(
                fields
                    .iter()
                    .map(|field| {
                        (
                            (*field).to_string(),
                            item.get(*field).cloned().unwrap_or(J::Null),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let attempt_rows: Vec<J> = attempts
        .iter()
        .map(|a| {
            let fields = [
                "requirement_id",
                "attempt_no",
                "start_revision",
                "end_revision",
                "action",
                "result",
                "tests",
                "evidence",
                "remaining",
                "blocker",
                "next_action",
            ];
            let mut map: BTreeMap<String, J> = fields
                .iter()
                .map(|field| {
                    (
                        (*field).to_string(),
                        a.get(*field).cloned().unwrap_or(J::Null),
                    )
                })
                .collect();
            let closed = match a.get("closed_at") {
                Some(J::Str(text)) => !text.is_empty(),
                _ => false,
            };
            map.insert("closed".into(), J::bool(closed));
            J::Obj(map.into_iter().collect())
        })
        .collect();
    let revision =
        storage::get_meta(db, "revision", Some("local"))?.unwrap_or_else(|| "local".into());
    let todo_digest = storage::get_meta(db, "todo_digest", Some(""))?.unwrap_or_default();
    let historical = storage::historical_counts(db)?;
    let payload = J::obj(vec![
        ("schema", J::int(SCHEMA_VERSION)),
        ("revision", J::str(revision)),
        ("todo_digest", J::str(todo_digest)),
        ("counts", storage::summary_counts(db, false)?),
        ("historical", historical),
        ("items", J::Arr(item_rows)),
        ("attempts", J::Arr(attempt_rows)),
    ]);
    write_json_file(out_dir, "ledger.json", &payload)
}

fn export_continuation(db: &Db, cursors: &Row, out_dir: &Path) -> Result<PathBuf, String> {
    let execution = cursor_j_to_row(cursors.get("execution_cursor"));
    let audit = cursor_j_to_row(cursors.get("audit_cursor"));
    let current = execution.clone().or(audit.clone());
    let revision =
        storage::get_meta(db, "revision", Some("local"))?.unwrap_or_else(|| "local".into());
    let todo_digest = storage::get_meta(db, "todo_digest", Some(""))?.unwrap_or_default();
    let last_audited =
        storage::get_meta(db, "last_audited_revision", Some(""))?.unwrap_or_default();
    let earliest = cursor_j_to_row(cursors.get("earliest_outstanding"));
    let current_doc = J::obj(vec![
        (
            "line_start",
            current
                .as_ref()
                .and_then(|r| r.get("line_start"))
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "section_path",
            current
                .as_ref()
                .and_then(|r| r.get("section_path"))
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "document_order",
            current
                .as_ref()
                .and_then(|r| r.get("document_order"))
                .cloned()
                .unwrap_or(J::Null),
        ),
    ]);
    let open_attempts: Vec<J> = storage::attempt_list(db, None)?
        .iter()
        .filter(|a| match a.get("closed_at") {
            Some(J::Str(text)) => text.is_empty(),
            _ => true,
        })
        .map(|a| {
            let fields = [
                "requirement_id",
                "attempt_no",
                "action",
                "result",
                "next_action",
            ];
            J::Obj(
                fields
                    .iter()
                    .map(|field| {
                        (
                            (*field).to_string(),
                            a.get(*field).cloned().unwrap_or(J::Null),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let payload = J::obj(vec![
        ("schema", J::int(SCHEMA_VERSION)),
        ("revision", J::str(revision)),
        ("todo_digest", J::str(todo_digest)),
        ("audit_cursor", cursor_position(audit.as_ref())),
        ("execution_cursor", cursor_position(execution.as_ref())),
        ("current_requirement", cursor_position(current.as_ref())),
        ("current_document_position", current_doc),
        ("earliest_outstanding", cursor_position(earliest.as_ref())),
        (
            "next_executable_action",
            J::str(
                execution
                    .as_ref()
                    .map(|row| row_str(row, "next_action"))
                    .unwrap_or_default(),
            ),
        ),
        ("last_audited_revision", J::str(last_audited)),
        (
            "deferrals",
            cursors
                .get("deferrals")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new())),
        ),
        ("open_attempts", J::Arr(open_attempts)),
    ]);
    write_json_file(out_dir, "continuation.json", &payload)
}

fn export_all(db: &Db, cursors: &Row, out_dir: &Path) -> Result<(), String> {
    export_inventory(db, out_dir, cursors)?;
    export_ledger(db, out_dir)?;
    export_continuation(db, cursors, out_dir)?;
    fs::create_dir_all(out_dir)
        .map_err(|error| format!("cannot create {}: {error}", out_dir.display()))?;
    fs::write(out_dir.join("report.md"), build_report(db, cursors)?)
        .map_err(|error| format!("cannot write report.md: {error}"))?;
    let prose_rows = storage::prose_review_list(db)?;
    if !prose_rows.is_empty() {
        let total = storage::get_meta(db, "prose_blocks_total", Some("0"))?
            .unwrap_or_else(|| "0".into())
            .parse::<usize>()
            .unwrap_or(0);
        review::write_prose_review(&out_dir.join("prose-review.md"), &prose_rows, total)?;
    }
    let duplicate_rows = storage::duplicate_review_list(db)?;
    review::write_duplicates_review(&out_dir.join("duplicates-review.md"), &duplicate_rows)?;
    Ok(())
}

fn build_report(db: &Db, cursors: &Row) -> Result<String, String> {
    let status = status_payload(db, cursors)?;
    let counts = status.get("counts").cloned().unwrap_or(J::Null);
    let st = counts.get("statuses").cloned().unwrap_or(J::Null);
    let hist = status.get("historical").cloned().unwrap_or(J::Null);
    let prose = status.get("prose").cloned().unwrap_or(J::Null);
    let execution = cursor_j_to_row(cursors.get("execution_cursor"));
    let audit = cursor_j_to_row(cursors.get("audit_cursor"));
    let current = execution.clone().or(audit.clone());
    let outstanding: Vec<Row> = storage::list_requirements(db, false)?
        .into_iter()
        .filter(|item| storage::OUTSTANDING_STATUSES.contains(&row_str(item, "status").as_str()))
        .collect();
    let get_int = |v: &J, key: &str| v.get(key).and_then(J::as_i64).unwrap_or(0);
    let todo_path = status.get("todo_path").and_then(J::as_str).unwrap_or("");
    let revision = status.get("revision").and_then(J::as_str).unwrap_or("");
    let todo_digest = status.get("todo_digest").and_then(J::as_str).unwrap_or("");
    let removed = get_int(&status, "removed");
    let mut lines: Vec<String> = vec![
        "# TODO tracker — outstanding-work report".into(),
        String::new(),
        format!("Source: `{todo_path}`  "),
        format!("Revision: `{revision}`  "),
        format!("TODO digest: `sha256:{todo_digest}`"),
        String::new(),
        "This report is produced by the standalone instrument in `dev/todo_tracker/`.".into(),
        "It counts administrative requirements; it does not compute or certify benchmark,".into(),
        "coverage or assurance statistics, and it never declares a kernel verdict.".into(),
        String::new(),
        "## Exact counts".into(),
        String::new(),
        "| Metric | Count |".into(),
        "|---|---:|".into(),
        format!(
            "| Total actionable (current) | {} |",
            get_int(&counts, "total")
        ),
        format!(
            "| Checkbox items | {} |",
            counts
                .get("by_kind")
                .and_then(|v| v.get("checkbox"))
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
        format!(
            "| Numbered requirements | {} |",
            counts
                .get("by_kind")
                .and_then(|v| v.get("numbered"))
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
        format!(
            "| Cue-captured prose items | {} |",
            counts
                .get("by_kind")
                .and_then(|v| v.get("prose"))
                .and_then(J::as_i64)
                .unwrap_or(0)
        ),
        format!("| Removed (historical baseline) | {removed} |"),
        format!("| Audited | {} |", get_int(&counts, "audited")),
        format!("| Unaudited | {} |", get_int(&counts, "unaudited")),
        format!(
            "| Completed and acceptance-verified | {} |",
            get_int(&st, "completed_with_evidence")
        ),
        format!(
            "| Historically complete, unverified | {} |",
            get_int(&st, "historically_complete_unverified")
        ),
        format!("| In progress | {} |", get_int(&st, "in_progress")),
        format!("| Partial | {} |", get_int(&st, "partial")),
        format!("| Open | {} |", get_int(&st, "open")),
        format!("| Blocked | {} |", get_int(&st, "blocked")),
        format!("| Stale | {} |", get_int(&st, "stale")),
        format!("| Regressed | {} |", get_int(&st, "regressed")),
        format!("| Duplicate | {} |", get_int(&st, "duplicate")),
        format!("| Superseded | {} |", get_int(&st, "superseded")),
        format!("| Standing | {} |", get_int(&st, "standing")),
        String::new(),
        "No percentage is reported. Benchmark and assurance counts are separate and are".into(),
        "not derived here. `Audited` counts explicit `audit` records only; parsing a".into(),
        "checkbox is not an audit. Every item starts unaudited.".into(),
        String::new(),
        "## Historical completion evidence states".into(),
        String::new(),
        "These are three separate states.  Only the third counts as verified.".into(),
        String::new(),
        "| State | Count |".into(),
        "|---|---:|".into(),
        format!(
            "| HISTORICALLY_MARKED_COMPLETE (`[x]`) | {} |",
            get_int(&hist, "HISTORICALLY_MARKED_COMPLETE")
        ),
        format!(
            "| SUPPORTING_EVIDENCE_LOCATED (item-ID pointer) | {} |",
            get_int(&hist, "SUPPORTING_EVIDENCE_LOCATED")
        ),
        format!(
            "| ACCEPTANCE_CRITERIA_VERIFIED (checked and recorded) | {} |",
            get_int(&hist, "ACCEPTANCE_CRITERIA_VERIFIED")
        ),
        format!(
            "| Unverified (marked but not acceptance-verified) | {} |",
            get_int(&hist, "unverified")
        ),
        String::new(),
        "A `[x]` tick is a historical marker.  A located item-ID pointer in".into(),
        "`research/receipts/**` or a commit subject is supporting evidence that".into(),
        "something was said; a commit may mention an item and still report failure or".into(),
        "deferral.  Neither is verification.  Only an explicit audit that records the".into(),
        "acceptance check sets `ACCEPTANCE_CRITERIA_VERIFIED`.".into(),
        String::new(),
        "## Prose accounting".into(),
        String::new(),
        format!(
            "- Non-item prose blocks read: {}",
            get_int(&prose, "blocks_total")
        ),
        format!(
            "- Cue-captured prose items: {}",
            get_int(&prose, "captured")
        ),
        format!(
            "- Explicitly classified by the prose review: {}",
            get_int(&prose, "classified")
        ),
        format!(
            "  (informational {}, actionable {},",
            get_int(&prose, "informational"),
            get_int(&prose, "actionable")
        ),
        format!(
            "  uncertain-actionable {})",
            get_int(&prose, "uncertain_actionable")
        ),
        format!("- Unaccounted prose: {}", get_int(&prose, "unaccounted")),
        String::new(),
        "## Cursors".into(),
        String::new(),
    ];
    for (label, key) in [
        ("Audit cursor", "audit_cursor"),
        ("Execution cursor", "execution_cursor"),
        ("Earliest outstanding", "earliest_outstanding"),
    ] {
        let pos = status.get(key).cloned().unwrap_or(J::Null);
        if pos.is_null() {
            lines.push(format!("- {label}: none"));
        } else {
            let id = pos.get("id").and_then(J::as_str).unwrap_or("");
            let line_start = pos.get("line_start").and_then(J::as_i64).unwrap_or(0);
            let status_text = pos.get("status").and_then(J::as_str).unwrap_or("");
            let section_path = pos.get("section_path").and_then(J::as_str).unwrap_or("");
            lines.push(format!(
                "- {label}: `{id}` at line {line_start} — {status_text} — `{section_path}`"
            ));
        }
    }
    match &current {
        Some(cur) => {
            lines.push(format!("- Current requirement: `{}`", row_str(cur, "id")));
            lines.push(format!(
                "- Current document position: line {}",
                row_i64(cur, "line_start")
            ));
        }
        None => {
            lines.push("- Current requirement: none".into());
            lines.push("- Current document position: none".into());
        }
    }
    let next_exec = status
        .get("next_executable_action")
        .and_then(J::as_str)
        .unwrap_or("");
    lines.push(format!(
        "- Next executable action: {}",
        if next_exec.is_empty() {
            "none"
        } else {
            next_exec
        }
    ));
    let last_audited = status
        .get("last_audited_revision")
        .and_then(J::as_str)
        .unwrap_or("");
    lines.push(format!(
        "- Last audited revision: `{}`",
        if last_audited.is_empty() {
            "none"
        } else {
            last_audited
        }
    ));
    let issues_len = status
        .get("consistency_issues")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    lines.push(format!("- Consistency issues: {issues_len}"));
    lines.push(String::new());
    lines.push("## Outstanding items (first 25, document order)".into());
    lines.push(String::new());
    lines.push("| Order | ID | Status | Line | Title |".into());
    lines.push("|---:|---|---|---:|---|".into());
    for item in outstanding.iter().take(25) {
        let title = row_str(item, "title").replace('|', "\\|");
        let title: String = title.chars().take(90).collect();
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} |",
            row_i64(item, "document_order"),
            row_str(item, "id"),
            row_str(item, "status"),
            row_i64(item, "line_start"),
            title
        ));
    }
    if outstanding.len() > 25 {
        lines.push(format!(
            "| … | … | … | … | {} more |",
            outstanding.len() - 25
        ));
    }
    lines.push(String::new());
    lines.push("## Deferrals before the execution cursor".into());
    lines.push(String::new());
    let deferrals = cursors
        .get("deferrals")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    if deferrals.is_empty() {
        lines.push("- none".into());
    } else {
        for deferral in deferrals {
            let id = deferral.get("id").and_then(J::as_str).unwrap_or("");
            let reason = deferral.get("reason").and_then(J::as_str).unwrap_or("");
            let detail = deferral.get("detail").and_then(J::as_str).unwrap_or("");
            lines.push(format!("- `{id}` — {reason}: {detail}"));
        }
    }
    lines.push(String::new());
    lines.push("## Isolation".into());
    lines.push(String::new());
    lines.push(
        "`dev/todo_tracker/` is a development-only observer. Deleting the directory leaves".into(),
    );
    lines.push(
        "`cargo build`, the production tests and the public API unchanged. It may read".into(),
    );
    lines
        .push("receipts but never writes to production paths and never certifies a result.".into());
    lines.push(String::new());
    Ok(lines.join("\n"))
}

// ---------------------------------------------------------------------------
// CLI plumbing
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Args {
    command: String,
    repo: Option<String>,
    todo: Option<String>,
    db: Option<String>,
    out_dir: Option<String>,
    json: bool,
    no_export: bool,
    strict: bool,
    limit: Option<i64>,
    verified: bool,
    status: Option<String>,
    note: String,
    evidence: Vec<String>,
    action: String,
    acceptance_verified: bool,
    result: String,
    tests: String,
    remaining: String,
    blocker: Option<String>,
    next_action: Option<String>,
    open_attempt: bool,
    defer: Option<String>,
    reason: Option<String>,
    write: bool,
    from_path: Option<String>,
    force: bool,
    id: Option<String>,
}

struct Opened {
    repo: PathBuf,
    todo: PathBuf,
    db: Db,
    out_dir: PathBuf,
}

fn resolve_arg_or_cwd(raw: &str) -> PathBuf {
    resolve_path(raw)
}

fn open(args: &Args) -> Result<Opened, String> {
    let repo_raw = args
        .repo
        .clone()
        .unwrap_or_else(|| default_repo_root().to_string_lossy().into_owned());
    let repo = resolve_repo_dir(&repo_raw);
    let todo = match &args.todo {
        Some(value) => resolve_arg_or_cwd(value),
        None => repo.join("TODO.md"),
    };
    let db_path = match &args.db {
        Some(value) => resolve_arg_or_cwd(value),
        None => default_module_dir().join("state.sqlite3"),
    };
    let out_dir = match &args.out_dir {
        Some(value) => resolve_arg_or_cwd(value),
        None => db_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let db = Db::open(&db_path)?;
    storage::init_schema(&db)?;
    Ok(Opened {
        repo,
        todo,
        db,
        out_dir,
    })
}

fn do_scan(opened: &Opened, export: bool) -> Result<(Census, Row, Row), String> {
    let mut census = census_parser::parse_todo(&opened.todo)?;
    census.todo_path = rel_str(&opened.repo, &opened.todo);
    let revision = git_revision(&opened.repo);
    let decisions = review::load_duplicate_decisions(None);
    let (duplicate_reviews, renames) =
        review::apply_duplicate_decisions(&mut census.items, &decisions);
    let mut duplicates: Vec<Duplicate> = Vec::new();
    for item in &census.items {
        if let Some(duplicate_of) = &item.duplicate_of {
            duplicates.push(Duplicate {
                id: item.id.clone(),
                duplicate_of: duplicate_of.clone(),
                kind: item.kind.clone(),
                original_id: item.original_id.clone(),
                line: item.line_start,
            });
        }
    }
    census.duplicates = duplicates;
    let prose_reviews = review::build_prose_reviews(&census.prose_blocks);
    let candidates: BTreeSet<String> = census
        .items
        .iter()
        .filter(|item| {
            item.kind == "checkbox"
                && item.checkbox.as_deref() == Some("x")
                && item.original_id.is_some()
        })
        .filter_map(|item| item.original_id.clone())
        .collect();
    let evidence_index = build_evidence_index(&opened.repo, &candidates)?;
    let result = sync_census(
        &opened.db,
        &census,
        &revision,
        &evidence_index,
        &renames,
        Some(&duplicate_reviews),
        Some(&prose_reviews),
    )?;
    let counts = storage::prose_review_counts(&opened.db)?;
    census.prose_unaccounted = counts.get("unaccounted").and_then(J::as_i64).unwrap_or(0) as usize;
    let cursors = compute_cursors(&opened.db)?;
    persist_cursors(&opened.db, &cursors)?;
    if export {
        export_all(&opened.db, &cursors, &opened.out_dir)?;
    }
    Ok((census, result, cursors))
}

fn human_status(payload: &J) -> String {
    let counts = payload.get("counts").cloned().unwrap_or(J::Null);
    let st = counts.get("statuses").cloned().unwrap_or(J::Null);
    let execution = payload.get("execution_cursor").filter(|v| !v.is_null());
    let audit = payload.get("audit_cursor").filter(|v| !v.is_null());
    let cur = execution.or(audit);
    let get_int = |v: &J, key: &str| v.get(key).and_then(J::as_i64).unwrap_or(0);
    let by_kind = counts.get("by_kind").cloned().unwrap_or(J::Null);
    let revision = payload.get("revision").and_then(J::as_str).unwrap_or("");
    let revision_short: String = revision.chars().take(12).collect();
    let todo_digest = payload.get("todo_digest").and_then(J::as_str).unwrap_or("");
    let historical = payload.get("historical").cloned().unwrap_or(J::Null);
    let prose = payload.get("prose").cloned().unwrap_or(J::Null);
    let mut lines = vec![
        format!("TODO tracker — revision {revision_short}"),
        format!("TODO digest: sha256:{todo_digest}"),
        format!(
            "total actionable: {} (checkbox {}, numbered {}, prose {}); removed historical: {}",
            get_int(&counts, "total"),
            by_kind.get("checkbox").and_then(J::as_i64).unwrap_or(0),
            by_kind.get("numbered").and_then(J::as_i64).unwrap_or(0),
            by_kind.get("prose").and_then(J::as_i64).unwrap_or(0),
            get_int(payload, "removed")
        ),
        format!(
            "audited: {}; unaudited: {}",
            get_int(&counts, "audited"),
            get_int(&counts, "unaudited")
        ),
        format!(
            "open: {}; in progress: {}; partial: {}; blocked: {}",
            get_int(&st, "open"),
            get_int(&st, "in_progress"),
            get_int(&st, "partial"),
            get_int(&st, "blocked")
        ),
        format!(
            "completed and acceptance-verified: {}; historically complete unverified: {}",
            get_int(&st, "completed_with_evidence"),
            get_int(&st, "historically_complete_unverified")
        ),
        format!(
            "historical states: HISTORICALLY_MARKED_COMPLETE {}; SUPPORTING_EVIDENCE_LOCATED {}; ACCEPTANCE_CRITERIA_VERIFIED {}",
            get_int(&historical, "HISTORICALLY_MARKED_COMPLETE"),
            get_int(&historical, "SUPPORTING_EVIDENCE_LOCATED"),
            get_int(&historical, "ACCEPTANCE_CRITERIA_VERIFIED")
        ),
        format!(
            "stale: {}; regressed: {}; duplicate: {}; superseded: {}; standing: {}",
            get_int(&st, "stale"),
            get_int(&st, "regressed"),
            get_int(&st, "duplicate"),
            get_int(&st, "superseded"),
            get_int(&st, "standing")
        ),
        format!(
            "prose blocks: {}; captured: {}; classified: {}; unaccounted: {}",
            get_int(&prose, "blocks_total"),
            get_int(&prose, "captured"),
            get_int(&prose, "classified"),
            get_int(&prose, "unaccounted")
        ),
    ];
    match cur {
        Some(cur) => lines.push(format!(
            "current: {} (line {}, {}) — {}",
            cur.get("id").and_then(J::as_str).unwrap_or(""),
            cur.get("line_start").and_then(J::as_i64).unwrap_or(0),
            cur.get("status").and_then(J::as_str).unwrap_or(""),
            cur.get("section_path").and_then(J::as_str).unwrap_or("")
        )),
        None => lines.push("current: none".into()),
    }
    match payload.get("earliest_outstanding").filter(|v| !v.is_null()) {
        Some(earliest) => lines.push(format!(
            "earliest outstanding: {} (line {}, {})",
            earliest.get("id").and_then(J::as_str).unwrap_or(""),
            earliest.get("line_start").and_then(J::as_i64).unwrap_or(0),
            earliest.get("status").and_then(J::as_str).unwrap_or("")
        )),
        None => lines.push("earliest outstanding: none".into()),
    }
    match payload.get("audit_cursor").filter(|v| !v.is_null()) {
        Some(audit) => lines.push(format!(
            "audit cursor: {} (line {}, {}) — {}",
            audit.get("id").and_then(J::as_str).unwrap_or(""),
            audit.get("line_start").and_then(J::as_i64).unwrap_or(0),
            audit.get("status").and_then(J::as_str).unwrap_or(""),
            audit.get("section_path").and_then(J::as_str).unwrap_or("")
        )),
        None => lines.push("audit cursor: none (all items audited)".into()),
    }
    let next = payload
        .get("next_executable_action")
        .and_then(J::as_str)
        .unwrap_or("");
    lines.push(format!(
        "next executable action: {}",
        if next.is_empty() { "none" } else { next }
    ));
    let last = payload
        .get("last_audited_revision")
        .and_then(J::as_str)
        .unwrap_or("");
    lines.push(format!(
        "last audited revision: {}",
        if last.is_empty() { "none" } else { last }
    ));
    let issues = payload
        .get("consistency_issues")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    lines.push(format!("consistency issues: {issues}"));
    lines.join("\n")
}

fn print_items(items: &[Row], limit: i64) {
    let take = if limit < 0 { 0 } else { limit as usize };
    for item in items.iter().take(take) {
        let title: String = row_str(item, "title").chars().take(80).collect();
        println!(
            "  {:<28} {:<32} line {}: {}",
            row_str(item, "id"),
            row_str(item, "status"),
            row_i64(item, "line_start"),
            title
        );
    }
    if items.len() > take {
        println!("  … {} more", items.len() - take);
    }
}

fn cmd_lint(args: &Args) -> Result<i32, String> {
    let repo_raw = args
        .repo
        .clone()
        .unwrap_or_else(|| default_repo_root().to_string_lossy().into_owned());
    let repo = resolve_repo_dir(&repo_raw);
    let todo = match &args.todo {
        Some(value) => resolve_arg_or_cwd(value),
        None => repo.join("TODO.md"),
    };
    let mut census = census_parser::parse_todo(&todo)?;
    census.todo_path = rel_str(&repo, &todo);
    let decisions = review::load_duplicate_decisions(None);
    review::apply_duplicate_decisions(&mut census.items, &decisions);
    let payload = lint_payload(&census);
    if args.json {
        println!("{}", dump_json(&payload));
    } else {
        let violations = payload
            .get("violations")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        if violations.is_empty() {
            println!("no lint violations");
        } else {
            for violation in violations {
                println!(
                    "{} {}",
                    violation.get("id").and_then(J::as_str).unwrap_or(""),
                    violation.get("reason").and_then(J::as_str).unwrap_or("")
                );
            }
        }
    }
    let count = payload.get("count").and_then(J::as_i64).unwrap_or(0);
    Ok(if count > 0 { 1 } else { 0 })
}

fn cmd_scan(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let (census, result, cursors) = do_scan(&opened, !args.no_export)?;
    let lint = lint_payload(&census);
    if args.json {
        let payload = J::obj(vec![
            ("census", J::Obj(census.counts().into_iter().collect())),
            ("reconcile", row_to_j(&result)),
            (
                "audit_cursor",
                cursor_position(cursor_j_to_row(cursors.get("audit_cursor")).as_ref()),
            ),
            (
                "execution_cursor",
                cursor_position(cursor_j_to_row(cursors.get("execution_cursor")).as_ref()),
            ),
            ("prose_unaccounted", J::int(census.prose_unaccounted as i64)),
            ("lint", lint.clone()),
        ]);
        println!("{}", dump_json(&payload));
    } else {
        let counts = census.counts();
        let total = counts.get("total").and_then(J::as_i64).unwrap_or(0);
        println!(
            "scanned {}: {} items ({} checkbox markers, {}/{} prose captured)",
            census.todo_path,
            total,
            census.checkbox_markers,
            census.prose_captured,
            census.prose_blocks_total
        );
        let arr_len = |key: &str| {
            result
                .get(key)
                .and_then(J::as_arr)
                .map(|a| a.len())
                .unwrap_or(0)
        };
        println!(
            "added {}, removed {}, text changed {}, acceptance changed {}, duplicates {}",
            arr_len("added"),
            arr_len("removed"),
            arr_len("text_changed"),
            arr_len("acceptance_changed"),
            arr_len("duplicates")
        );
        let exec_id = cursor_j_to_row(cursors.get("execution_cursor"))
            .map(|row| row_str(&row, "id"))
            .unwrap_or_else(|| "none".into());
        println!(
            "execution cursor: {}",
            if exec_id.is_empty() {
                "none".into()
            } else {
                exec_id
            }
        );
        let count = lint.get("count").and_then(J::as_i64).unwrap_or(0);
        let mut summary = format!("lint: {count} violation(s)");
        if count > 0 {
            let by_reason = lint.get("by_reason").cloned().unwrap_or(J::Null);
            summary.push_str(&format!(
                "; ticked-partial {}, ticked-without-verdict {}",
                by_reason
                    .get("ticked-partial")
                    .and_then(J::as_i64)
                    .unwrap_or(0),
                by_reason
                    .get("ticked-without-verdict")
                    .and_then(J::as_i64)
                    .unwrap_or(0)
            ));
        }
        println!("{summary}");
    }
    let count = lint.get("count").and_then(J::as_i64).unwrap_or(0);
    Ok(if args.strict && count > 0 { 1 } else { 0 })
}

fn cmd_status(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let cursors = compute_cursors(&opened.db)?;
    persist_cursors(&opened.db, &cursors)?;
    let payload = status_payload(&opened.db, &cursors)?;
    if args.json {
        println!("{}", dump_json(&payload));
    } else {
        println!("{}", human_status(&payload));
    }
    Ok(0)
}

fn cmd_next(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    if let Some(defer) = &args.defer {
        let Some(reason) = &args.reason else {
            eprintln!("error: --defer requires --reason");
            return Ok(2);
        };
        let revision = storage::get_meta(&opened.db, "revision", Some("local"))?
            .unwrap_or_else(|| "local".into());
        storage::defer_add(&opened.db, defer, reason, &revision)?;
    }
    let cursors = compute_cursors(&opened.db)?;
    persist_cursors(&opened.db, &cursors)?;
    let execution = cursor_j_to_row(cursors.get("execution_cursor"));
    let audit = cursor_j_to_row(cursors.get("audit_cursor"));
    let earliest = cursor_j_to_row(cursors.get("earliest_outstanding"));
    let payload = J::obj(vec![
        ("execution_cursor", cursor_position(execution.as_ref())),
        ("audit_cursor", cursor_position(audit.as_ref())),
        ("earliest_outstanding", cursor_position(earliest.as_ref())),
        (
            "next_executable_action",
            J::str(cursors.get("next_action").and_then(J::as_str).unwrap_or("")),
        ),
        (
            "deferrals",
            cursors
                .get("deferrals")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new())),
        ),
    ]);
    if args.json {
        println!("{}", dump_json(&payload));
    } else {
        match &execution {
            Some(cur) => {
                println!(
                    "execution cursor: {} (line {}, {})",
                    row_str(cur, "id"),
                    row_i64(cur, "line_start"),
                    row_str(cur, "status")
                );
                println!("section: {}", row_str(cur, "section_path"));
                let next = payload
                    .get("next_executable_action")
                    .and_then(J::as_str)
                    .unwrap_or("");
                println!(
                    "next action: {}",
                    if next.is_empty() { "none" } else { next }
                );
            }
            None => println!("execution cursor: none (no executable outstanding item)"),
        }
        match &audit {
            Some(cur) => println!(
                "audit cursor: {} (line {}, {})",
                row_str(cur, "id"),
                row_i64(cur, "line_start"),
                row_str(cur, "status")
            ),
            None => println!("audit cursor: none (all items audited)"),
        }
        let deferrals = payload
            .get("deferrals")
            .and_then(J::as_arr)
            .map(|a| a.to_vec())
            .unwrap_or_default();
        println!("deferrals visible: {}", deferrals.len());
        for deferral in deferrals.iter().take(10) {
            println!(
                "  {}: {} — {}",
                deferral.get("id").and_then(J::as_str).unwrap_or(""),
                deferral.get("reason").and_then(J::as_str).unwrap_or(""),
                deferral.get("detail").and_then(J::as_str).unwrap_or("")
            );
        }
        if deferrals.len() > 10 {
            println!("  … {} more", deferrals.len() - 10);
        }
    }
    Ok(0)
}

fn cmd_list(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let list_label = match args.command.as_str() {
        "remaining" => "outstanding",
        "completed" => "completed",
        "blocked" => "blocked",
        "unverified" => "unverified",
        "regressions" => "stale or regressed",
        _ => "",
    };
    let mut items: Vec<Row> = storage::list_requirements(&opened.db, false)?
        .into_iter()
        .filter(|item| {
            let status = row_str(item, "status");
            match args.command.as_str() {
                "remaining" => storage::OUTSTANDING_STATUSES.contains(&status.as_str()),
                "completed" => storage::COMPLETED_STATUSES.contains(&status.as_str()),
                "blocked" => status == "blocked",
                "unverified" => status == "historically_complete_unverified",
                "regressions" => status == "stale" || status == "regressed",
                _ => false,
            }
        })
        .collect();
    if args.command == "completed" && args.verified {
        items.retain(|item| row_str(item, "status") == "completed_with_evidence");
    }
    let limit = args.limit.unwrap_or(20);
    if args.json {
        let fields: Vec<&str> = match args.command.as_str() {
            "completed" => vec!["id", "status", "line_start", "title", "evidence"],
            "blocked" => vec!["id", "status", "line_start", "title", "blocker"],
            _ => vec!["id", "status", "line_start", "title"],
        };
        let rows: Vec<J> = items
            .iter()
            .map(|item| {
                J::Obj(
                    fields
                        .iter()
                        .map(|field| {
                            (
                                (*field).to_string(),
                                item.get(*field).cloned().unwrap_or(J::Null),
                            )
                        })
                        .collect(),
                )
            })
            .collect();
        let payload = J::obj(vec![
            ("count", J::int(items.len() as i64)),
            ("items", J::Arr(rows)),
        ]);
        println!("{}", dump_json(&payload));
    } else {
        println!("{list_label}: {}", items.len());
        if args.command == "blocked" {
            let take = if limit < 0 { 0 } else { limit as usize };
            for item in items.iter().take(take) {
                let blocker = row_str(item, "blocker");
                let display = if blocker.is_empty() {
                    row_str(item, "title").chars().take(80).collect()
                } else {
                    blocker
                };
                println!(
                    "  {:<24} line {}: {}",
                    row_str(item, "id"),
                    row_i64(item, "line_start"),
                    display
                );
            }
            if items.len() > take {
                println!("  … {} more", items.len() - take);
            }
        } else {
            print_items(&items, limit);
        }
    }
    Ok(0)
}

fn cmd_inspect(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let Some(id) = &args.id else {
        eprintln!("todo_tracker: error: the following arguments are required: id");
        return Ok(2);
    };
    let Some(item) = storage::find_requirement(&opened.db, id)? else {
        eprintln!("not found: {id}");
        return Ok(1);
    };
    let attempts = storage::attempt_list(&opened.db, Some(&row_str(&item, "id")))?;
    let history = storage::history_list(&opened.db, &row_str(&item, "id"))?;
    let payload = J::obj(vec![
        ("item", row_to_j(&item)),
        ("attempts", J::arr(attempts.iter().map(row_to_j).collect())),
        ("history", J::arr(history.iter().map(row_to_j).collect())),
    ]);
    if args.json {
        println!("{}", dump_json(&payload));
        return Ok(0);
    }
    println!(
        "{}  {}  ({})",
        row_str(&item, "id"),
        row_str(&item, "status"),
        row_str(&item, "kind")
    );
    println!(
        "line {}  section: {}",
        row_i64(&item, "line_start"),
        row_str(&item, "section_path")
    );
    println!("digest: {}", row_str(&item, "requirement_digest"));
    if row_bool(&item, "historical_marked_complete") || row_bool(&item, "acceptance_verified") {
        let names: Vec<&str> = [
            ("HISTORICALLY_MARKED_COMPLETE", "historical_marked_complete"),
            ("SUPPORTING_EVIDENCE_LOCATED", "evidence_located"),
            ("ACCEPTANCE_CRITERIA_VERIFIED", "acceptance_verified"),
        ]
        .iter()
        .filter(|(_, key)| row_bool(&item, key))
        .map(|(name, _)| *name)
        .collect();
        println!("historical states: {}", names.join(", "));
    }
    let acceptance = row_str(&item, "acceptance");
    println!(
        "acceptance: {}",
        if acceptance.is_empty() {
            "(none)"
        } else {
            &acceptance
        }
    );
    let evidence = row_strings(&item, "evidence");
    println!(
        "evidence: {}",
        if evidence.is_empty() {
            "(none)".to_string()
        } else {
            evidence.join(", ")
        }
    );
    let blocker = row_str(&item, "blocker");
    println!(
        "blocker: {}",
        if blocker.is_empty() {
            "(none)"
        } else {
            &blocker
        }
    );
    let next = row_str(&item, "next_action");
    println!(
        "next action: {}",
        if next.is_empty() { "(none)" } else { &next }
    );
    let text = row_str(&item, "text");
    println!("text:\n  {}", text.replace('\n', "\n  "));
    if !attempts.is_empty() {
        println!("attempts:");
        for attempt in &attempts {
            println!(
                "  #{} {} -> {} (next: {})",
                row_i64(attempt, "attempt_no"),
                row_str(attempt, "action"),
                row_str(attempt, "result"),
                row_str(attempt, "next_action")
            );
        }
    }
    if !history.is_empty() {
        println!("history events: {}", history.len());
    }
    Ok(0)
}

fn cmd_reconcile(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let (census, result, _cursors) = do_scan(&opened, !args.no_export)?;
    if args.json {
        let payload = J::obj(vec![
            ("census", J::Obj(census.counts().into_iter().collect())),
            ("reconcile", row_to_j(&result)),
        ]);
        println!("{}", dump_json(&payload));
    } else {
        println!("reconciliation classifications:");
        for key in [
            "added",
            "removed",
            "revived",
            "text_changed",
            "acceptance_changed",
            "checkbox_changed",
            "reordered",
            "duplicates",
            "split",
            "merge",
        ] {
            let items = result
                .get(key)
                .and_then(J::as_arr)
                .map(|a| a.to_vec())
                .unwrap_or_default();
            println!("  {key}: {}", items.len());
            for entry in items.iter().take(10) {
                println!("    {}", entry.py_repr());
            }
        }
        println!(
            "unchanged: {}",
            result.get("unchanged").and_then(J::as_i64).unwrap_or(0)
        );
    }
    Ok(0)
}

fn open_attempts_payload(db: &Db) -> Result<Vec<J>, String> {
    Ok(storage::attempt_list(db, None)?
        .iter()
        .filter(|a| match a.get("closed_at") {
            Some(J::Str(text)) => text.is_empty(),
            _ => true,
        })
        .map(|a| {
            let fields = [
                "requirement_id",
                "attempt_no",
                "action",
                "result",
                "next_action",
            ];
            J::Obj(
                fields
                    .iter()
                    .map(|field| {
                        (
                            (*field).to_string(),
                            a.get(*field).cloned().unwrap_or(J::Null),
                        )
                    })
                    .collect(),
            )
        })
        .collect())
}

fn cmd_resume(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let cursors = compute_cursors(&opened.db)?;
    persist_cursors(&opened.db, &cursors)?;
    let execution = cursor_j_to_row(cursors.get("execution_cursor"));
    let audit = cursor_j_to_row(cursors.get("audit_cursor"));
    let current = execution.clone().or(audit.clone());
    let earliest = cursor_j_to_row(cursors.get("earliest_outstanding"));
    let revision =
        storage::get_meta(&opened.db, "revision", Some("local"))?.unwrap_or_else(|| "local".into());
    let todo_digest = storage::get_meta(&opened.db, "todo_digest", Some(""))?.unwrap_or_default();
    let last_audited =
        storage::get_meta(&opened.db, "last_audited_revision", Some(""))?.unwrap_or_default();
    let payload = J::obj(vec![
        ("revision", J::str(revision)),
        ("todo_digest", J::str(todo_digest)),
        ("audit_cursor", cursor_position(audit.as_ref())),
        ("execution_cursor", cursor_position(execution.as_ref())),
        ("current_requirement", cursor_position(current.as_ref())),
        ("earliest_outstanding", cursor_position(earliest.as_ref())),
        (
            "next_executable_action",
            J::str(
                execution
                    .as_ref()
                    .map(|row| row_str(row, "next_action"))
                    .unwrap_or_default(),
            ),
        ),
        ("last_audited_revision", J::str(last_audited)),
        (
            "deferrals",
            cursors
                .get("deferrals")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new())),
        ),
        ("open_attempts", J::Arr(open_attempts_payload(&opened.db)?)),
    ]);
    if args.json {
        println!("{}", dump_json(&payload));
        return Ok(0);
    }
    match &current {
        Some(cur) => {
            println!(
                "resume at {} (line {}, {})",
                row_str(cur, "id"),
                row_i64(cur, "line_start"),
                row_str(cur, "status")
            );
            println!("section: {}", row_str(cur, "section_path"));
            let next = payload
                .get("next_executable_action")
                .and_then(J::as_str)
                .unwrap_or("");
            println!(
                "next action: {}",
                if next.is_empty() { "none" } else { next }
            );
        }
        None => println!("nothing to resume: no outstanding executable item"),
    }
    let attempts = payload
        .get("open_attempts")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    if !attempts.is_empty() {
        println!("open attempts:");
        for a in attempts {
            println!(
                "  {} #{}: {} (next: {})",
                a.get("requirement_id").and_then(J::as_str).unwrap_or(""),
                a.get("attempt_no").and_then(J::as_i64).unwrap_or(0),
                a.get("action").and_then(J::as_str).unwrap_or(""),
                a.get("next_action").and_then(J::as_str).unwrap_or("")
            );
        }
    }
    let deferrals_len = payload
        .get("deferrals")
        .and_then(J::as_arr)
        .map(|a| a.len())
        .unwrap_or(0);
    println!("deferrals visible: {deferrals_len}");
    Ok(0)
}

fn cmd_report(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let cursors = compute_cursors(&opened.db)?;
    let text = build_report(&opened.db, &cursors)?;
    if args.write {
        fs::create_dir_all(&opened.out_dir)
            .map_err(|error| format!("cannot create {}: {error}", opened.out_dir.display()))?;
        fs::write(opened.out_dir.join("report.md"), &text)
            .map_err(|error| format!("cannot write report.md: {error}"))?;
    }
    if args.json {
        let payload = status_payload(&opened.db, &cursors)?;
        println!("{}", dump_json(&payload));
    } else {
        println!("{text}");
    }
    Ok(0)
}

fn cmd_audit(args: &Args) -> Result<i32, String> {
    let opened = open(args)?;
    let revision = git_revision(&opened.repo);
    let Some(status) = &args.status else {
        eprintln!("error: audit requires --status");
        return Ok(2);
    };
    if !AUDIT_DISPOSITIONS.contains(&status.as_str()) {
        eprintln!("error: invalid audit disposition: {status}");
        return Ok(2);
    }
    let note = args.note.trim().to_string();
    if note.is_empty() {
        eprintln!("error: audit requires a non-empty --note");
        return Ok(2);
    }
    if args.id.is_some() && args.limit.is_some() {
        eprintln!("error: --limit cannot be combined with an explicit id");
        return Ok(2);
    }
    let targets: Vec<Row> = if let Some(id) = &args.id {
        let Some(item) = storage::find_requirement(&opened.db, id)? else {
            eprintln!("not found: {id}");
            return Ok(1);
        };
        if row_bool(&item, "removed") {
            eprintln!("cannot audit removed requirement: {id}");
            return Ok(1);
        }
        vec![item]
    } else {
        let limit = args.limit.unwrap_or(1);
        if limit < 1 {
            eprintln!("error: --limit must be at least 1");
            return Ok(2);
        }
        let targets: Vec<Row> = storage::list_requirements(&opened.db, false)?
            .into_iter()
            .filter(|item| !row_bool(item, "audited"))
            .take(limit as usize)
            .collect();
        if targets.is_empty() {
            eprintln!("nothing to audit");
            return Ok(1);
        }
        targets
    };
    let mut prepared: Vec<(Row, Vec<String>)> = Vec::new();
    for item in targets {
        let mut evidence: Vec<String> = row_strings(&item, "evidence");
        for value in &args.evidence {
            if !evidence.contains(value) {
                evidence.push(value.clone());
            }
        }
        if status == "completed_with_evidence" && !args.acceptance_verified {
            eprintln!(
                "error: completed_with_evidence requires --acceptance-verified (a pointer or commit is not verification)"
            );
            return Ok(2);
        }
        prepared.push((item, evidence));
    }
    let mut results: Vec<J> = Vec::new();
    let mut changed_any = false;
    opened.db.with_transaction(|db| {
        for (item, evidence) in &prepared {
            let mut blocker = match &args.blocker {
                Some(blocker) => blocker.clone(),
                None => {
                    if status == "blocked" {
                        row_str(item, "blocker")
                    } else {
                        String::new()
                    }
                }
            };
            if status == "blocked" && blocker.is_empty() {
                let extracted = census_parser::extract_blocker(&row_str(item, "text"));
                blocker = if extracted.is_empty() {
                    "blocked by audit".into()
                } else {
                    extracted
                };
            }
            let next_action_value = match &args.next_action {
                Some(next) => next.clone(),
                None => next_action(status).to_string(),
            };
            let changed = !row_bool(item, "audited")
                || row_str(item, "status") != *status
                || row_str(item, "audit_note") != note
                || row_strings(item, "evidence") != *evidence
                || row_bool(item, "acceptance_verified") != args.acceptance_verified;
            let attempt_requested = !args.action.is_empty()
                || !args.result.is_empty()
                || !args.tests.is_empty()
                || !args.remaining.is_empty()
                || args
                    .blocker
                    .as_ref()
                    .map(|v| !v.is_empty())
                    .unwrap_or(false)
                || args
                    .next_action
                    .as_ref()
                    .map(|v| !v.is_empty())
                    .unwrap_or(false);
            if changed {
                let verified = args.acceptance_verified;
                let verification_note = if verified { note.clone() } else { String::new() };
                let historical =
                    row_str(item, "kind") == "checkbox" && row_str(item, "checkbox") == "x";
                let located = !evidence.is_empty();
                let evidence_json = J::arr(
                    evidence.iter().map(|s| J::str(s.clone())).collect(),
                )
                .dumps_default(true);
                db.run(
                    "UPDATE requirements SET status=?, disposition=?, evidence=?, blocker=?, next_action=?, status_locked=1, audited=1, audit_note=?, audit_revision=?, audited_at_revision=?, updated_revision=?, historical_marked_complete=?, evidence_located=?, acceptance_verified=?, verification_note=? WHERE id=?",
                    &[
                        SqlVal::Text(status.clone()),
                        SqlVal::Text(status.clone()),
                        SqlVal::Text(evidence_json),
                        SqlVal::Text(blocker.clone()),
                        SqlVal::Text(next_action_value.clone()),
                        SqlVal::Text(note.clone()),
                        SqlVal::Text(revision.clone()),
                        SqlVal::Text(revision.clone()),
                        SqlVal::Text(revision.clone()),
                        SqlVal::Int(if historical { 1 } else { 0 }),
                        SqlVal::Int(if located { 1 } else { 0 }),
                        SqlVal::Int(if verified { 1 } else { 0 }),
                        SqlVal::Text(verification_note),
                        SqlVal::Text(row_str(item, "id")),
                    ],
                )?;
                storage::audit_add(
                    db,
                    &row_str(item, "id"),
                    &row_str(item, "status"),
                    status,
                    &note,
                    &revision,
                )?;
                changed_any = true;
            }
            if changed && attempt_requested {
                let start_revision = {
                    let value = row_str(item, "audit_revision");
                    if value.is_empty() {
                        revision.clone()
                    } else {
                        value
                    }
                };
                storage::attempt_add(
                    db,
                    &row_str(item, "id"),
                    &storage::AttemptInput {
                        start_revision: &start_revision,
                        end_revision: &revision,
                        action: &args.action,
                        result: &args.result,
                        tests: &args.tests,
                        evidence: &args.evidence,
                        remaining: &args.remaining,
                        blocker: &blocker,
                        next_action: &next_action_value,
                        closed: !args.open_attempt,
                    },
                )?;
            }
            results.push(J::obj(vec![
                ("requirement", J::str(row_str(item, "id"))),
                ("status", J::str(status.clone())),
                ("note", J::str(note.clone())),
                (
                    "evidence",
                    J::arr(evidence.iter().map(|s| J::str(s.clone())).collect()),
                ),
                ("changed", J::bool(changed)),
            ]));
        }
        if changed_any {
            storage::set_meta(db, "last_audited_revision", Some(&revision))?;
        }
        Ok(())
    })?;
    let cursors = compute_cursors(&opened.db)?;
    persist_cursors(&opened.db, &cursors)?;
    export_all(&opened.db, &cursors, &opened.out_dir)?;
    let payload = J::obj(vec![
        ("audited", J::Arr(results.clone())),
        ("count", J::int(results.len() as i64)),
        ("changed", J::bool(changed_any)),
        (
            "audit_cursor",
            cursor_position(cursor_j_to_row(cursors.get("audit_cursor")).as_ref()),
        ),
        (
            "execution_cursor",
            cursor_position(cursor_j_to_row(cursors.get("execution_cursor")).as_ref()),
        ),
    ]);
    if args.json {
        println!("{}", dump_json(&payload));
    } else {
        for result in &results {
            let changed = result.get("changed").and_then(J::as_bool).unwrap_or(false);
            let state = if changed {
                "audited"
            } else {
                "already audited (unchanged)"
            };
            println!(
                "{} {}: {} — {}",
                state,
                result.get("requirement").and_then(J::as_str).unwrap_or(""),
                result.get("status").and_then(J::as_str).unwrap_or(""),
                result.get("note").and_then(J::as_str).unwrap_or("")
            );
        }
        match cursor_j_to_row(cursors.get("audit_cursor")) {
            Some(cur) => println!(
                "audit cursor: {} (line {}, {})",
                row_str(&cur, "id"),
                row_i64(&cur, "line_start"),
                row_str(&cur, "status")
            ),
            None => println!("audit cursor: none (all items audited)"),
        }
    }
    Ok(0)
}

fn cmd_restore(args: &Args) -> Result<i32, String> {
    let repo_raw = args
        .repo
        .clone()
        .unwrap_or_else(|| default_repo_root().to_string_lossy().into_owned());
    let _repo = resolve_repo_dir(&repo_raw);
    let db_path = match &args.db {
        Some(value) => resolve_arg_or_cwd(value),
        None => default_module_dir().join("state.sqlite3"),
    };
    let source = match (&args.from_path, &args.out_dir) {
        (Some(from), _) => resolve_arg_or_cwd(from),
        (None, Some(out)) => resolve_arg_or_cwd(out),
        (None, None) => default_module_dir(),
    };
    let inventory_path = if source.is_file() {
        source.clone()
    } else {
        source.join("inventory.json")
    };
    let ledger_path = inventory_path.with_file_name("ledger.json");
    if !inventory_path.exists() {
        eprintln!("restore: missing {}", inventory_path.display());
        return Ok(1);
    }
    let inventory_text = match fs::read_to_string(&inventory_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("restore: cannot read exports: {error}");
            return Ok(1);
        }
    };
    let inventory = match py_json::parse(&inventory_text, ParseOptions::relaxed()) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("restore: cannot read exports: {error:?}");
            return Ok(1);
        }
    };
    let ledger = if ledger_path.exists() {
        match fs::read_to_string(&ledger_path)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                py_json::parse(&text, ParseOptions::relaxed()).map_err(|e| format!("{e:?}"))
            }) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("restore: cannot read exports: {error}");
                return Ok(1);
            }
        }
    } else {
        J::obj(vec![("attempts", J::Arr(Vec::new()))])
    };
    if db_path.exists() && !args.force {
        eprintln!(
            "restore: {} exists; pass --force to replace it",
            db_path.display()
        );
        return Ok(2);
    }
    for suffix in ["", "-wal", "-shm"] {
        let path = PathBuf::from(format!("{}{suffix}", db_path.display()));
        let _ = fs::remove_file(path);
    }
    let db = Db::open(&db_path)?;
    storage::init_schema(&db)?;
    db.with_transaction(|db| {
        db.exec("DELETE FROM sections")?;
        db.exec("DELETE FROM requirements")?;
        db.exec("DELETE FROM attempts")?;
        db.exec("DELETE FROM prose_review")?;
        db.exec("DELETE FROM duplicate_review")?;
        if let Some(J::Arr(sections)) = inventory.get("sections") {
            for section in sections {
                let mut row = Row::new();
                if let J::Obj(members) = section {
                    for (k, v) in members {
                        row.insert(k.clone(), v.clone());
                    }
                }
                let order = section
                    .get("document_order")
                    .and_then(J::as_i64)
                    .unwrap_or(0);
                storage::save_section(db, &row, order)?;
            }
        }
        if let Some(J::Arr(items)) = inventory.get("items") {
            for item in items {
                let mut row = Row::new();
                if let J::Obj(members) = item {
                    for (k, v) in members {
                        row.insert(k.clone(), v.clone());
                    }
                }
                storage::upsert_requirement(db, &row)?;
            }
        }
        if let Some(J::Arr(attempts)) = ledger.get("attempts") {
            for attempt in attempts {
                let mut row = Row::new();
                if let J::Obj(members) = attempt {
                    for (k, v) in members {
                        row.insert(k.clone(), v.clone());
                    }
                }
                storage::attempt_restore(db, &row)?;
            }
        }
        if let Some(J::Arr(prose_review)) = inventory.get("prose_review") {
            for row_j in prose_review {
                let mut row = Row::new();
                if let J::Obj(members) = row_j {
                    for (k, v) in members {
                        row.insert(k.clone(), v.clone());
                    }
                }
                storage::prose_review_upsert(db, &row)?;
            }
        }
        if let Some(J::Arr(duplicate_review)) = inventory.get("duplicate_review") {
            for row_j in duplicate_review {
                let mut row = Row::new();
                if let J::Obj(members) = row_j {
                    for (k, v) in members {
                        row.insert(k.clone(), v.clone());
                    }
                }
                storage::duplicate_review_upsert(db, &row)?;
            }
        }
        if let Some(J::Obj(meta)) = inventory.get("meta") {
            for (key, value) in meta {
                let text_value = value.py_str();
                storage::set_meta(db, key, Some(&text_value))?;
            }
        }
        storage::set_meta(db, "schema_version", Some(&SCHEMA_VERSION.to_string()))?;
        Ok(())
    })?;
    let cursors = compute_cursors(&db)?;
    persist_cursors(&db, &cursors)?;
    let expected_counts = inventory.get("counts").cloned().unwrap_or(J::Null);
    let actual_counts = storage::summary_counts(&db, false)?;
    let expected_hist = inventory.get("historical").cloned().unwrap_or(J::Null);
    let actual_hist = storage::historical_counts(&db)?;
    let expected_cursors = inventory.get("cursors").cloned().unwrap_or(J::Null);
    let actual_cursors = J::obj(vec![
        (
            "audit_cursor",
            cursor_position(cursor_j_to_row(cursors.get("audit_cursor")).as_ref()),
        ),
        (
            "execution_cursor",
            cursor_position(cursor_j_to_row(cursors.get("execution_cursor")).as_ref()),
        ),
        (
            "earliest_outstanding",
            cursor_position(cursor_j_to_row(cursors.get("earliest_outstanding")).as_ref()),
        ),
    ]);
    let removed_actual = storage::list_requirements(&db, true)?
        .into_iter()
        .filter(|item| row_bool(item, "removed"))
        .count() as i64;
    let checks = [
        ("counts", expected_counts, actual_counts.clone()),
        ("historical", expected_hist, actual_hist.clone()),
        ("cursors", expected_cursors, actual_cursors.clone()),
        (
            "removed",
            inventory.get("removed").cloned().unwrap_or(J::Null),
            J::int(removed_actual),
        ),
    ];
    let mut mismatches: Vec<J> = Vec::new();
    for (name, expected, actual) in checks {
        if j_truthy(Some(&expected)) && expected.dumps_default(true) != actual.dumps_default(true) {
            mismatches.push(J::obj(vec![
                ("field", J::str(name)),
                ("expected", expected),
                ("actual", actual),
            ]));
        }
    }
    let verified = mismatches.is_empty();
    let payload = J::obj(vec![
        (
            "restored_from",
            J::str(inventory_path.to_string_lossy().into_owned()),
        ),
        ("db", J::str(db_path.to_string_lossy().into_owned())),
        ("counts", actual_counts.clone()),
        ("historical", actual_hist.clone()),
        ("cursors", actual_cursors),
        ("mismatches", J::arr(mismatches.clone())),
        ("verified", J::bool(verified)),
    ]);
    if args.json {
        println!("{}", dump_json(&payload));
    } else {
        println!(
            "restored {} requirements from {}",
            actual_counts.get("total").and_then(J::as_i64).unwrap_or(0),
            inventory_path.display()
        );
        println!(
            "audited {}; unaudited {}; removed {}",
            actual_counts
                .get("audited")
                .and_then(J::as_i64)
                .unwrap_or(0),
            actual_counts
                .get("unaudited")
                .and_then(J::as_i64)
                .unwrap_or(0),
            removed_actual
        );
        println!(
            "acceptance-verified {}; evidence located {}; marked complete {}",
            actual_hist
                .get("ACCEPTANCE_CRITERIA_VERIFIED")
                .and_then(J::as_i64)
                .unwrap_or(0),
            actual_hist
                .get("SUPPORTING_EVIDENCE_LOCATED")
                .and_then(J::as_i64)
                .unwrap_or(0),
            actual_hist
                .get("HISTORICALLY_MARKED_COMPLETE")
                .and_then(J::as_i64)
                .unwrap_or(0)
        );
        if mismatches.is_empty() {
            println!("counts and cursors match the exports");
        } else {
            println!("MISMATCH: {}", J::arr(mismatches).dumps_default(true));
        }
    }
    Ok(if verified { 0 } else { 1 })
}

fn parse_args(argv: &[String]) -> Result<Args, i32> {
    if argv.is_empty() {
        eprintln!("todo_tracker: error: the following arguments are required: command");
        return Err(2);
    }
    let command = argv[0].clone();
    let known = [
        "scan",
        "lint",
        "audit",
        "status",
        "next",
        "remaining",
        "completed",
        "blocked",
        "unverified",
        "regressions",
        "inspect",
        "reconcile",
        "resume",
        "report",
        "restore",
    ];
    if !known.contains(&command.as_str()) {
        eprintln!("todo_tracker: error: argument command: invalid choice: {command}");
        return Err(2);
    }
    let mut args = Args {
        command: command.clone(),
        ..Default::default()
    };
    let mut positional: Vec<String> = Vec::new();
    let mut index = 1usize;
    let mut take_value = |index: &mut usize, argv: &[String], name: &str| -> Result<String, i32> {
        *index += 1;
        if *index >= argv.len() {
            eprintln!("todo_tracker: error: argument {name}: expected one argument");
            return Err(2);
        }
        Ok(argv[*index].clone())
    };
    while index < argv.len() {
        let token = argv[index].clone();
        let (key, inline_value) = match token.split_once('=') {
            Some((key, value)) if key.starts_with("--") => {
                (key.to_string(), Some(value.to_string()))
            }
            _ => (token.clone(), None),
        };
        let mut value = |name: &str, index: &mut usize| -> Result<String, i32> {
            if let Some(inline) = &inline_value {
                Ok(inline.clone())
            } else {
                take_value(index, argv, name)
            }
        };
        match key.as_str() {
            "--repo" => args.repo = Some(value("--repo", &mut index)?),
            "--todo" => args.todo = Some(value("--todo", &mut index)?),
            "--db" => args.db = Some(value("--db", &mut index)?),
            "--out-dir" => args.out_dir = Some(value("--out-dir", &mut index)?),
            "--json" => args.json = true,
            "--no-export" => args.no_export = true,
            "--strict" => args.strict = true,
            "--verified" => args.verified = true,
            "--limit" => {
                let raw = value("--limit", &mut index)?;
                args.limit = Some(raw.parse::<i64>().map_err(|_| {
                    eprintln!("todo_tracker: error: argument --limit: invalid int value: {raw}");
                    2
                })?);
            }
            "--status" => args.status = Some(value("--status", &mut index)?),
            "--note" => args.note = value("--note", &mut index)?,
            "--evidence" => args.evidence.push(value("--evidence", &mut index)?),
            "--action" => args.action = value("--action", &mut index)?,
            "--acceptance-verified" => args.acceptance_verified = true,
            "--result" => args.result = value("--result", &mut index)?,
            "--tests" => args.tests = value("--tests", &mut index)?,
            "--remaining" => args.remaining = value("--remaining", &mut index)?,
            "--blocker" => args.blocker = Some(value("--blocker", &mut index)?),
            "--next-action" => args.next_action = Some(value("--next-action", &mut index)?),
            "--open-attempt" => args.open_attempt = true,
            "--defer" => args.defer = Some(value("--defer", &mut index)?),
            "--reason" => args.reason = Some(value("--reason", &mut index)?),
            "--write" => args.write = true,
            "--from" => args.from_path = Some(value("--from", &mut index)?),
            "--force" => args.force = true,
            "--help" | "-h" => {
                println!("usage: todo_tracker <command> [options]");
                return Err(0);
            }
            other if other.starts_with('-') => {
                eprintln!("todo_tracker: error: unrecognized arguments: {other}");
                return Err(2);
            }
            other => positional.push(other.to_string()),
        }
        index += 1;
    }
    match command.as_str() {
        "inspect" | "audit" => {
            if positional.len() > 1 {
                eprintln!(
                    "todo_tracker: error: unrecognized arguments: {}",
                    positional[1]
                );
                return Err(2);
            }
            args.id = positional.first().cloned();
        }
        _ => {
            if !positional.is_empty() {
                eprintln!(
                    "todo_tracker: error: unrecognized arguments: {}",
                    positional[0]
                );
                return Err(2);
            }
        }
    }
    Ok(args)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let args = match parse_args(argv) {
        Ok(args) => args,
        Err(0) => return 0,
        Err(code) => return code,
    };
    let result = match args.command.as_str() {
        "scan" => cmd_scan(&args),
        "lint" => cmd_lint(&args),
        "audit" => cmd_audit(&args),
        "status" => cmd_status(&args),
        "next" => cmd_next(&args),
        "remaining" | "completed" | "blocked" | "unverified" | "regressions" => cmd_list(&args),
        "inspect" => cmd_inspect(&args),
        "reconcile" => cmd_reconcile(&args),
        "resume" => cmd_resume(&args),
        "report" => cmd_report(&args),
        "restore" => cmd_restore(&args),
        _ => {
            eprintln!("todo_tracker: unknown command: {}", args.command);
            return 2;
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("todo_tracker: error: {error}");
            1
        }
    }
}
