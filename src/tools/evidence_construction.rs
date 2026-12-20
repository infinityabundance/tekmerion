//! Construction-record validation (`tekmerion.construction-record/1`) from
//! `tools/evidence_dimensions.py` (T11.131.2b).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::evidence_bundle as bundle;
use crate::tools::evidence_util as eu;
use crate::tools::evidence_withholding as withholding;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};

pub const CONSTRUCTION_RECORD_SCHEMA: &str = "tekmerion.construction-record/1";
pub const CONSTRUCTION_METHODS: &[&str] = &[
    "hand-guided",
    "templated",
    "emitter",
    "transplanted",
    "independent-synthesis",
];
pub const HAND_CHOICE_STATES: &[&str] = &["derived", "no_longer_needed", "still_hand_supplied"];
pub const HAND_CHOICE_ITEM_KINDS: &[&str] = &["premise", "terminal_stitch_fact"];
pub const HAND_CHOICE_MIGRATION_SCHEMA: &str = "tekmerion.construction-record/1+hand-choice-items";
pub const ATTEMPT_ACCOUNTING_SCHEMA: &str = "tekmerion.attempt-accounting/v1";
pub const HAND_AUTHORED_TEXT_KINDS: &[&str] = &["text", "decision"];
pub const HAND_AUTHORED_TEXT_FLAGS: &[&str] = &[
    "routine_specific",
    "independently_derived",
    "used_by_emitter",
];
pub const SWITCH_KINDS: &[&str] = &["default", "automatic_retry", "manual_switch"];
pub const ATTEMPT_STATUSES: &[&str] = &["failed", "passing", "unknown"];
pub const HAND_CHOICE_KIND: &str = "exec-ctor-manual-switch";

