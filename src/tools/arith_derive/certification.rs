//! Discovery versus certification, and the distinct certification dimensions
//! (T11.60.7.1, T11.61.1).
//!
//! A relation produced by a discovery search is a *claim*, not a discovery.  The
//! label a construction site attaches is always a [`CertificationLevel::DerivedCandidate`].
//! Only a [`CertificationLevel::CertifiedDerivation`] (an *algebraic* derivation
//! was replayed by a checker), a [`CertificationLevel::MachineSemanticCertified`]
//! (a machine-code correctness theorem was checked over the machine semantics)
//! or a [`CertificationLevel::AdmittedTheorem`] (the theorem was admitted into
//! the trusted base) may contribute to the certified-discovery metric.  A
//! candidate alone never does.
//!
//! **The dimensions are deliberately distinct (T11.61.1.2).**  An algebraic
//! elimination certificate replays a relation; it is *not* a machine-code
//! correctness theorem.  [`CertificationLevel::counts_as_accepted_proof`] is
//! therefore **not** an alias of
//! [`CertificationLevel::counts_as_certified_discovery`]: only a machine-semantic
//! certificate or an admitted theorem is an accepted proof.
//!
//! [`DiscoveryLabel`] is deliberately opaque: its publicly constructible
//! values are [`DiscoveryLabel::derived_candidate`] (unbound),
//! [`DiscoveryLabel::for_relation`] (bound to a relation digest) and, through
//! [`super::check::EliminationCertificate::candidate_label`], a candidate bound
//! to a whole certificate object.  Raising a label requires a
//! [`CertificationWitness`], a [`MachineSemanticWitness`] or an
//! [`AdmissionWitness`] minted by a checking or admission path (`pub(crate)`).
//! A witness is minted *from the object it actually checked* and carries the
//! relation digest, the context digest, the certificate digest and the checker
//! identity.  Promotion compares **every** digest the candidate claims, and the
//! promoted label retains all four, so a caller downstream cannot lose the
//! assumptions the check was made under (T11.62.6.1).

use super::expr::LinearEquation;
use crate::tools::sha256;

/// Stable identity of the checker that mints a [`CertificationWitness`].
///
/// It is recorded inside every witness, so a witness cannot be read as having
/// come from a different checker than the one that produced it.
pub const ELIMINATION_CHECKER_IDENTITY: &str =
    "arith_derive::check::EliminationCertificate::check/v1";

/// Stable identity reserved for a machine-semantic checker.  No such checker is
/// wired in this task; the constant documents the dimension so a later one
/// cannot silently reuse the algebraic checker's identity.
pub const MACHINE_SEMANTIC_CHECKER_IDENTITY: &str = "arith_derive::machine_semantics/v1(reserved)";

/// Stable identity reserved for the trusted-base admission path.  No decision
/// record exists in this task; the constant documents the dimension so an
/// admission cannot silently reuse a checker's identity.
pub const ADMISSION_RECORD_IDENTITY: &str = "arith_derive::trusted_base::admission/v1(reserved)";

/// How far a discovery relation has actually been certified, per dimension.
///
/// The four levels are the four distinct dimensions named by T11.61.1.2:
/// construction provenance, algebraic certification, machine-semantic
/// certification, and final theorem admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CertificationLevel {
    /// A relation proposed at a construction site.  It has not been replayed or
    /// admitted, so it is not evidence of a discovery.
    DerivedCandidate,
    /// The *algebraic* derivation was replayed by an exact checker (or by the
    /// kernel) and reproduces the stated relation.  This counts as a certified
    /// discovery.  It does **not** count as an accepted proof: an elimination
    /// certificate is not a machine-code correctness theorem.
    CertifiedDerivation,
    /// A machine-code correctness theorem was checked against the machine
    /// semantics.  This counts as a certified discovery and as an accepted
    /// proof.
    MachineSemanticCertified,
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
            CertificationLevel::MachineSemanticCertified => "machine-semantic-certified",
            CertificationLevel::AdmittedTheorem => "admitted-theorem",
        }
    }

    /// Inverse of [`CertificationLevel::token`]; `None` for an unknown token.
    pub fn from_token(token: &str) -> Option<CertificationLevel> {
        match token {
            "derived-candidate" => Some(CertificationLevel::DerivedCandidate),
            "certified-derivation" => Some(CertificationLevel::CertifiedDerivation),
            "machine-semantic-certified" => Some(CertificationLevel::MachineSemanticCertified),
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
            CertificationLevel::MachineSemanticCertified => 2,
            CertificationLevel::AdmittedTheorem => 3,
        }
    }

    /// Whether this level is at least `other`.
    pub const fn at_least(self, other: CertificationLevel) -> bool {
        self.rank() >= other.rank()
    }

    /// Construction provenance only: the relation was proposed by a producer.
    pub const fn counts_as_construction_provenance(self) -> bool {
        self.at_least(CertificationLevel::DerivedCandidate)
    }

    /// Whether this level includes an *algebraic* certification: the
    /// derivation was replayed exactly.  `CertifiedDerivation` is the first
    /// level that satisfies this; higher levels subsume it.
    pub const fn counts_as_algebraic_certification(self) -> bool {
        self.at_least(CertificationLevel::CertifiedDerivation)
    }

    /// Whether this level includes a *machine-semantic* certification: a
    /// machine-code correctness theorem was checked.  An algebraic elimination
    /// certificate does **not** satisfy this.
    pub const fn counts_as_machine_semantic_certification(self) -> bool {
        self.at_least(CertificationLevel::MachineSemanticCertified)
    }

    /// Whether this level may contribute to the **certified-discovery** metric.
    ///
    /// A certified discovery needs at least an algebraic replay.  A bare
    /// derived candidate does not count, however it was labelled.
    pub const fn counts_as_certified_discovery(self) -> bool {
        self.counts_as_algebraic_certification()
    }

    /// Whether this level may contribute to the **accepted-proof** metric.
    ///
    /// This is deliberately **not** the same rule as
    /// [`CertificationLevel::counts_as_certified_discovery`]: an algebraic
    /// elimination certificate is not a machine-code correctness theorem, so
    /// only a machine-semantic certificate or an admitted theorem is an
    /// accepted proof.
    pub const fn counts_as_accepted_proof(self) -> bool {
        self.counts_as_machine_semantic_certification()
    }
}

