//! T11.120.9 — production snapshot trust boundary, transitive provenance
//! closure and dependency-directed invalidation.
//!
//! Restore invariant implemented here:
//!
//! ```text
//! Restore(s, c) = Ok(v) => Valid(v) & Applicable(v, c) & Admissible(v, c)
//! ```
//!
//! * **Valid(v)** is enforced by the type: a [`Snapshot`] can only be created
//!   by the private-constructor validated builder or by
//!   [`Snapshot::from_canonical_json`] / [`Snapshot::from_json_checked`], which
//!   reject malformed, non-canonical, duplicate-key, floating-point, extra-key,
//!   digest-mismatched, cyclic, dangling, unreachable, pin-inconsistent and
//!   provenance-inconsistent input. There is no unchecked or lenient
//!   deserialization path.
//! * **Applicable(v, c)** is checked separately by [`check_applicable`]
//!   (kernel fingerprint, semantic context, tier/knowledge-policy binding,
//!   task/worker/trusted-run scope).
//! * **Admissible(v, c)** is checked separately by [`check_admissible`]: the
//!   knowledge-policy fence is applied to every object in the full dependency
//!   closure and to every provenance record in that closure (including
//!   transitive provenance inherited from dependencies).
//!
//! Mathematical validity and knowledge admissibility are deliberately
//! separate: a snapshot may be structurally/mathematically valid while its
//! closed provenance or payload carries prohibited target knowledge, in which
//! case restore refuses with [`TrustRefusal::Inadmissible`], never
//! [`TrustRefusal::Invalid`].
//!
//! Provenance is propagated transitively over the object graph:
//! `P(v) = P_local(v) ∪ ⋃ P(u_i)` for every dependency `u_i` of `v`, for every
//! mathematical object kind (relationships, bounds, certificates,
//! canonicalisation, DSFB, lemmas and nested snapshots).
//!
//! Dependency-directed invalidation ([`invalidate`]) replaces a dependency and
//! computes the forward dependent closure. Unaffected objects are preserved by
//! the independent dependency condition "not reachable from any change".
//! Affected objects are preserved only when an independently established
//! equivalence claim ([`EquivalenceClaim::establish`], re-verified from
//! contents on every invalidation, never trusted as a hash comparison) holds
//! for every changed dependency, their pins still match the new semantic or
//! content identities, and none of their dependencies was invalidated.
//!
//! This module is a native Rust trust-boundary library built on the existing
//! `math_state_snapshot`, `canonical_equivalence` and `arith_derive` modules.
//! It is not on the HOL Light verdict path and does not marshal kernel state;
//! see the T11.120.9 receipt for the exact production-wiring blocker.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::tools::arith_derive::{ExactInt, RangeBound};
use crate::tools::canonical_equivalence::{
    self, KnowledgePolicyFence, PolicyFenceRefusal, ALLOWED_KNOWLEDGE_MODES,
};
use crate::tools::math_state_snapshot;
use crate::tools::py_json::{self, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const TASK: &str = "T11.120.9";
pub const PROTOCOL: &str = "tekmerion-snapshot-trust-boundary";
pub const VERSION: i64 = 1;
pub const SCHEMA: &str = "tekmerion.snapshot-trust-boundary/v1";

/// Every mathematical object kind that carries provenance through the closure.
pub const OBJECT_KINDS: [&str; 7] = [
    "relationship",
    "bound",
    "certificate",
    "canonicalisation",
    "dsfb",
    "lemma",
    "snapshot",
];

/// The invariant discharged by [`restore`], quoted in reports and tests.
pub const RESTORE_INVARIANT: &str =
    "Restore(s,c)=Ok(v) => Valid(v) & Applicable(v,c) & Admissible(v,c)";

// ---------------------------------------------------------------------------
// Refusal type and small helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustRefusal {
    /// Input could not be parsed or had a malformed wire shape.
    Malformed { reason: String, detail: String },
    /// Structural/mathematical validity failed (Valid(v) is false).
    Invalid { reason: String, detail: String },
    /// Snapshot is valid but not applicable to this context.
    Inapplicable { reason: String, detail: String },
    /// Snapshot is valid and applicable but knowledge-admissibility refused.
    Inadmissible { reason: String, detail: String },
    /// A policy document could not be loaded or was malformed.
    Policy { reason: String, detail: String },
}

impl TrustRefusal {
    pub fn reason(&self) -> &str {
        match self {
            TrustRefusal::Malformed { reason, .. }
            | TrustRefusal::Invalid { reason, .. }
            | TrustRefusal::Inapplicable { reason, .. }
            | TrustRefusal::Inadmissible { reason, .. }
            | TrustRefusal::Policy { reason, .. } => reason,
        }
    }

    pub fn detail(&self) -> &str {
        match self {
            TrustRefusal::Malformed { detail, .. }
            | TrustRefusal::Invalid { detail, .. }
            | TrustRefusal::Inapplicable { detail, .. }
            | TrustRefusal::Inadmissible { detail, .. }
            | TrustRefusal::Policy { detail, .. } => detail,
        }
    }

    pub fn stage(&self) -> &'static str {
        match self {
            TrustRefusal::Malformed { .. } => "malformed",
            TrustRefusal::Invalid { .. } => "invalid",
            TrustRefusal::Inapplicable { .. } => "inapplicable",
            TrustRefusal::Inadmissible { .. } => "inadmissible",
            TrustRefusal::Policy { .. } => "policy",
        }
    }
}

impl fmt::Display for TrustRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} ({})", self.stage(), self.reason(), self.detail())
    }
}

impl std::error::Error for TrustRefusal {}

pub type TrustResult<T> = Result<T, TrustRefusal>;

fn malformed<T>(reason: impl Into<String>, detail: impl Into<String>) -> TrustResult<T> {
    Err(TrustRefusal::Malformed {
        reason: reason.into(),
        detail: detail.into(),
    })
}

fn invalid<T>(reason: impl Into<String>, detail: impl Into<String>) -> TrustResult<T> {
    Err(TrustRefusal::Invalid {
        reason: reason.into(),
        detail: detail.into(),
    })
}

fn inapplicable<T>(reason: impl Into<String>, detail: impl Into<String>) -> TrustResult<T> {
    Err(TrustRefusal::Inapplicable {
        reason: reason.into(),
        detail: detail.into(),
    })
}

fn inadmissible<T>(reason: impl Into<String>, detail: impl Into<String>) -> TrustResult<T> {
    Err(TrustRefusal::Inadmissible {
        reason: reason.into(),
        detail: detail.into(),
    })
}

fn policy_refusal<T>(reason: impl Into<String>, detail: impl Into<String>) -> TrustResult<T> {
    Err(TrustRefusal::Policy {
        reason: reason.into(),
        detail: detail.into(),
    })
}

fn invalid_refusal(reason: &str, detail: String) -> TrustRefusal {
    TrustRefusal::Invalid {
        reason: reason.to_string(),
        detail,
    }
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_identifier_text(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':'))
}

fn has_control_chars(text: &str) -> bool {
    text.chars().any(|ch| ch.is_control() || ch == '\u{0}')
}

fn exact_keys(value: &J, keys: &[&str]) -> bool {
    match value.as_obj() {
        None => false,
        Some(members) => {
            if members.len() != keys.len() {
                return false;
            }
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            for (key, _) in members {
                if !keys.contains(&key.as_str()) {
                    return false;
                }
                if !seen.insert(key.as_str()) {
                    return false;
                }
            }
            true
        }
    }
}

fn keys_within(value: &J, keys: &[&str]) -> bool {
    match value.as_obj() {
        None => false,
        Some(members) => {
            let mut seen: BTreeSet<&str> = BTreeSet::new();
            for (key, _) in members {
                if !keys.contains(&key.as_str()) {
                    return false;
                }
                if !seen.insert(key.as_str()) {
                    return false;
                }
            }
            true
        }
    }
}

