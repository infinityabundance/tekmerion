//! Shared helpers for the native sealed-evaluation tool ports (T11.131.6).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::PValue;
use crate::tools::sha256;

pub fn repo_root() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

pub fn root_abs() -> PathBuf {
    gov_util::realpath_py(&repo_root())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    sha256::hex(bytes)
}

pub fn reserve_digest(tasks: &[String]) -> String {
    let mut material = String::new();
    let mut sorted = tasks.to_vec();
    sorted.sort();
    for task in sorted {
        material.push_str(&task);
        material.push('\n');
    }
    sha256::hex(material.as_bytes())
}

pub fn read_text(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn read_json_pv(path: &Path) -> Result<PValue, String> {
    let bytes = read_bytes(path)?;
    let doc = json::parse_exact(&bytes)?;
    Ok(PValue::from_json(&doc))
}

/// Read JSON while preserving object key insertion order (used where a tool
/// rewrites a loaded document with `json.dumps(..., indent=2)` without
/// `sort_keys`).
pub fn read_json_pv_ordered(path: &Path) -> Result<PValue, String> {
    let bytes = read_bytes(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "input is not UTF-8".to_string())?;
    let mut parser = OrderedParser {
        chars: text.chars().collect(),
        pos: 0,
    };
    parser.ws();
    let value = parser.value()?;
    parser.ws();
    if parser.pos != parser.chars.len() {
        return Err(format!("trailing bytes at offset {}", parser.pos));
    }
    Ok(value)
}

struct OrderedParser {
    chars: Vec<char>,
    pos: usize,
}

impl OrderedParser {
    fn ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn value(&mut self) -> Result<PValue, String> {
        self.ws();
        match self.peek() {
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Ok(PValue::Str(self.string()?)),
            Some('t') => {
                self.expect_word("true")?;
                Ok(PValue::Bool(true))
            }
            Some('f') => {
                self.expect_word("false")?;
                Ok(PValue::Bool(false))
            }
            Some('n') => {
                self.expect_word("null")?;
                Ok(PValue::Null)
            }
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(format!("unexpected character {c:?}")),
            None => Err("unexpected end of JSON".to_string()),
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        for expected in word.chars() {
            if self.peek() != Some(expected) {
                return Err(format!("expected {word}"));
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn object(&mut self) -> Result<PValue, String> {
        self.pos += 1;
        let mut members: Vec<(String, PValue)> = Vec::new();
        self.ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(PValue::Obj(members));
        }
        loop {
            self.ws();
            if self.peek() != Some('"') {
                return Err("expected object key".to_string());
            }
            let key = self.string()?;
            if members.iter().any(|(k, _)| k == &key) {
                return Err(format!("duplicate object key {key:?}"));
            }
            self.ws();
            if self.peek() != Some(':') {
                return Err("expected ':'".to_string());
            }
            self.pos += 1;
            let value = self.value()?;
            members.push((key, value));
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some('}') => {
                    self.pos += 1;
                    return Ok(PValue::Obj(members));
                }
                _ => return Err("expected ',' or '}'".to_string()),
            }
        }
    }

    fn array(&mut self) -> Result<PValue, String> {
        self.pos += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(PValue::Arr(items));
        }
        loop {
            let value = self.value()?;
            items.push(value);
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(']') => {
                    self.pos += 1;
                    return Ok(PValue::Arr(items));
                }
                _ => return Err("expected ',' or ']'".to_string()),
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.pos += 1;
        let mut out = String::new();
        while let Some(ch) = self.peek() {
            self.pos += 1;
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let escape = self
                        .peek()
                        .ok_or_else(|| "unterminated escape".to_string())?;
                    self.pos += 1;
                    match escape {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let code = self.hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.peek() != Some('\\') {
                                    return Err("unpaired surrogate".to_string());
                                }
                                self.pos += 1;
                                if self.peek() != Some('u') {
                                    return Err("unpaired surrogate".to_string());
                                }
                                self.pos += 1;
                                let low = self.hex4()?;
                                let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                out.push(
                                    char::from_u32(combined)
                                        .ok_or_else(|| "invalid surrogate".to_string())?,
                                );
                            } else {
                                out.push(
                                    char::from_u32(code)
                                        .ok_or_else(|| "invalid codepoint".to_string())?,
                                );
                            }
                        }
                        other => return Err(format!("invalid escape \\{other}")),
                    }
                }
                c if (c as u32) < 0x20 => return Err("control character in string".to_string()),
                c => out.push(c),
            }
        }
        Err("unterminated string".to_string())
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for _ in 0..4 {
            let ch = self
                .peek()
                .ok_or_else(|| "short unicode escape".to_string())?;
            self.pos += 1;
            let digit = ch
                .to_digit(16)
                .ok_or_else(|| "bad unicode escape".to_string())?;
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<PValue, String> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            self.pos += 1;
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                self.pos += 1;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(v) = text.parse::<i64>() {
                return Ok(PValue::Int(v));
            }
            if let Ok(v) = text.parse::<u64>() {
                return Ok(PValue::UInt(v));
            }
        }
        let value: f64 = text.parse().map_err(|_| format!("bad number {text}"))?;
        Ok(PValue::Float(value))
    }
}

