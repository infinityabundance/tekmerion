//! Native port of the answer self-containment scanner admission condition
//! (`tools/answer_self_containment.py`, T11.131.2b). **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::tools::csv;
use crate::tools::evidence_util as eu;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const ALLOWLIST_REL: &str = "tools/answer_self_containment_allowlist.json";
pub const ALLOWLIST_SCHEMA: &str = "tekmerion.answer-self-containment-allowlist.v1";

pub const OCAML_KEYWORDS_AND_BUILTINS: &[&str] = &[
    "_",
    "and",
    "as",
    "assert",
    "begin",
    "bool",
    "char",
    "class",
    "compare",
    "constraint",
    "do",
    "done",
    "downto",
    "else",
    "end",
    "exception",
    "external",
    "false",
    "for",
    "fun",
    "function",
    "functor",
    "if",
    "in",
    "include",
    "inherit",
    "initializer",
    "int",
    "lazy",
    "let",
    "list",
    "match",
    "method",
    "mod",
    "module",
    "mutable",
    "new",
    "nonrec",
    "not",
    "object",
    "of",
    "open",
    "option",
    "or",
    "private",
    "rec",
    "ref",
    "sig",
    "string",
    "struct",
    "then",
    "to",
    "true",
    "try",
    "type",
    "unit",
    "val",
    "virtual",
    "when",
    "while",
    "with",
    "Array",
    "Buffer",
    "Char",
    "Digest",
    "Failure",
    "Int32",
    "Int64",
    "List",
    "None",
    "Printf",
    "Some",
    "String",
    "Sys",
    "Sys_error",
    "Unix",
    "abs",
    "asr",
    "land",
    "lor",
    "lsl",
    "lsr",
    "lxor",
    "max",
    "min",
];

const FORBIDDEN_SOURCE_PARTS: &[&str] = &["/.bench/", "/proofs/", "/ml_files/", "/toplevel-thms/"];

const FORBIDDEN_CONSTRUCT_NAMES: &[&str] = &[
    "Marshal",
    "Obj",
    "Dynlink",
    "#use",
    "#load",
    "#require",
    "#mod_use",
    "#directory",
];

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '\''
}

pub fn find_identifiers(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if is_ident_start(chars[i]) {
            let start = i;
            i += 1;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            out.push(chars[start..i].iter().collect());
        } else {
            i += 1;
        }
    }
    out
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn word_boundary_before(chars: &[char], index: usize) -> bool {
    if index == 0 {
        return true;
    }
    let before_word = is_word_char(chars[index - 1]);
    let here_word = index < chars.len() && is_word_char(chars[index]);
    before_word != here_word
}

fn word_boundary_after(chars: &[char], index_after: usize) -> bool {
    if index_after == 0 {
        return true;
    }
    let before_word = is_word_char(chars[index_after - 1]);
    let after_word = index_after < chars.len() && is_word_char(chars[index_after]);
    before_word != after_word
}

