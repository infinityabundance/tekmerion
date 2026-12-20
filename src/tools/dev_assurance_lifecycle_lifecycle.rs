//! Native Rust port of `dev/assurance_lifecycle/lifecycle.py` (T11.131.7e).
//!
//! Dependency-aware continuous formal-assurance lifecycle (exploration-plane
//! development model). Records and enforces evidence state; it does not check
//! proofs, run a kernel, call a solver or produce a theorem.

use std::collections::{BTreeMap, BTreeSet};

pub use crate::tools::py_json::J;
use crate::tools::sha256;

pub const SCHEMA_RECORD: &str = "tekmerion.assurance.evidence/v1";
pub const SCHEMA_EVENT: &str = "tekmerion.assurance.event/v1";

pub const STATE_CONSTRUCTED: &str = "constructed";
pub const STATE_CHECKED: &str = "checked";
pub const STATE_ADMITTED: &str = "admitted";
pub const STATE_SUPERSEDED: &str = "superseded";
pub const STATE_REVOKED: &str = "revoked";
pub const STATE_INVALIDATED: &str = "invalidated";

pub const ACTIVE_STATES: &[&str] = &[STATE_CONSTRUCTED, STATE_CHECKED, STATE_ADMITTED];
pub const TERMINAL_STATES: &[&str] = &[STATE_SUPERSEDED, STATE_REVOKED, STATE_INVALIDATED];
pub const STATUS_STATES: &[&str] = ACTIVE_STATES;

pub const CAUSE_MODIFIED_BYTES: &str = "modified-bytes";
pub const CAUSE_CHANGED_SPEC: &str = "changed-specification";
pub const CAUSE_CHANGED_DEPENDENCY: &str = "changed-dependency";
pub const CAUSE_INVALIDATED_ASSUMPTION: &str = "invalidated-assumption";
pub const CAUSE_REVOKED_CERTIFICATE: &str = "revoked-certificate";
pub const CAUSE_CHANGED_SEMANTICS: &str = "changed-semantics";
pub const CAUSE_STALE_EVIDENCE: &str = "stale-evidence";
pub const CAUSE_INCOMPATIBLE_CHECKER: &str = "incompatible-checker";
pub const CAUSE_SUBSTITUTION: &str = "substitution";
pub const CAUSE_INTERRUPTION: &str = "interruption";
pub const CAUSE_CONCURRENT_MODIFICATION: &str = "concurrent-modification";
pub const CAUSE_TRANSITIVE_INVALIDATION: &str = "transitive-invalidation";

pub const CAUSES: &[&str] = &[
    CAUSE_MODIFIED_BYTES,
    CAUSE_CHANGED_SPEC,
    CAUSE_CHANGED_DEPENDENCY,
    CAUSE_INVALIDATED_ASSUMPTION,
    CAUSE_REVOKED_CERTIFICATE,
    CAUSE_CHANGED_SEMANTICS,
    CAUSE_STALE_EVIDENCE,
    CAUSE_INCOMPATIBLE_CHECKER,
    CAUSE_SUBSTITUTION,
    CAUSE_INTERRUPTION,
    CAUSE_CONCURRENT_MODIFICATION,
    CAUSE_TRANSITIVE_INVALIDATION,
];

pub const CODE_INVALID_RECORD: &str = "invalid-record";
pub const CODE_UNKNOWN_RECORD: &str = "unknown-record";
pub const CODE_ILLEGAL_TRANSITION: &str = "illegal-transition";
pub const CODE_VERDICT_NOT_CHECKED: &str = "verdict-not-checked";
pub const CODE_VERDICT_MISMATCH: &str = "verdict-mismatch";
pub const CODE_SUBSTITUTION: &str = "substitution";
pub const CODE_INCOMPATIBLE_CHECKER: &str = "incompatible-checker";
pub const CODE_CHANGED_SEMANTICS: &str = "changed-semantics";
pub const CODE_STALE_EVIDENCE: &str = "stale-evidence";
pub const CODE_CONCURRENT_MODIFICATION: &str = "concurrent-modification";
pub const CODE_DEPENDENCY_NOT_ADMITTED: &str = "dependency-not-admitted";
pub const CODE_SUPERSESSION_POINTER: &str = "supersession-pointer";
pub const CODE_DEPENDENCY_CYCLE: &str = "dependency-cycle";

pub const IDENTITY_KEYS: &[&str] = &[
    "statement_digest",
    "object_digest",
    "certificate_digest",
    "semantics",
    "checker",
];

fn change_cause(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "artifact" => CAUSE_MODIFIED_BYTES,
        "statement" => CAUSE_CHANGED_SPEC,
        "certificate" => CAUSE_REVOKED_CERTIFICATE,
        "semantics" => CAUSE_CHANGED_SEMANTICS,
        "checker" => CAUSE_INCOMPATIBLE_CHECKER,
        "assumption" => CAUSE_INVALIDATED_ASSUMPTION,
        "dependency" => CAUSE_CHANGED_DEPENDENCY,
        "record" => CAUSE_TRANSITIVE_INVALIDATION,
        _ => return None,
    })
}

pub const CHANGE_KINDS: &[&str] = &[
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "checker",
    "assumption",
    "dependency",
    "record",
];

fn py_str_list(items: &[&str]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|item| crate::tools::gov_util::py_repr(item))
        .collect();
    format!("[{}]", inner.join(", "))
}

fn py_tuple(items: &[&str]) -> String {
    let inner: Vec<String> = items
        .iter()
        .map(|item| crate::tools::gov_util::py_repr(item))
        .collect();
    if inner.len() == 1 {
        format!("({},)", inner[0])
    } else {
        format!("({})", inner.join(", "))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LifecycleError {
    pub code: String,
    pub cause: String,
    pub message: String,
    pub record: Option<String>,
    pub detail: J,
}

impl LifecycleError {
    pub fn new(code: &str, cause: &str, message: impl Into<String>) -> Self {
        LifecycleError {
            code: code.to_string(),
            cause: cause.to_string(),
            message: message.into(),
            record: None,
            detail: J::Obj(Vec::new()),
        }
    }

    pub fn with_record(mut self, record: Option<String>) -> Self {
        self.record = record;
        self
    }

    pub fn with_detail(mut self, detail: J) -> Self {
        self.detail = detail;
        self
    }

    pub fn as_failure(&self) -> J {
        J::obj(vec![
            ("code", J::str(self.code.clone())),
            ("cause", J::str(self.cause.clone())),
            ("message", J::str(self.message.clone())),
            (
                "record",
                self.record
                    .as_ref()
                    .map(|r| J::str(r.clone()))
                    .unwrap_or(J::Null),
            ),
            ("detail", self.detail.clone()),
        ])
    }
}

impl std::fmt::Display for LifecycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.cause, self.message)
    }
}

pub fn canonical_bytes(body: &J) -> Vec<u8> {
    body.dumps_canonical(false).into_bytes()
}

pub fn address(body: &J) -> String {
    sha256::hex(&canonical_bytes(body))
}

pub fn digest_text(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

pub fn digest_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn is_hex64(value: &J) -> bool {
    match value {
        J::Str(text) => {
            text.len() == 64
                && text
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }
        _ => false,
    }
}

fn require_hex(value: Option<&J>, name: &str) -> Result<(), LifecycleError> {
    match value {
        Some(value) if is_hex64(value) => Ok(()),
        _ => Err(LifecycleError::new(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            format!("{name} must be a lowercase 64-hex digest"),
        )),
    }
}

fn get_str<'a>(value: &'a J, key: &str) -> Option<&'a str> {
    value.get(key).and_then(J::as_str)
}

fn get_nonempty_str<'a>(value: &'a J, key: &str) -> Option<&'a str> {
    get_str(value, key).filter(|text| !text.is_empty())
}

fn get_obj_members(value: &J) -> Option<&[(String, J)]> {
    value.as_obj()
}

fn j_null_or_str(value: Option<&J>) -> J {
    match value {
        Some(v) if !v.is_null() => v.clone(),
        _ => J::Null,
    }
}

fn is_terminal(state: &str) -> bool {
    TERMINAL_STATES.contains(&state)
}

fn is_active(state: &str) -> bool {
    ACTIVE_STATES.contains(&state)
}

pub struct RecordInput {
    pub statement_digest: String,
    pub object_digest: String,
    pub certificate_digest: String,
    pub semantics: String,
    pub checker: String,
    pub assumptions: Vec<String>,
    pub defeaters: Vec<String>,
    pub dependencies: Vec<String>,
    pub declared_status: String,
    pub supersedes: Option<String>,
    pub artifact: Option<String>,
    pub created_at: String,
    pub note: String,
}

fn str_list(values: &[String], name: &str) -> Result<Vec<String>, LifecycleError> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    for value in values {
        if value.is_empty() {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                format!("{name} entries must be non-empty strings"),
            ));
        }
        out.insert(value.clone());
    }
    Ok(out.into_iter().collect())
}

