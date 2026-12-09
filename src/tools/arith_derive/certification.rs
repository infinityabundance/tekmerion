//! Discovery versus certification, and the distinct certification dimensions
//! (T11.60.7.1, T11.61.1).
//!
//! A relation produced by a discovery search is a *claim*, not a discovery.  The
//! label a construction site attaches is always a [`CertificationLevel::DerivedCandidate`].
//! Only a [`CertificationLevel::CertifiedDerivation`] (an *algebraic* derivation
//! was replayed exactly **and** bound to a kernel theorem), a
//! [`CertificationLevel::MachineSemanticCertified`]
//! (a machine-code correctness theorem was checked over the machine semantics)
//! or a [`CertificationLevel::AdmittedTheorem`] (the theorem was admitted into
//! the trusted base) may contribute to the certified-discovery metric.  A
//! candidate alone never does, and a Rust-only replay is one rung lower.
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
//!
//! **Certified means the kernel checked it (T11.65.3).**  A
//! [`CertificationLevel::CertifiedDerivation`] now requires a
//! [`KernelWitness`] as well: the kernel theorem's name, the lowercase SHA-256
//! of its canonical statement (checked against the committed
//! `research/axis-a/conservation-lemmas.json`), and the digest of the relation
//! of which that theorem is an instance.  An exact Rust replay with no kernel
//! witness is recorded one rung lower, at
//! [`CertificationLevel::ReplayedDerivation`]: it is still a replay, but it is
//! not evidence that the kernel accepted the statement.  Both rungs record the
//! same algebraic stage; only the presence of the kernel witness distinguishes
//! them, so [`VerificationEvidence::level`] stays derived from what is recorded.

use super::expr::{Base, BasePoly, LinearEquation, Monomial, Quantity, ValueTerm};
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

/// The committed kernel statements for the conservation lemmas (T11.65.3).
///
/// The file is generated from `.bench/conservation.log` by
/// `tools/conservation_digests.py`; the digests below are the values that
/// generator records, so a drift in either the file or a constant is caught by
/// `the_committed_conservation_digests_match_the_embedded_constants`.  A
/// witness carrying any other digest is refused at promotion.
const CONSERVATION_LEMMAS_JSON: &str =
    include_str!("../../../research/axis-a/conservation-lemmas.json");

/// SHA-256 of `MONT_PROLOGUE_FOLD`'s canonical kernel statement.
pub const MONT_PROLOGUE_FOLD_STATEMENT_DIGEST: &str =
    "366c470f1a97ec8f211ab6a47244b8f87f00b92dc247bf88d88f740a75f95361";
/// SHA-256 of `M5_EQUIVALENCE`'s canonical kernel statement.
pub const M5_EQUIVALENCE_STATEMENT_DIGEST: &str =
    "3a16165fd3d31c66804d4ec004012557f9b92142351d6f1e92a1067a531640dc";
/// SHA-256 of `OUTER_SHIFT_FOLD`'s canonical kernel statement.
pub const OUTER_SHIFT_FOLD_STATEMENT_DIGEST: &str =
    "5358bb990c3e541e26642cea3d8c6d6957e9fa9d47e1ccc42ac3fa424fbd9c5f";
/// SHA-256 of `RADIX_FOLD`'s canonical kernel statement.
pub const RADIX_FOLD_STATEMENT_DIGEST: &str =
    "0646c766b4b5bf4f1698cc2c3ac3abeb84ef139bb1b026b1127f440985ef3bbd";

