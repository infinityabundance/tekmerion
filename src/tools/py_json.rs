//! Python-compatible JSON value/parser/encoder and input-path guard shared by
//! the T11.131.7c tooling ports. **Not on the verdict path.**
//!
//! Values preserve object member insertion order and arbitrary-size integers
//! (as canonical decimal strings), which the Python prototypes obtain from
//! `json.loads`. Encoders reproduce `json.dumps` formatting variants used by
//! the prototypes (`sort_keys`, `indent`, `separators`, `ensure_ascii`).

use std::cmp::Ordering;
use std::path::{Component, Path};

use crate::tools::big_math::{self, BigInt};
use crate::tools::gov_util;
use crate::tools::measurement_util::{py_float_repr, PValue};

#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    /// Arbitrary-precision integer outside i64/u64, canonical decimal string.
    BigInt(String),
    Float(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
    /// Object with integer keys, emitted with Python `sort_keys` numeric key
    /// ordering while JSON-rendering the keys as strings.
    IntKeyObj(Vec<(i64, J)>),
}

impl J {
    pub fn str(text: impl Into<String>) -> J {
        J::Str(text.into())
    }

    pub fn int(value: i64) -> J {
        J::Int(value)
    }

    pub fn uint(value: u64) -> J {
        if value <= i64::MAX as u64 {
            J::Int(value as i64)
        } else {
            J::UInt(value)
        }
    }

    pub fn big(value: &BigInt) -> J {
        if let Some(v) = value.to_i64() {
            J::Int(v)
        } else if let Some(v) = value.to_u64() {
            J::UInt(v)
        } else {
            J::BigInt(value.to_string())
        }
    }

    pub fn bool(value: bool) -> J {
        J::Bool(value)
    }

    pub fn arr(items: Vec<J>) -> J {
        J::Arr(items)
    }

    pub fn obj<I, K>(members: I) -> J
    where
        I: IntoIterator<Item = (K, J)>,
        K: Into<String>,
    {
        let mut out: Vec<(String, J)> = Vec::new();
        for (key, value) in members {
            let key = key.into();
            if let Some(existing) = out.iter_mut().find(|(k, _)| *k == key) {
                existing.1 = value;
            } else {
                out.push((key, value));
            }
        }
        J::Obj(out)
    }

