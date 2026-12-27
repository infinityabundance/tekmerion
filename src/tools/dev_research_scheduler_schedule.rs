//! Native Rust port of `dev/research_scheduler/schedule.py` (T11.131.7e).
//!
//! Deterministic research scheduler over unsupported coverage tasks. Advisory
//! only; changes no coverage, admits no proof, infers zero impossibilities.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion-research-schedule/v1";
pub const PRIOR_SCHEMA: &str = "tekmerion-research-scheduler-priors/v1";
pub const CAPABILITY_SCHEMA: &str = "tekmerion-research-capabilities/v1";
pub const CAPABILITY_LABEL: &str = "declared_capability_map";
pub const HYPERGRAPH_SCHEMA: &str = "tekmerion-research-capability-hypergraph/v1";
pub const HYPERGRAPH_LABEL: &str = "declared_prerequisite_hypergraph";
pub const UNSUPPORTED: &str = "unsupported";
pub const FORMULA: &str = "S = P * G * R * V / (C + eps)";
pub const UNASSIGNED_FAMILY: &str = "(unassigned)";
pub const PRIOR_LABEL: &str = "uncalibrated_prior";

pub const COVERAGE_COLUMNS: &[&str] = &[
    "task",
    "arch",
    "op",
    "family",
    "status",
    "solver",
    "provenance",
    "construction",
];
pub const REQUIRED_COVERAGE_COLUMNS: &[&str] = &["task", "arch", "op", "family", "status"];

pub const DEFAULT_COVERAGE: &str = "research/axis-a/coverage.csv";
pub const DEFAULT_SUMMARY: &str = "research/axis-a/coverage-summary.json";
pub const DEFAULT_BY_OP: &str = "research/axis-a/coverage-by-op.csv";
pub const DEFAULT_BY_FAMILY: &str = "research/axis-a/coverage-by-family.csv";
pub const DEFAULT_FAILURES: &str = "research/failures";
pub const DEFAULT_PRIORS: &str = "dev/research_scheduler/priors.json";
pub const DEFAULT_CAPABILITIES: &str = "dev/research_scheduler/capabilities.json";
pub const DEFAULT_OUT: &str = "research/assessments/xcii472-schedule.json";
pub const DEFAULT_MARKDOWN: &str = "research/assessments/xcii472-research-scheduler.md";
pub const DEFAULT_HYPERGRAPH_OUT: &str = "research/assessments/xcii472-capability-hypergraph.json";
pub const DEFAULT_HYPERGRAPH_MARKDOWN: &str =
    "research/assessments/xcii472-capability-hypergraph.md";

pub const REFUSAL_SCHEMA: &str = "tekmerion-refusal-capabilities/v1";
pub const REFUSAL_LABEL: &str = "declared_refusal_capability_map";
pub const REFUSAL_GRAPH_SCHEMA: &str = "tekmerion-sealed-refusal-capability-graph/v1";
pub const REFUSAL_GRAPH_LABEL: &str = "declared_refusal_capability_graph";
pub const UNMAPPED_CAPABILITY: &str = "unmapped";
pub const REFUSAL_STAGES: &[&str] = &["emit", "close", "structure", "parse", "registry", "unknown"];
pub const DEFAULT_REFUSAL_CAPABILITIES: &str = "dev/research_scheduler/refusal_capabilities.json";
pub const DEFAULT_SEALED_REFUSALS: &str = "research/axis-a/sealed-refusals.json";
pub const DEFAULT_REFUSAL_GRAPH_OUT: &str =
    "research/assessments/xcii472-sealed-refusal-graph.json";
pub const DEFAULT_REFUSAL_GRAPH_MARKDOWN: &str =
    "research/assessments/xcii472-sealed-refusal-graph.md";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal(pub String);

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn refusal<T>(message: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal(message.into()))
}

fn py_repr(text: &str) -> String {
    crate::tools::gov_util::py_repr(text)
}

fn s(text: &str) -> J {
    J::Str(text.to_string())
}

fn ji(value: i64) -> J {
    J::Int(value)
}

fn jf(value: f64) -> J {
    J::Float(value)
}

fn jarr(items: Vec<J>) -> J {
    J::Arr(items)
}

fn jo(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn get<'a>(obj: &'a J, key: &str) -> &'a J {
    obj.get(key).unwrap_or(&J::Null)
}

fn get_str(obj: &J, key: &str) -> String {
    get(obj, key).as_str().unwrap_or("").to_string()
}

fn get_i64(obj: &J, key: &str) -> i64 {
    get(obj, key).as_i64().unwrap_or(0)
}

fn get_f64(obj: &J, key: &str) -> f64 {
    get(obj, key).as_f64().unwrap_or(0.0)
}

fn get_bool(obj: &J, key: &str) -> bool {
    get(obj, key).as_bool().unwrap_or(false)
}

fn get_arr<'a>(obj: &'a J, key: &str) -> &'a [J] {
    get(obj, key).as_arr().unwrap_or(&[])
}

fn get_obj_keys(obj: &J, key: &str) -> Vec<String> {
    match get(obj, key) {
        J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    }
}

fn is_number(value: &J) -> bool {
    matches!(value, J::Int(_) | J::UInt(_) | J::Float(_))
}

fn is_string_list(value: &J) -> bool {
    matches!(value, J::Arr(items) if items.iter().all(|v| matches!(v, J::Str(_))))
}

fn round12(value: f64) -> f64 {
    format!("{value:.12}").parse::<f64>().unwrap_or(value)
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, Refusal> {
    let data = fs::read(path)
        .map_err(|error| Refusal(format!("cannot read {}: {error}", path.display())))?;
    Ok(sha256_bytes(&data))
}

fn require_file(path: &Path) -> Result<(), Refusal> {
    if !path.is_file() {
        return refusal(format!("missing input file: {}", path.display()));
    }
    Ok(())
}

pub fn read_json(path: &Path) -> Result<J, Refusal> {
    require_file(path)?;
    let text = fs::read_to_string(path)
        .map_err(|error| Refusal(format!("cannot read {}: {error}", path.display())))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| Refusal(format!("invalid JSON in {}: {error:?}", path.display())))
}

fn parse_csv_records(path: &Path) -> Result<Vec<Vec<String>>, Refusal> {
    let text = fs::read_to_string(path)
        .map_err(|error| Refusal(format!("cannot read {}: {error}", path.display())))?;
    csv::parse(&text).map_err(|error| Refusal(format!("cannot read {}: {error}", path.display())))
}

pub fn read_coverage(path: &Path) -> Result<Vec<J>, Refusal> {
    require_file(path)?;
    let records = parse_csv_records(path)?;
    let header: Vec<String> = records.first().cloned().unwrap_or_default();
    let missing: Vec<&str> = REQUIRED_COVERAGE_COLUMNS
        .iter()
        .filter(|name| !header.iter().any(|h| h == *name))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return refusal(format!(
            "{} is missing columns: {}",
            path.display(),
            missing.join(", ")
        ));
    }
    let mut rows = Vec::new();
    for (index, record) in records.iter().skip(1).enumerate() {
        let line_no = index + 2;
        if record.len() > header.len() {
            return refusal(format!(
                "{} line {line_no} has more fields than the header",
                path.display()
            ));
        }
        let mut row = J::Obj(Vec::new());
        for (i, name) in header.iter().enumerate() {
            if COVERAGE_COLUMNS.contains(&name.as_str()) {
                let value = record.get(i).cloned().unwrap_or_default();
                row.insert(name, s(&value));
            }
        }
        if get_str(&row, "task").is_empty() {
            return refusal(format!("{} line {line_no} has no task id", path.display()));
        }
        rows.push(row);
    }
    if rows.is_empty() {
        return refusal(format!("{} has no data rows", path.display()));
    }
    Ok(rows)
}

/// Deterministically regenerate the per-op and per-family aggregate CSVs from
/// the single coverage ledger (`coverage.csv`). These files are derived
/// cross-checks, never authorities: the generator recomputes every count from
/// the ledger and writes rows in byte-sorted key order.
///
/// Output format matches the committed aggregates:
///   op,total,accepted,superseded,unsupported
///   family,total,accepted,superseded,unsupported
pub fn write_derived_aggregates(
    coverage: &Path,
    by_op: &Path,
    by_family: &Path,
) -> Result<(), Refusal> {
    let rows = read_coverage(coverage)?;
    let mut op_counts: BTreeMap<String, [i64; 4]> = BTreeMap::new();
    let mut family_counts: BTreeMap<String, [i64; 4]> = BTreeMap::new();
    for row in &rows {
        let op = get_str(row, "op");
        let family = get_str(row, "family");
        for key in [&op, &family] {
            if key.contains([',', '"', '\n', '\r']) {
                return refusal(format!(
                    "coverage key cannot be written without CSV quoting: {}",
                    py_repr(key)
                ));
            }
        }
        let status = get_str(row, "status");
        let slot = match status.as_str() {
            "official_accepted" => 1usize,
            "superseded" => 2,
            UNSUPPORTED => 3,
            other => {
                return refusal(format!(
                    "unknown coverage status {} in {} — refusing to drop it from the derived aggregates",
                    py_repr(other),
                    coverage.display()
                ));
            }
        };
        for counts in [
            op_counts.entry(op.clone()).or_insert([0; 4]),
            family_counts.entry(family.clone()).or_insert([0; 4]),
        ] {
            counts[0] += 1;
            counts[slot] += 1;
        }
    }
    let render = |header: &str, counts: &BTreeMap<String, [i64; 4]>| -> String {
        let mut text = format!("{header}\n");
        for (key, c) in counts {
            text.push_str(&format!("{key},{},{},{},{}\n", c[0], c[1], c[2], c[3]));
        }
        text
    };
    if let Some(parent) = by_op.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Some(parent) = by_family.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(
        by_op,
        render("op,total,accepted,superseded,unsupported", &op_counts),
    )
    .map_err(|error| Refusal(format!("cannot write {}: {error}", by_op.display())))?;
    fs::write(
        by_family,
        render(
            "family,total,accepted,superseded,unsupported",
            &family_counts,
        ),
    )
    .map_err(|error| Refusal(format!("cannot write {}: {error}", by_family.display())))?;
    Ok(())
}

fn read_counts_csv(
    path: &Path,
    key: &str,
) -> Result<BTreeMap<String, BTreeMap<String, i64>>, Refusal> {
    require_file(path)?;
    let records = parse_csv_records(path)?;
    let Some((header, body)) = records.split_first() else {
        return Ok(BTreeMap::new());
    };
    let mut out: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new();
    for record in body {
        let mut row: BTreeMap<String, String> = BTreeMap::new();
        for (i, name) in header.iter().enumerate() {
            row.insert(name.clone(), record.get(i).cloned().unwrap_or_default());
        }
        let name = row.get(key).cloned().unwrap_or_default();
        let mut counts = BTreeMap::new();
        for (field, value) in &row {
            if field != key && !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()) {
                counts.insert(field.clone(), value.parse::<i64>().unwrap_or(0));
            }
        }
        out.insert(name, counts);
    }
    Ok(out)
}

pub fn load_priors(path: &Path) -> Result<J, Refusal> {
    let mut priors = read_json(path)?;
    if get_str(&priors, "schema") != PRIOR_SCHEMA {
        let schema_repr = get(&priors, "schema").py_repr();
        return refusal(format!(
            "{} has schema {}, expected {}",
            path.display(),
            schema_repr,
            py_repr(PRIOR_SCHEMA)
        ));
    }
    if get(&priors, "uncalibrated").as_bool() != Some(true)
        || get_str(&priors, "label") != PRIOR_LABEL
    {
        return refusal(format!(
            "{} must be labelled {} and set uncalibrated=true",
            path.display(),
            py_repr(PRIOR_LABEL)
        ));
    }
    for name in ["P", "C", "V", "eps"] {
        let entry = get(&priors, name);
        if !matches!(entry, J::Obj(_)) {
            return refusal(format!("{} is missing prior {name}", path.display()));
        }
        let value = get(entry, "value");
        if !is_number(value) {
            return refusal(format!(
                "{} prior {name} has no numeric value",
                path.display()
            ));
        }
        if get(entry, "uncalibrated").as_bool() != Some(true) {
            return refusal(format!(
                "{} prior {name} is not labelled uncalibrated",
                path.display()
            ));
        }
        for field in ["source", "rationale"] {
            let text = get(entry, field).as_str().unwrap_or("");
            if text.trim().is_empty() {
                return refusal(format!(
                    "{} prior {name} is missing {field}",
                    path.display()
                ));
            }
        }
    }
    if priors.get("overrides").is_none() {
        priors.insert("overrides", J::Obj(Vec::new()));
    }
    if let J::Obj(overrides) = get(&priors, "overrides").clone() {
        for (kind, mapping) in overrides {
            if !matches!(kind.as_str(), "P" | "C" | "V") {
                return refusal(format!(
                    "{} has an override for unknown prior {}",
                    path.display(),
                    py_repr(&kind)
                ));
            }
            let J::Obj(entries) = mapping else {
                return refusal(format!(
                    "{} overrides.{kind} must be an object",
                    path.display()
                ));
            };
            for (op, entry) in entries {
                if !matches!(entry, J::Obj(_)) || !is_number(get(&entry, "value")) {
                    return refusal(format!(
                        "{} overrides.{kind}.{op} has no numeric value",
                        path.display()
                    ));
                }
                if get(&entry, "uncalibrated").as_bool() != Some(true) {
                    return refusal(format!(
                        "{} overrides.{kind}.{op} is not labelled uncalibrated",
                        path.display()
                    ));
                }
                for field in ["source", "rationale"] {
                    let text = get(&entry, field).as_str().unwrap_or("");
                    if text.trim().is_empty() {
                        return refusal(format!(
                            "{} overrides.{kind}.{op} is missing {field}",
                            path.display()
                        ));
                    }
                }
            }
        }
    } else {
        return refusal(format!("{} overrides must be an object", path.display()));
    }
    let selection = get(&priors, "selection");
    if !matches!(selection, J::Obj(_)) {
        return refusal(format!(
            "{} is missing selection parameters",
            path.display()
        ));
    }
    for name in ["shortlist_size", "quota_fraction", "rarity_fraction"] {
        if selection.get(name).is_none() {
            return refusal(format!("{} selection is missing {name}", path.display()));
        }
    }
    let quota = get_f64(selection, "quota_fraction");
    if !(0.0..=1.0).contains(&quota) {
        return refusal(format!(
            "{} quota_fraction must be in [0, 1]",
            path.display()
        ));
    }
    let rarity = get_f64(selection, "rarity_fraction");
    if !(rarity > 0.0 && rarity <= 1.0) {
        return refusal(format!(
            "{} rarity_fraction must be in (0, 1]",
            path.display()
        ));
    }
    if get_i64(selection, "shortlist_size") < 1 {
        return refusal(format!(
            "{} shortlist_size must be at least 1",
            path.display()
        ));
    }
    Ok(priors)
}

pub fn prerequisite_closure(
    capabilities: &J,
) -> Result<BTreeMap<String, BTreeSet<String>>, Refusal> {
    let names: BTreeSet<String> = match capabilities {
        J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
        _ => BTreeSet::new(),
    };
    let mut requires: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in &names {
        let entry = get(capabilities, name);
        let prereq_value = entry.get("prerequisites");
        let Some(J::Arr(prereqs)) = prereq_value else {
            return refusal(format!(
                "capability {} has no prerequisites list",
                py_repr(name)
            ));
        };
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for prereq in prereqs {
            let Some(text) = prereq.as_str() else {
                return refusal(format!(
                    "capability {} has a non-string prerequisite",
                    py_repr(name)
                ));
            };
            if text.trim().is_empty() {
                return refusal(format!(
                    "capability {} has a non-string prerequisite",
                    py_repr(name)
                ));
            }
            if text == name {
                return refusal(format!(
                    "capability {} declares itself as a prerequisite",
                    py_repr(name)
                ));
            }
            if !names.contains(text) {
                return refusal(format!(
                    "capability {} declares unknown prerequisite {}",
                    py_repr(name),
                    py_repr(text)
                ));
            }
            if seen.contains(text) {
                return refusal(format!(
                    "capability {} lists prerequisite {} twice",
                    py_repr(name),
                    py_repr(text)
                ));
            }
            seen.insert(text.to_string());
        }
        let mut sorted: Vec<String> = seen.into_iter().collect();
        sorted.sort();
        requires.insert(name.clone(), sorted);
    }
    let mut closure: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut state: BTreeMap<String, i32> = BTreeMap::new();
    fn visit(
        node: &str,
        stack: &mut Vec<String>,
        state: &mut BTreeMap<String, i32>,
        requires: &BTreeMap<String, Vec<String>>,
        closure: &mut BTreeMap<String, BTreeSet<String>>,
    ) -> Result<BTreeSet<String>, Refusal> {
        let mark = state.get(node).copied().unwrap_or(0);
        if mark == 2 {
            return Ok(closure.get(node).cloned().unwrap_or_default());
        }
        if mark == 1 {
            let start = stack.iter().position(|n| n == node).unwrap_or(0);
            let mut cycle: Vec<String> = stack[start..].to_vec();
            cycle.push(node.to_string());
            return refusal(format!(
                "declared prerequisite map has a cycle: {}",
                cycle.join(" -> ")
            ));
        }
        state.insert(node.to_string(), 1);
        stack.push(node.to_string());
        let mut accumulated: BTreeSet<String> = BTreeSet::new();
        if let Some(prereqs) = requires.get(node) {
            for prereq in prereqs {
                accumulated.insert(prereq.clone());
                let nested = visit(prereq, stack, state, requires, closure)?;
                accumulated.extend(nested);
            }
        }
        stack.pop();
        state.insert(node.to_string(), 2);
        closure.insert(node.to_string(), accumulated.clone());
        Ok(accumulated)
    }
    for name in requires.keys() {
        let mut stack = Vec::new();
        visit(name, &mut stack, &mut state, &requires, &mut closure)?;
    }
    Ok(closure)
}

