//! Native port of `tools/hand_choices.py` (T11.131.7a).
//!
//! Totals the hand choices recorded in construction records and can recompute
//! a record's `hand_choices.count` from its item states and hand-authored
//! text inventory. **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::ordered_json::{self, OJson};

const STATES: &[&str] = &["derived", "no_longer_needed", "still_hand_supplied"];
const TEXT_KINDS: &[&str] = &["text", "decision"];
const AUTHORED_TEXT_FLAGS: &[&str] = &[
    "routine_specific",
    "independently_derived",
    "used_by_emitter",
];

fn repo_root() -> PathBuf {
    std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn py_str(value: &OJson) -> String {
    match value {
        OJson::Null => "None".to_string(),
        OJson::Bool(true) => "True".to_string(),
        OJson::Bool(false) => "False".to_string(),
        OJson::Str(text) => text.clone(),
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
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_repr(value: &OJson) -> String {
    match value {
        OJson::Null => "None".to_string(),
        OJson::Bool(true) => "True".to_string(),
        OJson::Bool(false) => "False".to_string(),
        OJson::Str(text) => gov_util::py_repr(text),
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
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn is_truthy(value: Option<&OJson>) -> bool {
    match value {
        None | Some(OJson::Null) => false,
        Some(OJson::Bool(b)) => *b,
        Some(OJson::Int(n)) => *n != 0,
        Some(OJson::UInt(n)) => *n != 0,
        Some(OJson::Float(f)) => *f != 0.0,
        Some(OJson::Str(s)) => !s.is_empty(),
        Some(OJson::Arr(items)) => !items.is_empty(),
        Some(OJson::Obj(members)) => !members.is_empty(),
    }
}

/// Python `str(value or "").strip()`.
fn or_empty_str(value: Option<&OJson>) -> String {
    if !is_truthy(value) {
        return String::new();
    }
    py_str(value.unwrap()).trim().to_string()
}

fn as_nonneg_int(value: &OJson) -> Option<i64> {
    match value {
        OJson::Int(n) if *n >= 0 => Some(*n),
        OJson::UInt(n) => i64::try_from(*n).ok().filter(|n| *n >= 0),
        _ => None,
    }
}

fn py_int_eq(value: Option<&OJson>, expected: i64) -> bool {
    match value {
        Some(OJson::Int(n)) => *n == expected,
        Some(OJson::UInt(n)) => *n == expected as u64,
        Some(OJson::Float(f)) => *f == expected as f64,
        _ => false,
    }
}

struct TextDetail {
    name: String,
    source: String,
    lines: Option<String>,
    keyed_on: String,
    evidence: String,
}

struct AuthoredResult {
    counted: Vec<TextDetail>,
    counted_names: Vec<String>,
}

fn authored_text_counts(choices: &OJson) -> Result<AuthoredResult, String> {
    let entries = match choices.get("hand_authored_texts") {
        None | Some(OJson::Null) => {
            return Ok(AuthoredResult {
                counted: Vec::new(),
                counted_names: Vec::new(),
            })
        }
        Some(value) => value,
    };
    let Some(entries) = entries.as_array() else {
        return Err("hand_choices.hand_authored_texts must be an array".to_string());
    };
    let mut counted = Vec::new();
    let mut counted_names = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for (position, entry) in entries.iter().enumerate() {
        if entry.as_obj().is_none() {
            return Err(format!(
                "hand_choices.hand_authored_texts[{position}] is not an object"
            ));
        }
        let name = or_empty_str(entry.get("name"));
        if name.is_empty() {
            return Err(format!("hand-authored-text-name-missing:{position}"));
        }
        if !names.insert(name.clone()) {
            return Err(format!("hand-authored-text-duplicate:{name}"));
        }
        let source = or_empty_str(entry.get("source"));
        if source.is_empty() {
            return Err(format!("hand-authored-text-missing-source:{name}"));
        }
        let evidence_values: Vec<String> = match entry.get("evidence") {
            Some(OJson::Str(s)) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    Vec::new()
                } else {
                    vec![trimmed.to_string()]
                }
            }
            Some(OJson::Arr(items)) => items
                .iter()
                .map(|value| py_str(value).trim().to_string())
                .filter(|value| !value.is_empty())
                .collect(),
            _ => Vec::new(),
        };
        if evidence_values.is_empty() {
            return Err(format!("hand-authored-text-missing-evidence:{name}"));
        }
        let kind = match entry.get("kind") {
            Some(value) if is_truthy(Some(value)) => py_str(value).trim().to_string(),
            _ => "text".to_string(),
        };
        if !TEXT_KINDS.contains(&kind.as_str()) {
            return Err(format!(
                "hand-authored-text-bad-kind:{name}:{}",
                gov_util::py_repr(&kind)
            ));
        }
        for flag in AUTHORED_TEXT_FLAGS {
            if entry.get(flag).and_then(OJson::as_bool).is_none() {
                return Err(format!(
                    "hand-authored-text-{}-not-a-boolean:{name}",
                    flag.replace('_', "-")
                ));
            }
        }
        let routine_specific = entry.get("routine_specific").and_then(OJson::as_bool);
        let independently = entry.get("independently_derived").and_then(OJson::as_bool);
        let used = entry.get("used_by_emitter").and_then(OJson::as_bool);
        if kind == "text"
            && routine_specific == Some(true)
            && independently == Some(false)
            && used == Some(true)
        {
            let lines = match entry.get("lines") {
                None | Some(OJson::Null) => None,
                Some(value) => Some(py_str(value)),
            };
            let keyed_on = or_empty_str(entry.get("keyed_on"));
            let evidence = match entry.get("evidence") {
                Some(OJson::Str(s)) => s
                    .chars()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                Some(OJson::Arr(items)) => items.iter().map(py_str).collect::<Vec<_>>().join(", "),
                _ => String::new(),
            };
            counted.push(TextDetail {
                name: name.clone(),
                source: source.clone(),
                lines,
                keyed_on,
                evidence,
            });
            counted_names.push(name);
        }
    }
    Ok(AuthoredResult {
        counted,
        counted_names,
    })
}

fn manual_switch_count(choices: &OJson) -> Result<i64, String> {
    let value = match choices.get("manual_switch_hand_choices") {
        None => return Ok(0),
        Some(value) => value,
    };
    match as_nonneg_int(value) {
        Some(count) => Ok(count),
        None => Err(format!(
            "manual_switch_hand_choices is not a non-negative integer: {}",
            py_repr(value)
        )),
    }
}

struct Summary {
    task: String,
    count: i64,
    premises: usize,
    terminal: usize,
    item_counts: Option<[usize; 3]>,
    historical: usize,
    text_count: usize,
    counted_texts: Vec<TextDetail>,
    still: usize,
    manual_count: i64,
}

fn record_count(path: &Path) -> Result<Summary, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let record = ordered_json::parse(&bytes).map_err(|error| format!("invalid json: {error}"))?;
    let task = or_empty_str(record.get("task"));
    if task.is_empty() {
        return Err("record has no task".to_string());
    }
    let Some(choices) = record.get("hand_choices") else {
        return Err("record has no hand_choices object".to_string());
    };
    if choices.as_obj().is_none() {
        return Err("record has no hand_choices object".to_string());
    }
    let premises = match choices.get("premises").and_then(OJson::as_array) {
        Some(items) => items,
        None => {
            return Err(
                "hand_choices must carry premises and terminal_stitch_facts arrays".to_string(),
            )
        }
    };
    let terminal = match choices
        .get("terminal_stitch_facts")
        .and_then(OJson::as_array)
    {
        Some(items) => items,
        None => {
            return Err(
                "hand_choices must carry premises and terminal_stitch_facts arrays".to_string(),
            )
        }
    };
    let count_value = match choices.get("count") {
        Some(value) => value,
        None => return Err("hand_choices has no count (the count is never inferred)".to_string()),
    };
    let Some(count) = as_nonneg_int(count_value) else {
        return Err(format!(
            "hand_choices.count is not a non-negative integer: {}",
            py_repr(count_value)
        ));
    };
    let historical = premises.len() + terminal.len();
    let authored = authored_text_counts(choices)?;
    let text_count = authored.counted.len();
    if text_count > 0 && count == 0 {
        return Err(format!(
            "hand-authored-text-uncounted:{}",
            authored.counted_names[0]
        ));
    }
    let manual_count = manual_switch_count(choices)?;
    let items = choices.get("items");
    if items.is_none() || matches!(items, Some(OJson::Null)) {
        let expected = historical as i64 + text_count as i64 + manual_count;
        if count != expected {
            return Err(format!(
                "hand_choices.count {count} != premises {} + terminal_stitch_facts {} = {historical} + routine-specific hand-authored texts {text_count} + manual-switch hand choices {manual_count} = {expected}",
                premises.len(),
                terminal.len()
            ));
        }
        return Ok(Summary {
            task,
            count,
            premises: premises.len(),
            terminal: terminal.len(),
            item_counts: None,
            historical,
            text_count,
            counted_texts: authored.counted,
            still: historical,
            manual_count,
        });
    }
    let Some(items) = items.and_then(OJson::as_array) else {
        return Err("hand_choices.items must be a non-empty array".to_string());
    };
    if items.is_empty() {
        return Err("hand_choices.items must be a non-empty array".to_string());
    }
    let mut item_counts = [0usize; 3];
    for (position, item) in items.iter().enumerate() {
        if item.as_obj().is_none() {
            return Err(format!("hand_choices.items[{position}] is not an object"));
        }
        let state = or_empty_str(item.get("state"));
        let Some(idx) = STATES.iter().position(|s| *s == state) else {
            return Err(format!(
                "hand_choices.items[{position}] has no valid state: {}",
                gov_util::py_repr(&state)
            ));
        };
        item_counts[idx] += 1;
    }
    let still = item_counts[2];
    let expected = still as i64 + text_count as i64 + manual_count;
    if count != expected {
        return Err(format!(
            "hand_choices.count {count} != still_hand_supplied {still} + routine-specific hand-authored texts {text_count} + manual-switch hand choices {manual_count} = {expected} over {} items",
            items.len()
        ));
    }
    if items.len() != historical {
        return Err(format!(
            "hand_choices.items {} != historical premises {} + terminal_stitch_facts {} = {historical}",
            items.len(),
            premises.len(),
            terminal.len()
        ));
    }
    if let Some(value) = choices.get("still_hand_supplied") {
        if !py_int_eq(Some(value), still as i64) {
            return Err(format!(
                "hand_choices.still_hand_supplied {} != {still}",
                py_repr(value)
            ));
        }
    }
    if let Some(value) = choices.get("routine_specific_hand_authored_texts") {
        if !py_int_eq(Some(value), text_count as i64) {
            return Err(format!(
                "hand_choices.routine_specific_hand_authored_texts {} != {text_count}",
                py_repr(value)
            ));
        }
    }
    Ok(Summary {
        task,
        count,
        premises: premises.len(),
        terminal: terminal.len(),
        item_counts: Some(item_counts),
        historical,
        text_count,
        counted_texts: authored.counted,
        still,
        manual_count,
    })
}

fn short_label(task: &str) -> String {
    let parts: Vec<&str> = task.split('.').filter(|part| !part.is_empty()).collect();
    if parts.len() < 2 {
        return task.to_string();
    }
    let operation = parts[1].strip_prefix("bignum_").unwrap_or(parts[1]);
    format!("{} {operation}", parts[0])
}

fn plural_s(count: usize, singular: &str) -> String {
    format!("{singular}{}", if count != 1 { "s" } else { "" })
}

fn text_phrase(count: usize) -> String {
    format!(
        "{count} {}",
        plural_s(count, "routine-specific hand-authored text")
    )
}

fn manual_phrase(count: i64) -> String {
    if count == 0 {
        String::new()
    } else {
        format!(
            " + {count} {}",
            plural_s(count as usize, "manual-switch hand choice")
        )
    }
}

fn total(directory: &str) -> i32 {
    let root = repo_root();
    let root = gov_util::realpath_py(&root);
    let dir_path = Path::new(directory);
    if !dir_path.is_dir() {
        eprintln!("hand_choices: FAIL: records directory is missing: {directory}");
        return 2;
    }
    let mut names: Vec<String> = Vec::new();
    match fs::read_dir(dir_path) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.ends_with(".json") && name != "schema.json" {
                    names.push(name);
                }
            }
        }
        Err(error) => {
            eprintln!("hand_choices: FAIL: cannot read records directory: {error}");
            return 2;
        }
    }
    names.sort();
    if names.is_empty() {
        eprintln!("hand_choices: FAIL: no construction records in {directory}");
        return 2;
    }
    let rel_dir = gov_util::relpath(dir_path, &root);
    println!("hand_choices: {}", rel_dir.display());
    let mut rows: Vec<Summary> = Vec::new();
    let mut failures = 0usize;
    for name in &names {
        let path = dir_path.join(name);
        let summary = match record_count(&path) {
            Ok(summary) => summary,
            Err(error) => {
                eprintln!("hand_choices: FAIL: {name}: {error}");
                failures += 1;
                continue;
            }
        };
        let item_counts = summary.item_counts;
        let menu = manual_phrase(summary.manual_count);
        if item_counts.is_none() {
            println!(
                "{}: {}  ({} + {} still-hand-supplied historical items{}; historical {} premises + {} terminal-stitch facts; task {})",
                short_label(&summary.task),
                summary.count,
                text_phrase(summary.text_count),
                summary.still,
                menu,
                summary.premises,
                summary.terminal,
                summary.task
            );
        } else {
            let counts = item_counts.unwrap();
            println!(
                "{}: {} + {} still-hand-supplied historical items{} ({} derived, {} no longer needed of {})",
                short_label(&summary.task),
                text_phrase(summary.text_count),
                summary.still,
                menu,
                counts[0],
                counts[1],
                summary.historical
            );
            for entry in &summary.counted_texts {
                let mut detail = format!("{} ({}, ", entry.name, entry.source);
                if let Some(lines) = &entry.lines {
                    detail.push_str(&format!("{lines} lines, "));
                }
                if !entry.keyed_on.is_empty() {
                    detail.push_str(&format!("keyed on {}, ", entry.keyed_on));
                }
                detail.push_str("routine-specific");
                if !entry.evidence.is_empty() {
                    detail.push_str(&format!("; evidence {}", entry.evidence));
                }
                detail.push(')');
                println!("  hand-authored: {detail}");
            }
            println!(
                "  historical: {} premises + {} terminal-stitch facts retained as input ({} items; {} derived + {} no longer needed + {} still hand-supplied)",
                summary.premises,
                summary.terminal,
                summary.historical,
                counts[0],
                counts[1],
                counts[2]
            );
        }
        rows.push(summary);
    }
    if failures > 0 {
        eprintln!("hand_choices: FAIL: {failures} record(s) without a usable count");
        return 1;
    }
    rows.sort_by(|a, b| a.task.cmp(&b.task));
    let total_count: i64 = rows.iter().map(|row| row.count).sum();
    let total_premises: usize = rows.iter().map(|row| row.premises).sum();
    let total_terminal: usize = rows.iter().map(|row| row.terminal).sum();
    let total_texts: usize = rows.iter().map(|row| row.text_count).sum();
    let total_still: usize = rows.iter().map(|row| row.still).sum();
    let total_manual: i64 = rows.iter().map(|row| row.manual_count).sum();
    let classified: Vec<&Summary> = rows
        .iter()
        .filter(|row| row.item_counts.is_some())
        .collect();
    let manual_total = manual_phrase(total_manual);
    if !classified.is_empty() {
        let total_derived: usize = classified
            .iter()
            .map(|row| row.item_counts.unwrap()[0])
            .sum();
        let total_no_longer: usize = classified
            .iter()
            .map(|row| row.item_counts.unwrap()[1])
            .sum();
        println!(
            "TOTAL: {total_count} hand choice(s) across {} record(s) ({} + {total_still} still hand-supplied historical items{manual_total}; {total_derived} derived, {total_no_longer} no longer needed; historical {total_premises} premises + {total_terminal} terminal-stitch facts)",
            rows.len(),
            text_phrase(total_texts)
        );
    } else {
        println!(
            "TOTAL: {total_count} hand choice(s) across {} record(s) ({} + {total_still} still hand-supplied historical items{manual_total}; historical {total_premises} premises + {total_terminal} terminal-stitch facts)",
            rows.len(),
            text_phrase(total_texts)
        );
    }
    println!(
        "note: the count is routine-specific hand-authored emitter texts plus still-hand-supplied historical items, not proof size; a zero row is the level-3 claim only when no routine-specific hand-authored text is present."
    );
    0
}

