//! The evidence store: append-only, content-addressed and hash-linked.
//!
//! A record is never mutated or deleted. `supersede` appends a new record that
//! names the one it corrects; the older record remains queryable.
//!
//! ## Archive integrity, and what it does not establish
//!
//! Every stored record is addressed by the SHA-256 of its canonical JSON. On load
//! that digest is recomputed and compared, so a record that was edited after it
//! was written is refused rather than silently accepted.
//!
//! Appends are additionally linked into a journal: each entry names the digest of
//! the previous entry, so a change in the middle of the journal breaks every
//! later link. **A hash chain alone does not establish authenticity.** An
//! adversary who controls the stored bytes can rewrite every entry and recompute
//! the whole chain. Authenticity requires an *external* anchor — a sealed Git
//! commit or a signed manifest committed through a channel this store does not
//! control. [`Checkpoint`] records such an anchor; this store can check that the
//! journal head matches the checkpoint's `journal_digest`, but it cannot decide
//! whether the anchor itself is genuine. That is the point of putting it outside.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::episteme::applicability::Mechanism;
use crate::episteme::chronology::{Chronology, PreRegistration};
use crate::episteme::evidence::{
    array_field, field, json_object, optional_field, string_field, ArtifactDigest, DerivationOp,
    ExperimentId, InterventionId, MechanismId, Observation, ObservationId, ObservationValue,
    PreRegistrationId, Quantity, SchemaError,
};
use crate::episteme::experiment::ExperimentRecord;
use crate::episteme::intervention::Intervention;
use crate::tools::json::{encode, Json};

/// The version of the record schema. A store written under a different version is
/// refused rather than read with the wrong assumptions.
pub const EVIDENCE_SCHEMA_VERSION: u32 = 4;

/// The version of the canonical encoding used for content addresses.
pub const EVIDENCE_ENCODING_VERSION: u32 = 1;