pub fn load_capabilities(path: &Path) -> Result<J, Refusal> {
    let data = read_json(path)?;
    if get_str(&data, "schema") != CAPABILITY_SCHEMA {
        return refusal(format!(
            "{} has schema {}, expected {}",
            path.display(),
            get(&data, "schema").py_repr(),
            py_repr(CAPABILITY_SCHEMA)
        ));
    }
    if get_str(&data, "label") != CAPABILITY_LABEL {
        return refusal(format!(
            "{} must be labelled {}",
            path.display(),
            py_repr(CAPABILITY_LABEL)
        ));
    }
    let capabilities = get(&data, "capabilities");
    let capability_members = match capabilities {
        J::Obj(members) if !members.is_empty() => members,
        _ => return refusal(format!("{} has no capabilities object", path.display())),
    };
    let Some(J::Arr(unmapped)) = data.get("unmapped") else {
        return refusal(format!("{} is missing the unmapped list", path.display()));
    };
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut cleaned: Vec<(String, J)> = Vec::new();
    let mut names: Vec<String> = capability_members.iter().map(|(k, _)| k.clone()).collect();
    names.sort();
    for name in &names {
        let entry = get(&data, "capabilities")
            .get(name)
            .cloned()
            .unwrap_or(J::Null);
        if !matches!(entry, J::Obj(_)) {
            return refusal(format!(
                "{} capability {} must be an object",
                path.display(),
                py_repr(name)
            ));
        }
        let Some(J::Arr(ops)) = entry.get("ops") else {
            return refusal(format!(
                "{} capability {} has no ops list",
                path.display(),
                py_repr(name)
            ));
        };
        if ops.is_empty() {
            return refusal(format!(
                "{} capability {} has no ops list",
                path.display(),
                py_repr(name)
            ));
        }
        let mut cleaned_ops: Vec<String> = Vec::new();
        for op_value in ops {
            let Some(op) = op_value.as_str() else {
                return refusal(format!(
                    "{} capability {} has a non-string op",
                    path.display(),
                    py_repr(name)
                ));
            };
            if op.trim().is_empty() {
                return refusal(format!(
                    "{} capability {} has a non-string op",
                    path.display(),
                    py_repr(name)
                ));
            }
            if let Some(existing) = seen.get(op) {
                return refusal(format!(
                    "{} assigns op {} to both {} and {}",
                    path.display(),
                    py_repr(op),
                    py_repr(existing),
                    py_repr(name)
                ));
            }
            seen.insert(op.to_string(), name.clone());
            cleaned_ops.push(op.to_string());
        }
        if cleaned_ops.iter().collect::<BTreeSet<_>>().len() != cleaned_ops.len() {
            return refusal(format!(
                "{} capability {} lists an op twice",
                path.display(),
                py_repr(name)
            ));
        }
        for field in ["source", "rationale"] {
            let text = get(&entry, field).as_str().unwrap_or("");
            if text.trim().is_empty() {
                return refusal(format!(
                    "{} capability {} is missing {field}",
                    path.display(),
                    py_repr(name)
                ));
            }
        }
        let Some(J::Arr(prereqs)) = entry.get("prerequisites") else {
            return refusal(format!(
                "{} capability {} is missing a prerequisites list",
                path.display(),
                py_repr(name)
            ));
        };
        let mut cleaned_prereqs: Vec<String> = Vec::new();
        for prereq_value in prereqs {
            let Some(prereq) = prereq_value.as_str() else {
                return refusal(format!(
                    "{} capability {} has a non-string prerequisite",
                    path.display(),
                    py_repr(name)
                ));
            };
            if prereq.trim().is_empty() {
                return refusal(format!(
                    "{} capability {} has a non-string prerequisite",
                    path.display(),
                    py_repr(name)
                ));
            }
            cleaned_prereqs.push(prereq.to_string());
        }
        if cleaned_prereqs.iter().collect::<BTreeSet<_>>().len() != cleaned_prereqs.len() {
            return refusal(format!(
                "{} capability {} lists a prerequisite twice",
                path.display(),
                py_repr(name)
            ));
        }
        let mut sorted_ops = cleaned_ops.clone();
        sorted_ops.sort();
        let mut sorted_prereqs = cleaned_prereqs.clone();
        sorted_prereqs.sort();
        let cleaned_entry = jo(vec![
            ("ops", jarr(sorted_ops.into_iter().map(|v| s(&v)).collect())),
            (
                "prerequisites",
                jarr(sorted_prereqs.into_iter().map(|v| s(&v)).collect()),
            ),
            ("source", s(&get_str(&entry, "source"))),
            ("rationale", s(&get_str(&entry, "rationale"))),
        ]);
        cleaned.push((name.clone(), cleaned_entry));
    }
    let mut cleaned_unmapped: BTreeMap<String, String> = BTreeMap::new();
    for item in unmapped {
        if !matches!(item, J::Obj(_)) {
            return refusal(format!(
                "{} unmapped entries must be objects",
                path.display()
            ));
        }
        let op = get(item, "op").as_str().unwrap_or("");
        let reason = get(item, "reason").as_str().unwrap_or("");
        if op.trim().is_empty() {
            return refusal(format!("{} unmapped entry has no op", path.display()));
        }
        if reason.trim().is_empty() {
            return refusal(format!(
                "{} unmapped op {} has no reason",
                path.display(),
                py_repr(op)
            ));
        }
        if seen.contains_key(op) {
            return refusal(format!(
                "{} lists op {} as both mapped and unmapped",
                path.display(),
                py_repr(op)
            ));
        }
        if cleaned_unmapped.contains_key(op) {
            return refusal(format!(
                "{} lists unmapped op {} twice",
                path.display(),
                py_repr(op)
            ));
        }
        cleaned_unmapped.insert(op.to_string(), reason.to_string());
    }
    let cleaned_capabilities = J::Obj(cleaned.clone());
    prerequisite_closure(&cleaned_capabilities)?;
    let cleaned_unmapped_obj = J::Obj(
        cleaned_unmapped
            .into_iter()
            .map(|(k, v)| (k, s(&v)))
            .collect(),
    );
    let sources = match data.get("sources") {
        Some(J::Arr(items)) => J::Arr(items.clone()),
        _ => J::Arr(Vec::new()),
    };
    Ok(jo(vec![
        ("schema", s(&get_str(&data, "schema"))),
        ("label", s(&get_str(&data, "label"))),
        (
            "note",
            s(&get(&data, "note").as_str().unwrap_or("").to_string()),
        ),
        (
            "prerequisite_label",
            s(&data
                .get("prerequisite_label")
                .and_then(J::as_str)
                .unwrap_or(HYPERGRAPH_LABEL)),
        ),
        (
            "prerequisite_note",
            s(&data
                .get("prerequisite_note")
                .and_then(J::as_str)
                .unwrap_or("")),
        ),
        ("sources", sources),
        ("capabilities", cleaned_capabilities),
        ("unmapped", cleaned_unmapped_obj),
    ]))
}

pub fn load_failure_store(directory: &Path) -> Result<(J, BTreeMap<String, J>), Refusal> {
    let index = read_json(&directory.join("index.json"))?;
    let counts = get(&index, "counts").clone();
    let mut records: BTreeMap<String, J> = BTreeMap::new();
    for (subdir, count_key) in [
        ("events", "events"),
        ("diagnoses", "diagnoses"),
        ("links", "links"),
        ("negative", "negative_knowledge"),
    ] {
        let folder = directory.join(subdir);
        let mut files: Vec<PathBuf> = Vec::new();
        if folder.is_dir() {
            if let Ok(entries) = fs::read_dir(&folder) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("json") && path.is_file() {
                        files.push(path);
                    }
                }
            }
        }
        files.sort();
        if let Some(expected_value) = counts.get(count_key) {
            if !expected_value.is_null() {
                let expected = expected_value.as_i64().unwrap_or(0);
                if files.len() as i64 != expected {
                    return refusal(format!(
                        "failure store {subdir} has {} files but index counts.{count_key} = {}",
                        files.len(),
                        expected_value.py_str()
                    ));
                }
            }
        }
        for path in files {
            let data = fs::read(&path)
                .map_err(|error| Refusal(format!("cannot read {}: {error}", path.display())))?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if sha256_bytes(&data) != stem {
                return refusal(format!(
                    "failure record {} does not hash to its file name",
                    path.display()
                ));
            }
            let text = String::from_utf8_lossy(&data);
            let mut record = py_json::parse(&text, ParseOptions::relaxed()).map_err(|error| {
                Refusal(format!("invalid JSON in {}: {error:?}", path.display()))
            })?;
            if matches!(record, J::Obj(_)) {
                record.insert("id", s(&stem));
            }
            records.insert(stem, record);
        }
    }
    let mut indexed_ids: BTreeSet<String> = BTreeSet::new();
    for key in ["events", "diagnoses", "edges", "negative_knowledge"] {
        for item in get_arr(&index, key) {
            if let Some(id) = item.get("id").and_then(J::as_str) {
                indexed_ids.insert(id.to_string());
            }
        }
    }
    let record_ids: BTreeSet<String> = records.keys().cloned().collect();
    if indexed_ids != record_ids {
        return refusal("failure store index and record files disagree on ids".to_string());
    }
    Ok((index, records))
}

fn row_family(row: &J) -> String {
    let family = get_str(row, "family");
    if family.is_empty() {
        UNASSIGNED_FAMILY.to_string()
    } else {
        family
    }
}

pub fn build_clusters(rows: &[J]) -> Result<Vec<J>, Refusal> {
    let unsupported: Vec<&J> = rows
        .iter()
        .filter(|row| get_str(row, "status") == UNSUPPORTED)
        .collect();
    if unsupported.is_empty() {
        return refusal(format!("no {UNSUPPORTED} tasks in coverage"));
    }
    let mut grouped: BTreeMap<String, Vec<&J>> = BTreeMap::new();
    for row in unsupported {
        grouped.entry(get_str(row, "op")).or_default().push(row);
    }
    let mut clusters = Vec::new();
    for (op, mut members) in grouped {
        members.sort_by(|a, b| get_str(a, "task").cmp(&get_str(b, "task")));
        let mut families: BTreeMap<String, i64> = BTreeMap::new();
        let mut architectures: BTreeMap<String, i64> = BTreeMap::new();
        for row in &members {
            *families.entry(row_family(row)).or_insert(0) += 1;
            *architectures.entry(get_str(row, "arch")).or_insert(0) += 1;
        }
        let family_spread = families.len() as i64;
        let architecture_spread = architectures.len() as i64;
        let distinct_families: Vec<J> = families.keys().map(|k| s(k)).collect();
        let distinct_architectures: Vec<J> = architectures.keys().map(|k| s(k)).collect();
        let tasks_by_family = J::Obj(families.iter().map(|(k, v)| (k.clone(), ji(*v))).collect());
        let tasks_by_architecture = J::Obj(
            architectures
                .iter()
                .map(|(k, v)| (k.clone(), ji(*v)))
                .collect(),
        );
        clusters.push(jo(vec![
            ("cluster", s(&op)),
            ("op", s(&op)),
            ("blocked_tasks", ji(members.len() as i64)),
            (
                "tasks",
                jarr(members.iter().map(|row| s(&get_str(row, "task"))).collect()),
            ),
            (
                "measured",
                jo(vec![
                    ("R", ji(members.len() as i64)),
                    ("family_spread", ji(family_spread)),
                    ("architecture_spread", ji(architecture_spread)),
                    ("spread_G", ji(family_spread * architecture_spread)),
                    ("distinct_families", jarr(distinct_families)),
                    ("distinct_architectures", jarr(distinct_architectures)),
                    ("tasks_by_family", tasks_by_family),
                    ("tasks_by_architecture", tasks_by_architecture),
                ]),
            ),
        ]));
    }
    Ok(clusters)
}

pub fn build_family_subclusters(rows: &[J]) -> Vec<J> {
    let mut grouped: BTreeMap<(String, String), Vec<&J>> = BTreeMap::new();
    for row in rows {
        if get_str(row, "status") == UNSUPPORTED {
            grouped
                .entry((get_str(row, "op"), row_family(row)))
                .or_default()
                .push(row);
        }
    }
    let mut out = Vec::new();
    for ((op, family), members) in grouped {
        let architectures: BTreeSet<String> =
            members.iter().map(|row| get_str(row, "arch")).collect();
        let mut tasks: Vec<String> = members.iter().map(|row| get_str(row, "task")).collect();
        tasks.sort();
        out.push(jo(vec![
            ("op", s(&op)),
            ("family", s(&family)),
            ("blocked_tasks", ji(members.len() as i64)),
            (
                "architectures",
                jarr(architectures.into_iter().map(|a| s(&a)).collect()),
            ),
            ("tasks", jarr(tasks.into_iter().map(|t| s(&t)).collect())),
        ]));
    }
    out
}