fn recompute(path: &str) -> i32 {
    let root = repo_root();
    let root = gov_util::realpath_py(&root);
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("hand_choices: FAIL: unreadable record: {error}");
            return 2;
        }
    };
    let mut record = match ordered_json::parse(&bytes) {
        Ok(record) => record,
        Err(error) => {
            eprintln!("hand_choices: FAIL: invalid json: {error}");
            return 2;
        }
    };
    let items = record
        .get("hand_choices")
        .filter(|choices| choices.as_obj().is_some())
        .and_then(|choices| choices.get("items"))
        .and_then(OJson::as_array)
        .map(|items| items.to_vec());
    let items = match items {
        Some(items) if !items.is_empty() => items,
        _ => {
            eprintln!(
                "hand_choices: FAIL: record has no hand_choices.items; use tools/evidence_dimensions.py --recompute-construction-record"
            );
            return 1;
        }
    };
    let mut still = 0usize;
    for (position, item) in items.iter().enumerate() {
        let state = if item.as_obj().is_some() {
            or_empty_str(item.get("state"))
        } else {
            String::new()
        };
        if !STATES.contains(&state.as_str()) {
            eprintln!(
                "hand_choices: FAIL: item[{position}] has no valid state: {}",
                gov_util::py_repr(&state)
            );
            return 1;
        }
        if state == "still_hand_supplied" {
            still += 1;
        }
    }
    let (text_count, manual_count) = {
        let choices = match record.get("hand_choices") {
            Some(choices) => choices,
            None => {
                eprintln!(
                    "hand_choices: FAIL: record has no hand_choices.items; use tools/evidence_dimensions.py --recompute-construction-record"
                );
                return 1;
            }
        };
        let authored = match authored_text_counts(choices) {
            Ok(authored) => authored,
            Err(error) => {
                eprintln!("hand_choices: FAIL: {error}");
                return 1;
            }
        };
        let manual_count = match manual_switch_count(choices) {
            Ok(count) => count,
            Err(error) => {
                eprintln!("hand_choices: FAIL: {error}");
                return 1;
            }
        };
        (authored.counted.len(), manual_count)
    };
    let reported = still as i64 + text_count as i64 + manual_count;
    let choices = record.get_mut("hand_choices").unwrap();
    let old_value = choices.get("count").cloned();
    let old_matches = py_int_eq(old_value.as_ref(), reported)
        && py_int_eq(choices.get("still_hand_supplied"), still as i64)
        && py_int_eq(
            choices.get("routine_specific_hand_authored_texts"),
            text_count as i64,
        );
    let rel = gov_util::relpath(Path::new(path), &root);
    if old_matches {
        println!(
            "hand_choices: {}: count {reported} (unchanged)",
            rel.display()
        );
        return 0;
    }
    let old_display = match &old_value {
        None => "None".to_string(),
        Some(value) => py_str(value),
    };
    choices.insert("count", OJson::Int(reported));
    choices.insert("still_hand_supplied", OJson::UInt(still as u64));
    choices.insert(
        "routine_specific_hand_authored_texts",
        OJson::UInt(text_count as u64),
    );
    let mut text = record.encode_pretty(2, false);
    text.push('\n');
    let temporary = format!("{path}.tmp");
    if let Err(error) = fs::write(&temporary, text.as_bytes()) {
        let _ = fs::remove_file(&temporary);
        eprintln!("hand_choices: FAIL: cannot write record: {error}");
        return 2;
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        eprintln!("hand_choices: FAIL: cannot write record: {error}");
        return 2;
    }
    println!(
        "hand_choices: {}: count {old_display} -> {reported} ({text_count} routine-specific hand-authored text(s) + {still} still_hand_supplied)",
        rel.display()
    );
    0
}