pub fn make_record(input: RecordInput) -> Result<J, LifecycleError> {
    let assumptions = str_list(&input.assumptions, "assumptions")?;
    let defeaters = str_list(&input.defeaters, "defeaters")?;
    let dependencies = str_list(&input.dependencies, "dependencies")?;
    let body = J::obj(vec![
        ("schema", J::str(SCHEMA_RECORD)),
        ("statement_digest", J::str(input.statement_digest)),
        ("object_digest", J::str(input.object_digest)),
        ("certificate_digest", J::str(input.certificate_digest)),
        ("semantics", J::str(input.semantics)),
        ("checker", J::str(input.checker)),
        (
            "assumptions",
            J::arr(assumptions.into_iter().map(J::str).collect()),
        ),
        (
            "defeaters",
            J::arr(defeaters.into_iter().map(J::str).collect()),
        ),
        (
            "dependencies",
            J::arr(dependencies.into_iter().map(J::str).collect()),
        ),
        ("declared_status", J::str(input.declared_status)),
        (
            "supersedes",
            input.supersedes.map(J::str).unwrap_or(J::Null),
        ),
        ("artifact", input.artifact.map(J::str).unwrap_or(J::Null)),
        ("created_at", J::str(input.created_at)),
        ("note", J::str(input.note)),
    ]);
    validate_record(&body)?;
    Ok(body)
}

pub fn validate_record(body: &J) -> Result<(), LifecycleError> {
    if !matches!(body, J::Obj(_)) {
        return Err(LifecycleError::new(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            "record body must be a mapping",
        ));
    }
    if get_str(body, "schema") != Some(SCHEMA_RECORD) {
        return Err(LifecycleError::new(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            format!("record schema must be {SCHEMA_RECORD}"),
        ));
    }
    for key in ["statement_digest", "object_digest", "certificate_digest"] {
        require_hex(body.get(key), key)?;
    }
    for key in ["semantics", "checker", "created_at"] {
        if get_nonempty_str(body, key).is_none() {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                format!("{key} must be a non-empty string"),
            ));
        }
    }
    for key in ["assumptions", "defeaters", "dependencies"] {
        let Some(J::Arr(values)) = body.get(key) else {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                format!("{key} must be a sorted, duplicate-free list"),
            ));
        };
        let mut strings: Vec<String> = Vec::new();
        for value in values {
            match value {
                J::Str(text) if !text.is_empty() => strings.push(text.clone()),
                _ => {
                    return Err(LifecycleError::new(
                        CODE_INVALID_RECORD,
                        CAUSE_SUBSTITUTION,
                        format!("{key} entries must be strings"),
                    ))
                }
            }
        }
        let mut sorted_unique = strings.clone();
        sorted_unique.sort();
        sorted_unique.dedup();
        if strings != sorted_unique {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                format!("{key} must be a sorted, duplicate-free list"),
            ));
        }
    }
    if let Some(J::Arr(deps)) = body.get("dependencies") {
        for dep in deps {
            require_hex(Some(dep), "dependency id")?;
        }
    }
    let Some(declared) = get_str(body, "declared_status") else {
        return Err(LifecycleError::new(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            format!("declared_status must be one of {}", py_tuple(STATUS_STATES)),
        ));
    };
    if !STATUS_STATES.contains(&declared) {
        return Err(LifecycleError::new(
            CODE_INVALID_RECORD,
            CAUSE_SUBSTITUTION,
            format!("declared_status must be one of {}", py_tuple(STATUS_STATES)),
        ));
    }
    if let Some(supersedes) = body.get("supersedes") {
        if !supersedes.is_null() {
            require_hex(Some(supersedes), "supersedes")?;
        }
    }
    if let Some(artifact) = body.get("artifact") {
        if !artifact.is_null() {
            match artifact {
                J::Str(text) if !text.is_empty() => {}
                _ => {
                    return Err(LifecycleError::new(
                        CODE_INVALID_RECORD,
                        CAUSE_SUBSTITUTION,
                        "artifact must be a non-empty string or null",
                    ))
                }
            }
        }
    }
    match body.get("note") {
        Some(J::Str(_)) => {}
        _ => {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                "note must be a string",
            ))
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    pub statement_digest: String,
    pub object_digest: String,
    pub certificate_digest: String,
    pub semantics: String,
    pub checker: String,
    pub assumptions: Vec<String>,
    pub defeaters: Vec<String>,
    pub dependencies: Vec<String>,
}