pub fn build_capability_clusters(
    rows: &[J],
    capability_map: &J,
) -> Result<(Vec<J>, Vec<J>), Refusal> {
    let unsupported: Vec<&J> = rows
        .iter()
        .filter(|row| get_str(row, "status") == UNSUPPORTED)
        .collect();
    let mut by_op: BTreeMap<String, Vec<&J>> = BTreeMap::new();
    for row in unsupported {
        by_op.entry(get_str(row, "op")).or_default().push(row);
    }
    let known_ops: BTreeSet<String> = by_op.keys().cloned().collect();
    let capabilities = get(capability_map, "capabilities");
    let mut capability_names: Vec<String> = match capabilities {
        J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    capability_names.sort();
    let mut clusters = Vec::new();
    let mut mapped_ops: BTreeSet<String> = BTreeSet::new();
    for name in &capability_names {
        let entry = get(capabilities, name);
        let ops: Vec<String> = get_arr(entry, "ops")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        for op in &ops {
            if !known_ops.contains(op) {
                return refusal(format!(
                    "capability map assigns op {} to {}, but it has no unsupported tasks",
                    py_repr(op),
                    py_repr(name)
                ));
            }
            if mapped_ops.contains(op) {
                return refusal(format!(
                    "op {} is assigned to more than one capability",
                    py_repr(op)
                ));
            }
            mapped_ops.insert(op.clone());
        }
        let mut members: Vec<&J> = Vec::new();
        for op in &ops {
            if let Some(rows_for_op) = by_op.get(op) {
                members.extend(rows_for_op.iter().copied());
            }
        }
        members.sort_by(|a, b| get_str(a, "task").cmp(&get_str(b, "task")));
        let mut families: BTreeMap<String, i64> = BTreeMap::new();
        let mut architectures: BTreeMap<String, i64> = BTreeMap::new();
        for row in &members {
            *families.entry(row_family(row)).or_insert(0) += 1;
            *architectures.entry(get_str(row, "arch")).or_insert(0) += 1;
        }
        let distinct_ops = ops.len() as i64;
        let family_spread = families.len() as i64;
        let architecture_spread = architectures.len() as i64;
        let prereqs = match entry.get("prerequisites") {
            Some(J::Arr(items)) => J::Arr(items.clone()),
            _ => J::Arr(Vec::new()),
        };
        clusters.push(jo(vec![
            ("cluster", s(name)),
            ("op", s(name)),
            ("capability", s(name)),
            ("ops", jarr(ops.iter().map(|op| s(op)).collect())),
            ("prerequisites", prereqs),
            ("blocked_tasks", ji(members.len() as i64)),
            (
                "tasks",
                jarr(members.iter().map(|row| s(&get_str(row, "task"))).collect()),
            ),
            (
                "measured",
                jo(vec![
                    ("R", ji(members.len() as i64)),
                    ("distinct_ops", ji(distinct_ops)),
                    ("family_spread", ji(family_spread)),
                    ("architecture_spread", ji(architecture_spread)),
                    (
                        "spread_G",
                        ji(distinct_ops * family_spread * architecture_spread),
                    ),
                    (
                        "distinct_families",
                        jarr(families.keys().map(|k| s(k)).collect()),
                    ),
                    (
                        "distinct_architectures",
                        jarr(architectures.keys().map(|k| s(k)).collect()),
                    ),
                    (
                        "tasks_by_family",
                        J::Obj(families.iter().map(|(k, v)| (k.clone(), ji(*v))).collect()),
                    ),
                    (
                        "tasks_by_architecture",
                        J::Obj(
                            architectures
                                .iter()
                                .map(|(k, v)| (k.clone(), ji(*v)))
                                .collect(),
                        ),
                    ),
                ]),
            ),
        ]));
    }
    let mut unmapped = Vec::new();
    let mut unmapped_ops: BTreeSet<String> = BTreeSet::new();
    let unmapped_map = match get(capability_map, "unmapped") {
        J::Obj(members) => members.clone(),
        _ => Vec::new(),
    };
    for (op, reason_value) in unmapped_map {
        if !known_ops.contains(&op) {
            return refusal(format!(
                "capability map lists unmapped op {}, but it has no unsupported tasks",
                py_repr(&op)
            ));
        }
        unmapped_ops.insert(op.clone());
        let reason = reason_value.as_str().unwrap_or("").to_string();
        let mut tasks: Vec<String> = by_op
            .get(&op)
            .map(|rows_for_op| rows_for_op.iter().map(|row| get_str(row, "task")).collect())
            .unwrap_or_default();
        tasks.sort();
        unmapped.push(jo(vec![
            ("op", s(&op)),
            ("reason", s(&reason)),
            (
                "blocked_tasks",
                ji(by_op.get(&op).map(|v| v.len()).unwrap_or(0) as i64),
            ),
            ("tasks", jarr(tasks.into_iter().map(|t| s(&t)).collect())),
        ]));
    }
    let leftover: BTreeSet<String> = known_ops
        .difference(&mapped_ops)
        .filter(|op| !unmapped_ops.contains(*op))
        .cloned()
        .collect();
    if !leftover.is_empty() {
        return refusal(format!(
            "capability map has no assignment for unsupported ops: {}",
            leftover.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok((clusters, unmapped))
}

pub fn build_capability_hypergraph(
    capability_map: &J,
    capability_clusters: &[J],
) -> Result<J, Refusal> {
    let capabilities = get(capability_map, "capabilities");
    let names: Vec<String> = match capabilities {
        J::Obj(members) => {
            let mut names: Vec<String> = members.iter().map(|(k, _)| k.clone()).collect();
            names.sort();
            names
        }
        _ => Vec::new(),
    };
    let mut requires: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in &names {
        let entry = get(capabilities, name);
        let mut prereqs: Vec<String> = get_arr(entry, "prerequisites")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        prereqs.sort();
        requires.insert(name.clone(), prereqs);
    }
    let closure = prerequisite_closure(capabilities)?;
    let mut by_name: BTreeMap<String, J> = BTreeMap::new();
    for cluster in capability_clusters {
        by_name.insert(get_str(cluster, "cluster"), cluster.clone());
    }
    let missing: Vec<String> = names
        .iter()
        .filter(|name| !by_name.contains_key(*name))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return refusal(format!(
            "capability hypergraph has no cluster for: {}",
            missing.join(", ")
        ));
    }
    let mut direct_dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut transitive_dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in &names {
        let mut direct: Vec<String> = names
            .iter()
            .filter(|other| {
                requires
                    .get(*other)
                    .map(|r| r.contains(name))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        direct.sort();
        direct_dependents.insert(name.clone(), direct);
        let mut transitive: Vec<String> = names
            .iter()
            .filter(|other| {
                closure
                    .get(*other)
                    .map(|c| c.contains(name))
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        transitive.sort();
        transitive_dependents.insert(name.clone(), transitive);
    }
    let mut leverage: BTreeMap<String, J> = BTreeMap::new();
    for name in &names {
        let cluster = &by_name[name];
        let measured = get(cluster, "measured");
        let mut requiring_set: BTreeSet<String> = BTreeSet::new();
        requiring_set.insert(name.clone());
        for dep in &transitive_dependents[name] {
            requiring_set.insert(dep.clone());
        }
        let requiring: Vec<String> = requiring_set.into_iter().collect();
        let mut families: BTreeSet<String> = BTreeSet::new();
        let mut architectures: BTreeSet<String> = BTreeSet::new();
        let mut tasks: BTreeSet<String> = BTreeSet::new();
        for member in &requiring {
            let member_cluster = &by_name[member];
            let member_measured = get(member_cluster, "measured");
            for family in get_arr(member_measured, "distinct_families") {
                if let Some(text) = family.as_str() {
                    families.insert(text.to_string());
                }
            }
            for arch in get_arr(member_measured, "distinct_architectures") {
                if let Some(text) = arch.as_str() {
                    architectures.insert(text.to_string());
                }
            }
            for task in get_arr(member_cluster, "tasks") {
                if let Some(text) = task.as_str() {
                    tasks.insert(text.to_string());
                }
            }
        }
        let task_sum: i64 = requiring
            .iter()
            .map(|member| get_i64(get(&by_name[member], "measured"), "R"))
            .sum();
        if task_sum != tasks.len() as i64 {
            return refusal(format!(
                "capability hypergraph leverage for {} double counts tasks",
                py_repr(name)
            ));
        }
        leverage.insert(
            name.clone(),
            jo(vec![
                ("capability", s(name)),
                (
                    "declared_prerequisites",
                    jarr(requires[name].iter().map(|p| s(p)).collect()),
                ),
                ("primary_blocked_tasks", get(measured, "R").clone()),
                (
                    "primary_distinct_operation_families",
                    get(measured, "family_spread").clone(),
                ),
                (
                    "primary_distinct_architectures",
                    get(measured, "architecture_spread").clone(),
                ),
                (
                    "direct_dependents",
                    jarr(direct_dependents[name].iter().map(|p| s(p)).collect()),
                ),
                (
                    "transitive_dependents",
                    jarr(transitive_dependents[name].iter().map(|p| s(p)).collect()),
                ),
                (
                    "requiring_capabilities",
                    jarr(requiring.iter().map(|p| s(p)).collect()),
                ),
                ("shared_leverage_tasks", ji(tasks.len() as i64)),
                (
                    "shared_leverage_distinct_operation_families",
                    ji(families.len() as i64),
                ),
                (
                    "shared_leverage_distinct_architectures",
                    ji(architectures.len() as i64),
                ),
                (
                    "shared_leverage_operation_families",
                    jarr(families.iter().map(|f| s(f)).collect()),
                ),
                (
                    "shared_leverage_architectures",
                    jarr(architectures.iter().map(|a| s(a)).collect()),
                ),
            ]),
        );
    }
    let mut edges: Vec<(String, String, J)> = Vec::new();
    for name in &names {
        for prereq in &requires[name] {
            edges.push((
                prereq.clone(),
                name.clone(),
                jo(vec![
                    ("prerequisite", s(prereq)),
                    ("dependent", s(name)),
                    ("kind", s("declared_prerequisite")),
                ]),
            ));
        }
    }
    edges.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    let declared_edges_count = edges.len() as i64;
    let edges: Vec<J> = edges.into_iter().map(|(_, _, j)| j).collect();
    let mut sorted_clusters: Vec<J> = capability_clusters.to_vec();
    sorted_clusters.sort_by_key(|c| get_i64(c, "rank"));
    let primary_entries: Vec<J> = sorted_clusters
        .iter()
        .map(|cluster| {
            jo(vec![
                ("rank", get(cluster, "rank").clone()),
                ("capability", s(&get_str(cluster, "cluster"))),
                (
                    "primary_blocked_tasks",
                    get(get(cluster, "measured"), "R").clone(),
                ),
                ("score", get(cluster, "score").clone()),
            ])
        })
        .collect();
    let mut names_by_count = names.clone();
    names_by_count.sort_by(|a, b| {
        let ra = -get_i64(&leverage[a], "primary_blocked_tasks");
        let rb = -get_i64(&leverage[b], "primary_blocked_tasks");
        (ra, a).cmp(&(rb, b))
    });
    let count_entries: Vec<J> = names_by_count
        .iter()
        .enumerate()
        .map(|(index, name)| {
            jo(vec![
                ("rank", ji(index as i64 + 1)),
                ("capability", s(name)),
                (
                    "primary_blocked_tasks",
                    get(&leverage[name], "primary_blocked_tasks").clone(),
                ),
            ])
        })
        .collect();
    let mut leverage_order = names.clone();
    leverage_order.sort_by(|a, b| {
        let ta = -get_i64(&leverage[a], "shared_leverage_tasks");
        let tb = -get_i64(&leverage[b], "shared_leverage_tasks");
        let da = -(get_arr(&leverage[a], "transitive_dependents").len() as i64);
        let db = -(get_arr(&leverage[b], "transitive_dependents").len() as i64);
        (ta, da, a).cmp(&(tb, db, b))
    });
    let leverage_entries: Vec<J> = leverage_order
        .iter()
        .enumerate()
        .map(|(index, name)| {
            jo(vec![
                ("rank", ji(index as i64 + 1)),
                ("capability", s(name)),
                (
                    "shared_leverage_tasks",
                    get(&leverage[name], "shared_leverage_tasks").clone(),
                ),
                (
                    "primary_blocked_tasks",
                    get(&leverage[name], "primary_blocked_tasks").clone(),
                ),
                (
                    "transitive_dependents",
                    ji(get_arr(&leverage[name], "transitive_dependents").len() as i64),
                ),
            ])
        })
        .collect();
    let top = leverage_order
        .first()
        .cloned()
        .map(J::Str)
        .unwrap_or(J::Null);
    let top_tasks = leverage_order
        .first()
        .map(|name| get_i64(&leverage[name], "shared_leverage_tasks"))
        .unwrap_or(0);
    let transitive_requires = J::Obj(
        names
            .iter()
            .map(|name| {
                let mut sorted: Vec<String> = closure[name].iter().cloned().collect();
                sorted.sort();
                (
                    name.clone(),
                    jarr(sorted.into_iter().map(|v| s(&v)).collect()),
                )
            })
            .collect(),
    );
    let requires_obj = J::Obj(
        names
            .iter()
            .map(|name| {
                (
                    name.clone(),
                    jarr(requires[name].iter().map(|p| s(p)).collect()),
                )
            })
            .collect(),
    );
    Ok(jo(vec![
        ("schema", s(HYPERGRAPH_SCHEMA)),
        ("label", s(HYPERGRAPH_LABEL)),
        ("declared_not_measured", J::bool(true)),
        (
            "note",
            s("Edges are DECLARED in capabilities.json: they are a hypothesis about what each capability requires, not a measured causal dependency. Shared leverage is the count of tasks in a capability and in every capability that requires it directly or transitively through those declared edges; leverage sets overlap and do not sum to a total."),
        ),
        ("requires", requires_obj),
        ("transitive_requires", transitive_requires),
        ("edges", jarr(edges)),
        (
            "leverage",
            J::Obj(leverage.clone().into_iter().collect()),
        ),
        (
            "rankings",
            jo(vec![
                (
                    "primary",
                    jo(vec![
                        (
                            "label",
                            s("existing primary ranking (score S), unchanged"),
                        ),
                        ("basis", s("capability_clusters score order")),
                        ("entries", jarr(primary_entries)),
                    ]),
                ),
                (
                    "primary_count",
                    jo(vec![
                        ("label", s("primary blocked task count")),
                        (
                            "basis",
                            s("primary_blocked_tasks descending, then capability name"),
                        ),
                        ("entries", jarr(count_entries)),
                    ]),
                ),
                (
                    "shared_leverage",
                    jo(vec![
                        (
                            "label",
                            s("shared leverage (declared prerequisites, transitive)"),
                        ),
                        (
                            "basis",
                            s("shared_leverage_tasks descending, then transitive dependents descending, then capability name"),
                        ),
                        ("entries", jarr(leverage_entries)),
                    ]),
                ),
            ]),
        ),
        ("top_shared_leverage", top),
        (
            "counts",
            jo(vec![
                ("capabilities", ji(names.len() as i64)),
                ("declared_edges", ji(declared_edges_count)),
                (
                    "capabilities_without_prerequisites",
                    jarr(names
                        .iter()
                        .filter(|name| requires[*name].is_empty())
                        .map(|name| s(name))
                        .collect()),
                ),
                (
                    "primary_task_total",
                    ji(names
                        .iter()
                        .map(|name| get_i64(&leverage[name], "primary_blocked_tasks"))
                        .sum::<i64>()),
                ),
                ("top_shared_leverage_tasks", ji(top_tasks)),
            ]),
        ),
    ]))
}

pub fn load_refusal_capabilities(path: &Path) -> Result<J, Refusal> {
    let data = read_json(path)?;
    if get_str(&data, "schema") != REFUSAL_SCHEMA {
        return refusal(format!(
            "{} has schema {}, expected {}",
            path.display(),
            get(&data, "schema").py_repr(),
            py_repr(REFUSAL_SCHEMA)
        ));
    }
    if get_str(&data, "label") != REFUSAL_LABEL {
        return refusal(format!(
            "{} must be labelled {}",
            path.display(),
            py_repr(REFUSAL_LABEL)
        ));
    }
    if get(&data, "declared_not_measured").as_bool() != Some(true) {
        return refusal(format!(
            "{} must set declared_not_measured=true",
            path.display()
        ));
    }
    let Some(J::Arr(rules)) = data.get("rules") else {
        return refusal(format!("{} has no rules", path.display()));
    };
    if rules.is_empty() {
        return refusal(format!("{} has no rules", path.display()));
    }
    let mut cleaned = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for item in rules {
        if !matches!(item, J::Obj(_)) {
            return refusal(format!("{} rules must be objects", path.display()));
        }
        let rule_id = get(item, "id").as_str().unwrap_or("");
        if rule_id.trim().is_empty() {
            return refusal(format!("{} has a rule with no id", path.display()));
        }
        if seen_ids.contains(rule_id) {
            return refusal(format!(
                "{} lists rule {} twice",
                path.display(),
                py_repr(rule_id)
            ));
        }
        seen_ids.insert(rule_id.to_string());
        let stage = get(item, "stage").as_str().unwrap_or("");
        if !REFUSAL_STAGES.contains(&stage) {
            return refusal(format!(
                "{} rule {} has unknown stage {}",
                path.display(),
                py_repr(rule_id),
                get(item, "stage").py_repr()
            ));
        }
        let Some(J::Arr(contains)) = item.get("reason_contains") else {
            return refusal(format!(
                "{} rule {} has no reason_contains list",
                path.display(),
                py_repr(rule_id)
            ));
        };
        if contains.is_empty() {
            return refusal(format!(
                "{} rule {} has no reason_contains list",
                path.display(),
                py_repr(rule_id)
            ));
        }
        for token in contains {
            let text = token.as_str().unwrap_or("");
            if text.trim().is_empty() {
                return refusal(format!(
                    "{} rule {} has a non-string reason token",
                    path.display(),
                    py_repr(rule_id)
                ));
            }
        }
        let capability_value = item.get("capability").cloned().unwrap_or(J::Null);
        let resolve_value = item.get("resolve").cloned().unwrap_or(J::Null);
        let capability_none = capability_value.is_null();
        let resolve_none = resolve_value.is_null();
        if capability_none == resolve_none {
            return refusal(format!(
                "{} rule {} must set exactly one of capability or resolve",
                path.display(),
                py_repr(rule_id)
            ));
        }
        if !resolve_none && resolve_value.as_str() != Some("operation") {
            return refusal(format!(
                "{} rule {} has unknown resolve {}",
                path.display(),
                py_repr(rule_id),
                resolve_value.py_repr()
            ));
        }
        if !capability_none {
            let text = capability_value.as_str().unwrap_or("");
            if text.trim().is_empty() {
                return refusal(format!(
                    "{} rule {} has a non-string capability",
                    path.display(),
                    py_repr(rule_id)
                ));
            }
        }
        let rationale = get(item, "rationale").as_str().unwrap_or("");
        if rationale.trim().is_empty() {
            return refusal(format!(
                "{} rule {} is missing rationale",
                path.display(),
                py_repr(rule_id)
            ));
        }
        cleaned.push(jo(vec![
            ("id", s(rule_id)),
            ("stage", s(stage)),
            ("reason_contains", J::Arr(contains.clone())),
            ("capability", capability_value),
            ("resolve", resolve_value),
            ("rationale", s(rationale)),
        ]));
    }
    let sources = match data.get("sources") {
        Some(J::Arr(items)) => J::Arr(items.clone()),
        _ => J::Arr(Vec::new()),
    };
    Ok(jo(vec![
        ("schema", s(&get_str(&data, "schema"))),
        ("label", s(&get_str(&data, "label"))),
        ("declared_not_measured", J::bool(true)),
        (
            "note",
            s(&get(&data, "note").as_str().unwrap_or("").to_string()),
        ),
        ("sources", sources),
        ("rules", jarr(cleaned)),
    ]))
}

pub fn match_refusal_rule(stage: &str, reason: &str, rules: &[J]) -> Option<J> {
    for rule in rules {
        if get_str(rule, "stage") != stage {
            continue;
        }
        let tokens: Vec<&str> = get_arr(rule, "reason_contains")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        if tokens.iter().all(|token| reason.contains(token)) {
            return Some(rule.clone());
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn build_refusal_graph(
    refusals_path: &Path,
    refusal_capabilities_path: &Path,
    schedule: &J,
    coverage_rows: &[J],
    command: &str,
    coverage_path: Option<&Path>,
    capabilities_path: Option<&Path>,
) -> Result<J, Refusal> {
    let refusals_doc = read_json(refusals_path)?;
    let refusal_map = load_refusal_capabilities(refusal_capabilities_path)?;
    let capabilities = get(get(schedule, "capability_map"), "capabilities");
    let hypergraph = get(schedule, "capability_hypergraph");
    let mut op_to_capability: BTreeMap<String, String> = BTreeMap::new();
    let capability_names: Vec<String> = match capabilities {
        J::Obj(members) => {
            let mut names: Vec<String> = members.iter().map(|(k, _)| k.clone()).collect();
            names.sort();
            names
        }
        _ => Vec::new(),
    };
    for name in &capability_names {
        for op in get_arr(get(capabilities, name), "ops") {
            if let Some(text) = op.as_str() {
                op_to_capability.insert(text.to_string(), name.clone());
            }
        }
    }
    let task_to_op: BTreeMap<String, String> = coverage_rows
        .iter()
        .map(|row| (get_str(row, "task"), get_str(row, "op")))
        .collect();
    let mut primary: BTreeMap<String, i64> = BTreeMap::new();
    for cluster in get_arr(schedule, "capability_clusters") {
        primary.insert(
            get_str(cluster, "capability"),
            get_i64(get(cluster, "measured"), "R"),
        );
    }
    let mut prerequisites: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in &capability_names {
        let mut prereqs: Vec<String> = get_arr(get(capabilities, name), "prerequisites")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        prereqs.sort();
        prerequisites.insert(name.clone(), prereqs);
    }
    let leverage = get(hypergraph, "leverage");
    let Some(J::Arr(tasks)) = refusals_doc.get("tasks") else {
        return refusal(format!("{} has no tasks", refusals_path.display()));
    };
    if tasks.is_empty() {
        return refusal(format!("{} has no tasks", refusals_path.display()));
    }
    let rules: Vec<J> = get_arr(&refusal_map, "rules").to_vec();
    let mut records: Vec<J> = Vec::new();
    let mut unmapped: Vec<J> = Vec::new();
    let mut seen_tasks: BTreeSet<String> = BTreeSet::new();
    for entry in tasks {
        if !matches!(entry, J::Obj(_)) {
            return refusal(format!("{} tasks must be objects", refusals_path.display()));
        }
        let task = get(entry, "task").as_str().unwrap_or("");
        let stage = get(entry, "stage").as_str().unwrap_or("");
        let reason = get(entry, "reason").as_str();
        if task.trim().is_empty() {
            return refusal(format!("{} has a task with no id", refusals_path.display()));
        }
        if stage.trim().is_empty() {
            return refusal(format!("sealed refusal {} has no stage", py_repr(task)));
        }
        let Some(reason) = reason else {
            return refusal(format!("sealed refusal {} has no reason", py_repr(task)));
        };
        if seen_tasks.contains(task) {
            return refusal(format!(
                "sealed refusal {} appears more than once",
                py_repr(task)
            ));
        }
        seen_tasks.insert(task.to_string());
        let operation = task_to_op.get(task).cloned();
        let rule = match_refusal_rule(stage, reason, &rules);
        let capability: String;
        let basis: String;
        if rule.is_none() {
            capability = UNMAPPED_CAPABILITY.to_string();
            basis = "no declared stage+reason rule matches this refusal".to_string();
            let why = format!(
                "No declared refusal-to-capability rule matches stage {} and this reason pattern; left unmapped rather than guessed.",
                py_repr(stage)
            );
            unmapped.push(jo(vec![
                ("task", s(task)),
                ("stage", s(stage)),
                ("reason", s(reason)),
                ("why", s(&why)),
            ]));
        } else {
            let rule = rule.as_ref().unwrap();
            let rule_id = get_str(rule, "id");
            if get_str(rule, "resolve") == "operation" {
                if operation.is_none() {
                    capability = UNMAPPED_CAPABILITY.to_string();
                    basis = format!(
                        "registry rule {} could not resolve an operation",
                        py_repr(&rule_id)
                    );
                    let why = "The refused task is not present in coverage.csv, so its operation cannot be resolved; left unmapped rather than guessed.".to_string();
                    unmapped.push(jo(vec![
                        ("task", s(task)),
                        ("stage", s(stage)),
                        ("reason", s(reason)),
                        ("why", s(&why)),
                    ]));
                } else {
                    let op = operation.clone().unwrap();
                    if let Some(cap) = op_to_capability.get(&op) {
                        capability = cap.clone();
                        basis = format!(
                            "registry rule {} resolved operation {}, declared as {} in capabilities.json",
                            py_repr(&rule_id),
                            py_repr(&op),
                            py_repr(cap)
                        );
                    } else {
                        capability = UNMAPPED_CAPABILITY.to_string();
                        basis = format!(
                            "registry rule {} resolved operation {}, which is not declared in capabilities.json",
                            py_repr(&rule_id),
                            py_repr(&op)
                        );
                        let why = format!(
                            "Operation {} is not declared in the capability map; left unmapped rather than guessed.",
                            py_repr(&op)
                        );
                        unmapped.push(jo(vec![
                            ("task", s(task)),
                            ("stage", s(stage)),
                            ("reason", s(reason)),
                            ("why", s(&why)),
                        ]));
                    }
                }
            } else {
                capability = get_str(rule, "capability");
                if capabilities.get(&capability).is_none() {
                    return refusal(format!(
                        "refusal map rule {} names undeclared capability {}",
                        py_repr(&rule_id),
                        py_repr(&capability)
                    ));
                }
                basis = format!(
                    "stage+reason rule {} declares {} for stage {}",
                    py_repr(&rule_id),
                    py_repr(&capability),
                    py_repr(stage)
                );
            }
        }
        let reason_pattern = match rule.as_ref() {
            Some(rule) => s(&get_str(rule, "id")),
            None => J::Null,
        };
        records.push(jo(vec![
            ("task", s(task)),
            ("stage", s(stage)),
            (
                "operation",
                operation.clone().map(|v| s(&v)).unwrap_or(J::Null),
            ),
            ("capability", s(&capability)),
            ("reason_pattern", reason_pattern),
            ("mapping_basis", s(&basis)),
            ("reason", s(reason)),
            ("declared_not_measured", J::bool(true)),
        ]));
    }
    let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for record in &records {
        let capability = get_str(record, "capability");
        if capability != UNMAPPED_CAPABILITY {
            grouped
                .entry(capability)
                .or_default()
                .push(get_str(record, "task"));
        }
    }
    let mut gaps = Vec::new();
    for (name, mut members) in grouped {
        if !primary.contains_key(&name) {
            return refusal(format!(
                "refusal graph names capability {} with no cluster",
                py_repr(&name)
            ));
        }
        if leverage.get(&name).is_none() {
            return refusal(format!(
                "refusal graph names capability {} with no leverage",
                py_repr(&name)
            ));
        }
        members.sort();
        gaps.push(jo(vec![
            ("capability", s(&name)),
            ("sealed_refusal_count", ji(members.len() as i64)),
            (
                "sealed_refusals",
                jarr(members.iter().map(|t| s(t)).collect()),
            ),
            ("declared_unsupported_tasks_unlocked", ji(primary[&name])),
            (
                "declared_shared_leverage_tasks",
                get(leverage.get(&name).unwrap(), "shared_leverage_tasks").clone(),
            ),
            (
                "declared_prerequisites",
                jarr(prerequisites[&name].iter().map(|p| s(p)).collect()),
            ),
            ("label", s("declared_not_measured")),
        ]));
    }
    let mapped_count = records
        .iter()
        .filter(|record| get_str(record, "capability") != UNMAPPED_CAPABILITY)
        .count() as i64;
    let unmapped_count = unmapped.len() as i64;
    let accounted_exactly_once =
        mapped_count + unmapped_count == tasks.len() as i64 && tasks.len() == seen_tasks.len();
    if !accounted_exactly_once {
        return refusal("sealed refusals are not accounted for exactly once".to_string());
    }
    let capability_map = get(schedule, "capability_map");
    let scheduler_unsupported = get_i64(get(schedule, "counts"), "unsupported");
    let capability_mapped_tasks = get_i64(capability_map, "mapped_tasks");
    let capability_unmapped_tasks = get_i64(capability_map, "unmapped_tasks");
    let reconciles = capability_mapped_tasks + capability_unmapped_tasks == scheduler_unsupported;
    if !reconciles {
        return refusal(format!(
            "capability map ({} + {}) does not reconcile with the scheduler's unsupported total {}",
            capability_mapped_tasks, capability_unmapped_tasks, scheduler_unsupported
        ));
    }
    let declared_unlocked_total: i64 = gaps
        .iter()
        .map(|gap| get_i64(gap, "declared_unsupported_tasks_unlocked"))
        .sum();
    let coverage_display = coverage_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| DEFAULT_COVERAGE.to_string());
    let capabilities_display = capabilities_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| DEFAULT_CAPABILITIES.to_string());
    let mut inputs = J::Obj(Vec::new());
    for (name, path_buf, display) in [
        (
            "refusal_capabilities",
            refusal_capabilities_path.to_path_buf(),
            refusal_capabilities_path.to_string_lossy().into_owned(),
        ),
        (
            "sealed_refusals",
            refusals_path.to_path_buf(),
            refusals_path.to_string_lossy().into_owned(),
        ),
        (
            "coverage",
            coverage_path
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(DEFAULT_COVERAGE)),
            coverage_display,
        ),
        (
            "capability_map",
            capabilities_path
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(DEFAULT_CAPABILITIES)),
            capabilities_display,
        ),
    ] {
        let bytes = fs::metadata(&path_buf).map(|m| m.len()).unwrap_or(0);
        inputs.insert(
            name,
            jo(vec![
                ("path", s(&display)),
                ("sha256", s(&sha256_file(&path_buf)?)),
                ("bytes", ji(bytes as i64)),
            ]),
        );
    }
    let mut sorted_records = records.clone();
    sorted_records.sort_by(|a, b| get_str(a, "task").cmp(&get_str(b, "task")));
    let mut sorted_unmapped = unmapped.clone();
    sorted_unmapped.sort_by(|a, b| get_str(a, "task").cmp(&get_str(b, "task")));
    let map_obj = jo(vec![
        (
            "path",
            s(&refusal_capabilities_path.to_string_lossy().into_owned()),
        ),
        ("schema", s(&get_str(&refusal_map, "schema"))),
        ("label", s(&get_str(&refusal_map, "label"))),
        ("declared_not_measured", J::bool(true)),
        ("note", s(&get_str(&refusal_map, "note"))),
        ("sources", get(&refusal_map, "sources").clone()),
        ("rules", J::Arr(rules)),
    ]);
    let capabilities_touched = gaps.len() as i64;
    Ok(jo(vec![
        ("schema", s(REFUSAL_GRAPH_SCHEMA)),
        ("label", s(REFUSAL_GRAPH_LABEL)),
        ("declared_not_measured", J::bool(true)),
        ("diagnostics_only", J::bool(true)),
        ("pilot_outcome", s("0/12 (unchanged)")),
        ("note", s("The refusal-to-capability map is DECLARED, NOT MEASURED. It is a reviewable hypothesis about which declared capability would cover a sealed refusal; it is not evidence that implementing that capability closes the refusal. Counts of unsupported tasks are the scheduler's declared primary R, not a prediction of proofs. Diagnostics only; the pilot remains 0/12.")),
        ("command", s(command)),
        ("inputs", inputs),
        ("refusal_map", map_obj),
        ("refusals", jarr(sorted_records)),
        ("capability_gaps", jarr(gaps)),
        ("unmapped_refusals", jarr(sorted_unmapped)),
        (
            "counts",
            jo(vec![
                ("sealed_refusals", ji(tasks.len() as i64)),
                ("mapped_refusals", ji(mapped_count)),
                ("unmapped_refusals", ji(unmapped_count)),
                ("distinct_refusal_tasks", ji(seen_tasks.len() as i64)),
                ("refusals_accounted_exactly_once", J::bool(accounted_exactly_once)),
                ("capabilities_touched", ji(capabilities_touched)),
                ("declared_unlocked_task_total", ji(declared_unlocked_total)),
                ("scheduler_unsupported", ji(scheduler_unsupported)),
                ("capability_mapped_tasks", ji(capability_mapped_tasks)),
                ("capability_unmapped_tasks", ji(capability_unmapped_tasks)),
                (
                    "capability_mapped_plus_unmapped",
                    ji(capability_mapped_tasks + capability_unmapped_tasks),
                ),
                ("reconciles_to_scheduler_unsupported", J::bool(reconciles)),
            ]),
        ),
        (
            "lifecycle_boundary",
            jo(vec![
                ("source", s("dev/assurance_lifecycle/README.md")),
                ("role", s("development model")),
                ("not_a_second_admission_authority", J::bool(true)),
                (
                    "production_admission",
                    s("tools/evidence_dimensions.py and the checker verdict"),
                ),
                ("must_not_be_connected_as_a_competing_source", J::bool(true)),
                ("statement", s("dev/assurance_lifecycle is a development model of the lifecycle, not a second admission authority. Production admission remains tools/evidence_dimensions.py and the checker verdict. It must not be connected as a competing source of assurance truth.")),
            ]),
        ),
    ]))
}

pub fn aggregate_capability_failures(clusters: &mut [J], op_ranking: &[J]) {
    let mut by_op: BTreeMap<String, J> = BTreeMap::new();
    for cluster in op_ranking {
        by_op.insert(get_str(cluster, "op"), cluster.clone());
    }
    for cluster in clusters.iter_mut() {
        let mut events: BTreeMap<String, J> = BTreeMap::new();
        let mut diagnoses: BTreeMap<String, J> = BTreeMap::new();
        let mut edges: BTreeMap<String, J> = BTreeMap::new();
        let mut negative: BTreeMap<String, J> = BTreeMap::new();
        let mut established: BTreeMap<String, J> = BTreeMap::new();
        let ops: Vec<String> = get_arr(cluster, "ops")
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        for op in ops {
            let Some(op_cluster) = by_op.get(&op) else {
                continue;
            };
            let awareness = get(op_cluster, "failure_awareness");
            for item in get_arr(awareness, "events") {
                events.insert(get_str(item, "id"), item.clone());
            }
            for item in get_arr(awareness, "diagnoses") {
                diagnoses.insert(get_str(item, "id"), item.clone());
            }
            for item in get_arr(awareness, "edges") {
                edges.insert(get_str(item, "id"), item.clone());
            }
            for item in get_arr(awareness, "negative_knowledge") {
                negative.insert(get_str(item, "id"), item.clone());
            }
            for item in get_arr(awareness, "established_resolved_by") {
                established.insert(get_str(item, "id"), item.clone());
            }
        }
        let (verdict, statement) = if !established.is_empty() {
            (
                "established_resolution_available",
                "An established resolved_by edge connects recorded events in this capability. That is a recorded mechanism, not a coverage change.",
            )
        } else if !negative.is_empty() {
            (
                "empirical_negative_knowledge_only",
                "Recorded failures in this capability are empirical negative knowledge only. may_exclude_in_its_domain is false: this is not an impossibility, and no capability is removed because of an empirical failure.",
            )
        } else if !events.is_empty() {
            (
                "empirical_events_only",
                "Recorded failure events exist in this capability; none is an impossibility.",
            )
        } else {
            (
                "no_recorded_failure",
                "No failure-store record mentions an operation in this capability.",
            )
        };
        let certified = negative
            .values()
            .filter(|item| item.get("may_exclude_in_its_domain") != Some(&J::Bool(false)))
            .count() as i64;
        let ops_with_events: BTreeSet<String> = events
            .values()
            .filter_map(|item| item.get("event_op").and_then(J::as_str))
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .collect();
        let sorted_values = |map: &BTreeMap<String, J>| -> Vec<J> {
            map.iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Vec<_>>()
                .into_iter()
                .map(|(_, v)| v)
                .collect::<Vec<_>>()
        };
        let mut sorted_events: Vec<(String, J)> = events.into_iter().collect();
        sorted_events.sort_by(|a, b| a.0.cmp(&b.0));
        let mut sorted_diag: Vec<(String, J)> = diagnoses.into_iter().collect();
        sorted_diag.sort_by(|a, b| a.0.cmp(&b.0));
        let mut sorted_edges: Vec<(String, J)> = edges.into_iter().collect();
        sorted_edges.sort_by(|a, b| a.0.cmp(&b.0));
        let mut sorted_neg: Vec<(String, J)> = negative.into_iter().collect();
        sorted_neg.sort_by(|a, b| a.0.cmp(&b.0));
        let mut sorted_est: Vec<(String, J)> = established.into_iter().collect();
        sorted_est.sort_by(|a, b| a.0.cmp(&b.0));
        let _ = sorted_values;
        cluster.insert(
            "failure_awareness",
            jo(vec![
                (
                    "events",
                    jarr(sorted_events.into_iter().map(|(_, v)| v).collect()),
                ),
                (
                    "diagnoses",
                    jarr(sorted_diag.into_iter().map(|(_, v)| v).collect()),
                ),
                (
                    "edges",
                    jarr(sorted_edges.into_iter().map(|(_, v)| v).collect()),
                ),
                (
                    "negative_knowledge",
                    jarr(sorted_neg.into_iter().map(|(_, v)| v).collect()),
                ),
                (
                    "established_resolved_by",
                    jarr(sorted_est.into_iter().map(|(_, v)| v).collect()),
                ),
                ("certified_impossibilities", ji(certified)),
                ("scheduler_inferred_impossibilities", ji(0)),
                (
                    "ops_with_events",
                    jarr(ops_with_events.into_iter().map(|v| s(&v)).collect()),
                ),
                ("verdict", s(verdict)),
                ("statement", s(statement)),
            ]),
        );
    }
}

pub fn annotate_failures(
    clusters: &mut [J],
    index: &J,
    task_index: &BTreeMap<String, J>,
) -> Vec<String> {
    let mut by_op: BTreeMap<String, Vec<J>> = BTreeMap::new();
    let mut unmapped: Vec<String> = Vec::new();
    for event in get_arr(index, "events") {
        let attempt = get_str(event, "attempt");
        let task_id = attempt.split('/').next().unwrap_or("").to_string();
        let row = task_index.get(&task_id);
        let enriched = jo(vec![
            ("id", get(event, "id").clone()),
            ("kind", get(event, "kind").clone()),
            (
                "epistemic_category",
                get(event, "epistemic_category").clone(),
            ),
            ("attempt", get(event, "attempt").clone()),
            ("logical_status", get(event, "logical_status").clone()),
            ("task", s(&task_id)),
            (
                "task_status",
                row.map(|r| get(r, "status").clone()).unwrap_or(J::Null),
            ),
            (
                "event_op",
                row.map(|r| get(r, "op").clone()).unwrap_or(J::Null),
            ),
        ]);
        if let Some(row) = row {
            by_op.entry(get_str(row, "op")).or_default().push(enriched);
        } else {
            unmapped.push(get_str(event, "id"));
        }
    }
    let diagnoses = get_arr(index, "diagnoses");
    let edges = get_arr(index, "edges");
    let negative = get_arr(index, "negative_knowledge");
    for cluster in clusters.iter_mut() {
        let op = get_str(cluster, "op");
        let mut events = by_op.get(&op).cloned().unwrap_or_default();
        events.sort_by(|a, b| get_str(a, "id").cmp(&get_str(b, "id")));
        let event_ids: BTreeSet<String> = events.iter().map(|e| get_str(e, "id")).collect();
        let cluster_diagnoses: Vec<J> = diagnoses
            .iter()
            .filter(|item| {
                item.get("of")
                    .and_then(J::as_str)
                    .map(|of| event_ids.contains(of))
                    .unwrap_or(false)
            })
            .map(|item| {
                jo(vec![
                    ("id", get(item, "id").clone()),
                    ("kind", get(item, "kind").clone()),
                    ("confidence", get(item, "confidence").clone()),
                    ("relation", get(item, "relation").clone()),
                    ("of", get(item, "of").clone()),
                ])
            })
            .collect();
        let cluster_edges: Vec<J> = edges
            .iter()
            .filter(|item| {
                item.get("from")
                    .and_then(J::as_str)
                    .map(|v| event_ids.contains(v))
                    .unwrap_or(false)
                    || item
                        .get("to")
                        .and_then(J::as_str)
                        .map(|v| event_ids.contains(v))
                        .unwrap_or(false)
            })
            .map(|item| {
                jo(vec![
                    ("id", get(item, "id").clone()),
                    ("kind", get(item, "kind").clone()),
                    ("status", get(item, "status").clone()),
                    ("from", get(item, "from").clone()),
                    ("to", get(item, "to").clone()),
                    ("meaning", get(item, "meaning").clone()),
                    (
                        "evidence",
                        item.get("evidence")
                            .cloned()
                            .unwrap_or_else(|| J::Arr(Vec::new())),
                    ),
                ])
            })
            .collect();
        let mut established_resolved_by: Vec<J> = cluster_edges
            .iter()
            .filter(|edge| {
                get_str(edge, "kind") == "resolved_by"
                    && get_str(edge, "status") == "established"
                    && edge
                        .get("from")
                        .and_then(J::as_str)
                        .map(|v| event_ids.contains(v))
                        .unwrap_or(false)
            })
            .cloned()
            .collect();
        established_resolved_by.sort_by(|a, b| get_str(a, "id").cmp(&get_str(b, "id")));
        let cluster_negative: Vec<J> = negative
            .iter()
            .filter(|item| {
                get_arr(item, "events")
                    .iter()
                    .any(|e| e.as_str().map(|id| event_ids.contains(id)).unwrap_or(false))
            })
            .map(|item| {
                jo(vec![
                    ("id", get(item, "id").clone()),
                    ("kind", get(item, "kind").clone()),
                    ("authority", get(item, "authority").clone()),
                    ("statement", get(item, "statement").clone()),
                    ("domain", get(item, "domain").clone()),
                    (
                        "may_exclude_in_its_domain",
                        get(item, "may_exclude_in_its_domain").clone(),
                    ),
                    ("attempts", get(item, "attempts").clone()),
                    ("scheduling_weight", get(item, "scheduling_weight").clone()),
                    (
                        "events",
                        item.get("events")
                            .cloned()
                            .unwrap_or_else(|| J::Arr(Vec::new())),
                    ),
                ])
            })
            .collect();
        let certified = cluster_negative
            .iter()
            .filter(|item| item.get("may_exclude_in_its_domain") != Some(&J::Bool(false)))
            .count() as i64;
        let (verdict, statement) = if !established_resolved_by.is_empty() {
            (
                "established_resolution_available",
                "An established resolved_by edge connects recorded events in this cluster. That is a recorded mechanism, not a coverage change.",
            )
        } else if !cluster_negative.is_empty() {
            (
                "empirical_negative_knowledge_only",
                "Recorded failures are empirical negative knowledge only. may_exclude_in_its_domain is false: this is not an impossibility.",
            )
        } else if !events.is_empty() {
            (
                "empirical_events_only",
                "Recorded failure events exist; none is an impossibility.",
            )
        } else {
            (
                "no_recorded_failure",
                "No failure-store record mentions this cluster.",
            )
        };
        let mut sorted_diag = cluster_diagnoses;
        sorted_diag.sort_by(|a, b| get_str(a, "id").cmp(&get_str(b, "id")));
        let mut sorted_edges = cluster_edges;
        sorted_edges.sort_by(|a, b| get_str(a, "id").cmp(&get_str(b, "id")));
        let mut sorted_neg = cluster_negative;
        sorted_neg.sort_by(|a, b| get_str(a, "id").cmp(&get_str(b, "id")));
        cluster.insert(
            "failure_awareness",
            jo(vec![
                ("events", jarr(events)),
                ("diagnoses", jarr(sorted_diag)),
                ("edges", jarr(sorted_edges)),
                ("negative_knowledge", jarr(sorted_neg)),
                ("established_resolved_by", jarr(established_resolved_by)),
                ("certified_impossibilities", ji(certified)),
                ("scheduler_inferred_impossibilities", ji(0)),
                ("verdict", s(verdict)),
                ("statement", s(statement)),
            ]),
        );
    }
    unmapped.sort();
    unmapped
}

pub fn rank_clusters(
    clusters: &[J],
    priors: &J,
    priors_path: &str,
    spread_provenance: Option<&str>,
) -> Vec<J> {
    let eps = get_f64(get(priors, "eps"), "value");
    let overrides = priors
        .get("overrides")
        .cloned()
        .unwrap_or_else(|| J::Obj(Vec::new()));
    let spread_source = spread_provenance.map(str::to_string).unwrap_or_else(|| {
        format!("measured:{DEFAULT_COVERAGE}:distinct_families x distinct_architectures")
    });
    let prior_value = |kind: &str| -> (f64, String, J) {
        let entry = get(priors, kind);
        (
            get_f64(entry, "value"),
            format!("prior:uncalibrated:{priors_path}#{kind}"),
            entry.clone(),
        )
    };
    let mut out: Vec<J> = clusters.to_vec();
    for cluster in out.iter_mut() {
        let op = get_str(cluster, "op");
        let mut values: BTreeMap<String, f64> = BTreeMap::new();
        let mut provenance: BTreeMap<String, String> = BTreeMap::new();
        let mut sources: Vec<(String, J)> = Vec::new();
        for kind in ["P", "C", "V"] {
            let (default_value, default_source, default_entry) = prior_value(kind);
            let override_entry = overrides.get(kind).and_then(|m| m.get(&op)).cloned();
            if let Some(override_entry) = override_entry {
                let value = get_f64(&override_entry, "value");
                values.insert(kind.to_string(), value);
                provenance.insert(
                    kind.to_string(),
                    format!("prior:uncalibrated:{priors_path}#overrides.{kind}.{op}"),
                );
                sources.push((
                    kind.to_string(),
                    jo(vec![
                        ("value", jf(value)),
                        ("label", s(PRIOR_LABEL)),
                        ("source", get(&override_entry, "source").clone()),
                        ("rationale", get(&override_entry, "rationale").clone()),
                    ]),
                ));
            } else {
                values.insert(kind.to_string(), default_value);
                provenance.insert(kind.to_string(), default_source);
                sources.push((
                    kind.to_string(),
                    jo(vec![
                        ("value", jf(default_value)),
                        ("label", s(PRIOR_LABEL)),
                        ("source", get(&default_entry, "source").clone()),
                        ("rationale", get(&default_entry, "rationale").clone()),
                    ]),
                ));
            }
        }
        let measured = get(cluster, "measured").clone();
        let r = get_i64(&measured, "R");
        let g = get_i64(&measured, "spread_G");
        let p = values["P"];
        let c = values["C"];
        let v = values["V"];
        let score = p * (g as f64) * (r as f64) * v / (c + eps);
        cluster.insert(
            "inputs",
            jo(vec![
                ("P", jf(p)),
                ("G", ji(g)),
                ("R", ji(r)),
                ("V", jf(v)),
                ("C", jf(c)),
                ("eps", jf(eps)),
            ]),
        );
        cluster.insert(
            "provenance",
            jo(vec![
                ("P", s(&provenance["P"])),
                ("G", s(&spread_source)),
                (
                    "R",
                    s(&format!(
                        "measured:{DEFAULT_COVERAGE}:count of status={UNSUPPORTED}"
                    )),
                ),
                ("V", s(&provenance["V"])),
                ("C", s(&provenance["C"])),
                ("eps", s(&format!("prior:uncalibrated:{priors_path}#eps"))),
            ]),
        );
        cluster.insert(
            "labels",
            jo(vec![
                ("P", s(PRIOR_LABEL)),
                ("C", s(PRIOR_LABEL)),
                ("V", s(PRIOR_LABEL)),
                ("eps", s(PRIOR_LABEL)),
                ("G", s("measured")),
                ("R", s("measured")),
            ]),
        );
        cluster.insert("prior_sources", J::Obj(sources));
        cluster.insert(
            "eps_source",
            jo(vec![
                ("value", jf(eps)),
                ("label", s(PRIOR_LABEL)),
                ("source", get(get(priors, "eps"), "source").clone()),
                ("rationale", get(get(priors, "eps"), "rationale").clone()),
            ]),
        );
        cluster.insert("score", jf(round12(score)));
        cluster.insert("score_display", s(&format!("{score:.6}")));
    }
    let mut ranking = out;
    ranking.sort_by(|a, b| {
        let sa = get_f64(a, "score");
        let sb = get_f64(b, "score");
        let ra = get_i64(get(a, "measured"), "R");
        let rb = get_i64(get(b, "measured"), "R");
        let ga = get_i64(get(a, "measured"), "spread_G");
        let gb = get_i64(get(b, "measured"), "spread_G");
        let oa = get_str(a, "op");
        let ob = get_str(b, "op");
        match sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal) {
            std::cmp::Ordering::Equal => (-ra, -ga, oa).cmp(&(-rb, -gb, ob)),
            order => order,
        }
    });
    for (index, cluster) in ranking.iter_mut().enumerate() {
        cluster.insert("rank", ji(index as i64 + 1));
    }
    ranking
}

pub fn mark_rare(ranking: &mut [J], rarity_fraction: f64) -> i64 {
    let mut counts: Vec<i64> = ranking
        .iter()
        .map(|cluster| get_i64(get(cluster, "measured"), "R"))
        .collect();
    counts.sort();
    if counts.is_empty() {
        return 0;
    }
    let raw = (rarity_fraction * counts.len() as f64).ceil() as i64 - 1;
    let index = raw.max(0) as usize;
    let threshold = counts[index.min(counts.len() - 1)];
    for cluster in ranking.iter_mut() {
        let r = get_i64(get(cluster, "measured"), "R");
        cluster.insert("rare", J::bool(r <= threshold));
    }
    threshold
}

pub fn select_shortlist(ranking: &[J], budget: i64, quota_fraction: f64) -> J {
    let budget = budget.min(ranking.len() as i64);
    if budget <= 0 {
        return jo(vec![
            ("shortlist_size", ji(0)),
            ("quota_fraction", jf(quota_fraction)),
            ("quota_slots", ji(0)),
            ("reserved_rare_slots", ji(0)),
            ("quota_satisfied", J::bool(true)),
            ("entries", J::Arr(Vec::new())),
        ]);
    }
    let mut q = (quota_fraction * budget as f64 + 1e-12).floor() as i64;
    if quota_fraction > 0.0 && q == 0 {
        q = 1;
    }
    let base_count = (budget - q).max(0) as usize;
    let base_indices: Vec<usize> = (0..base_count.min(ranking.len())).collect();
    let base_set: BTreeSet<usize> = base_indices.iter().copied().collect();
    let mut reserved: Vec<usize> = Vec::new();
    let mut reserved_set: BTreeSet<usize> = BTreeSet::new();
    for idx in base_count..ranking.len() {
        if reserved.len() as i64 >= q {
            break;
        }
        if get_bool(&ranking[idx], "rare") && !base_set.contains(&idx) {
            reserved.push(idx);
            reserved_set.insert(idx);
        }
    }
    let rare_reserved = reserved.len() as i64;
    for idx in base_count..ranking.len() {
        if (base_indices.len() + reserved.len()) as i64 >= budget {
            break;
        }
        if base_set.contains(&idx) || reserved_set.contains(&idx) {
            continue;
        }
        reserved.push(idx);
        reserved_set.insert(idx);
    }
    let mut entries: Vec<J> = Vec::new();
    for idx in &base_indices {
        let cluster = &ranking[*idx];
        entries.push(jo(vec![
            ("rank", get(cluster, "rank").clone()),
            ("cluster", get(cluster, "cluster").clone()),
            ("score", get(cluster, "score").clone()),
            ("rare", J::bool(get_bool(cluster, "rare"))),
            ("selection_reason", s("score_rank")),
        ]));
    }
    let mut exploration_count = 0i64;
    for idx in &reserved {
        let cluster = &ranking[*idx];
        let mut reason =
            if get_bool(cluster, "rare") && rare_reserved > 0 && reserved_set.contains(idx) {
                "exploration_quota"
            } else {
                "rank_fill"
            };
        if reason == "exploration_quota" && exploration_count >= rare_reserved {
            reason = "rank_fill";
        }
        if reason == "exploration_quota" {
            exploration_count += 1;
        }
        entries.push(jo(vec![
            ("rank", get(cluster, "rank").clone()),
            ("cluster", get(cluster, "cluster").clone()),
            ("score", get(cluster, "score").clone()),
            ("rare", J::bool(get_bool(cluster, "rare"))),
            ("selection_reason", s(reason)),
        ]));
    }
    let rare_in_shortlist = entries
        .iter()
        .filter(|entry| get_bool(entry, "rare"))
        .count() as i64;
    let total_rare = ranking.iter().filter(|item| get_bool(item, "rare")).count() as i64;
    let quota_satisfied = rare_in_shortlist >= q.min(total_rare);
    jo(vec![
        ("shortlist_size", ji(budget)),
        ("quota_fraction", jf(quota_fraction)),
        ("quota_slots", ji(q)),
        ("reserved_rare_slots", ji(rare_reserved)),
        ("rare_in_shortlist", ji(rare_in_shortlist)),
        ("quota_satisfied", J::bool(quota_satisfied)),
        ("entries", jarr(entries)),
    ])
}

fn j_repr(value: &J) -> String {
    value.py_repr()
}

fn j_eq_int(value: &J, expected: i64) -> bool {
    match value {
        J::Int(v) => *v == expected,
        J::UInt(v) => *v as i64 == expected,
        J::Float(v) => *v == expected as f64,
        _ => false,
    }
}

fn crosscheck_counts(
    rows: &[J],
    summary: &J,
    by_op: Option<&BTreeMap<String, BTreeMap<String, i64>>>,
    by_family: Option<&BTreeMap<String, BTreeMap<String, i64>>>,
) -> Result<J, Refusal> {
    let unsupported: Vec<&J> = rows
        .iter()
        .filter(|row| get_str(row, "status") == UNSUPPORTED)
        .collect();
    let total = rows.len() as i64;
    let unsupported_count = unsupported.len() as i64;
    let arm = rows.iter().filter(|r| get_str(r, "arch") == "arm").count() as i64;
    let x86 = rows.iter().filter(|r| get_str(r, "arch") == "x86").count() as i64;
    let arm_unsupported = unsupported
        .iter()
        .filter(|r| get_str(r, "arch") == "arm")
        .count() as i64;
    let x86_unsupported = unsupported
        .iter()
        .filter(|r| get_str(r, "arch") == "x86")
        .count() as i64;
    if !j_eq_int(get(summary, "total"), total) {
        return refusal(format!(
            "coverage-summary total {} != {} rows in coverage.csv",
            j_repr(get(summary, "total")),
            total
        ));
    }
    if !j_eq_int(get(summary, "unsupported"), unsupported_count) {
        return refusal(format!(
            "coverage-summary unsupported {} != {} computed",
            j_repr(get(summary, "unsupported")),
            unsupported_count
        ));
    }
    for (arch, computed) in [("arm", arm_unsupported), ("x86", x86_unsupported)] {
        if let Some(expected) = get(summary, "by_arch")
            .get(arch)
            .and_then(|v| v.get("unsupported"))
        {
            if !expected.is_null() && !j_eq_int(expected, computed) {
                return refusal(format!(
                    "coverage-summary by_arch.{arch}.unsupported {} != {computed} computed",
                    j_repr(expected)
                ));
            }
        }
    }
    let mut op_computed: BTreeMap<String, i64> = BTreeMap::new();
    for row in &unsupported {
        *op_computed.entry(get_str(row, "op")).or_insert(0) += 1;
    }
    if let Some(by_op) = by_op {
        for (op, counts) in by_op {
            let actual = counts.get("unsupported").copied();
            let computed = op_computed.get(op).copied().unwrap_or(0);
            if actual != Some(computed) {
                let actual_repr = match actual {
                    Some(v) => v.to_string(),
                    None => "None".into(),
                };
                return refusal(format!(
                    "coverage-by-op.csv {op} unsupported {actual_repr} != {computed} computed"
                ));
            }
        }
        let nonzero: BTreeSet<String> = by_op
            .iter()
            .filter(|(_, counts)| counts.get("unsupported").copied().unwrap_or(0) > 0)
            .map(|(op, _)| op.clone())
            .collect();
        let computed_set: BTreeSet<String> = op_computed.keys().cloned().collect();
        if nonzero != computed_set {
            return refusal("coverage-by-op.csv op set disagrees with coverage.csv".to_string());
        }
    }
    let mut family_computed: BTreeMap<String, i64> = BTreeMap::new();
    for row in &unsupported {
        *family_computed.entry(get_str(row, "family")).or_insert(0) += 1;
    }
    if let Some(by_family) = by_family {
        for (family, counts) in by_family {
            let actual = counts.get("unsupported").copied();
            let computed = family_computed.get(family).copied().unwrap_or(0);
            if actual != Some(computed) {
                let actual_repr = match actual {
                    Some(v) => v.to_string(),
                    None => "None".into(),
                };
                return refusal(format!(
                    "coverage-by-family.csv {} unsupported {actual_repr} != {computed} computed",
                    py_repr(family)
                ));
            }
        }
        let nonzero: BTreeSet<String> = by_family
            .iter()
            .filter(|(_, counts)| counts.get("unsupported").copied().unwrap_or(0) > 0)
            .map(|(family, _)| family.clone())
            .collect();
        let computed_set: BTreeSet<String> = family_computed.keys().cloned().collect();
        if nonzero != computed_set {
            return refusal(
                "coverage-by-family.csv family set disagrees with coverage.csv".to_string(),
            );
        }
    }
    Ok(jo(vec![
        ("total", ji(total)),
        ("unsupported", ji(unsupported_count)),
        ("arm", ji(arm)),
        ("x86", ji(x86)),
        (
            "by_arch_unsupported",
            jo(vec![
                ("arm", ji(arm_unsupported)),
                ("x86", ji(x86_unsupported)),
            ]),
        ),
    ]))
}

pub struct BuildOptions<'a> {
    pub coverage_path: &'a Path,
    pub summary_path: &'a Path,
    pub by_op_path: &'a Path,
    pub by_family_path: &'a Path,
    pub failures_path: &'a Path,
    pub priors_path: &'a Path,
    pub capabilities_path: Option<&'a Path>,
    pub command: &'a str,
    pub shortlist_size: Option<i64>,
    pub quota_fraction: Option<f64>,
}

pub fn build_schedule(opts: &BuildOptions<'_>) -> Result<J, Refusal> {
    let rows = read_coverage(opts.coverage_path)?;
    let summary = read_json(opts.summary_path)?;
    let by_op = if opts.by_op_path.is_file() {
        Some(read_counts_csv(opts.by_op_path, "op")?)
    } else {
        None
    };
    let by_family = if opts.by_family_path.is_file() {
        Some(read_counts_csv(opts.by_family_path, "family")?)
    } else {
        None
    };
    let crosscheck = crosscheck_counts(&rows, &summary, by_op.as_ref(), by_family.as_ref())?;
    let priors = load_priors(opts.priors_path)?;
    let selection_params = get(&priors, "selection").clone();
    let budget = opts
        .shortlist_size
        .unwrap_or_else(|| get_i64(&selection_params, "shortlist_size"));
    let quota = opts
        .quota_fraction
        .unwrap_or_else(|| get_f64(&selection_params, "quota_fraction"));
    if !(0.0..=1.0).contains(&quota) {
        return refusal("quota_fraction must be in [0, 1]");
    }
    let (failure_index, failure_records) = load_failure_store(opts.failures_path)?;
    let counts = get(&failure_index, "counts").clone();
    let task_index: BTreeMap<String, J> = rows
        .iter()
        .map(|row| (get_str(row, "task"), row.clone()))
        .collect();
    let clusters = build_clusters(&rows)?;
    let priors_display = opts.priors_path.to_string_lossy().into_owned();
    let ranking = rank_clusters(&clusters, &priors, &priors_display, None);
    let mut ranking = ranking;
    let rarity_threshold = mark_rare(&mut ranking, get_f64(&selection_params, "rarity_fraction"));
    let selection = select_shortlist(&ranking, budget, quota);
    let family_subclusters = build_family_subclusters(&rows);
    let unmapped = annotate_failures(&mut ranking, &failure_index, &task_index);
    let mut selection = selection;
    {
        let by_name: BTreeMap<String, J> = ranking
            .iter()
            .map(|cluster| (get_str(cluster, "cluster"), cluster.clone()))
            .collect();
        if let Some(J::Arr(entries)) = selection.get_mut("entries") {
            for entry in entries.iter_mut() {
                let name = get_str(entry, "cluster");
                if let Some(cluster) = by_name.get(&name) {
                    entry.insert(
                        "blocked_tasks",
                        get(cluster, "measured")
                            .get("R")
                            .cloned()
                            .unwrap_or(J::Null),
                    );
                    entry.insert(
                        "spread_G",
                        get(cluster, "measured")
                            .get("spread_G")
                            .cloned()
                            .unwrap_or(J::Null),
                    );
                    entry.insert("inputs", get(cluster, "inputs").clone());
                    entry.insert("provenance", get(cluster, "provenance").clone());
                    entry.insert("labels", get(cluster, "labels").clone());
                }
            }
        }
    }
    let capability_path = opts
        .capabilities_path
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CAPABILITIES));
    let capability_map = load_capabilities(&capability_path)?;
    let (capability_clusters, unmapped_capabilities) =
        build_capability_clusters(&rows, &capability_map)?;
    let capability_spread = format!(
        "measured:{DEFAULT_COVERAGE}:distinct_ops x distinct_families x distinct_architectures"
    );
    let capability_ranking = rank_clusters(
        &capability_clusters,
        &priors,
        &priors_display,
        Some(&capability_spread),
    );
    let mut capability_ranking = capability_ranking;
    let capability_threshold = mark_rare(
        &mut capability_ranking,
        get_f64(&selection_params, "rarity_fraction"),
    );
    let capability_selection = select_shortlist(&capability_ranking, budget, quota);
    aggregate_capability_failures(&mut capability_ranking, &ranking);
    let capability_hypergraph = build_capability_hypergraph(&capability_map, &capability_ranking)?;
    let mut capability_selection = capability_selection;
    {
        let by_name: BTreeMap<String, J> = capability_ranking
            .iter()
            .map(|cluster| (get_str(cluster, "cluster"), cluster.clone()))
            .collect();
        if let Some(J::Arr(entries)) = capability_selection.get_mut("entries") {
            for entry in entries.iter_mut() {
                let name = get_str(entry, "cluster");
                if let Some(cluster) = by_name.get(&name) {
                    let measured = get(cluster, "measured");
                    entry.insert("blocked_tasks", get(measured, "R").clone());
                    entry.insert("distinct_ops", get(measured, "distinct_ops").clone());
                    entry.insert("spread_G", get(measured, "spread_G").clone());
                    entry.insert("inputs", get(cluster, "inputs").clone());
                    entry.insert("provenance", get(cluster, "provenance").clone());
                    entry.insert("labels", get(cluster, "labels").clone());
                }
            }
        }
    }
    let capability_mapped_task_sum: i64 = capability_ranking
        .iter()
        .map(|cluster| get_i64(get(cluster, "measured"), "R"))
        .sum();
    let capability_unmapped_task_sum: i64 = unmapped_capabilities
        .iter()
        .map(|item| get_i64(item, "blocked_tasks"))
        .sum();
    let capability_mapped_op_count: i64 = capability_ranking
        .iter()
        .map(|cluster| get_arr(cluster, "ops").len() as i64)
        .sum();
    let capability_unmapped_op_count = unmapped_capabilities.len() as i64;
    let unsupported_total = get_i64(&crosscheck, "unsupported");
    if capability_mapped_task_sum + capability_unmapped_task_sum != unsupported_total {
        return refusal(format!(
            "capability map accounts for {} tasks but coverage has {} unsupported",
            capability_mapped_task_sum + capability_unmapped_task_sum,
            unsupported_total
        ));
    }
    if capability_mapped_op_count + capability_unmapped_op_count != ranking.len() as i64 {
        return refusal(format!(
            "capability map accounts for {} ops but the op ranking has {}",
            capability_mapped_op_count + capability_unmapped_op_count,
            ranking.len()
        ));
    }
    let events = get_arr(&failure_index, "events").to_vec();
    let links = get_arr(&failure_index, "edges").to_vec();
    let negative = get_arr(&failure_index, "negative_knowledge").to_vec();
    let certified_from_store = counts
        .get("certified_impossibilities")
        .and_then(J::as_i64)
        .unwrap_or(0);
    let certified_from_records = negative
        .iter()
        .filter(|item| item.get("may_exclude_in_its_domain") == Some(&J::Bool(true)))
        .count() as i64;
    if certified_from_store != certified_from_records {
        return refusal(format!(
            "failure index counts.certified_impossibilities={} but records report {}",
            certified_from_store, certified_from_records
        ));
    }
    let clusters_with_events: Vec<J> = ranking
        .iter()
        .filter(|cluster| !get_arr(get(cluster, "failure_awareness"), "events").is_empty())
        .map(|cluster| s(&get_str(cluster, "cluster")))
        .collect();
    let mut inputs = J::Obj(Vec::new());
    for (name, path_buf) in [
        ("coverage", opts.coverage_path.to_path_buf()),
        ("coverage_summary", opts.summary_path.to_path_buf()),
        ("priors", opts.priors_path.to_path_buf()),
        ("capability_map", capability_path.clone()),
        ("failure_index", opts.failures_path.join("index.json")),
    ] {
        let display = path_buf.to_string_lossy().into_owned();
        let bytes = fs::metadata(&path_buf)
            .map(|m| m.len())
            .map_err(|error| Refusal(format!("cannot read {}: {error}", path_buf.display())))?;
        inputs.insert(
            name,
            jo(vec![
                ("path", s(&display)),
                ("sha256", s(&sha256_file(&path_buf)?)),
                ("bytes", ji(bytes as i64)),
            ]),
        );
    }
    for (name, path_buf) in [
        ("coverage_by_op", opts.by_op_path),
        ("coverage_by_family", opts.by_family_path),
    ] {
        if path_buf.is_file() {
            let bytes = fs::metadata(path_buf)
                .map(|m| m.len())
                .map_err(|error| Refusal(format!("cannot read {}: {error}", path_buf.display())))?;
            inputs.insert(
                name,
                jo(vec![
                    ("path", s(&path_buf.to_string_lossy().into_owned())),
                    ("sha256", s(&sha256_file(path_buf)?)),
                    ("bytes", ji(bytes as i64)),
                ]),
            );
        }
    }
    let mut store_bytes: Vec<u8> = Vec::new();
    for record_id in failure_records.keys() {
        store_bytes.extend_from_slice(record_id.as_bytes());
        store_bytes.push(b'\n');
    }
    inputs.insert(
        "failure_store",
        jo(vec![
            (
                "path",
                s(&opts.failures_path.to_string_lossy().into_owned()),
            ),
            ("records", ji(failure_records.len() as i64)),
            ("records_digest", s(&sha256_bytes(&store_bytes))),
        ]),
    );
    let official_accepted = rows
        .iter()
        .filter(|row| get_str(row, "status") == "official_accepted")
        .count() as i64;
    let distinct_architectures: BTreeSet<String> =
        rows.iter().map(|row| get_str(row, "arch")).collect();
    let empty_family_tasks = rows
        .iter()
        .filter(|row| get_str(row, "status") == UNSUPPORTED && get_str(row, "family").is_empty())
        .count() as i64;
    let mut priors_out = jo(vec![
        ("path", s(&priors_display)),
        ("label", s(PRIOR_LABEL)),
        ("uncalibrated", J::bool(true)),
        ("P", get(&priors, "P").clone()),
        ("C", get(&priors, "C").clone()),
        ("V", get(&priors, "V").clone()),
        ("eps", get(&priors, "eps").clone()),
        (
            "overrides",
            priors
                .get("overrides")
                .cloned()
                .unwrap_or_else(|| J::Obj(Vec::new())),
        ),
        ("selection", selection_params.clone()),
    ]);
    let _ = &mut priors_out;
    let counts_out = jo(vec![
        ("coverage_rows", get(&crosscheck, "total").clone()),
        ("unsupported", get(&crosscheck, "unsupported").clone()),
        ("official_accepted", ji(official_accepted)),
        (
            "by_arch",
            jo(vec![
                (
                    "arm",
                    jo(vec![
                        (
                            "unsupported",
                            get(get(&crosscheck, "by_arch_unsupported"), "arm").clone(),
                        ),
                        ("rows", get(&crosscheck, "arm").clone()),
                    ]),
                ),
                (
                    "x86",
                    jo(vec![
                        (
                            "unsupported",
                            get(get(&crosscheck, "by_arch_unsupported"), "x86").clone(),
                        ),
                        ("rows", get(&crosscheck, "x86").clone()),
                    ]),
                ),
            ]),
        ),
        ("unsupported_by_op_clusters", ji(ranking.len() as i64)),
        (
            "unsupported_by_op_family_subclusters",
            ji(family_subclusters.len() as i64),
        ),
        (
            "family_subcluster_task_sum",
            ji(family_subclusters
                .iter()
                .map(|item| get_i64(item, "blocked_tasks"))
                .sum::<i64>()),
        ),
        (
            "cluster_task_sum",
            ji(ranking
                .iter()
                .map(|cluster| get_i64(cluster, "blocked_tasks"))
                .sum::<i64>()),
        ),
        (
            "distinct_architectures",
            ji(distinct_architectures.len() as i64),
        ),
        ("empty_family_tasks", ji(empty_family_tasks)),
    ]);
    let links_established = links
        .iter()
        .filter(|item| get_str(item, "status") == "established")
        .count() as i64;
    let established_resolved_by = links
        .iter()
        .filter(|item| {
            get_str(item, "kind") == "resolved_by" && get_str(item, "status") == "established"
        })
        .count() as i64;
    let failure_summary = jo(vec![
        ("events", ji(events.len() as i64)),
        (
            "diagnoses",
            ji(get_arr(&failure_index, "diagnoses").len() as i64),
        ),
        ("links", ji(links.len() as i64)),
        ("links_established", ji(links_established)),
        ("negative_knowledge", ji(negative.len() as i64)),
        ("established_resolved_by", ji(established_resolved_by)),
        ("certified_impossibilities", ji(certified_from_store)),
        ("scheduler_inferred_impossibilities", ji(0)),
        ("clusters_with_events", jarr(clusters_with_events)),
        (
            "unmapped_events",
            jarr(unmapped.iter().map(|e| s(e)).collect()),
        ),
        ("statement", s("Counts are copied from the failure store index and rechecked against its content-addressed records. Empirical failures are not impossibilities: negative knowledge with may_exclude_in_its_domain=false never excludes a cluster. The scheduler infers zero impossibilities.")),
    ]);
    let rarity = jo(vec![
        (
            "rarity_fraction",
            jf(get_f64(&selection_params, "rarity_fraction")),
        ),
        ("count_threshold", ji(rarity_threshold)),
        (
            "rare_clusters",
            jarr(
                ranking
                    .iter()
                    .filter(|cluster| get_bool(cluster, "rare"))
                    .map(|cluster| s(&get_str(cluster, "cluster")))
                    .collect(),
            ),
        ),
    ]);
    let unmapped_map: Vec<J> = unmapped_capabilities
        .iter()
        .map(|item| {
            jo(vec![
                ("op", get(item, "op").clone()),
                ("reason", get(item, "reason").clone()),
                ("blocked_tasks", get(item, "blocked_tasks").clone()),
            ])
        })
        .collect();
    let capmap_out = jo(vec![
        ("path", s(&capability_path.to_string_lossy().into_owned())),
        ("schema", s(&get_str(&capability_map, "schema"))),
        ("label", s(&get_str(&capability_map, "label"))),
        ("note", s(&get_str(&capability_map, "note"))),
        ("sources", get(&capability_map, "sources").clone()),
        ("capabilities", get(&capability_map, "capabilities").clone()),
        ("unmapped", jarr(unmapped_map)),
        ("mapped_operations", ji(capability_mapped_op_count)),
        ("unmapped_operations", ji(capability_unmapped_op_count)),
        ("mapped_tasks", ji(capability_mapped_task_sum)),
        ("unmapped_tasks", ji(capability_unmapped_task_sum)),
        ("reconciles_to_unsupported", J::bool(true)),
    ]);
    let capability_counts = jo(vec![
        ("capabilities", ji(capability_ranking.len() as i64)),
        ("capability_task_sum", ji(capability_mapped_task_sum)),
        ("unmapped_operation_count", ji(capability_unmapped_op_count)),
        ("unmapped_task_sum", ji(capability_unmapped_task_sum)),
        (
            "total_task_sum",
            ji(capability_mapped_task_sum + capability_unmapped_task_sum),
        ),
        ("unsupported", ji(unsupported_total)),
    ]);
    let capability_rarity = jo(vec![
        (
            "rarity_fraction",
            jf(get_f64(&selection_params, "rarity_fraction")),
        ),
        ("count_threshold", ji(capability_threshold)),
        (
            "rare_capabilities",
            jarr(
                capability_ranking
                    .iter()
                    .filter(|cluster| get_bool(cluster, "rare"))
                    .map(|cluster| s(&get_str(cluster, "cluster")))
                    .collect(),
            ),
        ),
    ]);
    Ok(jo(vec![
        ("schema", s(SCHEMA)),
        ("command", s(opts.command)),
        ("advisory_only", J::bool(true)),
        ("changes_coverage", J::bool(false)),
        ("admits_proofs", J::bool(false)),
        ("formula", s(FORMULA)),
        (
            "labels",
            jo(vec![
                (
                    "measured",
                    jarr(vec![
                        s("G"),
                        s("R"),
                        s("blocked_tasks"),
                        s("family_spread"),
                        s("architecture_spread"),
                    ]),
                ),
                (
                    "uncalibrated_prior",
                    jarr(vec![s("P"), s("C"), s("V"), s("eps")]),
                ),
                (
                    "note",
                    s("No number labelled uncalibrated_prior is a measurement."),
                ),
            ]),
        ),
        ("priors", priors_out),
        ("inputs", inputs),
        ("counts", counts_out),
        ("failure_summary", failure_summary),
        ("rarity", rarity),
        ("selection", selection),
        ("clusters", jarr(ranking)),
        ("family_subclusters", jarr(family_subclusters)),
        ("capability_map", capmap_out),
        ("capability_counts", capability_counts),
        ("capability_rarity", capability_rarity),
        ("capability_selection", capability_selection),
        ("capability_clusters", jarr(capability_ranking)),
        ("capability_hypergraph", capability_hypergraph),
    ]))
}

pub fn canonical_json(schedule: &J) -> Vec<u8> {
    format!("{}\n", schedule.dumps_pretty(2, true, false)).into_bytes()
}

fn py_bool_lower(value: bool) -> String {
    if value {
        "true".into()
    } else {
        "false".into()
    }
}

fn md_cell(text: &str) -> String {
    crate::tools::gov_util::collapse_whitespace(text).replace('|', "\\|")
}

pub fn render_capability_section(schedule: &J, json_path: &Path) -> Vec<String> {
    let capmap = get(schedule, "capability_map");
    let capcounts = get(schedule, "capability_counts");
    let caprarity = get(schedule, "capability_rarity");
    let capselection = get(schedule, "capability_selection");
    let clusters = get_arr(schedule, "capability_clusters");
    let json_display = json_path.to_string_lossy();
    let mut lines: Vec<String> = Vec::new();
    lines.push("## 2b. Capability-level ranking (T11.87.4)".into());
    lines.push(String::new());
    lines.push(format!(
        "The capability map is declared in `{}` (schema `{}`, label `{}`). It groups the unsupported operations into mathematical capabilities. An operation is assigned only where the map records a `source` and `rationale`; an operation whose name does not identify one mathematical capability is listed as `unmapped` with a reason and is not scored. Both rankings are emitted in `{}`.",
        get_str(capmap, "path"),
        get_str(capmap, "schema"),
        get_str(capmap, "label"),
        json_display
    ));
    lines.push(String::new());
    lines.push("| Quantity | Value |".into());
    lines.push("|---|---:|".into());
    lines.push(format!(
        "| Capabilities | {} |",
        get_i64(capcounts, "capabilities")
    ));
    lines.push(format!(
        "| Mapped operations | {} |",
        get_i64(capmap, "mapped_operations")
    ));
    lines.push(format!(
        "| Unmapped operations (explicit) | {} |",
        get_i64(capmap, "unmapped_operations")
    ));
    lines.push(format!(
        "| Mapped tasks | {} |",
        get_i64(capmap, "mapped_tasks")
    ));
    lines.push(format!(
        "| Unmapped tasks | {} |",
        get_i64(capmap, "unmapped_tasks")
    ));
    lines.push(format!(
        "| Total tasks | {} |",
        get_i64(capcounts, "total_task_sum")
    ));
    lines.push(format!(
        "| Unsupported tasks | {} |",
        get_i64(capcounts, "unsupported")
    ));
    lines.push(String::new());
    lines.push(format!(
        "Reconciliation: mapped tasks **{}** + unmapped tasks **{}** = **{}**, equal to the unsupported total **{}** (checked at load time).",
        get_i64(capmap, "mapped_tasks"),
        get_i64(capmap, "unmapped_tasks"),
        get_i64(capcounts, "total_task_sum"),
        get_i64(capcounts, "unsupported")
    ));
    lines.push(String::new());
    lines.push("### Declared capability map".into());
    lines.push(String::new());
    lines.push("| capability | ops | source | rationale |".into());
    lines.push("|---|---|---|---|".into());
    let capabilities = get(capmap, "capabilities");
    let mut names: Vec<String> = match capabilities {
        J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    names.sort();
    for name in names {
        let entry = get(capabilities, &name);
        let ops: Vec<String> = get_arr(entry, "ops")
            .iter()
            .map(|op| format!("`{}`", op.as_str().unwrap_or("")))
            .collect();
        lines.push(format!(
            "| `{}` | {} | {} | {} |",
            name,
            ops.join(", "),
            get_str(entry, "source"),
            get_str(entry, "rationale")
        ));
    }
    for item in get_arr(capmap, "unmapped") {
        lines.push(format!(
            "| `unmapped` | `{}` ({} task(s)) | — | {} |",
            get_str(item, "op"),
            get_i64(item, "blocked_tasks"),
            get_str(item, "reason")
        ));
    }
    lines.push(String::new());
    lines.push("### Top 10 capabilities by score".into());
    lines.push(String::new());
    lines.push("| rank | capability | R | ops | families | archs | G | P | C | V | Score | rare | failure verdict |".into());
    lines.push("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|".into());
    for cluster in clusters.iter().take(10) {
        let measured = get(cluster, "measured");
        let inputs = get(cluster, "inputs");
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            get_i64(cluster, "rank"),
            get_str(cluster, "cluster"),
            get_i64(measured, "R"),
            get_i64(measured, "distinct_ops"),
            get_i64(measured, "family_spread"),
            get_i64(measured, "architecture_spread"),
            get_i64(measured, "spread_G"),
            get(inputs, "P").py_str(),
            get(inputs, "C").py_str(),
            get(inputs, "V").py_str(),
            format!("{:.6}", get_f64(cluster, "score")),
            py_bool_lower(get_bool(cluster, "rare")),
            get_str(get(cluster, "failure_awareness"), "verdict")
        ));
    }
    lines.push(String::new());
    lines.push(format!("`G` at capability level is measured as `distinct_ops x distinct_families x distinct_architectures`; `R` is the blocked task count. `P`, `C`, `V` and `eps` are the same **{}** values used by the operation ranking.", PRIOR_LABEL));
    lines.push(String::new());
    lines.push("### Capability exploration quota".into());
    lines.push(String::new());
    lines.push(format!(
        "The same quota is reused: rare capabilities are those at or below **{}** tasks (the lowest {:.0}% by count; ties included: {} capabilities). The shortlist is **{}** with **{:.0}% = {}** reserved slot(s).",
        get_i64(caprarity, "count_threshold"),
        100.0 * get_f64(caprarity, "rarity_fraction"),
        get_arr(caprarity, "rare_capabilities").len(),
        get_i64(capselection, "shortlist_size"),
        100.0 * get_f64(capselection, "quota_fraction"),
        get_i64(capselection, "quota_slots")
    ));
    lines.push(String::new());
    lines.push(format!(
        "Result: {} rare slot(s) reserved; {} rare capabilities in the shortlist; quota satisfied: **{}**.",
        get_i64(capselection, "reserved_rare_slots"),
        get_i64(capselection, "rare_in_shortlist"),
        py_bool_lower(get_bool(capselection, "quota_satisfied"))
    ));
    lines.push(String::new());
    lines.push("| # | Capability | rank | R | G | score | rare | reason |".into());
    lines.push("|---:|---|---:|---:|---:|---:|---|---|".into());
    for (number, entry) in get_arr(capselection, "entries").iter().enumerate() {
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {:.6} | {} | {} |",
            number + 1,
            get_str(entry, "cluster"),
            get_i64(entry, "rank"),
            get_i64(entry, "blocked_tasks"),
            get_i64(entry, "spread_G"),
            get_f64(entry, "score"),
            py_bool_lower(get_bool(entry, "rare")),
            get_str(entry, "selection_reason")
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "### Full capability ranking (all {} capabilities)",
        clusters.len()
    ));
    lines.push(String::new());
    lines.push("| rank | capability | R | ops | families | architectures | arch_n | G | P | C | V | eps | Score | rare |".into());
    lines.push("|---:|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|".into());
    for cluster in clusters {
        let measured = get(cluster, "measured");
        let inputs = get(cluster, "inputs");
        let archs: Vec<String> = get_arr(measured, "distinct_architectures")
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .collect();
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.6} | {} |",
            get_i64(cluster, "rank"),
            get_str(cluster, "cluster"),
            get_i64(measured, "R"),
            get_i64(measured, "distinct_ops"),
            get_i64(measured, "family_spread"),
            archs.join(", "),
            get_i64(measured, "architecture_spread"),
            get_i64(measured, "spread_G"),
            get(inputs, "P").py_str(),
            get(inputs, "C").py_str(),
            get(inputs, "V").py_str(),
            get(inputs, "eps").py_str(),
            get_f64(cluster, "score"),
            py_bool_lower(get_bool(cluster, "rare"))
        ));
    }
    lines.push(String::new());
    lines.push(format!("Every capability row's `P`, `C`, `V` and `eps` carry the **{}** label. `R`, `distinct_ops`, `family_spread`, `architecture_spread` and `G` are measured from `coverage.csv`. No capability is removed because of an empirical failure; `scheduler_inferred_impossibilities` is 0 for every capability.", PRIOR_LABEL));
    lines.push(String::new());
    lines
}

