//! Native helpers replacing the inline Python in
//! `tools/check_kernel_library.sh` (T11.131.8). **Not on the verdict path.**
//!
//! * `kernel-compare` — compare a HOL session transcript against one JSON
//!   section of `research/axis-a/kernel-lemmas.json`.
//! * `kernel-generation-check` — re-derive the inlined `madd` library from the
//!   canonical proof scripts and check theorem-for-theorem agreement.
//!
//! Output and exit statuses mirror the previous inline helpers exactly:
//! compare exits 0/1 with the same `OK`/`DRIFT` lines; generation exits 0/1
//! with `generation: ...` diagnostics on stderr.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

fn option(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == key)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn int_list_repr(values: &[i64]) -> String {
    let inner = values
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!("[{inner}]")
}

struct Expected {
    statement_sha256: String,
    hyps: i64,
    axiom_mask: Vec<i64>,
}

struct Actual {
    hyps: i64,
    mask: Vec<i64>,
    sha: String,
}

fn parse_mask(capture: &str) -> Vec<i64> {
    capture
        .split(',')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<i64>().ok())
        .collect()
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Match `^\s*#?\s*([A-Z][A-Z0-9_]*) hyps=(\d+) mask=\[([0-9,]*)\] sha256=([0-9a-f]{64})\b`.
fn parse_report_line(line: &str) -> Option<(String, i64, Vec<i64>, String)> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'#' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
    }
    let ident_start = i;
    if i >= bytes.len() || !bytes[i].is_ascii_uppercase() {
        return None;
    }
    i += 1;
    while i < bytes.len()
        && (bytes[i].is_ascii_uppercase() || bytes[i].is_ascii_digit() || bytes[i] == b'_')
    {
        i += 1;
    }
    let ident = line[ident_start..i].to_string();
    if !line[i..].starts_with(" hyps=") {
        return None;
    }
    i += " hyps=".len();
    let hyps_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == hyps_start {
        return None;
    }
    let hyps: i64 = line[hyps_start..i].parse().ok()?;
    if !line[i..].starts_with(" mask=[") {
        return None;
    }
    i += " mask=[".len();
    let mask_start = i;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b',') {
        i += 1;
    }
    let mask_capture = &line[mask_start..i];
    if !line[i..].starts_with("] sha256=") {
        return None;
    }
    i += "] sha256=".len();
    let sha_start = i;
    if i + 64 > bytes.len() {
        return None;
    }
    if !bytes[i..i + 64]
        .iter()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
    {
        return None;
    }
    i += 64;
    if i < bytes.len() && is_word_byte(bytes[i]) {
        return None;
    }
    let sha = line[sha_start..sha_start + 64].to_string();
    Some((ident, hyps, parse_mask(mask_capture), sha))
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn expected_map(node: &Json) -> Result<BTreeMap<String, Expected>, String> {
    let lemmas = node
        .get("lemmas")
        .and_then(Json::as_array)
        .ok_or_else(|| "section has no lemmas array".to_string())?;
    let mut out = BTreeMap::new();
    for lemma in lemmas {
        let id = lemma
            .get("id")
            .and_then(Json::as_str)
            .ok_or_else(|| "lemma entry has no string id".to_string())?
            .to_string();
        let statement_sha256 = lemma
            .get("statement_sha256")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("lemma {id} has no statement_sha256"))?
            .to_string();
        let hyps = lemma
            .get("hyps")
            .and_then(Json::as_i64)
            .ok_or_else(|| format!("lemma {id} has no integer hyps"))?;
        let axiom_mask = lemma
            .get("axiom_mask")
            .and_then(Json::as_array)
            .ok_or_else(|| format!("lemma {id} has no axiom_mask array"))?
            .iter()
            .map(|value| {
                value
                    .as_i64()
                    .ok_or_else(|| format!("lemma {id} has a non-integer axiom_mask entry"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        out.insert(
            id,
            Expected {
                statement_sha256,
                hyps,
                axiom_mask,
            },
        );
    }
    Ok(out)
}

pub fn compare_section(args: &[String]) -> i32 {
    let Some(json_path) = option(args, "--json") else {
        eprintln!("script_support: kernel-compare needs --json");
        return 2;
    };
    let Some(log_path) = option(args, "--log") else {
        eprintln!("script_support: kernel-compare needs --log");
        return 2;
    };
    let Some(section) = option(args, "--section") else {
        eprintln!("script_support: kernel-compare needs --section");
        return 2;
    };
    let Some(ok_marker) = option(args, "--ok-marker") else {
        eprintln!("script_support: kernel-compare needs --ok-marker");
        return 2;
    };
    let json_bytes = match fs::read(&json_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("kernel-compare: cannot read {json_path}: {error}");
            return 1;
        }
    };
    let document = match json::parse_exact(&json_bytes) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("kernel-compare: cannot parse {json_path}: {error}");
            return 1;
        }
    };
    let mut node = &document;
    if !section.is_empty() {
        for key in section.split('.') {
            match node.get(key) {
                Some(child) => node = child,
                None => {
                    eprintln!("kernel-compare: section {section} is absent from {json_path}");
                    return 1;
                }
            }
        }
    }
    let expected = match expected_map(node) {
        Ok(expected) => expected,
        Err(error) => {
            eprintln!("kernel-compare: {error}");
            return 1;
        }
    };

    let log_bytes = match fs::read(&log_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("kernel-compare: cannot read {log_path}: {error}");
            return 1;
        }
    };
    let transcript = normalize_newlines(&String::from_utf8_lossy(&log_bytes));
    let mut actual: BTreeMap<String, Actual> = BTreeMap::new();
    for raw in transcript.lines() {
        if let Some((ident, hyps, mask, sha)) = parse_report_line(raw) {
            actual.insert(ident, Actual { hyps, mask, sha });
        }
    }

    if !transcript.contains(&ok_marker) {
        println!("DRIFT: {ok_marker} absent from {log_path}");
        return 1;
    }

    let mut drift = false;
    for (ident, want) in &expected {
        let Some(got) = actual.get(ident) else {
            println!("DRIFT {ident}: theorem did not run / print a report line");
            drift = true;
            continue;
        };
        let want_sha = want.statement_sha256.to_lowercase();
        let mut problems: Vec<String> = Vec::new();
        if got.sha != want_sha {
            problems.push(format!("sha256 {} != {}", got.sha, want_sha));
        }
        if got.hyps != want.hyps {
            problems.push(format!("hyps {} != {}", got.hyps, want.hyps));
        }
        if got.mask != want.axiom_mask {
            problems.push(format!(
                "mask {} != {}",
                int_list_repr(&got.mask),
                int_list_repr(&want.axiom_mask)
            ));
        }
        if problems.is_empty() {
            println!(
                "OK    {ident}: hyps={} mask={} sha256={}",
                got.hyps,
                int_list_repr(&got.mask),
                got.sha
            );
        } else {
            println!("DRIFT {ident}: {}", problems.join("; "));
            drift = true;
        }
    }
    for extra in actual.keys() {
        if !expected.contains_key(extra) {
            println!("DRIFT {extra}: printed by the session but absent from {json_path}");
            drift = true;
        }
    }
    println!("  {} expected, {} printed", expected.len(), actual.len());
    if drift {
        1
    } else {
        0
    }
}

