//! Native port of `research/experiments/xcii678/classify_reserve.py`
//! (T11.131.6b). Static classification from public query shape alone; never
//! opens a proof path. **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const CLASS_FIXED_WIDTH_X86_DEMONT: &str = "fixed_width_x86_demont_inverse_mod";
pub const CLASS_FORWARD_MONT: &str = "forward_montgomery_conversion";
pub const CLASS_CONSTANT_CMUL: &str = "constant_multiply_mod";
pub const CLASS_VARLEN_MONTREDC: &str = "variable_length_montgomery_reduction";
pub const CLASS_MODINV: &str = "modular_inverse";
pub const CLASS_CURVE: &str = "curve_group_point_scalar";
pub const CLASS_PQ_MLKEM: &str = "post_quantum_mlkem";
pub const CLASS_PQ_MLDSA: &str = "post_quantum_mldsa";
pub const CLASS_OTHER: &str = "other_unrecognised";

pub const ALL_CLASSES: [&str; 9] = [
    CLASS_FIXED_WIDTH_X86_DEMONT,
    CLASS_FORWARD_MONT,
    CLASS_CONSTANT_CMUL,
    CLASS_VARLEN_MONTREDC,
    CLASS_MODINV,
    CLASS_CURVE,
    CLASS_PQ_MLKEM,
    CLASS_PQ_MLDSA,
    CLASS_OTHER,
];

pub const MAX_TARGETS: usize = 4;
pub const SELECTION_RULE: &str = "Among active reserve ids classified in-scope for a frozen constructor by public query shape alone, take all sorted by task id, up to 4 targets; if none, do not spend.";

fn guard_path(path: &Path) -> Result<(), String> {
    let normalized = path.to_string_lossy().replace('\\', "/");
    if normalized.contains("/proofs/")
        || normalized.ends_with(".ml")
        || normalized.contains("/.bench/s2n-bignum")
    {
        return Err(format!(
            "classify_reserve: forbidden path open: {normalized}"
        ));
    }
    Ok(())
}

fn read_guarded(path: &Path) -> Result<Vec<u8>, String> {
    guard_path(path)?;
    fs::read(path).map_err(|error| format!("{error}"))
}