/// A canonical SHA-256 digest of a linear relation.
///
/// The encoding is order-independent (the canonical monomial map is a
/// `BTreeMap`) and is used to bind a checked witness to the relation it
/// actually verified.
pub fn relation_digest(relation: &LinearEquation) -> String {
    let mut text = String::from("tekmerion.relation.v1\n");
    for (monomial, coefficient) in relation.canonical_monomials() {
        text.push_str(&format!("{monomial:?}\u{1f}{coefficient:?}\n"));
    }
    sha256::hex(text.as_bytes())
}

/// A digest of a free-form, length-prefixed list of parts.
pub(crate) fn digest_parts(domain: &str, parts: &[String]) -> String {
    let mut text = String::from(domain);
    text.push('\n');
    for part in parts {
        text.push_str(&part.len().to_string());
        text.push(':');
        text.push_str(part);
        text.push('\n');
    }
    sha256::hex(text.as_bytes())
}

/// The label a producer attaches to the relation it derived.
///
/// The level is private so that a hand-constructed label is always a
/// [`CertificationLevel::DerivedCandidate`].  Certification and admission are
/// transitions that consume a witness minted by the checking or admission path.
/// A label may carry the digests of the object it names: always the relation,
/// and — when it was bound to a whole certificate — the context, the
/// certificate and the checker identity as well.  Promotion refuses a witness
/// that verified a different relation, context or certificate, and the promoted
/// label retains all four digests so the checked assumptions travel with it
/// (T11.62.6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryLabel {
    level: CertificationLevel,
    relation_digest: Option<String>,
    context_digest: Option<String>,
    certificate_digest: Option<String>,
    checker_identity: Option<&'static str>,
}

impl DiscoveryLabel {
    /// The only publicly constructible unbound label: a derived candidate.
    ///
    /// It names no relation, so no witness can promote it; use
    /// [`DiscoveryLabel::for_relation`] when a checker is expected to certify
    /// the relation.
    pub const fn derived_candidate() -> DiscoveryLabel {
        DiscoveryLabel {
            level: CertificationLevel::DerivedCandidate,
            relation_digest: None,
            context_digest: None,
            certificate_digest: None,
            checker_identity: None,
        }
    }

    /// A derived candidate bound to the canonical digest of `relation`.
    ///
    /// The level is still a candidate; binding only says *which* relation a
    /// later witness must verify.  The context and certificate are not yet
    /// named, so promotion adopts them from the witness that verifies the
    /// relation.
    pub fn for_relation(relation: &LinearEquation) -> DiscoveryLabel {
        DiscoveryLabel {
            level: CertificationLevel::DerivedCandidate,
            relation_digest: Some(relation_digest(relation)),
            context_digest: None,
            certificate_digest: None,
            checker_identity: None,
        }
    }

    /// A derived candidate bound to the whole object a certificate names: its
    /// result relation, its context, the certificate itself and the checker
    /// identity.  Only a checking path may call this, and the label is still
    /// a candidate; promotion must match every digest.
    pub(crate) fn for_checked_object(
        relation_digest: String,
        context_digest: String,
        certificate_digest: String,
        checker_identity: &'static str,
    ) -> DiscoveryLabel {
        DiscoveryLabel {
            level: CertificationLevel::DerivedCandidate,
            relation_digest: Some(relation_digest),
            context_digest: Some(context_digest),
            certificate_digest: Some(certificate_digest),
            checker_identity: Some(checker_identity),
        }
    }