fn blocks(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i];
        let Some(rest) = line.strip_prefix("let ") else {
            i += 1;
            continue;
        };
        let mut chars = rest.char_indices();
        let Some((_, first)) = chars.next() else {
            i += 1;
            continue;
        };
        if !first.is_ascii_uppercase() {
            i += 1;
            continue;
        }
        let mut end = first.len_utf8();
        for (idx, ch) in chars {
            if ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_' {
                end = idx + ch.len_utf8();
            } else {
                break;
            }
        }
        let ident = &rest[..end];
        if !rest[end..].starts_with(" = prove") {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < lines.len() && !lines[j].trim_end().ends_with(";;") {
            j += 1;
        }
        let j = j.min(lines.len().saturating_sub(1));
        out.push((ident.to_string(), lines[i..=j].join("\n")));
        i = j + 1;
    }
    out
}

fn is_ident_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn mentions(text: &str, ident: &str) -> bool {
    for (at, _) in text.match_indices(ident) {
        let before_ok = text[..at]
            .chars()
            .last()
            .map(|ch| !is_ident_char(ch))
            .unwrap_or(true);
        let end = at + ident.len();
        let after_ok = text[end..]
            .chars()
            .next()
            .map(|ch| !is_ident_char(ch))
            .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
    }
    false
}

