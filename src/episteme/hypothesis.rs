//! Hypotheses: falsifiable statements whose status is tracked separately from the
//! experiments that test them.

use crate::episteme::evidence::{field, json_object, string_field, HypothesisId, SchemaError};
use crate::tools::json::Json;

/// The lifecycle state of a hypothesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HypothesisStatus {
    /// Not yet decided by an experiment.
    Open,
    /// Supported by at least one accepted experiment.
    Supported,
    /// Disconfirmed by an experiment.
    Disconfirmed,
    /// Replaced by a later hypothesis.
    Superseded,
}

impl HypothesisStatus {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            HypothesisStatus::Open => "Open",
            HypothesisStatus::Supported => "Supported",
            HypothesisStatus::Disconfirmed => "Disconfirmed",
            HypothesisStatus::Superseded => "Superseded",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "Open" => Ok(HypothesisStatus::Open),
            "Supported" => Ok(HypothesisStatus::Supported),
            "Disconfirmed" => Ok(HypothesisStatus::Disconfirmed),
            "Superseded" => Ok(HypothesisStatus::Superseded),
            _ => Err(SchemaError::UnknownEnum {
                field: "hypothesis status",
                value: text.to_string(),
            }),
        }
    }

    /// Encode as a JSON string.
    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("hypothesis status must be a string".into()))?;
        Self::parse(text)
    }
}

/// A falsifiable statement, its rationale and its scope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hypothesis {
    /// This hypothesis's identity.
    pub id: HypothesisId,
    /// The falsifiable claim.
    pub statement: String,
    /// Why the claim is worth testing.
    pub rationale: String,
    /// The conditions the claim is scoped to.
    pub scope: String,
    /// The current lifecycle state.
    pub status: HypothesisStatus,
}

impl Hypothesis {
    /// Build a hypothesis, refusing any empty textual field.
    pub fn new(
        id: HypothesisId,
        statement: impl Into<String>,
        rationale: impl Into<String>,
        scope: impl Into<String>,
        status: HypothesisStatus,
    ) -> Result<Self, SchemaError> {
        let hypothesis = Self {
            id,
            statement: statement.into(),
            rationale: rationale.into(),
            scope: scope.into(),
            status,
        };
        hypothesis.validate()?;
        Ok(hypothesis)
    }

    /// Re-check every invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.statement.trim().is_empty() {
            return Err(SchemaError::EmptyField("hypothesis statement"));
        }
        if self.rationale.trim().is_empty() {
            return Err(SchemaError::EmptyField("hypothesis rationale"));
        }
        if self.scope.trim().is_empty() {
            return Err(SchemaError::EmptyField("hypothesis scope"));
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("id", self.id.to_json()),
            ("statement", Json::Str(self.statement.clone())),
            ("rationale", Json::Str(self.rationale.clone())),
            ("scope", Json::Str(self.scope.clone())),
            ("status", self.status.to_json()),
        ])
    }

    /// Decode from a JSON object, re-checking the invariants.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let id = HypothesisId::from_json(field(value, "id")?)?;
        let hypothesis = Self {
            id,
            statement: string_field(value, "statement")?,
            rationale: string_field(value, "rationale")?,
            scope: string_field(value, "scope")?,
            status: HypothesisStatus::from_json(field(value, "status")?)?,
        };
        hypothesis.validate()?;
        Ok(hypothesis)
    }
}
