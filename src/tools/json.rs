//! Minimal strict JSON reader for tooling. Not on the verdict path.
//!
//! The corpus (`problems.json`) is machine-generated UTF-8 JSON. This parser
//! accepts exactly RFC 8259 JSON (including `\uXXXX` and surrogate pairs) and
//! refuses trailing bytes, duplicate object keys and unescaped control bytes.

use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    /// Exact signed integer (T11.131.1). [`parse`] keeps returning [`Json::Num`]
    /// for backwards compatibility; use [`parse_exact`] to obtain exact
    /// integers where representable.
    Int(i64),
    /// Exact unsigned integer (T11.131.1).
    UInt(u64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.get(key),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        match self {
            Json::Obj(m) => m.get_mut(key),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            Json::Int(n) => Some(*n as f64),
            Json::UInt(n) => Some(*n as f64),
            _ => None,
        }
    }

    /// Exact integer view. `Num` is accepted only when finite, integral and
    /// representable as `i64`; `UInt` only when it fits `i64`.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(n) => Some(*n),
            Json::UInt(n) => i64::try_from(*n).ok(),
            Json::Num(n) if n.is_finite() && n.fract() == 0.0 => {
                if *n >= i64::MIN as f64 && *n < 9223372036854775808.0 {
                    Some(*n as i64)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Exact unsigned integer view. Negative signed values and non-integral
    /// numbers are refused rather than wrapped.
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::UInt(n) => Some(*n),
            Json::Int(n) => u64::try_from(*n).ok(),
            Json::Num(n) if n.is_finite() && n.fract() == 0.0 => {
                if *n >= 0.0 && *n < 18446744073709551616.0 {
                    Some(*n as u64)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_obj_mut(&mut self) -> Option<&mut BTreeMap<String, Json>> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Json>> {
        match self {
            Json::Arr(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Json::Null => "null",
            Json::Bool(_) => "boolean",
            Json::Num(_) | Json::Int(_) | Json::UInt(_) => "number",
            Json::Str(_) => "string",
            Json::Arr(_) => "array",
            Json::Obj(_) => "object",
        }
    }

    /// Build an object from key/value pairs. Later duplicates deterministically
    /// overwrite earlier ones.
    pub fn object<I, K>(members: I) -> Json
    where
        I: IntoIterator<Item = (K, Json)>,
        K: Into<String>,
    {
        let mut map = BTreeMap::new();
        for (key, value) in members {
            map.insert(key.into(), value);
        }
        Json::Obj(map)
    }

    pub fn array<I>(items: I) -> Json
    where
        I: IntoIterator<Item = Json>,
    {
        Json::Arr(items.into_iter().collect())
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Json::as_str)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Json::as_bool)
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Json::as_i64)
    }

    pub fn get_u64(&self, key: &str) -> Option<u64> {
        self.get(key).and_then(Json::as_u64)
    }

    pub fn get_array(&self, key: &str) -> Option<&[Json]> {
        self.get(key).and_then(Json::as_array)
    }

    pub fn get_obj(&self, key: &str) -> Option<&BTreeMap<String, Json>> {
        self.get(key).and_then(Json::as_obj)
    }
}

/// The top-level members of a JSON object as `(decoded key, raw value bytes)`.
///
/// The value slices borrow from `bytes` and preserve the source spelling
/// exactly: whitespace, indentation, escape sequences and number formatting are
/// untouched. That is what lets a recorded fixture be compared **byte for byte**
/// with the live corpus (XVI.A1); `parse` deliberately does not preserve them.
///
/// The input must be a single JSON object with no trailing bytes and no
/// duplicate keys, matching [`parse`].
pub fn top_level_members(bytes: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let s = std::str::from_utf8(bytes).map_err(|_| "input is not UTF-8".to_string())?;
    let mut p = Parser {
        s: s.as_bytes(),
        i: 0,
        exact: false,
    };
    p.ws();
    p.eat(b'{')?;
    p.ws();
    let mut out: Vec<(String, &[u8])> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if p.peek() == Some(b'}') {
        p.i += 1;
    } else {
        loop {
            p.ws();
            let key = p.string()?;
            p.ws();
            p.eat(b':')?;
            p.ws();
            let start = p.i;
            p.skip_value()?;
            let end = p.i;
            if !seen.insert(key.clone()) {
                return Err(format!("duplicate object key {key:?}"));
            }
            out.push((key, &p.s[start..end]));
            p.ws();
            match p.peek() {
                Some(b',') => p.i += 1,
                Some(b'}') => {
                    p.i += 1;
                    break;
                }
                _ => return Err(format!("expected , or }} at offset {}", p.i)),
            }
        }
    }
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("trailing bytes at offset {}", p.i));
    }
    Ok(out)
}

