//! Small parity helpers shared by the T11.131.5 governance ports.
//!
//! Python-compatible line splitting, path normalization, `repr` formatting and
//! JSON encoders (including insertion order for the historical mirror map).
//! **Not on the verdict path.**

use std::path::{Component, Path, PathBuf};

use crate::tools::json::Json;

/// Python `str.splitlines()` for common line boundaries.
pub fn splitlines_py(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let len = ch.len_utf8();
        let is_break = ch == '\n'
            || ch == '\r'
            || ch == '\u{000b}'
            || ch == '\u{000c}'
            || ch == '\u{001c}'
            || ch == '\u{001d}'
            || ch == '\u{001e}'
            || ch == '\u{0085}'
            || ch == '\u{2028}'
            || ch == '\u{2029}';
        if is_break {
            out.push(&text[start..i]);
            if ch == '\r' && i + 1 < text.len() && bytes[i + 1] == b'\n' {
                i += 2;
            } else {
                i += len;
            }
            start = i;
        } else {
            i += len;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Python `str.splitlines(keepends=True)`.
pub fn splitlines_keepends_py(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let len = ch.len_utf8();
        let is_break = ch == '\n'
            || ch == '\r'
            || ch == '\u{000b}'
            || ch == '\u{000c}'
            || ch == '\u{001c}'
            || ch == '\u{001d}'
            || ch == '\u{001e}'
            || ch == '\u{0085}'
            || ch == '\u{2028}'
            || ch == '\u{2029}';
        if is_break {
            if ch == '\r' && i + 1 < text.len() && bytes[i + 1] == b'\n' {
                out.push(&text[start..i + 2]);
                i += 2;
            } else {
                i += len;
                out.push(&text[start..i]);
            }
            start = i;
        } else {
            i += len;
        }
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

/// Split lines keeping raw line endings, for byte-preserving message filters.
pub fn splitlines_keepends_bytes(data: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < data.len() {
        let byte = data[i];
        if byte == b'\n' {
            i += 1;
            out.push(&data[start..i]);
            start = i;
        } else if byte == b'\r' {
            if i + 1 < data.len() && data[i + 1] == b'\n' {
                i += 2;
            } else {
                i += 1;
            }
            out.push(&data[start..i]);
            start = i;
        } else {
            i += 1;
        }
    }
    if start < data.len() {
        out.push(&data[start..]);
    }
    out
}

pub fn strip_py(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace())
}

pub fn rstrip_py(text: &str) -> &str {
    text.trim_end_matches(|c: char| c.is_whitespace())
}

/// Collapse all whitespace runs to single spaces and strip, matching `re.sub(r"\s+", " ", text).strip()`.
pub fn collapse_whitespace(text: &str) -> String {
    let mut out = String::new();
    let mut in_ws = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                in_ws = true;
            }
        } else {
            if in_ws {
                out.push(' ');
                in_ws = false;
            }
            out.push(ch);
        }
    }
    out
}

