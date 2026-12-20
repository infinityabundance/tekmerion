//! Native port of `tools/go_addmulvvw_dims_check.py` (T11.131.7a).
//!
//! Dimensional check for the Go `addMulVVW1024` HOL statement: limb positions
//! carry limb counts, `nonoverlapping` positions carry byte counts, and every
//! bytes/limbs swap is refused. Reads only the two committed specification
//! texts. **Not on the verdict path.**

use std::fs;
use std::path::PathBuf;

use crate::tools::gov_util;

const LIMB_WIDTH_BYTES: i64 = 8;
const BITS_PER_LIMB: i64 = 64;
const BITS_PER_BYTE: i64 = 8;
const ROUTINE_LIMBS: i64 = 16;
const ROUTINE_BYTES: i64 = ROUTINE_LIMBS * LIMB_WIDTH_BYTES;
const CODE_BYTES: i64 = 902;
const FRAME_BYTES: i64 = 40;

type DimResult<T> = Result<T, String>;

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && (bytes[i] as char).is_whitespace() {
        i += 1;
    }
    i
}

fn parse_ident(bytes: &[u8], i: usize) -> Option<(String, usize)> {
    if i >= bytes.len() {
        return None;
    }
    let first = bytes[i];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    let mut j = i + 1;
    while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
        j += 1;
    }
    Some((String::from_utf8_lossy(&bytes[i..j]).into_owned(), j))
}

/// Find `bignum_from_memory` calls: `token\s*\(\s*(name)\s*,\s*([^()]*)\)`.
fn find_bignum_calls(text: &str, token: &str, component: bool) -> Vec<(String, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + token.len() <= bytes.len() {
        if &text[i..i + token.len()] != token {
            i += 1;
            continue;
        }
        if component {
            if i > 0 && bytes[i - 1] == b'_' {
                i += 1;
                continue;
            }
            if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
                i += 1;
                continue;
            }
        }
        let mut j = skip_ws(bytes, i + token.len());
        if j >= bytes.len() || bytes[j] != b'(' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        let Some((name, after_name)) = parse_ident(bytes, j) else {
            i += 1;
            continue;
        };
        j = skip_ws(bytes, after_name);
        if j >= bytes.len() || bytes[j] != b',' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        let expr_start = j;
        while j < bytes.len() && bytes[j] != b'(' && bytes[j] != b')' {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b')' {
            i += 1;
            continue;
        }
        let expr = text[expr_start..j].to_string();
        out.push((name, expr));
        i = j + 1;
    }
    out
}