pub fn parse(bytes: &[u8]) -> Result<Json, String> {
    parse_with_mode(bytes, false)
}

/// Strict parser that preserves integers exactly as [`Json::Int`] /
/// [`Json::UInt`] when they fit, falling back to [`Json::Num`] for fractional
/// or out-of-range numbers. [`parse`] remains unchanged for existing users.
pub fn parse_exact(bytes: &[u8]) -> Result<Json, String> {
    parse_with_mode(bytes, true)
}

fn parse_with_mode(bytes: &[u8], exact: bool) -> Result<Json, String> {
    let s = std::str::from_utf8(bytes).map_err(|_| "input is not UTF-8".to_string())?;
    let mut p = Parser {
        s: s.as_bytes(),
        i: 0,
        exact,
    };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != p.s.len() {
        return Err(format!("trailing bytes at offset {}", p.i));
    }
    Ok(v)
}

/// Serialise a value as compact, canonical JSON.
///
/// Object keys are emitted in `BTreeMap` order (sorted), so equal values always
/// produce the same bytes. That makes `encode` safe to hash for content
/// addressing. This is the encoder half of the minimal reader above; it is not
/// on the verdict path.
pub fn encode(value: &Json) -> String {
    let mut out = String::new();
    encode_into(value, &mut out);
    out
}

/// Explicit name for the canonical compact encoding; identical to [`encode`].
pub fn encode_canonical(value: &Json) -> String {
    encode(value)
}

/// Append the canonical compact encoding of `value` to `out` without building
/// an intermediate `String`. Produces exactly the bytes of [`encode`].
pub fn write_into(value: &Json, out: &mut String) {
    encode_into(value, out);
}

/// Append `text` as a quoted, escaped JSON string. Identical bytes to
/// `encode(&Json::Str(text.to_string()))`.
pub fn write_quoted(text: &str, out: &mut String) {
    encode_string(text, out);
}

/// Append a canonical JSON number exactly as `encode` writes `Json::Num`: a
/// finite float uses Rust's `f64` formatting, non-finite becomes `null`.
pub fn write_number(number: f64, out: &mut String) {
    if number.is_finite() {
        out.push_str(&number.to_string());
    } else {
        out.push_str("null");
    }
}

/// Pretty, still key-sorted JSON with two-space indentation and no trailing
/// newline (matching Python `json.dumps(..., sort_keys=True, indent=2)`).
pub fn encode_pretty(value: &Json, indent: usize) -> String {
    let mut out = String::new();
    encode_pretty_into(value, &mut out, 0, indent);
    out
}

/// Escape a string and return it with the surrounding quotes, matching the
/// encoder used by [`encode`].
pub fn quote_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    encode_string(text, &mut out);
    out
}

/// Escape a string body without the surrounding quotes.
pub fn escape_string_body(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    encode_string_body(text, &mut out);
    out
}

fn encode_into(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Num(number) => write_number(*number, out),
        Json::Int(number) => out.push_str(&number.to_string()),
        Json::UInt(number) => out.push_str(&number.to_string()),
        Json::Str(text) => encode_string(text, out),
        Json::Arr(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                encode_into(item, out);
            }
            out.push(']');
        }
        Json::Obj(members) => {
            out.push('{');
            for (index, (key, item)) in members.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                encode_string(key, out);
                out.push(':');
                encode_into(item, out);
            }
            out.push('}');
        }
    }
}

