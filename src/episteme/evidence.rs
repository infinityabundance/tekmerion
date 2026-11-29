//! Core typed-evidence vocabulary: identity, provenance and a single observation.
//!
//! Everything in this file is inert data. Nothing here reads a file, runs a
//! command or decides whether a proof is valid.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use sha2::{Digest as _, Sha256};

use crate::tools::json::Json;

/// A schema violation. Refusing is the only corrective action this module takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaError {
    /// A required textual field was empty or whitespace only.
    EmptyField(&'static str),
    /// An observation did not name the receipt or origin it came from.
    EmptySource,
    /// A derived measurement or counterfactual did not name its basis.
    MissingBasis { kind: EvidenceKind },
    /// An experiment record carried no observations.
    EmptyObservationList,
    /// A negative verdict carried no evidence for the negative result.
    NegativeVerdictWithoutEvidence { verdict: &'static str },
    /// A record tried to supersede itself.
    SupersedesSelf(String),
    /// An artifact digest was not 64 lowercase/uppercase hex characters.
    BadDigest(String),
    /// A number was not finite.
    BadNumber(String),
    /// An enum-valued string was not one of the declared variants.
    UnknownEnum { field: &'static str, value: String },
    /// A JSON value did not have the shape the schema requires.
    BadJson(String),
    /// An applicability record had no premises but was not declared unconditional.
    EmptyPremises,
    /// An applicability record declared itself unconditional *and* listed premises.
    UnconditionalWithPremises,
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SchemaError::EmptyField(field) => write!(f, "field {field:?} must not be empty"),
            SchemaError::EmptySource => write!(f, "an observation must name its source"),
            SchemaError::MissingBasis { kind } => write!(
                f,
                "a {:?} observation must name its derivation or counterfactual basis",
                kind
            ),
            SchemaError::EmptyObservationList => {
                write!(
                    f,
                    "an experiment record must carry at least one observation"
                )
            }
            SchemaError::NegativeVerdictWithoutEvidence { verdict } => write!(
                f,
                "verdict {verdict} is negative and must carry supporting evidence"
            ),
            SchemaError::SupersedesSelf(id) => {
                write!(f, "record {id} may not supersede itself")
            }
            SchemaError::BadDigest(text) => {
                write!(f, "{text:?} is not a 64-character hexadecimal digest")
            }
            SchemaError::BadNumber(text) => write!(f, "{text:?} is not a finite number"),
            SchemaError::UnknownEnum { field, value } => {
                write!(f, "{value:?} is not a known {field}")
            }
            SchemaError::BadJson(text) => write!(f, "bad JSON evidence value: {text}"),
            SchemaError::EmptyPremises => write!(
                f,
                "an applicability record with no premises must be declared unconditional"
            ),
            SchemaError::UnconditionalWithPremises => {
                write!(
                    f,
                    "an unconditional applicability record may not list premises"
                )
            }
        }
    }
}

impl std::error::Error for SchemaError {}

macro_rules! id_type {
    ($name:ident, $field:literal) => {
        #[doc = concat!("A stable identifier for a ", $field, ".")]
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            /// Build an identifier, refusing an empty one.
            pub fn new(value: impl Into<String>) -> Result<Self, SchemaError> {
                let value = value.into();
                if value.trim().is_empty() {
                    return Err(SchemaError::EmptyField($field));
                }
                Ok(Self(value))
            }

            /// The identifier text.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Encode as a JSON string.
            pub fn to_json(&self) -> Json {
                Json::Str(self.0.clone())
            }

            /// Decode from a JSON string.
            pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
                let text = value.as_str().ok_or_else(|| {
                    SchemaError::BadJson(concat!($field, " must be a string").into())
                })?;
                Self::new(text)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl FromStr for $name {
            type Err = SchemaError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::new(s)
            }
        }
    };
}

id_type!(ExperimentId, "experiment id");
id_type!(HypothesisId, "hypothesis id");
id_type!(SnapshotId, "snapshot id");
id_type!(BenchmarkId, "benchmark id");
id_type!(EnvironmentId, "environment id");

/// A SHA-256 digest of an artifact, kept as lowercase hex.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArtifactDigest(String);