#[derive(Debug, Clone)]
pub struct ConstructionEntry {
    pub record: Json,
    pub path: String,
    pub sha256: String,
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn string_or_empty(value: &Json, key: &str) -> String {
    value.get(key).map(eu::json_or_empty_str).unwrap_or_default()
}

fn trimmed_value(value: Option<&Json>) -> String {
    value
        .map(eu::json_or_empty_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub fn hand_authored_text_counts(choices: &Json) -> (Vec<Json>, Vec<Json>, Vec<String>) {
    let entries_value = if matches!(choices, Json::Obj(_)) {
        choices.get("hand_authored_texts")
    } else {
        None
    };
    let Some(entries_value) = entries_value else {
        return (Vec::new(), Vec::new(), Vec::new());
    };
    if entries_value.is_null() {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let Json::Arr(entries) = entries_value else {
        return (
            Vec::new(),
            Vec::new(),
            vec!["hand-authored-texts-not-a-list".to_string()],
        );
    };
    let mut problems = Vec::new();
    let mut counted = Vec::new();
    let mut names: BTreeSet<String> = BTreeSet::new();
    for (position, entry) in entries.iter().enumerate() {
        if !matches!(entry, Json::Obj(_)) {
            problems.push(format!("hand-authored-texts[{position}]-not-an-object"));
            continue;
        }
        let name = entry
            .get("name")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let kind = {
            let raw = entry
                .get("kind")
                .map(eu::json_or_empty_str)
                .unwrap_or_default();
            if raw.is_empty() {
                "text".to_string()
            } else {
                raw.trim().to_string()
            }
        };
        let label = if !name.is_empty() {
            name.clone()
        } else {
            position.to_string()
        };
        if name.is_empty() {
            problems.push(format!("hand-authored-texts[{position}]-name-missing"));
        } else if !names.insert(name.clone()) {
            problems.push(format!("hand-authored-text-duplicate:{name}"));
        }
        if !HAND_AUTHORED_TEXT_KINDS.contains(&kind.as_str()) {
            problems.push(format!(
                "hand-authored-text-kind:{label}:{}",
                gov_util::py_repr(&kind)
            ));
        }
        if entry
            .get("source")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            problems.push(format!("hand-authored-text-missing-source:{label}"));
        }
        let evidence_values: Vec<String> = match entry.get("evidence") {
            Some(Json::Str(text)) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    Vec::new()
                } else {
                    vec![trimmed.to_string()]
                }
            }
            Some(Json::Arr(items)) => items
                .iter()
                .map(|value| eu::py_str(value).trim().to_string())
                .filter(|value| !value.is_empty())
                .collect(),
            _ => Vec::new(),
        };
        if evidence_values.is_empty() {
            problems.push(format!("hand-authored-text-missing-evidence:{label}"));
        }
        for flag in HAND_AUTHORED_TEXT_FLAGS {
            if !matches!(entry.get(flag), Some(Json::Bool(_))) {
                problems.push(format!(
                    "hand-authored-text-{}-not-a-boolean:{label}",
                    flag.replace('_', "-")
                ));
            }
        }
        if kind == "text"
            && entry.get("routine_specific").and_then(Json::as_bool) == Some(true)
            && entry.get("independently_derived").and_then(Json::as_bool) == Some(false)
            && entry.get("used_by_emitter").and_then(Json::as_bool) == Some(true)
        {
            counted.push(entry.clone());
        }
    }
    (entries.clone(), counted, problems)
}

fn manual_switch_hand_choice_count(choices: &Json, problems: &mut Vec<String>) -> i64 {
    let value = choices.get("manual_switch_hand_choices");
    let Some(value) = value else {
        return 0;
    };
    let valid = match value {
        Json::Int(n) => *n >= 0,
        Json::UInt(n) => *n <= i64::MAX as u64,
        _ => false,
    };
    if !valid {
        problems.push(format!(
            "hand-choices-manual-switch-hand-choices:{}",
            eu::py_repr_value(value)
        ));
        return 0;
    }
    value.as_i64().unwrap_or(0)
}

fn validate_attempt_accounting(record: &Json, choices: &Json, problems: &mut Vec<String>) {
    let accounting = record.get("attempt_accounting");
    if accounting.is_none() || accounting.map(Json::is_null).unwrap_or(false) {
        let declared = choices.get("manual_switch_hand_choices");
        let positive = match declared {
            Some(Json::Int(n)) => *n > 0,
            Some(Json::UInt(n)) => *n > 0,
            _ => false,
        };
        if positive {
            problems.push("attempt-accounting-missing-for-manual-switch-hand-choice".to_string());
        }
        return;
    }
    let Some(accounting) = accounting else {
        return;
    };
    if !matches!(accounting, Json::Obj(_)) {
        problems.push("attempt-accounting-not-an-object".to_string());
        return;
    }
    if accounting.get("schema").and_then(Json::as_str) != Some(ATTEMPT_ACCOUNTING_SCHEMA) {
        let value = accounting.get("schema").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "attempt-accounting-schema:{}",
            eu::py_repr_value(&value)
        ));
    }
    if trimmed_value(accounting.get("default_exec_ctor")).is_empty() {
        problems.push("attempt-accounting-default-exec-ctor-missing".to_string());
    }
    let attempts: Vec<Json> = match accounting.get("attempts") {
        Some(Json::Arr(items)) if !items.is_empty() => items.clone(),
        _ => {
            problems.push("attempt-accounting-attempts-missing-or-empty".to_string());
            Vec::new()
        }
    };
    let mut manual_switch_count = 0i64;
    for (position, attempt) in attempts.iter().enumerate() {
        let position = (position + 1) as i64;
        let label = format!("attempt-accounting-attempts[{}]", position - 1);
        if !matches!(attempt, Json::Obj(_)) {
            problems.push(format!("{label}-not-an-object"));
            continue;
        }
        let index = attempt.get("attempt_index");
        let index_ok = matches!(index, Some(Json::Int(n)) if *n == position)
            || matches!(index, Some(Json::UInt(n)) if *n == position as u64);
        if !index_ok {
            let value = index.cloned().unwrap_or(Json::Null);
            problems.push(format!("{label}-index:{}", eu::py_repr_value(&value)));
        }

        if trimmed_value(attempt.get("constructor")).is_empty() {
            problems.push(format!("{label}-constructor-missing"));
        }
        let switch_kind = trimmed_value(attempt.get("switch_kind"));
        if !SWITCH_KINDS.contains(&switch_kind.as_str()) {
            problems.push(format!(
                "{label}-switch-kind:{}",
                gov_util::py_repr(&switch_kind)
            ));
        }
        if trimmed_value(attempt.get("switch_reason")).is_empty() {
            problems.push(format!("{label}-switch-reason-missing"));
        }
        let automatic = attempt.get("automatic_retry");
        let manual = attempt.get("manual_switch");
        let hand = attempt.get("hand_choice");
        for (name, value) in [
            ("automatic_retry", automatic),
            ("manual_switch", manual),
            ("hand_choice", hand),
        ] {
            if !matches!(value, Some(Json::Bool(_))) {
                problems.push(format!("{label}-{name}-not-a-boolean"));
            }
        }
        if let Some(value) = automatic.and_then(Json::as_bool) {
            if value != (switch_kind == "automatic_retry") {
                problems.push(format!(
                    "{label}-automatic-retry-disagrees-with-switch-kind"
                ));
            }
        }
        if let Some(value) = manual.and_then(Json::as_bool) {
            if value != (switch_kind == "manual_switch") {
                problems.push(format!("{label}-manual-switch-disagrees-with-switch-kind"));
            }
        }
        if let (Some(manual_bool), Some(hand_bool)) =
            (manual.and_then(Json::as_bool), hand.and_then(Json::as_bool))
        {
            if manual_bool != hand_bool {
                problems.push(format!("{label}-manual-switch-without-hand-choice"));
            }
        }
        if eu::py_truthy(manual) {
            manual_switch_count += 1;
            let kind_value = attempt.get("hand_choice_kind");
            let kind_text = kind_value
                .map(eu::json_or_empty_str)
                .unwrap_or_default()
                .trim()
                .to_string();
            if kind_text != HAND_CHOICE_KIND {
                problems.push(format!(
                    "{label}-hand-choice-kind:{}",
                    eu::py_repr_value(kind_value.unwrap_or(&Json::Null))
                ));
            }
        }
        let status = trimmed_value(attempt.get("status"));
        if !ATTEMPT_STATUSES.contains(&status.as_str()) {
            problems.push(format!("{label}-status:{}", gov_util::py_repr(&status)));
        }
        let kernel_rc = attempt.get("kernel_rc");
        let kernel_int = matches!(kernel_rc, Some(Json::Int(_) | Json::UInt(_)));
        if !kernel_int {
            let value = kernel_rc.cloned().unwrap_or(Json::Null);
            problems.push(format!("{label}-kernel-rc:{}", eu::py_repr_value(&value)));
        }
        let adjudicator_rc = attempt.get("adjudicator_rc");
        if let Some(value) = adjudicator_rc {
            if !value.is_null() && !matches!(value, Json::Int(_) | Json::UInt(_)) {
                problems.push(format!(
                    "{label}-adjudicator-rc:{}",
                    eu::py_repr_value(value)
                ));
            }
        }
        if trimmed_value(attempt.get("reason")).is_empty() {
            problems.push(format!("{label}-reason-missing"));
        }
        let retained = attempt.get("transcript_retained");
        match retained.and_then(Json::as_bool) {
            None => problems.push(format!("{label}-transcript-retained-not-a-boolean")),
            Some(true) => {
                let digest = attempt
                    .get("transcript_sha256")
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                if !eu::is_hex64(Some(&digest)) {
                    problems.push(format!("{label}-transcript-sha256-malformed"));
                }
                if trimmed_value(attempt.get("transcript")).is_empty() {
                    problems.push(format!("{label}-transcript-missing"));
                }
            }
            Some(false) => {
                if trimmed_value(attempt.get("transcript_unavailable_reason")).is_empty() {
                    problems.push(format!("{label}-transcript-unavailable-reason-missing"));
                }
            }
        }
    }
    let declared = accounting.get("manual_switch_hand_choice_count");
    let declared_valid = match declared {
        Some(Json::Int(n)) => *n >= 0,
        Some(Json::UInt(n)) => *n <= i64::MAX as u64,
        _ => false,
    };
    if !declared_valid {
        let value = declared.cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "attempt-accounting-manual-switch-count:{}",
            eu::py_repr_value(&value)
        ));
    } else {
        let declared_value = declared.and_then(Json::as_i64).unwrap_or(0);
        if declared_value != manual_switch_count {
            problems.push(format!(
                "attempt-accounting-manual-switch-count:{declared_value}!=manual-switches={manual_switch_count}"
            ));
        }
        let hand_count = choices
            .get("manual_switch_hand_choices")
            .cloned()
            .unwrap_or(Json::Int(0));
        if manual_switch_count > 0 {
            if accounting
                .get("hand_choice_accounted")
                .and_then(Json::as_bool)
                != Some(true)
            {
                problems.push("attempt-accounting-manual-switch-not-accounted".to_string());
            }
            let hand_count_matches = hand_count == Json::Int(manual_switch_count);
            if !hand_count_matches {
                problems.push(format!(
                    "attempt-accounting-hand-choices-manual-switch-count:{}!={manual_switch_count}",
                    eu::py_str(&hand_count)
                ));
            }
        }
    }
    if !matches!(accounting.get("hand_choice_accounted"), Some(Json::Bool(_))) {
        problems.push("attempt-accounting-hand-choice-accounted-not-a-boolean".to_string());
    }
}

