//! `todo_split` — split a monolithic TODO.md into active/open/archive files
//! (T11.131.5 port of `tools/todo_split.py`). **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::todo_index::{
    group_for, parse_markdown, Item, ACTIVE_REL, ARCHIVE_DIR_REL, OPEN_DIR_REL,
};

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// `^T11\.(11[89]|12[0-5])\b`
fn is_active_section(title: &str) -> bool {
    let text = gov_util::strip_py(title);
    let bytes = text.as_bytes();
    if !text.starts_with("T11.") || bytes.len() < 7 {
        return false;
    }
    let digits = &text[4..7];
    if !matches!(
        digits,
        "118" | "119" | "120" | "121" | "122" | "123" | "124" | "125"
    ) {
        return false;
    }
    // \b after digits: next char must not be a word character.
    if bytes.len() == 7 {
        return true;
    }
    !(bytes[7].is_ascii_alphanumeric() || bytes[7] == b'_')
}

/// `\b(?:T\d+(?:\.\d+){1,3}|[A-Z]{1,4}\d+(?:\.\d+)*)\b`
fn find_receipt_ids(text: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let prev_word = i > 0 && {
            let c = text[..i].chars().next_back().unwrap();
            c.is_ascii_alphanumeric() || c == '_'
        };
        if !prev_word {
            if let Some((end, id)) = match_receipt_id(text, i) {
                out.insert(id);
                i = end.max(i + 1);
                continue;
            }
        }
        i += text[i..].chars().next().unwrap().len_utf8();
    }
    out
}

fn match_receipt_id(text: &str, start: usize) -> Option<(usize, String)> {
    let bytes = text.as_bytes();
    // T\d+(?:\.\d+){1,3}
    if bytes.get(start) == Some(&b'T') {
        let mut i = start + 1;
        let digit_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i > digit_start {
            let mut end_candidate = None;
            let mut j = i;
            let mut groups = 0usize;
            while groups < 3 && j < bytes.len() && bytes[j] == b'.' {
                let mut m = j + 1;
                let ds = m;
                while m < bytes.len() && bytes[m].is_ascii_digit() {
                    m += 1;
                }
                if m == ds {
                    break;
                }
                j = m;
                groups += 1;
                if groups >= 1 {
                    let boundary =
                        j >= bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
                    if boundary {
                        end_candidate = Some(j);
                    }
                }
            }
            if let Some(end) = end_candidate {
                return Some((end, text[start..end].to_string()));
            }
        }
    }
    // [A-Z]{1,4}\d+(?:\.\d+)*
    let mut i = start;
    while i < bytes.len() && i - start < 4 && bytes[i].is_ascii_uppercase() {
        i += 1;
    }
    if i > start {
        let ds = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i > ds {
            loop {
                if i < bytes.len() && bytes[i] == b'.' {
                    let mut m = i + 1;
                    let frac = m;
                    while m < bytes.len() && bytes[m].is_ascii_digit() {
                        m += 1;
                    }
                    if m > frac {
                        i = m;
                        continue;
                    }
                }
                break;
            }
            let boundary =
                i >= bytes.len() || !(bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_');
            if boundary {
                return Some((i, text[start..i].to_string()));
            }
        }
    }
    None
}

fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn build_receipt_map(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut mapping: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for sub in ["receipts", "decisions"] {
        let directory = root.join("research").join(sub);
        if !directory.is_dir() {
            continue;
        }
        let mut paths: Vec<PathBuf> = fs::read_dir(&directory)
            .map(|read| {
                read.filter_map(|entry| entry.ok())
                    .map(|entry| entry.path())
                    .collect()
            })
            .unwrap_or_default();
        paths.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
        for path in paths {
            if !path.is_file() {
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(_) => continue,
            };
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let rel = relative_to(root, &path);
            let mut ids = find_receipt_ids(&text);
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                ids.extend(find_receipt_ids(name));
            }
            for id in ids {
                let bucket = mapping.entry(id).or_default();
                if !bucket.contains(&rel) {
                    bucket.push(rel.clone());
                }
            }
        }
    }
    mapping
}

fn clean_intro(intro: &[String]) -> Vec<String> {
    let mut end = intro.len();
    while end > 0 && gov_util::strip_py(&intro[end - 1]).is_empty() {
        end -= 1;
    }
    intro[..end].to_vec()
}

fn strip_nl(line: &str) -> &str {
    line.trim_end_matches('\n')
}

struct GroupSection {
    title: String,
    intro: Vec<String>,
    items: Vec<Item>,
}

