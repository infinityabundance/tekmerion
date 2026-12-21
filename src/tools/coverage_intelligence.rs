//! Read-only coverage grouping and opportunity intelligence (T11.133.9).
//! **Not on the verdict path.**
//!
//! Arithmetic-family grouping uses the documented op->family mapping from
//! `src/bin/axis_a_families.rs` joined with committed `research/axis-a/families.csv`
//! metadata. Obstruction grouping uses committed failure records and committed
//! frontier refusal/diagnostic classification fields where available; rows with
//! no committed classification are reported as `(ungrouped)` with a reason.
//! Nothing is fabricated.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::tools::coverage::{self, CoverageRow};
use crate::tools::failure_explain;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const ARITHMETIC_FAMILY_GROUPING_NOTE: &str = "arithmetic-family groups each matched coverage.csv row by its op using the documented VERBS mapping in src/bin/axis_a_families.rs (the same mapping used to build research/axis-a/families.csv), joined to families.csv metadata where present; counts are computed over the matched rows only";
pub const OBSTRUCTION_GROUPING_NOTE: &str = "obstruction groups matched coverage.csv rows by a committed obstruction/refusal classification when one is recorded for that task (research/failures records with a literal task mention, or research/axis-a/coverage-frontier.json obligations[].refusal_overlay / diagnostic_evidence); coverage.csv itself has no obstruction column, so unclassified rows are reported as (ungrouped) with a reason";

/// Documented longest-verb-first mapping mirrored from
/// `src/bin/axis_a_families.rs` (`VERBS`). Kept in the same order so
/// `montmul` is not bucketed as `mul` and `optneg` is not `neg`.
const VERBS: &[(&str, &str)] = &[
    ("montsqr", "bignum/montsqr"),
    ("montmul", "bignum/montmul"),
    ("montinv", "bignum/montinv"),
    ("montredc", "bignum/montredc"),
    ("montifier", "bignum/montifier"),
    ("emontredc", "bignum/redc"),
    ("demont", "bignum/demont"),
    ("deamont", "bignum/demont"),
    ("tomont", "bignum/tomont"),
    ("amontsqr", "bignum/montsqr"),
    ("amontmul", "bignum/montmul"),
    ("amontredc", "bignum/redc"),
    ("amontifier", "bignum/tomont"),
    ("negmodinv", "bignum/inv"),
    ("modinv", "bignum/inv"),
    ("modexp", "bignum/modexp"),
    ("modoptneg", "bignum/mod"),
    ("modsub", "bignum/mod"),
    ("modadd", "bignum/mod"),
    ("moddouble", "bignum/mod"),
    ("modifier", "bignum/mod"),
    ("mod", "bignum/mod"),
    ("invsqrt", "bignum/invsqrt"),
    ("sqrt", "bignum/sqrt"),
    ("inv", "bignum/inv"),
    ("ksqr", "bignum/sqr"),
    ("kmul", "bignum/mul"),
    ("cmul", "bignum/cmul"),
    ("madd", "bignum/mul"),
    ("muladd10", "bignum/mul"),
    ("muladd", "bignum/mul"),
    ("sqr", "bignum/sqr"),
    ("mul", "bignum/mul"),
    ("optsubadd", "bignum/opt-arith"),
    ("optsub", "bignum/opt-arith"),
    ("optadd", "bignum/opt-arith"),
    ("optneg", "bignum/conditional"),
    ("cmnegadd", "bignum/cm"),
    ("cmadd", "bignum/cm"),
    ("cmod", "bignum/cm"),
    ("add", "bignum/add"),
    ("sub", "bignum/sub"),
    ("neg", "bignum/neg"),
    ("double", "bignum/double"),
    ("half", "bignum/half"),
    ("triple", "bignum/triple"),
    ("littleendian", "bignum/byte-order"),
    ("bigendian", "bignum/byte-order"),
    ("fromlebytes", "bignum/byte-order"),
    ("tolebytes", "bignum/byte-order"),
    ("normalize", "bignum/normalize"),
    ("digit", "bignum/digit"),
    ("digitsize", "bignum/digit"),
    ("divmod10", "bignum/divide"),
    ("cdiv", "bignum/divide"),
    ("bitfield", "bignum/bitfield"),
    ("bitsize", "bignum/bits"),
    ("iszero", "bignum/predicate"),
    ("nonzero", "bignum/predicate"),
    ("coprime", "bignum/predicate"),
    ("even", "bignum/predicate"),
    ("odd", "bignum/predicate"),
    ("pow2", "bignum/bits"),
    ("shr", "bignum/bits"),
    ("shl", "bignum/bits"),
    ("copy", "bignum/copy"),
    ("mux16", "bignum/select"),
    ("mux", "bignum/select"),
    ("lt", "bignum/compare"),
    ("le", "bignum/compare"),
    ("gt", "bignum/compare"),
    ("ge", "bignum/compare"),
    ("eq", "bignum/compare"),
    ("cld", "bignum/bits"),
    ("clz", "bignum/bits"),
    ("ctd", "bignum/bits"),
    ("ctz", "bignum/bits"),
    ("of", "bignum/predicate"),
];