fn string_array(value: Option<&J>) -> Vec<String> {
    match value {
        Some(J::Arr(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn evidence_fingerprint(record: &J) -> Fingerprint {
    Fingerprint {
        statement_digest: get_str(record, "statement_digest")
            .unwrap_or("")
            .to_string(),
        object_digest: get_str(record, "object_digest").unwrap_or("").to_string(),
        certificate_digest: get_str(record, "certificate_digest")
            .unwrap_or("")
            .to_string(),
        semantics: get_str(record, "semantics").unwrap_or("").to_string(),
        checker: get_str(record, "checker").unwrap_or("").to_string(),
        assumptions: string_array(record.get("assumptions")),
        defeaters: string_array(record.get("defeaters")),
        dependencies: string_array(record.get("dependencies")),
    }
}

pub fn verdict_for(record: &J, outcome: &str) -> J {
    let mut members: Vec<(String, J)> = IDENTITY_KEYS
        .iter()
        .map(|key| {
            (
                (*key).to_string(),
                record.get(key).cloned().unwrap_or(J::Null),
            )
        })
        .collect();
    members.push(("outcome".to_string(), J::str(outcome)));
    J::Obj(members)
}

pub fn admission_for(record: &J) -> J {
    J::Obj(
        IDENTITY_KEYS
            .iter()
            .map(|key| {
                (
                    (*key).to_string(),
                    record.get(key).cloned().unwrap_or(J::Null),
                )
            })
            .collect(),
    )
}

pub struct DependencyGraph {
    pub records: BTreeMap<String, J>,
    pub nodes: BTreeSet<String>,
    pub edges: BTreeMap<String, BTreeSet<String>>,
}

pub const ASSUMPTION_PREFIX: &str = "assumption:";

impl DependencyGraph {
    pub fn new(records: BTreeMap<String, J>) -> Result<Self, LifecycleError> {
        let mut nodes: BTreeSet<String> = records.keys().cloned().collect();
        let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for rid in records.keys() {
            edges.entry(rid.clone()).or_default();
        }
        for (rid, record) in &records {
            let deps = string_array(record.get("dependencies"));
            for dep in deps {
                if !records.contains_key(&dep) {
                    return Err(LifecycleError::new(
                        CODE_UNKNOWN_RECORD,
                        CAUSE_CHANGED_DEPENDENCY,
                        format!("record {rid} names unknown dependency {dep}"),
                    )
                    .with_record(Some(rid.clone())));
                }
                edges.entry(dep).or_default().insert(rid.clone());
            }
            let assumptions = string_array(record.get("assumptions"));
            for assumption in assumptions {
                let node = format!("{ASSUMPTION_PREFIX}{assumption}");
                nodes.insert(node.clone());
                edges.entry(node).or_default().insert(rid.clone());
            }
        }
        for node in &nodes {
            edges.entry(node.clone()).or_default();
        }
        Ok(DependencyGraph {
            records,
            nodes,
            edges,
        })
    }

    pub fn topological_order(&self) -> Result<Vec<String>, LifecycleError> {
        let mut indegree: BTreeMap<String, i64> =
            self.nodes.iter().map(|n| (n.clone(), 0)).collect();
        for dependents in self.edges.values() {
            for dependent in dependents {
                *indegree.entry(dependent.clone()).or_insert(0) += 1;
            }
        }
        let mut ready: Vec<String> = indegree
            .iter()
            .filter(|(_, degree)| **degree == 0)
            .map(|(node, _)| node.clone())
            .collect();
        ready.sort();
        let mut order: Vec<String> = Vec::new();
        while !ready.is_empty() {
            let node = ready.remove(0);
            order.push(node.clone());
            let mut newly_ready: Vec<String> = Vec::new();
            if let Some(dependents) = self.edges.get(&node) {
                let mut sorted: Vec<String> = dependents.iter().cloned().collect();
                sorted.sort();
                for dependent in sorted {
                    let degree = indegree.entry(dependent.clone()).or_insert(0);
                    *degree -= 1;
                    if *degree == 0 {
                        newly_ready.push(dependent);
                    }
                }
            }
            if !newly_ready.is_empty() {
                ready.extend(newly_ready);
                ready.sort();
            }
        }
        if order.len() != self.nodes.len() {
            let mut stuck: Vec<String> = indegree
                .iter()
                .filter(|(_, degree)| **degree > 0)
                .map(|(node, _)| node.clone())
                .collect();
            stuck.sort();
            let refs: Vec<&str> = stuck.iter().map(String::as_str).collect();
            return Err(LifecycleError::new(
                CODE_DEPENDENCY_CYCLE,
                CAUSE_TRANSITIVE_INVALIDATION,
                format!("dependency cycle among {}", py_str_list(&refs)),
            ));
        }
        Ok(order)
    }

    pub fn dependents(&self, node: &str) -> Vec<String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut stack = vec![node.to_string()];
        while let Some(current) = stack.pop() {
            if let Some(dependents) = self.edges.get(&current) {
                for dependent in dependents {
                    if !seen.contains(dependent) && dependent != node {
                        seen.insert(dependent.clone());
                        stack.push(dependent.clone());
                    }
                }
            }
        }
        seen.into_iter().collect()
    }

    pub fn prerequisites(&self, node: &str) -> Vec<String> {
        let mut reverse: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for source in &self.nodes {
            reverse.entry(source.clone()).or_default();
        }
        for (source, dependents) in &self.edges {
            for dependent in dependents {
                reverse
                    .entry(dependent.clone())
                    .or_default()
                    .insert(source.clone());
            }
        }
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut stack = vec![node.to_string()];
        while let Some(current) = stack.pop() {
            if let Some(prerequisites) = reverse.get(&current) {
                for prereq in prerequisites {
                    if !seen.contains(prereq) && prereq != node {
                        seen.insert(prereq.clone());
                        stack.push(prereq.clone());
                    }
                }
            }
        }
        seen.into_iter().collect()
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub records: BTreeMap<String, J>,
    pub events: Vec<J>,
    pub states: BTreeMap<String, String>,
    pub superseded_by: BTreeMap<String, String>,
    pub reasons: BTreeMap<String, Vec<J>>,
    pub histories: BTreeMap<String, Vec<J>>,
    pub was_admitted: BTreeMap<String, bool>,
    pub checked_seq: BTreeMap<String, i64>,
    pub admitted_seq: BTreeMap<String, i64>,
    pub invalidated_seq: BTreeMap<String, i64>,
    pub revoked_seq: BTreeMap<String, i64>,
    pub superseded_seq: BTreeMap<String, i64>,
    pub check_identity: BTreeMap<String, J>,
    pub restorations: Vec<J>,
    pub failures: Vec<J>,
    pub registry: BTreeMap<String, String>,
}

impl Snapshot {
    pub fn state(&self, record_id: &str) -> Result<String, LifecycleError> {
        if !self.records.contains_key(record_id) {
            return Err(LifecycleError::new(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                format!("unknown evidence record {record_id}"),
            ));
        }
        Ok(self.states.get(record_id).cloned().unwrap_or_default())
    }

    pub fn is_valid(&self, record_id: &str) -> bool {
        self.states.get(record_id).map(String::as_str) == Some(STATE_ADMITTED)
    }

    pub fn valid_records(&self) -> Vec<String> {
        self.states
            .iter()
            .filter(|(_, state)| state.as_str() == STATE_ADMITTED)
            .map(|(rid, _)| rid.clone())
            .collect()
    }

    pub fn stale_records(&self) -> Vec<String> {
        self.states
            .iter()
            .filter(|(rid, state)| {
                self.was_admitted.get(*rid).copied().unwrap_or(false)
                    && state.as_str() != STATE_ADMITTED
            })
            .map(|(rid, _)| rid.clone())
            .collect()
    }

    pub fn obligation_of(&self, record_id: &str) -> String {
        self.records
            .get(record_id)
            .and_then(|record| get_str(record, "statement_digest"))
            .unwrap_or("")
            .to_string()
    }

    fn lost_seq(&self, record_id: &str) -> Option<i64> {
        let mut values: Vec<i64> = Vec::new();
        for map in [
            &self.invalidated_seq,
            &self.revoked_seq,
            &self.superseded_seq,
        ] {
            if let Some(value) = map.get(record_id) {
                values.push(*value);
            }
        }
        values.into_iter().max()
    }

    fn invalid_lost_seq(&self, record_id: &str) -> Option<i64> {
        let mut values: Vec<i64> = Vec::new();
        for map in [&self.invalidated_seq, &self.revoked_seq] {
            if let Some(value) = map.get(record_id) {
                values.push(*value);
            }
        }
        values.into_iter().max()
    }

    pub fn assurance(&self, obligation: &str) -> J {
        let mut admitted: Vec<String> = Vec::new();
        let mut lost: Vec<String> = Vec::new();
        let mut invalid_lost: Vec<String> = Vec::new();
        let mut superseded_lost: Vec<String> = Vec::new();
        for (record_id, record) in &self.records {
            if get_str(record, "statement_digest") != Some(obligation) {
                continue;
            }
            let state = self.states.get(record_id).cloned().unwrap_or_default();
            if state == STATE_ADMITTED {
                admitted.push(record_id.clone());
            }
            if self.was_admitted.get(record_id).copied().unwrap_or(false) && is_terminal(&state) {
                lost.push(record_id.clone());
                if state == STATE_SUPERSEDED {
                    superseded_lost.push(record_id.clone());
                } else {
                    invalid_lost.push(record_id.clone());
                }
            }
        }
        admitted.sort();
        lost.sort();
        invalid_lost.sort();
        superseded_lost.sort();
        let invalid_seq = invalid_lost
            .iter()
            .filter_map(|rid| self.invalid_lost_seq(rid))
            .filter(|seq| *seq != 0)
            .max();
        let assured = !admitted.is_empty();
        let dirty = !lost.is_empty() && !assured;
        let restored = assured
            && invalid_seq.is_some()
            && admitted.iter().any(|rid| {
                self.admitted_seq.get(rid).copied().unwrap_or(-1) > invalid_seq.unwrap()
            });
        let dirty_seq = lost
            .iter()
            .filter_map(|rid| self.lost_seq(rid))
            .filter(|seq| *seq != 0)
            .max();
        J::obj(vec![
            ("obligation", J::str(obligation)),
            ("assured", J::bool(assured)),
            ("dirty", J::bool(dirty)),
            ("restored", J::bool(restored)),
            (
                "valid_records",
                J::arr(admitted.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "lost_records",
                J::arr(lost.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "invalid_lost_records",
                J::arr(invalid_lost.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "superseded_lost_records",
                J::arr(superseded_lost.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "invalid_lost_seq",
                invalid_seq.map(J::int).unwrap_or(J::Null),
            ),
            ("dirty_seq", dirty_seq.map(J::int).unwrap_or(J::Null)),
        ])
    }

    pub fn dirty_obligations(&self) -> Vec<String> {
        let mut obligations: BTreeSet<String> = BTreeSet::new();
        for record in self.records.values() {
            if let Some(obligation) = get_str(record, "statement_digest") {
                obligations.insert(obligation.to_string());
            }
        }
        obligations
            .into_iter()
            .filter(|obligation| {
                self.assurance(obligation)
                    .get("dirty")
                    .and_then(J::as_bool)
                    .unwrap_or(false)
            })
            .collect()
    }

    pub fn restored_obligations(&self) -> Vec<String> {
        let mut restored: BTreeSet<String> = BTreeSet::new();
        for restoration in &self.restorations {
            if let Some(obligation) = get_str(restoration, "obligation") {
                if self
                    .assurance(obligation)
                    .get("assured")
                    .and_then(J::as_bool)
                    .unwrap_or(false)
                {
                    restored.insert(obligation.to_string());
                }
            }
        }
        restored.into_iter().collect()
    }

    pub fn why(&self, record_id: &str) -> Vec<J> {
        self.reasons.get(record_id).cloned().unwrap_or_default()
    }

    pub fn audit_rows(&self) -> Vec<J> {
        let mut rows = Vec::new();
        for (record_id, record) in &self.records {
            rows.push(J::obj(vec![
                ("record", J::str(record_id.clone())),
                (
                    "state",
                    J::str(self.states.get(record_id).cloned().unwrap_or_default()),
                ),
                (
                    "obligation",
                    J::str(get_str(record, "statement_digest").unwrap_or("")),
                ),
                (
                    "object",
                    J::str(get_str(record, "object_digest").unwrap_or("")),
                ),
                (
                    "certificate",
                    J::str(get_str(record, "certificate_digest").unwrap_or("")),
                ),
                ("checker", J::str(get_str(record, "checker").unwrap_or(""))),
                (
                    "semantics",
                    J::str(get_str(record, "semantics").unwrap_or("")),
                ),
                (
                    "superseded_by",
                    self.superseded_by
                        .get(record_id)
                        .map(|s| J::str(s.clone()))
                        .unwrap_or(J::Null),
                ),
                ("reasons", J::arr(self.why(record_id).into_iter().collect())),
            ]));
        }
        rows
    }
}

fn identity_problem(record: &J, identity: &J) -> Option<(String, String, String)> {
    if identity.get("checker") != record.get("checker") {
        return Some((
            CODE_INCOMPATIBLE_CHECKER.into(),
            CAUSE_INCOMPATIBLE_CHECKER.into(),
            "checker version mismatch".into(),
        ));
    }
    if identity.get("semantics") != record.get("semantics") {
        return Some((
            CODE_CHANGED_SEMANTICS.into(),
            CAUSE_CHANGED_SEMANTICS.into(),
            "semantics/model version mismatch".into(),
        ));
    }
    for key in ["object_digest", "certificate_digest", "statement_digest"] {
        if identity.get(key) != record.get(key) {
            return Some((
                CODE_SUBSTITUTION.into(),
                CAUSE_SUBSTITUTION.into(),
                format!("{key} mismatch"),
            ));
        }
    }
    None
}

fn event_seq(event: &J) -> Option<i64> {
    match event.get("seq") {
        Some(J::Int(value)) => Some(*value),
        _ => None,
    }
}

fn event_kind(event: &J) -> String {
    match event.get("kind") {
        Some(J::Str(text)) => text.clone(),
        Some(other) => other.py_str(),
        None => "None".into(),
    }
}

fn event_reason(event: &J) -> String {
    match event.get("reason") {
        Some(J::Str(text)) => text.clone(),
        Some(other) => other.py_str(),
        None => String::new(),
    }
}

fn event_id_value(event: &J) -> J {
    event.get("id").cloned().unwrap_or(J::Null)
}

fn reason_entry(kind: &str, cause: J, reason: String, seq: i64, event: &J) -> J {
    J::obj(vec![
        ("kind", J::str(kind)),
        ("cause", cause),
        ("reason", J::str(reason)),
        ("seq", J::int(seq)),
        ("event", event_id_value(event)),
    ])
}

pub fn replay(events: &[J], upto: Option<i64>) -> Result<Snapshot, LifecycleError> {
    let mut selected: Vec<J> = Vec::new();
    let mut last_seq = 0i64;
    for event in events {
        if !matches!(event, J::Obj(_)) {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                "event lacks an integer seq",
            ));
        }
        let Some(seq) = event_seq(event) else {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                "event lacks an integer seq",
            ));
        };
        if seq <= last_seq {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                "event sequence is not strictly increasing",
            ));
        }
        last_seq = seq;
        if upto.map(|limit| seq <= limit).unwrap_or(true) {
            selected.push(event.clone());
        }
    }
    let mut records: BTreeMap<String, J> = BTreeMap::new();
    let mut states: BTreeMap<String, String> = BTreeMap::new();
    let mut superseded_by: BTreeMap<String, String> = BTreeMap::new();
    let mut reasons: BTreeMap<String, Vec<J>> = BTreeMap::new();
    let mut histories: BTreeMap<String, Vec<J>> = BTreeMap::new();
    let mut was_admitted: BTreeMap<String, bool> = BTreeMap::new();
    let mut checked_seq: BTreeMap<String, i64> = BTreeMap::new();
    let mut admitted_seq: BTreeMap<String, i64> = BTreeMap::new();
    let mut invalidated_seq: BTreeMap<String, i64> = BTreeMap::new();
    let mut revoked_seq: BTreeMap<String, i64> = BTreeMap::new();
    let mut superseded_seq: BTreeMap<String, i64> = BTreeMap::new();
    let mut check_identity: BTreeMap<String, J> = BTreeMap::new();
    let mut restorations: Vec<J> = Vec::new();
    let mut failures: Vec<J> = Vec::new();
    let mut registry: BTreeMap<String, String> = BTreeMap::new();

    fn note(histories: &mut BTreeMap<String, Vec<J>>, record_id: &str, event: &J, seq: i64) {
        if let Some(history) = histories.get_mut(record_id) {
            history.push(J::obj(vec![
                ("seq", J::int(seq)),
                ("kind", J::str(event_kind(event))),
                ("cause", event.get("cause").cloned().unwrap_or(J::Null)),
                ("reason", J::str(event_reason(event))),
                ("event", event_id_value(event)),
            ]));
        }
    }

    fn require_record(
        records: &BTreeMap<String, J>,
        record_id: &Option<J>,
    ) -> Result<String, LifecycleError> {
        let id = match record_id {
            Some(J::Str(text)) => text.clone(),
            Some(other) => other.py_str(),
            None => "None".into(),
        };
        let id_is_str = matches!(record_id, Some(J::Str(_)));
        if !id_is_str || !records.contains_key(&id) {
            return Err(LifecycleError::new(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                format!("event names unknown record {id}"),
            )
            .with_record(if id_is_str { Some(id) } else { None }));
        }
        Ok(id)
    }

    for event in &selected {
        let kind = event_kind(event);
        let seq = event_seq(event).unwrap_or(0);
        let record_id = event.get("record").cloned();
        let identity = match event.get("identity") {
            Some(v @ J::Obj(_)) => v.clone(),
            _ => J::Obj(Vec::new()),
        };
        match kind.as_str() {
            "register" => {
                let Some(body) = event.get("record_body").filter(|v| matches!(v, J::Obj(_))) else {
                    return Err(LifecycleError::new(
                        CODE_INVALID_RECORD,
                        CAUSE_SUBSTITUTION,
                        "register event lacks a record body",
                    ));
                };
                validate_record(body)?;
                let expected = address(body);
                let rid = match &record_id {
                    Some(J::Str(text)) => text.clone(),
                    Some(other) => other.py_str(),
                    None => "None".into(),
                };
                if rid != expected {
                    return Err(LifecycleError::new(
                        CODE_INVALID_RECORD,
                        CAUSE_SUBSTITUTION,
                        "register event record id does not match its body",
                    )
                    .with_record(if matches!(record_id, Some(J::Str(_))) {
                        Some(rid.clone())
                    } else {
                        None
                    }));
                }
                if records.contains_key(&rid) {
                    return Err(LifecycleError::new(
                        CODE_INVALID_RECORD,
                        CAUSE_SUBSTITUTION,
                        "record registered twice",
                    )
                    .with_record(Some(rid)));
                }
                records.insert(rid.clone(), body.clone());
                states.insert(rid.clone(), STATE_CONSTRUCTED.to_string());
                was_admitted.insert(rid.clone(), false);
                histories.insert(rid.clone(), Vec::new());
                note(&mut histories, &rid, event, seq);
            }
            "check" => {
                let rid = require_record(&records, &record_id)?;
                let state = states.get(&rid).cloned().unwrap_or_default();
                if state != STATE_CONSTRUCTED {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        if is_terminal(&state) {
                            CAUSE_STALE_EVIDENCE
                        } else {
                            CAUSE_INTERRUPTION
                        },
                        format!("replay: check on a {state} record"),
                    )
                    .with_record(Some(rid)));
                }
                if identity.get("outcome").and_then(J::as_str) != Some("checked") {
                    return Err(LifecycleError::new(
                        CODE_VERDICT_NOT_CHECKED,
                        CAUSE_INTERRUPTION,
                        "replay: verdict not checked",
                    ));
                }
                if let Some((code, cause, message)) =
                    identity_problem(records.get(&rid).unwrap(), &identity)
                {
                    return Err(
                        LifecycleError::new(&code, &cause, format!("replay: {message}"))
                            .with_record(Some(rid)),
                    );
                }
                let record = records.get(&rid).unwrap();
                if let Some(artifact) = get_nonempty_str(record, "artifact") {
                    if let Some(observed_registry) = registry.get(artifact) {
                        if let Some(observed) = identity.get("observed_artifact_digest") {
                            if !observed.is_null() && observed.as_str() != Some(observed_registry) {
                                return Err(LifecycleError::new(
                                    CODE_CONCURRENT_MODIFICATION,
                                    CAUSE_CONCURRENT_MODIFICATION,
                                    "replay: verdict observed a different artifact",
                                )
                                .with_record(Some(rid)));
                            }
                        }
                        if observed_registry != get_str(record, "object_digest").unwrap_or("") {
                            return Err(LifecycleError::new(
                                CODE_CONCURRENT_MODIFICATION,
                                CAUSE_CONCURRENT_MODIFICATION,
                                "replay: artifact no longer matches the evidence",
                            )
                            .with_record(Some(rid)));
                        }
                    }
                }
                states.insert(rid.clone(), STATE_CHECKED.to_string());
                checked_seq.insert(rid.clone(), seq);
                check_identity.insert(rid.clone(), identity.clone());
                note(&mut histories, &rid, event, seq);
            }
            "admit" => {
                let rid = require_record(&records, &record_id)?;
                let state = states.get(&rid).cloned().unwrap_or_default();
                if state == STATE_CONSTRUCTED {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        CAUSE_INTERRUPTION,
                        "replay: admission without a check",
                    )
                    .with_record(Some(rid)));
                }
                if state != STATE_CHECKED {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        if is_terminal(&state) {
                            CAUSE_STALE_EVIDENCE
                        } else {
                            CAUSE_INTERRUPTION
                        },
                        format!("replay: admission on a {state} record"),
                    )
                    .with_record(Some(rid)));
                }
                let record = records.get(&rid).unwrap().clone();
                if let Some((code, cause, message)) = identity_problem(&record, &identity) {
                    return Err(
                        LifecycleError::new(&code, &cause, format!("replay: {message}"))
                            .with_record(Some(rid)),
                    );
                }
                let Some(checked) = check_identity.get(&rid) else {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        CAUSE_INTERRUPTION,
                        "replay: no verdict",
                    )
                    .with_record(Some(rid)));
                };
                for key in IDENTITY_KEYS {
                    if identity.get(key) != checked.get(key) {
                        return Err(LifecycleError::new(
                            CODE_SUBSTITUTION,
                            CAUSE_SUBSTITUTION,
                            format!("replay: admission {key} differs from the checked verdict"),
                        )
                        .with_record(Some(rid)));
                    }
                }
                if let Some(artifact) = get_nonempty_str(&record, "artifact") {
                    if let Some(current) = registry.get(artifact) {
                        if current != get_str(&record, "object_digest").unwrap_or("") {
                            return Err(LifecycleError::new(
                                CODE_CONCURRENT_MODIFICATION,
                                CAUSE_CONCURRENT_MODIFICATION,
                                "replay: artifact no longer matches the evidence",
                            )
                            .with_record(Some(rid)));
                        }
                    }
                }
                for dep in string_array(record.get("dependencies")) {
                    if states.get(&dep).map(String::as_str) != Some(STATE_ADMITTED) {
                        return Err(LifecycleError::new(
                            CODE_DEPENDENCY_NOT_ADMITTED,
                            CAUSE_CHANGED_DEPENDENCY,
                            format!("replay: dependency {dep} is not admitted"),
                        )
                        .with_record(Some(rid)));
                    }
                }
                states.insert(rid.clone(), STATE_ADMITTED.to_string());
                admitted_seq.insert(rid.clone(), seq);
                was_admitted.insert(rid.clone(), true);
                note(&mut histories, &rid, event, seq);
            }
            "invalidate" => {
                let rid = require_record(&records, &record_id)?;
                let state = states.get(&rid).cloned().unwrap_or_default();
                if !is_active(&state) {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        CAUSE_STALE_EVIDENCE,
                        format!("replay: cannot invalidate a {state} record"),
                    )
                    .with_record(Some(rid)));
                }
                states.insert(rid.clone(), STATE_INVALIDATED.to_string());
                invalidated_seq.insert(rid.clone(), seq);
                reasons.entry(rid.clone()).or_default().push(reason_entry(
                    "invalidate",
                    event.get("cause").cloned().unwrap_or(J::Null),
                    event_reason(event),
                    seq,
                    event,
                ));
                note(&mut histories, &rid, event, seq);
            }
            "revoke" => {
                let rid = require_record(&records, &record_id)?;
                let state = states.get(&rid).cloned().unwrap_or_default();
                if state == STATE_REVOKED {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        CAUSE_STALE_EVIDENCE,
                        "replay: already revoked",
                    )
                    .with_record(Some(rid)));
                }
                states.insert(rid.clone(), STATE_REVOKED.to_string());
                revoked_seq.insert(rid.clone(), seq);
                reasons.entry(rid.clone()).or_default().push(reason_entry(
                    "revoke",
                    event.get("cause").cloned().unwrap_or(J::Null),
                    event_reason(event),
                    seq,
                    event,
                ));
                note(&mut histories, &rid, event, seq);
            }
            "supersede" => {
                let rid = require_record(&records, &record_id)?;
                let state = states.get(&rid).cloned().unwrap_or_default();
                if !is_active(&state) {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        CAUSE_STALE_EVIDENCE,
                        format!("replay: cannot supersede a {state} record"),
                    )
                    .with_record(Some(rid)));
                }
                let replacement = identity.get("superseded_by").and_then(J::as_str);
                let Some(replacement) = replacement else {
                    return Err(LifecycleError::new(
                        CODE_SUPERSESSION_POINTER,
                        CAUSE_SUBSTITUTION,
                        "replay: supersession names an unknown replacement",
                    )
                    .with_record(Some(rid)));
                };
                if !records.contains_key(replacement) {
                    return Err(LifecycleError::new(
                        CODE_SUPERSESSION_POINTER,
                        CAUSE_SUBSTITUTION,
                        "replay: supersession names an unknown replacement",
                    )
                    .with_record(Some(rid)));
                }
                let replacement_record = records.get(replacement).unwrap();
                if get_str(replacement_record, "supersedes") != Some(rid.as_str()) {
                    return Err(LifecycleError::new(
                        CODE_SUPERSESSION_POINTER,
                        CAUSE_SUBSTITUTION,
                        "replay: replacement does not point at the superseded record",
                    )
                    .with_record(Some(rid)));
                }
                if string_array(replacement_record.get("dependencies")).contains(&rid) {
                    return Err(LifecycleError::new(
                        CODE_SUPERSESSION_POINTER,
                        CAUSE_CHANGED_DEPENDENCY,
                        "replay: replacement depends on the record it supersedes",
                    )
                    .with_record(Some(rid)));
                }
                states.insert(rid.clone(), STATE_SUPERSEDED.to_string());
                superseded_by.insert(rid.clone(), replacement.to_string());
                superseded_seq.insert(rid.clone(), seq);
                let mut entry = reason_entry(
                    "supersede",
                    J::str("supersession"),
                    event_reason(event),
                    seq,
                    event,
                );
                entry.insert("superseded_by", J::str(replacement));
                reasons.entry(rid.clone()).or_default().push(entry);
                note(&mut histories, &rid, event, seq);
            }
            "restore" => {
                let rid = require_record(&records, &record_id)?;
                let state = states.get(&rid).cloned().unwrap_or_default();
                if state != STATE_ADMITTED {
                    return Err(LifecycleError::new(
                        CODE_ILLEGAL_TRANSITION,
                        CAUSE_STALE_EVIDENCE,
                        "replay: restoration names a record that is not admitted",
                    )
                    .with_record(Some(rid)));
                }
                let related: Vec<J> = match event.get("related") {
                    Some(J::Arr(items)) => items.clone(),
                    _ => Vec::new(),
                };
                restorations.push(J::obj(vec![
                    ("seq", J::int(seq)),
                    ("record", J::str(rid.clone())),
                    (
                        "obligation",
                        J::str(
                            get_str(records.get(&rid).unwrap(), "statement_digest").unwrap_or(""),
                        ),
                    ),
                    ("related", J::Arr(related)),
                    ("reason", J::str(event_reason(event))),
                    ("event", event_id_value(event)),
                ]));
                note(&mut histories, &rid, event, seq);
            }
            "refusal" => {
                let record_id_string = match &record_id {
                    Some(J::Str(text)) => Some(text.clone()),
                    _ => None,
                };
                let detail = match identity.get("detail") {
                    Some(v @ J::Obj(_)) => v.clone(),
                    _ => J::Obj(Vec::new()),
                };
                failures.push(J::obj(vec![
                    ("seq", J::int(seq)),
                    ("code", identity.get("code").cloned().unwrap_or(J::Null)),
                    ("cause", event.get("cause").cloned().unwrap_or(J::Null)),
                    ("message", J::str(event_reason(event))),
                    ("record", record_id.clone().unwrap_or(J::Null)),
                    ("detail", detail),
                    ("event", event_id_value(event)),
                ]));
                if let Some(rid) = record_id_string {
                    note(&mut histories, &rid, event, seq);
                }
            }
            "change" => {
                if let Some(J::Str(rid)) = &record_id {
                    if records.contains_key(rid) {
                        note(&mut histories, rid, event, seq);
                    }
                }
            }
            "observe" => {
                if let (Some(artifact), Some(digest)) = (
                    identity.get("artifact").and_then(J::as_str),
                    identity.get("digest").and_then(J::as_str),
                ) {
                    registry.insert(artifact.to_string(), digest.to_string());
                }
            }
            other => {
                return Err(LifecycleError::new(
                    CODE_INVALID_RECORD,
                    CAUSE_SUBSTITUTION,
                    format!(
                        "unknown event kind {}",
                        event
                            .get("kind")
                            .map(J::py_repr)
                            .unwrap_or_else(|| "None".into())
                    ),
                ));
            }
        }
    }
    Ok(Snapshot {
        records,
        events: selected,
        states,
        superseded_by,
        reasons,
        histories,
        was_admitted,
        checked_seq,
        admitted_seq,
        invalidated_seq,
        revoked_seq,
        superseded_seq,
        check_identity,
        restorations,
        failures,
        registry,
    })
}