fn extract_madd_roots(rust: &str) -> Result<Vec<String>, String> {
    let marker = rust
        .find("MADD_ROOTS")
        .ok_or_else(|| "generation: cannot read MADD_ROOTS".to_string())?;
    let after = &rust[marker + "MADD_ROOTS".len()..];
    let colon = after
        .find(':')
        .ok_or_else(|| "generation: cannot read MADD_ROOTS".to_string())?;
    let mut rest = &after[colon + 1..];
    rest = rest.trim_start();
    if !rest.starts_with("&[&str]") {
        return Err("generation: cannot read MADD_ROOTS".to_string());
    }
    rest = rest["&[&str]".len()..].trim_start();
    if !rest.starts_with('=') {
        return Err("generation: cannot read MADD_ROOTS".to_string());
    }
    rest = rest[1..].trim_start();
    if !rest.starts_with("&[") {
        return Err("generation: cannot read MADD_ROOTS".to_string());
    }
    rest = &rest[2..];
    let close = rest
        .find("];")
        .ok_or_else(|| "generation: cannot read MADD_ROOTS".to_string())?;
    let group = &rest[..close];
    let mut roots = Vec::new();
    let mut chars = group.char_indices().peekable();
    while let Some((_, ch)) = chars.next() {
        if ch != '"' {
            continue;
        }
        let start = chars.peek().map(|(idx, _)| *idx).unwrap_or(group.len());
        let mut end = None;
        for (idx, inner) in chars.by_ref() {
            if inner == '"' {
                end = Some((idx, idx + 1));
                break;
            }
        }
        let Some((quote_idx, _)) = end else {
            break;
        };
        let token = &group[start..quote_idx];
        let mut iter = token.chars();
        let valid = match iter.next() {
            Some(first) if first.is_ascii_uppercase() => {
                iter.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            }
            _ => false,
        };
        if valid {
            roots.push(token.to_string());
        }
    }
    if roots.is_empty() {
        return Err("generation: MADD_ROOTS is empty".to_string());
    }
    Ok(roots)
}

