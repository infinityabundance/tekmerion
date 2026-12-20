//! `todo_lint` — enforce TODO split, index freshness and size limit (T11.131.5).
//!
//! Native Rust port of `tools/todo_lint.py`. **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::todo_index::{
    self, parse_markdown, ACTIVE_REL, ARCHIVE_DIR_REL, INDEX_JSON_REL, INDEX_MD_REL, OPEN_DIR_REL,
};

pub const DEFAULT_MAX_BYTES: i64 = 100_000;

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

/// `(?i)Archive-record:\*{0,2}\s*status=done`
fn has_archive_record(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    let mut offset = 0usize;
    while let Some(found) = lower[offset..].find("archive-record:") {
        let mut i = offset + found + "archive-record:".len();
        let bytes = lower.as_bytes();
        let mut stars = 0usize;
        while i < bytes.len() && bytes[i] == b'*' && stars < 2 {
            i += 1;
            stars += 1;
        }
        while i < bytes.len() {
            let ch = lower[i..].chars().next().unwrap();
            if ch.is_whitespace() {
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        if lower[i..].starts_with("status=done") {
            return true;
        }
        offset += found + 1;
    }
    false
}

fn has_receipt_field(raw: &str) -> bool {
    contains_ci(raw, "receipt/evidence=")
}

fn md_files(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .map(|read| {
            read.filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .map(|ext| ext == "md")
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    paths.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    paths
}

pub fn check(root: &Path, max_bytes: i64) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let todo = root.join(ACTIVE_REL);
    if !todo.is_file() {
        return vec!["TODO.md is missing".to_string()];
    }
    let data = match fs::read(&todo) {
        Ok(bytes) => bytes,
        Err(_) => return vec!["TODO.md is missing".to_string()],
    };
    if data.len() as i64 > max_bytes {
        problems.push(format!(
            "TODO.md is {} bytes, above the {max_bytes}-byte limit",
            data.len()
        ));
    }
    let text = String::from_utf8_lossy(&data).into_owned();
    let parsed = parse_markdown(&text, "");
    let done = parsed
        .sections
        .iter()
        .flat_map(|section| section.items.iter())
        .filter(|item| item.status == "done")
        .count();
    if done > 0 {
        problems.push(format!(
            "TODO.md contains {done} done item(s); move them to archive"
        ));
    }

    problems.extend(todo_index::check_outputs(root));

    let archive_dir = root.join(ARCHIVE_DIR_REL);
    if !archive_dir.is_dir() {
        problems.push(format!("{ARCHIVE_DIR_REL} is missing"));
    } else {
        for path in md_files(&archive_dir) {
            if path.file_name().and_then(|s| s.to_str()) == Some("00-original-preamble.md") {
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap_or_default();
            let archive = parse_markdown(&text, "");
            for section in &archive.sections {
                for item in &section.items {
                    if item.status != "done" {
                        problems.push(format!(
                            "{} contains non-done item in archive",
                            relative_to(root, &path)
                        ));
                    }
                    let raw = &item.raw;
                    if !has_archive_record(raw) {
                        problems.push(format!(
                            "{} item missing Archive-record line",
                            relative_to(root, &path)
                        ));
                    }
                    if !has_receipt_field(raw) {
                        problems.push(format!(
                            "{} item missing receipt/evidence field",
                            relative_to(root, &path)
                        ));
                    }
                }
            }
        }
    }

    let (doc, _) = todo_index::build_index(root);
    let mut known_sources = std::collections::BTreeSet::new();
    let active_path = root.join(ACTIVE_REL);
    if active_path.is_file() {
        known_sources.insert(relative_to(root, &active_path));
    }
    for directory in [root.join(OPEN_DIR_REL), root.join(ARCHIVE_DIR_REL)] {
        if directory.is_dir() {
            for path in md_files(&directory) {
                if path.file_name().and_then(|s| s.to_str()) == Some("00-original-preamble.md") {
                    continue;
                }
                known_sources.insert(relative_to(root, &path));
            }
        }
    }
    let mut indexed_sources = std::collections::BTreeSet::new();
    if let Some(entries) = doc.get_array("entries") {
        for entry in entries {
            if let Some(source) = entry.get_str("source") {
                indexed_sources.insert(source.to_string());
            }
        }
    }
    let missing_sources: Vec<String> = known_sources
        .difference(&indexed_sources)
        .cloned()
        .collect();
    if !missing_sources.is_empty() {
        problems.push(format!(
            "source files absent from index (no items?): {}",
            missing_sources
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if doc
        .get("counts")
        .and_then(|counts| counts.get_i64("total"))
        .unwrap_or(0)
        == 0
    {
        problems.push("index has zero items".to_string());
    }
    if !root.join(INDEX_JSON_REL).is_file() {
        problems.push(format!("{INDEX_JSON_REL} is missing"));
    }
    if !root.join(INDEX_MD_REL).is_file() {
        problems.push(format!("{INDEX_MD_REL} is missing"));
    }
    problems
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut root = default_root();
    let mut max_bytes = DEFAULT_MAX_BYTES;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                if i + 1 >= args.len() {
                    eprintln!("todo_lint: error: argument --root: expected one argument");
                    return 2;
                }
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--max-bytes" => {
                if i + 1 >= args.len() {
                    eprintln!("todo_lint: error: argument --max-bytes: expected one argument");
                    return 2;
                }
                match args[i + 1].parse::<i64>() {
                    Ok(value) => max_bytes = value,
                    Err(_) => {
                        eprintln!(
                            "todo_lint: error: argument --max-bytes: invalid int value: '{}'",
                            args[i + 1]
                        );
                        return 2;
                    }
                }
                i += 2;
            }
            "-h" | "--help" => {
                println!("usage: todo_lint [-h] [--root ROOT] [--max-bytes MAX_BYTES]");
                return 0;
            }
            other => {
                eprintln!("todo_lint: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = gov_util::realpath_py(&root);
    let problems = check(&root, max_bytes);
    if !problems.is_empty() {
        for problem in problems {
            eprintln!("todo_lint: FAIL: {problem}");
        }
        return 1;
    }
    let size = fs::metadata(root.join(ACTIVE_REL))
        .map(|meta| meta.len())
        .unwrap_or(0);
    println!(
        "todo_lint: OK TODO.md={size} bytes limit={max_bytes} index={INDEX_JSON_REL} archive={ARCHIVE_DIR_REL} open={OPEN_DIR_REL}"
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_record_pattern_is_case_insensitive_and_bounded() {
        assert!(has_archive_record(
            "  - **Archive-record:** status=done; receipt/evidence=x"
        ));
        assert!(has_archive_record("archive-record:  status=done"));
        assert!(!has_archive_record("archive-record: ** status=failed"));
        assert!(!has_archive_record("archive-record: *** status=done"));
        assert!(has_receipt_field("receipt/evidence=[x](../../x)"));
    }
}
