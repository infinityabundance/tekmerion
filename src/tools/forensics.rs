//! Forensic residual diagnosis (FRF): a narrow, typed, local layer.
//!
//! Discovery (DSFB) asks *what mathematics is missing*. Forensic residual
//! diagnosis asks *why the existing machinery failed to preserve it*. This
//! module is the latter, deliberately small: it records assumptions, the uses
//! that consume them, typed fact provenance across one transformation, and
//! defeaters with an explicit status. It does **not** import an external FRF
//! runtime and it does **not** make kernel calls.
//!
//! # Exploration plane, not a certificate
//!
//! A [`ForensicLedger`] is exploration-plane data. It is **not** a proof object,
//! is not on the native verdict path, and is never read by the trusted checker.
//! An admitted support leaf recorded here is **not a true proposition**: it is a
//! claim under investigation. A defeater that reaches [`DefeaterStatus::LocallyResolved`]
//! records that one obligation was repaired, not that the underlying compiler
//! assumption was the unique root cause, and not that any universal statement is
//! discharged.
//!
//! # Typed provenance and backward tracing
//!
//! [`AssumptionUse`] records, for one transformation of one obligation, which
//! facts were *required*, which were *retained*, and which were *discarded*.
//! [`ForensicLedger::trace_unavailable`] is the core diagnostic: given a fact that
//! a residual exposed as unconstrained, it returns the uses whose
//! `required_facts` contain the fact but whose `retained_facts` do not. Those are
//! the places where the relationship ceased to be available.
//!
//! An explicit `discarded_facts` entry does not suppress the trace. An agent may
//! *document* that a transformation dropped a fact; documentation is not
//! preservation, so a required-but-unretained fact is still reported. The trace
//! is sound as a description of availability, not as a proof of intent.

use std::collections::BTreeMap;

use crate::tools::json::{encode, Json};

/// An assumption introduced by a transformation, audited after the fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssumptionId(pub String);

/// The transformation whose use of an assumption is under audit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformationId(pub String);

/// The obligation that remains after a transformation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObligationId(pub String);

/// The class of an assumption. Only [`AssumptionClass::Implementation`] is
/// relevant to the XCII.8–9 replay, where the eliminated flag definition was an
/// implementation detail of the accumulation tactic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssumptionClass {
    Logical,
    Semantic,
    Implementation,
    Environmental,
    Physical,
    Institutional,
}

impl AssumptionClass {
    pub fn as_str(self) -> &'static str {
        match self {
            AssumptionClass::Logical => "logical",
            AssumptionClass::Semantic => "semantic",
            AssumptionClass::Implementation => "implementation",
            AssumptionClass::Environmental => "environmental",
            AssumptionClass::Physical => "physical",
            AssumptionClass::Institutional => "institutional",
        }
    }
}

/// One assumption, with its class and its statement. A scope is part of the
/// statement because an assumption without a scope cannot be falsified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assumption {
    pub id: AssumptionId,
    pub class: AssumptionClass,
    pub statement: String,
}

/// A fact referenced by a use's typed provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactId(pub String);

/// Typed provenance for one transformation of one obligation.
///
/// `required_facts` is what the remaining obligation needs. `retained_facts` is
/// what the transformation actually kept. `discarded_facts` is what the
/// transformation documented as dropped. A fact in `required_facts` that is
/// absent from `retained_facts` is the forensic signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssumptionUse {
    pub assumption: AssumptionId,
    pub transformation: TransformationId,
    pub obligation: ObligationId,
    /// A `SemanticContextId` for now; kept as a string until contexts are typed.
    pub context: String,
    pub required_facts: Vec<FactId>,
    pub retained_facts: Vec<FactId>,
    pub discarded_facts: Vec<FactId>,
}

/// The status of a defeater. This is a *diagnostic* status, not a kernel
/// verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefeaterStatus {
    Open,
    Diagnosed,
    Refuted,
    LocallyResolved,
    UniversallyDischarged,
    Stale,
    Unknown,
}

impl DefeaterStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DefeaterStatus::Open => "open",
            DefeaterStatus::Diagnosed => "diagnosed",
            DefeaterStatus::Refuted => "refuted",
            DefeaterStatus::LocallyResolved => "locally_resolved",
            DefeaterStatus::UniversallyDischarged => "universally_discharged",
            DefeaterStatus::Stale => "stale",
            DefeaterStatus::Unknown => "unknown",
        }
    }
}

/// One defeater: an objection, its current diagnostic status, the evidence that
/// bears on it, and the scope in which the status is claimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defeater {
    pub id: String,
    pub claim: String,
    pub status: DefeaterStatus,
    pub evidence: Vec<String>,
    pub scope: String,
}

/// The two failure classes the XCII.8–9 incident separates. They are kept
/// distinct because a repair that addresses one does not address the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureClass {
    /// The abstraction lost a relationship the remaining obligation needs.
    SemanticDependencyLoss,
    /// The relationship may be present but the backend cannot interpret the
    /// representation it arrives in.
    RepresentationIncompatibility,
}

