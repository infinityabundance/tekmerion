//! Native port of `tools/session_budget.py` (T11.131.7a).
//!
//! Counts capped harness sessions and wall time from a `cap.sh` ledger
//! (JSONL, TSV or key=value records) with exact decimal summation and
//! half-up rounding to 3 decimal places. Optionally updates/checks a marked
//! receipt block. **Not on the verdict path.**

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::json::{self, Json};

const START_MARKER: &str = "<!-- TEKMERION_HARNESS_SESSIONS -->";
const END_MARKER: &str = "<!-- END TEKMERION_HARNESS_SESSIONS -->";
const DEFAULT_TSV_COLUMNS: &[&str] = &[
    "elapsed_s",
    "rc",
    "group",
    "sampled_group_peak_rss_kb",
    "max_process_vmhwm_kb",
    "epoch_s",
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Dec {
    neg: bool,
    digits: Vec<u8>,
    scale: usize,
}

impl Dec {
    fn zero() -> Self {
        Dec {
            neg: false,
            digits: vec![0],
            scale: 0,
        }
    }

    fn parse(text: &str) -> Result<Self, &'static str> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err("not_a_decimal");
        }
        let lower = trimmed.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "nan" | "+nan" | "-nan" | "snan" | "+snan" | "-snan"
        ) {
            return Err("not_finite");
        }
        if matches!(
            lower.as_str(),
            "inf" | "+inf" | "-inf" | "infinity" | "+infinity" | "-infinity"
        ) {
            return Err("not_finite");
        }
        let mut s = trimmed;
        let mut neg = false;
        if let Some(rest) = s.strip_prefix('-') {
            neg = true;
            s = rest;
        } else if let Some(rest) = s.strip_prefix('+') {
            s = rest;
        }
        let (mantissa, exp_part) = match s.find(['e', 'E']) {
            Some(idx) => (&s[..idx], Some(&s[idx + 1..])),
            None => (s, None),
        };
        let exp: i64 = match exp_part {
            Some(part) => part.parse::<i64>().map_err(|_| "not_a_decimal")?,
            None => 0,
        };
        let (int_part, frac_part) = match mantissa.split_once('.') {
            Some((a, b)) => (a, b),
            None => (mantissa, ""),
        };
        if int_part.is_empty() && frac_part.is_empty() {
            return Err("not_a_decimal");
        }
        if !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err("not_a_decimal");
        }
        let mut digits: Vec<u8> = int_part
            .bytes()
            .chain(frac_part.bytes())
            .map(|b| b - b'0')
            .collect();
        while digits.len() > 1 && digits[0] == 0 {
            digits.remove(0);
        }
        if digits.iter().all(|&d| d == 0) {
            return Ok(Dec::zero());
        }
        let frac_len = frac_part.len() as i64;
        let mut power = exp - frac_len;
        let mut scale;
        if power >= 0 {
            digits.extend(std::iter::repeat(0).take(power as usize));
            scale = 0usize;
        } else {
            scale = (-power) as usize;
        }
        while scale > 0 && digits.len() > 1 && digits.last() == Some(&0) {
            // Keep canonical significant digits for comparison but preserve scale semantics.
            digits.pop();
            scale -= 1;
        }
        // Remove any remaining leading zeros after potential trimming.
        while digits.len() > 1 && digits[0] == 0 {
            digits.remove(0);
        }
        Ok(Dec { neg, digits, scale })
    }

    fn is_zero(&self) -> bool {
        self.digits.iter().all(|&d| d == 0)
    }

    fn mul_pow10(&mut self, n: usize) {
        if self.is_zero() {
            self.scale = self.scale.saturating_sub(n);
            return;
        }
        self.digits.extend(std::iter::repeat(0).take(n));
    }

    fn align(a: &Dec, b: &Dec) -> (Vec<u8>, Vec<u8>, usize) {
        let scale = a.scale.max(b.scale);
        let mut ad = a.digits.clone();
        let mut bd = b.digits.clone();
        if scale > a.scale {
            ad.extend(std::iter::repeat(0).take(scale - a.scale));
        }
        if scale > b.scale {
            bd.extend(std::iter::repeat(0).take(scale - b.scale));
        }
        (ad, bd, scale)
    }

    fn cmp_nonneg(a: &Dec, b: &Dec) -> Ordering {
        if a.neg != b.neg {
            // negative values sort earlier; -0 already canonicalized
            return if a.neg {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let (ad, bd, _) = Dec::align(a, b);
        let ord = cmp_digits(&ad, &bd);
        if a.neg {
            ord.reverse()
        } else {
            ord
        }
    }

    fn add(&self, other: &Dec) -> Dec {
        let (ad, bd, scale) = Dec::align(self, other);
        if self.neg == other.neg {
            let digits = add_digits(&ad, &bd);
            let mut out = Dec {
                neg: self.neg,
                digits,
                scale,
            };
            if out.digits.iter().all(|&d| d == 0) {
                out.neg = false;
            }
            out
        } else {
            match cmp_digits(&ad, &bd) {
                Ordering::Equal => Dec {
                    neg: false,
                    digits: vec![0],
                    scale,
                },
                Ordering::Greater => Dec {
                    neg: self.neg,
                    digits: sub_digits(&ad, &bd),
                    scale,
                },
                Ordering::Less => Dec {
                    neg: other.neg,
                    digits: sub_digits(&bd, &ad),
                    scale,
                },
            }
        }
    }

    fn is_negative(&self) -> bool {
        self.neg && !self.is_zero()
    }

    fn format_quantum_3(&self) -> String {
        let mut q = self.digits.clone();
        let drop = if self.scale > 3 { self.scale - 3 } else { 0 };
        if self.scale < 3 {
            q.extend(std::iter::repeat(0).take(3 - self.scale));
        } else if drop > 0 {
            if q.len() <= drop {
                let mut padded = vec![0u8; drop + 1 - q.len()];
                padded.extend_from_slice(&q);
                q = padded;
            }
            let split = q.len() - drop;
            let rem = &q[split..];
            let mut quotient = q[..split].to_vec();
            // Round half up: first dropped digit >= 5 rounds up.
            let round_up = rem.first().copied().unwrap_or(0) >= 5;
            if round_up {
                let mut carry = 1u8;
                for d in quotient.iter_mut().rev() {
                    let sum = *d + carry;
                    if sum >= 10 {
                        *d = sum - 10;
                        carry = 1;
                    } else {
                        *d = sum;
                        carry = 0;
                        break;
                    }
                }
                if carry > 0 {
                    quotient.insert(0, carry);
                }
            }
            q = quotient;
        }
        let mut q = if q.len() <= 3 {
            let mut padded = vec![0u8; 4 - q.len()];
            padded.extend_from_slice(&q);
            // 4 digits means at least "0.000"; ensure integer digit exists.
            padded
        } else {
            q
        };
        while q.len() > 4 && q[0] == 0 {
            q.remove(0);
        }
        if q.len() < 4 {
            let mut padded = vec![0u8; 4 - q.len()];
            padded.extend_from_slice(&q);
            q = padded;
        }
        let int_len = q.len() - 3;
        let int_part: String = q[..int_len].iter().map(|d| (d + b'0') as char).collect();
        let frac_part: String = q[int_len..].iter().map(|d| (d + b'0') as char).collect();
        let sign = if self.neg && !self.is_zero() { "-" } else { "" };
        format!("{sign}{int_part}.{frac_part}")
    }
}

fn cmp_digits(a: &[u8], b: &[u8]) -> Ordering {
    let mut ai = 0usize;
    while ai + 1 < a.len() && a[ai] == 0 {
        ai += 1;
    }
    let mut bi = 0usize;
    while bi + 1 < b.len() && b[bi] == 0 {
        bi += 1;
    }
    let a = &a[ai..];
    let b = &b[bi..];
    match a.len().cmp(&b.len()) {
        Ordering::Equal => a.cmp(b),
        other => other,
    }
}

fn add_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut i = a.len() as isize - 1;
    let mut j = b.len() as isize - 1;
    let mut carry = 0u8;
    while i >= 0 || j >= 0 || carry > 0 {
        let da = if i >= 0 { a[i as usize] } else { 0 };
        let db = if j >= 0 { b[j as usize] } else { 0 };
        let sum = da + db + carry;
        out.push(sum % 10);
        carry = sum / 10;
        i -= 1;
        j -= 1;
    }
    out.reverse();
    out
}

