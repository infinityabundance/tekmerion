//! Shared helpers for the T11.131.3 measurement tool ports.
//!
//! Provides a Python-compatible ordered JSON value/encoder (insertion-ordered
//! objects, Python float spelling, `indent=2`/`sort_keys`/`ensure_ascii`
//! switches), Python-style rounding/float formatting and small file helpers.
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

/// Insertion-ordered JSON value with Python-compatible serialisation.
#[derive(Debug, Clone)]
pub enum PValue {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(String),
    Arr(Vec<PValue>),
    Obj(Vec<(String, PValue)>),
}

impl PartialEq for PValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (PValue::Null, PValue::Null) => true,
            (PValue::Bool(a), PValue::Bool(b)) => a == b,
            (PValue::Str(a), PValue::Str(b)) => a == b,
            (
                PValue::Int(_) | PValue::UInt(_) | PValue::Float(_),
                PValue::Int(_) | PValue::UInt(_) | PValue::Float(_),
            ) => {
                // Python compares int/float numerically; compare exact rationals
                // where both are integers, else by f64.
                match (self, other) {
                    (PValue::Int(a), PValue::Int(b)) => a == b,
                    (PValue::UInt(a), PValue::UInt(b)) => a == b,
                    (PValue::Int(a), PValue::UInt(b)) => *a >= 0 && *a as u64 == *b,
                    (PValue::UInt(a), PValue::Int(b)) => *b >= 0 && *a == *b as u64,
                    _ => match (self.as_f64(), other.as_f64()) {
                        (Some(a), Some(b)) => a == b,
                        _ => false,
                    },
                }
            }
            (PValue::Arr(a), PValue::Arr(b)) => a == b,
            (PValue::Obj(a), PValue::Obj(b)) => {
                // Python dict equality is membership-based, independent of key
                // insertion order.
                a.len() == b.len()
                    && a.iter().all(|(key, value)| {
                        b.iter()
                            .find(|(other_key, _)| other_key == key)
                            .map(|(_, other_value)| value == other_value)
                            .unwrap_or(false)
                    })
            }
            _ => false,
        }
    }
}