fn reject_floats(value: &J, context: &str) -> TrustResult<()> {
    match value {
        J::Float(_) => invalid("float-not-allowed", context.to_string()),
        J::IntKeyObj(_) => invalid("integer-key-object-not-allowed", context.to_string()),
        J::Arr(items) => {
            for (index, item) in items.iter().enumerate() {
                reject_floats(item, &format!("{context}[{index}]"))?;
            }
            Ok(())
        }
        J::Obj(members) => {
            for (key, item) in members {
                reject_floats(item, &format!("{context}.{key}"))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn strict_parse(text: &str) -> TrustResult<J> {
    let options = ParseOptions {
        reject_duplicates: true,
        reject_floats: true,
        reject_constants: true,
    };
    match py_json::parse(text, options) {
        Ok(value) => Ok(value),
        Err(JsonError::DuplicateKey(key)) => malformed("duplicate-json-key", key),
        Err(JsonError::InvalidConstant(token)) => malformed("non-finite-json", token),
        Err(JsonError::Malformed(message)) => malformed("malformed-json", message),
        Err(JsonError::UnsupportedFloat(message)) => malformed("float-not-allowed", message),
    }
}

fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

fn j_sha(value: &J) -> String {
    sha256::hex(canonical_json(value).as_bytes())
}

fn j_string_array_text(items: &[String]) -> J {
    J::Arr(items.iter().map(|item| J::Str(item.clone())).collect())
}

// ---------------------------------------------------------------------------
// Object identifiers, kinds and provenance
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(String);

impl ObjectId {
    pub fn parse(text: &str) -> TrustResult<ObjectId> {
        if !is_identifier_text(text) {
            return invalid("object-id-schema", text.to_string());
        }
        Ok(ObjectId(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectKind {
    Relationship,
    Bound,
    Certificate,
    Canonicalisation,
    Dsfb,
    Lemma,
    Snapshot,
}

impl ObjectKind {
    pub fn name(self) -> &'static str {
        match self {
            ObjectKind::Relationship => "relationship",
            ObjectKind::Bound => "bound",
            ObjectKind::Certificate => "certificate",
            ObjectKind::Canonicalisation => "canonicalisation",
            ObjectKind::Dsfb => "dsfb",
            ObjectKind::Lemma => "lemma",
            ObjectKind::Snapshot => "snapshot",
        }
    }

    pub fn parse(text: &str) -> TrustResult<ObjectKind> {
        match text {
            "relationship" => Ok(ObjectKind::Relationship),
            "bound" => Ok(ObjectKind::Bound),
            "certificate" => Ok(ObjectKind::Certificate),
            "canonicalisation" => Ok(ObjectKind::Canonicalisation),
            "dsfb" => Ok(ObjectKind::Dsfb),
            "lemma" => Ok(ObjectKind::Lemma),
            "snapshot" => Ok(ObjectKind::Snapshot),
            other => invalid("object-kind", other.to_string()),
        }
    }
}

/// One local provenance assertion. The digest pins the source record; the
/// origin must be an allowed provenance source for the restored mode.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProvenanceRecord {
    origin: String,
    digest: String,
    detail: String,
}

impl ProvenanceRecord {
    pub fn new(origin: &str, digest: &str, detail: &str) -> TrustResult<ProvenanceRecord> {
        if !is_identifier_text(origin) {
            return invalid("provenance-origin-schema", origin.to_string());
        }
        if !is_hex64(digest) {
            return invalid("provenance-digest-schema", digest.to_string());
        }
        if detail.len() > 512 || has_control_chars(detail) {
            return invalid("provenance-detail-schema", detail.to_string());
        }
        Ok(ProvenanceRecord {
            origin: origin.to_string(),
            digest: digest.to_string(),
            detail: detail.to_string(),
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }

    fn to_json(&self) -> J {
        J::obj(vec![
            ("origin", J::str(self.origin.clone())),
            ("digest", J::str(self.digest.clone())),
            ("detail", J::str(self.detail.clone())),
        ])
    }

    fn from_json(value: &J, context: &str) -> TrustResult<ProvenanceRecord> {
        if !exact_keys(value, &["origin", "digest", "detail"]) {
            return invalid("provenance-record-schema", context.to_string());
        }
        let origin = require_str(value, "origin", context)?;
        let digest = require_str(value, "digest", context)?;
        let detail = require_str(value, "detail", context)?;
        ProvenanceRecord::new(origin, digest, detail).map_err(|error| TrustRefusal::Invalid {
            reason: error.reason().to_string(),
            detail: format!("{context}: {}", error.detail()),
        })
    }
}

/// A validated, non-empty set of provenance records (a local provenance set or
/// a transitive closure). Private field: cannot be forged.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProvenanceClosure {
    records: BTreeSet<ProvenanceRecord>,
}

impl ProvenanceClosure {
    pub fn from_records(
        records: impl IntoIterator<Item = ProvenanceRecord>,
    ) -> TrustResult<ProvenanceClosure> {
        let mut set: BTreeSet<ProvenanceRecord> = BTreeSet::new();
        for record in records {
            if !set.insert(record) {
                return invalid("duplicate-provenance-record", "duplicate record in set");
            }
        }
        if set.is_empty() {
            return invalid("empty-provenance", "provenance set must be non-empty");
        }
        Ok(ProvenanceClosure { records: set })
    }

    fn from_set(records: BTreeSet<ProvenanceRecord>) -> ProvenanceClosure {
        ProvenanceClosure { records }
    }

    pub fn records(&self) -> &BTreeSet<ProvenanceRecord> {
        &self.records
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn contains(&self, record: &ProvenanceRecord) -> bool {
        self.records.contains(record)
    }

    pub fn union(&self, other: &ProvenanceClosure) -> ProvenanceClosure {
        let mut merged = self.records.clone();
        for record in &other.records {
            merged.insert(record.clone());
        }
        ProvenanceClosure { records: merged }
    }

    pub fn to_json(&self) -> J {
        J::Arr(self.records.iter().map(ProvenanceRecord::to_json).collect())
    }

    fn parse_canonical(value: &J, context: &str) -> TrustResult<ProvenanceClosure> {
        let items = match value.as_arr() {
            Some(items) => items,
            None => return invalid("provenance-array-schema", context.to_string()),
        };
        let mut parsed: Vec<ProvenanceRecord> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let record = ProvenanceRecord::from_json(item, &format!("{context}[{index}]"))?;
            if let Some(previous) = parsed.last() {
                if previous >= &record {
                    return invalid(
                        "provenance-not-canonical",
                        format!("{context}[{index}] is not strictly sorted/unique"),
                    );
                }
            }
            parsed.push(record);
        }
        if parsed.is_empty() {
            return invalid("empty-provenance", context.to_string());
        }
        Ok(ProvenanceClosure {
            records: parsed.into_iter().collect(),
        })
    }

    fn to_record_vec(&self) -> Vec<ProvenanceRecord> {
        self.records.iter().cloned().collect()
    }
}

// ---------------------------------------------------------------------------
// Pins and payload validation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinMode {
    /// Pin the dependency's semantic identity (canonical replay fingerprint for
    /// bounds/canonicalisation; content digest for other kinds).
    Semantic,
    /// Pin the dependency's exact content digest (a byte-identity dependency).
    Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    id: ObjectId,
    identity: String,
    mode: PinMode,
}

impl Pin {
    pub fn new(id: &str, identity: &str, mode: PinMode) -> TrustResult<Pin> {
        let id = ObjectId::parse(id)?;
        if !is_hex64(identity) {
            return invalid("pin-identity-schema", identity.to_string());
        }
        Ok(Pin {
            id,
            identity: identity.to_string(),
            mode,
        })
    }

    pub fn id(&self) -> &ObjectId {
        &self.id
    }

    pub fn identity(&self) -> &str {
        &self.identity
    }

    pub fn mode(&self) -> PinMode {
        self.mode
    }
}
/// Build a payload object for a mathematical object.
pub fn make_payload(statement: &str, data: J, pins: Vec<J>) -> J {
    if pins.is_empty() {
        J::obj(vec![("statement", J::str(statement)), ("data", data)])
    } else {
        J::obj(vec![
            ("statement", J::str(statement)),
            ("data", data),
            ("pins", J::Arr(pins)),
        ])
    }
}

/// Build a pin JSON value for [`make_payload`].
pub fn make_pin(id: &str, identity: &str, mode: PinMode) -> J {
    J::obj(vec![
        ("id", J::str(id)),
        ("identity", J::str(identity)),
        (
            "mode",
            J::str(match mode {
                PinMode::Semantic => "semantic",
                PinMode::Content => "content",
            }),
        ),
    ])
}

fn require_str<'a>(value: &'a J, key: &str, context: &str) -> TrustResult<&'a str> {
    match value.get(key) {
        Some(J::Str(text)) => Ok(text),
        _ => invalid("field-missing", format!("{context}.{key}")),
    }
}

fn payload_statement(payload: &J) -> TrustResult<&str> {
    match payload.get("statement") {
        Some(J::Str(text)) if !text.is_empty() && !has_control_chars(text) => Ok(text),
        _ => invalid(
            "payload-statement-schema",
            "statement must be a non-empty string",
        ),
    }
}

fn payload_data(payload: &J) -> TrustResult<&J> {
    match payload.get("data") {
        Some(data @ J::Obj(_)) => Ok(data),
        _ => invalid("payload-data-schema", "data must be an object"),
    }
}

fn parse_pins(payload: &J) -> TrustResult<Vec<Pin>> {
    let value = match payload.get("pins") {
        Some(value) => value,
        None => return Ok(Vec::new()),
    };
    let items = match value.as_arr() {
        Some(items) => items,
        None => return invalid("pins-schema", "pins must be an array"),
    };
    let mut pins: Vec<Pin> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if !exact_keys(item, &["id", "identity", "mode"]) {
            return invalid("pin-schema", format!("pins[{index}]"));
        }
        let id = require_str(item, "id", &format!("pins[{index}]"))?;
        let identity = require_str(item, "identity", &format!("pins[{index}]"))?;
        let mode = match require_str(item, "mode", &format!("pins[{index}]"))? {
            "semantic" => PinMode::Semantic,
            "content" => PinMode::Content,
            other => return invalid("pin-mode", format!("pins[{index}].mode={other}")),
        };
        let pin = Pin::new(id, identity, mode)?;
        if let Some(previous) = pins.last() {
            if previous.id >= pin.id {
                return invalid(
                    "pins-not-canonical",
                    format!("pins[{index}] is not strictly sorted/unique by id"),
                );
            }
        }
        pins.push(pin);
    }
    Ok(pins)
}

/// Parse a bound payload into the existing `arith_derive::RangeBound`.
fn parse_bound_payload(data: &J) -> TrustResult<RangeBound> {
    if !exact_keys(data, &["bound"]) {
        return invalid("bound-data-schema", "bound data requires exactly `bound`");
    }
    let bound = match data.get("bound") {
        Some(value @ J::Obj(_)) => value,
        _ => return invalid("bound-schema", "bound must be an object"),
    };
    let kind = require_str(bound, "kind", "bound")?;
    let parsed = match kind {
        "constant" => {
            if !exact_keys(bound, &["kind", "value"]) {
                return invalid("bound-schema", "constant bound keys");
            }
            let text = require_str(bound, "value", "bound")?;
            let value = ExactInt::from_decimal(text)
                .ok_or_else(|| invalid_refusal("bound-value-schema", text.to_string()))?;
            if value.to_string() != text {
                return invalid("bound-value-not-canonical", text.to_string());
            }
            RangeBound::Const(value)
        }
        "between" => {
            if !exact_keys(bound, &["kind", "low", "high"]) {
                return invalid("bound-schema", "between bound keys");
            }
            let low_text = require_str(bound, "low", "bound")?;
            let high_text = require_str(bound, "high", "bound")?;
            let low = ExactInt::from_decimal(low_text)
                .ok_or_else(|| invalid_refusal("bound-value-schema", low_text.to_string()))?;
            let high = ExactInt::from_decimal(high_text)
                .ok_or_else(|| invalid_refusal("bound-value-schema", high_text.to_string()))?;
            if low.to_string() != low_text || high.to_string() != high_text {
                return invalid(
                    "bound-value-not-canonical",
                    "low/high not canonical decimal",
                );
            }
            if low > high {
                return invalid("bound-interval-inverted", "low > high");
            }
            RangeBound::Between(low, high)
        }
        "symbolic" => {
            if !exact_keys(bound, &["kind", "symbol"]) {
                return invalid("bound-schema", "symbolic bound keys");
            }
            let text = require_str(bound, "symbol", "bound")?;
            let symbol: u64 = text
                .parse()
                .map_err(|_| invalid_refusal("bound-symbol-schema", text.to_string()))?;
            if symbol.to_string() != text {
                return invalid("bound-symbol-not-canonical", text.to_string());
            }
            RangeBound::Symbolic(symbol)
        }
        other => return invalid("bound-kind", other.to_string()),
    };
    canonical_equivalence::canonicalize_bound(&parsed)
        .map_err(|error| invalid_refusal("bound-canonicalisation-refused", error.to_string()))?;
    Ok(parsed)
}

fn validate_certificate_data(data: &J) -> TrustResult<Vec<ObjectId>> {
    if !exact_keys(data, &["rule", "premises", "conclusion"]) {
        return invalid(
            "certificate-data-schema",
            "certificate data requires exactly rule, premises, conclusion",
        );
    }
    let rule = require_str(data, "rule", "certificate")?;
    if rule.is_empty()
        || rule.len() > 64
        || !rule
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return invalid("certificate-rule-schema", rule.to_string());
    }
    let conclusion = require_str(data, "conclusion", "certificate")?;
    if conclusion.is_empty() || has_control_chars(conclusion) {
        return invalid("certificate-conclusion-schema", "conclusion empty");
    }
    let premises = match data.get("premises") {
        Some(J::Arr(items)) => items,
        _ => return invalid("certificate-premises-schema", "premises must be an array"),
    };
    let mut ids: Vec<ObjectId> = Vec::new();
    for (index, item) in premises.iter().enumerate() {
        let text = match item {
            J::Str(text) => text,
            _ => {
                return invalid(
                    "certificate-premises-schema",
                    format!("premises[{index}] must be a string"),
                )
            }
        };
        let id = ObjectId::parse(text)?;
        if let Some(previous) = ids.last() {
            if previous >= &id {
                return invalid(
                    "certificate-premises-not-canonical",
                    format!("premises[{index}] not strictly sorted/unique"),
                );
            }
        }
        ids.push(id);
    }
    if ids.is_empty() {
        return invalid("certificate-premises-empty", "premises must be non-empty");
    }
    Ok(ids)
}

fn validate_canonicalisation_data(data: &J) -> TrustResult<()> {
    if !exact_keys(data, &["expression"]) {
        return invalid(
            "canonicalisation-data-schema",
            "canonicalisation data requires exactly expression",
        );
    }
    let expression = require_str(data, "expression", "canonicalisation")?;
    if expression.is_empty() || expression.len() > 4096 || has_control_chars(expression) {
        return invalid("canonicalisation-expression-schema", "expression invalid");
    }
    canonical_equivalence::canonicalize_algebraic(expression)
        .map_err(|error| invalid_refusal("canonicalisation-refused", error.to_string()))?;
    Ok(())
}

fn validate_payload(kind: ObjectKind, payload: &J) -> TrustResult<Vec<Pin>> {
    reject_floats(payload, "payload")?;
    if !keys_within(payload, &["statement", "data", "pins"]) {
        return invalid("payload-schema", "payload keys must be statement/data/pins");
    }
    payload_statement(payload)?;
    let data = payload_data(payload)?;
    reject_floats(data, "payload.data")?;
    match kind {
        ObjectKind::Relationship => {
            if !exact_keys(data, &["relation", "operands"]) {
                return invalid(
                    "relationship-data-schema",
                    "relationship data requires exactly relation, operands",
                );
            }
            let relation = require_str(data, "relation", "relationship")?;
            if relation.is_empty()
                || relation.len() > 128
                || !relation
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b' '))
            {
                return invalid("relationship-relation-schema", relation.to_string());
            }
            let operands = match data.get("operands") {
                Some(J::Arr(items)) => items,
                _ => return invalid("relationship-operands-schema", "operands must be array"),
            };
            if operands.len() < 2 {
                return invalid(
                    "relationship-operands-count",
                    "a relationship needs at least two operands",
                );
            }
            for (index, item) in operands.iter().enumerate() {
                match item {
                    J::Str(text) if !text.is_empty() && text.len() <= 128 => {}
                    _ => {
                        return invalid("relationship-operand-schema", format!("operands[{index}]"))
                    }
                }
            }
        }
        ObjectKind::Bound => {
            parse_bound_payload(data)?;
        }
        ObjectKind::Certificate => {
            validate_certificate_data(data)?;
        }
        ObjectKind::Canonicalisation => {
            validate_canonicalisation_data(data)?;
        }
        ObjectKind::Dsfb => {
            if !exact_keys(data, &["obstruction_class", "residuals"]) {
                return invalid(
                    "dsfb-data-schema",
                    "dsfb data requires exactly obstruction_class, residuals",
                );
            }
            let class = require_str(data, "obstruction_class", "dsfb")?;
            if class.is_empty() || class.len() > 128 || has_control_chars(class) {
                return invalid("dsfb-class-schema", class.to_string());
            }
            let residuals = match data.get("residuals") {
                Some(J::Arr(items)) if !items.is_empty() => items,
                _ => return invalid("dsfb-residuals-schema", "residuals must be non-empty array"),
            };
            for (index, item) in residuals.iter().enumerate() {
                match item {
                    J::Str(text) if !text.is_empty() && text.len() <= 128 => {}
                    _ => return invalid("dsfb-residual-schema", format!("residuals[{index}]")),
                }
            }
        }
        ObjectKind::Lemma => {
            if !exact_keys(data, &["proof_kind", "lemma_key"]) {
                return invalid(
                    "lemma-data-schema",
                    "lemma data requires exactly proof_kind, lemma_key",
                );
            }
            let proof_kind = require_str(data, "proof_kind", "lemma")?;
            if !matches!(
                proof_kind,
                "kernel-replay" | "local-recheck" | "approved-decoder"
            ) {
                return invalid("lemma-proof-kind", proof_kind.to_string());
            }
            let key = require_str(data, "lemma_key", "lemma")?;
            if key.is_empty() || key.len() > 128 || has_control_chars(key) {
                return invalid("lemma-key-schema", key.to_string());
            }
        }
        ObjectKind::Snapshot => {
            if !exact_keys(data, &["referenced_snapshot_digest", "scope"]) {
                return invalid(
                    "snapshot-data-schema",
                    "snapshot data requires exactly referenced_snapshot_digest, scope",
                );
            }
            let digest = require_str(data, "referenced_snapshot_digest", "snapshot")?;
            if !is_hex64(digest) {
                return invalid("snapshot-digest-schema", digest.to_string());
            }
            let scope = require_str(data, "scope", "snapshot")?;
            if !matches!(scope, "same-task" | "same-run" | "nested") {
                return invalid("snapshot-scope-schema", scope.to_string());
            }
        }
    }
    parse_pins(payload)
}