pub fn read_json_json(path: &Path) -> Result<Json, String> {
    let bytes = read_bytes(path)?;
    json::parse_exact(&bytes)
}

pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
    }
    fs::write(path, text.as_bytes())
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
    }
    fs::write(path, bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Python `json.dumps(doc, indent=2, sort_keys=True) + "\n"` (ensure_ascii=True).
pub fn json_indent2_sorted(doc: &PValue) -> String {
    format!("{}\n", doc.dumps_pretty(2, true, true))
}

/// Python `json.dumps(doc, indent=2) + "\n"` preserving insertion order.
pub fn json_indent2_ordered(doc: &PValue) -> String {
    format!("{}\n", doc.dumps_pretty(2, false, true))
}

pub fn json_default_compact(doc: &PValue) -> String {
    doc.dumps_compact(false, true)
}

pub fn rel_to(root: &Path, path: &Path) -> Result<String, String> {
    let root_real = gov_util::realpath_py(root);
    let path_real = gov_util::realpath_py(path);
    let rel = path_real.strip_prefix(&root_real).map_err(|_| {
        format!(
            "path {} is outside repository {}",
            path.display(),
            root.display()
        )
    })?;
    Ok(rel.to_string_lossy().replace('\\', "/"))
}

pub fn rel_to_string(root: &Path, path: &Path) -> String {
    rel_to(root, path).unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

pub fn relpath_string(path: &Path, base: &Path) -> String {
    gov_util::relpath(&gov_util::realpath_py(path), &gov_util::realpath_py(base))
        .to_string_lossy()
        .replace('\\', "/")
}

pub fn py_repr_str(text: &str) -> String {
    gov_util::py_repr(text)
}

pub fn py_list_repr(items: &[String]) -> String {
    gov_util::py_list_repr(items)
}

pub fn py_str_json(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_string(),
        Some(Json::Str(text)) => text.clone(),
        Some(Json::Bool(true)) => "True".to_string(),
        Some(Json::Bool(false)) => "False".to_string(),
        Some(Json::Int(n)) => n.to_string(),
        Some(Json::UInt(n)) => n.to_string(),
        Some(Json::Num(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(Json::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr_json(v))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(Json::Obj(map)) => format!(
            "{{{}}}",
            map.iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

pub fn py_repr_json(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Str(text) => gov_util::py_repr(text),
        _ => py_str_json(Some(value)),
    }
}

pub fn pv_get_str<'a>(value: &'a PValue, key: &str) -> Option<&'a str> {
    value.get(key).and_then(PValue::as_str)
}

pub fn pv_get_bool(value: &PValue, key: &str) -> Option<bool> {
    value.get(key).and_then(PValue::as_bool)
}

pub fn pv_get_i64(value: &PValue, key: &str) -> Option<i64> {
    value.get(key).and_then(PValue::as_i64)
}

pub fn pv_empty_obj() -> PValue {
    PValue::Obj(Vec::new())
}

/// Recursively list regular files under `dir`, sorted by path string.
pub fn walk_files_sorted(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn go(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                go(&path, out);
            } else if kind.is_file() {
                out.push(path);
            }
        }
    }
    if dir.is_dir() {
        go(dir, &mut out);
    }
    out.sort_by(|a, b| {
        a.to_string_lossy()
            .replace('\\', "/")
            .cmp(&b.to_string_lossy().replace('\\', "/"))
    });
    out
}

pub fn py_strip(text: &str) -> &str {
    text.trim()
}