fn curve_prefix(op: &str) -> Option<&'static str> {
    for prefix in [
        "edwards25519",
        "curve25519",
        "secp256k1",
        "p256",
        "p384",
        "p521",
        "sm2",
        "mlkem",
        "mldsa",
        "word",
    ] {
        if op == prefix || op.starts_with(&format!("{prefix}_")) {
            return Some(prefix);
        }
    }
    None
}

/// Map a coverage.csv `op` value to its arithmetic family. Returns
/// `"(unclassified)"` when no documented verb matches; never invents a family.
pub fn arithmetic_family_for_op(op: &str) -> String {
    let lower = op.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return "(unclassified)".to_string();
    }
    if let Some(prefix) = curve_prefix(&lower) {
        return format!("curve/{prefix}");
    }
    if lower == "aes" {
        return "aes".to_string();
    }
    if lower == "sha3" {
        return "sha3".to_string();
    }
    if lower == "common" {
        return "common".to_string();
    }
    for (verb, family) in VERBS {
        if lower.starts_with(verb) {
            let boundary =
                lower.len() == verb.len() || lower.as_bytes().get(verb.len()) == Some(&b'_');
            if boundary {
                return (*family).to_string();
            }
        }
    }
    "(unclassified)".to_string()
}

fn load_family_metadata(repo: &Path) -> (BTreeMap<String, BTreeMap<String, Json>>, Option<String>) {
    let path = repo.join("research/axis-a/families.csv");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            return (
                BTreeMap::new(),
                Some(format!("families.csv unavailable: {error}")),
            )
        }
    };
    let table = match coverage::parse_csv(&text) {
        Ok(table) => table,
        Err(error) => {
            return (
                BTreeMap::new(),
                Some(format!("families.csv parse error: {error}")),
            )
        }
    };
    let Some(header) = table.first() else {
        return (BTreeMap::new(), Some("families.csv is empty".to_string()));
    };
    let mut out = BTreeMap::new();
    for row in table.iter().skip(1) {
        if row.len() == 1 && row[0].trim().is_empty() {
            continue;
        }
        if row.len() < header.len() {
            continue;
        }
        let mut map = BTreeMap::new();
        for (index, column) in header.iter().enumerate() {
            let value = if index + 1 == header.len() && row.len() > header.len() {
                row[index..].join(",")
            } else {
                row[index].clone()
            };
            map.insert(column.clone(), Json::Str(value));
        }
        if let Some(name) = map.get("family").and_then(Json::as_str) {
            if !name.trim().is_empty() {
                out.insert(name.trim().to_string(), map);
            }
        }
    }
    (out, None)
}

fn section_entry(
    name: &str,
    classification_kind: &str,
    basis: &str,
    label: &str,
    tasks: &[String],
) -> Json {
    let mut map = BTreeMap::new();
    map.insert("name".into(), Json::Str(name.to_string()));
    map.insert(
        "classification_kind".into(),
        Json::Str(classification_kind.to_string()),
    );
    map.insert("basis".into(), Json::Str(basis.to_string()));
    map.insert("label".into(), Json::Str(label.to_string()));
    map.insert("count".into(), Json::Num(tasks.len() as f64));
    let shown: Vec<Json> = tasks.iter().take(10).cloned().map(Json::Str).collect();
    map.insert("tasks".into(), Json::Arr(shown));
    map.insert(
        "tasks_omitted".into(),
        Json::Num(tasks.len().saturating_sub(10) as f64),
    );
    Json::Obj(map)
}