fn sub_digits(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    let mut i = a.len() as isize - 1;
    let mut j = b.len() as isize - 1;
    let mut borrow = 0i16;
    while i >= 0 {
        let da = a[i as usize] as i16;
        let db = if j >= 0 { b[j as usize] as i16 } else { 0 };
        let mut diff = da - db - borrow;
        if diff < 0 {
            diff += 10;
            borrow = 1;
        } else {
            borrow = 0;
        }
        out.push(diff as u8);
        i -= 1;
        j -= 1;
    }
    out.reverse();
    while out.len() > 1 && out[0] == 0 {
        out.remove(0);
    }
    out
}

struct Record {
    elapsed: Dec,
    rc: i64,
}

#[derive(Debug)]
struct LedgerError(String);

#[derive(Debug)]
struct ReceiptError(String);

fn py_repr_value(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Str(text) => gov_util::py_repr(text),
        Json::Int(n) => n.to_string(),
        Json::UInt(n) => n.to_string(),
        Json::Num(n) => crate::tools::measurement_util::py_float_repr(*n),
        Json::Arr(items) => format!(
            "[{}]",
            items
                .iter()
                .map(py_repr_value)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Json::Obj(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr_value(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_str_value(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(true) => "True".to_string(),
        Json::Bool(false) => "False".to_string(),
        Json::Str(text) => text.clone(),
        Json::Int(n) => n.to_string(),
        Json::UInt(n) => n.to_string(),
        Json::Num(n) => crate::tools::measurement_util::py_float_repr(*n),
        Json::Arr(_) | Json::Obj(_) => py_repr_value(value),
    }
}

fn parse_decimal_value(value: &Json, label: &str, lineno: usize) -> Result<Dec, LedgerError> {
    let text = py_str_value(value);
    Dec::parse(&text).map_err(|kind| {
        if kind == "not_finite" {
            LedgerError(format!(
                "line {lineno}: {label} is not finite: {}",
                py_repr_value(value)
            ))
        } else {
            LedgerError(format!(
                "line {lineno}: {label} is not a decimal: {}",
                py_repr_value(value)
            ))
        }
    })
}

fn parse_decimal_str(value: &str, label: &str, lineno: usize) -> Result<Dec, LedgerError> {
    Dec::parse(value).map_err(|kind| {
        if kind == "not_finite" {
            LedgerError(format!(
                "line {lineno}: {label} is not finite: {}",
                gov_util::py_repr(value)
            ))
        } else {
            LedgerError(format!(
                "line {lineno}: {label} is not a decimal: {}",
                gov_util::py_repr(value)
            ))
        }
    })
}

fn parse_integer_value(value: &Json, label: &str, lineno: usize) -> Result<i64, LedgerError> {
    if matches!(value, Json::Bool(_)) {
        return Err(LedgerError(format!(
            "line {lineno}: {label} is not an integer: {}",
            py_repr_value(value)
        )));
    }
    let text = match value {
        Json::Int(n) => n.to_string(),
        Json::UInt(n) => n.to_string(),
        Json::Num(n) => {
            if n.is_finite() && n.fract() == 0.0 {
                format!("{n:.0}")
            } else {
                crate::tools::measurement_util::py_float_repr(*n)
            }
        }
        Json::Str(s) => s.trim().to_string(),
        other => py_str_value(other).trim().to_string(),
    };
    parse_integer_str(&text, label, lineno, Some(value))
}

fn parse_integer_str(
    text: &str,
    label: &str,
    lineno: usize,
    original: Option<&Json>,
) -> Result<i64, LedgerError> {
    let trimmed = text.trim();
    let rendered = match original {
        Some(value) => py_repr_value(value),
        None => gov_util::py_repr(trimmed),
    };
    trimmed.parse::<i64>().map_err(|_| {
        LedgerError(format!(
            "line {lineno}: {label} is not an integer: {rendered}"
        ))
    })
}

fn normalize_json_record(obj: &Json, lineno: usize) -> Result<Record, LedgerError> {
    let Some(elapsed_val) = obj.get("elapsed_s") else {
        return Err(LedgerError(format!("line {lineno}: missing elapsed_s")));
    };
    let elapsed = parse_decimal_value(elapsed_val, "elapsed_s", lineno)?;
    if elapsed.is_negative() {
        return Err(LedgerError(format!(
            "line {lineno}: elapsed_s is negative: {}",
            py_str_value(elapsed_val)
        )));
    }
    let rc = match obj.get("rc") {
        Some(value) => parse_integer_value(value, "rc", lineno)?,
        None => 0,
    };
    Ok(Record { elapsed, rc })
}

fn normalize_kv_record(fields: &[(String, String)], lineno: usize) -> Result<Record, LedgerError> {
    let mut elapsed: Option<Dec> = None;
    let mut rc: Option<i64> = None;
    for (key, value) in fields {
        match key.as_str() {
            "elapsed_s" => {
                let dec = parse_decimal_str(value, "elapsed_s", lineno)?;
                if dec.is_negative() {
                    return Err(LedgerError(format!(
                        "line {lineno}: elapsed_s is negative: {value}"
                    )));
                }
                elapsed = Some(dec);
            }
            "rc" => {
                rc = Some(parse_integer_str(value, "rc", lineno, None)?);
            }
            _ => {}
        }
    }
    let Some(elapsed) = elapsed else {
        return Err(LedgerError(format!("line {lineno}: missing elapsed_s")));
    };
    Ok(Record {
        elapsed,
        rc: rc.unwrap_or(0),
    })
}

fn parse_ledger_text(text: &str) -> Result<Vec<Record>, LedgerError> {
    let mut records = Vec::new();
    let mut header: Option<Vec<String>> = None;
    for (zero, raw) in gov_util::splitlines_py(text).iter().enumerate() {
        let lineno = zero + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('{') {
            let value = json::parse_exact(line.as_bytes())
                .map_err(|error| LedgerError(format!("line {lineno}: invalid JSON: {error}")))?;
            if !matches!(value, Json::Obj(_)) {
                return Err(LedgerError(format!(
                    "line {lineno}: JSON record is not an object"
                )));
            }
            records.push(normalize_json_record(&value, lineno)?);
            header = None;
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if !tokens.is_empty() && tokens.iter().all(|token| token.contains('=')) {
            let mut fields = Vec::new();
            for token in tokens {
                let (key, value) = token.split_once('=').unwrap();
                fields.push((key.to_string(), value.to_string()));
            }
            records.push(normalize_kv_record(&fields, lineno)?);
            header = None;
            continue;
        }
        let fields: Vec<String> = if line.contains('\t') {
            line.split('\t').map(|s| s.to_string()).collect()
        } else {
            line.split_whitespace().map(|s| s.to_string()).collect()
        };
        if header.is_none() && fields.iter().any(|f| f == "elapsed_s") {
            header = Some(fields);
            continue;
        }
        let columns: Vec<String> = match &header {
            Some(header) => header.clone(),
            None => DEFAULT_TSV_COLUMNS.iter().map(|s| s.to_string()).collect(),
        };
        if fields.len() < columns.len() {
            return Err(LedgerError(format!(
                "line {lineno}: expected {} columns, got {}",
                columns.len(),
                fields.len()
            )));
        }
        let mut pairs = Vec::new();
        for (key, value) in columns.iter().zip(fields.iter()) {
            pairs.push((key.clone(), value.clone()));
        }
        records.push(normalize_kv_record(&pairs, lineno)?);
    }
    Ok(records)
}

fn summarize(records: &[Record]) -> String {
    let mut total = Dec::zero();
    let mut longest = Dec::zero();
    let mut nonzero = 0u64;
    for record in records {
        total = total.add(&record.elapsed);
        if Dec::cmp_nonneg(&record.elapsed, &longest) == Ordering::Greater {
            longest = record.elapsed.clone();
        }
        if record.rc != 0 {
            nonzero += 1;
        }
    }
    format!(
        "kernel_sessions={} elapsed_s={} max_session_s={} nonzero_rc={}",
        records.len(),
        total.format_quantum_3(),
        longest.format_quantum_3(),
        nonzero
    )
}

fn block(summary_line: &str) -> String {
    format!("{START_MARKER}\n{summary_line}\n{END_MARKER}")
}

fn marker_span(text: &str) -> Result<Option<(usize, usize)>, ReceiptError> {
    let starts = text.matches(START_MARKER).count();
    let ends = text.matches(END_MARKER).count();
    if starts == 0 && ends == 0 {
        return Ok(None);
    }
    if starts != 1 || ends != 1 {
        return Err(ReceiptError(format!(
            "expected one start and one end marker, found start={starts} end={ends}"
        )));
    }
    let start = text.find(START_MARKER).unwrap();
    let end = text.find(END_MARKER).unwrap();
    if end < start {
        return Err(ReceiptError(
            "end marker appears before start marker".to_string(),
        ));
    }
    Ok(Some((start, end + END_MARKER.len())))
}

fn updated_receipt_text(existing: &str, summary_line: &str) -> Result<String, ReceiptError> {
    let block = block(summary_line);
    if let Some((start, end)) = marker_span(existing)? {
        return Ok(format!(
            "{}{}{}",
            &existing[..start],
            block,
            &existing[end..]
        ));
    }
    if existing.is_empty() {
        return Ok(format!("{block}\n"));
    }
    let mut prefix = existing.to_string();
    if !prefix.ends_with('\n') {
        prefix.push('\n');
    }
    if !prefix.ends_with("\n\n") {
        prefix.push('\n');
    }
    Ok(format!("{prefix}{block}\n"))
}

fn update_receipt(path: &str, summary_line: &str) -> Result<(), ReceiptError> {
    let existing = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(ReceiptError(format!("cannot read receipt {path}: {error}"))),
    };
    let new_text = updated_receipt_text(&existing, summary_line)?;
    let target = PathBuf::from(path);
    let dir = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&dir)
        .map_err(|error| ReceiptError(format!("cannot write receipt {path}: {error}")))?;
    let temp = dir.join(format!(
        ".session-budget-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    if let Err(error) = fs::write(&temp, new_text.as_bytes()) {
        let _ = fs::remove_file(&temp);
        return Err(ReceiptError(format!(
            "cannot write receipt {path}: {error}"
        )));
    }
    if let Err(error) = fs::rename(&temp, &target) {
        let _ = fs::remove_file(&temp);
        return Err(ReceiptError(format!(
            "cannot write receipt {path}: {error}"
        )));
    }
    Ok(())
}

fn check_receipt(path: &str, summary_line: &str) -> (bool, String) {
    let existing = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return (false, format!("cannot read receipt {path}: {error}")),
    };
    let span = match marker_span(&existing) {
        Ok(span) => span,
        Err(error) => return (false, error.0),
    };
    let Some((start, end)) = span else {
        return (false, "session markers are absent".to_string());
    };
    let expected = block(summary_line);
    if existing[start..end] != expected {
        return (
            false,
            "receipt block does not match the current ledger summary".to_string(),
        );
    }
    (true, "ok".to_string())
}

const USAGE: &str = "usage: session_budget [-h] --ledger LEDGER [--receipt RECEIPT] [--check]";

pub fn run_cli(argv: &[String]) -> i32 {
    let mut ledger: Option<String> = None;
    let mut receipt: Option<String> = None;
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!("{USAGE}");
            return 0;
        }
        if arg == "--check" {
            check = true;
            i += 1;
            continue;
        }
        if arg == "--ledger" || arg == "--receipt" {
            let Some(value) = argv.get(i + 1) else {
                eprintln!("{USAGE}");
                eprintln!("session_budget: error: argument {arg}: expected one argument");
                return 2;
            };
            if arg == "--ledger" {
                ledger = Some(value.clone());
            } else {
                receipt = Some(value.clone());
            }
            i += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--ledger=") {
            ledger = Some(value.to_string());
            i += 1;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--receipt=") {
            receipt = Some(value.to_string());
            i += 1;
            continue;
        }
        eprintln!("{USAGE}");
        eprintln!("session_budget: error: unrecognized arguments: {arg}");
        return 2;
    }
    let Some(ledger_path) = ledger else {
        eprintln!("{USAGE}");
        eprintln!("session_budget: error: the following arguments are required: --ledger");
        return 2;
    };
    let text = match fs::read_to_string(&ledger_path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("session_budget: cannot read ledger {ledger_path}: {error}");
            return 2;
        }
    };
    let records = match parse_ledger_text(&text) {
        Ok(records) => records,
        Err(error) => {
            eprintln!("session_budget: {}", error.0);
            return 2;
        }
    };
    let summary_line = summarize(&records);
    println!("{summary_line}");
    if let Some(receipt_path) = receipt {
        if check {
            let (ok, message) = check_receipt(&receipt_path, &summary_line);
            if !ok {
                eprintln!("session_budget: check=FAIL {message}");
                return 1;
            }
            eprintln!("session_budget: check=ok path={receipt_path}");
        } else {
            if let Err(error) = update_receipt(&receipt_path, &summary_line) {
                eprintln!("session_budget: {}", error.0);
                return 1;
            }
            eprintln!("session_budget: receipt=updated path={receipt_path}");
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_sum_and_rounding() {
        let records = parse_ledger_text(
            "{\"elapsed_s\":1.2345,\"rc\":0}\n{\"elapsed_s\":0.0005,\"rc\":0}\n{\"elapsed_s\":2.0,\"rc\":3}\n{\"elapsed_s\":0.0004,\"rc\":0}\n",
        )
        .unwrap();
        assert_eq!(
            summarize(&records),
            "kernel_sessions=4 elapsed_s=3.235 max_session_s=2.000 nonzero_rc=1"
        );
    }

    #[test]
    fn rejects_negative_and_missing_elapsed() {
        assert!(parse_ledger_text("{\"elapsed_s\":-1}\n").is_err());
        assert!(parse_ledger_text("{\"rc\":0}\n").is_err());
    }
}