    /// The recorded level.
    pub const fn level(&self) -> CertificationLevel {
        self.level
    }

    /// The digest of the relation this label names, if it names one.
    pub fn relation_digest(&self) -> Option<&str> {
        self.relation_digest.as_deref()
    }

    /// The digest of the context this label claims, if it claims one.  A
    /// promoted label always does: it is the context its witness was checked
    /// under.
    pub fn context_digest(&self) -> Option<&str> {
        self.context_digest.as_deref()
    }

    /// The digest of the certificate this label claims, if it claims one.  A
    /// promoted label always does: it is the certificate that was replayed.
    pub fn certificate_digest(&self) -> Option<&str> {
        self.certificate_digest.as_deref()
    }

    /// The identity of the checking path this label claims, if it claims one.
    /// A promoted label always does.
    pub fn checker_identity(&self) -> Option<&'static str> {
        self.checker_identity
    }

    /// Whether this label carries the complete checked object (relation,
    /// context, certificate and checker identity).
    pub fn is_fully_bound(&self) -> bool {
        self.relation_digest.is_some()
            && self.context_digest.is_some()
            && self.certificate_digest.is_some()
            && self.checker_identity.is_some()
    }

    /// Whether this label may contribute to the certified-discovery metric.
    pub fn counts_as_certified_discovery(&self) -> bool {
        self.level.counts_as_certified_discovery()
    }

    /// Whether this label may contribute to the accepted-proof metric.
    pub fn counts_as_accepted_proof(&self) -> bool {
        self.level.counts_as_accepted_proof()
    }

    /// Whether this label includes an algebraic certification.
    pub fn counts_as_algebraic_certification(&self) -> bool {
        self.level.counts_as_algebraic_certification()
    }

    /// Whether this label includes a machine-semantic certification.
    pub fn counts_as_machine_semantic_certification(&self) -> bool {
        self.level.counts_as_machine_semantic_certification()
    }

    /// Raise a candidate to an algebraic certified derivation against a
    /// witness minted by a successful replay.
    ///
    /// The witness must have been minted by the elimination checker and must
    /// agree with every digest the label claims.  A label built by
    /// [`DiscoveryLabel::for_relation`] claims only the relation, so it is
    /// promoted by any witness for that relation and adopts that witness's
    /// context and certificate.  A label bound to a whole object (through
    /// [`super::check::EliminationCertificate::candidate_label`]) additionally
    /// refuses a witness checked under a different context or for a different
    /// certificate.  An unbound candidate (built by
    /// [`DiscoveryLabel::derived_candidate`]) cannot be promoted at all.
    pub fn certified_derivation(
        self,
        witness: CertificationWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.promote(
            &witness,
            CertificationLevel::CertifiedDerivation,
            ELIMINATION_CHECKER_IDENTITY,
        )
    }

    /// Raise a candidate to a machine-semantic certified result against a
    /// witness minted by a machine-semantic check.
    ///
    /// No machine-semantic checker is wired in this task; the method exists so
    /// the dimension is a distinct transition rather than an alias of algebraic
    /// certification.
    pub fn machine_semantic_certified(
        self,
        witness: MachineSemanticWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.promote(
            &witness,
            CertificationLevel::MachineSemanticCertified,
            MACHINE_SEMANTIC_CHECKER_IDENTITY,
        )
    }

    /// Raise a candidate to an admitted theorem against a witness minted by the
    /// trusted-base admission path.
    ///
    /// Admission is the same digest, relation, context and certificate check as
    /// certification; it differs only in the required identity.  A label that
    /// names no relation cannot be admitted, and an admission record for another
    /// object cannot promote it.
    pub fn admitted_theorem(
        self,
        witness: AdmissionWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.promote(
            &witness,
            CertificationLevel::AdmittedTheorem,
            ADMISSION_RECORD_IDENTITY,
        )
    }

    fn promote<W: WitnessBinding>(
        self,
        witness: &W,
        level: CertificationLevel,
        expected_checker: &'static str,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        let Some(candidate) = self.relation_digest.as_deref() else {
            return Err(PromotionRefusal::CandidateIsUnbound);
        };
        if witness.checker_identity() != expected_checker {
            return Err(PromotionRefusal::CheckerMismatch {
                expected: expected_checker,
                found: witness.checker_identity(),
            });
        }
        if witness.relation_digest() != candidate {
            return Err(PromotionRefusal::RelationMismatch {
                candidate: candidate.to_string(),
                witness: witness.relation_digest().to_string(),
            });
        }
        if let Some(context) = self.context_digest.as_deref() {
            if witness.context_digest() != context {
                return Err(PromotionRefusal::ContextMismatch {
                    candidate: context.to_string(),
                    witness: witness.context_digest().to_string(),
                });
            }
        }
        if let Some(certificate) = self.certificate_digest.as_deref() {
            if witness.certificate_digest() != certificate {
                return Err(PromotionRefusal::CertificateMismatch {
                    candidate: certificate.to_string(),
                    witness: witness.certificate_digest().to_string(),
                });
            }
        }
        if let Some(checker) = self.checker_identity {
            if checker != witness.checker_identity() {
                return Err(PromotionRefusal::CheckerMismatch {
                    expected: checker,
                    found: witness.checker_identity(),
                });
            }
        }
        Ok(DiscoveryLabel {
            level,
            relation_digest: Some(candidate.to_string()),
            context_digest: Some(witness.context_digest().to_string()),
            certificate_digest: Some(witness.certificate_digest().to_string()),
            checker_identity: Some(witness.checker_identity()),
        })
    }
}