pub fn render_hypergraph_markdown(hypergraph: &J, json_path: &Path, json_sha: &str) -> String {
    let counts = get(hypergraph, "counts");
    let leverage = get(hypergraph, "leverage");
    let rankings = get(hypergraph, "rankings");
    let json_display = json_path.to_string_lossy();
    let mut lines: Vec<String> = Vec::new();
    lines.push("# XCII.499 — declared capability prerequisite hypergraph".into());
    lines.push(String::new());
    lines.push(format!(
        "- **Generated file.** `{}` and this document are emitted by the scheduler; neither is hand-edited.",
        json_display
    ));
    lines.push(format!(
        "- **Label.** `{}`. The prerequisite edges are **declared**, not measured; this is a hypothesis about what each capability requires, not a causal graph.",
        get_str(hypergraph, "label")
    ));
    lines.push("- **Status.** Advisory only. It changes no coverage, admits no proof, and infers zero impossibilities. The priors in the score ranking remain **uncalibrated**.".into());
    lines.push(String::new());
    lines.push("## Reproduce".into());
    lines.push(String::new());
    lines.push("```".into());
    lines.push("python3 dev/research_scheduler/schedule.py --hypergraph".into());
    lines.push("```".into());
    lines.push(String::new());
    lines.push(format!("Content hash of `{}`:", json_display));
    lines.push(String::new());
    lines.push("```".into());
    lines.push(format!("sha256({}) = {}", json_display, json_sha));
    lines.push("```".into());
    lines.push(String::new());
    lines.push("## 1. Declared prerequisite edges".into());
    lines.push(String::new());
    lines.push(format!(
        "Each edge is a directed declaration: the *dependent* capability requires the *prerequisite* capability. {} edge(s) across {} capabilities; {} capabilit(ies) declare no prerequisite.",
        get_i64(counts, "declared_edges"),
        get_i64(counts, "capabilities"),
        get_arr(counts, "capabilities_without_prerequisites").len()
    ));
    lines.push(String::new());
    lines.push("| prerequisite | dependent | kind |".into());
    lines.push("|---|---|---|".into());
    for edge in get_arr(hypergraph, "edges") {
        lines.push(format!(
            "| `{}` | `{}` | {} |",
            get_str(edge, "prerequisite"),
            get_str(edge, "dependent"),
            get_str(edge, "kind")
        ));
    }
    lines.push(String::new());
    let without: Vec<String> = get_arr(counts, "capabilities_without_prerequisites")
        .iter()
        .map(|name| format!("`{}`", name.as_str().unwrap_or("")))
        .collect();
    lines.push(format!(
        "Capabilities with no declared prerequisite: {}.",
        if without.is_empty() {
            "—".to_string()
        } else {
            without.join(", ")
        }
    ));
    lines.push(String::new());
    lines.push("## 2. Shared leverage per capability".into());
    lines.push(String::new());
    lines.push(format!(
        "Primary `R` is the capability's own blocked task count. *Shared leverage* is every task in the capability and in every capability that requires it directly or transitively through the declared edges. Leverage sets overlap, so they do not sum to a total; the primary task total across capabilities is **{}** (all of them, disjoint).",
        get_i64(counts, "primary_task_total")
    ));
    lines.push(String::new());
    lines.push("| capability | primary R | declared prerequisites | direct dependents | transitive dependents | shared leverage tasks | leverage families | leverage archs |".into());
    lines.push("|---|---:|---|---:|---:|---:|---:|---:|".into());
    let mut rows: Vec<J> = match leverage {
        J::Obj(members) => members.iter().map(|(_, v)| v.clone()).collect(),
        _ => Vec::new(),
    };
    rows.sort_by(|a, b| {
        let ta = -get_i64(a, "shared_leverage_tasks");
        let tb = -get_i64(b, "shared_leverage_tasks");
        (ta, get_str(a, "capability")).cmp(&(tb, get_str(b, "capability")))
    });
    for row in rows {
        let prereqs: Vec<String> = get_arr(&row, "declared_prerequisites")
            .iter()
            .map(|p| format!("`{}`", p.as_str().unwrap_or("")))
            .collect();
        lines.push(format!(
            "| `{}` | {} | {} | {} | {} | {} | {} | {} |",
            get_str(&row, "capability"),
            get_i64(&row, "primary_blocked_tasks"),
            if prereqs.is_empty() {
                "—".to_string()
            } else {
                prereqs.join(", ")
            },
            get_arr(&row, "direct_dependents").len(),
            get_arr(&row, "transitive_dependents").len(),
            get_i64(&row, "shared_leverage_tasks"),
            get_i64(&row, "shared_leverage_distinct_operation_families"),
            get_i64(&row, "shared_leverage_distinct_architectures")
        ));
    }
    lines.push(String::new());
    lines.push("## 3. Primary ranking (existing, unchanged)".into());
    lines.push(String::new());
    lines.push("This is the existing capability ranking by score `S`; the hypergraph does not replace it. It is reproduced here only for comparison.".into());
    lines.push(String::new());
    lines.push("| rank | capability | primary R | score |".into());
    lines.push("|---:|---|---:|---:|".into());
    for entry in get_arr(get(rankings, "primary"), "entries") {
        lines.push(format!(
            "| {} | `{}` | {} | {:.6} |",
            get_i64(entry, "rank"),
            get_str(entry, "capability"),
            get_i64(entry, "primary_blocked_tasks"),
            get_f64(entry, "score")
        ));
    }
    lines.push(String::new());
    lines.push("## 4. Primary count ranking".into());
    lines.push(String::new());
    lines.push("Ordered by the capability's own blocked task count (primary `R`).".into());
    lines.push(String::new());
    lines.push("| rank | capability | primary R |".into());
    lines.push("|---:|---|---:|".into());
    for entry in get_arr(get(rankings, "primary_count"), "entries") {
        lines.push(format!(
            "| {} | `{}` | {} |",
            get_i64(entry, "rank"),
            get_str(entry, "capability"),
            get_i64(entry, "primary_blocked_tasks")
        ));
    }
    lines.push(String::new());
    lines.push("## 5. Shared-leverage ranking (transitive)".into());
    lines.push(String::new());
    lines.push("Ordered by shared-leverage tasks through the declared prerequisite edges. This ranking is labelled separately from the primary ranking.".into());
    lines.push(String::new());
    lines.push(
        "| rank | capability | shared leverage tasks | primary R | transitive dependents |".into(),
    );
    lines.push("|---:|---|---:|---:|---:|".into());
    for entry in get_arr(get(rankings, "shared_leverage"), "entries") {
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} |",
            get_i64(entry, "rank"),
            get_str(entry, "capability"),
            get_i64(entry, "shared_leverage_tasks"),
            get_i64(entry, "primary_blocked_tasks"),
            get_i64(entry, "transitive_dependents")
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "Top shared leverage: `{}` with **{}** tasks (declared, not measured).",
        get(hypergraph, "top_shared_leverage").py_str(),
        get_i64(counts, "top_shared_leverage_tasks")
    ));
    lines.push(String::new());
    lines.push("## 6. Counts".into());
    lines.push(String::new());
    lines.push("| Quantity | Value |".into());
    lines.push("|---|---:|".into());
    lines.push(format!(
        "| Capabilities | {} |",
        get_i64(counts, "capabilities")
    ));
    lines.push(format!(
        "| Declared prerequisite edges | {} |",
        get_i64(counts, "declared_edges")
    ));
    lines.push(format!(
        "| Capabilities without prerequisites | {} |",
        get_arr(counts, "capabilities_without_prerequisites").len()
    ));
    lines.push(format!(
        "| Primary task total | {} |",
        get_i64(counts, "primary_task_total")
    ));
    lines.push(format!(
        "| Top shared-leverage tasks | {} |",
        get_i64(counts, "top_shared_leverage_tasks")
    ));
    lines.push(String::new());
    lines.push("## 7. Boundary".into());
    lines.push(String::new());
    lines.push("The prerequisite map is **declared**, not measured: it is a reviewable hypothesis, not a causal graph, and no experiment establishes an edge. Shared leverage is a property of the declaration, not of the code. The score ranking's `P`, `C`, `V` and `eps` remain **uncalibrated priors**. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.".into());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_refusal_graph_markdown(graph: &J, json_path: &Path, json_sha: &str) -> String {
    let counts = get(graph, "counts");
    let rules = get_arr(get(graph, "refusal_map"), "rules");
    let json_display = json_path.to_string_lossy();
    let mut lines: Vec<String> = Vec::new();
    lines.push("# XCII.508 — sealed refusals in the declared capability dependency graph".into());
    lines.push(String::new());
    lines.push(format!(
        "- **Generated file.** `{}` and this document are emitted by the scheduler; neither is hand-edited.",
        json_display
    ));
    lines.push(format!(
        "- **Label.** `{}`. The refusal-to-capability map is **declared, not measured**: it is a reviewable hypothesis, not evidence that a capability closes a refusal.",
        get_str(get(graph, "refusal_map"), "label")
    ));
    lines.push(format!(
        "- **Status.** Diagnostics only. It changes no coverage, admits no proof and infers zero impossibilities. The pilot remains **{}**.",
        get_str(graph, "pilot_outcome")
    ));
    lines.push(String::new());
    lines.push("## Reproduce".into());
    lines.push(String::new());
    lines.push("```".into());
    let command = get_str(graph, "command");
    lines.push(if command.is_empty() {
        "python3 dev/research_scheduler/schedule.py --refusal-graph".to_string()
    } else {
        command
    });
    lines.push("```".into());
    lines.push(String::new());
    lines.push(format!("Content hash of `{}`:", json_display));
    lines.push(String::new());
    lines.push("```".into());
    lines.push(format!("sha256({}) = {}", json_display, json_sha));
    lines.push("```".into());
    lines.push(String::new());
    lines.push("## 1. Declared refusal-to-capability rules".into());
    lines.push(String::new());
    lines.push("Each rule matches on the refusal's reported `stage` and a fixed set of substrings of its verbatim reason. A registry rule resolves the refused task's operation through `capabilities.json`; an operation not declared there is left `unmapped`, never guessed.".into());
    lines.push(String::new());
    lines.push("| rule | stage | reason contains | mapping | rationale |".into());
    lines.push("|---|---|---|---|---|".into());
    for rule in rules {
        let mapping = if get_str(rule, "resolve") == "operation" {
            "operation -> `capabilities.json`".to_string()
        } else {
            format!("`{}`", get_str(rule, "capability"))
        };
        let tokens: Vec<String> = get_arr(rule, "reason_contains")
            .iter()
            .map(|t| format!("`{}`", t.as_str().unwrap_or("")))
            .collect();
        lines.push(format!(
            "| `{}` | `{}` | {} | {} | {} |",
            get_str(rule, "id"),
            get_str(rule, "stage"),
            tokens.join(", "),
            mapping,
            md_cell(&get_str(rule, "rationale"))
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "## 2. The {} sealed refusals, mapped exactly once",
        get_i64(counts, "sealed_refusals")
    ));
    lines.push(String::new());
    lines.push("| task | stage | capability | mapping basis | reason (verbatim) |".into());
    lines.push("|---|---|---|---|---|".into());
    for record in get_arr(graph, "refusals") {
        let capability = get_str(record, "capability");
        let capability_cell = if capability == UNMAPPED_CAPABILITY {
            "`unmapped`".to_string()
        } else {
            format!("`{capability}`")
        };
        lines.push(format!(
            "| `{}` | `{}` | {} | {} | {} |",
            get_str(record, "task"),
            get_str(record, "stage"),
            capability_cell,
            md_cell(&get_str(record, "mapping_basis")),
            md_cell(&get_str(record, "reason"))
        ));
    }
    lines.push(String::new());
    lines.push("## 3. Per-capability gaps (declared, not measured)".into());
    lines.push(String::new());
    lines.push("*Declared unsupported tasks unlocked* is the scheduler's primary `R` for the capability (its own declared blocked tasks). *Shared leverage* is the count from the declared prerequisite hypergraph and overlaps between capabilities, so leverage sets do not sum to a total.".into());
    lines.push(String::new());
    lines.push("| capability | sealed refusals | declared unsupported tasks unlocked | shared leverage tasks | declared prerequisites |".into());
    lines.push("|---|---:|---:|---:|---|".into());
    for gap in get_arr(graph, "capability_gaps") {
        let prereqs: Vec<String> = get_arr(gap, "declared_prerequisites")
            .iter()
            .map(|p| format!("`{}`", p.as_str().unwrap_or("")))
            .collect();
        lines.push(format!(
            "| `{}` | {} | {} | {} | {} |",
            get_str(gap, "capability"),
            get_i64(gap, "sealed_refusal_count"),
            get_i64(gap, "declared_unsupported_tasks_unlocked"),
            get_i64(gap, "declared_shared_leverage_tasks"),
            if prereqs.is_empty() {
                "—".to_string()
            } else {
                prereqs.join(", ")
            }
        ));
    }
    lines.push(String::new());
    lines.push("## 4. Unmapped refusals".into());
    lines.push(String::new());
    let unmapped_refusals = get_arr(graph, "unmapped_refusals");
    if !unmapped_refusals.is_empty() {
        lines.push("| task | stage | why unmapped |".into());
        lines.push("|---|---|---|".into());
        for item in unmapped_refusals {
            lines.push(format!(
                "| `{}` | `{}` | {} |",
                get_str(item, "task"),
                get_str(item, "stage"),
                md_cell(&get_str(item, "why"))
            ));
        }
    } else {
        lines.push("None. Every sealed refusal resolves to a declared capability; no refusal is guessed and none is left unresolved.".into());
    }
    lines.push(String::new());
    lines.push("## 5. Counts and reconciliation".into());
    lines.push(String::new());
    lines.push("| Quantity | Value |".into());
    lines.push("|---|---:|".into());
    lines.push(format!(
        "| Sealed refusals | {} |",
        get_i64(counts, "sealed_refusals")
    ));
    lines.push(format!(
        "| Mapped refusals | {} |",
        get_i64(counts, "mapped_refusals")
    ));
    lines.push(format!(
        "| Unmapped refusals | {} |",
        get_i64(counts, "unmapped_refusals")
    ));
    lines.push(format!(
        "| Distinct refusal tasks | {} |",
        get_i64(counts, "distinct_refusal_tasks")
    ));
    lines.push(format!(
        "| Accounted exactly once | {} |",
        if get_bool(counts, "refusals_accounted_exactly_once") {
            "yes"
        } else {
            "no"
        }
    ));
    lines.push(format!(
        "| Capabilities touched | {} |",
        get_i64(counts, "capabilities_touched")
    ));
    lines.push(format!(
        "| Declared unlocked task total (disjoint subset) | {} |",
        get_i64(counts, "declared_unlocked_task_total")
    ));
    lines.push(format!(
        "| Scheduler unsupported total | {} |",
        get_i64(counts, "scheduler_unsupported")
    ));
    lines.push(format!(
        "| Capability-mapped tasks | {} |",
        get_i64(counts, "capability_mapped_tasks")
    ));
    lines.push(format!(
        "| Capability-unmapped tasks | {} |",
        get_i64(counts, "capability_unmapped_tasks")
    ));
    lines.push(format!(
        "| Mapped + unmapped | {} |",
        get_i64(counts, "capability_mapped_plus_unmapped")
    ));
    lines.push(format!(
        "| Reconciles to scheduler unsupported | {} |",
        if get_bool(counts, "reconciles_to_scheduler_unsupported") {
            "yes"
        } else {
            "no"
        }
    ));
    lines.push(String::new());
    lines.push(format!(
        "The reconciliation is the scheduler's own declared mapping: {} capability-mapped tasks plus {} unmapped task(s) equal the {} unsupported benchmark tasks. The {} unlocked tasks above are the subset covered by the capabilities the sealed refusals touch; they are not claims that those tasks would be proved.",
        get_i64(counts, "capability_mapped_tasks"),
        get_i64(counts, "capability_unmapped_tasks"),
        get_i64(counts, "scheduler_unsupported"),
        get_i64(counts, "declared_unlocked_task_total")
    ));
    lines.push(String::new());
    let boundary = get(graph, "lifecycle_boundary");
    lines.push("## 6. Lifecycle boundary (T11.90.9)".into());
    lines.push(String::new());
    lines.push(get_str(boundary, "statement"));
    lines.push(String::new());
    lines.push("| boundary | state |".into());
    lines.push("|---|---|".into());
    lines.push("| `dev/assurance_lifecycle` role | development model |".into());
    lines.push(format!(
        "| second admission authority | no (`not_a_second_admission_authority={}`) |",
        py_bool_lower(get_bool(boundary, "not_a_second_admission_authority"))
    ));
    lines.push(format!(
        "| production admission | {} |",
        get_str(boundary, "production_admission")
    ));
    lines.push(format!(
        "| competing source of assurance truth | forbidden (`must_not_be_connected_as_a_competing_source={}`) |",
        py_bool_lower(get_bool(boundary, "must_not_be_connected_as_a_competing_source"))
    ));
    lines.push(String::new());
    lines.push("## 7. Honest label".into());
    lines.push(String::new());
    lines.push("The refusal-to-capability map and every per-capability count here are **declared, not measured**. No experiment establishes that implementing a capability closes a refusal, and no proof is claimed. This is diagnostics only; the sealed pilot remains 0/12. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is changed. No network, cargo or HOL run is involved.".into());
    lines.push(String::new());
    lines.join("\n")
}

pub fn render_markdown(schedule: &J, json_path: &Path, json_sha: &str) -> String {
    let counts = get(schedule, "counts");
    let failure = get(schedule, "failure_summary");
    let rarity = get(schedule, "rarity");
    let selection = get(schedule, "selection");
    let json_display = json_path.to_string_lossy();
    let mut lines: Vec<String> = Vec::new();
    lines.push("# XCII.472 — deterministic research scheduler (T11.81.9 / T11.86.3.3–.5)".into());
    lines.push(String::new());
    lines.push(format!(
        "- **Generated file.** This document and `{}` are emitted by the scheduler; neither is hand-edited.",
        json_display
    ));
    lines.push("- **Status.** Development tool, advisory only. It does **not** change coverage, does **not** admit a proof, and infers **zero** certified impossibilities.".into());
    lines.push("- **Inputs.** Measured coverage CSV and failure store; every prior is labelled **uncalibrated prior**.".into());
    lines.push(String::new());
    lines.push("## Reproduce".into());
    lines.push(String::new());
    lines.push("```".into());
    lines.push(get_str(schedule, "command"));
    lines.push("```".into());
    lines.push(String::new());
    lines.push(format!("Content hash of `{}`:", json_display));
    lines.push(String::new());
    lines.push("```".into());
    lines.push(format!("sha256({}) = {}", json_display, json_sha));
    lines.push("```".into());
    lines.push(String::new());
    lines.push("## 1. Formula and labels".into());
    lines.push(String::new());
    lines.push("```text".into());
    lines.push("S = P * G * R * V / (C + eps)".into());
    lines.push("```".into());
    lines.push(String::new());
    lines.push(format!(
        "`R` is measured (unsupported tasks in the cluster). `G` is measured (`distinct families x distinct architectures`). `P`, `C`, `V` and `eps` are **uncalibrated priors** from `{}`; they are not measurements. Ties break by larger `R`, then larger `G`, then cluster name. No timestamp, randomness or hash-order iteration enters the ranking.",
        get_str(get(schedule, "priors"), "path")
    ));
    lines.push(String::new());
    lines.push("| Prior | Value | Label | Source | Rationale |".into());
    lines.push("|---|---:|---|---|---|".into());
    for name in ["P", "C", "V", "eps"] {
        let entry = get(get(schedule, "priors"), name);
        lines.push(format!(
            "| `{}` | {} | **{}** | {} | {} |",
            name,
            get(entry, "value").py_str(),
            PRIOR_LABEL,
            get_str(entry, "source"),
            get_str(entry, "rationale")
        ));
    }
    lines.push(String::new());
    lines.push("## 2. Measured totals".into());
    lines.push(String::new());
    lines.push("| Quantity | Value | Source |".into());
    lines.push("|---|---:|---|".into());
    lines.push(format!(
        "| Coverage rows | {} | `coverage.csv` |",
        get_i64(counts, "coverage_rows")
    ));
    lines.push(format!(
        "| Unsupported tasks | {} | `coverage.csv` (`status=unsupported`) |",
        get_i64(counts, "unsupported")
    ));
    lines.push(format!(
        "| Official accepted | {} | `coverage.csv` |",
        get_i64(counts, "official_accepted")
    ));
    lines.push(format!(
        "| arm unsupported | {} | `coverage.csv` |",
        get_i64(
            get(counts, "by_arch").get("arm").unwrap_or(&J::Null),
            "unsupported"
        )
    ));
    lines.push(format!(
        "| x86 unsupported | {} | `coverage.csv` |",
        get_i64(
            get(counts, "by_arch").get("x86").unwrap_or(&J::Null),
            "unsupported"
        )
    ));
    lines.push(format!(
        "| op clusters | {} | derived |",
        get_i64(counts, "unsupported_by_op_clusters")
    ));
    lines.push(format!(
        "| (op, family) subclusters | {} | derived; sums to {} tasks |",
        get_i64(counts, "unsupported_by_op_family_subclusters"),
        get_i64(counts, "family_subcluster_task_sum")
    ));
    lines.push(format!(
        "| empty-family unsupported tasks | {} | labelled `{}` |",
        get_i64(counts, "empty_family_tasks"),
        UNASSIGNED_FAMILY
    ));
    lines.push(String::new());
    lines.push(format!(
        "The cluster task sum is **{}**, equal to the unsupported total; `coverage-summary.json` is checked at load time and a mismatch is a refusal.",
        get_i64(counts, "cluster_task_sum")
    ));
    lines.push(String::new());
    lines.extend(render_capability_section(schedule, json_path));
    lines.push("## 3. Exploration quota".into());
    lines.push(String::new());
    lines.push(format!(
        "Rare clusters are those whose measured task count is at or below **{}** (the lowest {:.0}% of clusters by count; ties included: {} clusters). The shortlist size is **{}** and the reserved quota is **{:.0}% = {} slot(s)**. The top {} slots go to the highest score; rare clusters outside that base are then taken in score order, so frequency cannot starve them.",
        get_i64(rarity, "count_threshold"),
        100.0 * get_f64(rarity, "rarity_fraction"),
        get_arr(rarity, "rare_clusters").len(),
        get_i64(selection, "shortlist_size"),
        100.0 * get_f64(selection, "quota_fraction"),
        get_i64(selection, "quota_slots"),
        get_i64(selection, "shortlist_size") - get_i64(selection, "quota_slots")
    ));
    lines.push(String::new());
    lines.push(format!(
        "Result: {} rare slots were reserved; {} rare clusters are in the shortlist; quota satisfied: **{}**.",
        get_i64(selection, "reserved_rare_slots"),
        get_i64(selection, "rare_in_shortlist"),
        py_bool_lower(get_bool(selection, "quota_satisfied"))
    ));
    lines.push(String::new());
    lines.push("### Selected shortlist".into());
    lines.push(String::new());
    lines.push("| # | Cluster | rank | R | G | Score | rare | reason |".into());
    lines.push("|---:|---|---:|---:|---:|---:|---|---|".into());
    for (number, entry) in get_arr(selection, "entries").iter().enumerate() {
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {:.6} | {} | {} |",
            number + 1,
            get_str(entry, "cluster"),
            get_i64(entry, "rank"),
            get_i64(entry, "blocked_tasks"),
            get_i64(entry, "spread_G"),
            get_f64(entry, "score"),
            py_bool_lower(get_bool(entry, "rare")),
            get_str(entry, "selection_reason")
        ));
    }
    lines.push(String::new());
    lines.push("### Top 15 by score".into());
    lines.push(String::new());
    lines.push("| rank | Cluster | R | families | archs | G | P | C | V | Score | rare | failure verdict |".into());
    lines.push("|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|".into());
    for cluster in get_arr(schedule, "clusters").iter().take(15) {
        let inputs = get(cluster, "inputs");
        let measured = get(cluster, "measured");
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {:.6} | {} | {} |",
            get_i64(cluster, "rank"),
            get_str(cluster, "cluster"),
            get_i64(measured, "R"),
            get_i64(measured, "family_spread"),
            get_i64(measured, "architecture_spread"),
            get_i64(measured, "spread_G"),
            get(inputs, "P").py_str(),
            get(inputs, "C").py_str(),
            get(inputs, "V").py_str(),
            get_f64(cluster, "score"),
            py_bool_lower(get_bool(cluster, "rare")),
            get_str(get(cluster, "failure_awareness"), "verdict")
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "## 4. Full ranking (all {} op clusters)",
        get_arr(schedule, "clusters").len()
    ));
    lines.push(String::new());
    lines.push("| rank | Cluster | R | families | architectures | arch_n | G | P | C | V | eps | Score | rare | labels |".into());
    lines.push("|---:|---|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---|---|".into());
    for cluster in get_arr(schedule, "clusters") {
        let measured = get(cluster, "measured");
        let inputs = get(cluster, "inputs");
        let archs: Vec<String> = get_arr(measured, "distinct_architectures")
            .iter()
            .map(|v| v.as_str().unwrap_or("").to_string())
            .collect();
        lines.push(format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.6} | {} | P/C/V/eps **{}**; G/R measured |",
            get_i64(cluster, "rank"),
            get_str(cluster, "cluster"),
            get_i64(measured, "R"),
            get_i64(measured, "family_spread"),
            archs.join(", "),
            get_i64(measured, "architecture_spread"),
            get_i64(measured, "spread_G"),
            get(inputs, "P").py_str(),
            get(inputs, "C").py_str(),
            get(inputs, "V").py_str(),
            get(inputs, "eps").py_str(),
            get_f64(cluster, "score"),
            py_bool_lower(get_bool(cluster, "rare")),
            PRIOR_LABEL
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "The exact family lists and per-family task counts for every op cluster, plus the complete {}-entry `(op, family)` view, are in `{}` under `family_subclusters`; both views sum to {} tasks.",
        get_arr(schedule, "family_subclusters").len(),
        json_display,
        get_i64(counts, "family_subcluster_task_sum")
    ));
    lines.push(String::new());
    lines.push(format!("Every row's `P`, `C`, `V` and `eps` carry the **{}** label; `R` and `G` are measured from `coverage.csv`.", PRIOR_LABEL));
    lines.push(String::new());
    lines.push("## 5. Failure awareness".into());
    lines.push(String::new());
    lines.push(format!(
        "Failure-store counts: {} event(s), {} diagnoses, {} link(s) ({} established), {} negative-knowledge entr(ies). Certified impossibilities: **{}**. Impossibilities inferred by the scheduler: **{}**.",
        get_i64(failure, "events"),
        get_i64(failure, "diagnoses"),
        get_i64(failure, "links"),
        get_i64(failure, "links_established"),
        get_i64(failure, "negative_knowledge"),
        get_i64(failure, "certified_impossibilities"),
        get_i64(failure, "scheduler_inferred_impossibilities")
    ));
    lines.push(String::new());
    lines.push("Empirical negative knowledge with `may_exclude_in_its_domain=false` is preserved as empirical only; it never excludes a cluster and is never phrased as impossibility. Events are matched by the task id before the first `/` in the attempt, so an event about an accepted sibling task is still reported under its op; the event's task status is shown beside it and is never hidden.".into());
    lines.push(String::new());
    let aware: Vec<&J> = get_arr(schedule, "clusters")
        .iter()
        .filter(|cluster| !get_arr(get(cluster, "failure_awareness"), "events").is_empty())
        .collect();
    if !aware.is_empty() {
        lines
            .push("| Cluster | R | events | negative | established resolved_by | verdict |".into());
        lines.push("|---|---:|---:|---:|---:|---|".into());
        for cluster in &aware {
            let item = get(cluster, "failure_awareness");
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} | {} |",
                get_str(cluster, "cluster"),
                get_i64(get(cluster, "measured"), "R"),
                get_arr(item, "events").len(),
                get_arr(item, "negative_knowledge").len(),
                get_arr(item, "established_resolved_by").len(),
                get_str(item, "verdict")
            ));
        }
        lines.push(String::new());
        for cluster in &aware {
            let item = get(cluster, "failure_awareness");
            lines.push(format!("### `{}`", get_str(cluster, "cluster")));
            lines.push(String::new());
            lines.push(get_str(item, "statement"));
            for event in get_arr(item, "events") {
                let id: String = get_str(event, "id").chars().take(16).collect();
                lines.push(format!(
                    "- event `{}` ({}, task status `{}`, logical status `{}`) via `{}`",
                    id,
                    get_str(event, "kind"),
                    get(event, "task_status").py_str(),
                    get(event, "logical_status").py_str(),
                    get_str(event, "attempt")
                ));
            }
            for entry in get_arr(item, "negative_knowledge") {
                let id: String = get_str(entry, "id").chars().take(16).collect();
                lines.push(format!(
                    "- negative knowledge `{}`: {} (authority `{}`, may_exclude={})",
                    id,
                    get_str(entry, "statement"),
                    get_str(entry, "authority"),
                    get(entry, "may_exclude_in_its_domain").py_str()
                ));
            }
            if !get_arr(item, "established_resolved_by").is_empty() {
                let edges: Vec<String> = get_arr(item, "established_resolved_by")
                    .iter()
                    .map(|edge| {
                        let from: String = get_str(edge, "from").chars().take(16).collect();
                        let to: String = get_str(edge, "to").chars().take(16).collect();
                        format!("`{from}` -> `{to}`")
                    })
                    .collect();
                lines.push(format!(
                    "- established `resolved_by` mechanism recorded: {}",
                    edges.join(", ")
                ));
            }
            lines.push(String::new());
        }
    } else {
        lines.push("No failure-store event mentions an unsupported cluster.".into());
        lines.push(String::new());
    }
    lines.push("## 6. Inputs and provenance".into());
    lines.push(String::new());
    lines.push("| Input | sha256 | bytes |".into());
    lines.push("|---|---|---:|".into());
    let mut input_names: Vec<String> = match get(schedule, "inputs") {
        J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    input_names.sort();
    for name in input_names {
        let entry = get(get(schedule, "inputs"), &name);
        if entry.get("sha256").is_some() {
            lines.push(format!(
                "| `{}` | `{}` | {} |",
                name,
                get_str(entry, "sha256"),
                get_i64(entry, "bytes")
            ));
        } else {
            lines.push(format!(
                "| `{}` (records) | `{}` | {} records |",
                name,
                get_str(entry, "records_digest"),
                get_i64(entry, "records")
            ));
        }
    }
    lines.push(String::new());
    lines.push("The failure index is additionally checked against every content-addressed record (file name must equal SHA-256 of its bytes). The `xcii464` 50-variant manifest is not read: it is a generality experiment, not coverage.".into());
    lines.push(String::new());
    lines.push("## 7. Boundary".into());
    lines.push(String::new());
    lines.push("Advisory scheduling output only. No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, evidence or frozen file is read for writes or changed. No network, cargo or HOL run is involved.".into());
    lines.push(String::new());
    lines.join("\n")
}