pub fn check_generation(args: &[String]) -> i32 {
    let Some(root) = option(args, "--root") else {
        eprintln!("script_support: kernel-generation-check needs --root");
        return 2;
    };
    let root = Path::new(&root);
    let rust = match fs::read_to_string(root.join("src/tools/arith_derive/madd_library.rs")) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("kernel-generation-check: cannot read madd_library.rs: {error}");
            return 1;
        }
    };
    let roots = match extract_madd_roots(&rust) {
        Ok(roots) => roots,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let mut canonical: BTreeMap<String, String> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for rel in ["tools/mul_forms_check.ml", "tools/madd_prelude_check.ml"] {
        let text = match fs::read_to_string(root.join(rel)) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("kernel-generation-check: cannot read {rel}: {error}");
                return 1;
            }
        };
        for (ident, block_text) in blocks(&text) {
            if canonical.contains_key(&ident) {
                eprintln!("generation: {ident} is defined twice");
                return 1;
            }
            canonical.insert(ident.clone(), block_text);
            order.push(ident);
        }
    }

    let mut selected: BTreeSet<String> = BTreeSet::new();
    let mut pending: Vec<String> = roots.clone();
    while let Some(ident) = pending.pop() {
        if selected.contains(&ident) {
            continue;
        }
        let Some(text) = canonical.get(&ident) else {
            eprintln!("generation: required lemma {ident} is absent from the scripts");
            return 1;
        };
        selected.insert(ident.clone());
        for candidate in &order {
            if candidate != &ident && mentions(text, candidate) {
                pending.push(candidate.clone());
            }
        }
    }

    let mut generated_parts: Vec<&str> = Vec::new();
    for ident in &order {
        if selected.contains(ident) {
            if let Some(text) = canonical.get(ident) {
                generated_parts.push(text.as_str());
            }
        }
    }
    let generated = format!("{}\n", generated_parts.join("\n\n"));

    let json_text = match fs::read(root.join("research/axis-a/kernel-lemmas.json")) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("kernel-generation-check: cannot read kernel-lemmas.json: {error}");
            return 1;
        }
    };
    let data = match json::parse_exact(&json_text) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("kernel-generation-check: cannot parse kernel-lemmas.json: {error}");
            return 1;
        }
    };
    let mul_library = data.get("mul_library");
    let facts = |node: &Json| -> Result<BTreeMap<String, (i64, Vec<i64>)>, String> {
        let lemmas = node
            .get("lemmas")
            .and_then(Json::as_array)
            .ok_or_else(|| "lemmas array missing".to_string())?;
        let mut out = BTreeMap::new();
        for lemma in lemmas {
            let id = lemma
                .get("id")
                .and_then(Json::as_str)
                .ok_or_else(|| "lemma id missing".to_string())?
                .to_string();
            let hyps = lemma
                .get("hyps")
                .and_then(Json::as_i64)
                .ok_or_else(|| format!("{id}: hyps missing"))?;
            let mask = lemma
                .get("axiom_mask")
                .and_then(Json::as_array)
                .ok_or_else(|| format!("{id}: axiom_mask missing"))?
                .iter()
                .map(|value| {
                    value
                        .as_i64()
                        .ok_or_else(|| format!("{id}: axiom_mask non-integer"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            out.insert(id, (hyps, mask));
        }
        Ok(out)
    };
    let Some(mul_library) = mul_library else {
        eprintln!("generation: mul_library is absent");
        return 1;
    };
    let core = match facts(mul_library) {
        Ok(core) => core,
        Err(error) => {
            eprintln!("generation: {error}");
            return 1;
        }
    };
    let prelude: BTreeMap<String, (i64, Vec<i64>)> = match mul_library.get("prelude_library") {
        Some(node) => match facts(node) {
            Ok(prelude) => prelude,
            Err(error) => {
                eprintln!("generation: {error}");
                return 1;
            }
        },
        None => BTreeMap::new(),
    };

    let unknown: Vec<String> = selected
        .iter()
        .filter(|ident| !core.contains_key(*ident) && !prelude.contains_key(*ident))
        .cloned()
        .collect();
    if !unknown.is_empty() {
        let list = crate::tools::gov_util::py_list_repr(&unknown);
        eprintln!("generation: selected lemmas have no recorded facts: {list}");
        return 1;
    }
    for ident in core.keys() {
        if selected.contains(ident) {
            let (hyps, mask) = &core[ident];
            if *hyps != 0 || mask.as_slice() != [1, 2, 3] {
                eprintln!("generation: core {ident} is not hyps=0 mask=1,2,3");
                return 1;
            }
        }
    }
    for ident in prelude.keys() {
        if selected.contains(ident) {
            let (hyps, mask) = &prelude[ident];
            if *hyps != 0 || mask.as_slice() != [1, 2, 3] {
                eprintln!("generation: prelude {ident} is not hyps=0 mask=1,2,3");
                return 1;
            }
        }
    }

    let sha = sha256::hex(generated.as_bytes());
    let core_count = core.keys().filter(|id| selected.contains(*id)).count();
    let prelude_count = prelude.keys().filter(|id| selected.contains(*id)).count();
    println!(
        "  roots={} selected={} core={} prelude={} bytes={} sha256={}",
        roots.len(),
        selected.len(),
        core_count,
        prelude_count,
        generated.len(),
        sha
    );
    let selected_list = order
        .iter()
        .filter(|ident| selected.contains(*ident))
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    println!("  selected: {selected_list}");
    0
}