fn find_nonoverlapping(text: &str) -> Vec<(String, String, String, String)> {
    let bytes = text.as_bytes();
    let token = "nonoverlapping";
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + token.len() <= bytes.len() {
        if &text[i..i + token.len()] != token {
            i += 1;
            continue;
        }
        let mut j = skip_ws(bytes, i + token.len());
        if j >= bytes.len() || bytes[j] != b'(' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        let a_start = j;
        while j < bytes.len() && bytes[j] != b',' && bytes[j] != b'(' && bytes[j] != b')' {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b',' || j == a_start {
            i += 1;
            continue;
        }
        let a_name = text[a_start..j].trim_end().to_string();
        j = skip_ws(bytes, j + 1);
        let a_len_start = j;
        while j < bytes.len() && bytes[j] != b'(' && bytes[j] != b')' {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b')' {
            i += 1;
            continue;
        }
        let a_len = text[a_len_start..j].to_string();
        j = skip_ws(bytes, j + 1);
        if j >= bytes.len() || bytes[j] != b'(' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        let b_start = j;
        while j < bytes.len() && bytes[j] != b',' && bytes[j] != b'(' && bytes[j] != b')' {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b',' || j == b_start {
            i += 1;
            continue;
        }
        let b_name = text[b_start..j].trim_end().to_string();
        j = skip_ws(bytes, j + 1);
        let b_len_start = j;
        while j < bytes.len() && bytes[j] != b'(' && bytes[j] != b')' {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b')' {
            i += 1;
            continue;
        }
        let b_len = text[b_len_start..j].to_string();
        out.push((a_name, a_len, b_name, b_len));
        i = j + 1;
    }
    out
}

fn find_limb_bounds(text: &str) -> Vec<i64> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'i' {
            i += 1;
            continue;
        }
        if i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_') {
            i += 1;
            continue;
        }
        let mut j = skip_ws(bytes, i + 1);
        if j >= bytes.len() || bytes[j] != b'<' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        let start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == start {
            i += 1;
            continue;
        }
        let digits = text[start..j].to_string();
        j = skip_ws(bytes, j);
        if !text[j..].starts_with("==>") {
            i += 1;
            continue;
        }
        if let Ok(value) = digits.parse::<i64>() {
            out.push(value);
        }
        i = j + 3;
    }
    out
}

fn find_digit_weights(text: &str) -> Vec<i64> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'2' {
            i += 1;
            continue;
        }
        let mut j = skip_ws(bytes, i + 1);
        if !text[j..].starts_with("EXP") {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 3);
        if j >= bytes.len() || bytes[j] != b'(' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        if !text[j..].starts_with("64") {
            i += 1;
            continue;
        }
        j += 2;
        j = skip_ws(bytes, j);
        if j >= bytes.len() || bytes[j] != b'*' {
            i += 1;
            continue;
        }
        j = skip_ws(bytes, j + 1);
        let start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == start {
            i += 1;
            continue;
        }
        let digits = text[start..j].to_string();
        j = skip_ws(bytes, j);
        if j >= bytes.len() || bytes[j] != b')' {
            i += 1;
            continue;
        }
        if let Ok(value) = digits.parse::<i64>() {
            out.push(value);
        }
        i = j + 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Small integer expression evaluator (constants, +, *, unary -, parentheses)
// ---------------------------------------------------------------------------

struct ExprParser<'a> {
    s: &'a [u8],
    i: usize,
    original: &'a str,
}

impl<'a> ExprParser<'a> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] as char).is_whitespace() {
            self.i += 1;
        }
    }

    fn parse_expr(&mut self) -> DimResult<i64> {
        let mut value = self.parse_term()?;
        loop {
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'+' {
                self.i += 1;
                value = value.checked_add(self.parse_term()?).ok_or_else(|| {
                    format!(
                        "unsupported expression: {}",
                        gov_util::py_repr(self.original)
                    )
                })?;
            } else {
                return Ok(value);
            }
        }
    }

    fn parse_term(&mut self) -> DimResult<i64> {
        let mut value = self.parse_unary()?;
        loop {
            self.skip();
            if self.i < self.s.len() && self.s[self.i] == b'*' {
                self.i += 1;
                value = value.checked_mul(self.parse_unary()?).ok_or_else(|| {
                    format!(
                        "unsupported expression: {}",
                        gov_util::py_repr(self.original)
                    )
                })?;
            } else {
                return Ok(value);
            }
        }
    }

    fn parse_unary(&mut self) -> DimResult<i64> {
        self.skip();
        if self.i < self.s.len() && self.s[self.i] == b'-' {
            self.i += 1;
            return Ok(-self.parse_unary()?);
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> DimResult<i64> {
        self.skip();
        if self.i >= self.s.len() {
            return Err(format!(
                "cannot parse {}: invalid syntax",
                gov_util::py_repr(self.original)
            ));
        }
        if self.s[self.i] == b'(' {
            self.i += 1;
            let value = self.parse_expr()?;
            self.skip();
            if self.i >= self.s.len() || self.s[self.i] != b')' {
                return Err(format!(
                    "cannot parse {}: invalid syntax",
                    gov_util::py_repr(self.original)
                ));
            }
            self.i += 1;
            return Ok(value);
        }
        if self.s[self.i].is_ascii_digit() {
            let start = self.i;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
            }
            let text = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("");
            return text.parse::<i64>().map_err(|_| {
                format!(
                    "unsupported expression: {}",
                    gov_util::py_repr(self.original)
                )
            });
        }
        Err(format!(
            "cannot parse {}: invalid syntax",
            gov_util::py_repr(self.original)
        ))
    }
}

