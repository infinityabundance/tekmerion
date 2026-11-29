//! Experiments: a prediction, an intervention, and a verdict.
//!
//! The record is the unit of history. It is never mutated; a correction is a new
//! record that names what it supersedes.

use crate::episteme::chronology::Chronology;
use crate::episteme::evidence::{
    array_field, field, json_object, optional_field, optional_string_field, string_field,
    ArtifactDigest, BenchmarkId, EnvironmentId, ExperimentId, HypothesisId, Observation, Quantity,
    SchemaError, SnapshotId,
};
use crate::tools::json::Json;

/// A falsifiable statement with an optional expected threshold.
#[derive(Clone, Debug, PartialEq)]
pub struct Prediction {
    /// The falsifiable statement. It must be checkable against observations.
    pub statement: String,
    /// The value the statement predicts, when one is meaningful. It is an exact
    /// [`Quantity`], never an `f64`.
    pub expected_threshold: Option<Quantity>,
}

impl Prediction {
    /// Build a prediction with no numeric threshold.
    pub fn new(statement: impl Into<String>) -> Result<Self, SchemaError> {
        let statement = statement.into();
        if statement.trim().is_empty() {
            return Err(SchemaError::EmptyField("prediction statement"));
        }
        Ok(Self {
            statement,
            expected_threshold: None,
        })
    }

    /// Build a prediction with an exact threshold.
    pub fn with_threshold(
        statement: impl Into<String>,
        threshold: Quantity,
    ) -> Result<Self, SchemaError> {
        let mut prediction = Self::new(statement)?;
        threshold.validate()?;
        prediction.expected_threshold = Some(threshold);
        Ok(prediction)
    }

    /// Re-check the invariant after a struct literal was built.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.statement.trim().is_empty() {
            return Err(SchemaError::EmptyField("prediction statement"));
        }
        if let Some(threshold) = &self.expected_threshold {
            threshold.validate()?;
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("statement", Json::Str(self.statement.clone())),
            (
                "expected_threshold",
                match &self.expected_threshold {
                    Some(threshold) => threshold.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let statement = string_field(value, "statement")?;
        let expected_threshold = match optional_field(value, "expected_threshold") {
            Some(threshold) => Some(Quantity::from_json(threshold)?),
            None => None,
        };
        let prediction = Self {
            statement,
            expected_threshold,
        };
        prediction.validate()?;
        Ok(prediction)
    }
}

/// The outcome of one experiment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExperimentVerdict {
    /// The candidate was accepted.
    Accepted,
    /// Correct, but slower than the baseline.
    CorrectButSlower,
    /// The mechanism does not apply to the shape under test.
    UnsupportedShape,
    /// The hypothesis was disconfirmed.
    HypothesisDisconfirmed,
    /// A measured regression.
    Regression,
    /// The run timed out.
    Timeout,
    /// The run exhausted its resource budget.
    ResourceExhaustion,
    /// The certificate did not check.
    InvalidCertificate,
    /// The environments did not match, so the comparison is not licensed.
    EnvironmentMismatch,
    /// Nothing decisive was established.
    Inconclusive,
}

impl ExperimentVerdict {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ExperimentVerdict::Accepted => "Accepted",
            ExperimentVerdict::CorrectButSlower => "CorrectButSlower",
            ExperimentVerdict::UnsupportedShape => "UnsupportedShape",
            ExperimentVerdict::HypothesisDisconfirmed => "HypothesisDisconfirmed",
            ExperimentVerdict::Regression => "Regression",
            ExperimentVerdict::Timeout => "Timeout",
            ExperimentVerdict::ResourceExhaustion => "ResourceExhaustion",
            ExperimentVerdict::InvalidCertificate => "InvalidCertificate",
            ExperimentVerdict::EnvironmentMismatch => "EnvironmentMismatch",
            ExperimentVerdict::Inconclusive => "Inconclusive",
        }
    }

    /// Parse the wire spelling.
    pub fn parse(text: &str) -> Result<Self, SchemaError> {
        match text {
            "Accepted" => Ok(ExperimentVerdict::Accepted),
            "CorrectButSlower" => Ok(ExperimentVerdict::CorrectButSlower),
            "UnsupportedShape" => Ok(ExperimentVerdict::UnsupportedShape),
            "HypothesisDisconfirmed" => Ok(ExperimentVerdict::HypothesisDisconfirmed),
            "Regression" => Ok(ExperimentVerdict::Regression),
            "Timeout" => Ok(ExperimentVerdict::Timeout),
            "ResourceExhaustion" => Ok(ExperimentVerdict::ResourceExhaustion),
            "InvalidCertificate" => Ok(ExperimentVerdict::InvalidCertificate),
            "EnvironmentMismatch" => Ok(ExperimentVerdict::EnvironmentMismatch),
            "Inconclusive" => Ok(ExperimentVerdict::Inconclusive),
            _ => Err(SchemaError::UnknownEnum {
                field: "experiment verdict",
                value: text.to_string(),
            }),
        }
    }

    /// Whether this verdict records something other than an accepted candidate.
    pub fn is_negative(self) -> bool {
        !matches!(self, ExperimentVerdict::Accepted)
    }

    /// Encode as a JSON string.
    pub fn to_json(self) -> Json {
        Json::Str(self.as_str().to_string())
    }

    /// Decode from a JSON string.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let text = value
            .as_str()
            .ok_or_else(|| SchemaError::BadJson("experiment verdict must be a string".into()))?;
        Self::parse(text)
    }
}

