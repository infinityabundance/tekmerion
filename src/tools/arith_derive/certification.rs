//! Discovery versus certification (T11.60.7.1).
//!
//! A relation produced by a discovery search is a *claim*, not a discovery.  The
//! label a construction site attaches is always a [`CertificationLevel::DerivedCandidate`].
//! Only a [`CertificationLevel::CertifiedDerivation`] (the derivation was
//! replayed by a checker) or a [`CertificationLevel::AdmittedTheorem`] (the
//! theorem was admitted into the trusted base) may contribute to the
//! certified-discovery and accepted-proof metrics.  A candidate alone never does.
//!
//! [`DiscoveryLabel`] is deliberately opaque: its only publicly constructible
//! value is [`DiscoveryLabel::derived_candidate`].  Raising it requires a
//! [`CertificationWitness`] or an [`AdmissionWitness`], and those are minted only
//! by the checking and admission paths (`pub(crate)`).  Merely constructing a
//! label is therefore not proof of discovery.

/// How far a discovery relation has actually been certified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CertificationLevel {
    /// A relation proposed at a construction site.  It has not been replayed or
    /// admitted, so it is not evidence of a discovery.
    DerivedCandidate,
    /// The derivation was replayed by an exact checker (or by the kernel) and
    /// reproduces the stated relation.  This counts as a certified discovery.
    CertifiedDerivation,
    /// The theorem was admitted into the trusted base on a decision record.
    /// This counts as a certified discovery and as an accepted proof.
    AdmittedTheorem,
}

impl CertificationLevel {
    /// Stable lowercase token for receipts and ledgers.
    pub const fn token(self) -> &'static str {
        match self {
            CertificationLevel::DerivedCandidate => "derived-candidate",
            CertificationLevel::CertifiedDerivation => "certified-derivation",
            CertificationLevel::AdmittedTheorem => "admitted-theorem",
        }
    }

    /// Inverse of [`CertificationLevel::token`]; `None` for an unknown token.
    pub fn from_token(token: &str) -> Option<CertificationLevel> {
        match token {
            "derived-candidate" => Some(CertificationLevel::DerivedCandidate),
            "certified-derivation" => Some(CertificationLevel::CertifiedDerivation),
            "admitted-theorem" => Some(CertificationLevel::AdmittedTheorem),
            _ => None,
        }
    }

    /// A monotone rank, so a reader can ask whether one level is at least
    /// another without matching every variant.
    pub const fn rank(self) -> u8 {
        match self {
            CertificationLevel::DerivedCandidate => 0,
            CertificationLevel::CertifiedDerivation => 1,
            CertificationLevel::AdmittedTheorem => 2,
        }
    }

    /// Whether this level may contribute to the **certified-discovery** metric.
    ///
    /// Only a certified derivation or an admitted theorem counts.  A bare
    /// derived candidate does not, however it was labelled.
    pub const fn counts_as_certified_discovery(self) -> bool {
        matches!(
            self,
            CertificationLevel::CertifiedDerivation | CertificationLevel::AdmittedTheorem
        )
    }

    /// Whether this level may contribute to the **accepted-proof** metric.
    ///
    /// The same rule as [`CertificationLevel::counts_as_certified_discovery`]:
    /// a candidate is not an accepted proof.
    pub const fn counts_as_accepted_proof(self) -> bool {
        self.counts_as_certified_discovery()
    }

    /// True iff this level is at least `other`.
    pub const fn at_least(self, other: CertificationLevel) -> bool {
        self.rank() >= other.rank()
    }
}

/// The label a producer attaches to the relation it derived.
///
/// The level is private so that a hand-constructed label is always a
/// [`CertificationLevel::DerivedCandidate`].  Certification and admission are
/// transitions that consume a witness minted by the checking or admission path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscoveryLabel {
    level: CertificationLevel,
}

impl DiscoveryLabel {
    /// The only publicly constructible label: a derived candidate.
    pub const fn derived_candidate() -> DiscoveryLabel {
        DiscoveryLabel {
            level: CertificationLevel::DerivedCandidate,
        }
    }

    /// The recorded level.
    pub const fn level(self) -> CertificationLevel {
        self.level
    }

    /// Whether this label may contribute to the certified-discovery metric.
    pub const fn counts_as_certified_discovery(self) -> bool {
        self.level.counts_as_certified_discovery()
    }

    /// Whether this label may contribute to the accepted-proof metric.
    pub const fn counts_as_accepted_proof(self) -> bool {
        self.level.counts_as_accepted_proof()
    }