impl FailureClass {
    pub fn as_str(self) -> &'static str {
        match self {
            FailureClass::SemanticDependencyLoss => "semantic-dependency-loss",
            FailureClass::RepresentationIncompatibility => "representation-incompatibility",
        }
    }
}

/// A failure-class record, tied to the defeater that evidences it. Recording the
/// class separately prevents one defender from silently standing for both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureClassRecord {
    pub class: FailureClass,
    pub defeater: String,
    pub description: String,
}

/// The evidence prefix that alone permits [`DefeaterStatus::UniversallyDischarged`].
///
/// A local repair, even a successful one, must not be written with this prefix:
/// the prefix is a typed claim that an independent universal proof exists.
pub const UNIVERSAL_PROOF_EVIDENCE_PREFIX: &str = "universal-proof:";

const EXPLORATION_NOTE: &str = "Exploration-plane data, not a certificate: an admitted support leaf is not a true proposition, and this ledger is outside the trusted checker.";

/// A forensic ledger: assumptions, uses, defeaters, and the explicitly separated
/// failure classes. Insertion order is preserved so serialisation is
/// deterministic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForensicLedger {
    assumptions: Vec<Assumption>,
    uses: Vec<AssumptionUse>,
    defeaters: Vec<Defeater>,
    failure_classes: Vec<FailureClassRecord>,
}

impl ForensicLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_assumption(&mut self, a: Assumption) {
        self.assumptions.push(a);
    }

    /// Add a use. Refuses a use that names an assumption not already declared:
    /// an untraceable use is a malformed ledger, not a silent orphan.
    pub fn add_use(&mut self, u: AssumptionUse) -> Result<(), String> {
        if !self.assumptions.iter().any(|a| a.id == u.assumption) {
            return Err(format!("unknown assumption id: {}", u.assumption.0));
        }
        self.uses.push(u);
        Ok(())
    }

    pub fn add_defeater(&mut self, d: Defeater) {
        self.defeaters.push(d);
    }

    pub fn add_failure_class(&mut self, record: FailureClassRecord) {
        self.failure_classes.push(record);
    }

    /// Backward trace: given a fact that a residual exposed as unconstrained,
    /// return the uses whose `required_facts` contain it but whose
    /// `retained_facts` do not, i.e. where the relationship ceased to be
    /// available.
    ///
    /// A use that lists the fact in `discarded_facts` is not excluded: an
    /// explicit discard documents the loss but does not preserve the
    /// relationship. The returned order is insertion order.
    pub fn trace_unavailable(&self, fact: &FactId) -> Vec<&AssumptionUse> {
        self.uses
            .iter()
            .filter(|u| {
                u.required_facts.iter().any(|f| f == fact)
                    && !u.retained_facts.iter().any(|f| f == fact)
            })
            .collect()
    }

    /// Move one defeater to a new diagnostic status.
    ///
    /// * [`DefeaterStatus::Refuted`] requires non-empty evidence.
    /// * [`DefeaterStatus::UniversallyDischarged`] requires evidence that names
    ///   an independent universal proof, i.e. an entry beginning with
    ///   [`UNIVERSAL_PROOF_EVIDENCE_PREFIX`]. A local repair never qualifies.
    /// * [`DefeaterStatus::Stale`] is reachable without evidence.
    pub fn transition(&mut self, id: &str, to: DefeaterStatus) -> Result<(), String> {
        let d = self
            .defeaters
            .iter_mut()
            .find(|d| d.id == id)
            .ok_or_else(|| format!("unknown defeater id: {id}"))?;
        if to == DefeaterStatus::Refuted && !d.evidence.iter().any(|e| !e.trim().is_empty()) {
            return Err(format!(
                "defeater {id:?} cannot be Refuted without evidence"
            ));
        }
        if to == DefeaterStatus::UniversallyDischarged
            && !names_independent_universal_proof(&d.evidence)
        {
            return Err(format!(
                "defeater {id:?} cannot be UniversallyDischarged: no evidence cites an \
                 independent universal proof (prefix {:?})",
                UNIVERSAL_PROOF_EVIDENCE_PREFIX
            ));
        }
        d.status = to;
        Ok(())
    }

    pub fn assumptions(&self) -> &[Assumption] {
        &self.assumptions
    }

    pub fn uses(&self) -> &[AssumptionUse] {
        &self.uses
    }

    pub fn defeaters(&self) -> &[Defeater] {
        &self.defeaters
    }

    pub fn failure_classes(&self) -> &[FailureClassRecord] {
        &self.failure_classes
    }

    pub fn defeater(&self, id: &str) -> Option<&Defeater> {
        self.defeaters.iter().find(|d| d.id == id)
    }

    /// Canonical, deterministic JSON. Object keys are sorted by
    /// [`BTreeMap`] order and collections keep insertion order, so equal ledgers
    /// always produce identical bytes.
    pub fn to_json(&self) -> Json {
        let mut root = BTreeMap::new();
        root.insert(
            "schema".to_string(),
            Json::Str("tekmerion.forensics.v1".to_string()),
        );
        root.insert("plane".to_string(), Json::Str("exploration".to_string()));
        root.insert("trusted_checker".to_string(), Json::Bool(false));
        root.insert("note".to_string(), Json::Str(EXPLORATION_NOTE.to_string()));
        root.insert(
            "assumptions".to_string(),
            Json::Arr(self.assumptions.iter().map(assumption_json).collect()),
        );
        root.insert(
            "uses".to_string(),
            Json::Arr(self.uses.iter().map(use_json).collect()),
        );
        root.insert(
            "defeaters".to_string(),
            Json::Arr(self.defeaters.iter().map(defeater_json).collect()),
        );
        root.insert(
            "failure_classes".to_string(),
            Json::Arr(
                self.failure_classes
                    .iter()
                    .map(failure_class_json)
                    .collect(),
            ),
        );
        Json::Obj(root)
    }

    pub fn render_json(&self) -> String {
        encode(&self.to_json())
    }
}

