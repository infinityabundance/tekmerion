//! Ordered evidence-lifecycle replay (`--replay-events`) ported from
//! `tools/evidence_dimensions.py` (T11.131.2b).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::evidence_metrics as metrics;
use crate::tools::evidence_util as eu;
use crate::tools::json::{self, Json};

pub const LIFECYCLE_STATES: &[&str] = &["proposed", "accepted", "superseded"];
pub const LIFECYCLE_REQUIRED_FIELDS: &[&str] = &[
    "task",
    "event",
    "previous_state",
    "new_state",
    "receipt",
    "policy",
];
pub const LIFECYCLE_EVENT_PREFIX: &str = "lifecycle-event/v1\n";
pub const LIFECYCLE_GENESIS: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

pub fn schema_version(document: &Json) -> i64 {
    let schema = document
        .get("schema")
        .map(eu::json_or_empty_str)
        .unwrap_or_default();
    schema
        .rsplit_once('/')
        .and_then(|(_, tail)| tail.parse::<i64>().ok())
        .unwrap_or(0)
}

pub fn legacy_lifecycle_states(document: &Json) -> BTreeMap<(String, String), String> {
    let mut reinstated: Vec<String> = Vec::new();
    for event in eu::json_array(document.get("reinstatement_events")) {
        if matches!(event, Json::Obj(_))
            && event.get("event").and_then(Json::as_str) == Some("reinstated")
        {
            if let Some(task) = event.get("task").and_then(Json::as_str) {
                reinstated.push(task.to_string());
            }
        }
    }
    let mut states = BTreeMap::new();
    for event in eu::json_array(document.get("events")) {
        if !matches!(event, Json::Obj(_)) {
            continue;
        }
        let task = event
            .get("task")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if task.is_empty() {
            continue;
        }
        let state = if reinstated.contains(&task) {
            "accepted"
        } else {
            "superseded"
        };
        states.insert((task, String::new()), state.to_string());
    }
    states
}

pub fn lifecycle_event_identity(
    previous_event: &str,
    artifact_sha256: &str,
    statement_sha256: &str,
    policy: &str,
    receipt_sha256: &str,
) -> String {
    let body = Json::object([
        ("previous_event", Json::Str(previous_event.to_string())),
        ("artifact", Json::Str(artifact_sha256.to_string())),
        ("statement", Json::Str(statement_sha256.to_string())),
        ("policy", Json::Str(policy.to_string())),
        ("receipt", Json::Str(receipt_sha256.to_string())),
    ]);
    let material = format!(
        "{LIFECYCLE_EVENT_PREFIX}{}\n",
        json::encode_canonical(&body)
    );
    eu::text_sha256(&material)
}

type ArtifactIdentities = (
    BTreeMap<(String, String), String>,
    BTreeMap<String, Vec<(String, String)>>,
);

fn load_artifact_identities(path: &Path) -> ArtifactIdentities {
    let mut by_pair = BTreeMap::new();
    let mut by_task: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    if !path.exists() {
        return (by_pair, by_task);
    }
    if let Ok(rows) = eu::csv_rows(path) {
        for row in rows {
            let task = row.get("task").map(|s| s.trim()).unwrap_or("").to_string();
            let object_path = row
                .get("object_path")
                .map(|s| s.trim())
                .unwrap_or("")
                .to_string();
            let digest = row
                .get("object_sha256")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if task.is_empty() || !eu::is_hex64(Some(&digest)) {
                continue;
            }
            by_pair.insert((task.clone(), object_path.clone()), digest.clone());
            by_task.entry(task).or_default().push((object_path, digest));
        }
    }
    (by_pair, by_task)
}

fn expected_artifact_identity(
    task: &str,
    artifact: &str,
    by_pair: &BTreeMap<(String, String), String>,
    by_task: &BTreeMap<String, Vec<(String, String)>>,
) -> String {
    if let Some(value) = by_pair.get(&(task.to_string(), artifact.to_string())) {
        return value.clone();
    }
    if let Some(candidates) = by_task.get(task) {
        if candidates.len() == 1 && (artifact.is_empty() || candidates[0].0 == artifact) {
            return candidates[0].1.clone();
        }
    }
    String::new()
}