pub fn strip_ocaml_surface(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0usize;
    let mut comment_depth = 0usize;
    while i < n {
        if i + 1 < n && chars[i] == '(' && chars[i + 1] == '*' {
            comment_depth += 1;
            i += 2;
            out.push(' ');
            continue;
        }
        if comment_depth > 0 {
            if i + 1 < n && chars[i] == '*' && chars[i + 1] == ')' {
                comment_depth -= 1;
                i += 2;
                out.push(' ');
            } else {
                out.push(if chars[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        let c = chars[i];
        if c == '"' {
            i += 1;
            out.push(' ');
            while i < n {
                if chars[i] == '\\' {
                    i += 2;
                    out.push(' ');
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                out.push(if chars[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            continue;
        }
        if c == '\'' {
            if i + 2 < n && chars[i + 1] != '\\' && chars[i + 2] == '\'' {
                i += 3;
                out.push(' ');
                continue;
            }
            if i + 3 < n && chars[i + 1] == '\\' && chars[i + 3] == '\'' {
                i += 4;
                out.push(' ');
                continue;
            }
            out.push(c);
            i += 1;
            continue;
        }
        if c == '`' {
            i += 1;
            out.push(' ');
            while i < n && chars[i] != '`' {
                out.push(if chars[i] == '\n' { '\n' } else { ' ' });
                i += 1;
            }
            if i < n {
                i += 1;
            }
            out.push(' ');
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn matching_end(chars: &[char], start: usize, max_len: usize) -> usize {
    let mut depth = 0i32;
    let mut k = start;
    let limit = chars.len().min(start + max_len);
    while k < limit {
        let ch = chars[k];
        if ch == '(' || ch == '[' || ch == '{' {
            depth += 1;
        } else if ch == ')' || ch == ']' || ch == '}' {
            depth -= 1;
        } else if ch == '=' && depth <= 0 {
            if k + 1 < chars.len() && chars[k + 1] == '>' {
                k += 1;
            } else {
                return k;
            }
        } else if depth <= 0 && k + 1 < chars.len() && chars[k] == 'i' && chars[k + 1] == 'n' {
            let before = if k > start { chars[k - 1] } else { ' ' };
            let after = if k + 2 < chars.len() {
                chars[k + 2]
            } else {
                ' '
            };
            let before_word = before.is_alphanumeric() || before == '_' || before == '\'';
            let after_word = after.is_alphanumeric() || after == '_' || after == '\'';
            if !before_word && !after_word {
                return k;
            }
        }
        k += 1;
    }
    limit
}

pub fn collect_local_bindings(code: &str) -> BTreeSet<String> {
    let chars: Vec<char> = code.chars().collect();
    let mut bound: BTreeSet<String> = BTreeSet::new();
    let mut i = 0usize;
    while i < chars.len() {
        if is_ident_start(chars[i]) {
            let start = i;
            i += 1;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if (word == "let" || word == "and") && i < chars.len() && chars[i].is_whitespace() {
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                // Optional `rec` followed by whitespace.
                if j + 3 <= chars.len() && chars[j..j + 3].iter().collect::<String>() == "rec" {
                    if j + 3 < chars.len() && chars[j + 3].is_whitespace() {
                        j += 3;
                        while j < chars.len() && chars[j].is_whitespace() {
                            j += 1;
                        }
                    }
                }
                let k = matching_end(&chars, j, 800);
                let segment: String = chars[j..k].iter().collect();
                for name in find_identifiers(&segment) {
                    if name != "rec" && name != "type" && name != "val" && name != "mutable" {
                        bound.insert(name);
                    }
                }
            } else if word == "fun" {
                let mut j = i;
                let mut depth = 0i32;
                let mut k = j;
                while k < chars.len() {
                    let ch = chars[k];
                    if ch == '(' || ch == '[' || ch == '{' {
                        depth += 1;
                    } else if ch == ')' || ch == ']' || ch == '}' {
                        depth -= 1;
                    }
                    if depth <= 0 && k + 1 < chars.len() && ch == '-' && chars[k + 1] == '>' {
                        break;
                    }
                    if depth < 0 {
                        break;
                    }
                    k += 1;
                }
                let segment: String = chars[j..k].iter().collect();
                for name in find_identifiers(&segment) {
                    if name.starts_with(|c: char| c.is_ascii_lowercase()) || name == "_" {
                        bound.insert(name);
                    }
                }
                let _ = j;
                j = 0;
                let _ = j;
            } else if word == "for" {
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                let ident_start = j;
                if j < chars.len() && (chars[j].is_ascii_lowercase() || chars[j] == '_') {
                    j += 1;
                    while j < chars.len() && is_ident_char(chars[j]) {
                        j += 1;
                    }
                    let name: String = chars[ident_start..j].iter().collect();
                    let mut q = j;
                    while q < chars.len() && chars[q].is_whitespace() {
                        q += 1;
                    }
                    if q < chars.len() && chars[q] == '=' {
                        bound.insert(name);
                    }
                }
            } else if word == "with" {
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == '|' {
                    j += 1;
                    while j < chars.len() && chars[j].is_whitespace() {
                        j += 1;
                    }
                }
                if j < chars.len() && (chars[j].is_ascii_lowercase() || chars[j] == '_') {
                    let start_id = j;
                    j += 1;
                    while j < chars.len() && is_ident_char(chars[j]) {
                        j += 1;
                    }
                    let mut q = j;
                    while q < chars.len() && chars[q].is_whitespace() {
                        q += 1;
                    }
                    if q + 1 < chars.len() && chars[q] == '-' && chars[q + 1] == '>' {
                        bound.insert(chars[start_id..j].iter().collect());
                    }
                }
            } else if word == "as" {
                let mut j = i;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && (chars[j].is_ascii_lowercase() || chars[j] == '_') {
                    let start_id = j;
                    j += 1;
                    while j < chars.len() && is_ident_char(chars[j]) {
                        j += 1;
                    }
                    bound.insert(chars[start_id..j].iter().collect());
                }
            }
            continue;
        }
        i += 1;
    }
    // match / function clauses: |<pattern>-> (non-greedy, no '|' inside)
    let code_chars: Vec<char> = code.chars().collect();
    let mut k = 0usize;
    while k < code_chars.len() {
        if code_chars[k] == '|' {
            let start = k + 1;
            let mut end = start;
            let mut found = None;
            while end + 1 < code_chars.len() {
                if code_chars[end] == '|' {
                    break;
                }
                if code_chars[end] == '-' && code_chars[end + 1] == '>' {
                    found = Some(end);
                    break;
                }
                end += 1;
            }
            if let Some(end) = found {
                let segment: String = code_chars[start..end].iter().collect();
                for name in find_identifiers(&segment) {
                    if !OCAML_KEYWORDS_AND_BUILTINS.contains(&name.as_str())
                        && (name.starts_with(|c: char| c.is_ascii_lowercase()) || name == "_")
                    {
                        bound.insert(name);
                    }
                }
                k = end + 2;
                continue;
            }
        }
        k += 1;
    }
    bound
}

pub fn extract_code_identifiers(
    text: &str,
) -> (BTreeMap<String, i64>, BTreeMap<String, i64>, String) {
    let code = strip_ocaml_surface(text);
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut first_line: BTreeMap<String, i64> = BTreeMap::new();
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0usize;
    let mut line = 1i64;
    while i < chars.len() {
        if chars[i] == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if is_ident_start(chars[i]) {
            let start = i;
            i += 1;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let name: String = chars[start..i].iter().collect();
            *counts.entry(name.clone()).or_insert(0) += 1;
            first_line.entry(name).or_insert(line);
        } else {
            i += 1;
        }
    }
    (counts, first_line, code)
}

pub fn forbidden_constructs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    for name in FORBIDDEN_CONSTRUCT_NAMES {
        let pattern: Vec<char> = name.chars().collect();
        let mut matched = false;
        let mut i = 0usize;
        while i + pattern.len() <= chars.len() {
            if chars[i..i + pattern.len()] == pattern[..] {
                if name.starts_with('#') {
                    let after = i + pattern.len();
                    let after_word = after < chars.len() && is_word_char(chars[after]);
                    if !after_word {
                        matched = true;
                        break;
                    }
                } else {
                    let before_ok = i == 0 || !is_word_char(chars[i - 1]);
                    let after = i + pattern.len();
                    let after_ok = after >= chars.len() || !is_word_char(chars[after]);
                    if before_ok && after_ok {
                        matched = true;
                        break;
                    }
                }
            }
            i += 1;
        }
        if matched {
            found.push(name.to_string());
        }
    }
    if text.contains('\0') {
        found.push("binary-payload".to_string());
    }
    found
}

fn path_forbidden(path: &Path) -> bool {
    let text = format!(
        "/{}",
        path.to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    FORBIDDEN_SOURCE_PARTS
        .iter()
        .any(|part| text.contains(part))
}

fn glob_match_segment(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut memo = HashMap::new();
    fn go(
        p: &[char],
        t: &[char],
        pi: usize,
        ti: usize,
        memo: &mut HashMap<(usize, usize), bool>,
    ) -> bool {
        if let Some(value) = memo.get(&(pi, ti)) {
            return *value;
        }
        let result = if pi == p.len() {
            ti == t.len()
        } else if p[pi] == '*' {
            go(p, t, pi + 1, ti, memo) || (ti < t.len() && go(p, t, pi, ti + 1, memo))
        } else if p[pi] == '?' {
            ti < t.len() && go(p, t, pi + 1, ti + 1, memo)
        } else {
            ti < t.len() && p[pi] == t[ti] && go(p, t, pi + 1, ti + 1, memo)
        };
        memo.insert((pi, ti), result);
        result
    }
    go(&p, &t, 0, 0, &mut memo)
}

fn glob_match(pattern: &str, path: &str) -> bool {
    let p_parts: Vec<&str> = pattern.split('/').collect();
    let t_parts: Vec<&str> = path.split('/').collect();
    fn go(p: &[&str], t: &[&str], pi: usize, ti: usize) -> bool {
        if pi == p.len() {
            return ti == t.len();
        }
        if p[pi] == "**" {
            if go(p, t, pi + 1, ti) {
                return true;
            }
            if ti < t.len() && go(p, t, pi, ti + 1) {
                return true;
            }
            return false;
        }
        ti < t.len() && glob_match_segment(p[pi], t[ti]) && go(p, t, pi + 1, ti + 1)
    }
    go(&p_parts, &t_parts, 0, 0)
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    names.sort();
    for path in names {
        // Python `glob` with default `include_hidden=False` skips dot-prefixed
        // entries while expanding `**` (e.g. fixture trees under `.bench`).
        if path
            .file_name()
            .map(|name| name.to_string_lossy().starts_with('.'))
            .unwrap_or(false)
        {
            continue;
        }
        if path.is_dir() {
            walk_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

type AllowlistCache = Mutex<HashMap<(String, String), (BTreeSet<String>, Json)>>;
fn allowlist_cache() -> &'static AllowlistCache {
    static CACHE: OnceLock<AllowlistCache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn load_allowlist(root: &Path) -> Result<(BTreeSet<String>, Json), String> {
    let path = root.join(ALLOWLIST_REL);
    if !path.is_file() {
        return Err(format!("allowlist missing: {ALLOWLIST_REL}"));
    }
    let bytes = fs::read(&path).map_err(|error| error.to_string())?;
    let raw = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    let cfg = json::parse_exact(raw.as_bytes())
        .map_err(|error| format!("allowlist not valid JSON: {error}"))?;
    if cfg.get_str("schema") != Some(ALLOWLIST_SCHEMA) {
        return Err("allowlist schema mismatch".to_string());
    }
    let globs = cfg
        .get("generic_hol_globs")
        .and_then(Json::as_array)
        .ok_or_else(|| "allowlist generic_hol_globs malformed".to_string())?;
    let mut glob_strings = Vec::new();
    for glob_value in globs {
        let Some(text) = glob_value.as_str() else {
            return Err("allowlist generic_hol_globs malformed".to_string());
        };
        glob_strings.push(text.to_string());
    }
    let base = cfg
        .get("base_symbols")
        .and_then(Json::as_array)
        .ok_or_else(|| "allowlist base_symbols malformed".to_string())?;
    let mut symbols: BTreeSet<String> = BTreeSet::new();
    for item in base {
        let Some(text) = item.as_str() else {
            return Err("allowlist base_symbols malformed".to_string());
        };
        symbols.insert(text.to_string());
    }
    for name in OCAML_KEYWORDS_AND_BUILTINS {
        symbols.insert((*name).to_string());
    }
    for pattern in glob_strings {
        let mut all_files = Vec::new();
        // Walk the static prefix before the first wildcard.
        let wildcard_index = pattern.find(['*', '?']).unwrap_or(pattern.len());
        let prefix = &pattern[..wildcard_index];
        let base_dir = prefix
            .rfind('/')
            .map(|index| root.join(&prefix[..index]))
            .unwrap_or_else(|| root.to_path_buf());
        walk_files(&base_dir, &mut all_files);
        let mut matches: Vec<(String, PathBuf)> = Vec::new();
        for full in all_files {
            let rel = eu::repo_relative(root, &full);
            if glob_match(&pattern, &rel) {
                matches.push((rel, full));
            }
        }
        matches.sort_by(|a, b| a.0.cmp(&b.0));
        for (rel, full) in matches {
            if path_forbidden(Path::new(&rel)) {
                return Err(format!("forbidden library source path: {}", full.display()));
            }
            let raw =
                String::from_utf8_lossy(&fs::read(&full).map_err(|e| e.to_string())?).to_string();
            let stripped = strip_ocaml_surface(&raw);
            for ident in find_identifiers(&stripped) {
                symbols.insert(ident);
            }
        }
    }
    Ok((symbols, cfg))
}

pub fn load_allowlist_cached(root: &Path) -> Result<(BTreeSet<String>, Json), String> {
    let path = root.join(ALLOWLIST_REL);
    if !path.is_file() {
        return Err(format!("allowlist missing: {ALLOWLIST_REL}"));
    }
    let digest = eu::file_sha256(&path)?;
    let key = (root.to_string_lossy().to_string(), digest);
    if let Ok(cache) = allowlist_cache().lock() {
        if let Some(found) = cache.get(&key) {
            return Ok(found.clone());
        }
    }
    let loaded = load_allowlist(root)?;
    if let Ok(mut cache) = allowlist_cache().lock() {
        cache.insert(key, loaded.clone());
    }
    Ok(loaded)
}

pub fn query_symbols(query_text: &str, task: &str) -> BTreeSet<String> {
    let mut syms: BTreeSet<String> = find_identifiers(query_text).into_iter().collect();
    let snapshot: Vec<String> = syms.iter().cloned().collect();
    for name in snapshot {
        if name.ends_with("_tmc") && name.len() > 4 {
            let stem = &name[..name.len() - 4];
            syms.insert(format!("{}_EXEC", stem.to_uppercase()));
        } else if name.ends_with("_mc") && name.len() > 3 {
            let stem = &name[..name.len() - 3];
            syms.insert(format!("{}_EXEC", stem.to_uppercase()));
        }
    }
    if let Some(last) = task.rsplit('.').next() {
        syms.insert(last.to_string());
    }
    syms
}

pub fn scan_answer(
    task: &str,
    answer_text: &str,
    query_text: &str,
    library_symbols: &BTreeSet<String>,
) -> Json {
    let (counts, first_line, code) = extract_code_identifiers(answer_text);
    let answer_defined = collect_local_bindings(&code);
    let query_syms = query_symbols(query_text, task);
    let used: BTreeSet<String> = counts.keys().cloned().collect();
    let mut prohibited: BTreeSet<String> = BTreeSet::new();
    for token in forbidden_constructs(&code) {
        prohibited.insert(token);
    }
    for token in forbidden_constructs(query_text) {
        prohibited.insert(token);
    }
    if answer_text.contains('\0') {
        prohibited.insert("binary-payload".to_string());
    }
    let mut unbound = Vec::new();
    for name in &used {
        if name == "_" || OCAML_KEYWORDS_AND_BUILTINS.contains(&name.as_str()) {
            continue;
        }
        if answer_defined.contains(name)
            || query_syms.contains(name)
            || library_symbols.contains(name)
        {
            continue;
        }
        unbound.push(Json::object([
            ("name", Json::Str(name.clone())),
            ("class", Json::Str("unbound-proof-local".into())),
            ("occurrences", Json::Int(*counts.get(name).unwrap_or(&0))),
            ("first_line", Json::Int(*first_line.get(name).unwrap_or(&0))),
        ]));
    }
    let clean = unbound.is_empty() && prohibited.is_empty();
    let mut result = Json::object([
        (
            "status",
            Json::Str(if clean {
                "self_contained".into()
            } else {
                "unbound".into()
            }),
        ),
        (
            "defined_in_answer_count",
            Json::Int(answer_defined.len() as i64),
        ),
        ("query_symbol_count", Json::Int(query_syms.len() as i64)),
        ("used_identifier_count", Json::Int(used.len() as i64)),
        ("unbound_identifiers", Json::Arr(unbound)),
        ("unbound_count", Json::Int(0)),
    ]);
    if let Json::Obj(map) = &mut result {
        let count = map
            .get("unbound_identifiers")
            .and_then(Json::as_array)
            .map(|items| items.len() as i64)
            .unwrap_or(0);
        map.insert("unbound_count".to_string(), Json::Int(count));
    }
    if !prohibited.is_empty() {
        if let Json::Obj(map) = &mut result {
            map.insert(
                "prohibited_constructs".to_string(),
                Json::Arr(prohibited.iter().map(|s| Json::Str(s.clone())).collect()),
            );
            map.insert(
                "prohibited_count".to_string(),
                Json::Int(prohibited.len() as i64),
            );
        }
    }
    result
}

pub fn check_answer_files(
    root: &Path,
    task: &str,
    answer_path: &Path,
    query_path: &Path,
) -> Result<(Vec<String>, Json), Vec<String>> {
    let empty_scanned = || Json::Obj(BTreeMap::new());
    let (library_symbols, _cfg) = match load_allowlist_cached(root) {
        Ok(value) => value,
        Err(error) => {
            return Ok((
                vec![format!("self_containment:allowlist-unavailable:{error}")],
                empty_scanned(),
            ));
        }
    };
    let answer_raw = match fs::read(answer_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let reason = error
                .raw_os_error()
                .map(|code| {
                    // Python uses strerror; approximate with the OS message text.
                    error.to_string()
                })
                .unwrap_or_else(|| error.to_string());
            return Ok((
                vec![format!(
                    "self_containment:answer-unreadable:{}:{reason}",
                    answer_path.display()
                )],
                empty_scanned(),
            ));
        }
    };
    let query_raw = match fs::read(query_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Ok((
                vec![format!(
                    "self_containment:query-unreadable:{}:{error}",
                    query_path.display()
                )],
                empty_scanned(),
            ));
        }
    };
    if answer_raw.contains(&0) {
        return Ok((
            vec!["self_containment:answer-binary-payload".to_string()],
            empty_scanned(),
        ));
    }
    if query_raw.contains(&0) {
        return Ok((
            vec!["self_containment:query-binary-payload".to_string()],
            empty_scanned(),
        ));
    }
    let answer_text = match String::from_utf8(answer_raw) {
        Ok(text) => text,
        Err(_) => {
            return Ok((
                vec!["self_containment:answer-not-utf8".to_string()],
                empty_scanned(),
            ))
        }
    };
    let query_text = match String::from_utf8(query_raw) {
        Ok(text) => text,
        Err(_) => {
            return Ok((
                vec!["self_containment:query-not-utf8".to_string()],
                empty_scanned(),
            ))
        }
    };
    let scanned = scan_answer(task, &answer_text, &query_text, &library_symbols);
    let mut problems = Vec::new();
    if let Some(prohibited) = scanned
        .get("prohibited_constructs")
        .and_then(Json::as_array)
    {
        for token in prohibited {
            problems.push(format!(
                "self_containment:prohibited-construct:{}",
                token.as_str().unwrap_or("?")
            ));
        }
    }
    if let Some(unbound) = scanned.get("unbound_identifiers").and_then(Json::as_array) {
        if !unbound.is_empty() {
            let names: Vec<String> = unbound
                .iter()
                .map(|item| item.get_str("name").unwrap_or("?").to_string())
                .collect();
            problems.push(format!("self_containment:unbound:{}", names.join(",")));
        }
    }
    if scanned.get_str("status") != Some("self_contained") && problems.is_empty() {
        problems.push("self_containment:unbound:unknown".to_string());
    }
    Ok((problems, scanned))
}

pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const OBSERVATIONS_REL: &str = "research/axis-a/observations";
pub const REPORT_JSON_REL: &str = "research/axis-a/answer-self-containment.json";
pub const REPORT_MD_REL: &str = "research/axis-a/answer-self-containment.md";
pub const SCHEMA: &str = "tekmerion.answer-self-containment.v1";

pub fn observation_dir(task: &str) -> Result<String, String> {
    let parts: Vec<&str> = task.splitn(3, '.').collect();
    if parts.len() != 3 {
        return Err(format!("malformed task id: {task}"));
    }
    Ok(format!("{}__{}__{}", parts[0], parts[1], parts[2]))
}

pub fn scan_repository(root: &Path) -> Result<Json, String> {
    let (library_symbols, _cfg) = load_allowlist(root)?;
    let coverage_path = root.join(COVERAGE_REL);
    if !coverage_path.is_file() {
        return Err(format!("coverage ledger missing: {COVERAGE_REL}"));
    }
    let coverage_text = fs::read_to_string(&coverage_path)
        .map_err(|error| format!("coverage ledger unreadable: {error}"))?;
    let rows = csv::parse_dicts(&coverage_text)?;
    let mut accepted: Vec<String> = Vec::new();
    for row in &rows {
        if row.get("status").map(String::as_str) == Some("official_accepted") {
            let task = row
                .get("task")
                .cloned()
                .ok_or_else(|| "coverage ledger row missing task".to_string())?;
            accepted.push(task);
        }
    }
    let mut unique = BTreeSet::new();
    for task in &accepted {
        if !unique.insert(task.clone()) {
            return Err("duplicate accepted task in coverage ledger".to_string());
        }
    }
    accepted.sort();

    let mut results: Vec<Json> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for task in &accepted {
        let dir = observation_dir(task)?;
        let answer_path = root.join(OBSERVATIONS_REL).join(&dir).join("answer.fed");
        let query_path = root.join(OBSERVATIONS_REL).join(&dir).join("statement.txt");
        if !answer_path.is_file() || !query_path.is_file() {
            missing.push(task.clone());
            continue;
        }
        let answer_raw = fs::read(&answer_path)
            .map_err(|error| format!("cannot read {}: {error}", answer_path.display()))?;
        let query_raw = fs::read(&query_path)
            .map_err(|error| format!("cannot read {}: {error}", query_path.display()))?;
        let answer_text = String::from_utf8_lossy(&answer_raw);
        let query_text = String::from_utf8_lossy(&query_raw);
        let scanned = scan_answer(task, &answer_text, &query_text, &library_symbols);
        let answer_sha = crate::tools::sha256::hex(&answer_raw);
        let query_sha = crate::tools::sha256::hex(&query_raw);
        let mut map = BTreeMap::new();
        map.insert("task".to_string(), Json::Str(task.clone()));
        map.insert(
            "answer_path".to_string(),
            Json::Str(eu::repo_relative(root, &answer_path)),
        );
        map.insert(
            "answer_bytes".to_string(),
            Json::UInt(answer_raw.len() as u64),
        );
        map.insert("answer_sha256".to_string(), Json::Str(answer_sha));
        map.insert(
            "query_path".to_string(),
            Json::Str(eu::repo_relative(root, &query_path)),
        );
        map.insert("query_sha256".to_string(), Json::Str(query_sha));
        if let Json::Obj(extra) = scanned {
            for (key, value) in extra {
                map.insert(key, value);
            }
        }
        results.push(Json::Obj(map));
    }
    if !missing.is_empty() {
        let shown: Vec<String> = missing.iter().take(10).cloned().collect();
        let suffix = if missing.len() > 10 {
            format!(" (+{} more)", missing.len() - 10)
        } else {
            String::new()
        };
        return Err(format!(
            "accepted rows missing committed answer/query artefacts: {}{}",
            shown.join(", "),
            suffix
        ));
    }

    let mut name_rows: BTreeMap<String, i64> = BTreeMap::new();
    let mut name_occ: BTreeMap<String, i64> = BTreeMap::new();
    let mut total_unbound_occ = 0i64;
    let mut self_contained_rows = 0i64;
    let mut unbound_rows = 0i64;
    for row in &results {
        if row.get_str("status") == Some("self_contained") {
            self_contained_rows += 1;
        } else if row.get_str("status") == Some("unbound") {
            unbound_rows += 1;
        }
        if let Some(items) = row.get("unbound_identifiers").and_then(Json::as_array) {
            for item in items {
                let name = item.get_str("name").unwrap_or("?").to_string();
                let occurrences = item.get_i64("occurrences").unwrap_or(0);
                *name_rows.entry(name.clone()).or_insert(0) += 1;
                *name_occ.entry(name).or_insert(0) += occurrences;
                total_unbound_occ += occurrences;
            }
        }
    }
    let mut unbound_names = BTreeMap::new();
    for (name, rows_count) in &name_rows {
        unbound_names.insert(
            name.clone(),
            Json::object([
                ("rows", Json::Int(*rows_count)),
                ("occurrences", Json::Int(*name_occ.get(name).unwrap_or(&0))),
            ]),
        );
    }
    let summary = Json::object([
        ("accepted_rows", Json::Int(accepted.len() as i64)),
        ("scanned_rows", Json::Int(results.len() as i64)),
        ("self_contained_rows", Json::Int(self_contained_rows)),
        ("unbound_rows", Json::Int(unbound_rows)),
        (
            "unbound_identifier_occurrences",
            Json::Int(total_unbound_occ),
        ),
        (
            "distinct_unbound_identifiers",
            Json::Int(name_rows.len() as i64),
        ),
        ("unbound_names", Json::Obj(unbound_names)),
    ]);
    let report = Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("allowlist_path", Json::Str(ALLOWLIST_REL.to_string())),
        (
            "allowlist_sha256",
            Json::Str(eu::file_sha256(&root.join(ALLOWLIST_REL))?),
        ),
        ("coverage_path", Json::Str(COVERAGE_REL.to_string())),
        (
            "coverage_sha256",
            Json::Str(eu::file_sha256(&coverage_path)?),
        ),
        ("summary", summary),
        ("rows", Json::Arr(results)),
    ]);
    Ok(report)
}

pub fn render_json(report: &Json) -> String {
    let mut text = gov_util::encode_pretty_sorted(report, 1, true);
    text.push('\n');
    text
}

pub fn render_markdown(report: &Json) -> String {
    let s = report.get("summary").cloned().unwrap_or(Json::Null);
    let mut lines: Vec<String> = vec![
        "# Accepted-answer self-containment audit (T11.118.1)".to_string(),
        String::new(),
        "Generated by `tools/answer_self_containment.py` from committed answer".to_string(),
        "artefacts under `research/axis-a/observations/*/answer.fed` and committed".to_string(),
        "public queries. No proof file or `.bench` file is read.".to_string(),
        String::new(),
        format!("- schema: `{}`", report.get_str("schema").unwrap_or("")),
        format!(
            "- allowlist: `{}` (`{}`)",
            report.get_str("allowlist_path").unwrap_or(""),
            report.get_str("allowlist_sha256").unwrap_or("")
        ),
        format!(
            "- coverage: `{}` (`{}`)",
            report.get_str("coverage_path").unwrap_or(""),
            report.get_str("coverage_sha256").unwrap_or("")
        ),
        format!(
            "- accepted rows: **{}**",
            s.get_i64("accepted_rows").unwrap_or(0)
        ),
        format!(
            "- scanned rows: **{}**",
            s.get_i64("scanned_rows").unwrap_or(0)
        ),
        format!(
            "- self-contained rows: **{}**",
            s.get_i64("self_contained_rows").unwrap_or(0)
        ),
        format!(
            "- unbound rows: **{}**",
            s.get_i64("unbound_rows").unwrap_or(0)
        ),
        format!(
            "- distinct unbound identifiers: **{}**",
            s.get_i64("distinct_unbound_identifiers").unwrap_or(0)
        ),
        format!(
            "- unbound identifier occurrences: **{}**",
            s.get_i64("unbound_identifier_occurrences").unwrap_or(0)
        ),
        String::new(),
        "## Unbound identifiers (fail-closed)".to_string(),
        String::new(),
        "| identifier | rows | occurrences |".to_string(),
        "|---|---:|---:|".to_string(),
    ];
    if let Some(names) = s.get("unbound_names").and_then(Json::as_obj) {
        for (name, info) in names {
            lines.push(format!(
                "| `{name}` | {} | {} |",
                info.get_i64("rows").unwrap_or(0),
                info.get_i64("occurrences").unwrap_or(0)
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Per-row results".to_string(),
        String::new(),
        "| task | status | unbound identifiers | answer sha256 |".to_string(),
        "|---|---|---|---|".to_string(),
    ]);
    if let Some(rows) = report.get("rows").and_then(Json::as_array) {
        for row in rows {
            let names = row
                .get("unbound_identifiers")
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .map(|u| format!("`{}`", u.get_str("name").unwrap_or("?")))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| "—".to_string());
            lines.push(format!(
                "| `{}` | {} | {} | `{}` |",
                row.get_str("task").unwrap_or(""),
                row.get_str("status").unwrap_or(""),
                names,
                row.get_str("answer_sha256").unwrap_or("")
            ));
        }
    }
    lines.extend([
        String::new(),
        "## Method and limits".to_string(),
        String::new(),
        "- Scanner: `tools/answer_self_containment.py`; deterministic, offline.".to_string(),
        "- Strips nested OCaml comments, string/char literals and backtick HOL term".to_string(),
        "  quotations before resolving identifiers. Identifiers occurring only inside".to_string(),
        "  quoted HOL terms are not audited (heuristic limit).".to_string(),
        "- Local bindings recognised: `let`/`and`, `fun` parameters, simple `match`/".to_string(),
        "  `function` patterns, `for` variables, `try ... with` variables, `as` aliases."
            .to_string(),
        "- Resolved against: answer definitions, public query symbols (plus harness".to_string(),
        "  `*_EXEC` names derived from query `*_mc`/`*_tmc` constants), committed".to_string(),
        "  generic HOL files in `tools/**/*.ml`, `research/dev-corpus/**/*.ml`,".to_string(),
        "  `tests/**/*.ml`, and the reviewed base environment symbol list.".to_string(),
        "- Any remaining identifier is reported `unbound-proof-local` and the row fails"
            .to_string(),
        "  closed.".to_string(),
        String::new(),
    ]);
    lines.join("\n")
}

fn usage() -> String {
    "usage: answer_self_containment [--root DIR] [--write|--check] [--json PATH] [--md PATH]"
        .to_string()
}

pub fn run_cli(argv: &[String]) -> i32 {
    let default_root = std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let mut root = default_root;
    let mut write = false;
    let mut check = false;
    let mut json_arg = REPORT_JSON_REL.to_string();
    let mut md_arg = REPORT_MD_REL.to_string();
    fn take_arg(argv: &[String], i: &mut usize, name: &str) -> Result<String, i32> {
        if *i + 1 >= argv.len() {
            eprintln!("answer_self_containment: error: argument {name}: expected one argument");
            return Err(2);
        }
        let value = argv[*i + 1].clone();
        *i += 2;
        Ok(value)
    }
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if let Some(value) = arg.strip_prefix("--root=") {
            root = PathBuf::from(value);
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--json=") {
            json_arg = value.to_string();
            i += 1;
        } else if let Some(value) = arg.strip_prefix("--md=") {
            md_arg = value.to_string();
            i += 1;
        } else {
            match arg {
                "--root" => match take_arg(argv, &mut i, "--root") {
                    Ok(value) => root = PathBuf::from(value),
                    Err(code) => return code,
                },
                "--json" => match take_arg(argv, &mut i, "--json") {
                    Ok(value) => json_arg = value,
                    Err(code) => return code,
                },
                "--md" => match take_arg(argv, &mut i, "--md") {
                    Ok(value) => md_arg = value,
                    Err(code) => return code,
                },
                "--write" => {
                    write = true;
                    i += 1;
                }
                "--check" => {
                    check = true;
                    i += 1;
                }
                "-h" | "--help" => {
                    println!("{}", usage());
                    return 0;
                }
                other => {
                    eprintln!("answer_self_containment: error: unrecognized arguments: {other}");
                    return 2;
                }
            }
        }
    }
    let root = gov_util::realpath_py(&root);
    let report = match scan_repository(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("answer_self_containment: REFUSED: {error}");
            return 2;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    let json_path = root.join(&json_arg);
    let md_path = root.join(&md_arg);
    let s = report.get("summary").cloned().unwrap_or(Json::Null);
    let accepted = s.get_i64("accepted_rows").unwrap_or(0);
    let self_contained = s.get_i64("self_contained_rows").unwrap_or(0);
    let unbound_rows = s.get_i64("unbound_rows").unwrap_or(0);
    let distinct = s.get_i64("distinct_unbound_identifiers").unwrap_or(0);
    let occurrences = s.get_i64("unbound_identifier_occurrences").unwrap_or(0);
    if write {
        if let Err(error) = eu::atomic_write_text(&json_path, &json_text) {
            eprintln!("answer_self_containment: REFUSED: {error}");
            return 2;
        }
        if let Err(error) = eu::atomic_write_text(&md_path, &md_text) {
            eprintln!("answer_self_containment: REFUSED: {error}");
            return 2;
        }
        println!(
            "answer_self_containment: wrote {} ({} bytes), {} ({} bytes); accepted={} self_contained={} unbound_rows={} distinct_unbound={}",
            json_arg,
            json_text.len(),
            md_arg,
            md_text.len(),
            accepted,
            self_contained,
            unbound_rows,
            distinct
        );
        return 0;
    }
    if check {
        let mut drift = Vec::new();
        if !json_path.is_file()
            || fs::read_to_string(&json_path).ok().as_deref() != Some(&json_text)
        {
            drift.push(json_arg.clone());
        }
        if !md_path.is_file() || fs::read_to_string(&md_path).ok().as_deref() != Some(&md_text) {
            drift.push(md_arg.clone());
        }
        if !drift.is_empty() {
            eprintln!("answer_self_containment: DRIFT: {}", drift.join(", "));
            return 1;
        }
        println!(
            "answer_self_containment: OK accepted={} self_contained={} unbound_rows={} distinct_unbound={}",
            accepted, self_contained, unbound_rows, distinct
        );
        return 0;
    }
    println!(
        "answer_self_containment: accepted={} self_contained={} unbound_rows={} distinct_unbound={} occurrences={}",
        accepted, self_contained, unbound_rows, distinct, occurrences
    );
    if unbound_rows > 0 {
        if let Some(names) = s.get("unbound_names").and_then(Json::as_obj) {
            for (name, info) in names {
                println!(
                    "  unbound {name}: rows={} occurrences={}",
                    info.get_i64("rows").unwrap_or(0),
                    info.get_i64("occurrences").unwrap_or(0)
                );
            }
        }
        return 1;
    }
    0
}