fn build_arithmetic_grouping(
    repo: &Path,
    matched: &[&CoverageRow],
    out: &mut BTreeMap<String, Json>,
) {
    let (metadata, metadata_error) = load_family_metadata(repo);
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut accepted: BTreeMap<String, u64> = BTreeMap::new();
    let mut unsupported: BTreeMap<String, u64> = BTreeMap::new();
    let mut unclassified_ops: BTreeSet<String> = BTreeSet::new();
    for row in matched {
        let family = arithmetic_family_for_op(&row.op);
        if family == "(unclassified)" {
            unclassified_ops.insert(row.op.clone());
        }
        groups
            .entry(family.clone())
            .or_default()
            .push(row.task.clone());
        if row.status == "official_accepted" {
            *accepted.entry(family.clone()).or_insert(0) += 1;
        } else if row.status == "unsupported" {
            *unsupported.entry(family.clone()).or_insert(0) += 1;
        }
    }
    let mut entries: Vec<(&String, &Vec<String>)> = groups.iter().collect();
    entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));
    let groups_json: Vec<Json> = entries
        .iter()
        .map(|(name, tasks)| {
            let mut item = BTreeMap::new();
            item.insert("name".into(), Json::Str((*name).clone()));
            item.insert("count".into(), Json::Num(tasks.len() as f64));
            item.insert(
                "accepted".into(),
                Json::Num(accepted.get(*name).copied().unwrap_or(0) as f64),
            );
            item.insert(
                "unsupported".into(),
                Json::Num(unsupported.get(*name).copied().unwrap_or(0) as f64),
            );
            item.insert(
                "tasks".into(),
                Json::Arr(tasks.iter().take(10).cloned().map(Json::Str).collect()),
            );
            item.insert(
                "tasks_omitted".into(),
                Json::Num(tasks.len().saturating_sub(10) as f64),
            );
            item.insert(
                "family_metadata".into(),
                metadata
                    .get(*name)
                    .map(|m| {
                        let mut meta = BTreeMap::new();
                        for key in [
                            "tier",
                            "weight",
                            "unsupported",
                            "solved",
                            "routines",
                            "arms",
                            "priority",
                            "rationale",
                        ] {
                            if let Some(value) = m.get(key) {
                                meta.insert(key.to_string(), value.clone());
                            }
                        }
                        Json::Obj(meta)
                    })
                    .unwrap_or(Json::Null),
            );
            item.insert(
                "source".into(),
                Json::Str(
                    "op->family mapping (src/bin/axis_a_families.rs VERBS) over research/axis-a/coverage.csv rows; metadata from research/axis-a/families.csv"
                        .to_string(),
                ),
            );
            if *name == "(unclassified)" {
                item.insert(
                    "basis".into(),
                    Json::Str(format!(
                        "no documented verb matched op value(s): {}",
                        unclassified_ops
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                );
            }
            Json::Obj(item)
        })
        .collect();
    let mut grouping = BTreeMap::new();
    grouping.insert("available".into(), Json::Bool(true));
    grouping.insert(
        "group_by".into(),
        Json::Str("arithmetic-family".to_string()),
    );
    grouping.insert("source".into(), Json::Str("research/axis-a/coverage.csv + research/axis-a/families.csv + documented op->family mapping in src/bin/axis_a_families.rs".to_string()));
    grouping.insert(
        "rule".into(),
        Json::Str(ARITHMETIC_FAMILY_GROUPING_NOTE.to_string()),
    );
    grouping.insert("matched".into(), Json::Num(matched.len() as f64));
    grouping.insert("total_groups".into(), Json::Num(groups_json.len() as f64));
    grouping.insert(
        "unclassified_rows".into(),
        Json::Num(
            groups
                .get("(unclassified)")
                .map(|items| items.len() as f64)
                .unwrap_or(0.0),
        ),
    );
    grouping.insert(
        "metadata_available".into(),
        Json::Bool(metadata_error.is_none()),
    );
    grouping.insert(
        "metadata_reason".into(),
        metadata_error.map(Json::Str).unwrap_or(Json::Null),
    );
    grouping.insert("reason".into(), Json::Null);
    out.insert(
        "group_by".into(),
        Json::Str("arithmetic-family".to_string()),
    );
    out.insert("groups".into(), Json::Arr(groups_json));
    out.insert("grouping".into(), Json::Obj(grouping));
}

fn frontier_obligation_classifications(
    repo: &Path,
) -> (BTreeMap<String, (String, String, String)>, Option<String>) {
    let path = repo.join(coverage::COVERAGE_FRONTIER);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return (
                BTreeMap::new(),
                Some(format!("coverage-frontier.json unavailable: {error}")),
            )
        }
    };
    let frontier = match json::parse(&bytes) {
        Ok(value) => value,
        Err(error) => {
            return (
                BTreeMap::new(),
                Some(format!("coverage-frontier.json invalid JSON: {error}")),
            )
        }
    };
    let mut out = BTreeMap::new();
    let Some(obligations) = frontier.get("obligations").and_then(Json::as_array) else {
        return (
            BTreeMap::new(),
            Some("coverage-frontier.json has no obligations array".to_string()),
        );
    };
    for obligation in obligations {
        let Some(task) = obligation.get("task").and_then(Json::as_str) else {
            continue;
        };
        // Prefer the committed refusal_overlay reason class, then a recorded
        // diagnostic failure kind, then the generic diagnostic reason class.
        if let Some(overlay) = obligation.get("refusal_overlay") {
            if let Some(reason) = overlay.get("reason_class").and_then(Json::as_str) {
                if !reason.trim().is_empty() {
                    let stage = overlay
                        .get("stage")
                        .and_then(Json::as_str)
                        .unwrap_or("unknown");
                    let source = overlay
                        .get("source")
                        .and_then(Json::as_str)
                        .unwrap_or("coverage-frontier.json#obligations[].refusal_overlay");
                    out.insert(
                        task.to_string(),
                        (
                            reason.trim().to_string(),
                            "refusal_reason_class".to_string(),
                            format!("{source} stage={stage}"),
                        ),
                    );
                    continue;
                }
            }
        }
        if let Some(diag) = obligation.get("diagnostic_evidence") {
            if let Some(kind) = diag.get("failure_kind").and_then(Json::as_str) {
                if !kind.trim().is_empty() {
                    let source = diag
                        .get("source")
                        .and_then(|s| s.get("path"))
                        .and_then(Json::as_str)
                        .unwrap_or("coverage-frontier.json#obligations[].diagnostic_evidence");
                    out.insert(
                        task.to_string(),
                        (
                            kind.trim().to_string(),
                            "failure_kind".to_string(),
                            format!("diagnostic_evidence.failure_kind source={source}"),
                        ),
                    );
                    continue;
                }
            }
            if let Some(reason) = diag.get("reason_class").and_then(Json::as_str) {
                if !reason.trim().is_empty() {
                    out.insert(
                        task.to_string(),
                        (
                            reason.trim().to_string(),
                            "diagnostic_reason_class".to_string(),
                            "coverage-frontier.json#obligations[].diagnostic_evidence.reason_class"
                                .to_string(),
                        ),
                    );
                }
            }
        }
    }
    (out, None)
}