/// Look up the committed statement digest for a kernel theorem by name.
///
/// `None` means the name is not one of the four committed conservation
/// lemmas, so no statement has been bound for it and a witness naming it must
/// be refused.  The lookup reads the embedded JSON, never a hand-written
/// constant, and the constants above are cross-checked against it by a test.
pub fn recorded_kernel_statement_digest(theorem: &str) -> Option<&'static str> {
    let needle = format!("\"name\": \"{theorem}\"");
    let start = CONSERVATION_LEMMAS_JSON.find(&needle)?;
    let rest = &CONSERVATION_LEMMAS_JSON[start..];
    let key = "\"statement_sha256\": \"";
    let digest_start = rest.find(key)? + key.len();
    let rest = &rest[digest_start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

/// How far a discovery relation has actually been certified, per dimension.
///
/// The levels are the distinct dimensions named by T11.61.1.2: construction
/// provenance, an exact replay, algebraic certification by the kernel, machine-
/// semantic certification, and final theorem admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CertificationLevel {
    /// A relation proposed at a construction site.  It has not been replayed or
    /// admitted, so it is not evidence of a discovery.
    DerivedCandidate,
    /// An exact *Rust* replay (an elimination certificate) reproduced the stated
    /// relation, but no kernel theorem was supplied for it.  It is a real
    /// replay, but it is **not** a certified discovery: the adjudicator is the
    /// unverified checker, not the kernel (T11.65.3).
    ReplayedDerivation,
    /// The *algebraic* derivation was replayed exactly **and** the relation is
    /// recorded as an instance of a kernel theorem whose canonical statement
    /// digest matches the committed binding (a [`KernelWitness`]).  This counts
    /// as a certified discovery.  It does **not** count as an accepted proof: an
    /// elimination certificate is not a machine-code correctness theorem.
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
            CertificationLevel::ReplayedDerivation => "replayed-derivation",
            CertificationLevel::CertifiedDerivation => "certified-derivation",
            CertificationLevel::MachineSemanticCertified => "machine-semantic-certified",
            CertificationLevel::AdmittedTheorem => "admitted-theorem",
        }
    }

    /// Inverse of [`CertificationLevel::token`]; `None` for an unknown token.
    pub fn from_token(token: &str) -> Option<CertificationLevel> {
        match token {
            "derived-candidate" => Some(CertificationLevel::DerivedCandidate),
            "replayed-derivation" => Some(CertificationLevel::ReplayedDerivation),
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
            CertificationLevel::ReplayedDerivation => 1,
            CertificationLevel::CertifiedDerivation => 2,
            CertificationLevel::MachineSemanticCertified => 3,
            CertificationLevel::AdmittedTheorem => 4,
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
    /// derivation was replayed exactly **and** the kernel accepted it.
    /// `CertifiedDerivation` is the first level that satisfies this; higher
    /// levels subsume it.  A Rust-only [`CertificationLevel::ReplayedDerivation`]
    /// is deliberately below it.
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

/// Append a length-prefixed field to a canonical encoding.
///
/// The length prefix makes the encoding unambiguous: no field value can run
/// into the next one, so reordering the caller's values or changing a
/// `Debug`/`Display` derive cannot splice two fields into one.
pub(crate) fn push_field(out: &mut String, field: &str) {
    out.push_str(&field.len().to_string());
    out.push(':');
    out.push_str(field);
    out.push('\n');
}

/// A digest of a free-form, length-prefixed list of parts.
pub(crate) fn digest_parts(domain: &str, parts: &[String]) -> String {
    let mut text = String::from(domain);
    text.push('\n');
    for part in parts {
        push_field(&mut text, part);
    }
    sha256::hex(text.as_bytes())
}

/// A canonical, length-prefixed encoding of a typed quantity.
///
/// Every branch is tagged explicitly and its content is length-prefixed, so the
/// digest never depends on a `Debug` derive, on field declaration order, or on
/// the insertion order of the relation's terms.
pub(crate) fn encode_quantity(quantity: &Quantity) -> String {
    let mut out = String::from("quantity");
    match quantity {
        Quantity::Value(value) => {
            push_field(&mut out, "value");
            push_field(&mut out, value_term_tag(value));
            push_field(&mut out, &quantity.render());
        }
        Quantity::Product(product) => {
            push_field(&mut out, "product");
            push_field(&mut out, product.operands()[0]);
            push_field(&mut out, product.operands()[1]);
            push_field(
                &mut out,
                if product.semantics.is_signed() {
                    "signed"
                } else {
                    "unsigned"
                },
            );
            push_field(&mut out, &product.semantics.width().to_string());
        }
        Quantity::Carry(_) => {
            push_field(&mut out, "carry");
            push_field(&mut out, &quantity.render());
        }
        Quantity::CarryLabel(label) => {
            push_field(&mut out, "carry-label");
            push_field(&mut out, label);
        }
        Quantity::Overflow(channel) => {
            push_field(&mut out, "overflow");
            push_field(&mut out, channel.label());
            push_field(&mut out, &channel.weight().to_string());
        }
        Quantity::ProductSign(sign) => {
            push_field(&mut out, "product-sign");
            push_field(&mut out, sign.high());
            push_field(&mut out, &sign.width().to_string());
        }
    }
    out
}

fn value_term_tag(value: &ValueTerm) -> &'static str {
    match value {
        ValueTerm::Name(_) => "name",
        ValueTerm::LowDigits { .. } => "low-digits",
        ValueTerm::BignumFromMemory { .. } => "bignum-from-memory",
        ValueTerm::PartialSum { .. } => "partial-sum",
        ValueTerm::WeightedPartialSum { .. } => "weighted-partial-sum",
        ValueTerm::WeightedBoundary { .. } => "weighted-boundary",
        ValueTerm::MemoryElement { .. } => "memory-element",
        ValueTerm::WeightedAtom { .. } => "weighted-atom",
        ValueTerm::DeletedSum { .. } => "deleted-sum",
    }
}

/// A canonical, length-prefixed encoding of a monomial.
///
/// Factors are visited in the monomial's canonical (sorted) order, so two equal
/// monomials encode identically regardless of how they were built.
pub(crate) fn encode_monomial(monomial: &Monomial) -> String {
    let mut out = String::from("monomial");
    push_field(&mut out, &monomial.degree().to_string());
    for factor in monomial.factors() {
        push_field(&mut out, &encode_quantity(factor));
    }
    out
}

/// A canonical, length-prefixed encoding of a coefficient polynomial.
///
/// The parameter list, the coefficient multiset and the canonical rendering are
/// all included, each length-prefixed.  `BasePoly` is stored in ordered maps, so
/// the traversal is deterministic and independent of construction order.
pub(crate) fn encode_base_poly(poly: &BasePoly) -> String {
    let mut out = String::from("base-poly");
    let parameters = poly.parameters();
    push_field(&mut out, &parameters.len().to_string());
    for parameter in &parameters {
        push_field(&mut out, parameter);
    }
    let coefficients: Vec<String> = poly
        .all_coefficients()
        .map(|coefficient| coefficient.to_string())
        .collect();
    push_field(&mut out, &coefficients.len().to_string());
    for coefficient in &coefficients {
        push_field(&mut out, coefficient);
    }
    push_field(&mut out, &poly.render(Base::Symbol));
    out
}

/// A canonical SHA-256 digest of a linear relation.
///
/// The encoding is order-independent (the canonical monomial map is a
/// `BTreeMap`) and is used to bind a checked witness to the relation it
/// actually verified.  It is an explicit, length-prefixed encoding of the
/// typed terms: it does not use `Debug` and does not move when a field order or
/// derive changes (T11.63.2).
pub fn relation_digest(relation: &LinearEquation) -> String {
    let canonical = relation.canonical_monomials();
    let mut parts = Vec::new();
    parts.push(format!("term_count={}", canonical.len()));
    for (monomial, coefficient) in &canonical {
        parts.push(encode_monomial(monomial));
        parts.push(encode_base_poly(coefficient));
    }
    digest_parts("tekmerion.relation.v2", &parts)
}

/// The kernel's verdict that a relation is an instance of a recorded theorem.
///
/// The kernel checked the universally quantified statement; this witness binds
/// that fact to the *specific* relation the Rust checker replayed.  It carries:
///
///  * `theorem` -- the kernel theorem's name (e.g. `MONT_PROLOGUE_FOLD`);
///  * `statement_digest` -- the lowercase SHA-256 of the canonical statement the
///    kernel printed, compared at promotion with the committed value in
///    `research/axis-a/conservation-lemmas.json`;
///  * `instantiation_relation` -- the digest of the relation of which the
///    theorem is an instance (`relation_digest` of the promoted relation).
///
/// A witness does not prove anything by itself: promotion checks all three
/// fields.  A tampered digest, an unknown theorem name, or a witness naming a
/// different relation is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelWitness {
    theorem: String,
    statement_digest: String,
    instantiation_relation: String,
}

impl KernelWitness {
    /// Build a kernel witness from a theorem name, its canonical statement
    /// digest, and the digest of the relation it instantiates.
    pub fn new(
        theorem: impl Into<String>,
        statement_digest: impl Into<String>,
        instantiation_relation: impl Into<String>,
    ) -> KernelWitness {
        KernelWitness {
            theorem: theorem.into(),
            statement_digest: statement_digest.into(),
            instantiation_relation: instantiation_relation.into(),
        }
    }