/// A refusal from the store. Every variant leaves the store unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The record itself violated the schema.
    Schema(SchemaError),
    /// A record with this identity is already stored.
    DuplicateId(String),
    /// A pre-registration with this identity is already stored.
    DuplicatePreregistration(String),
    /// A mechanism with this identity is already stored.
    DuplicateMechanism(String),
    /// An intervention with this identity is already stored.
    DuplicateIntervention(String),
    /// An intervention names an observation that is not stored.
    InterventionTargetUnknown(String),
    /// An intervention's target is not an exact quantity.
    InterventionTargetNotQuantity(String),
    /// An intervention's target has zero (or negative) measured cost.
    InterventionTargetZero(String),
    /// An intervention claims a saving larger than the measured target cost.
    InterventionSavingExceedsCost {
        /// The claimed saving, in debug form.
        saving: String,
        /// The measured cost, in debug form.
        cost: String,
    },
    /// An observation with this identity is already stored.
    DuplicateObservationId(String),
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
    /// A preregistered outcome names a pre-registration that is not stored.
    UnknownPreregistration(String),
    /// A derivation names an observation that is not stored.
    UnknownObservation(String),
    /// The observation exists but carries no derivation.
    NotDerived(String),
    /// A derivation input is textual, not a quantity.
    NotAQuantity(String),
    /// A derivation input is approximate and cannot be recomputed exactly.
    ApproximateInput(String),
    /// The operation cannot be recomputed from stored inputs.
    NotRecalculable(&'static str),
    /// A derivation had the wrong number of inputs for its operation.
    DerivationArity {
        /// The operation.
        operation: &'static str,
        /// What the operation requires.
        expected: &'static str,
        /// How many inputs were found.
        found: usize,
    },
    /// The recorded value disagrees with the independently recomputed value.
    DerivationMismatch {
        /// The derived observation.
        id: String,
        /// The recorded value, in debug form.
        recorded: String,
        /// The recomputed value, in debug form.
        recomputed: String,
    },
    /// The archive was written under a different schema version.
    UnsupportedSchemaVersion {
        /// The version found in the archive.
        found: u32,
        /// The version this build understands.
        expected: u32,
    },
    /// The archive was written under a different encoding version.
    UnsupportedEncodingVersion {
        /// The version found in the archive.
        found: u32,
        /// The version this build understands.
        expected: u32,
    },
    /// A stored record's digest did not match its canonical encoding.
    DigestMismatch {
        /// The digest recorded in the archive.
        stored: String,
        /// The digest recomputed from the canonical encoding.
        computed: String,
    },
    /// The journal chain is broken or reordered.
    JournalMismatch {
        /// The sequence number at which the chain failed.
        sequence: u64,
    },
    /// The journal names an item that is not in the archive.
    JournalDangling(String),
    /// An archive item is not named by the journal.
    UnjournaledItem(String),
    /// The checkpoint does not bind the journal head.
    CheckpointMismatch {
        /// The journal digest the checkpoint claims.
        anchored: String,
        /// The journal head this store computed.
        actual: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Schema(error) => write!(f, "{error}"),
            StoreError::DuplicateId(id) => write!(f, "record {id} is already stored"),
            StoreError::DuplicatePreregistration(id) => {
                write!(f, "pre-registration {id} is already stored")
            }
            StoreError::DuplicateMechanism(id) => {
                write!(f, "mechanism {id} is already stored")
            }
            StoreError::DuplicateIntervention(id) => {
                write!(f, "intervention {id} is already stored")
            }
            StoreError::InterventionTargetUnknown(id) => {
                write!(f, "intervention target {id} is not stored")
            }
            StoreError::InterventionTargetNotQuantity(id) => {
                write!(f, "intervention target {id} is not an exact quantity")
            }
            StoreError::InterventionTargetZero(id) => write!(
                f,
                "intervention target {id} has zero measured cost; a replacement needs a \
                 measured target greater than zero"
            ),
            StoreError::InterventionSavingExceedsCost { saving, cost } => write!(
                f,
                "intervention claims saving {saving} against measured cost {cost}"
            ),
            StoreError::DuplicateObservationId(id) => {
                write!(f, "observation {id} is already stored")
            }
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
            StoreError::UnknownPreregistration(id) => {
                write!(f, "pre-registration {id} is not stored")
            }
            StoreError::UnknownObservation(id) => write!(f, "observation {id} is not stored"),
            StoreError::NotDerived(id) => {
                write!(f, "observation {id} carries no derivation")
            }
            StoreError::NotAQuantity(id) => {
                write!(f, "observation {id} does not carry a quantity")
            }
            StoreError::ApproximateInput(id) => write!(
                f,
                "observation {id} is approximate and cannot enter an exact derivation"
            ),
            StoreError::NotRecalculable(operation) => {
                write!(
                    f,
                    "the {operation} derivation is not recalculable from the store"
                )
            }
            StoreError::DerivationArity {
                operation,
                expected,
                found,
            } => write!(
                f,
                "the {operation} derivation needs {expected} inputs, found {found}"
            ),
            StoreError::DerivationMismatch {
                id,
                recorded,
                recomputed,
            } => write!(
                f,
                "observation {id} records {recorded} but its inputs recompute to {recomputed}"
            ),
            StoreError::UnsupportedSchemaVersion { found, expected } => write!(
                f,
                "archive schema version {found} is not supported (this build reads {expected})"
            ),
            StoreError::UnsupportedEncodingVersion { found, expected } => write!(
                f,
                "archive encoding version {found} is not supported (this build reads {expected})"
            ),
            StoreError::DigestMismatch { stored, computed } => write!(
                f,
                "stored digest {stored} does not match canonical encoding digest {computed}"
            ),
            StoreError::JournalMismatch { sequence } => {
                write!(f, "journal chain is broken at entry {sequence}")
            }
            StoreError::JournalDangling(id) => {
                write!(f, "journal entry names missing item {id}")
            }
            StoreError::UnjournaledItem(id) => {
                write!(f, "archive item {id} is not named by the journal")
            }
            StoreError::CheckpointMismatch { anchored, actual } => write!(
                f,
                "checkpoint anchors journal {anchored}, but the journal head is {actual}"
            ),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<SchemaError> for StoreError {
    fn from(error: SchemaError) -> Self {
        StoreError::Schema(error)
    }
}

/// Which kind of item a journal entry names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JournalKind {
    /// An experiment record.
    Record(ExperimentId),
    /// A pre-registration.
    Preregistration(PreRegistrationId),
    /// A mechanism and its applicability.
    Mechanism(MechanismId),
    /// A proposed replacement with a measured target.
    Intervention(InterventionId),
}

impl JournalKind {
    fn to_json(&self) -> Json {
        match self {
            JournalKind::Record(id) => json_object(vec![
                ("kind", Json::Str("Record".into())),
                ("id", id.to_json()),
            ]),
            JournalKind::Preregistration(id) => json_object(vec![
                ("kind", Json::Str("Preregistration".into())),
                ("id", id.to_json()),
            ]),
            JournalKind::Mechanism(id) => json_object(vec![
                ("kind", Json::Str("Mechanism".into())),
                ("id", id.to_json()),
            ]),
            JournalKind::Intervention(id) => json_object(vec![
                ("kind", Json::Str("Intervention".into())),
                ("id", id.to_json()),
            ]),
        }
    }

    fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let kind = string_field(value, "kind")?;
        let id = string_field(value, "id")?;
        match kind.as_str() {
            "Record" => Ok(JournalKind::Record(ExperimentId::new(id)?)),
            "Preregistration" => Ok(JournalKind::Preregistration(PreRegistrationId::new(id)?)),
            "Mechanism" => Ok(JournalKind::Mechanism(MechanismId::new(id)?)),
            "Intervention" => Ok(JournalKind::Intervention(InterventionId::new(id)?)),
            other => Err(SchemaError::UnknownEnum {
                field: "journal entry kind",
                value: other.to_string(),
            }),
        }
    }
}

/// One link in the append journal.
#[derive(Clone, Debug, PartialEq)]
pub struct JournalEntry {
    /// The position in the journal, starting at zero.
    pub sequence: u64,
    /// The item this entry appends.
    pub item: JournalKind,
    /// The content address of that item.
    pub content_digest: ArtifactDigest,
    /// The `entry_digest` of the previous entry; `None` for the first.
    pub previous: Option<ArtifactDigest>,
    /// The digest of this entry's own canonical encoding.
    pub entry_digest: ArtifactDigest,
}

