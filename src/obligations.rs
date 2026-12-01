//! Evidence-driven obligation registry (TELOS.002/.004/.005/.008).
//!
//! The registry is a machine-readable ledger of obligations. Each obligation
//! carries an explicit, authoritative `state`; closure is a property of stored
//! evidence, never of prose. Words such as "done", "fixed" or "accepted" in a
//! title or acceptance criterion cannot change a state, because no code path
//! reads those fields when computing the verdict.
//!
//! The loader validates the rules that TELOS.008 names and refuses an invalid
//! ledger with an [`Err`] string that names the offending id and rule. The
//! derived summary ([`Registry::summary`]) is recomputed from the current states
//! on every call; it is never stored, so a change to a dependency's state is
//! reflected immediately.

use std::collections::BTreeMap;
use std::path::Path;

use crate::tools::json::{parse, Json};
use crate::tools::sha256;

/// The allowed closure dispositions (TELOS.004).
pub const STATES: &[&str] = &[
    "OPEN",
    "PARTIAL",
    "BLOCKED",
    "SATISFIED",
    "STALE",
    "REGRESSED",
    "DUPLICATE",
    "SUPERSEDED",
    "STANDING_NOTE",
    "REJECTED_PROPOSAL",
    "AWAITING_INDEPENDENT_REPRODUCTION",
];

/// The allowed execution states (TELOS.004). Kept separate from disposition.
pub const EXECUTIONS: &[&str] = &["QUEUED", "ACTIVE", "INACTIVE"];

/// The allowed assurance dimensions (TELOS.004). Kept separate from disposition.
pub const ASSURANCES: &[&str] = &[
    "specified",
    "abstractly_proved",
    "reference_impl_verified",
    "production_source_refined",
    "executable_verified",
    "independently_reproduced",
];

/// States that count as closed for dependency satisfaction.
fn is_closed_state(state: &str) -> bool {
    matches!(state, "SATISFIED" | "SUPERSEDED")
}

/// Whether `value` is exactly 64 lowercase hexadecimal characters.
fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// One piece of evidence cited by an obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub kind: String,
    pub path: String,
    pub detail: String,
    pub revision: String,
    /// Optional lowercase hex SHA-256 content address. A present digest binds
    /// the cited file's bytes to the obligation (TELOS.008 rule 5b).
    pub digest: Option<String>,
}

/// The recorded closure decision. Its presence is necessary, never sufficient:
/// [`Registry`] also requires evidence and closed dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closure {
    pub decision: String,
    pub justification: String,
    pub revision: String,
}

/// One obligation in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub id: String,
    pub title: String,
    pub origin: String,
    pub acceptance: String,
    pub state: String,
    pub execution: String,
    pub assurance: Vec<String>,
    pub dependencies: Vec<String>,
    pub equivalent_obligations: Vec<String>,
    pub supersedes: Option<String>,
    pub evidence: Vec<Evidence>,
    pub closure: Option<Closure>,
    pub verification_command: String,
    pub residual_assumptions: Vec<String>,
    pub defeaters: Vec<String>,
}

/// A validated, id-sorted obligation registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    obligations: Vec<Obligation>,
}

/// A SATISFIED obligation and whether it carries any evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Satisfied {
    pub id: String,
    pub has_evidence: bool,
}

/// The derived view of a registry. Computed from states on every call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Count per disposition. Every allowed state is present, zero included.
    pub counts: BTreeMap<String, usize>,
    /// Ids whose state is OPEN, PARTIAL or BLOCKED.
    pub actionable: Vec<String>,
    /// For every OPEN or PARTIAL obligation, the dependencies that block it.
    pub blocked_by: BTreeMap<String, Vec<String>>,
    /// Every SATISFIED obligation and whether it has evidence.
    pub satisfied: Vec<Satisfied>,
}

/// The outcome of checking one evidence entry against the file it cites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceStatus {
    /// The cited file exists and hashes to the recorded digest.
    Ok,
    /// The cited file does not exist or cannot be read.
    Missing,
    /// The cited file exists but hashes to a different digest.
    DigestMismatch { expected: String, found: String },
    /// The entry cites no digest, so content binding is not asserted.
    Unbound,
}