    /// The kernel theorem's name.
    pub fn theorem(&self) -> &str {
        &self.theorem
    }

    /// The lowercase SHA-256 of the theorem's canonical statement.
    pub fn statement_digest(&self) -> &str {
        &self.statement_digest
    }

    /// The digest of the relation this theorem is an instance of.
    pub fn instantiation_relation(&self) -> &str {
        &self.instantiation_relation
    }
}

/// One authenticated stage of the evidence record: a checker's identity bound
/// to the certificate it actually checked.
///
/// The algebraic stage is produced by the elimination checker
/// ([`ELIMINATION_CHECKER_IDENTITY`]).  Its fields are private so a stage can
/// only be created by a checking path, and it keeps its own checker identity
/// rather than borrowing the identity of a later stage.  `kernel` is the
/// kernel's verdict for the stage: `Some` makes the stage a
/// [`CertificationLevel::CertifiedDerivation`], `None` leaves it a
/// [`CertificationLevel::ReplayedDerivation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedDerivation {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    checker_identity: &'static str,
    kernel: Option<KernelWitness>,
}

impl CheckedDerivation {
    /// The relation this stage verified.
    pub fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    /// The context the stage was checked under.
    pub fn context_digest(&self) -> &str {
        &self.context_digest
    }

    /// The certificate the stage checked.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The checker that authenticated this stage.
    pub fn checker_identity(&self) -> &'static str {
        self.checker_identity
    }

    /// The kernel witness for this stage, when the kernel accepted it.
    pub fn kernel(&self) -> Option<&KernelWitness> {
        self.kernel.as_ref()
    }
}

/// One authenticated machine-semantic stage.  It is a distinct type from
/// [`CheckedDerivation`] so an algebraic replay can never be read as a
/// machine-code correctness theorem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedMachineTheorem {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    checker_identity: &'static str,
}

impl CheckedMachineTheorem {
    /// The relation the machine-semantic check was about.
    pub fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    /// The machine-semantic context the theorem was checked under.
    pub fn context_digest(&self) -> &str {
        &self.context_digest
    }

    /// The machine-semantic certificate that was checked.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The reserved machine-semantic checker identity that authenticated it.
    pub fn checker_identity(&self) -> &'static str {
        self.checker_identity
    }
}

/// One admission record: the trusted-base decision that admitted the theorem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionRecord {
    relation_digest: String,
    context_digest: String,
    certificate_digest: String,
    admission_identity: &'static str,
}

impl AdmissionRecord {
    /// The relation the decision record admitted.
    pub fn relation_digest(&self) -> &str {
        &self.relation_digest
    }

    /// The context the admitted object was checked under.
    pub fn context_digest(&self) -> &str {
        &self.context_digest
    }

    /// The certificate the admitted object replayed.
    pub fn certificate_digest(&self) -> &str {
        &self.certificate_digest
    }

    /// The admission record identity that authenticated it.
    pub fn admission_identity(&self) -> &'static str {
        self.admission_identity
    }
}

/// The accumulated evidence that a relation has actually earned, stage by
/// stage (T11.63.2).
///
/// Unlike a single "current level" that is *replaced* on promotion, this record
/// keeps every authenticated stage.  Each stage carries the identity of the
/// checker that minted it, so a legitimate
/// `CertifiedDerivation → MachineSemanticCertified → AdmittedTheorem`
/// progression is not refused merely because the checker identity changes: the
/// algebraic certificate stays in `algebraic`, the machine theorem is added in
/// `machine`, and the admission decision in `admission`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationEvidence {
    subject: Option<String>,
    construction: bool,
    algebraic: Option<CheckedDerivation>,
    machine: Option<CheckedMachineTheorem>,
    admission: Option<AdmissionRecord>,
}

impl VerificationEvidence {
    fn new(subject: Option<String>) -> VerificationEvidence {
        VerificationEvidence {
            subject,
            construction: true,
            algebraic: None,
            machine: None,
            admission: None,
        }
    }

    /// The relation digest the evidence is about, if it is bound to one.
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// Whether construction provenance was recorded (always true for a label
    /// produced by a construction site).
    pub fn has_construction_provenance(&self) -> bool {
        self.construction
    }

    /// The algebraic stage, if the derivation was replayed.
    pub fn algebraic(&self) -> Option<&CheckedDerivation> {
        self.algebraic.as_ref()
    }

    /// The machine-semantic stage, if a machine-code correctness theorem was
    /// checked.
    pub fn machine(&self) -> Option<&CheckedMachineTheorem> {
        self.machine.as_ref()
    }

    /// The admission stage, if the theorem was admitted into the trusted base.
    pub fn admission(&self) -> Option<&AdmissionRecord> {
        self.admission.as_ref()
    }

    /// Whether no stage has been authenticated yet.
    pub fn is_empty(&self) -> bool {
        self.algebraic.is_none() && self.machine.is_none() && self.admission.is_none()
    }

    /// The highest stage actually recorded.  The level is *derived* here; it is
    /// never stored independently, so it cannot drift from the evidence.  The
    /// algebraic stage is a `CertifiedDerivation` only when it carries a kernel
    /// witness; otherwise it is the lower `ReplayedDerivation` rung.
    pub fn level(&self) -> CertificationLevel {
        if self.admission.is_some() {
            CertificationLevel::AdmittedTheorem
        } else if self.machine.is_some() {
            CertificationLevel::MachineSemanticCertified
        } else if let Some(algebraic) = &self.algebraic {
            if algebraic.kernel.is_some() {
                CertificationLevel::CertifiedDerivation
            } else {
                CertificationLevel::ReplayedDerivation
            }
        } else {
            CertificationLevel::DerivedCandidate
        }
    }

