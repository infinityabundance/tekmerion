//! `--recompute-construction-record`: rewrite a construction record from
//! evidence (ported from `tools/evidence_dimensions.py`, T11.131.2b).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::evidence_adjudication as adj;
use crate::tools::evidence_bundle as bundle;
use crate::tools::evidence_construction as construction;
use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_policy as policy;
use crate::tools::evidence_util as eu;
use crate::tools::evidence_withholding as withholding;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const PASS_CLOSE_SOURCE: &str = "src/tools/arith_derive/pass_close.rs";
pub const PASS_CLOSE_LINES: usize = 600;
pub const PASS_CLOSE_LINE_START: i64 = 67;
pub const PASS_CLOSE_LINE_END: i64 = 460;
pub const PASS_CLOSE_PRIMITIVES_SOURCE: &str = "src/tools/arith_derive/pass_close_primitives.rs";
pub const PASS_CLOSE_PRIMITIVES_SOURCE_LINES: usize = 583;
pub const PASS_CLOSE_PRIMITIVES_LINE_START: i64 = 23;
pub const PASS_CLOSE_PRIMITIVES_LINE_END: i64 = 363;
pub const PASS_CLOSE_EMIT_CONDITION: &str =
    "src/tools/emit.rs:34360-34367 (Conclusion::VariableArith { form: VarArith::Madd, .. })";

fn parse_checked_verdict_file(ctx: &eu::EvidenceContext, path: &Path) -> Result<Json, String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return Err(error.to_string()),
    };
    let text = String::from_utf8_lossy(&bytes).to_string();
    match adj::parse_adjudication_event(&text) {
        Some(event) => Ok(event),
        None => Err(format!(
            "verdict:no-checked-verdict:{}",
            eu::repo_relative(&ctx.root, path)
        )),
    }
}

fn mask_ids(value: Option<&Json>) -> Json {
    let text = value.map(eu::json_or_empty_str).unwrap_or_default();
    let chars: Vec<char> = text.chars().collect();
    let mut ids = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let digits: String = chars[start..i].iter().collect();
            if let Ok(value) = digits.parse::<i64>() {
                ids.push(Json::Int(value));
            }
        } else {
            i += 1;
        }
    }
    Json::Arr(ids)
}

fn strip_markdown(text: &str) -> String {
    eu::strip_markdown(text)
}

fn is_table_row(line: &str) -> bool {
    let trimmed = line.trim_end();
    if !line.starts_with('|') || !trimmed.ends_with('|') {
        return false;
    }
    let parts: Vec<&str> = trimmed.split('|').collect();
    if parts.len() != 6 {
        return false;
    }
    let ident = parts[1].trim();
    let bytes = ident.as_bytes();
    bytes.len() >= 2
        && (bytes[0] == b'P' || bytes[0] == b'T')
        && bytes[1..].iter().all(|b| b.is_ascii_digit())
}

fn parse_hand_choice_classification(
    ctx: &eu::EvidenceContext,
    path: &Path,
    task: &str,
    premises: &[Json],
    terminal: &[Json],
) -> Result<Vec<Json>, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let mut rows: Vec<Json> = Vec::new();
    if path
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".json")
    {
        let document = json::parse_exact(text.as_bytes())
            .map_err(|error| format!("classification:invalid-json:{error}"))?;
        let raw_rows = document
            .get("items")
            .and_then(Json::as_array)
            .ok_or_else(|| "classification:json-no-items".to_string())?;
        for raw in raw_rows {
            if !matches!(raw, Json::Obj(_)) {
                return Err("classification:json-item-not-an-object".to_string());
            }
            let mut map = std::collections::BTreeMap::new();
            for key in ["id", "state", "evidence"] {
                if let Some(value) = raw.get(key) {
                    map.insert(key.to_string(), value.clone());
                } else {
                    map.insert(key.to_string(), Json::Null);
                }
            }
            rows.push(Json::Obj(map));
        }
    } else {
        if !task.is_empty() && !text.contains(task) {
            return Err(format!("classification:receipt-does-not-name-task:{task}"));
        }
        for line in gov_util::splitlines_py(&text) {
            if !is_table_row(line) {
                continue;
            }
            let trimmed = line.trim_end();
            let parts: Vec<&str> = trimmed.split('|').collect();
            let ident = parts[1].trim().to_ascii_uppercase();
            let receipt_choice = strip_markdown(parts[2]);
            let state_text = strip_markdown(parts[3]).to_ascii_lowercase();
            let state = if state_text.contains("no longer needed") {
                "no_longer_needed"
            } else if state_text.contains("derived") {
                "derived"
            } else if state_text.contains("still hand") {
                "still_hand_supplied"
            } else {
                return Err(format!(
                    "classification:unknown-state:{ident}:{}",
                    gov_util::py_repr(&state_text)
                ));
            };
            rows.push(Json::object([
                ("id", Json::Str(ident)),
                ("state", Json::Str(state.to_string())),
                ("evidence", Json::Str(parts[4].trim().to_string())),
                ("receipt_choice", Json::Str(receipt_choice)),
            ]));
        }
    }
    if rows.is_empty() {
        return Err(format!(
            "classification:no-items:{}",
            eu::repo_relative(&ctx.root, path)
        ));
    }
    let mut items: Vec<Json> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for row in rows {
        let ident = row
            .get("id")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase();
        if ident.is_empty() {
            return Err("classification:item-id-missing".to_string());
        }
        if !seen.insert(ident.clone()) {
            return Err(format!("classification:duplicate-item:{ident}"));
        }
        let (kind, index, historical): (&str, i64, &[Json]) = if ident.starts_with('P')
            && ident[1..].bytes().all(|b| b.is_ascii_digit())
            && ident.len() > 1
        {
            let index = ident[1..]
                .parse::<i64>()
                .map_err(|_| format!("classification:unknown-item-id:{ident}"))?;
            ("premise", index, premises)
        } else if ident.starts_with('T')
            && ident[1..].bytes().all(|b| b.is_ascii_digit())
            && ident.len() > 1
        {
            let index = ident[1..]
                .parse::<i64>()
                .map_err(|_| format!("classification:unknown-item-id:{ident}"))?
                - 1;
            ("terminal_stitch_fact", index, terminal)
        } else {
            return Err(format!("classification:unknown-item-id:{ident}"));
        };
        if index < 0 || index >= historical.len() as i64 {
            return Err(format!("classification:index-out-of-range:{ident}"));
        }
        let state = row
            .get("state")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if !construction::HAND_CHOICE_STATES.contains(&state.as_str()) {
            return Err(format!(
                "classification:unknown-state:{ident}:{}",
                gov_util::py_repr(&state)
            ));
        }
        let evidence = row
            .get("evidence")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if evidence.is_empty() {
            return Err(format!("classification:evidence-missing:{ident}"));
        }
        let mut item = Json::object([
            ("id", Json::Str(ident.clone())),
            ("kind", Json::Str(kind.to_string())),
            ("index", Json::Int(index)),
            ("choice", historical[index as usize].clone()),
            ("state", Json::Str(state)),
            ("evidence", Json::Str(evidence)),
        ]);
        if let Some(receipt_choice) = row.get("receipt_choice") {
            eu::json_obj_mut_set(&mut item, "receipt_choice", receipt_choice.clone());
        }
        items.push(item);
    }
    let mut expected: std::collections::BTreeSet<(String, i64)> = std::collections::BTreeSet::new();
    for index in 0..premises.len() {
        expected.insert(("premise".to_string(), index as i64));
    }
    for index in 0..terminal.len() {
        expected.insert(("terminal_stitch_fact".to_string(), index as i64));
    }
    let mut got: std::collections::BTreeSet<(String, i64)> = std::collections::BTreeSet::new();
    for item in &items {
        let kind = item.get_str("kind").unwrap_or("").to_string();
        let index = item.get_i64("index").unwrap_or(0);
        got.insert((kind, index));
    }
    let missing: Vec<(String, i64)> = expected.difference(&got).cloned().collect();
    let extra: Vec<(String, i64)> = got.difference(&expected).cloned().collect();
    let tuple_list = |items: &[(String, i64)]| {
        let inner: Vec<String> = items
            .iter()
            .map(|(kind, index)| format!("({}, {index})", gov_util::py_repr(kind)))
            .collect();
        format!("[{}]", inner.join(", "))
    };
    if !missing.is_empty() {
        return Err(format!(
            "classification:missing-items:{}",
            tuple_list(&missing)
        ));
    }
    if !extra.is_empty() {
        return Err(format!("classification:extra-items:{}", tuple_list(&extra)));
    }
    items.sort_by(|a, b| {
        let order = |item: &Json| {
            if item.get_str("kind") == Some("premise") {
                0
            } else {
                1
            }
        };
        order(a).cmp(&order(b)).then_with(|| {
            a.get_i64("index")
                .unwrap_or(0)
                .cmp(&b.get_i64("index").unwrap_or(0))
        })
    });
    Ok(items)
}

