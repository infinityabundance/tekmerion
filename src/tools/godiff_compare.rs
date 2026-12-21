//! Native port of `research/specs/godiff/compare.py` (T11.131.7i).
//!
//! Compares the Go harness's JSONL replies against the committed native oracle
//! model. Deterministic per-case in file order; no shared random stream and no
//! Python runtime. **Not a proof and not on the verdict path.**

use std::fs;
use std::path::Path;

use crate::tools::big_math::BigInt;
use crate::tools::go_addmulvvw_oracle as oracle;
use crate::tools::py_json::{self, ParseOptions, J};

fn parse_hex_big(text: &str) -> Result<BigInt, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format!("invalid hex literal {text:?}"));
    }
    let (negative, rest) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };
    let rest = if let Some(rest) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        rest
    } else {
        rest
    };
    let mut value = BigInt::zero();
    let mut saw_digit = false;
    let mut previous_underscore = false;
    for ch in rest.chars() {
        if ch == '_' {
            if !saw_digit || previous_underscore {
                return Err(format!("invalid hex literal {text:?}"));
            }
            previous_underscore = true;
            continue;
        }
        previous_underscore = false;
        let digit = match ch.to_digit(16) {
            Some(d) => d,
            None => return Err(format!("invalid hex literal {text:?}")),
        };
        value = value.shl(4).add(&BigInt::from_i64(digit as i64));
        saw_digit = true;
    }
    if !saw_digit || previous_underscore {
        return Err(format!("invalid hex literal {text:?}"));
    }
    Ok(if negative { value.neg() } else { value })
}

fn parse_hex_u64(text: &str) -> Result<u64, String> {
    let value = parse_hex_big(text)?;
    if value.is_negative() {
        return Err(format!("negative operand {text:?}"));
    }
    value
        .to_u64()
        .ok_or_else(|| format!("hex operand {text:?} does not fit 64 bits"))
}

fn parse_hex_list(value: &J) -> Result<Vec<u64>, String> {
    let items = value
        .as_arr()
        .ok_or_else(|| "expected a JSON array of hex strings".to_string())?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| "expected a hex string element".to_string())?;
        out.push(parse_hex_u64(text)?);
    }
    Ok(out)
}

fn require_str<'a>(value: &'a J, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(J::as_str)
        .ok_or_else(|| format!("missing string field {key:?}"))
}

fn require_arr<'a>(value: &'a J, key: &str) -> Result<&'a J, String> {
    value
        .get(key)
        .ok_or_else(|| format!("missing field {key:?}"))
}

fn read_jsonl(path: &Path) -> Result<Vec<J>, String> {
    if let Some(reason) = py_json::guard_path_reason(path) {
        return Err(format!(
            "refusing forbidden path {} ({reason})",
            path.display()
        ));
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let mut out = Vec::new();
    for line in text.lines() {
        let value = py_json::parse(line, ParseOptions::relaxed())
            .map_err(|error| format!("{}: invalid JSON line: {error:?}", path.display()))?;
        out.push(value);
    }
    Ok(out)
}

fn parse_cases(cases_path: &Path) -> Result<Vec<J>, String> {
    read_jsonl(cases_path)
}

fn parse_results(results_path: &Path) -> Result<Vec<J>, String> {
    read_jsonl(results_path)
}

pub fn compare_files(cases_path: &Path, results_path: &Path) -> Result<i32, String> {
    let cases = parse_cases(cases_path)?;
    let results = parse_results(results_path)?;
    if cases.len() != results.len() {
        return Err(format!(
            "length mismatch: {} cases, {} results",
            cases.len(),
            results.len()
        ));
    }
    let mut bad = 0usize;
    for (case, got) in cases.iter().zip(results.iter()) {
        let n = case
            .get("n")
            .and_then(J::as_i64)
            .ok_or_else(|| "missing integer field \"n\"".to_string())?;
        if n < 0 {
            return Err(format!("negative width n={n}"));
        }
        let n = n as usize;
        let kind = require_str(case, "kind")?;
        let (z, c) = match kind {
            "addmulvvw" => oracle::check_addmulvvw(
                64,
                n,
                &parse_hex_list(require_arr(case, "x")?)?,
                parse_hex_u64(require_str(case, "y")?)?,
                &parse_hex_list(require_arr(case, "z")?)?,
            ),
            "addvv" => oracle::check_addvv(
                64,
                n,
                &parse_hex_list(require_arr(case, "x")?)?,
                &parse_hex_list(require_arr(case, "y")?)?,
            ),
            "muladdvww" => oracle::check_muladdvww(
                64,
                n,
                &parse_hex_list(require_arr(case, "x")?)?,
                parse_hex_u64(require_str(case, "y")?)?,
                parse_hex_u64(require_str(case, "r")?)?,
            ),
            "addmulvvww" => oracle::check_addmulvvww(
                64,
                n,
                &parse_hex_list(require_arr(case, "x")?)?,
                parse_hex_u64(require_str(case, "m")?)?,
                &parse_hex_list(require_arr(case, "y")?)?,
                parse_hex_u64(require_str(case, "a")?)?,
            ),
            other => {
                return Err(format!("unknown kind {other}"));
            }
        }
        .map_err(|error| format!("oracle assertion failed for {kind}: {error}"))?;
        let got_z = parse_hex_list(require_arr(got, "z")?)?;
        let got_c = parse_hex_u64(require_str(got, "c")?)?;
        if got_z != z || got_c != c {
            bad += 1;
            if bad <= 10 {
                println!("MISMATCH {} {} {}", kind, case.py_repr(), got.py_repr());
            }
        }
    }
    println!("differential_cases {} mismatches {}", cases.len(), bad);
    Ok(if bad != 0 { 1 } else { 0 })
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.len() != 2 {
        eprintln!("usage: compare.py CASES RESULTS");
        return 1;
    }
    match compare_files(Path::new(&argv[0]), Path::new(&argv[1])) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}