/// Python `repr()` for strings (ASCII-oriented, matching the error messages used here).
pub fn py_repr(text: &str) -> String {
    let use_double = text.contains('\'') && !text.contains('"');
    let quote = if use_double { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || (c as u32) == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

pub fn py_list_repr(items: &[String]) -> String {
    let inner: Vec<String> = items.iter().map(|s| py_repr(s)).collect();
    format!("[{}]", inner.join(", "))
}

pub fn py_option_str(value: Option<&str>) -> &str {
    value.unwrap_or("None")
}

pub fn current_dir() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Python `os.path.normpath`.
pub fn normpath(path: &Path) -> PathBuf {
    let mut absolute = false;
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => parts.push(prefix.as_os_str().to_os_string()),
            Component::RootDir => absolute = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(last) = parts.last() {
                    if last != ".." {
                        parts.pop();
                    } else if !absolute {
                        parts.push(std::ffi::OsString::from(".."));
                    }
                } else if !absolute {
                    parts.push(std::ffi::OsString::from(".."));
                }
            }
            Component::Normal(part) => parts.push(part.to_os_string()),
        }
    }
    let mut out = PathBuf::new();
    if absolute {
        out.push("/");
    }
    for part in parts {
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

/// Python `os.path.abspath`.
pub fn abspath(path: &Path) -> PathBuf {
    if path.is_absolute() {
        normpath(path)
    } else {
        normpath(&current_dir().join(path))
    }
}

/// Python `os.path.relpath` (both sides made absolute lexically).
pub fn relpath(path: &Path, start: &Path) -> PathBuf {
    let path = abspath(path);
    let start = abspath(start);
    let path_parts: Vec<Component<'_>> = path.components().collect();
    let start_parts: Vec<Component<'_>> = start.components().collect();
    let mut common = 0usize;
    while common < path_parts.len()
        && common < start_parts.len()
        && path_parts[common] == start_parts[common]
    {
        common += 1;
    }
    let mut out = PathBuf::new();
    for _ in common..start_parts.len() {
        out.push("..");
    }
    for component in &path_parts[common..] {
        if let Component::Normal(part) = component {
            out.push(part);
        } else if let Component::RootDir = component {
            out.push("/");
        } else if let Component::Prefix(prefix) = component {
            out.push(prefix.as_os_str());
        }
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    out
}

/// Python `os.path.realpath` that also works for paths whose leaf does not exist.
pub fn realpath_py(path: &Path) -> PathBuf {
    let absolute = abspath(path);
    if let Ok(canonical) = std::fs::canonicalize(&absolute) {
        return canonical;
    }
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut ancestor = absolute.clone();
    loop {
        if ancestor.exists() {
            let mut out = std::fs::canonicalize(&ancestor).unwrap_or(ancestor);
            for part in suffix.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match ancestor.file_name() {
            Some(name) => {
                suffix.push(name.to_os_string());
                if !ancestor.pop() {
                    break;
                }
            }
            None => break,
        }
    }
    absolute
}

pub fn realpath_string(path: &Path) -> String {
    realpath_py(path).to_string_lossy().into_owned()
}

/// True when `path` is `root` or lexically below it after realpath.
pub fn real_is_within(path: &Path, root: &Path) -> bool {
    let resolved = realpath_py(path);
    let base = realpath_py(root);
    resolved.starts_with(&base)
}

/// True when `path` is `root` or lexically below it after abspath/normpath.
pub fn lexical_is_within(path: &Path, root: &Path) -> bool {
    abspath(path).starts_with(abspath(root))
}

// ---------------------------------------------------------------------------
// Python-compatible JSON encoders
// ---------------------------------------------------------------------------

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

pub fn py_json_quote(text: &str, ensure_ascii: bool) -> String {
    let mut out = String::new();
    encode_py_string(text, ensure_ascii, &mut out);
    out
}

/// Python `json.dumps(value, indent=indent, sort_keys=True, ensure_ascii=...)`
/// (without a trailing newline). Object keys are always sorted.
pub fn encode_pretty_sorted(value: &Json, indent: usize, ensure_ascii: bool) -> String {
    let mut out = String::new();
    encode_pretty_into(value, &mut out, 0, indent, ensure_ascii);
    out
}

fn pad(out: &mut String, level: usize, indent: usize) {
    for _ in 0..level * indent {
        out.push(' ');
    }
}

fn encode_pretty_into(
    value: &Json,
    out: &mut String,
    depth: usize,
    indent: usize,
    ensure_ascii: bool,
) {
    match value {
        Json::Arr(items) if !items.is_empty() => {
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                pad(out, depth + 1, indent);
                encode_pretty_into(item, out, depth + 1, indent, ensure_ascii);
                if index + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, depth, indent);
            out.push(']');
        }
        Json::Obj(members) if !members.is_empty() => {
            out.push_str("{\n");
            let total = members.len();
            for (index, (key, item)) in members.iter().enumerate() {
                pad(out, depth + 1, indent);
                encode_py_string(key, ensure_ascii, out);
                out.push_str(": ");
                encode_pretty_into(item, out, depth + 1, indent, ensure_ascii);
                if index + 1 < total {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, depth, indent);
            out.push('}');
        }
        _ => encode_compact(value, out, ensure_ascii),
    }
}

fn encode_compact(value: &Json, out: &mut String, ensure_ascii: bool) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Num(number) => {
            if number.is_finite() {
                out.push_str(&number.to_string());
            } else {
                out.push_str("null");
            }
        }
        Json::Int(number) => out.push_str(&number.to_string()),
        Json::UInt(number) => out.push_str(&number.to_string()),
        Json::Str(text) => encode_py_string(text, ensure_ascii, out),
        Json::Arr(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                encode_compact(item, out, ensure_ascii);
            }
            out.push(']');
        }
        Json::Obj(members) => {
            out.push('{');
            for (index, (key, item)) in members.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                encode_py_string(key, ensure_ascii, out);
                out.push_str(": ");
                encode_compact(item, out, ensure_ascii);
            }
            out.push('}');
        }
    }
}

/// Python `json.dumps(value, sort_keys=True)` (default separators `, ` and `: `).
pub fn encode_python_default_sorted(value: &Json) -> String {
    let mut out = String::new();
    encode_compact(value, &mut out, true);
    out
}

