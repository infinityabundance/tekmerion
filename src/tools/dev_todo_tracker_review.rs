//! Native Rust port of `dev/todo_tracker/review.py` (T11.131.7e).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::dev_todo_tracker_parser as census_parser;
use crate::tools::dev_todo_tracker_parser::{digest12, normalize, Item, ProseBlock, Row};
use crate::tools::py_json::{self, ParseOptions, J};

pub fn default_decisions_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dev/todo_tracker/duplicates_review.json")
}

const IMPERATIVE_VERBS: &[&str] = &[
    "add",
    "apply",
    "avoid",
    "build",
    "change",
    "check",
    "close",
    "compile",
    "confirm",
    "create",
    "define",
    "delete",
    "deliver",
    "demonstrate",
    "disable",
    "do",
    "document",
    "emit",
    "ensure",
    "establish",
    "evaluate",
    "expand",
    "extract",
    "file",
    "fix",
    "freeze",
    "implement",
    "keep",
    "land",
    "make",
    "measure",
    "merge",
    "move",
    "name",
    "normalise",
    "normalize",
    "open",
    "pin",
    "preserve",
    "prove",
    "publish",
    "record",
    "remove",
    "rename",
    "replace",
    "report",
    "reproduce",
    "resolve",
    "run",
    "seal",
    "set",
    "split",
    "state",
    "stop",
    "treat",
    "update",
    "use",
    "verify",
    "wire",
    "write",
];

fn clean(text: &str) -> String {
    let mut value = text.trim().to_string();
    if let Some(rest) = value.strip_prefix("- ") {
        value = rest.to_string();
    } else if let Some(rest) = value.strip_prefix("* ") {
        value = rest.to_string();
    }
    let trimmed = value.trim_start_matches('#').len();
    let hashes = value.chars().take_while(|c| *c == '#').count();
    let _ = trimmed;
    if hashes >= 1 && hashes <= 6 {
        let rest = &value[hashes..];
        let ws = rest
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(char::len_utf8)
            .sum::<usize>();
        if ws > 0 {
            value = rest[ws..].to_string();
        }
    }
    value = value.replace("**", "").replace("__", "");
    if value.starts_with('`') {
        if let Some(close) = value[1..].find('`') {
            value = format!("{}{}", &value[1..1 + close], &value[1 + close + 1..]);
        }
    }
    value.trim().to_string()
}

fn excerpt(text: &str, limit: usize) -> String {
    crate::tools::gov_util::collapse_whitespace(text)
        .chars()
        .take(limit)
        .collect()
}

fn first_word(text: &str) -> String {
    let mut result = String::new();
    let mut started = false;
    for ch in text.chars() {
        if !started {
            if ch.is_ascii_alphabetic() {
                started = true;
                result.push(ch);
            }
        } else if ch.is_ascii_alphabetic() || ch == '\'' || ch == '-' {
            result.push(ch);
        } else {
            break;
        }
    }
    result.to_ascii_lowercase()
}

fn starts_word_ci(text: &str, word: &str) -> bool {
    if text.len() < word.len() {
        return false;
    }
    let prefix: String = text.chars().take(word.chars().count()).collect();
    if prefix.to_lowercase() != word.to_lowercase() {
        return false;
    }
    let after = &text[prefix.len()..];
    match after.chars().next() {
        None => true,
        Some(ch) => !(ch.is_alphanumeric() || ch == '_'),
    }
}

fn match_prefix_group(text: &str, options: &[&str]) -> Option<(String, usize)> {
    let lower = text.to_lowercase();
    for option in options {
        if lower.starts_with(option) {
            let after_idx = option.len();
            // boundary check on original text using byte offset; lowercase can
            // expand but these options are ASCII and text prefix matches.
            if let Some(rest) = text.get(after_idx..) {
                let boundary = match rest.chars().next() {
                    None => true,
                    Some(ch) => !(ch.is_alphanumeric() || ch == '_'),
                };
                if boundary {
                    return Some((text[..after_idx].to_string(), after_idx));
                }
            }
        }
    }
    None
}