pub fn classify_query(arch: &str, query: &str) -> Result<(String, String), String> {
    let re_demont = Regex::new(
        r"inverse_mod\s+(p_\d+)\s*\(\s*2\s+EXP\s+(\d+)\s*\)\s*\*\s*a\s*\)\s*MOD\s+(p_\d+)",
    )?;
    let re_words = Regex::new(r"bignum_from_memory\s*\(\s*z\s*,\s*(\d+)\s*\)")?;
    if let Some(m) = re_demont.find(query) {
        let p_mod = m.group(query, 1).unwrap_or("").to_string();
        let exponent: u64 = m.group(query, 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        let p_out = m.group(query, 3).unwrap_or("").to_string();
        let words = re_words
            .find(query)
            .and_then(|wm| wm.group(query, 1))
            .and_then(|s| s.parse::<u64>().ok());
        let expected = words.map(|w| 64 * w);
        if p_mod == p_out && words.is_some() && Some(exponent) == expected {
            if arch == "x86" {
                return Ok((
                    CLASS_FIXED_WIDTH_X86_DEMONT.to_string(),
                    format!(
                        "x86 fixed-width de-Montgomery shape (inverse_mod {p_mod} (2 EXP {exponent}) * a) MOD {p_out} at word count L={}, exponent 64*L={}; matches the registered fixed-width MontgomeryReduction constructor",
                        words.unwrap(),
                        expected.unwrap()
                    ),
                ));
            }
            return Ok((
                CLASS_FIXED_WIDTH_X86_DEMONT.to_string(),
                "de-Montgomery inverse_mod shape but arch is not x86; the registered fixed-width constructor is x86-only, so out of scope".to_string(),
            ));
        }
        return Ok((
            CLASS_OTHER.to_string(),
            format!(
                "inverse_mod shape but modulus/exponent/word count disagree (p={p_mod}, out={p_out}, exponent={exponent}, words={})",
                words.map(|w| w.to_string()).unwrap_or_else(|| "None".into())
            ),
        ));
    }
    let re_forward = Regex::new(r"\(\s*2\s+EXP\s+\d+\s*\*\s*[a-z][a-z0-9_]*\s*\)\s*MOD\s+p_\d+")?;
    if re_forward.is_match(query) {
        return Ok((
            CLASS_FORWARD_MONT.to_string(),
            "forward Montgomery conversion shape (2 EXP N * a) MOD p; no frozen tomont constructor — out of scope".to_string(),
        ));
    }
    let re_cmul = Regex::new(r"\(\s*val\s+c\s*\*\s*[a-z][a-z0-9_]*\s*\)\s*MOD\s+p_\d+")?;
    if re_cmul.is_match(query) {
        return Ok((
            CLASS_CONSTANT_CMUL.to_string(),
            "constant multiply-mod shape (val c * a) MOD p; the cmul route is not a frozen fixed-width de-Montgomery constructor — out of scope".to_string(),
        ));
    }
    let re_varlen = Regex::new(r"2\s+EXP\s*\(\s*64\s*\*\s*val\s+k\s*\)")?;
    if re_varlen.is_match(query)
        || (query.contains("val k")
            && query.contains("MOD")
            && query.to_uppercase().contains("EMONTREDC"))
    {
        return Ok((
            CLASS_VARLEN_MONTREDC.to_string(),
            "variable-length Montgomery reduction shape (val k / 2 EXP (64 * val k)); no frozen variable-length constructor — out of scope".to_string(),
        ));
    }
    let re_modinv = Regex::new(r"coprime\s*\(\s*a\s*,\s*b\s*\)")?;
    if re_modinv.is_match(query) {
        return Ok((
            CLASS_MODINV.to_string(),
            "modular inverse shape (coprime(a,b) and a*z == 1 mod b); no frozen modular-inverse constructor — out of scope".to_string(),
        ));
    }
    let re_curve = Regex::new(
        r"\b(group_mul|group_pow|group_carrier|represents_p\d+|represents2_p\d+|affinepoint_p\d+|affinepointz_p\d+)\b",
    )?;
    if re_curve.is_match(query) {
        return Ok((
            CLASS_CURVE.to_string(),
            "curve group/point/scalar operation shape (group_mul/group_pow/represents_pN); no frozen curve constructor — out of scope".to_string(),
        ));
    }
    let low = query.to_lowercase();
    if low.contains("mldsa") {
        return Ok((
            CLASS_PQ_MLDSA.to_string(),
            "post-quantum ML-DSA shape (NTT/reduce/pointwise-accumulate); no frozen lattice constructor — out of scope".to_string(),
        ));
    }
    if low.contains("mlkem") || low.contains("num_of_wordlist") {
        return Ok((
            CLASS_PQ_MLKEM.to_string(),
            "post-quantum ML-KEM shape (NTT/basemul/tobytes/unpack/wordlist); no frozen lattice constructor — out of scope".to_string(),
        ));
    }
    Ok((
        CLASS_OTHER.to_string(),
        "public query shape not recognised by any registered frozen constructor".to_string(),
    ))
}

fn excerpt_for(query: &str, m_start: usize, m_end: usize) -> String {
    let start = match query[..m_start].rfind('\n') {
        Some(pos) => pos + 1,
        None => 0,
    };
    let end = match query[m_end..].find('\n') {
        Some(rel) => m_end + rel,
        None => query.len(),
    };
    query[start..end].trim().to_string()
}

/// Parse only wanted top-level entries from a JSON object while validating the
/// whole document, so the 43.8 MB problems dataset need not be materialised.
fn parse_problems_selected(
    text: &str,
    wanted: &std::collections::BTreeSet<String>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let bytes = text.as_bytes();
    struct Scanner<'a> {
        text: &'a str,
        bytes: &'a [u8],
        pos: usize,
        wanted: &'a std::collections::BTreeSet<String>,
        out: std::collections::BTreeMap<String, String>,
    }
    impl<'a> Scanner<'a> {
        fn ws(&mut self) {
            while self.pos < self.bytes.len()
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
            {
                self.pos += 1;
            }
        }
        fn expect(&mut self, byte: u8) -> Result<(), String> {
            self.ws();
            if self.bytes.get(self.pos).copied() == Some(byte) {
                self.pos += 1;
                Ok(())
            } else {
                Err(format!("invalid JSON at byte {}", self.pos))
            }
        }
        fn parse_string(&mut self) -> Result<String, String> {
            self.expect(b'"')?;
            let start = self.pos;
            let mut escaped = false;
            while self.pos < self.bytes.len() {
                let b = self.bytes[self.pos];
                if escaped {
                    escaped = false;
                    self.pos += 1;
                    continue;
                }
                if b == b'\\' {
                    escaped = true;
                    self.pos += 1;
                    continue;
                }
                if b == b'"' {
                    let raw = &self.text[start..self.pos];
                    self.pos += 1;
                    return parse_json_string(raw);
                }
                self.pos += 1;
            }
            Err("unterminated string".to_string())
        }
        fn skip_value(&mut self, depth: usize) -> Result<(), String> {
            if depth > 256 {
                return Err("JSON nesting too deep".to_string());
            }
            self.ws();
            match self.bytes.get(self.pos).copied() {
                Some(b'"') => {
                    self.parse_string()?;
                    Ok(())
                }
                Some(b'{') => {
                    self.pos += 1;
                    self.ws();
                    if self.bytes.get(self.pos) == Some(&b'}') {
                        self.pos += 1;
                        return Ok(());
                    }
                    loop {
                        self.ws();
                        self.parse_string()?;
                        self.expect(b':')?;
                        self.skip_value(depth + 1)?;
                        self.ws();
                        match self.bytes.get(self.pos).copied() {
                            Some(b',') => self.pos += 1,
                            Some(b'}') => {
                                self.pos += 1;
                                return Ok(());
                            }
                            _ => return Err(format!("invalid JSON at byte {}", self.pos)),
                        }
                    }
                }
                Some(b'[') => {
                    self.pos += 1;
                    self.ws();
                    if self.bytes.get(self.pos) == Some(&b']') {
                        self.pos += 1;
                        return Ok(());
                    }
                    loop {
                        self.skip_value(depth + 1)?;
                        self.ws();
                        match self.bytes.get(self.pos).copied() {
                            Some(b',') => self.pos += 1,
                            Some(b']') => {
                                self.pos += 1;
                                return Ok(());
                            }
                            _ => return Err(format!("invalid JSON at byte {}", self.pos)),
                        }
                    }
                }
                Some(b't') => {
                    if self.text[self.pos..].starts_with("true") {
                        self.pos += 4;
                        Ok(())
                    } else {
                        Err(format!("invalid JSON at byte {}", self.pos))
                    }
                }
                Some(b'f') => {
                    if self.text[self.pos..].starts_with("false") {
                        self.pos += 5;
                        Ok(())
                    } else {
                        Err(format!("invalid JSON at byte {}", self.pos))
                    }
                }
                Some(b'n') => {
                    if self.text[self.pos..].starts_with("null") {
                        self.pos += 4;
                        Ok(())
                    } else {
                        Err(format!("invalid JSON at byte {}", self.pos))
                    }
                }
                Some(_) => {
                    let start = self.pos;
                    while self.pos < self.bytes.len()
                        && matches!(
                            self.bytes[self.pos],
                            b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
                        )
                    {
                        self.pos += 1;
                    }
                    if self.pos == start {
                        return Err(format!("invalid JSON at byte {}", self.pos));
                    }
                    let raw = &self.text[start..self.pos];
                    raw.parse::<f64>()
                        .map_err(|_| format!("invalid JSON number: {raw}"))?;
                    Ok(())
                }
                None => Err("unexpected end of JSON".to_string()),
            }
        }
        fn parse_entry(&mut self) -> Result<(), String> {
            self.expect(b'{')?;
            self.ws();
            if self.bytes.get(self.pos) == Some(&b'}') {
                self.pos += 1;
                return Ok(());
            }
            loop {
                self.ws();
                let key = self.parse_string()?;
                self.expect(b':')?;
                let value_start = self.pos;
                if self.wanted.contains(&key) {
                    self.ws();

                    let mut found: Option<String> = None;
                    if self.bytes.get(self.pos) == Some(&b'{') {
                        self.pos += 1;
                        self.ws();
                        if self.bytes.get(self.pos) == Some(&b'}') {
                            self.pos += 1;
                        } else {
                            loop {
                                self.ws();
                                let field = self.parse_string()?;
                                self.expect(b':')?;
                                if field == "query" {
                                    self.ws();
                                    if self.bytes.get(self.pos) == Some(&b'"') {
                                        let s = self.parse_string()?;
                                        found = Some(s);
                                    } else {
                                        self.skip_value(1)?;
                                    }
                                } else {
                                    self.skip_value(1)?;
                                }
                                self.ws();
                                match self.bytes.get(self.pos).copied() {
                                    Some(b',') => self.pos += 1,
                                    Some(b'}') => {
                                        self.pos += 1;
                                        break;
                                    }
                                    _ => return Err(format!("invalid JSON at byte {}", self.pos)),
                                }
                            }
                        }
                    } else {
                        self.skip_value(1)?;
                    }
                    if let Some(q) = found {
                        self.out.insert(key, q);
                    }
                } else {
                    self.skip_value(1)?;
                }
                let _ = value_start;

                self.ws();
                match self.bytes.get(self.pos).copied() {
                    Some(b',') => self.pos += 1,
                    Some(b'}') => {
                        self.pos += 1;
                        return Ok(());
                    }
                    _ => return Err(format!("invalid JSON at byte {}", self.pos)),
                }
            }
        }
    }
    fn parse_json_string(raw: &str) -> Result<String, String> {
        let quoted = format!("\"{raw}\"");
        let doc = crate::tools::json::parse_exact(quoted.as_bytes())?;
        match doc {
            crate::tools::json::Json::Str(s) => Ok(s),
            _ => Err("invalid JSON string".to_string()),
        }
    }
    let mut scanner = Scanner {
        text,
        bytes,
        pos: 0,
        wanted,
        out: std::collections::BTreeMap::new(),
    };
    scanner.ws();
    let root_is_object = scanner.bytes.get(scanner.pos).copied() == Some(b'{');
    if !root_is_object {
        return Err("problems.json is not a JSON object".to_string());
    }
    scanner.parse_entry()?;
    scanner.ws();
    if scanner.pos != scanner.bytes.len() {
        return Err(format!("trailing JSON bytes at {}", scanner.pos));
    }
    Ok(scanner.out)
}

