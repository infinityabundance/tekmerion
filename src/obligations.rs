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

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::tools::json::{encode, parse, Json};
use crate::tools::sha256;

/// The allowed closure dispositions (TELOS.004).
pub const STATES: &[&str] = &[
    "OPEN",
    "PARTIAL",
    "BLOCKED",
    "AWAITING_REVIEW",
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

/// Whether `value` is exactly 64 lowercase hexadecimal characters.
fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Collapse whitespace runs to a single space, so the acceptance digest is
/// insensitive to line-wrapping and indentation drift (the criterion content,
/// not its layout, is what is bound).
fn normalise(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `value` is an immutable evidence identity (TELOS.008
/// immutable-revision): a 40-character lowercase hexadecimal git commit SHA, or
/// a 64-character lowercase hexadecimal content digest. Mutable refs such as
/// `"staging"`, `"main"` or short strings are not identities.
fn is_immutable_revision(value: &str) -> bool {
    let length = value.len();
    (length == 40 || length == 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Unfinished-work markers that must never appear in a `SATISFIED` closure's
/// justification (TELOS.008 / TELOS.005). A closure that says it is pending,
/// partial, or promised for later has not closed.
pub const UNFINISHED_MARKERS: &[&str] = &[
    "will ",
    "next ",
    "pending",
    "not yet",
    "not done",
    "todo",
    "to do",
    "partial",
    "partly",
    "incomplete",
    "remaining",
    "still open",
    "should be",
];

/// The first unfinished-work marker in `justification`, matched case-insensitively.
fn unfinished_marker(justification: &str) -> Option<&'static str> {
    let lower = justification.to_lowercase();
    for marker in UNFINISHED_MARKERS {
        if lower.contains(*marker) {
            return Some(*marker);
        }
    }
    None
}

/// The gate violation for an unfinished closure justification, if any.
///
/// A `SATISFIED` obligation whose own closure prose admits unfinished work has
/// not closed (TELOS.008 / TELOS.005). Load-time validation refuses such a
/// registry outright; the assurance gate repeats the check as an independent
/// composition so it never silently trusts a pre-validated registry.
pub fn unfinished_justification(id: &str, justification: &str) -> Option<String> {
    unfinished_marker(justification).map(|_| format!("unfinished closure justification: {id}"))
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
    /// SHA-256 of the whitespace-normalised acceptance criterion. Binds the
    /// stored requirement to its exact content so a silent edit is detectable
    /// (TELOS.040 requirement preservation).
    pub acceptance_digest: Option<String>,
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
    /// Ids whose state is OPEN, PARTIAL, BLOCKED, AWAITING_REVIEW, STALE or
    /// REGRESSED. Every one of these demands action; an item awaiting review is
    /// not complete, and a stale or regressed obligation is not closed.
    pub actionable: Vec<String>,
    /// For every OPEN, PARTIAL, STALE or REGRESSED obligation, the dependencies
    /// that are not yet discharged.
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

/// The allowed blocker statuses (TELOS.037).
pub const BLOCKER_STATUSES: &[&str] = &["OPEN", "RESOLVED", "STALE"];

/// One recorded blocker: a named obstacle, its cause, and how it will be cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    pub obligation: String,
    pub acceptance: String,
    pub root_cause: String,
    pub failing_command: String,
    pub exit_status: Option<i64>,
    pub environment: String,
    pub dependency: String,
    pub resolution: String,
    pub verification_command: String,
    pub required_evidence: String,
    pub workstream: String,
    pub last_revalidated: String,
    pub status: String,
}

/// A parsed, deterministically ordered collection of blocker records.
///
/// Parsing is registry-independent; [`Blockers::validate`] binds the records to
/// a registry and refuses contradictions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blockers {
    pub list: Vec<Blocker>,
}

/// A non-closed obligation and how many other obligations depend on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Critical {
    pub id: String,
    pub dependents: usize,
}

/// The derived dashboard view (TELOS.037). Rebuilt from current states on every
/// call; never cached. Does not replace [`Summary`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dashboard {
    /// Count per disposition, mirroring [`Summary::counts`].
    pub counts: BTreeMap<String, usize>,
    /// Actionable ids, mirroring [`Summary::actionable`].
    pub actionable: Vec<String>,
    /// Non-closed obligations ranked by transitive dependents.
    pub critical: Vec<Critical>,
    /// Blocker counts per status.
    pub blockers: BTreeMap<String, usize>,
}

impl Blockers {
    /// Parse and deterministically order blockers from bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Blockers, String> {
        let json = parse(bytes).map_err(|error| format!("blockers are not valid JSON: {error}"))?;
        let object = json
            .as_obj()
            .ok_or_else(|| "blockers root must be a JSON object".to_string())?;
        let array = object
            .get("blockers")
            .ok_or_else(|| "blockers is missing the \"blockers\" member".to_string())?
            .as_array()
            .ok_or_else(|| "\"blockers\" must be a JSON array".to_string())?;

        let mut list = Vec::with_capacity(array.len());
        for (index, value) in array.iter().enumerate() {
            list.push(blocker_from_json(value, index)?);
        }
        list.sort_by(|left, right| {
            left.obligation
                .cmp(&right.obligation)
                .then_with(|| left.failing_command.cmp(&right.failing_command))
        });
        Ok(Blockers { list })
    }

    /// Load and parse blockers from a file.
    pub fn load(path: &Path) -> Result<Blockers, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Blockers::from_bytes(&bytes)
    }

    /// Bind the blockers to a registry and refuse contradictions.
    pub fn validate(&self, registry: &Registry) -> Result<(), String> {
        for blocker in &self.list {
            if !BLOCKER_STATUSES.contains(&blocker.status.as_str()) {
                return Err(format!(
                    "blocker {:?}: unknown status {:?}; expected one of {BLOCKER_STATUSES:?} (TELOS.037)",
                    blocker.obligation, blocker.status
                ));
            }
            if !is_iso_date(&blocker.last_revalidated) {
                return Err(format!(
                    "blocker {:?}: last_revalidated {:?} is not a YYYY-MM-DD date (TELOS.037)",
                    blocker.obligation, blocker.last_revalidated
                ));
            }
            let obligation = registry.get(&blocker.obligation).ok_or_else(|| {
                format!(
                    "blocker {:?}: obligation is not in the registry (TELOS.037)",
                    blocker.obligation
                )
            })?;
            if blocker.status == "OPEN" && obligation.state == "SATISFIED" {
                return Err(format!(
                    "blocker {:?}: OPEN blocker refers to a SATISFIED obligation, a stale blocker (TELOS.037)",
                    blocker.obligation
                ));
            }
        }
        Ok(())
    }

    /// Count blockers per status. Every allowed status is present, zero included.
    pub fn counts(&self) -> BTreeMap<String, usize> {
        let mut counts: BTreeMap<String, usize> = BLOCKER_STATUSES
            .iter()
            .map(|status| ((*status).to_string(), 0usize))
            .collect();
        for blocker in &self.list {
            *counts.entry(blocker.status.clone()).or_insert(0) += 1;
        }
        counts
    }
}