fn validate_hand_choice_items(choices: &Json, problems: &mut Vec<String>, text_count: i64) {
    let manual_count = manual_switch_hand_choice_count(choices, problems);
    let items_value = choices.get("items");
    if items_value.is_none() || items_value.map(Json::is_null).unwrap_or(false) {
        if choices.get("count").is_some() {
            let premises = choices.get("premises");
            let terminal = choices.get("terminal_stitch_facts");
            if let (Some(Json::Arr(premises)), Some(Json::Arr(terminal))) = (premises, terminal) {
                let expected =
                    premises.len() as i64 + terminal.len() as i64 + text_count + manual_count;
                let count = choices.get("count").cloned().unwrap_or(Json::Null);
                if count != Json::Int(expected) {
                    problems.push(format!(
                        "hand-choices-count:{}-is-not-{expected}",
                        eu::py_repr_value(&count)
                    ));
                }
            }
        }
        return;
    }
    let Some(Json::Arr(items)) = items_value else {
        problems.push("hand-choices-items-not-a-list".to_string());
        return;
    };
    let premises: Vec<Json> = match choices.get("premises") {
        Some(Json::Arr(values)) => values.clone(),
        _ => Vec::new(),
    };
    let terminal: Vec<Json> = match choices.get("terminal_stitch_facts") {
        Some(Json::Arr(values)) => values.clone(),
        _ => Vec::new(),
    };
    let mut expected_keys: BTreeSet<(String, i64)> = BTreeSet::new();
    for index in 0..premises.len() {
        expected_keys.insert(("premise".to_string(), index as i64));
    }
    for index in 0..terminal.len() {
        expected_keys.insert(("terminal_stitch_fact".to_string(), index as i64));
    }
    let mut seen: BTreeSet<(String, i64)> = BTreeSet::new();
    let mut still = 0i64;
    for (position, item) in items.iter().enumerate() {
        if !matches!(item, Json::Obj(_)) {
            problems.push(format!("hand-choices-items[{position}]-not-an-object"));
            continue;
        }
        let item_id = trimmed_value(item.get("id"));
        let kind = trimmed_value(item.get("kind"));
        let state = trimmed_value(item.get("state"));
        let evidence = trimmed_value(item.get("evidence"));
        let choice = trimmed_value(item.get("choice"));
        let index_value = item.get("index").cloned().unwrap_or(Json::Null);
        if item_id.is_empty() {
            problems.push(format!("hand-choices-items[{position}]-id-missing"));
        }
        if !HAND_CHOICE_ITEM_KINDS.contains(&kind.as_str()) {
            problems.push(format!(
                "hand-choices-items[{position}]-kind:{}",
                gov_util::py_repr(&kind)
            ));
        }
        if !HAND_CHOICE_STATES.contains(&state.as_str()) {
            problems.push(format!(
                "hand-choices-items[{position}]-state:{}",
                gov_util::py_repr(&state)
            ));
        } else if state == "still_hand_supplied" {
            still += 1;
        }
        if choice.is_empty() {
            problems.push(format!("hand-choices-items[{position}]-choice-missing"));
        }
        if evidence.is_empty() {
            problems.push(format!("hand-choices-items[{position}]-evidence-missing"));
        }
        let valid_index = match &index_value {
            Json::Int(n) => *n >= 0,
            Json::UInt(n) => *n <= i64::MAX as u64,
            _ => false,
        };
        if !valid_index {
            problems.push(format!(
                "hand-choices-items[{position}]-index:{}",
                eu::py_repr_value(&index_value)
            ));
            continue;
        }
        let index = index_value.as_i64().unwrap_or(0);
        let key = (kind.clone(), index);
        if !seen.insert(key.clone()) {
            problems.push(format!(
                "hand-choices-items[{position}]-duplicate:{kind}:{index}"
            ));
        }
        let historical = if kind == "premise" {
            &premises
        } else {
            &terminal
        };
        if index >= 0 && (index as usize) < historical.len() {
            let historical_text = eu::py_str(&historical[index as usize]);
            if choice != historical_text {
                let label = if item_id.is_empty() {
                    position.to_string()
                } else {
                    item_id.clone()
                };
                problems.push(format!(
                    "hand-choices-items[{label}]-choice-disagrees-with-{kind}[{index}]"
                ));
            }
        }
    }
    for (kind, index) in expected_keys.difference(&seen) {
        problems.push(format!("hand-choices-items-missing:{kind}:{index}"));
    }
    for (kind, index) in seen.difference(&expected_keys) {
        problems.push(format!("hand-choices-items-extra:{kind}:{index}"));
    }
    if choices.get("still_hand_supplied").is_some()
        && choices.get("still_hand_supplied") != Some(&Json::Int(still))
    {
        let value = choices
            .get("still_hand_supplied")
            .cloned()
            .unwrap_or(Json::Null);
        problems.push(format!(
            "hand-choices-still-hand-supplied:{}-is-not-{still}",
            eu::py_repr_value(&value)
        ));
    }
    if choices
        .get("routine_specific_hand_authored_texts")
        .is_some()
        && choices.get("routine_specific_hand_authored_texts") != Some(&Json::Int(text_count))
    {
        let value = choices
            .get("routine_specific_hand_authored_texts")
            .cloned()
            .unwrap_or(Json::Null);
        problems.push(format!(
            "hand-choices-routine-specific-hand-authored-texts:{}-is-not-{text_count}",
            eu::py_repr_value(&value)
        ));
    }
    if choices.get("count").is_some()
        && choices.get("count") != Some(&Json::Int(still + text_count + manual_count))
    {
        let value = choices.get("count").cloned().unwrap_or(Json::Null);
        problems.push(format!(
            "hand-choices-count:{}-is-not-{still}+{text_count}+{manual_count}",
            eu::py_repr_value(&value)
        ));
    }
}