/// One evidence entry evaluated by [`verify_evidence`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceCheck {
    pub id: String,
    pub path: String,
    pub status: EvidenceStatus,
}

/// The result of a continuing-validity check over a registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyReport {
    pub checks: Vec<EvidenceCheck>,
    /// SATISFIED obligations with a missing/mismatched digest or no bound `Ok`.
    pub stale_ids: Vec<String>,
    pub ok: bool,
}

impl Registry {
    /// Load and validate a registry from bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Registry, String> {
        let json = parse(bytes).map_err(|error| format!("registry is not valid JSON: {error}"))?;
        let object = json
            .as_obj()
            .ok_or_else(|| "registry root must be a JSON object".to_string())?;
        let array = object
            .get("obligations")
            .ok_or_else(|| "registry is missing the \"obligations\" member".to_string())?
            .as_array()
            .ok_or_else(|| "\"obligations\" must be a JSON array".to_string())?;

        let mut obligations = Vec::with_capacity(array.len());
        for (index, value) in array.iter().enumerate() {
            obligations.push(obligation_from_json(value, index)?);
        }
        Registry::from_obligations(obligations)
    }

    /// Load and validate a registry from a file.
    pub fn load(path: &Path) -> Result<Registry, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Registry::from_bytes(&bytes)
    }

    /// Validate and sort a list of obligations. The result is id-sorted.
    pub fn from_obligations(mut obligations: Vec<Obligation>) -> Result<Registry, String> {
        obligations.sort_by(|left, right| left.id.cmp(&right.id));

        // Rule 1: duplicate ids are refused.
        for pair in obligations.windows(2) {
            if pair[0].id == pair[1].id {
                return Err(format!(
                    "duplicate obligation id {:?} (TELOS.008 rule 1)",
                    pair[0].id
                ));
            }
        }

        // Rule 7: every enumerated field is within its allowed set.
        for obligation in &obligations {
            if !STATES.contains(&obligation.state.as_str()) {
                return Err(format!(
                    "obligation {:?}: unknown state {:?} (TELOS.008 rule 7)",
                    obligation.id, obligation.state
                ));
            }
            if !EXECUTIONS.contains(&obligation.execution.as_str()) {
                return Err(format!(
                    "obligation {:?}: unknown execution {:?} (TELOS.008 rule 7)",
                    obligation.id, obligation.execution
                ));
            }
            for dimension in &obligation.assurance {
                if !ASSURANCES.contains(&dimension.as_str()) {
                    return Err(format!(
                        "obligation {:?}: unknown assurance dimension {:?} (TELOS.008 rule 7)",
                        obligation.id, dimension
                    ));
                }
            }
        }

        let index: BTreeMap<&str, usize> = obligations
            .iter()
            .enumerate()
            .map(|(position, obligation)| (obligation.id.as_str(), position))
            .collect();

        // Rule 5b (format): a present digest is exactly 64 lowercase hex chars.
        for obligation in &obligations {
            for (position, entry) in obligation.evidence.iter().enumerate() {
                if let Some(digest) = &entry.digest {
                    if !is_sha256_hex(digest) {
                        return Err(format!(
                            "obligation {:?}: evidence[{position}] digest must be 64 lowercase hex characters (TELOS.008 rule 5b)",
                            obligation.id
                        ));
                    }
                }
            }
        }

        // Rule 2: every dependency names an obligation in the registry.
        // Equivalent obligations are historical aliases and need not be present.
        for obligation in &obligations {
            for dependency in &obligation.dependencies {
                if !index.contains_key(dependency.as_str()) {
                    return Err(format!(
                        "obligation {:?}: dependency {:?} is not in the registry (TELOS.008 rule 2)",
                        obligation.id, dependency
                    ));
                }
            }
        }

        // Rule 3: no dependency cycle, self-dependency included.
        let mut dependency_marks = vec![0u8; obligations.len()];
        for position in 0..obligations.len() {
            dependency_visit(position, &obligations, &index, &mut dependency_marks)?;
        }

        // Rule 4: no supersession cycle, self-supersession included.
        let mut supersession_marks = vec![0u8; obligations.len()];
        for position in 0..obligations.len() {
            supersession_visit(position, &obligations, &index, &mut supersession_marks)?;
        }

        // Rule 6: a closure record with no evidence is refused.
        for obligation in &obligations {
            if obligation.closure.is_some() && obligation.evidence.is_empty() {
                return Err(format!(
                    "obligation {:?}: closure requires evidence (TELOS.008 rule 6)",
                    obligation.id
                ));
            }
        }

        // Rule 5: SATISFIED requires closure, non-empty evidence with path and
        // revision, and only closed dependencies.
        for obligation in &obligations {
            if obligation.state != "SATISFIED" {
                continue;
            }
            if obligation.closure.is_none() {
                return Err(format!(
                    "obligation {:?}: SATISFIED requires a closure record (TELOS.008 rule 5)",
                    obligation.id
                ));
            }
            if obligation.evidence.is_empty() {
                return Err(format!(
                    "obligation {:?}: SATISFIED requires evidence (TELOS.008 rule 5)",
                    obligation.id
                ));
            }
            if !obligation
                .evidence
                .iter()
                .any(|entry| entry.digest.is_some())
            {
                return Err(format!(
                    "obligation {:?}: SATISFIED requires at least one content-bound evidence digest (TELOS.008 rule 5b)",
                    obligation.id
                ));
            }
            for (position, entry) in obligation.evidence.iter().enumerate() {
                if entry.path.is_empty() {
                    return Err(format!(
                        "obligation {:?}: evidence[{position}] has an empty path (TELOS.008 rule 5)",
                        obligation.id
                    ));
                }
                if entry.revision.is_empty() {
                    return Err(format!(
                        "obligation {:?}: evidence[{position}] has an empty revision (TELOS.008 rule 5)",
                        obligation.id
                    ));
                }
            }
            for dependency in &obligation.dependencies {
                let state = index
                    .get(dependency.as_str())
                    .map(|&position| obligations[position].state.as_str())
                    .unwrap_or("");
                if !is_closed_state(state) {
                    return Err(format!(
                        "obligation {:?}: dependency {:?} is {state:?}, not SATISFIED or SUPERSEDED (TELOS.008 rule 5)",
                        obligation.id, dependency
                    ));
                }
            }
        }

        Ok(Registry { obligations })
    }

    /// The obligations, sorted by id.
    pub fn obligations(&self) -> &[Obligation] {
        &self.obligations
    }

    /// The number of obligations.
    pub fn len(&self) -> usize {
        self.obligations.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.obligations.is_empty()
    }

    /// Look an obligation up by id.
    pub fn get(&self, id: &str) -> Option<&Obligation> {
        self.obligations
            .iter()
            .find(|obligation| obligation.id == id)
    }

    /// Compute the derived summary from the current states.
    pub fn summary(&self) -> Summary {
        let mut counts: BTreeMap<String, usize> = STATES
            .iter()
            .map(|state| ((*state).to_string(), 0usize))
            .collect();
        for obligation in &self.obligations {
            if let Some(count) = counts.get_mut(&obligation.state) {
                *count += 1;
            }
        }

        let mut actionable = Vec::new();
        let mut blocked_by = BTreeMap::new();
        let mut satisfied = Vec::new();

        for obligation in &self.obligations {
            let state = obligation.state.as_str();
            if matches!(state, "OPEN" | "PARTIAL" | "BLOCKED") {
                actionable.push(obligation.id.clone());
            }
            if matches!(state, "OPEN" | "PARTIAL") {
                let mut blockers: Vec<String> = obligation
                    .dependencies
                    .iter()
                    .filter(|dependency| {
                        self.get(dependency)
                            .map(|target| !is_closed_state(&target.state))
                            .unwrap_or(true)
                    })
                    .cloned()
                    .collect();
                blockers.sort();
                blockers.dedup();
                blocked_by.insert(obligation.id.clone(), blockers);
            }
            if state == "SATISFIED" {
                satisfied.push(Satisfied {
                    id: obligation.id.clone(),
                    has_evidence: !obligation.evidence.is_empty(),
                });
            }
        }

        Summary {
            counts,
            actionable,
            blocked_by,
            satisfied,
        }
    }
}

