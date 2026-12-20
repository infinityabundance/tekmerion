//! `todo_index` — deterministic TODO parser and generated index (T11.131.5).
//!
//! Native Rust port of `tools/todo_index.py`. Parses `TODO.md`,
//! `research/todo-open/*.md` and `research/todo-archive/*.md` into a
//! deterministic JSON/Markdown index. **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util::{self, splitlines_keepends_py};

pub const ACTIVE_REL: &str = "TODO.md";
pub const OPEN_DIR_REL: &str = "research/todo-open";
pub const ARCHIVE_DIR_REL: &str = "research/todo-archive";
pub const INDEX_JSON_REL: &str = "research/todo-index.json";
pub const INDEX_MD_REL: &str = "research/todo-index.md";
pub const SCHEMA: &str = "tekmerion.todo-index/v1";
pub const GENERATED_BY: &str = "tools/todo_index.py";

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn strip_line_end(line: &str) -> &str {
    let mut end = line.len();
    let bytes = line.as_bytes();
    while end > 0 && (bytes[end - 1] == b'\n' || bytes[end - 1] == b'\r') {
        end -= 1;
    }
    &line[..end]
}

pub fn group_for(section_title: &str, item_id: Option<&str>) -> String {
    let title = gov_util::strip_py(section_title);
    if let Some(group) = prefix_task_group(title) {
        return group.to_string();
    }
    if let Some(item_id) = item_id {
        if let Some(group) = prefix_task_group(item_id) {
            return group.to_string();
        }
    }
    if title.starts_with("T11") {
        return "T11-legacy".to_string();
    }
    "legacy-pre-t11".to_string()
}

/// `^(T\d+(?:\.\d+)?)\b`
fn prefix_task_group(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'T') {
        return None;
    }
    let mut i = 1usize;
    let digits_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        let dot_pos = i;
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == frac_start {
            i = dot_pos;
        }
    }
    let end = i;
    let boundary =
        end >= bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
    if boundary {
        Some(&text[..end])
    } else {
        None
    }
}

/// Match `^- \[([ ~!xX])\]\s+(.*)$` on a line (line endings stripped by caller).
fn match_item(line: &str) -> Option<(char, String)> {
    let text = strip_line_end(line);
    let bytes = text.as_bytes();
    if !text.starts_with("- [") || bytes.len() < 5 {
        return None;
    }
    let status = bytes[3] as char;
    if !matches!(status, ' ' | '~' | '!' | 'x' | 'X') || bytes[4] != b']' {
        return None;
    }
    let mut i = 5usize;
    let start_ws = i;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        if ch.is_whitespace() {
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    if i == start_ws {
        return None;
    }
    Some((status, text[i..].to_string()))
}

fn match_section(line: &str) -> Option<String> {
    let text = strip_line_end(line);
    if !text.starts_with("##") {
        return None;
    }
    let bytes = text.as_bytes();
    if bytes.len() < 3 {
        return None;
    }
    let next = text[2..].chars().next().unwrap();
    if !next.is_whitespace() {
        return None;
    }
    let rest = gov_util::strip_py(&text[2..]);
    Some(rest.to_string())
}

fn is_ascii_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// `^\*{0,2}([A-Za-z0-9]+(?:\.[A-Za-z0-9]+)+|[A-Za-z]+\d+)\b`
fn match_id(rest: &str) -> Option<String> {
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    let mut stars = 0;
    while i < bytes.len() && bytes[i] == b'*' && stars < 2 {
        i += 1;
        stars += 1;
    }
    let start = i;
    // First alternative: alnum+ ('.' alnum+)+
    let mut j = start;
    while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
        j += 1;
    }
    if j > start {
        let mut k = j;
        let mut had_dot = false;
        loop {
            if k < bytes.len() && bytes[k] == b'.' {
                let mut m = k + 1;
                while m < bytes.len() && bytes[m].is_ascii_alphanumeric() {
                    m += 1;
                }
                if m > k + 1 {
                    had_dot = true;
                    k = m;
                    continue;
                }
            }
            break;
        }
        if had_dot && (k >= bytes.len() || !is_ascii_word(bytes[k])) {
            return Some(rest[start..k].to_string());
        }
    }
    // Second alternative: [A-Za-z]+\d+
    let mut j = start;
    while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
        j += 1;
    }
    let letter_end = j;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        j += 1;
    }
    if j > letter_end && j > start && (j >= bytes.len() || !is_ascii_word(bytes[j])) {
        return Some(rest[start..j].to_string());
    }
    None
}