fn validate_recomputation(recomputation: &Json, choices: &Json, problems: &mut Vec<String>) {
    if !matches!(recomputation, Json::Obj(_)) {
        problems.push("recomputation-not-an-object".to_string());
        return;
    }
    for name in ["verdict_file", "answer_file"] {
        if trimmed_value(recomputation.get(name)).is_empty() {
            problems.push(format!("recomputation-{name}-missing"));
        }
    }
    for name in ["verdict_sha256", "answer_sha256"] {
        let value = recomputation
            .get(name)
            .map(eu::json_or_empty_str)
            .unwrap_or_default();
        if !eu::is_hex64(Some(&value)) {
            problems.push(format!("recomputation-{name}-malformed"));
        }
    }
    let states = recomputation.get("states");
    let states_valid_obj = matches!(states, Some(Json::Obj(_)));
    if !states_valid_obj
        || HAND_CHOICE_STATES
            .iter()
            .any(|state| states.and_then(|s| s.get(state)).is_none())
    {
        problems.push("recomputation-states-missing".to_string());
        return;
    }
    let states = states.unwrap();
    let invalid_state = HAND_CHOICE_STATES.iter().any(|state| {
        let value = states.get(state).cloned().unwrap_or(Json::Null);
        match value {
            Json::Int(n) => n < 0,
            Json::UInt(_) => false,
            _ => true,
        }
    });
    if invalid_state {
        problems.push("recomputation-states-not-non-negative-integers".to_string());
        return;
    }
    let items = choices.get("items").and_then(Json::as_array);
    if let Some(items) = items {
        let total: i64 = HAND_CHOICE_STATES
            .iter()
            .map(|state| states.get(state).and_then(Json::as_i64).unwrap_or(0))
            .sum();
        if total != items.len() as i64 {
            problems.push("recomputation-states-do-not-sum-to-the-item-count".to_string());
        }
    }
    let (_entries, counted, _text_problems) = hand_authored_text_counts(choices);
    let text_count = counted.len() as i64;
    let mut manual_count = 0i64;
    if let Some(candidate) = choices.get("manual_switch_hand_choices") {
        if let Some(value) = candidate.as_i64() {
            if value >= 0 && matches!(candidate, Json::Int(_) | Json::UInt(_)) {
                manual_count = value;
            }
        }
    }
    let still = states
        .get("still_hand_supplied")
        .and_then(Json::as_i64)
        .unwrap_or(0);
    if choices.get("count") != Some(&Json::Int(still + text_count + manual_count)) {
        problems.push("recomputation-count-disagrees-with-hand-choices-count".to_string());
    }
    if recomputation.get("count") != choices.get("count") {
        problems.push("recomputation-count-disagrees-with-the-record-count".to_string());
    }
    if let Some(Json::Int(value)) = recomputation.get("hand_authored_texts") {
        if *value != text_count {
            problems
                .push("recomputation-hand-authored-texts-disagree-with-the-inventory".to_string());
        }
    }
}