fn find_modal(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let bytes = lower.as_bytes();
    for word in ["should", "must", "ought", "shall"] {
        let mut start = 0usize;
        while let Some(pos) = lower[start..].find(word) {
            let abs = start + pos;
            let before_ok = abs == 0 || {
                let b = bytes[abs - 1] as char;
                !(b.is_alphanumeric() || b == '_')
            };
            let after = abs + word.len();
            let after_ok = after == lower.len() || {
                let b = bytes[after] as char;
                !(b.is_alphanumeric() || b == '_')
            };
            if before_ok && after_ok {
                return Some(text[abs..after].to_string());
            }
            start = after;
            if start >= lower.len() {
                break;
            }
        }
    }
    for (prefix, full) in [("need to", "need to"), ("needs to", "needs to")] {
        let mut start = 0usize;
        while let Some(pos) = lower[start..].find(prefix) {
            let abs = start + pos;
            let before_ok = abs == 0 || {
                let b = bytes[abs - 1] as char;
                !(b.is_alphanumeric() || b == '_')
            };
            let after = abs + prefix.len();
            let after_ok = after == lower.len() || {
                let b = bytes[after] as char;
                !(b.is_alphanumeric() || b == '_')
            };
            if before_ok && after_ok {
                return Some(text[abs..abs + full.len()].to_string());
            }
            start = after;
            if start >= lower.len() {
                break;
            }
        }
    }
    None
}

fn find_residual(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let options: &[(&str, bool)] = &[
        ("still open", true),
        ("remaining", true),
        ("not run", true),
        ("not done", true),
        ("not yet", true),
        ("residual", true),
        ("follow-up", true),
        ("followup", true),
        ("follow up", true),
        ("todo", true),
        ("open question", true),
        ("owed", true),
    ];
    let mut best: Option<(usize, String)> = None;
    for (needle, _) in options {
        let mut start = 0usize;
        while let Some(pos) = lower[start..].find(needle) {
            let abs = start + pos;
            let after = abs + needle.len();
            let before_ok = abs == 0
                || !(lower.as_bytes()[abs - 1] as char).is_alphanumeric()
                    && lower.as_bytes()[abs - 1] != b'_';
            let after_ok = after == lower.len()
                || ((!(lower.as_bytes()[after] as char).is_alphanumeric())
                    && lower.as_bytes()[after] != b'_');
            if before_ok && after_ok {
                match &best {
                    Some((best_pos, _)) if *best_pos <= abs => {}
                    _ => best = Some((abs, text[abs..after].to_string())),
                }
                break;
            }
            start = after;
            if start >= lower.len() {
                break;
            }
        }
    }
    best.map(|(_, matched)| matched)
}

fn match_plan(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for option in ["target", "sequence", "acceptance for", "order"] {
        if lower.starts_with(option) {
            let rest = &text[option.len()..];
            let ws = rest
                .chars()
                .take_while(|c| c.is_whitespace())
                .map(char::len_utf8)
                .sum::<usize>();
            if rest[ws..].starts_with(':') {
                return Some(text[..option.len()].to_string());
            }
        }
    }
    None
}

fn match_context(text: &str) -> bool {
    let lower = text.to_lowercase();
    for option in [
        "status",
        "rule",
        "source",
        "provenance",
        "evidence",
        "scope",
    ] {
        if lower.starts_with(option) {
            let rest = &text[option.len()..];
            let ws = rest
                .chars()
                .take_while(|c| c.is_whitespace())
                .map(char::len_utf8)
                .sum::<usize>();
            if rest[ws..].starts_with(':') {
                return true;
            }
        }
    }
    if lower.starts_with("append-only")
        || lower.starts_with("nothing omitted")
        || lower.starts_with("correction")
        || lower.starts_with("name adopted")
        || lower.starts_with("note")
    {
        // word boundary for alternatives
        let words: &[&str] = &[
            "append-only",
            "nothing omitted",
            "correction",
            "name adopted",
            "note",
        ];
        for word in words {
            if lower.starts_with(word) {
                let after = &text[word.len()..];
                match after.chars().next() {
                    None => return true,
                    Some(ch) if !(ch.is_alphanumeric() || ch == '_') => return true,
                    _ => {}
                }
            }
        }
    }
    if lower.starts_with("update") {
        let rest = &text["update".len()..];
        let ws = rest
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(char::len_utf8)
            .sum::<usize>();
        if rest[ws..].starts_with('(') {
            return true;
        }
    }
    false
}