fn find_receipts(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"research/") {
            let after = i + "research/".len();
            let mut j = after;
            if bytes[j..].starts_with(b"receipts/") {
                j += "receipts/".len();
            } else if bytes[j..].starts_with(b"decisions/") {
                j += "decisions/".len();
            } else {
                i += 1;
                continue;
            }
            let start = j;
            while j < bytes.len() {
                let b = bytes[j];
                if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-') {
                    j += 1;
                } else {
                    break;
                }
            }
            if j > start {
                let text = raw[i..j].to_string();
                if !out.contains(&text) {
                    out.push(text);
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: Option<String>,
    pub status_char: char,
    pub status: String,
    pub title: String,
    pub section_title: String,
    pub section_start: usize,
    pub raw: String,
    pub flat: String,
    pub receipts: Vec<String>,
    pub acceptance_present: bool,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: String,
    pub intro: Vec<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub struct Parsed {
    pub preamble: Vec<String>,
    pub sections: Vec<Section>,
}

fn status_name(status_char: char) -> &'static str {
    match status_char {
        ' ' => "todo",
        '~' => "in-progress",
        '!' => "blocked",
        'x' | 'X' => "done",
        _ => "todo",
    }
}

pub fn parse_item_lines(lines: &[String], section_title: &str, section_start: usize) -> Item {
    let first = &lines[0];
    let (status_char, rest) = match_item(first).unwrap_or_else(|| {
        panic!("not a TODO item: {:?}", first);
    });
    let id = match_id(&rest);
    let joined = lines.join(" ");
    let flat = gov_util::collapse_whitespace(&joined);
    let mut title = strip_item_prefix(&flat);
    if let Some(id) = &id {
        title = strip_id_prefix(&title, id);
    }
    title = strip_up_to_two_stars(&title);
    title = gov_util::strip_py(&title).to_string();
    let chars: Vec<char> = title.chars().collect();
    if chars.len() > 180 {
        let prefix: String = chars[..177].iter().collect();
        let trimmed = gov_util::rstrip_py(&prefix);
        title = format!("{trimmed}...");
    }
    let raw: String = lines.concat();
    let receipts = find_receipts(&raw);
    let acceptance_present = raw.to_ascii_lowercase().contains("acceptance:");
    Item {
        id,
        status_char,
        status: status_name(status_char).to_string(),
        title,
        section_title: section_title.to_string(),
        section_start,
        raw,
        flat,
        receipts,
        acceptance_present,
        lines: lines.to_vec(),
    }
}

/// `re.sub(r"^- \[[ ~!xX]\]\s*", "", flat)`
fn strip_item_prefix(text: &str) -> String {
    let bytes = text.as_bytes();
    if text.starts_with("- [") && bytes.len() >= 5 {
        let status = bytes[3] as char;
        if matches!(status, ' ' | '~' | '!' | 'x' | 'X') && bytes[4] == b']' {
            let mut i = 5usize;
            while i < text.len() {
                let ch = text[i..].chars().next().unwrap();
                if ch.is_whitespace() {
                    i += ch.len_utf8();
                } else {
                    break;
                }
            }
            return text[i..].to_string();
        }
    }
    text.to_string()
}

/// `re.sub(r"^\*{0,2}" + re.escape(item_id) + r"\b[.\s:-]*", "", title)`
fn strip_id_prefix(text: &str, item_id: &str) -> String {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut stars = 0;
    while i < bytes.len() && bytes[i] == b'*' && stars < 2 {
        i += 1;
        stars += 1;
    }
    if !text[i..].starts_with(item_id) {
        return text.to_string();
    }
    let mut j = i + item_id.len();
    if j < bytes.len() && is_ascii_word(bytes[j]) {
        return text.to_string();
    }
    while j < bytes.len() {
        let ch = text[j..].chars().next().unwrap();
        if matches!(ch, '.' | ':' | '-') || ch.is_whitespace() {
            j += ch.len_utf8();
        } else {
            break;
        }
    }
    text[j..].to_string()
}

fn strip_up_to_two_stars(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i] == b'*' && i < 2 {
        i += 1;
    }
    text[i..].to_string()
}