#[derive(Debug, Clone, Default)]
pub struct Lifecycle {
    records: BTreeMap<String, J>,
    events: Vec<J>,
    seq: i64,
    registry: BTreeMap<String, String>,
    snapshot_cache: Option<Snapshot>,
}

impl Lifecycle {
    pub fn new() -> Self {
        Lifecycle::default()
    }

    #[allow(clippy::too_many_arguments)]
    fn append(
        &mut self,
        kind: &str,
        at: &str,
        record: Option<&str>,
        cause: Option<&str>,
        reason: &str,
        related: &[String],
        identity: J,
        record_body: Option<&J>,
    ) -> String {
        self.seq += 1;
        let related_sorted: Vec<J> = related
            .iter()
            .cloned()
            .collect::<BTreeSet<String>>()
            .into_iter()
            .map(J::str)
            .collect();
        let mut members = vec![
            ("schema".to_string(), J::str(SCHEMA_EVENT)),
            ("seq".to_string(), J::int(self.seq)),
            ("kind".to_string(), J::str(kind)),
            ("at".to_string(), J::str(at)),
            ("record".to_string(), record.map(J::str).unwrap_or(J::Null)),
            ("cause".to_string(), cause.map(J::str).unwrap_or(J::Null)),
            ("reason".to_string(), J::str(reason)),
            ("related".to_string(), J::Arr(related_sorted)),
            ("identity".to_string(), identity),
        ];
        if let Some(body) = record_body {
            members.push(("record_body".to_string(), body.clone()));
        }
        let body = J::Obj(members);
        let event_id = address(&body);
        let mut event_members = vec![("id".to_string(), J::str(event_id.clone()))];
        if let J::Obj(body_members) = &body {
            event_members.extend(body_members.clone());
        }
        self.events.push(J::Obj(event_members));
        self.snapshot_cache = None;
        event_id
    }

