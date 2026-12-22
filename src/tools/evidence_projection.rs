//! Canonical evidence model and deterministic DSSE / in-toto / SARIF
//! projections (T11.128.3).
//!
//! **Not on the verdict path.** One authoritative, typed mathematical evidence
//! state (`CanonicalEvidence`) is projected deterministically to three
//! interoperable representations:
//!
//! * an authenticated DSSE envelope (`payloadType` =
//!   `application/vnd.in-toto+json`, base64url payload carrying the exact
//!   canonical in-toto statement bytes, and a `signatures` list using real
//!   HMAC-SHA-256 over the DSSE pre-authentication encoding with declared
//!   fixture keys);
//! * an in-toto v1 Statement (`_type` = `https://in-toto.io/Statement/v1`, one
//!   subject with a name and digest map, the Tekmerion `assurance-closure/v1`
//!   predicate type and a predicate carrying the canonical model); and
//! * a SARIF 2.1.0 log (`version`, `$schema`, one run with tool/driver/rules
//!   and results carrying `ruleId`, `level`, `message`, `locations` and
//!   `properties`).
//!
//! Every projection embeds the canonical model JSON and its digest, so inverse
//! projection recovers the exact canonical model without loss. Inverse
//! projection re-derives the full projection and refuses any mismatch, unknown
//! field, malformed base64url, wrong statement type/predicate type/version, or
//! invalid/absent signature. An unsigned or invalidly signed envelope is never
//! accepted. Signatures are declared test-fixture HMAC keys only; external PKI
//! and public-key identity are absent.

use std::collections::BTreeMap;
use std::fmt;

use crate::tools::assurance_gate::hmac_sha256;
use crate::tools::in_toto_predicates::PREDICATE_NAMESPACE_BASE;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.evidence-projections/1";
pub const TASK: &str = "T11.128.3";
pub const CANONICAL_SCHEMA: &str = "tekmerion.canonical-evidence/1";
pub const DSSE_SCHEMA: &str = "tekmerion.dsse-envelope/1";
pub const INTOTO_SCHEMA: &str = "tekmerion.in-toto-statement/1";
pub const SARIF_SCHEMA: &str = "tekmerion.sarif-log/1";

pub const INTOTO_STATEMENT_TYPE: &str = "https://in-toto.io/Statement/v1";
pub const DSSE_PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";
pub const PREDICATE_LOCAL_NAME: &str = "assurance-closure/v1";
pub const PREDICATE_TYPE: &str = "https://tekmerion.dev/predicates/assurance-closure/v1";
pub const SARIF_VERSION: &str = "2.1.0";
pub const SARIF_SCHEMA_URI: &str = "https://json.schemastore.org/sarif-2.1.0.json";
pub const TOOL_NAME: &str = "tekmerion";
pub const TOOL_INFORMATION_URI: &str = "https://github.com/infinityabundance/tekmerion";
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectionError {
    pub code: &'static str,
    pub message: String,
}

