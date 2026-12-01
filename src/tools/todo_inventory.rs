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

use std::collections::BTreeMap;

use crate::tools::json::Json;
use crate::tools::sha256;

/// The four recognised box kinds, in the order the summary reports them.
pub const KINDS: [&str; 4] = ["OPEN", "TICKED", "PARTIAL", "BLOCKED"];

/// Words that turn a ticked box into a review contradiction. A tick beside any
/// of these is not evidence the work is done.
const TICK_CONTRADICTIONS: &[&str] = &[
    "partly", "partial", "not done", "not yet", "open", "todo", "remains",
];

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
    /// The text after `]`, trimmed.
    pub text: String,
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

/// Build the inventory of `text`. Deterministic for a given input.
pub fn inventory(text: &str) -> Inventory {
    let mut items: Vec<BoxItem> = Vec::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for kind in KINDS {
        counts.insert(kind.to_string(), 0);
    }
    let mut anonymous_seen: BTreeMap<String, usize> = BTreeMap::new();

    for (index, raw) in text.lines().enumerate() {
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