    pub fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Obj(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            J::IntKeyObj(members) => key
                .parse::<i64>()
                .ok()
                .and_then(|num| members.iter().find(|(k, _)| *k == num).map(|(_, v)| v)),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut J> {
        match self {
            J::Obj(members) => members.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            J::IntKeyObj(members) => key
                .parse::<i64>()
                .ok()
                .and_then(|num| members.iter_mut().find(|(k, _)| *k == num).map(|(_, v)| v)),
            _ => None,
        }
    }

    pub fn insert(&mut self, key: &str, value: J) {
        if let J::Obj(members) = self {
            if let Some(existing) = members.iter_mut().find(|(k, _)| k == key) {
                existing.1 = value;
            } else {
                members.push((key.to_string(), value));
            }
        } else if let J::IntKeyObj(members) = self {
            if let Ok(num) = key.parse::<i64>() {
                if let Some(existing) = members.iter_mut().find(|(k, _)| *k == num) {
                    existing.1 = value;
                } else {
                    members.push((num, value));
                    members.sort_by_key(|(k, _)| *k);
                }
            }
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            J::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            J::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            J::Int(value) => Some(*value),
            J::UInt(value) => i64::try_from(*value).ok(),
            J::BigInt(_) => None,
            J::Float(value) if value.is_finite() && value.fract() == 0.0 => {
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
            J::UInt(value) => Some(*value),
            J::Int(value) => u64::try_from(*value).ok(),
            J::BigInt(_) => None,
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            J::Int(value) => Some(*value as f64),
            J::UInt(value) => Some(*value as f64),
            J::Float(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[J]> {
        match self {
            J::Arr(items) => Some(items),
            _ => None,
        }
    }

    /// Read an integer-keyed object as (key, value) pairs.
    pub fn as_int_key_obj(&self) -> Option<&[(i64, J)]> {
        match self {
            J::IntKeyObj(members) => Some(members),
            _ => None,
        }
    }

    pub fn as_arr_mut(&mut self) -> Option<&mut Vec<J>> {
        match self {
            J::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&[(String, J)]> {
        match self {
            J::Obj(members) => Some(members),
            _ => None,
        }
    }

    pub fn as_obj_mut(&mut self) -> Option<&mut Vec<(String, J)>> {
        match self {
            J::Obj(members) => Some(members),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, J::Null)
    }

    /// Exact integer view, including arbitrary-size integers.
    pub fn as_bigint(&self) -> Option<BigInt> {
        match self {
            J::Int(value) => Some(BigInt::from_i64(*value)),
            J::UInt(value) => Some(BigInt::from_decimal(&value.to_string())?),
            J::BigInt(text) => big_math::parse_decimal(text),
            _ => None,
        }
    }

    /// Python `type(value).__name__` names used in refusal details.
    pub fn type_name(&self) -> &'static str {
        match self {
            J::Null => "NoneType",
            J::Bool(_) => "bool",
            J::Int(_) | J::UInt(_) | J::BigInt(_) => "int",
            J::Float(_) => "float",
            J::Str(_) => "str",
            J::Arr(_) => "list",
            J::Obj(_) | J::IntKeyObj(_) => "dict",
        }
    }

    /// Python `repr` for the scalar/list/dict shapes used in refusal details.
    pub fn py_repr(&self) -> String {
        match self {
            J::Null => "None".to_string(),
            J::Bool(true) => "True".to_string(),
            J::Bool(false) => "False".to_string(),
            J::Int(value) => value.to_string(),
            J::UInt(value) => value.to_string(),
            J::BigInt(text) => text.clone(),
            J::Float(value) => py_float_repr(*value),
            J::Str(text) => gov_util::py_repr(text),
            J::Arr(items) => format!(
                "[{}]",
                items.iter().map(J::py_repr).collect::<Vec<_>>().join(", ")
            ),
            J::Obj(members) => format!(
                "{{{}}}",
                members
                    .iter()
                    .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), v.py_repr()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            J::IntKeyObj(members) => format!(
                "{{{}}}",
                members
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v.py_repr()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// Python `str(value)`.
    pub fn py_str(&self) -> String {
        match self {
            J::Str(text) => text.clone(),
            other => other.py_repr(),
        }
    }

    fn encode_into(
        &self,
        out: &mut String,
        indent: Option<usize>,
        depth: usize,
        sort_keys: bool,
        ensure_ascii: bool,
        compact: bool,
    ) {
        match self {
            J::Null => out.push_str("null"),
            J::Bool(true) => out.push_str("true"),
            J::Bool(false) => out.push_str("false"),
            J::Int(value) => out.push_str(&value.to_string()),
            J::UInt(value) => out.push_str(&value.to_string()),
            J::BigInt(text) => out.push_str(text),
            J::Float(value) => out.push_str(&py_float_repr(*value)),
            J::Str(text) => out.push_str(&gov_util::py_json_quote(text, ensure_ascii)),
            J::Arr(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push('[');
                if let Some(width) = indent {
                    out.push('\n');
                    for (index, item) in items.iter().enumerate() {
                        for _ in 0..(depth + 1) * width {
                            out.push(' ');
                        }
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii, compact);
                        if index + 1 < items.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    for _ in 0..depth * width {
                        out.push(' ');
                    }
                    out.push(']');
                } else {
                    for (index, item) in items.iter().enumerate() {
                        if index > 0 {
                            out.push_str(if compact { "," } else { ", " });
                        }
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii, compact);
                    }
                    out.push(']');
                }
            }
            J::Obj(members) => {
                if members.is_empty() {
                    out.push_str("{}");
                    return;
                }
                let mut sorted: Vec<&(String, J)> = members.iter().collect();
                if sort_keys {
                    sorted.sort_by(|a, b| a.0.cmp(&b.0));
                }
                out.push('{');
                if let Some(width) = indent {
                    out.push('\n');
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        for _ in 0..(depth + 1) * width {
                            out.push(' ');
                        }
                        out.push_str(&gov_util::py_json_quote(key, ensure_ascii));
                        out.push_str(": ");
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii, compact);
                        if index + 1 < sorted.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    for _ in 0..depth * width {
                        out.push(' ');
                    }
                    out.push('}');
                } else {
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        if index > 0 {
                            out.push_str(if compact { "," } else { ", " });
                        }
                        out.push_str(&gov_util::py_json_quote(key, ensure_ascii));
                        out.push_str(if compact { ":" } else { ": " });
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii, compact);
                    }
                    out.push('}');
                }
            }
            J::IntKeyObj(members) => {
                if members.is_empty() {
                    out.push_str("{}");
                    return;
                }
                let mut sorted: Vec<&(i64, J)> = members.iter().collect();
                if sort_keys {
                    sorted.sort_by_key(|(k, _)| *k);
                }
                out.push('{');
                if let Some(width) = indent {
                    out.push('\n');
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        for _ in 0..(depth + 1) * width {
                            out.push(' ');
                        }
                        out.push('"');
                        out.push_str(&key.to_string());
                        out.push_str("\": ");
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii, compact);
                        if index + 1 < sorted.len() {
                            out.push(',');
                        }
                        out.push('\n');
                    }
                    for _ in 0..depth * width {
                        out.push(' ');
                    }
                    out.push('}');
                } else {
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        if index > 0 {
                            out.push_str(if compact { "," } else { ", " });
                        }
                        out.push('"');
                        out.push_str(&key.to_string());
                        out.push_str(if compact { "\":" } else { "\": " });
                        item.encode_into(out, indent, depth + 1, sort_keys, ensure_ascii, compact);
                    }
                    out.push('}');
                }
            }
        }
    }

    pub fn dumps_canonical(&self, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, None, 0, true, ensure_ascii, true);
        out
    }

    pub fn dumps_default(&self, sort_keys: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, None, 0, sort_keys, true, false);
        out
    }