impl ProjectionError {
    pub fn new(code: &'static str, message: impl Into<String>) -> ProjectionError {
        ProjectionError {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ProjectionError {}

fn err<T>(code: &'static str, message: impl Into<String>) -> Result<T, ProjectionError> {
    Err(ProjectionError::new(code, message))
}

// ---------------------------------------------------------------------------
// Canonical evidence model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TheoremFact {
    pub theorem_id: String,
    pub statement_digest: String,
    pub conclusion: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofFact {
    pub proof_id: String,
    pub foundation: String,
    pub proof_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateFact {
    pub certificate_id: String,
    pub certificate_digest: String,
    pub checker_id: String,
    pub checker_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckerFact {
    pub checker_id: String,
    pub checker_digest: String,
    pub authority: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssumptionFact {
    pub assumption_id: String,
    pub formula: String,
    pub formula_digest: String,
    pub discharged: bool,
    pub witness_digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefeaterFact {
    pub defeater_id: String,
    pub target_id: String,
    pub status: String,
    pub reason_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyFact {
    pub dependency_id: String,
    pub kind: String,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceFact {
    pub resource_id: String,
    pub unit: String,
    pub limit: u64,
    pub spent: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyFact {
    pub policy_id: String,
    pub policy_version: u64,
    pub policy_digest: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalEvidence {
    pub theorem: TheoremFact,
    pub proof: ProofFact,
    pub certificate: CertificateFact,
    pub checker: CheckerFact,
    pub assumptions: Vec<AssumptionFact>,
    pub defeaters: Vec<DefeaterFact>,
    pub dependencies: Vec<DependencyFact>,
    pub resources: Vec<ResourceFact>,
    pub policies: Vec<PolicyFact>,
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | ':' | '/'))
}

fn is_obj<'a>(
    value: &'a Json,
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, ProjectionError> {
    value
        .as_obj()
        .ok_or_else(|| ProjectionError::new("WrongType", format!("{context} must be an object")))
}

fn exact_keys<'a>(
    value: &'a Json,
    expected: &[&str],
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, ProjectionError> {
    let map = is_obj(value, context)?;
    for key in expected {
        if !map.contains_key(*key) {
            return err("MissingField", format!("{context} missing field {key:?}"));
        }
    }
    for key in map.keys() {
        if !expected.contains(&key.as_str()) {
            return err(
                "UnknownField",
                format!("{context} has unknown field {key:?}"),
            );
        }
    }
    Ok(map)
}

fn str_field<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a str, ProjectionError> {
    map.get(key).and_then(Json::as_str).ok_or_else(|| {
        ProjectionError::new("WrongType", format!("{context}.{key} must be a string"))
    })
}

fn bool_field(
    map: &BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<bool, ProjectionError> {
    map.get(key).and_then(Json::as_bool).ok_or_else(|| {
        ProjectionError::new("WrongType", format!("{context}.{key} must be a boolean"))
    })
}

fn u64_field(
    map: &BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<u64, ProjectionError> {
    map.get(key).and_then(Json::as_u64).ok_or_else(|| {
        ProjectionError::new(
            "WrongType",
            format!("{context}.{key} must be an unsigned integer"),
        )
    })
}

fn arr_field<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<&'a [Json], ProjectionError> {
    map.get(key).and_then(Json::as_array).ok_or_else(|| {
        ProjectionError::new("WrongType", format!("{context}.{key} must be an array"))
    })
}

fn require_digest(value: &str, context: &str) -> Result<(), ProjectionError> {
    if is_lower_hex64(value) {
        Ok(())
    } else {
        err(
            "BadDigest",
            format!("{context} must be 64 lowercase hexadecimal characters"),
        )
    }
}

fn require_id(value: &str, context: &str) -> Result<(), ProjectionError> {
    if valid_id(value) {
        Ok(())
    } else {
        err(
            "InvalidModel",
            format!("{context} is not a valid identifier"),
        )
    }
}

fn sorted_unique<T, F>(items: &[T], id: F, context: &str) -> Result<(), ProjectionError>
where
    F: Fn(&T) -> &str,
{
    let mut previous: Option<&str> = None;
    for item in items {
        let current = id(item);
        if let Some(prev) = previous {
            if current == prev {
                return err("DuplicateId", format!("{context} duplicate id {current:?}"));
            }
            if current < prev {
                return err(
                    "NonCanonicalOrder",
                    format!("{context} ids are not in canonical ascending order"),
                );
            }
        }
        previous = Some(current);
    }
    Ok(())
}

impl TheoremFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("theorem_id", Json::Str(self.theorem_id.clone())),
            ("statement_digest", Json::Str(self.statement_digest.clone())),
            ("conclusion", Json::Str(self.conclusion.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &["theorem_id", "statement_digest", "conclusion"],
            "theorem",
        )?;
        let fact = TheoremFact {
            theorem_id: str_field(map, "theorem_id", "theorem")?.to_string(),
            statement_digest: str_field(map, "statement_digest", "theorem")?.to_string(),
            conclusion: str_field(map, "conclusion", "theorem")?.to_string(),
        };
        require_id(&fact.theorem_id, "theorem.theorem_id")?;
        require_digest(&fact.statement_digest, "theorem.statement_digest")?;
        if fact.conclusion.trim().is_empty() {
            return err("InvalidModel", "theorem.conclusion must not be empty");
        }
        Ok(fact)
    }
}

impl ProofFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("proof_id", Json::Str(self.proof_id.clone())),
            ("foundation", Json::Str(self.foundation.clone())),
            ("proof_digest", Json::Str(self.proof_digest.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(value, &["proof_id", "foundation", "proof_digest"], "proof")?;
        let fact = ProofFact {
            proof_id: str_field(map, "proof_id", "proof")?.to_string(),
            foundation: str_field(map, "foundation", "proof")?.to_string(),
            proof_digest: str_field(map, "proof_digest", "proof")?.to_string(),
        };
        require_id(&fact.proof_id, "proof.proof_id")?;
        require_id(&fact.foundation, "proof.foundation")?;
        require_digest(&fact.proof_digest, "proof.proof_digest")?;
        Ok(fact)
    }
}

impl CertificateFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("certificate_id", Json::Str(self.certificate_id.clone())),
            (
                "certificate_digest",
                Json::Str(self.certificate_digest.clone()),
            ),
            ("checker_id", Json::Str(self.checker_id.clone())),
            ("checker_digest", Json::Str(self.checker_digest.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &[
                "certificate_id",
                "certificate_digest",
                "checker_id",
                "checker_digest",
            ],
            "certificate",
        )?;
        let fact = CertificateFact {
            certificate_id: str_field(map, "certificate_id", "certificate")?.to_string(),
            certificate_digest: str_field(map, "certificate_digest", "certificate")?.to_string(),
            checker_id: str_field(map, "checker_id", "certificate")?.to_string(),
            checker_digest: str_field(map, "checker_digest", "certificate")?.to_string(),
        };
        require_id(&fact.certificate_id, "certificate.certificate_id")?;
        require_digest(&fact.certificate_digest, "certificate.certificate_digest")?;
        require_id(&fact.checker_id, "certificate.checker_id")?;
        require_digest(&fact.checker_digest, "certificate.checker_digest")?;
        Ok(fact)
    }
}

impl CheckerFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("checker_id", Json::Str(self.checker_id.clone())),
            ("checker_digest", Json::Str(self.checker_digest.clone())),
            ("authority", Json::Str(self.authority.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &["checker_id", "checker_digest", "authority"],
            "checker",
        )?;
        let fact = CheckerFact {
            checker_id: str_field(map, "checker_id", "checker")?.to_string(),
            checker_digest: str_field(map, "checker_digest", "checker")?.to_string(),
            authority: str_field(map, "authority", "checker")?.to_string(),
        };
        require_id(&fact.checker_id, "checker.checker_id")?;
        require_digest(&fact.checker_digest, "checker.checker_digest")?;
        if fact.authority.trim().is_empty() {
            return err("InvalidModel", "checker.authority must not be empty");
        }
        Ok(fact)
    }
}

impl AssumptionFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("assumption_id", Json::Str(self.assumption_id.clone())),
            ("formula", Json::Str(self.formula.clone())),
            ("formula_digest", Json::Str(self.formula_digest.clone())),
            ("discharged", Json::Bool(self.discharged)),
            (
                "witness_digest",
                self.witness_digest
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &[
                "assumption_id",
                "formula",
                "formula_digest",
                "discharged",
                "witness_digest",
            ],
            "assumption",
        )?;
        let witness = match map.get("witness_digest") {
            Some(Json::Null) => None,
            Some(Json::Str(text)) => Some(text.clone()),
            _ => {
                return err(
                    "WrongType",
                    "assumption.witness_digest must be a string or null",
                )
            }
        };
        let fact = AssumptionFact {
            assumption_id: str_field(map, "assumption_id", "assumption")?.to_string(),
            formula: str_field(map, "formula", "assumption")?.to_string(),
            formula_digest: str_field(map, "formula_digest", "assumption")?.to_string(),
            discharged: bool_field(map, "discharged", "assumption")?,
            witness_digest: witness,
        };
        require_id(&fact.assumption_id, "assumption.assumption_id")?;
        require_digest(&fact.formula_digest, "assumption.formula_digest")?;
        if fact.formula.trim().is_empty() {
            return err("InvalidModel", "assumption.formula must not be empty");
        }
        match (&fact.witness_digest, fact.discharged) {
            (Some(witness), _) => require_digest(witness, "assumption.witness_digest")?,
            (None, true) => {
                return err(
                    "InvalidModel",
                    "a discharged assumption requires witness_digest",
                )
            }
            (None, false) => {}
        }
        Ok(fact)
    }
}

impl DefeaterFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("defeater_id", Json::Str(self.defeater_id.clone())),
            ("target_id", Json::Str(self.target_id.clone())),
            ("status", Json::Str(self.status.clone())),
            ("reason_digest", Json::Str(self.reason_digest.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &["defeater_id", "target_id", "status", "reason_digest"],
            "defeater",
        )?;
        let fact = DefeaterFact {
            defeater_id: str_field(map, "defeater_id", "defeater")?.to_string(),
            target_id: str_field(map, "target_id", "defeater")?.to_string(),
            status: str_field(map, "status", "defeater")?.to_string(),
            reason_digest: str_field(map, "reason_digest", "defeater")?.to_string(),
        };
        require_id(&fact.defeater_id, "defeater.defeater_id")?;
        require_id(&fact.target_id, "defeater.target_id")?;
        require_digest(&fact.reason_digest, "defeater.reason_digest")?;
        if fact.status != "open" && fact.status != "closed" {
            return err(
                "InvalidModel",
                "defeater.status must be \"open\" or \"closed\"",
            );
        }
        Ok(fact)
    }
}

impl DependencyFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("dependency_id", Json::Str(self.dependency_id.clone())),
            ("kind", Json::Str(self.kind.clone())),
            ("digest", Json::Str(self.digest.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(value, &["dependency_id", "kind", "digest"], "dependency")?;
        let fact = DependencyFact {
            dependency_id: str_field(map, "dependency_id", "dependency")?.to_string(),
            kind: str_field(map, "kind", "dependency")?.to_string(),
            digest: str_field(map, "digest", "dependency")?.to_string(),
        };
        require_id(&fact.dependency_id, "dependency.dependency_id")?;
        require_digest(&fact.digest, "dependency.digest")?;
        if fact.kind != "semantic" && fact.kind != "subject" && fact.kind != "attestation" {
            return err(
                "InvalidModel",
                "dependency.kind must be semantic, subject or attestation",
            );
        }
        Ok(fact)
    }
}

impl ResourceFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("resource_id", Json::Str(self.resource_id.clone())),
            ("unit", Json::Str(self.unit.clone())),
            ("limit", Json::UInt(self.limit)),
            ("spent", Json::UInt(self.spent)),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &["resource_id", "unit", "limit", "spent"],
            "resource",
        )?;
        let fact = ResourceFact {
            resource_id: str_field(map, "resource_id", "resource")?.to_string(),
            unit: str_field(map, "unit", "resource")?.to_string(),
            limit: u64_field(map, "limit", "resource")?,
            spent: u64_field(map, "spent", "resource")?,
        };
        require_id(&fact.resource_id, "resource.resource_id")?;
        require_id(&fact.unit, "resource.unit")?;
        Ok(fact)
    }
}

impl PolicyFact {
    fn to_json(&self) -> Json {
        Json::object([
            ("policy_id", Json::Str(self.policy_id.clone())),
            ("policy_version", Json::UInt(self.policy_version)),
            ("policy_digest", Json::Str(self.policy_digest.clone())),
            ("status", Json::Str(self.status.clone())),
        ])
    }

    fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &["policy_id", "policy_version", "policy_digest", "status"],
            "policy",
        )?;
        let fact = PolicyFact {
            policy_id: str_field(map, "policy_id", "policy")?.to_string(),
            policy_version: u64_field(map, "policy_version", "policy")?,
            policy_digest: str_field(map, "policy_digest", "policy")?.to_string(),
            status: str_field(map, "status", "policy")?.to_string(),
        };
        require_id(&fact.policy_id, "policy.policy_id")?;
        require_digest(&fact.policy_digest, "policy.policy_digest")?;
        if fact.status != "compliant" && fact.status != "noncompliant" {
            return err(
                "InvalidModel",
                "policy.status must be compliant or noncompliant",
            );
        }
        Ok(fact)
    }
}