    /// The context, certificate and checker identity of an already-recorded
    /// stage of the same kind, used to refuse replacing it with another object.
    fn stage_binding(&self, level: CertificationLevel) -> Option<(&str, &str, &'static str)> {
        match level {
            CertificationLevel::ReplayedDerivation | CertificationLevel::CertifiedDerivation => {
                self.algebraic.as_ref().map(|stage| {
                    (
                        stage.context_digest(),
                        stage.certificate_digest(),
                        stage.checker_identity(),
                    )
                })
            }
            CertificationLevel::MachineSemanticCertified => self.machine.as_ref().map(|stage| {
                (
                    stage.context_digest(),
                    stage.certificate_digest(),
                    stage.checker_identity(),
                )
            }),
            CertificationLevel::AdmittedTheorem => self.admission.as_ref().map(|stage| {
                (
                    stage.context_digest(),
                    stage.certificate_digest(),
                    stage.admission_identity(),
                )
            }),
            CertificationLevel::DerivedCandidate => None,
        }
    }
}

/// The candidate's own claim about the object it names.  It is *not* evidence:
/// a claim is consumed by the first promotion and never raises a level by
/// itself.  Keeping it separate from [`VerificationEvidence`] is what stops a
/// hand-built `for_checked_object` label from masquerading as certified.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ObjectClaim {
    context_digest: Option<String>,
    certificate_digest: Option<String>,
    checker_identity: Option<&'static str>,
}

/// The label a producer attaches to the relation it derived.
///
/// The label is a thin view over an accumulated [`VerificationEvidence`] record:
/// its level is *derived* from the stages that were actually authenticated, and
/// promotion adds a stage instead of replacing one.  A hand-constructed label
/// is therefore always a [`CertificationLevel::DerivedCandidate`]: the public
/// constructors record only construction provenance, never a stage.
///
/// A label may also carry the candidate's claim about the object it names
/// (always the relation, and — when bound through
/// [`super::check::EliminationCertificate::candidate_label`] — the context, the
/// certificate and the checker identity).  Promotion checks that claim against
/// the witness for the *first* stage; later stages compare against their own
/// recorded stage, not against the preceding stage's checker identity
/// (T11.62.6.1, T11.63.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryLabel {
    evidence: VerificationEvidence,
    claim: Option<ObjectClaim>,
}

impl DiscoveryLabel {
    /// The only publicly constructible unbound label: a derived candidate.
    ///
    /// It names no relation, so no witness can promote it; use
    /// [`DiscoveryLabel::for_relation`] when a checker is expected to certify
    /// the relation.
    pub const fn derived_candidate() -> DiscoveryLabel {
        DiscoveryLabel {
            evidence: VerificationEvidence {
                subject: None,
                construction: true,
                algebraic: None,
                machine: None,
                admission: None,
            },
            claim: None,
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
            evidence: VerificationEvidence::new(Some(relation_digest(relation))),
            claim: Some(ObjectClaim {
                context_digest: None,
                certificate_digest: None,
                checker_identity: None,
            }),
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
            evidence: VerificationEvidence::new(Some(relation_digest)),
            claim: Some(ObjectClaim {
                context_digest: Some(context_digest),
                certificate_digest: Some(certificate_digest),
                checker_identity: Some(checker_identity),
            }),
        }
    }

    /// The accumulated evidence this label carries.
    pub fn evidence(&self) -> &VerificationEvidence {
        &self.evidence
    }

    /// The level **derived from** the accumulated evidence.
    pub fn level(&self) -> CertificationLevel {
        self.evidence.level()
    }

    /// The digest of the relation this label names, if it names one.
    pub fn relation_digest(&self) -> Option<&str> {
        self.evidence.subject()
    }

    /// The digest of the context of the highest authenticated stage, or the
    /// candidate's claim when no stage exists yet.
    pub fn context_digest(&self) -> Option<&str> {
        self.evidence
            .admission
            .as_ref()
            .map(AdmissionRecord::context_digest)
            .or_else(|| {
                self.evidence
                    .machine
                    .as_ref()
                    .map(CheckedMachineTheorem::context_digest)
            })
            .or_else(|| {
                self.evidence
                    .algebraic
                    .as_ref()
                    .map(CheckedDerivation::context_digest)
            })
            .or_else(|| {
                self.claim
                    .as_ref()
                    .and_then(|claim| claim.context_digest.as_deref())
            })
    }

    /// The digest of the certificate of the highest authenticated stage, or the
    /// candidate's claim when no stage exists yet.
    pub fn certificate_digest(&self) -> Option<&str> {
        self.evidence
            .admission
            .as_ref()
            .map(AdmissionRecord::certificate_digest)
            .or_else(|| {
                self.evidence
                    .machine
                    .as_ref()
                    .map(CheckedMachineTheorem::certificate_digest)
            })
            .or_else(|| {
                self.evidence
                    .algebraic
                    .as_ref()
                    .map(CheckedDerivation::certificate_digest)
            })
            .or_else(|| {
                self.claim
                    .as_ref()
                    .and_then(|claim| claim.certificate_digest.as_deref())
            })
    }