    pub fn dumps_pretty(&self, indent: usize, sort_keys: bool, ensure_ascii: bool) -> String {
        let mut out = String::new();
        self.encode_into(&mut out, Some(indent), 0, sort_keys, ensure_ascii, false);
        out
    }

    /// Convert to the shared `PValue`; arbitrary-size integers are refused.
    pub fn to_pvalue(&self) -> Result<PValue, String> {
        Ok(match self {
            J::Null => PValue::Null,
            J::Bool(value) => PValue::Bool(*value),
            J::Int(value) => PValue::Int(*value),
            J::UInt(value) => PValue::uint(*value),
            J::BigInt(text) => {
                return Err(format!("integer {text} does not fit PValue"));
            }
            J::Float(value) => PValue::Float(*value),
            J::Str(text) => PValue::Str(text.clone()),
            J::Arr(items) => PValue::Arr(
                items
                    .iter()
                    .map(J::to_pvalue)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            J::Obj(members) => PValue::Obj(
                members
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), v.to_pvalue()?)))
                    .collect::<Result<Vec<_>, String>>()?,
            ),
            J::IntKeyObj(members) => PValue::Obj(
                members
                    .iter()
                    .map(|(k, v)| Ok((k.to_string(), v.to_pvalue()?)))
                    .collect::<Result<Vec<_>, String>>()?,
            ),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    DuplicateKey(String),
    UnsupportedFloat(String),
    InvalidConstant(String),
    Malformed(String),
}