/// Check every digest-bound evidence entry against the file it cites.
///
/// A `SATISFIED` obligation becomes stale when any cited digest is missing or
/// mismatched, or when it has no content-bound entry that verifies `Ok`.
/// Digest-less entries are reported as [`EvidenceStatus::Unbound`] but are not
/// fatal on their own.
pub fn verify_evidence(registry: &Registry, root: &Path) -> VerifyReport {
    let mut checks = Vec::new();
    let mut stale_ids = Vec::new();

    for obligation in registry.obligations() {
        let mut has_ok_bound = false;
        let mut has_bad_bound = false;

        for entry in &obligation.evidence {
            let status = match &entry.digest {
                None => EvidenceStatus::Unbound,
                Some(expected) => match std::fs::read(root.join(&entry.path)) {
                    Ok(bytes) => {
                        let found = sha256::hex(&bytes);
                        if &found == expected {
                            EvidenceStatus::Ok
                        } else {
                            EvidenceStatus::DigestMismatch {
                                expected: expected.clone(),
                                found,
                            }
                        }
                    }
                    Err(_) => EvidenceStatus::Missing,
                },
            };

            match &status {
                EvidenceStatus::Ok => has_ok_bound = true,
                EvidenceStatus::Missing | EvidenceStatus::DigestMismatch { .. } => {
                    has_bad_bound = true
                }
                EvidenceStatus::Unbound => {}
            }

            checks.push(EvidenceCheck {
                id: obligation.id.clone(),
                path: entry.path.clone(),
                status,
            });
        }

        if obligation.state == "SATISFIED" && (has_bad_bound || !has_ok_bound) {
            stale_ids.push(obligation.id.clone());
        }
    }

    let ok = stale_ids.is_empty();
    VerifyReport {
        checks,
        stale_ids,
        ok,
    }
}

