//! `todo_inventory` — a deterministic inventory of **every** checklist box.
//!
//! `todo_triage` only reads lines beginning `- [ ]`, so it silently drops ticked
//! (`[x]`), partial (`[~]`) and blocked (`[!]`) boxes as well as indented and
//! nested items. This module recognises all four marker kinds and records each
//! box with a stable identity.
//!
//! It is a **discovery aid**, not a verdict: a disposition is a candidate state
//! and a tick is never proof. `TICKED` therefore maps to `TICKED_UNVERIFIED`, and
//! this module never emits `SATISFIED` for any input.
//!
//! Identity (TELOS.002): if the box text contains an identifier token matching
//! `[A-Z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+` the first such token is the id, so the
//! identity survives relocation and re-formatting. Otherwise the id is
//! `ANON-<hex>`, where `<hex>` is the first 16 hex characters of the SHA-256 of
//! the whitespace-normalised text; duplicate anonymous texts are disambiguated in
//! document order with `-2`, `-3`, ….
//!
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};

use crate::tools::json::Json;
use crate::tools::sha256;

/// The four recognised box kinds, in the order the summary reports them.
pub const KINDS: [&str; 4] = ["OPEN", "TICKED", "PARTIAL", "BLOCKED"];

/// Words that turn a ticked box into a review contradiction. A tick beside any
/// of these is not evidence the work is done.
const TICK_CONTRADICTIONS: &[&str] = &[
    "partly", "partial", "not done", "not yet", "open", "todo", "remains",
];

/// The only state a disposition ledger may record. Awaiting review is the
/// initial state; completion is never asserted by this module.
pub const AWAITING_REVIEW: &str = "AWAITING_REVIEW";

/// Words that would assert completion and are therefore refused in a state.
const COMPLETION_WORDS: &[&str] = &["SATISFIED", "DONE", "COMPLETE", "FIXED"];

/// One recognised box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxItem {
    /// Stable identity (explicit identifier or `ANON-<hex>`).
    pub id: String,
    /// 1-based line number in the input.
    pub line: usize,
    /// The raw marker character between `[` and `]`.
    pub marker: String,
    /// `OPEN`, `TICKED`, `PARTIAL` or `BLOCKED`.
    pub kind: String,
    /// The text after `]`, trimmed (first physical line only; identity-stable).
    pub text: String,
    /// The **full semantic block**: `text` followed by every continuation line
    /// (indented sub-bullets, wrapped prose, nested requirements and amendments)
    /// up to the next line indented at or above the box. This preserves the
    /// complete original specification so a criterion cannot be silently
    /// truncated to its first line (TELOS.040 requirement preservation).
    pub detail: String,
    /// Candidate disposition; never `SATISFIED`.
    pub disposition: String,
    /// True when a ticked box carries a word that contradicts the tick.
    pub contradiction: bool,
}

/// The inventory of one document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    pub items: Vec<BoxItem>,
    /// Counts keyed by `kind`; all four keys are always present.
    pub counts: BTreeMap<String, usize>,
    pub contradictions: usize,
    pub total: usize,
}