/// One experiment: an intervention between a baseline and a candidate.
#[derive(Clone, Debug, PartialEq)]
pub struct ExperimentRecord {
    /// This record's identity.
    pub id: ExperimentId,
    /// The hypothesis under test.
    pub hypothesis: HypothesisId,
    /// The experiment this one follows, if any.
    pub parent: Option<ExperimentId>,
    /// The snapshot used as the baseline.
    pub baseline: SnapshotId,
    /// The snapshot used as the candidate.
    pub candidate: SnapshotId,
    /// The environment in which the comparison is valid.
    pub environment: EnvironmentId,
    /// The benchmark the experiment runs on.
    pub benchmark: BenchmarkId,
    /// The falsifiable prediction made before the run.
    pub prediction: Prediction,
    /// The evidence collected.
    pub observations: Vec<Observation>,
    /// The outcome.
    pub verdict: ExperimentVerdict,
    /// Artifacts attached to the experiment.
    pub artifacts: Vec<ArtifactDigest>,
    /// Whether the outcome references a committed pre-registration or is
    /// explicitly retrospective.
    pub chronology: Chronology,
    /// The earlier record this one corrects, if any.
    pub supersedes: Option<ExperimentId>,
}

impl ExperimentRecord {
    /// Enforce every record invariant that does not need the rest of the store.
    ///
    /// Store-wide rules (a supersedes chain must be acyclic, a record is
    /// superseded at most once) live in
    /// [`EvidenceStore::append`](crate::episteme::provenance::EvidenceStore::append).
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.observations.is_empty() {
            // A negative verdict is the case where missing evidence matters most,
            // so name that refusal specifically; every record still needs at
            // least one observation.
            if self.verdict.is_negative() {
                return Err(SchemaError::NegativeVerdictWithoutEvidence {
                    verdict: self.verdict.as_str(),
                });
            }
            return Err(SchemaError::EmptyObservationList);
        }
        self.prediction.validate()?;
        for observation in &self.observations {
            observation.validate()?;
        }
        if self.supersedes.as_ref() == Some(&self.id) {
            return Err(SchemaError::SupersedesSelf(self.id.to_string()));
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("id", self.id.to_json()),
            ("hypothesis", self.hypothesis.to_json()),
            (
                "parent",
                match &self.parent {
                    Some(parent) => parent.to_json(),
                    None => Json::Null,
                },
            ),
            ("baseline", self.baseline.to_json()),
            ("candidate", self.candidate.to_json()),
            ("environment", self.environment.to_json()),
            ("benchmark", self.benchmark.to_json()),
            ("prediction", self.prediction.to_json()),
            (
                "observations",
                Json::Arr(self.observations.iter().map(Observation::to_json).collect()),
            ),
            ("verdict", self.verdict.to_json()),
            (
                "artifacts",
                Json::Arr(self.artifacts.iter().map(ArtifactDigest::to_json).collect()),
            ),
            ("chronology", self.chronology.to_json()),
            (
                "supersedes",
                match &self.supersedes {
                    Some(supersedes) => supersedes.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }

    /// Decode from a JSON object, re-checking every invariant.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let id = ExperimentId::from_json(field(value, "id")?)?;
        let hypothesis = HypothesisId::from_json(field(value, "hypothesis")?)?;
        let parent = match optional_string_field(value, "parent")? {
            Some(text) => Some(ExperimentId::new(text)?),
            None => None,
        };
        let baseline = SnapshotId::from_json(field(value, "baseline")?)?;
        let candidate = SnapshotId::from_json(field(value, "candidate")?)?;
        let environment = EnvironmentId::from_json(field(value, "environment")?)?;
        let benchmark = BenchmarkId::from_json(field(value, "benchmark")?)?;
        let prediction = Prediction::from_json(field(value, "prediction")?)?;
        let observations = array_field(value, "observations")?
            .iter()
            .map(Observation::from_json)
            .collect::<Result<Vec<_>, _>>()?;
        let verdict = ExperimentVerdict::from_json(field(value, "verdict")?)?;
        let artifacts = array_field(value, "artifacts")?
            .iter()
            .map(ArtifactDigest::from_json)
            .collect::<Result<Vec<_>, _>>()?;
        let chronology = Chronology::from_json(field(value, "chronology")?)?;
        let supersedes = match optional_string_field(value, "supersedes")? {
            Some(text) => Some(ExperimentId::new(text)?),
            None => None,
        };
        let record = Self {
            id,
            hypothesis,
            parent,
            baseline,
            candidate,
            environment,
            benchmark,
            prediction,
            observations,
            verdict,
            artifacts,
            chronology,
            supersedes,
        };
        record.validate()?;
        Ok(record)
    }
}