impl ArtifactDigest {
    /// Parse a 64-character hexadecimal digest, normalising it to lowercase.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        if text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(Self(text.to_ascii_lowercase()))
        } else {
            Err(SchemaError::BadDigest(text.to_string()))
        }
    }

    /// Compute the SHA-256 digest of `bytes`.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let digest = hasher.finalize();
        let mut out = String::with_capacity(64);
        for byte in digest {
            out.push(hex_digit(byte >> 4));
            out.push(hex_digit(byte & 0x0f));
        }
        Self(out)
    }

    /// The lowercase hexadecimal digest.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Encode as a JSON string.
    pub fn to_json(&self) -> Json {
        Json::Str(self.0.clone())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("artifact digest must be a string".into()))?;
        Self::parse(text)
    }
}

impl fmt::Display for ArtifactDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for ArtifactDigest {
    type Err = SchemaError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'a' + (nibble - 10)) as char,
    }
}

/// What kind of evidence an observation carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EvidenceKind {
    /// A value read directly from a run.
    DirectMeasurement,
    /// A value computed from other measurements; it must name its derivation.
    DerivedMeasurement,
    /// A counterfactual (for example an estimated ceiling); it must name its basis.
    Counterfactual,
    /// A mathematical theorem.
    MathematicalTheorem,
    /// A diagnostic hypothesis, which may be wrong.
    DiagnosticHypothesis,
    /// A result taken from external literature.
    ExternalLiterature,
}

impl EvidenceKind {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            EvidenceKind::DirectMeasurement => "DirectMeasurement",
            EvidenceKind::DerivedMeasurement => "DerivedMeasurement",
            EvidenceKind::Counterfactual => "Counterfactual",
            EvidenceKind::MathematicalTheorem => "MathematicalTheorem",
            EvidenceKind::DiagnosticHypothesis => "DiagnosticHypothesis",
            EvidenceKind::ExternalLiterature => "ExternalLiterature",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "DirectMeasurement" => Ok(EvidenceKind::DirectMeasurement),
            "DerivedMeasurement" => Ok(EvidenceKind::DerivedMeasurement),
            "Counterfactual" => Ok(EvidenceKind::Counterfactual),
            "MathematicalTheorem" => Ok(EvidenceKind::MathematicalTheorem),
            "DiagnosticHypothesis" => Ok(EvidenceKind::DiagnosticHypothesis),
            "ExternalLiterature" => Ok(EvidenceKind::ExternalLiterature),
            _ => Err(SchemaError::UnknownEnum {
                field: "evidence kind",
                value: text.to_string(),
            }),
        }
    }

    /// Whether this kind is meaningless without a stated derivation or basis.
    pub fn requires_explicit_basis(self) -> bool {
        matches!(
            self,
            EvidenceKind::DerivedMeasurement | EvidenceKind::Counterfactual
        )
    }

    /// Encode as a JSON string.
    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("evidence kind must be a string".into()))?;
        Self::parse(text)
    }
}

/// How a measurement was accounted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Accounting {
    /// Self-contained cost: the task plus everything it needs.
    Strict,
    /// Task cost with a shared library measured separately.
    MatchedSession,
    /// Both proofs measured on the same engine.
    SameEngine,
    /// Cost carried through a transitive dependency closure.
    TransitiveClosure,
    /// Amortised over a shared session.
    AmortisedSession,
    /// Reproduced by an independent replay.
    IndependentReplay,
}

impl Accounting {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Accounting::Strict => "Strict",
            Accounting::MatchedSession => "MatchedSession",
            Accounting::SameEngine => "SameEngine",
            Accounting::TransitiveClosure => "TransitiveClosure",
            Accounting::AmortisedSession => "AmortisedSession",
            Accounting::IndependentReplay => "IndependentReplay",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "Strict" => Ok(Accounting::Strict),
            "MatchedSession" => Ok(Accounting::MatchedSession),
            "SameEngine" => Ok(Accounting::SameEngine),
            "TransitiveClosure" => Ok(Accounting::TransitiveClosure),
            "AmortisedSession" => Ok(Accounting::AmortisedSession),
            "IndependentReplay" => Ok(Accounting::IndependentReplay),
            _ => Err(SchemaError::UnknownEnum {
                field: "accounting",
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
            .ok_or_else(|| SchemaError::BadJson("accounting must be a string".into()))?;
        Self::parse(text)
    }
}

/// A measured value. Numbers and non-numeric facts are deliberately distinct.
#[derive(Clone, Debug, PartialEq)]
pub enum ObservationValue {
    /// A finite quantity, for example an inference count or a ratio.
    Quantity(f64),
    /// A non-numeric measured fact.
    Text(String),
}

impl ObservationValue {
    /// Build a finite quantity.
    pub fn quantity(value: f64) -> Result<Self, SchemaError> {
        if !value.is_finite() {
            return Err(SchemaError::BadNumber(value.to_string()));
        }
        Ok(ObservationValue::Quantity(value))
    }