fn failure_store_classifications(repo: &Path) -> BTreeMap<String, (String, String, String)> {
    let mut out = BTreeMap::new();
    let Ok(records) = failure_explain::load_all(repo) else {
        return out;
    };
    // Diagnoses can confirm/correct an event; map event id -> diagnosis kind.
    let mut diagnosis_by_event: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for record in &records {
        if record.record_class == "diagnosis" {
            if let (Some(of), Some(kind)) = (
                record.record.get("of").and_then(Json::as_str),
                record.record.get("kind").and_then(Json::as_str),
            ) {
                diagnosis_by_event
                    .entry(of.to_string())
                    .or_default()
                    .push(kind.to_string());
            }
        }
    }
    for record in &records {
        if record.record_class == "link" || record.record_class == "negative-knowledge" {
            continue;
        }
        let text = json::encode(&record.record).to_ascii_lowercase();
        let kind = if record.record_class == "diagnosis" {
            record
                .record
                .get("kind")
                .and_then(Json::as_str)
                .map(str::to_string)
        } else {
            diagnosis_by_event
                .get(&record.id)
                .and_then(|items| {
                    let mut sorted = items.clone();
                    sorted.sort();
                    sorted.into_iter().next()
                })
                .or_else(|| {
                    record
                        .record
                        .get("outcome")
                        .and_then(|o| o.get("type"))
                        .and_then(Json::as_str)
                        .map(str::to_string)
                })
        };
        let Some(kind) = kind else { continue };
        // Attempt/task identifiers are recorded in committed fields; we only
        // associate a task when its exact id appears literally in the record.
        for key in ["attempt", "obligation", "context", "task"] {
            if let Some(field) = record.record.get(key).and_then(Json::as_str) {
                for token in field.split(|c: char| c.is_whitespace() || c == ';' || c == ',') {
                    let token = token.trim().trim_end_matches('/');
                    if token.split('.').count() >= 3
                        && token
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                    {
                        out.entry(token.to_string()).or_insert_with(|| {
                            (
                                kind.clone(),
                                "failure_diagnosis_kind".to_string(),
                                format!(
                                    "committed failure record {}#{} (literal task id)",
                                    record
                                        .path
                                        .strip_prefix(repo)
                                        .map(|p| p.to_string_lossy().into_owned())
                                        .unwrap_or_else(|_| record
                                            .path
                                            .to_string_lossy()
                                            .into_owned()),
                                    key
                                ),
                            )
                        });
                    }
                }
            }
        }
        for child in ["before", "observation"] {
            if let Some(task) = record
                .record
                .get(child)
                .and_then(|c| c.get("task"))
                .and_then(Json::as_str)
            {
                out.entry(task.to_string()).or_insert_with(|| {
                    (
                        kind.clone(),
                        "failure_diagnosis_kind".to_string(),
                        format!(
                            "committed failure record {}#{child}.task",
                            record.path.display()
                        ),
                    )
                });
            }
        }
        // Silence unused variable while keeping exact literal text available.
        let _ = text;
    }
    out
}