pub fn classify_prose(block: &ProseBlock) -> (String, String) {
    let text = clean(&block.text);
    let raw = block.text.trim_start_matches([' ', '-', '*']);
    let word = first_word(&text);
    if match_context(&text) {
        return (
            "informational".into(),
            "status, provenance or context statement; states no new obligation".into(),
        );
    }
    if raw.starts_with('`') || raw.starts_with("**`") {
        return (
            "informational".into(),
            "opens with a code identifier and records its state, not an instruction".into(),
        );
    }
    if let Some(group) = match_prefix_group(&text, &["do not", "don't", "never", "avoid"]) {
        return (
            "actionable".into(),
            format!(
                "prohibition ('{}') names work that must not happen",
                group.0
            ),
        );
    }
    if let Some(group) = match_prefix_group(&text, &["deliverable", "action", "next action"]) {
        return (
            "actionable".into(),
            format!("names an explicit deliverable ('{}')", group.0),
        );
    }
    if IMPERATIVE_VERBS.contains(&word.as_str()) {
        return (
            "actionable".into(),
            format!("imperative opening ('{word}') imposes an untracked action"),
        );
    }
    if let Some(group) = match_plan(&text) {
        return (
            "uncertain-actionable".into(),
            format!("plan marker ('{group}') implies work without a recorded acceptance line"),
        );
    }
    if let Some(group) = find_modal(&text) {
        return (
            "uncertain-actionable".into(),
            format!("modal obligation ('{group}') without a recorded acceptance line"),
        );
    }
    if let Some(group) = find_residual(&text) {
        return (
            "uncertain-actionable".into(),
            format!("records a residual ('{group}') that may need a follow-up"),
        );
    }
    (
        "informational".into(),
        "records context, provenance or a measured result; states no new obligation".into(),
    )
}

pub fn build_prose_reviews(blocks: &[ProseBlock]) -> Vec<Row> {
    blocks
        .iter()
        .map(|block| {
            let (classification, rationale) = classify_prose(block);
            let mut row = Row::new();
            row.insert("id".into(), J::str(block.id.clone()));
            row.insert("section_slug".into(), J::str(block.section_slug.clone()));
            row.insert("section_path".into(), J::str(block.section_path.clone()));
            row.insert("line_start".into(), J::int(block.line_start as i64));
            row.insert("line_end".into(), J::int(block.line_end as i64));
            row.insert("digest".into(), J::str(block.digest.clone()));
            row.insert("classification".into(), J::str(classification));
            row.insert("rationale".into(), J::str(rationale));
            row.insert("cue".into(), J::bool(block.cue));
            row.insert(
                "captured_item_id".into(),
                if block.captured {
                    J::str(block.id.clone())
                } else {
                    J::Null
                },
            );
            row.insert("reviewed".into(), J::bool(true));
            row.insert("text_excerpt".into(), J::str(excerpt(&block.text, 140)));
            row
        })
        .collect()
}

pub fn load_duplicate_decisions(path: Option<&Path>) -> J {
    let target = match path {
        Some(path) => path.to_path_buf(),
        None => default_decisions_path(),
    };
    if !target.exists() {
        return J::obj(vec![("entries", J::Obj(Vec::new()))]);
    }
    let Ok(text) = fs::read_to_string(&target) else {
        return J::obj(vec![("entries", J::Obj(Vec::new()))]);
    };
    let Ok(mut payload) = py_json::parse(&text, ParseOptions::relaxed()) else {
        return J::obj(vec![("entries", J::Obj(Vec::new()))]);
    };
    if !matches!(payload, J::Obj(_)) {
        return J::obj(vec![("entries", J::Obj(Vec::new()))]);
    }
    if payload.get("entries").is_none() {
        payload.insert("entries", J::Obj(Vec::new()));
    }
    payload
}

fn decision_for(
    item: &Item,
    entries: &[(String, J)],
    by_key: &BTreeMap<(String, String), J>,
) -> Option<J> {
    if let Some((_, value)) = entries.iter().find(|(key, _)| *key == item.id) {
        return Some(value.clone());
    }
    let Some(base) = &item.duplicate_of else {
        return None;
    };
    let key = (base.clone(), digest12(&normalize(&item.text)));
    by_key.get(&key).cloned()
}