const USAGE: &str = "usage: hand_choices [-h] [--records RECORDS] [--recompute RECORD]";

pub fn run_cli(argv: &[String]) -> i32 {
    let root = repo_root();
    let mut records = root
        .join("research/axis-a/construction-records")
        .display()
        .to_string();
    let mut recompute_path: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "-h" | "--help" => {
                println!("{USAGE}");
                return 0;
            }
            "--records" | "--recompute" => {
                let Some(value) = argv.get(i + 1) else {
                    eprintln!("{USAGE}");
                    eprintln!("hand_choices: error: argument {arg}: expected one argument");
                    return 2;
                };
                if arg == "--records" {
                    records = value.clone();
                } else {
                    recompute_path = Some(value.clone());
                }
                i += 2;
            }
            _ => {
                if let Some(value) = arg.strip_prefix("--records=") {
                    records = value.to_string();
                    i += 1;
                } else if let Some(value) = arg.strip_prefix("--recompute=") {
                    recompute_path = Some(value.to_string());
                    i += 1;
                } else {
                    eprintln!("{USAGE}");
                    eprintln!("hand_choices: error: unrecognized arguments: {arg}");
                    return 2;
                }
            }
        }
    }
    if let Some(path) = recompute_path {
        return recompute(&path);
    }
    total(&records)
}
