//! T11.129.6 — semantic ambiguity resolution.
//!
//! Given underspecified requirements and declared/preset candidate formal
//! interpretations, finds concrete discriminating inputs and asks the smallest
//! necessary question instead of silently selecting semantics. The worked
//! example is integer division: `-7 / 3` gives `-2` under truncation and `-3`
//! under floor.

use std::collections::{BTreeMap, BTreeSet};

use super::*;

#[derive(Clone, Debug)]
enum Semantics {
    Div { rounding: String },
    Mod { rounding: String },
    Table { entries: BTreeMap<Vec<i64>, i64> },
}

impl Semantics {
    fn eval(&self, inputs: &[i64]) -> Option<i64> {
        match self {
            Semantics::Div { rounding } => {
                if inputs.len() < 2 {
                    return None;
                }
                let (a, b) = (inputs[0], inputs[1]);
                if b == 0 {
                    return None;
                }
                match rounding.as_str() {
                    "truncation" => Some(a / b),
                    "floor" => Some(floor_div(a, b)),
                    "euclidean" => Some(a.div_euclid(b)),
                    _ => None,
                }
            }
            Semantics::Mod { rounding } => {
                if inputs.len() < 2 {
                    return None;
                }
                let (a, b) = (inputs[0], inputs[1]);
                if b == 0 {
                    return None;
                }
                match rounding.as_str() {
                    "truncation" => Some(a % b),
                    "floor" => Some(a - floor_div(a, b) * b),
                    "euclidean" => Some(a.rem_euclid(b)),
                    _ => None,
                }
            }
            Semantics::Table { entries } => entries.get(inputs).copied(),
        }
    }
}

fn floor_div(a: i64, b: i64) -> i64 {
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

#[derive(Clone, Debug)]
struct Interpretation {
    id: String,
    label: String,
    semantics: Semantics,
    semantics_json: Json,
}

fn parse_candidate(item: &Json) -> CResult<Interpretation> {
    obj(item, "ambiguity candidate")?;
    let id = str_field(item, "id")?.to_string();
    let label = opt_str(item, "label")?.unwrap_or(&id).to_string();
    let semantics_json = object_field(item, "semantics")?.clone();
    let semantics_json = Json::Obj(semantics_json);
    let operation = str_field(&semantics_json, "operation")?;
    let semantics = match operation {
        "div" | "mod" => {
            let rounding = str_field(&semantics_json, "rounding")?.to_string();
            if !matches!(rounding.as_str(), "truncation" | "floor" | "euclidean") {
                return err(
                    "invalid-request",
                    format!("unsupported rounding {rounding:?} for operation {operation:?}"),
                );
            }
            if operation == "div" {
                Semantics::Div { rounding }
            } else {
                Semantics::Mod { rounding }
            }
        }
        "table" => {
            let entries_items = array_field(&semantics_json, "entries")?;
            let mut entries = BTreeMap::new();
            for (index, entry) in entries_items.iter().enumerate() {
                obj(entry, "table entry")?;
                let inputs_value = array_field(entry, "inputs")?;
                let mut inputs = Vec::new();
                for value in inputs_value {
                    let number = value.as_i64().ok_or_else(|| {
                        ConsumerError::new(
                            "invalid-request",
                            format!("table entry {index} input must be an integer"),
                        )
                    })?;
                    inputs.push(number);
                }
                let output = entry.get("output").and_then(Json::as_i64).ok_or_else(|| {
                    ConsumerError::new(
                        "invalid-request",
                        format!("table entry {index} output must be an integer"),
                    )
                })?;
                entries.insert(inputs, output);
            }
            Semantics::Table { entries }
        }
        other => {
            return err(
                "invalid-request",
                format!("unknown candidate operation {other:?}"),
            )
        }
    };
    Ok(Interpretation {
        id,
        label,
        semantics,
        semantics_json,
    })
}

fn parse_inputs(request: &Json) -> CResult<Vec<Vec<i64>>> {
    if let Some(items) = opt_array_field(request, "inputs")? {
        if !items.is_empty() {
            let mut inputs = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let values = item.as_array().ok_or_else(|| {
                    ConsumerError::new(
                        "invalid-request",
                        format!("inputs[{index}] must be an array of integers"),
                    )
                })?;
                let mut parsed = Vec::new();
                for value in values {
                    let number = value.as_i64().ok_or_else(|| {
                        ConsumerError::new(
                            "invalid-request",
                            format!("inputs[{index}] must contain integers"),
                        )
                    })?;
                    parsed.push(number);
                }
                inputs.push(parsed);
            }
            return Ok(inputs);
        }
    }
    let (a_min, a_max, b_min, b_max) = match request.get("domain") {
        Some(value) if !value.is_null() => {
            let signed = |key: &str, default: i64| -> CResult<i64> {
                match value.get(key) {
                    None | Some(Json::Null) => Ok(default),
                    Some(field) => field.as_i64().ok_or_else(|| {
                        ConsumerError::new(
                            "invalid-request",
                            format!("domain.{key} must be an integer"),
                        )
                    }),
                }
            };
            (
                signed("a_min", -10)?,
                signed("a_max", 10)?,
                signed("b_min", -10)?,
                signed("b_max", 10)?,
            )
        }
        _ => (-10, 10, -10, 10),
    };
    if a_min > a_max || b_min > b_max {
        return err("invalid-request", "domain bounds must be ordered");
    }
    let a_span = (a_max - a_min + 1) as i128;
    let b_span = (b_max - b_min + 1) as i128;
    if a_span * b_span > 100_000 {
        return err(
            "invalid-domain",
            "declared domain is too large to enumerate deterministically (limit 100000 pairs)",
        );
    }
    let mut inputs = Vec::new();
    for a in a_min..=a_max {
        for b in b_min..=b_max {
            if b == 0 {
                continue;
            }
            inputs.push(vec![a, b]);
        }
    }
    Ok(inputs)
}