impl CanonicalEvidence {
    pub fn validate(&self) -> Result<(), ProjectionError> {
        require_id(&self.theorem.theorem_id, "theorem.theorem_id")?;
        require_digest(&self.theorem.statement_digest, "theorem.statement_digest")?;
        if self.theorem.conclusion.trim().is_empty() {
            return err("InvalidModel", "theorem.conclusion must not be empty");
        }
        require_id(&self.proof.proof_id, "proof.proof_id")?;
        require_id(&self.proof.foundation, "proof.foundation")?;
        require_digest(&self.proof.proof_digest, "proof.proof_digest")?;
        require_id(
            &self.certificate.certificate_id,
            "certificate.certificate_id",
        )?;
        require_digest(
            &self.certificate.certificate_digest,
            "certificate.certificate_digest",
        )?;
        require_id(&self.checker.checker_id, "checker.checker_id")?;
        require_digest(&self.checker.checker_digest, "checker.checker_digest")?;
        if self.checker.authority.trim().is_empty() {
            return err("InvalidModel", "checker.authority must not be empty");
        }
        if self.certificate.checker_id != self.checker.checker_id
            || self.certificate.checker_digest != self.checker.checker_digest
        {
            return err(
                "InvalidModel",
                "certificate checker identity does not match checker fact",
            );
        }
        sorted_unique(
            &self.assumptions,
            |item| item.assumption_id.as_str(),
            "assumptions",
        )?;
        for assumption in &self.assumptions {
            require_id(&assumption.assumption_id, "assumption.assumption_id")?;
            require_digest(&assumption.formula_digest, "assumption.formula_digest")?;
            if assumption.formula.trim().is_empty() {
                return err("InvalidModel", "assumption.formula must not be empty");
            }
            match (&assumption.witness_digest, assumption.discharged) {
                (Some(witness), _) => require_digest(witness, "assumption.witness_digest")?,
                (None, true) => {
                    return err(
                        "InvalidModel",
                        "a discharged assumption requires witness_digest",
                    )
                }
                (None, false) => {}
            }
        }
        sorted_unique(
            &self.defeaters,
            |item| item.defeater_id.as_str(),
            "defeaters",
        )?;
        for defeater in &self.defeaters {
            require_id(&defeater.defeater_id, "defeater.defeater_id")?;
            require_id(&defeater.target_id, "defeater.target_id")?;
            require_digest(&defeater.reason_digest, "defeater.reason_digest")?;
            if defeater.status != "open" && defeater.status != "closed" {
                return err(
                    "InvalidModel",
                    "defeater.status must be \"open\" or \"closed\"",
                );
            }
        }
        sorted_unique(
            &self.dependencies,
            |item| item.dependency_id.as_str(),
            "dependencies",
        )?;
        for dependency in &self.dependencies {
            require_id(&dependency.dependency_id, "dependency.dependency_id")?;
            require_digest(&dependency.digest, "dependency.digest")?;
            if dependency.kind != "semantic"
                && dependency.kind != "subject"
                && dependency.kind != "attestation"
            {
                return err(
                    "InvalidModel",
                    "dependency.kind must be semantic, subject or attestation",
                );
            }
        }
        sorted_unique(
            &self.resources,
            |item| item.resource_id.as_str(),
            "resources",
        )?;
        for resource in &self.resources {
            require_id(&resource.resource_id, "resource.resource_id")?;
            require_id(&resource.unit, "resource.unit")?;
        }
        sorted_unique(&self.policies, |item| item.policy_id.as_str(), "policies")?;
        for policy in &self.policies {
            require_id(&policy.policy_id, "policy.policy_id")?;
            require_digest(&policy.policy_digest, "policy.policy_digest")?;
            if policy.status != "compliant" && policy.status != "noncompliant" {
                return err(
                    "InvalidModel",
                    "policy.status must be compliant or noncompliant",
                );
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("schema", Json::Str(CANONICAL_SCHEMA.to_string())),
            ("theorem", self.theorem.to_json()),
            ("proof", self.proof.to_json()),
            ("certificate", self.certificate.to_json()),
            ("checker", self.checker.to_json()),
            (
                "assumptions",
                Json::Arr(
                    self.assumptions
                        .iter()
                        .map(AssumptionFact::to_json)
                        .collect(),
                ),
            ),
            (
                "defeaters",
                Json::Arr(self.defeaters.iter().map(DefeaterFact::to_json).collect()),
            ),
            (
                "dependencies",
                Json::Arr(
                    self.dependencies
                        .iter()
                        .map(DependencyFact::to_json)
                        .collect(),
                ),
            ),
            (
                "resources",
                Json::Arr(self.resources.iter().map(ResourceFact::to_json).collect()),
            ),
            (
                "policies",
                Json::Arr(self.policies.iter().map(PolicyFact::to_json).collect()),
            ),
        ])
    }

    pub fn from_json(value: &Json) -> Result<Self, ProjectionError> {
        let map = exact_keys(
            value,
            &[
                "schema",
                "theorem",
                "proof",
                "certificate",
                "checker",
                "assumptions",
                "defeaters",
                "dependencies",
                "resources",
                "policies",
            ],
            "canonical evidence",
        )?;
        let schema = str_field(map, "schema", "canonical evidence")?;
        if schema != CANONICAL_SCHEMA {
            return err(
                "InvalidModel",
                format!("canonical evidence schema {schema:?} is not {CANONICAL_SCHEMA:?}"),
            );
        }
        let parse_list = |key: &str| -> Result<&[Json], ProjectionError> {
            arr_field(map, key, "canonical evidence")
        };
        let theorem = TheoremFact::from_json(
            map.get("theorem")
                .ok_or_else(|| ProjectionError::new("MissingField", "missing theorem"))?,
        )?;
        let proof = ProofFact::from_json(
            map.get("proof")
                .ok_or_else(|| ProjectionError::new("MissingField", "missing proof"))?,
        )?;
        let certificate = CertificateFact::from_json(
            map.get("certificate")
                .ok_or_else(|| ProjectionError::new("MissingField", "missing certificate"))?,
        )?;
        let checker = CheckerFact::from_json(
            map.get("checker")
                .ok_or_else(|| ProjectionError::new("MissingField", "missing checker"))?,
        )?;
        let mut assumptions = Vec::new();
        for item in parse_list("assumptions")? {
            assumptions.push(AssumptionFact::from_json(item)?);
        }
        let mut defeaters = Vec::new();
        for item in parse_list("defeaters")? {
            defeaters.push(DefeaterFact::from_json(item)?);
        }
        let mut dependencies = Vec::new();
        for item in parse_list("dependencies")? {
            dependencies.push(DependencyFact::from_json(item)?);
        }
        let mut resources = Vec::new();
        for item in parse_list("resources")? {
            resources.push(ResourceFact::from_json(item)?);
        }
        let mut policies = Vec::new();
        for item in parse_list("policies")? {
            policies.push(PolicyFact::from_json(item)?);
        }
        let model = CanonicalEvidence {
            theorem,
            proof,
            certificate,
            checker,
            assumptions,
            defeaters,
            dependencies,
            resources,
            policies,
        };
        model.validate()?;
        Ok(model)
    }

    pub fn canonical_json(&self) -> String {
        json::encode(&self.to_json())
    }

    pub fn canonical_bytes(&self) -> Vec<u8> {
        self.canonical_json().into_bytes()
    }

    pub fn digest(&self) -> String {
        sha256::hex(self.canonical_json().as_bytes())
    }

    // -----------------------------------------------------------------------
    // in-toto v1 statement projection
    // -----------------------------------------------------------------------