    /// Build a non-empty textual fact.
    pub fn text(value: impl Into<String>) -> Result<Self, SchemaError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(SchemaError::EmptyField("observation value"));
        }
        Ok(ObservationValue::Text(value))
    }

    /// Re-check the invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        match self {
            ObservationValue::Quantity(value) if !value.is_finite() => {
                Err(SchemaError::BadNumber(value.to_string()))
            }
            ObservationValue::Text(value) if value.trim().is_empty() => {
                Err(SchemaError::EmptyField("observation value"))
            }
            _ => Ok(()),
        }
    }

    /// Encode as a JSON number or string.
    pub fn to_json(&self) -> Json {
        match self {
            ObservationValue::Quantity(value) => Json::Num(*value),
            ObservationValue::Text(value) => Json::Str(value.clone()),
        }
    }

    /// Decode from a JSON number or string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        match value {
            Json::Num(number) => Self::quantity(*number),
            Json::Str(text) => Self::text(text),
            _ => Err(SchemaError::BadJson(
                "an observation value must be a number or a string".into(),
            )),
        }
    }
}

/// One measured fact and the receipt that carries it.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    /// What kind of evidence this is.
    pub kind: EvidenceKind,
    /// Where the value comes from: a receipt path, a theorem, a bibliographic
    /// reference, or (for a derived value) an origin plus a `basis:` clause.
    pub source: String,
    /// The measured value.
    pub value: ObservationValue,
    /// How the value was accounted for, when it is a cost.
    pub accounting: Option<Accounting>,
    /// The artifact the observation was read from, when one exists.
    pub artifact: Option<ArtifactDigest>,
}

impl Observation {
    /// Build an observation.
    ///
    /// Refuses an empty `source`. A [`EvidenceKind::DerivedMeasurement`] or
    /// [`EvidenceKind::Counterfactual`] must name its basis in `source`, using a
    /// `basis:` clause; [`Observation::derived`] and
    /// [`Observation::counterfactual`] build that form for you.
    pub fn new(
        kind: EvidenceKind,
        source: impl Into<String>,
        value: ObservationValue,
        accounting: Option<Accounting>,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        let source = source.into();
        check_source(kind, &source)?;
        value.validate()?;
        Ok(Self {
            kind,
            source,
            value,
            accounting,
            artifact,
        })
    }

    /// Build a derived measurement whose `source` names its basis.
    pub fn derived(
        origin: impl Into<String>,
        basis: impl Into<String>,
        value: ObservationValue,
        accounting: Option<Accounting>,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        Self::with_basis(
            EvidenceKind::DerivedMeasurement,
            origin,
            basis,
            value,
            accounting,
            artifact,
        )
    }

    /// Build a counterfactual whose `source` names its basis.
    pub fn counterfactual(
        origin: impl Into<String>,
        basis: impl Into<String>,
        value: ObservationValue,
        accounting: Option<Accounting>,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        Self::with_basis(
            EvidenceKind::Counterfactual,
            origin,
            basis,
            value,
            accounting,
            artifact,
        )
    }

    fn with_basis(
        kind: EvidenceKind,
        origin: impl Into<String>,
        basis: impl Into<String>,
        value: ObservationValue,
        accounting: Option<Accounting>,
        artifact: Option<ArtifactDigest>,
    ) -> Result<Self, SchemaError> {
        let origin = origin.into();
        let basis = basis.into();
        if origin.trim().is_empty() {
            return Err(SchemaError::EmptyField("observation origin"));
        }
        if basis.trim().is_empty() {
            return Err(SchemaError::EmptyField("observation basis"));
        }
        let source = format!("{}; basis: {}", origin.trim(), basis.trim());
        Self::new(kind, source, value, accounting, artifact)
    }