/// Why a witness could not promote a label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromotionRefusal {
    /// The label names no relation (it was built by `derived_candidate`), so no
    /// checked relation can be shown to be the one it names.
    CandidateIsUnbound,
    /// The witness verified a different relation than the candidate names.
    RelationMismatch {
        /// The digest of the relation the candidate names.
        candidate: String,
        /// The digest of the relation the witness verified.
        witness: String,
    },
    /// The witness was checked under a different context than the candidate
    /// claims (a relation proved under context H1 must not promote a label
    /// claiming H2).
    ContextMismatch {
        /// The digest of the context the candidate claims.
        candidate: String,
        /// The digest of the context the witness was checked under.
        witness: String,
    },
    /// The witness replayed a different certificate than the candidate claims.
    CertificateMismatch {
        /// The digest of the certificate the candidate claims.
        candidate: String,
        /// The digest of the certificate the witness replayed.
        witness: String,
    },
    /// The witness was not minted by the checker this transition requires.
    CheckerMismatch {
        expected: &'static str,
        found: &'static str,
    },
}

impl std::fmt::Display for PromotionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PromotionRefusal::CandidateIsUnbound => write!(
                f,
                "the candidate is not bound to a relation, so no witness can promote it"
            ),
            PromotionRefusal::RelationMismatch { candidate, witness } => write!(
                f,
                "the witness verified relation {witness} but the candidate names {candidate}"
            ),
            PromotionRefusal::ContextMismatch { candidate, witness } => write!(
                f,
                "the witness was checked under context {witness} but the candidate claims {candidate}"
            ),
            PromotionRefusal::CertificateMismatch { candidate, witness } => write!(
                f,
                "the witness replayed certificate {witness} but the candidate claims {candidate}"
            ),
            PromotionRefusal::CheckerMismatch { expected, found } => write!(
                f,
                "the witness was minted by {found}, not the required checker {expected}"
            ),
        }
    }
}

/// The shared binding every witness exposes to a promotion.
trait WitnessBinding {
    fn relation_digest(&self) -> &str;
    fn context_digest(&self) -> &str;
    fn certificate_digest(&self) -> &str;
    fn checker_identity(&self) -> &'static str;
}

/// Evidence that a derivation passed an exact replay.
///
/// This is an object-bound checked result, not an identity-free token: it
/// carries the digest of the relation the checker verified, the digest of the
/// certificate's context (base, equations, multipliers, eliminated channels and
/// side conditions), the digest of the whole certificate, and the identity of
/// the checker.  It is neither `Copy` nor `Clone`, so a successful check yields
/// one witness for one verified object.
///
/// The fields are private and the constructor is `pub(crate)`, so the only way
/// a caller outside this crate can obtain one is through a checking path such as
/// [`super::check::EliminationCertificate::certify`].
#[derive(Debug, PartialEq, Eq)]
pub struct CertificationWitness {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    checker_identity: &'static str,
}

impl CertificationWitness {
    /// Mint a witness from the object a checker actually verified.  Only the
    /// checking paths in this crate may call this.
    pub(crate) fn mint(
        relation_digest: String,
        context_digest: String,
        certificate_digest: String,
        checker_identity: &'static str,
    ) -> CertificationWitness {
        CertificationWitness {
            relation_digest,
            context_digest,
            certificate_digest,
            checker_identity,
        }
    }

    /// The digest of the relation the checker verified.
    pub fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    /// The digest of the certificate's context (everything but the result).
    pub fn context_digest(&self) -> &str {
        &self.context_digest
    }

    /// The digest of the whole certificate that was replayed.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The identity of the checker that minted this witness.
    pub fn checker_identity(&self) -> &'static str {
        self.checker_identity
    }
}

impl WitnessBinding for CertificationWitness {
    fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    fn context_digest(&self) -> &str {
        &self.context_digest
    }

    fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    fn checker_identity(&self) -> &'static str {
        self.checker_identity
    }
}