    fn refuse(
        &mut self,
        code: &str,
        cause: &str,
        message: impl Into<String>,
        at: &str,
        record: Option<&str>,
        detail: J,
    ) -> LifecycleError {
        let message = message.into();
        let identity = J::obj(vec![("code", J::str(code)), ("detail", detail.clone())]);
        self.append(
            "refusal",
            at,
            record,
            Some(cause),
            &message,
            &[],
            identity,
            None,
        );
        LifecycleError {
            code: code.to_string(),
            cause: cause.to_string(),
            message,
            record: record.map(str::to_string),
            detail,
        }
    }

    fn require(&mut self, record_id: &str, at: &str) -> Result<J, LifecycleError> {
        if let Some(record) = self.records.get(record_id) {
            return Ok(record.clone());
        }
        let error = self.refuse(
            CODE_UNKNOWN_RECORD,
            CAUSE_STALE_EVIDENCE,
            format!("unknown evidence record {record_id}"),
            at,
            Some(record_id),
            J::Obj(Vec::new()),
        );
        Err(error)
    }

    fn check_concurrency(
        &mut self,
        record: &J,
        record_id: &str,
        at: &str,
        phase: &str,
    ) -> Result<(), LifecycleError> {
        let Some(artifact) = get_nonempty_str(record, "artifact") else {
            return Ok(());
        };
        let Some(current) = self.registry.get(artifact).cloned() else {
            return Ok(());
        };
        if current != get_str(record, "object_digest").unwrap_or("") {
            let error = self.refuse(
                CODE_CONCURRENT_MODIFICATION,
                CAUSE_CONCURRENT_MODIFICATION,
                "the artefact changed after the evidence was bound to it",
                at,
                Some(record_id),
                J::obj(vec![
                    ("phase", J::str(phase)),
                    ("artifact", J::str(artifact)),
                    (
                        "evidence",
                        J::str(get_str(record, "object_digest").unwrap_or("")),
                    ),
                    ("observed", J::str(current)),
                ]),
            );
            return Err(error);
        }
        Ok(())
    }