impl JournalEntry {
    fn new(
        sequence: u64,
        item: JournalKind,
        content_digest: ArtifactDigest,
        previous: Option<ArtifactDigest>,
    ) -> Self {
        let mut entry = Self {
            sequence,
            item,
            content_digest,
            previous,
            entry_digest: ArtifactDigest::of_bytes(b""),
        };
        entry.entry_digest = journal_entry_digest(&entry);
        entry
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("sequence", Json::Num(self.sequence as f64)),
            ("item", self.item.to_json()),
            ("content_digest", self.content_digest.to_json()),
            (
                "previous",
                match &self.previous {
                    Some(previous) => previous.to_json(),
                    None => Json::Null,
                },
            ),
            ("entry_digest", self.entry_digest.to_json()),
        ])
    }

    /// Decode from a JSON object, verifying the entry's own digest.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        let sequence = match field(value, "sequence")? {
            Json::Num(number) if number.is_finite() && *number >= 0.0 && number.fract() == 0.0 => {
                *number as u64
            }
            _ => {
                return Err(SchemaError::BadJson(
                    "journal sequence must be a non-negative integer".into(),
                ))
            }
        };
        let item = JournalKind::from_json(field(value, "item")?)?;
        let content_digest = ArtifactDigest::from_json(field(value, "content_digest")?)?;
        let previous = match optional_field(value, "previous") {
            Some(previous) => Some(ArtifactDigest::from_json(previous)?),
            None => None,
        };
        let entry_digest = ArtifactDigest::from_json(field(value, "entry_digest")?)?;
        let entry = Self {
            sequence,
            item,
            content_digest,
            previous,
            entry_digest,
        };
        if journal_entry_digest(&entry) != entry.entry_digest {
            return Err(SchemaError::BadJson(
                "journal entry digest does not match its canonical encoding".into(),
            ));
        }
        Ok(entry)
    }
}

/// An externally anchored checkpoint.
///
/// A hash chain proves only internal consistency: it detects a change, but it
/// cannot prove that the chain was not rebuilt from scratch. This checkpoint
/// records the digest of the journal head together with an anchor that lives
/// outside this store — a sealed Git commit or a signed manifest digest. This
/// store can verify that `journal_digest` equals its own head; it **cannot**
/// verify that `anchor` is genuine, and it never claims to. Authenticity is the
/// property of the external anchor, not of the hash chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// The `entry_digest` of the journal head this checkpoint seals.
    pub journal_digest: ArtifactDigest,
    /// Where the external anchor lives, for example `git:commit:<sha>`.
    pub anchor: String,
    /// The digest of the sealed commit or manifest.
    pub anchor_digest: ArtifactDigest,
}

impl Checkpoint {
    /// Build a checkpoint, refusing an empty anchor.
    pub fn new(
        journal_digest: ArtifactDigest,
        anchor: impl Into<String>,
        anchor_digest: ArtifactDigest,
    ) -> Result<Self, SchemaError> {
        let checkpoint = Self {
            journal_digest,
            anchor: anchor.into(),
            anchor_digest,
        };
        checkpoint.validate()?;
        Ok(checkpoint)
    }

    /// Re-check the anchor invariant.
    pub fn validate(&self) -> Result<(), SchemaError> {
        if self.anchor.trim().is_empty() {
            return Err(SchemaError::EmptyField("checkpoint anchor"));
        }
        Ok(())
    }

    /// Encode as a JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            ("journal_digest", self.journal_digest.to_json()),
            ("anchor", Json::Str(self.anchor.clone())),
            ("anchor_digest", self.anchor_digest.to_json()),
        ])
    }

    /// Decode from a JSON object.
    pub fn from_json(value: &Json) -> Result<Self, SchemaError> {
        Self::new(
            ArtifactDigest::from_json(field(value, "journal_digest")?)?,
            string_field(value, "anchor")?,
            ArtifactDigest::from_json(field(value, "anchor_digest")?)?,
        )
    }
}

/// A record together with its content address.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredRecord {
    pub(crate) digest: ArtifactDigest,
    pub(crate) record: ExperimentRecord,
}

/// A pre-registration together with its content address.
#[derive(Clone, Debug, PartialEq)]
struct StoredPreregistration {
    digest: ArtifactDigest,
    preregistration: PreRegistration,
}

/// A mechanism together with its content address.
#[derive(Clone, Debug, PartialEq)]
struct StoredMechanism {
    digest: ArtifactDigest,
    mechanism: Mechanism,
}

/// An intervention together with its content address.
#[derive(Clone, Debug, PartialEq)]
struct StoredIntervention {
    digest: ArtifactDigest,
    intervention: Intervention,
}