pub fn receipt_artifact_claim(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut last: Option<String> = None;
    let mut i = 0usize;
    while i < chars.len() {
        let mut matched_prefix: Option<usize> = None;
        for prefix in ["artifact_sha256", "object_sha256"] {
            let p: Vec<char> = prefix.chars().collect();
            if i + p.len() <= chars.len() && chars[i..i + p.len()] == p[..] {
                matched_prefix = Some(i + p.len());
                break;
            }
        }
        let Some(mut j) = matched_prefix else {
            i += 1;
            continue;
        };
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        if j >= chars.len() || (chars[j] != '=' && chars[j] != ':') {
            i += 1;
            continue;
        }
        j += 1;
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        if j + 64 <= chars.len() && chars[j..j + 64].iter().all(|c| c.is_ascii_hexdigit()) {
            let value: String = chars[j..j + 64].iter().collect();
            last = Some(value.to_ascii_lowercase());
            i = j + 64;
        } else {
            i += 1;
        }
    }
    last.unwrap_or_default()
}

pub fn replay_lifecycle_events(
    ctx: &eu::EvidenceContext,
    document: &Json,
    document_path: &Path,
    verify_receipts: bool,
    artifacts_path: &Path,
) -> (BTreeMap<(String, String), String>, Vec<String>) {
    let mut problems = Vec::new();
    if !matches!(document, Json::Obj(_)) {
        return (BTreeMap::new(), vec!["document-not-an-object".to_string()]);
    }
    let stream = document.get("lifecycle_events");
    if stream.is_none() || stream.map(Json::is_null).unwrap_or(false) {
        if schema_version(document) >= 4 {
            return (
                BTreeMap::new(),
                vec!["lifecycle-events-missing-for-schema-4".to_string()],
            );
        }
        return (legacy_lifecycle_states(document), Vec::new());
    }
    let Some(Json::Arr(stream_items)) = stream else {
        return (
            BTreeMap::new(),
            vec!["lifecycle-events-not-a-list".to_string()],
        );
    };
    let (by_pair, by_task) = load_artifact_identities(artifacts_path);
    let expected_rows = eu::load_csv_map(&ctx.expected_statements, "task");
    let registry = metrics::policy_registry();
    let mut states: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut last_identity: BTreeMap<(String, String), String> = BTreeMap::new();
    for (index, event) in stream_items.iter().enumerate() {
        let chain = format!("event[{index}]");
        if !matches!(event, Json::Obj(_)) {
            problems.push(format!("{chain}:not-an-object"));
            continue;
        }
        let missing: Vec<&str> = LIFECYCLE_REQUIRED_FIELDS
            .iter()
            .copied()
            .filter(|field| {
                event
                    .get(field)
                    .map(eu::json_or_empty_str)
                    .unwrap_or_default()
                    .trim()
                    .is_empty()
            })
            .collect();
        if !missing.is_empty() {
            problems.push(format!("{chain}:missing-fields:{}", missing.join(",")));
            continue;
        }
        let task = event
            .get("task")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let kind = event
            .get("event")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let previous = event
            .get("previous_state")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let new = event
            .get("new_state")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let receipt = event
            .get("receipt")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let policy = event
            .get("policy")
            .and_then(Json::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let artifact = event
            .get("artifact")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let artifact_sha = event
            .get("artifact_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let key = (task.clone(), artifact.clone());
        let transition = match kind.as_str() {
            "accept" => Some(("proposed", "accepted")),
            "supersede" => Some(("accepted", "superseded")),
            "reinstate" => Some(("superseded", "accepted")),
            _ => None,
        };
        let Some((expected_previous, expected_new)) = transition else {
            problems.push(format!("{chain}:{task}:unknown-event:{kind}"));
            continue;
        };
        if !registry.contains(&policy) {
            problems.push(format!("{chain}:{task}:unknown-policy:{policy}"));
            continue;
        }
        if artifact.is_empty() {
            problems.push(format!("{chain}:{task}:artifact-missing"));
            continue;
        }
        if !eu::is_hex64(Some(&artifact_sha)) {
            problems.push(format!("{chain}:{task}:artifact-sha256-malformed"));
            continue;
        }
        let expected_artifact = expected_artifact_identity(&task, &artifact, &by_pair, &by_task);
        if expected_artifact.is_empty() {
            problems.push(format!(
                "{chain}:{task}:no-committed-artifact-identity:{artifact}"
            ));
            continue;
        }
        if artifact_sha != expected_artifact {
            problems.push(format!(
                "{chain}:{task}:artifact-digest-disagrees-with-bound-record:event={artifact_sha}:committed={expected_artifact}"
            ));
            continue;
        }
        if let Some(resolved_artifact) = eu::resolve_root_path(&ctx.root, &artifact) {
            if resolved_artifact.is_file() {
                if let Ok(actual) = eu::file_sha256(&resolved_artifact) {
                    if actual != artifact_sha {
                        problems.push(format!(
                            "{chain}:{task}:artifact-bytes-disagree:recorded={artifact_sha}:actual={actual}"
                        ));
                        continue;
                    }
                }
            }
        }
        let resolved = eu::resolve_receipt(&ctx.root, document_path, &receipt);
        if verify_receipts && !resolved.is_file() {
            problems.push(format!("{chain}:{task}:receipt-missing:{receipt}"));
            continue;
        }
        let receipt_sha = if resolved.is_file() {
            eu::file_sha256(&resolved).unwrap_or_default()
        } else {
            String::new()
        };
        if resolved.is_file() {
            let receipt_text = fs::read(&resolved)
                .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
                .unwrap_or_default();
            let claimed = receipt_artifact_claim(&receipt_text);
            if !claimed.is_empty() && claimed != artifact_sha {
                problems.push(format!(
                    "{chain}:{task}:artifact-digest-disagrees-with-receipt:event={artifact_sha}:receipt={claimed}"
                ));
                continue;
            }
        }
        let mut statement_sha = event
            .get("statement_sha256")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !eu::is_hex64(Some(&statement_sha)) {
            statement_sha = expected_rows
                .get(&task)
                .map(|row| {
                    row.get("expected_statement_sha256")
                        .map(|s| s.trim().to_ascii_lowercase())
                        .unwrap_or_default()
                })
                .unwrap_or_default();
        }
        if !eu::is_hex64(Some(&statement_sha)) {
            problems.push(format!("{chain}:{task}:no-statement-identity"));
            continue;
        }
        let current = states
            .get(&key)
            .cloned()
            .unwrap_or_else(|| "proposed".to_string());
        if previous != current {
            problems.push(format!(
                "{chain}:{task}:previous-state-mismatch:declared={previous}:current={current}"
            ));
            continue;
        }
        if (previous.as_str(), new.as_str()) != (expected_previous, expected_new) {
            problems.push(format!(
                "{chain}:{task}:illegal-transition:{kind}:{previous}->{new}"
            ));
            continue;
        }
        let previous_identity = last_identity
            .get(&key)
            .cloned()
            .unwrap_or_else(|| LIFECYCLE_GENESIS.to_string());
        let declared_previous_identity = event
            .get("previous_event")
            .map(eu::json_or_empty_str)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if !declared_previous_identity.is_empty() && declared_previous_identity != previous_identity
        {
            problems.push(format!(
                "{chain}:{task}:previous-event-mismatch:declared={declared_previous_identity}:expected={previous_identity}"
            ));
            continue;
        }
        let identity = lifecycle_event_identity(
            &previous_identity,
            &artifact_sha,
            &statement_sha,
            &policy,
            &receipt_sha,
        );
        states.insert(key.clone(), new);
        last_identity.insert(key, identity);
    }
    (states, problems)
}

pub fn check_lifecycle(ctx: &eu::EvidenceContext, path: &str, artifacts_path: &Path) -> i32 {
    let path_obj = Path::new(path);
    if !path_obj.exists() {
        println!("lifecycle events not found: {path}");
        return 1;
    }
    let document = match fs::read(path_obj)
        .ok()
        .and_then(|bytes| json::parse_exact(&bytes).ok())
    {
        Some(doc) => doc,
        None => {
            println!("lifecycle events not found: {path}");
            return 1;
        }
    };
    let (states, problems) =
        replay_lifecycle_events(ctx, &document, path_obj, true, artifacts_path);
    let mut by_task: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for ((task, artifact), state) in &states {
        by_task
            .entry(task.clone())
            .or_default()
            .push((artifact.clone(), state.clone()));
    }
    for (task, mut entries) in by_task {
        if entries.len() == 1 {
            println!("  {task}: {}", entries[0].1);
        } else {
            entries.sort();
            for (artifact, state) in entries {
                println!("  {task} [{artifact}]: {state}");
            }
        }
    }
    let schema = document
        .get("schema")
        .map(eu::json_or_empty_str)
        .unwrap_or_default();
    let schema = if schema.is_empty() { "-" } else { &schema };
    println!("schema {schema}");
    let stream_len = document
        .get("lifecycle_events")
        .and_then(Json::as_array)
        .map(|items| items.len())
        .unwrap_or(0);
    println!("events {stream_len}");
    let accepted = states.values().filter(|state| *state == "accepted").count();
    let superseded = states
        .values()
        .filter(|state| *state == "superseded")
        .count();
    println!("accepted_states {accepted}");
    println!("superseded_states {superseded}");
    if !problems.is_empty() {
        for problem in &problems {
            println!("  refuse {problem}");
        }
        println!("refused {}", problems.len());
        return 1;
    }
    println!("refused 0");
    0
}