    pub fn to_in_toto_statement(&self) -> Json {
        let model = self.to_json();
        let mut predicate = vec![
            ("schema", Json::Str(CANONICAL_SCHEMA.to_string())),
            ("canonical_evidence_digest", Json::Str(self.digest())),
            ("canonical_evidence", model.clone()),
        ];
        for key in [
            "theorem",
            "proof",
            "certificate",
            "checker",
            "assumptions",
            "defeaters",
            "dependencies",
            "resources",
            "policies",
        ] {
            if let Some(value) = model.get(key) {
                predicate.push((key, value.clone()));
            }
        }
        Json::object([
            ("_type", Json::Str(INTOTO_STATEMENT_TYPE.to_string())),
            (
                "subject",
                Json::Arr(vec![Json::object([
                    ("name", Json::Str(self.theorem.theorem_id.clone())),
                    (
                        "digest",
                        Json::object([(
                            "sha256",
                            Json::Str(self.theorem.statement_digest.clone()),
                        )]),
                    ),
                ])]),
            ),
            ("predicateType", Json::Str(PREDICATE_TYPE.to_string())),
            ("predicate", Json::object(predicate)),
        ])
    }

    pub fn from_in_toto_statement(statement: &Json) -> Result<CanonicalEvidence, ProjectionError> {
        let map = exact_keys(
            statement,
            &["_type", "subject", "predicateType", "predicate"],
            "in-toto statement",
        )?;
        let statement_type = str_field(map, "_type", "in-toto statement")?;
        if statement_type != INTOTO_STATEMENT_TYPE {
            return err(
                "InTotoStatementType",
                format!("statement _type {statement_type:?} is not {INTOTO_STATEMENT_TYPE:?}"),
            );
        }
        let predicate_type = str_field(map, "predicateType", "in-toto statement")?;
        if predicate_type != PREDICATE_TYPE {
            return err(
                "InTotoPredicateType",
                format!("predicateType {predicate_type:?} is not {PREDICATE_TYPE:?}"),
            );
        }
        let predicate = map
            .get("predicate")
            .ok_or_else(|| ProjectionError::new("MissingField", "missing predicate"))?;
        let predicate_map = exact_keys(
            predicate,
            &[
                "schema",
                "canonical_evidence_digest",
                "canonical_evidence",
                "theorem",
                "proof",
                "certificate",
                "checker",
                "assumptions",
                "defeaters",
                "dependencies",
                "resources",
                "policies",
            ],
            "statement predicate",
        )?;
        let model_value = predicate_map
            .get("canonical_evidence")
            .ok_or_else(|| ProjectionError::new("MissingField", "missing canonical_evidence"))?;
        let model = CanonicalEvidence::from_json(model_value)?;
        let claimed_digest = str_field(
            predicate_map,
            "canonical_evidence_digest",
            "statement predicate",
        )?;
        if claimed_digest != model.digest() {
            return err(
                "InTotoProjectionMismatch",
                "canonical_evidence_digest does not match canonical_evidence",
            );
        }
        let subjects = map.get("subject").and_then(Json::as_array).ok_or_else(|| {
            ProjectionError::new("InTotoSubjectMismatch", "subject must be an array")
        })?;
        if subjects.len() != 1 {
            return err(
                "InTotoSubjectMismatch",
                "statement must have exactly one subject",
            );
        }
        let subject = exact_keys(&subjects[0], &["name", "digest"], "subject")?;
        let name = str_field(subject, "name", "subject")?;
        if name != model.theorem.theorem_id {
            return err(
                "InTotoSubjectMismatch",
                "subject name does not match theorem_id",
            );
        }
        let digest_map = subject.get("digest").ok_or_else(|| {
            ProjectionError::new("InTotoSubjectMismatch", "missing subject digest")
        })?;
        let digest_map = exact_keys(digest_map, &["sha256"], "subject digest")?;
        let digest = str_field(digest_map, "sha256", "subject digest")?;
        if digest != model.theorem.statement_digest {
            return err(
                "InTotoSubjectMismatch",
                "subject sha256 does not match theorem statement_digest",
            );
        }
        if json::encode(&model.to_in_toto_statement()) != json::encode(statement) {
            return err(
                "InTotoProjectionMismatch",
                "statement does not match the deterministic projection of its canonical evidence",
            );
        }
        Ok(model)
    }

    // -----------------------------------------------------------------------
    // DSSE envelope projection
    // -----------------------------------------------------------------------

    pub fn sign_dsse(&self, key_id: &str, key: &[u8]) -> Result<Json, ProjectionError> {
        if key_id.trim().is_empty() {
            return err("DsseMalformed", "signing key_id must not be empty");
        }
        let statement = self.to_in_toto_statement();
        let payload_bytes = json::encode(&statement).into_bytes();
        let payload = base64url_encode(&payload_bytes);
        let pae = dsse_pae(DSSE_PAYLOAD_TYPE, &payload_bytes);
        let signature = hmac_sha256(key, &pae);
        Ok(Json::object([
            ("payloadType", Json::Str(DSSE_PAYLOAD_TYPE.to_string())),
            ("payload", Json::Str(payload)),
            (
                "signatures",
                Json::Arr(vec![Json::object([
                    ("keyid", Json::Str(key_id.to_string())),
                    ("sig", Json::Str(base64url_encode(&signature))),
                ])]),
            ),
        ]))
    }

    pub fn from_dsse(
        envelope: &Json,
        keys: &[DeclaredKey],
    ) -> Result<CanonicalEvidence, ProjectionError> {
        let payload = verify_dsse_payload(envelope, keys)?;
        let payload_text = std::str::from_utf8(&payload).map_err(|_| {
            ProjectionError::new("DsseMalformed", "DSSE payload is not valid UTF-8 JSON")
        })?;
        let statement = json::parse_exact(payload_text.as_bytes()).map_err(|error| {
            ProjectionError::new("DsseMalformed", format!("bad DSSE payload JSON: {error}"))
        })?;
        if json::encode(&statement) != payload_text {
            return err(
                "DsseNonCanonicalPayload",
                "DSSE payload is not the canonical JSON encoding of its statement",
            );
        }
        let model = CanonicalEvidence::from_in_toto_statement(&statement)?;
        if json::encode(&model.to_in_toto_statement()) != payload_text {
            return err(
                "DsseNonCanonicalPayload",
                "DSSE payload does not round-trip through the canonical projection",
            );
        }
        Ok(model)
    }

    // -----------------------------------------------------------------------
    // SARIF 2.1.0 projection
    // -----------------------------------------------------------------------