/// Evidence that a machine-code correctness theorem passed a machine-semantic
/// check.  Distinct from [`CertificationWitness`] so an algebraic replay cannot
/// be presented as a machine-semantic one.
///
/// No machine-semantic checker is wired in this task; the constructor is
/// reserved for that path.  It binds the same four digests as
/// [`CertificationWitness`], so a future checker cannot mint an identity-free
/// token that skips the context and certificate comparison.
#[derive(Debug, PartialEq, Eq)]
pub struct MachineSemanticWitness {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    checker_identity: &'static str,
}

impl MachineSemanticWitness {
    /// Mint a witness from the machine-semantic object a checker verified.
    /// Reserved for that path until it exists, so the unused-constructor lint is
    /// silenced deliberately rather than by making it public.
    #[allow(dead_code)]
    pub(crate) fn mint(
        relation_digest: String,
        context_digest: String,
        certificate_digest: String,
        checker_identity: &'static str,
    ) -> MachineSemanticWitness {
        MachineSemanticWitness {
            relation_digest,
            context_digest,
            certificate_digest,
            checker_identity,
        }
    }

    /// The digest of the relation the machine-semantic check verified.
    pub fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    /// The digest of the context the machine-semantic check was made under.
    pub fn context_digest(&self) -> &str {
        &self.context_digest
    }

    /// The digest of the machine-semantic certificate that was checked.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The identity of the checker that minted this witness.
    pub fn checker_identity(&self) -> &'static str {
        self.checker_identity
    }
}

impl WitnessBinding for MachineSemanticWitness {
    fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    fn context_digest(&self) -> &str {
        &self.context_digest
    }

    fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    fn checker_identity(&self) -> &'static str {
        self.checker_identity
    }
}

/// Evidence that a theorem was admitted into the trusted base on a decision
/// record.  No public path mints one in this task; admission is a reviewed
/// decision, never something a caller can assert by constructing a label.
///
/// It is bound exactly like [`CertificationWitness`]: it carries the relation,
/// context and certificate digests of the object it admits, plus the admission
/// record identity.  It is neither `Copy` nor `Clone`, so an admission witness
/// covers one object, and promotion checks it against the candidate's claims.
#[derive(Debug, PartialEq, Eq)]
pub struct AdmissionWitness {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    admission_identity: &'static str,
}

impl AdmissionWitness {
    /// Mint an admission witness for the object a decision record admitted.
    /// Only the trusted-base admission path may call this.  Reserved for that
    /// path until a decision record exists, so the unused-constructor lint is
    /// silenced deliberately rather than by making it public.
    #[allow(dead_code)]
    pub(crate) fn mint(
        relation_digest: String,
        context_digest: String,
        certificate_digest: String,
        admission_identity: &'static str,
    ) -> AdmissionWitness {
        AdmissionWitness {
            relation_digest,
            context_digest,
            certificate_digest,
            admission_identity,
        }
    }

    /// The digest of the relation the decision record admitted.
    pub fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    /// The digest of the context the admitted object was checked under.
    pub fn context_digest(&self) -> &str {
        &self.context_digest
    }

    /// The digest of the certificate the admitted object replayed.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The identity of the admission record that minted this witness.
    pub fn admission_identity(&self) -> &'static str {
        self.admission_identity
    }
}

impl WitnessBinding for AdmissionWitness {
    fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    fn context_digest(&self) -> &str {
        &self.context_digest
    }

    fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    fn checker_identity(&self) -> &'static str {
        self.admission_identity
    }
}

/// Count the records that contribute to the **certified-discovery** metric.
///
/// A `DerivedCandidate` is skipped; only algebraic-or-stronger records are
/// counted.  Feed it the recorded levels, never the labels themselves.
pub fn certified_discovery_count(levels: impl IntoIterator<Item = CertificationLevel>) -> usize {
    levels
        .into_iter()
        .filter(|level| level.counts_as_certified_discovery())
        .count()
}

/// Count the records that contribute to the **accepted-proof** metric.
///
/// Only machine-semantic certifications and admitted theorems are counted.  An
/// algebraic elimination certificate is not an accepted proof, so this is not
/// the same count as [`certified_discovery_count`].
pub fn accepted_proof_count(levels: impl IntoIterator<Item = CertificationLevel>) -> usize {
    levels
        .into_iter()
        .filter(|level| level.counts_as_accepted_proof())
        .count()
}

/// Count the records that carry an **algebraic** certification.
pub fn algebraic_certification_count(
    levels: impl IntoIterator<Item = CertificationLevel>,
) -> usize {
    levels
        .into_iter()
        .filter(|level| level.counts_as_algebraic_certification())
        .count()
}

