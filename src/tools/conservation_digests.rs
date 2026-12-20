//! Native port of `tools/conservation_digests.py` (T11.131.7a).
//!
//! Extracts canonical kernel-statement digests for the conservation lemmas
//! from a HOL transcript log and writes/checks `conservation-lemmas.json`.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::tools::ordered_json::{self, OJson};
use crate::tools::sha256;

const LEMMAS: &[&str] = &[
    "MONT_PROLOGUE_FOLD",
    "M5_EQUIVALENCE",
    "OUTER_SHIFT_FOLD",
    "RADIX_FOLD",
];

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn strip_ansi(text: &str) -> String {
    // Remove ESC '[' [0-9;]* 'm'
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            let mut j = i + 2;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b';') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'm' {
                i = j + 1;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn canon(text: &str) -> String {
    let mut out = String::new();
    let mut in_space = false;
    for ch in text.trim().chars() {
        if matches!(ch, ' ' | '\n' | '\t' | '\r') {
            if !out.is_empty() {
                in_space = true;
            }
        } else {
            if in_space {
                out.push(' ');
                in_space = false;
            }
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn entry_matches(block: &str) -> Vec<(usize, String)> {
    let bytes = block.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i] == b'(' && bytes[i + 1] == b'"' {
            let mut j = i + 2;
            if j < bytes.len() && bytes[j].is_ascii_uppercase() {
                j += 1;
                while j < bytes.len()
                    && (bytes[j].is_ascii_uppercase()
                        || bytes[j].is_ascii_digit()
                        || bytes[j] == b'_')
                {
                    j += 1;
                }
                if j + 1 < bytes.len() && bytes[j] == b'"' && bytes[j + 1] == b',' {
                    let name = String::from_utf8_lossy(&bytes[i + 2..j]).into_owned();
                    out.push((i, name));
                    i = j + 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

fn statements_from_list(text: &str) -> Result<BTreeMap<String, String>, String> {
    let marker = "val conservation_theorems";
    let Some(start) = text.find(marker) else {
        return Err("conservation_digests: `conservation_theorems` not found in the log".into());
    };
    let block = &text[start..];
    let entries = entry_matches(block);
    if entries.is_empty() {
        return Err(
            "conservation_digests: no theorem entries after `conservation_theorems`".into(),
        );
    }
    let mut statements = BTreeMap::new();
    for (index, (offset, name)) in entries.iter().enumerate() {
        let end = if index + 1 < entries.len() {
            entries[index + 1].0
        } else {
            let search_from = offset + name.len() + 4;
            if search_from < block.len() {
                block[search_from..]
                    .find(")]")
                    .map(|pos| search_from + pos)
                    .unwrap_or(block.len())
            } else {
                block.len()
            }
        };
        let chunk = &block[*offset..end.min(block.len())];
        let Some((_, after)) = chunk.split_once("|-") else {
            return Err(format!(
                "conservation_digests: {name} has no `|-` statement"
            ));
        };
        let mut statement = after.trim_end().to_string();
        for delimiter in [");", ")]", ";"] {
            if statement.ends_with(delimiter) {
                statement.truncate(statement.len() - delimiter.len());
                break;
            }
        }
        statements.insert(name.clone(), canon(&statement));
    }
    Ok(statements)
}

fn reports_from_log(text: &str) -> BTreeMap<String, (i64, Vec<i64>)> {
    let mut reports = BTreeMap::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let Some((name, rest)) = line.split_once(" hyps=") else {
            continue;
        };
        if name.is_empty()
            || !name.as_bytes()[0].is_ascii_uppercase()
            || !name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            continue;
        }
        let Some((hyps_text, rest)) = rest.split_once(" stamp=[") else {
            continue;
        };
        let Some(stamp_text) = rest.strip_suffix(']') else {
            continue;
        };
        if hyps_text.is_empty() || !hyps_text.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if !stamp_text
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b';' || b == b' ')
        {
            continue;
        }
        let Ok(hyps) = hyps_text.parse::<i64>() else {
            continue;
        };
        let stamp: Vec<i64> = stamp_text
            .split(';')
            .filter(|part| !part.trim().is_empty())
            .filter_map(|part| part.trim().parse::<i64>().ok())
            .collect();
        reports.insert(name.to_string(), (hyps, stamp));
    }
    reports
}

fn py_display(value: Option<&OJson>) -> String {
    match value {
        None | Some(OJson::Null) => "None".to_string(),
        Some(OJson::Str(s)) => s.clone(),
        Some(OJson::Bool(true)) => "True".to_string(),
        Some(OJson::Bool(false)) => "False".to_string(),
        Some(OJson::Int(n)) => n.to_string(),
        Some(OJson::UInt(n)) => n.to_string(),
        Some(OJson::Float(f)) => crate::tools::measurement_util::py_float_repr(*f),
        Some(other) => py_repr(other),
    }
}

fn py_repr(value: &OJson) -> String {
    match value {
        OJson::Null => "None".to_string(),
        OJson::Bool(true) => "True".to_string(),
        OJson::Bool(false) => "False".to_string(),
        OJson::Str(text) => crate::tools::gov_util::py_repr(text),
        OJson::Int(n) => n.to_string(),
        OJson::UInt(n) => n.to_string(),
        OJson::Float(f) => crate::tools::measurement_util::py_float_repr(*f),
        OJson::Arr(items) => format!(
            "[{}]",
            items.iter().map(py_repr).collect::<Vec<_>>().join(", ")
        ),
        OJson::Obj(members) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", crate::tools::gov_util::py_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn ojson_eq(a: &OJson, b: &OJson) -> bool {
    a == b
}

fn build(log_text: &str) -> Result<OJson, String> {
    let text = strip_ansi(log_text);
    let statements = statements_from_list(&text)?;
    let reports = reports_from_log(&text);

    let mut lemmas = Vec::new();
    for name in LEMMAS {
        let Some(statement) = statements.get(*name) else {
            return Err(format!(
                "conservation_digests: {name} is missing from the theorem list"
            ));
        };
        let Some((hyps, stamp)) = reports.get(*name) else {
            return Err(format!(
                "conservation_digests: {name} has no `hyps=`/`stamp=` report line"
            ));
        };
        if *hyps != 0 {
            return Err(format!(
                "conservation_digests: {name} reports hyps={hyps}, expected 0"
            ));
        }
        if stamp != &vec![1i64, 2, 3] {
            let rendered = format!(
                "[{}]",
                stamp
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            return Err(format!(
                "conservation_digests: {name} reports stamp={rendered}, expected [1, 2, 3]"
            ));
        }
        let digest = sha256::hex(statement.as_bytes());
        lemmas.push(OJson::object([
            ("name", OJson::Str((*name).to_string())),
            ("hyps", OJson::Int(*hyps)),
            (
                "stamp",
                OJson::Arr(stamp.iter().map(|n| OJson::Int(*n)).collect()),
            ),
            ("statement_sha256", OJson::Str(digest)),
            ("statement", OJson::Str(statement.clone())),
        ]));
    }

    Ok(OJson::object([
        (
            "schema",
            OJson::Str("tekmerion.conservation-lemmas.v1".to_string()),
        ),
        ("ticket", OJson::Str("T11.65.3".to_string())),
        ("log", OJson::Str(".bench/conservation.log".to_string())),
        (
            "digest_convention",
            OJson::Str(
                "SHA-256 (FIPS 180-4) of the canonical statement: the text after the `|-` turnstile in the kernel's `conservation_theorems` list, with ANSI colour escapes removed and every run of spaces, tabs and newlines collapsed to one space and trimmed (the tools/w1_hol_capture.ml `canon` convention)."
                    .to_string(),
            ),
        ),
        ("lemmas", OJson::Arr(lemmas)),
    ]))
}

fn diff(expected: &OJson, actual: &OJson) -> Vec<String> {
    let mut problems = Vec::new();
    if expected.get("schema") != actual.get("schema") {
        problems.push(format!(
            "schema: json={} log={}",
            py_display(expected.get("schema")),
            py_display(actual.get("schema"))
        ));
    }
    let mut want: BTreeMap<String, &OJson> = BTreeMap::new();
    let mut got: BTreeMap<String, &OJson> = BTreeMap::new();
    if let Some(OJson::Arr(items)) = expected.get("lemmas") {
        for item in items {
            if let Some(name) = item.get("name").and_then(OJson::as_str) {
                want.insert(name.to_string(), item);
            }
        }
    }
    if let Some(OJson::Arr(items)) = actual.get("lemmas") {
        for item in items {
            if let Some(name) = item.get("name").and_then(OJson::as_str) {
                got.insert(name.to_string(), item);
            }
        }
    }
    let mut names: Vec<&String> = want.keys().chain(got.keys()).collect();
    names.sort();
    names.dedup();
    for name in names {
        match (want.get(name), got.get(name)) {
            (None, Some(_)) => {
                problems.push(format!("{name}: present in the log but not in the JSON"))
            }
            (Some(_), None) => {
                problems.push(format!("{name}: present in the JSON but not in the log"))
            }
            (Some(w), Some(g)) => {
                for key in ["hyps", "stamp", "statement_sha256", "statement"] {
                    let wv = w.get(key).unwrap_or(&OJson::Null);
                    let gv = g.get(key).unwrap_or(&OJson::Null);
                    if !ojson_eq(wv, gv) {
                        problems.push(format!(
                            "{name}.{key}: json={} log={}",
                            py_repr(wv),
                            py_repr(gv)
                        ));
                    }
                }
            }
            (None, None) => {}
        }
    }
    problems
}

fn lemma_lines(document: &OJson) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(OJson::Arr(lemmas)) = document.get("lemmas") {
        for lemma in lemmas {
            let name = lemma.get("name").and_then(OJson::as_str).unwrap_or("");
            let hyps = lemma.get("hyps").and_then(OJson::as_i64).unwrap_or(0);
            let stamp = match lemma.get("stamp") {
                Some(OJson::Arr(items)) => format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|i| i.as_i64().unwrap_or(0).to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => "[]".to_string(),
            };
            let digest = lemma
                .get("statement_sha256")
                .and_then(OJson::as_str)
                .unwrap_or("");
            lines.push(format!(
                "  {name} hyps={hyps} stamp={stamp} sha256={digest}"
            ));
        }
    }
    lines
}

const USAGE: &str = "usage: conservation_digests [-h] [--log PATH] [--out PATH] [--check]";

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let mut log_path = root.join(".bench/conservation.log");
    let mut out_path = root.join("research/axis-a/conservation-lemmas.json");
    let mut check = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "--log" | "--out" => {
                let Some(value) = argv.get(i + 1) else {
                    eprintln!("{USAGE}");
                    eprintln!("conservation_digests: error: argument {arg}: expected one argument");
                    return 2;
                };
                if arg == "--log" {
                    log_path = PathBuf::from(value);
                } else {
                    out_path = PathBuf::from(value);
                }
                i += 2;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--log=") {
                    log_path = PathBuf::from(value);
                    i += 1;
                } else if let Some(value) = arg.strip_prefix("--out=") {
                    out_path = PathBuf::from(value);
                    i += 1;
                } else {
                    eprintln!("{USAGE}");
                    eprintln!("conservation_digests: error: unrecognized arguments: {arg}");
                    return 2;
                }
            }
        }
    }
    if !log_path.is_file() {
        eprintln!("conservation_digests: log missing: {}", log_path.display());
        return 2;
    }
    let raw = match fs::read(&log_path) {
        Ok(raw) => raw,
        Err(error) => {
            eprintln!(
                "conservation_digests: cannot read log {}: {error}",
                log_path.display()
            );
            return 2;
        }
    };
    let log_text = String::from_utf8_lossy(&raw).into_owned();
    let generated = match build(&log_text) {
        Ok(document) => document,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    if check {
        if !out_path.is_file() {
            eprintln!(
                "conservation_digests: committed JSON missing: {}",
                out_path.display()
            );
            return 2;
        }
        let bytes = match fs::read(&out_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!(
                    "conservation_digests: cannot read JSON {}: {error}",
                    out_path.display()
                );
                return 2;
            }
        };
        let committed = match ordered_json::parse(&bytes) {
            Ok(value) => value,
            Err(error) => {
                eprintln!(
                    "conservation_digests: invalid JSON {}: {error}",
                    out_path.display()
                );
                return 2;
            }
        };
        let problems = diff(&committed, &generated);
        if !problems.is_empty() {
            eprintln!("conservation_digests: DRIFT");
            for problem in problems {
                eprintln!("  {problem}");
            }
            return 1;
        }
        println!(
            "conservation_digests: OK ({} matches {})",
            out_path.display(),
            log_path.display()
        );
        for line in lemma_lines(&generated) {
            println!("{line}");
        }
        return 0;
    }

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!(
                    "conservation_digests: cannot create {}: {error}",
                    parent.display()
                );
                return 2;
            }
        }
    }
    let mut body = generated.encode_pretty(2, true);
    body.push('\n');
    if let Err(error) = fs::write(&out_path, body.as_bytes()) {
        eprintln!(
            "conservation_digests: cannot write {}: {error}",
            out_path.display()
        );
        return 2;
    }
    println!("conservation_digests: wrote {}", out_path.display());
    for line in lemma_lines(&generated) {
        println!("{line}");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalises_whitespace_and_ansi() {
        assert_eq!(canon("  a\t b\n c  "), "a b c");
        assert_eq!(strip_ansi("\x1b[32mok\x1b[0m"), "ok");
    }
}
