//! Applicability: the conditions under which a mechanism is claimed to work.
//!
//! An empty premise list is only allowed for a genuinely unconditional theorem,
//! and that has to be declared explicitly with
//! [`Applicability::unconditional`]. A mechanism record always names its
//! applicability; the field is not optional.

use crate::episteme::evidence::{
    bool_field, field, json_object, string_array, string_field, MechanismId, SchemaError,
};
use crate::tools::json::Json;

/// The premises and limitations of a mechanism.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applicability {
    /// Conditions that must hold for the mechanism to apply.
    pub premises: Vec<String>,
    /// Known limits even when the premises hold.
    pub limitations: Vec<String>,
    /// Explicit declaration that the result is unconditional (only meaningful
    /// when `premises` is empty).
    pub unconditional: bool,
}

impl Applicability {
    /// Build an applicability record with at least one premise.
    pub fn new(premises: Vec<String>, limitations: Vec<String>) -> Result<Self, SchemaError> {
        let applicability = Self {
            premises,
            limitations,
            unconditional: false,
        };
        applicability.validate()?;
        Ok(applicability)
    }

    /// Declare a genuinely unconditional result.
    pub fn unconditional(limitations: Vec<String>) -> Self {
        Self {
            premises: Vec::new(),
            limitations,
            unconditional: true,
        }
    }

    /// Re-check the invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self
            .premises
            .iter()
            .any(|premise| premise.trim().is_empty())
        {
            return Err(SchemaError::EmptyField("applicability premise"));
        }
        if self
            .limitations
            .iter()
            .any(|limitation| limitation.trim().is_empty())
        {
            return Err(SchemaError::EmptyField("applicability limitation"));
        }
        if self.premises.is_empty() && !self.unconditional {
            return Err(SchemaError::EmptyPremises);
        }
        if !self.premises.is_empty() && self.unconditional {
            return Err(SchemaError::UnconditionalWithPremises);
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            (
                "premises",
                Json::Arr(
                    self.premises
                        .iter()
                        .map(|premise| Json::Str(premise.clone()))
                        .collect(),
                ),
            ),
            (
                "limitations",
                Json::Arr(
                    self.limitations
                        .iter()
                        .map(|limitation| Json::Str(limitation.clone()))
                        .collect(),
                ),
            ),
            ("unconditional", Json::Bool(self.unconditional)),
        ])
    }

    /// Decode from a JSON object, re-checking the invariant.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let applicability = Self {
            premises: string_array(value, "premises")?,
            limitations: string_array(value, "limitations")?,
            unconditional: bool_field(value, "unconditional")?,
        };
        applicability.validate()?;
        Ok(applicability)
    }
}

/// A named mechanism and the conditions under which it applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mechanism {
    /// A short mechanism name.
    pub name: String,
    /// Its applicability; always present.
    pub applicability: Applicability,
}

impl Mechanism {
    /// Build a mechanism record.
    pub fn new(name: impl Into<String>, applicability: Applicability) -> Result<Self, SchemaError> {
        let mechanism = Self {
            name: name.into(),
            applicability,
        };
        mechanism.validate()?;
        Ok(mechanism)
    }

    /// The mechanism's identity. It is its name: renaming a mechanism creates a
    /// new identity rather than silently mutating the old one.
    pub fn id(&self) -> Result<MechanismId, SchemaError> {
        MechanismId::new(self.name.clone())
    }

    /// Re-check the invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.name.trim().is_empty() {
            return Err(SchemaError::EmptyField("mechanism name"));
        }
        self.applicability.validate()
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("name", Json::Str(self.name.clone())),
            ("applicability", self.applicability.to_json()),
        ])
    }

    /// Decode from a JSON object, re-checking the invariant.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let mechanism = Self {
            name: string_field(value, "name")?,
            applicability: Applicability::from_json(field(value, "applicability")?)?,
        };
        mechanism.validate()?;
        Ok(mechanism)
    }
}