fn encode_pretty_into(value: &Json, out: &mut String, depth: usize, indent: usize) {
    let pad = |out: &mut String, level: usize| {
        for _ in 0..level * indent {
            out.push(' ');
        }
    };
    match value {
        Json::Arr(items) if !items.is_empty() => {
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                pad(out, depth + 1);
                encode_pretty_into(item, out, depth + 1, indent);
                if index + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, depth);
            out.push(']');
        }
        Json::Obj(members) if !members.is_empty() => {
            out.push_str("{\n");
            let total = members.len();
            for (index, (key, item)) in members.iter().enumerate() {
                pad(out, depth + 1);
                encode_string(key, out);
                out.push_str(": ");
                encode_pretty_into(item, out, depth + 1, indent);
                if index + 1 < total {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, depth);
            out.push('}');
        }
        _ => encode_into(value, out),
    }
}

fn encode_string(text: &str, out: &mut String) {
    out.push('"');
    encode_string_body(text, out);
    out.push('"');
}

fn encode_string_body(text: &str, out: &mut String) {
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    exact: bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn eat(&mut self, want: u8) -> Result<(), String> {
        if self.peek() == Some(want) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("expected {:?} at offset {}", want as char, self.i))
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.peek() {
            Some(b'n') => self.lit(b"null", Json::Null),
            Some(b't') => self.lit(b"true", Json::Bool(true)),
            Some(b'f') => self.lit(b"false", Json::Bool(false)),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => self.array(),
            Some(b'{') => self.object(),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(c) => Err(format!(
                "unexpected byte {:?} at offset {}",
                c as char, self.i
            )),
            None => Err("unexpected end of input".to_string()),
        }
    }

    fn lit(&mut self, text: &[u8], out: Json) -> Result<Json, String> {
        if self.s[self.i..].starts_with(text) {
            self.i += text.len();
            Ok(out)
        } else {
            Err(format!("bad literal at offset {}", self.i))
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.eat(b'[')?;
        self.ws();
        let mut out = Vec::new();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Json::Arr(out));
        }
        loop {
            self.ws();
            out.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b']') => {
                    self.i += 1;
                    return Ok(Json::Arr(out));
                }
                _ => return Err(format!("expected , or ] at offset {}", self.i)),
            }
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.eat(b'{')?;
        self.ws();
        let mut out = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Json::Obj(out));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            self.eat(b':')?;
            self.ws();
            let val = self.value()?;
            if out.insert(key.clone(), val).is_some() {
                return Err(format!("duplicate object key {key:?}"));
            }
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b'}') => {
                    self.i += 1;
                    return Ok(Json::Obj(out));
                }
                _ => return Err(format!("expected , or }} at offset {}", self.i)),
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let mut out = String::new();
        loop {
            let c = self
                .peek()
                .ok_or_else(|| "unterminated string".to_string())?;
            self.i += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = self
                        .peek()
                        .ok_or_else(|| "unterminated escape".to_string())?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&hi) {
                                if self.s[self.i..].starts_with(b"\\u") {
                                    self.i += 2;
                                    let lo = self.hex4()?;
                                    if !(0xDC00..=0xDFFF).contains(&lo) {
                                        return Err("bad low surrogate".to_string());
                                    }
                                    let cp = 0x10000
                                        + (((hi - 0xD800) as u32) << 10)
                                        + (lo - 0xDC00) as u32;
                                    char::from_u32(cp)
                                        .ok_or_else(|| "bad code point".to_string())?
                                } else {
                                    return Err("lone high surrogate".to_string());
                                }
                            } else if (0xDC00..=0xDFFF).contains(&hi) {
                                return Err("lone low surrogate".to_string());
                            } else {
                                char::from_u32(hi as u32)
                                    .ok_or_else(|| "bad code point".to_string())?
                            };
                            out.push(ch);
                        }
                        _ => return Err(format!("bad escape \\{}", e as char)),
                    }
                }
                0x00..=0x1F => return Err("unescaped control byte in string".to_string()),
                _ => {
                    // UTF-8 continuation: copy the full scalar.
                    let start = self.i - 1;
                    let len = utf8_len(c);
                    let end = start + len;
                    if end > self.s.len() {
                        return Err("truncated UTF-8".to_string());
                    }
                    let piece = std::str::from_utf8(&self.s[start..end])
                        .map_err(|_| "invalid UTF-8 in string".to_string())?;
                    out.push_str(piece);
                    self.i = end;
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, String> {
        if self.i + 4 > self.s.len() {
            return Err("truncated \\u escape".to_string());
        }
        let mut v: u16 = 0;
        for _ in 0..4 {
            let c = self.s[self.i];
            self.i += 1;
            let d = match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' => c - b'a' + 10,
                b'A'..=b'F' => c - b'A' + 10,
                _ => return Err("bad hex digit in \\u escape".to_string()),
            };
            v = (v << 4) | d as u16;
        }
        Ok(v)
    }

    /// Advance past one JSON value without materialising it. Strings are
    /// decoded only far enough to find their closing quote, so braces and
    /// brackets inside strings do not confuse the scan.
    fn skip_value(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(b'n') => self.lit(b"null", Json::Null).map(|_| ()),
            Some(b't') => self.lit(b"true", Json::Bool(true)).map(|_| ()),
            Some(b'f') => self.lit(b"false", Json::Bool(false)).map(|_| ()),
            Some(b'"') => self.string().map(|_| ()),
            Some(b'[') => {
                self.eat(b'[')?;
                self.ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.ws();
                    self.skip_value()?;
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => return Err(format!("expected , or ] at offset {}", self.i)),
                    }
                }
            }
            Some(b'{') => {
                self.eat(b'{')?;
                self.ws();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.ws();
                    self.string()?;
                    self.ws();
                    self.eat(b':')?;
                    self.ws();
                    self.skip_value()?;
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => return Err(format!("expected , or }} at offset {}", self.i)),
                    }
                }
            }
            Some(b'-' | b'0'..=b'9') => self.number().map(|_| ()),
            Some(c) => Err(format!(
                "unexpected byte {:?} at offset {}",
                c as char, self.i
            )),
            None => Err("unexpected end of input".to_string()),
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while matches!(
            self.peek(),
            Some(b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
        ) {
            self.i += 1;
        }
        let text =
            std::str::from_utf8(&self.s[start..self.i]).map_err(|_| "bad number".to_string())?;
        if self.exact && !text.contains(['.', 'e', 'E']) {
            if let Some(rest) = text.strip_prefix('-') {
                if let Ok(value) = rest.parse::<u64>() {
                    if let Ok(value) = i64::try_from(value) {
                        return Ok(Json::Int(-value));
                    }
                    if value == (i64::MAX as u64) + 1 {
                        return Ok(Json::Int(i64::MIN));
                    }
                }
            } else if let Ok(value) = text.parse::<u64>() {
                if let Ok(value) = i64::try_from(value) {
                    return Ok(Json::Int(value));
                }
                return Ok(Json::UInt(value));
            }
        }
        text.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| format!("bad number {text:?}"))
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_escapes_and_nesting() {
        let j = parse(br#"{"a":"x\\y\n\"z\"","b":[1,2],"c":{"d":true}}"#).unwrap();
        assert_eq!(j.get("a").unwrap().as_str().unwrap(), "x\\y\n\"z\"");
        assert_eq!(j.get("b").unwrap().as_array().unwrap().len(), 2);
        assert_eq!(j.get("c").unwrap().get("d"), Some(&Json::Bool(true)));
    }

    #[test]
    fn encode_round_trips_through_parse() {
        let src = br#"{"a":"x\\y\n\"z\"","b":[1,-2.5,true,null],"c":{"d":false}}"#;
        let value = parse(src).unwrap();
        let encoded = encode(&value);
        assert_eq!(parse(encoded.as_bytes()).unwrap(), value);
    }

    #[test]
    fn refuses_duplicate_keys_and_trailing_bytes() {
        assert!(parse(br#"{"a":1,"a":2}"#).is_err());
        assert!(parse(br#"{} x"#).is_err());
    }

    #[test]
    fn decodes_surrogate_pairs() {
        let j = parse(br#""\ud83d\ude00""#).unwrap();
        assert_eq!(j.as_str().unwrap(), "\u{1F600}");
    }

    #[test]
    fn top_level_members_preserve_the_source_bytes() {
        let src = br#"{
  "a b": {"x": [1, { "y": "}" }],
    "z": 2 },
  "q": "a\"b"
}"#;
        let members = top_level_members(src).unwrap();
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].0, "a b");
        assert_eq!(
            std::str::from_utf8(members[0].1).unwrap(),
            "{\"x\": [1, { \"y\": \"}\" }],\n    \"z\": 2 }"
        );
        assert_eq!(members[1].0, "q");
        assert_eq!(std::str::from_utf8(members[1].1).unwrap(), "\"a\\\"b\"");
    }

    #[test]
    fn top_level_members_refuse_duplicates_and_trailing_bytes() {
        assert!(top_level_members(br#"{"a":1,"a":2}"#).is_err());
        assert!(top_level_members(br#"{} x"#).is_err());
        assert!(top_level_members(br#"[]"#).is_err());
    }

    #[test]
    fn exact_numbers_and_typed_getters() {
        let value = parse_exact(
            br#"{"a":-9223372036854775808,"b":9223372036854775807,"c":18446744073709551615,"d":1.5,"e":true,"f":null}"#,
        )
        .unwrap();
        assert_eq!(value.get("a"), Some(&Json::Int(i64::MIN)));
        assert_eq!(value.get("b"), Some(&Json::Int(i64::MAX)));
        assert_eq!(value.get("c"), Some(&Json::UInt(u64::MAX)));
        assert_eq!(value.get("c").and_then(Json::as_i64), None);
        assert_eq!(value.get("c").and_then(Json::as_u64), Some(u64::MAX));
        assert_eq!(value.get("a").and_then(Json::as_i64), Some(i64::MIN));
        assert_eq!(value.get("a").and_then(Json::as_u64), None);
        assert_eq!(value.get("d").and_then(Json::as_i64), None);
        assert_eq!(value.get("d").and_then(Json::as_f64), Some(1.5));
        assert_eq!(value.get_bool("e"), Some(true));
        assert!(value.get("f").unwrap().is_null());
        assert_eq!(encode(&value), "{\"a\":-9223372036854775808,\"b\":9223372036854775807,\"c\":18446744073709551615,\"d\":1.5,\"e\":true,\"f\":null}");
        assert_eq!(parse_exact(encode(&value).as_bytes()).unwrap(), value);
    }

    #[test]
    fn parse_remains_f64_for_existing_users() {
        assert_eq!(parse(b"42").unwrap(), Json::Num(42.0));
        assert_eq!(parse_exact(b"42").unwrap(), Json::Int(42));
    }

    #[test]
    fn canonical_and_pretty_encoding_are_sorted_and_round_trip() {
        let value = Json::object([
            ("z", Json::Int(-2)),
            (
                "a",
                Json::array([Json::Int(1), Json::Null, Json::Bool(false)]),
            ),
            ("m", Json::object([("b", Json::Str("line\n\"q\"".into()))])),
        ]);
        let compact = encode_canonical(&value);
        assert_eq!(
            compact,
            "{\"a\":[1,null,false],\"m\":{\"b\":\"line\\n\\\"q\\\"\"},\"z\":-2}"
        );
        let pretty = encode_pretty(&value, 2);
        assert!(pretty.contains("\n  \"a\": [\n    1,\n    null,\n    false\n  ],\n"));
        assert!(pretty.contains("\"m\": {\n    \"b\": \"line\\n\\\"q\\\"\"\n  }"));
        assert_eq!(parse_exact(pretty.as_bytes()).unwrap(), value);
        assert_eq!(quote_string("a\tb"), "\"a\\tb\"");
        assert_eq!(escape_string_body("a\tb"), "a\\tb");
    }

    #[test]
    fn object_builder_overwrites_duplicates_deterministically() {
        let value = Json::object([("k", Json::Int(1)), ("k", Json::Int(2))]);
        assert_eq!(value.get_i64("k"), Some(2));
        assert_eq!(encode(&value), "{\"k\":2}");
    }
}
