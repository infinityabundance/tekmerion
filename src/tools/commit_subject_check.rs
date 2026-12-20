//! `commit_subject_check` — refuse unsupported claim/admission subjects
//! (T11.131.5 port of `tools/commit_subject_check.py`).
//!
//! The full binding rule is preserved: closure words need a bound
//! `claim_evidence` CheckedVerdict/kernel-theorem record; admission words need
//! a bound `admission_record` JSON record. A bare banner is never authority.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::tools::gov_util::{self, splitlines_py};
use crate::tools::json::{self, Json};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

const CLAIM_WORDS: &[&str] = &[
    "prove",
    "proves",
    "proved",
    "close",
    "closes",
    "closed",
    "completes",
    "completed",
];
const ADMISSION_WORDS: &[&str] = &["admit", "admits", "admitted", "admission"];

const KNOWN_CANDIDATES: &[&str] = &[
    "madd",
    "muladd",
    "cmadd",
    "addmulvvw",
    "unopt",
    "montredc",
    "montgomery",
    "karatsuba",
    "schoolbook",
    "sqr48",
    "mod_condsub",
    "optadd",
    "optsub",
    "p25519",
    "p256",
    "p256k1",
    "p384",
    "p521",
    "sm2",
    "x86",
    "arm",
    "adx",
    "bigdigit",
    "montinv",
    "demont",
    "tomont",
    "amontmul",
    "amontsqr",
    "amontredc",
    "amontifier",
    "bigendian",
    "bitfield",
    "bitsize",
    "cdiv",
    "cmnegadd",
    "cmod",
    "cmul",
    "coprime",
    "liveness",
    "fence",
    "ghost",
    "reciprocal",
    "prologue",
    "epilogue",
    "bignum",
];

const GENERIC_COMPONENTS: &[&str] = &[
    "prove",
    "proves",
    "proved",
    "close",
    "closes",
    "closed",
    "complete",
    "completes",
    "completed",
    "admit",
    "admits",
    "admitted",
    "admission",
    "theorem",
    "lemma",
    "proof",
    "kernel",
    "checked",
    "verdict",
    "correct",
    "total",
    "product",
    "sum",
    "eq",
    "id",
    "pass",
    "carries",
    "carry",
    "bound",
    "zero",
    "exit",
    "body",
    "loop",
    "frame",
    "store",
    "point",
    "load",
    "read",
    "write",
    "memory",
    "word",
    "digits",
    "limb",
    "limit",
    "range",
    "value",
    "state",
    "step",
    "goal",
    "result",
    "answer",
    "claim",
    "candidate",
    "subject",
    "receipt",
    "staged",
    "emitted",
    "emitter",
    "closing",
    "verified",
    "acceptance",
    "formality",
    "architecture",
    "neutrally",
    "terminal",
    "stitch",
    "last",
    "term",
    "test",
    "check",
    "true",
    "false",
    "all",
    "any",
    "new",
    "old",
    "next",
    "previous",
    "current",
    "full",
    "whole",
    "part",
    "case",
    "form",
    "kind",
    "type",
    "level",
    "line",
    "more",
    "most",
    "less",
    "least",
    "very",
    "much",
    "many",
    "some",
    "such",
    "same",
    "other",
    "another",
    "each",
    "every",
    "both",
    "either",
    "neither",
    "the",
    "and",
    "for",
    "with",
    "from",
    "that",
    "this",
    "these",
    "those",
    "into",
    "over",
    "under",
    "than",
    "then",
    "when",
    "where",
    "which",
    "while",
    "have",
    "has",
    "had",
    "was",
    "were",
    "are",
    "been",
    "being",
    "can",
    "may",
    "will",
    "would",
    "should",
    "could",
    "does",
    "did",
    "done",
    "just",
    "only",
    "also",
    "not",
    "but",
    "its",
    "our",
    "their",
    "there",
    "here",
    "emit",
    "add",
    "sub",
    "mul",
    "div",
    "mod",
    "double",
    "triple",
    "half",
    "copy",
    "cmp",
    "neg",
    "scan",
    "shifts",
];

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_generic(word: &str) -> bool {
    GENERIC_COMPONENTS.contains(&word)
}

fn word_boundary_ok(bytes: &[u8], start: usize, end: usize, forbid_hyphen: bool) -> bool {
    let left_ok = if start == 0 {
        true
    } else {
        let prev = bytes[start - 1];
        if forbid_hyphen {
            !(prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'-')
        } else {
            !is_word_byte(prev)
        }
    };
    let right_ok = if end >= bytes.len() {
        true
    } else {
        let next = bytes[end];
        if forbid_hyphen {
            !(next.is_ascii_alphanumeric() || next == b'_' || next == b'-')
        } else {
            !is_word_byte(next)
        }
    };
    left_ok && right_ok
}

