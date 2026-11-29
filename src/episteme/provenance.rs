//! The evidence store: append-only and content-addressed.
//!
//! A record is never mutated or deleted. `supersede` appends a new record that
//! names the one it corrects; the older record remains queryable.

use std::collections::BTreeMap;
use std::fmt;

use crate::episteme::evidence::{ArtifactDigest, ExperimentId, SchemaError};
use crate::episteme::experiment::ExperimentRecord;
use crate::tools::json::Json;

/// A refusal from the store. Every variant leaves the store unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The record itself violated the schema.
    Schema(SchemaError),
    /// A record with this identity is already stored.
    DuplicateId(String),
    /// A referenced record does not exist.
    UnknownRecord(String),
    /// A `supersedes` target is not in the store.
    SupersedesUnknown(String),
    /// The new record does not name the target the caller named.
    SupersedesMismatch {
        /// The record the caller asked to supersede.
        expected: String,
        /// The record the new record actually names.
        found: Option<String>,
    },
    /// The target has already been superseded once; histories are linear.
    AlreadySuperseded(String),
    /// Following the `supersedes` links would form a cycle.
    SupersedesCycle(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Schema(error) => write!(f, "{error}"),
            StoreError::DuplicateId(id) => write!(f, "record {id} is already stored"),
            StoreError::UnknownRecord(id) => write!(f, "record {id} is not stored"),
            StoreError::SupersedesUnknown(id) => {
                write!(f, "cannot supersede unstored record {id}")
            }
            StoreError::SupersedesMismatch { expected, found } => write!(
                f,
                "expected the new record to supersede {expected}, but it names {found:?}"
            ),
            StoreError::AlreadySuperseded(id) => {
                write!(f, "record {id} has already been superseded")
            }
            StoreError::SupersedesCycle(id) => {
                write!(f, "superseding {id} would create a cycle")
            }
        }
    }
}

impl std::error::Error for StoreError {}

impl From<SchemaError> for StoreError {
    fn from(error: SchemaError) -> Self {
        StoreError::Schema(error)
    }
}

/// A record together with its content address.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredRecord {
    pub(crate) digest: ArtifactDigest,
    pub(crate) record: ExperimentRecord,
}

/// An append-only, content-addressed collection of experiment records.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EvidenceStore {
    pub(crate) records: Vec<StoredRecord>,
    pub(crate) by_id: BTreeMap<ExperimentId, usize>,
}

impl EvidenceStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a record. The record is validated first; on any error the store is
    /// unchanged.
    ///
    /// The returned digest is the SHA-256 of the record's canonical JSON, so the
    /// same record always receives the same address.
    pub fn append(&mut self, record: ExperimentRecord) -> Result<ArtifactDigest, StoreError> {
        record.validate()?;
        if self.by_id.contains_key(&record.id) {
            return Err(StoreError::DuplicateId(record.id.to_string()));
        }
        if let Some(previous) = &record.supersedes {
            if previous == &record.id {
                return Err(StoreError::Schema(SchemaError::SupersedesSelf(
                    record.id.to_string(),
                )));
            }
            if !self.by_id.contains_key(previous) {
                return Err(StoreError::SupersedesUnknown(previous.to_string()));
            }
            if self
                .records
                .iter()
                .any(|stored| stored.record.supersedes.as_ref() == Some(previous))
            {
                return Err(StoreError::AlreadySuperseded(previous.to_string()));
            }
            if self.supersedes_chain_reaches(previous, &record.id) {
                return Err(StoreError::SupersedesCycle(previous.to_string()));
            }
        }
        let digest = record_content_digest(&record);
        let index = self.records.len();
        self.by_id.insert(record.id.clone(), index);
        self.records.push(StoredRecord {
            digest: digest.clone(),
            record,
        });
        Ok(digest)
    }

    /// Append `record` as a correction of `previous`.
    ///
    /// The old record is retained; `record.supersedes` must name `previous`.
    pub fn supersede(
        &mut self,
        previous: &ExperimentId,
        record: ExperimentRecord,
    ) -> Result<ArtifactDigest, StoreError> {
        match record.supersedes.as_ref() {
            Some(found) if found == previous => {}
            found => {
                return Err(StoreError::SupersedesMismatch {
                    expected: previous.to_string(),
                    found: found.map(|id| id.to_string()),
                })
            }
        }
        self.append(record)
    }

    /// Fetch a record by identity.
    pub fn get(&self, id: &ExperimentId) -> Option<&ExperimentRecord> {
        self.by_id.get(id).map(|index| &self.records[*index].record)
    }

    /// The content address of a stored record.
    pub fn content_address(&self, id: &ExperimentId) -> Option<&ArtifactDigest> {
        self.by_id.get(id).map(|index| &self.records[*index].digest)
    }

    /// All records, in append order.
    pub fn records(&self) -> impl Iterator<Item = &ExperimentRecord> {
        self.records.iter().map(|stored| &stored.record)
    }

    /// The number of stored records.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether the store is empty.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Encode the store as a JSON array of records in append order.
    pub fn to_json(&self) -> Json {
        Json::Arr(
            self.records
                .iter()
                .map(|stored| stored.record.to_json())
                .collect(),
        )
    }

    /// Decode a store from a JSON array, re-appending each record in order.
    pub fn from_json(value: &Json) -> Result<Self, StoreError> {
        let items = value.as_array().ok_or_else(|| {
            StoreError::Schema(SchemaError::BadJson(
                "an evidence store must be a JSON array of records".into(),
            ))
        })?;
        let mut store = Self::new();
        for item in items {
            store.append(ExperimentRecord::from_json(item)?)?;
        }
        Ok(store)
    }

    /// Whether following `supersedes` from `start` reaches `needle`.
    ///
    /// Records are appended after the targets they name, so the public API
    /// cannot build a multi-node cycle; this check is defensive and keeps the
    /// refusal local to the store.
    fn supersedes_chain_reaches(&self, start: &ExperimentId, needle: &ExperimentId) -> bool {
        let mut current = start.clone();
        let mut steps = 0usize;
        loop {
            if &current == needle {
                return true;
            }
            let Some(record) = self.get(&current) else {
                return false;
            };
            match &record.supersedes {
                Some(previous) => current = previous.clone(),
                None => return false,
            }
            steps += 1;
            if steps > self.records.len() {
                return true;
            }
        }
    }
}

/// The canonical content address of a record.
pub(crate) fn record_content_digest(record: &ExperimentRecord) -> ArtifactDigest {
    let encoded = crate::tools::json::encode(&record.to_json());
    ArtifactDigest::of_bytes(encoded.as_bytes())
}