impl JsonError {
    pub fn kind_code(&self) -> &'static str {
        match self {
            JsonError::DuplicateKey(_) => "DuplicateJsonKey",
            JsonError::UnsupportedFloat(_) => "UnsupportedJsonFloat",
            JsonError::InvalidConstant(_) => "InvalidJsonConstant",
            JsonError::Malformed(_) => "MalformedJson",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ParseOptions {
    pub reject_duplicates: bool,
    pub reject_floats: bool,
    pub reject_constants: bool,
}

impl ParseOptions {
    pub fn strict_wire() -> ParseOptions {
        ParseOptions {
            reject_duplicates: true,
            reject_floats: true,
            reject_constants: true,
        }
    }

    pub fn strict_duplicates_only() -> ParseOptions {
        ParseOptions {
            reject_duplicates: true,
            reject_floats: false,
            reject_constants: false,
        }
    }

    pub fn relaxed() -> ParseOptions {
        ParseOptions {
            reject_duplicates: false,
            reject_floats: false,
            reject_constants: false,
        }
    }
}

pub fn parse(text: &str, options: ParseOptions) -> Result<J, JsonError> {
    let mut parser = Parser {
        chars: text.chars().collect(),
        pos: 0,
        options,
    };
    parser.ws();
    let value = parser.value()?;
    parser.ws();
    if parser.pos != parser.chars.len() {
        return Err(parser.error_at("Extra data", parser.pos));
    }
    Ok(value)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    options: ParseOptions,
}

impl Parser {
    fn ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn line_col(&self, pos: usize) -> (usize, usize) {
        let mut line = 1usize;
        let mut column = 1usize;
        for ch in self.chars.iter().take(pos.min(self.chars.len())) {
            if *ch == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        (line, column)
    }

    fn error_at(&self, message: &str, pos: usize) -> JsonError {
        let (line, column) = self.line_col(pos);
        JsonError::Malformed(format!(
            "{message}: line {line} column {column} (char {pos})"
        ))
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn value(&mut self) -> Result<J, JsonError> {
        self.ws();
        match self.peek() {
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Ok(J::Str(self.string()?)),
            Some('t') => {
                let start = self.pos;
                self.expect_word("true", start)?;
                Ok(J::Bool(true))
            }
            Some('f') => {
                let start = self.pos;
                self.expect_word("false", start)?;
                Ok(J::Bool(false))
            }
            Some('n') => {
                let start = self.pos;
                self.expect_word("null", start)?;
                Ok(J::Null)
            }
            Some('N') => self.constant("NaN", f64::NAN),
            Some('I') => self.constant("Infinity", f64::INFINITY),
            Some('-')
                if self.chars.get(self.pos + 1) == Some(&'I')
                    && self.chars.get(self.pos + 2) == Some(&'n') =>
            {
                let start = self.pos;
                self.pos += 1;
                self.constant_at("Infinity", f64::NEG_INFINITY, start)
            }
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(_) => Err(self.error_at("Expecting value", self.pos)),
            None => Err(self.error_at("Expecting value", self.pos)),
        }
    }

    fn constant(&mut self, token: &str, value: f64) -> Result<J, JsonError> {
        let start = self.pos;
        self.constant_at(token, value, start)
    }

    fn constant_at(&mut self, token: &str, value: f64, start: usize) -> Result<J, JsonError> {
        if self.options.reject_constants {
            return Err(JsonError::InvalidConstant(token.to_string()));
        }
        self.expect_word(token, start)?;
        Ok(J::Float(value))
    }

    fn expect_word(&mut self, word: &str, start: usize) -> Result<(), JsonError> {
        for expected in word.chars() {
            if self.peek() != Some(expected) {
                return Err(self.error_at("Expecting value", start));
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn object(&mut self) -> Result<J, JsonError> {
        self.pos += 1;
        let mut members: Vec<(String, J)> = Vec::new();
        self.ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(J::Obj(members));
        }
        loop {
            self.ws();
            if self.peek() != Some('"') {
                return Err(self.error_at(
                    "Expecting property name enclosed in double quotes",
                    self.pos,
                ));
            }
            let key = self.string()?;
            if let Some(existing) = members.iter_mut().find(|(k, _)| *k == key) {
                if self.options.reject_duplicates {
                    return Err(JsonError::DuplicateKey(key));
                }
                self.ws();
                if self.peek() != Some(':') {
                    return Err(self.error_at("Expecting ':' delimiter", self.pos));
                }
                self.pos += 1;
                existing.1 = self.value()?;
            } else {
                self.ws();
                if self.peek() != Some(':') {
                    return Err(self.error_at("Expecting ':' delimiter", self.pos));
                }
                self.pos += 1;
                let value = self.value()?;
                members.push((key, value));
            }
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                    self.ws();
                    if self.peek() == Some('}') {
                        return Err(
                            self.error_at("Illegal trailing comma before end of object", self.pos)
                        );
                    }
                }
                Some('}') => {
                    self.pos += 1;
                    return Ok(J::Obj(members));
                }
                _ => {
                    return Err(self.error_at("Expecting ',' delimiter", self.pos));
                }
            }
        }
    }

    fn array(&mut self) -> Result<J, JsonError> {
        self.pos += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(J::Arr(items));
        }
        loop {
            let value = self.value()?;
            items.push(value);
            self.ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                    self.ws();
                    if self.peek() == Some(']') {
                        return Err(
                            self.error_at("Illegal trailing comma before end of array", self.pos)
                        );
                    }
                }
                Some(']') => {
                    self.pos += 1;
                    return Ok(J::Arr(items));
                }
                _ => {
                    return Err(self.error_at("Expecting ',' delimiter", self.pos));
                }
            }
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        let start = self.pos;
        self.pos += 1;
        let mut out = String::new();
        while let Some(ch) = self.peek() {
            self.pos += 1;
            match ch {
                '"' => return Ok(out),
                '\\' => {
                    let escape_pos = self.pos - 1;
                    let escape = match self.peek() {
                        Some(value) => value,
                        None => return Err(self.error_at("Unterminated string starting at", start)),
                    };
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
                                    return Err(self.error_at("Unpaired surrogate", self.pos));
                                }
                                self.pos += 1;
                                if self.peek() != Some('u') {
                                    return Err(self.error_at("Unpaired surrogate", self.pos));
                                }
                                self.pos += 1;
                                let low = self.hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.error_at("Unpaired surrogate", self.pos));
                                }
                                let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                out.push(char::from_u32(combined).ok_or_else(|| {
                                    self.error_at("Invalid unicode escape", escape_pos)
                                })?);
                            } else {
                                out.push(char::from_u32(code).ok_or_else(|| {
                                    self.error_at("Invalid unicode escape", escape_pos)
                                })?);
                            }
                        }
                        _ => {
                            return Err(self.error_at("Invalid \\escape", escape_pos));
                        }
                    }
                }
                c if (c as u32) < 0x20 => {
                    return Err(self.error_at("Invalid control character at", self.pos - 1));
                }
                c => out.push(c),
            }
        }
        Err(self.error_at("Unterminated string starting at", start))
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let ch = match self.peek() {
                Some(value) => value,
                None => return Err(self.error_at("Invalid \\uXXXX escape", self.pos)),
            };
            self.pos += 1;
            let digit = match ch.to_digit(16) {
                Some(value) => value,
                None => return Err(self.error_at("Invalid \\uXXXX escape", self.pos)),
            };
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<J, JsonError> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let int_start = self.pos;
        while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
            self.pos += 1;
        }
        if self.pos == int_start {
            return Err(self.error_at("Expecting value", start));
        }
        let mut is_float = false;
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(self.error_at("Expecting value", start));
            }
        }
        if matches!(self.peek(), Some('e') | Some('E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some('+') | Some('-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.peek().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(self.error_at("Expecting value", start));
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if is_float {
            if self.options.reject_floats {
                return Err(JsonError::UnsupportedFloat(text));
            }
            let value: f64 = text
                .parse()
                .map_err(|_| self.error_at("Expecting value", start))?;
            return Ok(J::Float(value));
        }
        if let Ok(value) = text.parse::<i64>() {
            return Ok(J::Int(value));
        }
        if !text.starts_with('-') {
            if let Ok(value) = text.parse::<u64>() {
                return Ok(J::UInt(value));
            }
        }
        let big = big_math::parse_decimal(&text)
            .ok_or_else(|| self.error_at("Expecting value", start))?;
        Ok(J::BigInt(big.to_string()))
    }
}

