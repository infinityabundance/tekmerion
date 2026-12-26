//! `research_dashboard` — deterministic research dashboard generator.
//!
//! Native Rust port of `tools/research_dashboard.py`. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::{
    abs_norm, default_root, fmt_fixed, read_json_py, read_text, sha256_bytes, write_text_atomic,
    PValue,
};

pub const BEGIN_MARKER: &str =
    "<!-- BEGIN GENERATED CURRENT METRICS: tools/research_dashboard.py -->";
pub const END_MARKER: &str = "<!-- END GENERATED CURRENT METRICS: tools/research_dashboard.py -->";
pub const DASHBOARD_REL: &str = "research/DASHBOARD.md";
pub const DASHBOARD_JSON_REL: &str = "research/dashboard.json";
pub const CLAIMS_REL: &str = "research/CLAIMS.md";
pub const SCOPE_STATEMENT: &str = "This is a documentation and summary revision generated from committed canonical repository sources. It is not a new research result: it runs no kernel proof, adds no accepted task, changes no coverage/evidence/construction metric, and does not modify historical receipts.";

fn obj(entries: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(entries)
}

fn val<'a>(value: &'a PValue, key: &str) -> &'a PValue {
    static NULL: PValue = PValue::Null;
    value.get(key).unwrap_or(&NULL)
}

fn truthy(value: &PValue) -> bool {
    match value {
        PValue::Null => false,
        PValue::Bool(b) => *b,
        PValue::Int(i) => *i != 0,
        PValue::UInt(u) => *u != 0,
        PValue::Float(f) => *f != 0.0,
        PValue::Str(s) => !s.is_empty(),
        PValue::Arr(a) => !a.is_empty(),
        PValue::Obj(o) => !o.is_empty(),
    }
}

fn py_str_value(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(i) => i.to_string(),
        PValue::UInt(u) => u.to_string(),
        PValue::Float(f) => crate::tools::measurement_util::py_float_repr(*f),
        PValue::Str(s) => s.clone(),
        other => other.dumps_compact(false, true),
    }
}

fn str_or_none(value: Option<&PValue>) -> String {
    match value {
        Some(v) => py_str_value(v),
        None => "None".to_string(),
    }
}

fn lower_bool(value: &PValue) -> String {
    if truthy(value) {
        "true".to_string()
    } else {
        "false".to_string()
    }
}

fn load_json(root: &Path, rel: &str) -> Result<PValue, String> {
    let text = read_text(&root.join(rel))?;
    read_json_py(&root.join(rel))
        .map_err(|_| format!("invalid JSON in {rel}"))
        .or_else(|_| read_json_from_text(&text))
}

fn read_json_from_text(text: &str) -> Result<PValue, String> {
    crate::tools::measurement_util::read_json_str_py(text)
}

fn load_csv(root: &Path, rel: &str) -> Result<Vec<BTreeMap<String, String>>, String> {
    let text = read_text(&root.join(rel))?;
    csv::parse_dicts(&text)
}

fn sorted_counts<I: IntoIterator<Item = String>>(values: I) -> Vec<(String, i64)> {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

fn counts_to_value(entries: &[(String, i64)]) -> PValue {
    PValue::Obj(
        entries
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Int(*v)))
            .collect(),
    )
}

fn count_of(entries: &[(String, i64)], key: &str) -> i64 {
    entries
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| *v)
        .unwrap_or(0)
}

fn count_map(counter: &[(String, i64)]) -> BTreeMap<String, i64> {
    counter.iter().cloned().collect()
}

fn pct(num: i64, den: i64) -> String {
    format!("{}%", fmt_fixed(100.0 * num as f64 / den as f64, 2))
}

pub fn extract_refs(text: &str) -> Vec<String> {
    let mut refs: BTreeSet<String> = BTreeSet::new();
    let re = Regex::new(r"\b(T\d+(?:\.\d+)+)((?:/\d+)*)").unwrap();
    for found in re.find_iter(text) {
        let base = found.group(text, 1).unwrap_or("").to_string();
        let suffixes = found.group(text, 2).unwrap_or("");
        refs.insert(base.clone());
        if !suffixes.is_empty() {
            let prefix = base.rsplit_once('.').map(|(a, _)| a).unwrap_or(&base);
            for suffix in suffixes.split('/') {
                if !suffix.is_empty() {
                    refs.insert(format!("{prefix}.{suffix}"));
                }
            }
        }
    }
    let re2 = Regex::new(r"\b((?:RV|XCII|XC|POLY|LXXXVII|TELOS)\.\d+[A-Za-z0-9.]*)\b").unwrap();
    for found in re2.find_iter(text) {
        if let Some(m) = found.group(text, 1) {
            refs.insert(m.to_string());
        }
    }
    refs.into_iter().collect()
}

fn parse_todo_text(text: &str) -> PValue {
    let lines = gov_util::splitlines_py(text);
    let mut headings: Vec<(usize, String)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("## ") {
            headings.push((i + 1, line[3..].trim().to_string()));
        }
    }
    let mut sections = Vec::new();
    for (idx, (start_line, title)) in headings.iter().enumerate() {
        let end_line = if idx + 1 < headings.len() {
            headings[idx + 1].0 - 1
        } else {
            lines.len()
        };
        let body = &lines[*start_line..end_line.min(lines.len())];
        let mut items: Vec<PValue> = Vec::new();
        let mut current: Option<Vec<&str>> = None;
        for line in body {
            if line.starts_with("- [") {
                if let Some(raw) = current.take() {
                    if let Some(item) = parse_item(&raw, title, *start_line) {
                        items.push(item);
                    }
                }
                current = Some(vec![*line]);
            } else if let Some(raw) = current.as_mut() {
                raw.push(*line);
            }
        }
        if let Some(raw) = current.take() {
            if let Some(item) = parse_item(&raw, title, *start_line) {
                items.push(item);
            }
        }
        sections.push(obj(vec![
            ("title", PValue::Str(title.clone())),
            ("start_line", PValue::Int(*start_line as i64)),
            ("items", PValue::Arr(items)),
        ]));
    }
    PValue::Arr(sections)
}

fn parse_item(raw_lines: &[&str], section_title: &str, section_start: usize) -> Option<PValue> {
    let first = raw_lines[0];
    let re_first = Regex::new(r"^- \[([ ~!xX])\]\s+(.*)$").unwrap();
    let matched = re_first.find(first)?;
    let status_char = matched.group(first, 1)?.chars().next()?;
    let rest = matched.group(first, 2).unwrap_or("");
    let status = match status_char {
        ' ' => "todo",
        '~' => "in-progress",
        '!' => "blocked",
        'x' | 'X' => "done",
        _ => "todo",
    };
    let re_id = Regex::new(r"^\*{0,2}([A-Za-z0-9]+(?:\.[A-Za-z0-9]+)+|[A-Za-z]+\d+)\b").unwrap();
    let item_id = re_id
        .find(rest)
        .and_then(|m| m.group(rest, 1))
        .unwrap_or("UNKNOWN")
        .to_string();
    let re_prio1 = Regex::new(r"\((P[01])\b").unwrap();
    let re_prio2 = Regex::new(r"\b(P[01])\b").unwrap();
    let priority = re_prio1
        .find(rest)
        .and_then(|m| m.group(rest, 1))
        .or_else(|| re_prio2.find(rest).and_then(|m| m.group(rest, 1)))
        .map(str::to_string);

    let raw_item = raw_lines.join("\n");
    let raw_flat = gov_util::collapse_whitespace(&raw_item);
    let mut title_text = raw_flat.clone();
    let re_anchor = Regex::new(r"^- \[[ ~!xX]\]\s*").unwrap();
    title_text = re_anchor.sub(&title_text, "");
    let re_stars = Regex::new(r"^\*+").unwrap();
    title_text = re_stars.sub(&title_text, "");
    let escaped_id = crate::tools::measurement_regex::escape(&item_id);
    let re_id_prefix =
        Regex::new(&format!(r"^{escaped_id}\b\s*")).unwrap_or_else(|_| Regex::new(r"^$").unwrap());
    title_text = re_id_prefix.sub(&title_text, "");
    let re_paren = Regex::new(r"^\([^)]*\)\s*").unwrap();
    title_text = re_paren.sub(&title_text, "");
    let re_split = Regex::new(
        r"(?i)\*{0,2}(?:Acceptance:|Progress\b|Done\b|Status\b|Blocked\b|Mechanism\b|Note\b)",
    )
    .unwrap();
    title_text = re_split
        .split(&title_text)
        .into_iter()
        .next()
        .unwrap_or_default();
    let re_ws = Regex::new(r"\s+").unwrap();
    let title = re_ws
        .sub(&title_text.replace("**", ""), " ")
        .trim_matches(|c| c == '*' || c == ' ' || c == '.')
        .to_string();

    let re_acc = Regex::new(
        r"(?is)(?:\*Acceptance:\*|Acceptance:)\s*(.*?)(?=\n\s*\n|\n\s*(?:\*\*)?(?:Done|Progress|Status|Blocked|Mechanism|Note)\b|\Z)",
    )
    .unwrap();
    let acceptance = re_acc
        .find(&raw_item)
        .and_then(|m| m.group(&raw_item, 1))
        .map(|g| gov_util::collapse_whitespace(g));

    let mut notes: Vec<String> = Vec::new();
    let mut note_lines: Option<Vec<String>> = None;
    let re_note =
        Regex::new(r"(?i)^\*{0,2}(Progress|Done|Status|Blocked|Mechanism|Note)\b(.*)$").unwrap();
    for line in &raw_lines[1..] {
        let stripped = line.trim().to_string();
        let matched = re_note.find(&stripped).is_some();
        if matched {
            if let Some(lines) = note_lines.take() {
                notes.push(gov_util::collapse_whitespace(&lines.join(" ")));
            }
            note_lines = Some(vec![stripped]);
        } else if let Some(lines) = note_lines.as_mut() {
            if stripped.is_empty() {
                notes.push(gov_util::collapse_whitespace(&lines.join(" ")));
                note_lines = None;
            } else {
                lines.push(stripped);
            }
        }
    }
    if let Some(lines) = note_lines {
        notes.push(gov_util::collapse_whitespace(&lines.join(" ")));
    }
    let references: Vec<String> = extract_refs(&raw_item)
        .into_iter()
        .filter(|r| r != &item_id)
        .collect();
    let latest_note = notes.last().cloned();
    Some(obj(vec![
        ("id", PValue::Str(item_id)),
        (
            "priority",
            match priority {
                Some(p) => PValue::Str(p),
                None => PValue::Null,
            },
        ),
        ("status", PValue::str(status)),
        ("status_marker", PValue::Str(format!("[{status_char}]"))),
        ("title", PValue::Str(title)),
        (
            "acceptance",
            match acceptance {
                Some(a) => PValue::Str(a),
                None => PValue::Null,
            },
        ),
        (
            "progress_notes",
            PValue::Arr(notes.into_iter().map(PValue::Str).collect()),
        ),
        (
            "latest_note",
            match latest_note {
                Some(n) => PValue::Str(n),
                None => PValue::Null,
            },
        ),
        (
            "references",
            PValue::Arr(references.into_iter().map(PValue::Str).collect()),
        ),
        ("section_title", PValue::Str(section_title.to_string())),
        ("raw", PValue::Str(raw_item)),
        ("raw_flat", PValue::Str(raw_flat)),
        ("_section_start", PValue::Int(section_start as i64)),
    ]))
}

fn parse_todo_sections(root: &Path) -> Result<Vec<PValue>, String> {
    let mut sections = Vec::new();
    let todo_path = root.join("TODO.md");
    if todo_path.is_file() {
        let text = read_text(&todo_path)?;
        if let PValue::Arr(items) = parse_todo_text(&text) {
            sections.extend(items);
        }
    }
    let mut extra_paths: Vec<PathBuf> = Vec::new();
    for rel in ["research/todo-open", "research/todo-archive"] {
        let directory = root.join(rel);
        if directory.is_dir() {
            if let Ok(read) = fs::read_dir(&directory) {
                let mut paths: Vec<PathBuf> = read
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
                    .collect();
                paths.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
                extra_paths.extend(paths);
            }
        }
    }
    for path in extra_paths {
        if !path.is_file()
            || path.file_name().and_then(|n| n.to_str()) == Some("00-original-preamble.md")
        {
            continue;
        }
        let text = read_text(&path)?;
        if let PValue::Arr(items) = parse_todo_text(&text) {
            sections.extend(items);
        }
    }
    Ok(sections)
}

