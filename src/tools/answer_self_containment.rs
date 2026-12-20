//! Native port of the answer self-containment scanner admission condition
//! (`tools/answer_self_containment.py`, T11.131.2b). **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::tools::evidence_util as eu;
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
    let (library_symbols, _cfg) = match load_allowlist_cached(root) {
        Ok(value) => value,
        Err(error) => {
            return Err(vec![format!(
                "self_containment:allowlist-unavailable:{error}"
            )]);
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
            return Err(vec![format!(
                "self_containment:answer-unreadable:{}:{reason}",
                answer_path.display()
            )]);
        }
    };
    let query_raw = match fs::read(query_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(vec![format!(
                "self_containment:query-unreadable:{}:{error}",
                query_path.display()
            )]);
        }
    };
    if answer_raw.contains(&0) {
        return Err(vec!["self_containment:answer-binary-payload".to_string()]);
    }
    if query_raw.contains(&0) {
        return Err(vec!["self_containment:query-binary-payload".to_string()]);
    }
    let answer_text = match String::from_utf8(answer_raw) {
        Ok(text) => text,
        Err(_) => return Err(vec!["self_containment:answer-not-utf8".to_string()]),
    };
    let query_text = match String::from_utf8(query_raw) {
        Ok(text) => text,
        Err(_) => return Err(vec!["self_containment:query-not-utf8".to_string()]),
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