pub fn validate_construction_record(
    ctx: &eu::EvidenceContext,
    record: &Json,
    record_path: &Path,
) -> Vec<String> {
    let mut problems = Vec::new();
    if !matches!(record, Json::Obj(_)) {
        return vec!["not-an-object".to_string()];
    }
    let schema_raw = record.get("schema").cloned().unwrap_or(Json::Null);
    if trimmed_value(record.get("schema")) != CONSTRUCTION_RECORD_SCHEMA {
        problems.push(format!("schema:{}", eu::py_repr_value(&schema_raw)));
    }
    let task = trimmed_value(record.get("task"));
    if task.is_empty() {
        problems.push("task-missing".to_string());
    }
    let method = trimmed_value(record.get("method"));
    if !CONSTRUCTION_METHODS.contains(&method.as_str()) {
        problems.push(format!("method:{}", gov_util::py_repr(&method)));
    }
    let independent = record.get("independently_constructed");
    if !matches!(independent, Some(Json::Bool(_))) {
        problems.push("independently_constructed-not-a-boolean".to_string());
    }
    let emitter = record.get("emitter_reproduces");
    if !matches!(emitter, Some(Json::Bool(_))) {
        problems.push("emitter_reproduces-not-a-boolean".to_string());
    }
    let empty_obj = Json::object(Vec::<(String, Json)>::new());
    let obj = match record.get("object").filter(|v| matches!(v, Json::Obj(_))) {
        Some(value) => value.clone(),
        None => {
            problems.push("object-missing".to_string());
            empty_obj.clone()
        }
    };
    if !eu::is_hex64(Some(&string_or_empty(&obj, "sha256"))) {
        problems.push("object-sha256-malformed".to_string());
    }
    let statement = match record
        .get("statement")
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        Some(value) => value.clone(),
        None => {
            problems.push("statement-missing".to_string());
            empty_obj.clone()
        }
    };
    for name in ["frozen_sha256", "expected_conclusion_sha256"] {
        if !eu::is_hex64(Some(&string_or_empty(&statement, name))) {
            problems.push(format!("statement-{name}-malformed"));
        }
    }
    let certificate = match record
        .get("certificate")
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        Some(value) => value.clone(),
        None => {
            problems.push("certificate-missing".to_string());
            empty_obj.clone()
        }
    };
    for name in ["answer_sha256", "conclusion_sha256"] {
        if !eu::is_hex64(Some(&string_or_empty(&certificate, name))) {
            problems.push(format!("certificate-{name}-malformed"));
        }
    }
    let expected_conclusion = string_or_empty(&statement, "expected_conclusion_sha256");
    let certificate_conclusion = string_or_empty(&certificate, "conclusion_sha256");
    if eu::is_hex64(Some(&expected_conclusion))
        && eu::is_hex64(Some(&certificate_conclusion))
        && expected_conclusion != certificate_conclusion
    {
        problems.push("certificate-conclusion-disagrees-with-expected-statement".to_string());
    }
    let sealed_opt = record.get("sealed_verdict");
    let sealed_present = sealed_opt.is_some() && !sealed_opt.map(Json::is_null).unwrap_or(true);
    if sealed_present {
        let sealed = match sealed_opt.filter(|v| matches!(v, Json::Obj(_))) {
            Some(value) => value.clone(),
            None => {
                problems.push("sealed-verdict-not-an-object".to_string());
                empty_obj.clone()
            }
        };
        for name in ["theorem", "status"] {
            if trimmed_value(sealed.get(name)).is_empty() {
                problems.push(format!("sealed-verdict-{name}-missing"));
            }
        }
        let mut sealed_digests = BTreeMap::new();
        for name in ["answer_sha256", "conclusion_sha256", "object_sha256"] {
            let value = string_or_empty(&sealed, name);
            if !eu::is_hex64(Some(&value)) {
                problems.push(format!("sealed-verdict-{name}-malformed"));
            }
            sealed_digests.insert(name, value);
        }
        if eu::is_hex64(Some(&certificate_conclusion))
            && eu::is_hex64(Some(
                sealed_digests
                    .get("conclusion_sha256")
                    .map(String::as_str)
                    .unwrap_or(""),
            ))
            && sealed_digests.get("conclusion_sha256").map(String::as_str)
                != Some(certificate_conclusion.as_str())
        {
            problems.push("sealed-verdict-conclusion-disagrees-with-certificate".to_string());
        }
        let object_sha = string_or_empty(&obj, "sha256");
        if eu::is_hex64(Some(&object_sha))
            && eu::is_hex64(Some(
                sealed_digests
                    .get("object_sha256")
                    .map(String::as_str)
                    .unwrap_or(""),
            ))
            && sealed_digests.get("object_sha256").map(String::as_str) != Some(object_sha.as_str())
        {
            problems.push("sealed-verdict-object-disagrees-with-record".to_string());
        }
    }
    let binding = match record
        .get("answer_binding")
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        Some(value) => value.clone(),
        None => {
            problems.push("answer-binding-missing".to_string());
            empty_obj.clone()
        }
    };
    let harness_answer = string_or_empty(&binding, "harness_answer_sha256");
    let sealed_answer = string_or_empty(&binding, "sealed_verdict_answer_sha256");
    if !eu::is_hex64(Some(&harness_answer)) {
        problems.push("answer-binding-harness-answer-malformed".to_string());
    }
    if !eu::is_hex64(Some(&sealed_answer)) {
        problems.push("answer-binding-sealed-answer-malformed".to_string());
    }
    let binds = trimmed_value(binding.get("binds"));
    if !matches!(
        binds.as_str(),
        "harness_answer_sha256" | "sealed_verdict_answer_sha256" | "certificate"
    ) {
        problems.push(format!(
            "answer-binding-binds:{}",
            gov_util::py_repr(&binds)
        ));
    } else if binds == "harness_answer_sha256" || binds == "sealed_verdict_answer_sha256" {
        if string_or_empty(&binding, &binds) != string_or_empty(&certificate, "answer_sha256") {
            problems.push("certificate-answer-does-not-match-the-bound-answer".to_string());
        }
    } else {
        let cert_answer = string_or_empty(&certificate, "answer_sha256");
        if cert_answer != harness_answer && cert_answer != sealed_answer {
            problems.push("certificate-answer-is-neither-recorded-answer".to_string());
        }
    }
    let differ = binding.get("differ");
    let expected_differ = harness_answer != sealed_answer;
    if !matches!(differ, Some(Json::Bool(_)))
        || differ.and_then(Json::as_bool) != Some(expected_differ)
    {
        problems.push("answer-binding-differ-flag-disagrees-with-the-digests".to_string());
    }
    let evidence: Vec<Json> = match record.get("evidence") {
        Some(Json::Arr(items)) if !items.is_empty() => items.clone(),
        _ => {
            problems.push("evidence-missing".to_string());
            Vec::new()
        }
    };
    let mut receipt_seen = false;
    let mut emitter_attempt_seen = false;
    for (index, item) in evidence.iter().enumerate() {
        if !matches!(item, Json::Obj(_)) {
            problems.push(format!("evidence[{index}]-not-an-object"));
            continue;
        }
        let kind = trimmed_value(item.get("kind"));
        let path = trimmed_value(item.get("path"));
        let claimed = item
            .get("sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if kind.is_empty() {
            problems.push(format!("evidence[{index}]-kind-missing"));
        }
        if kind == "receipt" {
            receipt_seen = true;
        }
        if kind == "emitter-attempt" {
            emitter_attempt_seen = true;
        }
        if path.is_empty() {
            problems.push(format!("evidence[{index}]-path-missing"));
            continue;
        }
        if !eu::is_hex64(Some(&claimed)) {
            problems.push(format!("evidence[{index}]-sha256-malformed:{path}"));
            continue;
        }
        let resolved = eu::resolve_construction_evidence(&ctx.root, record_path, &path);
        if !resolved.is_file() {
            problems.push(format!("evidence[{index}]-missing:{path}"));
            continue;
        }
        let actual = match eu::file_sha256(&resolved) {
            Ok(value) => value,
            Err(error) => {
                problems.push(format!("evidence[{index}]-missing:{path}:{error}"));
                continue;
            }
        };
        if actual != claimed {
            problems.push(format!(
                "evidence[{index}]-sha256-mismatch:{path}:claimed={claimed}:actual={actual}"
            ));
        }
    }
    if !receipt_seen {
        problems.push("evidence-receipt-missing".to_string());
    }
    if emitter == Some(&Json::Bool(false)) && !emitter_attempt_seen {
        problems.push("emitter-reproduces-false-without-emitter-attempt-evidence".to_string());
    }
    let choices = match record.get("hand_choices") {
        Some(value) if matches!(value, Json::Obj(_)) => value.clone(),
        _ => {
            problems.push("hand-choices-missing".to_string());
            Json::object(Vec::<(String, Json)>::new())
        }
    };
    if matches!(record.get("hand_choices"), Some(v) if matches!(v, Json::Obj(_))) {
        if trimmed_value(choices.get("summary")).is_empty() {
            problems.push("hand-choices-summary-missing".to_string());
        }
        for name in ["premises", "terminal_stitch_facts"] {
            match choices.get(name) {
                Some(Json::Arr(items)) if !items.is_empty() => {}
                _ => problems.push(format!("hand-choices-{name}-missing")),
            }
        }
        let who = choices.get("chosen_by");
        let who_ok = matches!(who, Some(Json::Obj(_)))
            && trimmed_value(who.and_then(|w| w.get("as_recorded"))).is_empty() == false;
        if !who_ok {
            problems.push("hand-choices-chosen-by-missing".to_string());
        }
        if trimmed_value(choices.get("chosen_at")).is_empty() {
            problems.push("hand-choices-chosen-at-missing".to_string());
        }
        let (_entries, counted, text_problems) = hand_authored_text_counts(&choices);
        problems.extend(text_problems);
        let text_count = counted.len() as i64;
        let count_is_zero = matches!(choices.get("count"), Some(Json::Int(0)))
            || matches!(choices.get("count"), Some(Json::Bool(false)));
        if text_count > 0 && count_is_zero {
            let name = counted
                .first()
                .and_then(|entry| entry.get("name"))
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into());
            problems.push(format!("hand-authored-text-uncounted:{name}"));
        }
        validate_hand_choice_items(&choices, &mut problems, text_count);
        validate_attempt_accounting(record, &choices, &mut problems);
    }
    let claims = match record.get("claims") {
        Some(value) if matches!(value, Json::Obj(_)) => value.clone(),
        _ => {
            problems.push("claims-missing".to_string());
            Json::object(Vec::<(String, Json)>::new())
        }
    };
    if matches!(record.get("claims"), Some(v) if matches!(v, Json::Obj(_))) {
        if !matches!(claims.get("independently_constructed"), Some(Json::Bool(_))) {
            problems.push("claims-independently-constructed-not-a-boolean".to_string());
        }
        match claims.get("emitter_reproduced") {
            Some(Json::Bool(value)) => {
                if let Some(Json::Bool(emitter_bool)) = emitter {
                    if value != emitter_bool {
                        problems.push(
                            "claims-emitter-reproduced-disagrees-with-emitter_reproduces"
                                .to_string(),
                        );
                    }
                }
            }
            _ => problems.push("claims-emitter-reproduced-not-a-boolean".to_string()),
        }
        if trimmed_value(claims.get("statement")).is_empty() {
            problems.push("claims-statement-missing".to_string());
        }
    }
    if emitter == Some(&Json::Bool(true)) {
        match record.get("sealed_verdict") {
            Some(value) if matches!(value, Json::Obj(_)) => {
                let sealed_answer = value
                    .get("answer_sha256")
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase();
                let certificate_answer = string_or_empty(&certificate, "answer_sha256");
                if eu::is_hex64(Some(&sealed_answer))
                    && eu::is_hex64(Some(&certificate_answer))
                    && sealed_answer != certificate_answer
                {
                    problems.push(
                        "emitter-reproduces-true-sealed-answer-disagrees-with-certificate"
                            .to_string(),
                    );
                }
            }
            _ => problems.push("emitter-reproduces-true-without-sealed-verdict".to_string()),
        }
    }
    if let Some(recomputation) = record.get("recomputation") {
        if !recomputation.is_null() {
            validate_recomputation(recomputation, &choices, &mut problems);
        }
    }
    if let Some(agent) = record.get("agent_involvement") {
        if !agent.is_null() {
            if !matches!(agent, Json::Obj(_)) {
                problems.push("agent-involvement-not-an-object".to_string());
            } else {
                for name in ["human_direction", "subagent_or_agent_assistance"] {
                    if agent.get(name).is_none() {
                        problems.push(format!("agent-involvement-{name}-missing"));
                    } else {
                        let valid = matches!(agent.get(name), Some(Json::Str(text)) if !text.trim().is_empty());
                        if !valid {
                            problems.push(format!("agent-involvement-{name}-malformed"));
                        }
                    }
                }
                for name in ["recorded_historically", "not_recorded_historically"] {
                    match agent.get(name) {
                        Some(Json::Arr(items)) if !items.is_empty() => {
                            for (index, item) in items.iter().enumerate() {
                                let valid =
                                    matches!(item, Json::Str(text) if !text.trim().is_empty());
                                if !valid {
                                    problems.push(format!(
                                        "agent-involvement-{name}[{index}]-malformed"
                                    ));
                                }
                            }
                        }
                        _ => problems.push(format!("agent-involvement-{name}-missing-or-empty")),
                    }
                }
                for name in ["session", "model"] {
                    if agent.get(name).is_some() {
                        let valid = matches!(agent.get(name), Some(Json::Str(text)) if !text.trim().is_empty());
                        if !valid {
                            problems.push(format!("agent-involvement-{name}-malformed"));
                        }
                    }
                }
            }
        }
    }
    bundle::validate_evidence_bundle(ctx, record, record_path, &mut problems);
    if independent == Some(&Json::Bool(true)) && method != "independent-synthesis" {
        problems.push("independence-claimed-with-non-independent-method".to_string());
    }
    problems
}