fn names_independent_universal_proof(evidence: &[String]) -> bool {
    evidence
        .iter()
        .any(|e| e.trim_start().starts_with(UNIVERSAL_PROOF_EVIDENCE_PREFIX))
}

fn object(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn json_strings(items: &[String]) -> Json {
    Json::Arr(items.iter().cloned().map(Json::Str).collect())
}

fn json_facts(items: &[FactId]) -> Json {
    Json::Arr(items.iter().map(|f| Json::Str(f.0.clone())).collect())
}

fn assumption_json(a: &Assumption) -> Json {
    object(vec![
        ("id", Json::Str(a.id.0.clone())),
        ("class", Json::Str(a.class.as_str().to_string())),
        ("statement", Json::Str(a.statement.clone())),
    ])
}

fn use_json(u: &AssumptionUse) -> Json {
    object(vec![
        ("assumption", Json::Str(u.assumption.0.clone())),
        ("transformation", Json::Str(u.transformation.0.clone())),
        ("obligation", Json::Str(u.obligation.0.clone())),
        ("context", Json::Str(u.context.clone())),
        ("required_facts", json_facts(&u.required_facts)),
        ("retained_facts", json_facts(&u.retained_facts)),
        ("discarded_facts", json_facts(&u.discarded_facts)),
    ])
}

fn defeater_json(d: &Defeater) -> Json {
    object(vec![
        ("id", Json::Str(d.id.clone())),
        ("claim", Json::Str(d.claim.clone())),
        ("status", Json::Str(d.status.as_str().to_string())),
        ("evidence", json_strings(&d.evidence)),
        ("scope", Json::Str(d.scope.clone())),
    ])
}

fn failure_class_json(f: &FailureClassRecord) -> Json {
    object(vec![
        ("class", Json::Str(f.class.as_str().to_string())),
        ("defeater", Json::Str(f.defeater.clone())),
        ("description", Json::Str(f.description.clone())),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn use_with(required: &[&str], retained: &[&str], discarded: &[&str]) -> AssumptionUse {
        AssumptionUse {
            assumption: AssumptionId("A1".into()),
            transformation: TransformationId("T1".into()),
            obligation: ObligationId("O1".into()),
            context: "C1".into(),
            required_facts: required.iter().map(|s| FactId((*s).into())).collect(),
            retained_facts: retained.iter().map(|s| FactId((*s).into())).collect(),
            discarded_facts: discarded.iter().map(|s| FactId((*s).into())).collect(),
        }
    }

    fn ledger() -> ForensicLedger {
        let mut l = ForensicLedger::new();
        l.add_assumption(Assumption {
            id: AssumptionId("A1".into()),
            class: AssumptionClass::Implementation,
            statement: "s".into(),
        });
        l
    }

    #[test]
    fn a_declared_use_is_accepted_and_an_undeclared_one_is_refused() {
        let mut l = ledger();
        assert!(l.add_use(use_with(&["F"], &["F"], &[])).is_ok());
        let mut orphan = use_with(&["F"], &["F"], &[]);
        orphan.assumption = AssumptionId("MISSING".into());
        assert!(l.add_use(orphan).is_err());
    }

    #[test]
    fn trace_reports_required_facts_that_were_not_retained() {
        let mut l = ledger();
        l.add_use(use_with(&["F"], &[], &["F"])).unwrap();
        l.add_use(use_with(&["F"], &["F"], &[])).unwrap();
        let traced = l.trace_unavailable(&FactId("F".into()));
        assert_eq!(traced.len(), 1, "the retained use must not be reported");
        assert_eq!(traced[0].transformation.0, "T1");
    }

    #[test]
    fn transition_refuses_universal_discharge_without_a_universal_proof() {
        let mut l = ledger();
        l.add_defeater(Defeater {
            id: "D1".into(),
            claim: "c".into(),
            status: DefeaterStatus::Open,
            evidence: vec!["local repair closed one obligation".into()],
            scope: "one obligation".into(),
        });
        assert!(l
            .transition("D1", DefeaterStatus::UniversallyDischarged)
            .is_err());
    }
}