/// Depth-first dependency cycle check. `0` unvisited, `1` on stack, `2` done.
fn dependency_visit(
    current: usize,
    obligations: &[Obligation],
    index: &BTreeMap<&str, usize>,
    marks: &mut [u8],
) -> Result<(), String> {
    match marks[current] {
        1 => {
            return Err(format!(
                "obligation {:?}: dependency cycle detected (TELOS.008 rule 3)",
                obligations[current].id
            ))
        }
        2 => return Ok(()),
        _ => {}
    }
    marks[current] = 1;
    for dependency in &obligations[current].dependencies {
        if let Some(&next) = index.get(dependency.as_str()) {
            dependency_visit(next, obligations, index, marks)?;
        }
    }
    marks[current] = 2;
    Ok(())
}

/// Depth-first supersession cycle check. Unknown supersession targets are
/// historical and terminate the walk without error.
fn supersession_visit(
    current: usize,
    obligations: &[Obligation],
    index: &BTreeMap<&str, usize>,
    marks: &mut [u8],
) -> Result<(), String> {
    match marks[current] {
        1 => {
            return Err(format!(
                "obligation {:?}: supersession cycle detected (TELOS.008 rule 4)",
                obligations[current].id
            ))
        }
        2 => return Ok(()),
        _ => {}
    }
    marks[current] = 1;
    if let Some(target) = &obligations[current].supersedes {
        if let Some(&next) = index.get(target.as_str()) {
            supersession_visit(next, obligations, index, marks)?;
        }
    }
    marks[current] = 2;
    Ok(())
}

fn obligation_from_json(value: &Json, index: usize) -> Result<Obligation, String> {
    let object = value
        .as_obj()
        .ok_or_else(|| format!("obligations[{index}] must be a JSON object"))?;
    let id = match object.get("id") {
        Some(Json::Str(id)) if !id.is_empty() => id.clone(),
        Some(Json::Str(_)) => return Err(format!("obligations[{index}] has an empty \"id\"")),
        Some(_) => {
            return Err(format!(
                "obligations[{index}] field \"id\" must be a string"
            ))
        }
        None => return Err(format!("obligations[{index}] is missing field \"id\"")),
    };

    Ok(Obligation {
        id: id.clone(),
        title: field_str(object, "title", &id)?,
        origin: field_str(object, "origin", &id)?,
        acceptance: field_str(object, "acceptance", &id)?,
        state: field_str(object, "state", &id)?,
        execution: field_str(object, "execution", &id)?,
        assurance: field_string_array(object, "assurance", &id)?,
        dependencies: field_string_array(object, "dependencies", &id)?,
        equivalent_obligations: field_string_array(object, "equivalent_obligations", &id)?,
        supersedes: field_optional_string(object, "supersedes", &id)?,
        evidence: field_evidence(object, "evidence", &id)?,
        closure: field_closure(object, "closure", &id)?,
        verification_command: field_str_or_empty(object, "verification_command", &id)?,
        residual_assumptions: field_string_array(object, "residual_assumptions", &id)?,
        defeaters: field_string_array(object, "defeaters", &id)?,
    })
}

