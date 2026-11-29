//! EPI.03b — the intervention precondition, as a type rather than a lesson.
//!
//! The first prospective Episteme evaluation produced a **miss**: the retrieval
//! recommended replacing a cost that was zero in the target architecture. The
//! general rule that caught it is:
//!
//! > a proposed replacement requires a measured target expenditure **greater
//! > than zero**
//!
//! This module makes that rule a refusal instead of a convention. An
//! [`Intervention`] names the observation whose cost it replaces, and the store
//! refuses to accept it unless:
//!
//! * the target observation is already stored and is an exact quantity,
//! * that quantity is **strictly positive**,
//! * the claimed saving is positive and no larger than the measured cost.
//!
//! An optimisation hypothesis without a measured target is therefore not
//! representable. The check runs on append, and again on archive decode, so a
//! hand-edited archive cannot smuggle one in.

use crate::episteme::evidence::{
    field, json_object, string_array, string_field, ObservationId, Quantity, SchemaError,
};
use crate::tools::json::Json;

/// A proposed replacement, its measured target and the conditions under which it
/// is expected to save work.
#[derive(Clone, Debug, PartialEq)]
pub struct Intervention {
    /// The intervention's identity.
    pub id: crate::episteme::evidence::InterventionId,
    /// The operation being replaced, in words (for example `INT_RING` on the add
    /// close).
    pub operation: String,
    /// The observation that measures the target's current cost.
    pub target: ObservationId,
    /// The mechanism that would replace it.
    pub replacement: String,
    /// The saving claimed, which must not exceed the measured target cost.
    pub expected_saving: Quantity,
    /// The conditions under which the replacement is expected to save work.
    pub premises: Vec<String>,
}

impl Intervention {
    /// Build an intervention, re-checking the local invariants.
    pub fn new(
        id: crate::episteme::evidence::InterventionId,
        operation: impl Into<String>,
        target: ObservationId,
        replacement: impl Into<String>,
        expected_saving: Quantity,
        premises: Vec<String>,
    ) -> Result<Self, SchemaError> {
        let intervention = Self {
            id,
            operation: operation.into(),
            target,
            replacement: replacement.into(),
            expected_saving,
            premises,
        };
        intervention.validate()?;
        Ok(intervention)
    }

    /// Re-check every invariant that does not need the store.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.operation.trim().is_empty() {
            return Err(SchemaError::EmptyField("intervention operation"));
        }
        if self.replacement.trim().is_empty() {
            return Err(SchemaError::EmptyField("intervention replacement"));
        }
        if self
            .premises
            .iter()
            .any(|premise| premise.trim().is_empty())
        {
            return Err(SchemaError::EmptyField("intervention premise"));
        }
        self.expected_saving.validate()?;
        match self.expected_saving.exact_rational() {
            Some((numerator, _)) if numerator > 0 => Ok(()),
            _ => Err(SchemaError::BadQuantity(
                "an intervention must claim a positive saving".into(),
            )),
        }
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("id", self.id.to_json()),
            ("operation", Json::Str(self.operation.clone())),
            ("target", self.target.to_json()),
            ("replacement", Json::Str(self.replacement.clone())),
            ("expected_saving", self.expected_saving.to_json()),
            (
                "premises",
                Json::Arr(
                    self.premises
                        .iter()
                        .map(|premise| Json::Str(premise.clone()))
                        .collect(),
                ),
            ),
        ])
    }

    /// Decode from a JSON object, re-checking the local invariants.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let id = crate::episteme::evidence::InterventionId::from_json(field(value, "id")?)?;
        let operation = string_field(value, "operation")?;
        let target = ObservationId::from_json(field(value, "target")?)?;
        let replacement = string_field(value, "replacement")?;
        let expected_saving = Quantity::from_json(field(value, "expected_saving")?)?;
        let premises = string_array(value, "premises")?;
        Self::new(
            id,
            operation,
            target,
            replacement,
            expected_saving,
            premises,
        )
    }
}