pub fn top15_text(schedule: &J) -> String {
    let mut lines =
        vec!["rank  cluster            R    fam  arch    G       score  rare  verdict".to_string()];
    for cluster in get_arr(schedule, "clusters").iter().take(15) {
        let measured = get(cluster, "measured");
        lines.push(format!(
            "{:<4}  {:<18} {:<4} {:<4} {:<4} {:<6} {:>10.6}  {:<4}  {}",
            get_i64(cluster, "rank"),
            get_str(cluster, "cluster"),
            get_i64(measured, "R"),
            get_i64(measured, "family_spread"),
            get_i64(measured, "architecture_spread"),
            get_i64(measured, "spread_G"),
            get_f64(cluster, "score"),
            py_bool_lower(get_bool(cluster, "rare")),
            get_str(get(cluster, "failure_awareness"), "verdict")
        ));
    }
    lines.join("\n")
}

pub fn capability_top10_text(schedule: &J) -> String {
    let mut lines = vec![
        "rank  capability                          R    ops  fam  arch    G       score  rare  verdict"
            .to_string(),
    ];
    for cluster in get_arr(schedule, "capability_clusters").iter().take(10) {
        let measured = get(cluster, "measured");
        lines.push(format!(
            "{:<4}  {:<32} {:<4} {:<4} {:<4} {:<4} {:<6} {:>10.6}  {:<4}  {}",
            get_i64(cluster, "rank"),
            get_str(cluster, "cluster"),
            get_i64(measured, "R"),
            get_i64(measured, "distinct_ops"),
            get_i64(measured, "family_spread"),
            get_i64(measured, "architecture_spread"),
            get_i64(measured, "spread_G"),
            get_f64(cluster, "score"),
            py_bool_lower(get_bool(cluster, "rare")),
            get_str(get(cluster, "failure_awareness"), "verdict")
        ));
    }
    lines.join("\n")
}