/// Insertion-ordered JSON value for `json.dumps(..., indent=2, ensure_ascii=False)`.
#[derive(Debug, Clone, PartialEq)]
pub enum OrderedJson {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<OrderedJson>),
    Obj(Vec<(String, OrderedJson)>),
}

impl OrderedJson {
    pub fn encode_pretty(&self, indent: usize, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, 0, indent, ensure_ascii);
        out
    }

    fn encode_into(&self, out: &mut String, depth: usize, indent: usize, ensure_ascii: bool) {
        match self {
            OrderedJson::Null => out.push_str("null"),
            OrderedJson::Bool(true) => out.push_str("true"),
            OrderedJson::Bool(false) => out.push_str("false"),
            OrderedJson::Int(value) => out.push_str(&value.to_string()),
            OrderedJson::Str(text) => encode_py_string(text, ensure_ascii, out),
            OrderedJson::Arr(items) if items.is_empty() => out.push_str("[]"),
            OrderedJson::Arr(items) => {
                out.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    pad(out, depth + 1, indent);
                    item.encode_into(out, depth + 1, indent, ensure_ascii);
                    if index + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                pad(out, depth, indent);
                out.push(']');
            }
            OrderedJson::Obj(members) if members.is_empty() => out.push_str("{}"),
            OrderedJson::Obj(members) => {
                out.push_str("{\n");
                for (index, (key, item)) in members.iter().enumerate() {
                    pad(out, depth + 1, indent);
                    encode_py_string(key, ensure_ascii, out);
                    out.push_str(": ");
                    item.encode_into(out, depth + 1, indent, ensure_ascii);
                    if index + 1 < members.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                pad(out, depth, indent);
                out.push('}');
            }
        }
    }
}

/// Split `value` on an ASCII delimiter while preserving empty fields (for CSV lines).
pub fn split_char(text: &str, delimiter: char) -> Vec<&str> {
    text.split(delimiter).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_splitting_matches_python_shapes() {
        assert_eq!(splitlines_py("a\nb\r\nc"), vec!["a", "b", "c"]);
        assert_eq!(splitlines_py("a\n"), vec!["a"]);
        assert_eq!(splitlines_py(""), Vec::<&str>::new());
        assert_eq!(splitlines_keepends_py("a\nb\r\n"), vec!["a\n", "b\r\n"]);
        assert_eq!(
            splitlines_keepends_bytes(b"a\nb\r\n"),
            vec![&b"a\n"[..], &b"b\r\n"[..]]
        );
    }

    #[test]
    fn json_encoders_match_python_spacing_and_ascii() {
        let value = Json::object([
            ("b", Json::Arr(vec![Json::Int(1), Json::Str("x—".into())])),
            ("a", Json::Bool(true)),
        ]);
        assert_eq!(
            encode_pretty_sorted(&value, 2, true),
            "{\n  \"a\": true,\n  \"b\": [\n    1,\n    \"x\\u2014\"\n  ]\n}"
        );
        assert_eq!(
            encode_python_default_sorted(&value),
            "{\"a\": true, \"b\": [1, \"x\\u2014\"]}"
        );
        assert_eq!(py_json_quote("x—", false), "\"x—\"");
    }

    #[test]
    fn ordered_json_preserves_insertion_order() {
        let value = OrderedJson::Obj(vec![
            ("z".into(), OrderedJson::Int(1)),
            (
                "a".into(),
                OrderedJson::Arr(vec![OrderedJson::Str("é".into())]),
            ),
        ]);
        assert_eq!(
            value.encode_pretty(2, false),
            "{\n  \"z\": 1,\n  \"a\": [\n    \"é\"\n  ]\n}"
        );
    }

    #[test]
    fn path_helpers_are_lexical_and_repr_matches_basic_python() {
        assert_eq!(normpath(Path::new("a/./b/../c")), PathBuf::from("a/c"));
        assert_eq!(abspath(Path::new("/a/b/../c")), PathBuf::from("/a/c"));
        assert_eq!(
            relpath(Path::new("/a/b/c"), Path::new("/a")),
            PathBuf::from("b/c")
        );
        assert_eq!(
            relpath(Path::new("/a/x"), Path::new("/a/b/c")),
            PathBuf::from("../../x")
        );
        assert_eq!(py_repr("abc"), "'abc'");
        assert_eq!(py_repr("a'b"), "\"a'b\"");
        assert_eq!(py_list_repr(&["a".into(), "b".into()]), "['a', 'b']");
    }
}