fn input_label(inputs: &[i64]) -> String {
    let parts: Vec<String> = inputs.iter().map(|value| value.to_string()).collect();
    format!("({})", parts.join(", "))
}

/// Resolve semantic ambiguity by finding discriminator inputs and asking the
/// smallest necessary question.
pub fn resolve(request: &Json) -> CResult<Json> {
    obj(request, "ambiguity request")?;
    let requirement = opt_str(request, "requirement")?.unwrap_or("").to_string();
    let mut candidates: Vec<Interpretation> = Vec::new();
    if let Some(items) = opt_array_field(request, "candidates")? {
        for item in items {
            candidates.push(parse_candidate(item)?);
        }
    }
    if candidates.is_empty() {
        let preset = opt_str(request, "preset")?.unwrap_or("integer_division");
        if preset != "integer_division" && preset != "division" {
            return err(
                "invalid-request",
                format!("unknown ambiguity preset {preset:?} and no candidates supplied"),
            );
        }
        candidates.push(Interpretation {
            id: "truncation".to_string(),
            label: "truncation toward zero".to_string(),
            semantics: Semantics::Div {
                rounding: "truncation".to_string(),
            },
            semantics_json: jobj([("operation", jstr("div")), ("rounding", jstr("truncation"))]),
        });
        candidates.push(Interpretation {
            id: "floor".to_string(),
            label: "floor".to_string(),
            semantics: Semantics::Div {
                rounding: "floor".to_string(),
            },
            semantics_json: jobj([("operation", jstr("div")), ("rounding", jstr("floor"))]),
        });
    }
    let mut seen = BTreeSet::new();
    for candidate in &candidates {
        if !seen.insert(candidate.id.clone()) {
            return err(
                "invalid-request",
                format!("duplicate ambiguity candidate id {:?}", candidate.id),
            );
        }
    }

    let candidate_json: Vec<Json> = candidates
        .iter()
        .map(|candidate| {
            jobj([
                ("id", jstr(candidate.id.clone())),
                ("label", jstr(candidate.label.clone())),
                ("semantics", candidate.semantics_json.clone()),
                (
                    "semantics_sha256",
                    jstr(json_sha256(&candidate.semantics_json)),
                ),
            ])
        })
        .collect();

    if candidates.len() == 1 {
        return Ok(jobj([
            ("schema", jstr(AMBIGUITY_SCHEMA)),
            ("operation", jstr("discover")),
            ("task", jstr("ambiguity")),
            ("ok", jbool(true)),
            ("requirement", jstr(requirement)),
            ("candidates", jarr(candidate_json)),
            ("resolved", jbool(true)),
            ("ambiguity_present", jbool(false)),
            (
                "selected_semantics",
                jstr(candidates[0].id.clone()),
            ),
            ("discriminating_inputs", jarr(std::iter::empty::<Json>())),
            ("questions_needed", juint(0)),
            ("minimal_question_set", jarr(std::iter::empty::<Json>())),
            ("smallest_question", Json::Null),
            ("all_pairs_discriminated", jbool(true)),
            ("remaining_ambiguous_pairs", jarr(std::iter::empty::<Json>())),
            (
                "limitations",
                jarr([jstr("Only one declared interpretation was supplied, so no ambiguity question is needed.")]),
            ),
        ]));
    }

    let inputs = parse_inputs(request)?;
    let mut pair_list: Vec<(usize, usize)> = Vec::new();
    for i in 0..candidates.len() {
        for j in (i + 1)..candidates.len() {
            pair_list.push((i, j));
        }
    }
    let mut records: Vec<(Vec<i64>, Vec<Option<i64>>, Vec<(usize, usize)>)> = Vec::new();
    for input in &inputs {
        let outputs: Vec<Option<i64>> = candidates
            .iter()
            .map(|candidate| candidate.semantics.eval(input))
            .collect();
        if outputs.iter().any(Option::is_none) {
            continue;
        }
        let mut separated = Vec::new();
        for &(i, j) in &pair_list {
            if outputs[i] != outputs[j] {
                separated.push((i, j));
            }
        }
        if !separated.is_empty() {
            records.push((input.clone(), outputs, separated));
        }
    }

    let mut remaining: BTreeSet<(usize, usize)> = pair_list.iter().copied().collect();
    let mut selected_indices: Vec<usize> = Vec::new();
    while !remaining.is_empty() {
        let mut best: Option<(usize, usize)> = None;
        for (index, (_, _, separated)) in records.iter().enumerate() {
            if selected_indices.contains(&index) {
                continue;
            }
            let cover = separated
                .iter()
                .filter(|pair| remaining.contains(pair))
                .count();
            if cover == 0 {
                continue;
            }
            if best
                .map(|(best_cover, _)| cover > best_cover)
                .unwrap_or(true)
            {
                best = Some((cover, index));
            }
        }
        let Some((_, index)) = best else { break };
        selected_indices.push(index);
        for pair in &records[index].2 {
            remaining.remove(pair);
        }
    }
    selected_indices.sort_unstable();

    let make_input_json = |index: usize| -> Json {
        let (input, outputs, separated) = &records[index];
        let mut output_map = BTreeMap::new();
        for (candidate, output) in candidates.iter().zip(outputs.iter()) {
            output_map.insert(
                candidate.id.clone(),
                match output {
                    Some(value) => jint(*value),
                    None => Json::Null,
                },
            );
        }
        let pairs_json: Vec<Json> = separated
            .iter()
            .map(|(i, j)| {
                jarr([
                    jstr(candidates[*i].id.clone()),
                    jstr(candidates[*j].id.clone()),
                ])
            })
            .collect();
        jobj([
            ("inputs", jarr(input.iter().map(|value| jint(*value)))),
            ("inputs_label", jstr(input_label(input))),
            ("outputs", Json::Obj(output_map)),
            ("separates", jarr(pairs_json)),
        ])
    };

    let discriminating_inputs: Vec<Json> = records
        .iter()
        .enumerate()
        .map(|(index, _)| make_input_json(index))
        .collect();
    let minimal_question_set: Vec<Json> = selected_indices
        .iter()
        .map(|index| {
            let record = make_input_json(*index);
            let (input, outputs, _) = &records[*index];
            let mut options = Vec::new();
            for (candidate, output) in candidates.iter().zip(outputs.iter()) {
                options.push(jobj([
                    ("candidate", jstr(candidate.id.clone())),
                    ("label", jstr(candidate.label.clone())),
                    ("output", match output {
                        Some(value) => jint(*value),
                        None => Json::Null,
                    }),
                ]));
            }
            let option_texts: Vec<String> = candidates
                .iter()
                .zip(outputs.iter())
                .map(|(candidate, output)| {
                    format!(
                        "{} = {}",
                        candidate.label,
                        output.map(|v| v.to_string()).unwrap_or_else(|| "undefined".to_string())
                    )
                })
                .collect();
            let question = format!(
                "The requirement is underspecified. For input {}, which interpretation is intended: {}?",
                input_label(input),
                option_texts.join(" or ")
            );
            jobj([
                ("question", jstr(question)),
                ("inputs", record.get("inputs").cloned().unwrap_or(Json::Null)),
                ("options", jarr(options)),
            ])
        })
        .collect();

    let smallest_question = if let Some(index) = selected_indices.first().copied() {
        let (input, outputs, _) = &records[index];
        let option_texts: Vec<String> = candidates
            .iter()
            .zip(outputs.iter())
            .map(|(candidate, output)| {
                format!(
                    "{} = {}",
                    candidate.label,
                    output
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "undefined".to_string())
                )
            })
            .collect();
        let mut options = Vec::new();
        for (candidate, output) in candidates.iter().zip(outputs.iter()) {
            options.push(jobj([
                ("candidate", jstr(candidate.id.clone())),
                ("label", jstr(candidate.label.clone())),
                (
                    "output",
                    match output {
                        Some(value) => jint(*value),
                        None => Json::Null,
                    },
                ),
            ]));
        }
        let question = format!(
            "The requirement is underspecified. For input {}, which interpretation is intended: {}?",
            input_label(input),
            option_texts.join(" or ")
        );
        jobj([
            ("question", jstr(question)),
            ("inputs", jarr(input.iter().map(|value| jint(*value)))),
            ("options", jarr(options)),
        ])
    } else {
        Json::Null
    };

    let remaining_pairs_json: Vec<Json> = remaining
        .iter()
        .map(|(i, j)| {
            jarr([
                jstr(candidates[*i].id.clone()),
                jstr(candidates[*j].id.clone()),
            ])
        })
        .collect();
    let all_pairs_discriminated = remaining.is_empty();
    let mut limitations = vec![
        "Candidate interpretations come from declared candidates or a built-in preset; no natural-language interpretation is invented.".to_string(),
        "The declared input domain is finite; no discriminating input in it does not establish global observational equivalence outside it.".to_string(),
    ];
    if !all_pairs_discriminated {
        limitations.push(
            "No concrete discriminating input was found for every candidate pair in the declared domain; semantics are not silently selected."
                .to_string(),
        );
    }

    Ok(jobj([
        ("schema", jstr(AMBIGUITY_SCHEMA)),
        ("operation", jstr("discover")),
        ("task", jstr("ambiguity")),
        ("ok", jbool(true)),
        ("requirement", jstr(requirement)),
        ("candidates", jarr(candidate_json)),
        ("resolved", jbool(false)),
        ("ambiguity_present", jbool(true)),
        ("selected_semantics", Json::Null),
        ("discriminating_inputs", jarr(discriminating_inputs)),
        ("questions_needed", juint(selected_indices.len() as u64)),
        ("minimal_question_set", jarr(minimal_question_set)),
        ("smallest_question", smallest_question),
        ("all_pairs_discriminated", jbool(all_pairs_discriminated)),
        ("remaining_ambiguous_pairs", jarr(remaining_pairs_json)),
        (
            "selection_policy",
            jstr("Do not silently select semantics when candidates disagree; ask the smallest necessary question."),
        ),
        (
            "limitations",
            jarr(limitations.into_iter().map(Json::Str)),
        ),
    ]))
}