    pub fn register(&mut self, body: &J) -> Result<String, LifecycleError> {
        validate_record(body)?;
        let record_id = address(body);
        if self.records.contains_key(&record_id) {
            return Ok(record_id);
        }
        let created_at = get_str(body, "created_at").unwrap_or("").to_string();
        let dependencies = string_array(body.get("dependencies"));
        for dep in dependencies {
            if !self.records.contains_key(&dep) {
                let error = self.refuse(
                    CODE_UNKNOWN_RECORD,
                    CAUSE_CHANGED_DEPENDENCY,
                    format!("record names unknown dependency {dep}"),
                    &created_at,
                    Some(&record_id),
                    J::obj(vec![("dependency", J::str(dep))]),
                );
                return Err(error);
            }
        }
        let mut trial = self.records.clone();
        trial.insert(record_id.clone(), body.clone());
        let graph_result = DependencyGraph::new(trial).and_then(|g| g.topological_order());
        if let Err(error) = graph_result {
            let refused = self.refuse(
                &error.code,
                &error.cause,
                error.message,
                &created_at,
                Some(&record_id),
                error.detail,
            );
            return Err(refused);
        }
        self.records.insert(record_id.clone(), body.clone());
        let note = get_str(body, "note").unwrap_or("").to_string();
        self.append(
            "register",
            &created_at,
            Some(&record_id),
            None,
            &note,
            &[],
            J::Obj(Vec::new()),
            Some(body),
        );
        Ok(record_id)
    }

    pub fn check(
        &mut self,
        record_id: &str,
        verdict: &J,
        at: &str,
    ) -> Result<String, LifecycleError> {
        let record = self.require(record_id, at)?;
        let snapshot = self.snapshot(None)?;
        let state = snapshot.states.get(record_id).cloned().unwrap_or_default();
        if state != STATE_CONSTRUCTED {
            let cause = if is_terminal(&state) {
                CAUSE_STALE_EVIDENCE
            } else {
                CAUSE_INTERRUPTION
            };
            let error = self.refuse(
                CODE_ILLEGAL_TRANSITION,
                cause,
                format!("checking requires a constructed record, this one is {state}"),
                at,
                Some(record_id),
                J::obj(vec![("from", J::str(state)), ("to", J::str(STATE_CHECKED))]),
            );
            return Err(error);
        }
        let outcome = verdict.get("outcome").cloned().unwrap_or(J::Null);
        if outcome.as_str() != Some("checked") {
            let error = self.refuse(
                CODE_VERDICT_NOT_CHECKED,
                CAUSE_INTERRUPTION,
                "the supplied verdict did not report a completed check",
                at,
                Some(record_id),
                J::obj(vec![("outcome", outcome)]),
            );
            return Err(error);
        }
        if let Some((code, cause, message)) = identity_problem(&record, verdict) {
            let error = self.refuse(
                &code,
                &cause,
                message,
                at,
                Some(record_id),
                J::obj(vec![("phase", J::str("check"))]),
            );
            return Err(error);
        }
        self.check_concurrency(&record, record_id, at, "check")?;
        let mut identity_members: Vec<(String, J)> = IDENTITY_KEYS
            .iter()
            .map(|key| {
                (
                    (*key).to_string(),
                    verdict.get(key).cloned().unwrap_or(J::Null),
                )
            })
            .collect();
        identity_members.push(("outcome".to_string(), J::str("checked")));
        if let Some(artifact) = get_nonempty_str(&record, "artifact") {
            if let Some(current) = self.registry.get(artifact) {
                identity_members.push((
                    "observed_artifact_digest".to_string(),
                    J::str(current.clone()),
                ));
            }
        }
        Ok(self.append(
            "check",
            at,
            Some(record_id),
            None,
            "",
            &[],
            J::Obj(identity_members),
            None,
        ))
    }