fn field_str(object: &BTreeMap<String, Json>, key: &str, id: &str) -> Result<String, String> {
    match object.get(key) {
        Some(Json::Str(value)) => Ok(value.clone()),
        Some(_) => Err(format!(
            "obligation {id:?}: field {key:?} must be a string (TELOS.002 schema)"
        )),
        None => Err(format!(
            "obligation {id:?}: missing field {key:?} (TELOS.002 schema)"
        )),
    }
}

/// Like [`field_str`], but an absent or null member decodes to an empty string.
fn field_str_or_empty(
    object: &BTreeMap<String, Json>,
    key: &str,
    id: &str,
) -> Result<String, String> {
    match object.get(key) {
        None | Some(Json::Null) => Ok(String::new()),
        Some(Json::Str(value)) => Ok(value.clone()),
        Some(_) => Err(format!(
            "obligation {id:?}: field {key:?} must be a string (TELOS.002 schema)"
        )),
    }
}

fn field_optional_string(
    object: &BTreeMap<String, Json>,
    key: &str,
    id: &str,
) -> Result<Option<String>, String> {
    match object.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(value)) => Ok(Some(value.clone())),
        Some(_) => Err(format!(
            "obligation {id:?}: field {key:?} must be a string or null (TELOS.002 schema)"
        )),
    }
}

fn field_string_array(
    object: &BTreeMap<String, Json>,
    key: &str,
    id: &str,
) -> Result<Vec<String>, String> {
    match object.get(key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => {
            let mut values = Vec::with_capacity(items.len());
            for (position, item) in items.iter().enumerate() {
                match item.as_str() {
                    Some(value) => values.push(value.to_string()),
                    None => {
                        return Err(format!(
                        "obligation {id:?}: {key}[{position}] must be a string (TELOS.002 schema)"
                    ))
                    }
                }
            }
            Ok(values)
        }
        Some(_) => Err(format!(
            "obligation {id:?}: field {key:?} must be an array (TELOS.002 schema)"
        )),
    }
}

fn field_evidence(
    object: &BTreeMap<String, Json>,
    key: &str,
    id: &str,
) -> Result<Vec<Evidence>, String> {
    match object.get(key) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(items)) => {
            let mut evidence = Vec::with_capacity(items.len());
            for (position, item) in items.iter().enumerate() {
                let entry = item.as_obj().ok_or_else(|| {
                    format!(
                        "obligation {id:?}: {key}[{position}] must be an object (TELOS.002 schema)"
                    )
                })?;
                evidence.push(Evidence {
                    kind: field_str(entry, "kind", id)?,
                    path: field_str(entry, "path", id)?,
                    detail: field_str(entry, "detail", id)?,
                    revision: field_str(entry, "revision", id)?,
                    digest: field_optional_string(entry, "digest", id)?,
                });
            }
            Ok(evidence)
        }
        Some(_) => Err(format!(
            "obligation {id:?}: field {key:?} must be an array (TELOS.002 schema)"
        )),
    }
}

fn field_closure(
    object: &BTreeMap<String, Json>,
    key: &str,
    id: &str,
) -> Result<Option<Closure>, String> {
    match object.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Obj(members)) => Ok(Some(Closure {
            decision: field_str(members, "decision", id)?,
            justification: field_str(members, "justification", id)?,
            revision: field_str(members, "revision", id)?,
        })),
        Some(_) => Err(format!(
            "obligation {id:?}: field {key:?} must be an object or null (TELOS.002 schema)"
        )),
    }
}