fn words_present(subject: &str, words: &[&str], admission: bool) -> Vec<String> {
    let lower = subject.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_alphanumeric() && bytes[i] != b'_' && bytes[i] != b'-' {
            i += lower[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            continue;
        }
        let mut matched = false;
        for word in words {
            if bytes[i..].starts_with(word.as_bytes()) {
                let end = i + word.len();
                let forbid_hyphen = admission && *word == "admission";
                if word_boundary_ok(bytes, i, end, forbid_hyphen) {
                    found.push((i, (*word).to_string()));
                    i = end;
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            i += 1;
        }
    }
    found.sort_by_key(|(position, _)| *position);
    let mut out = Vec::new();
    for (_, word) in found {
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

fn claim_words(subject: &str) -> Vec<String> {
    words_present(subject, CLAIM_WORDS, false)
}

fn admission_words(subject: &str) -> Vec<String> {
    words_present(subject, ADMISSION_WORDS, true)
}

fn verdict_fields_search(text: &str) -> bool {
    let keys = [
        "theorem",
        "conclusion_sha256",
        "answer_sha256",
        "object_sha256",
        "hyp",
        "mask",
        "status",
    ];
    let bytes = text.as_bytes();
    for i in 0..bytes.len() {
        if i > 0 && is_word_byte(bytes[i - 1]) {
            continue;
        }
        for key in keys {
            if bytes[i..].starts_with(key.as_bytes()) {
                let mut j = i + key.len();
                while j < text.len() {
                    let ch = text[j..].chars().next().unwrap();
                    if ch.is_whitespace() {
                        j += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if bytes.get(j) == Some(&b'=') {
                    return true;
                }
            }
        }
    }
    false
}

fn status_checked_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = b"status=checked";
    for i in 0..bytes.len() {
        if bytes[i..].starts_with(needle) {
            let end = i + needle.len();
            let prev_ok = i == 0 || !is_word_byte(bytes[i - 1]);
            let next_ok = end >= bytes.len() || !is_word_byte(bytes[end]);
            if prev_ok && next_ok {
                return true;
            }
        }
    }
    false
}

fn clean_line(line: &str) -> String {
    let trimmed = line.trim();
    let stripped = trimmed.trim_start_matches(['>', '*', '-', '+', ' ', '\t']);
    stripped
        .replace('`', "")
        .replace('*', "")
        .trim()
        .to_string()
}

fn is_verdict_record(cleaned: &str) -> bool {
    if cleaned.is_empty() {
        return false;
    }
    if cleaned == "CheckedVerdict" {
        return true;
    }
    if let Some(rest) = cleaned.strip_prefix("CheckedVerdict") {
        let boundary = rest.is_empty()
            || !rest
                .chars()
                .next()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false);
        if boundary && verdict_fields_search(cleaned) {
            return true;
        }
    }
    if let Some(rest) = cleaned.strip_prefix("===VERDICT===") {
        let boundary = rest.is_empty()
            || rest
                .chars()
                .next()
                .map(char::is_whitespace)
                .unwrap_or(false);
        if boundary && status_checked_word(cleaned) {
            return true;
        }
    }
    false
}

fn is_kernel_record(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_uppercase() {
        return false;
    }
    let mut i = 1usize;
    while i < bytes.len()
        && (bytes[i].is_ascii_uppercase() || bytes[i].is_ascii_digit() || bytes[i] == b'_')
    {
        i += 1;
    }
    fn tail(text: &str, start: usize) -> bool {
        let bytes = text.as_bytes();
        let mut i = start;
        let ws_start = i;
        while i < bytes.len() {
            let ch = text[i..].chars().next().unwrap();
            if ch.is_whitespace() {
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        if i == ws_start || i >= bytes.len() {
            return false;
        }
        // hyps = 0 with word boundary after 0
        if text[i..].starts_with("hyps") {
            let mut j = i + 4;
            while j < bytes.len() {
                let ch = text[j..].chars().next().unwrap();
                if ch.is_whitespace() {
                    j += ch.len_utf8();
                } else {
                    break;
                }
            }
            if text[j..].starts_with('=') {
                j += 1;
                while j < bytes.len() {
                    let ch = text[j..].chars().next().unwrap();
                    if ch.is_whitespace() {
                        j += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if text[j..].starts_with('0') {
                    let end = j + 1;
                    if end >= bytes.len()
                        || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                    {
                        return true;
                    }
                }
            }
        }
        // key=value field then recurse
        if !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
            return false;
        }
        let mut j = i + 1;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'=' {
            return false;
        }
        j += 1;
        let val_start = j;
        while j < bytes.len() {
            let ch = text[j..].chars().next().unwrap();
            if ch.is_whitespace() {
                break;
            }
            j += ch.len_utf8();
        }
        if j == val_start {
            return false;
        }
        tail(text, j)
    }
    tail(text, i)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EvidenceLine {
    label: String,
    kind: String,
    line: String,
}

fn receipt_evidence(text: &str) -> Vec<EvidenceLine> {
    let mut checked = Vec::new();
    let mut kernel = Vec::new();
    for line in splitlines_py(text) {
        let cleaned = clean_line(line);
        if cleaned.is_empty() {
            continue;
        }
        if is_verdict_record(&cleaned) {
            checked.push(EvidenceLine {
                label: String::new(),
                kind: "CheckedVerdict".into(),
                line: cleaned,
            });
        } else if is_kernel_record(&cleaned) {
            kernel.push(EvidenceLine {
                label: String::new(),
                kind: "kernel-theorem".into(),
                line: cleaned,
            });
        }
    }
    checked.extend(kernel);
    checked
}

fn components(value: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for part in value.split(|c: char| matches!(c, '.' | '_' | ':' | '/' | '\\' | '-')) {
        if part.is_empty() {
            continue;
        }
        let low = part.to_ascii_lowercase();
        if !low.is_empty()
            && low
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        {
            out.insert(low);
        }
    }
    out
}

fn theorem_token_matches(text: &str) -> Vec<(usize, usize, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_uppercase() {
            i += 1;
            continue;
        }
        if i > 0 && is_word_byte(bytes[i - 1]) {
            i += 1;
            continue;
        }
        let start = i;
        let mut j = i + 1;
        while j < bytes.len()
            && (bytes[j].is_ascii_uppercase() || bytes[j].is_ascii_digit() || bytes[j] == b'_')
        {
            j += 1;
        }
        // Must contain at least one `_` followed by [A-Z0-9]+.
        let candidate = &text[start..j];
        let valid_shape = {
            let mut ok = false;
            let parts: Vec<&str> = candidate.split('_').collect();
            if parts.len() >= 2
                && !parts[0].is_empty()
                && parts.iter().skip(1).all(|p| !p.is_empty())
                && parts[0]
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                ok = true;
            }
            ok
        };
        let boundary = j >= bytes.len() || !is_word_byte(bytes[j]);
        if valid_shape && boundary {
            out.push((start, j, candidate.to_string()));
            i = j;
        } else {
            // Backtrack to the longest prefix ending in [A-Z0-9] with word boundary.
            let mut k = j;
            while k > start {
                if is_word_byte(bytes[k - 1]) && bytes[k - 1] != b'_' {
                    let cand = &text[start..k];
                    let parts: Vec<&str> = cand.split('_').collect();
                    let shape_ok = parts.len() >= 2
                        && !parts[0].is_empty()
                        && parts.iter().skip(1).all(|p| !p.is_empty())
                        && parts[0]
                            .chars()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
                    let bnd = k >= bytes.len() || !is_word_byte(bytes[k]);
                    if shape_ok && bnd {
                        out.push((start, k, cand.to_string()));
                        i = k;
                        break;
                    }
                }
                k -= 1;
            }
            if i == start {
                i += 1;
            }
        }
    }
    out
}

fn theorem_token_fullmatch(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_uppercase() {
        return false;
    }
    let parts: Vec<&str> = text.split('_').collect();
    if parts.len() < 2 {
        return false;
    }
    if parts[0].is_empty()
        || !parts[0]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return false;
    }
    parts.iter().skip(1).all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    })
}

fn field_values(text: &str) -> Vec<String> {
    let keys = ["theorem", "source", "task", "object", "name"];
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let mut matched = false;
        if i == 0 || !is_word_byte(bytes[i - 1]) {
            for key in keys {
                if bytes[i..].starts_with(key.as_bytes()) {
                    let mut j = i + key.len();
                    while j < bytes.len() {
                        let ch = text[j..].chars().next().unwrap();
                        if ch.is_whitespace() {
                            j += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    if j < bytes.len() && bytes[j] == b'=' {
                        j += 1;
                        while j < bytes.len() {
                            let ch = text[j..].chars().next().unwrap();
                            if ch.is_whitespace() {
                                j += ch.len_utf8();
                            } else {
                                break;
                            }
                        }
                        let start = j;
                        while j < bytes.len() {
                            let ch = text[j..].chars().next().unwrap();
                            if ch.is_whitespace() || ch == ',' || ch == ';' {
                                break;
                            }
                            j += ch.len_utf8();
                        }
                        if j > start {
                            out.push(text[start..j].to_string());
                            i = j;
                            matched = true;
                            break;
                        }
                    }
                }
            }
        }
        if !matched {
            i += 1;
        }
    }
    out
}

fn build_known_candidates(receipts: &[(String, String)]) -> BTreeSet<String> {
    let mut candidates: BTreeSet<String> =
        KNOWN_CANDIDATES.iter().map(|s| (*s).to_string()).collect();
    for (_, text) in receipts {
        for (_, _, token) in theorem_token_matches(text) {
            candidates.extend(components(&token));
        }
        for value in field_values(text) {
            let trimmed = value.trim_matches(['"', '\'', '`']);
            candidates.extend(components(trimmed));
        }
    }
    for generic in GENERIC_COMPONENTS {
        candidates.remove(*generic);
    }
    candidates
}

fn subject_targets(subject: &str, known: &BTreeSet<String>) -> Vec<(String, String)> {
    let mut targets = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (_, _, token) in theorem_token_matches(subject) {
        if seen.insert(token.clone()) {
            targets.push(("theorem".into(), token));
        }
    }
    let bytes = subject.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !bytes[i].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let raw = &subject[start..i];
        let low = raw.to_ascii_lowercase();
        if seen.contains(&low) {
            continue;
        }
        if known.contains(&low) && !is_generic(&low) {
            seen.insert(low.clone());
            targets.push(("candidate".into(), low));
        }
    }
    targets
}

fn boundary_search(haystack: &str, needle: &str, theorem: bool) -> bool {
    if needle.is_empty() {
        return true;
    }
    let hay_lower = if theorem {
        haystack.to_string()
    } else {
        haystack.to_ascii_lowercase()
    };
    let needle_cmp = if theorem {
        needle.to_string()
    } else {
        needle.to_ascii_lowercase()
    };
    let bytes = hay_lower.as_bytes();
    let mut offset = 0usize;
    while let Some(found) = hay_lower[offset..].find(&needle_cmp) {
        let start = offset + found;
        let end = start + needle_cmp.len();
        let left_ok = if theorem {
            start == 0 || !is_word_byte(bytes[start - 1])
        } else {
            start == 0 || !bytes[start - 1].is_ascii_alphanumeric()
        };
        let right_ok = if theorem {
            end >= bytes.len() || !is_word_byte(bytes[end])
        } else {
            end >= bytes.len() || !bytes[end].is_ascii_alphanumeric()
        };
        if left_ok && right_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

fn line_names_target(line: &str, target: &(String, String)) -> bool {
    if target.0 == "theorem" {
        boundary_search(line, &target.1, true)
    } else {
        boundary_search(line, &target.1, false)
    }
}

fn line_matches_targets(line: &str, targets: &[(String, String)]) -> bool {
    targets.iter().all(|target| line_names_target(line, target))
}

const BINDING_KEYS: &[&str] = &[
    "claim_evidence_sha256",
    "claim_evidence",
    "admission_record",
    "record_sha256",
    "answer_sha256",
    "object_sha256",
    "transition",
    "target",
    "status",
];

fn match_binding_field(cleaned: &str) -> Option<(String, String)> {
    let lower = cleaned.to_ascii_lowercase();
    for key in BINDING_KEYS {
        if lower.starts_with(key) {
            let mut j = key.len();
            let bytes = cleaned.as_bytes();
            while j < bytes.len() {
                let ch = cleaned[j..].chars().next().unwrap();
                if ch.is_whitespace() {
                    j += ch.len_utf8();
                } else {
                    break;
                }
            }
            if j < bytes.len() && bytes[j] == b'=' {
                let mut rest = &cleaned[j + 1..];
                // `\s*` before `(.+)`: skip leading whitespace, require one char.
                while let Some(ch) = rest.chars().next() {
                    if ch.is_whitespace() {
                        rest = &rest[ch.len_utf8()..];
                    } else {
                        break;
                    }
                }
                if rest.is_empty() {
                    return None;
                }
                return Some(((*key).to_string(), rest.trim().to_string()));
            }
        }
    }
    None
}

fn parse_binding_blocks(text: &str) -> Vec<BTreeMap<String, String>> {
    let mut blocks = Vec::new();
    let mut current: BTreeMap<String, String> = BTreeMap::new();
    let flush = |current: &mut BTreeMap<String, String>,
                 blocks: &mut Vec<BTreeMap<String, String>>| {
        if !current.is_empty() {
            blocks.push(std::mem::take(current));
        }
    };
    for raw in splitlines_py(text) {
        let cleaned = clean_line(raw);
        if cleaned.is_empty() {
            flush(&mut current, &mut blocks);
            continue;
        }
        let Some((key, value)) = match_binding_field(&cleaned) else {
            flush(&mut current, &mut blocks);
            continue;
        };
        if current.contains_key(&key) {
            flush(&mut current, &mut blocks);
        } else if key == "claim_evidence" || key == "admission_record" {
            let other = if key == "claim_evidence" {
                "admission_record"
            } else {
                "claim_evidence"
            };
            if current.contains_key(other) {
                flush(&mut current, &mut blocks);
            }
        }
        current.insert(key, value);
    }
    flush(&mut current, &mut blocks);
    blocks
}

fn evidence_blocks(receipts: &[(String, String)]) -> Vec<(String, BTreeMap<String, String>)> {
    let mut blocks = Vec::new();
    for (label, text) in receipts {
        for block in parse_binding_blocks(text) {
            blocks.push((label.clone(), block));
        }
    }
    blocks
}

fn block_transition(block: &BTreeMap<String, String>) -> String {
    let value = block
        .get("transition")
        .filter(|value| !value.is_empty())
        .or_else(|| block.get("status"))
        .cloned()
        .unwrap_or_default();
    value.trim().to_ascii_lowercase()
}

fn is_hex64_any(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn path_value<'a>(record: &'a Json, path: &[&str]) -> Option<&'a str> {
    let mut node = record;
    for key in path {
        node = node.get(key)?;
    }
    node.as_str()
}

fn dig(value: Option<&str>) -> String {
    value
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

fn record_answer_sha256(record: &Json) -> String {
    for path in [
        &["answer_sha256"][..],
        &["observation", "answer_sha256"][..],
        &["certificate", "answer_sha256"][..],
        &["adjudication", "answer_sha256"][..],
        &["digests", "answer_sha256"][..],
    ] {
        let value = dig(path_value(record, path));
        if !value.is_empty() {
            return value;
        }
    }
    String::new()
}

fn record_object_sha256(record: &Json) -> String {
    for path in [
        &["object_sha256"][..],
        &["verdict", "object_sha256"][..],
        &["adjudication", "object_sha256"][..],
        &["artifact", "sha256"][..],
        &["digests", "object_sha256"][..],
    ] {
        let value = dig(path_value(record, path));
        if !value.is_empty() {
            return value;
        }
    }
    String::new()
}

fn record_target(record: &Json) -> String {
    for path in [
        &["task"][..],
        &["observation", "task"][..],
        &["adjudication", "task"][..],
        &["verdict", "theorem"][..],
        &["transcript", "verdict_line", "theorem"][..],
        &["theorem"][..],
    ] {
        let value = path_value(record, path).map(str::trim).unwrap_or("");
        if !value.is_empty() {
            return value.to_string();
        }
    }
    String::new()
}

fn record_not_admitted(record: &Json) -> bool {
    match record {
        Json::Obj(map) => {
            for (key, value) in map {
                let low = key.to_ascii_lowercase();
                if (low == "admitted" || low == "admission") && matches!(value, Json::Bool(false)) {
                    return true;
                }
                if low == "status" || low == "transition" {
                    if let Json::Str(text) = value {
                        let lower = text.trim().to_ascii_lowercase();
                        if matches!(lower.as_str(), "refused" | "rejected" | "failed") {
                            return true;
                        }
                    }
                }
                if record_not_admitted(value) {
                    return true;
                }
            }
            false
        }
        Json::Arr(items) => items.iter().any(record_not_admitted),
        _ => false,
    }
}

fn value_names_value(haystack: &str, needle: &str) -> bool {
    let needle = needle.trim();
    if needle.is_empty() {
        return true;
    }
    if theorem_token_fullmatch(needle) {
        boundary_search(haystack, needle, true)
    } else {
        boundary_search(haystack, needle, false)
    }
}

#[derive(Debug, Clone, Default)]
struct EvalResult {
    ok: bool,
    reason: String,
    evidence: Option<EvidenceLine>,
    #[allow(dead_code)]
    block: Option<BTreeMap<String, String>>,
    evidence_lines: Vec<EvidenceLine>,
}

type Reader<'a> = Option<&'a dyn Fn(&str) -> Option<Vec<u8>>>;

fn evaluate_closure(
    blocks: &[(String, BTreeMap<String, String>)],
    targets: &[(String, String)],
    reader: Reader<'_>,
) -> EvalResult {
    let claim_blocks: Vec<&(String, BTreeMap<String, String>)> = blocks
        .iter()
        .filter(|(_, block)| block.contains_key("claim_evidence"))
        .collect();
    if claim_blocks.is_empty() {
        return EvalResult {
            ok: false,
            reason: "subject-claim-without-verdict".into(),
            ..EvalResult::default()
        };
    }
    let mut first_failure: Option<EvalResult> = None;
    let set_failure = |first: &mut Option<EvalResult>,
                       reason: &str,
                       block: &BTreeMap<String, String>,
                       evidence_lines: Vec<EvidenceLine>| {
        if first.is_none() {
            *first = Some(EvalResult {
                ok: false,
                reason: reason.to_string(),
                evidence: None,
                block: Some(block.clone()),
                evidence_lines,
            });
        }
    };
    for (_, block) in claim_blocks {
        let path = block.get("claim_evidence").map(|s| s.trim()).unwrap_or("");
        let digest = block
            .get("claim_evidence_sha256")
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let target = block.get("target").map(|s| s.trim()).unwrap_or("");
        if path.is_empty() || !is_hex64_any(&digest) || block_transition(block) != "checked" {
            set_failure(
                &mut first_failure,
                "subject-claim-without-verdict",
                block,
                Vec::new(),
            );
            continue;
        }
        let data = reader.and_then(|read| read(path));
        let Some(data) = data else {
            set_failure(
                &mut first_failure,
                "subject-claim-evidence-unreadable",
                block,
                Vec::new(),
            );
            continue;
        };
        if sha256::hex(&data) != digest {
            set_failure(
                &mut first_failure,
                "subject-claim-evidence-digest-mismatch",
                block,
                Vec::new(),
            );
            continue;
        }
        let text = String::from_utf8_lossy(&data).into_owned();
        if !targets.is_empty()
            && (target.is_empty() || !targets.iter().all(|t| line_names_target(target, t)))
        {
            set_failure(
                &mut first_failure,
                "subject-verdict-theorem-mismatch",
                block,
                Vec::new(),
            );
            continue;
        }
        let verdicts: Vec<EvidenceLine> = receipt_evidence(&text)
            .into_iter()
            .map(|mut line| {
                line.label = path.to_string();
                line
            })
            .collect();
        if verdicts.is_empty() {
            set_failure(
                &mut first_failure,
                "subject-claim-evidence-without-verdict",
                block,
                Vec::new(),
            );
            continue;
        }
        let matched = verdicts
            .iter()
            .find(|line| line_matches_targets(&line.line, targets))
            .cloned();
        match matched {
            Some(evidence) => {
                return EvalResult {
                    ok: true,
                    reason: String::new(),
                    evidence: Some(evidence),
                    block: Some(block.clone()),
                    evidence_lines: Vec::new(),
                }
            }
            None => {
                set_failure(
                    &mut first_failure,
                    "subject-verdict-theorem-mismatch",
                    block,
                    verdicts,
                );
            }
        }
    }
    first_failure.unwrap_or_else(|| EvalResult {
        ok: false,
        reason: "subject-claim-without-verdict".into(),
        ..EvalResult::default()
    })
}

fn evaluate_admission(
    blocks: &[(String, BTreeMap<String, String>)],
    targets: &[(String, String)],
    reader: Reader<'_>,
) -> EvalResult {
    let admission_blocks: Vec<&(String, BTreeMap<String, String>)> = blocks
        .iter()
        .filter(|(_, block)| block.contains_key("admission_record"))
        .collect();
    if admission_blocks.is_empty() {
        return EvalResult {
            ok: false,
            reason: "subject-admission-without-strict-admission".into(),
            ..EvalResult::default()
        };
    }
    let mut first_failure: Option<EvalResult> = None;
    let set_failure =
        |first: &mut Option<EvalResult>, reason: &str, block: &BTreeMap<String, String>| {
            if first.is_none() {
                *first = Some(EvalResult {
                    ok: false,
                    reason: reason.to_string(),
                    evidence: None,
                    block: Some(block.clone()),
                    evidence_lines: Vec::new(),
                });
            }
        };
    for (_, block) in admission_blocks {
        let path = block
            .get("admission_record")
            .map(|s| s.trim())
            .unwrap_or("");
        let digest = block
            .get("record_sha256")
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let answer = block
            .get("answer_sha256")
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let object = block
            .get("object_sha256")
            .map(|s| s.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let target = block.get("target").map(|s| s.trim()).unwrap_or("");
        if path.is_empty()
            || !is_hex64_any(&digest)
            || !is_hex64_any(&answer)
            || !is_hex64_any(&object)
            || block_transition(block) != "admitted"
        {
            set_failure(
                &mut first_failure,
                "subject-admission-without-strict-admission",
                block,
            );
            continue;
        }
        let data = reader.and_then(|read| read(path));
        let Some(data) = data else {
            set_failure(
                &mut first_failure,
                "subject-admission-record-unreadable",
                block,
            );
            continue;
        };
        if sha256::hex(&data) != digest {
            set_failure(
                &mut first_failure,
                "subject-admission-record-digest-mismatch",
                block,
            );
            continue;
        }
        let record = json::parse(&data).ok();
        let Some(record) = record.filter(|value| matches!(value, Json::Obj(_))) else {
            set_failure(
                &mut first_failure,
                "subject-admission-record-unreadable",
                block,
            );
            continue;
        };
        let record_answer = record_answer_sha256(&record);
        let record_object = record_object_sha256(&record);
        let record_task = record_target(&record);
        if record_answer.is_empty() || record_object.is_empty() || record_task.is_empty() {
            set_failure(
                &mut first_failure,
                "subject-admission-record-identity-mismatch",
                block,
            );
            continue;
        }
        if record_answer != answer || record_object != object {
            set_failure(
                &mut first_failure,
                "subject-admission-record-identity-mismatch",
                block,
            );
            continue;
        }
        if record_not_admitted(&record) {
            set_failure(
                &mut first_failure,
                "subject-admission-record-refused",
                block,
            );
            continue;
        }
        if !targets.is_empty() {
            if target.is_empty() || !targets.iter().all(|t| line_names_target(target, t)) {
                set_failure(
                    &mut first_failure,
                    "subject-admission-record-target-mismatch",
                    block,
                );
                continue;
            }
            if !value_names_value(&record_task, target) {
                set_failure(
                    &mut first_failure,
                    "subject-admission-record-target-mismatch",
                    block,
                );
                continue;
            }
            if !targets.iter().all(|t| line_names_target(&record_task, t)) {
                set_failure(
                    &mut first_failure,
                    "subject-admission-record-target-mismatch",
                    block,
                );
                continue;
            }
        } else if !target.is_empty() && !value_names_value(&record_task, target) {
            set_failure(
                &mut first_failure,
                "subject-admission-record-target-mismatch",
                block,
            );
            continue;
        }
        let summary = format!(
            "record={record_task} answer_sha256={record_answer} object_sha256={record_object} transition=admitted"
        );
        return EvalResult {
            ok: true,
            reason: String::new(),
            evidence: Some(EvidenceLine {
                label: path.to_string(),
                kind: "admission-record".into(),
                line: summary,
            }),
            block: Some(block.clone()),
            evidence_lines: Vec::new(),
        };
    }
    first_failure.unwrap_or_else(|| EvalResult {
        ok: false,
        reason: "subject-admission-without-strict-admission".into(),
        ..EvalResult::default()
    })
}

#[derive(Debug, Clone)]
struct Decision {
    status: String,
    reason: String,
    closure_words: Vec<String>,
    admission_words: Vec<String>,
    targets: Vec<(String, String)>,
    verdict_evidence: Option<EvidenceLine>,
    admission_evidence: Option<EvidenceLine>,
    evidence_lines: Vec<EvidenceLine>,
}

fn decide(subject: &str, receipts: &[(String, String)], reader: Reader<'_>) -> Decision {
    let closure = claim_words(subject);
    let admission = admission_words(subject);
    let mut decision = Decision {
        status: "pass".into(),
        reason: "no-claim-word".into(),
        closure_words: closure.clone(),
        admission_words: admission.clone(),
        targets: Vec::new(),
        verdict_evidence: None,
        admission_evidence: None,
        evidence_lines: Vec::new(),
    };
    if closure.is_empty() && admission.is_empty() {
        return decision;
    }
    let known = build_known_candidates(receipts);
    let targets = subject_targets(subject, &known);
    decision.targets = targets.clone();
    let blocks = evidence_blocks(receipts);
    if !closure.is_empty() {
        let result = evaluate_closure(&blocks, &targets, reader);
        if !result.ok {
            decision.status = "refuse".into();
            decision.reason = result.reason;
            decision.evidence_lines = result.evidence_lines;
            return decision;
        }
        decision.verdict_evidence = result.evidence;
    }
    if !admission.is_empty() {
        let result = evaluate_admission(&blocks, &targets, reader);
        if !result.ok {
            decision.status = "refuse".into();
            decision.reason = result.reason;
            return decision;
        }
        decision.admission_evidence = result.evidence;
    }
    decision.status = "pass".into();
    decision.reason = "evidence-matched".into();
    decision
}

/// Output sink so the checker can run in-process with captured output.
pub trait Emit {
    fn out(&mut self, line: &str);
    fn err(&mut self, line: &str);
}

pub struct StdEmit;

impl Emit for StdEmit {
    fn out(&mut self, line: &str) {
        println!("{line}");
    }
    fn err(&mut self, line: &str) {
        eprintln!("{line}");
    }
}

#[derive(Default)]
pub struct BufEmit {
    pub out: String,
    pub err: String,
}

impl Emit for BufEmit {
    fn out(&mut self, line: &str) {
        self.out.push_str(line);
        self.out.push('\n');
    }
    fn err(&mut self, line: &str) {
        self.err.push_str(line);
        self.err.push('\n');
    }
}

fn report_emit<E: Emit>(subject: &str, decision: &Decision, emit: &mut E) -> i32 {
    let quote = |text: &str| json::quote_string(text);
    if decision.status == "pass" {
        if decision.reason == "no-claim-word" {
            emit.out(&format!(
                "PASS subject={} reason=no-claim-word",
                quote(subject)
            ));
            return 0;
        }
        let mut parts = vec![format!("PASS subject={}", quote(subject))];
        if !decision.closure_words.is_empty() {
            parts.push(format!("words={}", decision.closure_words.join(",")));
        }
        if !decision.admission_words.is_empty() {
            parts.push(format!(
                "admission_words={}",
                decision.admission_words.join(",")
            ));
        }
        if !decision.targets.is_empty() {
            parts.push(format!(
                "targets={}",
                decision
                    .targets
                    .iter()
                    .map(|(_, text)| text.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        if let Some(evidence) = &decision.verdict_evidence {
            parts.push(format!(
                "receipt={} evidence={} line={}",
                evidence.label,
                evidence.kind,
                quote(&evidence.line)
            ));
        }
        if let Some(evidence) = &decision.admission_evidence {
            parts.push(format!(
                "admission_receipt={} admission_evidence={} admission_line={}",
                evidence.label,
                evidence.kind,
                quote(&evidence.line)
            ));
        }
        emit.out(&parts.join(" "));
        return 0;
    }
    let mut parts = vec![format!("REFUSED {}", decision.reason)];
    if !decision.closure_words.is_empty() {
        parts.push(format!("words={}", decision.closure_words.join(",")));
    }
    if !decision.admission_words.is_empty() {
        parts.push(format!(
            "admission_words={}",
            decision.admission_words.join(",")
        ));
    }
    if !decision.targets.is_empty() {
        parts.push(format!(
            "targets={}",
            decision
                .targets
                .iter()
                .map(|(_, text)| text.as_str())
                .collect::<Vec<_>>()
                .join(",")
        ));
    }
    parts.push(format!("subject={}", quote(subject)));
    emit.out(&parts.join(" "));

    let hint = match decision.reason.as_str() {
        "subject-claim-without-verdict" => Some("a closure claim needs a receipt block: claim_evidence=<path> claim_evidence_sha256=<64 hex> transition=checked [target=...]"),
        "subject-claim-evidence-unreadable" => Some("the named claim_evidence is not a readable repository file"),
        "subject-claim-evidence-digest-mismatch" => Some("claim_evidence bytes do not match claim_evidence_sha256"),
        "subject-claim-evidence-without-verdict" => Some("the named claim_evidence contains no CheckedVerdict or kernel-theorem line"),
        "subject-admission-without-strict-admission" => Some("an admission claim needs a receipt block: admission_record=<path> record_sha256=<64 hex> answer_sha256=<64 hex> object_sha256=<64 hex> transition=admitted [target=...]; a banner alone is not authority"),
        "subject-admission-record-unreadable" => Some("the named admission_record is not a readable JSON object"),
        "subject-admission-record-digest-mismatch" => Some("admission_record bytes do not match record_sha256"),
        "subject-admission-record-identity-mismatch" => Some("the record's answer_sha256/object_sha256/task do not match the block"),
        "subject-admission-record-refused" => Some("the record says admitted/admission is false or reports a refused status"),
        "subject-admission-record-target-mismatch" => Some("the record's task/theorem does not match target= or the subject"),
        _ => None,
    };
    if let Some(hint) = hint {
        emit.err(&format!("  {hint}"));
    } else if decision.reason == "subject-verdict-theorem-mismatch" {
        if !decision.targets.is_empty() {
            let missing: Vec<&str> = decision
                .targets
                .iter()
                .map(|(_, text)| text.as_str())
                .collect();
            emit.err(&format!(
                "  the qualifying line/block does not name: {}",
                missing.join(", ")
            ));
        }
        for evidence in &decision.evidence_lines {
            emit.err(&format!("  evidence: {}", evidence.line));
        }
    }
    1
}

// ---------------------------------------------------------------------------
// Self-test cases
// ---------------------------------------------------------------------------

const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
const THEOREM: &str = "BIGNUM_MADD_CORRECT";
const ANSWER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OBJECT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const RECORD_PATH: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json";
const VERDICT_TEXT: &str =
    "CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e49 hyp=0 mask=[1, 2, 3]\n";
const KERNEL_TEXT: &str = "MADD_PASS_CARRIES hyps=0 stamp=[1; 2; 3]\n";
const PROVE_TEXT: &str = "let th = prove (concl, NUM_RING) in\n";
const ADMISSION_SUBJECT: &str = "T11.66.3b: the emitter-only x86 madd answer is admitted";

fn hash_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn closure_block(
    evidence: &str,
    text: &str,
    target: Option<&str>,
    digest: Option<&str>,
    transition: &str,
) -> String {
    let mut lines = vec![
        format!("claim_evidence={evidence}"),
        format!(
            "claim_evidence_sha256={}",
            digest
                .map(|value| value.to_string())
                .unwrap_or_else(|| hash_text(text))
        ),
        format!("transition={transition}"),
    ];
    if let Some(target) = target {
        lines.push(format!("target={target}"));
    }
    lines.join("\n") + "\n"
}

fn admission_json(admitted: Option<bool>, status: &str) -> String {
    let mut verdict = Json::object([
        ("status", Json::Str(status.into())),
        ("object_sha256", Json::Str(OBJECT.into())),
        ("theorem", Json::Str(THEOREM.into())),
    ]);
    if let Some(value) = admitted {
        if let Some(obj) = verdict.as_obj_mut() {
            obj.insert("admitted".into(), Json::Bool(value));
        }
    }
    let record = Json::object([
        ("schema", Json::Str("bound-observation/v1".into())),
        ("task", Json::Str(TASK.into())),
        (
            "observation",
            Json::object([
                ("status", Json::Str(status.into())),
                ("answer_sha256", Json::Str(ANSWER.into())),
                ("task", Json::Str(TASK.into())),
            ]),
        ),
        ("verdict", verdict),
        (
            "adjudication",
            Json::object([
                ("answer_sha256", Json::Str(ANSWER.into())),
                ("object_sha256", Json::Str(OBJECT.into())),
                ("task", Json::Str(TASK.into())),
            ]),
        ),
    ]);
    gov_util::encode_python_default_sorted(&record)
}

fn admission_block(
    record_text: &str,
    target: &str,
    digest: Option<&str>,
    answer: &str,
    object: &str,
    transition: &str,
) -> String {
    [
        format!("admission_record={RECORD_PATH}"),
        format!(
            "record_sha256={}",
            digest
                .map(|value| value.to_string())
                .unwrap_or_else(|| hash_text(record_text))
        ),
        format!("answer_sha256={answer}"),
        format!("object_sha256={object}"),
        format!("transition={transition}"),
        format!("target={target}"),
    ]
    .join("\n")
        + "\n"
}

struct SelfCase {
    name: &'static str,
    subject: String,
    receipts: Vec<(String, String)>,
    expect_pass: bool,
    expect_reason: Option<&'static str>,
    records: BTreeMap<String, String>,
}

fn admission_cases(valid_record: &str) -> Vec<SelfCase> {
    let mut records = BTreeMap::new();
    records.insert(RECORD_PATH.to_string(), valid_record.to_string());
    let valid_receipt = admission_block(valid_record, TASK, None, ANSWER, OBJECT, "admitted");
    let admitted_false = admission_json(Some(false), "checked");
    let mut false_records = BTreeMap::new();
    false_records.insert(RECORD_PATH.to_string(), admitted_false.clone());
    vec![
        SelfCase {
            name: "admitted-with-valid-record-passes",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![("r.md".into(), valid_receipt.clone())],
            expect_pass: true,
            expect_reason: None,
            records: records.clone(),
        },
        SelfCase {
            name: "admission-record-digest-mismatch-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![(
                "r.md".into(),
                admission_block(
                    valid_record,
                    TASK,
                    Some(&"0".repeat(64)),
                    ANSWER,
                    OBJECT,
                    "admitted",
                ),
            )],
            expect_pass: false,
            expect_reason: Some("subject-admission-record-digest-mismatch"),
            records: records.clone(),
        },
        SelfCase {
            name: "admission-record-identity-mismatch-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![(
                "r.md".into(),
                admission_block(
                    valid_record,
                    TASK,
                    None,
                    &"c".repeat(64),
                    OBJECT,
                    "admitted",
                ),
            )],
            expect_pass: false,
            expect_reason: Some("subject-admission-record-identity-mismatch"),
            records: records.clone(),
        },
        SelfCase {
            name: "admission-record-target-mismatch-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![(
                "r.md".into(),
                admission_block(
                    valid_record,
                    "BIGNUM_ADD_CORRECT",
                    None,
                    ANSWER,
                    OBJECT,
                    "admitted",
                ),
            )],
            expect_pass: false,
            expect_reason: Some("subject-admission-record-target-mismatch"),
            records: records.clone(),
        },
        SelfCase {
            name: "admission-record-refused-if-admitted-false",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![(
                "r.md".into(),
                admission_block(&admitted_false, TASK, None, ANSWER, OBJECT, "admitted"),
            )],
            expect_pass: false,
            expect_reason: Some("subject-admission-record-refused"),
            records: false_records,
        },
        SelfCase {
            name: "admission-record-unreadable-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![("r.md".into(), valid_receipt.clone())],
            expect_pass: false,
            expect_reason: Some("subject-admission-record-unreadable"),
            records: BTreeMap::new(),
        },
    ]
}

fn self_test_cases() -> Vec<SelfCase> {
    let valid_record = admission_json(None, "checked");
    let valid_receipt = admission_block(&valid_record, TASK, None, ANSWER, OBJECT, "admitted");
    let mut verdict_records = BTreeMap::new();
    verdict_records.insert("evidence.md".into(), VERDICT_TEXT.into());
    let mut kernel_records = BTreeMap::new();
    kernel_records.insert("kernel.md".into(), KERNEL_TEXT.into());
    let mut prove_records = BTreeMap::new();
    prove_records.insert("prove.md".into(), PROVE_TEXT.into());
    let mut unrelated_records = BTreeMap::new();
    unrelated_records.insert("unrelated.md".into(), "no verdict here\n".into());
    let mut add_records = BTreeMap::new();
    add_records.insert(
        "add.md".into(),
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0\n".into(),
    );
    let mut add_source_records = BTreeMap::new();
    add_source_records.insert(
        "add.md".into(),
        "CheckedVerdict theorem=BIGNUM_ADD_CORRECT source=arm.bignum_add.BIGNUM_ADD_CORRECT\n"
            .into(),
    );
    let mut both_records = BTreeMap::new();
    both_records.insert("evidence.md".into(), VERDICT_TEXT.into());
    both_records.insert(RECORD_PATH.into(), valid_record.clone());
    let mut closure_records = BTreeMap::new();
    closure_records.insert("evidence.md".into(), VERDICT_TEXT.into());

    let mut cases = vec![
        SelfCase {
            name: "benign-subject-passes",
            subject: "T11.77: record the subject rule and advance the queue".into(),
            receipts: vec![],
            expect_pass: true,
            expect_reason: None,
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "hyphenated-strict-admission-is-not-a-claim",
            subject: "T11.77: add the fresh-name and strict-admission items".into(),
            receipts: vec![],
            expect_pass: true,
            expect_reason: None,
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "standalone-admission-is-a-claim",
            subject: "T11.x: record the admission gate".into(),
            receipts: vec![],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "admits-is-an-admission-claim",
            subject: "T11.x: the answer admits the claim".into(),
            receipts: vec![],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "close-without-receipt-refused",
            subject: "T11.66.3b: close the terminal exit stitch architecture-neutrally".into(),
            receipts: vec![],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "close-with-bound-verdict-passes",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block("evidence.md", VERDICT_TEXT, Some(THEOREM), None, "checked"),
            )],
            expect_pass: true,
            expect_reason: None,
            records: verdict_records,
        },
        SelfCase {
            name: "close-with-kernel-record-passes",
            subject: "T11.73: prove the last-term product".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block("kernel.md", KERNEL_TEXT, None, None, "checked"),
            )],
            expect_pass: true,
            expect_reason: None,
            records: kernel_records,
        },
        SelfCase {
            name: "close-with-prove-block-alone-refused",
            subject: "T11.73: prove the last-term product".into(),
            receipts: vec![("r.md".into(), PROVE_TEXT.into())],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "prove-block-as-claim-evidence-refused",
            subject: "T11.73: prove the last-term product".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block("prove.md", PROVE_TEXT, None, None, "checked"),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-evidence-without-verdict"),
            records: prove_records,
        },
        SelfCase {
            name: "claim-evidence-digest-mismatch-refused",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block(
                    "evidence.md",
                    VERDICT_TEXT,
                    Some(THEOREM),
                    Some(&"0".repeat(64)),
                    "checked",
                ),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-evidence-digest-mismatch"),
            records: {
                let mut map = BTreeMap::new();
                map.insert("evidence.md".into(), VERDICT_TEXT.into());
                map
            },
        },
        SelfCase {
            name: "claim-evidence-unreadable-refused",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block("missing.md", VERDICT_TEXT, Some(THEOREM), None, "checked"),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-evidence-unreadable"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "unrelated-receipt-verdict-refused",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![(
                "r.md".into(),
                "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0\n".into(),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "unrelated-claim-evidence-refused",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![
                (
                    "r.md".into(),
                    closure_block("unrelated.md", "no verdict here\n", Some(THEOREM), None, "checked"),
                ),
                ("other.md".into(), VERDICT_TEXT.into()),
            ],
            expect_pass: false,
            expect_reason: Some("subject-claim-evidence-without-verdict"),
            records: unrelated_records,
        },
        SelfCase {
            name: "theorem-match-passes",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block("evidence.md", VERDICT_TEXT, Some(THEOREM), None, "checked"),
            )],
            expect_pass: true,
            expect_reason: None,
            records: {
                let mut map = BTreeMap::new();
                map.insert("evidence.md".into(), VERDICT_TEXT.into());
                map
            },
        },
        SelfCase {
            name: "theorem-mismatch-refused",
            subject: "T11.x: close BIGNUM_MADD_CORRECT".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block(
                    "add.md",
                    "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0\n",
                    Some(THEOREM),
                    None,
                    "checked",
                ),
            )],
            expect_pass: false,
            expect_reason: Some("subject-verdict-theorem-mismatch"),
            records: add_records,
        },
        SelfCase {
            name: "candidate-match-passes",
            subject: "T11.x: close the madd candidate".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block("evidence.md", VERDICT_TEXT, Some(TASK), None, "checked"),
            )],
            expect_pass: true,
            expect_reason: None,
            records: {
                let mut map = BTreeMap::new();
                map.insert("evidence.md".into(), VERDICT_TEXT.into());
                map
            },
        },
        SelfCase {
            name: "candidate-mismatch-refused",
            subject: "T11.x: close the madd candidate".into(),
            receipts: vec![(
                "r.md".into(),
                closure_block(
                    "add.md",
                    "CheckedVerdict theorem=BIGNUM_ADD_CORRECT source=arm.bignum_add.BIGNUM_ADD_CORRECT\n",
                    Some(TASK),
                    None,
                    "checked",
                ),
            )],
            expect_pass: false,
            expect_reason: Some("subject-verdict-theorem-mismatch"),
            records: add_source_records,
        },
        SelfCase {
            name: "admitted-without-receipt-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "admitted-with-only-checkedverdict-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![("r.md".into(), VERDICT_TEXT.into())],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "admitted-with-sealed-banner-only-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![(
                "r.md".into(),
                "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n".into(),
            )],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "admitted-with-status-banner-only-refused",
            subject: ADMISSION_SUBJECT.into(),
            receipts: vec![(
                "r.md".into(),
                "status=admitted theorem=BIGNUM_MADD_CORRECT source=x86.bignum_madd.BIGNUM_MADD_CORRECT\n".into(),
            )],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: BTreeMap::new(),
        },
    ];
    cases.extend(admission_cases(&valid_record));
    cases.extend(vec![
        SelfCase {
            name: "both-closure-and-admission-pass",
            subject: "T11.x: close the madd candidate and the answer is admitted".into(),
            receipts: vec![
                (
                    "v.md".into(),
                    closure_block("evidence.md", VERDICT_TEXT, Some(TASK), None, "checked"),
                ),
                ("a.md".into(), valid_receipt),
            ],
            expect_pass: true,
            expect_reason: None,
            records: both_records,
        },
        SelfCase {
            name: "closure-without-admission-refused",
            subject: "T11.x: close the madd candidate and the answer is admitted".into(),
            receipts: vec![
                (
                    "v.md".into(),
                    closure_block("evidence.md", VERDICT_TEXT, Some(TASK), None, "checked"),
                ),
                (
                    "a.md".into(),
                    "sealed: ADMITTED theorem=BIGNUM_MADD_CORRECT\n".into(),
                ),
            ],
            expect_pass: false,
            expect_reason: Some("subject-admission-without-strict-admission"),
            records: closure_records,
        },
        SelfCase {
            name: "negative-prose-is-not-a-verdict",
            subject: "T11.x: close the candidate".into(),
            receipts: vec![(
                "r.md".into(),
                "The sealed path returns no `CheckedVerdict`; the residual is 6.\n".into(),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "prose-mentioning-hyps-is-not-a-record",
            subject: "T11.73: prove the last-term product".into(),
            receipts: vec![(
                "r.md".into(),
                "The constructor `MADD_PASS_CARRIES` is proved with `hyps=0` in the stamped kernel.\n".into(),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "hyps-alone-is-not-a-record",
            subject: "T11.73: prove the last-term product".into(),
            receipts: vec![("r.md".into(), "# hyps=0\n".into())],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
        SelfCase {
            name: "fabricated-receipt-refused",
            subject: "T11.x: close the candidate".into(),
            receipts: vec![(
                "r.md".into(),
                "This receipt intends to close the candidate later.\n".into(),
            )],
            expect_pass: false,
            expect_reason: Some("subject-claim-without-verdict"),
            records: BTreeMap::new(),
        },
    ]);
    cases
}

pub fn self_test() -> i32 {
    let cases = self_test_cases();
    let mut failures = 0usize;
    for case in &cases {
        let records = &case.records;
        let reader = |path: &str| -> Option<Vec<u8>> {
            records.get(path).map(|text| text.as_bytes().to_vec())
        };
        let decision = decide(&case.subject, &case.receipts, Some(&reader));
        let got_pass = decision.status == "pass";
        let reason_ok = case.expect_pass || Some(decision.reason.as_str()) == case.expect_reason;
        let ok = got_pass == case.expect_pass && reason_ok;
        let detail = if ok {
            String::new()
        } else {
            format!(
                " (got {}/{}, expected pass={}/{})",
                decision.status,
                decision.reason,
                case.expect_pass,
                case.expect_reason.unwrap_or("None")
            )
        };
        println!(
            "commit_subject_check self-test {} {}{}",
            if ok { "ok" } else { "FAIL" },
            case.name,
            detail
        );
        if !ok {
            failures += 1;
        }
    }
    if failures > 0 {
        println!("commit_subject_check self-test FAILED: {failures} case(s)");
        return 1;
    }
    println!("commit_subject_check self-test ok: {} cases", cases.len());
    0
}

// ---------------------------------------------------------------------------
// Git and file inputs
// ---------------------------------------------------------------------------

fn git_capture(repo: &str, args: &[&str]) -> Option<subprocess::SubprocessOutput> {
    let mut argv = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "-C".to_string(),
        repo.to_string(),
    ];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    subprocess::run(
        &argv,
        &SubprocessOptions {
            max_output_bytes: 64 * 1024 * 1024,
            new_process_group: false,
            ..SubprocessOptions::default()
        },
    )
    .ok()
}

fn resolve_root(path: &str) -> Option<String> {
    let out = git_capture(path, &["rev-parse", "--show-toplevel"])?;
    if out.success {
        return Some(out.stdout_lossy().trim().to_string());
    }
    if Path::new(path).is_dir() {
        return Some(
            gov_util::abspath(Path::new(path))
                .to_string_lossy()
                .into_owned(),
        );
    }
    None
}

fn read_text(path: &str) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn stdin_text() -> String {
    #[cfg(unix)]
    {
        // SAFETY: isatty and poll only inspect fd 0.
        unsafe {
            if libc::isatty(0) == 1 {
                return String::new();
            }
            let mut pfd = libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            };
            let ready = libc::poll(&mut pfd, 1, 0);
            if ready <= 0 {
                return String::new();
            }
        }
    }
    let mut text = String::new();
    let mut stdin = std::io::stdin();
    let _ = stdin.read_to_string(&mut text);
    text
}

fn commit_message(root: &str) -> String {
    let Some(out) = git_capture(root, &["rev-parse", "--git-path", "COMMIT_EDITMSG"]) else {
        return String::new();
    };
    if !out.success {
        return String::new();
    }
    let path = out.stdout_lossy().trim().to_string();
    if path.is_empty() {
        return String::new();
    }
    let mut path_buf = PathBuf::from(&path);
    if !path_buf.is_absolute() {
        path_buf = Path::new(root).join(path_buf);
    }
    if path_buf.is_file() {
        read_text(&path_buf.to_string_lossy())
    } else {
        String::new()
    }
}

fn index_text(root: &str, path: &str) -> String {
    let spec = format!(":{path}");
    match git_capture(root, &["show", &spec]) {
        Some(out) if out.success => out.stdout_lossy(),
        _ => String::new(),
    }
}

fn git_bytes(repo: &str, args: &[&str]) -> Option<(i32, Vec<u8>, Vec<u8>)> {
    let mut argv = vec![
        "git".to_string(),
        "--no-optional-locks".to_string(),
        "-C".to_string(),
        repo.to_string(),
    ];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    let out = subprocess::run(
        &argv,
        &SubprocessOptions {
            max_output_bytes: 64 * 1024 * 1024,
            new_process_group: false,
            ..SubprocessOptions::default()
        },
    )
    .ok()?;
    Some((out.exit_code.unwrap_or(-1), out.stdout, out.stderr))
}

struct RepoView {
    root: String,
    mode: String,
    rev: Option<String>,
}

impl RepoView {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let rel = path.trim();
        if rel.is_empty() || Path::new(rel).is_absolute() {
            return None;
        }
        let normalized = gov_util::normpath(Path::new(rel));
        let normalized_str = normalized.to_string_lossy().replace('\\', "/");
        if normalized_str == "." || normalized_str.starts_with("..") {
            return None;
        }
        if self.mode == "index" {
            let (code, stdout, _) =
                git_bytes(&self.root, &["show", &format!(":{normalized_str}")])?;
            return if code == 0 { Some(stdout) } else { None };
        }
        if self.mode == "commit" {
            let rev = self.rev.as_deref().unwrap_or("");
            let (code, stdout, _) =
                git_bytes(&self.root, &["show", &format!("{rev}:{normalized_str}")])?;
            return if code == 0 { Some(stdout) } else { None };
        }
        let full = Path::new(&self.root).join(&normalized);
        if full.is_file() {
            fs::read(full).ok()
        } else {
            None
        }
    }
}

fn commit_text(root: &str, rev: &str, path: &str) -> String {
    let spec = format!("{rev}:{path}");
    match git_capture(root, &["show", &spec]) {
        Some(out) if out.success => out.stdout_lossy(),
        _ => String::new(),
    }
}

fn staged_receipts(root: &str) -> Vec<(String, String)> {
    let Some(out) = git_capture(
        root,
        &["diff", "--cached", "--name-only", "--diff-filter=ACMRT"],
    ) else {
        return Vec::new();
    };
    let text = out.stdout_lossy();
    let mut receipts = Vec::new();
    for line in splitlines_py(&text) {
        if line.starts_with("research/receipts/") {
            receipts.push((line.to_string(), index_text(root, line)));
        }
    }
    receipts
}

fn commit_receipts(root: &str, rev: &str) -> Vec<(String, String)> {
    let Some(out) = git_capture(
        root,
        &[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "-r",
            "--root",
            rev,
        ],
    ) else {
        return Vec::new();
    };
    let text = out.stdout_lossy();
    let mut receipts = Vec::new();
    for line in splitlines_py(&text) {
        if line.starts_with("research/receipts/") {
            receipts.push((line.to_string(), commit_text(root, rev, line)));
        }
    }
    receipts
}

enum ExplicitError {
    NotFound(String),
    NotADirectory(String),
}

fn explicit_receipts(
    files: &[String],
    dirs: &[String],
) -> Result<Vec<(String, String)>, ExplicitError> {
    let mut receipts = Vec::new();
    for path in files {
        if !Path::new(path).is_file() {
            return Err(ExplicitError::NotFound(path.clone()));
        }
        receipts.push((path.clone(), read_text(path)));
    }
    fn walk(directory: &Path, receipts: &mut Vec<(String, String)>) -> Result<(), ExplicitError> {
        let mut entries: Vec<PathBuf> = fs::read_dir(directory)
            .map_err(|_| ExplicitError::NotADirectory(directory.to_string_lossy().into_owned()))?
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect();
        entries.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
        // Python os.walk visits files of the directory and recurses into dirs.
        let mut dirs = Vec::new();
        for path in entries {
            if path.is_dir() {
                dirs.push(path);
            } else if path.is_file() {
                receipts.push((
                    path.to_string_lossy().into_owned(),
                    read_text(&path.to_string_lossy()),
                ));
            }
        }
        for dir in dirs {
            walk(&dir, receipts)?;
        }
        Ok(())
    }
    for directory in dirs {
        if !Path::new(directory).is_dir() {
            return Err(ExplicitError::NotADirectory(directory.clone()));
        }
        walk(Path::new(directory), &mut receipts)?;
    }
    Ok(receipts)
}

fn dedupe(receipts: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (label, text) in receipts {
        if seen.insert(label.clone()) {
            out.push((label, text));
        }
    }
    out
}

fn subject_from_message(text: &str) -> String {
    for line in splitlines_py(text) {
        let stripped = line.trim();
        if stripped.is_empty() || stripped.starts_with('#') {
            continue;
        }
        return stripped.to_string();
    }
    String::new()
}

struct CliArgs {
    subject: Option<String>,
    staged: bool,
    commit: Option<String>,
    message_file: Option<String>,
    message_text: Option<String>,
    receipts: Vec<String>,
    receipt_dirs: Vec<String>,
    repo: String,
    selftest: bool,
}

fn parse_cli(args: &[String]) -> Result<CliArgs, i32> {
    let mut parsed = CliArgs {
        subject: None,
        staged: false,
        commit: None,
        message_file: None,
        message_text: None,
        receipts: Vec::new(),
        receipt_dirs: Vec::new(),
        repo: ".".into(),
        selftest: false,
    };
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--staged" => {
                parsed.staged = true;
                i += 1;
            }
            "--selftest" => {
                parsed.selftest = true;
                i += 1;
            }
            "--commit" | "--message-file" | "--message-text" | "--receipt" | "--receipt-dir"
            | "--repo" => {
                if i + 1 >= args.len() {
                    eprintln!(
                        "commit_subject_check: error: argument {}: expected one argument",
                        args[i]
                    );
                    return Err(2);
                }
                let value = args[i + 1].clone();
                match args[i].as_str() {
                    "--commit" => parsed.commit = Some(value),
                    "--message-file" => parsed.message_file = Some(value),
                    "--message-text" => parsed.message_text = Some(value),
                    "--receipt" => parsed.receipts.push(value),
                    "--receipt-dir" => parsed.receipt_dirs.push(value),
                    _ => parsed.repo = value,
                }
                i += 2;
            }
            "-h" | "--help" => {
                println!("usage: commit_subject_check [subject] [--staged] [--commit REV] [--message-file PATH] [--message-text TEXT] [--receipt PATH] [--receipt-dir DIR] [--repo DIR] [--selftest]");
                return Err(0);
            }
            other if other.starts_with('-') => {
                eprintln!("commit_subject_check: error: unrecognized arguments: {other}");
                return Err(2);
            }
            other => {
                if parsed.subject.is_some() {
                    eprintln!("commit_subject_check: error: unrecognized arguments: {other}");
                    return Err(2);
                }
                parsed.subject = Some(other.to_string());
                i += 1;
            }
        }
    }
    Ok(parsed)
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut emit = StdEmit;
    run_cli_emit(args, &mut emit)
}