/// The id of the single obligation that supersedes `id`, if any.
///
/// `supersedes` points backwards (an obligation names what it replaces), so the
/// superseder of `id` is the obligation whose `supersedes == Some(id)`. The
/// registry is id-sorted, so the first match is deterministic.
fn superseder<'a>(registry: &'a Registry, id: &str) -> Option<&'a str> {
    registry
        .obligations()
        .iter()
        .find(|obligation| obligation.supersedes.as_deref() == Some(id))
        .map(|obligation| obligation.id.as_str())
}

/// Whether obligation `id` is discharged for dependency purposes.
///
/// A `SATISFIED` obligation is discharged. A `SUPERSEDED` obligation is
/// discharged only when its supersession chain reaches a `SATISFIED`
/// obligation: a superseded id whose superseder was never discharged cannot
/// close a dependency, so there is no false-closure path. A visited set stops a
/// malformed cycle from looping forever, even though the loader refuses
/// supersession cycles.
fn is_discharged(registry: &Registry, id: &str) -> bool {
    let mut current = id;
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    loop {
        let obligation = match registry.get(current) {
            Some(obligation) => obligation,
            None => return false,
        };
        if !visited.insert(obligation.id.as_str()) {
            return false;
        }
        match obligation.state.as_str() {
            "SATISFIED" => return true,
            "SUPERSEDED" => match superseder(registry, obligation.id.as_str()) {
                Some(next) => current = next,
                None => return false,
            },
            _ => return false,
        }
    }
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
            if let Some(digest) = &obligation.acceptance_digest {
                if !is_sha256_hex(digest) {
                    return Err(format!(
                        "obligation {:?}: acceptance_digest must be 64 lowercase hex characters (TELOS.040)",
                        obligation.id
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

        // TELOS.006: duplication is not dependency. The same id must not be both
        // a dependency and an equivalent obligation of one obligation.
        // `equivalent_obligations` may still name historical ids that are absent
        // from the registry; only an overlap with `dependencies` is refused.
        for obligation in &obligations {
            for equivalent in &obligation.equivalent_obligations {
                if obligation.dependencies.contains(equivalent) {
                    return Err(format!(
                        "obligation {:?}: id {:?} is listed as both a dependency and an equivalent obligation; duplication does not confer dependency (TELOS.006)",
                        obligation.id, equivalent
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

        // Mixed-edge cycle: the two checks above refuse a cycle that uses one
        // edge type. A circular justification can still be built by combining
        // them, so build the union graph and refuse any cycle there too
        // (TELOS.008 mixed-cycle).
        mixed_cycle_check(&obligations, &index)?;

        // Rule 6: a closure record with no evidence is refused.
        for obligation in &obligations {
            if obligation.closure.is_some() && obligation.evidence.is_empty() {
                return Err(format!(
                    "obligation {:?}: closure requires evidence (TELOS.008 rule 6)",
                    obligation.id
                ));
            }
        }

        let registry = Registry { obligations };

        // TELOS.008 supersession: a SUPERSEDED obligation must be superseded by
        // an obligation in the registry, so its discharge can be resolved through
        // the chain. A dangling superseded id is a false-closure path. The
        // supersession cycle check above already refused malformed chains.
        for obligation in registry.obligations() {
            if obligation.state == "SUPERSEDED" && superseder(&registry, &obligation.id).is_none() {
                return Err(format!(
                    "obligation {:?}: SUPERSEDED but no obligation supersedes it (TELOS.008 supersession)",
                    obligation.id
                ));
            }
        }

        // Rule 5: SATISFIED requires closure, non-empty content-bound evidence
        // with an immutable revision, and only discharged dependencies.
        for obligation in registry.obligations() {
            if obligation.state != "SATISFIED" {
                continue;
            }
            let closure = match &obligation.closure {
                Some(closure) => closure,
                None => {
                    return Err(format!(
                        "obligation {:?}: SATISFIED requires a closure record (TELOS.008 rule 5)",
                        obligation.id
                    ))
                }
            };

            // Rule 5c: a SATISFIED closure must record a decision, a revision and
            // a justification. An empty field is not a closure (TELOS.008 closure).
            if closure.decision.is_empty() {
                return Err(format!(
                    "obligation {:?}: SATISFIED closure requires a non-empty decision (TELOS.008 closure)",
                    obligation.id
                ));
            }
            if closure.revision.is_empty() {
                return Err(format!(
                    "obligation {:?}: SATISFIED closure requires a non-empty revision (TELOS.008 closure)",
                    obligation.id
                ));
            }
            if closure.justification.is_empty() {
                return Err(format!(
                    "obligation {:?}: SATISFIED closure requires a non-empty justification (TELOS.008 closure)",
                    obligation.id
                ));
            }

            // Rule 5d: closure prose must not betray unfinished work. A closure
            // that is pending, partial, or promised for later is not closure
            // (TELOS.008 unfinished-closure, TELOS.005).
            if let Some(marker) = unfinished_marker(&closure.justification) {
                return Err(format!(
                    "obligation {:?}: closure justification contains unfinished-work marker {:?} (TELOS.008 unfinished-closure)",
                    obligation.id, marker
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
            // Rule 5e: every evidence entry of a SATISFIED obligation must be
            // content-bound. One unbound entry lets a cited implementation
            // artefact drift while the bound receipt stays fixed, so the closure
            // no longer describes the current tree (TELOS.008 unbound-evidence).
            for (position, entry) in obligation.evidence.iter().enumerate() {
                if entry.digest.is_none() {
                    return Err(format!(
                        "obligation {:?}: evidence[{position}] path {:?} has no digest; a SATISFIED obligation requires every evidence entry content-bound (TELOS.008 unbound-evidence)",
                        obligation.id, entry.path
                    ));
                }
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
                if !is_immutable_revision(&entry.revision) {
                    return Err(format!(
                        "obligation {:?}: evidence[{position}] revision {:?} is not an immutable commit or content identity (TELOS.008 immutable-revision)",
                        obligation.id, entry.revision
                    ));
                }
            }
            for dependency in &obligation.dependencies {
                if !is_discharged(&registry, dependency) {
                    let state = registry
                        .get(dependency)
                        .map(|target| target.state.as_str())
                        .unwrap_or("");
                    return Err(format!(
                        "obligation {:?}: dependency {:?} is {state:?}, not SATISFIED or SUPERSEDED by a satisfied supersession chain; a SATISFIED obligation requires every dependency discharged (TELOS.008 rule 5)",
                        obligation.id, dependency
                    ));
                }
            }
        }

        Ok(registry)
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
            if matches!(
                state,
                "OPEN" | "PARTIAL" | "BLOCKED" | "AWAITING_REVIEW" | "STALE" | "REGRESSED"
            ) {
                actionable.push(obligation.id.clone());
            }
            if matches!(state, "OPEN" | "PARTIAL" | "STALE" | "REGRESSED") {
                let mut blockers: Vec<String> = obligation
                    .dependencies
                    .iter()
                    .filter(|dependency| !is_discharged(self, dependency))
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

    /// Compute the derived dashboard. Rebuilt from current states on every call.
    ///
    /// `counts` and `actionable` mirror [`Registry::summary`]. `critical` ranks
    /// every non-closed obligation by how many other obligations reach it
    /// transitively through `dependencies` (reverse reachability). `blockers`
    /// mirrors [`Blockers::counts`]. Equivalence never contributes: only
    /// `dependencies` edges are followed.
    pub fn dashboard(&self, blockers: &Blockers) -> Dashboard {
        let summary = self.summary();

        // Dependency -> direct dependents. The registry is validated acyclic,
        // so the reverse walk below terminates.
        let mut dependents_of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for obligation in &self.obligations {
            for dependency in &obligation.dependencies {
                dependents_of
                    .entry(dependency.as_str())
                    .or_default()
                    .push(obligation.id.as_str());
            }
        }

        let mut critical = Vec::new();
        for obligation in &self.obligations {
            if is_discharged(self, &obligation.id) {
                continue;
            }
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            let mut stack: Vec<&str> = dependents_of
                .get(obligation.id.as_str())
                .cloned()
                .unwrap_or_default();
            while let Some(current) = stack.pop() {
                if !seen.insert(current) {
                    continue;
                }
                if let Some(next) = dependents_of.get(current) {
                    stack.extend(next.iter().copied());
                }
            }
            seen.remove(obligation.id.as_str());
            critical.push(Critical {
                id: obligation.id.clone(),
                dependents: seen.len(),
            });
        }
        critical.sort_by(|left, right| {
            right
                .dependents
                .cmp(&left.dependents)
                .then_with(|| left.id.cmp(&right.id))
        });

        Dashboard {
            counts: summary.counts,
            actionable: summary.actionable,
            critical,
            blockers: blockers.counts(),
        }
    }

    /// Serialise the registry to the canonical `{ "obligations": [...] }` shape.
    ///
    /// Every obligation carries every field, so the result round-trips through
    /// [`Registry::from_bytes`]. [`encode`](crate::tools::json::encode) emits
    /// object keys in sorted order, so the output is stable for a given registry.
    pub fn to_json(&self) -> Json {
        let items = self.obligations.iter().map(obligation_to_json).collect();
        let mut root = BTreeMap::new();
        root.insert("obligations".to_string(), Json::Arr(items));
        Json::Obj(root)
    }
}

/// The result of folding a historical inventory into a registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    /// The merged registry: the existing obligations plus the newly imported
    /// backlog items, validated and id-sorted.
    pub registry: Registry,
    /// How many obligations this import added. Zero on a repeated run.
    pub added: usize,
    /// How many already-present `AWAITING_REVIEW` obligations were *refined* in
    /// place: the same stable id, and the new capture is a strict extension of
    /// the stored criterion (a richer capture of the same occurrence). A changed
    /// criterion that is not an extension is refused, not merged.
    pub updated: usize,
}

/// Why an inventory item is being imported, or `None` when it is not selected.
///
/// Only `PARTIAL`, `BLOCKED`, and ticked items that contradict themselves are
/// backlog; an OPEN item is already visible and a plain tick is not evidence of
/// completion (TELOS.003/.040).
fn import_reason(kind: &str, contradiction: bool) -> Option<&'static str> {
    match kind {
        "PARTIAL" => Some("PARTIAL"),
        "BLOCKED" => Some("BLOCKED"),
        "TICKED" if contradiction => Some("TICKED_CONTRADICTION"),
        _ => None,
    }
}

/// A single-line, whitespace-trimmed title of at most 100 characters.
fn title_from_text(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(100)
        .collect()
}

/// The non-negative integer in `value`, if it is one.
fn json_u64(value: &Json) -> Option<u64> {
    match value {
        Json::Num(number) if number.is_finite() && *number >= 0.0 => Some(*number as u64),
        _ => None,
    }
}

/// Build the obligations a historical inventory contributes, without merging.
///
/// Each selected item becomes an explicit `AWAITING_REVIEW` obligation whose
/// acceptance is the item's full text and whose origin points at its TODO line.
/// A duplicate selected id is refused rather than silently renamed.
pub fn import_candidates(inventory_bytes: &[u8]) -> Result<Vec<Obligation>, String> {
    let json =
        parse(inventory_bytes).map_err(|error| format!("inventory is not valid JSON: {error}"))?;
    let items = json
        .get("items")
        .ok_or_else(|| "inventory is missing the \"items\" member".to_string())?
        .as_array()
        .ok_or_else(|| "\"items\" must be a JSON array".to_string())?;

    let mut candidates = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let object = item
            .as_obj()
            .ok_or_else(|| format!("items[{index}] must be a JSON object"))?;
        let kind = object.get("kind").and_then(Json::as_str).unwrap_or("");
        let contradiction = matches!(object.get("contradiction"), Some(Json::Bool(true)));
        let reason = match import_reason(kind, contradiction) {
            Some(reason) => reason,
            None => continue,
        };

        let id = object.get("id").and_then(Json::as_str).unwrap_or("");
        if id.is_empty() {
            return Err(format!("items[{index}] has an empty \"id\""));
        }
        let text = object.get("text").and_then(Json::as_str).unwrap_or("");
        // Prefer the full semantic block (`detail`); fall back to the first line
        // for an inventory that predates the detail capture. The acceptance
        // criterion is the COMPLETE original specification, bound by
        // `acceptance_digest` (TELOS.040 requirement preservation).
        let acceptance = object
            .get("detail")
            .and_then(Json::as_str)
            .filter(|detail| !detail.is_empty())
            .unwrap_or(text)
            .to_string();
        let acceptance_digest = Some(sha256::hex(normalise(&acceptance).as_bytes()));
        let line = object
            .get("line")
            .and_then(json_u64)
            .ok_or_else(|| format!("items[{index}] ({id}) has no integer \"line\""))?;

        if !seen.insert(id.to_string()) {
            return Err(format!("duplicate selected id {id:?} in inventory"));
        }

        candidates.push(Obligation {
            id: id.to_string(),
            title: title_from_text(text),
            origin: format!("TODO.md#L{line}"),
            acceptance,
            acceptance_digest,
            state: AWAITING_REVIEW.to_string(),
            execution: "QUEUED".to_string(),
            assurance: Vec::new(),
            dependencies: Vec::new(),
            equivalent_obligations: Vec::new(),
            supersedes: None,
            evidence: Vec::new(),
            closure: None,
            verification_command: String::new(),
            residual_assumptions: vec![
                "marker-derived from a TODO checkbox; not evidence-adjudicated".to_string(),
            ],
            defeaters: vec![format!("triage: {reason}")],
        });
    }

    Ok(candidates)
}

/// Fold an inventory's backlog items into `registry` as `AWAITING_REVIEW`.
///
/// Selected ids that are already present as `AWAITING_REVIEW` are skipped, so a
/// repeated import adds nothing. A selected id that is already present in any
/// other state is refused: it would overwrite a decided obligation, and
/// renaming it would fork identity. The merged registry is re-validated, so an
/// import can never smuggle an invalid ledger past [`Registry::from_obligations`].
pub fn import_inventory(
    registry: &Registry,
    inventory_bytes: &[u8],
) -> Result<ImportReport, String> {
    let candidates = import_candidates(inventory_bytes)?;
    let mut merged: Vec<Obligation> = registry.obligations().to_vec();
    let mut added = 0usize;
    let mut updated = 0usize;

    for candidate in candidates {
        match registry.get(&candidate.id) {
            Some(existing) if existing.state == AWAITING_REVIEW => {
                // Same stable id, still awaiting review. Distinguish three cases
                // (TELOS.040 identity semantics):
                //  - identical re-import      -> no-op;
                //  - richer capture of it     -> refine in place (updated);
                //  - genuinely changed spec   -> explicit revision conflict.
                let identical = existing.acceptance == candidate.acceptance
                    && existing.acceptance_digest == candidate.acceptance_digest;
                if identical {
                    continue;
                }
                if candidate.acceptance.starts_with(&existing.acceptance) {
                    if let Some(slot) = merged.iter_mut().find(|o| o.id == candidate.id) {
                        *slot = candidate;
                    }
                    updated += 1;
                } else {
                    return Err(format!(
                        "obligation {:?}: conflicting acceptance criterion; the new capture \
                         is not an extension of the stored one, so it is refused rather than \
                         overwritten (TELOS.040 revision conflict)",
                        candidate.id
                    ));
                }
            }
            Some(existing) => {
                return Err(format!(
                    "duplicate obligation id {:?}: already in registry as {} (TELOS.008 rule 1)",
                    candidate.id, existing.state
                ));
            }
            None => {
                merged.push(candidate);
                added += 1;
            }
        }
    }

    let registry = Registry::from_obligations(merged)
        .map_err(|reason| format!("merged registry is invalid: {reason}"))?;
    Ok(ImportReport {
        registry,
        added,
        updated,
    })
}

fn string_array_json(values: &[String]) -> Json {
    Json::Arr(values.iter().cloned().map(Json::Str).collect())
}

fn evidence_to_json(entry: &Evidence) -> Json {
    let mut object = BTreeMap::new();
    object.insert("kind".to_string(), Json::Str(entry.kind.clone()));
    object.insert("path".to_string(), Json::Str(entry.path.clone()));
    object.insert("detail".to_string(), Json::Str(entry.detail.clone()));
    object.insert("revision".to_string(), Json::Str(entry.revision.clone()));
    object.insert(
        "digest".to_string(),
        match &entry.digest {
            Some(digest) => Json::Str(digest.clone()),
            None => Json::Null,
        },
    );
    Json::Obj(object)
}

fn closure_to_json(closure: &Closure) -> Json {
    let mut object = BTreeMap::new();
    object.insert("decision".to_string(), Json::Str(closure.decision.clone()));
    object.insert(
        "justification".to_string(),
        Json::Str(closure.justification.clone()),
    );
    object.insert("revision".to_string(), Json::Str(closure.revision.clone()));
    Json::Obj(object)
}

fn obligation_to_json(obligation: &Obligation) -> Json {
    let mut object = BTreeMap::new();
    object.insert("id".to_string(), Json::Str(obligation.id.clone()));
    object.insert("title".to_string(), Json::Str(obligation.title.clone()));
    object.insert("origin".to_string(), Json::Str(obligation.origin.clone()));
    object.insert(
        "acceptance".to_string(),
        Json::Str(obligation.acceptance.clone()),
    );
    object.insert(
        "acceptance_digest".to_string(),
        match &obligation.acceptance_digest {
            Some(digest) => Json::Str(digest.clone()),
            None => Json::Null,
        },
    );
    object.insert("state".to_string(), Json::Str(obligation.state.clone()));
    object.insert(
        "execution".to_string(),
        Json::Str(obligation.execution.clone()),
    );
    object.insert(
        "assurance".to_string(),
        string_array_json(&obligation.assurance),
    );
    object.insert(
        "dependencies".to_string(),
        string_array_json(&obligation.dependencies),
    );
    object.insert(
        "equivalent_obligations".to_string(),
        string_array_json(&obligation.equivalent_obligations),
    );
    object.insert(
        "supersedes".to_string(),
        match &obligation.supersedes {
            Some(id) => Json::Str(id.clone()),
            None => Json::Null,
        },
    );
    object.insert(
        "evidence".to_string(),
        Json::Arr(obligation.evidence.iter().map(evidence_to_json).collect()),
    );
    object.insert(
        "closure".to_string(),
        match &obligation.closure {
            Some(closure) => closure_to_json(closure),
            None => Json::Null,
        },
    );
    object.insert(
        "verification_command".to_string(),
        Json::Str(obligation.verification_command.clone()),
    );
    object.insert(
        "residual_assumptions".to_string(),
        string_array_json(&obligation.residual_assumptions),
    );
    object.insert(
        "defeaters".to_string(),
        string_array_json(&obligation.defeaters),
    );
    Json::Obj(object)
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

/// The result of running an obligation's recorded decisive command (TELOS.008
/// acceptance).
///
/// The report is evidence that a command *ran*, not an admission: it records the
/// actual exit status and the content hash of the captured output so that a
/// `SATISFIED` label can be backed by an execution rather than a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptanceReport {
    pub id: String,
    pub command: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub output_sha256: String,
    pub ok: bool,
}

/// Run `obligation.verification_command` under the system `timeout` binary.
///
/// The command runs as `timeout <timeout_secs> sh -c "<command>"`. Both stdout
/// and stderr are captured **concatenated** — stdout bytes first, then stderr
/// bytes — so the reported `output_sha256` covers the complete output even
/// though the two streams are not interleaved. GNU `timeout` exits `124` on
/// timeout, which is reported as `timed_out`; `ok` is true only for a clean,
/// non-timed-out exit status of `0`.
///
/// This never mutates the registry and does not require the obligation to be
/// `SATISFIED`: it is a check, not an admission.
pub fn run_acceptance(
    obligation: &Obligation,
    timeout_secs: u64,
) -> Result<AcceptanceReport, String> {
    if obligation.verification_command.trim().is_empty() {
        return Err(format!(
            "obligation {}: no verification_command (TELOS.008 acceptance)",
            obligation.id
        ));
    }

    let output = Command::new("timeout")
        .arg(timeout_secs.to_string())
        .arg("sh")
        .arg("-c")
        .arg(&obligation.verification_command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| {
            format!(
                "obligation {}: cannot run verification_command: {error}",
                obligation.id
            )
        })?;

    let exit_code = output.status.code();
    let timed_out = exit_code == Some(124);

    let mut captured = output.stdout;
    captured.extend_from_slice(&output.stderr);
    let output_sha256 = sha256::hex(&captured);

    let ok = !timed_out && exit_code == Some(0);

    Ok(AcceptanceReport {
        id: obligation.id.clone(),
        command: obligation.verification_command.clone(),
        exit_code,
        timed_out,
        output_sha256,
        ok,
    })
}

/// The canonical receipt object for an [`AcceptanceReport`] (TELOS.008/.036).
///
/// A receipt records only the *facts* of an acceptance run — the obligation
/// `id`, the exact `command`, the `exit_code` (a number, or `null` when the
/// process left no status), whether it `timed_out`, and the explicit
/// `revision`. It deliberately omits the captured output and its digest, which
/// depend on timing and would make the receipt's own digest non-reproducible.
/// Because [`encode`] sorts object keys, equal facts always serialise to the
/// same bytes, so the result is safe to bind by content address.
pub fn acceptance_receipt_json(report: &AcceptanceReport, revision: &str) -> Json {
    let mut object = BTreeMap::new();
    object.insert("command".to_string(), Json::Str(report.command.clone()));
    object.insert(
        "exit_code".to_string(),
        match report.exit_code {
            Some(code) => Json::Num(f64::from(code)),
            None => Json::Null,
        },
    );
    object.insert("id".to_string(), Json::Str(report.id.clone()));
    object.insert("revision".to_string(), Json::Str(revision.to_string()));
    object.insert("timed_out".to_string(), Json::Bool(report.timed_out));
    Json::Obj(object)
}

/// Write the canonical receipt for `report` to `path` and return its digest.
///
/// The file is exactly `encode(&acceptance_receipt_json(report, revision))`
/// followed by a single `'\n'`. The returned string is the lowercase-hex
/// SHA-256 of **those exact bytes**, so a caller can bind the receipt without
/// re-reading (or racing) the file. The result is deterministic: the same facts
/// and revision always produce byte-identical content and therefore the same
/// digest.
pub fn write_acceptance_receipt(
    path: &Path,
    report: &AcceptanceReport,
    revision: &str,
) -> Result<String, String> {
    let mut bytes = encode(&acceptance_receipt_json(report, revision)).into_bytes();
    bytes.push(b'\n');
    std::fs::write(path, &bytes)
        .map_err(|error| format!("cannot write receipt {}: {error}", path.display()))?;
    Ok(sha256::hex(&bytes))
}

/// The outcome of the single executable assurance gate (TELOS.037/.038).
///
/// A report is `ok` exactly when it records no violations. Every violation is a
/// human-readable string and the list is sorted lexicographically, so two runs
/// over the same inputs produce identical output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateReport {
    pub violations: Vec<String>,
    pub ok: bool,
}

/// Completion words a triage ledger must never claim while review is pending.
pub const COMPLETION_STATES: &[&str] = &["SATISFIED", "DONE", "COMPLETE", "FIXED"];

/// The single review state every pending disposition must carry.
pub const AWAITING_REVIEW: &str = "AWAITING_REVIEW";

/// Compose the existing checks into one derived pass/fail (TELOS.037/.038).
///
/// The gate reports, in deterministic order:
///
/// 1. stale evidence for any `SATISFIED` obligation, via [`verify_evidence`];
/// 2. an `OPEN` blocker whose named obligation is `SATISFIED`, even when the
///    blockers have not been bound to the registry by [`Blockers::validate`];
/// 3. a `SATISFIED` closure whose justification admits unfinished work, via
///    [`unfinished_justification`];
/// 4. triage-ledger hygiene when `dispositions_json` is `Some`: the `items`
///    array must be non-empty, every item must stay `AWAITING_REVIEW`, and no
///    item may assert a completion word. A `None` ledger is not a violation, so
///    the gate is usable without one.
pub fn assurance_gate(
    registry: &Registry,
    blockers: &Blockers,
    root: &Path,
    dispositions_json: Option<&[u8]>,
) -> GateReport {
    let mut violations = Vec::new();

    // 1. Evidence: a SATISFIED obligation must still hash to its recorded digest.
    let report = verify_evidence(registry, root);
    if !report.ok {
        let mut stale = report.stale_ids;
        stale.sort();
        violations.push(format!("stale evidence: {}", stale.join(",")));
    }

    // 2. Blockers: an OPEN blocker must never sit on a SATISFIED obligation.
    for blocker in &blockers.list {
        if blocker.status != "OPEN" {
            continue;
        }
        if let Some(obligation) = registry.get(&blocker.obligation) {
            if obligation.state == "SATISFIED" {
                violations.push(format!(
                    "open blocker on satisfied obligation: {}",
                    blocker.obligation
                ));
            }
        }
    }

    // 3. Closure prose: a SATISFIED justification must not admit unfinished work.
    for obligation in registry.obligations() {
        if obligation.state != "SATISFIED" {
            continue;
        }
        if let Some(closure) = &obligation.closure {
            if let Some(violation) =
                unfinished_justification(&obligation.id, &closure.justification)
            {
                violations.push(violation);
            }
        }
    }

    // 4. Triage ledger: pending decisions stay pending until a reviewer decides.
    if let Some(bytes) = dispositions_json {
        match triage_violations(bytes) {
            Ok(mut found) => violations.append(&mut found),
            Err(reason) => violations.push(format!("dispositions unreadable: {reason}")),
        }
    }

    violations.sort();
    let ok = violations.is_empty();
    GateReport { violations, ok }
}

/// Strict-mode presence check for the gate's secondary inputs (TELOS.037).
///
/// A non-strict gate tolerates an absent blockers or dispositions file. A
/// fail-closed gate must not: it treats a missing input as a violation so that
/// deleting the file cannot silently disable a control. Each returned string
/// names one missing input (`"missing blockers"` or `"missing dispositions"`);
/// an empty result means both inputs are present.
pub fn strict_gate_inputs(blockers: Option<&Blockers>, dispositions: Option<&[u8]>) -> Vec<String> {
    let mut violations = Vec::new();
    if blockers.is_none() {
        violations.push("missing blockers".to_string());
    }
    if dispositions.is_none() {
        violations.push("missing dispositions".to_string());
    }
    violations
}

/// The triage-ledger violations in one disposition ledger, or why it is unreadable.
fn triage_violations(bytes: &[u8]) -> Result<Vec<String>, String> {
    let json = parse(bytes).map_err(|error| error.to_string())?;
    let items = json
        .get("items")
        .ok_or_else(|| "missing \"items\" array".to_string())?
        .as_array()
        .ok_or_else(|| "\"items\" must be a JSON array".to_string())?;
    if items.is_empty() {
        return Err("\"items\" is empty".to_string());
    }

    let mut violations = Vec::new();
    for item in items {
        let id = item.get("id").and_then(Json::as_str).unwrap_or("");
        let state = item.get("state").and_then(Json::as_str).unwrap_or("");
        if state != AWAITING_REVIEW {
            violations.push(format!("disposition for {id} has non-review state {state}"));
        }
        if COMPLETION_STATES.contains(&state) {
            violations.push(format!(
                "disposition for {id} claims completion state {state}"
            ));
        }
    }
    Ok(violations)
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

/// Mixed dependency/supersession cycle check (TELOS.008 mixed-cycle).
///
/// Each id points to every dependency, and a `SUPERSEDED` id points to its
/// superseder (the obligation whose `supersedes` names it). A cycle in this
/// union graph is a circular justification even when the dependency-only and
/// supersession-only graphs are each acyclic.
fn mixed_cycle_check(
    obligations: &[Obligation],
    index: &BTreeMap<&str, usize>,
) -> Result<(), String> {
    let mut adjacency: Vec<Vec<usize>> = vec![Vec::new(); obligations.len()];

    // The first id-sorted obligation that names `target` in `supersedes` is its
    // superseder, matching [`superseder`].
    let mut superseders: BTreeMap<&str, usize> = BTreeMap::new();
    for (position, obligation) in obligations.iter().enumerate() {
        if let Some(target) = obligation.supersedes.as_deref() {
            superseders.entry(target).or_insert(position);
        }
    }

    for (position, obligation) in obligations.iter().enumerate() {
        for dependency in &obligation.dependencies {
            if let Some(&next) = index.get(dependency.as_str()) {
                adjacency[position].push(next);
            }
        }
        if obligation.state == "SUPERSEDED" {
            if let Some(&next) = superseders.get(obligation.id.as_str()) {
                adjacency[position].push(next);
            }
        }
    }

    let mut marks = vec![0u8; obligations.len()];
    for position in 0..obligations.len() {
        mixed_cycle_visit(position, obligations, &adjacency, &mut marks)?;
    }
    Ok(())
}

/// Depth-first mixed-graph cycle check. `0` unvisited, `1` on stack, `2` done.
fn mixed_cycle_visit(
    current: usize,
    obligations: &[Obligation],
    adjacency: &[Vec<usize>],
    marks: &mut [u8],
) -> Result<(), String> {
    match marks[current] {
        1 => {
            return Err(format!(
                "obligation {:?}: cycle combining dependency and supersession edges detected (TELOS.008 mixed-cycle)",
                obligations[current].id
            ))
        }
        2 => return Ok(()),
        _ => {}
    }
    marks[current] = 1;
    for &next in &adjacency[current] {
        mixed_cycle_visit(next, obligations, adjacency, marks)?;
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
        acceptance_digest: field_optional_string(object, "acceptance_digest", &id)?,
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

fn blocker_from_json(value: &Json, index: usize) -> Result<Blocker, String> {
    let object = value
        .as_obj()
        .ok_or_else(|| format!("blockers[{index}] must be a JSON object"))?;
    let obligation = match object.get("obligation") {
        Some(Json::Str(id)) if !id.is_empty() => id.clone(),
        Some(Json::Str(_)) => return Err(format!("blockers[{index}] has an empty \"obligation\"")),
        Some(_) => {
            return Err(format!(
                "blockers[{index}] field \"obligation\" must be a string"
            ))
        }
        None => return Err(format!("blockers[{index}] is missing field \"obligation\"")),
    };

    Ok(Blocker {
        obligation: obligation.clone(),
        acceptance: blocker_str(object, "acceptance", &obligation)?,
        root_cause: blocker_str(object, "root_cause", &obligation)?,
        failing_command: blocker_str(object, "failing_command", &obligation)?,
        exit_status: blocker_exit_status(object, &obligation)?,
        environment: blocker_str(object, "environment", &obligation)?,
        dependency: blocker_str(object, "dependency", &obligation)?,
        resolution: blocker_str(object, "resolution", &obligation)?,
        verification_command: blocker_str(object, "verification_command", &obligation)?,
        required_evidence: blocker_str(object, "required_evidence", &obligation)?,
        workstream: blocker_str(object, "workstream", &obligation)?,
        last_revalidated: blocker_str(object, "last_revalidated", &obligation)?,
        status: blocker_str(object, "status", &obligation)?,
    })
}

fn blocker_str(
    object: &BTreeMap<String, Json>,
    key: &str,
    obligation: &str,
) -> Result<String, String> {
    match object.get(key) {
        Some(Json::Str(value)) => Ok(value.clone()),
        Some(_) => Err(format!(
            "blocker {obligation:?}: field {key:?} must be a string (TELOS.037 schema)"
        )),
        None => Err(format!(
            "blocker {obligation:?}: missing field {key:?} (TELOS.037 schema)"
        )),
    }
}

fn blocker_exit_status(
    object: &BTreeMap<String, Json>,
    obligation: &str,
) -> Result<Option<i64>, String> {
    match object.get("exit_status") {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Num(number)) if number.is_finite() && number.fract() == 0.0 => {
            Ok(Some(*number as i64))
        }
        Some(_) => Err(format!(
            "blocker {obligation:?}: field \"exit_status\" must be an integer or null (TELOS.037 schema)"
        )),
    }
}

/// Whether `value` is a `YYYY-MM-DD`-shaped 10-character date with a sane
/// month and day. This checks shape and range, not calendar validity.
fn is_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = bytes
        .iter()
        .enumerate()
        .all(|(position, byte)| position == 4 || position == 7 || byte.is_ascii_digit());
    if !digits {
        return false;
    }
    let month = u32::from(bytes[5] - b'0') * 10 + u32::from(bytes[6] - b'0');
    let day = u32::from(bytes[8] - b'0') * 10 + u32::from(bytes[9] - b'0');
    (1..=12).contains(&month) && (1..=31).contains(&day)
}