pub fn load_construction_records(
    ctx: &eu::EvidenceContext,
    directory: &str,
) -> (BTreeMap<String, ConstructionEntry>, Vec<(String, String)>) {
    let mut by_task = BTreeMap::new();
    let mut problems = Vec::new();
    if directory.is_empty() {
        return (by_task, problems);
    }
    let dir_path = Path::new(directory);
    if !dir_path.is_dir() {
        problems.push((
            directory.to_string(),
            "construction-records-directory-missing".to_string(),
        ));
        return (by_task, problems);
    }
    let mut names: Vec<String> = match fs::read_dir(dir_path) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| entry.file_name().to_str().map(|s| s.to_string()))
            .collect(),
        Err(error) => {
            problems.push((directory.to_string(), format!("unreadable:{error}")));
            return (by_task, problems);
        }
    };
    names.sort();
    for name in names {
        if !name.ends_with(".json") || name == "schema.json" {
            continue;
        }
        let path = dir_path.join(&name);
        let data = match fs::read(&path) {
            Ok(data) => data,
            Err(error) => {
                problems.push((name, format!("unreadable:{error}")));
                continue;
            }
        };
        let record = match json::parse_exact(&data) {
            Ok(value) => value,
            Err(error) => {
                problems.push((name, format!("invalid-json:{error}")));
                continue;
            }
        };
        let issues = validate_construction_record(ctx, &record, &path);
        if !issues.is_empty() {
            problems.push((name, issues.join(";")));
            continue;
        }
        let task = record
            .get("task")
            .map(eu::py_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if by_task.contains_key(&task) {
            problems.push((name, format!("duplicate-construction-record:{task}")));
            continue;
        }
        let sha = crate::tools::sha256::hex(&data);
        by_task.insert(
            task,
            ConstructionEntry {
                record,
                path: eu::repo_relative(&ctx.root, &path),
                sha256: sha,
            },
        );
    }
    (by_task, problems)
}