pub fn hypergraph_text(hypergraph: &J) -> String {
    let mut lines = vec![
        "shared-leverage ranking (declared prerequisites, transitive):".to_string(),
        "rank  capability                          primary  leverage  deps  fam  arch".to_string(),
    ];
    let leverage = get(hypergraph, "leverage");
    for entry in get_arr(
        get(get(hypergraph, "rankings"), "shared_leverage"),
        "entries",
    ) {
        let row = get(leverage, &get_str(entry, "capability"));
        lines.push(format!(
            "{:<4}  {:<32} {:<7}  {:<8}  {:<4}  {:<3}  {:<4}",
            get_i64(entry, "rank"),
            get_str(entry, "capability"),
            get_i64(row, "primary_blocked_tasks"),
            get_i64(row, "shared_leverage_tasks"),
            get_arr(row, "transitive_dependents").len(),
            get_i64(row, "shared_leverage_distinct_operation_families"),
            get_i64(row, "shared_leverage_distinct_architectures"),
        ));
    }
    let top = get_str(hypergraph, "top_shared_leverage");
    lines.push(String::new());
    lines.push(format!(
        "top shared leverage: {} ({} tasks, {} transitive dependents); declared prerequisite map, not measured",
        top,
        get_i64(get(hypergraph, "counts"), "top_shared_leverage_tasks"),
        get_arr(get(leverage, &top), "transitive_dependents").len()
    ));
    lines.push(format!(
        "primary ranking (score S) is unchanged and labelled separately; declared edges={}",
        get_i64(get(hypergraph, "counts"), "declared_edges")
    ));
    lines.join("\n")
}