/// Count the records that carry a **machine-semantic** certification.
pub fn machine_semantic_certification_count(
    levels: impl IntoIterator<Item = CertificationLevel>,
) -> usize {
    levels
        .into_iter()
        .filter(|level| level.counts_as_machine_semantic_certification())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::arith_derive::expr::{BasePoly, Quantity};

    fn relation(name: &str) -> LinearEquation {
        let mut relation = LinearEquation::zero();
        relation.add_term(Quantity::value(name), BasePoly::constant(1));
        relation
    }

    fn witness_for(relation: &LinearEquation) -> CertificationWitness {
        CertificationWitness::mint(
            super::relation_digest(relation),
            "context".to_string(),
            "certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        )
    }

    fn machine_witness_for(relation: &LinearEquation) -> MachineSemanticWitness {
        MachineSemanticWitness::mint(
            super::relation_digest(relation),
            "context".to_string(),
            "certificate".to_string(),
            MACHINE_SEMANTIC_CHECKER_IDENTITY,
        )
    }

    fn admission_witness_for(relation: &LinearEquation) -> AdmissionWitness {
        AdmissionWitness::mint(
            super::relation_digest(relation),
            "context".to_string(),
            "certificate".to_string(),
            ADMISSION_RECORD_IDENTITY,
        )
    }

    /// A candidate that claims the whole object `witness_for` verified.
    fn fully_bound_for(relation: &LinearEquation) -> DiscoveryLabel {
        DiscoveryLabel::for_checked_object(
            super::relation_digest(relation),
            "context".to_string(),
            "certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        )
    }

    #[test]
    fn a_publicly_constructed_label_is_only_a_candidate() {
        let label = DiscoveryLabel::derived_candidate();
        assert_eq!(label.level(), CertificationLevel::DerivedCandidate);
        assert!(label.relation_digest().is_none());
        assert!(!label.counts_as_certified_discovery());
        assert!(!label.counts_as_algebraic_certification());
        assert!(!label.counts_as_machine_semantic_certification());
        assert!(!label.counts_as_accepted_proof());
    }

    #[test]
    fn a_relation_bound_candidate_is_still_only_a_candidate() {
        let label = DiscoveryLabel::for_relation(&relation("a"));
        assert_eq!(label.level(), CertificationLevel::DerivedCandidate);
        assert!(label.relation_digest().is_some());
        assert!(!label.counts_as_certified_discovery());
        assert!(!label.counts_as_accepted_proof());
    }

    #[test]
    fn an_algebraic_certified_derivation_counts_as_a_discovery_but_not_a_proof() {
        let relation = relation("a");
        let label = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(witness_for(&relation))
            .expect("the witness names the same relation");
        assert_eq!(label.level(), CertificationLevel::CertifiedDerivation);
        assert!(label.counts_as_certified_discovery());
        assert!(label.counts_as_algebraic_certification());
        assert!(!label.counts_as_machine_semantic_certification());
        assert!(
            !label.counts_as_accepted_proof(),
            "an algebraic elimination certificate is not a machine-code correctness theorem"
        );
        assert_eq!(accepted_proof_count([label.level()]), 0);
        assert_eq!(algebraic_certification_count([label.level()]), 1);
    }

    #[test]
    fn a_machine_semantic_certificate_counts_as_an_accepted_proof() {
        let relation = relation("a");
        let label = DiscoveryLabel::for_relation(&relation)
            .machine_semantic_certified(machine_witness_for(&relation))
            .expect("the witness names the same relation");
        assert_eq!(label.level(), CertificationLevel::MachineSemanticCertified);
        assert!(label.counts_as_algebraic_certification());
        assert!(label.counts_as_machine_semantic_certification());
        assert!(label.counts_as_accepted_proof());
    }

    #[test]
    fn an_admitted_theorem_counts_as_both() {
        let relation = relation("a");
        let label = DiscoveryLabel::for_relation(&relation)
            .admitted_theorem(admission_witness_for(&relation))
            .expect("the admission witness names the same object");
        assert_eq!(label.level(), CertificationLevel::AdmittedTheorem);
        assert!(label.counts_as_certified_discovery());
        assert!(label.counts_as_accepted_proof());
        assert_eq!(label.checker_identity(), Some(ADMISSION_RECORD_IDENTITY));
        assert!(label.is_fully_bound());
    }

    #[test]
    fn a_witness_for_one_relation_cannot_promote_another() {
        let certified = relation("a");
        let unrelated = relation("b");
        let witness = witness_for(&certified);
        let refusal = DiscoveryLabel::for_relation(&unrelated)
            .certified_derivation(witness)
            .expect_err("a witness for `a` must not promote a candidate for `b`");
        match refusal {
            PromotionRefusal::RelationMismatch { candidate, witness } => {
                assert_eq!(candidate, super::relation_digest(&unrelated));
                assert_eq!(witness, super::relation_digest(&certified));
                assert_ne!(candidate, witness);
            }
            other => panic!("expected a relation mismatch, got {other:?}"),
        }
    }

    #[test]
    fn an_unbound_candidate_cannot_be_promoted() {
        let relation = relation("a");
        let refusal = DiscoveryLabel::derived_candidate()
            .certified_derivation(witness_for(&relation))
            .expect_err("an unbound candidate names no relation");
        assert_eq!(refusal, PromotionRefusal::CandidateIsUnbound);
    }

    #[test]
    fn a_witness_from_the_wrong_checker_is_refused() {
        let relation = relation("a");
        let wrong = CertificationWitness::mint(
            super::relation_digest(&relation),
            "context".to_string(),
            "certificate".to_string(),
            "some_other_checker",
        );
        let refusal = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(wrong)
            .expect_err("the witness must come from the elimination checker");
        assert!(matches!(refusal, PromotionRefusal::CheckerMismatch { .. }));
    }

    #[test]
    fn the_metrics_are_distinct_dimensions() {
        let levels = [
            CertificationLevel::DerivedCandidate,
            CertificationLevel::CertifiedDerivation,
            CertificationLevel::MachineSemanticCertified,
            CertificationLevel::AdmittedTheorem,
        ];
        assert_eq!(certified_discovery_count(levels), 3);
        assert_eq!(algebraic_certification_count(levels), 3);
        assert_eq!(machine_semantic_certification_count(levels), 2);
        assert_eq!(
            accepted_proof_count(levels),
            2,
            "only the machine-semantic and admitted records are accepted proofs"
        );
        assert_ne!(
            certified_discovery_count(levels),
            accepted_proof_count(levels),
            "an algebraic certificate is not an accepted proof"
        );
    }

    #[test]
    fn candidate_is_below_certified_is_below_machine_semantic_is_below_admitted() {
        assert!(CertificationLevel::DerivedCandidate.at_least(CertificationLevel::DerivedCandidate));
        assert!(
            !CertificationLevel::DerivedCandidate.at_least(CertificationLevel::CertifiedDerivation)
        );
        assert!(
            CertificationLevel::CertifiedDerivation.at_least(CertificationLevel::DerivedCandidate)
        );
        assert!(CertificationLevel::CertifiedDerivation
            .at_least(CertificationLevel::CertifiedDerivation));
        assert!(!CertificationLevel::CertifiedDerivation
            .at_least(CertificationLevel::MachineSemanticCertified));
        assert!(CertificationLevel::MachineSemanticCertified
            .at_least(CertificationLevel::CertifiedDerivation));
        assert!(CertificationLevel::AdmittedTheorem
            .at_least(CertificationLevel::MachineSemanticCertified));
    }

    #[test]
    fn tokens_round_trip() {
        for level in [
            CertificationLevel::DerivedCandidate,
            CertificationLevel::CertifiedDerivation,
            CertificationLevel::MachineSemanticCertified,
            CertificationLevel::AdmittedTheorem,
        ] {
            assert_eq!(CertificationLevel::from_token(level.token()), Some(level));
        }
        assert_eq!(CertificationLevel::from_token("discovered"), None);
    }

    #[test]
    fn relation_digests_are_canonical_and_distinguishing() {
        let mut first = LinearEquation::zero();
        first.add_term(Quantity::value("a"), BasePoly::constant(1));
        first.add_term(Quantity::value("b"), BasePoly::constant(-1));
        let mut reordered = LinearEquation::zero();
        reordered.add_term(Quantity::value("b"), BasePoly::constant(-1));
        reordered.add_term(Quantity::value("a"), BasePoly::constant(1));
        assert_eq!(
            super::relation_digest(&first),
            super::relation_digest(&reordered)
        );
        assert_ne!(
            super::relation_digest(&first),
            super::relation_digest(&relation("a"))
        );
    }

    // T11.62.6.1 — a relation proved under one context must not promote a label
    // that claims another.
    #[test]
    fn a_witness_for_one_context_cannot_promote_a_label_claiming_another() {
        let relation = relation("a");
        let digest = super::relation_digest(&relation);
        let claiming = DiscoveryLabel::for_checked_object(
            digest,
            "other-context".to_string(),
            "certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        match claiming.certified_derivation(witness_for(&relation)) {
            Err(PromotionRefusal::ContextMismatch { candidate, witness }) => {
                assert_eq!(candidate, "other-context");
                assert_eq!(witness, "context");
                assert_ne!(candidate, witness);
            }
            other => panic!("expected a context mismatch, got {other:?}"),
        }
    }

    // T11.62.6.1 — the same relation proved by a different certificate must not
    // promote a label that claims the first certificate.
    #[test]
    fn a_witness_for_one_certificate_cannot_promote_a_label_claiming_another() {
        let relation = relation("a");
        let digest = super::relation_digest(&relation);
        let claiming = DiscoveryLabel::for_checked_object(
            digest.clone(),
            "context".to_string(),
            "other-certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        match claiming.certified_derivation(witness_for(&relation)) {
            Err(PromotionRefusal::CertificateMismatch { candidate, witness }) => {
                assert_eq!(candidate, "other-certificate");
                assert_eq!(witness, "certificate");
                assert_ne!(candidate, witness);
            }
            other => panic!("expected a certificate mismatch, got {other:?}"),
        }
    }

    // T11.62.6.1 — a label bound to the whole checked object is promoted only
    // when relation, context, certificate and checker all match, and the
    // promoted label retains all four.
    #[test]
    fn a_fully_matching_checked_object_is_admitted_and_retained() {
        let relation = relation("a");
        let promoted = fully_bound_for(&relation)
            .certified_derivation(witness_for(&relation))
            .expect("every digest matches");
        assert_eq!(promoted.level(), CertificationLevel::CertifiedDerivation);
        assert!(promoted.is_fully_bound());
        assert_eq!(
            promoted.relation_digest(),
            Some(super::relation_digest(&relation).as_str())
        );
        assert_eq!(promoted.context_digest(), Some("context"));
        assert_eq!(promoted.certificate_digest(), Some("certificate"));
        assert_eq!(
            promoted.checker_identity(),
            Some(ELIMINATION_CHECKER_IDENTITY)
        );
    }

    // A relation-only candidate has no context or certificate claim, so
    // promotion adopts the witness's digests; the result is still fully bound.
    #[test]
    fn a_relation_only_candidate_adopts_the_verified_object() {
        let relation = relation("a");
        let promoted = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(witness_for(&relation))
            .expect("the witness names the same relation");
        assert!(promoted.is_fully_bound());
        assert_eq!(promoted.context_digest(), Some("context"));
        assert_eq!(promoted.certificate_digest(), Some("certificate"));
        assert_eq!(
            promoted.checker_identity(),
            Some(ELIMINATION_CHECKER_IDENTITY)
        );
    }

    // A witness minted for one certificate cannot be presented to a label that
    // claims another, even when the relation and context digest are identical.
    #[test]
    fn a_witness_cannot_be_reused_for_a_different_certificate() {
        let relation = relation("a");
        let digest = super::relation_digest(&relation);
        let first = DiscoveryLabel::for_checked_object(
            digest.clone(),
            "context".to_string(),
            "first-certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        let second = DiscoveryLabel::for_checked_object(
            digest.clone(),
            "context".to_string(),
            "second-certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        let witness_for_second = CertificationWitness::mint(
            digest.clone(),
            "context".to_string(),
            "second-certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        assert!(
            first.certified_derivation(witness_for_second).is_err(),
            "the witness must refuse a label that claims a different certificate"
        );

        let witness_for_first = CertificationWitness::mint(
            digest,
            "context".to_string(),
            "first-certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        let refusal = second
            .certified_derivation(witness_for_first)
            .expect_err("the second label claims another certificate");
        assert!(matches!(
            refusal,
            PromotionRefusal::CertificateMismatch { .. }
        ));
    }

    // Admission is the same digest check with a different identity, so an
    // admission witness is bound to its object and refuses every mismatch.
    #[test]
    fn an_admission_witness_is_checked_at_promotion() {
        let admitted = relation("a");
        let digest = super::relation_digest(&admitted);

        assert_eq!(
            DiscoveryLabel::derived_candidate().admitted_theorem(admission_witness_for(&admitted)),
            Err(PromotionRefusal::CandidateIsUnbound)
        );

        assert!(matches!(
            DiscoveryLabel::for_relation(&relation("b"))
                .admitted_theorem(admission_witness_for(&admitted)),
            Err(PromotionRefusal::RelationMismatch { .. })
        ));

        let wrong_context = DiscoveryLabel::for_checked_object(
            digest.clone(),
            "other-context".to_string(),
            "certificate".to_string(),
            ADMISSION_RECORD_IDENTITY,
        );
        assert!(matches!(
            wrong_context.admitted_theorem(admission_witness_for(&admitted)),
            Err(PromotionRefusal::ContextMismatch { .. })
        ));

        let wrong_certificate = DiscoveryLabel::for_checked_object(
            digest.clone(),
            "context".to_string(),
            "other-certificate".to_string(),
            ADMISSION_RECORD_IDENTITY,
        );
        assert!(matches!(
            wrong_certificate.admitted_theorem(admission_witness_for(&admitted)),
            Err(PromotionRefusal::CertificateMismatch { .. })
        ));

        let wrong_identity = AdmissionWitness::mint(
            digest,
            "context".to_string(),
            "certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        );
        assert!(matches!(
            DiscoveryLabel::for_relation(&admitted).admitted_theorem(wrong_identity),
            Err(PromotionRefusal::CheckerMismatch { .. })
        ));
    }
}
