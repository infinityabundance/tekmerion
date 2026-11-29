//! Chronology: pre-registration records and the outcomes that reference them.
//!
//! A prediction only constrains a result if it was written down **before** the
//! run. Conflating the two would let a post-hoc threshold masquerade as a
//! pre-registered one. This module keeps them separate:
//!
//! * a [`PreRegistration`] is committed to the store before the outcome exists;
//! * an outcome's [`Chronology`] either names an existing pre-registration, or
//!   says plainly that it is [`Chronology::Retrospective`].
//!
//! A retrospective outcome is representable and useful — the residue +12 margin
//! is exactly that case — but it is never silently treated as pre-registered.
//! Referential integrity (a named pre-registration must exist, and must have been
//! appended earlier) is enforced by
//! [`EvidenceStore::append`](crate::episteme::provenance::EvidenceStore::append).

use crate::episteme::evidence::{
    field, json_object, optional_field, optional_string_field, string_field, ArtifactDigest,
    HypothesisId, PreRegistrationId, Quantity, SchemaError,
};
use crate::tools::json::Json;

/// A prediction committed before the outcome it constrains.
#[derive(Clone, Debug, PartialEq)]
pub struct PreRegistration {
    /// This pre-registration's identity.
    pub id: PreRegistrationId,
    /// The hypothesis whose outcome this prediction constrains.
    pub hypothesis: HypothesisId,
    /// The falsifiable statement committed before the run.
    pub statement: String,
    /// The numeric threshold committed before the run, when one is meaningful.
    pub threshold: Option<Quantity>,
    /// The committed artifact that carries the pre-registration, when one exists.
    pub artifact: Option<ArtifactDigest>,
}

impl PreRegistration {
    /// Build a pre-registration, refusing an empty statement.
    pub fn new(
        id: PreRegistrationId,
        hypothesis: HypothesisId,
        statement: impl Into<String>,
        threshold: Option<Quantity>,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        let pre_registration = Self {
            id,
            hypothesis,
            statement: statement.into(),
            threshold,
            artifact,
        };
        pre_registration.validate()?;
        Ok(pre_registration)
    }

    /// Re-check every invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.statement.trim().is_empty() {
            return Err(SchemaError::EmptyField("pre-registration statement"));
        }
        if let Some(threshold) = &self.threshold {
            threshold.validate()?;
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("id", self.id.to_json()),
            ("hypothesis", self.hypothesis.to_json()),
            ("statement", Json::Str(self.statement.clone())),
            (
                "threshold",
                match &self.threshold {
                    Some(threshold) => threshold.to_json(),
                    None => Json::Null,
                },
            ),
            (
                "artifact",
                match &self.artifact {
                    Some(artifact) => artifact.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }

    /// Decode from a JSON object, re-checking the invariant.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let id = PreRegistrationId::from_json(field(value, "id")?)?;
        let hypothesis = HypothesisId::from_json(field(value, "hypothesis")?)?;
        let statement = string_field(value, "statement")?;
        let threshold = match optional_field(value, "threshold") {
            Some(threshold) => Some(Quantity::from_json(threshold)?),
            None => None,
        };
        let artifact = match optional_field(value, "artifact") {
            Some(artifact) => Some(ArtifactDigest::from_json(artifact)?),
            None => None,
        };
        Self::new(id, hypothesis, statement, threshold, artifact)
    }
}

/// How an outcome's chronology is established.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chronology {
    /// The outcome names a pre-registration that was committed before the run.
    Preregistered(PreRegistrationId),
    /// The pre-registration cannot be established; the outcome is retrospective
    /// and must be read as such.
    Retrospective,
}

impl Chronology {
    /// Whether the outcome is retrospective.
    pub fn is_retrospective(&self) -> bool {
        matches!(self, Chronology::Retrospective)
    }

    /// The pre-registration this outcome names, when it names one.
    pub fn pre_registration(&self) -> Option<&PreRegistrationId> {
        match self {
            Chronology::Preregistered(id) => Some(id),
            Chronology::Retrospective => None,
        }
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        match self {
            Chronology::Preregistered(id) => json_object(vec![
                ("status", Json::Str("Preregistered".into())),
                ("pre_registration", id.to_json()),
            ]),
            Chronology::Retrospective => {
                json_object(vec![("status", Json::Str("Retrospective".into()))])
            }
        }
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        match string_field(value, "status")?.as_str() {
            "Preregistered" => {
                let id = match optional_string_field(value, "pre_registration")? {
                    Some(text) => PreRegistrationId::new(text)?,
                    None => {
                        return Err(SchemaError::BadJson(
                            "a preregistered chronology must name its pre-registration".into(),
                        ))
                    }
                };
                Ok(Chronology::Preregistered(id))
            }
            "Retrospective" => Ok(Chronology::Retrospective),
            other => Err(SchemaError::UnknownEnum {
                field: "chronology status",
                value: other.to_string(),
            }),
        }
    }
}