impl PValue {
    pub fn obj(members: Vec<(&str, PValue)>) -> PValue {
        PValue::Obj(
            members
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    pub fn arr(items: Vec<PValue>) -> PValue {
        PValue::Arr(items)
    }

    pub fn str(text: impl Into<String>) -> PValue {
        PValue::Str(text.into())
    }

    pub fn int(value: i64) -> PValue {
        PValue::Int(value)
    }

    pub fn uint(value: u64) -> PValue {
        if value <= i64::MAX as u64 {
            PValue::Int(value as i64)
        } else {
            PValue::UInt(value)
        }
    }

    pub fn float(value: f64) -> PValue {
        PValue::Float(value)
    }

    pub fn get(&self, key: &str) -> Option<&PValue> {
        match self {
            PValue::Obj(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut PValue> {
        match self {
            PValue::Obj(members) => members
                .iter_mut()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn set(&mut self, key: &str, value: PValue) {
        if let PValue::Obj(members) = self {
            if let Some((_, existing)) = members.iter_mut().find(|(name, _)| name == key) {
                *existing = value;
            } else {
                members.push((key.to_string(), value));
            }
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            PValue::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PValue::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            PValue::Int(value) => Some(*value),
            PValue::UInt(value) => i64::try_from(*value).ok(),
            PValue::Float(value) if value.is_finite() && value.fract() == 0.0 => {
                if *value >= i64::MIN as f64 && *value < 9223372036854775808.0 {
                    Some(*value as i64)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            PValue::UInt(value) => Some(*value),
            PValue::Int(value) => u64::try_from(*value).ok(),
            PValue::Float(value) if value.is_finite() && value.fract() == 0.0 => {
                if *value >= 0.0 && *value < 18446744073709551616.0 {
                    Some(*value as u64)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            PValue::Float(value) => Some(*value),
            PValue::Int(value) => Some(*value as f64),
            PValue::UInt(value) => Some(*value as f64),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[PValue]> {
        match self {
            PValue::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&[(String, PValue)]> {
        match self {
            PValue::Obj(members) => Some(members),
            _ => None,
        }
    }

    pub fn as_obj_mut(&mut self) -> Option<&mut Vec<(String, PValue)>> {
        match self {
            PValue::Obj(members) => Some(members),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, PValue::Null)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(PValue::as_str)
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(PValue::as_i64)
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(PValue::as_f64)
    }

    pub fn get_arr(&self, key: &str) -> Option<&[PValue]> {
        self.get(key).and_then(PValue::as_arr)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(PValue::as_bool)
    }

    /// Python `json.dumps(self, indent=None, sort_keys=..., ensure_ascii=...)`.
    pub fn dumps_compact(&self, sort_keys: bool, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, None, 0, sort_keys, ensure_ascii);
        out
    }

    /// Python `json.dumps(self, indent=n, sort_keys=..., ensure_ascii=...)`.
    pub fn dumps_pretty(&self, indent: usize, sort_keys: bool, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, Some(indent), 0, sort_keys, ensure_ascii);
        out
    }

    /// Python `json.dumps(self, separators=(",", ":"), sort_keys=True, ensure_ascii=...)`.
    pub fn dumps_canonical(&self, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_canonical(&mut out, ensure_ascii);
        out
    }

    fn encode_canonical(&self, out: &mut String, ensure_ascii: bool) {
        match self {
            PValue::Null => out.push_str("null"),
            PValue::Bool(true) => out.push_str("true"),
            PValue::Bool(false) => out.push_str("false"),
            PValue::Int(value) => out.push_str(&value.to_string()),
            PValue::UInt(value) => out.push_str(&value.to_string()),
            PValue::Float(value) => out.push_str(&py_float_repr(*value)),
            PValue::Str(text) => encode_py_string(text, ensure_ascii, out),
            PValue::Arr(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    item.encode_canonical(out, ensure_ascii);
                }
                out.push(']');
            }
            PValue::Obj(members) => {
                let mut sorted: Vec<&(String, PValue)> = members.iter().collect();
                sorted.sort_by(|a, b| a.0.cmp(&b.0));
                out.push('{');
                for (index, (key, item)) in sorted.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    encode_py_string(key, ensure_ascii, out);
                    out.push(':');
                    item.encode_canonical(out, ensure_ascii);
                }
                out.push('}');
            }
        }
    }

    fn encode_into(
        &self,
        out: &mut String,
        indent: Option<usize>,
        depth: usize,
        sort_keys: bool,
        ensure_ascii: bool,
    ) {
        match self {
            PValue::Null => out.push_str("null"),
            PValue::Bool(true) => out.push_str("true"),
            PValue::Bool(false) => out.push_str("false"),
            PValue::Int(value) => out.push_str(&value.to_string()),
            PValue::UInt(value) => out.push_str(&value.to_string()),
            PValue::Float(value) => out.push_str(&py_float_repr(*value)),
            PValue::Str(text) => encode_py_string(text, ensure_ascii, out),
            PValue::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                if let Some(width) = indent {
                    out.push('\n');
                    for (index, item) in items.iter().enumerate() {
                        push_spaces(out, (depth + 1) * width);
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii);
                        if index + 1 < items.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    push_spaces(out, depth * width);
                    out.push(']');
                } else {
                    for (index, item) in items.iter().enumerate() {
                        if index > 0 {
                            out.push_str(", ");
                        }
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii);
                    }
                    out.push(']');
                }
            }
            PValue::Obj(members) => {
                if members.is_empty() {
                    out.push_str("{}");
                    return;
                }
                let mut sorted: Vec<(String, PValue)> = members.clone();
                if sort_keys {
                    sorted.sort_by(|a, b| a.0.cmp(&b.0));
                }
                out.push('{');
                if let Some(width) = indent {
                    out.push('\n');
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        push_spaces(out, (depth + 1) * width);
                        encode_py_string(key, ensure_ascii, out);
                        out.push_str(": ");
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii);
                        if index + 1 < sorted.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    push_spaces(out, depth * width);
                    out.push('}');
                } else {
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        if index > 0 {
                            out.push_str(", ");
                        }
                        encode_py_string(key, ensure_ascii, out);
                        out.push_str(": ");
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii);
                    }
                    out.push('}');
                }
            }
        }
    }

    /// Convert from the shared strict `Json` parser (keys arrive sorted).
    pub fn from_json(value: &Json) -> PValue {
        match value {
            Json::Null => PValue::Null,
            Json::Bool(b) => PValue::Bool(*b),
            Json::Int(i) => PValue::Int(*i),
            Json::UInt(u) => PValue::uint(*u),
            Json::Num(n) => PValue::Float(*n),
            Json::Str(s) => PValue::Str(s.clone()),
            Json::Arr(items) => PValue::Arr(items.iter().map(PValue::from_json).collect()),
            Json::Obj(members) => PValue::Obj(
                members
                    .iter()
                    .map(|(key, item)| (key.clone(), PValue::from_json(item)))
                    .collect(),
            ),
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            PValue::Null => Json::Null,
            PValue::Bool(b) => Json::Bool(*b),
            PValue::Int(i) => Json::Int(*i),
            PValue::UInt(u) => Json::UInt(*u),
            PValue::Float(f) => Json::Num(*f),
            PValue::Str(s) => Json::Str(s.clone()),
            PValue::Arr(items) => Json::Arr(items.iter().map(PValue::to_json).collect()),
            PValue::Obj(members) => {
                let mut map = std::collections::BTreeMap::new();
                for (key, item) in members {
                    map.insert(key.clone(), item.to_json());
                }
                Json::Obj(map)
            }
        }
    }
}

fn push_spaces(out: &mut String, count: usize) {
    for _ in 0..count {
        out.push(' ');
    }
}

fn encode_py_string(text: &str, ensure_ascii: bool, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if ensure_ascii && (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", unit));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Python `repr(float)` spelling.
pub fn py_float_repr(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .to_string();
    }
    let abs = value.abs();
    // Python uses scientific notation below 1e-4 or at/above 1e16.
    let use_sci = abs < 1e-4 || abs >= 1e16;
    if use_sci {
        let text = format!("{value:e}");
        // Rust `{:e}` produces e.g. `1e-5`, `1.5e16`; Python pads exponent to 2
        // digits and adds a `+` sign for positive exponents.
        let (mantissa, exponent) = match text.split_once('e') {
            Some((m, e)) => (m.to_string(), e.parse::<i32>().unwrap_or(0)),
            None => (text, 0),
        };
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", exponent.abs());
    }
    let text = format!("{value}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

/// Python `format(value, f".{digits}f")`.
pub fn fmt_fixed(value: f64, digits: usize) -> String {
    format!("{:.*}", digits, value)
}

/// Python `format(value, f".{precision}g")`.
pub fn py_format_g(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if !value.is_finite() {
        return py_float_repr(value);
    }
    let precision = precision.max(1);
    let sci = format!("{:.*e}", precision - 1, value);
    let (mantissa_raw, exp_raw) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exponent: i32 = exp_raw.parse().unwrap_or(0);
    if exponent < -4 || exponent >= precision as i32 {
        let mut mantissa = mantissa_raw.to_string();
        if mantissa.contains('.') {
            while mantissa.ends_with('0') {
                mantissa.pop();
            }
            if mantissa.ends_with('.') {
                mantissa.pop();
            }
        }
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", exponent.abs());
    }
    let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
    let mut fixed = format!("{:.*}", decimals, value);
    if fixed.contains('.') {
        while fixed.ends_with('0') {
            fixed.pop();
        }
        if fixed.ends_with('.') {
            fixed.pop();
        }
    }
    fixed
}

/// Python `round(value, digits)` returning a float.
pub fn py_round(value: f64, digits: i32) -> f64 {
    if !value.is_finite() {
        return value;
    }
    if digits == 0 {
        // Python round(x) without ndigits returns int; round(x, 0) follows
        // round-half-even on the exact binary value. Rust formatting matches
        // the common path; exact ties are rare in measurements.
        let rounded = format!("{value:.0}");
        return rounded.parse::<f64>().unwrap_or(value);
    }
    let text = format!("{:.*}", digits as usize, value);
    text.parse::<f64>().unwrap_or(value)
}

/// Python `int(text)` for base-10 numeric strings (allows surrounding spaces
/// and a leading sign; refuses underscores only where Python would allow them).
pub fn parse_py_int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<i64>().ok()
}

pub fn read_json_py(path: &Path) -> Result<PValue, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let parsed = json::parse_exact(&bytes)?;
    Ok(PValue::from_json(&parsed))
}

pub fn read_json_str_py(text: &str) -> Result<PValue, String> {
    let parsed = json::parse_exact(text.as_bytes())?;
    Ok(PValue::from_json(&parsed))
}


/// Python `json.loads` compatibility for non-standard numeric tokens that the
/// Python tooling emits/accepts (`Infinity`, `-Infinity`, `NaN`). Tokens are
/// replaced outside strings with private sentinel strings and restored as
/// floats after strict parsing; every other JSON rule is unchanged.
pub fn read_json_str_py_loose(text: &str) -> Result<PValue, String> {
    const INF_MARK: &str = "\u{1}__TEKMERION_PY_INFINITY__\u{1}";
    const NINF_MARK: &str = "\u{1}__TEKMERION_PY_NEG_INFINITY__\u{1}";
    const NAN_MARK: &str = "\u{1}__TEKMERION_PY_NAN__\u{1}";
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    let mut in_string = false;
    let mut escape = false;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if in_string {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }
        let prev_ok = i == 0
            || !(bytes[i - 1] as char).is_ascii_alphanumeric() && bytes[i - 1] != b'_';
        if prev_ok {
            let rest = &text[i..];
            let candidates: [(&str, &str); 3] = [
                ("-Infinity", NINF_MARK),
                ("Infinity", INF_MARK),
                ("NaN", NAN_MARK),
            ];
            let mut matched = false;
            for (token, mark) in candidates {
                if rest.starts_with(token) {
                    let end = i + token.len();
                    let next_ok = end >= bytes.len()
                        || (!(bytes[end] as char).is_ascii_alphanumeric() && bytes[end] != b'_');
                    if next_ok {
                        out.push('"');
                        for c in mark.chars() {
                            if c == '\u{1}' {
                                out.push_str("\\u0001");
                            } else {
                                out.push(c);
                            }
                        }
                        out.push('"');
                        i = end;
                        matched = true;
                        break;
                    }
                }
            }
            if matched {
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    let parsed = json::parse_exact(out.as_bytes())?;
    fn restore(value: PValue) -> PValue {
        const INF_MARK: &str = "\u{1}__TEKMERION_PY_INFINITY__\u{1}";
        const NINF_MARK: &str = "\u{1}__TEKMERION_PY_NEG_INFINITY__\u{1}";
        const NAN_MARK: &str = "\u{1}__TEKMERION_PY_NAN__\u{1}";
        match value {
            PValue::Str(s) if s == INF_MARK => PValue::Float(f64::INFINITY),
            PValue::Str(s) if s == NINF_MARK => PValue::Float(f64::NEG_INFINITY),
            PValue::Str(s) if s == NAN_MARK => PValue::Float(f64::NAN),
            PValue::Arr(a) => PValue::Arr(a.into_iter().map(restore).collect()),
            PValue::Obj(o) => PValue::Obj(
                o.into_iter().map(|(k, v)| (k, restore(v))).collect(),
            ),
            other => other,
        }
    }
    Ok(restore(PValue::from_json(&parsed)))
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

pub fn write_text_atomic(path: &Path, text: &str) -> Result<(), String> {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        _ => {}
    }
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("output")
    ));
    fs::write(&tmp, text).map_err(|error| format!("cannot write {}: {error}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|error| format!("cannot replace {}: {error}", path.display()))
}

/// Resolve the repository root as Python `Path(__file__).resolve().parents[1]`.
pub fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn rel_to(root: &Path, path: &Path) -> String {
    gov_util::relpath(path, root)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Normalise a path the way `str(Path)` would (resolve `.`/`..` lexically).
pub fn abs_norm(path: &Path) -> PathBuf {
    gov_util::abspath(path)
}

/// Python `str.strip()` on ASCII whitespace.
pub fn py_strip(text: &str) -> &str {
    gov_util::strip_py(text)
}

/// Python `str.isdigit()` (ASCII digits only is sufficient for the tooling).
pub fn py_isdigit(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit())
}

/// Python `isinstance(value, bool)` guard helper for numeric checks.
pub fn is_number_value(value: &PValue) -> bool {
    matches!(value, PValue::Int(_) | PValue::UInt(_) | PValue::Float(_))
}

/// Python `isinstance(value, int) and not isinstance(value, bool)`.
pub fn is_int_value(value: &PValue) -> bool {
    matches!(value, PValue::Int(_) | PValue::UInt(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_repr_matches_python_shapes() {
        assert_eq!(py_float_repr(0.0), "0.0");
        assert_eq!(py_float_repr(1.5), "1.5");
        assert_eq!(py_float_repr(12.0), "12.0");
        assert_eq!(py_float_repr(-0.0), "-0.0");
        assert_eq!(py_float_repr(1e-5), "1e-05");
        assert_eq!(py_float_repr(1.5e16), "1.5e+16");
        assert_eq!(py_float_repr(1e16), "1e+16");
    }

    #[test]
    fn ordered_object_serialisation_preserves_and_sorts() {
        let value = PValue::obj(vec![
            ("b", PValue::Int(1)),
            (
                "a",
                PValue::Arr(vec![PValue::Float(0.0), PValue::Bool(true)]),
            ),
        ]);
        assert_eq!(
            value.dumps_pretty(2, false, true),
            "{\n  \"b\": 1,\n  \"a\": [\n    0.0,\n    true\n  ]\n}"
        );
        assert_eq!(
            value.dumps_compact(true, true),
            "{\"a\": [0.0, true], \"b\": 1}"
        );
        assert_eq!(value.dumps_canonical(true), "{\"a\":[0.0,true],\"b\":1}");
    }

    #[test]
    fn parses_and_round_trips_json() {
        let parsed = read_json_str_py("{\"x\": 1, \"y\": [true, null, 2.5]}").unwrap();
        assert_eq!(parsed.get_i64("x"), Some(1));
        assert_eq!(parsed.get("y").unwrap().as_arr().unwrap().len(), 3);
    }
}