fn answer_markers(evidence: &str, answer_text: &str) -> (Vec<String>, Vec<String>) {
    let chars: Vec<char> = evidence.chars().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '`' {
            i += 1;
            let start = i;
            while i < chars.len() && chars[i] != '`' {
                i += 1;
            }
            let token: String = chars[start..i]
                .iter()
                .collect::<String>()
                .trim()
                .to_string();
            if !token.is_empty() && !tokens.contains(&token) {
                tokens.push(token);
            }
            if i < chars.len() {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    let present = tokens
        .iter()
        .filter(|token| answer_text.contains(token.as_str()))
        .cloned()
        .collect();
    let absent = tokens
        .iter()
        .filter(|token| !answer_text.contains(token.as_str()))
        .cloned()
        .collect();
    (present, absent)
}

fn find_classification_receipt(
    ctx: &eu::EvidenceContext,
    record: &Json,
    record_path: &Path,
) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    let evidence = record
        .get("evidence")
        .and_then(Json::as_array)
        .unwrap_or(&[]);
    for item in evidence {
        if !matches!(item, Json::Obj(_)) || item.get_str("kind") != Some("receipt") {
            continue;
        }
        let path = item
            .get("path")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if path.is_empty() {
            continue;
        }
        let resolved = eu::resolve_construction_evidence(&ctx.root, record_path, &path);
        let Ok(bytes) = fs::read(&resolved) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).to_string();
        if gov_util::splitlines_py(&text)
            .iter()
            .any(|line| is_table_row(line))
        {
            candidates.push(resolved);
        }
    }
    if candidates.len() == 1 {
        candidates.into_iter().next()
    } else {
        None
    }
}

fn count_lines(data: &[u8]) -> usize {
    let newlines = data.iter().filter(|&&b| b == b'\n').count();
    if !data.is_empty() && !data.ends_with(b"\n") {
        newlines + 1
    } else {
        newlines
    }
}