/// Run the checker in-process and return `(rc, stdout + stderr)`.
pub fn run_cli_captured(args: &[String]) -> (i32, String) {
    let mut emit = BufEmit::default();
    let rc = run_cli_emit(args, &mut emit);
    let mut combined = emit.out;
    combined.push_str(&emit.err);
    (rc, combined)
}

fn run_cli_emit<E: Emit>(args: &[String], emit: &mut E) -> i32 {
    let parsed = match parse_cli(args) {
        Ok(values) => values,
        Err(code) => return code,
    };
    if parsed.selftest {
        return self_test();
    }
    let root = resolve_root(&parsed.repo);
    let mut receipts: Vec<(String, String)>;
    let subject: String;
    if let Some(commit) = &parsed.commit {
        if parsed.subject.is_some()
            || parsed.message_file.is_some()
            || parsed.message_text.is_some()
        {
            emit.err("commit_subject_check: give either --commit or a subject/message, not both");
            return 2;
        }
        let Some(root_ref) = root.as_deref() else {
            emit.err(&format!(
                "commit_subject_check: not a git repository: {}",
                parsed.repo
            ));
            return 2;
        };
        let subject_out = git_capture(root_ref, &["log", "-1", "--format=%s", commit]);
        let Some(subject_out) = subject_out else {
            emit.err(&format!("commit_subject_check: no such commit: {commit}"));
            return 2;
        };
        if !subject_out.success {
            emit.err(&format!("commit_subject_check: no such commit: {commit}"));
            return 2;
        }
        subject = subject_out.stdout_lossy().trim().to_string();
        receipts = commit_receipts(root_ref, commit);
    } else {
        if let Some(explicit) = &parsed.subject {
            subject = explicit.clone();
        } else if let Some(text) = &parsed.message_text {
            subject = subject_from_message(text);
        } else if let Some(file) = &parsed.message_file {
            subject = subject_from_message(&read_text(file));
        } else if parsed.staged {
            let Some(root_ref) = root.as_deref() else {
                emit.err(&format!(
                    "commit_subject_check: not a git repository: {}",
                    parsed.repo
                ));
                return 2;
            };
            let mut text = stdin_text();
            if text.is_empty() {
                text = commit_message(root_ref);
            }
            subject = subject_from_message(&text);
        } else {
            emit.err(
                "commit_subject_check: give a subject, or use --staged/--commit/--message-file",
            );
            return 2;
        }
        receipts = Vec::new();
        if parsed.staged {
            let Some(root_ref) = root.as_deref() else {
                emit.err(&format!(
                    "commit_subject_check: not a git repository: {}",
                    parsed.repo
                ));
                return 2;
            };
            receipts.extend(staged_receipts(root_ref));
        }
    }
    match explicit_receipts(&parsed.receipts, &parsed.receipt_dirs) {
        Ok(extra) => receipts.extend(extra),
        Err(ExplicitError::NotFound(path)) => {
            emit.err(&format!("commit_subject_check: no such receipt: {path}"));
            return 2;
        }
        Err(ExplicitError::NotADirectory(dir)) => {
            emit.err(&format!("commit_subject_check: not a directory: {dir}"));
            return 2;
        }
    }
    if subject.is_empty() {
        emit.err(
            "commit_subject_check: no commit subject found (give one, or use --staged/--message-file/--commit)",
        );
        return 2;
    }
    let view = if let Some(commit) = &parsed.commit {
        Some(RepoView {
            root: root.clone().unwrap_or_default(),
            mode: "commit".into(),
            rev: Some(commit.clone()),
        })
    } else if parsed.staged {
        Some(RepoView {
            root: root.clone().unwrap_or_default(),
            mode: "index".into(),
            rev: None,
        })
    } else if let Some(root_ref) = &root {
        Some(RepoView {
            root: root_ref.clone(),
            mode: "working".into(),
            rev: None,
        })
    } else {
        None
    };
    let reader: Option<&dyn Fn(&str) -> Option<Vec<u8>>> = match &view {
        Some(view) => Some(&|path: &str| view.read(path)),
        None => None,
    };
    let decision = decide(&subject, &dedupe(receipts), reader);
    report_emit(&subject, &decision, emit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_field_parsing_and_blocks() {
        let blocks = parse_binding_blocks(
            "claim_evidence=evidence.md\nclaim_evidence_sha256=00\n\ntransition=checked\n",
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(
            blocks[0].get("claim_evidence").map(String::as_str),
            Some("evidence.md")
        );
        let cleaned = clean_line("> **claim_evidence:** x");
        assert!(cleaned.contains("claim_evidence:"));
    }

    #[test]
    fn target_boundaries_and_theorem_tokens() {
        assert!(line_names_target(
            "CheckedVerdict theorem=BIGNUM_MADD_CORRECT hyp=0",
            &("theorem".into(), "BIGNUM_MADD_CORRECT".into())
        ));
        assert!(!line_names_target(
            "CheckedVerdict theorem=BIGNUM_ADD_CORRECT hyp=0",
            &("theorem".into(), "BIGNUM_MADD_CORRECT".into())
        ));
        assert!(line_names_target(
            "source=x86.bignum_madd.BIGNUM_MADD_CORRECT",
            &("candidate".into(), "madd".into())
        ));
        assert!(theorem_token_fullmatch("BIGNUM_MADD_CORRECT"));
        assert!(!theorem_token_fullmatch("madd"));
    }
}