    pub fn admit(
        &mut self,
        record_id: &str,
        admission: Option<&J>,
        at: &str,
    ) -> Result<String, LifecycleError> {
        let record = self.require(record_id, at)?;
        let snapshot = self.snapshot(None)?;
        let state = snapshot.states.get(record_id).cloned().unwrap_or_default();
        if state == STATE_CONSTRUCTED {
            let error = self.refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_INTERRUPTION,
                "admission requires a completed check first",
                at,
                Some(record_id),
                J::obj(vec![
                    ("from", J::str(state)),
                    ("to", J::str(STATE_ADMITTED)),
                ]),
            );
            return Err(error);
        }
        if is_terminal(&state) {
            let error = self.refuse(
                CODE_STALE_EVIDENCE,
                CAUSE_STALE_EVIDENCE,
                format!("cannot admit a {state} record; stale evidence is not restored"),
                at,
                Some(record_id),
                J::obj(vec![("from", J::str(state))]),
            );
            return Err(error);
        }
        if state != STATE_CHECKED {
            let error = self.refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_INTERRUPTION,
                format!("admission requires a checked record, this one is {state}"),
                at,
                Some(record_id),
                J::obj(vec![
                    ("from", J::str(state)),
                    ("to", J::str(STATE_ADMITTED)),
                ]),
            );
            return Err(error);
        }
        let admission_value = match admission {
            Some(value) if matches!(value, J::Obj(_)) => value.clone(),
            _ => snapshot
                .check_identity
                .get(record_id)
                .cloned()
                .unwrap_or_else(|| J::Obj(Vec::new())),
        };
        if let Some((code, cause, message)) = identity_problem(&record, &admission_value) {
            let error = self.refuse(
                &code,
                &cause,
                message,
                at,
                Some(record_id),
                J::obj(vec![("phase", J::str("admission"))]),
            );
            return Err(error);
        }
        let Some(checked) = snapshot.check_identity.get(record_id) else {
            let error = self.refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_INTERRUPTION,
                "no recorded verdict exists for this record",
                at,
                Some(record_id),
                J::Obj(Vec::new()),
            );
            return Err(error);
        };
        for key in IDENTITY_KEYS {
            if admission_value.get(key) != checked.get(key) {
                let error = self.refuse(
                    CODE_SUBSTITUTION,
                    CAUSE_SUBSTITUTION,
                    format!("admission {key} differs from the checked verdict"),
                    at,
                    Some(record_id),
                    J::obj(vec![("key", J::str(*key))]),
                );
                return Err(error);
            }
        }
        self.check_concurrency(&record, record_id, at, "admission")?;
        for dep in string_array(record.get("dependencies")) {
            if snapshot.states.get(&dep).map(String::as_str) != Some(STATE_ADMITTED) {
                let dep_state = snapshot
                    .states
                    .get(&dep)
                    .map(|s| J::str(s.clone()))
                    .unwrap_or(J::Null);
                let error = self.refuse(
                    CODE_DEPENDENCY_NOT_ADMITTED,
                    CAUSE_CHANGED_DEPENDENCY,
                    format!("dependency {dep} is not admitted"),
                    at,
                    Some(record_id),
                    J::obj(vec![("dependency", J::str(dep)), ("state", dep_state)]),
                );
                return Err(error);
            }
        }
        let obligation = get_str(&record, "statement_digest")
            .unwrap_or("")
            .to_string();
        let info_before = snapshot.assurance(&obligation);
        let dirty_before = info_before
            .get("dirty")
            .and_then(J::as_bool)
            .unwrap_or(false);
        let invalid_lost_records = string_array(info_before.get("invalid_lost_records"));
        if dirty_before {
            let fingerprint = evidence_fingerprint(&record);
            for lost in &invalid_lost_records {
                if let Some(lost_record) = self.records.get(lost) {
                    if evidence_fingerprint(lost_record) == fingerprint {
                        let error = self.refuse(
                            CODE_STALE_EVIDENCE,
                            CAUSE_STALE_EVIDENCE,
                            "resubmitted evidence is identical to invalidated evidence",
                            at,
                            Some(record_id),
                            J::obj(vec![("lost", J::str(lost.clone()))]),
                        );
                        return Err(error);
                    }
                }
            }
        }
        let mut identity_members: Vec<(String, J)> = IDENTITY_KEYS
            .iter()
            .map(|key| {
                (
                    (*key).to_string(),
                    admission_value.get(key).cloned().unwrap_or(J::Null),
                )
            })
            .collect();
        identity_members.push(("outcome".to_string(), J::str("checked")));
        if let Some(artifact) = get_nonempty_str(&record, "artifact") {
            if let Some(current) = self.registry.get(artifact) {
                identity_members.push((
                    "observed_artifact_digest".to_string(),
                    J::str(current.clone()),
                ));
            }
        }
        let event_id = self.append(
            "admit",
            at,
            Some(record_id),
            None,
            "",
            &[],
            J::Obj(identity_members),
            None,
        );
        if dirty_before {
            if let Some(J::Int(_)) = info_before.get("invalid_lost_seq") {
                self.append(
                    "restore",
                    at,
                    Some(record_id),
                    None,
                    &format!("newly admitted evidence restores obligation {obligation}"),
                    &invalid_lost_records,
                    J::Obj(Vec::new()),
                    None,
                );
            }
        }
        Ok(event_id)
    }

    pub fn matching_records(&self, kind: &str, value: &str) -> Result<Vec<String>, LifecycleError> {
        if change_cause(kind).is_none() {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                format!(
                    "unknown change kind {}; expected one of {}",
                    crate::tools::gov_util::py_repr(kind),
                    py_tuple(CHANGE_KINDS)
                ),
            ));
        }
        let mut matches: Vec<String> = Vec::new();
        for (record_id, record) in &self.records {
            let matched = match kind {
                "artifact" => get_str(record, "object_digest") == Some(value),
                "statement" => get_str(record, "statement_digest") == Some(value),
                "certificate" => get_str(record, "certificate_digest") == Some(value),
                "semantics" => get_str(record, "semantics") == Some(value),
                "checker" => get_str(record, "checker") == Some(value),
                "assumption" => {
                    string_array(record.get("assumptions")).contains(&value.to_string())
                }
                "dependency" => {
                    string_array(record.get("dependencies")).contains(&value.to_string())
                }
                "record" => record_id == value,
                _ => false,
            };
            if matched {
                matches.push(record_id.clone());
            }
        }
        matches.sort();
        Ok(matches)
    }

    pub fn affected_ids(&self, kind: &str, value: &str) -> Result<Vec<String>, LifecycleError> {
        let direct = self.matching_records(kind, value)?;
        let graph = self.graph()?;
        let mut affected: BTreeSet<String> = direct.iter().cloned().collect();
        for record_id in &direct {
            for dependent in graph.dependents(record_id) {
                affected.insert(dependent);
            }
        }
        Ok(affected.into_iter().collect())
    }

    pub fn plan_reverification(&self, kind: &str, value: &str) -> Result<J, LifecycleError> {
        let affected = self.affected_ids(kind, value)?;
        let mut obligations: BTreeSet<String> = BTreeSet::new();
        for rid in &affected {
            if let Some(record) = self.records.get(rid) {
                if let Some(obligation) = get_str(record, "statement_digest") {
                    obligations.insert(obligation.to_string());
                }
            }
        }
        let affected_set: BTreeSet<String> = affected.iter().cloned().collect();
        let unaffected: Vec<String> = self
            .records
            .keys()
            .filter(|rid| !affected_set.contains(*rid))
            .cloned()
            .collect();
        Ok(J::obj(vec![
            ("kind", J::str(kind)),
            ("value", J::str(value)),
            (
                "affected_records",
                J::arr(affected.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "obligations",
                J::arr(obligations.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "unaffected_records",
                J::arr(unaffected.into_iter().map(J::str).collect()),
            ),
        ]))
    }

    fn invalidate_roots(
        &mut self,
        root_causes: &BTreeMap<String, String>,
        reason: &str,
        at: &str,
    ) -> Result<J, LifecycleError> {
        for cause in root_causes.values() {
            if !CAUSES.contains(&cause.as_str()) {
                return Err(LifecycleError::new(
                    CODE_INVALID_RECORD,
                    CAUSE_SUBSTITUTION,
                    format!(
                        "unknown cause class {}",
                        crate::tools::gov_util::py_repr(cause)
                    ),
                ));
            }
        }
        let graph = self.graph()?;
        let roots: Vec<String> = root_causes.keys().cloned().collect();
        let mut transitive_root: BTreeMap<String, String> = BTreeMap::new();
        for root in &roots {
            for dependent in graph.dependents(root) {
                if !root_causes.contains_key(&dependent)
                    && !transitive_root.contains_key(&dependent)
                {
                    transitive_root.insert(dependent, root.clone());
                }
            }
        }
        let active: BTreeSet<String> = self
            .snapshot(None)?
            .states
            .iter()
            .filter(|(_, state)| is_active(state))
            .map(|(rid, _)| rid.clone())
            .collect();
        let mut direct_done: Vec<String> = Vec::new();
        let mut transitive_done: Vec<String> = Vec::new();
        for record_id in &roots {
            if active.contains(record_id) {
                self.append(
                    "invalidate",
                    at,
                    Some(record_id),
                    Some(&root_causes[record_id]),
                    reason,
                    &[],
                    J::Obj(Vec::new()),
                    None,
                );
                direct_done.push(record_id.clone());
            }
        }
        for (record_id, root) in &transitive_root {
            if active.contains(record_id) {
                self.append(
                    "invalidate",
                    at,
                    Some(record_id),
                    Some(CAUSE_TRANSITIVE_INVALIDATION),
                    &format!("depends on {root}: {reason}"),
                    &[],
                    J::Obj(Vec::new()),
                    None,
                );
                transitive_done.push(record_id.clone());
            }
        }
        direct_done.sort();
        transitive_done.sort();
        let affected_set: BTreeSet<String> = direct_done
            .iter()
            .chain(transitive_done.iter())
            .cloned()
            .collect();
        let affected: Vec<String> = affected_set.iter().cloned().collect();
        let preserved: Vec<String> = self
            .records
            .keys()
            .filter(|rid| !affected_set.contains(*rid))
            .cloned()
            .collect();
        Ok(J::obj(vec![
            (
                "direct",
                J::arr(direct_done.into_iter().map(J::str).collect()),
            ),
            (
                "transitive",
                J::arr(transitive_done.into_iter().map(J::str).collect()),
            ),
            (
                "affected",
                J::arr(affected.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "preserved",
                J::arr(preserved.into_iter().map(J::str).collect()),
            ),
        ]))
    }

    pub fn invalidate(
        &mut self,
        record_id: &str,
        cause: &str,
        reason: &str,
        at: &str,
    ) -> Result<J, LifecycleError> {
        self.require(record_id, at)?;
        let mut roots = BTreeMap::new();
        roots.insert(record_id.to_string(), cause.to_string());
        self.invalidate_roots(&roots, reason, at)
    }

    pub fn invalidate_change(
        &mut self,
        kind: &str,
        value: &str,
        at: &str,
        reason: Option<&str>,
        cause: Option<&str>,
    ) -> Result<J, LifecycleError> {
        let direct = self.matching_records(kind, value)?;
        let affected = self.affected_ids(kind, value)?;
        let reason_text = reason
            .map(str::to_string)
            .unwrap_or_else(|| format!("{kind} changed: {value}"));
        let cause_text = match cause {
            Some(cause) => cause.to_string(),
            None => change_cause(kind).unwrap_or("").to_string(),
        };
        self.append(
            "change",
            at,
            None,
            None,
            &reason_text,
            &[],
            J::obj(vec![
                ("kind", J::str(kind)),
                ("value", J::str(value)),
                (
                    "direct",
                    J::arr(direct.iter().map(|r| J::str(r.clone())).collect()),
                ),
                (
                    "affected",
                    J::arr(affected.iter().map(|r| J::str(r.clone())).collect()),
                ),
            ]),
            None,
        );
        if direct.is_empty() {
            let preserved: Vec<J> = self.records.keys().cloned().map(J::str).collect();
            return Ok(J::obj(vec![
                ("direct", J::Arr(Vec::new())),
                ("transitive", J::Arr(Vec::new())),
                ("affected", J::Arr(Vec::new())),
                ("preserved", J::Arr(preserved)),
            ]));
        }
        let mut roots = BTreeMap::new();
        for rid in direct {
            roots.insert(rid, cause_text.clone());
        }
        self.invalidate_roots(&roots, &reason_text, at)
    }

    pub fn revoke(&mut self, record_id: &str, reason: &str, at: &str) -> Result<J, LifecycleError> {
        self.require(record_id, at)?;
        let state = self
            .snapshot(None)?
            .states
            .get(record_id)
            .cloned()
            .unwrap_or_default();
        if state == STATE_REVOKED {
            let error = self.refuse(
                CODE_ILLEGAL_TRANSITION,
                CAUSE_STALE_EVIDENCE,
                "record is already revoked",
                at,
                Some(record_id),
                J::Obj(Vec::new()),
            );
            return Err(error);
        }
        self.append(
            "revoke",
            at,
            Some(record_id),
            Some(CAUSE_REVOKED_CERTIFICATE),
            reason,
            &[],
            J::Obj(Vec::new()),
            None,
        );
        let graph = self.graph()?;
        let dependents = graph.dependents(record_id);
        let active: BTreeSet<String> = self
            .snapshot(None)?
            .states
            .iter()
            .filter(|(_, state)| is_active(state))
            .map(|(rid, _)| rid.clone())
            .collect();
        let mut invalidated: Vec<String> = Vec::new();
        for dependent in dependents {
            if active.contains(&dependent) {
                self.append(
                    "invalidate",
                    at,
                    Some(&dependent),
                    Some(CAUSE_TRANSITIVE_INVALIDATION),
                    &format!("depends on revoked certificate {record_id}"),
                    &[],
                    J::Obj(Vec::new()),
                    None,
                );
                invalidated.push(dependent);
            }
        }
        invalidated.sort();
        let mut affected_set: BTreeSet<String> = BTreeSet::new();
        affected_set.insert(record_id.to_string());
        for item in &invalidated {
            affected_set.insert(item.clone());
        }
        let affected: Vec<String> = affected_set.iter().cloned().collect();
        let preserved: Vec<String> = self
            .records
            .keys()
            .filter(|rid| !affected_set.contains(*rid))
            .cloned()
            .collect();
        Ok(J::obj(vec![
            ("revoked", J::str(record_id)),
            (
                "transitive",
                J::arr(invalidated.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "affected",
                J::arr(affected.into_iter().map(J::str).collect()),
            ),
            (
                "preserved",
                J::arr(preserved.into_iter().map(J::str).collect()),
            ),
        ]))
    }

    pub fn supersede(
        &mut self,
        old_id: &str,
        new_id: &str,
        reason: &str,
        at: &str,
    ) -> Result<J, LifecycleError> {
        self.require(old_id, at)?;
        let new_record = self.require(new_id, at)?;
        if old_id == new_id {
            let error = self.refuse(
                CODE_SUPERSESSION_POINTER,
                CAUSE_SUBSTITUTION,
                "a record cannot supersede itself",
                at,
                Some(old_id),
                J::Obj(Vec::new()),
            );
            return Err(error);
        }
        if get_str(&new_record, "supersedes") != Some(old_id) {
            let error = self.refuse(
                CODE_SUPERSESSION_POINTER,
                CAUSE_SUBSTITUTION,
                "the replacement record does not point at the record it supersedes",
                at,
                Some(new_id),
                J::obj(vec![("old", J::str(old_id))]),
            );
            return Err(error);
        }
        if string_array(new_record.get("dependencies")).contains(&old_id.to_string()) {
            let error = self.refuse(
                CODE_SUPERSESSION_POINTER,
                CAUSE_CHANGED_DEPENDENCY,
                "a superseding record must not depend on the record it supersedes",
                at,
                Some(new_id),
                J::Obj(Vec::new()),
            );
            return Err(error);
        }
        let state = self
            .snapshot(None)?
            .states
            .get(old_id)
            .cloned()
            .unwrap_or_default();
        if is_terminal(&state) {
            let error = self.refuse(
                CODE_STALE_EVIDENCE,
                CAUSE_STALE_EVIDENCE,
                format!("cannot supersede a {state} record"),
                at,
                Some(old_id),
                J::Obj(Vec::new()),
            );
            return Err(error);
        }
        self.append(
            "supersede",
            at,
            Some(old_id),
            None,
            reason,
            &[new_id.to_string()],
            J::obj(vec![("superseded_by", J::str(new_id))]),
            None,
        );
        let graph = self.graph()?;
        let dependents: Vec<String> = graph
            .dependents(old_id)
            .into_iter()
            .filter(|dep| dep != new_id)
            .collect();
        let active: BTreeSet<String> = self
            .snapshot(None)?
            .states
            .iter()
            .filter(|(_, state)| is_active(state))
            .map(|(rid, _)| rid.clone())
            .collect();
        let mut invalidated: Vec<String> = Vec::new();
        for dependent in dependents {
            if active.contains(&dependent) {
                self.append(
                    "invalidate",
                    at,
                    Some(&dependent),
                    Some(CAUSE_TRANSITIVE_INVALIDATION),
                    &format!("depends on superseded record {old_id}"),
                    &[],
                    J::Obj(Vec::new()),
                    None,
                );
                invalidated.push(dependent);
            }
        }
        invalidated.sort();
        let mut affected_set: BTreeSet<String> = BTreeSet::new();
        affected_set.insert(old_id.to_string());
        for item in &invalidated {
            affected_set.insert(item.clone());
        }
        let affected: Vec<String> = affected_set.iter().cloned().collect();
        let preserved: Vec<String> = self
            .records
            .keys()
            .filter(|rid| !invalidated.contains(*rid) && rid.as_str() != old_id)
            .cloned()
            .collect();
        Ok(J::obj(vec![
            ("superseded", J::str(old_id)),
            ("by", J::str(new_id)),
            (
                "transitive",
                J::arr(invalidated.iter().map(|r| J::str(r.clone())).collect()),
            ),
            (
                "affected",
                J::arr(affected.into_iter().map(J::str).collect()),
            ),
            (
                "preserved",
                J::arr(preserved.into_iter().map(J::str).collect()),
            ),
        ]))
    }

    pub fn observe(
        &mut self,
        artifact: &str,
        digest: &str,
        at: &str,
    ) -> Result<String, LifecycleError> {
        if artifact.is_empty() {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                "artifact must be a non-empty string",
            ));
        }
        if !is_hex64(&J::str(digest)) {
            return Err(LifecycleError::new(
                CODE_INVALID_RECORD,
                CAUSE_SUBSTITUTION,
                "digest must be a lowercase 64-hex digest",
            ));
        }
        self.registry
            .insert(artifact.to_string(), digest.to_string());
        Ok(self.append(
            "observe",
            at,
            None,
            None,
            "",
            &[],
            J::obj(vec![
                ("artifact", J::str(artifact)),
                ("digest", J::str(digest)),
            ]),
            None,
        ))
    }

    pub fn current_artifact(&self, artifact: &str) -> Option<&str> {
        self.registry.get(artifact).map(String::as_str)
    }

    pub fn snapshot(&mut self, upto: Option<i64>) -> Result<Snapshot, LifecycleError> {
        if upto.is_none() {
            if let Some(cached) = &self.snapshot_cache {
                return Ok(cached.clone());
            }
        }
        let result = replay(&self.events, upto)?;
        if upto.is_none() {
            self.snapshot_cache = Some(result.clone());
        }
        Ok(result)
    }

    pub fn replay(&self, upto: Option<i64>) -> Result<Snapshot, LifecycleError> {
        replay(&self.events, upto)
    }

    pub fn events(&self) -> Vec<J> {
        self.events.clone()
    }

    pub fn event_model(&self) -> J {
        let events: Vec<J> = self
            .events
            .iter()
            .map(|event| {
                J::obj(vec![
                    ("id", event.get("id").cloned().unwrap_or(J::Null)),
                    ("seq", event.get("seq").cloned().unwrap_or(J::Null)),
                    ("kind", event.get("kind").cloned().unwrap_or(J::Null)),
                    ("at", event.get("at").cloned().unwrap_or(J::Null)),
                    ("record", event.get("record").cloned().unwrap_or(J::Null)),
                    ("cause", event.get("cause").cloned().unwrap_or(J::Null)),
                    ("reason", event.get("reason").cloned().unwrap_or(J::Null)),
                    (
                        "related",
                        event.get("related").cloned().unwrap_or(J::Arr(Vec::new())),
                    ),
                    (
                        "identity",
                        event
                            .get("identity")
                            .cloned()
                            .unwrap_or_else(|| J::Obj(Vec::new())),
                    ),
                ])
            })
            .collect();
        J::obj(vec![
            ("schema", J::str("tekmerion.assurance.event-log/v1")),
            ("events", J::Arr(events)),
        ])
    }

    pub fn record(&self, record_id: &str) -> Result<J, LifecycleError> {
        self.records.get(record_id).cloned().ok_or_else(|| {
            LifecycleError::new(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                format!("unknown evidence record {record_id}"),
            )
        })
    }

    pub fn records(&self) -> Vec<J> {
        self.records.values().cloned().collect()
    }

    pub fn graph(&self) -> Result<DependencyGraph, LifecycleError> {
        DependencyGraph::new(self.records.clone())
    }

    pub fn topological_order(&self) -> Result<Vec<String>, LifecycleError> {
        self.graph()?.topological_order()
    }

    pub fn state(&mut self, record_id: &str) -> Result<String, LifecycleError> {
        let snapshot = self.snapshot(None)?;
        if !snapshot.records.contains_key(record_id) {
            return Err(LifecycleError::new(
                CODE_UNKNOWN_RECORD,
                CAUSE_STALE_EVIDENCE,
                format!("unknown evidence record {record_id}"),
            )
            .with_record(Some(record_id.to_string())));
        }
        Ok(snapshot.states.get(record_id).cloned().unwrap_or_default())
    }

    pub fn is_valid(&mut self, record_id: &str) -> Result<bool, LifecycleError> {
        Ok(self.snapshot(None)?.is_valid(record_id))
    }

    pub fn valid_records(&mut self) -> Result<Vec<String>, LifecycleError> {
        Ok(self.snapshot(None)?.valid_records())
    }

    pub fn stale_records(&mut self) -> Result<Vec<String>, LifecycleError> {
        Ok(self.snapshot(None)?.stale_records())
    }

    pub fn assurance(&mut self, obligation: &str) -> Result<J, LifecycleError> {
        Ok(self.snapshot(None)?.assurance(obligation))
    }

    pub fn dirty_obligations(&mut self) -> Result<Vec<String>, LifecycleError> {
        Ok(self.snapshot(None)?.dirty_obligations())
    }

    pub fn restored_obligations(&mut self) -> Result<Vec<String>, LifecycleError> {
        Ok(self.snapshot(None)?.restored_obligations())
    }

    pub fn failures(&mut self) -> Result<Vec<J>, LifecycleError> {
        Ok(self.snapshot(None)?.failures.clone())
    }

    pub fn why(&mut self, record_id: &str) -> Result<Vec<J>, LifecycleError> {
        Ok(self.snapshot(None)?.why(record_id))
    }

    pub fn audit_rows(&mut self) -> Result<Vec<J>, LifecycleError> {
        Ok(self.snapshot(None)?.audit_rows())
    }
}

impl Snapshot {
    pub fn topological_order(&self) -> Result<Vec<String>, LifecycleError> {
        DependencyGraph::new(self.records.clone())?.topological_order()
    }
}