fn evaluate(expr: &str) -> DimResult<i64> {
    let trimmed = expr.trim();
    let mut parser = ExprParser {
        s: trimmed.as_bytes(),
        i: 0,
        original: expr,
    };
    let value = parser.parse_expr()?;
    parser.skip();
    if parser.i != parser.s.len() {
        // Characters such as `/` are valid Python AST but unsupported here.
        if matches!(
            parser.s[parser.i],
            b'/' | b'%' | b'-' | b'+' | b'*' | b'(' | b')'
        ) {
            return Err(format!(
                "unsupported expression: {}",
                gov_util::py_repr(expr)
            ));
        }
        return Err(format!(
            "cannot parse {}: invalid syntax",
            gov_util::py_repr(expr)
        ));
    }
    Ok(value)
}

fn as_nonneg_int(value: i64) -> DimResult<i64> {
    if value < 0 {
        return Err(format!("negative count: {value}"));
    }
    Ok(value)
}

fn bytes_of_limbs(limbs: i64) -> i64 {
    limbs * LIMB_WIDTH_BYTES
}

fn bits_of_bytes(bytes: i64) -> i64 {
    bytes * BITS_PER_BYTE
}

fn bits_of_limbs(limbs: i64) -> i64 {
    bits_of_bytes(bytes_of_limbs(limbs))
}

fn limbs_of_bytes(bytes: i64) -> DimResult<i64> {
    if bytes % LIMB_WIDTH_BYTES != 0 {
        return Err(format!(
            "{bytes} bytes is not a whole number of {LIMB_WIDTH_BYTES}-byte limbs"
        ));
    }
    Ok(bytes / LIMB_WIDTH_BYTES)
}

fn expect_limbs(where_: &str, expr: &str, expected: i64) -> DimResult<i64> {
    let got = as_nonneg_int(evaluate(expr)?)?;
    let as_bytes = bytes_of_limbs(got);
    if got != expected {
        return Err(format!(
            "{where_}: {} is {got} limbs = {as_bytes} bytes, expected {expected} limbs = {} bytes (a byte count in a limb slot is a dimensional error)",
            gov_util::py_repr(expr.trim()),
            expected * LIMB_WIDTH_BYTES
        ));
    }
    Ok(got)
}

fn expect_bytes(where_: &str, expr: &str, expected: i64) -> DimResult<i64> {
    let got = as_nonneg_int(evaluate(expr)?)?;
    if got != expected {
        let extra = if got % LIMB_WIDTH_BYTES == 0 {
            format!(" = {} limbs", got / LIMB_WIDTH_BYTES)
        } else {
            String::new()
        };
        return Err(format!(
            "{where_}: {} is {got} bytes{extra}, expected {expected} bytes = {} limbs (a limb count in a byte slot is a dimensional error)",
            gov_util::py_repr(expr.trim()),
            expected / LIMB_WIDTH_BYTES
        ));
    }
    Ok(got)
}

fn check_unit_arithmetic() -> DimResult<(i64, i64, i64)> {
    let limbs = ROUTINE_LIMBS;
    let bytes = bytes_of_limbs(limbs);
    let bits = bits_of_limbs(limbs);
    if bytes != 128 {
        return Err(format!("16 limbs is {bytes} bytes, expected 128"));
    }
    if bits != 1024 {
        return Err(format!("16 limbs is {bits} bits, expected 1024"));
    }
    if limbs_of_bytes(bytes)? != 16 {
        return Err("128 bytes converts back to the wrong limb count".to_string());
    }
    if bits_of_bytes(128) != 1024 {
        return Err("128 bytes is not 1024 bits".to_string());
    }
    let confused = bytes_of_limbs(128);
    if confused == 128 {
        return Err("the 128-vs-16 confusion was not detected".to_string());
    }
    Ok((limbs, bytes, bits))
}