// ---------------------------------------------------------------------------
// Validated mathematical object
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MathObject {
    id: ObjectId,
    kind: ObjectKind,
    payload: J,
    dependencies: BTreeSet<ObjectId>,
    local_provenance: ProvenanceClosure,
    pins: Vec<Pin>,
    digest: String,
}

impl MathObject {
    /// Validated constructor. All payload structure, kind-specific math
    /// validity, canonical decimal bounds, algebraic canonicalisation replay,
    /// and certificate-premise consistency are checked here.
    pub fn new(
        id: ObjectId,
        kind: ObjectKind,
        payload: J,
        dependencies: BTreeSet<ObjectId>,
        local_provenance: ProvenanceClosure,
    ) -> TrustResult<MathObject> {
        let pins = validate_payload(kind, &payload)?;
        if local_provenance.is_empty() {
            return invalid("empty-local-provenance", id.to_string());
        }
        if kind == ObjectKind::Certificate {
            let data = payload_data(&payload)?;
            let premises = validate_certificate_data(data)?;
            let premise_set: BTreeSet<ObjectId> = premises.into_iter().collect();
            if premise_set != dependencies {
                return invalid(
                    "certificate-premises-mismatch",
                    format!("{id}: certificate premises must equal its dependencies"),
                );
            }
        }
        let digest = object_digest(&id, kind, &payload, &dependencies, &local_provenance);
        Ok(MathObject {
            id,
            kind,
            payload,
            dependencies,
            local_provenance,
            pins,
            digest,
        })
    }

    /// Parse an object record from untrusted JSON. Unknown keys are refused; a
    /// supplied `digest` must match the recomputed digest.
    pub fn from_record_json(value: &J) -> TrustResult<MathObject> {
        if !keys_within(
            value,
            &[
                "id",
                "kind",
                "payload",
                "dependencies",
                "local_provenance",
                "digest",
            ],
        ) {
            return invalid("object-schema", "unexpected or missing object keys");
        }
        let id = ObjectId::parse(require_str(value, "id", "object")?)?;
        let kind = ObjectKind::parse(require_str(value, "kind", "object")?)?;
        let payload = match value.get("payload") {
            Some(payload) => payload.clone(),
            None => return invalid("object-payload-missing", id.to_string()),
        };
        let dependencies = parse_dependencies(value.get("dependencies"), &id)?;
        let local = match value.get("local_provenance") {
            Some(items) => ProvenanceClosure::parse_canonical(items, "local_provenance")?,
            None => return invalid("object-provenance-missing", id.to_string()),
        };
        let object = MathObject::new(id, kind, payload, dependencies, local)?;
        if let Some(declared) = value.get("digest") {
            let digest = match declared {
                J::Str(text) => text,
                _ => return invalid("object-digest-schema", object.id.to_string()),
            };
            if digest != &object.digest {
                return invalid("object-digest-mismatch", object.id.to_string());
            }
        }
        Ok(object)
    }

    pub fn id(&self) -> &ObjectId {
        &self.id
    }

    pub fn kind(&self) -> ObjectKind {
        self.kind
    }

    pub fn payload(&self) -> &J {
        &self.payload
    }

    pub fn dependencies(&self) -> &BTreeSet<ObjectId> {
        &self.dependencies
    }

    pub fn local_provenance(&self) -> &ProvenanceClosure {
        &self.local_provenance
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// A compact record used for knowledge-policy scanning (id, kind, payload,
    /// dependencies). Never includes the declared closure.
    pub fn scan_json(&self) -> J {
        J::obj(vec![
            ("id", J::str(self.id.as_str())),
            ("kind", J::str(self.kind.name())),
            ("payload", self.payload.clone()),
            (
                "dependencies",
                j_string_array_text(
                    &self
                        .dependencies
                        .iter()
                        .map(|id| id.as_str().to_string())
                        .collect::<Vec<_>>(),
                ),
            ),
        ])
    }

    fn record_json(&self, closure: &ProvenanceClosure) -> J {
        J::obj(vec![
            ("id", J::str(self.id.as_str())),
            ("kind", J::str(self.kind.name())),
            ("payload", self.payload.clone()),
            (
                "dependencies",
                j_string_array_text(
                    &self
                        .dependencies
                        .iter()
                        .map(|id| id.as_str().to_string())
                        .collect::<Vec<_>>(),
                ),
            ),
            ("local_provenance", self.local_provenance.to_json()),
            ("provenance", closure.to_json()),
            ("digest", J::str(self.digest.clone())),
        ])
    }

    /// The kind-specific mathematical content used for pin comparison and
    /// equivalence replay.
    pub fn canonicalisation_expression(&self) -> TrustResult<&str> {
        if self.kind != ObjectKind::Canonicalisation {
            return invalid("wrong-kind", format!("{} is not canonicalisation", self.id));
        }
        let data = payload_data(&self.payload)?;
        require_str(data, "expression", "canonicalisation")
    }

    pub fn bound_value(&self) -> TrustResult<RangeBound> {
        if self.kind != ObjectKind::Bound {
            return invalid("wrong-kind", format!("{} is not bound", self.id));
        }
        parse_bound_payload(payload_data(&self.payload)?)
    }
}

fn object_digest(
    id: &ObjectId,
    kind: ObjectKind,
    payload: &J,
    dependencies: &BTreeSet<ObjectId>,
    local_provenance: &ProvenanceClosure,
) -> String {
    let body = J::obj(vec![
        ("id", J::str(id.as_str())),
        ("kind", J::str(kind.name())),
        ("payload", payload.clone()),
        (
            "dependencies",
            j_string_array_text(
                &dependencies
                    .iter()
                    .map(|dep| dep.as_str().to_string())
                    .collect::<Vec<_>>(),
            ),
        ),
        ("local_provenance", local_provenance.to_json()),
    ]);
    j_sha(&body)
}

fn parse_dependencies(value: Option<&J>, id: &ObjectId) -> TrustResult<BTreeSet<ObjectId>> {
    let items = match value {
        Some(J::Arr(items)) => items,
        _ => return invalid("dependencies-schema", id.to_string()),
    };
    let mut ids: Vec<ObjectId> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let text = match item {
            J::Str(text) => text,
            _ => {
                return invalid(
                    "dependencies-schema",
                    format!("{id}: dependencies[{index}] must be a string"),
                )
            }
        };
        let dep = ObjectId::parse(text)?;
        if let Some(previous) = ids.last() {
            if previous >= &dep {
                return invalid(
                    "dependencies-not-canonical",
                    format!("{id}: dependencies[{index}] not strictly sorted/unique"),
                );
            }
        }
        ids.push(dep);
    }
    Ok(ids.into_iter().collect())
}

/// The independently recomputed semantic identity of an object.
///
/// Bounds and canonicalisation forms are replayed through the existing
/// certified canonicalisation procedures; all other kinds use their content
/// digest (there is no independent equivalence procedure for them).
pub fn semantic_identity(object: &MathObject) -> TrustResult<String> {
    match object.kind {
        ObjectKind::Bound => {
            let bound = object.bound_value()?;
            let certificate =
                canonical_equivalence::canonicalize_bound(&bound).map_err(|error| {
                    invalid_refusal("bound-canonicalisation-refused", error.to_string())
                })?;
            Ok(certificate.fingerprint)
        }
        ObjectKind::Canonicalisation => {
            let form = canonical_equivalence::canonicalize_algebraic(
                object.canonicalisation_expression()?,
            )
            .map_err(|error| invalid_refusal("canonicalisation-refused", error.to_string()))?;
            Ok(form.fingerprint)
        }
        _ => Ok(object.digest.clone()),
    }
}

// ---------------------------------------------------------------------------
// Provenance closure computation
// ---------------------------------------------------------------------------

fn compute_closure(
    objects: &BTreeMap<ObjectId, MathObject>,
) -> TrustResult<BTreeMap<ObjectId, ProvenanceClosure>> {
    fn visit(
        id: &ObjectId,
        objects: &BTreeMap<ObjectId, MathObject>,
        state: &mut BTreeMap<ObjectId, u8>,
        memo: &mut BTreeMap<ObjectId, ProvenanceClosure>,
    ) -> TrustResult<ProvenanceClosure> {
        match state.get(id).copied() {
            Some(2) => {
                return Ok(memo.get(id).unwrap().clone());
            }
            Some(1) => return invalid("dependency-cycle", id.to_string()),
            _ => {}
        }
        let object = match objects.get(id) {
            Some(object) => object,
            None => return invalid("unknown-dependency", id.to_string()),
        };
        state.insert(id.clone(), 1);
        let mut merged: BTreeSet<ProvenanceRecord> =
            object.local_provenance.records().iter().cloned().collect();
        for dependency in &object.dependencies {
            if !objects.contains_key(dependency) {
                return invalid(
                    "unknown-dependency",
                    format!("{id} depends on missing {dependency}"),
                );
            }
            let closure = visit(dependency, objects, state, memo)?;
            for record in closure.records() {
                merged.insert(record.clone());
            }
        }
        state.insert(id.clone(), 2);
        let closure = ProvenanceClosure::from_set(merged);
        memo.insert(id.clone(), closure.clone());
        Ok(closure)
    }

    let mut state: BTreeMap<ObjectId, u8> = BTreeMap::new();
    let mut memo: BTreeMap<ObjectId, ProvenanceClosure> = BTreeMap::new();
    for id in objects.keys() {
        visit(id, objects, &mut state, &mut memo)?;
    }
    Ok(memo)
}

fn reachable_from_roots(
    objects: &BTreeMap<ObjectId, MathObject>,
    roots: &[ObjectId],
) -> TrustResult<BTreeSet<ObjectId>> {
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    let mut queue: VecDeque<ObjectId> = VecDeque::new();
    for root in roots {
        if !objects.contains_key(root) {
            return invalid("unknown-root", root.to_string());
        }
        if seen.insert(root.clone()) {
            queue.push_back(root.clone());
        }
    }
    while let Some(id) = queue.pop_front() {
        let object = objects.get(&id).unwrap();
        for dependency in &object.dependencies {
            if seen.insert(dependency.clone()) {
                queue.push_back(dependency.clone());
            }
        }
    }
    Ok(seen)
}

// ---------------------------------------------------------------------------
// Snapshot metadata and validated snapshot type
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Meta {
    tier: String,
    task_id: Option<String>,
    worker_id: Option<String>,
    trusted_run_id: Option<String>,
    kernel_fingerprint: J,
    semantic_context: J,
    knowledge_policy: J,
}

fn validate_semantic_context(value: &J) -> TrustResult<()> {
    reject_floats(value, "semantic_context")?;
    if !exact_keys(value, &["id", "digest"]) {
        return invalid("semantic-context-schema", "exact id/digest keys required");
    }
    let id = require_str(value, "id", "semantic_context")?;
    if id.is_empty() || id.len() > 128 || has_control_chars(id) {
        return invalid("semantic-context-id", id.to_string());
    }
    let digest = require_str(value, "digest", "semantic_context")?;
    if !is_hex64(digest) {
        return invalid("semantic-context-digest", digest.to_string());
    }
    Ok(())
}

fn validate_knowledge_policy_structure(value: &J) -> TrustResult<()> {
    reject_floats(value, "knowledge_policy")?;
    if !exact_keys(value, &["mode", "policy_digest"]) {
        return invalid(
            "knowledge-policy-schema",
            "exact mode/policy_digest keys required",
        );
    }
    let mode = require_str(value, "mode", "knowledge_policy")?;
    if !ALLOWED_KNOWLEDGE_MODES.contains(&mode) {
        return invalid("knowledge-policy-mode", mode.to_string());
    }
    let digest = require_str(value, "policy_digest", "knowledge_policy")?;
    if !is_hex64(digest) {
        return invalid("knowledge-policy-digest", digest.to_string());
    }
    Ok(())
}

fn validate_optional_text(value: Option<&str>, field: &str) -> TrustResult<Option<String>> {
    match value {
        None => Ok(None),
        Some(text) => {
            if text.is_empty() || text.len() > 128 || has_control_chars(text) {
                return invalid(format!("{field}-schema"), text.to_string());
            }
            Ok(Some(text.to_string()))
        }
    }
}

fn validate_meta(
    tier: &str,
    task_id: Option<&str>,
    worker_id: Option<&str>,
    trusted_run_id: Option<&str>,
    kernel_fingerprint: &J,
    semantic_context: &J,
    knowledge_policy: &J,
) -> TrustResult<Meta> {
    if tier.is_empty() || tier.len() > 64 || !is_identifier_text(tier) {
        return invalid("tier-schema", tier.to_string());
    }
    let task_id = validate_optional_text(task_id, "task-id")?;
    let worker_id = validate_optional_text(worker_id, "worker-id")?;
    let trusted_run_id = validate_optional_text(trusted_run_id, "trusted-run-id")?;
    let kernel_fingerprint = math_state_snapshot::validate_fingerprint(kernel_fingerprint)
        .map_err(|error| invalid_refusal(&error.reason, error.detail))?;
    validate_semantic_context(semantic_context)?;
    validate_knowledge_policy_structure(knowledge_policy)?;
    Ok(Meta {
        tier: tier.to_string(),
        task_id,
        worker_id,
        trusted_run_id,
        kernel_fingerprint,
        semantic_context: semantic_context.clone(),
        knowledge_policy: knowledge_policy.clone(),
    })
}