#[allow(clippy::too_many_arguments)]
fn write_group_file(
    path: &Path,
    title: &str,
    note: &str,
    sections: &[GroupSection],
    archive: bool,
    receipt_map: &BTreeMap<String, Vec<String>>,
) -> Result<(), String> {
    let mut out: Vec<String> = vec![
        format!("# {title}"),
        String::new(),
        note.to_string(),
        String::new(),
    ];
    for section in sections {
        out.push(format!("## {}", section.title));
        out.push(String::new());
        for line in clean_intro(&section.intro) {
            out.push(strip_nl(&line).to_string());
        }
        if !section.intro.is_empty() {
            out.push(String::new());
        }
        for item in &section.items {
            out.push(strip_nl(&item.raw).to_string());
            if archive {
                let mut receipts = item.receipts.clone();
                if receipts.is_empty() {
                    if let Some(id) = &item.id {
                        if let Some(found) = receipt_map.get(id) {
                            receipts = found.clone();
                        }
                    }
                }
                let (link, prefix) = if let Some(rel) = receipts.first() {
                    (format!("[{rel}](../../{rel})"), "receipt/evidence")
                } else {
                    (
                        "not recorded in original item (see [TODO index](../todo-index.md))"
                            .to_string(),
                        "receipt/evidence",
                    )
                };
                out.push(format!(
                    "  - **Archive-record:** status=done; source-section={}; {prefix}={link}",
                    section.title
                ));
            }
            out.push(String::new());
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", out.join("\n").trim_end());
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn add_group(
    groups: &mut BTreeMap<String, Vec<GroupSection>>,
    group: String,
    section_title: &str,
    intro: &[String],
    item: Item,
) {
    let bucket = groups.entry(group).or_default();
    if let Some(last) = bucket.last_mut() {
        if last.title == section_title {
            last.items.push(item);
            return;
        }
    }
    bucket.push(GroupSection {
        title: section_title.to_string(),
        intro: intro.to_vec(),
        items: vec![item],
    });
}

pub struct ActiveSection {
    title: String,
    intro: Vec<String>,
    items: Vec<Item>,
}

pub fn split(root: &Path) -> Result<BTreeMap<String, i64>, String> {
    let todo_path = root.join(ACTIVE_REL);
    if !todo_path.is_file() {
        return Err("todo_split: TODO.md not found".to_string());
    }
    let text = fs::read_to_string(&todo_path)
        .map_err(|error| format!("todo_split: cannot read TODO.md: {error}"))?;
    let parsed = parse_markdown(&text, "TODO");
    if parsed.sections.is_empty() {
        return Err("todo_split: TODO.md has no sections".to_string());
    }

    let mut active_sections: Vec<ActiveSection> = Vec::new();
    let mut open_sections: BTreeMap<String, Vec<GroupSection>> = BTreeMap::new();
    let mut archive_sections: BTreeMap<String, Vec<GroupSection>> = BTreeMap::new();
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    counts.insert("active".into(), 0);
    counts.insert("open_backlog".into(), 0);
    counts.insert("archive".into(), 0);

    for section in parsed.sections {
        let active_section = is_active_section(&section.title);
        let mut section_open_for_active: Vec<Item> = Vec::new();
        for item in section.items {
            let group = group_for(&section.title, item.id.as_deref());
            if item.status == "done" {
                add_group(
                    &mut archive_sections,
                    group,
                    &section.title,
                    &section.intro,
                    item,
                );
                *counts.get_mut("archive").unwrap() += 1;
            } else if active_section {
                section_open_for_active.push(item);
                *counts.get_mut("active").unwrap() += 1;
            } else {
                add_group(
                    &mut open_sections,
                    group,
                    &section.title,
                    &section.intro,
                    item,
                );
                *counts.get_mut("open_backlog").unwrap() += 1;
            }
        }
        if !section_open_for_active.is_empty() {
            active_sections.push(ActiveSection {
                title: section.title,
                intro: section.intro,
                items: section_open_for_active,
            });
        }
    }

    let archive_dir = root.join(ARCHIVE_DIR_REL);
    fs::create_dir_all(&archive_dir)
        .map_err(|error| format!("cannot create {}: {error}", archive_dir.display()))?;
    let preamble = parsed.preamble.concat();
    let preamble = gov_util::strip_py(&preamble);
    if !preamble.is_empty() {
        let path = archive_dir.join("00-original-preamble.md");
        fs::write(
            &path,
            format!("# Original TODO preamble (archived)\n\n{preamble}\n"),
        )
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    }

    let receipt_map = build_receipt_map(root);
    for (group, sections) in &archive_sections {
        write_group_file(
            &archive_dir.join(format!("{group}.md")),
            &format!("TODO archive — {group}"),
            "Finished work moved from `TODO.md`; every item carries an archive-record line with its receipt/evidence link or an explicit statement that none was recorded.",
            sections,
            true,
            &receipt_map,
        )?;
    }

    let open_dir = root.join(OPEN_DIR_REL);
    fs::create_dir_all(&open_dir)
        .map_err(|error| format!("cannot create {}: {error}", open_dir.display()))?;
    for (group, sections) in &open_sections {
        write_group_file(
            &open_dir.join(format!("{group}.md")),
            &format!("TODO open backlog — {group}"),
            "Open work deferred from the active `TODO.md` queue; kept here so nothing is lost. Items remain open and are indexed in `research/todo-index.md`.",
            sections,
            false,
            &receipt_map,
        )?;
    }

    let mut header: Vec<String> = vec![
        "# TODO — Tekmerion (active open work)".to_string(),
        String::new(),
        "Status: `[ ]` todo · `[~]` in progress · `[!]` blocked (done items are archived)"
            .to_string(),
        String::new(),
        "Rule: an item is done when its acceptance criterion is met with a receipt, not when it"
            .to_string(),
        "looks finished. This file contains only active open work (T11.118–T11.125).".to_string(),
        String::new(),
        "- Full open backlog by milestone: `research/todo-open/`".to_string(),
        "- Finished work archive by milestone: `research/todo-archive/`".to_string(),
        "- Generated index (every id -> status, source, receipt/evidence):".to_string(),
        "  `research/todo-index.md` / `research/todo-index.json`".to_string(),
        "- Size lint: `python3 tools/todo_lint.py` (fails above 100 KB)".to_string(),
        String::new(),
    ];
    for section in &active_sections {
        header.push(format!("## {}", section.title));
        header.push(String::new());
        let intro = clean_intro(&section.intro);
        if !intro.is_empty() {
            header.extend(intro.iter().map(|line| strip_nl(line).to_string()));
            header.push(String::new());
        }
        for item in &section.items {
            header.push(strip_nl(&item.raw).to_string());
            header.push(String::new());
        }
        header.push("---".to_string());
        header.push(String::new());
    }
    let todo_text = format!("{}\n", header.join("\n").trim_end());
    fs::write(&todo_path, &todo_text)
        .map_err(|error| format!("cannot write {}: {error}", todo_path.display()))?;
    counts.insert(
        "active_bytes".into(),
        fs::metadata(&todo_path)
            .map(|m| m.len() as i64)
            .unwrap_or(0),
    );
    counts.insert("archive_groups".into(), archive_sections.len() as i64);
    counts.insert("open_groups".into(), open_sections.len() as i64);
    Ok(counts)
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut root = default_root();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                if i + 1 >= args.len() {
                    eprintln!("todo_split: error: argument --root: expected one argument");
                    return 2;
                }
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "-h" | "--help" => {
                println!("usage: todo_split [-h] [--root ROOT]");
                return 0;
            }
            other => {
                eprintln!("todo_split: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = gov_util::realpath_py(&root);
    match split(&root) {
        Ok(counts) => {
            let parts: Vec<String> = counts
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect();
            println!("todo_split: {}", parts.join(" "));
            0
        }
        Err(message) => {
            eprintln!("{message}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_id_scanner_matches_python_forms() {
        let ids =
            find_receipt_ids("T11.131.5 T12.1.2.3.4 XCII.123 A1.2.3 T1.2.3.4.5 net XCII123 X1");
        assert!(ids.contains("T11.131.5"));
        assert!(ids.contains("T12.1.2.3"));
        assert!(!ids.contains("XCII.123"));
        assert!(ids.contains("XCII123"));
        assert!(ids.contains("A1.2.3"));
        assert!(ids.contains("T1.2.3.4"));
        assert!(!ids.contains("T1.2.3.4.5"));
        assert!(ids.contains("X1"));
    }

    #[test]
    fn active_section_regex_handles_ranges_and_boundaries() {
        assert!(is_active_section("T11.118 — x"));
        assert!(is_active_section("T11.125 — x"));
        assert!(!is_active_section("T11.126 — x"));
        assert!(!is_active_section("T11.117 — x"));
        assert!(!is_active_section("T11.1250 — x"));
    }
}