    pub fn to_sarif(&self) -> Json {
        let model_digest = self.digest();
        let mut results = Vec::new();
        for assumption in &self.assumptions {
            let rule_id = if assumption.discharged {
                "tekmerion.assumption.discharged"
            } else {
                "tekmerion.assumption.undischarged"
            };
            let level = if assumption.discharged {
                "note"
            } else {
                "error"
            };
            results.push(sarif_result(
                rule_id,
                level,
                &format!(
                    "assumption {} ({}): {}",
                    assumption.assumption_id, assumption.formula_digest, assumption.formula
                ),
                "assumption",
                &assumption.assumption_id,
                if assumption.discharged {
                    "discharged"
                } else {
                    "undischarged"
                },
                &model_digest,
            ));
        }
        for defeater in &self.defeaters {
            let rule_id = if defeater.status == "closed" {
                "tekmerion.defeater.closed"
            } else {
                "tekmerion.defeater.open"
            };
            let level = if defeater.status == "closed" {
                "note"
            } else {
                "error"
            };
            results.push(sarif_result(
                rule_id,
                level,
                &format!(
                    "defeater {} on target {} ({})",
                    defeater.defeater_id, defeater.target_id, defeater.status
                ),
                "defeater",
                &defeater.defeater_id,
                &defeater.status,
                &model_digest,
            ));
        }
        for dependency in &self.dependencies {
            results.push(sarif_result(
                "tekmerion.dependency.bound",
                "note",
                &format!(
                    "dependency {} ({}) digest {}",
                    dependency.dependency_id, dependency.kind, dependency.digest
                ),
                "dependency",
                &dependency.dependency_id,
                "bound",
                &model_digest,
            ));
        }
        for resource in &self.resources {
            let exhausted = resource.spent > resource.limit;
            let rule_id = if exhausted {
                "tekmerion.resource.exhausted"
            } else {
                "tekmerion.resource.bound"
            };
            let level = if exhausted { "error" } else { "note" };
            results.push(sarif_result(
                rule_id,
                level,
                &format!(
                    "resource {}: spent {} of limit {} {}",
                    resource.resource_id, resource.spent, resource.limit, resource.unit
                ),
                "resource",
                &resource.resource_id,
                if exhausted { "exhausted" } else { "bound" },
                &model_digest,
            ));
        }
        for policy in &self.policies {
            let compliant = policy.status == "compliant";
            let rule_id = if compliant {
                "tekmerion.policy.compliant"
            } else {
                "tekmerion.policy.noncompliant"
            };
            let level = if compliant { "note" } else { "error" };
            results.push(sarif_result(
                rule_id,
                level,
                &format!(
                    "policy {} v{} ({})",
                    policy.policy_id, policy.policy_version, policy.status
                ),
                "policy",
                &policy.policy_id,
                &policy.status,
                &model_digest,
            ));
        }
        let rules: Vec<Json> = SARIF_RULES
            .iter()
            .map(|(id, level, description)| {
                Json::object([
                    ("id", Json::Str((*id).to_string())),
                    (
                        "shortDescription",
                        Json::object([("text", Json::Str((*description).to_string()))]),
                    ),
                    (
                        "defaultConfiguration",
                        Json::object([("level", Json::Str((*level).to_string()))]),
                    ),
                ])
            })
            .collect();
        Json::object([
            ("$schema", Json::Str(SARIF_SCHEMA_URI.to_string())),
            ("version", Json::Str(SARIF_VERSION.to_string())),
            (
                "runs",
                Json::Arr(vec![Json::object([
                    (
                        "tool",
                        Json::object([(
                            "driver",
                            Json::object([
                                ("name", Json::Str(TOOL_NAME.to_string())),
                                (
                                    "informationUri",
                                    Json::Str(TOOL_INFORMATION_URI.to_string()),
                                ),
                                ("version", Json::Str(TOOL_VERSION.to_string())),
                                ("rules", Json::Arr(rules)),
                            ]),
                        )]),
                    ),
                    ("results", Json::Arr(results)),
                    (
                        "properties",
                        Json::object([
                            ("tekmerionCanonicalEvidenceDigest", Json::Str(model_digest)),
                            ("tekmerionCanonicalEvidence", self.to_json()),
                        ]),
                    ),
                ])]),
            ),
        ])
    }

    pub fn from_sarif(log: &Json) -> Result<CanonicalEvidence, ProjectionError> {
        let map = exact_keys(log, &["$schema", "version", "runs"], "SARIF log")?;
        let schema = str_field(map, "$schema", "SARIF log")?;
        if schema != SARIF_SCHEMA_URI {
            return err(
                "SarifMalformed",
                format!("SARIF $schema {schema:?} is not {SARIF_SCHEMA_URI:?}"),
            );
        }
        let version = str_field(map, "version", "SARIF log")?;
        if version != SARIF_VERSION {
            return err(
                "SarifVersion",
                format!("SARIF version {version:?} is not {SARIF_VERSION:?}"),
            );
        }
        let runs = map
            .get("runs")
            .and_then(Json::as_array)
            .ok_or_else(|| ProjectionError::new("SarifMalformed", "runs must be an array"))?;
        if runs.len() != 1 {
            return err("SarifMalformed", "SARIF log must have exactly one run");
        }
        let run = exact_keys(&runs[0], &["tool", "results", "properties"], "SARIF run")?;
        let properties = exact_keys(
            run.get("properties")
                .ok_or_else(|| ProjectionError::new("MissingField", "missing run properties"))?,
            &[
                "tekmerionCanonicalEvidenceDigest",
                "tekmerionCanonicalEvidence",
            ],
            "SARIF run properties",
        )?;
        let model_value = properties
            .get("tekmerionCanonicalEvidence")
            .ok_or_else(|| ProjectionError::new("MissingField", "missing canonical evidence"))?;
        let model = CanonicalEvidence::from_json(model_value)?;
        let claimed_digest = str_field(
            properties,
            "tekmerionCanonicalEvidenceDigest",
            "SARIF run properties",
        )?;
        if claimed_digest != model.digest() {
            return err(
                "SarifProjectionMismatch",
                "tekmerionCanonicalEvidenceDigest does not match embedded evidence",
            );
        }
        if json::encode(&model.to_sarif()) != json::encode(log) {
            return err(
                "SarifProjectionMismatch",
                "SARIF log does not match the deterministic projection of its canonical evidence",
            );
        }
        Ok(model)
    }
}

const SARIF_RULES: &[(&str, &str, &str)] = &[
    (
        "tekmerion.assumption.discharged",
        "note",
        "Assumption is discharged with a witness digest",
    ),
    (
        "tekmerion.assumption.undischarged",
        "error",
        "Assumption is not discharged",
    ),
    ("tekmerion.defeater.closed", "note", "Defeater is closed"),
    ("tekmerion.defeater.open", "error", "Defeater is open"),
    (
        "tekmerion.dependency.bound",
        "note",
        "Dependency is bound by digest and edge kind",
    ),
    (
        "tekmerion.policy.compliant",
        "note",
        "Policy fact is compliant",
    ),
    (
        "tekmerion.policy.noncompliant",
        "error",
        "Policy fact is noncompliant",
    ),
    (
        "tekmerion.resource.bound",
        "note",
        "Resource envelope is within bound",
    ),
    (
        "tekmerion.resource.exhausted",
        "error",
        "Resource envelope is exhausted",
    ),
];

fn sarif_result(
    rule_id: &str,
    level: &str,
    message: &str,
    fact_kind: &str,
    fact_id: &str,
    status: &str,
    model_digest: &str,
) -> Json {
    let uri = format!("tekmerion://{fact_kind}/{fact_id}");
    Json::object([
        ("ruleId", Json::Str(rule_id.to_string())),
        ("level", Json::Str(level.to_string())),
        (
            "message",
            Json::object([("text", Json::Str(message.to_string()))]),
        ),
        (
            "locations",
            Json::Arr(vec![Json::object([(
                "physicalLocation",
                Json::object([("artifactLocation", Json::object([("uri", Json::Str(uri))]))]),
            )])]),
        ),
        (
            "properties",
            Json::object([
                ("fact_kind", Json::Str(fact_kind.to_string())),
                ("fact_id", Json::Str(fact_id.to_string())),
                ("status", Json::Str(status.to_string())),
                (
                    "canonical_evidence_digest",
                    Json::Str(model_digest.to_string()),
                ),
            ]),
        ),
    ])
}

// ---------------------------------------------------------------------------
// DSSE pre-authentication encoding and base64url
// ---------------------------------------------------------------------------

pub const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn base64url_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 4 + 2) / 3);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64URL_ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(BASE64URL_ALPHABET[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64URL_ALPHABET[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(BASE64URL_ALPHABET[(n & 63) as usize] as char);
        }
    }
    out
}