fn meta_json(meta: &Meta) -> Vec<(&'static str, J)> {
    fn opt(value: &Option<String>) -> J {
        match value {
            Some(text) => J::Str(text.clone()),
            None => J::Null,
        }
    }
    vec![
        ("tier", J::str(meta.tier.clone())),
        ("task_id", opt(&meta.task_id)),
        ("worker_id", opt(&meta.worker_id)),
        ("trusted_run_id", opt(&meta.trusted_run_id)),
        ("kernel_fingerprint", meta.kernel_fingerprint.clone()),
        ("semantic_context", meta.semantic_context.clone()),
        ("knowledge_policy", meta.knowledge_policy.clone()),
    ]
}

/// A fully validated, content-addressed mathematical-state snapshot.
///
/// All fields are private; creation is only possible through
/// [`Snapshot::from_canonical_json`], [`Snapshot::from_json_checked`] or the
/// validated [`SnapshotBuilder`]. There is no unchecked constructor and no
/// lenient deserialization.
#[derive(Debug, Clone)]
pub struct Snapshot {
    meta: Meta,
    roots: Vec<ObjectId>,
    objects: BTreeMap<ObjectId, MathObject>,
    closure: BTreeMap<ObjectId, ProvenanceClosure>,
    snapshot_provenance: ProvenanceClosure,
    digest: String,
}

impl Snapshot {
    pub fn digest(&self) -> &str {
        &self.digest
    }

    pub fn tier(&self) -> &str {
        &self.meta.tier
    }

    pub fn task_id(&self) -> Option<&str> {
        self.meta.task_id.as_deref()
    }

    pub fn worker_id(&self) -> Option<&str> {
        self.meta.worker_id.as_deref()
    }

    pub fn trusted_run_id(&self) -> Option<&str> {
        self.meta.trusted_run_id.as_deref()
    }

    pub fn kernel_fingerprint(&self) -> &J {
        &self.meta.kernel_fingerprint
    }

    pub fn semantic_context(&self) -> &J {
        &self.meta.semantic_context
    }

    pub fn knowledge_policy(&self) -> &J {
        &self.meta.knowledge_policy
    }

    pub fn roots(&self) -> &[ObjectId] {
        &self.roots
    }

    pub fn objects(&self) -> &BTreeMap<ObjectId, MathObject> {
        &self.objects
    }

    pub fn object(&self, id: &ObjectId) -> Option<&MathObject> {
        self.objects.get(id)
    }

    /// The validated transitive provenance closure `P(v)` of `id`.
    pub fn provenance_of(&self, id: &ObjectId) -> Option<&ProvenanceClosure> {
        self.closure.get(id)
    }

    /// The union of `P(root)` over all snapshot roots.
    pub fn snapshot_provenance(&self) -> &ProvenanceClosure {
        &self.snapshot_provenance
    }

    pub fn object_count(&self) -> usize {
        self.objects.len()
    }

    /// Validated builder with private construction of the final snapshot.
    #[allow(clippy::too_many_arguments)]
    pub fn builder(
        tier: &str,
        task_id: Option<&str>,
        worker_id: Option<&str>,
        trusted_run_id: Option<&str>,
        kernel_fingerprint: &J,
        semantic_context: &J,
        knowledge_policy: &J,
    ) -> TrustResult<SnapshotBuilder> {
        let meta = validate_meta(
            tier,
            task_id,
            worker_id,
            trusted_run_id,
            kernel_fingerprint,
            semantic_context,
            knowledge_policy,
        )?;
        Ok(SnapshotBuilder {
            meta,
            objects: BTreeMap::new(),
            roots: Vec::new(),
        })
    }

    /// Strict, checked deserialization from untrusted JSON text. Refuses
    /// duplicate keys, floats, non-canonical formatting, unknown keys, bad
    /// digests, cycles, dangling or unreachable objects and forged provenance.
    pub fn from_canonical_json(text: &str) -> TrustResult<Snapshot> {
        let value = strict_parse(text)?;
        if canonical_json(&value) != text {
            return invalid(
                "non-canonical-json",
                "snapshot input must be canonical JSON",
            );
        }
        Snapshot::from_json_checked(&value)
    }

    /// Checked deserialization from an already-parsed JSON value.
    pub fn from_json_checked(value: &J) -> TrustResult<Snapshot> {
        reject_floats(value, "snapshot")?;
        if !exact_keys(
            value,
            &[
                "protocol",
                "version",
                "schema",
                "tier",
                "task_id",
                "worker_id",
                "trusted_run_id",
                "kernel_fingerprint",
                "semantic_context",
                "knowledge_policy",
                "roots",
                "provenance",
                "objects",
                "digest",
            ],
        ) {
            return invalid("snapshot-schema", "unexpected or missing top-level keys");
        }
        let protocol = require_str(value, "protocol", "snapshot")?;
        if protocol != PROTOCOL {
            return invalid("snapshot-protocol", protocol.to_string());
        }
        match value.get("version") {
            Some(J::Int(version)) if *version == VERSION => {}
            _ => return invalid("snapshot-version", "version must be 1"),
        }
        let schema = require_str(value, "schema", "snapshot")?;
        if schema != SCHEMA {
            return invalid("snapshot-schema-version", schema.to_string());
        }
        let tier = require_str(value, "tier", "snapshot")?;
        let task_id = parse_optional_field(value.get("task_id"), "task_id")?;
        let worker_id = parse_optional_field(value.get("worker_id"), "worker_id")?;
        let trusted_run_id = parse_optional_field(value.get("trusted_run_id"), "trusted_run_id")?;
        let kernel_fingerprint = match value.get("kernel_fingerprint") {
            Some(value) => value.clone(),
            None => return invalid("kernel-fingerprint-missing", "kernel_fingerprint"),
        };
        let semantic_context = match value.get("semantic_context") {
            Some(value) => value.clone(),
            None => return invalid("semantic-context-missing", "semantic_context"),
        };
        let knowledge_policy = match value.get("knowledge_policy") {
            Some(value) => value.clone(),
            None => return invalid("knowledge-policy-missing", "knowledge_policy"),
        };
        let meta = validate_meta(
            tier,
            task_id.as_deref(),
            worker_id.as_deref(),
            trusted_run_id.as_deref(),
            &kernel_fingerprint,
            &semantic_context,
            &knowledge_policy,
        )?;

        let roots = parse_roots(value.get("roots"))?;

        let objects_value = match value.get("objects") {
            Some(objects @ J::Arr(_)) => objects,
            _ => return invalid("objects-schema", "objects must be an array"),
        };
        let object_items = objects_value.as_arr().unwrap();
        if object_items.is_empty() {
            return invalid("objects-empty", "snapshot must contain objects");
        }
        let mut objects: BTreeMap<ObjectId, MathObject> = BTreeMap::new();
        let mut declared_provenance: BTreeMap<ObjectId, Vec<ProvenanceRecord>> = BTreeMap::new();
        for (index, item) in object_items.iter().enumerate() {
            if !exact_keys(
                item,
                &[
                    "id",
                    "kind",
                    "payload",
                    "dependencies",
                    "local_provenance",
                    "provenance",
                    "digest",
                ],
            ) {
                return invalid("object-schema", format!("objects[{index}] keys"));
            }
            let id = ObjectId::parse(require_str(item, "id", &format!("objects[{index}]"))?)?;
            let kind = ObjectKind::parse(require_str(item, "kind", &format!("objects[{index}]"))?)?;
            let payload = match item.get("payload") {
                Some(payload) => payload.clone(),
                None => return invalid("object-payload-missing", id.to_string()),
            };
            let dependencies = parse_dependencies(item.get("dependencies"), &id)?;
            let local = ProvenanceClosure::parse_canonical(
                match item.get("local_provenance") {
                    Some(local) => local,
                    None => return invalid("object-provenance-missing", id.to_string()),
                },
                &format!("objects[{index}].local_provenance"),
            )?;
            let declared = match item.get("provenance") {
                Some(declared) => ProvenanceClosure::parse_canonical(
                    declared,
                    &format!("objects[{index}].provenance"),
                )?,
                None => return invalid("object-provenance-missing", id.to_string()),
            };
            let object = MathObject::new(id.clone(), kind, payload, dependencies, local)?;
            let declared_digest = require_str(item, "digest", &format!("objects[{index}]"))?;
            if !is_hex64(declared_digest) || declared_digest != object.digest {
                return invalid("object-digest-mismatch", id.to_string());
            }
            if objects.contains_key(&id) {
                return invalid("duplicate-object-id", id.to_string());
            }
            objects.insert(id.clone(), object);
            declared_provenance.insert(id, declared.to_record_vec());
        }

        let snapshot_declared = match value.get("provenance") {
            Some(provenance) => {
                ProvenanceClosure::parse_canonical(provenance, "snapshot.provenance")?
            }
            None => return invalid("snapshot-provenance-missing", "provenance"),
        };
        let declared_digest = require_str(value, "digest", "snapshot")?;
        if !is_hex64(declared_digest) {
            return invalid("snapshot-digest-schema", declared_digest.to_string());
        }

        assemble(
            meta,
            objects,
            roots,
            Some(&declared_provenance),
            Some(&snapshot_declared.to_record_vec()),
            Some(declared_digest),
        )
    }

    /// Canonical JSON encoding of the validated snapshot.
    pub fn canonical_json(&self) -> String {
        canonical_json(&self.to_json())
    }

    pub fn to_json(&self) -> J {
        self.body_json_with_digest(&self.digest)
    }

    fn body_json_with_digest(&self, digest: &str) -> J {
        let mut members = meta_json(&self.meta);
        members.push((
            "objects",
            J::Arr(
                self.objects
                    .iter()
                    .map(|(id, object)| {
                        object
                            .record_json(self.closure.get(id).unwrap_or(object.local_provenance()))
                    })
                    .collect(),
            ),
        ));
        members.push((
            "roots",
            j_string_array_text(
                &self
                    .roots
                    .iter()
                    .map(|root| root.as_str().to_string())
                    .collect::<Vec<_>>(),
            ),
        ));
        members.push(("provenance", self.snapshot_provenance.to_json()));
        members.push(("protocol", J::str(PROTOCOL)));
        members.push(("version", J::int(VERSION)));
        members.push(("schema", J::str(SCHEMA)));
        members.push(("digest", J::str(digest)));
        J::obj(members)
    }

    /// Re-run every validity check over the validated snapshot. This is
    /// defence in depth: because the fields are private and immutable the
    /// checks must pass; any failure is fail-closed.
    pub fn validate(&self) -> TrustResult<ValidityReport> {
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        let mut pins_checked: usize = 0;
        let mut provenance_records: usize = 0;
        for (id, object) in &self.objects {
            let pins = validate_payload(object.kind(), object.payload())?;
            if pins != object.pins {
                return invalid("pin-reparse-mismatch", id.to_string());
            }
            let recomputed = object_digest(
                object.id(),
                object.kind(),
                object.payload(),
                object.dependencies(),
                object.local_provenance(),
            );
            if recomputed != object.digest {
                return invalid("object-digest-mismatch", id.to_string());
            }
            *kinds.entry(object.kind().name().to_string()).or_insert(0) += 1;
            for pin in object.pins() {
                pins_checked += 1;
                check_pin(pin, object, &self.objects)?;
            }
        }
        let closure = compute_closure(&self.objects)?;
        for (id, object) in &self.objects {
            let expected = self
                .closure
                .get(id)
                .ok_or_else(|| invalid_refusal("closure-missing", id.to_string()))?;
            if closure.get(id) != Some(expected) {
                return invalid("provenance-closure-mismatch", id.to_string());
            }
            // Local provenance must be a subset of the closure (P(v) = P_local
            // ∪ ⋃ P(u_i)).
            for record in object.local_provenance().records() {
                if !expected.contains(record) {
                    return invalid("provenance-local-not-in-closure", id.to_string());
                }
            }
            provenance_records += expected.len();
        }
        if self.roots.is_empty() {
            return invalid("roots-empty", "snapshot must have roots");
        }
        for root in &self.roots {
            if !self.objects.contains_key(root) {
                return invalid("unknown-root", root.to_string());
            }
        }
        let reachable = reachable_from_roots(&self.objects, &self.roots)?;
        if reachable.len() != self.objects.len() {
            for id in self.objects.keys() {
                if !reachable.contains(id) {
                    return invalid("unreachable-object", id.to_string());
                }
            }
        }
        let mut union: BTreeSet<ProvenanceRecord> = BTreeSet::new();
        for root in &self.roots {
            if let Some(closure) = self.closure.get(root) {
                for record in closure.records() {
                    union.insert(record.clone());
                }
            }
        }
        if union != *self.snapshot_provenance.records() {
            return invalid("snapshot-provenance-mismatch", self.digest.clone());
        }
        let body = self.body_json_without_digest();
        let recomputed_digest = j_sha(&body);
        if recomputed_digest != self.digest {
            return invalid("snapshot-digest-mismatch", self.digest.clone());
        }
        Ok(ValidityReport {
            snapshot_digest: self.digest.clone(),
            object_count: self.objects.len(),
            kinds,
            roots: self.roots.len(),
            pins_checked,
            provenance_records,
            relation: "P(v)=P_local(v) union union P(u_i)".to_string(),
        })
    }

