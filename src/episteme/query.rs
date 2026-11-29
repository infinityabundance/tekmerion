//! Read-only queries over an [`EvidenceStore`].
//!
//! Queries never rewrite history: the original record stays retrievable after a
//! supersession.

use crate::episteme::chronology::Chronology;
use crate::episteme::evidence::{ArtifactDigest, ExperimentId, HypothesisId, PreRegistrationId};
use crate::episteme::experiment::{ExperimentRecord, ExperimentVerdict};
use crate::episteme::provenance::EvidenceStore;

impl EvidenceStore {
    /// The latest record in the `supersedes` chain that starts at `id`.
    ///
    /// `None` when `id` is not stored. If no record supersedes `id`, `id`'s own
    /// record is returned.
    pub fn latest(&self, id: &ExperimentId) -> Option<&ExperimentRecord> {
        let mut current = self.get(id)?;
        let mut steps = 0usize;
        loop {
            let next = self
                .records
                .iter()
                .find(|stored| stored.record.supersedes.as_ref() == Some(&current.id));
            match next {
                Some(stored) => current = &stored.record,
                None => return Some(current),
            }
            steps += 1;
            if steps > self.records.len() {
                return None;
            }
        }
    }

    /// Every record for a hypothesis, in append order.
    pub fn find_by_hypothesis(&self, hypothesis: &HypothesisId) -> Vec<&ExperimentRecord> {
        self.records
            .iter()
            .filter(|stored| &stored.record.hypothesis == hypothesis)
            .map(|stored| &stored.record)
            .collect()
    }

    /// Every record with a given verdict, in append order.
    pub fn find_by_verdict(&self, verdict: ExperimentVerdict) -> Vec<&ExperimentRecord> {
        self.records
            .iter()
            .filter(|stored| stored.record.verdict == verdict)
            .map(|stored| &stored.record)
            .collect()
    }

    /// Every record that carries an artifact, in append order.
    pub fn find_by_artifact(&self, artifact: &ArtifactDigest) -> Vec<&ExperimentRecord> {
        self.records
            .iter()
            .filter(|stored| stored.record.artifacts.iter().any(|item| item == artifact))
            .map(|stored| &stored.record)
            .collect()
    }

    /// Every outcome that names a given pre-registration, in append order.
    pub fn find_by_preregistration(
        &self,
        pre_registration: &PreRegistrationId,
    ) -> Vec<&ExperimentRecord> {
        self.records
            .iter()
            .filter(|stored| {
                stored
                    .record
                    .chronology
                    .pre_registration()
                    .map(|named| named == pre_registration)
                    .unwrap_or(false)
            })
            .map(|stored| &stored.record)
            .collect()
    }

    /// Every retrospective outcome, in append order.
    ///
    /// A retrospective record is representable, but it is visibly not a
    /// pre-registered one; this query is how callers keep them apart.
    pub fn find_retrospective(&self) -> Vec<&ExperimentRecord> {
        self.records
            .iter()
            .filter(|stored| matches!(stored.record.chronology, Chronology::Retrospective))
            .map(|stored| &stored.record)
            .collect()
    }
}