fn derive_todo(root: &Path) -> Result<PValue, String> {
    let todo_path = root.join("TODO.md");
    let active_sections = if todo_path.is_file() {
        match parse_todo_text(&read_text(&todo_path)?) {
            PValue::Arr(items) => items,
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };
    let all_sections = parse_todo_sections(root)?;
    let all_items: Vec<PValue> = all_sections
        .iter()
        .flat_map(|sec| {
            sec.get("items")
                .and_then(PValue::as_arr)
                .unwrap_or(&[])
                .to_vec()
        })
        .collect();
    let open_statuses = ["todo", "in-progress", "blocked"];
    let is_open = |item: &PValue| open_statuses.contains(&item.get_str("status").unwrap_or(""));
    let open_ids: BTreeSet<String> = all_items
        .iter()
        .filter(|it| is_open(it))
        .filter_map(|it| it.get_str("id").map(str::to_string))
        .collect();
    let done_ids: BTreeSet<String> = all_items
        .iter()
        .filter(|it| it.get_str("status") == Some("done"))
        .filter_map(|it| it.get_str("id").map(str::to_string))
        .collect();
    let target_status = |r: &str| -> &'static str {
        if open_ids.contains(r) {
            "open"
        } else if done_ids.contains(r) {
            "done"
        } else {
            "not found"
        }
    };
    let intake_sections: Vec<PValue> = active_sections
        .iter()
        .filter(|sec| {
            sec.get_str("title")
                .unwrap_or("")
                .to_ascii_lowercase()
                .contains("review intake")
        })
        .cloned()
        .collect();
    let mut intake_summaries = Vec::new();
    for sec in &intake_sections {
        let items = sec.get("items").and_then(PValue::as_arr).unwrap_or(&[]);
        let open_items: Vec<&PValue> = items.iter().filter(|it| is_open(it)).collect();
        intake_summaries.push(obj(vec![
            (
                "heading",
                PValue::Str(sec.get_str("title").unwrap_or("").to_string()),
            ),
            ("open", PValue::Int(open_items.len() as i64)),
            (
                "p0",
                PValue::Int(
                    open_items
                        .iter()
                        .filter(|it| it.get_str("priority") == Some("P0"))
                        .count() as i64,
                ),
            ),
            (
                "p1",
                PValue::Int(
                    open_items
                        .iter()
                        .filter(|it| it.get_str("priority") == Some("P1"))
                        .count() as i64,
                ),
            ),
            (
                "todo",
                PValue::Int(
                    open_items
                        .iter()
                        .filter(|it| it.get_str("status") == Some("todo"))
                        .count() as i64,
                ),
            ),
            (
                "in_progress",
                PValue::Int(
                    open_items
                        .iter()
                        .filter(|it| it.get_str("status") == Some("in-progress"))
                        .count() as i64,
                ),
            ),
            (
                "blocked",
                PValue::Int(
                    open_items
                        .iter()
                        .filter(|it| it.get_str("status") == Some("blocked"))
                        .count() as i64,
                ),
            ),
        ]));
    }
    let current_sections: Vec<PValue> = intake_sections
        .iter()
        .rev()
        .take(4)
        .rev()
        .cloned()
        .collect();
    let current_section_titles: Vec<PValue> = current_sections
        .iter()
        .map(|sec| PValue::Str(sec.get_str("title").unwrap_or("").to_string()))
        .collect();
    let current_items: Vec<&PValue> = current_sections
        .iter()
        .flat_map(|sec| sec.get("items").and_then(PValue::as_arr).unwrap_or(&[]))
        .collect();
    let mut current_blockers = Vec::new();
    let mut edges = Vec::new();
    for it in &current_items {
        if !is_open(it) {
            continue;
        }
        let priority = it.get_str("priority").unwrap_or("");
        if !matches!(priority, "P0" | "P1") {
            continue;
        }
        let mut refs = Vec::new();
        for r in it.get("references").and_then(PValue::as_arr).unwrap_or(&[]) {
            let target = r.as_str().unwrap_or("");
            refs.push(obj(vec![
                ("to", PValue::str(target)),
                ("to_status", PValue::str(target_status(target))),
            ]));
        }
        for edge in &refs {
            edges.push(obj(vec![
                (
                    "from",
                    PValue::Str(it.get_str("id").unwrap_or("").to_string()),
                ),
                ("to", val(edge, "to").clone()),
                ("to_status", val(edge, "to_status").clone()),
            ]));
        }
        let acceptance = match it.get_str("acceptance") {
            Some(a) if !a.is_empty() => PValue::str(a),
            _ => PValue::str("No explicit *Acceptance:* line recorded."),
        };
        current_blockers.push(obj(vec![
            (
                "id",
                PValue::Str(it.get_str("id").unwrap_or("").to_string()),
            ),
            ("priority", PValue::Str(priority.to_string())),
            (
                "status",
                PValue::Str(it.get_str("status").unwrap_or("").to_string()),
            ),
            (
                "status_marker",
                PValue::Str(it.get_str("status_marker").unwrap_or("").to_string()),
            ),
            (
                "title",
                PValue::Str(it.get_str("title").unwrap_or("").to_string()),
            ),
            ("acceptance", acceptance),
            (
                "progress_notes",
                it.get("progress_notes")
                    .cloned()
                    .unwrap_or(PValue::Arr(vec![])),
            ),
            (
                "latest_progress",
                it.get("latest_note").cloned().unwrap_or(PValue::Null),
            ),
            ("references", PValue::Arr(refs)),
            (
                "section",
                PValue::Str(it.get_str("section_title").unwrap_or("").to_string()),
            ),
        ]));
    }
    let mut by_id: Vec<(String, PValue)> = Vec::new();
    for it in &all_items {
        let id = it.get_str("id").unwrap_or("").to_string();
        if !by_id.iter().any(|(k, _)| k == &id) {
            by_id.push((id, it.clone()));
        }
    }
    let priority_item = by_id
        .iter()
        .find(|(id, _)| id == "T11.105.8")
        .map(|(_, v)| v.clone())
        .ok_or_else(|| "TODO.md is missing T11.105.8 (priority ordering item)".to_string())?;
    let flat = priority_item.get_str("raw_flat").unwrap_or("");
    let re_pm =
        Regex::new(r"(?i)one at a time:\s*(.*?)(?:\.\s*No new diagnostic subsystem\b(.*))?$")
            .unwrap();
    let pm = re_pm
        .find(flat)
        .ok_or_else(|| "cannot parse review priority ordering from T11.105.8".to_string())?;
    let order_segment = pm.group(flat, 1).unwrap_or("").trim().to_string();
    let rule_tail = pm.group(flat, 2).unwrap_or("").trim().to_string();
    let mut priority_order = Vec::new();
    let re_rank = Regex::new(r"^(\d+)\s+(.*)$").unwrap();
    let re_parallel = Regex::new(r"(?i)^parallel\s+").unwrap();
    let re_trailing = Regex::new(r"\s*\([^)]*\)\s*$").unwrap();
    for part in order_segment
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let (rank, text) = if let Some(m) = re_rank.find(part) {
            (
                m.group(part, 1).unwrap_or("").to_string(),
                m.group(part, 2).unwrap_or("").trim().to_string(),
            )
        } else {
            (
                "parallel".to_string(),
                re_parallel.sub(part, "").trim().to_string(),
            )
        };
        let refs = extract_refs(&text);
        let clean_text = re_trailing.sub(&text, "").trim().to_string();
        priority_order.push(obj(vec![
            ("rank", PValue::Str(rank)),
            ("label", PValue::Str(clean_text)),
            (
                "references",
                PValue::Arr(refs.iter().map(|r| PValue::Str(r.clone())).collect()),
            ),
            (
                "references_status",
                PValue::Arr(
                    refs.iter()
                        .map(|r| {
                            obj(vec![
                                ("to", PValue::Str(r.clone())),
                                ("to_status", PValue::str(target_status(r))),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]));
    }
    let raw_rule = if rule_tail.is_empty() {
        "No new diagnostic subsystem before existing components compose.".to_string()
    } else {
        format!("No new diagnostic subsystem {}", rule_tail.trim())
    };
    let re_acc_tail = Regex::new(r"\s*\*Acceptance:.*$").unwrap();
    let rule_sentence = re_acc_tail.sub(&raw_rule, "").trim().to_string();
    Ok(obj(vec![
        (
            "source",
            PValue::str("TODO.md + research/todo-open + research/todo-archive"),
        ),
        ("total_items", PValue::Int(all_items.len() as i64)),
        (
            "total_open_items",
            PValue::Int(all_items.iter().filter(|it| is_open(it)).count() as i64),
        ),
        (
            "open_items_in_review_intakes",
            PValue::Int(
                all_items
                    .iter()
                    .filter(|it| {
                        is_open(it)
                            && it
                                .get_str("section_title")
                                .unwrap_or("")
                                .to_ascii_lowercase()
                                .contains("review intake")
                    })
                    .count() as i64,
            ),
        ),
        ("current_window", PValue::Arr(current_section_titles)),
        ("intake_summaries", PValue::Arr(intake_summaries)),
        ("current_blockers", PValue::Arr(current_blockers)),
        ("dependency_edges", PValue::Arr(edges)),
        (
            "priority_ordering",
            obj(vec![
                ("source_item", PValue::str("T11.105.8")),
                ("items", PValue::Arr(priority_order)),
                ("rule", PValue::Str(rule_sentence)),
            ]),
        ),
    ]))
}

fn row_get<'a>(row: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    row.get(key).map(String::as_str).unwrap_or("")
}

fn counter_from_rows(rows: &[BTreeMap<String, String>], key: &str) -> Vec<(String, i64)> {
    sorted_counts(rows.iter().map(|r| row_get(r, key).to_string()))
}

pub fn derive_metrics(root: &Path) -> Result<PValue, String> {
    let cov_summary = load_json(root, "research/axis-a/coverage-summary.json")?;
    let cov_rows = load_csv(root, "research/axis-a/coverage.csv")?;
    let status_counts = counter_from_rows(&cov_rows, "status");
    let accepted_rows: Vec<&BTreeMap<String, String>> = cov_rows
        .iter()
        .filter(|r| row_get(r, "status") == "official_accepted")
        .collect();
    let accepted_by_arch =
        sorted_counts(accepted_rows.iter().map(|r| row_get(r, "arch").to_string()));
    let solver_counts = sorted_counts(
        accepted_rows
            .iter()
            .map(|r| row_get(r, "solver").to_string()),
    );
    let provenance_counts = sorted_counts(
        accepted_rows
            .iter()
            .map(|r| row_get(r, "provenance").to_string()),
    );
    let construction_prefix = sorted_counts(accepted_rows.iter().map(|r| {
        let c = row_get(r, "construction");
        if c.is_empty() {
            "unrecorded".to_string()
        } else {
            c.split_once(':').map(|(a, _)| a).unwrap_or(c).to_string()
        }
    }));
    if cov_rows.len() as i64 != cov_summary.get_i64("total").unwrap_or(-1) {
        return Err("coverage-summary.json total disagrees with coverage.csv rows".to_string());
    }
    if count_of(&status_counts, "official_accepted")
        != cov_summary.get_i64("official_accepted").unwrap_or(-1)
    {
        return Err(
            "coverage-summary.json official_accepted disagrees with coverage.csv".to_string(),
        );
    }
    if count_of(&status_counts, "unsupported") != cov_summary.get_i64("unsupported").unwrap_or(-1) {
        return Err("coverage-summary.json unsupported disagrees with coverage.csv".to_string());
    }
    for arch in ["arm", "x86"] {
        let summary_count = val(val(val(&cov_summary, "by_arch"), arch), "accepted")
            .as_i64()
            .unwrap_or(-1);
        if summary_count != count_of(&accepted_by_arch, arch) {
            return Err(format!(
                "coverage-summary.json by_arch.{arch} disagrees with coverage.csv"
            ));
        }
    }
    for (key, counts) in [
        ("provenance", &provenance_counts),
        ("construction", &construction_prefix),
    ] {
        if let Some(members) = cov_summary.get(key).and_then(PValue::as_obj) {
            for (value, count) in members {
                if count_of(counts, value) != count.as_i64().unwrap_or(0) {
                    return Err(format!(
                        "coverage-summary.json {key}.{value} disagrees with coverage.csv"
                    ));
                }
            }
        }
    }
    let mut construction_summary: Vec<(String, PValue)> = cov_summary
        .get("construction")
        .and_then(PValue::as_obj)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    if let Some((_, slot)) = construction_summary
        .iter_mut()
        .find(|(k, _)| k == "unrecorded")
    {
        *slot = PValue::Int(count_of(&construction_prefix, "unrecorded"));
    } else {
        construction_summary.push((
            "unrecorded".to_string(),
            PValue::Int(count_of(&construction_prefix, "unrecorded")),
        ));
    }
    let coverage = obj(vec![
        ("corpus", val(&cov_summary, "corpus").clone()),
        ("total", val(&cov_summary, "total").clone()),
        ("accepted", val(&cov_summary, "official_accepted").clone()),
        (
            "accepted_fraction",
            PValue::Str(pct(
                cov_summary.get_i64("official_accepted").unwrap_or(0),
                cov_summary.get_i64("total").unwrap_or(1),
            )),
        ),
        ("unsupported", val(&cov_summary, "unsupported").clone()),
        (
            "official_failure",
            val(&cov_summary, "official_failure").clone(),
        ),
        ("superseded", val(&cov_summary, "superseded").clone()),
        ("by_arch", val(&cov_summary, "by_arch").clone()),
        (
            "derived_by_arch_accepted",
            counts_to_value(&accepted_by_arch),
        ),
        ("provenance", val(&cov_summary, "provenance").clone()),
        ("construction", PValue::Obj(construction_summary)),
        ("solver", counts_to_value(&solver_counts)),
        (
            "sources",
            PValue::Arr(vec![
                PValue::str("research/axis-a/coverage-summary.json"),
                PValue::str("research/axis-a/coverage.csv"),
            ]),
        ),
    ]);

    // --- Strict self-containment ---
    let strict_json = load_json(
        root,
        "research/axis-a/self-containment-admission-status.json",
    )?;
    let scanner_json = load_json(root, "research/axis-a/answer-self-containment.json")?;
    if strict_json.get_str("schema") != Some("tekmerion.self-containment-admission-status.v1") {
        return Err("self-containment-admission-status.json schema mismatch".to_string());
    }
    let strict_summary = val(&strict_json, "summary");
    let strict_rows_val = val(&strict_json, "rows");
    let scanner_summary = val(&scanner_json, "summary");
    if strict_summary.as_obj().is_none() || strict_rows_val.as_arr().is_none() {
        return Err("self-containment admission status has malformed summary/rows".to_string());
    }
    if scanner_summary.as_obj().is_none() {
        return Err("answer-self-containment.json has malformed summary".to_string());
    }
    let strict_rows = strict_rows_val.as_arr().unwrap();
    if strict_rows.len() as i64 != cov_summary.get_i64("official_accepted").unwrap_or(-1) {
        return Err(
            "self-containment admission status row count disagrees with accepted ledger"
                .to_string(),
        );
    }
    let mut derived_strict_self = 0i64;
    let mut derived_strict_pending = 0i64;
    for row in strict_rows {
        let classification = row.get_str("classification");
        let eligible = row.get("strict_admission_eligible");
        let unbound = row.get("unbound_identifiers");
        let status = row.get_str("status");
        if classification == Some("self_contained_accepted")
            && matches!(eligible, Some(PValue::Bool(true)))
            && !truthy(unbound.unwrap_or(&PValue::Null))
            && status == Some("self_contained")
        {
            derived_strict_self += 1;
        }
        if classification == Some("pending_repair_unbound")
            && matches!(eligible, Some(PValue::Bool(false)))
            && truthy(unbound.unwrap_or(&PValue::Null))
            && status == Some("unbound")
        {
            derived_strict_pending += 1;
        }
    }
    if derived_strict_self + derived_strict_pending != strict_rows.len() as i64 {
        return Err(
            "self-containment admission status has unclassified or inconsistent rows".to_string(),
        );
    }
    if strict_rows.iter().any(|row| {
        matches!(
            row.get("strict_admission_eligible"),
            Some(PValue::Bool(true))
        ) && row.get_str("classification") != Some("self_contained_accepted")
    }) {
        return Err(
            "self-containment admission status marks a non-self-contained row eligible".to_string(),
        );
    }
    if strict_summary.get_i64("self_contained_accepted") != Some(derived_strict_self)
        || strict_summary.get_i64("pending_repair_unbound") != Some(derived_strict_pending)
        || strict_summary.get_i64("official_accepted_rows") != Some(strict_rows.len() as i64)
    {
        return Err(
            "self-containment admission status summary disagrees with its rows".to_string(),
        );
    }
    let strict_headline = format!(
        "{derived_strict_self} self-contained accepted + {derived_strict_pending} pending repair"
    );
    if strict_summary.get_str("strict_headline") != Some(strict_headline.as_str()) {
        return Err("self-containment admission status headline disagrees".to_string());
    }
    if scanner_summary.get_i64("self_contained_rows") != Some(derived_strict_self)
        || scanner_summary.get_i64("unbound_rows") != Some(derived_strict_pending)
        || scanner_summary.get_i64("accepted_rows") != Some(strict_rows.len() as i64)
    {
        return Err(
            "self-containment admission status disagrees with answer-self-containment.json"
                .to_string(),
        );
    }
    let strict_self_containment = obj(vec![
        (
            "official_accepted_rows",
            PValue::Int(strict_rows.len() as i64),
        ),
        ("self_contained_accepted", PValue::Int(derived_strict_self)),
        (
            "pending_repair_unbound",
            PValue::Int(derived_strict_pending),
        ),
        (
            "strict_admission_eligible_rows",
            PValue::Int(derived_strict_self),
        ),
        (
            "strict_admission_ineligible_rows",
            PValue::Int(derived_strict_pending),
        ),
        (
            "distinct_unbound_identifiers",
            val(strict_summary, "distinct_unbound_identifiers").clone(),
        ),
        (
            "unbound_identifier_occurrences",
            val(strict_summary, "unbound_identifier_occurrences").clone(),
        ),
        (
            "unbound_names",
            val(strict_summary, "unbound_names").clone(),
        ),
        ("strict_headline", PValue::Str(strict_headline.clone())),
        (
            "official_coverage_headline",
            val(strict_summary, "official_coverage")
                .get("headline")
                .cloned()
                .unwrap_or(PValue::Null),
        ),
        (
            "separate_from_official_coverage",
            PValue::Bool(truthy(val(&strict_json, "separate_from_official_coverage"))),
        ),
        (
            "coverage_mutated",
            PValue::Bool(truthy(val(&strict_json, "coverage_mutated"))),
        ),
        (
            "sources",
            PValue::Arr(vec![
                PValue::str("research/axis-a/self-containment-admission-status.json"),
                PValue::str("research/axis-a/answer-self-containment.json"),
                PValue::str("research/axis-a/coverage.csv"),
            ]),
        ),
    ]);

    // --- Clean provenance ---
    let clean_json = load_json(root, "research/axis-a/clean-provenance-status.json")?;
    if clean_json.get_str("schema") != Some("tekmerion.clean-provenance-status.v1") {
        return Err("clean-provenance-status.json schema mismatch".to_string());
    }
    let clean_counts = val(&clean_json, "counts");
    let clean_rule = val(&clean_json, "rule");
    let clean_included_val = val(&clean_json, "included_rows");
    let clean_excluded_val = val(&clean_json, "excluded_post_lock_rows");
    if clean_counts.as_obj().is_none()
        || clean_rule.as_obj().is_none()
        || clean_included_val.as_arr().is_none()
        || clean_excluded_val.as_arr().is_none()
    {
        return Err("clean-provenance-status.json is malformed".to_string());
    }
    let clean_included = clean_included_val.as_arr().unwrap();
    let clean_excluded = clean_excluded_val.as_arr().unwrap();
    let mut clean_included_tasks: Vec<String> = clean_included
        .iter()
        .filter(|r| r.as_obj().is_some())
        .map(|r| str_or_none(r.get("task")))
        .collect();
    clean_included_tasks.sort();
    let mut clean_excluded_tasks: Vec<String> = clean_excluded
        .iter()
        .filter(|r| r.as_obj().is_some())
        .map(|r| str_or_none(r.get("task")))
        .collect();
    clean_excluded_tasks.sort();
    if clean_included_tasks.len() != clean_included.len() {
        return Err("clean-provenance-status.json included row has no task".to_string());
    }
    if clean_excluded_tasks.len() != clean_excluded.len() {
        return Err("clean-provenance-status.json excluded row has no task".to_string());
    }
    if clean_counts.get_i64("official_accepted_rows") != Some(strict_rows.len() as i64) {
        return Err(
            "clean-provenance-status.json official_accepted_rows disagrees with accepted ledger"
                .to_string(),
        );
    }
    if clean_counts.get_i64("strict_self_contained_accepted") != Some(derived_strict_self) {
        return Err(
            "clean-provenance-status.json strict_self_contained_accepted disagrees".to_string(),
        );
    }
    if clean_counts.get_i64("strict_pending_repair") != Some(derived_strict_pending) {
        return Err("clean-provenance-status.json strict_pending_repair disagrees".to_string());
    }
    if clean_counts.get_i64("included_rows") != Some(clean_included.len() as i64) {
        return Err("clean-provenance-status.json included_rows count disagrees".to_string());
    }
    if clean_counts.get_i64("excluded_post_lock_rows") != Some(clean_excluded.len() as i64) {
        return Err("clean-provenance-status.json excluded rows count disagrees".to_string());
    }
    let included_set: BTreeSet<&str> = clean_included_tasks.iter().map(String::as_str).collect();
    let excluded_set: BTreeSet<&str> = clean_excluded_tasks.iter().map(String::as_str).collect();
    if !included_set.is_disjoint(&excluded_set) {
        return Err(
            "clean-provenance-status.json row appears as both included and excluded".to_string(),
        );
    }
    let accepted_task_set: BTreeSet<String> = accepted_rows
        .iter()
        .map(|r| row_get(r, "task").trim().to_string())
        .collect();
    if !included_set.iter().all(|t| accepted_task_set.contains(*t))
        || !excluded_set.iter().all(|t| accepted_task_set.contains(*t))
    {
        return Err(
            "clean-provenance-status.json lists a task outside official_accepted rows".to_string(),
        );
    }
    let strict_by_task: BTreeMap<String, &PValue> = strict_rows
        .iter()
        .map(|r| (str_or_none(r.get("task")), r))
        .collect();
    for row in clean_included {
        let task = str_or_none(row.get("task"));
        let strict_row = strict_by_task.get(&task);
        if strict_row
            .and_then(|r| r.get("strict_admission_eligible"))
            .and_then(PValue::as_bool)
            != Some(true)
        {
            return Err(format!(
                "clean-provenance-status.json included row {task} is not strict self-contained"
            ));
        }
        let exposure_classes_ok = row
            .get("origin_exposure_classes")
            .and_then(PValue::as_arr)
            .map(|a| a.len() == 1 && a[0].as_str() == Some("post-lock-no-human-proof-recorded"))
            .unwrap_or(false);
        if row.get_str("origin_exposure_summary") != Some("post-lock-no-human-proof-recorded")
            || !exposure_classes_ok
            || row.get_str("self_contained_status") != Some("self_contained")
            || !matches!(
                row.get("strict_admission_eligible"),
                Some(PValue::Bool(true))
            )
            || row.get_str("construction_lock_relation") != Some("post-lock")
        {
            return Err(format!(
                "clean-provenance-status.json included row {task} violates the published rule"
            ));
        }
    }
    if !matches!(
        clean_json.get("separate_from_official_coverage"),
        Some(PValue::Bool(true))
    ) || !matches!(
        clean_json.get("separate_from_strict_self_containment"),
        Some(PValue::Bool(true))
    ) {
        return Err("clean-provenance-status.json separation flags are not true".to_string());
    }
    if !matches!(
        clean_json.get("coverage_mutated"),
        Some(PValue::Bool(false))
    ) {
        return Err("clean-provenance-status.json reports coverage_mutated".to_string());
    }
    if !matches!(
        clean_json.get("independently_constructed_claim"),
        Some(PValue::Bool(false))
    ) {
        return Err(
            "clean-provenance-status.json must not claim independent construction".to_string(),
        );
    }
    let expected_prefix = format!(
        "{} post-lock clean-provenance self-contained accepted",
        clean_included.len()
    );
    if !clean_json
        .get_str("headline")
        .unwrap_or("")
        .starts_with(&expected_prefix)
    {
        return Err("clean-provenance-status.json headline disagrees with rows".to_string());
    }
    let clean_provenance = obj(vec![
        ("headline", val(&clean_json, "headline").clone()),
        ("count", PValue::Int(clean_included.len() as i64)),
        (
            "tasks",
            PValue::Arr(clean_included_tasks.into_iter().map(PValue::Str).collect()),
        ),
        ("rule_id", val(clean_rule, "id").clone()),
        ("rule_definition", val(clean_rule, "definition").clone()),
        (
            "post_lock_rows_exact_boundary",
            val(clean_counts, "post_lock_rows_exact_boundary").clone(),
        ),
        (
            "excluded_post_lock_rows",
            val(clean_counts, "excluded_post_lock_rows").clone(),
        ),
        (
            "excluded_tasks",
            PValue::Arr(clean_excluded_tasks.into_iter().map(PValue::Str).collect()),
        ),
        ("included_rows", clean_included_val.clone()),
        (
            "goal_metric",
            PValue::Bool(truthy(val(&clean_json, "goal_metric"))),
        ),
        ("separate_from_official_coverage", PValue::Bool(true)),
        ("separate_from_strict_self_containment", PValue::Bool(true)),
        ("independently_constructed_claim", PValue::Bool(false)),
        (
            "sources",
            PValue::Arr(vec![
                PValue::str("research/axis-a/clean-provenance-status.json"),
                PValue::str("research/axis-a/template-provenance-rows.json"),
                PValue::str("research/axis-a/template-provenance.json"),
                PValue::str("research/axis-a/self-containment-admission-status.json"),
                PValue::str("research/axis-a/coverage.csv"),
            ]),
        ),
    ]);

    // --- Emission census ---
    let emission_rows = load_csv(root, "research/axis-a/current-emission.csv")?;
    let emission_matches = counter_from_rows(&emission_rows, "matches");
    let emission_path = counter_from_rows(&emission_rows, "emission_path");
    let compiler_revision = counter_from_rows(&emission_rows, "compiler_revision");
    let emitter_sha = counter_from_rows(&emission_rows, "emitter_sha256");
    let emitter_bytes_sha = counter_from_rows(&emission_rows, "emitter_bytes_sha256");
    let emitter_source_sha = counter_from_rows(&emission_rows, "emitter_source_sha256");
    let arch_prefixes: BTreeSet<String> = emission_rows
        .iter()
        .map(|r| {
            row_get(r, "task")
                .split_once('.')
                .map(|(a, _)| a)
                .unwrap_or(row_get(r, "task"))
                .to_string()
        })
        .collect();
    let mut emitter_by_arch: Vec<(String, PValue)> = Vec::new();
    for arch in arch_prefixes {
        let em = sorted_counts(
            emission_rows
                .iter()
                .filter(|r| {
                    row_get(r, "task")
                        .split_once('.')
                        .map(|(a, _)| a)
                        .unwrap_or(row_get(r, "task"))
                        == arch
                })
                .map(|r| row_get(r, "emitter_sha256").to_string()),
        );
        if em.is_empty() {
            return Err(format!(
                "current-emission.csv has no emitters for arch {arch}"
            ));
        }
        if em.len() == 1 {
            let (sha, count) = &em[0];
            emitter_by_arch.push((
                arch,
                obj(vec![
                    ("emitter_sha256", PValue::Str(sha.clone())),
                    ("rows", PValue::Int(*count)),
                ]),
            ));
        } else {
            // Historical rows and newly admitted rows can record different
            // emitter binaries (debug vs frozen release). Surface the exact
            // per-emitter counts instead of refusing or hiding the mix.
            let total: i64 = em.iter().map(|(_, count)| *count).sum();
            emitter_by_arch.push((
                arch,
                obj(vec![
                    ("emitter_sha256", PValue::Str("mixed".into())),
                    ("emitters", counts_to_value(&em)),
                    ("rows", PValue::Int(total)),
                ]),
            ));
        }
    }
    let emission = obj(vec![
        ("rows", PValue::Int(emission_rows.len() as i64)),
        ("matches", counts_to_value(&emission_matches)),
        ("emission_path", counts_to_value(&emission_path)),
        ("compiler_revision", counts_to_value(&compiler_revision)),
        ("emitter_sha256", counts_to_value(&emitter_sha)),
        ("emitter_bytes_sha256", counts_to_value(&emitter_bytes_sha)),
        (
            "emitter_source_sha256",
            counts_to_value(&emitter_source_sha),
        ),
        ("emitter_by_arch", PValue::Obj(emitter_by_arch)),
        (
            "source",
            PValue::str("research/axis-a/current-emission.csv"),
        ),
    ]);

    // --- Evidence dimensions ---
    let dim_rows = load_csv(root, "research/axis-a/evidence-dimensions.csv")?;
    let dim_columns = [
        "historically_accepted",
        "valid_proof",
        "currently_reproducible",
        "dependency_closed",
        "artifact_bound",
        "independently_constructed",
        "statement_bound",
        "revoked",
        "currently_admissible",
        "engine_freeze_match",
    ];
    let mut dim_counts: Vec<(String, PValue)> = Vec::new();
    for col in dim_columns {
        dim_counts.push((
            col.to_string(),
            counts_to_value(&counter_from_rows(&dim_rows, col)),
        ));
    }
    let dim_counts_value = PValue::Obj(dim_counts.clone());
    let completeness_json = load_json(root, "research/axis-a/evidence-record-completeness.json")?;
    let cs = val(&completeness_json, "summary");
    let gap_plan = completeness_json
        .get("gap_plan")
        .cloned()
        .unwrap_or(PValue::Arr(vec![]));
    let gap_plan_arr = gap_plan
        .as_arr()
        .ok_or_else(|| "evidence-record-completeness gap_plan is not a list".to_string())?;
    if gap_plan_arr.len() as i64 != cs.get_i64("gap_rows").unwrap_or(-1) {
        return Err(
            "evidence-record-completeness gap_plan rows disagree with summary.gap_rows".to_string(),
        );
    }
    let mut plan_gap_class: BTreeMap<String, i64> = BTreeMap::new();
    let mut plan_components: BTreeMap<String, i64> = BTreeMap::new();
    let mut plan_batches: BTreeMap<String, i64> = BTreeMap::new();
    let mut row_class_counts: Vec<(String, i64)> = vec![
        ("permanently-unrecorded".to_string(), 0),
        ("policy-superseded".to_string(), 0),
        ("recoverable-from-stored-bytes".to_string(), 0),
    ];
    let mut rows_with_both = 0i64;
    for entry in gap_plan_arr {
        let components = entry
            .get("components")
            .and_then(PValue::as_arr)
            .unwrap_or(&[]);
        let mut row_classes: BTreeSet<String> = BTreeSet::new();
        for comp in components {
            let cls = str_or_none(comp.get("classification"));
            *plan_gap_class.entry(cls.clone()).or_insert(0) += 1;
            let component = str_or_none(comp.get("component"));
            *plan_components.entry(component).or_insert(0) += 1;
            row_classes.insert(cls);
        }
        for (name, count) in row_class_counts.iter_mut() {
            if row_classes.contains(name) {
                *count += 1;
            }
        }
        if row_classes.contains("permanently-unrecorded")
            && row_classes.contains("policy-superseded")
        {
            rows_with_both += 1;
        }
        let batch = str_or_none(entry.get("schedule_batch"));
        *plan_batches.entry(batch).or_insert(0) += 1;
    }
    let cs_class_counts = val(cs, "class_counts");
    if let Some(members) = cs_class_counts.as_obj() {
        for (name, count) in members {
            if plan_gap_class.get(name).copied().unwrap_or(0) != count.as_i64().unwrap_or(0) {
                return Err("evidence-record-completeness gap_plan classes disagree with summary.class_counts".to_string());
            }
        }
        for name in plan_gap_class.keys() {
            if cs_class_counts.get(name).is_none() {
                return Err("evidence-record-completeness gap_plan classes disagree with summary.class_counts".to_string());
            }
        }
    }
    let mut expected_components: BTreeMap<String, i64> = BTreeMap::new();
    if let Some(members) = cs.get("gap_counts_by_component").and_then(PValue::as_obj) {
        for (name, count) in members {
            let n = count.as_i64().unwrap_or(0);
            if n != 0 {
                expected_components.insert(name.clone(), n);
            }
        }
    }
    if plan_components != expected_components {
        return Err("evidence-record-completeness gap_plan components disagree with summary.gap_counts_by_component".to_string());
    }
    let mut expected_batches: BTreeMap<String, i64> = BTreeMap::new();
    if let Some(members) = cs
        .get("gap_rows_by_schedule_batch")
        .and_then(PValue::as_obj)
    {
        for (name, count) in members {
            expected_batches.insert(name.clone(), count.as_i64().unwrap_or(0));
        }
    }
    if plan_batches != expected_batches {
        return Err("evidence-record-completeness gap_plan batches disagree with summary.gap_rows_by_schedule_batch".to_string());
    }
    let completeness = obj(vec![
        ("schema", val(&completeness_json, "schema").clone()),
        ("metric", val(&completeness_json, "metric").clone()),
        ("rows", val(cs, "rows").clone()),
        (
            "fully_complete_rows",
            val(cs, "fully_complete_rows").clone(),
        ),
        ("gap_rows", val(cs, "gap_rows").clone()),
        ("gaps", val(cs, "gaps").clone()),
        ("components", val(cs, "components").clone()),
        ("class_counts", val(cs, "class_counts").clone()),
        (
            "gap_counts_by_component",
            val(cs, "gap_counts_by_component").clone(),
        ),
        (
            "gap_rows_by_schedule_batch",
            val(cs, "gap_rows_by_schedule_batch").clone(),
        ),
        ("incomplete_rows", PValue::Int(gap_plan_arr.len() as i64)),
        (
            "incomplete_row_classes",
            PValue::Obj(
                row_class_counts
                    .iter()
                    .map(|(k, v)| (k.clone(), PValue::Int(*v)))
                    .collect(),
            ),
        ),
        (
            "rows_with_permanent_and_superseded",
            PValue::Int(rows_with_both),
        ),
        (
            "incomplete_rows_by_schedule_batch",
            PValue::Obj(
                plan_batches
                    .iter()
                    .map(|(k, v)| (k.clone(), PValue::Int(*v)))
                    .collect(),
            ),
        ),
        (
            "source",
            PValue::str("research/axis-a/evidence-record-completeness.json"),
        ),
    ]);
    let evidence = obj(vec![
        ("rows", PValue::Int(dim_rows.len() as i64)),
        ("counts", dim_counts_value.clone()),
        ("record_completeness", completeness),
        (
            "sources",
            PValue::Arr(vec![
                PValue::str("research/axis-a/evidence-dimensions.csv"),
                PValue::str("research/axis-a/evidence-record-completeness.json"),
            ]),
        ),
    ]);
    if emission_rows.len() as i64
        != cov_rows.len() as i64 - cov_summary.get_i64("unsupported").unwrap_or(0)
    {
        return Err("current-emission.csv row count disagrees with accepted ledger".to_string());
    }
    if dim_rows.len() as i64 != cov_summary.get_i64("official_accepted").unwrap_or(-1) {
        return Err("evidence-dimensions.csv row count disagrees with accepted ledger".to_string());
    }
    let currently_repro = dim_counts
        .iter()
        .find(|(k, _)| k == "currently_reproducible")
        .and_then(|(_, v)| v.as_obj())
        .map(|members| {
            members
                .iter()
                .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();
    let emission_matches_map: BTreeMap<String, i64> = emission_matches.iter().cloned().collect();
    if emission_matches_map != currently_repro {
        return Err(
            "current-emission.csv matches disagree with evidence-dimensions currently_reproducible"
                .to_string(),
        );
    }
    if cs.get_i64("rows") != Some(dim_rows.len() as i64) {
        return Err(
            "evidence-record-completeness rows disagree with evidence-dimensions".to_string(),
        );
    }

    // --- Exposure / disclosure / reserve ---
    let exposure_json = load_json(root, "research/axis-a/construction-exposure.json")?;
    let exp_summary = val(&exposure_json, "summary");
    let exp_targets = val(&exposure_json, "targets");
    let exp_targets_arr = exp_targets
        .as_arr()
        .ok_or_else(|| "construction-exposure targets not list".to_string())?;
    let class_counts = sorted_counts(
        exp_targets_arr
            .iter()
            .map(|t| t.get_str("exposure_class").unwrap_or("None").to_string()),
    );
    if exp_summary.get_i64("total") != Some(exp_targets_arr.len() as i64) {
        return Err("construction-exposure summary.total disagrees with targets".to_string());
    }
    if exp_summary.get_i64("development-exposed")
        != Some(count_of(&class_counts, "development-exposed"))
    {
        return Err("construction-exposure development-exposed count disagrees".to_string());
    }
    if exp_summary.get_i64("candidate-clean") != Some(count_of(&class_counts, "candidate-clean")) {
        return Err("construction-exposure candidate-clean count disagrees".to_string());
    }
    if exp_summary.get_i64("unknown") != Some(count_of(&class_counts, "unknown")) {
        return Err("construction-exposure unknown count disagrees".to_string());
    }
    let kernel_checked = exp_targets_arr
        .iter()
        .filter(|t| {
            matches!(
                t.get("kernel_checked_by_constructor"),
                Some(PValue::Bool(true))
            )
        })
        .count() as i64;
    if exp_summary.get_i64("kernel_checked") != Some(kernel_checked) {
        return Err("construction-exposure kernel_checked count disagrees".to_string());
    }
    let exposure = obj(vec![
        ("schema", val(&exposure_json, "schema").clone()),
        (
            "generated_for",
            val(&exposure_json, "generated_for").clone(),
        ),
        (
            "source_receipt",
            val(&exposure_json, "source_receipt").clone(),
        ),
        ("summary", exp_summary.clone()),
        ("ruling", val(&exposure_json, "ruling").clone()),
        ("disclosure", val(&exposure_json, "disclosure").clone()),
        (
            "source",
            PValue::str("research/axis-a/construction-exposure.json"),
        ),
    ]);
    let allowlist_json = load_json(root, "research/axis-a/disclosed-development-allowlist.json")?;
    let disclosure = val(&exposure_json, "disclosure");
    let spent_obj = val(&allowlist_json, "spent");
    let spent_count = spent_obj.as_obj().map(|o| o.len() as i64).unwrap_or(0);
    let grammar_blocked = disclosure.get_i64("grammar_blocked_count").unwrap_or(0);
    let total_disclosed = disclosure.get_i64("count").unwrap_or(0);
    if spent_count + grammar_blocked != total_disclosed {
        return Err(
            "disclosed allow-list count does not sum with grammar-blocked count".to_string(),
        );
    }
    let mut spent_tasks: Vec<String> = spent_obj
        .as_obj()
        .map(|o| o.iter().map(|(k, _)| k.clone()).collect())
        .unwrap_or_default();
    spent_tasks.sort();
    let disclosed = obj(vec![
        ("spent_manifest_count", PValue::Int(spent_count)),
        ("grammar_blocked_count", PValue::Int(grammar_blocked)),
        ("total_disclosed", PValue::Int(total_disclosed)),
        ("permanent", val(disclosure, "permanent").clone()),
        ("decision", val(&allowlist_json, "decision").clone()),
        (
            "note",
            allowlist_json
                .get("note")
                .cloned()
                .unwrap_or_else(|| PValue::str("")),
        ),
        (
            "spent_tasks",
            PValue::Arr(spent_tasks.into_iter().map(PValue::Str).collect()),
        ),
        (
            "source",
            PValue::str("research/axis-a/disclosed-development-allowlist.json"),
        ),
    ]);
    let reserve_source = "research/axis-a/sealed-reserve.json";
    let spent_source = "research/axis-a/sealed-reserve-spent.json";
    let reserve_json = load_json(root, reserve_source)?;
    let reserve_tasks_val = val(&reserve_json, "tasks");
    let mut reserve_tasks: Vec<String> = reserve_tasks_val
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(|t| t.as_str().unwrap_or("").to_string())
        .collect();
    reserve_tasks.sort();
    let reserve_text = format!("{}\n", reserve_tasks.join("\n"));
    let recomputed_reserve_sha = sha256_bytes(reserve_text.as_bytes());
    if reserve_tasks.len() as i64 != reserve_json.get_i64("size").unwrap_or(-1) {
        return Err("sealed-reserve size disagrees with task list".to_string());
    }
    if reserve_json.get_str("sha256") != Some(recomputed_reserve_sha.as_str()) {
        return Err("sealed-reserve task digest disagrees with manifest sha256".to_string());
    }
    let mut reserve = obj(vec![
        ("schema", val(&reserve_json, "schema").clone()),
        ("generated_for", val(&reserve_json, "generated_for").clone()),
        ("seed", val(&reserve_json, "seed").clone()),
        ("seed_sha256", val(&reserve_json, "seed_sha256").clone()),
        ("size", val(&reserve_json, "size").clone()),
        ("task_count", PValue::Int(reserve_tasks.len() as i64)),
        ("sha256", val(&reserve_json, "sha256").clone()),
        ("digest_matches_tasks", PValue::Bool(true)),
        ("algorithm", val(&reserve_json, "algorithm").clone()),
        ("filter", val(&reserve_json, "filter").clone()),
        ("note", val(&reserve_json, "note").clone()),
        (
            "spent_status",
            PValue::str(
                "not recorded in the manifest; any spend requires a preregistered sealed run",
            ),
        ),
        ("spent_count", PValue::Int(0)),
        ("spent_tasks", PValue::Arr(vec![])),
        ("active_size", val(&reserve_json, "size").clone()),
        (
            "active_task_list_sha256",
            val(&reserve_json, "sha256").clone(),
        ),
        ("archived_v1", PValue::Null),
        ("archived_v1_sha256", PValue::Null),
        ("archived_v1_ots", PValue::Null),
        ("archived_v1_ots_sha256", PValue::Null),
        ("original_size", PValue::Null),
        ("original_file_sha256", PValue::Null),
        ("original_task_list_sha256", PValue::Null),
        ("run_label", PValue::Null),
        ("preregistration", PValue::Null),
        ("preregistration_present", PValue::Bool(false)),
        ("spent_source", PValue::Null),
        (
            "tasks",
            PValue::Arr(reserve_tasks.iter().cloned().map(PValue::Str).collect()),
        ),
        ("source", PValue::str(reserve_source)),
        ("sources", PValue::Arr(vec![PValue::str(reserve_source)])),
    ]);
    let spent_path = root.join(spent_source);
    if spent_path.exists() {
        let spent_text = read_text(&spent_path)?;
        let spent_json = read_json_from_text(&spent_text)?;
        if spent_json.as_obj().is_none() {
            return Err("sealed-reserve-spent manifest is not an object".to_string());
        }
        if spent_json.get_str("schema") != Some("tekmerion.sealed-reserve-spent/v1") {
            return Err(
                "sealed-reserve-spent schema is not tekmerion.sealed-reserve-spent/v1".to_string(),
            );
        }
        let required = [
            "spent",
            "active_size",
            "active_file_sha256",
            "active_task_list_sha256",
            "archived_v1",
            "archived_v1_sha256",
            "archived_v1_ots",
            "archived_v1_ots_sha256",
            "run_label",
        ];
        let missing: Vec<&str> = required
            .iter()
            .copied()
            .filter(|key| spent_json.get(key).is_none())
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "sealed-reserve-spent missing required fields: {}",
                missing.join(", ")
            ));
        }
        let spent_map = val(&spent_json, "spent");
        if spent_map.as_obj().is_none() {
            return Err("sealed-reserve-spent spent field is not an object".to_string());
        }
        let mut spent_tasks: Vec<String> = spent_map
            .as_obj()
            .map(|o| o.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default();
        spent_tasks.sort();
        let active_size = val(&spent_json, "active_size");
        if active_size.as_i64() != reserve_json.get_i64("size") {
            return Err(
                "sealed-reserve-spent active_size disagrees with active reserve size".to_string(),
            );
        }
        if spent_json.get_str("active_task_list_sha256") != reserve_json.get_str("sha256") {
            return Err(
                "sealed-reserve-spent active_task_list_sha256 disagrees with active reserve sha256"
                    .to_string(),
            );
        }
        let active_file_sha = sha256_file_bytes(&root.join(reserve_source))?;
        if spent_json.get_str("active_file_sha256") != Some(active_file_sha.as_str()) {
            return Err(
                "sealed-reserve-spent active_file_sha256 disagrees with active reserve file"
                    .to_string(),
            );
        }
        let reserve_set: BTreeSet<&str> = reserve_tasks.iter().map(String::as_str).collect();
        let overlap: Vec<&str> = spent_tasks
            .iter()
            .map(String::as_str)
            .filter(|id| reserve_set.contains(id))
            .collect();
        if !overlap.is_empty() {
            return Err(format!(
                "sealed-reserve-spent spent ids are still in the active reserve: {}",
                overlap
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let original_size = spent_json
            .get("original_size")
            .cloned()
            .unwrap_or(PValue::Null);
        if !original_size.is_null()
            && original_size.as_i64()
                != Some(
                    active_size.as_i64().unwrap_or(0)
                        + spent_map.as_obj().map(|o| o.len() as i64).unwrap_or(0),
                )
        {
            return Err(
                "sealed-reserve-spent original_size disagrees with active_size + spent count"
                    .to_string(),
            );
        }
        let preregistration = spent_json
            .get("preregistration")
            .cloned()
            .unwrap_or(PValue::Null);
        if !preregistration.is_null() && preregistration.as_str().is_none() {
            return Err("sealed-reserve-spent preregistration is not a string path".to_string());
        }
        let prereg_present = preregistration
            .as_str()
            .map(|p| !p.is_empty() && root.join(p).is_file())
            .unwrap_or(false);
        reserve.set("spent_status", PValue::str("recorded"));
        reserve.set("spent_count", PValue::Int(spent_tasks.len() as i64));
        reserve.set(
            "spent_tasks",
            PValue::Arr(spent_tasks.iter().cloned().map(PValue::Str).collect()),
        );
        reserve.set("active_size", active_size.clone());
        reserve.set(
            "active_task_list_sha256",
            val(&spent_json, "active_task_list_sha256").clone(),
        );
        reserve.set(
            "archived_v1",
            spent_json
                .get("archived_v1")
                .cloned()
                .unwrap_or(PValue::Null),
        );
        reserve.set(
            "archived_v1_sha256",
            spent_json
                .get("archived_v1_sha256")
                .cloned()
                .unwrap_or(PValue::Null),
        );
        reserve.set(
            "archived_v1_ots",
            spent_json
                .get("archived_v1_ots")
                .cloned()
                .unwrap_or(PValue::Null),
        );
        reserve.set(
            "archived_v1_ots_sha256",
            spent_json
                .get("archived_v1_ots_sha256")
                .cloned()
                .unwrap_or(PValue::Null),
        );
        reserve.set("original_size", original_size);
        reserve.set(
            "original_file_sha256",
            spent_json
                .get("original_file_sha256")
                .cloned()
                .unwrap_or(PValue::Null),
        );
        reserve.set(
            "original_task_list_sha256",
            spent_json
                .get("original_task_list_sha256")
                .cloned()
                .unwrap_or(PValue::Null),
        );
        reserve.set(
            "run_label",
            spent_json.get("run_label").cloned().unwrap_or(PValue::Null),
        );
        reserve.set("preregistration", preregistration);
        reserve.set("preregistration_present", PValue::Bool(prereg_present));
        reserve.set("spent_source", PValue::str(spent_source));
        reserve.set(
            "source",
            PValue::Str(format!("{reserve_source}; {spent_source}")),
        );
        reserve.set(
            "sources",
            PValue::Arr(vec![PValue::str(reserve_source), PValue::str(spent_source)]),
        );
    }

    // --- Bridge dependencies ---
    let bridge_json = load_json(root, "research/axis-a/bridge-dependencies.json")?;
    let bridge_agg = val(&bridge_json, "aggregate");
    let bridge_tasks = val(&bridge_json, "tasks")
        .as_arr()
        .ok_or_else(|| "bridge tasks not list".to_string())?;
    if bridge_agg.get_i64("task_count") != Some(bridge_tasks.len() as i64) {
        return Err("bridge-dependencies task_count disagrees with tasks list".to_string());
    }
    let bridge = obj(vec![
        ("schema", val(&bridge_json, "schema").clone()),
        ("source", val(&bridge_json, "source").clone()),
        ("task_count", PValue::Int(bridge_tasks.len() as i64)),
        (
            "task_rows_with_kept_names",
            PValue::Int(
                bridge_tasks
                    .iter()
                    .filter(|t| truthy(val(t, "kept_names")))
                    .count() as i64,
            ),
        ),
        (
            "task_rows_with_refusal",
            PValue::Int(
                bridge_tasks
                    .iter()
                    .filter(|t| truthy(val(t, "refused")))
                    .count() as i64,
            ),
        ),
        (
            "aggregate",
            obj(vec![
                ("accepted_count", val(bridge_agg, "accepted_count").clone()),
                ("refused_count", val(bridge_agg, "refused_count").clone()),
                (
                    "nonzero_kept_count",
                    val(bridge_agg, "nonzero_kept_count").clone(),
                ),
                ("task_count", val(bridge_agg, "task_count").clone()),
                ("total_bytes", val(bridge_agg, "total_bytes").clone()),
                ("total_phrases", val(bridge_agg, "total_phrases").clone()),
                (
                    "accepted_sum_kept_bytes",
                    val(bridge_agg, "accepted_sum_kept_bytes").clone(),
                ),
                (
                    "accepted_sum_kept_phrases",
                    val(bridge_agg, "accepted_sum_kept_phrases").clone(),
                ),
                (
                    "accepted_sum_total_bytes",
                    val(bridge_agg, "accepted_sum_total_bytes").clone(),
                ),
                (
                    "accepted_sum_total_phrases",
                    val(bridge_agg, "accepted_sum_total_phrases").clone(),
                ),
                (
                    "distinct_kept_names",
                    val(bridge_agg, "distinct_kept_names").clone(),
                ),
            ]),
        ),
        (
            "source_file",
            PValue::str("research/axis-a/bridge-dependencies.json"),
        ),
    ]);

    let mut records = Vec::new();
    let records_dir = root.join("research/axis-a/construction-records");
    let mut record_paths: Vec<PathBuf> = fs::read_dir(&records_dir)
        .map(|read| {
            read.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.ends_with(".construction.json"))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    record_paths.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    for path in record_paths {
        let rec = read_json_from_text(&read_text(&path)?)?;
        let evidence = rec.get("evidence").and_then(PValue::as_arr).unwrap_or(&[]);
        let hand_choices = rec.get("hand_choices");
        let hand_count = hand_choices
            .and_then(|h| h.get("count"))
            .cloned()
            .unwrap_or(PValue::Null);
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        records.push(obj(vec![
            ("task", val(&rec, "task").clone()),
            ("schema", val(&rec, "schema").clone()),
            ("method", val(&rec, "method").clone()),
            (
                "independently_constructed",
                val(&rec, "independently_constructed").clone(),
            ),
            (
                "emitter_reproduces",
                val(&rec, "emitter_reproduces").clone(),
            ),
            ("hand_choices_count", hand_count),
            ("evidence_count", PValue::Int(evidence.len() as i64)),
            (
                "evidence_paths",
                PValue::Arr(
                    evidence
                        .iter()
                        .map(|e| {
                            e.get_str("path")
                                .map(PValue::str)
                                .unwrap_or_else(|| PValue::str(""))
                        })
                        .collect(),
                ),
            ),
            ("source", PValue::Str(rel)),
        ]));
    }

    let todo = derive_todo(root)?;
    let objectives = vec![
        obj(vec![
            ("key", PValue::str("coverage")),
            ("name", PValue::str("Coverage")),
            ("question", PValue::str("How much of the pinned public functional-correctness corpus is answered and accepted under a named measurement rule?")),
            ("pointer", PValue::str("research/axis-a/coverage-summary.json; research/CLAIMS.md §(i)")),
        ]),
        obj(vec![
            ("key", PValue::str("generality")),
            ("name", PValue::str("Generality")),
            ("question", PValue::str("Does the frozen constructor transfer to unseen families, widths, schedules and architectures without per-target fitting?")),
            ("pointer", PValue::str("research/CLAIMS.md §(iv); research/axis-a/construction-exposure.json")),
        ]),
        obj(vec![
            ("key", PValue::str("efficiency")),
            ("name", PValue::str("Efficiency")),
            ("question", PValue::str("What is the proof-checking and evidence-size cost relative to the human reference at matched scope?")),
            ("pointer", PValue::str("README.md Results; research/CLAIMS.md generalisation metrics")),
        ]),
        obj(vec![
            ("key", PValue::str("soundness")),
            ("name", PValue::str("Soundness")),
            ("question", PValue::str("Is construction connected to a trusted kernel and is the checker's own soundness/refinement established?")),
            ("pointer", PValue::str("research/CLAIMS.md §(ii); T11.104.13 / T11.105.4")),
        ]),
        obj(vec![
            ("key", PValue::str("assurance")),
            ("name", PValue::str("Assurance")),
            ("question", PValue::str("Is evidence dependency-closed, independently constructed and bound to current artifacts and disclosure state?")),
            ("pointer", PValue::str("research/axis-a/evidence-dimensions.csv; research/CLAIMS.md §(iii)")),
        ]),
    ];
    let _ = &class_counts;
    Ok(obj(vec![
        ("schema", PValue::str("tekmerion.research-dashboard.v1")),
        ("generated_by", PValue::str("tools/research_dashboard.py")),
        (
            "kind",
            PValue::str("documentation-summary-revision-not-new-research-result"),
        ),
        ("scope_statement", PValue::str(SCOPE_STATEMENT)),
        ("coverage", coverage),
        ("strict_self_containment", strict_self_containment),
        ("clean_provenance", clean_provenance),
        ("emission", emission),
        ("evidence", evidence),
        ("exposure", exposure),
        ("disclosed", disclosed),
        ("reserve", reserve),
        ("bridge_dependencies", bridge),
        ("construction_records", PValue::Arr(records)),
        ("todo", todo),
        ("objectives", PValue::Arr(objectives)),
    ]))
}

fn sha256_file_bytes(path: &Path) -> Result<String, String> {
    let data =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    Ok(sha256_bytes(&data))
}

// Remaining rendering and check code is appended below.
pub fn render_json(m: &PValue) -> String {
    format!("{}\n", m.dumps_pretty(2, true, false))
}

fn cell(value: &str) -> String {
    value
        .replace('|', "\\|")
        .replace('\n', " ")
        .trim()
        .to_string()
}

fn table(headers: &[&str], rows: &[Vec<String>]) -> Vec<String> {
    let mut out = vec![
        format!("| {} |", headers.join(" | ")),
        format!(
            "| {} |",
            headers
                .iter()
                .map(|_| "---")
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    ];
    for row in rows {
        out.push(format!(
            "| {} |",
            row.iter().map(|v| cell(v)).collect::<Vec<_>>().join(" | ")
        ));
    }
    out
}

fn join_counts(counts: &PValue) -> String {
    let items = counts.as_obj().unwrap_or(&[]);
    items
        .iter()
        .map(|(k, v)| format!("{k} {}", v.as_i64().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn single_key(counts: &PValue) -> String {
    let items = counts.as_obj().unwrap_or(&[]);
    if items.len() == 1 {
        items[0].0.clone()
    } else {
        "none".to_string()
    }
}

fn get_int(value: &PValue, key: &str) -> i64 {
    value.get(key).and_then(PValue::as_i64).unwrap_or(0)
}

fn get_str_or(value: &PValue, key: &str, default: &str) -> String {
    value.get_str(key).unwrap_or(default).to_string()
}

pub fn metric_rows(m: &PValue) -> Vec<Vec<String>> {
    let c = val(m, "coverage");
    let e = val(m, "emission");
    let dim = val(m, "evidence");
    let cs = val(dim, "record_completeness");
    let exp = val(val(m, "exposure"), "summary");
    let disc = val(val(m, "exposure"), "disclosure");
    let dis = val(m, "disclosed");
    let res = val(m, "reserve");
    let b = val(m, "bridge_dependencies");
    let agg = val(b, "aggregate");
    let by_arch = val(c, "by_arch");
    let arm = val(by_arch, "arm");
    let x86 = val(by_arch, "x86");
    let arm_total = get_int(arm, "accepted")
        + get_int(arm, "unsupported")
        + get_int(arm, "official_failure")
        + get_int(arm, "superseded");
    let x86_total = get_int(x86, "accepted")
        + get_int(x86, "unsupported")
        + get_int(x86, "official_failure")
        + get_int(x86, "superseded");
    let dim_counts = val(dim, "counts");
    let strict_sc = val(m, "strict_self_containment");
    let clean = val(m, "clean_provenance");
    let construction_generated = val(val(c, "construction"), "generated")
        .as_i64()
        .unwrap_or(0);
    let construction_transplanted = val(val(c, "construction"), "transplanted")
        .as_i64()
        .unwrap_or(0);
    let construction_unrecorded = val(val(c, "construction"), "unrecorded")
        .as_i64()
        .unwrap_or(0);
    let emitter_by_arch = val(e, "emitter_by_arch")
        .as_obj()
        .unwrap_or(&[])
        .iter()
        .map(|(arch, info)| {
            if let Some(emitters) = info.get("emitters").and_then(PValue::as_obj) {
                let parts = emitters
                    .iter()
                    .map(|(sha, count)| format!("`{sha}` ({})", count.as_i64().unwrap_or(0)))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{arch} mixed emitters [{parts}] ({} rows)",
                    get_int(info, "rows")
                )
            } else {
                format!(
                    "{arch} `{}` ({} rows)",
                    info.get_str("emitter_sha256").unwrap_or(""),
                    get_int(info, "rows")
                )
            }
        })
        .collect::<Vec<_>>()
        .join("; ");

    let mut rows: Vec<Vec<String>> = vec![
        vec![
            "Ledger accepted coverage (Counter 1)".to_string(),
            format!(
                "{} / {} ({})",
                get_int(c, "accepted"),
                get_int(c, "total"),
                get_str_or(c, "accepted_fraction", "")
            ),
            "`status = official_accepted` in `coverage.csv` (retrospective development acceptance)".to_string(),
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Strict self-containment admission (existing rows)".to_string(),
            format!(
                "{} ({} official accepted rows; {} distinct unbound identifiers, {} occurrences; official ledger remains {}; strict gate applies to existing rows)",
                get_str_or(strict_sc, "strict_headline", ""),
                get_int(strict_sc, "official_accepted_rows"),
                strict_sc.get("distinct_unbound_identifiers").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                strict_sc.get("unbound_identifier_occurrences").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                get_str_or(strict_sc, "official_coverage_headline", "")
            ),
            "committed per-row strict status; separate strict admission dimension (pending-repair rows cannot pass strict admission; no coverage cell edited)".to_string(),
            "`research/axis-a/self-containment-admission-status.json`; `research/axis-a/answer-self-containment.json`; `research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Third headline: post-lock clean-provenance self-contained accepted".to_string(),
            format!(
                "{} ({} post-lock rows at the exact decision-0002 boundary; {} excluded for consulted/mixed/unknown provenance; separate from the {} historical, the {} strict self-contained + {} pending repair, and any independent-construction claim; goal metric to grow)",
                clean.get("headline").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                clean.get("post_lock_rows_exact_boundary").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                clean.get("excluded_post_lock_rows").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                get_int(c, "accepted"),
                get_int(strict_sc, "self_contained_accepted"),
                get_int(strict_sc, "pending_repair_unbound")
            ),
            format!(
                "rule `{}`: {}",
                get_str_or(clean, "rule_id", ""),
                get_str_or(clean, "rule_definition", "")
            ),
            "`research/axis-a/clean-provenance-status.json`; `research/axis-a/template-provenance-rows.json`; `research/axis-a/template-provenance.json`; `research/axis-a/self-containment-admission-status.json`".to_string(),
        ],
        vec![
            "Unsupported tasks".to_string(),
            get_int(c, "unsupported").to_string(),
            "`status = unsupported` rows in `coverage.csv`".to_string(),
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Recorded official failures / superseded".to_string(),
            format!("{} / {}", get_int(c, "official_failure"), get_int(c, "superseded")),
            "`official_failure` and `superseded` fields".to_string(),
            "`research/axis-a/coverage-summary.json`".to_string(),
        ],
        vec![
            "Accepted by architecture".to_string(),
            format!(
                "ARM {} / {}; x86 {} / {}",
                get_int(arm, "accepted"), arm_total, get_int(x86, "accepted"), x86_total
            ),
            "`by_arch` accepted counts, cross-checked against `coverage.csv`".to_string(),
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Provenance (accepted rows)".to_string(),
            format!(
                "{} structural / {} ported / {} mixed",
                val(val(c, "provenance"), "structural").as_i64().unwrap_or(0),
                val(val(c, "provenance"), "ported").as_i64().unwrap_or(0),
                val(val(c, "provenance"), "mixed").as_i64().unwrap_or(0)
            ),
            "`provenance` column over accepted rows".to_string(),
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Construction (accepted rows)".to_string(),
            format!(
                "{construction_generated} generated / {construction_transplanted} transplanted / {construction_unrecorded} unrecorded"
            ),
            "construction prefix over accepted rows".to_string(),
            "`research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Solver split (accepted rows)".to_string(),
            format!(
                "{} solver-free / {} solver-assisted",
                val(val(c, "solver"), "solver-free").as_i64().unwrap_or(0),
                val(val(c, "solver"), "solver-assisted").as_i64().unwrap_or(0)
            ),
            "`solver` column over accepted rows".to_string(),
            "`research/axis-a/coverage.csv`".to_string(),
        ],
        vec![
            "Emission census rows".to_string(),
            get_int(e, "rows").to_string(),
            "one row per accepted task in `current-emission.csv`".to_string(),
            "`research/axis-a/current-emission.csv`".to_string(),
        ],
        vec![
            "Current-emission reproduction".to_string(),
            format!(
                "matches yes {} / no {}",
                val(val(e, "matches"), "yes").as_i64().unwrap_or(0),
                val(val(e, "matches"), "no").as_i64().unwrap_or(0)
            ),
            "`matches` column; same count as `currently_reproducible` in evidence dimensions".to_string(),
            "`research/axis-a/current-emission.csv`; `research/axis-a/evidence-dimensions.csv`".to_string(),
        ],
        vec![
            "Emitter identity by architecture".to_string(),
            emitter_by_arch,
            "`emitter_sha256` grouped by task arch prefix".to_string(),
            "`research/axis-a/current-emission.csv`".to_string(),
        ],
        vec![
            "Emission source identity".to_string(),
            format!(
                "compiler_revision `{}`; emitter_source_sha256 `{}`",
                single_key(val(e, "compiler_revision")),
                single_key(val(e, "emitter_source_sha256"))
            ),
            "`compiler_revision` and `emitter_source_sha256` columns (single value over all rows)".to_string(),
            "`research/axis-a/current-emission.csv`".to_string(),
        ],
        vec![
            "Evidence-dimension records".to_string(),
            get_int(dim, "rows").to_string(),
            "row count of `evidence-dimensions.csv`".to_string(),
            "`research/axis-a/evidence-dimensions.csv`".to_string(),
        ],
        vec![
            "Evidence admission / closure flags".to_string(),
            format!(
                "historically_accepted yes {}; valid_proof yes {}; dependency_closed yes {}; artifact_bound yes {}; statement_bound yes {}; revoked no {}; currently_admissible yes {}",
                val(val(dim_counts, "historically_accepted"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "valid_proof"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "dependency_closed"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "artifact_bound"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "statement_bound"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "revoked"), "no").as_i64().unwrap_or(0),
                val(val(dim_counts, "currently_admissible"), "yes").as_i64().unwrap_or(0)
            ),
            "per-column value counts over all evidence-dimension rows".to_string(),
            "`research/axis-a/evidence-dimensions.csv`".to_string(),
        ],
        vec![
            "Currently reproducible".to_string(),
            format!(
                "yes {} / no {} / unknown {}",
                val(val(dim_counts, "currently_reproducible"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "currently_reproducible"), "no").as_i64().unwrap_or(0),
                val(val(dim_counts, "currently_reproducible"), "unknown").as_i64().unwrap_or(0)
            ),
            "`currently_reproducible` column over evidence-dimension rows".to_string(),
            "`research/axis-a/evidence-dimensions.csv`".to_string(),
        ],
        vec![
            "Independently constructed".to_string(),
            format!(
                "yes {} / no {} / unknown {}",
                val(val(dim_counts, "independently_constructed"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "independently_constructed"), "no").as_i64().unwrap_or(0),
                val(val(dim_counts, "independently_constructed"), "unknown").as_i64().unwrap_or(0)
            ),
            "`independently_constructed` column over evidence-dimension rows".to_string(),
            "`research/axis-a/evidence-dimensions.csv`".to_string(),
        ],
        vec![
            "Engine freeze match".to_string(),
            format!(
                "yes {} / no {} / unknown {}",
                val(val(dim_counts, "engine_freeze_match"), "yes").as_i64().unwrap_or(0),
                val(val(dim_counts, "engine_freeze_match"), "no").as_i64().unwrap_or(0),
                val(val(dim_counts, "engine_freeze_match"), "unknown").as_i64().unwrap_or(0)
            ),
            "`engine_freeze_match` column over evidence-dimension rows".to_string(),
            "`research/axis-a/evidence-dimensions.csv`".to_string(),
        ],
        vec![
            "Evidence-record completeness".to_string(),
            format!(
                "{} / {} fully complete rows; {} gap rows; {} gaps across {} components",
                get_int(cs, "fully_complete_rows"),
                get_int(cs, "rows"),
                get_int(cs, "gap_rows"),
                get_int(cs, "gaps"),
                get_int(cs, "components")
            ),
            "`summary.fully_complete_rows`, `gap_rows`, `gaps`, `components`".to_string(),
            "`research/axis-a/evidence-record-completeness.json`".to_string(),
        ],
        vec![
            "Gap classes".to_string(),
            join_counts(val(cs, "class_counts")),
            "`summary.class_counts` over recorded gaps".to_string(),
            "`research/axis-a/evidence-record-completeness.json`".to_string(),
        ],
        vec![
            "Incomplete accepted rows".to_string(),
            format!(
                "{} / {} accepted rows: permanently-unrecorded {}, policy-superseded {}, recoverable-from-stored-bytes {} (rows with both permanent and superseded gaps: {}; batch 1: {}, batch 2: {}); all {} rows are accepted/admissible but their historical evidence records are not complete",
                get_int(cs, "incomplete_rows"),
                get_int(cs, "rows"),
                val(val(cs, "incomplete_row_classes"), "permanently-unrecorded").as_i64().unwrap_or(0),
                val(val(cs, "incomplete_row_classes"), "policy-superseded").as_i64().unwrap_or(0),
                val(val(cs, "incomplete_row_classes"), "recoverable-from-stored-bytes").as_i64().unwrap_or(0),
                get_int(cs, "rows_with_permanent_and_superseded"),
                val(val(cs, "incomplete_rows_by_schedule_batch"), "1").as_i64().unwrap_or(0),
                val(val(cs, "incomplete_rows_by_schedule_batch"), "2").as_i64().unwrap_or(0),
                get_int(cs, "incomplete_rows")
            ),
            "`gap_plan` row/component classes, cross-checked against `summary` (`gap_rows`, `class_counts`, `gap_counts_by_component`, `gap_rows_by_schedule_batch`)".to_string(),
            "`research/axis-a/evidence-record-completeness.json`".to_string(),
        ],
        vec![
            "Construction-exposure ledger".to_string(),
            format!(
                "{} targets: {} development-exposed / {} candidate-clean / {} unknown; kernel_checked {}",
                get_int(exp, "total"),
                get_int(exp, "development-exposed"),
                get_int(exp, "candidate-clean"),
                get_int(exp, "unknown"),
                get_int(exp, "kernel_checked")
            ),
            "`summary` fields, cross-checked against `targets` classes and kernel flag".to_string(),
            "`research/axis-a/construction-exposure.json`".to_string(),
        ],
        vec![
            "Human proof consulted".to_string(),
            format!(
                "yes {} / no {} / unknown {}",
                get_int(exp, "human_proof_consulted_yes"),
                get_int(exp, "human_proof_consulted_no"),
                get_int(exp, "human_proof_consulted_unknown")
            ),
            "`summary.human_proof_consulted_*` fields".to_string(),
            "`research/axis-a/construction-exposure.json`".to_string(),
        ],
        vec![
            "Development disclosure".to_string(),
            format!(
                "{} total disclosed = {} allow-listed + {} grammar-blocked; permanent={}",
                get_int(disc, "count"),
                get_int(dis, "spent_manifest_count"),
                get_int(disc, "grammar_blocked_count"),
                lower_bool(val(disc, "permanent"))
            ),
            "`disclosure.count` and `grammar_blocked_count`, checked against the allow-list `spent` object".to_string(),
            "`research/axis-a/construction-exposure.json`; `research/axis-a/disclosed-development-allowlist.json`".to_string(),
        ],
        vec![
            "Sealed evaluation reserve".to_string(),
            if res.get_str("spent_status") == Some("recorded") {
                format!(
                    "{} active tasks; manifest sha256 `{}`; digest_matches_tasks={}; spent {} (v1 {} tasks archived, file sha256 `{}`); run_label {}; spent status recorded",
                    res.get("active_size").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                    get_str_or(res, "active_task_list_sha256", ""),
                    lower_bool(val(res, "digest_matches_tasks")),
                    get_int(res, "spent_count"),
                    res.get("original_size").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                    res.get("archived_v1_sha256").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                    res.get("run_label").map(py_str_value).unwrap_or_else(|| "None".to_string())
                )
            } else {
                format!(
                    "{} tasks; manifest sha256 `{}`; digest_matches_tasks={}; spent status not recorded",
                    res.get("size").map(py_str_value).unwrap_or_else(|| "None".to_string()),
                    get_str_or(res, "sha256", ""),
                    lower_bool(val(res, "digest_matches_tasks"))
                )
            },
            if res.get_str("spent_status") == Some("recorded") {
                "`size`, `tasks`, `sha256` recomputed over sorted task ids; spent set and digests checked against `sealed-reserve-spent.json`".to_string()
            } else {
                "`size`, `tasks`, `sha256` recomputed over sorted task ids".to_string()
            },
            "`research/axis-a/sealed-reserve.json`; `research/axis-a/sealed-reserve-spent.json`".to_string(),
        ],
        vec![
            "Bridge dependency rows".to_string(),
            format!(
                "{} task rows; accepted_count {}; refused_count {}; distinct kept names {}",
                get_int(b, "task_count"),
                agg.get("accepted_count").and_then(PValue::as_i64).unwrap_or(0),
                agg.get("refused_count").and_then(PValue::as_i64).unwrap_or(0),
                agg.get("distinct_kept_names").and_then(PValue::as_i64).unwrap_or(0)
            ),
            "`aggregate` fields, cross-checked against `tasks` row count".to_string(),
            "`research/axis-a/bridge-dependencies.json`".to_string(),
        ],
    ];
    let _ = &mut rows;
    rows
}

pub fn render_claims_block(m: &PValue) -> String {
    let rows = metric_rows(m);
    let selected: Vec<Vec<String>> = rows.into_iter().take(24).collect();
    let mut lines: Vec<String> = vec![
        BEGIN_MARKER.to_string(),
        "## Current metrics (generated)".to_string(),
        String::new(),
        "_Generated by `tools/research_dashboard.py` from canonical repository sources; do not hand-edit this block. It is a documentation/summary revision, not a new research result. Historical statements and receipts remain revision-labelled and immutable._".to_string(),
        String::new(),
    ];
    lines.extend(table(
        &["Metric", "Value", "Measurement rule", "Source"],
        &selected,
    ));
    lines.push(String::new());
    lines.push(END_MARKER.to_string());
    lines.join("\n")
}

pub fn update_claims_text(text: &str, block: &str) -> String {
    if text.contains(BEGIN_MARKER) && text.contains(END_MARKER) {
        let pattern = format!(
            "{}(?s:.*?){}",
            crate::tools::measurement_regex::escape(BEGIN_MARKER),
            crate::tools::measurement_regex::escape(END_MARKER)
        );
        // Python `re.S` with non-greedy `.*?`; construct with dotall via inline `(?s)`.
        let inline = format!(
            "(?s){}.*?{}",
            crate::tools::measurement_regex::escape(BEGIN_MARKER),
            crate::tools::measurement_regex::escape(END_MARKER)
        );
        let _ = pattern;
        if let Ok(re) = Regex::new(&inline) {
            let found = re.find(text);
            if let Some(matched) = found {
                return format!(
                    "{}{}{}",
                    &text[..matched.start],
                    block,
                    &text[matched.end..]
                );
            }
        }
        return text.to_string();
    }
    let lines = gov_util::splitlines_keepends_py(text);
    let insert_at = if !lines.is_empty() && lines[0].starts_with("# ") {
        1
    } else {
        0
    };
    let mut prefix: String = lines[..insert_at].join("");
    let mut suffix: String = lines[insert_at..].join("");
    if !prefix.is_empty() && !prefix.ends_with('\n') {
        prefix.push('\n');
    }
    if !suffix.is_empty() && !suffix.starts_with('\n') {
        suffix = format!("\n{suffix}");
    }
    format!("{prefix}\n{block}\n{suffix}")
}

pub fn render_dashboard(m: &PValue) -> String {
    let todo = val(m, "todo");
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Tekmerion research dashboard (generated)".to_string());
    lines.push(String::new());
    lines.push("> Generated deterministically by `tools/research_dashboard.py` from committed canonical sources. Do not hand-edit; run `python3 tools/research_dashboard.py` to regenerate and `python3 tools/research_dashboard.py --check` to test freshness.".to_string());
    lines.push(">".to_string());
    lines.push(format!(
        "> **Scope:** {}",
        m.get_str("scope_statement").unwrap_or("")
    ));
    lines.push(">".to_string());
    lines.push("> **Historical receipts remain immutable.** Numbers that describe earlier populations (for example the 255-row and 256-row states) stay revision-labelled in `research/CLAIMS.md` and are not rewritten here.".to_string());
    lines.push(String::new());
    lines.push("## Current metrics".to_string());
    lines.push(String::new());
    lines.push("Every value below is derived from committed repository files by the generator; no current count is hand-typed.".to_string());
    lines.push(String::new());
    let rows = metric_rows(m);
    lines.push("### Coverage ledger".to_string());
    lines.push(String::new());
    lines.extend(table(
        &["Metric", "Value", "Measurement rule", "Source"],
        &rows[..9.min(rows.len())],
    ));
    lines.push(String::new());
    lines.push("### Emission census and reproduction".to_string());
    lines.push(String::new());
    lines.extend(table(
        &["Metric", "Value", "Measurement rule", "Source"],
        &rows[9.min(rows.len())..13.min(rows.len())],
    ));
    lines.push(String::new());
    lines.push("### Evidence dimensions and completeness".to_string());
    lines.push(String::new());
    lines.extend(table(
        &["Metric", "Value", "Measurement rule", "Source"],
        &rows[13.min(rows.len())..21.min(rows.len())],
    ));
    lines.push(String::new());
    lines.push("### Exposure, disclosure and reserve".to_string());
    lines.push(String::new());
    lines.extend(table(
        &["Metric", "Value", "Measurement rule", "Source"],
        &rows[21.min(rows.len())..],
    ));
    lines.push(String::new());
    let exp_ruling = val(m, "exposure").get_str("ruling").unwrap_or("");
    if !exp_ruling.is_empty() {
        lines.push(format!(
            "**Exposure ruling (`research/axis-a/construction-exposure.json`):** {exp_ruling}"
        ));
        lines.push(String::new());
    }
    let res = val(m, "reserve");
    if res.get_str("spent_status") == Some("recorded") {
        let prereg_note = if !truthy(val(res, "preregistration_present")) {
            " (path not present in this tree)"
        } else {
            ""
        };
        lines.push(format!(
            "**Reserve status.** The active protected, development-excluded evaluation reserve has {} tasks (manifest sha256 `{}`). {} tasks were spent by the preregistered run `{}` (preregistration `{}`{prereg_note}); the original v1 reserve ({} tasks, file sha256 `{}`) is archived at `{}` with OTS proof `{}` (sha256 `{}`). Spent status source: `{}`.",
            res.get("active_size").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get_str("active_task_list_sha256").unwrap_or(""),
            res.get("spent_count").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("run_label").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("preregistration").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("original_size").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("archived_v1_sha256").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("archived_v1").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("archived_v1_ots").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("archived_v1_ots_sha256").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get("spent_source").map(py_str_value).unwrap_or_else(|| "None".to_string())
        ));
    } else {
        lines.push(format!(
            "**Reserve status.** The manifest defines a protected, development-excluded evaluation reserve of {} tasks (sha256 `{}`). The manifest records no spend; any spend requires a preregistered sealed run.",
            res.get("size").map(py_str_value).unwrap_or_else(|| "None".to_string()),
            res.get_str("sha256").unwrap_or("")
        ));
    }
    lines.push(String::new());
    lines.push("## Active mathematical blockers".to_string());
    lines.push(String::new());
    let window_join = val(todo, "current_window")
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .map(py_str_value)
        .collect::<Vec<_>>()
        .join("; ");
    lines.push(format!(
        "Derived from open `TODO.md` items (`- [ ]`, `- [~]`, `- [!]`) in the last four review-intake sections: {window_join}. Completed (`- [x]`) items are excluded; historical TODO lines are summarised by intake rather than reproduced."
    ));
    lines.push(String::new());
    let blockers = val(todo, "current_blockers").as_arr().unwrap_or(&[]);
    lines.push(format!(
        "**TODO open summary:** {} open items in `TODO.md` ({} in review-intake sections; {} current P0/P1 blockers in the last four intakes).",
        get_int(todo, "total_open_items"),
        get_int(todo, "open_items_in_review_intakes"),
        blockers.len()
    ));
    lines.push(String::new());
    lines.push("### Open items by review intake".to_string());
    lines.push(String::new());
    let mut intake_rows: Vec<Vec<String>> = Vec::new();
    for s in val(todo, "intake_summaries").as_arr().unwrap_or(&[]) {
        intake_rows.push(vec![
            get_str_or(s, "heading", ""),
            get_int(s, "open").to_string(),
            get_int(s, "p0").to_string(),
            get_int(s, "p1").to_string(),
            get_int(s, "in_progress").to_string(),
            get_int(s, "blocked").to_string(),
            get_int(s, "todo").to_string(),
        ]);
    }
    lines.extend(table(
        &[
            "Intake",
            "Open",
            "P0",
            "P1",
            "In progress",
            "Blocked",
            "Todo",
        ],
        &intake_rows,
    ));
    lines.push(String::new());
    lines.push("### Current P0/P1 blockers (last four review intakes)".to_string());
    lines.push(String::new());
    let mut current_section: Option<String> = None;
    for blocker in blockers {
        let section = blocker.get_str("section").unwrap_or("").to_string();
        if current_section.as_deref() != Some(section.as_str()) {
            current_section = Some(section.clone());
            lines.push(format!("#### {section}"));
            lines.push(String::new());
        }
        lines.push(format!(
            "- **{} ({}; {} {})** {}",
            blocker.get_str("id").unwrap_or(""),
            blocker
                .get("priority")
                .map(py_str_value)
                .unwrap_or_else(|| "None".to_string()),
            blocker.get_str("status_marker").unwrap_or(""),
            blocker.get_str("status").unwrap_or(""),
            blocker.get_str("title").unwrap_or("")
        ));
        lines.push(format!(
            "  - **Acceptance:** {}",
            blocker.get_str("acceptance").unwrap_or("")
        ));
        if truthy(val(blocker, "latest_progress")) {
            let mut note = py_str_value(val(blocker, "latest_progress"));
            if note.chars().count() > 900 {
                let taken: String = note.chars().take(897).collect();
                note = format!("{}...", taken.trim_end());
            }
            lines.push(format!("  - **Latest progress:** {note}"));
        } else {
            lines.push("  - **Latest progress:** None recorded in the open item.".to_string());
        }
        if let Some(refs) = blocker.get("references").and_then(PValue::as_arr) {
            if !refs.is_empty() {
                let joined = refs
                    .iter()
                    .map(|r| {
                        format!(
                            "`{}` ({})",
                            r.get_str("to").unwrap_or(""),
                            r.get_str("to_status").unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("  - **References:** {joined}"));
            }
        }
        lines.push(String::new());
    }
    if blockers.is_empty() {
        lines.push("_No open P0/P1 blockers in the current window._".to_string());
        lines.push(String::new());
    }
    lines.push("## Dependency relationships".to_string());
    lines.push(String::new());
    lines.push("### Cross-references from current open items".to_string());
    lines.push(String::new());
    let edges = val(todo, "dependency_edges").as_arr().unwrap_or(&[]);
    if !edges.is_empty() {
        let edge_rows: Vec<Vec<String>> = edges
            .iter()
            .map(|edge| {
                vec![
                    format!("`{}`", edge.get_str("from").unwrap_or("")),
                    format!("`{}`", edge.get_str("to").unwrap_or("")),
                    edge.get_str("to_status").unwrap_or("").to_string(),
                ]
            })
            .collect();
        lines.extend(table(
            &[
                "Source item",
                "Referenced item",
                "Referenced status in TODO",
            ],
            &edge_rows,
        ));
    } else {
        lines.push("_No cross-references found in current open items._".to_string());
    }
    lines.push(String::new());
    lines.push(
        "### Bridge dependency aggregate (`research/axis-a/bridge-dependencies.json`)".to_string(),
    );
    lines.push(String::new());
    let b = val(m, "bridge_dependencies");
    let agg = val(b, "aggregate");
    lines.push(format!(
        "- Tasks recorded: **{}**; rows with kept names: **{}**; rows with a refusal: **{}**.",
        get_int(b, "task_count"),
        get_int(b, "task_rows_with_kept_names"),
        get_int(b, "task_rows_with_refusal")
    ));
    lines.push(format!(
        "- Aggregate: accepted_count **{}**, refused_count **{}**, nonzero_kept_count **{}**, distinct_kept_names **{}**; accepted kept bytes **{}**, phrases **{}**; total bytes **{}**.",
        agg.get("accepted_count").and_then(PValue::as_i64).unwrap_or(0),
        agg.get("refused_count").and_then(PValue::as_i64).unwrap_or(0),
        agg.get("nonzero_kept_count").and_then(PValue::as_i64).unwrap_or(0),
        agg.get("distinct_kept_names").and_then(PValue::as_i64).unwrap_or(0),
        agg.get("accepted_sum_kept_bytes").and_then(PValue::as_i64).unwrap_or(0),
        agg.get("accepted_sum_kept_phrases").and_then(PValue::as_i64).unwrap_or(0),
        agg.get("accepted_sum_total_bytes").and_then(PValue::as_i64).unwrap_or(0)
    ));
    lines.push(String::new());
    lines.push("### Construction-record evidence dependencies".to_string());
    lines.push(String::new());
    let records = val(m, "construction_records").as_arr().unwrap_or(&[]);
    if !records.is_empty() {
        for rec in records {
            let paths = rec
                .get("evidence_paths")
                .and_then(PValue::as_arr)
                .unwrap_or(&[])
                .iter()
                .map(|p| format!("`{}`", py_str_value(p)))
                .collect::<Vec<_>>()
                .join(", ");
            let paths_text = if paths.is_empty() {
                "none recorded".to_string()
            } else {
                paths
            };
            lines.push(format!(
                "- `{}` (`{}`): method `{}`, independently_constructed={}, emitter_reproduces={}, hand_choices={}, evidence files ({}): {}.",
                py_str_value(val(rec, "task")),
                rec.get_str("source").unwrap_or(""),
                py_str_value(val(rec, "method")),
                lower_bool(val(rec, "independently_constructed")),
                lower_bool(val(rec, "emitter_reproduces")),
                py_str_value(val(rec, "hand_choices_count")),
                get_int(rec, "evidence_count"),
                paths_text
            ));
        }
    } else {
        lines.push("_No construction records found._".to_string());
    }
    lines.push(String::new());
    lines.push("## Five independent scientific objectives".to_string());
    lines.push(String::new());
    lines.push("These five objectives are tracked separately; none implies another (see `research/CLAIMS.md`).".to_string());
    lines.push(String::new());
    let obj_rows: Vec<Vec<String>> = val(m, "objectives")
        .as_arr()
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .map(|(i, obj)| {
            vec![
                (i + 1).to_string(),
                get_str_or(obj, "name", ""),
                get_str_or(obj, "question", ""),
                get_str_or(obj, "pointer", ""),
            ]
        })
        .collect();
    lines.extend(table(
        &["#", "Objective", "Question", "Primary pointer"],
        &obj_rows,
    ));
    lines.push(String::new());
    lines.push("## Review priority ordering".to_string());
    lines.push(String::new());
    lines.push("Derived from open `TODO.md` item `T11.105.8`; the same ordering is visible in the current blocker list above.".to_string());
    lines.push(String::new());
    for item in val(val(todo, "priority_ordering"), "items")
        .as_arr()
        .unwrap_or(&[])
    {
        let refs = item
            .get("references_status")
            .and_then(PValue::as_arr)
            .unwrap_or(&[])
            .iter()
            .map(|r| {
                format!(
                    "`{}` ({})",
                    r.get_str("to").unwrap_or(""),
                    r.get_str("to_status").unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let rank = if item.get_str("rank") == Some("parallel") {
            "Parallel:".to_string()
        } else {
            format!("{}.", item.get_str("rank").unwrap_or(""))
        };
        lines.push(format!(
            "- **{rank}** {}{}",
            item.get_str("label").unwrap_or(""),
            if !refs.is_empty() {
                format!(" — {refs}")
            } else {
                String::new()
            }
        ));
    }
    lines.push(format!(
        "- **Rule:** {}",
        val(val(todo, "priority_ordering"), "rule")
            .as_str()
            .unwrap_or("")
    ));
    lines.push(String::new());
    lines.push("## Scope statement".to_string());
    lines.push(String::new());
    lines.push(format!(
        "{} `research/CLAIMS.md` carries the same derived current-metrics block at its top, while older population statements below it stay explicitly labelled historical and historical receipts are left untouched.",
        m.get_str("scope_statement").unwrap_or("")
    ));
    lines.push(String::new());
    lines.join("\n")
}

fn check_outputs(root: &Path, m: &PValue) -> Result<Vec<String>, String> {
    let mut problems: Vec<String> = Vec::new();
    let expected_dashboard = render_dashboard(m);
    let expected_json = render_json(m);
    let expected_block = render_claims_block(m);
    let dash_path = root.join(DASHBOARD_REL);
    if !dash_path.exists() {
        problems.push(format!("DRIFT: missing {DASHBOARD_REL}"));
    } else if read_text(&dash_path)? != expected_dashboard {
        problems.push(format!(
            "DRIFT: {DASHBOARD_REL} does not match canonical sources (run tools/research_dashboard.py)"
        ));
    }
    let json_path = root.join(DASHBOARD_JSON_REL);
    if !json_path.exists() {
        problems.push(format!("DRIFT: missing {DASHBOARD_JSON_REL}"));
    } else if read_text(&json_path)? != expected_json {
        problems.push(format!(
            "DRIFT: {DASHBOARD_JSON_REL} does not match canonical sources (run tools/research_dashboard.py)"
        ));
    }
    let claims_path = root.join(CLAIMS_REL);
    if !claims_path.exists() {
        problems.push(format!("DRIFT: missing {CLAIMS_REL}"));
    } else {
        let claims_text = read_text(&claims_path)?;
        if claims_text.matches(BEGIN_MARKER).count() != 1
            || claims_text.matches(END_MARKER).count() != 1
        {
            problems.push(format!(
                "DRIFT: {CLAIMS_REL} must contain exactly one generated metrics block with BEGIN/END markers"
            ));
        } else {
            let pattern = format!(
                "(?s){}.*?{}",
                crate::tools::measurement_regex::escape(BEGIN_MARKER),
                crate::tools::measurement_regex::escape(END_MARKER)
            );
            let re = Regex::new(&pattern).map_err(|e| e.to_string())?;
            let matched = re.find(&claims_text);
            match matched {
                Some(matched)
                    if matched.group(&claims_text, 0) == Some(expected_block.as_str()) =>
                {
                    let outside = format!(
                        "{}{}",
                        &claims_text[..matched.start],
                        &claims_text[matched.end..]
                    );
                    let c = val(m, "coverage");
                    let accepted = get_int(c, "accepted");
                    let total = get_int(c, "total");
                    let unsupported = get_int(c, "unsupported");
                    let indep_no = val(
                        val(
                            val(val(m, "evidence"), "counts"),
                            "independently_constructed",
                        ),
                        "no",
                    )
                    .as_i64()
                    .unwrap_or(0);
                    let indep_unknown = val(
                        val(
                            val(val(m, "evidence"), "counts"),
                            "independently_constructed",
                        ),
                        "unknown",
                    )
                    .as_i64()
                    .unwrap_or(0);
                    let matches = val(val(m, "emission"), "matches");
                    let repro_yes = matches.get("yes").and_then(PValue::as_i64).unwrap_or(0);
                    let repro_no = matches.get("no").and_then(PValue::as_i64).unwrap_or(0);
                    let completeness = val(val(m, "evidence"), "record_completeness");
                    let complete_rows = get_int(completeness, "fully_complete_rows");
                    let completeness_rows = get_int(completeness, "rows");
                    let strict_sc = val(m, "strict_self_containment");
                    let sc_self = get_int(strict_sc, "self_contained_accepted");
                    let sc_pending = get_int(strict_sc, "pending_repair_unbound");
                    let required_patterns: Vec<(String, String)> = vec![
                        (format!(r"{accepted}\s*/\s*{total}"), format!("current ledger accepted count {accepted}/{total}")),
                        (format!(r"\b{unsupported}\b"), format!("current unsupported count {unsupported}")),
                        (
                            format!(r"yes\s*=\s*0\s*,\s*no\s*=\s*{indep_no}\s*,\s*unknown\s*=\s*{indep_unknown}"),
                            format!("current independently_constructed counts (0/{indep_no}/{indep_unknown})"),
                        ),
                        (
                            format!(r"{repro_yes}\s+yes\s*/\s*{repro_no}\s+no"),
                            format!("current reproducibility counts ({repro_yes} yes / {repro_no} no)"),
                        ),
                        (
                            format!(r"{complete_rows}\s*/\s*{completeness_rows}"),
                            format!("current evidence-record completeness {complete_rows}/{completeness_rows}"),
                        ),
                        (
                            format!(r"{sc_self} self-contained accepted \+ {sc_pending} pending repair"),
                            format!("strict self-containment headline ({sc_self} self-contained accepted + {sc_pending} pending repair)"),
                        ),
                        (
                            format!(r"\| i \|[^\n]*{accepted} / {total}[^\n]*{unsupported}"),
                            format!("summary row (i) current {accepted}/{total} and {unsupported}"),
                        ),
                        (
                            format!(r"\| iii \|[^\n]*yes = 0, no = {indep_no}, unknown = {indep_unknown}"),
                            "summary row (iii) current independence counts".to_string(),
                        ),
                        (
                            format!(r"\| Accepted coverage \|[^\n]*{accepted} / {total}"),
                            "generalisation table current accepted coverage".to_string(),
                        ),
                        (
                            format!(r"\| Exact reproducibility \|[^\n]*{repro_yes} yes / {repro_no} no"),
                            "generalisation table current reproducibility".to_string(),
                        ),
                    ];
                    for (pattern, label) in required_patterns {
                        let re = Regex::new(&pattern).map_err(|e| e.to_string())?;
                        if !re.is_match(&outside) {
                            problems.push(format!(
                                "DRIFT: {CLAIMS_REL} current prose is missing {label}"
                            ));
                        }
                    }
                    let forbidden_patterns: Vec<(&str, &str)> = vec![
                        (
                            r#""official_accepted"\s*:\s*256"#,
                            "stale official_accepted: 256",
                        ),
                        (r#""unsupported"\s*:\s*642"#, "stale unsupported: 642"),
                        (r"\*\*256\s*/\s*898\*\*", "stale 256 / 898 current claim"),
                        (r"\b28\.50\b", "stale 28.50% current figure"),
                        (
                            r"\| i \|[^\n]*official_accepted: 256",
                            "stale summary row official_accepted: 256",
                        ),
                        (
                            r"Close the remaining \*\*642\*\*",
                            "stale 642 remaining claim",
                        ),
                        (r"missing 642", "stale missing-642 claim"),
                    ];
                    for (pattern, label) in forbidden_patterns {
                        let re = Regex::new(pattern).map_err(|e| e.to_string())?;
                        if re.is_match(&outside) {
                            problems.push(format!("DRIFT: {CLAIMS_REL} still contains {label}"));
                        }
                    }
                }
                _ => {
                    problems.push(format!(
                        "DRIFT: generated current-metrics block in {CLAIMS_REL} does not match canonical sources"
                    ));
                }
            }
        }
    }
    Ok(problems)
}

fn write_outputs(root: &Path, m: &PValue) -> Result<(), String> {
    fs::create_dir_all(root.join("research")).map_err(|e| e.to_string())?;
    write_text_atomic(&root.join(DASHBOARD_REL), &render_dashboard(m))?;
    write_text_atomic(&root.join(DASHBOARD_JSON_REL), &render_json(m))?;
    let claims_path = root.join(CLAIMS_REL);
    if claims_path.exists() {
        let claims_text = read_text(&claims_path)?;
        write_text_atomic(
            &claims_path,
            &update_claims_text(&claims_text, &render_claims_block(m)),
        )?;
    }
    Ok(())
}

pub fn run(argv: &[String]) -> i32 {
    let mut root = default_root();
    let mut check = false;
    let mut i = 0;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "--root" | "--root=" => {
                if arg == "--root" {
                    if i + 1 >= argv.len() {
                        eprintln!(
                            "research_dashboard: error: argument --root: expected one argument"
                        );
                        return 2;
                    }
                    root = PathBuf::from(&argv[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: research_dashboard [--root DIR] [--check]");
                return 0;
            }
            other => {
                if let Some(value) = other.strip_prefix("--root=") {
                    root = PathBuf::from(value);
                    i += 1;
                } else {
                    eprintln!("research_dashboard: error: unrecognized arguments: {other}");
                    return 2;
                }
            }
        }
    }
    let root = abs_norm(&root);
    let metrics = match derive_metrics(&root) {
        Ok(m) => m,
        Err(error) => {
            eprintln!("research_dashboard: ERROR: {error}");
            return 2;
        }
    };
    if check {
        match check_outputs(&root, &metrics) {
            Ok(problems) if !problems.is_empty() => {
                for problem in problems {
                    eprintln!("{problem}");
                }
                return 1;
            }
            Err(error) => {
                eprintln!("research_dashboard: ERROR: {error}");
                return 2;
            }
            _ => {}
        }
        let c = val(&metrics, "coverage");
        println!(
            "research_dashboard: OK (accepted={}/{}, unsupported={}; metrics match {}, {}, {})",
            get_int(c, "accepted"),
            get_int(c, "total"),
            get_int(c, "unsupported"),
            DASHBOARD_REL,
            DASHBOARD_JSON_REL,
            CLAIMS_REL
        );
        return 0;
    }
    if let Err(error) = write_outputs(&root, &metrics) {
        eprintln!("research_dashboard: ERROR: {error}");
        return 2;
    }
    let c = val(&metrics, "coverage");
    let dash_bytes = render_dashboard(&metrics).len();
    let json_bytes = render_json(&metrics).len();
    println!(
        "research_dashboard: wrote {} ({} bytes), {} ({} bytes), updated {} metrics block; accepted={}/{} unsupported={}",
        DASHBOARD_REL,
        dash_bytes,
        DASHBOARD_JSON_REL,
        json_bytes,
        CLAIMS_REL,
        get_int(c, "accepted"),
        get_int(c, "total"),
        get_int(c, "unsupported")
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_reference_shorthand() {
        let refs = extract_refs("See T11.102.5/9 and XCII.7 and RV.3.");
        assert!(refs.contains(&"T11.102.5".to_string()));
        assert!(refs.contains(&"T11.102.9".to_string()));
        assert!(refs.contains(&"XCII.7".to_string()));
        assert!(refs.contains(&"RV.3".to_string()));
    }
}