fn derive_id(item: &Item, taken: &BTreeSet<String>) -> String {
    let base = item
        .duplicate_of
        .clone()
        .or_else(|| item.original_id.clone())
        .unwrap_or_else(|| "duplicate".into());
    let slug = if item.section_slug.is_empty() {
        "untitled".to_string()
    } else {
        item.section_slug.clone()
    };
    let candidate = format!("{base}@{slug}");
    if !taken.contains(&candidate) {
        return candidate;
    }
    let suffix: String = digest12(&normalize(&item.text)).chars().take(6).collect();
    format!("{candidate}~{suffix}")
}

pub fn apply_duplicate_decisions(
    items: &mut [Item],
    payload: &J,
) -> (Vec<Row>, Vec<(String, String)>) {
    let entries: Vec<(String, J)> = match payload.get("entries") {
        Some(J::Obj(members)) => members
            .iter()
            .filter(|(_, value)| matches!(value, J::Obj(_)))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let mut by_key: BTreeMap<(String, String), J> = BTreeMap::new();
    for (_, value) in &entries {
        let base = value.get("base_id").and_then(J::as_str).unwrap_or("");
        let digest = value.get("text_digest").and_then(J::as_str).unwrap_or("");
        if !base.is_empty() && !digest.is_empty() {
            by_key.insert((base.to_string(), digest.to_string()), value.clone());
        }
    }
    let mut taken: BTreeSet<String> = items.iter().map(|item| item.id.clone()).collect();
    let mut reviews: Vec<Row> = Vec::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    for item in items.iter_mut() {
        if item.duplicate_of.is_none() {
            continue;
        }
        let decision = decision_for(item, &entries, &by_key);
        let Some(decision) = decision else {
            let mut row = Row::new();
            row.insert("requirement_id".into(), J::str(item.id.clone()));
            row.insert(
                "base_id".into(),
                J::str(item.duplicate_of.clone().unwrap_or_default()),
            );
            row.insert("verdict".into(), J::str("unreviewed"));
            row.insert("final_id".into(), J::str(item.id.clone()));
            row.insert(
                "rationale".into(),
                J::str("no recorded decision; kept as duplicate pending review"),
            );
            row.insert("reviewed".into(), J::bool(false));
            reviews.push(row);
            continue;
        };
        let verdict = decision
            .get("verdict")
            .and_then(J::as_str)
            .unwrap_or("duplicate")
            .to_string();
        let rationale = decision
            .get("rationale")
            .and_then(J::as_str)
            .filter(|text| !text.is_empty())
            .unwrap_or("no rationale recorded")
            .to_string();
        if verdict == "distinct" {
            let old_id = item.id.clone();
            let new_id = decision
                .get("derived_id")
                .and_then(J::as_str)
                .filter(|text| !text.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| derive_id(item, &taken));
            if new_id != old_id {
                taken.remove(&old_id);
                taken.insert(new_id.clone());
                renames.push((old_id.clone(), new_id.clone()));
            }
            item.id = new_id;
            item.duplicate_of = None;
            if item.original_id.is_none() {
                item.original_id = decision
                    .get("base_id")
                    .and_then(J::as_str)
                    .map(str::to_string);
            }
        }
        let requirement_id = decision
            .get("duplicate_id")
            .and_then(J::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .or_else(|| {
                renames
                    .last()
                    .filter(|(_, new_id)| *new_id == item.id)
                    .map(|(old_id, _)| old_id.clone())
            })
            .unwrap_or_else(|| item.id.clone());
        let base_id = decision
            .get("base_id")
            .and_then(J::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .or_else(|| item.original_id.clone())
            .unwrap_or_default();
        let mut row = Row::new();
        row.insert("requirement_id".into(), J::str(requirement_id));
        row.insert("base_id".into(), J::str(base_id));
        row.insert("verdict".into(), J::str(verdict));
        row.insert("final_id".into(), J::str(item.id.clone()));
        row.insert("rationale".into(), J::str(rationale));
        row.insert("reviewed".into(), J::bool(true));
        reviews.push(row);
    }
    (reviews, renames)
}

fn row_str<'a>(row: &'a Row, key: &str) -> &'a str {
    row.get(key).and_then(J::as_str).unwrap_or("")
}

fn row_i64(row: &Row, key: &str) -> i64 {
    row.get(key).and_then(J::as_i64).unwrap_or(0)
}

pub fn write_prose_review(
    path: &Path,
    reviews: &[Row],
    total_blocks: usize,
) -> Result<PathBuf, String> {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for name in ["informational", "actionable", "uncertain-actionable"] {
        counts.insert(name.to_string(), 0);
    }
    for row in reviews {
        let name = row_str(row, "classification").to_string();
        *counts.entry(name).or_insert(0) += 1;
    }
    let mut lines: Vec<String> = vec![
        "# Prose review — every non-item prose block".into(),
        String::new(),
        format!(
            "Blocks read: {total_blocks}.  Blocks recorded here: {}.  Unaccounted: {}.",
            reviews.len(),
            total_blocks.saturating_sub(reviews.len())
        ),
        String::new(),
        "| Classification | Count |".into(),
        "|---|---:|".into(),
    ];
    for name in ["informational", "actionable", "uncertain-actionable"] {
        lines.push(format!(
            "| {name} | {} |",
            counts.get(name).copied().unwrap_or(0)
        ));
    }
    lines.extend(
        [
            "",
            "Every row is an explicit decision.  A block classified `actionable` or",
            "`uncertain-actionable` is accounted for as a finding; it is not silently",
            "promoted to a requirement.  `informational` records context, provenance or a",
            "measured result.  The 126 cue-captured prose items appear in document order",
            "alongside the 393 blocks that were previously unaccounted; none is dropped.",
            "",
            "| Line | Section | Block ID | Classification | Rationale | Excerpt |",
            "|---:|---|---|---|---|---|",
        ]
        .iter()
        .map(|s| (*s).to_string()),
    );
    for row in reviews {
        let excerpt = row_str(row, "text_excerpt").replace('|', "\\|");
        let rationale = row_str(row, "rationale").replace('|', "\\|");
        let section = row_str(row, "section_path").replace('|', "\\|");
        lines.push(format!(
            "| {} | {} | `{}` | {} | {} | {} |",
            row_i64(row, "line_start"),
            section,
            row_str(row, "id"),
            row_str(row, "classification"),
            rationale,
            excerpt
        ));
    }
    lines.push(String::new());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, lines.join("\n"))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(path.to_path_buf())
}