pub fn construction_record_binding_problem(
    entry: &ConstructionEntry,
    artifact_bindings: &BTreeMap<String, BTreeMap<String, String>>,
    expected: &BTreeMap<String, BTreeMap<String, String>>,
) -> String {
    let record = &entry.record;
    let task = record
        .get("task")
        .map(eu::py_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let Some(artifact_row) = artifact_bindings.get(&task) else {
        return "no-artifact-binding-row".to_string();
    };
    if artifact_row.is_empty() {
        return "no-artifact-binding-row".to_string();
    }
    let recorded_object = artifact_row
        .get("object_sha256")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let record_object = record
        .get("object")
        .and_then(|o| o.get("sha256"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if recorded_object != record_object {
        return "object-sha256-disagrees-with-artifact-bindings".to_string();
    }
    let Some(expected_row) = expected.get(&task) else {
        return "no-expected-statement-row".to_string();
    };
    if expected_row.is_empty() {
        return "no-expected-statement-row".to_string();
    }
    let recorded_conclusion = expected_row
        .get("expected_statement_sha256")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    let record_conclusion = record
        .get("statement")
        .and_then(|s| s.get("expected_conclusion_sha256"))
        .and_then(Json::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if recorded_conclusion != record_conclusion {
        return "conclusion-disagrees-with-expected-statements".to_string();
    }
    String::new()
}

pub fn construction_evidence_paths(entry: &ConstructionEntry, kind: &str) -> Vec<String> {
    let items = entry
        .record
        .get("evidence")
        .filter(|v| matches!(v, Json::Arr(_)));
    let mut out = Vec::new();
    if let Some(Json::Arr(items)) = items {
        for item in items {
            if matches!(item, Json::Obj(_)) && item.get_str("kind") == Some(kind) {
                out.push(
                    item.get("path")
                        .map(eu::py_str)
                        .unwrap_or_else(|| "None".into()),
                );
            }
        }
    }
    out
}

pub fn check_construction_record(
    ctx: &eu::EvidenceContext,
    path: &str,
    protocol_path: &Path,
) -> i32 {
    let path_obj = Path::new(path);
    let data = match fs::read(path_obj) {
        Ok(data) => data,
        Err(error) => {
            println!("construction_record {path}");
            println!("refused 1");
            println!("  refuse unreadable: {error}");
            return 2;
        }
    };
    let record = match json::parse_exact(&data) {
        Ok(value) => value,
        Err(error) => {
            println!("construction_record {path}");
            println!("refused 1");
            println!("  refuse invalid-json: {error}");
            return 2;
        }
    };
    let issues = validate_construction_record(ctx, &record, path_obj);
    let task = if matches!(record, Json::Obj(_)) {
        record
            .get("task")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string()
    } else {
        String::new()
    };
    let task_display = if task.is_empty() {
        "?".to_string()
    } else {
        task.clone()
    };
    println!("construction_record {task_display}");
    println!("  path {}", eu::repo_relative(&ctx.root, path_obj));
    println!("  sha256 {}", crate::tools::sha256::hex(&data));
    if !issues.is_empty() {
        println!("refused 1");
        for issue in issues {
            println!("  refuse {issue}");
        }
        return 1;
    }
    let entry = ConstructionEntry {
        record: record.clone(),
        path: eu::repo_relative(&ctx.root, path_obj),
        sha256: crate::tools::sha256::hex(&data),
    };
    let protocol = if protocol_path.exists() {
        eu::read_json(protocol_path).unwrap_or(Json::object(Vec::<(String, Json)>::new()))
    } else {
        Json::object(Vec::<(String, Json)>::new())
    };
    let empty_coverage = Json::object(Vec::<(String, Json)>::new());
    let (independent, independent_reason) = withholding::independence_dimension(
        ctx,
        &task,
        &empty_coverage,
        &protocol,
        protocol_path,
        Some(&entry),
    );
    let audit_path = ctx
        .root
        .join("research/receipts/xcii329-accepted-identity-audit.json");
    let audit_doc = if audit_path.exists() {
        eu::read_json(&audit_path).unwrap_or(Json::object([("tasks", Json::Arr(Vec::new()))]))
    } else {
        Json::object([("tasks", Json::Arr(Vec::new()))])
    };
    let audit_row = eu::json_array(audit_doc.get("tasks"))
        .into_iter()
        .find(|item| {
            matches!(item, Json::Obj(_))
                && item.get("task").map(eu::py_str).as_deref() == Some(task.as_str())
        });
    let (reproducible, reproducible_reason) =
        crate::tools::evidence_metrics::current_emission_dimension(
            ctx,
            &task,
            audit_row.as_ref(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            Some(&entry),
            None,
        );
    let binding = record.get("answer_binding").cloned().unwrap_or(Json::Null);
    println!("  method {}", string_or_empty(&record, "method"));
    println!(
        "  object_sha256 {}",
        record
            .get("object")
            .map(|o| string_or_empty(o, "sha256"))
            .unwrap_or_default()
    );
    println!(
        "  statement_frozen_sha256 {}",
        record
            .get("statement")
            .map(|s| string_or_empty(s, "frozen_sha256"))
            .unwrap_or_default()
    );
    println!(
        "  expected_conclusion_sha256 {}",
        record
            .get("statement")
            .map(|s| string_or_empty(s, "expected_conclusion_sha256"))
            .unwrap_or_default()
    );
    println!(
        "  answer_sha256 {}",
        record
            .get("certificate")
            .map(|c| string_or_empty(c, "answer_sha256"))
            .unwrap_or_default()
    );
    println!(
        "  conclusion_sha256 {}",
        record
            .get("certificate")
            .map(|c| string_or_empty(c, "conclusion_sha256"))
            .unwrap_or_default()
    );
    println!(
        "  answer_binding differs={} binds={}",
        if bool_field(&binding, "differ") == Some(true) {
            "true"
        } else {
            "false"
        },
        binding
            .get("binds")
            .map(eu::py_str)
            .unwrap_or_else(|| "None".into())
    );
    println!(
        "  emitter_reproduces {}",
        if bool_field(&record, "emitter_reproduces") == Some(true) {
            "yes"
        } else {
            "no"
        }
    );
    if let Some(bundle) = record
        .get("evidence_bundle")
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        let files_len = bundle
            .get("files")
            .and_then(Json::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        println!(
            "  evidence_bundle {}/{} sha256={} files={files_len}",
            bundle
                .get("root")
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into()),
            bundle
                .get("manifest")
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into()),
            bundle
                .get("manifest_sha256")
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into())
        );
    }
    println!("  independently_constructed {independent} {independent_reason}");
    println!("  currently_reproducible {reproducible} {reproducible_reason}");
    let choices = record.get("hand_choices").cloned().unwrap_or(Json::Null);
    if let Some(items) = choices.get("items").and_then(Json::as_array) {
        let count_state = |state: &str| {
            items
                .iter()
                .filter(|item| item.get("state").and_then(Json::as_str) == Some(state))
                .count()
        };
        let derived = count_state("derived");
        let no_longer = count_state("no_longer_needed");
        let still = count_state("still_hand_supplied");
        let (entries, counted_texts, _text_problems) = hand_authored_text_counts(&choices);
        println!(
            "  hand_choices_count {}",
            choices
                .get("count")
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into())
        );
        println!(
            "  hand_choices_items {} derived={derived} no_longer_needed={no_longer} still_hand_supplied={still}",
            items.len()
        );
        println!(
            "  hand_authored_texts {} routine_specific={}",
            entries.len(),
            counted_texts.len()
        );
        for entry in &entries {
            println!(
                "    hand_authored_text {} kind={} source={} lines={} keyed_on={} routine_specific={}",
                entry.get("name").map(eu::py_str).unwrap_or_else(|| "None".into()),
                entry.get("kind").map(eu::py_str).unwrap_or_else(|| "None".into()),
                entry.get("source").map(eu::py_str).unwrap_or_else(|| "None".into()),
                entry.get("lines").map(eu::py_str).unwrap_or_else(|| "None".into()),
                entry.get("keyed_on").map(eu::py_str).unwrap_or_else(|| "None".into()),
                entry
                    .get("routine_specific")
                    .map(eu::py_str)
                    .unwrap_or_else(|| "None".into())
                    .to_lowercase()
            );
        }
    }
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
    println!("  hand_premises {premises_len}");
    println!("  hand_terminal_stitch_facts {terminal_len}");
    if let Some(manual) = choices.get("manual_switch_hand_choices") {
        if eu::py_truthy(Some(manual)) {
            println!("  hand_manual_switch_choices {}", eu::py_str(manual));
        }
    }
    if let Some(accounting) = record
        .get("attempt_accounting")
        .filter(|v| matches!(v, Json::Obj(_)))
    {
        println!(
            "  attempt_accounting attempts={} manual_switch_hand_choice_count={} hand_choice_accounted={}",
            accounting.get("attempts").and_then(Json::as_array).map(|a| a.len()).unwrap_or(0),
            accounting
                .get("manual_switch_hand_choice_count")
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into()),
            accounting
                .get("hand_choice_accounted")
                .map(eu::py_str)
                .unwrap_or_else(|| "None".into())
                .to_lowercase()
        );
    }
    println!("admitted 1");
    0
}