fn build_obstruction_grouping(
    repo: &Path,
    matched: &[&CoverageRow],
    out: &mut BTreeMap<String, Json>,
) {
    #[derive(Default)]
    struct ObstructionBucket {
        tasks: Vec<String>,
        kinds: BTreeSet<String>,
        bases: BTreeSet<String>,
        established: bool,
        predicted: bool,
    }
    let (frontier_map, frontier_error) = frontier_obligation_classifications(repo);
    let failure_map = failure_store_classifications(repo);
    let mut groups: BTreeMap<String, ObstructionBucket> = BTreeMap::new();
    let mut classified_rows = 0usize;
    let mut unclassified_reasons: BTreeSet<String> = BTreeSet::new();
    for row in matched {
        let classification = if let Some(entry) = failure_map.get(&row.task) {
            Some((
                entry.0.clone(),
                entry.1.clone(),
                "established".to_string(),
                entry.2.clone(),
            ))
        } else if let Some(entry) = frontier_map.get(&row.task) {
            let label = if entry.1 == "failure_kind" {
                "predicted"
            } else {
                "established"
            };
            Some((
                entry.0.clone(),
                entry.1.clone(),
                label.to_string(),
                entry.2.clone(),
            ))
        } else {
            None
        };
        match classification {
            Some((name, kind, label, basis)) => {
                classified_rows += 1;
                let bucket = groups.entry(name).or_default();
                bucket.tasks.push(row.task.clone());
                bucket.kinds.insert(kind);
                bucket.bases.insert(basis);
                if label == "established" {
                    bucket.established = true;
                } else {
                    bucket.predicted = true;
                }
            }
            None => {
                unclassified_reasons.insert(format!("task={}", row.task));
            }
        }
    }
    let ungrouped_count = matched
        .iter()
        .filter(|row| !failure_map.contains_key(&row.task) && !frontier_map.contains_key(&row.task))
        .count();
    let mut entries: Vec<(&String, &ObstructionBucket)> = groups.iter().collect();
    entries.sort_by(|a, b| {
        b.1.tasks
            .len()
            .cmp(&a.1.tasks.len())
            .then_with(|| a.0.cmp(b.0))
    });
    let mut groups_json: Vec<Json> = entries
        .iter()
        .map(|(name, bucket)| {
            let kind = bucket.kinds.iter().cloned().collect::<Vec<_>>().join(";");
            let basis = bucket.bases.iter().cloned().collect::<Vec<_>>().join("; ");
            let label = if bucket.established {
                "established"
            } else {
                "predicted"
            };
            let _ = bucket.predicted;
            let mut tasks = bucket.tasks.clone();
            tasks.sort();
            tasks.dedup();
            section_entry(name, &kind, &basis, label, &tasks)
        })
        .collect();
    if ungrouped_count > 0 {
        let mut group = BTreeMap::new();
        let mut tasks: Vec<&String> = matched
            .iter()
            .filter(|row| {
                !failure_map.contains_key(&row.task) && !frontier_map.contains_key(&row.task)
            })
            .map(|row| &row.task)
            .collect();
        tasks.sort();
        group.insert("name".into(), Json::Str("(ungrouped)".to_string()));
        group.insert(
            "classification_kind".into(),
            Json::Str("ungrouped".to_string()),
        );
        group.insert(
            "basis".into(),
            Json::Str(
                "no committed obstruction/refusal classification is recorded for these matched rows; research/axis-a/coverage.csv has no obstruction column"
                    .to_string(),
            ),
        );
        group.insert("label".into(), Json::Str("unknown".to_string()));
        group.insert("count".into(), Json::Num(ungrouped_count as f64));
        group.insert(
            "tasks".into(),
            Json::Arr(
                tasks
                    .iter()
                    .take(10)
                    .map(|t| Json::Str((*t).clone()))
                    .collect(),
            ),
        );
        group.insert(
            "tasks_omitted".into(),
            Json::Num(ungrouped_count.saturating_sub(10) as f64),
        );
        groups_json.push(Json::Obj(group));
    }
    let available = classified_rows > 0;
    let reason = if available {
        None
    } else if let Some(error) = &frontier_error {
        Some(format!(
            "no matched coverage row has a committed obstruction/refusal classification; {error}; {} matched row(s) ungrouped",
            matched.len()
        ))
    } else if matched.is_empty() {
        Some("no coverage rows matched the filters; no obstruction grouping applies".to_string())
    } else {
        Some(format!(
            "no matched coverage row has a committed obstruction/refusal classification in research/failures or research/axis-a/coverage-frontier.json obligations; {} matched row(s) ungrouped",
            matched.len()
        ))
    };
    let mut grouping = BTreeMap::new();
    grouping.insert("available".into(), Json::Bool(available));
    grouping.insert("group_by".into(), Json::Str("obstruction".to_string()));
    grouping.insert(
        "source".into(),
        Json::Str(
            "research/failures records (literal task ids) + research/axis-a/coverage-frontier.json obligations[].refusal_overlay/diagnostic_evidence"
                .to_string(),
        ),
    );
    grouping.insert(
        "rule".into(),
        Json::Str(OBSTRUCTION_GROUPING_NOTE.to_string()),
    );
    grouping.insert("matched".into(), Json::Num(matched.len() as f64));
    grouping.insert("classified_rows".into(), Json::Num(classified_rows as f64));
    grouping.insert("ungrouped_rows".into(), Json::Num(ungrouped_count as f64));
    grouping.insert("total_groups".into(), Json::Num(groups_json.len() as f64));
    grouping.insert(
        "reason".into(),
        reason.clone().map(Json::Str).unwrap_or(Json::Null),
    );
    grouping.insert(
        "ungrouped_reason".into(),
        Json::Str(
            "coverage.csv has no obstruction column; only committed failure/refusal records classify a task"
                .to_string(),
        ),
    );
    grouping.insert(
        "unclassified_tasks_sample".into(),
        Json::Arr(
            unclassified_reasons
                .iter()
                .take(5)
                .cloned()
                .map(Json::Str)
                .collect(),
        ),
    );
    out.insert("group_by".into(), Json::Str("obstruction".to_string()));
    out.insert("groups".into(), Json::Arr(groups_json));
    out.insert("grouping".into(), Json::Obj(grouping));
}