pub fn parse_markdown(text: &str, default_title: &str) -> Parsed {
    let lines = splitlines_keepends_py(text);
    let mut preamble: Vec<String> = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    let mut current_section: Option<usize> = None;
    let mut current_item_lines: Option<Vec<String>> = None;
    let mut current_item_start = 0usize;

    fn finish_item(
        current_item_lines: &mut Option<Vec<String>>,
        current_section: Option<usize>,
        current_item_start: usize,
        sections: &mut [Section],
    ) {
        if let Some(lines) = current_item_lines.take() {
            if let Some(index) = current_section {
                let title = sections[index].title.clone();
                let item = parse_item_lines(&lines, &title, current_item_start);
                sections[index].items.push(item);
            }
        }
    }

    for (offset, line) in lines.iter().enumerate() {
        let number = offset + 1;
        if let Some(title) = match_section(line) {
            finish_item(
                &mut current_item_lines,
                current_section,
                current_item_start,
                &mut sections,
            );
            sections.push(Section {
                title,
                intro: Vec::new(),
                items: Vec::new(),
            });
            current_section = Some(sections.len() - 1);
            continue;
        }
        if match_item(line).is_some() {
            finish_item(
                &mut current_item_lines,
                current_section,
                current_item_start,
                &mut sections,
            );
            if current_section.is_none() {
                sections.push(Section {
                    title: default_title.to_string(),
                    intro: Vec::new(),
                    items: Vec::new(),
                });
                current_section = Some(sections.len() - 1);
            }
            current_item_lines = Some(vec![(*line).to_string()]);
            current_item_start = number;
            continue;
        }
        if let Some(item_lines) = current_item_lines.as_mut() {
            item_lines.push((*line).to_string());
        } else if let Some(index) = current_section {
            sections[index].intro.push((*line).to_string());
        } else {
            preamble.push((*line).to_string());
        }
    }
    finish_item(
        &mut current_item_lines,
        current_section,
        current_item_start,
        &mut sections,
    );
    Parsed { preamble, sections }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub original_id_present: bool,
    pub status_char: char,
    pub status: String,
    pub title: String,
    pub section: String,
    pub group: String,
    pub source: String,
    pub kind: String,
    pub receipts: Vec<String>,
    pub acceptance_present: bool,
}

fn relative_to(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

fn parse_file(path: &Path, root: &Path, kind: &str, group: &str) -> Vec<Entry> {
    let text = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!("cannot read {}: {error}", path.display());
    });
    let parsed = parse_markdown(&text, group);
    let mut entries = Vec::new();
    let mut seq = 0usize;
    for section in parsed.sections {
        for item in section.items {
            seq += 1;
            let original_id_present = item.id.is_some();
            let id = item
                .id
                .clone()
                .unwrap_or_else(|| format!("LEGACY.{group}.{seq}"));
            entries.push(Entry {
                id,
                original_id_present,
                status_char: item.status_char,
                status: item.status,
                title: item.title,
                section: section.title.clone(),
                group: group.to_string(),
                source: relative_to(root, path),
                kind: kind.to_string(),
                receipts: item.receipts,
                acceptance_present: item.acceptance_present,
            });
        }
    }
    entries
}