    /// Raise a candidate to a certified derivation against a witness minted by
    /// a successful replay.  Without the witness there is no certified level.
    pub const fn certified_derivation(self, _witness: CertificationWitness) -> DiscoveryLabel {
        DiscoveryLabel {
            level: CertificationLevel::CertifiedDerivation,
        }
    }

    /// Raise a candidate to an admitted theorem against a witness minted by the
    /// trusted-base admission path.
    pub const fn admitted_theorem(self, _witness: AdmissionWitness) -> DiscoveryLabel {
        DiscoveryLabel {
            level: CertificationLevel::AdmittedTheorem,
        }
    }
}

/// Evidence that a derivation passed an exact replay.
///
/// The field is private and the constructor is `pub(crate)`, so the only way a
/// caller outside this crate can obtain one is through a checking path such as
/// [`super::check::EliminationCertificate::certify`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CertificationWitness {
    _minted: (),
}

impl CertificationWitness {
    /// Mint a witness.  Only the checking paths in this crate may call this.
    pub(crate) const fn mint() -> CertificationWitness {
        CertificationWitness { _minted: () }
    }
}

/// Evidence that a theorem was admitted into the trusted base on a decision
/// record.  No public path mints one in this task; admission is a reviewed
/// decision, never something a caller can assert by constructing a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionWitness {
    _minted: (),
}

impl AdmissionWitness {
    /// Mint an admission witness.  Only the trusted-base admission path may call
    /// this.  Reserved for that path until a decision record exists, so the
    /// unused-constructor lint is silenced deliberately rather than by making it
    /// public.
    #[allow(dead_code)]
    pub(crate) const fn mint() -> AdmissionWitness {
        AdmissionWitness { _minted: () }
    }
}

/// Count the records that contribute to the **certified-discovery** metric.
///
/// A `DerivedCandidate` is skipped; only certified derivations and admitted
/// theorems are counted.  Feed it the recorded levels, never the labels
/// themselves.
pub fn certified_discovery_count(levels: impl IntoIterator<Item = CertificationLevel>) -> usize {
    levels
        .into_iter()
        .filter(|level| level.counts_as_certified_discovery())
        .count()
}

/// Count the records that contribute to the **accepted-proof** metric.
pub fn accepted_proof_count(levels: impl IntoIterator<Item = CertificationLevel>) -> usize {
    levels
        .into_iter()
        .filter(|level| level.counts_as_accepted_proof())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_publicly_constructed_label_is_only_a_candidate() {
        let label = DiscoveryLabel::derived_candidate();
        assert_eq!(label.level(), CertificationLevel::DerivedCandidate);
        assert!(!label.counts_as_certified_discovery());
        assert!(!label.counts_as_accepted_proof());
    }

    #[test]
    fn a_certified_derivation_counts() {
        let label =
            DiscoveryLabel::derived_candidate().certified_derivation(CertificationWitness::mint());
        assert_eq!(label.level(), CertificationLevel::CertifiedDerivation);
        assert!(label.counts_as_certified_discovery());
        assert!(label.counts_as_accepted_proof());
    }

    #[test]
    fn an_admitted_theorem_counts() {
        let label = DiscoveryLabel::derived_candidate().admitted_theorem(AdmissionWitness::mint());
        assert_eq!(label.level(), CertificationLevel::AdmittedTheorem);
        assert!(label.counts_as_certified_discovery());
        assert!(label.counts_as_accepted_proof());
    }

    #[test]
    fn the_metrics_skip_candidates_and_count_certified_records() {
        let levels = [
            CertificationLevel::DerivedCandidate,
            CertificationLevel::CertifiedDerivation,
            CertificationLevel::DerivedCandidate,
            CertificationLevel::AdmittedTheorem,
        ];
        assert_eq!(certified_discovery_count(levels), 2);
        assert_eq!(accepted_proof_count(levels), 2);
    }

    #[test]
    fn candidate_is_below_certified_is_below_admitted() {
        assert!(CertificationLevel::DerivedCandidate.at_least(CertificationLevel::DerivedCandidate));
        assert!(
            !CertificationLevel::DerivedCandidate.at_least(CertificationLevel::CertifiedDerivation)
        );
        assert!(
            CertificationLevel::CertifiedDerivation.at_least(CertificationLevel::DerivedCandidate)
        );
        assert!(
            CertificationLevel::AdmittedTheorem.at_least(CertificationLevel::CertifiedDerivation)
        );
    }

    #[test]
    fn tokens_round_trip() {
        for level in [
            CertificationLevel::DerivedCandidate,
            CertificationLevel::CertifiedDerivation,
            CertificationLevel::AdmittedTheorem,
        ] {
            assert_eq!(CertificationLevel::from_token(level.token()), Some(level));
        }
        assert_eq!(CertificationLevel::from_token("discovered"), None);
    }
}