/// Attach `group_by`, `groups` and `grouping` to a dashboard object.
pub fn attach_grouping(
    repo: &Path,
    matched: &[&CoverageRow],
    group_by: &str,
    out: &mut BTreeMap<String, Json>,
) {
    match group_by {
        "arithmetic-family" => build_arithmetic_grouping(repo, matched, out),
        "obstruction" => build_obstruction_grouping(repo, matched, out),
        _ => {}
    }
}

fn number_or_null(value: Option<&Json>) -> Json {
    value.cloned().unwrap_or(Json::Null)
}

/// Deterministic ranked opportunity view derived only from committed frontier
/// leverage/capability data. Explicitly states overlap and non-guarantee caveats.
pub fn build_opportunities(repo: &Path) -> Json {
    let path = repo.join(coverage::COVERAGE_FRONTIER);
    let mut caveats = BTreeMap::new();
    caveats.insert("opportunities_may_overlap".into(), Json::Bool(true));
    caveats.insert("does_not_guarantee_proof_closure".into(), Json::Bool(true));
    caveats.insert("optimality_claimed".into(), Json::Bool(false));
    caveats.insert(
        "overlap_note".into(),
        Json::Str(
            "one unsupported obligation can list several missing capabilities; obligation counts, weighted reach and leverage scores overlap and do not sum to a total"
                .to_string(),
        ),
    );
    caveats.insert(
        "closure_note".into(),
        Json::Str(
            "selecting or implementing a capability does not guarantee proof closure: obligations have AND requirements (see capability-portfolio.json) and the frontier capability graph is declared heuristic metadata, not a causal model"
                .to_string(),
        ),
    );
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let mut map = BTreeMap::new();
            map.insert("available".into(), Json::Bool(false));
            map.insert(
                "reason".into(),
                Json::Str(format!(
                    "{} unavailable: {error}",
                    coverage::COVERAGE_FRONTIER
                )),
            );
            map.insert("count".into(), Json::Num(0.0));
            map.insert("returned".into(), Json::Num(0.0));
            map.insert("items".into(), Json::Arr(Vec::new()));
            map.insert("caveats".into(), Json::Obj(caveats));
            map.insert("optimality_claimed".into(), Json::Bool(false));
            return Json::Obj(map);
        }
    };
    let frontier = match json::parse(&bytes) {
        Ok(value) => value,
        Err(error) => {
            let mut map = BTreeMap::new();
            map.insert("available".into(), Json::Bool(false));
            map.insert(
                "reason".into(),
                Json::Str(format!("coverage-frontier.json invalid JSON: {error}")),
            );
            map.insert("count".into(), Json::Num(0.0));
            map.insert("returned".into(), Json::Num(0.0));
            map.insert("items".into(), Json::Arr(Vec::new()));
            map.insert("caveats".into(), Json::Obj(caveats));
            map.insert("optimality_claimed".into(), Json::Bool(false));
            return Json::Obj(map);
        }
    };
    let leverage = frontier.get("leverage");
    let entries = leverage
        .and_then(|l| l.get("entries"))
        .and_then(Json::as_array)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    if entries.is_empty() {
        let mut map = BTreeMap::new();
        map.insert("available".into(), Json::Bool(false));
        map.insert(
            "reason".into(),
            Json::Str(
                "coverage-frontier.json has no leverage.entries; opportunities unavailable rather than fabricated"
                    .to_string(),
            ),
        );
        map.insert("count".into(), Json::Num(0.0));
        map.insert("returned".into(), Json::Num(0.0));
        map.insert("items".into(), Json::Arr(Vec::new()));
        map.insert("caveats".into(), Json::Obj(caveats));
        map.insert("optimality_claimed".into(), Json::Bool(false));
        return Json::Obj(map);
    }
    let mut items: Vec<Json> = Vec::new();
    for entry in &entries {
        let mut item = BTreeMap::new();
        for key in [
            "rank",
            "capability",
            "leverage_score",
            "direct_blocked_obligations",
            "transitive_shared_obligations",
            "estimated_cost",
            "weighted_reach",
            "distinct_families",
            "distinct_ops",
            "by_arch",
            "auxiliary_evidence_blockers",
            "transitive_dependent_capabilities",
            "labels",
        ] {
            if let Some(value) = entry.get(key) {
                item.insert(key.to_string(), value.clone());
            }
        }
        item.insert(
            "source".into(),
            Json::Str("research/axis-a/coverage-frontier.json#leverage.entries".to_string()),
        );
        item.insert(
            "caveat".into(),
            Json::Str(
                "heuristic priority signal; overlaps other opportunities and does not guarantee proof closure"
                    .to_string(),
            ),
        );
        items.push(Json::Obj(item));
    }
    items.sort_by(|a, b| {
        let rank_a = a
            .get("rank")
            .and_then(Json::as_f64)
            .unwrap_or(f64::INFINITY);
        let rank_b = b
            .get("rank")
            .and_then(Json::as_f64)
            .unwrap_or(f64::INFINITY);
        let score_a = a
            .get("leverage_score")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        let score_b = b
            .get("leverage_score")
            .and_then(Json::as_f64)
            .unwrap_or(0.0);
        rank_a
            .partial_cmp(&rank_b)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                score_b
                    .partial_cmp(&score_a)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                let cap_a = a.get("capability").and_then(Json::as_str).unwrap_or("");
                let cap_b = b.get("capability").and_then(Json::as_str).unwrap_or("");
                cap_a.cmp(cap_b)
            })
    });
    let total = items.len();
    let returned: Vec<Json> = items.into_iter().take(25).collect();
    let mut map = BTreeMap::new();
    map.insert("available".into(), Json::Bool(true));
    map.insert(
        "source".into(),
        Json::Str("research/axis-a/coverage-frontier.json#leverage".to_string()),
    );
    map.insert(
        "input".into(),
        Json::object([
            ("path", Json::Str(coverage::COVERAGE_FRONTIER.to_string())),
            ("bytes", Json::Num(bytes.len() as f64)),
            ("sha256", Json::Str(sha256::hex(&bytes))),
        ]),
    );
    map.insert(
        "formula".into(),
        number_or_null(leverage.and_then(|l| l.get("formula"))),
    );
    map.insert(
        "heuristic_only".into(),
        number_or_null(leverage.and_then(|l| l.get("heuristic_only"))),
    );
    map.insert(
        "not_a_guarantee".into(),
        number_or_null(leverage.and_then(|l| l.get("not_a_guarantee"))),
    );
    map.insert(
        "top_shared_blockers".into(),
        number_or_null(leverage.and_then(|l| l.get("top_shared_blockers"))),
    );
    map.insert("count".into(), Json::Num(total as f64));
    map.insert("returned".into(), Json::Num(returned.len() as f64));
    map.insert("items".into(), Json::Arr(returned));
    map.insert("caveats".into(), Json::Obj(caveats));
    map.insert("optimality_claimed".into(), Json::Bool(false));
    map.insert("reason".into(), Json::Null);
    Json::Obj(map)
}

