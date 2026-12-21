//! Native port of `tools/sealed_capture_binding.sh` lookup/extract logic
//! (T11.131.6g). **Not on the verdict path.**

use std::fs;
use std::path::Path;

use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::reuse_guard;
use crate::tools::sha256;

fn hex64(value: Option<&J>) -> String {
    let text = match value {
        Some(J::Str(text)) => text.trim().to_lowercase(),
        Some(J::Null) | None => String::new(),
        Some(other) => other.py_str().trim().to_lowercase(),
    };
    if text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
        text
    } else {
        String::new()
    }
}

pub fn lookup(
    task: &str,
    manifest_path: &str,
    query: Option<&str>,
) -> Result<Vec<String>, (i32, String)> {
    if task.is_empty() {
        return Err((2, "sealed-binding: lookup needs --task".to_string()));
    }
    if manifest_path.is_empty() {
        return Err((2, "sealed-binding: lookup needs --manifest".to_string()));
    }
    let raw = fs::read_to_string(manifest_path).map_err(|error| {
        (
            2,
            format!("sealed-binding: cannot read sealed manifest {manifest_path}: {error}"),
        )
    })?;
    if let Err(message) = reuse_guard::refuse_text("sealed_capture_binding manifest", &raw) {
        return Err((2, message));
    }
    let data = py_json::parse(&raw, ParseOptions::relaxed()).map_err(|error| {
        (
            2,
            format!("sealed-binding: cannot read sealed manifest {manifest_path}: {error:?}"),
        )
    })?;
    let tasks = data.get("tasks").and_then(J::as_arr).ok_or_else(|| {
        (
            2,
            format!("sealed-binding: {manifest_path} has no tasks array"),
        )
    })?;
    let entry = tasks
        .iter()
        .find(|candidate| candidate.get("task").and_then(J::as_str) == Some(task))
        .ok_or_else(|| {
            (
                4,
                format!("sealed-binding: no sealed manifest entry for {task} in {manifest_path}"),
            )
        })?;
    let object_sha = hex64(entry.get("object_sha256"));
    let statement_sha = hex64(entry.get("statement_sha256"));
    if object_sha.is_empty() || statement_sha.is_empty() {
        return Err((
            4,
            format!("sealed-binding: sealed manifest entry for {task} carries no digest"),
        ));
    }
    let query = query.unwrap_or("");
    if !query.is_empty() {
        let bytes = fs::read(query).map_err(|error| {
            (
                2,
                format!("sealed-binding: cannot read query {query}: {error}"),
            )
        })?;
        let actual = sha256::hex(&bytes);
        if actual != statement_sha {
            return Err((
                4,
                format!(
                    "sealed-binding: query sha256 {actual} does not match the sealed query {statement_sha}"
                ),
            ));
        }
    }
    let mut out = vec![
        "expected_source=manifest".to_string(),
        "derive_expected=1".to_string(),
        format!("object_sha256={object_sha}"),
        format!("statement_sha256={statement_sha}"),
        format!(
            "object_path={}",
            entry.get("object_path").and_then(J::as_str).unwrap_or("")
        ),
    ];
    if !query.is_empty() {
        out.push("query_verified=yes".to_string());
    }
    Ok(out)
}

pub fn extract(transcript_path: &str) -> Result<String, (i32, String)> {
    if transcript_path.is_empty() {
        return Err((2, "sealed-binding: extract needs --transcript".to_string()));
    }
    if !Path::new(transcript_path).is_file() {
        return Err((
            2,
            format!("sealed-binding: transcript not found: {transcript_path}"),
        ));
    }
    let text = fs::read(transcript_path).map_err(|error| {
        (
            2,
            format!("sealed-binding: cannot read transcript {transcript_path}: {error}"),
        )
    })?;
    let text = String::from_utf8_lossy(&text).into_owned();
    if let Err(message) = reuse_guard::refuse_text("sealed_capture_binding transcript", &text) {
        return Err((2, message));
    }
    let mut found: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix("===EXPECTED=== ") {
            if rest.len() == 64 && rest.bytes().all(|b| b.is_ascii_hexdigit()) {
                let value = rest.to_lowercase();
                if !found.contains(&value) {
                    found.push(value);
                }
            }
        }
    }
    if found.len() != 1 {
        return Err((
            4,
            format!(
                "sealed-binding: expected exactly one ===EXPECTED=== digest, found {}",
                found.len()
            ),
        ));
    }
    Ok(found.remove(0))
}

fn usage(code: i32) -> i32 {
    if code == 0 {
        println!("usage: sealed_capture_binding {{lookup,extract}} ...");
    }
    code
}

pub fn run_cli(argv: &[String]) -> i32 {
    if argv.is_empty() {
        eprintln!("sealed-binding: missing mode");
        return usage(2);
    }
    let mode = argv[0].as_str();
    let mut task = String::new();
    let mut manifest = String::new();
    let mut query = String::new();
    let mut transcript = String::new();
    let mut i = 1usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--task" | "--manifest" | "--query" | "--transcript" => {
                let key = argv[i].as_str();
                if i + 1 >= argv.len() {
                    eprintln!("sealed-binding: unknown argument {key}");
                    return 2;
                }
                let value = argv[i + 1].clone();
                match key {
                    "--task" => task = value,
                    "--manifest" => manifest = value,
                    "--query" => query = value,
                    "--transcript" => transcript = value,
                    _ => {}
                }
                i += 2;
            }
            "-h" | "--help" => return usage(0),
            other => {
                eprintln!("sealed-binding: unknown argument {other}");
                return 2;
            }
        }
    }
    match mode {
        "lookup" => match lookup(
            &task,
            &manifest,
            if query.is_empty() { None } else { Some(&query) },
        ) {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                0
            }
            Err((code, message)) => {
                eprintln!("{message}");
                code
            }
        },
        "extract" => match extract(&transcript) {
            Ok(digest) => {
                println!("{digest}");
                0
            }
            Err((code, message)) => {
                eprintln!("{message}");
                code
            }
        },
        other => {
            eprintln!("sealed-binding: unknown mode '{other}' (lookup, extract)");
            2
        }
    }
}