    fn body_json_without_digest(&self) -> J {
        let mut members = meta_json(&self.meta);
        members.push((
            "objects",
            J::Arr(
                self.objects
                    .iter()
                    .map(|(id, object)| {
                        object
                            .record_json(self.closure.get(id).unwrap_or(object.local_provenance()))
                    })
                    .collect(),
            ),
        ));
        members.push((
            "roots",
            j_string_array_text(
                &self
                    .roots
                    .iter()
                    .map(|root| root.as_str().to_string())
                    .collect::<Vec<_>>(),
            ),
        ));
        members.push(("provenance", self.snapshot_provenance.to_json()));
        members.push(("protocol", J::str(PROTOCOL)));
        members.push(("version", J::int(VERSION)));
        members.push(("schema", J::str(SCHEMA)));
        J::obj(members)
    }
}

fn parse_optional_field(value: Option<&J>, field: &str) -> TrustResult<Option<String>> {
    match value {
        Some(J::Null) | None => Ok(None),
        Some(J::Str(text)) => {
            if text.is_empty()
                || text.len() > 128
                || text.contains('\u{0}')
                || has_control_chars(text)
            {
                return invalid(format!("{field}-schema"), text.to_string());
            }
            Ok(Some(text.clone()))
        }
        Some(_) => invalid(format!("{field}-schema"), "expected string or null"),
    }
}

fn parse_roots(value: Option<&J>) -> TrustResult<Vec<ObjectId>> {
    let items = match value {
        Some(J::Arr(items)) => items,
        _ => return invalid("roots-schema", "roots must be an array"),
    };
    if items.is_empty() {
        return invalid("roots-empty", "roots must be non-empty");
    }
    let mut roots: Vec<ObjectId> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let text = match item {
            J::Str(text) => text,
            _ => return invalid("roots-schema", format!("roots[{index}] must be a string")),
        };
        let id = ObjectId::parse(text)?;
        if let Some(previous) = roots.last() {
            if previous >= &id {
                return invalid(
                    "roots-not-canonical",
                    format!("roots[{index}] not strictly sorted/unique"),
                );
            }
        }
        roots.push(id);
    }
    Ok(roots)
}

fn check_pin(
    pin: &Pin,
    object: &MathObject,
    objects: &BTreeMap<ObjectId, MathObject>,
) -> TrustResult<()> {
    if !object.dependencies().contains(&pin.id) {
        return invalid(
            "pin-not-a-dependency",
            format!("{} pins non-dependency {}", object.id(), pin.id),
        );
    }
    let dependency = match objects.get(&pin.id) {
        Some(dependency) => dependency,
        None => return invalid("unknown-dependency", pin.id.to_string()),
    };
    let expected = match pin.mode {
        PinMode::Semantic => semantic_identity(dependency)?,
        PinMode::Content => dependency.digest().to_string(),
    };
    if pin.identity != expected {
        return invalid(
            "pin-identity-mismatch",
            format!(
                "{} pin on {} expected={} declared={}",
                object.id(),
                pin.id,
                expected,
                pin.identity
            ),
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn assemble(
    meta: Meta,
    objects: BTreeMap<ObjectId, MathObject>,
    roots: Vec<ObjectId>,
    declared_provenance: Option<&BTreeMap<ObjectId, Vec<ProvenanceRecord>>>,
    declared_snapshot_provenance: Option<&Vec<ProvenanceRecord>>,
    declared_digest: Option<&str>,
) -> TrustResult<Snapshot> {
    if roots.is_empty() {
        return invalid("roots-empty", "roots must be non-empty");
    }
    for root in &roots {
        if !objects.contains_key(root) {
            return invalid("unknown-root", root.to_string());
        }
    }
    let closure = compute_closure(&objects)?;
    if let Some(declared) = declared_provenance {
        if declared.len() != objects.len() {
            return invalid(
                "provenance-closure-mismatch",
                "declared provenance must cover every object",
            );
        }
        for id in objects.keys() {
            let declared_records = match declared.get(id) {
                Some(records) => records,
                None => return invalid("provenance-closure-mismatch", id.to_string()),
            };
            let expected = closure
                .get(id)
                .ok_or_else(|| invalid_refusal("closure-missing", id.to_string()))?;
            if declared_records != &expected.to_record_vec() {
                return invalid("provenance-closure-mismatch", id.to_string());
            }
        }
    }
    // Every object must participate in the graph reachable from the roots.
    let reachable = reachable_from_roots(&objects, &roots)?;
    if reachable.len() != objects.len() {
        for id in objects.keys() {
            if !reachable.contains(id) {
                return invalid("unreachable-object", id.to_string());
            }
        }
    }
    // Pin checks are graph-wide.
    for (id, object) in &objects {
        for pin in object.pins() {
            check_pin(pin, object, &objects).map_err(|error| TrustRefusal::Invalid {
                reason: error.reason().to_string(),
                detail: format!("{id}: {}", error.detail()),
            })?;
        }
    }
    let mut union: BTreeSet<ProvenanceRecord> = BTreeSet::new();
    for root in &roots {
        let root_closure = closure
            .get(root)
            .ok_or_else(|| invalid_refusal("closure-missing", root.to_string()))?;
        for record in root_closure.records() {
            union.insert(record.clone());
        }
    }
    if let Some(declared) = declared_snapshot_provenance {
        if declared != &union.iter().cloned().collect::<Vec<_>>() {
            return invalid(
                "snapshot-provenance-mismatch",
                "declared snapshot provenance differs from union of root closures",
            );
        }
    }
    let snapshot_provenance = ProvenanceClosure::from_set(union);

    let mut members = meta_json(&meta);
    members.push((
        "objects",
        J::Arr(
            objects
                .iter()
                .map(|(id, object)| {
                    object.record_json(closure.get(id).unwrap_or(object.local_provenance()))
                })
                .collect(),
        ),
    ));
    members.push((
        "roots",
        j_string_array_text(
            &roots
                .iter()
                .map(|root| root.as_str().to_string())
                .collect::<Vec<_>>(),
        ),
    ));
    members.push(("provenance", snapshot_provenance.to_json()));
    members.push(("protocol", J::str(PROTOCOL)));
    members.push(("version", J::int(VERSION)));
    members.push(("schema", J::str(SCHEMA)));
    let body = J::obj(members);
    let computed_digest = j_sha(&body);
    let digest = match declared_digest {
        Some(declared) => {
            if declared != computed_digest {
                return invalid(
                    "snapshot-digest-mismatch",
                    format!("declared={declared} computed={computed_digest}"),
                );
            }
            computed_digest
        }
        None => computed_digest,
    };
    Ok(Snapshot {
        meta,
        roots,
        objects,
        closure,
        snapshot_provenance,
        digest,
    })
}

/// Validated builder for a [`Snapshot`]. Objects are validated on insertion;
/// the final snapshot is only produced by [`SnapshotBuilder::build`], which
/// computes provenance closure, pins, reachability and the snapshot digest.
pub struct SnapshotBuilder {
    meta: Meta,
    objects: BTreeMap<ObjectId, MathObject>,
    roots: Vec<ObjectId>,
}

impl SnapshotBuilder {
    pub fn add_object(&mut self, object: MathObject) -> TrustResult<ObjectId> {
        let id = object.id().clone();
        if self.objects.contains_key(&id) {
            return invalid("duplicate-object-id", id.to_string());
        }
        self.objects.insert(id.clone(), object);
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_raw(
        &mut self,
        id: &str,
        kind: &str,
        payload: J,
        dependencies: &[&str],
        provenance: ProvenanceClosure,
    ) -> TrustResult<ObjectId> {
        let id = ObjectId::parse(id)?;
        let kind = ObjectKind::parse(kind)?;
        let mut dep_set: BTreeSet<ObjectId> = BTreeSet::new();
        for dep in dependencies {
            let parsed = ObjectId::parse(dep)?;
            if !dep_set.insert(parsed.clone()) {
                return invalid("duplicate-dependency", parsed.to_string());
            }
        }
        let object = MathObject::new(id, kind, payload, dep_set, provenance)?;
        self.add_object(object)
    }

    pub fn set_roots(&mut self, roots: &[&str]) -> TrustResult<()> {
        let mut parsed: Vec<ObjectId> = Vec::new();
        for root in roots {
            let id = ObjectId::parse(root)?;
            if let Some(previous) = parsed.last() {
                if previous >= &id {
                    return invalid("roots-not-canonical", "roots must be sorted and unique");
                }
            }
            parsed.push(id);
        }
        if parsed.is_empty() {
            return invalid("roots-empty", "roots must be non-empty");
        }
        self.roots = parsed;
        Ok(())
    }

    pub fn build(self) -> TrustResult<Snapshot> {
        assemble(self.meta, self.objects, self.roots, None, None, None)
    }
}

// ---------------------------------------------------------------------------
// Reports
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ValidityReport {
    snapshot_digest: String,
    object_count: usize,
    kinds: BTreeMap<String, usize>,
    roots: usize,
    pins_checked: usize,
    provenance_records: usize,
    relation: String,
}

impl ValidityReport {
    pub fn snapshot_digest(&self) -> &str {
        &self.snapshot_digest
    }

    pub fn object_count(&self) -> usize {
        self.object_count
    }

    pub fn roots(&self) -> usize {
        self.roots
    }

    pub fn pins_checked(&self) -> usize {
        self.pins_checked
    }

    pub fn provenance_records(&self) -> usize {
        self.provenance_records
    }

    pub fn kind_count(&self, kind: &str) -> usize {
        self.kinds.get(kind).copied().unwrap_or(0)
    }

    pub fn relation(&self) -> &str {
        &self.relation
    }

    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("snapshot_digest", J::str(self.snapshot_digest.clone())),
            ("object_count", J::int(self.object_count as i64)),
            (
                "kinds",
                J::Obj(
                    self.kinds
                        .iter()
                        .map(|(kind, count)| (kind.clone(), J::int(*count as i64)))
                        .collect(),
                ),
            ),
            ("roots", J::int(self.roots as i64)),
            ("pins_checked", J::int(self.pins_checked as i64)),
            ("provenance_records", J::int(self.provenance_records as i64)),
            ("relation", J::str(self.relation.clone())),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct ApplicabilityReport {
    tier: String,
    mode: String,
    kernel_fingerprint_digest: String,
    semantic_context_digest: String,
    policy_digest: String,
}

impl ApplicabilityReport {
    pub fn tier(&self) -> &str {
        &self.tier
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }

    pub fn kernel_fingerprint_digest(&self) -> &str {
        &self.kernel_fingerprint_digest
    }

    pub fn semantic_context_digest(&self) -> &str {
        &self.semantic_context_digest
    }

    pub fn policy_digest(&self) -> &str {
        &self.policy_digest
    }

    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("tier", J::str(self.tier.clone())),
            ("mode", J::str(self.mode.clone())),
            (
                "kernel_fingerprint_digest",
                J::str(self.kernel_fingerprint_digest.clone()),
            ),
            (
                "semantic_context_digest",
                J::str(self.semantic_context_digest.clone()),
            ),
            ("policy_digest", J::str(self.policy_digest.clone())),
        ])
    }
}

#[derive(Debug, Clone)]
pub struct AdmissibilityReport {
    mode: String,
    objects_in_closure: usize,
    closure_provenance_records: usize,
    distinct_provenance_records: usize,
    allowed_origins: usize,
}

impl AdmissibilityReport {
    pub fn mode(&self) -> &str {
        &self.mode
    }

    pub fn objects_in_closure(&self) -> usize {
        self.objects_in_closure
    }

    pub fn closure_provenance_records(&self) -> usize {
        self.closure_provenance_records
    }

    pub fn distinct_provenance_records(&self) -> usize {
        self.distinct_provenance_records
    }

    pub fn allowed_origins(&self) -> usize {
        self.allowed_origins
    }

    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("mode", J::str(self.mode.clone())),
            ("objects_in_closure", J::int(self.objects_in_closure as i64)),
            (
                "closure_provenance_records",
                J::int(self.closure_provenance_records as i64),
            ),
            (
                "distinct_provenance_records",
                J::int(self.distinct_provenance_records as i64),
            ),
            ("allowed_origins", J::int(self.allowed_origins as i64)),
        ])
    }
}

// ---------------------------------------------------------------------------
// Sealed knowledge policy (runtime fence)
// ---------------------------------------------------------------------------

fn map_policy_fence_error(error: PolicyFenceRefusal) -> TrustRefusal {
    match error {
        PolicyFenceRefusal::Prohibited { reason, detail } => {
            TrustRefusal::Inadmissible { reason, detail }
        }
        PolicyFenceRefusal::MissingPolicy(detail) => TrustRefusal::Policy {
            reason: "policy-missing".to_string(),
            detail,
        },
        PolicyFenceRefusal::InvalidPolicy(detail) => TrustRefusal::Policy {
            reason: "policy-invalid".to_string(),
            detail,
        },
        PolicyFenceRefusal::UnknownMode(mode) => TrustRefusal::Inapplicable {
            reason: "knowledge-mode-unknown".to_string(),
            detail: mode,
        },
        PolicyFenceRefusal::ModeMismatch { mode, expected } => TrustRefusal::Inapplicable {
            reason: "knowledge-policy-mode-mismatch".to_string(),
            detail: format!("mode={mode} expected={expected}"),
        },
        PolicyFenceRefusal::InvalidDigest(detail) => TrustRefusal::Inapplicable {
            reason: "policy-digest-mismatch".to_string(),
            detail,
        },
    }
}