fn md_files_sorted(dir: &Path) -> Vec<PathBuf> {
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

pub fn collect_entries(root: &Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    let active = root.join(ACTIVE_REL);
    if active.is_file() {
        entries.extend(parse_file(&active, root, "active", "TODO.md"));
    }
    let open_dir = root.join(OPEN_DIR_REL);
    if open_dir.is_dir() {
        for path in md_files_sorted(&open_dir) {
            if !path.is_file() {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            entries.extend(parse_file(&path, root, "open-backlog", &stem));
        }
    }
    let archive_dir = root.join(ARCHIVE_DIR_REL);
    if archive_dir.is_dir() {
        for path in md_files_sorted(&archive_dir) {
            if !path.is_file() {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            entries.extend(parse_file(&path, root, "archive", &stem));
        }
    }
    entries.sort_by(|a, b| {
        (&a.id, &a.kind, &a.source, &a.section).cmp(&(&b.id, &b.kind, &b.source, &b.section))
    });
    entries
}

pub fn build_index(root: &Path) -> (crate::tools::json::Json, String) {
    let entries = collect_entries(root);
    let open_statuses = ["todo", "in-progress", "blocked"];
    let count_kind = |kind: &str| entries.iter().filter(|e| e.kind == kind).count() as i64;
    let count_status = |status: &str| entries.iter().filter(|e| e.status == status).count() as i64;
    let mut counts = BTreeMap::new();
    counts.insert("total", entries.len() as i64);
    counts.insert(
        "open",
        entries
            .iter()
            .filter(|e| open_statuses.contains(&e.status.as_str()))
            .count() as i64,
    );
    counts.insert("done", count_status("done"));
    counts.insert("todo", count_status("todo"));
    counts.insert("in_progress", count_status("in-progress"));
    counts.insert("blocked", count_status("blocked"));
    counts.insert("active", count_kind("active"));
    counts.insert("open_backlog", count_kind("open-backlog"));
    counts.insert("archive", count_kind("archive"));

    let mut id_counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in &entries {
        *id_counts.entry(entry.id.clone()).or_insert(0) += 1;
    }
    let duplicate_ids: Vec<String> = id_counts
        .iter()
        .filter(|(_, count)| **count > 1)
        .map(|(id, _)| id.clone())
        .collect();

    let mut counts_obj = BTreeMap::new();
    for (key, value) in &counts {
        counts_obj.insert((*key).to_string(), crate::tools::json::Json::Int(*value));
    }
    let sources = crate::tools::json::Json::object([
        (
            "active",
            crate::tools::json::Json::Str(ACTIVE_REL.to_string()),
        ),
        (
            "open_backlog_dir",
            crate::tools::json::Json::Str(OPEN_DIR_REL.to_string()),
        ),
        (
            "archive_dir",
            crate::tools::json::Json::Str(ARCHIVE_DIR_REL.to_string()),
        ),
    ]);
    let entry_json: Vec<crate::tools::json::Json> = entries
        .iter()
        .map(|e| {
            crate::tools::json::Json::object([
                ("id", crate::tools::json::Json::Str(e.id.clone())),
                (
                    "original_id_present",
                    crate::tools::json::Json::Bool(e.original_id_present),
                ),
                (
                    "status_char",
                    crate::tools::json::Json::Str(e.status_char.to_string()),
                ),
                ("status", crate::tools::json::Json::Str(e.status.clone())),
                ("title", crate::tools::json::Json::Str(e.title.clone())),
                ("section", crate::tools::json::Json::Str(e.section.clone())),
                ("group", crate::tools::json::Json::Str(e.group.clone())),
                ("source", crate::tools::json::Json::Str(e.source.clone())),
                ("kind", crate::tools::json::Json::Str(e.kind.clone())),
                (
                    "receipts",
                    crate::tools::json::Json::array(
                        e.receipts
                            .iter()
                            .map(|r| crate::tools::json::Json::Str(r.clone())),
                    ),
                ),
                (
                    "acceptance_present",
                    crate::tools::json::Json::Bool(e.acceptance_present),
                ),
            ])
        })
        .collect();
    let doc = crate::tools::json::Json::object([
        ("schema", crate::tools::json::Json::Str(SCHEMA.to_string())),
        (
            "generated_by",
            crate::tools::json::Json::Str(GENERATED_BY.to_string()),
        ),
        ("sources", sources),
        ("counts", crate::tools::json::Json::Obj(counts_obj)),
        (
            "duplicate_ids",
            crate::tools::json::Json::array(
                duplicate_ids
                    .iter()
                    .map(|id| crate::tools::json::Json::Str(id.clone())),
            ),
        ),
        ("entries", crate::tools::json::Json::array(entry_json)),
    ]);

    let total = counts["total"];
    let open = counts["open"];
    let done = counts["done"];
    let active_count = counts["active"];
    let open_backlog = counts["open_backlog"];
    let archive = counts["archive"];
    let mut lines: Vec<String> = vec![
        "# TODO index".to_string(),
        String::new(),
        "Generated deterministically by `tools/todo_index.py`. Do not hand-edit;".to_string(),
        "run `python3 tools/todo_index.py`.".to_string(),
        String::new(),
        format!("- active queue: `{ACTIVE_REL}`"),
        format!("- open backlog: `{OPEN_DIR_REL}/`"),
        format!("- finished archive: `{ARCHIVE_DIR_REL}/`"),
        format!(
            "- total items: {total}; open: {open}; done: {done}; active: {active_count}; open backlog: {open_backlog}; archive: {archive}"
        ),
        String::new(),
        "| id | status | kind | section | source | receipt/evidence |".to_string(),
        "|---|---|---|---|---|---|".to_string(),
    ];
    for e in &entries {
        let links = if e.receipts.is_empty() {
            String::new()
        } else {
            e.receipts
                .iter()
                .map(|r| {
                    if Path::new(r).exists() {
                        format!("[{r}](../{r})")
                    } else {
                        format!("`{r}`")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let section = e.section.replace('|', "\\|");
        let title = e.title.replace('|', "\\|");
        lines.push(format!(
            "| `{}` | {} | {} | {section} — {title} | `{}` | {links} |",
            e.id, e.status, e.kind, e.source
        ));
    }
    lines.push(String::new());
    (doc, lines.join("\n"))
}

pub fn render_json(doc: &crate::tools::json::Json) -> Vec<u8> {
    format!("{}\n", gov_util::encode_pretty_sorted(doc, 2, true)).into_bytes()
}

pub fn render_markdown(markdown: &str) -> Vec<u8> {
    markdown.as_bytes().to_vec()
}

pub fn check_outputs(root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let (doc, markdown) = build_index(root);
    let expected_json = render_json(&doc);
    let expected_md = render_markdown(&markdown);
    let json_path = root.join(INDEX_JSON_REL);
    let md_path = root.join(INDEX_MD_REL);
    if !json_path.is_file()
        || fs::read(&json_path)
            .map(|b| b != expected_json)
            .unwrap_or(true)
    {
        problems.push(format!("{INDEX_JSON_REL} is missing or stale"));
    }
    if !md_path.is_file() || fs::read(&md_path).map(|b| b != expected_md).unwrap_or(true) {
        problems.push(format!("{INDEX_MD_REL} is missing or stale"));
    }
    problems
}

fn resolve_root(raw: &str) -> PathBuf {
    gov_util::realpath_py(Path::new(raw))
}

pub fn run_cli(args: &[String]) -> i32 {
    let mut root = default_root();
    let mut check = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                if i + 1 >= args.len() {
                    eprintln!("todo_index: error: argument --root: expected one argument");
                    return 2;
                }
                root = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: todo_index [-h] [--root ROOT] [--check]");
                return 0;
            }
            other => {
                eprintln!("todo_index: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let root = resolve_root(root.to_string_lossy().as_ref());
    if check {
        let problems = check_outputs(&root);
        if !problems.is_empty() {
            for problem in problems {
                eprintln!("todo_index: {problem}");
            }
            return 1;
        }
        println!("todo_index: OK");
        return 0;
    }
    let (doc, markdown) = build_index(&root);
    let json_bytes = render_json(&doc);
    let md_bytes = render_markdown(&markdown);
    if let Err(error) = fs::write(root.join(INDEX_JSON_REL), &json_bytes) {
        eprintln!("todo_index: error writing {INDEX_JSON_REL}: {error}");
        return 1;
    }
    if let Err(error) = fs::write(root.join(INDEX_MD_REL), &md_bytes) {
        eprintln!("todo_index: error writing {INDEX_MD_REL}: {error}");
        return 1;
    }
    let counts = doc.get("counts").unwrap();
    let get = |key: &str| counts.get_i64(key).unwrap_or(0);
    println!(
        "todo_index: wrote {INDEX_JSON_REL} ({} B) and {INDEX_MD_REL} ({} B); total={} open={} done={} active={} open_backlog={} archive={}",
        json_bytes.len(),
        md_bytes.len(),
        get("total"),
        get("open"),
        get("done"),
        get("active"),
        get("open_backlog"),
        get("archive")
    );
    0
}

/// Build an index document JSON and markdown for tests and callers.
pub fn entries_json(entries: &[Entry]) -> crate::tools::json::Json {
    crate::tools::json::Json::array(entries.iter().map(|e| {
        crate::tools::json::Json::object([
            ("id", crate::tools::json::Json::Str(e.id.clone())),
            (
                "original_id_present",
                crate::tools::json::Json::Bool(e.original_id_present),
            ),
            (
                "status_char",
                crate::tools::json::Json::Str(e.status_char.to_string()),
            ),
            ("status", crate::tools::json::Json::Str(e.status.clone())),
            ("title", crate::tools::json::Json::Str(e.title.clone())),
            ("section", crate::tools::json::Json::Str(e.section.clone())),
            ("group", crate::tools::json::Json::Str(e.group.clone())),
            ("source", crate::tools::json::Json::Str(e.source.clone())),
            ("kind", crate::tools::json::Json::Str(e.kind.clone())),
            (
                "receipts",
                crate::tools::json::Json::array(
                    e.receipts
                        .iter()
                        .map(|r| crate::tools::json::Json::Str(r.clone())),
                ),
            ),
            (
                "acceptance_present",
                crate::tools::json::Json::Bool(e.acceptance_present),
            ),
        ])
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_items_ids_titles_and_receipts() {
        let text = "# TODO\n\nPreamble\n\n## T11.125 — active\n\n\
- [ ] **T11.125.1 (P0) Open task.** Acceptance: do it. Evidence research/receipts/r.md and research/decisions/d.md\n\
  continuation\n\n";
        let parsed = parse_markdown(text, "TODO");
        assert_eq!(parsed.preamble.len(), 4);
        assert_eq!(parsed.sections.len(), 1);
        assert_eq!(parsed.sections[0].title, "T11.125 — active");
        let item = &parsed.sections[0].items[0];
        assert_eq!(item.id.as_deref(), Some("T11.125.1"));
        assert_eq!(item.status, "todo");
        assert!(item.acceptance_present);
        assert_eq!(
            item.receipts,
            vec!["research/receipts/r.md", "research/decisions/d.md"]
        );
        assert!(item.title.contains("(P0) Open task."));
        assert_eq!(group_for("T11.125 — active", None), "T11.125");
        assert_eq!(group_for("T11 legacy", Some("X1")), "T11");
        assert_eq!(group_for("T11x", None), "T11-legacy");
        assert_eq!(group_for("misc", None), "legacy-pre-t11");
    }

    #[test]
    fn legacy_ids_titles_truncate_and_section_defaults() {
        let long = "y".repeat(200);
        let text = format!("- [~] **LEGACY** {long}\n");
        let parsed = parse_markdown(&text, "legacy");
        assert_eq!(parsed.sections[0].title, "legacy");
        let item = &parsed.sections[0].items[0];
        // LEGACY matches [A-Za-z]+\d+? no digits, dotted? no; so no id.
        assert!(item.id.is_none());
        assert!(item.title.ends_with("..."));
        assert_eq!(item.title.chars().count(), 180);
        let parsed = parse_markdown("- [x] **A1** title\n", "");
        assert_eq!(parsed.sections[0].items[0].id.as_deref(), Some("A1"));
    }
}