pub fn hand_authored_text_inventory(
    ctx: &eu::EvidenceContext,
    answer_text: &str,
) -> Result<Vec<Json>, String> {
    for (source, expected_lines, label) in [
        (
            PASS_CLOSE_SOURCE,
            PASS_CLOSE_LINES,
            "hand-authored-text-source",
        ),
        (
            PASS_CLOSE_PRIMITIVES_SOURCE,
            PASS_CLOSE_PRIMITIVES_SOURCE_LINES,
            "hand-authored-primitives-source",
        ),
    ] {
        let source_path = ctx.root.join(source);
        if !source_path.is_file() {
            return Err(format!("{label}-missing:{source}"));
        }
        let data = fs::read(&source_path).map_err(|error| error.to_string())?;
        let lines = count_lines(&data);
        if lines != expected_lines {
            return Err(format!(
                "{label}-lines-mismatch:{source}:{lines}!={expected_lines}"
            ));
        }
    }
    if !answer_text.contains("MADD_PASS_CARRIES") || !answer_text.contains("findshape") {
        return Ok(Vec::new());
    }
    let decision = |name: &str,
                    source: &str,
                    part_of: &str,
                    line_start: i64,
                    line_end: i64,
                    evidence: &str| {
        Json::object([
            ("name", Json::Str(name.to_string())),
            ("kind", Json::Str("decision".into())),
            ("part_of", Json::Str(part_of.to_string())),
            ("source", Json::Str(source.to_string())),
            ("lines", Json::Int(line_end - line_start + 1)),
            ("line_start", Json::Int(line_start)),
            ("line_end", Json::Int(line_end)),
            ("keyed_on", Json::Str("VarArith::Madd".into())),
            ("routine_specific", Json::Bool(true)),
            ("independently_derived", Json::Bool(false)),
            ("used_by_emitter", Json::Bool(true)),
            (
                "emit_condition",
                Json::Str(PASS_CLOSE_EMIT_CONDITION.into()),
            ),
            ("evidence", Json::array([Json::Str(evidence.to_string())])),
        ])
    };
    let entries = vec![
        Json::object([
            ("name", Json::Str("PASS_CLOSE_TACTIC".into())),
            ("kind", Json::Str("text".into())),
            ("source", Json::Str(PASS_CLOSE_SOURCE.into())),
            (
                "lines",
                Json::Int(PASS_CLOSE_LINE_END - PASS_CLOSE_LINE_START + 1),
            ),
            ("line_start", Json::Int(PASS_CLOSE_LINE_START)),
            ("line_end", Json::Int(PASS_CLOSE_LINE_END)),
            ("keyed_on", Json::Str("VarArith::Madd".into())),
            ("routine_specific", Json::Bool(true)),
            ("independently_derived", Json::Bool(false)),
            ("used_by_emitter", Json::Bool(true)),
            (
                "emit_condition",
                Json::Str(PASS_CLOSE_EMIT_CONDITION.into()),
            ),
            (
                "evidence",
                Json::array([
                    Json::Str(PASS_CLOSE_SOURCE.into()),
                    Json::Str(PASS_CLOSE_EMIT_CONDITION.into()),
                ]),
            ),
        ]),
        Json::object([
            ("name", Json::Str("PASS_CLOSE_PRIMITIVES".into())),
            ("kind", Json::Str("text".into())),
            ("source", Json::Str(PASS_CLOSE_PRIMITIVES_SOURCE.into())),
            (
                "lines",
                Json::Int(PASS_CLOSE_PRIMITIVES_LINE_END - PASS_CLOSE_PRIMITIVES_LINE_START + 1),
            ),
            ("line_start", Json::Int(PASS_CLOSE_PRIMITIVES_LINE_START)),
            ("line_end", Json::Int(PASS_CLOSE_PRIMITIVES_LINE_END)),
            ("keyed_on", Json::Str("reusable".into())),
            ("routine_specific", Json::Bool(false)),
            ("independently_derived", Json::Bool(false)),
            ("used_by_emitter", Json::Bool(true)),
            (
                "emit_condition",
                Json::Str(PASS_CLOSE_EMIT_CONDITION.into()),
            ),
            (
                "evidence",
                Json::array([
                    Json::Str(PASS_CLOSE_PRIMITIVES_SOURCE.into()),
                    Json::Str(PASS_CLOSE_EMIT_CONDITION.into()),
                ]),
            ),
        ]),
        decision(
            "PASS_CLOSE_SHAPE_SELECTORS",
            PASS_CLOSE_SOURCE,
            "PASS_CLOSE_TACTIC",
            110,
            163,
            &format!("{PASS_CLOSE_SOURCE}:110-163 (findshape and the shape predicates)"),
        ),
        decision(
            "PASS_CLOSE_WORD_P64",
            PASS_CLOSE_PRIMITIVES_SOURCE,
            "PASS_CLOSE_PRIMITIVES",
            350,
            363,
            &format!("{PASS_CLOSE_PRIMITIVES_SOURCE}:350-363 (WORD_P64 primitive)"),
        ),
        decision(
            "PASS_CLOSE_LHAND_RAND",
            PASS_CLOSE_SOURCE,
            "PASS_CLOSE_TACTIC",
            101,
            106,
            &format!("{PASS_CLOSE_SOURCE}:101-106 (lhand/rand term extraction)"),
        ),
        Json::object([
            ("name", Json::Str("PASS_CLOSE_W_TO_BW_RENAME".into())),
            ("kind", Json::Str("decision".into())),
            ("part_of", Json::Str("PASS_CLOSE_TACTIC".into())),
            ("source", Json::Str(PASS_CLOSE_SOURCE.into())),
            ("lines", Json::Int(2)),
            ("keyed_on", Json::Str("VarArith::Madd".into())),
            ("routine_specific", Json::Bool(true)),
            ("independently_derived", Json::Bool(false)),
            ("used_by_emitter", Json::Bool(true)),
            (
                "emit_condition",
                Json::Str(PASS_CLOSE_EMIT_CONDITION.into()),
            ),
            (
                "evidence",
                Json::array([Json::Str(format!(
                    "{PASS_CLOSE_SOURCE}:67,269 (goal variable w; read base bw)"
                ))]),
            ),
        ]),
        decision(
            "PASS_CLOSE_NSUM_BRIDGE",
            PASS_CLOSE_SOURCE,
            "PASS_CLOSE_TACTIC",
            300,
            309,
            &format!("{PASS_CLOSE_SOURCE}:300-309 (nsum bridge)"),
        ),
    ];
    Ok(entries)
}

fn csv_cell(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        other => eu::py_str(other),
    }
}