fn shlex_quote(text: &str) -> String {
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c))
    {
        return text.to_string();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn arg_value(argv: &[String], index: &mut usize, name: &str) -> Result<String, i32> {
    *index += 1;
    if *index >= argv.len() {
        eprintln!("schedule: error: argument {name}: expected one argument");
        return Err(2);
    }
    Ok(argv[*index].clone())
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut coverage = DEFAULT_COVERAGE.to_string();
    let mut summary = DEFAULT_SUMMARY.to_string();
    let mut by_op = DEFAULT_BY_OP.to_string();
    let mut by_family = DEFAULT_BY_FAMILY.to_string();
    let mut failures = DEFAULT_FAILURES.to_string();
    let mut priors = DEFAULT_PRIORS.to_string();
    let mut capabilities = DEFAULT_CAPABILITIES.to_string();
    let mut out = DEFAULT_OUT.to_string();
    let mut markdown = DEFAULT_MARKDOWN.to_string();
    let mut shortlist: Option<i64> = None;
    let mut quota: Option<f64> = None;
    let mut hypergraph_flag = false;
    let mut hypergraph_out = DEFAULT_HYPERGRAPH_OUT.to_string();
    let mut hypergraph_markdown = DEFAULT_HYPERGRAPH_MARKDOWN.to_string();
    let mut refusal_graph_flag = false;
    let mut refusal_only = false;
    let mut refusal_capabilities = DEFAULT_REFUSAL_CAPABILITIES.to_string();
    let mut sealed_refusals = DEFAULT_SEALED_REFUSALS.to_string();
    let mut refusal_graph_out = DEFAULT_REFUSAL_GRAPH_OUT.to_string();
    let mut refusal_graph_markdown = DEFAULT_REFUSAL_GRAPH_MARKDOWN.to_string();
    let mut write_aggregates = false;
    let mut index = 0usize;
    while index < argv.len() {
        let token = argv[index].clone();
        let (key, inline) = match token.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k.to_string(), Some(v.to_string())),
            _ => (token.clone(), None),
        };
        let mut value = |name: &str, index: &mut usize| -> Result<String, i32> {
            if let Some(v) = &inline {
                Ok(v.clone())
            } else {
                arg_value(argv, index, name)
            }
        };
        match key.as_str() {
            "--coverage" => match value("--coverage", &mut index) {
                Ok(v) => coverage = v,
                Err(c) => return c,
            },
            "--summary" => match value("--summary", &mut index) {
                Ok(v) => summary = v,
                Err(c) => return c,
            },
            "--by-op" => match value("--by-op", &mut index) {
                Ok(v) => by_op = v,
                Err(c) => return c,
            },
            "--by-family" => match value("--by-family", &mut index) {
                Ok(v) => by_family = v,
                Err(c) => return c,
            },
            "--failures" => match value("--failures", &mut index) {
                Ok(v) => failures = v,
                Err(c) => return c,
            },
            "--priors" => match value("--priors", &mut index) {
                Ok(v) => priors = v,
                Err(c) => return c,
            },
            "--capabilities" => match value("--capabilities", &mut index) {
                Ok(v) => capabilities = v,
                Err(c) => return c,
            },
            "--out" => match value("--out", &mut index) {
                Ok(v) => out = v,
                Err(c) => return c,
            },
            "--markdown" => match value("--markdown", &mut index) {
                Ok(v) => markdown = v,
                Err(c) => return c,
            },
            "--shortlist" => match value("--shortlist", &mut index) {
                Ok(v) => match v.parse::<i64>() {
                    Ok(n) => shortlist = Some(n),
                    Err(_) => {
                        eprintln!("schedule: error: argument --shortlist: invalid int value: {v}");
                        return 2;
                    }
                },
                Err(c) => return c,
            },
            "--quota" => match value("--quota", &mut index) {
                Ok(v) => match v.parse::<f64>() {
                    Ok(n) => quota = Some(n),
                    Err(_) => {
                        eprintln!("schedule: error: argument --quota: invalid float value: {v}");
                        return 2;
                    }
                },
                Err(c) => return c,
            },
            "--hypergraph" => hypergraph_flag = true,
            "--hypergraph-out" => match value("--hypergraph-out", &mut index) {
                Ok(v) => hypergraph_out = v,
                Err(c) => return c,
            },
            "--hypergraph-markdown" => match value("--hypergraph-markdown", &mut index) {
                Ok(v) => hypergraph_markdown = v,
                Err(c) => return c,
            },
            "--refusal-graph" => refusal_graph_flag = true,
            "--refusal-only" => refusal_only = true,
            "--write-derived-aggregates" => write_aggregates = true,
            "--refusal-capabilities" => match value("--refusal-capabilities", &mut index) {
                Ok(v) => refusal_capabilities = v,
                Err(c) => return c,
            },
            "--sealed-refusals" => match value("--sealed-refusals", &mut index) {
                Ok(v) => sealed_refusals = v,
                Err(c) => return c,
            },
            "--refusal-graph-out" => match value("--refusal-graph-out", &mut index) {
                Ok(v) => refusal_graph_out = v,
                Err(c) => return c,
            },
            "--refusal-graph-markdown" => match value("--refusal-graph-markdown", &mut index) {
                Ok(v) => refusal_graph_markdown = v,
                Err(c) => return c,
            },
            "-h" | "--help" => {
                println!("usage: schedule.py [--coverage PATH] ...");
                return 0;
            }
            other => {
                eprintln!("schedule: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        index += 1;
    }
    if write_aggregates {
        return match write_derived_aggregates(
            Path::new(&coverage),
            Path::new(&by_op),
            Path::new(&by_family),
        ) {
            Ok(()) => {
                println!(
                    "schedule: wrote derived aggregates {by_op} and {by_family} from {coverage}"
                );
                0
            }
            Err(error) => {
                eprintln!("schedule: refused: {error}");
                2
            }
        };
    }
    let mut command_parts = vec!["dev/research_scheduler/schedule.py".to_string()];
    command_parts.extend(argv.iter().cloned());
    let command = format!(
        "python3 {}",
        command_parts
            .iter()
            .map(|part| shlex_quote(part))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let build = build_schedule(&BuildOptions {
        coverage_path: Path::new(&coverage),
        summary_path: Path::new(&summary),
        by_op_path: Path::new(&by_op),
        by_family_path: Path::new(&by_family),
        failures_path: Path::new(&failures),
        priors_path: Path::new(&priors),
        capabilities_path: Some(Path::new(&capabilities)),
        command: &command,
        shortlist_size: shortlist,
        quota_fraction: quota,
    });
    let schedule = match build {
        Ok(schedule) => schedule,
        Err(error) => {
            eprintln!("schedule: refused: {error}");
            return 2;
        }
    };
    let out_path = PathBuf::from(&out);
    let markdown_path = PathBuf::from(&markdown);
    let hypergraph_out_path = PathBuf::from(&hypergraph_out);
    let hypergraph_markdown_path = PathBuf::from(&hypergraph_markdown);
    let refusal_graph_out_path = PathBuf::from(&refusal_graph_out);
    let refusal_graph_markdown_path = PathBuf::from(&refusal_graph_markdown);
    let mut json_sha = String::new();
    let mut hypergraph_json_sha = String::new();
    let mut refusal_graph_json_sha = String::new();
    if !refusal_only {
        if let Some(parent) = out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Some(parent) = markdown_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let payload = canonical_json(&schedule);
        if let Err(error) = fs::write(&out_path, &payload) {
            eprintln!(
                "schedule: refused: cannot write {}: {error}",
                out_path.display()
            );
            return 2;
        }
        json_sha = sha256_bytes(&payload);
        let md_text = render_markdown(&schedule, &out_path, &json_sha);
        if let Err(error) = fs::write(&markdown_path, md_text) {
            eprintln!(
                "schedule: refused: cannot write {}: {error}",
                markdown_path.display()
            );
            return 2;
        }
        if hypergraph_flag {
            let hypergraph = get(&schedule, "capability_hypergraph").clone();
            if let Some(parent) = hypergraph_out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if let Some(parent) = hypergraph_markdown_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let hypergraph_payload = canonical_json(&hypergraph);
            if let Err(error) = fs::write(&hypergraph_out_path, &hypergraph_payload) {
                eprintln!(
                    "schedule: refused: cannot write {}: {error}",
                    hypergraph_out_path.display()
                );
                return 2;
            }
            hypergraph_json_sha = sha256_bytes(&hypergraph_payload);
            let text =
                render_hypergraph_markdown(&hypergraph, &hypergraph_out_path, &hypergraph_json_sha);
            if let Err(error) = fs::write(&hypergraph_markdown_path, text) {
                eprintln!(
                    "schedule: refused: cannot write {}: {error}",
                    hypergraph_markdown_path.display()
                );
                return 2;
            }
        }
    }
    let mut refusal_graph_value: Option<J> = None;
    if refusal_graph_flag {
        let refusal_rows = match read_coverage(Path::new(&coverage)) {
            Ok(rows) => rows,
            Err(error) => {
                eprintln!("schedule: refused: {error}");
                return 2;
            }
        };
        let graph_command = if command.contains("--refusal-graph") {
            command.clone()
        } else {
            format!("{command} --refusal-graph")
        };
        let graph = build_refusal_graph(
            Path::new(&sealed_refusals),
            Path::new(&refusal_capabilities),
            &schedule,
            &refusal_rows,
            &graph_command,
            Some(Path::new(&coverage)),
            Some(Path::new(&capabilities)),
        );
        let graph = match graph {
            Ok(graph) => graph,
            Err(error) => {
                eprintln!("schedule: refused: {error}");
                return 2;
            }
        };
        if let Some(parent) = refusal_graph_out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Some(parent) = refusal_graph_markdown_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let refusal_payload = canonical_json(&graph);
        if let Err(error) = fs::write(&refusal_graph_out_path, &refusal_payload) {
            eprintln!(
                "schedule: refused: cannot write {}: {error}",
                refusal_graph_out_path.display()
            );
            return 2;
        }
        refusal_graph_json_sha = sha256_bytes(&refusal_payload);
        let text =
            render_refusal_graph_markdown(&graph, &refusal_graph_out_path, &refusal_graph_json_sha);
        if let Err(error) = fs::write(&refusal_graph_markdown_path, text) {
            eprintln!(
                "schedule: refused: cannot write {}: {error}",
                refusal_graph_markdown_path.display()
            );
            return 2;
        }
        refusal_graph_value = Some(graph);
    }
    if !refusal_only {
        println!("capability ranking (top 10):");
        println!("{}", capability_top10_text(&schedule));
        println!();
        println!("operation ranking (top 15):");
        println!("{}", top15_text(&schedule));
        println!();
        let counts = get(&schedule, "counts");
        println!(
            "totals: rows={} unsupported={} arm={} x86={} op_clusters={} (op,family)_subclusters={}",
            get_i64(counts, "coverage_rows"),
            get_i64(counts, "unsupported"),
            get_i64(get(get(counts, "by_arch"), "arm"), "unsupported"),
            get_i64(get(get(counts, "by_arch"), "x86"), "unsupported"),
            get_i64(counts, "unsupported_by_op_clusters"),
            get_i64(counts, "unsupported_by_op_family_subclusters")
        );
        let capcounts = get(&schedule, "capability_counts");
        let capmap = get(&schedule, "capability_map");
        println!(
            "capability totals: capabilities={} mapped_ops={} unmapped_ops={} mapped_tasks={} unmapped_tasks={} total={} unsupported={}",
            get_i64(capcounts, "capabilities"),
            get_i64(capmap, "mapped_operations"),
            get_i64(capmap, "unmapped_operations"),
            get_i64(capmap, "mapped_tasks"),
            get_i64(capmap, "unmapped_tasks"),
            get_i64(capcounts, "total_task_sum"),
            get_i64(capcounts, "unsupported")
        );
        let selection = get(&schedule, "selection");
        println!(
            "selection: shortlist={} quota_slots={} reserved_rare={} rare_in_shortlist={} satisfied={}",
            get_i64(selection, "shortlist_size"),
            get_i64(selection, "quota_slots"),
            get_i64(selection, "reserved_rare_slots"),
            get_i64(selection, "rare_in_shortlist"),
            get(selection, "quota_satisfied").py_str()
        );
        let failure = get(&schedule, "failure_summary");
        println!(
            "failure store: events={} links_established={} negative={} certified_impossibilities={} inferred={}",
            get_i64(failure, "events"),
            get_i64(failure, "links_established"),
            get_i64(failure, "negative_knowledge"),
            get_i64(failure, "certified_impossibilities"),
            get_i64(failure, "scheduler_inferred_impossibilities")
        );
        println!("wrote {}", out);
        println!("sha256({}) = {}", out, json_sha);
        println!("wrote {}", markdown);
        if hypergraph_flag {
            println!();
            println!(
                "{}",
                hypergraph_text(get(&schedule, "capability_hypergraph"))
            );
            println!("wrote {}", hypergraph_out);
            println!("sha256({}) = {}", hypergraph_out, hypergraph_json_sha);
            println!("wrote {}", hypergraph_markdown);
        }
    }
    if let Some(graph) = &refusal_graph_value {
        println!();
        let counts = get(graph, "counts");
        println!(
            "sealed refusal graph: refusals={} mapped={} unmapped={} capabilities_touched={}",
            get_i64(counts, "sealed_refusals"),
            get_i64(counts, "mapped_refusals"),
            get_i64(counts, "unmapped_refusals"),
            get_i64(counts, "capabilities_touched")
        );
        println!(
            "reconcile: unsupported={} mapped={} unmapped={} accounted_exactly_once={} reconciles={}",
            get_i64(counts, "scheduler_unsupported"),
            get_i64(counts, "capability_mapped_tasks"),
            get_i64(counts, "capability_unmapped_tasks"),
            get(counts, "refusals_accounted_exactly_once").py_str(),
            get(counts, "reconciles_to_scheduler_unsupported").py_str()
        );
        for gap in get_arr(graph, "capability_gaps") {
            println!(
                "  {:<42} refusals={} declared_unlocked={} shared_leverage={}",
                get_str(gap, "capability"),
                get_i64(gap, "sealed_refusal_count"),
                get_i64(gap, "declared_unsupported_tasks_unlocked"),
                get_i64(gap, "declared_shared_leverage_tasks")
            );
        }
        println!("wrote {}", refusal_graph_out);
        println!("sha256({}) = {}", refusal_graph_out, refusal_graph_json_sha);
        println!("wrote {}", refusal_graph_markdown);
    }
    0
}