pub fn render_opportunities_human(doc: &Json) -> String {
    let mut out = String::new();
    if doc.get("available").and_then(Json::as_bool) != Some(true) {
        out.push_str(&format!(
            "opportunities unavailable: {}\n",
            doc.get("reason")
                .and_then(Json::as_str)
                .unwrap_or("unknown")
        ));
        return out;
    }
    out.push_str(&format!(
        "opportunities (ranked leverage, heuristic; {} total):\n",
        doc.get("count").and_then(Json::as_u64).unwrap_or(0)
    ));
    if let Some(Json::Arr(items)) = doc.get("items") {
        for item in items.iter().take(10) {
            out.push_str(&format!(
                "  #{} {} score={} direct_blocked={} cost={}\n",
                item.get("rank")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                item.get("capability").and_then(Json::as_str).unwrap_or("?"),
                item.get("leverage_score")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                item.get("direct_blocked_obligations")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                item.get("estimated_cost")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string())
            ));
        }
    }
    if let Some(caveats) = doc.get("caveats") {
        out.push_str(&format!(
            "  caveats: may_overlap={} does_not_guarantee_proof_closure={} optimality_claimed={}\n",
            caveats
                .get("opportunities_may_overlap")
                .and_then(Json::as_bool)
                .unwrap_or(true),
            caveats
                .get("does_not_guarantee_proof_closure")
                .and_then(Json::as_bool)
                .unwrap_or(true),
            caveats
                .get("optimality_claimed")
                .and_then(Json::as_bool)
                .unwrap_or(false)
        ));
    }
    out
}

