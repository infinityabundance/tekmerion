//! Insertion-ordered JSON reader/writer for Python-compatible record rewrites
//! (`T11.131.7a`). **Not on the verdict path.**
//!
//! Unlike [`crate::tools::json`], object member order is preserved so a record
//! read and rewritten by a ported tool matches Python's `json.loads` /
//! `json.dump(..., indent=2, ensure_ascii=False)` byte-for-byte.

use crate::tools::gov_util;
use crate::tools::measurement_util::py_float_repr;

#[derive(Debug, Clone, PartialEq)]
pub enum OJson {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(String),
    Arr(Vec<OJson>),
    Obj(Vec<(String, OJson)>),
}

impl OJson {
    pub fn object<I, K>(members: I) -> OJson
    where
        I: IntoIterator<Item = (K, OJson)>,
        K: Into<String>,
    {
        let mut out: Vec<(String, OJson)> = Vec::new();
        for (key, value) in members {
            let key = key.into();
            if let Some(existing) = out.iter_mut().find(|(k, _)| *k == key) {
                existing.1 = value;
            } else {
                out.push((key, value));
            }
        }
        OJson::Obj(out)
    }

    pub fn get(&self, key: &str) -> Option<&OJson> {
        match self {
            OJson::Obj(members) => members
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut OJson> {
        match self {
            OJson::Obj(members) => members
                .iter_mut()
                .find(|(k, _)| k == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn insert(&mut self, key: &str, value: OJson) {
        if let OJson::Obj(members) = self {
            if let Some(existing) = members.iter_mut().find(|(k, _)| k == key) {
                existing.1 = value;
            } else {
                members.push((key.to_string(), value));
            }
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            OJson::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            OJson::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            OJson::Int(value) => Some(*value),
            OJson::UInt(value) => i64::try_from(*value).ok(),
            OJson::Float(value) if value.is_finite() && value.fract() == 0.0 => {
                if *value >= i64::MIN as f64 && *value < 9223372036854775808.0 {
                    Some(*value as i64)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[OJson]> {
        match self {
            OJson::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<OJson>> {
        match self {
            OJson::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&[(String, OJson)]> {
        match self {
            OJson::Obj(members) => Some(members),
            _ => None,
        }
    }

    pub fn as_obj_mut(&mut self) -> Option<&mut Vec<(String, OJson)>> {
        match self {
            OJson::Obj(members) => Some(members),
            _ => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            OJson::Null => "null",
            OJson::Bool(_) => "bool",
            OJson::Int(_) | OJson::UInt(_) | OJson::Float(_) => "number",
            OJson::Str(_) => "str",
            OJson::Arr(_) => "list",
            OJson::Obj(_) => "dict",
        }
    }

    /// Python `json.dumps(self, indent=indent, ensure_ascii=ensure_ascii)`
    /// (no trailing newline).
    pub fn encode_pretty(&self, indent: usize, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, 0, indent, ensure_ascii);
        out
    }

    fn encode_into(&self, out: &mut String, depth: usize, indent: usize, ensure_ascii: bool) {
        match self {
            OJson::Null => out.push_str("null"),
            OJson::Bool(true) => out.push_str("true"),
            OJson::Bool(false) => out.push_str("false"),
            OJson::Int(value) => out.push_str(&value.to_string()),
            OJson::UInt(value) => out.push_str(&value.to_string()),
            OJson::Float(value) => out.push_str(&py_float_repr(*value)),
            OJson::Str(text) => out.push_str(&gov_util::py_json_quote(text, ensure_ascii)),
            OJson::Arr(items) if items.is_empty() => out.push_str("[]"),
            OJson::Arr(items) => {
                out.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    for _ in 0..(depth + 1) * indent {
                        out.push(' ');
                    }
                    item.encode_into(out, depth + 1, indent, ensure_ascii);
                    if index + 1 < items.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                for _ in 0..depth * indent {
                    out.push(' ');
                }
                out.push(']');
            }
            OJson::Obj(members) if members.is_empty() => out.push_str("{}"),
            OJson::Obj(members) => {
                out.push_str("{\n");
                for (index, (key, item)) in members.iter().enumerate() {
                    for _ in 0..(depth + 1) * indent {
                        out.push(' ');
                    }
                    out.push_str(&gov_util::py_json_quote(key, ensure_ascii));
                    out.push_str(": ");
                    item.encode_into(out, depth + 1, indent, ensure_ascii);
                    if index + 1 < members.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                for _ in 0..depth * indent {
                    out.push(' ');
                }
                out.push('}');
            }
        }
    }
}

pub fn parse(bytes: &[u8]) -> Result<OJson, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "input is not UTF-8".to_string())?;
    let mut parser = Parser {
        s: text.as_bytes(),
        i: 0,
    };
    parser.ws();
    let value = parser.value()?;
    parser.ws();
    if parser.i != parser.s.len() {
        return Err(format!("trailing bytes at offset {}", parser.i));
    }
    Ok(value)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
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

    fn value(&mut self) -> Result<OJson, String> {
        match self.peek() {
            Some(b'n') => self.literal(b"null", OJson::Null),
            Some(b't') => self.literal(b"true", OJson::Bool(true)),
            Some(b'f') => self.literal(b"false", OJson::Bool(false)),
            Some(b'"') => Ok(OJson::Str(self.string()?)),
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

    fn literal(&mut self, text: &[u8], out: OJson) -> Result<OJson, String> {
        if self.s[self.i..].starts_with(text) {
            self.i += text.len();
            Ok(out)
        } else {
            Err(format!("bad literal at offset {}", self.i))
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let mut out = String::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err("unterminated string".to_string());
            };
            self.i += 1;
            match byte {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(esc) = self.peek() else {
                        return Err("unterminated escape".to_string());
                    };
                    self.i += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.peek() == Some(b'\\') {
                                    self.i += 1;
                                    if self.peek() == Some(b'u') {
                                        self.i += 1;
                                        let low = self.hex4()?;
                                        if (0xDC00..=0xDFFF).contains(&low) {
                                            let combined = 0x10000
                                                + (((code - 0xD800) as u32) << 10)
                                                + (low - 0xDC00) as u32;
                                            if let Some(ch) = char::from_u32(combined) {
                                                out.push(ch);
                                            }
                                        }
                                    }
                                }
                            } else if let Some(ch) = char::from_u32(code as u32) {
                                out.push(ch);
                            }
                        }
                        other => return Err(format!("bad escape \\{}", other as char)),
                    }
                }
                byte if byte < 0x20 => return Err("control byte in string".to_string()),
                _ => {
                    // Decode one UTF-8 character starting at self.i - 1.
                    let start = self.i - 1;
                    let ch = std::str::from_utf8(&self.s[start..])
                        .ok()
                        .and_then(|s| s.chars().next())
                        .ok_or_else(|| "invalid UTF-8 in string".to_string())?;
                    self.i = start + ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u16, String> {
        if self.i + 4 > self.s.len() {
            return Err("short unicode escape".to_string());
        }
        let text = std::str::from_utf8(&self.s[self.i..self.i + 4])
            .map_err(|_| "bad unicode escape".to_string())?;
        let value = u16::from_str_radix(text, 16).map_err(|_| "bad unicode escape".to_string())?;
        self.i += 4;
        Ok(value)
    }

    fn number(&mut self) -> Result<OJson, String> {
        let start = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.i += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.i += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.i += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.i += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.i += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.i += 1;
            }
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
        if text.is_empty() || text == "-" {
            return Err(format!("bad number at offset {start}"));
        }
        if !is_float {
            if let Ok(value) = text.parse::<i64>() {
                return Ok(OJson::Int(value));
            }
            if !text.starts_with('-') {
                if let Ok(value) = text.parse::<u64>() {
                    return Ok(OJson::UInt(value));
                }
            }
        }
        let value = text
            .parse::<f64>()
            .map_err(|_| format!("bad number at offset {start}"))?;
        Ok(OJson::Float(value))
    }

    fn array(&mut self) -> Result<OJson, String> {
        self.eat(b'[')?;
        self.ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(OJson::Arr(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b']') => {
                    self.i += 1;
                    return Ok(OJson::Arr(items));
                }
                _ => return Err(format!("expected , or ] at offset {}", self.i)),
            }
        }
    }

    fn object(&mut self) -> Result<OJson, String> {
        self.eat(b'{')?;
        self.ws();
        let mut members: Vec<(String, OJson)> = Vec::new();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(OJson::Obj(members));
        }
        loop {
            self.ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at offset {}", self.i));
            }
            let key = self.string()?;
            self.ws();
            self.eat(b':')?;
            self.ws();
            let value = self.value()?;
            if let Some(existing) = members.iter_mut().find(|(k, _)| *k == key) {
                existing.1 = value;
            } else {
                members.push((key, value));
            }
            self.ws();
            match self.peek() {
                Some(b',') => {
                    self.i += 1;
                }
                Some(b'}') => {
                    self.i += 1;
                    return Ok(OJson::Obj(members));
                }
                _ => return Err(format!("expected , or }} at offset {}", self.i)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_member_order_and_matches_python_pretty_shape() {
        let value = parse(
            b"{\"task\":\"t\",\"hand_choices\":{\"count\":1,\"items\":[{\"state\":\"derived\"}]}}",
        )
        .unwrap();
        let encoded = value.encode_pretty(2, false);
        assert_eq!(
            encoded,
            "{\n  \"task\": \"t\",\n  \"hand_choices\": {\n    \"count\": 1,\n    \"items\": [\n      {\n        \"state\": \"derived\"\n      }\n    ]\n  }\n}"
        );
    }
}