fn required_pairs() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (a, b) in [
        ("stk", "word pc"),
        ("stk", "x"),
        ("stk", "z"),
        ("word pc", "x"),
        ("word pc", "z"),
        ("x", "z"),
    ] {
        out.push((a.to_string(), b.to_string()));
    }
    out.sort();
    out
}

fn canonical_pair(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

fn check_statement_quiet(text: &str) -> DimResult<()> {
    let from_memory = find_bignum_calls(text, "bignum_from_memory", false);
    if from_memory.len() != 3 {
        return Err("expected 3 bignum_from_memory reads".to_string());
    }
    for (_, expr) in &from_memory {
        expect_limbs("bignum_from_memory", expr, ROUTINE_LIMBS)?;
    }
    let component = find_bignum_calls(text, "bignum", true);
    if component.len() != 2 {
        return Err("expected 2 MAYCHANGE bignum entries".to_string());
    }
    for (_, expr) in &component {
        expect_limbs("MAYCHANGE bignum", expr, ROUTINE_LIMBS)?;
    }
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (a_name, a_len, b_name, b_len) in find_nonoverlapping(text) {
        let a_name = a_name.trim();
        let b_name = b_name.trim();
        for (name, expr) in [(a_name, a_len.as_str()), (b_name, b_len.as_str())] {
            if name == "z" || name == "x" {
                expect_bytes(&format!("nonoverlapping({name}, ...)"), expr, ROUTINE_BYTES)?;
            } else if name == "word pc" {
                expect_bytes("nonoverlapping(word pc, ...)", expr, CODE_BYTES)?;
            } else if name == "stk" {
                expect_bytes("nonoverlapping(stk, ...)", expr, FRAME_BYTES)?;
            } else {
                return Err(format!(
                    "unexpected nonoverlapping operand {}",
                    gov_util::py_repr(name)
                ));
            }
        }
        pairs.push(canonical_pair(a_name, b_name));
    }
    let mut unique = pairs.clone();
    unique.sort();
    unique.dedup();
    if unique != required_pairs() {
        return Err("wrong nonoverlapping pair set".to_string());
    }
    let mut bounds: Vec<i64> = find_limb_bounds(text);
    bounds.sort();
    bounds.dedup();
    if bounds != vec![ROUTINE_LIMBS] {
        return Err("per-limb index bounds are not all 16".to_string());
    }
    let mut weights: Vec<i64> = find_digit_weights(text);
    weights.sort();
    weights.dedup();
    if weights != vec![ROUTINE_LIMBS] {
        return Err("digit weight is not 2 EXP (64 * 16)".to_string());
    }
    Ok(())
}

fn check_statement(text: &str, label: &str) -> DimResult<()> {
    println!("== {label} ==");
    let (limbs, bytes, bits) = check_unit_arithmetic()?;
    println!(
        "  {limbs} limbs x {LIMB_WIDTH_BYTES} bytes/limb = {bytes} bytes; {bytes} bytes x {BITS_PER_BYTE} bits/byte = {bits} bits"
    );

    let from_memory = find_bignum_calls(text, "bignum_from_memory", false);
    if from_memory.len() != 3 {
        return Err(format!(
            "expected 3 bignum_from_memory reads (z twice, x once), found {}",
            from_memory.len()
        ));
    }
    let mut seen: Vec<(String, i64)> = Vec::new();
    for (name, expr) in &from_memory {
        expect_limbs(
            &format!("bignum_from_memory({name}, ...)"),
            expr,
            ROUTINE_LIMBS,
        )?;
        if let Some(entry) = seen.iter_mut().find(|(key, _)| key == name) {
            entry.1 += 1;
        } else {
            seen.push((name.clone(), 1));
        }
    }
    let z_count = seen
        .iter()
        .find(|(name, _)| name == "z")
        .map(|(_, count)| *count);
    let x_count = seen
        .iter()
        .find(|(name, _)| name == "x")
        .map(|(_, count)| *count);
    let expected_seen = seen.len() == 2 && z_count == Some(2) && x_count == Some(1);
    if !expected_seen {
        let rendered: Vec<String> = seen
            .iter()
            .map(|(k, v)| format!("{}: {v}", gov_util::py_repr(k)))
            .collect();
        return Err(format!(
            "unexpected bignum_from_memory targets: {{{}}}",
            rendered.join(", ")
        ));
    }
    println!(
        "  bignum_from_memory: {} reads, z={} x={}, each 16 limbs (limb slot)",
        from_memory.len(),
        z_count.unwrap_or(0),
        x_count.unwrap_or(0)
    );

    let component = find_bignum_calls(text, "bignum", true);
    if component.len() != 2 {
        return Err(format!(
            "expected 2 MAYCHANGE bignum(z, ...) entries, found {}",
            component.len()
        ));
    }
    for (name, expr) in &component {
        if name != "z" {
            return Err(format!(
                "MAYCHANGE bignum target is {}, expected z",
                gov_util::py_repr(name)
            ));
        }
        expect_limbs(
            &format!("MAYCHANGE bignum({name}, ...)"),
            expr,
            ROUTINE_LIMBS,
        )?;
    }
    println!(
        "  MAYCHANGE bignum(z, ...): {} entries, each 16 limbs (limb slot)",
        component.len()
    );

    let mut pairs: Vec<(String, String)> = Vec::new();
    for (a_name, a_len, b_name, b_len) in find_nonoverlapping(text) {
        let a_name = a_name.trim();
        let b_name = b_name.trim();
        for (name, expr) in [(a_name, a_len.as_str()), (b_name, b_len.as_str())] {
            if name == "z" || name == "x" {
                expect_bytes(&format!("nonoverlapping({name}, ...)"), expr, ROUTINE_BYTES)?;
            } else if name == "word pc" {
                expect_bytes("nonoverlapping(word pc, ...)", expr, CODE_BYTES)?;
            } else if name == "stk" {
                expect_bytes("nonoverlapping(stk, ...)", expr, FRAME_BYTES)?;
            } else {
                return Err(format!(
                    "unexpected nonoverlapping operand {}",
                    gov_util::py_repr(name)
                ));
            }
        }
        pairs.push(canonical_pair(a_name, b_name));
    }
    let mut unique = pairs.clone();
    unique.sort();
    unique.dedup();
    let required = required_pairs();
    if unique != required || pairs.len() != required.len() {
        let fmt_pairs = |items: &[(String, String)]| -> String {
            let rendered: Vec<String> = items
                .iter()
                .map(|(a, b)| format!("[{}, {}]", gov_util::py_repr(a), gov_util::py_repr(b)))
                .collect();
            format!("[{}]", rendered.join(", "))
        };
        return Err(format!(
            "nonoverlapping pair set is {}, expected exactly {}",
            fmt_pairs(&unique),
            fmt_pairs(&required)
        ));
    }
    println!(
        "  nonoverlapping: {} pair(s), z/x=128 bytes, pc=902 bytes, stk=40 bytes",
        pairs.len()
    );

    let mut bounds: Vec<i64> = find_limb_bounds(text);
    bounds.sort();
    bounds.dedup();
    if bounds != vec![ROUTINE_LIMBS] {
        let rendered = format!(
            "[{}]",
            bounds
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(format!(
            "per-limb index bounds are {rendered}, expected only i < {ROUTINE_LIMBS} ==>"
        ));
    }
    let mut weights: Vec<i64> = find_digit_weights(text);
    weights.sort();
    weights.dedup();
    if weights != vec![ROUTINE_LIMBS] {
        let rendered = format!(
            "[{}]",
            weights
                .iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return Err(format!(
            "digit weights use 2 EXP (64 * {rendered}), expected 64 * {ROUTINE_LIMBS}"
        ));
    }
    println!("  per-limb indices i < 16; carry weight 2 EXP (64 * 16) = 2^1024");
    Ok(())
}

fn expect_refused(text: &str, label: &str, predicate: impl Fn(&str) -> bool) -> DimResult<()> {
    match check_statement_quiet(text) {
        Ok(()) => Err(format!("{label} was accepted but must be refused")),
        Err(message) => {
            if !predicate(&message) {
                return Err(format!(
                    "{label} was refused for the wrong reason: {message}"
                ));
            }
            println!("  REFUSED {label}: {message}");
            Ok(())
        }
    }
}

fn run() -> DimResult<()> {
    let root = repo_root();
    let good_path = root.join("research/specs/go-addmulvvw-statement-r3.txt");
    let old_path = root.join("research/specs/go-addmulvvw-statement.txt");
    let good = fs::read_to_string(&good_path)
        .map_err(|error| format!("cannot read {}: {error}", good_path.display()))?;
    let old = fs::read_to_string(&old_path)
        .map_err(|error| format!("cannot read {}: {error}", old_path.display()))?;
    let good_rel = good_path
        .strip_prefix(&root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| good_path.display().to_string());
    let old_rel = old_path
        .strip_prefix(&root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| old_path.display().to_string());

    check_statement(&good, &format!("corrected revision: {good_rel}"))?;
    println!();

    expect_refused(&old, &format!("historical revision {old_rel}"), |message| {
        message.contains("bignum_from_memory") && message.contains("1024 bytes")
    })?;

    let mutations: Vec<(&str, String, Box<dyn Fn(&str) -> bool>)> = vec![
        (
            "bytes in a bignum_from_memory slot (8 * 16)",
            good.replacen(
                "bignum_from_memory (z,16)",
                "bignum_from_memory (z,8 * 16)",
                1,
            ),
            Box::new(|message| {
                message.contains("1024 bytes") && message.contains("bignum_from_memory")
            }),
        ),
        (
            "bytes in a MAYCHANGE bignum slot (128)",
            good.replacen("bignum(z,16)", "bignum(z,128)", 1),
            Box::new(|message| message.contains("1024 bytes") && message.contains("MAYCHANGE")),
        ),
        (
            "limb count in a nonoverlapping slot (16)",
            good.replacen(
                "nonoverlapping (z,8 * 16) (x,8 * 16)",
                "nonoverlapping (z,16) (x,8 * 16)",
                1,
            ),
            Box::new(|message| {
                message.contains("nonoverlapping(z") && message.contains("expected 128 bytes")
            }),
        ),
        (
            "bytes in a nonoverlapping slot (1024)",
            good.replacen(
                "nonoverlapping (z,8 * 16) (x,8 * 16)",
                "nonoverlapping (z,1024) (x,8 * 16)",
                1,
            ),
            Box::new(|message| {
                message.contains("nonoverlapping(z") && message.contains("expected 128 bytes")
            }),
        ),
    ];
    println!();
    for (label, text, predicate) in mutations {
        if text == good {
            return Err(format!(
                "mutation {} did not change the statement",
                gov_util::py_repr(label)
            ));
        }
        expect_refused(&text, label, predicate)?;
    }
    println!();
    println!(
        "PASS: 16 limbs = 128 bytes = 1024 bits; limb/byte roles are checked; the historical revision and every bytes/limbs swap are refused"
    );
    Ok(())
}

pub fn run_cli(_argv: &[String]) -> i32 {
    match run() {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("FAIL: {message}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_integer_expressions() {
        assert_eq!(evaluate("8 * 16").unwrap(), 128);
        assert_eq!(evaluate("2 * (4 + 3)").unwrap(), 14);
        assert_eq!(evaluate("-1 + 5").unwrap(), 4);
        assert!(evaluate("16 / 2").is_err());
    }
}