pub fn render_groups_human(doc: &Json) -> String {
    let mut out = String::new();
    let Some(grouping) = doc.get("grouping") else {
        return out;
    };
    let group_by = grouping
        .get("group_by")
        .and_then(Json::as_str)
        .unwrap_or("?");
    let available = grouping
        .get("available")
        .and_then(Json::as_bool)
        .unwrap_or(false);
    out.push_str(&format!(
        "group-by {group_by}: available={} groups={} matched={}\n",
        available,
        grouping
            .get("total_groups")
            .map(coverage::json_display)
            .unwrap_or_else(|| "?".to_string()),
        grouping
            .get("matched")
            .map(coverage::json_display)
            .unwrap_or_else(|| "?".to_string())
    ));
    if let Some(reason) = grouping.get("reason").and_then(Json::as_str) {
        out.push_str(&format!("  reason: {reason}\n"));
    }
    if let Some(Json::Arr(groups)) = doc.get("groups") {
        for group in groups.iter().take(15) {
            out.push_str(&format!(
                "  {} count={} kind={} label={}\n",
                group.get("name").and_then(Json::as_str).unwrap_or("?"),
                group
                    .get("count")
                    .map(coverage::json_display)
                    .unwrap_or_else(|| "?".to_string()),
                group
                    .get("classification_kind")
                    .and_then(Json::as_str)
                    .unwrap_or("row_count"),
                group
                    .get("label")
                    .and_then(Json::as_str)
                    .unwrap_or("established")
            ));
        }
    }
    out
}