fn base64url_value(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'a'..=b'z' => Some((byte - b'a' + 26) as u32),
        b'0'..=b'9' => Some((byte - b'0' + 52) as u32),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

pub fn base64url_decode(text: &str) -> Result<Vec<u8>, ProjectionError> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    if text.len() % 4 == 1 || text.contains('=') {
        return err("Malformed", "invalid base64url length or padding");
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
    let mut index = 0usize;
    while index < bytes.len() {
        let take = (bytes.len() - index).min(4);
        let mut vals = [0u32; 4];
        for j in 0..take {
            vals[j] = base64url_value(bytes[index + j])
                .ok_or_else(|| ProjectionError::new("Malformed", "invalid base64url character"))?;
        }
        if take == 2 && (vals[1] & 0x0f) != 0 {
            return err("Malformed", "non-canonical base64url trailing bits");
        }
        if take == 3 && (vals[2] & 0x03) != 0 {
            return err("Malformed", "non-canonical base64url trailing bits");
        }
        let n = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push(((n >> 16) & 0xff) as u8);
        if take >= 3 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if take == 4 {
            out.push((n & 0xff) as u8);
        }
        index += take;
    }
    if base64url_encode(&out) != text {
        return err("Malformed", "non-canonical base64url encoding");
    }
    Ok(out)
}

pub fn dsse_pae(payload_type: &str, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"DSSEv1 ");
    out.extend_from_slice(payload_type.len().to_string().as_bytes());
    out.push(b' ');
    out.extend_from_slice(payload_type.as_bytes());
    out.push(b' ');
    out.extend_from_slice(payload.len().to_string().as_bytes());
    out.push(b' ');
    out.extend_from_slice(payload);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredKey {
    pub key_id: String,
    pub key_bytes: Vec<u8>,
}

impl DeclaredKey {
    pub fn new(key_id: impl Into<String>, key_bytes: impl Into<Vec<u8>>) -> DeclaredKey {
        DeclaredKey {
            key_id: key_id.into(),
            key_bytes: key_bytes.into(),
        }
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for index in 0..left.len() {
        diff |= left[index] ^ right[index];
    }
    diff == 0
}

/// Verify every signature in a DSSE envelope and return the decoded payload.
///
/// An envelope with no signatures, an unknown key id, a malformed base64url
/// payload or any invalid signature is refused. Unsigned or invalid signatures
/// are never accepted.
pub fn verify_dsse_payload(
    envelope: &Json,
    keys: &[DeclaredKey],
) -> Result<Vec<u8>, ProjectionError> {
    let map = is_obj(envelope, "DSSE envelope")?;
    for key in map.keys() {
        if !matches!(key.as_str(), "payloadType" | "payload" | "signatures") {
            return err(
                "UnknownField",
                format!("DSSE envelope has unknown field {key:?}"),
            );
        }
    }
    let payload_type = map
        .get("payloadType")
        .and_then(Json::as_str)
        .ok_or_else(|| ProjectionError::new("MissingField", "DSSE envelope missing payloadType"))?;
    if payload_type != DSSE_PAYLOAD_TYPE {
        return err(
            "DssePayloadType",
            format!("DSSE payloadType {payload_type:?} is not {DSSE_PAYLOAD_TYPE:?}"),
        );
    }
    let payload_text = map
        .get("payload")
        .and_then(Json::as_str)
        .ok_or_else(|| ProjectionError::new("MissingField", "DSSE envelope missing payload"))?;
    let payload_bytes = base64url_decode(payload_text).map_err(|_| {
        ProjectionError::new("DsseMalformed", "DSSE payload is not canonical base64url")
    })?;
    let signatures_value = map
        .get("signatures")
        .ok_or_else(|| ProjectionError::new("DsseUnsigned", "DSSE envelope has no signatures"))?;
    let signatures = signatures_value
        .as_array()
        .ok_or_else(|| ProjectionError::new("DsseMalformed", "DSSE signatures must be an array"))?;
    if signatures.is_empty() {
        return err("DsseUnsigned", "DSSE signatures list is empty");
    }
    let pae = dsse_pae(payload_type, &payload_bytes);
    for signature in signatures {
        let sig_map = exact_keys(signature, &["keyid", "sig"], "DSSE signature")?;
        let key_id = str_field(sig_map, "keyid", "DSSE signature")?;
        let sig_text = str_field(sig_map, "sig", "DSSE signature")?;
        let sig_bytes = base64url_decode(sig_text).map_err(|_| {
            ProjectionError::new("DsseMalformed", "DSSE signature is not canonical base64url")
        })?;
        let key = keys
            .iter()
            .find(|key| key.key_id == key_id)
            .ok_or_else(|| {
                ProjectionError::new(
                    "DsseUnknownKey",
                    format!("unknown DSSE signing key {key_id:?}"),
                )
            })?;
        let expected = hmac_sha256(&key.key_bytes, &pae);
        if sig_bytes.len() != expected.len() || !constant_time_eq(&sig_bytes, &expected) {
            return err(
                "DsseInvalidSignature",
                format!("DSSE signature for key {key_id:?} is invalid"),
            );
        }
    }
    Ok(payload_bytes)
}

// ---------------------------------------------------------------------------
// Fixture model and report
// ---------------------------------------------------------------------------

fn fixture_digest(label: &str) -> String {
    sha256::hex(format!("tekmerion.fixture/evidence-projections/{label}").as_bytes())
}

pub fn fixture_model() -> CanonicalEvidence {
    let theorem_id = "fixture.add_comm_8".to_string();
    let statement_digest = fixture_digest("statement");
    let conclusion =
        "(eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))".to_string();
    let checker_id = "tekmerion.native.check".to_string();
    let checker_digest = fixture_digest("checker");
    CanonicalEvidence {
        theorem: TheoremFact {
            theorem_id: theorem_id.clone(),
            statement_digest,
            conclusion,
        },
        proof: ProofFact {
            proof_id: "fixture.proof".to_string(),
            foundation: "native_certificate".to_string(),
            proof_digest: fixture_digest("proof"),
        },
        certificate: CertificateFact {
            certificate_id: "fixture.certificate".to_string(),
            certificate_digest: fixture_digest("certificate"),
            checker_id: checker_id.clone(),
            checker_digest: checker_digest.clone(),
        },
        checker: CheckerFact {
            checker_id,
            checker_digest,
            authority: "authoritative_native_checker".to_string(),
        },
        assumptions: vec![
            AssumptionFact {
                assumption_id: "a1".to_string(),
                formula: "p".to_string(),
                formula_digest: fixture_digest("assumption.a1"),
                discharged: true,
                witness_digest: Some(fixture_digest("assumption.a1.witness")),
            },
            AssumptionFact {
                assumption_id: "a2".to_string(),
                formula: "q".to_string(),
                formula_digest: fixture_digest("assumption.a2"),
                discharged: false,
                witness_digest: None,
            },
        ],
        defeaters: vec![
            DefeaterFact {
                defeater_id: "d1".to_string(),
                target_id: "a1".to_string(),
                status: "closed".to_string(),
                reason_digest: fixture_digest("defeater.d1"),
            },
            DefeaterFact {
                defeater_id: "d2".to_string(),
                target_id: "a2".to_string(),
                status: "open".to_string(),
                reason_digest: fixture_digest("defeater.d2"),
            },
        ],
        dependencies: vec![
            DependencyFact {
                dependency_id: "dep1".to_string(),
                kind: "semantic".to_string(),
                digest: fixture_digest("dependency.dep1"),
            },
            DependencyFact {
                dependency_id: "dep2".to_string(),
                kind: "subject".to_string(),
                digest: fixture_digest("dependency.dep2"),
            },
        ],
        resources: vec![
            ResourceFact {
                resource_id: "r1".to_string(),
                unit: "steps".to_string(),
                limit: 1000,
                spent: 128,
            },
            ResourceFact {
                resource_id: "r2".to_string(),
                unit: "bytes".to_string(),
                limit: 10,
                spent: 12,
            },
        ],
        policies: vec![
            PolicyFact {
                policy_id: "p1".to_string(),
                policy_version: 1,
                policy_digest: fixture_digest("policy.p1"),
                status: "compliant".to_string(),
            },
            PolicyFact {
                policy_id: "p2".to_string(),
                policy_version: 2,
                policy_digest: fixture_digest("policy.p2"),
                status: "noncompliant".to_string(),
            },
        ],
    }
}

pub fn fixture_key() -> DeclaredKey {
    DeclaredKey::new(
        "fixture-dsse-key-1",
        b"tekmerion-dsse-fixture-key/v1".to_vec(),
    )
}

fn mutate_string_path(value: &mut Json, path: &[&str], new_value: Json) -> bool {
    let Some((first, rest)) = path.split_first() else {
        *value = new_value;
        return true;
    };
    let Some(map) = value.as_obj_mut() else {
        return false;
    };
    if rest.is_empty() {
        map.insert((*first).to_string(), new_value);
        return true;
    }
    map.get_mut(*first)
        .map(|child| mutate_string_path(child, rest, new_value))
        .unwrap_or(false)
}

fn swap_array_items(value: &mut Json, path: &[&str]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    let Some(map) = value.as_obj_mut() else {
        return false;
    };
    let Some(child) = map.get_mut(*first) else {
        return false;
    };
    if rest.is_empty() {
        if let Some(items) = child.as_array_mut() {
            items.reverse();
            return true;
        }
        return false;
    }
    swap_array_items(child, rest)
}

fn tamper_base64_first(text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    if let Some(first) = chars.first_mut() {
        *first = if *first == 'A' { 'B' } else { 'A' };
    }
    chars.into_iter().collect()
}

fn expected_refusal(name: &str, operation: impl FnOnce() -> Result<(), ProjectionError>) -> Json {
    let actual = match operation() {
        Ok(()) => "accepted".to_string(),
        Err(error) => error.code.to_string(),
    };
    let refused = actual != "accepted";
    Json::object([
        ("case", Json::Str(name.to_string())),
        ("actual_code", Json::Str(actual)),
        ("refused", Json::Bool(refused)),
    ])
}

pub fn build_report() -> Result<Json, ProjectionError> {
    let model = fixture_model();
    model.validate()?;
    let model_json = model.to_json();
    let canonical_json = model.canonical_json();
    let canonical_digest = model.digest();

    // Canonical model round-trip.
    let model_roundtrip = CanonicalEvidence::from_json(&model_json)? == model;
    let model_reencoded = CanonicalEvidence::from_json(&model_json)?.canonical_json();

    // in-toto statement projection.
    let statement = model.to_in_toto_statement();
    let statement_model = CanonicalEvidence::from_in_toto_statement(&statement)?;
    let statement_roundtrip = statement_model == model;
    let statement_deterministic =
        json::encode(&statement_model.to_in_toto_statement()) == json::encode(&statement);

    // DSSE envelope projection.
    let key = fixture_key();
    let keys = vec![key.clone()];
    let envelope = model.sign_dsse(&key.key_id, &key.key_bytes)?;
    let envelope_again = model.sign_dsse(&key.key_id, &key.key_bytes)?;
    let dsse_deterministic = json::encode(&envelope) == json::encode(&envelope_again);
    let dsse_model = CanonicalEvidence::from_dsse(&envelope, &keys)?;
    let dsse_roundtrip = dsse_model == model;
    let payload_bytes = verify_dsse_payload(&envelope, &keys)?;
    let pae = dsse_pae(DSSE_PAYLOAD_TYPE, &payload_bytes);
    let signature_entry = envelope
        .get("signatures")
        .and_then(Json::as_array)
        .and_then(|items| items.first())
        .cloned()
        .unwrap_or(Json::Null);

    // SARIF projection.
    let sarif = model.to_sarif();
    let sarif_again = model.to_sarif();
    let sarif_deterministic = json::encode(&sarif) == json::encode(&sarif_again);
    let sarif_model = CanonicalEvidence::from_sarif(&sarif)?;
    let sarif_roundtrip = sarif_model == model;
    let sarif_result_count = sarif
        .get("runs")
        .and_then(Json::as_array)
        .and_then(|runs| runs.first())
        .and_then(|run| run.get("results"))
        .and_then(Json::as_array)
        .map(|results| results.len())
        .unwrap_or(0);

    // Refusal cases.
    let mut refusals = Vec::new();
    refusals.push(expected_refusal("canonical_unknown_field", || {
        let mut value = model_json.clone();
        if let Some(map) = value.as_obj_mut() {
            map.insert("extra".to_string(), Json::Bool(true));
        }
        CanonicalEvidence::from_json(&value).map(|_| ())
    }));
    refusals.push(expected_refusal("canonical_bad_digest", || {
        let mut value = model_json.clone();
        mutate_string_path(
            &mut value,
            &["theorem", "statement_digest"],
            Json::Str("zz".to_string()),
        );
        CanonicalEvidence::from_json(&value).map(|_| ())
    }));
    refusals.push(expected_refusal("canonical_unsorted_assumptions", || {
        let mut value = model_json.clone();
        swap_array_items(&mut value, &["assumptions"]);
        CanonicalEvidence::from_json(&value).map(|_| ())
    }));
    refusals.push(expected_refusal("canonical_duplicate_id", || {
        let mut value = model_json.clone();
        let mut duplicate = None;
        if let Some(items) = value.get_mut("assumptions").and_then(Json::as_array_mut) {
            if let Some(second) = items.get(1).cloned() {
                let mut second = second;
                if let Some(map) = second.as_obj_mut() {
                    map.insert("assumption_id".to_string(), Json::Str("a1".to_string()));
                    duplicate = Some(second);
                }
            }
            if let Some(second) = duplicate.take() {
                if items.len() > 1 {
                    items[1] = second;
                }
            }
        }
        CanonicalEvidence::from_json(&value).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_tampered_payload", || {
        let mut env = envelope.clone();
        let payload = env.get_str("payload").unwrap_or_default().to_string();
        mutate_string_path(
            &mut env,
            &["payload"],
            Json::Str(tamper_base64_first(&payload)),
        );
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_tampered_signature", || {
        let mut env = envelope.clone();
        let zero_sig = base64url_encode(&[0u8; 32]);
        if let Some(sig) = env
            .get_mut("signatures")
            .and_then(Json::as_array_mut)
            .and_then(|items| items.first_mut())
        {
            if let Some(map) = sig.as_obj_mut() {
                map.insert("sig".to_string(), Json::Str(zero_sig));
            }
        }
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_unsigned_missing_signatures", || {
        let mut env = envelope.clone();
        if let Some(map) = env.as_obj_mut() {
            map.remove("signatures");
        }
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_unsigned_empty_signatures", || {
        let mut env = envelope.clone();
        mutate_string_path(&mut env, &["signatures"], Json::Arr(Vec::new()));
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_unknown_key", || {
        let mut env = envelope.clone();
        if let Some(sig) = env
            .get_mut("signatures")
            .and_then(Json::as_array_mut)
            .and_then(|items| items.first_mut())
        {
            if let Some(map) = sig.as_obj_mut() {
                map.insert("keyid".to_string(), Json::Str("unknown".to_string()));
            }
        }
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_wrong_payload_type", || {
        let mut env = envelope.clone();
        mutate_string_path(
            &mut env,
            &["payloadType"],
            Json::Str("application/json".to_string()),
        );
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_malformed_base64", || {
        let mut env = envelope.clone();
        mutate_string_path(&mut env, &["payload"], Json::Str("!!!".to_string()));
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("dsse_unknown_field", || {
        let mut env = envelope.clone();
        if let Some(map) = env.as_obj_mut() {
            map.insert("extra".to_string(), Json::Bool(true));
        }
        CanonicalEvidence::from_dsse(&env, &keys).map(|_| ())
    }));
    refusals.push(expected_refusal("statement_wrong_type", || {
        let mut stmt = statement.clone();
        mutate_string_path(
            &mut stmt,
            &["_type"],
            Json::Str("https://in-toto.io/Statement/v0.1".to_string()),
        );
        CanonicalEvidence::from_in_toto_statement(&stmt).map(|_| ())
    }));
    refusals.push(expected_refusal("statement_wrong_predicate_type", || {
        let mut stmt = statement.clone();
        mutate_string_path(
            &mut stmt,
            &["predicateType"],
            Json::Str("https://tekmerion.dev/predicates/formal-proof/v1".to_string()),
        );
        CanonicalEvidence::from_in_toto_statement(&stmt).map(|_| ())
    }));
    refusals.push(expected_refusal("statement_subject_mismatch", || {
        let mut stmt = statement.clone();
        mutate_string_path(
            &mut stmt,
            &["subject"],
            Json::Arr(vec![Json::object([
                ("name", Json::Str("other.theorem".to_string())),
                (
                    "digest",
                    Json::object([("sha256", Json::Str("a".repeat(64)))]),
                ),
            ])]),
        );
        CanonicalEvidence::from_in_toto_statement(&stmt).map(|_| ())
    }));
    refusals.push(expected_refusal(
        "statement_predicate_projection_tamper",
        || {
            let mut stmt = statement.clone();
            mutate_string_path(
                &mut stmt,
                &["predicate", "theorem", "conclusion"],
                Json::Str("(eq bv8 (var bv8 x) (var bv8 x))".to_string()),
            );
            CanonicalEvidence::from_in_toto_statement(&stmt).map(|_| ())
        },
    ));
    refusals.push(expected_refusal("statement_unknown_field", || {
        let mut stmt = statement.clone();
        if let Some(map) = stmt.as_obj_mut() {
            map.insert("extra".to_string(), Json::Bool(true));
        }
        CanonicalEvidence::from_in_toto_statement(&stmt).map(|_| ())
    }));
    refusals.push(expected_refusal("sarif_wrong_version", || {
        let mut log = sarif.clone();
        mutate_string_path(&mut log, &["version"], Json::Str("2.0.0".to_string()));
        CanonicalEvidence::from_sarif(&log).map(|_| ())
    }));
    refusals.push(expected_refusal("sarif_unknown_field", || {
        let mut log = sarif.clone();
        if let Some(map) = log.as_obj_mut() {
            map.insert("extra".to_string(), Json::Bool(true));
        }
        CanonicalEvidence::from_sarif(&log).map(|_| ())
    }));
    refusals.push(expected_refusal("sarif_result_projection_tamper", || {
        let mut log = sarif.clone();
        let mut tampered = false;
        if let Some(results) = log
            .get_mut("runs")
            .and_then(Json::as_array_mut)
            .and_then(|runs| runs.first_mut())
            .and_then(|run| run.get_mut("results"))
            .and_then(Json::as_array_mut)
        {
            if let Some(first) = results.first_mut() {
                if let Some(message) = first.get_mut("message").and_then(Json::as_obj_mut) {
                    message.insert(
                        "text".to_string(),
                        Json::Str("tampered message".to_string()),
                    );
                    tampered = true;
                }
            }
        }
        if !tampered {
            return Err(ProjectionError::new(
                "SarifProjectionMismatch",
                "fixture had no SARIF result to tamper",
            ));
        }
        CanonicalEvidence::from_sarif(&log).map(|_| ())
    }));
    refusals.push(expected_refusal("sarif_malformed_runs", || {
        let mut log = sarif.clone();
        mutate_string_path(&mut log, &["runs"], Json::Str("not-an-array".to_string()));
        CanonicalEvidence::from_sarif(&log).map(|_| ())
    }));

    let refused_count = refusals
        .iter()
        .filter(|entry| entry.get_bool("refused") == Some(true))
        .count() as u64;
    let refusal_count = refusals.len() as u64;

    let projection_checks = Json::object([
        ("canonical_model_roundtrip", Json::Bool(model_roundtrip)),
        (
            "canonical_model_reencoded_identical",
            Json::Bool(model_reencoded == canonical_json),
        ),
        ("in_toto_roundtrip", Json::Bool(statement_roundtrip)),
        ("in_toto_deterministic", Json::Bool(statement_deterministic)),
        ("dsse_roundtrip", Json::Bool(dsse_roundtrip)),
        ("dsse_deterministic", Json::Bool(dsse_deterministic)),
        ("sarif_roundtrip", Json::Bool(sarif_roundtrip)),
        ("sarif_deterministic", Json::Bool(sarif_deterministic)),
    ]);
    let all_roundtrips = model_roundtrip
        && statement_roundtrip
        && statement_deterministic
        && dsse_roundtrip
        && dsse_deterministic
        && sarif_roundtrip
        && sarif_deterministic;

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "Canonical evidence model and deterministic typed DSSE/in-toto/SARIF projections; not on the verdict path. Signatures use declared HMAC-SHA-256 fixture keys; external PKI is absent."
                    .to_string(),
            ),
        ),
        (
            "canonical_model",
            Json::object([
                ("schema", Json::Str(CANONICAL_SCHEMA.to_string())),
                ("canonical_digest", Json::Str(canonical_digest)),
                (
                    "canonical_json_bytes",
                    Json::UInt(canonical_json.len() as u64),
                ),
                (
                    "fact_counts",
                    Json::object([
                        (
                            "assumptions",
                            Json::UInt(model.assumptions.len() as u64),
                        ),
                        ("defeaters", Json::UInt(model.defeaters.len() as u64)),
                        (
                            "dependencies",
                            Json::UInt(model.dependencies.len() as u64),
                        ),
                        ("resources", Json::UInt(model.resources.len() as u64)),
                        ("policies", Json::UInt(model.policies.len() as u64)),
                        ("total", Json::UInt((5 + model.assumptions.len() + model.defeaters.len() + model.dependencies.len() + model.resources.len() + model.policies.len()) as u64)),
                    ]),
                ),
                ("theorem_id", Json::Str(model.theorem.theorem_id.clone())),
            ]),
        ),
        (
            "projections",
            Json::object([
                (
                    "dsse",
                    Json::object([
                        ("payload_type", Json::Str(DSSE_PAYLOAD_TYPE.to_string())),
                        (
                            "pae_bytes",
                            Json::UInt(pae.len() as u64),
                        ),
                        (
                            "pae_sha256",
                            Json::Str(sha256::hex(&pae)),
                        ),
                        (
                            "payload_bytes",
                            Json::UInt(payload_bytes.len() as u64),
                        ),
                        ("signature_entry", signature_entry),
                    ]),
                ),
                (
                    "in_toto",
                    Json::object([
                        ("statement_type", Json::Str(INTOTO_STATEMENT_TYPE.to_string())),
                        ("predicate_type", Json::Str(PREDICATE_TYPE.to_string())),
                        (
                            "predicate_namespace_base",
                            Json::Str(PREDICATE_NAMESPACE_BASE.to_string()),
                        ),
                        (
                            "statement_bytes",
                            Json::UInt(json::encode(&statement).len() as u64),
                        ),
                    ]),
                ),
                (
                    "sarif",
                    Json::object([
                        ("version", Json::Str(SARIF_VERSION.to_string())),
                        ("schema_uri", Json::Str(SARIF_SCHEMA_URI.to_string())),
                        ("rule_count", Json::UInt(SARIF_RULES.len() as u64)),
                        ("result_count", Json::UInt(sarif_result_count as u64)),
                        (
                            "log_bytes",
                            Json::UInt(json::encode(&sarif).len() as u64),
                        ),
                    ]),
                ),
            ]),
        ),
        ("roundtrip_checks", projection_checks),
        (
            "roundtrip_summary",
            Json::object([
                ("all_lossless_deterministic", Json::Bool(all_roundtrips)),
                ("projection_count", Json::UInt(3)),
            ]),
        ),
        (
            "signing",
            Json::object([
                ("algorithm", Json::Str("HMAC-SHA-256".to_string())),
                ("fixture_key_id", Json::Str(key.key_id.clone())),
                ("declared_fixture_only", Json::Bool(true)),
                ("external_pki", Json::Bool(false)),
                (
                    "unsigned_envelope_refused",
                    Json::Bool(refusals.iter().any(|entry| {
                        entry.get_str("case") == Some("dsse_unsigned_missing_signatures")
                            && entry.get_bool("refused") == Some(true)
                    })),
                ),
            ]),
        ),
        ("refusal_cases", Json::Arr(refusals)),
        ("refusal_case_count", Json::UInt(refusal_count)),
        (
            "refusal_summary",
            Json::object([
                ("all_refused", Json::Bool(refused_count == refusal_count)),
                ("cases", Json::UInt(refusal_count)),
                ("refused", Json::UInt(refused_count)),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Signatures are real HMAC-SHA-256 over the DSSE PAE with explicitly declared test-fixture keys; no public-key identity, Sigstore or external PKI is claimed."
                        .to_string(),
                ),
                Json::Str(
                    "The SARIF log is a deterministic Tekmerion projection (rules/results plus embedded canonical evidence); it is not a producer for arbitrary third-party SARIF rule sets."
                        .to_string(),
                ),
                Json::Str(
                    "Canonical model facts are identities and declared statuses; theorem validity remains the native checker's authority."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