/// Collapse internal whitespace runs to a single space and trim the ends, so
/// indentation and line moves do not change an anonymous identity.
fn normalise(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True when a token may start at `start` without being the tail of a longer id.
fn left_boundary(bytes: &[u8], start: usize) -> bool {
    match start.checked_sub(1) {
        None => true,
        Some(index) => {
            let previous = bytes[index];
            !(previous.is_ascii_alphanumeric() || previous == b'_' || previous == b'.')
        }
    }
}

/// Try to match `[A-Z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+` at `start`; return the
/// exclusive end offset when there is at least one dot group and a clean right
/// boundary.
fn match_identifier(bytes: &[u8], start: usize) -> Option<usize> {
    let length = bytes.len();
    let mut end = start + 1;
    while end < length && bytes[end].is_ascii_alphanumeric() {
        end += 1;
    }
    let mut groups = 0;
    loop {
        if end + 1 < length && bytes[end] == b'.' && bytes[end + 1].is_ascii_alphanumeric() {
            end += 1;
            while end < length && bytes[end].is_ascii_alphanumeric() {
                end += 1;
            }
            groups += 1;
        } else {
            break;
        }
    }
    if groups == 0 {
        return None;
    }
    if let Some(next) = bytes.get(end) {
        if next.is_ascii_alphanumeric() || *next == b'_' {
            return None;
        }
    }
    Some(end)
}

/// The first identifier token in `text`, if any.
fn first_identifier(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    for (start, byte) in bytes.iter().enumerate() {
        if !byte.is_ascii_uppercase() || !left_boundary(bytes, start) {
            continue;
        }
        if let Some(end) = match_identifier(bytes, start) {
            return Some(text[start..end].to_string());
        }
    }
    None
}

/// True when a ticked box disagrees with itself.
fn ticked_contradiction(text: &str) -> bool {
    let lower = text.to_lowercase();
    TICK_CONTRADICTIONS
        .iter()
        .any(|needle| lower.contains(needle))
}

/// Recognise `- [M] …` after leading whitespace, returning the marker and the
/// trimmed text when `M` is one of the four supported markers.
fn parse_box(line: &str) -> Option<(char, String)> {
    let trimmed = line.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 5 || bytes[0] != b'-' || bytes[1] != b' ' || bytes[2] != b'[' {
        return None;
    }
    if bytes[4] != b']' {
        return None;
    }
    let marker = char::from(bytes[3]);
    if !matches!(marker, ' ' | 'x' | 'X' | '~' | '!') {
        return None;
    }
    Some((marker, trimmed[5..].trim().to_string()))
}

/// Count leading spaces/tabs (indentation depth) of a physical line.
fn leading_ws(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

/// Build the inventory of `text`. Deterministic for a given input.
pub fn inventory(text: &str) -> Inventory {
    let mut items: Vec<BoxItem> = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for kind in KINDS {
        counts.insert(kind.to_string(), 0);
    }
    let mut anonymous_seen: BTreeMap<String, usize> = BTreeMap::new();
    let lines: Vec<&str> = text.lines().collect();

    for (index, &raw) in lines.iter().enumerate() {
        let Some((marker, body)) = parse_box(raw) else {
            continue;
        };
        let kind = match marker {
            ' ' => "OPEN",
            'x' | 'X' => "TICKED",
            '~' => "PARTIAL",
            '!' => "BLOCKED",
            _ => continue,
        };

        // The complete semantic block: the box body plus every following line
        // indented strictly deeper than the box (nested requirement / wrapped
        // continuation / sub-bullet). A line at the box's own indentation or
        // shallower ends the block, so sibling boxes are not absorbed.
        let indent = leading_ws(raw);
        let mut detail = body.clone();
        let mut last = index;
        let mut j = index + 1;
        while j < lines.len() {
            if lines[j].trim().is_empty() {
                j += 1;
                continue;
            }
            if leading_ws(lines[j]) > indent {
                last = j;
                j += 1;
            } else {
                break;
            }
        }
        for line in &lines[index + 1..=last] {
            detail.push('\n');
            detail.push_str(line.trim_end());
        }

        let id = match first_identifier(&body) {
            Some(id) => id,
            None => {
                let digest = sha256::hex(normalise(&body).as_bytes());
                let base = format!("ANON-{}", &digest[..16]);
                let seen = anonymous_seen.entry(base.clone()).or_insert(0);
                *seen += 1;
                if *seen == 1 {
                    base
                } else {
                    format!("{base}-{seen}")
                }
            }
        };

        let (disposition, contradiction) = match kind {
            "TICKED" => ("TICKED_UNVERIFIED", ticked_contradiction(&body)),
            other => (other, false),
        };

        *counts.get_mut(kind).expect("every kind is pre-initialised") += 1;
        items.push(BoxItem {
            id,
            line: index + 1,
            marker: marker.to_string(),
            kind: kind.to_string(),
            text: body,
            detail,
            disposition: disposition.to_string(),
            contradiction,
        });
    }

    let contradictions = items.iter().filter(|item| item.contradiction).count();
    Inventory {
        total: items.len(),
        items,
        counts,
        contradictions,
    }
}

/// One box the `- [ ]`-only audit missed, queued for evidence-based review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriageItem {
    /// Stable identity copied from the inventory.
    pub id: String,
    /// 1-based line number in the input.
    pub line: usize,
    /// The inventory kind (`PARTIAL`, `BLOCKED` or `TICKED`).
    pub kind: String,
    /// Why the item was selected: `PARTIAL`, `BLOCKED` or
    /// `TICKED_CONTRADICTION`.
    pub reason: String,
    /// The box text, unchanged.
    pub text: String,
}

/// Select the boxes the `- [ ]`-only audit never surfaced: every `PARTIAL`,
/// every `BLOCKED`, and every `TICKED` box that contradicts itself.
///
/// Deterministic: ordered by `line` ascending, then `id`.
pub fn triage(inventory: &Inventory) -> Vec<TriageItem> {
    let mut items: Vec<TriageItem> = inventory
        .items
        .iter()
        .filter_map(|item| {
            let reason = match item.kind.as_str() {
                "PARTIAL" => "PARTIAL",
                "BLOCKED" => "BLOCKED",
                "TICKED" if item.contradiction => "TICKED_CONTRADICTION",
                _ => return None,
            };
            Some(TriageItem {
                id: item.id.clone(),
                line: item.line,
                kind: item.kind.clone(),
                reason: reason.to_string(),
                text: item.text.clone(),
            })
        })
        .collect();
    items.sort_by(|a, b| a.line.cmp(&b.line).then_with(|| a.id.cmp(&b.id)));
    items
}

/// One ledger entry: a triaged item and the review state it is held in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispositionRecord {
    /// Stable identity copied from the triage item.
    pub id: String,
    /// Why the item is in the ledger.
    pub reason: String,
    /// Always `AWAITING_REVIEW`; never a completion word.
    pub state: String,
    /// What would be required to change the state; empty until reviewed.
    pub required_evidence: String,
    /// Reviewer note; empty until reviewed.
    pub note: String,
}