fn regenerate_hand_choices_ledger(
    ctx: &eu::EvidenceContext,
    directory: &Path,
    out_path: &Path,
) -> Result<(), String> {
    let header = vec![
        "task",
        "emitter_reproduces",
        "count",
        "historical_premises",
        "historical_terminal_stitch_facts",
        "derived",
        "no_longer_needed",
        "still_hand_supplied",
        "routine_specific_hand_authored_texts",
        "item_count",
        "record_sha256",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    let mut rows = Vec::new();
    let mut names: Vec<String> = fs::read_dir(directory)
        .map_err(|error| error.to_string())?
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
        .collect();
    names.sort();
    for name in names {
        if !name.ends_with(".json") || name == "schema.json" {
            continue;
        }
        let path = directory.join(&name);
        let data = fs::read(&path).map_err(|error| error.to_string())?;
        let record = match json::parse_exact(&data) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let Some(choices) = record
            .get("hand_choices")
            .filter(|v| matches!(v, Json::Obj(_)))
        else {
            continue;
        };
        let (_entries, counted, _text_problems) = construction::hand_authored_text_counts(choices);
        let items = choices.get("items").and_then(Json::as_array);
        let (counts, item_count, count_value) = if let Some(items) = items {
            let mut counts = BTreeMap::new();
            for state in construction::HAND_CHOICE_STATES {
                let count = items
                    .iter()
                    .filter(|item| item.get_str("state") == Some(*state))
                    .count();
                counts.insert(*state, count as i64);
            }
            (
                counts,
                Json::Int(items.len() as i64),
                choices.get("count").cloned().unwrap_or(Json::Null),
            )
        } else {
            let mut counts = BTreeMap::new();
            for state in construction::HAND_CHOICE_STATES {
                counts.insert(*state, 0);
            }
            (
                counts,
                Json::Str(String::new()),
                choices.get("count").cloned().unwrap_or(Json::Null),
            )
        };
        let emitter = record
            .get("emitter_reproduces")
            .map(eu::py_str)
            .unwrap_or_else(|| "None".into())
            .to_lowercase();
        let premises_len = choices
            .get("premises")
            .and_then(Json::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        let terminal_len = choices
            .get("terminal_stitch_facts")
            .and_then(Json::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        rows.push(vec![
            record
                .get("task")
                .map(eu::json_or_empty_str)
                .unwrap_or_default(),
            emitter,
            csv_cell(&count_value),
            premises_len.to_string(),
            terminal_len.to_string(),
            counts.get("derived").copied().unwrap_or(0).to_string(),
            counts
                .get("no_longer_needed")
                .copied()
                .unwrap_or(0)
                .to_string(),
            counts
                .get("still_hand_supplied")
                .copied()
                .unwrap_or(0)
                .to_string(),
            counted.len().to_string(),
            csv_cell(&item_count),
            crate::tools::sha256::hex(&data),
        ]);
    }
    eu::atomic_write_csv(out_path, &header, &rows)
}

fn update_evidence_dimensions_row(
    ctx: &eu::EvidenceContext,
    record_path: &Path,
    out_path: &Path,
) -> Result<(String, String, String), String> {
    let data = fs::read(record_path).map_err(|error| error.to_string())?;
    let record = json::parse_exact(&data).map_err(|error| error.to_string())?;
    let task = record
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let entry = construction::ConstructionEntry {
        record: record.clone(),
        path: eu::repo_relative(&ctx.root, record_path),
        sha256: crate::tools::sha256::hex(&data),
    };
    let raw = fs::read_to_string(out_path).map_err(|error| error.to_string())?;
    let table = crate::tools::csv::parse(&raw).map_err(|error| error.to_string())?;
    let Some((header, rows)) = table.split_first() else {
        return Err("ledger:no-row-for-task:missing-header".to_string());
    };
    let Some(task_index) = header.iter().position(|name| name == "task") else {
        return Err("ledger:no-row-for-task:missing-task-column".to_string());
    };
    let target_index = rows
        .iter()
        .position(|row| row.get(task_index).map(String::as_str) == Some(task.as_str()))
        .ok_or_else(|| format!("ledger:no-row-for-task:{task}"))?;
    let audit_path = ctx
        .root
        .join("research/receipts/xcii329-accepted-identity-audit.json");
    let audit_doc = if audit_path.exists() {
        eu::read_json(&audit_path).unwrap_or(Json::object([("tasks", Json::Arr(Vec::new()))]))
    } else {
        Json::object([("tasks", Json::Arr(Vec::new()))])
    };
    let audit: BTreeMap<String, Json> = eu::json_array(audit_doc.get("tasks"))
        .into_iter()
        .filter(|item| matches!(item, Json::Obj(_)))
        .filter_map(|item| {
            item.get("task")
                .map(eu::py_str)
                .map(|task| (task, item.clone()))
        })
        .collect();
    let emission = eu::load_csv_map(
        &ctx.root.join("research/axis-a/current-emission.csv"),
        "task",
    );
    let protocol_path = ctx.root.join("research/protocols/withholding.json");
    let protocol = if protocol_path.exists() {
        eu::read_json(&protocol_path).unwrap_or(Json::object(Vec::<(String, Json)>::new()))
    } else {
        Json::object(Vec::<(String, Json)>::new())
    };
    let mut emitter_cache: BTreeMap<String, Option<String>> = BTreeMap::new();
    let arch = metrics::arch_of(&task).to_string();
    emitter_cache.insert(arch, metrics::emitter_digest(ctx, &task));
    let target_row = &rows[target_index];
    let get = |name: &str| -> String {
        header
            .iter()
            .position(|h| h == name)
            .and_then(|index| target_row.get(index))
            .cloned()
            .unwrap_or_default()
    };
    let before = get("currently_reproducible").trim().to_string();
    let before_independent = get("independently_constructed").trim().to_string();
    let (reproducible, reproducible_reason) = metrics::current_emission_dimension(
        ctx,
        &task,
        audit.get(&task),
        &emission,
        &emitter_cache,
        Some(&entry),
        None,
    );
    let empty_coverage = Json::object(Vec::<(String, Json)>::new());
    let (independent, independent_reason) = withholding::independence_dimension(
        ctx,
        &task,
        &empty_coverage,
        &protocol,
        &protocol_path,
        Some(&entry),
    );
    let mut new_row: Vec<String> = target_row.clone();
    let set = |row: &mut Vec<String>, name: &str, value: String| {
        if let Some(index) = header.iter().position(|h| h == name) {
            while row.len() <= index {
                row.push(String::new());
            }
            row[index] = value;
        }
    };
    set(&mut new_row, "currently_reproducible", reproducible.clone());
    set(
        &mut new_row,
        "currently_reproducible_reason",
        reproducible_reason.clone(),
    );
    set(
        &mut new_row,
        "independently_constructed",
        independent.clone(),
    );
    set(
        &mut new_row,
        "independently_constructed_reason",
        independent_reason.clone(),
    );
    let mut differences: Vec<Json> = Vec::new();
    let raw_differences = get("policy_differences");
    if !raw_differences.trim().is_empty() {
        if let Ok(Json::Arr(parsed)) = json::parse_exact(raw_differences.trim().as_bytes()) {
            differences = parsed;
        }
    }
    for (dimension, old, new, reason) in [
        (
            "currently_reproducible",
            before.as_str(),
            reproducible.as_str(),
            reproducible_reason.as_str(),
        ),
        (
            "independently_constructed",
            before_independent.as_str(),
            independent.as_str(),
            independent_reason.as_str(),
        ),
    ] {
        if old.is_empty() || old == new {
            continue;
        }
        let policy_id = metrics::dimension_policy(dimension);
        differences.retain(|item| {
            !(matches!(item, Json::Obj(_)) && item.get_str("dimension") == Some(dimension))
        });
        differences.push(Json::object([
            ("dimension", Json::Str(dimension.to_string())),
            ("committed", Json::Str(old.to_string())),
            ("regenerated", Json::Str(new.to_string())),
            ("policy", Json::Str(policy_id.to_string())),
            ("authoritative_reason", Json::Str(String::new())),
            ("generated_reason", Json::Str(reason.to_string())),
            (
                "note",
                Json::Str(metrics::policy_note(policy_id).to_string()),
            ),
            (
                "regression",
                Json::Bool(policy::negative_preservation_violation(old, new)),
            ),
        ]));
    }
    let differences_text = if differences.is_empty() {
        String::new()
    } else {
        json::encode_canonical(&Json::Arr(differences))
    };
    set(&mut new_row, "policy_differences", differences_text);
    let mut all_rows: Vec<Vec<String>> = Vec::with_capacity(rows.len() + 1);
    all_rows.push(header.clone());
    for (index, row) in rows.iter().enumerate() {
        if index == target_index {
            all_rows.push(new_row.clone());
        } else {
            all_rows.push(row.clone());
        }
    }
    eu::atomic_write_text(out_path, &eu::write_csv_crlf(&all_rows))?;
    Ok((task, before, reproducible))
}

pub fn recompute_construction_record(
    ctx: &eu::EvidenceContext,
    path: &str,
    verdict_path: &str,
    answer_path: &str,
    classification_path: Option<&str>,
    evidence_dimensions_out: Option<&str>,
    hand_choices_out: Option<&str>,
    attach_evidence: Option<(&str, &str)>,
    retire_evidence: Option<(&str, &str, &str)>,
) -> i32 {
    let path_obj = Path::new(path);
    let raw = match fs::read(path_obj) {
        Ok(raw) => raw,
        Err(error) => {
            println!("recompute: refused unreadable-record: {error}");
            return 2;
        }
    };
    let mut record = match json::parse_exact(&raw) {
        Ok(value) => value,
        Err(error) => {
            println!("recompute: refused invalid-json: {error}");
            return 2;
        }
    };
    if !matches!(record, Json::Obj(_)) {
        println!("recompute: refused record:not-an-object");
        return 2;
    }
    let task = record
        .get("task")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let verdict = match parse_checked_verdict_file(ctx, Path::new(verdict_path)) {
        Ok(value) => value,
        Err(error) => {
            println!("recompute: refused {error}");
            return 1;
        }
    };
    let answer_bytes = match fs::read(answer_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("recompute: refused answer-unreadable: {error}");
            return 2;
        }
    };
    let answer_sha = crate::tools::sha256::hex(&answer_bytes);
    let statement = record
        .get("statement")
        .filter(|v| matches!(v, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let certificate = record
        .get("certificate")
        .filter(|v| matches!(v, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let expected_conclusion = statement
        .get("expected_conclusion_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let verdict_conclusion = verdict
        .get("conclusion_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let verdict_answer = verdict
        .get("answer_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&verdict_conclusion)) {
        println!("recompute: refused verdict:conclusion-malformed");
        return 1;
    }
    if verdict_conclusion != expected_conclusion {
        println!(
            "recompute: refused verdict:conclusion-mismatch:verdict={verdict_conclusion}:record={expected_conclusion}"
        );
        return 1;
    }
    if !eu::is_hex64(Some(&verdict_answer)) {
        println!("recompute: refused verdict:answer-malformed");
        return 1;
    }
    if verdict_answer != answer_sha {
        println!(
            "recompute: refused verdict:answer-mismatch:verdict={verdict_answer}:answer={answer_sha}"
        );
        return 1;
    }
    let certificate_conclusion = certificate
        .get("conclusion_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if certificate_conclusion != expected_conclusion {
        println!("recompute: refused record:certificate-conclusion-disagrees-with-expected");
        return 1;
    }
    let record_object = record
        .get("object")
        .and_then(|o| o.get("sha256"))
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let verdict_object = verdict
        .get("object_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if eu::is_hex64(Some(&verdict_object))
        && eu::is_hex64(Some(&record_object))
        && verdict_object != record_object
    {
        println!(
            "recompute: refused verdict:object-mismatch:verdict={verdict_object}:record={record_object}"
        );
        return 1;
    }
    let choices = match record
        .get("hand_choices")
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        Some(value) => value.clone(),
        None => {
            println!("recompute: refused record:hand-choices-missing");
            return 1;
        }
    };
    let premises = match choices.get("premises") {
        Some(Json::Arr(items)) => items.clone(),
        _ => {
            println!("recompute: refused record:hand-choices-arrays-missing");
            return 1;
        }
    };
    let terminal = match choices.get("terminal_stitch_facts") {
        Some(Json::Arr(items)) => items.clone(),
        _ => {
            println!("recompute: refused record:hand-choices-arrays-missing");
            return 1;
        }
    };
    let mut source = Json::object([
        ("path", Json::Str(String::new())),
        ("sha256", Json::Str(String::new())),
    ]);
    let mut items: Option<Vec<Json>> = choices
        .get("items")
        .and_then(Json::as_array)
        .map(|v| v.to_vec());
    if let Some(classification_path) = classification_path {
        match parse_hand_choice_classification(
            ctx,
            Path::new(classification_path),
            &task,
            &premises,
            &terminal,
        ) {
            Ok(parsed) => items = Some(parsed),
            Err(error) => {
                println!("recompute: refused {error}");
                return 1;
            }
        }
        source = Json::object([
            (
                "path",
                Json::Str(eu::repo_relative(&ctx.root, Path::new(classification_path))),
            ),
            (
                "sha256",
                Json::Str(eu::file_sha256(Path::new(classification_path)).unwrap_or_default()),
            ),
        ]);
    } else if items.as_ref().map(|v| v.is_empty()).unwrap_or(true) {
        let candidate = find_classification_receipt(ctx, &record, path_obj);
        let Some(candidate) = candidate else {
            println!("recompute: refused classification:no-classification-source");
            return 1;
        };
        match parse_hand_choice_classification(ctx, &candidate, &task, &premises, &terminal) {
            Ok(parsed) => items = Some(parsed),
            Err(error) => {
                println!("recompute: refused {error}");
                return 1;
            }
        }
        source = Json::object([
            ("path", Json::Str(eu::repo_relative(&ctx.root, &candidate))),
            (
                "sha256",
                Json::Str(eu::file_sha256(&candidate).unwrap_or_default()),
            ),
        ]);
    }
    let Some(mut items) = items else {
        println!("recompute: refused classification:no-items");
        return 1;
    };
    if items.is_empty() {
        println!("recompute: refused classification:no-items");
        return 1;
    }
    let answer_text = String::from_utf8_lossy(&answer_bytes).to_string();
    for item in items.iter_mut() {
        if !matches!(item, Json::Obj(_)) {
            continue;
        }
        let evidence = item
            .get("evidence")
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        let (present, absent) = answer_markers(&evidence, &answer_text);
        let markers = Json::object([
            (
                "present",
                Json::Arr(present.iter().cloned().map(Json::Str).collect()),
            ),
            (
                "absent",
                Json::Arr(absent.iter().cloned().map(Json::Str).collect()),
            ),
        ]);
        eu::json_obj_mut_set(item, "markers", markers);
        let present_empty = present.is_empty();
        if item.get_str("state") == Some("derived") && present_empty {
            let id = item.get_str("id").unwrap_or("");
            println!("recompute: refused classification:derived-evidence-not-in-answer:{id}");
            return 1;
        }
    }
    let mut counts: BTreeMap<&str, i64> = BTreeMap::new();
    for state in construction::HAND_CHOICE_STATES {
        let count = items
            .iter()
            .filter(|item| item.get_str("state") == Some(*state))
            .count() as i64;
        counts.insert(*state, count);
    }
    let still_count = counts.get("still_hand_supplied").copied().unwrap_or(0);
    let classified: i64 = counts.values().sum();
    if classified != items.len() as i64 {
        println!("recompute: refused classification:unclassified-item");
        return 1;
    }
    let hand_authored_texts = match hand_authored_text_inventory(ctx, &answer_text) {
        Ok(entries) => entries,
        Err(error) => {
            println!("recompute: refused {error}");
            return 1;
        }
    };
    let choices_payload = Json::object([(
        "hand_authored_texts",
        Json::Arr(hand_authored_texts.clone()),
    )]);
    let (_entries, counted_texts, text_problems) =
        construction::hand_authored_text_counts(&choices_payload);
    if !text_problems.is_empty() {
        for problem in text_problems {
            println!("recompute: refused {problem}");
        }
        return 1;
    }
    let text_count = counted_texts.len() as i64;
    let raw_manual = choices
        .get("manual_switch_hand_choices")
        .cloned()
        .unwrap_or(Json::Int(0));
    let manual_count = match &raw_manual {
        Json::Int(n) if *n >= 0 => *n,
        Json::UInt(n) if *n <= i64::MAX as u64 => *n as i64,
        _ => {
            println!(
                "recompute: refused manual_switch_hand_choices:{}",
                eu::py_repr_value(&raw_manual)
            );
            return 1;
        }
    };
    let count = still_count + text_count + manual_count;
    let mut previous = Json::object([
        (
            "emitter_reproduces",
            record
                .get("emitter_reproduces")
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "hand_choices_count",
            choices.get("count").cloned().unwrap_or(Json::Null),
        ),
        (
            "certificate_answer_sha256",
            certificate
                .get("answer_sha256")
                .cloned()
                .unwrap_or(Json::Null),
        ),
    ]);
    if let Some(existing_previous) = record
        .get("recomputation")
        .filter(|v| matches!(v, Json::Obj(_)))
        .and_then(|r| r.get("previous"))
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        previous = existing_previous.clone();
    }
    let mut new_record = record.clone();
    eu::json_obj_mut_set(&mut new_record, "emitter_reproduces", Json::Bool(true));
    eu::json_obj_mut_set(
        &mut new_record,
        "independently_constructed",
        Json::Bool(false),
    );
    let mut new_certificate = certificate.clone();
    eu::json_obj_mut_set(
        &mut new_certificate,
        "answer_sha256",
        Json::Str(answer_sha.clone()),
    );
    eu::json_obj_mut_set(
        &mut new_certificate,
        "conclusion_sha256",
        Json::Str(expected_conclusion.clone()),
    );
    eu::json_obj_mut_set(
        &mut new_certificate,
        "answer_source",
        Json::Str(format!(
            "the emitter-only answer {} (sha256 {answer_sha}), sealed by the XCII.438 CheckedVerdict",
            eu::repo_relative(&ctx.root, Path::new(answer_path))
        )),
    );
    eu::json_obj_mut_set(&mut new_record, "certificate", new_certificate);
    let previous_sealed = record
        .get("sealed_verdict")
        .filter(|v| matches!(v, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let hyp = {
        let raw = verdict.get("hyp");
        let text = if eu::py_truthy(raw) {
            raw.map(eu::py_str).unwrap_or_else(|| "0".into())
        } else {
            "0".to_string()
        };
        text.parse::<i64>().unwrap_or(0)
    };
    let frees = {
        let raw = verdict.get("frees");
        let text = if eu::py_truthy(raw) {
            raw.map(eu::py_str).unwrap_or_else(|| "0".into())
        } else {
            "0".to_string()
        };
        text.parse::<i64>().unwrap_or(0)
    };
    let mut new_sealed = Json::object([
        (
            "theorem",
            Json::Str(
                verdict
                    .get("theorem")
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default(),
            ),
        ),
        ("status", Json::Str("CHECKED".into())),
        ("hyp", Json::Int(hyp)),
        ("frees", Json::Int(frees)),
        ("axiom_mask", mask_ids(verdict.get("axiom_mask"))),
        ("answer_sha256", Json::Str(verdict_answer.clone())),
        ("conclusion_sha256", Json::Str(verdict_conclusion.clone())),
        (
            "object_sha256",
            Json::Str(if verdict_object.is_empty() {
                record_object.clone()
            } else {
                verdict_object.clone()
            }),
        ),
        (
            "source",
            Json::Str("research/receipts/xcii438-emitter-closing.md".into()),
        ),
    ]);
    for (name, source_name) in [
        ("kernel_rc", "kernel_exit"),
        ("adjudicator_rc", "adjudicator_exit"),
    ] {
        if let Some(value) = verdict.get(source_name) {
            if !value.is_null() {
                let parsed = match value {
                    Json::Int(n) => *n,
                    Json::Str(text) => text.parse::<i64>().unwrap_or(0),
                    _ => value.as_i64().unwrap_or(0),
                };
                eu::json_obj_mut_set(&mut new_sealed, name, Json::Int(parsed));
            } else if let Some(prev) = previous_sealed.get(name) {
                if !prev.is_null() {
                    eu::json_obj_mut_set(&mut new_sealed, name, prev.clone());
                }
            }
        } else if let Some(prev) = previous_sealed.get(name) {
            if !prev.is_null() {
                eu::json_obj_mut_set(&mut new_sealed, name, prev.clone());
            }
        }
    }
    eu::json_obj_mut_set(&mut new_record, "sealed_verdict", new_sealed);
    let mut binding = record
        .get("answer_binding")
        .filter(|v| matches!(v, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    let mut harness_answer = binding
        .get("harness_answer_sha256")
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if !eu::is_hex64(Some(&harness_answer)) {
        harness_answer = certificate
            .get("answer_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
    }
    let differ = harness_answer != answer_sha;
    eu::json_obj_mut_set(
        &mut binding,
        "harness_answer_sha256",
        Json::Str(harness_answer),
    );
    eu::json_obj_mut_set(
        &mut binding,
        "sealed_verdict_answer_sha256",
        Json::Str(answer_sha.clone()),
    );
    eu::json_obj_mut_set(
        &mut binding,
        "emitter_answer_sha256",
        Json::Str(answer_sha.clone()),
    );
    eu::json_obj_mut_set(&mut binding, "differ", Json::Bool(differ));
    eu::json_obj_mut_set(
        &mut binding,
        "binds",
        Json::Str("sealed_verdict_answer_sha256".into()),
    );
    eu::json_obj_mut_set(
        &mut binding,
        "note",
        Json::Str("The historical harness answer and the XCII.438 emitter-only answer are both recorded; the certificate binds the sealed verdict's answer, which is the sha256 of the supplied emitter answer. They differ, so `differ` is true; no reader has to infer which answer the record is about.".into()),
    );
    eu::json_obj_mut_set(&mut new_record, "answer_binding", binding);
    let mut evidence: Vec<Json> = record
        .get("evidence")
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let receipt_rel = "research/receipts/xcii438-emitter-closing.md";
    let receipt_sha = eu::file_sha256(&ctx.root.join(receipt_rel)).unwrap_or_default();
    let mut receipt_found = false;
    for item in evidence.iter_mut() {
        if matches!(item, Json::Obj(_)) && item.get_str("path") == Some(receipt_rel) {
            eu::json_obj_mut_set(item, "sha256", Json::Str(receipt_sha.clone()));
            receipt_found = true;
        }
        if matches!(item, Json::Obj(_))
            && item.get_str("path") == Some("research/receipts/xcii405-madd-emitter.md")
        {
            eu::json_obj_mut_set(
                item,
                "role",
                Json::Str("historical: before XCII.438 the live emitter's candidate returned no CheckedVerdict; superseded by XCII.438 for the reproduction claim".into()),
            );
        }
    }
    if !receipt_found {
        evidence.push(Json::object([
            ("kind", Json::Str("receipt".into())),
            ("path", Json::Str(receipt_rel.into())),
            ("sha256", Json::Str(receipt_sha)),
            (
                "role",
                Json::Str("the sealed emitter-only CheckedVerdict and the item-by-item hand-choice recomputation (XCII.438)".into()),
            ),
        ]));
    }
    if let Some((retire_path, replacement_path, retire_reason)) = retire_evidence {
        if retire_reason.trim().is_empty() {
            println!("recompute: refused retire-evidence:reason-missing");
            return 2;
        }
        let target = gov_util::normpath(Path::new(retire_path))
            .to_string_lossy()
            .replace('\\', "/");
        let replacement_rel = eu::repo_relative(&ctx.root, Path::new(replacement_path));
        let index = evidence.iter().position(|item| {
            matches!(item, Json::Obj(_))
                && gov_util::normpath(Path::new(
                    item.get("path").and_then(Json::as_str).unwrap_or(""),
                ))
                .to_string_lossy()
                .replace('\\', "/")
                    == target
        });
        let Some(index) = index else {
            println!("recompute: refused retire-evidence:path-not-in-record:{retire_path}");
            return 2;
        };
        let replacement_abs = if Path::new(replacement_path).is_absolute() {
            PathBuf::from(replacement_path)
        } else {
            ctx.root.join(replacement_path)
        };
        if !replacement_abs.is_file() {
            println!("recompute: refused retire-evidence:replacement-missing:{replacement_path}");
            return 2;
        }
        evidence[index] = Json::object([
            ("kind", Json::Str("observation".into())),
            ("path", Json::Str(replacement_rel)),
            (
                "sha256",
                Json::Str(eu::file_sha256(&replacement_abs).unwrap_or_default()),
            ),
            ("role", Json::Str(retire_reason.trim().to_string())),
        ]);
    }
    eu::json_obj_mut_set(&mut new_record, "evidence", Json::Arr(evidence));
    let mut new_choices = choices.clone();
    eu::json_obj_mut_set(&mut new_choices, "count", Json::Int(count));
    eu::json_obj_mut_set(
        &mut new_choices,
        "still_hand_supplied",
        Json::Int(still_count),
    );
    eu::json_obj_mut_set(
        &mut new_choices,
        "routine_specific_hand_authored_texts",
        Json::Int(text_count),
    );
    eu::json_obj_mut_set(
        &mut new_choices,
        "count_basis",
        Json::Str("hand_authored_texts (routine_specific, used_by_emitter, not independently_derived) + items (still_hand_supplied)".into()),
    );
    eu::json_obj_mut_set(&mut new_choices, "items", Json::Arr(items.clone()));
    eu::json_obj_mut_set(
        &mut new_choices,
        "hand_authored_texts",
        Json::Arr(hand_authored_texts.clone()),
    );
    eu::json_obj_mut_set(
        &mut new_choices,
        "migration",
        Json::object([
            ("schema", Json::Str(construction::HAND_CHOICE_MIGRATION_SCHEMA.into())),
            (
                "note",
                Json::Str("The original 18 choices remain in premises and terminal_stitch_facts as historical input. `items` carries the per-item recomputation: each historical choice is classified derived, no_longer_needed or still_hand_supplied with an evidence pointer. `count` is routine-specific hand-authored texts (not independently derived) plus still_hand_supplied items; `recomputed_count` is the item-only still_hand_supplied count.".into()),
            ),
            (
                "historical_count",
                Json::Int((premises.len() + terminal.len()) as i64),
            ),
            ("recomputed_count", Json::Int(still_count)),
            ("hand_authored_texts", Json::Int(text_count)),
            ("reported_count", Json::Int(count)),
            (
                "states",
                Json::Arr(
                    construction::HAND_CHOICE_STATES
                        .iter()
                        .map(|s| Json::Str((*s).to_string()))
                        .collect(),
                ),
            ),
        ]),
    );
    eu::json_obj_mut_set(
        &mut new_choices,
        "summary",
        Json::Str(format!(
            "XCII.438 recomputes the 18 historical choices item by item: {} are derived by the current emitter, {} are no longer needed, and {still_count} are still hand-supplied. XCII.442 adds the hand-authored text inventory: {text_count} routine-specific hand-authored text(s) are used by the emitter and not independently derived, so the reported count is {count} ({text_count} text(s) + {still_count} still-hand-supplied item(s)). The 12 premises and 6 terminal stitch facts remain in the historical arrays; `items` carries the per-item state and the emitted lemma/fact evidence pointer. `count` is not the historical array length.",
            counts.get("derived").copied().unwrap_or(0),
            counts.get("no_longer_needed").copied().unwrap_or(0)
        )),
    );
    eu::json_obj_mut_set(&mut new_record, "hand_choices", new_choices);
    let mut claims = record
        .get("claims")
        .filter(|v| matches!(v, Json::Obj(_)))
        .cloned()
        .unwrap_or_else(|| Json::object(Vec::<(String, Json)>::new()));
    eu::json_obj_mut_set(&mut claims, "independently_constructed", Json::Bool(false));
    eu::json_obj_mut_set(&mut claims, "emitter_reproduced", Json::Bool(true));
    eu::json_obj_mut_set(
        &mut claims,
        "statement",
        Json::Str("This construction is NOT independently constructed. The current emitter reproduces a sealed CheckedVerdict for the same statement (XCII.438) and the emitted answer is byte-identical to the supplied answer, so emitter_reproduced is true; but the closing and the inlined lemma library are hand-authored emitter texts, so independence stays false and no withholding record exists.".into()),
    );
    eu::json_obj_mut_set(&mut new_record, "claims", claims);
    eu::json_obj_mut_set(
        &mut new_record,
        "recomputation",
        Json::object([
            (
                "mode",
                Json::Str("tools/evidence_dimensions.py --recompute-construction-record".into()),
            ),
            (
                "verdict_file",
                Json::Str(eu::repo_relative(&ctx.root, Path::new(verdict_path))),
            ),
            (
                "verdict_sha256",
                Json::Str(eu::file_sha256(Path::new(verdict_path)).unwrap_or_default()),
            ),
            (
                "answer_file",
                Json::Str(eu::repo_relative(&ctx.root, Path::new(answer_path))),
            ),
            ("answer_sha256", Json::Str(answer_sha.clone())),
            ("classification_source", source),
            ("previous", previous),
            (
                "states",
                Json::object([
                    (
                        "derived",
                        Json::Int(counts.get("derived").copied().unwrap_or(0)),
                    ),
                    (
                        "no_longer_needed",
                        Json::Int(counts.get("no_longer_needed").copied().unwrap_or(0)),
                    ),
                    (
                        "still_hand_supplied",
                        Json::Int(counts.get("still_hand_supplied").copied().unwrap_or(0)),
                    ),
                ]),
            ),
            ("still_hand_supplied", Json::Int(still_count)),
            ("hand_authored_texts", Json::Int(text_count)),
            ("count", Json::Int(count)),
            ("recomputed_at", Json::Str(eu::today_local_iso())),
            (
                "recomputed_by",
                Json::Str(
                    "T11.72.7 / XCII.439 + T11.77.1 / XCII.442 recompute agent session".into(),
                ),
            ),
        ]),
    );
    if let Some((bundle_dir, manifest_path)) = attach_evidence {
        match bundle::evidence_bundle_block(ctx, &new_record, bundle_dir, manifest_path) {
            Ok(block) => {
                eu::json_obj_mut_set(&mut new_record, "evidence_bundle", block);
            }
            Err(error) => {
                println!("recompute: refused {error}");
                return 1;
            }
        }
    } else if new_record.get("evidence_bundle").is_some() {
        eu::json_obj_remove(&mut new_record, "evidence_bundle");
        println!("recompute: dropped stale evidence_bundle (no --attach-evidence)");
    }
    let problems = construction::validate_construction_record(ctx, &new_record, path_obj);
    if !problems.is_empty() {
        println!("recompute: refused record:the recomputed record does not validate");
        for problem in problems {
            println!("  refuse {problem}");
        }
        return 1;
    }
    if let Err(error) = eu::atomic_write_json(path_obj, &new_record) {
        println!("recompute: refused write: {error}");
        return 1;
    }
    println!(
        "recompute: wrote {}",
        eu::repo_relative(&ctx.root, path_obj)
    );
    println!("  task {task}");
    println!("  emitter_reproduces true");
    println!(
        "  hand_choices_count {count} = {text_count} routine-specific hand-authored text(s) + {still_count} still_hand_supplied of {} historical items (derived={}, no_longer_needed={})",
        items.len(),
        counts.get("derived").copied().unwrap_or(0),
        counts.get("no_longer_needed").copied().unwrap_or(0)
    );
    for entry in &hand_authored_texts {
        if entry.get_str("kind") == Some("text") {
            println!(
                "  hand_authored_text {} source={} lines={} keyed_on={} routine_specific={}",
                entry
                    .get("name")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into()),
                entry
                    .get("source")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into()),
                entry
                    .get("lines")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into()),
                entry
                    .get("keyed_on")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into()),
                entry
                    .get("routine_specific")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into())
                    .to_lowercase()
            );
        }
    }
    println!("  verdict_answer_sha256 {verdict_answer}");
    println!("  answer_sha256 {answer_sha}");
    if attach_evidence.is_some() {
        if let Some(block) = new_record.get("evidence_bundle") {
            let files_len = block
                .get("files")
                .and_then(Json::as_array)
                .map(|a| a.len())
                .unwrap_or(0);
            println!(
                "  evidence_bundle {}/{} sha256={} files={files_len}",
                block
                    .get("root")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into()),
                block
                    .get("manifest")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into()),
                block
                    .get("manifest_sha256")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into())
            );
        }
    }
    let ledger_out = hand_choices_out.map(PathBuf::from).unwrap_or_else(|| {
        ctx.root
            .join("research/axis-a/construction-records/hand-choices.csv")
    });
    let construction_dir = ctx.root.join("research/axis-a/construction-records");
    if let Err(error) = regenerate_hand_choices_ledger(ctx, &construction_dir, &ledger_out) {
        eprintln!("recompute: refused ledger-regeneration: {error}");
        return 1;
    }
    println!("  wrote {}", eu::repo_relative(&ctx.root, &ledger_out));
    let dimensions_out = evidence_dimensions_out
        .map(PathBuf::from)
        .unwrap_or_else(|| ctx.root.join("research/axis-a/evidence-dimensions.csv"));
    match update_evidence_dimensions_row(ctx, path_obj, &dimensions_out) {
        Ok((ledger_task, before, after)) => {
            println!(
                "  wrote {} ({ledger_task} currently_reproducible {before}->{after})",
                eu::repo_relative(&ctx.root, &dimensions_out)
            );
        }
        Err(error) => {
            eprintln!("recompute: refused ledger-regeneration: {error}");
            return 1;
        }
    }
    0
}