    /// Re-check every observation invariant after construction.
    pub fn validate(&self) -> Result<(), SchemaError> {
        check_source(self.kind, &self.source)?;
        self.value.validate()
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("kind", self.kind.to_json()),
            ("source", Json::Str(self.source.clone())),
            ("value", self.value.to_json()),
            (
                "accounting",
                match self.accounting {
                    Some(accounting) => accounting.to_json(),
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

    /// Decode from a JSON object, re-checking the invariants.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let kind = EvidenceKind::from_json(field(value, "kind")?)?;
        let source = string_field(value, "source")?;
        let observation_value = ObservationValue::from_json(field(value, "value")?)?;
        let accounting = match optional_field(value, "accounting") {
            Some(accounting) => Some(Accounting::from_json(accounting)?),
            None => None,
        };
        let artifact = match optional_field(value, "artifact") {
            Some(artifact) => Some(ArtifactDigest::from_json(artifact)?),
            None => None,
        };
        Self::new(kind, source, observation_value, accounting, artifact)
    }
}

fn check_source(kind: EvidenceKind, source: &str) -> Result<(), SchemaError> {
    if source.trim().is_empty() {
        return Err(SchemaError::EmptySource);
    }
    if kind.requires_explicit_basis() {
        let lower = source.to_ascii_lowercase();
        let has_basis = lower
            .find("basis:")
            .map(|at| !lower[at + "basis:".len()..].trim().is_empty())
            .unwrap_or(false);
        if !has_basis {
            return Err(SchemaError::MissingBasis { kind });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Small JSON-object helpers shared by the episteme types.
// ---------------------------------------------------------------------------

pub(crate) fn json_object(fields: Vec<(&str, Json)>) -> Json {
    let mut map = BTreeMap::new();
    for (key, value) in fields {
        map.insert(key.to_string(), value);
    }
    Json::Obj(map)
}

pub(crate) fn field<'a>(value: &'a Json, key: &str) -> Result<&'a Json, SchemaError> {
    value
        .get(key)
        .ok_or_else(|| SchemaError::BadJson(format!("missing field {key:?}")))
}

pub(crate) fn optional_field<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    match value.get(key) {
        None | Some(Json::Null) => None,
        Some(item) => Some(item),
    }
}

pub(crate) fn string_field(value: &Json, key: &str) -> Result<String, SchemaError> {
    field(value, key)?
        .as_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must be a string")))
}

pub(crate) fn optional_string_field(
    value: &Json,
    key: &str,
) -> Result<Option<String>, SchemaError> {
    match optional_field(value, key) {
        Some(item) => item
            .as_str()
            .map(|text| Some(text.to_string()))
            .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must be a string or null"))),
        None => Ok(None),
    }
}

pub(crate) fn optional_number_field(value: &Json, key: &str) -> Result<Option<f64>, SchemaError> {
    match optional_field(value, key) {
        Some(Json::Num(number)) => Ok(Some(*number)),
        Some(_) => Err(SchemaError::BadJson(format!(
            "field {key:?} must be a number or null"
        ))),
        None => Ok(None),
    }
}

pub(crate) fn bool_field(value: &Json, key: &str) -> Result<bool, SchemaError> {
    match field(value, key)? {
        Json::Bool(flag) => Ok(*flag),
        _ => Err(SchemaError::BadJson(format!(
            "field {key:?} must be a boolean"
        ))),
    }
}

pub(crate) fn array_field<'a>(value: &'a Json, key: &str) -> Result<&'a [Json], SchemaError> {
    field(value, key)?
        .as_array()
        .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must be an array")))
}

pub(crate) fn string_array(value: &Json, key: &str) -> Result<Vec<String>, SchemaError> {
    array_field(value, key)?
        .iter()
        .map(|item| {
            item.as_str()
                .map(ToOwned::to_owned)
                .ok_or_else(|| SchemaError::BadJson(format!("field {key:?} must hold strings")))
        })
        .collect()
}