/// Policy loaded from the repository's committed snapshot and acceleration
/// policies. Holds the reused [`KnowledgePolicyFence`], the per-mode allowed
/// provenance origins and the tier→knowledge-mode mapping.
pub struct SnapshotPolicy {
    fence: KnowledgePolicyFence,
    allowed_provenance: BTreeMap<String, BTreeSet<String>>,
    tier_modes: BTreeMap<String, String>,
    tier_same_run: BTreeMap<String, bool>,
    policy_file_sha256: String,
    accel_file_sha256: String,
}

impl SnapshotPolicy {
    pub fn load(root: &Path) -> TrustResult<SnapshotPolicy> {
        let policy_path = root.join(canonical_equivalence::POLICY_REL);
        let accel_path = root.join(canonical_equivalence::ACCEL_POLICY_REL);
        let policy_raw = fs::read(&policy_path).map_err(|error| TrustRefusal::Policy {
            reason: "policy-unreadable".to_string(),
            detail: format!("{}: {error}", policy_path.display()),
        })?;
        let accel_raw = fs::read(&accel_path).map_err(|error| TrustRefusal::Policy {
            reason: "acceleration-policy-unreadable".to_string(),
            detail: format!("{}: {error}", accel_path.display()),
        })?;
        let policy_text =
            String::from_utf8(policy_raw.clone()).map_err(|error| TrustRefusal::Policy {
                reason: "policy-not-utf8".to_string(),
                detail: error.to_string(),
            })?;
        let accel_text =
            String::from_utf8(accel_raw.clone()).map_err(|error| TrustRefusal::Policy {
                reason: "acceleration-policy-not-utf8".to_string(),
                detail: error.to_string(),
            })?;
        let policy = strict_parse(&policy_text).map_err(|error| TrustRefusal::Policy {
            reason: "policy-malformed".to_string(),
            detail: format!("{}: {}", error.reason(), error.detail()),
        })?;
        let accel = strict_parse(&accel_text).map_err(|error| TrustRefusal::Policy {
            reason: "acceleration-policy-malformed".to_string(),
            detail: format!("{}: {}", error.reason(), error.detail()),
        })?;
        let policy_sha = sha256::hex(&policy_raw);
        let accel_sha = sha256::hex(&accel_raw);
        let fence = KnowledgePolicyFence::from_documents(
            &policy,
            &accel,
            policy_sha.clone(),
            accel_sha.clone(),
        )
        .map_err(map_policy_fence_error)?;

        let modes_obj = match accel.get("modes").and_then(J::as_obj) {
            Some(modes) => modes,
            None => return policy_refusal("acceleration-policy-schema", "modes object missing"),
        };
        let mut allowed_provenance: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (mode, spec) in modes_obj {
            let sources = match spec.get("allowed_provenance_sources").and_then(J::as_arr) {
                Some(items) => items,
                None => {
                    return policy_refusal(
                        "acceleration-policy-schema",
                        format!("modes.{mode}.allowed_provenance_sources missing"),
                    )
                }
            };
            let mut set: BTreeSet<String> = BTreeSet::new();
            for item in sources {
                match item {
                    J::Str(text) if !text.is_empty() => {
                        set.insert(text.clone());
                    }
                    _ => {
                        return policy_refusal(
                            "acceleration-policy-schema",
                            format!("modes.{mode}.allowed_provenance_sources entry"),
                        )
                    }
                }
            }
            if set.is_empty() {
                return policy_refusal(
                    "acceleration-policy-schema",
                    format!("modes.{mode}.allowed_provenance_sources empty"),
                );
            }
            allowed_provenance.insert(mode.clone(), set);
        }
        let tier_obj = match policy.get("tier_policy").and_then(J::as_obj) {
            Some(tiers) => tiers,
            None => return policy_refusal("policy-schema", "tier_policy object missing"),
        };
        let mut tier_modes: BTreeMap<String, String> = BTreeMap::new();
        let mut tier_same_run: BTreeMap<String, bool> = BTreeMap::new();
        for (tier, spec) in tier_obj {
            let mode = match spec.get("knowledge_policy_mode").and_then(J::as_str) {
                Some(mode) if allowed_provenance.contains_key(mode) => mode.to_string(),
                _ => {
                    return policy_refusal(
                        "policy-schema",
                        format!("tier_policy.{tier}.knowledge_policy_mode missing/unknown"),
                    )
                }
            };
            let same_run = match spec.get("require_same_trusted_run").and_then(J::as_bool) {
                Some(value) => value,
                None => {
                    return policy_refusal(
                        "policy-schema",
                        format!("tier_policy.{tier}.require_same_trusted_run missing"),
                    )
                }
            };
            tier_modes.insert(tier.clone(), mode);
            tier_same_run.insert(tier.clone(), same_run);
        }
        if tier_modes.is_empty() {
            return policy_refusal("policy-schema", "tier_policy empty");
        }
        Ok(SnapshotPolicy {
            fence,
            allowed_provenance,
            tier_modes,
            tier_same_run,
            policy_file_sha256: policy_sha,
            accel_file_sha256: accel_sha,
        })
    }

    pub fn policy_digest(&self) -> &str {
        &self.policy_file_sha256
    }

    pub fn acceleration_policy_digest(&self) -> &str {
        &self.accel_file_sha256
    }

    pub fn mode_for_tier(&self, tier: &str) -> Option<&str> {
        self.tier_modes.get(tier).map(String::as_str)
    }

    pub fn tier_requires_same_run(&self, tier: &str) -> Option<bool> {
        self.tier_same_run.get(tier).copied()
    }

    pub fn allowed_provenance_sources(&self, mode: &str) -> Option<&BTreeSet<String>> {
        self.allowed_provenance.get(mode)
    }

    pub fn knowledge_policy_for_mode(&self, mode: &str) -> TrustResult<J> {
        self.fence
            .policy_object_for_mode(mode)
            .map_err(map_policy_fence_error)
    }

    pub fn validate_knowledge_policy(&self, value: &J) -> TrustResult<()> {
        validate_knowledge_policy_structure(value)?;
        self.fence
            .validate_knowledge_policy(value)
            .map_err(map_policy_fence_error)
    }
}

// ---------------------------------------------------------------------------
// Restore context and the three separate checks
// ---------------------------------------------------------------------------

/// Validated restore context `c`. Private fields.
pub struct RestoreContext {
    policy: Arc<SnapshotPolicy>,
    mode: String,
    tier: String,
    task_id: Option<String>,
    worker_id: Option<String>,
    trusted_run_id: Option<String>,
    kernel_fingerprint: J,
    semantic_context: J,
    knowledge_policy: J,
}

impl RestoreContext {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        policy: Arc<SnapshotPolicy>,
        mode: &str,
        tier: &str,
        kernel_fingerprint: &J,
        semantic_context: &J,
        knowledge_policy: &J,
        task_id: Option<&str>,
        worker_id: Option<&str>,
        trusted_run_id: Option<&str>,
    ) -> TrustResult<RestoreContext> {
        let expected_mode = match policy.mode_for_tier(tier) {
            Some(expected) => expected.to_string(),
            None => return inapplicable("tier-unknown", tier.to_string()),
        };
        if mode != expected_mode {
            return inapplicable(
                "knowledge-policy-mode-mismatch",
                format!("tier={tier} mode={mode} expected={expected_mode}"),
            );
        }
        if policy.allowed_provenance_sources(mode).is_none() {
            return inapplicable("knowledge-mode-unknown", mode.to_string());
        }
        policy.validate_knowledge_policy(knowledge_policy)?;
        let kp_mode = require_str(knowledge_policy, "mode", "knowledge_policy")?;
        if kp_mode != mode {
            return inapplicable(
                "knowledge-policy-mode-mismatch",
                format!("context mode={mode} policy mode={kp_mode}"),
            );
        }
        let kp_digest = require_str(knowledge_policy, "policy_digest", "knowledge_policy")?;
        if kp_digest != policy.policy_digest() {
            return inapplicable(
                "policy-digest-mismatch",
                format!(
                    "knowledge policy digest={kp_digest} loaded policy={}",
                    policy.policy_digest()
                ),
            );
        }
        let kernel_fingerprint = math_state_snapshot::validate_fingerprint(kernel_fingerprint)
            .map_err(|error| TrustRefusal::Inapplicable {
                reason: error.reason,
                detail: error.detail,
            })?;
        validate_semantic_context(semantic_context).map_err(|error| {
            TrustRefusal::Inapplicable {
                reason: error.reason().to_string(),
                detail: error.detail().to_string(),
            }
        })?;
        let task_id = validate_optional_text(task_id, "task-id")?;
        let worker_id = validate_optional_text(worker_id, "worker-id")?;
        let trusted_run_id = validate_optional_text(trusted_run_id, "trusted-run-id")?;
        if policy.tier_requires_same_run(tier) == Some(true) && trusted_run_id.is_none() {
            return inapplicable(
                "trusted-run-missing",
                format!("tier={tier} requires a trusted run id"),
            );
        }
        Ok(RestoreContext {
            policy,
            mode: mode.to_string(),
            tier: tier.to_string(),
            task_id,
            worker_id,
            trusted_run_id,
            kernel_fingerprint,
            semantic_context: semantic_context.clone(),
            knowledge_policy: knowledge_policy.clone(),
        })
    }

    pub fn policy(&self) -> &SnapshotPolicy {
        &self.policy
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }

    pub fn tier(&self) -> &str {
        &self.tier
    }

    pub fn task_id(&self) -> Option<&str> {
        self.task_id.as_deref()
    }

    pub fn worker_id(&self) -> Option<&str> {
        self.worker_id.as_deref()
    }

    pub fn trusted_run_id(&self) -> Option<&str> {
        self.trusted_run_id.as_deref()
    }

    pub fn kernel_fingerprint(&self) -> &J {
        &self.kernel_fingerprint
    }

    pub fn semantic_context(&self) -> &J {
        &self.semantic_context
    }

    pub fn knowledge_policy(&self) -> &J {
        &self.knowledge_policy
    }
}

fn option_eq(a: Option<&str>, b: Option<&str>) -> bool {
    a == b
}

/// **Applicable(v, c)**: context binding checks, independent of validity and
/// admissibility.
pub fn check_applicable(
    snapshot: &Snapshot,
    context: &RestoreContext,
) -> TrustResult<ApplicabilityReport> {
    let policy = context.policy();
    if snapshot.tier() != context.tier() {
        return inapplicable(
            "tier-mismatch",
            format!("snapshot={} context={}", snapshot.tier(), context.tier()),
        );
    }
    if !math_state_snapshot::py_eq(snapshot.knowledge_policy(), context.knowledge_policy()) {
        return inapplicable(
            "knowledge-policy-mismatch",
            canonical_json(snapshot.knowledge_policy()),
        );
    }
    let kp_mode = require_str(snapshot.knowledge_policy(), "mode", "knowledge_policy")?;
    if kp_mode != context.mode() {
        return inapplicable(
            "knowledge-policy-mode-mismatch",
            format!("snapshot mode={kp_mode} context mode={}", context.mode()),
        );
    }
    if !math_state_snapshot::py_eq(snapshot.kernel_fingerprint(), context.kernel_fingerprint()) {
        return inapplicable(
            "kernel-fingerprint-mismatch",
            math_state_snapshot::fingerprint_digest(context.kernel_fingerprint())
                .unwrap_or_else(|_| "invalid".to_string()),
        );
    }
    if !math_state_snapshot::py_eq(snapshot.semantic_context(), context.semantic_context()) {
        return inapplicable(
            "semantic-context-mismatch",
            canonical_json(snapshot.semantic_context()),
        );
    }
    if !option_eq(snapshot.task_id(), context.task_id()) {
        return inapplicable(
            "cross-task-restore-refused",
            format!(
                "snapshot={} context={}",
                snapshot.task_id().unwrap_or("None"),
                context.task_id().unwrap_or("None")
            ),
        );
    }
    if !option_eq(snapshot.worker_id(), context.worker_id()) {
        return inapplicable(
            "cross-worker-restore-refused",
            format!(
                "snapshot={} context={}",
                snapshot.worker_id().unwrap_or("None"),
                context.worker_id().unwrap_or("None")
            ),
        );
    }
    if !option_eq(snapshot.trusted_run_id(), context.trusted_run_id()) {
        return inapplicable(
            "earlier-run-restore-refused",
            format!(
                "snapshot={} context={}",
                snapshot.trusted_run_id().unwrap_or("None"),
                context.trusted_run_id().unwrap_or("None")
            ),
        );
    }
    if policy.tier_requires_same_run(context.tier()) == Some(true)
        && (snapshot.trusted_run_id().is_none() || context.trusted_run_id().is_none())
    {
        return inapplicable(
            "earlier-run-restore-refused",
            "tier requires same trusted run",
        );
    }
    let kernel_digest = math_state_snapshot::fingerprint_digest(context.kernel_fingerprint())
        .map_err(|error| TrustRefusal::Inapplicable {
            reason: error.reason,
            detail: error.detail,
        })?;
    let semantic_digest =
        require_str(context.semantic_context(), "digest", "semantic_context")?.to_string();
    Ok(ApplicabilityReport {
        tier: context.tier().to_string(),
        mode: context.mode().to_string(),
        kernel_fingerprint_digest: kernel_digest,
        semantic_context_digest: semantic_digest,
        policy_digest: policy.policy_digest().to_string(),
    })
}