/// Compare two Python dicts/values for equality used by tests/helpers.
pub fn cmp_values(a: &J, b: &J) -> Ordering {
    a.dumps_canonical(true).cmp(&b.dumps_canonical(true))
}

/// Input-path guard shared by the arithmetic/proof tools.
///
/// Returns the refusal detail reason (`ml_file`, `human_proof_path`,
/// `proofs_directory`) when the path must not be opened.
pub fn guard_path_reason(path: &Path) -> Option<&'static str> {
    let text = path.to_string_lossy().replace('\\', "/");
    if path.extension().and_then(|e| e.to_str()) == Some("ml") {
        return Some("ml_file");
    }
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| {
        let mut normalized = String::new();
        let mut components: Vec<Component<'_>> = Vec::new();
        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    if components
                        .last()
                        .map(|c| !matches!(c, Component::RootDir | Component::ParentDir))
                        .unwrap_or(false)
                    {
                        components.pop();
                    } else {
                        components.push(component);
                    }
                }
                other => components.push(other),
            }
        }
        for component in components {
            match component {
                Component::RootDir => normalized.push('/'),
                Component::Prefix(prefix) => {
                    normalized.push_str(&prefix.as_os_str().to_string_lossy())
                }
                Component::CurDir => {}
                Component::ParentDir => {
                    if !normalized.ends_with('/') {
                        normalized.push('/');
                    }
                    normalized.push_str("..");
                }
                Component::Normal(part) => {
                    if !normalized.ends_with('/') && !normalized.is_empty() {
                        normalized.push('/');
                    }
                    normalized.push_str(&part.to_string_lossy());
                }
            }
        }
        std::path::PathBuf::from(normalized)
    });
    let parts: Vec<String> = resolved
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let has = |needle: &str| parts.iter().any(|p| p == needle);
    if has(".bench")
        && (has("ml_files") || has("toplevel-thms") || (has("s2n-bignum") && has("proofs")))
    {
        return Some("human_proof_path");
    }
    if text.contains("/proofs/") || text.ends_with("/proofs") {
        return Some("proofs_directory");
    }
    None
}

/// Lexical path normalisation (Python `os.path.normpath` for absolute POSIX
/// paths).
pub fn normpath(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if let Some(last) = stack.last() {
                    if *last != ".." {
                        stack.pop();
                        continue;
                    }
                }
                if !absolute {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }
    let mut out = if absolute {
        "/".to_string()
    } else {
        String::new()
    };
    out.push_str(&stack.join("/"));
    if out.is_empty() {
        ".".to_string()
    } else {
        out
    }
}

/// Serialise a JSON document to a file with Python trailing newline formatting.
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