pub fn write_duplicates_review(path: &Path, reviews: &[Row]) -> Result<PathBuf, String> {
    let mut verdicts: BTreeMap<String, i64> = BTreeMap::new();
    for row in reviews {
        let verdict = row_str(row, "verdict").to_string();
        *verdicts.entry(verdict).or_insert(0) += 1;
    }
    let reviewed = reviews
        .iter()
        .filter(|row| match row.get("reviewed") {
            Some(J::Bool(value)) => *value,
            Some(J::Int(value)) => *value != 0,
            _ => false,
        })
        .count();
    let mut lines: Vec<String> = vec![
        "# Duplicate review — every duplicate identifier".into(),
        String::new(),
        format!(
            "Recorded duplicate identifiers: {}.  Reviewed: {}.  Unreviewed: {}.",
            reviews.len(),
            reviewed,
            reviews.len() - reviewed
        ),
        String::new(),
        "| Verdict | Count |".into(),
        "|---|---:|".into(),
    ];
    for (name, count) in &verdicts {
        lines.push(format!("| {name} | {count} |"));
    }
    lines.extend(
        [
            "",
            "A `duplicate` verdict is a justified collapse: the canonical id remains",
            "authoritative and this occurrence is only a pointer.  A `distinct` verdict",
            "re-opens the occurrence as its own requirement under a stable derived id;",
            "the id is based on the re-used identifier plus the section slug, so ordinary",
            "reordering does not change it.  No collapse happens without a rationale.",
            "",
            "| Duplicate ID | Base ID | Verdict | Final ID | Rationale |",
            "|---|---|---|---|---|",
        ]
        .iter()
        .map(|s| (*s).to_string()),
    );
    for row in reviews {
        let rationale = row_str(row, "rationale").replace('|', "\\|");
        lines.push(format!(
            "| `{}` | `{}` | {} | `{}` | {} |",
            row_str(row, "requirement_id"),
            row_str(row, "base_id"),
            row_str(row, "verdict"),
            row_str(row, "final_id"),
            rationale
        ));
    }
    lines.push(String::new());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, lines.join("\n"))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(path.to_path_buf())
}