    /// The identity of the checker/admission path of the highest authenticated
    /// stage, or the candidate's claim when no stage exists yet.
    pub fn checker_identity(&self) -> Option<&'static str> {
        self.evidence
            .admission
            .as_ref()
            .map(AdmissionRecord::admission_identity)
            .or_else(|| {
                self.evidence
                    .machine
                    .as_ref()
                    .map(CheckedMachineTheorem::checker_identity)
            })
            .or_else(|| {
                self.evidence
                    .algebraic
                    .as_ref()
                    .map(CheckedDerivation::checker_identity)
            })
            .or_else(|| self.claim.as_ref().and_then(|claim| claim.checker_identity))
    }

    /// Whether this label carries the complete checked object (relation,
    /// context, certificate and checker identity).
    pub fn is_fully_bound(&self) -> bool {
        self.relation_digest().is_some()
            && self.context_digest().is_some()
            && self.certificate_digest().is_some()
            && self.checker_identity().is_some()
    }

    /// Whether this label may contribute to the certified-discovery metric.
    pub fn counts_as_certified_discovery(&self) -> bool {
        self.level().counts_as_certified_discovery()
    }

    /// Whether this label may contribute to the accepted-proof metric.
    pub fn counts_as_accepted_proof(&self) -> bool {
        self.level().counts_as_accepted_proof()
    }

    /// Whether this label includes an algebraic certification.
    pub fn counts_as_algebraic_certification(&self) -> bool {
        self.level().counts_as_algebraic_certification()
    }

    /// Whether this label includes a machine-semantic certification.
    pub fn counts_as_machine_semantic_certification(&self) -> bool {
        self.level().counts_as_machine_semantic_certification()
    }

    /// Raise a candidate to a **kernel-certified** algebraic derivation.
    ///
    /// The witness must have been minted by the elimination checker and must
    /// agree with the relation and with any claim or same-stage evidence the
    /// label already carries.  It must also carry a [`KernelWitness`]: the
    /// kernel theorem's name must be one of the committed conservation lemmas,
    /// its statement digest must equal the committed value, and its
    /// instantiation relation must be the relation being promoted.  A witness
    /// with no kernel verdict is refused here; use
    /// [`DiscoveryLabel::replayed_derivation`] for the explicit lower rung.
    pub fn certified_derivation(
        mut self,
        witness: CertificationWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.prepare_promotion(
            &witness,
            CertificationLevel::CertifiedDerivation,
            ELIMINATION_CHECKER_IDENTITY,
        )?;
        let Some(kernel) = witness.kernel.clone() else {
            return Err(PromotionRefusal::MissingKernelWitness);
        };
        self.check_kernel(&kernel)?;
        self.evidence.algebraic = Some(CheckedDerivation {
            relation_digest: witness.relation_digest,
            context_digest: witness.context_digest,
            certificate_digest: witness.certificate_digest,
            checker_identity: witness.checker_identity,
            kernel: Some(kernel),
        });
        self.claim = None;
        Ok(self)
    }

    /// Raise a candidate to the lower **replay** rung: the Rust checker
    /// replayed the relation exactly, but no kernel witness was supplied.
    ///
    /// The same digest checks as [`DiscoveryLabel::certified_derivation`] are
    /// applied to the Rust object; any attached kernel verdict is deliberately
    /// not recorded, so this method can never mint a `CertifiedDerivation`.
    pub fn replayed_derivation(
        mut self,
        witness: CertificationWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.prepare_promotion(
            &witness,
            CertificationLevel::ReplayedDerivation,
            ELIMINATION_CHECKER_IDENTITY,
        )?;
        self.evidence.algebraic = Some(CheckedDerivation {
            relation_digest: witness.relation_digest,
            context_digest: witness.context_digest,
            certificate_digest: witness.certificate_digest,
            checker_identity: witness.checker_identity,
            kernel: None,
        });
        self.claim = None;
        Ok(self)
    }

    /// Check a kernel witness against the committed digests and the relation
    /// being promoted.
    fn check_kernel(&self, kernel: &KernelWitness) -> Result<(), PromotionRefusal> {
        let subject = self
            .evidence
            .subject()
            .expect("promotion already refused an unbound candidate");
        if kernel.instantiation_relation() != subject {
            return Err(PromotionRefusal::KernelRelationMismatch {
                candidate: subject.to_string(),
                witness: kernel.instantiation_relation().to_string(),
            });
        }
        let Some(recorded) = recorded_kernel_statement_digest(kernel.theorem()) else {
            return Err(PromotionRefusal::KernelTheoremUnknown {
                theorem: kernel.theorem().to_string(),
            });
        };
        if recorded != kernel.statement_digest() {
            return Err(PromotionRefusal::KernelDigestMismatch {
                theorem: kernel.theorem().to_string(),
                expected: recorded.to_string(),
                witness: kernel.statement_digest().to_string(),
            });
        }
        Ok(())
    }

    /// Add a machine-semantic stage against a witness minted by a
    /// machine-semantic check.
    ///
    /// The witness must name the same relation.  It is compared only with a
    /// previously recorded machine-semantic stage (or, before the first stage,
    /// with the candidate's claim); it is deliberately **not** compared with the
    /// algebraic stage's checker identity, so a genuine progression from an
    /// elimination certificate to a machine-semantic theorem is not refused
    /// merely because the checker identity changes.
    pub fn machine_semantic_certified(
        mut self,
        witness: MachineSemanticWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.prepare_promotion(
            &witness,
            CertificationLevel::MachineSemanticCertified,
            MACHINE_SEMANTIC_CHECKER_IDENTITY,
        )?;
        self.evidence.machine = Some(CheckedMachineTheorem {
            relation_digest: witness.relation_digest,
            context_digest: witness.context_digest,
            certificate_digest: witness.certificate_digest,
            checker_identity: witness.checker_identity,
        });
        self.claim = None;
        Ok(self)
    }

    /// Add an admission stage against a witness minted by the trusted-base
    /// admission path.
    ///
    /// Admission adds its own record to the evidence; it keeps the algebraic
    /// and machine-semantic stages instead of replacing them.  A label that
    /// names no relation cannot be admitted, and an admission record for another
    /// object cannot promote it.
    pub fn admitted_theorem(
        mut self,
        witness: AdmissionWitness,
    ) -> Result<DiscoveryLabel, PromotionRefusal> {
        self.prepare_promotion(
            &witness,
            CertificationLevel::AdmittedTheorem,
            ADMISSION_RECORD_IDENTITY,
        )?;
        self.evidence.admission = Some(AdmissionRecord {
            relation_digest: witness.relation_digest,
            context_digest: witness.context_digest,
            certificate_digest: witness.certificate_digest,
            admission_identity: witness.admission_identity,
        });
        self.claim = None;
        Ok(self)
    }

    /// Validate a witness against the relation and against the binding for the
    /// stage it is about.  The binding is the stage's own recorded evidence when
    /// it already exists, otherwise the candidate's claim.  A preceding stage of
    /// a *different* kind is never used to reject the witness.
    fn prepare_promotion<W: WitnessBinding>(
        &self,
        witness: &W,
        level: CertificationLevel,
        expected_checker: &'static str,
    ) -> Result<(), PromotionRefusal> {
        let Some(subject) = self.evidence.subject() else {
            return Err(PromotionRefusal::CandidateIsUnbound);
        };
        if witness.checker_identity() != expected_checker {
            return Err(PromotionRefusal::CheckerMismatch {
                expected: expected_checker,
                found: witness.checker_identity(),
            });
        }
        if witness.relation_digest() != subject {
            return Err(PromotionRefusal::RelationMismatch {
                candidate: subject.to_string(),
                witness: witness.relation_digest().to_string(),
            });
        }
        if let Some((context, certificate, checker)) = self.evidence.stage_binding(level) {
            self.check_binding(witness, Some(context), Some(certificate), Some(checker))?;
        } else if let Some(claim) = &self.claim {
            self.check_binding(
                witness,
                claim.context_digest.as_deref(),
                claim.certificate_digest.as_deref(),
                claim.checker_identity,
            )?;
        }
        Ok(())
    }

    fn check_binding<W: WitnessBinding>(
        &self,
        witness: &W,
        context: Option<&str>,
        certificate: Option<&str>,
        checker: Option<&'static str>,
    ) -> Result<(), PromotionRefusal> {
        if let Some(context) = context {
            if witness.context_digest() != context {
                return Err(PromotionRefusal::ContextMismatch {
                    candidate: context.to_string(),
                    witness: witness.context_digest().to_string(),
                });
            }
        }
        if let Some(certificate) = certificate {
            if witness.certificate_digest() != certificate {
                return Err(PromotionRefusal::CertificateMismatch {
                    candidate: certificate.to_string(),
                    witness: witness.certificate_digest().to_string(),
                });
            }
        }
        if let Some(checker) = checker {
            if checker != witness.checker_identity() {
                return Err(PromotionRefusal::CheckerMismatch {
                    expected: checker,
                    found: witness.checker_identity(),
                });
            }
        }
        Ok(())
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
    /// A `CertifiedDerivation` was requested from a witness that carries no
    /// kernel verdict.  Use the explicit replay rung instead.
    MissingKernelWitness,
    /// The kernel witness names a theorem that is not in the committed
    /// `conservation-lemmas.json`, so no statement has been bound for it.
    KernelTheoremUnknown { theorem: String },
    /// The kernel witness's statement digest does not match the committed
    /// digest for its theorem (a tampered or stale witness).
    KernelDigestMismatch {
        theorem: String,
        expected: String,
        witness: String,
    },
    /// The kernel theorem was bound to a different relation than the one the
    /// candidate is promoting.
    KernelRelationMismatch { candidate: String, witness: String },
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
            PromotionRefusal::MissingKernelWitness => write!(
                f,
                "the witness carries no kernel verdict; a Rust-only replay is not a certified derivation"
            ),
            PromotionRefusal::KernelTheoremUnknown { theorem } => write!(
                f,
                "the kernel theorem `{theorem}` has no committed statement digest"
            ),
            PromotionRefusal::KernelDigestMismatch {
                theorem,
                expected,
                witness,
            } => write!(
                f,
                "the kernel theorem `{theorem}` has committed digest {expected} but the witness carries {witness}"
            ),
            PromotionRefusal::KernelRelationMismatch { candidate, witness } => write!(
                f,
                "the kernel witness instantiates the theorem at relation {witness} but the candidate promotes {candidate}"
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
    kernel: Option<KernelWitness>,
}

impl CertificationWitness {
    /// Mint a witness from the object a checker actually verified.  Only the
    /// checking paths in this crate may call this.  The witness carries no
    /// kernel verdict; [`CertificationWitness::with_kernel`] attaches one.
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
            kernel: None,
        }
    }

    /// Attach the kernel's verdict for this object.  The witness is still
    /// validated by promotion: the theorem name must be recorded, its digest
    /// must match the committed value, and its instantiation relation must be
    /// the relation this witness verified.
    pub fn with_kernel(mut self, kernel: KernelWitness) -> CertificationWitness {
        self.kernel = Some(kernel);
        self
    }

    /// The kernel verdict attached to this witness, if any.
    pub fn kernel(&self) -> Option<&KernelWitness> {
        self.kernel.as_ref()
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

    /// The committed kernel verdict for `relation`, as `MONT_PROLOGUE_FOLD`.
    fn kernel_witness_for(relation: &LinearEquation) -> KernelWitness {
        KernelWitness::new(
            "MONT_PROLOGUE_FOLD",
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
            super::relation_digest(relation),
        )
    }

    /// A Rust witness with the committed kernel verdict attached.
    fn certified_witness_for(relation: &LinearEquation) -> CertificationWitness {
        witness_for(relation).with_kernel(kernel_witness_for(relation))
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
            .certified_derivation(certified_witness_for(&relation))
            .expect("the witness names the same relation and carries the kernel verdict");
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
        let stage = label
            .evidence()
            .algebraic()
            .expect("the algebraic stage is recorded");
        let kernel = stage.kernel().expect("the kernel verdict is recorded");
        assert_eq!(kernel.theorem(), "MONT_PROLOGUE_FOLD");
        assert_eq!(
            kernel.statement_digest(),
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST
        );
        assert_eq!(
            kernel.instantiation_relation(),
            super::relation_digest(&relation)
        );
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
        let witness = certified_witness_for(&certified);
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
            .certified_derivation(certified_witness_for(&relation))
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
        )
        .with_kernel(kernel_witness_for(&relation));
        let refusal = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(wrong)
            .expect_err("the witness must come from the elimination checker");
        assert!(matches!(refusal, PromotionRefusal::CheckerMismatch { .. }));
    }

    #[test]
    fn the_metrics_are_distinct_dimensions() {
        let levels = [
            CertificationLevel::DerivedCandidate,
            CertificationLevel::ReplayedDerivation,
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
    fn candidate_is_below_replayed_is_below_certified_is_below_machine_semantic_is_below_admitted()
    {
        assert!(CertificationLevel::DerivedCandidate.at_least(CertificationLevel::DerivedCandidate));
        assert!(
            !CertificationLevel::DerivedCandidate.at_least(CertificationLevel::ReplayedDerivation)
        );
        assert!(
            !CertificationLevel::DerivedCandidate.at_least(CertificationLevel::CertifiedDerivation)
        );
        assert!(
            CertificationLevel::ReplayedDerivation.at_least(CertificationLevel::DerivedCandidate)
        );
        assert!(!CertificationLevel::ReplayedDerivation
            .at_least(CertificationLevel::CertifiedDerivation));
        assert!(
            CertificationLevel::CertifiedDerivation.at_least(CertificationLevel::DerivedCandidate)
        );
        assert!(CertificationLevel::CertifiedDerivation
            .at_least(CertificationLevel::ReplayedDerivation));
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
            CertificationLevel::ReplayedDerivation,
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
        match claiming.certified_derivation(certified_witness_for(&relation)) {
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
        match claiming.certified_derivation(certified_witness_for(&relation)) {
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
            .certified_derivation(certified_witness_for(&relation))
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
            .certified_derivation(certified_witness_for(&relation))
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
        )
        .with_kernel(KernelWitness::new(
            "MONT_PROLOGUE_FOLD",
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
            digest.clone(),
        ));
        assert!(
            first.certified_derivation(witness_for_second).is_err(),
            "the witness must refuse a label that claims a different certificate"
        );

        let witness_for_first = CertificationWitness::mint(
            digest.clone(),
            "context".to_string(),
            "first-certificate".to_string(),
            ELIMINATION_CHECKER_IDENTITY,
        )
        .with_kernel(KernelWitness::new(
            "MONT_PROLOGUE_FOLD",
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
            digest,
        ));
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

    /// A tiny but genuine elimination certificate: one equation replayed with
    /// multiplier `1` reproduces its own (single-term) result relation.
    fn simple_certificate() -> super::super::check::EliminationCertificate {
        use super::super::check::{CertificateEquation, CertificateTerm, EliminationCertificate};

        let term = |name: &str| CertificateTerm {
            quantity: Quantity::value(name),
            coefficient: BasePoly::constant(1),
        };
        EliminationCertificate {
            base_bits: 64,
            equations: vec![CertificateEquation {
                label: "the premise".to_string(),
                terms: vec![term("a")],
            }],
            multipliers: vec![BasePoly::constant(1)],
            eliminated: Vec::new(),
            result: CertificateEquation {
                label: "the result".to_string(),
                terms: vec![term("a")],
            },
            side_conditions: Vec::new(),
        }
    }

    // T11.63.2 — the full ladder.  Each stage adds its own authenticated evidence
    // and keeps the evidence of the stages before it.  The checker identity
    // changes from elimination to machine-semantic to admission, and that is
    // expected: a legitimate progression must never be refused with a
    // `CheckerMismatch` merely because the identity changed.
    #[test]
    fn the_certification_ladder_accumulates_evidence_without_a_checker_mismatch() {
        let certificate = simple_certificate();
        let witness = certificate
            .certify()
            .expect("the simple elimination certificate replays");
        let relation = certificate.result.to_relation();
        let subject = super::relation_digest(&relation);
        let witness = witness.with_kernel(KernelWitness::new(
            "RADIX_FOLD",
            RADIX_FOLD_STATEMENT_DIGEST,
            subject.clone(),
        ));

        let candidate = DiscoveryLabel::for_relation(&relation);
        assert_eq!(candidate.level(), CertificationLevel::DerivedCandidate);
        assert!(candidate.evidence().is_empty());
        assert!(candidate.evidence().has_construction_provenance());

        let algebraic = candidate
            .certified_derivation(witness)
            .expect("the replayed certificate authenticates the algebraic stage");
        assert_eq!(algebraic.level(), CertificationLevel::CertifiedDerivation);
        let algebraic_stage = algebraic
            .evidence()
            .algebraic()
            .expect("the algebraic stage is recorded")
            .clone();
        assert_eq!(
            algebraic_stage.checker_identity(),
            ELIMINATION_CHECKER_IDENTITY
        );
        assert_eq!(
            algebraic_stage
                .kernel()
                .expect("the kernel witness is recorded")
                .theorem(),
            "RADIX_FOLD"
        );
        assert!(algebraic.evidence().machine().is_none());
        assert!(algebraic.evidence().admission().is_none());

        let machine_context = "machine-context".to_string();
        let machine_certificate = "machine-certificate".to_string();
        let machine = algebraic
            .machine_semantic_certified(MachineSemanticWitness::mint(
                subject.clone(),
                machine_context.clone(),
                machine_certificate.clone(),
                MACHINE_SEMANTIC_CHECKER_IDENTITY,
            ))
            .expect("a machine-semantic stage is added without a checker mismatch");
        assert_eq!(
            machine.level(),
            CertificationLevel::MachineSemanticCertified
        );
        assert_eq!(
            machine.evidence().algebraic(),
            Some(&algebraic_stage),
            "the earlier algebraic evidence is preserved"
        );
        let machine_stage = machine
            .evidence()
            .machine()
            .expect("the machine-semantic stage is recorded")
            .clone();
        assert_eq!(
            machine_stage.checker_identity(),
            MACHINE_SEMANTIC_CHECKER_IDENTITY
        );
        assert_eq!(machine_stage.context_digest(), machine_context);
        assert!(machine.counts_as_accepted_proof());

        let admission_context = "admission-context".to_string();
        let admission_certificate = "admission-certificate".to_string();
        let admitted = machine
            .admitted_theorem(AdmissionWitness::mint(
                subject,
                admission_context,
                admission_certificate,
                ADMISSION_RECORD_IDENTITY,
            ))
            .expect("admission preserves the earlier stages");
        assert_eq!(admitted.level(), CertificationLevel::AdmittedTheorem);
        assert_eq!(admitted.evidence().algebraic(), Some(&algebraic_stage));
        assert_eq!(admitted.evidence().machine(), Some(&machine_stage));
        assert_eq!(
            admitted
                .evidence()
                .admission()
                .expect("the admission record is recorded")
                .admission_identity(),
            ADMISSION_RECORD_IDENTITY
        );
        assert_eq!(admitted.checker_identity(), Some(ADMISSION_RECORD_IDENTITY));
        assert!(admitted.counts_as_certified_discovery());
        assert!(admitted.counts_as_accepted_proof());
    }

    // T11.65.3 (a) — a promotion that carries the recorded kernel witness is a
    // `CertifiedDerivation`, and the kernel verdict is retained with the stage.
    #[test]
    fn a_recorded_kernel_witness_promotes_to_a_certified_derivation() {
        let relation = relation("a");
        let digest = super::relation_digest(&relation);
        let kernel = KernelWitness::new(
            "MONT_PROLOGUE_FOLD",
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
            digest.clone(),
        );
        let label = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(witness_for(&relation).with_kernel(kernel))
            .expect("the recorded kernel witness names the same relation");
        assert_eq!(label.level(), CertificationLevel::CertifiedDerivation);
        assert!(label.counts_as_certified_discovery());
        assert!(label.counts_as_algebraic_certification());
        let stage = label
            .evidence()
            .algebraic()
            .expect("the algebraic stage is recorded");
        let recorded = stage.kernel().expect("the kernel verdict is recorded");
        assert_eq!(recorded.theorem(), "MONT_PROLOGUE_FOLD");
        assert_eq!(
            recorded.statement_digest(),
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST
        );
        assert_eq!(recorded.instantiation_relation(), digest);
    }

    // T11.65.3 (b) — a Rust-only replay is recorded one rung lower, and the
    // certified constructor refuses a witness that carries no kernel verdict.
    #[test]
    fn a_rust_only_replay_is_below_certified() {
        let relation = relation("a");
        let replay = DiscoveryLabel::for_relation(&relation)
            .replayed_derivation(witness_for(&relation))
            .expect("the replay names the same relation");
        assert_eq!(replay.level(), CertificationLevel::ReplayedDerivation);
        assert!(!replay.counts_as_certified_discovery());
        assert!(!replay.counts_as_algebraic_certification());
        assert_eq!(
            replay
                .evidence()
                .algebraic()
                .expect("the algebraic stage is recorded")
                .kernel(),
            None,
            "a Rust-only replay records no kernel verdict"
        );

        let refusal = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(witness_for(&relation))
            .expect_err("certified requires a kernel witness");
        assert_eq!(refusal, PromotionRefusal::MissingKernelWitness);
    }

    // T11.65.3 (c) — a tampered theorem digest is refused, even when the
    // theorem name and the instantiation relation are otherwise right.
    #[test]
    fn a_tampered_kernel_digest_is_refused() {
        let relation = relation("a");
        let tampered = KernelWitness::new(
            "MONT_PROLOGUE_FOLD",
            "0".repeat(64),
            super::relation_digest(&relation),
        );
        let refusal = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(witness_for(&relation).with_kernel(tampered))
            .expect_err("the digest does not match the committed statement");
        match refusal {
            PromotionRefusal::KernelDigestMismatch {
                theorem,
                expected,
                witness,
            } => {
                assert_eq!(theorem, "MONT_PROLOGUE_FOLD");
                assert_eq!(expected, MONT_PROLOGUE_FOLD_STATEMENT_DIGEST);
                assert_ne!(witness, expected);
            }
            other => panic!("expected a kernel digest mismatch, got {other:?}"),
        }
    }

    // T11.65.3 (d) — a witness that binds the theorem to another relation
    // cannot promote this one, even with the correct statement digest.
    #[test]
    fn a_kernel_witness_for_another_relation_is_refused() {
        let promoted = relation("a");
        let other = relation("b");
        let wrong_relation = KernelWitness::new(
            "MONT_PROLOGUE_FOLD",
            MONT_PROLOGUE_FOLD_STATEMENT_DIGEST,
            super::relation_digest(&other),
        );
        let refusal = DiscoveryLabel::for_relation(&promoted)
            .certified_derivation(witness_for(&promoted).with_kernel(wrong_relation))
            .expect_err("the kernel witness instantiates the theorem at another relation");
        match refusal {
            PromotionRefusal::KernelRelationMismatch { candidate, witness } => {
                assert_eq!(candidate, super::relation_digest(&promoted));
                assert_eq!(witness, super::relation_digest(&other));
                assert_ne!(candidate, witness);
            }
            other => panic!("expected a kernel relation mismatch, got {other:?}"),
        }
    }

    // A witness naming a theorem with no committed statement is refused rather
    // than trusted by name alone.
    #[test]
    fn an_unknown_kernel_theorem_is_refused() {
        let relation = relation("a");
        let unknown = KernelWitness::new(
            "NOT_A_COMMITTED_LEMMA",
            "0".repeat(64),
            super::relation_digest(&relation),
        );
        let refusal = DiscoveryLabel::for_relation(&relation)
            .certified_derivation(witness_for(&relation).with_kernel(unknown))
            .expect_err("the theorem name has no committed digest");
        assert_eq!(
            refusal,
            PromotionRefusal::KernelTheoremUnknown {
                theorem: "NOT_A_COMMITTED_LEMMA".to_string()
            }
        );
    }

    // T11.65.3 (e) — the committed JSON and the constants the code embeds must
    // agree; a drift in either place fails here.
    #[test]
    fn the_committed_conservation_digests_match_the_embedded_constants() {
        for (name, expected) in [
            ("MONT_PROLOGUE_FOLD", MONT_PROLOGUE_FOLD_STATEMENT_DIGEST),
            ("M5_EQUIVALENCE", M5_EQUIVALENCE_STATEMENT_DIGEST),
            ("OUTER_SHIFT_FOLD", OUTER_SHIFT_FOLD_STATEMENT_DIGEST),
            ("RADIX_FOLD", RADIX_FOLD_STATEMENT_DIGEST),
        ] {
            assert_eq!(
                recorded_kernel_statement_digest(name),
                Some(expected),
                "conservation-lemmas.json drifted from the embedded {name} digest"
            );
        }
        assert_eq!(recorded_kernel_statement_digest("NOT_A_THEOREM"), None);
    }

    // T11.63.2 — the relation digest is pinned to the explicit canonical
    // encoding, not to a `Debug` rendering.  A change of derive or of field
    // order must not move it.
    #[test]
    fn relation_digest_is_pinned_to_the_canonical_encoding() {
        let mut relation = LinearEquation::zero();
        relation.add_term(Quantity::value("a"), BasePoly::constant(2));
        relation.add_term(Quantity::value("b"), BasePoly::base_pow(1));
        assert_eq!(
            super::relation_digest(&relation),
            "f0fb9f47d55677ef2f2691e03a80063bdd69dbde6a661e9830c3e3ac08ff0ff0",
            "the canonical encoding is pinned; update only with a deliberate encoding change"
        );
    }

    // Term insertion order changes the `Debug` rendering but not the canonical
    // digest: the encoding visits the canonical monomial map in fixed order.
    #[test]
    fn relation_digest_does_not_move_with_term_order_or_debug() {
        let mut first = LinearEquation::zero();
        first.add_term(Quantity::value("a"), BasePoly::constant(2));
        first.add_term(Quantity::value("b"), BasePoly::base_pow(1));

        let mut reordered = LinearEquation::zero();
        reordered.add_term(Quantity::value("b"), BasePoly::base_pow(1));
        reordered.add_term(Quantity::value("a"), BasePoly::constant(2));

        assert_ne!(
            format!("{first:?}"),
            format!("{reordered:?}"),
            "the Debug rendering follows insertion order"
        );
        assert_eq!(
            super::relation_digest(&first),
            super::relation_digest(&reordered),
            "the canonical encoding is fixed-order and derive-independent"
        );
    }
}