/// A disposition ledger, one record per triaged item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispositions {
    pub items: Vec<DispositionRecord>,
}

/// Build the ledger from a triage result. Every record starts
/// `AWAITING_REVIEW` with empty evidence and note; order matches `triage`.
pub fn dispositions_from_triage(triage: &[TriageItem]) -> Dispositions {
    Dispositions {
        items: triage
            .iter()
            .map(|item| DispositionRecord {
                id: item.id.clone(),
                reason: item.reason.clone(),
                state: AWAITING_REVIEW.to_string(),
                required_evidence: String::new(),
                note: String::new(),
            })
            .collect(),
    }
}

/// Check a ledger against the inventory it was derived from.
///
/// Refuses a ledger whose ids differ from `triage(inventory)` (missing or
/// extra), that repeats an id, or that records any state other than
/// `AWAITING_REVIEW` — in particular a completion-like word. Every error names
/// the offending id.
pub fn validate_dispositions(
    dispositions: &Dispositions,
    inventory: &Inventory,
) -> Result<(), String> {
    let expected = triage(inventory);
    let expected_ids: BTreeSet<&str> = expected.iter().map(|item| item.id.as_str()).collect();

    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for record in &dispositions.items {
        if !seen.insert(record.id.as_str()) {
            return Err(format!("id {} appears more than once", record.id));
        }
        let upper = record.state.to_ascii_uppercase();
        if COMPLETION_WORDS.contains(&upper.as_str()) {
            return Err(format!(
                "id {} asserts completion with state {}",
                record.id, record.state
            ));
        }
        if record.state != AWAITING_REVIEW {
            return Err(format!(
                "id {} has state {}; every record must be {}",
                record.id, record.state, AWAITING_REVIEW
            ));
        }
    }

    for id in &expected_ids {
        if !seen.contains(id) {
            return Err(format!("id {id} is missing from the dispositions"));
        }
    }
    for id in &seen {
        if !expected_ids.contains(id) {
            return Err(format!("id {id} is not a triaged item"));
        }
    }

    Ok(())
}

/// Render a disposition ledger as a stable JSON value:
/// `{ items: [ {id,reason,state,required_evidence,note} ] }`.
pub fn dispositions_to_json(dispositions: &Dispositions) -> Json {
    let items: Vec<Json> = dispositions
        .items
        .iter()
        .map(|record| {
            let mut object: BTreeMap<String, Json> = BTreeMap::new();
            object.insert("id".to_string(), Json::Str(record.id.clone()));
            object.insert("reason".to_string(), Json::Str(record.reason.clone()));
            object.insert("state".to_string(), Json::Str(record.state.clone()));
            object.insert(
                "required_evidence".to_string(),
                Json::Str(record.required_evidence.clone()),
            );
            object.insert("note".to_string(), Json::Str(record.note.clone()));
            Json::Obj(object)
        })
        .collect();

    let mut root: BTreeMap<String, Json> = BTreeMap::new();
    root.insert("items".to_string(), Json::Arr(items));
    Json::Obj(root)
}

/// Render an inventory as a stable JSON value:
/// `{ total, counts, contradictions, items: [ {id,line,marker,kind,text,disposition,contradiction} ] }`.
pub fn to_json(inventory: &Inventory) -> Json {
    let counts: BTreeMap<String, Json> = inventory
        .counts
        .iter()
        .map(|(kind, count)| (kind.clone(), Json::Num(*count as f64)))
        .collect();

    let items: Vec<Json> = inventory
        .items
        .iter()
        .map(|item| {
            let mut object: BTreeMap<String, Json> = BTreeMap::new();
            object.insert("id".to_string(), Json::Str(item.id.clone()));
            object.insert("line".to_string(), Json::Num(item.line as f64));
            object.insert("marker".to_string(), Json::Str(item.marker.clone()));
            object.insert("kind".to_string(), Json::Str(item.kind.clone()));
            object.insert("text".to_string(), Json::Str(item.text.clone()));
            object.insert("detail".to_string(), Json::Str(item.detail.clone()));
            object.insert(
                "disposition".to_string(),
                Json::Str(item.disposition.clone()),
            );
            object.insert("contradiction".to_string(), Json::Bool(item.contradiction));
            Json::Obj(object)
        })
        .collect();

    let mut root: BTreeMap<String, Json> = BTreeMap::new();
    root.insert("total".to_string(), Json::Num(inventory.total as f64));
    root.insert("counts".to_string(), Json::Obj(counts));
    root.insert(
        "contradictions".to_string(),
        Json::Num(inventory.contradictions as f64),
    );
    root.insert("items".to_string(), Json::Arr(items));
    Json::Obj(root)
}