/// An append-only, content-addressed collection of experiment records.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EvidenceStore {
    pub(crate) records: Vec<StoredRecord>,
    pub(crate) by_id: BTreeMap<ExperimentId, usize>,
    pub(crate) journal: Vec<JournalEntry>,
    preregistrations: Vec<StoredPreregistration>,
    by_preregistration: BTreeMap<PreRegistrationId, usize>,
    mechanisms: Vec<StoredMechanism>,
    by_mechanism: BTreeMap<MechanismId, usize>,
    interventions: Vec<StoredIntervention>,
    by_intervention: BTreeMap<InterventionId, usize>,
    checkpoint: Option<Checkpoint>,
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
        self.ensure_unique_observations(&record)?;
        if let Chronology::Preregistered(pre_registration) = &record.chronology {
            if !self.by_preregistration.contains_key(pre_registration) {
                return Err(StoreError::UnknownPreregistration(
                    pre_registration.to_string(),
                ));
            }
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
        let sequence = self.journal.len() as u64;
        let previous_entry = self.journal.last().map(|entry| entry.entry_digest.clone());
        let entry = JournalEntry::new(
            sequence,
            JournalKind::Record(record.id.clone()),
            digest.clone(),
            previous_entry,
        );
        let index = self.records.len();
        self.by_id.insert(record.id.clone(), index);
        self.records.push(StoredRecord {
            digest: digest.clone(),
            record,
        });
        self.journal.push(entry);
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

    /// Commit a pre-registration before any outcome that references it.
    ///
    /// The returned digest is the SHA-256 of the pre-registration's canonical
    /// JSON. A `Preregistered` outcome must name a pre-registration that was
    /// appended earlier; this is what makes the chronology check meaningful.
    pub fn append_preregistration(
        &mut self,
        preregistration: PreRegistration,
    ) -> Result<ArtifactDigest, StoreError> {
        preregistration.validate()?;
        if self.by_preregistration.contains_key(&preregistration.id) {
            return Err(StoreError::DuplicatePreregistration(
                preregistration.id.to_string(),
            ));
        }
        let digest = preregistration_content_digest(&preregistration);
        let sequence = self.journal.len() as u64;
        let previous_entry = self.journal.last().map(|entry| entry.entry_digest.clone());
        let entry = JournalEntry::new(
            sequence,
            JournalKind::Preregistration(preregistration.id.clone()),
            digest.clone(),
            previous_entry,
        );
        let index = self.preregistrations.len();
        self.by_preregistration
            .insert(preregistration.id.clone(), index);
        self.preregistrations.push(StoredPreregistration {
            digest: digest.clone(),
            preregistration,
        });
        self.journal.push(entry);
        Ok(digest)
    }

    /// Fetch a record by identity.
    pub fn get(&self, id: &ExperimentId) -> Option<&ExperimentRecord> {
        self.by_id.get(id).map(|index| &self.records[*index].record)
    }

    /// Fetch a pre-registration by identity.
    pub fn get_preregistration(&self, id: &PreRegistrationId) -> Option<&PreRegistration> {
        self.by_preregistration
            .get(id)
            .map(|index| &self.preregistrations[*index].preregistration)
    }

    /// Append a mechanism and its applicability.
    ///
    /// A mechanism's identity is its name, so appending the same mechanism twice
    /// is refused. The returned digest is the SHA-256 of the mechanism's
    /// canonical JSON.
    pub fn append_mechanism(&mut self, mechanism: Mechanism) -> Result<ArtifactDigest, StoreError> {
        mechanism.validate()?;
        let id = mechanism.id()?;
        if self.by_mechanism.contains_key(&id) {
            return Err(StoreError::DuplicateMechanism(id.to_string()));
        }
        let digest = mechanism_content_digest(&mechanism);
        let sequence = self.journal.len() as u64;
        let previous_entry = self.journal.last().map(|entry| entry.entry_digest.clone());
        let entry = JournalEntry::new(
            sequence,
            JournalKind::Mechanism(id.clone()),
            digest.clone(),
            previous_entry,
        );
        let index = self.mechanisms.len();
        self.by_mechanism.insert(id, index);
        self.mechanisms.push(StoredMechanism {
            digest: digest.clone(),
            mechanism,
        });
        self.journal.push(entry);
        Ok(digest)
    }

    /// Fetch a mechanism by identity (its name).
    pub fn mechanism(&self, id: &MechanismId) -> Option<&Mechanism> {
        self.by_mechanism
            .get(id)
            .map(|index| &self.mechanisms[*index].mechanism)
    }

    /// Every mechanism, in append order.
    pub fn mechanisms(&self) -> impl Iterator<Item = &Mechanism> {
        self.mechanisms.iter().map(|stored| &stored.mechanism)
    }

    /// Append a proposed replacement, enforcing the intervention precondition.
    ///
    /// The target observation must already be stored, exact, and **strictly
    /// positive**; the claimed saving must be positive and no larger than the
    /// measured cost. This is the rule that the first prospective Episteme
    /// evaluation produced, made a refusal rather than a convention: an
    /// optimisation whose target costs nothing in this architecture is not
    /// representable.
    pub fn append_intervention(
        &mut self,
        intervention: Intervention,
    ) -> Result<ArtifactDigest, StoreError> {
        intervention.validate()?;
        if self.by_intervention.contains_key(&intervention.id) {
            return Err(StoreError::DuplicateIntervention(
                intervention.id.to_string(),
            ));
        }
        let target = self.observation(&intervention.target).ok_or_else(|| {
            StoreError::InterventionTargetUnknown(intervention.target.to_string())
        })?;
        let cost = match &target.value {
            ObservationValue::Quantity(quantity) => quantity,
            ObservationValue::Text(_) => {
                return Err(StoreError::InterventionTargetNotQuantity(
                    intervention.target.to_string(),
                ))
            }
        };
        let Some((cost_num, cost_den)) = cost.exact_rational() else {
            return Err(StoreError::InterventionTargetNotQuantity(
                intervention.target.to_string(),
            ));
        };
        if cost_num <= 0 {
            return Err(StoreError::InterventionTargetZero(
                intervention.target.to_string(),
            ));
        }
        let (save_num, save_den) = intervention
            .expected_saving
            .exact_rational()
            .expect("validate refused a non-exact saving");
        if save_num.saturating_mul(cost_den) > cost_num.saturating_mul(save_den) {
            return Err(StoreError::InterventionSavingExceedsCost {
                saving: format!("{:?}", intervention.expected_saving),
                cost: format!("{cost:?}"),
            });
        }
        let digest = intervention_content_digest(&intervention);
        let sequence = self.journal.len() as u64;
        let previous_entry = self.journal.last().map(|entry| entry.entry_digest.clone());
        let entry = JournalEntry::new(
            sequence,
            JournalKind::Intervention(intervention.id.clone()),
            digest.clone(),
            previous_entry,
        );
        let index = self.interventions.len();
        self.by_intervention.insert(intervention.id.clone(), index);
        self.interventions.push(StoredIntervention {
            digest: digest.clone(),
            intervention,
        });
        self.journal.push(entry);
        Ok(digest)
    }

    /// Fetch an intervention by identity.
    pub fn intervention(&self, id: &InterventionId) -> Option<&Intervention> {
        self.by_intervention
            .get(id)
            .map(|index| &self.interventions[*index].intervention)
    }

    /// Every intervention, in append order.
    pub fn interventions(&self) -> impl Iterator<Item = &Intervention> {
        self.interventions.iter().map(|stored| &stored.intervention)
    }

    /// Every pre-registration, in append order.
    pub fn preregistrations(&self) -> impl Iterator<Item = &PreRegistration> {
        self.preregistrations
            .iter()
            .map(|stored| &stored.preregistration)
    }

    /// Fetch an observation by identity, across every stored record.
    pub fn observation(&self, id: &ObservationId) -> Option<&Observation> {
        self.records
            .iter()
            .flat_map(|stored| stored.record.observations.iter())
            .find(|observation| &observation.id == id)
    }

    /// The content address of a stored record.
    pub fn content_address(&self, id: &ExperimentId) -> Option<&ArtifactDigest> {
        self.by_id.get(id).map(|index| &self.records[*index].digest)
    }

    /// All records, in append order.
    pub fn records(&self) -> impl Iterator<Item = &ExperimentRecord> {
        self.records.iter().map(|stored| &stored.record)
    }

    /// The append journal.
    pub fn journal(&self) -> &[JournalEntry] {
        &self.journal
    }

    /// The digest of the journal head, or the genesis digest when the journal is
    /// empty.
    pub fn journal_head(&self) -> ArtifactDigest {
        self.journal
            .last()
            .map(|entry| entry.entry_digest.clone())
            .unwrap_or_else(journal_genesis_digest)
    }

    /// The external checkpoint, when one has been set.
    pub fn checkpoint(&self) -> Option<&Checkpoint> {
        self.checkpoint.as_ref()
    }

    /// Attach an external checkpoint, refusing one that does not bind this
    /// journal head.
    pub fn set_checkpoint(&mut self, checkpoint: Checkpoint) -> Result<(), StoreError> {
        checkpoint.validate()?;
        let head = self.journal_head();
        if checkpoint.journal_digest != head {
            return Err(StoreError::CheckpointMismatch {
                anchored: checkpoint.journal_digest.to_string(),
                actual: head.to_string(),
            });
        }
        self.checkpoint = Some(checkpoint);
        Ok(())
    }

    /// The number of stored records.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether the store is empty.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Recompute a derived observation from its identified inputs.
    ///
    /// Only [`DerivationOp::Difference`], [`Sum`](DerivationOp::Sum),
    /// [`Product`](DerivationOp::Product), [`Ratio`](DerivationOp::Ratio) and
    /// [`RatioOfDifference`](DerivationOp::RatioOfDifference) are recalculable.
    /// An [`External`](DerivationOp::External) derivation is refused with
    /// [`StoreError::NotRecalculable`], because the store has no inputs to check.
    ///
    /// Every input must be an exact [`Quantity`]; an approximate input is refused
    /// rather than silently rounded.
    pub fn recalculate(&self, id: &ObservationId) -> Result<Quantity, StoreError> {
        let observation = self
            .observation(id)
            .ok_or_else(|| StoreError::UnknownObservation(id.to_string()))?;
        let derivation = observation
            .derivation
            .as_ref()
            .ok_or_else(|| StoreError::NotDerived(id.to_string()))?;
        let mut inputs = Vec::with_capacity(derivation.inputs.len());
        for input in derivation.inputs.iter() {
            let source = self
                .observation(input)
                .ok_or_else(|| StoreError::UnknownObservation(input.to_string()))?;
            match &source.value {
                ObservationValue::Quantity(quantity) => {
                    quantity.validate()?;
                    if !quantity.is_exact() {
                        return Err(StoreError::ApproximateInput(input.to_string()));
                    }
                    inputs.push(quantity.clone());
                }
                ObservationValue::Text(_) => {
                    return Err(StoreError::NotAQuantity(input.to_string()))
                }
            }
        }
        recalculate_derivation(derivation.operation, &inputs)
    }

    /// Check a derived observation's recorded value against its inputs.
    pub fn verify_derivation(&self, id: &ObservationId) -> Result<(), StoreError> {
        let observation = self
            .observation(id)
            .ok_or_else(|| StoreError::UnknownObservation(id.to_string()))?;
        let recorded = match &observation.value {
            ObservationValue::Quantity(quantity) => quantity.clone(),
            ObservationValue::Text(_) => return Err(StoreError::NotAQuantity(id.to_string())),
        };
        let recomputed = self.recalculate(id)?;
        if recorded.exact_rational().is_some()
            && recorded.exact_rational() == recomputed.exact_rational()
        {
            Ok(())
        } else {
            Err(StoreError::DerivationMismatch {
                id: id.to_string(),
                recorded: format!("{recorded:?}"),
                recomputed: format!("{recomputed:?}"),
            })
        }
    }

    /// Encode the archive as a canonical JSON object.
    pub fn to_json(&self) -> Json {
        json_object(vec![
            (
                "schema_version",
                Json::Num(f64::from(EVIDENCE_SCHEMA_VERSION)),
            ),
            (
                "encoding_version",
                Json::Num(f64::from(EVIDENCE_ENCODING_VERSION)),
            ),
            (
                "preregistrations",
                Json::Arr(
                    self.preregistrations
                        .iter()
                        .map(stored_preregistration_json)
                        .collect(),
                ),
            ),
            (
                "mechanisms",
                Json::Arr(self.mechanisms.iter().map(stored_mechanism_json).collect()),
            ),
            (
                "interventions",
                Json::Arr(
                    self.interventions
                        .iter()
                        .map(stored_intervention_json)
                        .collect(),
                ),
            ),
            (
                "records",
                Json::Arr(self.records.iter().map(stored_record_json).collect()),
            ),
            (
                "journal",
                Json::Arr(self.journal.iter().map(JournalEntry::to_json).collect()),
            ),
            (
                "checkpoint",
                match &self.checkpoint {
                    Some(checkpoint) => checkpoint.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }

    /// Decode an archive, verifying every digest, the journal chain and the
    /// checkpoint.
    ///
    /// A record whose stored digest does not match its canonical encoding is
    /// refused; so is a journal whose links do not chain, and a checkpoint that
    /// does not bind the journal head.
    pub fn from_json(value: &Json) -> Result<Self, StoreError> {
        let schema_version = version_field(value, "schema_version")?;
        if schema_version != EVIDENCE_SCHEMA_VERSION {
            return Err(StoreError::UnsupportedSchemaVersion {
                found: schema_version,
                expected: EVIDENCE_SCHEMA_VERSION,
            });
        }
        let encoding_version = version_field(value, "encoding_version")?;
        if encoding_version != EVIDENCE_ENCODING_VERSION {
            return Err(StoreError::UnsupportedEncodingVersion {
                found: encoding_version,
                expected: EVIDENCE_ENCODING_VERSION,
            });
        }

        let mut records = BTreeMap::new();
        for item in array_field(value, "records")? {
            let stored = ArtifactDigest::from_json(field(item, "digest")?)?;
            let record = ExperimentRecord::from_json(field(item, "record")?)?;
            let computed = record_content_digest(&record);
            if computed != stored {
                return Err(StoreError::DigestMismatch {
                    stored: stored.to_string(),
                    computed: computed.to_string(),
                });
            }
            let id = record.id.clone();
            if records.insert(id.clone(), (stored, record)).is_some() {
                return Err(StoreError::DuplicateId(id.to_string()));
            }
        }

        let mut preregistrations = BTreeMap::new();
        for item in array_field(value, "preregistrations")? {
            let stored = ArtifactDigest::from_json(field(item, "digest")?)?;
            let preregistration = PreRegistration::from_json(field(item, "preregistration")?)?;
            let computed = preregistration_content_digest(&preregistration);
            if computed != stored {
                return Err(StoreError::DigestMismatch {
                    stored: stored.to_string(),
                    computed: computed.to_string(),
                });
            }
            let id = preregistration.id.clone();
            if preregistrations
                .insert(id.clone(), (stored, preregistration))
                .is_some()
            {
                return Err(StoreError::DuplicatePreregistration(id.to_string()));
            }
        }

        let mut mechanisms = BTreeMap::new();
        if let Some(items) = optional_field(value, "mechanisms") {
            for item in items.as_array().ok_or_else(|| {
                StoreError::Schema(SchemaError::BadJson(
                    "field \"mechanisms\" must be an array".into(),
                ))
            })? {
                let stored = ArtifactDigest::from_json(field(item, "digest")?)?;
                let mechanism = Mechanism::from_json(field(item, "mechanism")?)?;
                let computed = mechanism_content_digest(&mechanism);
                if computed != stored {
                    return Err(StoreError::DigestMismatch {
                        stored: stored.to_string(),
                        computed: computed.to_string(),
                    });
                }
                let id = mechanism.id()?;
                if mechanisms.insert(id.clone(), (stored, mechanism)).is_some() {
                    return Err(StoreError::DuplicateMechanism(id.to_string()));
                }
            }
        }

        let mut interventions = BTreeMap::new();
        if let Some(items) = optional_field(value, "interventions") {
            for item in items.as_array().ok_or_else(|| {
                StoreError::Schema(SchemaError::BadJson(
                    "field \"interventions\" must be an array".into(),
                ))
            })? {
                let stored = ArtifactDigest::from_json(field(item, "digest")?)?;
                let intervention = Intervention::from_json(field(item, "intervention")?)?;
                let computed = intervention_content_digest(&intervention);
                if computed != stored {
                    return Err(StoreError::DigestMismatch {
                        stored: stored.to_string(),
                        computed: computed.to_string(),
                    });
                }
                let id = intervention.id.clone();
                if interventions
                    .insert(id.clone(), (stored, intervention))
                    .is_some()
                {
                    return Err(StoreError::DuplicateIntervention(id.to_string()));
                }
            }
        }

        let mut journal = Vec::new();
        let mut previous = None;
        for (index, item) in array_field(value, "journal")?.iter().enumerate() {
            let entry = JournalEntry::from_json(item)?;
            if entry.sequence != index as u64 || entry.previous != previous {
                return Err(StoreError::JournalMismatch {
                    sequence: index as u64,
                });
            }
            previous = Some(entry.entry_digest.clone());
            journal.push(entry);
        }

        let checkpoint = match optional_field(value, "checkpoint") {
            Some(checkpoint) => Some(Checkpoint::from_json(checkpoint)?),
            None => None,
        };

        let mut store = Self::new();
        for entry in &journal {
            match &entry.item {
                JournalKind::Record(id) => {
                    let (stored_digest, record) = records
                        .remove(id)
                        .ok_or_else(|| StoreError::JournalDangling(id.to_string()))?;
                    if stored_digest != entry.content_digest {
                        return Err(StoreError::DigestMismatch {
                            stored: stored_digest.to_string(),
                            computed: entry.content_digest.to_string(),
                        });
                    }
                    store.append(record)?;
                }
                JournalKind::Preregistration(id) => {
                    let (stored_digest, preregistration) = preregistrations
                        .remove(id)
                        .ok_or_else(|| StoreError::JournalDangling(id.to_string()))?;
                    if stored_digest != entry.content_digest {
                        return Err(StoreError::DigestMismatch {
                            stored: stored_digest.to_string(),
                            computed: entry.content_digest.to_string(),
                        });
                    }
                    store.append_preregistration(preregistration)?;
                }
                JournalKind::Mechanism(id) => {
                    let (stored_digest, mechanism) = mechanisms
                        .remove(id)
                        .ok_or_else(|| StoreError::JournalDangling(id.to_string()))?;
                    if stored_digest != entry.content_digest {
                        return Err(StoreError::DigestMismatch {
                            stored: stored_digest.to_string(),
                            computed: entry.content_digest.to_string(),
                        });
                    }
                    store.append_mechanism(mechanism)?;
                }
                JournalKind::Intervention(id) => {
                    let (stored_digest, intervention) = interventions
                        .remove(id)
                        .ok_or_else(|| StoreError::JournalDangling(id.to_string()))?;
                    if stored_digest != entry.content_digest {
                        return Err(StoreError::DigestMismatch {
                            stored: stored_digest.to_string(),
                            computed: entry.content_digest.to_string(),
                        });
                    }
                    store.append_intervention(intervention)?;
                }
            }
        }

        if store.journal != journal {
            let at = store
                .journal
                .iter()
                .zip(journal.iter())
                .position(|(rebuilt, stored)| rebuilt != stored)
                .unwrap_or_else(|| store.journal.len().min(journal.len()));
            return Err(StoreError::JournalMismatch {
                sequence: at as u64,
            });
        }
        if let Some((id, _)) = records.into_iter().next() {
            return Err(StoreError::UnjournaledItem(id.to_string()));
        }
        if let Some((id, _)) = preregistrations.into_iter().next() {
            return Err(StoreError::UnjournaledItem(id.to_string()));
        }
        if let Some((id, _)) = mechanisms.into_iter().next() {
            return Err(StoreError::UnjournaledItem(id.to_string()));
        }
        if let Some((id, _)) = interventions.into_iter().next() {
            return Err(StoreError::UnjournaledItem(id.to_string()));
        }

        if let Some(checkpoint) = &checkpoint {
            let head = store.journal_head();
            if checkpoint.journal_digest != head {
                return Err(StoreError::CheckpointMismatch {
                    anchored: checkpoint.journal_digest.to_string(),
                    actual: head.to_string(),
                });
            }
        }
        store.checkpoint = checkpoint;
        Ok(store)
    }

    fn ensure_unique_observations(&self, record: &ExperimentRecord) -> Result<(), StoreError> {
        let mut seen = BTreeSet::new();
        for observation in &record.observations {
            if !seen.insert(&observation.id) || self.observation(&observation.id).is_some() {
                return Err(StoreError::DuplicateObservationId(
                    observation.id.to_string(),
                ));
            }
        }
        Ok(())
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

/// The digest of an empty journal. It is the `previous` link a checkpoint would
/// seal for an empty store.
pub fn journal_genesis_digest() -> ArtifactDigest {
    ArtifactDigest::of_bytes(b"tekmerion:episteme:journal:genesis:v1")
}

/// The canonical content address of a record.
pub(crate) fn record_content_digest(record: &ExperimentRecord) -> ArtifactDigest {
    ArtifactDigest::of_bytes(encode(&record.to_json()).as_bytes())
}

/// The canonical content address of a mechanism record.
pub(crate) fn mechanism_content_digest(mechanism: &Mechanism) -> ArtifactDigest {
    ArtifactDigest::of_bytes(encode(&mechanism.to_json()).as_bytes())
}

/// The canonical content address of an intervention.
pub(crate) fn intervention_content_digest(intervention: &Intervention) -> ArtifactDigest {
    ArtifactDigest::of_bytes(encode(&intervention.to_json()).as_bytes())
}

/// The canonical content address of a pre-registration.
fn preregistration_content_digest(preregistration: &PreRegistration) -> ArtifactDigest {
    ArtifactDigest::of_bytes(encode(&preregistration.to_json()).as_bytes())
}

fn journal_entry_content_json(entry: &JournalEntry) -> Json {
    json_object(vec![
        ("sequence", Json::Num(entry.sequence as f64)),
        ("item", entry.item.to_json()),
        ("content_digest", entry.content_digest.to_json()),
        (
            "previous",
            match &entry.previous {
                Some(previous) => previous.to_json(),
                None => Json::Null,
            },
        ),
    ])
}

fn journal_entry_digest(entry: &JournalEntry) -> ArtifactDigest {
    ArtifactDigest::of_bytes(encode(&journal_entry_content_json(entry)).as_bytes())
}

fn stored_record_json(stored: &StoredRecord) -> Json {
    json_object(vec![
        ("digest", stored.digest.to_json()),
        ("record", stored.record.to_json()),
    ])
}

fn stored_preregistration_json(stored: &StoredPreregistration) -> Json {
    json_object(vec![
        ("digest", stored.digest.to_json()),
        ("preregistration", stored.preregistration.to_json()),
    ])
}

fn stored_mechanism_json(stored: &StoredMechanism) -> Json {
    json_object(vec![
        ("digest", stored.digest.to_json()),
        ("mechanism", stored.mechanism.to_json()),
    ])
}

fn stored_intervention_json(stored: &StoredIntervention) -> Json {
    json_object(vec![
        ("digest", stored.digest.to_json()),
        ("intervention", stored.intervention.to_json()),
    ])
}

fn version_field(value: &Json, key: &str) -> Result<u32, StoreError> {
    match field(value, key)? {
        Json::Num(number)
            if number.is_finite()
                && *number >= 0.0
                && *number <= f64::from(u32::MAX)
                && number.fract() == 0.0 =>
        {
            Ok(*number as u32)
        }
        _ => Err(StoreError::Schema(SchemaError::BadJson(format!(
            "field {key:?} must be a non-negative integer"
        )))),
    }
}

fn recalculate_derivation(
    operation: DerivationOp,
    inputs: &[Quantity],
) -> Result<Quantity, StoreError> {
    let exact = |expected: usize, inputs: &[Quantity]| -> Result<(), StoreError> {
        if inputs.len() == expected {
            Ok(())
        } else {
            Err(StoreError::DerivationArity {
                operation: operation.as_str(),
                expected: match expected {
                    2 => "exactly 2",
                    3 => "exactly 3",
                    _ => "a fixed number of",
                },
                found: inputs.len(),
            })
        }
    };
    let at_least_two = |inputs: &[Quantity]| -> Result<(), StoreError> {
        if inputs.len() >= 2 {
            Ok(())
        } else {
            Err(StoreError::DerivationArity {
                operation: operation.as_str(),
                expected: "at least 2",
                found: inputs.len(),
            })
        }
    };
    match operation {
        DerivationOp::Difference => {
            exact(2, inputs)?;
            Quantity::difference(&inputs[0], &inputs[1]).map_err(StoreError::Schema)
        }
        DerivationOp::Sum => {
            at_least_two(inputs)?;
            Quantity::sum(inputs).map_err(StoreError::Schema)
        }
        DerivationOp::Product => {
            at_least_two(inputs)?;
            Quantity::product(inputs).map_err(StoreError::Schema)
        }
        DerivationOp::Ratio => {
            exact(2, inputs)?;
            Quantity::ratio_of(&inputs[0], &inputs[1]).map_err(StoreError::Schema)
        }
        DerivationOp::RatioOfDifference => {
            exact(3, inputs)?;
            Quantity::ratio_of_difference(&inputs[0], &inputs[1], &inputs[2])
                .map_err(StoreError::Schema)
        }
        DerivationOp::External => Err(StoreError::NotRecalculable(operation.as_str())),
    }
}