pub fn build_classification(
    root: &Path,
    reserve_path: &Path,
    reserve_record_path: Option<&str>,
) -> Result<PValue, String> {
    let reserve_raw = read_guarded(reserve_path)?;
    let reserve = crate::tools::json::parse_exact(reserve_raw.as_slice())
        .map(|doc| PValue::from_json(&doc))
        .map_err(|e| format!("reserve JSON error: {e}"))?;
    let tasks: Vec<String> = reserve
        .get("tasks")
        .and_then(PValue::as_arr)
        .ok_or_else(|| "reserve tasks missing".to_string())?
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();
    let mut sorted_tasks = tasks.clone();
    sorted_tasks.sort();
    if tasks != sorted_tasks {
        return Err("reserve task list is not sorted".to_string());
    }
    let record_path = match reserve_record_path {
        Some(p) => p.to_string(),
        None => {
            let rel = crate::tools::gov_util::realpath_py(reserve_path);
            let root_real = crate::tools::gov_util::realpath_py(root);
            match rel.strip_prefix(&root_real) {
                Ok(r) => r.to_string_lossy().replace('\\', "/"),
                Err(_) => reserve_path.to_string_lossy().into_owned(),
            }
        }
    };
    let coverage_path = root.join("research/axis-a/coverage.csv");
    let coverage_raw = read_guarded(&coverage_path)?;
    let coverage_text = String::from_utf8_lossy(&coverage_raw).into_owned();
    let coverage_rows = csv::parse_dicts(&coverage_text)?;
    let mut coverage: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, String>,
    > = std::collections::BTreeMap::new();
    for row in coverage_rows {
        if let Some(task) = row.get("task") {
            coverage.insert(task.clone(), row);
        }
    }
    let problems_path = root.join(".bench/problems.json");
    let problems_raw = read_guarded(&problems_path)?;
    let problems_text = std::str::from_utf8(&problems_raw)
        .map_err(|_| "problems.json is not valid UTF-8".to_string())?;
    let wanted: std::collections::BTreeSet<String> = tasks.iter().cloned().collect();
    let queries = parse_problems_selected(problems_text, &wanted)?;

    let mut rows: Vec<PValue> = Vec::new();
    for task in &tasks {
        let meta = coverage
            .get(task)
            .ok_or_else(|| format!("coverage metadata missing for {task}"))?;
        let query = queries
            .get(task)
            .ok_or_else(|| format!("public query missing in problems.json for {task}"))?;
        let arch = meta.get("arch").cloned().unwrap_or_default();
        let (shape_class, reason) = classify_query(&arch, query)?;
        let in_scope = shape_class == CLASS_FIXED_WIDTH_X86_DEMONT && arch == "x86";
        let mut excerpt = String::new();
        let re_demont = Regex::new(
            r"inverse_mod\s+(p_\d+)\s*\(\s*2\s+EXP\s+(\d+)\s*\)\s*\*\s*a\s*\)\s*MOD\s+(p_\d+)",
        )?;
        if let Some(m) = re_demont.find(query) {
            excerpt = excerpt_for(query, m.start, m.end);
        } else {
            let patterns = [
                r"\(\s*2\s+EXP\s+\d+\s*\*\s*[a-z][a-z0-9_]*\s*\)\s*MOD\s+p_\d+",
                r"\(\s*val\s+c\s*\*\s*[a-z][a-z0-9_]*\s*\)\s*MOD\s+p_\d+",
                r"2\s+EXP\s*\(\s*64\s*\*\s*val\s+k\s*\)",
                r"coprime\s*\(\s*a\s*,\s*b\s*\)",
                r"\b(group_mul|group_pow|group_carrier|represents_p\d+|represents2_p\d+|affinepoint_p\d+|affinepointz_p\d+)\b",
            ];
            for pattern in patterns {
                let re = Regex::new(pattern)?;
                if let Some(found) = re.find(query) {
                    excerpt = excerpt_for(query, found.start, found.end);
                    break;
                }
            }
        }
        let query_bytes = query.as_bytes();
        rows.push(PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str(arch)),
            (
                "op",
                PValue::str(meta.get("op").cloned().unwrap_or_default()),
            ),
            (
                "family",
                PValue::str(meta.get("family").cloned().unwrap_or_default()),
            ),
            ("query_shape_class", PValue::str(shape_class)),
            ("in_scope", PValue::Bool(in_scope)),
            ("reason", PValue::str(reason)),
            ("query_sha256", PValue::str(sha256::hex(query_bytes))),
            ("query_bytes", PValue::int(query_bytes.len() as i64)),
            ("query_excerpt", PValue::str(excerpt.clone())),
            (
                "query_excerpt_sha256",
                PValue::str(sha256::hex(excerpt.as_bytes())),
            ),
        ]));
    }
    let mut counts_by_class: std::collections::BTreeMap<String, i64> =
        std::collections::BTreeMap::new();
    for row in &rows {
        let class = row.get_str("query_shape_class").unwrap_or("").to_string();
        *counts_by_class.entry(class).or_insert(0) += 1;
    }
    let mut in_scope_ids: Vec<String> = rows
        .iter()
        .filter(|row| row.get_bool("in_scope") == Some(true))
        .filter_map(|row| row.get_str("task").map(|s| s.to_string()))
        .collect();
    in_scope_ids.sort();
    let selected_ids: Vec<String> = in_scope_ids.iter().take(MAX_TARGETS).cloned().collect();
    let mut by_class_members: Vec<(String, PValue)> = counts_by_class
        .iter()
        .map(|(k, v)| (k.clone(), PValue::int(*v)))
        .collect();
    by_class_members.sort_by(|a, b| a.0.cmp(&b.0));
    let reserve_size = reserve.get("size").cloned().unwrap_or(PValue::Null);
    let reserve_sha = reserve.get("sha256").cloned().unwrap_or(PValue::Null);
    let document = PValue::obj(vec![
        (
            "schema",
            PValue::str("tekmerion.xcii678.reserve-classification/v1"),
        ),
        (
            "generated_by",
            PValue::str("research/experiments/xcii678/classify_reserve.py"),
        ),
        (
            "method",
            PValue::str(
                "Static classification from public query shape alone: active reserve ids from research/axis-a/sealed-reserve.json, metadata (arch, op, family) from research/axis-a/coverage.csv, and public statements from the 'query' field of .bench/problems.json. No human proof file was opened or read; no emission/guard/emit tool was invoked.",
            ),
        ),
        (
            "reserve",
            PValue::obj(vec![
                ("path", PValue::str(record_path)),
                ("file_sha256", PValue::str(sha256::hex(&reserve_raw))),
                ("size", reserve_size),
                ("task_list_sha256", reserve_sha),
            ]),
        ),
        (
            "problems",
            PValue::obj(vec![
                ("path", PValue::str(".bench/problems.json")),
                ("file_sha256", PValue::str(sha256::hex(&problems_raw))),
            ]),
        ),
        (
            "coverage",
            PValue::obj(vec![
                ("path", PValue::str("research/axis-a/coverage.csv")),
                ("file_sha256", PValue::str(sha256::hex(&coverage_raw))),
            ]),
        ),
        (
            "classes",
            PValue::Arr(
                ALL_CLASSES
                    .iter()
                    .map(|c| PValue::str(*c))
                    .collect(),
            ),
        ),
        (
            "in_scope_classes",
            PValue::Arr(vec![PValue::str(CLASS_FIXED_WIDTH_X86_DEMONT)]),
        ),
        (
            "counts",
            PValue::obj(vec![
                ("total", PValue::int(rows.len() as i64)),
                ("in_scope", PValue::int(in_scope_ids.len() as i64)),
                (
                    "out_of_scope",
                    PValue::int((rows.len() - in_scope_ids.len()) as i64),
                ),
                ("by_class", PValue::Obj(by_class_members)),
            ]),
        ),
        ("selection_rule", PValue::str(SELECTION_RULE)),
        ("max_targets", PValue::int(MAX_TARGETS as i64)),
        (
            "in_scope_ids_sorted",
            PValue::Arr(in_scope_ids.iter().map(|s| PValue::str(s.clone())).collect()),
        ),
        (
            "selected_ids",
            PValue::Arr(selected_ids.iter().map(|s| PValue::str(s.clone())).collect()),
        ),
        ("rows", PValue::Arr(rows)),
    ]);
    Ok(document)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut write = false;
    let mut out = root.join("research/experiments/xcii678/reserve-classification.json");
    let mut reserve = root.join("research/axis-a/sealed-reserve.json");
    let mut record_reserve_path: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--write" => write = true,
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("classify_reserve: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "--reserve" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("classify_reserve: error: --reserve requires a value");
                    return 2;
                }
                reserve = PathBuf::from(&argv[i]);
            }
            "--record-reserve-path" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("classify_reserve: error: --record-reserve-path requires a value");
                    return 2;
                }
                record_reserve_path = Some(argv[i].clone());
            }
            "-h" | "--help" => {
                println!("usage: classify_reserve [-h] [--write] [--out OUT] [--reserve RESERVE] [--record-reserve-path PATH]");
                return 0;
            }
            other => {
                eprintln!("classify_reserve: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let document = match build_classification(&root, &reserve, record_reserve_path.as_deref()) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&document);
    if write {
        if let Some(parent) = out.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(error) = fs::write(&out, text.as_bytes()) {
            eprintln!("{error}");
            return 1;
        }
        let rel = crate::tools::gov_util::realpath_py(&out);
        let root_real = crate::tools::gov_util::realpath_py(&root);
        match rel.strip_prefix(&root_real) {
            Ok(r) => println!("wrote {}", r.to_string_lossy().replace('\\', "/")),
            Err(_) => {
                eprintln!(
                    "classify_reserve: output outside repository: {}",
                    out.display()
                );
                return 1;
            }
        }
    }
    let counts = document.get("counts");
    let total = counts.and_then(|c| c.get_i64("total")).unwrap_or(0);
    let in_scope = counts.and_then(|c| c.get_i64("in_scope")).unwrap_or(0);
    let out_of_scope = counts.and_then(|c| c.get_i64("out_of_scope")).unwrap_or(0);
    println!("counts total={total} in_scope={in_scope} out_of_scope={out_of_scope}");
    if let Some(by_class) = counts
        .and_then(|c| c.get("by_class"))
        .and_then(PValue::as_obj)
    {
        let mut items: Vec<(&String, &PValue)> = by_class.iter().map(|(k, v)| (k, v)).collect();
        items.sort_by(|a, b| a.0.cmp(b.0));
        for (name, value) in items {
            println!("class {name} count={}", value.as_i64().unwrap_or(0));
        }
    }
    let join_ids = |key: &str| -> String {
        document
            .get(key)
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default()
    };
    println!("in_scope_ids_sorted {}", join_ids("in_scope_ids_sorted"));
    println!("selected_ids {}", join_ids("selected_ids"));
    println!("classification_sha256 {}", sha256::hex(text.as_bytes()));
    0
}