/// **Admissible(v, c)**: the knowledge-policy fence is applied to every object
/// in the full dependency closure and to every provenance record in that
/// closure. This is separate from mathematical validity: validity may hold
/// while admissibility refuses.
pub fn check_admissible(
    snapshot: &Snapshot,
    context: &RestoreContext,
) -> TrustResult<AdmissibilityReport> {
    let policy = context.policy();
    let mode = context.mode();
    let allowed = match policy.allowed_provenance_sources(mode) {
        Some(allowed) => allowed,
        None => return inapplicable("knowledge-mode-unknown", mode.to_string()),
    };
    let closure_ids: BTreeSet<ObjectId> = snapshot.closure.keys().cloned().collect();
    // Every object in the snapshot participates in the closure of the roots.
    if closure_ids.len() != snapshot.objects().len() {
        return inadmissible(
            "closure-incomplete",
            format!(
                "closure={} objects={}",
                closure_ids.len(),
                snapshot.objects().len()
            ),
        );
    }
    let mut objects_checked = 0usize;
    let mut records_checked = 0usize;
    let mut distinct_records: BTreeSet<ProvenanceRecord> = BTreeSet::new();
    for (id, object) in snapshot.objects() {
        let scan = object.scan_json();
        policy
            .fence
            .check_input(&scan, &format!("object:{id}"))
            .map_err(map_policy_fence_error)?;
        objects_checked += 1;
        let closure = match snapshot.provenance_of(id) {
            Some(closure) => closure,
            None => {
                return inadmissible(
                    "closure-incomplete",
                    format!("object {id} missing from closure"),
                )
            }
        };
        for record in closure.records() {
            records_checked += 1;
            distinct_records.insert(record.clone());
            if !allowed.contains(record.origin()) {
                return inadmissible(
                    "provenance-origin-not-allowed",
                    format!("object={id} origin={} mode={mode}", record.origin()),
                );
            }
            policy
                .fence
                .check_text(record.origin(), &format!("provenance:{id}:origin"), true)
                .map_err(map_policy_fence_error)?;
            policy
                .fence
                .check_text(record.detail(), &format!("provenance:{id}:detail"), true)
                .map_err(map_policy_fence_error)?;
        }
    }
    Ok(AdmissibilityReport {
        mode: mode.to_string(),
        objects_in_closure: objects_checked,
        closure_provenance_records: records_checked,
        distinct_provenance_records: distinct_records.len(),
        allowed_origins: allowed.len(),
    })
}

/// The result of a successful [`restore`]. Private fields; only `restore` can
/// construct it, and only after Valid, Applicable and Admissible all hold.
#[derive(Debug, Clone)]
pub struct RestoredSnapshot {
    snapshot: Snapshot,
    validity: ValidityReport,
    applicability: ApplicabilityReport,
    admissibility: AdmissibilityReport,
}

impl RestoredSnapshot {
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn digest(&self) -> &str {
        self.snapshot.digest()
    }

    pub fn validity(&self) -> &ValidityReport {
        &self.validity
    }

    pub fn applicability(&self) -> &ApplicabilityReport {
        &self.applicability
    }

    pub fn admissibility(&self) -> &AdmissibilityReport {
        &self.admissibility
    }

    pub fn invariant(&self) -> &'static str {
        RESTORE_INVARIANT
    }

    pub fn to_json(&self) -> J {
        J::obj(vec![
            ("invariant", J::str(RESTORE_INVARIANT)),
            (
                "snapshot_digest",
                J::str(self.snapshot.digest().to_string()),
            ),
            ("validity", self.validity.to_json()),
            ("applicability", self.applicability.to_json()),
            ("admissibility", self.admissibility.to_json()),
        ])
    }
}

/// `Restore(s, c)`: Valid is guaranteed by the validated `Snapshot` type (and
/// rechecked by [`Snapshot::validate`]); Applicable and Admissible are checked
/// in order and fail closed with distinct refusal stages.
pub fn restore(snapshot: &Snapshot, context: &RestoreContext) -> TrustResult<RestoredSnapshot> {
    let validity = snapshot.validate()?;
    let applicability = check_applicable(snapshot, context)?;
    let admissibility = check_admissible(snapshot, context)?;
    Ok(RestoredSnapshot {
        snapshot: snapshot.clone(),
        validity,
        applicability,
        admissibility,
    })
}

/// Checked deserialization followed by [`restore`]. Invalid/tampered JSON is
/// refused at the validity boundary before applicability or admissibility.
pub fn restore_canonical_json(
    text: &str,
    context: &RestoreContext,
) -> TrustResult<RestoredSnapshot> {
    let snapshot = Snapshot::from_canonical_json(text)?;
    restore(&snapshot, context)
}

// ---------------------------------------------------------------------------
// Dependency-directed invalidation
// ---------------------------------------------------------------------------

/// A validated replacement of one existing object. Provenance may grow but
/// never regress; id and kind must be preserved.
#[derive(Debug, Clone)]
pub struct Change {
    id: ObjectId,
    replacement: MathObject,
}

impl Change {
    pub fn new(snapshot: &Snapshot, id: &ObjectId, replacement: MathObject) -> TrustResult<Change> {
        let old = match snapshot.object(id) {
            Some(old) => old,
            None => return invalid("unknown-change-id", id.to_string()),
        };
        if replacement.id() != id {
            return invalid(
                "change-id-mismatch",
                format!("change={id} replacement={}", replacement.id()),
            );
        }
        if replacement.kind() != old.kind() {
            return invalid(
                "change-kind-mismatch",
                format!(
                    "{}: {} -> {}",
                    id,
                    old.kind().name(),
                    replacement.kind().name()
                ),
            );
        }
        for record in old.local_provenance().records() {
            if !replacement.local_provenance().contains(record) {
                return invalid(
                    "provenance-regression",
                    format!("{} drops provenance {}", id, record.origin()),
                );
            }
        }
        Ok(Change {
            id: id.clone(),
            replacement,
        })
    }

    pub fn id(&self) -> &ObjectId {
        &self.id
    }

    pub fn replacement(&self) -> &MathObject {
        &self.replacement
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquivalenceBasis {
    /// Content is byte-identical (same object digest).
    Identical,
    /// Semantic equivalence was independently established by replaying the
    /// existing certified canonicalisation procedure for both objects.
    CanonicalReplay,
}

impl EquivalenceBasis {
    pub fn name(self) -> &'static str {
        match self {
            EquivalenceBasis::Identical => "identical",
            EquivalenceBasis::CanonicalReplay => "canonical-replay",
        }
    }
}

/// A checked equivalence claim between an old object and its replacement. The
/// fields are private; the only constructor re-runs the independent
/// equivalence procedure from the actual contents. The claim is re-verified
/// again inside [`invalidate`].
#[derive(Debug, Clone)]
pub struct EquivalenceClaim {
    id: ObjectId,
    old_digest: String,
    new_digest: String,
    basis: EquivalenceBasis,
    witness: String,
}

fn replay_equivalence(
    old: &MathObject,
    replacement: &MathObject,
) -> TrustResult<(EquivalenceBasis, String)> {
    if old.digest() == replacement.digest() {
        return Ok((EquivalenceBasis::Identical, old.digest().to_string()));
    }
    if old.kind() != replacement.kind() {
        return invalid(
            "not-equivalent",
            format!(
                "kind changed {} -> {}",
                old.kind().name(),
                replacement.kind().name()
            ),
        );
    }
    match old.kind() {
        ObjectKind::Bound => {
            let old_bound = old.bound_value()?;
            let new_bound = replacement.bound_value()?;
            let old_cert = canonical_equivalence::canonicalize_bound(&old_bound).map_err(|error| {
                invalid_refusal("bound-canonicalisation-refused", error.to_string())
            })?;
            let new_cert = canonical_equivalence::canonicalize_bound(&new_bound).map_err(|error| {
                invalid_refusal("bound-canonicalisation-refused", error.to_string())
            })?;
            if old_cert.fingerprint != new_cert.fingerprint
                || old_cert.render != new_cert.render
            {
                return invalid(
                    "not-equivalent",
                    format!(
                        "bound canonical forms differ: {} vs {}",
                        old_cert.render, new_cert.render
                    ),
                );
            }
            Ok((EquivalenceBasis::CanonicalReplay, new_cert.fingerprint))
        }
        ObjectKind::Canonicalisation => {
            let old_form = canonical_equivalence::canonicalize_algebraic(
                old.canonicalisation_expression()?,
            )
            .map_err(|error| invalid_refusal("canonicalisation-refused", error.to_string()))?;
            let new_form = canonical_equivalence::canonicalize_algebraic(
                replacement.canonicalisation_expression()?,
            )
            .map_err(|error| invalid_refusal("canonicalisation-refused", error.to_string()))?;
            if old_form.fingerprint != new_form.fingerprint || old_form.render != new_form.render {
                return invalid(
                    "not-equivalent",
                    format!(
                        "canonical renders differ: {} vs {}",
                        old_form.render, new_form.render
                    ),
                );
            }
            Ok((EquivalenceBasis::CanonicalReplay, new_form.fingerprint))
        }
        _ => invalid(
            "no-independent-equivalence",
            format!(
                "kind `{}` has no independent equivalence procedure; only identical content preserves dependents",
                old.kind().name()
            ),
        ),
    }
}

impl EquivalenceClaim {
    /// Independently establish equivalence between `old` and `replacement`.
    /// Refuses when no equivalence procedure exists or the replayed canonical
    /// forms differ.
    pub fn establish(
        snapshot: &Snapshot,
        id: &ObjectId,
        replacement: &MathObject,
    ) -> TrustResult<EquivalenceClaim> {
        let old = match snapshot.object(id) {
            Some(old) => old,
            None => return invalid("unknown-change-id", id.to_string()),
        };
        if replacement.id() != id {
            return invalid(
                "change-id-mismatch",
                format!("claim id={id} replacement={}", replacement.id()),
            );
        }
        let (basis, witness) = replay_equivalence(old, replacement)?;
        Ok(EquivalenceClaim {
            id: id.clone(),
            old_digest: old.digest().to_string(),
            new_digest: replacement.digest().to_string(),
            basis,
            witness,
        })
    }

    pub fn id(&self) -> &ObjectId {
        &self.id
    }

    pub fn old_digest(&self) -> &str {
        &self.old_digest
    }

    pub fn new_digest(&self) -> &str {
        &self.new_digest
    }

    pub fn basis(&self) -> EquivalenceBasis {
        self.basis
    }

    pub fn witness(&self) -> &str {
        &self.witness
    }

    fn verify(&self, old: &MathObject, replacement: &MathObject) -> TrustResult<()> {
        if self.id != *old.id() || self.id != *replacement.id() {
            return invalid("claim-id-mismatch", self.id.to_string());
        }
        if self.old_digest != old.digest() {
            return invalid(
                "claim-digest-mismatch",
                format!(
                    "{}: claim old={} actual old={}",
                    self.id,
                    self.old_digest,
                    old.digest()
                ),
            );
        }
        if self.new_digest != replacement.digest() {
            return invalid(
                "claim-digest-mismatch",
                format!(
                    "{}: claim new={} actual new={}",
                    self.id,
                    self.new_digest,
                    replacement.digest()
                ),
            );
        }
        let (basis, witness) = replay_equivalence(old, replacement)?;
        if basis != self.basis || witness != self.witness {
            return invalid(
                "claim-witness-mismatch",
                format!("{}: replayed basis/witness differs from claim", self.id),
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectStatus {
    /// The object itself was replaced; `equivalent` records whether an
    /// independently established equivalence condition holds.
    Replaced {
        equivalent: bool,
        basis: Option<EquivalenceBasis>,
    },
    /// Not reachable from any changed id: preserved by the dependency condition
    /// "unaffected by the change".
    PreservedUnaffected,
    /// Reachable from a change, but every changed dependency was independently
    /// established equivalent and all pins still matched.
    PreservedByEquivalence { changed_dependencies: Vec<String> },
    /// Reachable from a change and not preserved; downstream work must be
    /// recomputed.
    Invalidated { reason: String, detail: String },
}

impl ObjectStatus {
    pub fn name(&self) -> &'static str {
        match self {
            ObjectStatus::Replaced { .. } => "replaced",
            ObjectStatus::PreservedUnaffected => "preserved-unaffected",
            ObjectStatus::PreservedByEquivalence { .. } => "preserved-by-equivalence",
            ObjectStatus::Invalidated { .. } => "invalidated",
        }
    }

    pub fn is_preserved(&self) -> bool {
        matches!(
            self,
            ObjectStatus::PreservedUnaffected | ObjectStatus::PreservedByEquivalence { .. }
        )
    }

    pub fn to_json(&self) -> J {
        match self {
            ObjectStatus::Replaced { equivalent, basis } => J::obj(vec![
                ("status", J::str("replaced")),
                ("equivalent", J::bool(*equivalent)),
                (
                    "basis",
                    basis.map(|basis| J::str(basis.name())).unwrap_or(J::Null),
                ),
            ]),
            ObjectStatus::PreservedUnaffected => {
                J::obj(vec![("status", J::str("preserved-unaffected"))])
            }
            ObjectStatus::PreservedByEquivalence {
                changed_dependencies,
            } => J::obj(vec![
                ("status", J::str("preserved-by-equivalence")),
                (
                    "changed_dependencies",
                    j_string_array_text(changed_dependencies),
                ),
            ]),
            ObjectStatus::Invalidated { reason, detail } => J::obj(vec![
                ("status", J::str("invalidated")),
                ("reason", J::str(reason.clone())),
                ("detail", J::str(detail.clone())),
            ]),
        }
    }
}

#[derive(Debug, Clone)]
pub struct InvalidationReport {
    statuses: BTreeMap<ObjectId, ObjectStatus>,
    replaced: Vec<ObjectId>,
    preserved_unaffected: Vec<ObjectId>,
    preserved_by_equivalence: Vec<ObjectId>,
    invalidated: Vec<ObjectId>,
    provenance_monotonic: bool,
    pins_rechecked: usize,
}

impl InvalidationReport {
    pub fn status(&self, id: &ObjectId) -> Option<&ObjectStatus> {
        self.statuses.get(id)
    }

    pub fn statuses(&self) -> &BTreeMap<ObjectId, ObjectStatus> {
        &self.statuses
    }

    pub fn replaced(&self) -> &[ObjectId] {
        &self.replaced
    }

    pub fn preserved_unaffected(&self) -> &[ObjectId] {
        &self.preserved_unaffected
    }

    pub fn preserved_by_equivalence(&self) -> &[ObjectId] {
        &self.preserved_by_equivalence
    }

    pub fn invalidated(&self) -> &[ObjectId] {
        &self.invalidated
    }

    pub fn provenance_monotonic(&self) -> bool {
        self.provenance_monotonic
    }

    pub fn pins_rechecked(&self) -> usize {
        self.pins_rechecked
    }

    pub fn to_json(&self) -> J {
        fn ids(ids: &[ObjectId]) -> J {
            j_string_array_text(
                &ids.iter()
                    .map(|id| id.as_str().to_string())
                    .collect::<Vec<_>>(),
            )
        }
        J::obj(vec![
            (
                "statuses",
                J::Obj(
                    self.statuses
                        .iter()
                        .map(|(id, status)| (id.as_str().to_string(), status.to_json()))
                        .collect(),
                ),
            ),
            ("replaced", ids(&self.replaced)),
            ("preserved_unaffected", ids(&self.preserved_unaffected)),
            (
                "preserved_by_equivalence",
                ids(&self.preserved_by_equivalence),
            ),
            ("invalidated", ids(&self.invalidated)),
            ("provenance_monotonic", J::bool(self.provenance_monotonic)),
            ("pins_rechecked", J::int(self.pins_rechecked as i64)),
        ])
    }
}

fn pin_identity_for(pin: &Pin, dependency: &MathObject) -> TrustResult<String> {
    match pin.mode() {
        PinMode::Semantic => semantic_identity(dependency),
        PinMode::Content => Ok(dependency.digest().to_string()),
    }
}

/// Dependency-directed invalidation.
///
/// * A changed object that has an independently established equivalence claim
///   (re-verified here) is `Replaced { equivalent: true }`; otherwise
///   `Replaced { equivalent: false }`.
/// * Objects not reachable from any changed id are `PreservedUnaffected`.
/// * Affected objects are preserved only when every changed dependency is
///   equivalent and all of their pins still match the new identities; any
///   failing pin or any invalidated dependency invalidates them (fail closed).
/// * Provenance must grow monotonically: removing provenance from the closure
///   or from local provenance is refused.
pub fn invalidate(
    snapshot: &Snapshot,
    changes: &[Change],
    claims: &[EquivalenceClaim],
) -> TrustResult<InvalidationReport> {
    if changes.is_empty() {
        return invalid("no-changes", "at least one change is required");
    }
    let mut changed_ids: BTreeSet<ObjectId> = BTreeSet::new();
    for change in changes {
        if !changed_ids.insert(change.id().clone()) {
            return invalid("duplicate-change", change.id().to_string());
        }
    }
    let mut claim_map: BTreeMap<ObjectId, &EquivalenceClaim> = BTreeMap::new();
    for claim in claims {
        if !changed_ids.contains(claim.id()) {
            return invalid("unknown-claim", claim.id().to_string());
        }
        if claim_map.insert(claim.id().clone(), claim).is_some() {
            return invalid("duplicate-claim", claim.id().to_string());
        }
    }

    // Build the new object graph.
    let mut new_objects = snapshot.objects().clone();
    for change in changes {
        let old = match snapshot.object(change.id()) {
            Some(old) => old,
            None => return invalid("unknown-change-id", change.id().to_string()),
        };
        if change.replacement().id() != change.id() {
            return invalid("change-id-mismatch", change.id().to_string());
        }
        if change.replacement().kind() != old.kind() {
            return invalid("change-kind-mismatch", change.id().to_string());
        }
        for record in old.local_provenance().records() {
            if !change.replacement().local_provenance().contains(record) {
                return invalid(
                    "provenance-regression",
                    format!("{} drops provenance {}", change.id(), record.origin()),
                );
            }
        }
        new_objects.insert(change.id().clone(), change.replacement().clone());
    }

    // New graph must be closed, acyclic and pin-consistent; provenance must be
    // monotonic over the closure.
    let new_closure = compute_closure(&new_objects)?;
    let provenance_monotonic = true;
    for (id, new_closure_set) in &new_closure {
        if let Some(old_object) = snapshot.object(id) {
            for record in old_object.local_provenance().records() {
                if !new_closure_set.contains(record) {
                    return invalid(
                        "provenance-regression",
                        format!("{id} closure drops local provenance {}", record.origin()),
                    );
                }
            }
        }
        if let Some(old_closure) = snapshot.provenance_of(id) {
            if !old_closure.records().is_subset(new_closure_set.records()) {
                return invalid(
                    "provenance-regression",
                    format!("{id} closure lost inherited provenance"),
                );
            }
        }
    }
    for id in &changed_ids {
        let object = new_objects.get(id).unwrap();
        for dependency in object.dependencies() {
            if !new_objects.contains_key(dependency) {
                return invalid(
                    "unknown-dependency",
                    format!("{id} replacement depends on missing {dependency}"),
                );
            }
        }
        for pin in object.pins() {
            let dependency = match new_objects.get(pin.id()) {
                Some(dependency) => dependency,
                None => return invalid("unknown-dependency", pin.id().to_string()),
            };
            if !object.dependencies().contains(pin.id()) {
                return invalid(
                    "pin-not-a-dependency",
                    format!("{id} pins non-dependency {}", pin.id()),
                );
            }
            let expected = pin_identity_for(pin, dependency)?;
            if pin.identity() != expected {
                return invalid(
                    "replacement-pin-mismatch",
                    format!("{id} pin on {} expected={expected}", pin.id()),
                );
            }
        }
    }

    // Verify claims and classify changed objects.
    let mut change_status: BTreeMap<ObjectId, ObjectStatus> = BTreeMap::new();
    for change in changes {
        let old = snapshot.object(change.id()).unwrap();
        let replacement = change.replacement();
        let status = match claim_map.get(change.id()) {
            Some(claim) => {
                claim.verify(old, replacement)?;
                ObjectStatus::Replaced {
                    equivalent: true,
                    basis: Some(claim.basis()),
                }
            }
            None => {
                let identical = old.digest() == replacement.digest();
                if identical {
                    ObjectStatus::Replaced {
                        equivalent: true,
                        basis: Some(EquivalenceBasis::Identical),
                    }
                } else {
                    ObjectStatus::Replaced {
                        equivalent: false,
                        basis: None,
                    }
                }
            }
        };
        change_status.insert(change.id().clone(), status);
    }

    // Forward consumers over the union of the old and new graphs.
    let mut consumers: BTreeMap<ObjectId, BTreeSet<ObjectId>> = BTreeMap::new();
    for map in [snapshot.objects(), &new_objects] {
        for (id, object) in map {
            for dependency in object.dependencies() {
                consumers
                    .entry(dependency.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
    }
    let mut affected: BTreeSet<ObjectId> = BTreeSet::new();
    let mut queue: VecDeque<ObjectId> = VecDeque::new();
    for id in &changed_ids {
        queue.push_back(id.clone());
    }
    while let Some(id) = queue.pop_front() {
        if let Some(list) = consumers.get(&id) {
            for consumer in list {
                if !changed_ids.contains(consumer) && affected.insert(consumer.clone()) {
                    queue.push_back(consumer.clone());
                }
            }
        }
    }

    // Evaluate affected objects in dependency order (new graph is acyclic).
    let mut memo: BTreeMap<ObjectId, ObjectStatus> = BTreeMap::new();
    let mut pins_rechecked: usize = 0;

    fn evaluate(
        id: &ObjectId,
        affected: &BTreeSet<ObjectId>,
        change_status: &BTreeMap<ObjectId, ObjectStatus>,
        new_objects: &BTreeMap<ObjectId, MathObject>,
        memo: &mut BTreeMap<ObjectId, ObjectStatus>,
        pins_rechecked: &mut usize,
    ) -> TrustResult<ObjectStatus> {
        if let Some(status) = change_status.get(id) {
            return Ok(status.clone());
        }
        if !affected.contains(id) {
            return Ok(ObjectStatus::PreservedUnaffected);
        }
        if let Some(status) = memo.get(id) {
            return Ok(status.clone());
        }
        let object = new_objects
            .get(id)
            .ok_or_else(|| invalid_refusal("unknown-change-id", id.to_string()))?;
        let mut changed_dependencies: BTreeSet<String> = BTreeSet::new();
        for dependency_id in object.dependencies() {
            if let Some(status) = change_status.get(dependency_id) {
                match status {
                    ObjectStatus::Replaced {
                        equivalent: true, ..
                    } => {
                        changed_dependencies.insert(dependency_id.as_str().to_string());
                    }
                    ObjectStatus::Replaced {
                        equivalent: false, ..
                    } => {
                        let status = ObjectStatus::Invalidated {
                            reason: "dependency-changed-without-equivalence".to_string(),
                            detail: dependency_id.as_str().to_string(),
                        };
                        memo.insert(id.clone(), status.clone());
                        return Ok(status);
                    }
                    _ => {}
                }
                continue;
            }
            let dependency_status = evaluate(
                dependency_id,
                affected,
                change_status,
                new_objects,
                memo,
                pins_rechecked,
            )?;
            match &dependency_status {
                ObjectStatus::Invalidated { reason, .. } => {
                    let status = ObjectStatus::Invalidated {
                        reason: "dependency-invalidated".to_string(),
                        detail: format!("{dependency_id} ({reason})"),
                    };
                    memo.insert(id.clone(), status.clone());
                    return Ok(status);
                }
                ObjectStatus::PreservedByEquivalence {
                    changed_dependencies: inherited,
                } => {
                    for item in inherited {
                        changed_dependencies.insert(item.clone());
                    }
                }
                _ => {}
            }
        }
        // Recheck every pin against the new dependencies.
        for pin in object.pins() {
            *pins_rechecked += 1;
            let dependency = match new_objects.get(pin.id()) {
                Some(dependency) => dependency,
                None => {
                    let status = ObjectStatus::Invalidated {
                        reason: "unknown-dependency".to_string(),
                        detail: pin.id().to_string(),
                    };
                    memo.insert(id.clone(), status.clone());
                    return Ok(status);
                }
            };
            let expected = pin_identity_for(pin, dependency)?;
            if pin.identity() != expected {
                let reason = match pin.mode() {
                    PinMode::Semantic => "semantic-pin-mismatch",
                    PinMode::Content => "content-pin-mismatch",
                };
                let status = ObjectStatus::Invalidated {
                    reason: reason.to_string(),
                    detail: format!("pin on {} expected={expected}", pin.id()),
                };
                memo.insert(id.clone(), status.clone());
                return Ok(status);
            }
        }
        let status = ObjectStatus::PreservedByEquivalence {
            changed_dependencies: changed_dependencies.into_iter().collect(),
        };
        memo.insert(id.clone(), status.clone());
        Ok(status)
    }

    let mut statuses: BTreeMap<ObjectId, ObjectStatus> = BTreeMap::new();
    for id in snapshot.objects().keys() {
        let status = evaluate(
            id,
            &affected,
            &change_status,
            &new_objects,
            &mut memo,
            &mut pins_rechecked,
        )?;
        statuses.insert(id.clone(), status);
    }

    let mut replaced = Vec::new();
    let mut preserved_unaffected = Vec::new();
    let mut preserved_by_equivalence = Vec::new();
    let mut invalidated = Vec::new();
    for (id, status) in &statuses {
        match status {
            ObjectStatus::Replaced { .. } => replaced.push(id.clone()),
            ObjectStatus::PreservedUnaffected => preserved_unaffected.push(id.clone()),
            ObjectStatus::PreservedByEquivalence { .. } => {
                preserved_by_equivalence.push(id.clone())
            }
            ObjectStatus::Invalidated { .. } => invalidated.push(id.clone()),
        }
    }

    Ok(InvalidationReport {
        statuses,
        replaced,
        preserved_unaffected,
        preserved_by_equivalence,
        invalidated,
        provenance_monotonic,
        pins_rechecked,
    })
}

// ---------------------------------------------------------------------------
// Convenience accessors used by tests and reports
// ---------------------------------------------------------------------------

/// Summary of the module's design in machine-readable form.
pub fn design_summary() -> J {
    J::obj(vec![
        ("task", J::str(TASK)),
        ("schema", J::str(SCHEMA)),
        ("invariant", J::str(RESTORE_INVARIANT)),
        ("object_kinds", j_string_array_text(&OBJECT_KINDS.iter().map(|k| k.to_string()).collect::<Vec<_>>())),
        ("provenance_relation", J::str("P(v)=P_local(v) union union P(u_i)")),
        ("validity_separate_from_admissibility", J::bool(true)),
        ("unchecked_deserialization", J::bool(false)),
        (
            "invalidation_rule",
            J::str(
                "preserve unaffected work only when equivalence/dependency conditions are independently established",
            ),
        ),
    ])
}
