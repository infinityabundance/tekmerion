//! AI consumer capabilities and six-operation service-contract extensions
//! (T11.129).
//!
//! **Not on the native verdict path.** This module is a native Rust subsystem
//! for AI consumers of Tekmerion. The only positive mathematical verdict it
//! reports is produced by [`crate::native::check`] on a parsed
//! [`crate::native::Certificate`]; nothing here invents a proof or upgrades
//! missing evidence. Every capability is deterministic and offline, with
//! `BTreeMap`/`BTreeSet` iteration and no clock or randomness in capability
//! results. Timing appears only in the separate benchmark report.
//!
//! The capability modules are:
//!
//! * [`proof_answer`] — T11.129.1 proof-carrying answers;
//! * [`counterfactual`] — T11.129.2 certified counterfactual reasoning;
//! * [`checkpoint`] — T11.129.3 verifiable reasoning checkpoints;
//! * [`context`] — T11.129.4 mathematical context compression/retrieval;
//! * [`strongest`] — T11.129.5 strongest certified answer available;
//! * [`ambiguity`] — T11.129.6 semantic ambiguity resolution;
//! * [`voi`] — T11.129.7 value-of-information query planning;
//! * [`reconciliation`] — T11.129.8 multi-agent mathematical reconciliation;
//! * [`contract`] — T11.129.9 six-operation integration and benchmark.

pub mod ambiguity;
pub mod checkpoint;
pub mod context;
pub mod contract;
pub mod counterfactual;
pub mod proof_answer;
pub mod reconciliation;
pub mod strongest;
pub mod voi;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;
use std::time::Instant;

use crate::native::{check, Certificate, Sort, Term};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const REQUEST_SCHEMA: &str = "tekmerion.ai-consumer-request/1";
pub const PROOF_ANSWER_SCHEMA: &str = "tekmerion.ai-consumer-proof-answer/1";
pub const COUNTERFACTUAL_SCHEMA: &str = "tekmerion.ai-consumer-counterfactual/1";
pub const CHECKPOINT_SCHEMA: &str = "tekmerion.ai-consumer-checkpoint/1";
pub const CONTEXT_CHECKPOINT_SCHEMA: &str = "tekmerion.ai-consumer-context-checkpoint/1";
pub const CONTEXT_RETRIEVAL_SCHEMA: &str = "tekmerion.ai-consumer-context-retrieval/1";
pub const STRONGEST_SCHEMA: &str = "tekmerion.ai-consumer-strongest/1";
pub const AMBIGUITY_SCHEMA: &str = "tekmerion.ai-consumer-ambiguity/1";
pub const VOI_SCHEMA: &str = "tekmerion.ai-consumer-voi/1";
pub const RECONCILIATION_SCHEMA: &str = "tekmerion.ai-consumer-reconciliation/1";
pub const CONTRACT_SCHEMA: &str = "tekmerion.ai-consumer-contract/1";
pub const BENCHMARK_SCHEMA: &str = "tekmerion.ai-consumer-benchmark/1";
pub const COMPACT_SCHEMA: &str = "tekmerion.ai-consumer-compact/1";

pub const EXIT_OK: i32 = 0;
pub const EXIT_REFUSED: i32 = 1;
pub const EXIT_USAGE: i32 = 2;

/// A request-shape or fail-closed refusal that prevents producing a capability
/// document at all. Mathematical refusals (a certificate the native checker
/// rejects, a policy refusal, an invalidated binding) are represented inside
/// the capability document with `ok: false` and exit code 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerError {
    pub code: String,
    pub message: String,
}

impl ConsumerError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        ConsumerError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ConsumerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ConsumerError {}

pub type CResult<T> = Result<T, ConsumerError>;

pub fn err<T>(code: impl Into<String>, message: impl Into<String>) -> CResult<T> {
    Err(ConsumerError::new(code, message))
}

// ---------------------------------------------------------------------------
// JSON field helpers
// ---------------------------------------------------------------------------

pub fn obj<'a>(value: &'a Json, what: &str) -> CResult<&'a BTreeMap<String, Json>> {
    value
        .as_obj()
        .ok_or_else(|| ConsumerError::new("invalid-request", format!("{what} must be an object")))
}

pub fn req_field<'a>(value: &'a Json, key: &str) -> CResult<&'a Json> {
    value.get(key).ok_or_else(|| {
        ConsumerError::new("invalid-request", format!("missing required field {key:?}"))
    })
}

pub fn str_field<'a>(value: &'a Json, key: &str) -> CResult<&'a str> {
    req_field(value, key)?.as_str().ok_or_else(|| {
        ConsumerError::new("invalid-request", format!("field {key:?} must be a string"))
    })
}

pub fn opt_str<'a>(value: &'a Json, key: &str) -> CResult<Option<&'a str>> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(text)) => Ok(Some(text)),
        Some(_) => err(
            "invalid-request",
            format!("field {key:?} must be a string or null"),
        ),
    }
}

pub fn bool_field(value: &Json, key: &str) -> CResult<bool> {
    req_field(value, key)?.as_bool().ok_or_else(|| {
        ConsumerError::new(
            "invalid-request",
            format!("field {key:?} must be a boolean"),
        )
    })
}

pub fn opt_bool(value: &Json, key: &str, default: bool) -> CResult<bool> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(default),
        Some(Json::Bool(flag)) => Ok(*flag),
        Some(_) => err(
            "invalid-request",
            format!("field {key:?} must be a boolean"),
        ),
    }
}

pub fn u64_field(value: &Json, key: &str) -> CResult<u64> {
    req_field(value, key)?.as_u64().ok_or_else(|| {
        ConsumerError::new(
            "invalid-request",
            format!("field {key:?} must be a non-negative integer"),
        )
    })
}

pub fn opt_u64(value: &Json, key: &str) -> CResult<Option<u64>> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(field) => field.as_u64().map(Some).ok_or_else(|| {
            ConsumerError::new(
                "invalid-request",
                format!("field {key:?} must be a non-negative integer"),
            )
        }),
    }
}

pub fn f64_field(value: &Json, key: &str) -> CResult<f64> {
    let number = req_field(value, key)?.as_f64().ok_or_else(|| {
        ConsumerError::new("invalid-request", format!("field {key:?} must be a number"))
    })?;
    if !number.is_finite() {
        return err("invalid-request", format!("field {key:?} must be finite"));
    }
    Ok(number)
}

pub fn opt_f64(value: &Json, key: &str) -> CResult<Option<f64>> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(field) => {
            let number = field.as_f64().ok_or_else(|| {
                ConsumerError::new("invalid-request", format!("field {key:?} must be a number"))
            })?;
            if !number.is_finite() {
                return err("invalid-request", format!("field {key:?} must be finite"));
            }
            Ok(Some(number))
        }
    }
}

pub fn array_field<'a>(value: &'a Json, key: &str) -> CResult<&'a [Json]> {
    req_field(value, key)?.as_array().ok_or_else(|| {
        ConsumerError::new("invalid-request", format!("field {key:?} must be an array"))
    })
}

pub fn opt_array_field<'a>(value: &'a Json, key: &str) -> CResult<Option<&'a [Json]>> {
    match value.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Arr(items)) => Ok(Some(items)),
        Some(_) => err("invalid-request", format!("field {key:?} must be an array")),
    }
}

pub fn object_field<'a>(value: &'a Json, key: &str) -> CResult<&'a BTreeMap<String, Json>> {
    req_field(value, key)?.as_obj().ok_or_else(|| {
        ConsumerError::new(
            "invalid-request",
            format!("field {key:?} must be an object"),
        )
    })
}

pub fn string_array(value: &Json, key: &str) -> CResult<Vec<String>> {
    let mut out = Vec::new();
    for (index, item) in array_field(value, key)?.iter().enumerate() {
        let text = item.as_str().ok_or_else(|| {
            ConsumerError::new(
                "invalid-request",
                format!("{key}[{index}] must be a string"),
            )
        })?;
        out.push(text.to_string());
    }
    Ok(out)
}

pub fn opt_string_array(value: &Json, key: &str) -> CResult<Vec<String>> {
    match opt_array_field(value, key)? {
        None => Ok(Vec::new()),
        Some(items) => {
            let mut out = Vec::new();
            for (index, item) in items.iter().enumerate() {
                let text = item.as_str().ok_or_else(|| {
                    ConsumerError::new(
                        "invalid-request",
                        format!("{key}[{index}] must be a string"),
                    )
                })?;
                out.push(text.to_string());
            }
            Ok(out)
        }
    }
}

pub fn jstr(text: impl Into<String>) -> Json {
    Json::Str(text.into())
}

pub fn jbool(flag: bool) -> Json {
    Json::Bool(flag)
}

pub fn jint(value: i64) -> Json {
    Json::Num(value as f64)
}

pub fn juint(value: u64) -> Json {
    Json::Num(value as f64)
}

pub fn jnum(value: f64) -> Json {
    Json::Num(value)
}

pub fn jopt_str(value: Option<&str>) -> Json {
    match value {
        Some(text) => Json::Str(text.to_string()),
        None => Json::Null,
    }
}

pub fn jobj<I, K>(members: I) -> Json
where
    I: IntoIterator<Item = (K, Json)>,
    K: Into<String>,
{
    Json::object(members)
}

pub fn jarr<I>(items: I) -> Json
where
    I: IntoIterator<Item = Json>,
{
    Json::array(items)
}

pub fn canonical_json(value: &Json) -> String {
    json::encode(value)
}

pub fn json_sha256(value: &Json) -> String {
    sha256::hex(canonical_json(value).as_bytes())
}

/// Deterministic, explicitly heuristic token estimate: `ceil(utf8_bytes / 4)`.
pub fn token_estimate(text: &str) -> usize {
    (text.len() + 3) / 4
}

pub fn parse_json_text(text: &str) -> CResult<Json> {
    json::parse(text.as_bytes()).map_err(|error| ConsumerError::new("invalid-json", error))
}

pub fn parse_term_str(text: &str) -> CResult<Term> {
    Term::parse(text).map_err(|error| ConsumerError::new("invalid-term", error.to_string()))
}

pub fn parse_term_field(value: &Json, key: &str) -> CResult<Term> {
    let text = str_field(value, key)?;
    parse_term_str(text)
}

pub fn parse_proposition_field(value: &Json, key: &str) -> CResult<Term> {
    let term = parse_term_field(value, key)?;
    if term.sort() != Sort::Bool {
        return err(
            "invalid-proposition",
            format!(
                "field {key:?} is not a Boolean proposition: {}",
                term.render()
            ),
        );
    }
    Ok(term)
}

pub fn term_digest_hex(term: &Term) -> String {
    term.digest().hex()
}

pub fn term_object(term: &Term) -> Json {
    jobj([
        ("proposition", jstr(term.render())),
        ("digest", jstr(term_digest_hex(term))),
    ])
}

pub fn negate_proposition(term: &Term) -> CResult<Term> {
    if term.sort() != Sort::Bool {
        return err(
            "invalid-proposition",
            format!("cannot negate non-proposition {}", term.render()),
        );
    }
    match term {
        Term::Not(inner) => Ok((**inner).clone()),
        _ => Term::not(term.clone())
            .map_err(|error| ConsumerError::new("invalid-proposition", error.to_string())),
    }
}

// ---------------------------------------------------------------------------
// Protected-path guard
// ---------------------------------------------------------------------------

/// Refuse to read any path inside the repository's protected proof/answer
/// areas. This guard is intentionally conservative and string based: it is a
/// safety fence for evidence locators, not a resolver. Evidence paths in tests
/// point at ordinary fixtures.
pub fn is_protected_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    if lower.contains(".bench/s2n-bignum/") && lower.contains("/proofs") {
        return true;
    }
    if lower.contains(".bench/ml_files") {
        return true;
    }
    if lower.contains(".bench/toplevel-thms/") && lower.contains(".ml") {
        return true;
    }
    if lower.contains("research/axis-a/observations/") && lower.ends_with("answer.fed") {
        return true;
    }
    if lower.contains(".bench/t1111185/emission/answer.txt") {
        return true;
    }
    if lower.contains("research/axis-a/proof-consultations.jsonl") {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// Native certificate evidence verification and cache
// ---------------------------------------------------------------------------

/// A certificate accepted by [`crate::native::check`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedCertificate {
    pub proposition: Term,
    pub proposition_render: String,
    pub proposition_digest: String,
    pub theorem_digest: String,
    pub certificate_sha256: String,
    pub certificate_bytes: usize,
}

impl VerifiedCertificate {
    pub fn to_json(&self) -> Json {
        jobj([
            ("proposition", jstr(self.proposition_render.clone())),
            ("proposition_digest", jstr(self.proposition_digest.clone())),
            ("theorem_digest", jstr(self.theorem_digest.clone())),
            ("certificate_sha256", jstr(self.certificate_sha256.clone())),
            ("certificate_bytes", juint(self.certificate_bytes as u64)),
        ])
    }
}

/// Parse and check one certificate through the real native checker.
pub fn verify_native_certificate(bytes: &[u8]) -> Result<VerifiedCertificate, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|error| format!("certificate payload is not UTF-8: {error}"))?;
    let cert =
        Certificate::parse(text).map_err(|error| format!("certificate parse refused: {error}"))?;
    let theorem = check(&cert).map_err(|error| format!("native checker refused: {error}"))?;
    let proposition = theorem.proposition().clone();
    let proposition_render = theorem.render();
    let proposition_digest = term_digest_hex(&proposition);
    let theorem_digest = theorem.digest().hex();
    let certificate_sha256 = sha256::hex(bytes);
    Ok(VerifiedCertificate {
        proposition,
        proposition_render,
        proposition_digest,
        theorem_digest,
        certificate_sha256,
        certificate_bytes: bytes.len(),
    })
}

/// Content-addressed verification cache. A cache hit means the same
/// certificate bytes were already accepted (or refused) by the native checker,
/// so unchanged verified evidence is reused without re-checking the proof.
#[derive(Clone, Debug, Default)]
pub struct EvidenceCache {
    verified: BTreeMap<String, VerifiedCertificate>,
    refused: BTreeMap<String, String>,
    pub hits: u64,
    pub misses: u64,
    pub native_checks: u64,
}

impl EvidenceCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn verify_bytes(&mut self, bytes: &[u8]) -> Result<VerifiedCertificate, String> {
        let digest = sha256::hex(bytes);
        if let Some(found) = self.verified.get(&digest) {
            self.hits += 1;
            return Ok(found.clone());
        }
        if let Some(reason) = self.refused.get(&digest) {
            self.hits += 1;
            return Err(reason.clone());
        }
        self.misses += 1;
        self.native_checks += 1;
        match verify_native_certificate(bytes) {
            Ok(verified) => {
                self.verified.insert(digest, verified.clone());
                Ok(verified)
            }
            Err(reason) => {
                self.refused.insert(digest, reason.clone());
                Err(reason)
            }
        }
    }

    pub fn verify_text(&mut self, text: &str) -> Result<VerifiedCertificate, String> {
        self.verify_bytes(text.as_bytes())
    }

    /// Cached evidence applicability: find a previously verified certificate
    /// whose theorem proposition is exactly `proposition`. No file I/O and no
    /// native re-check occurs on a hit.
    pub fn apply_proposition(&mut self, proposition: &Term) -> Option<VerifiedCertificate> {
        for verified in self.verified.values() {
            if &verified.proposition == proposition {
                self.hits += 1;
                return Some(verified.clone());
            }
        }
        None
    }

    pub fn verified_count(&self) -> usize {
        self.verified.len()
    }

    pub fn refused_count(&self) -> usize {
        self.refused.len()
    }

    pub fn stats_json(&self) -> Json {
        jobj([
            ("verified_entries", juint(self.verified.len() as u64)),
            ("refused_entries", juint(self.refused.len() as u64)),
            ("hits", juint(self.hits)),
            ("misses", juint(self.misses)),
            ("native_checks", juint(self.native_checks)),
        ])
    }
}

/// One evidence reference after resolution. `status` is one of `verified`,
/// `refused`, `missing`, `declared_conditional`, `declared_empirical`, or
/// `unsupported`.
#[derive(Clone, Debug)]
pub struct ResolvedEvidence {
    pub reference: String,
    pub kind: String,
    pub status: String,
    pub locator: Option<String>,
    pub reason: Option<String>,
    pub verified: Option<VerifiedCertificate>,
    pub assumptions: Vec<String>,
    pub detail: Option<String>,
}

impl ResolvedEvidence {
    pub fn is_verified(&self) -> bool {
        self.status == "verified"
    }

    pub fn is_refused(&self) -> bool {
        self.status == "refused"
    }

    pub fn is_conditional(&self) -> bool {
        self.status == "declared_conditional"
    }

    pub fn is_empirical(&self) -> bool {
        self.status == "declared_empirical"
    }

    pub fn to_json(&self, expected: Option<&Term>) -> Json {
        let proposition_match = match (&self.verified, expected) {
            (Some(verified), Some(term)) => Some(&verified.proposition == term),
            _ => None,
        };
        let (cert_sha, theorem_digest, proposition, prop_digest) = match &self.verified {
            Some(verified) => (
                Json::Str(verified.certificate_sha256.clone()),
                Json::Str(verified.theorem_digest.clone()),
                Json::Str(verified.proposition_render.clone()),
                Json::Str(verified.proposition_digest.clone()),
            ),
            None => (Json::Null, Json::Null, Json::Null, Json::Null),
        };
        jobj([
            ("ref", jstr(self.reference.clone())),
            ("kind", jstr(self.kind.clone())),
            ("status", jstr(self.status.clone())),
            ("resolvable", jbool(self.locator.is_some())),
            ("locator", jopt_str(self.locator.as_deref())),
            ("certificate_sha256", cert_sha),
            ("theorem_digest", theorem_digest),
            ("proposition", proposition),
            ("proposition_digest", prop_digest),
            (
                "proposition_match",
                match proposition_match {
                    Some(flag) => jbool(flag),
                    None => Json::Null,
                },
            ),
            (
                "assumptions",
                jarr(self.assumptions.iter().cloned().map(Json::Str)),
            ),
            ("detail", jopt_str(self.detail.as_deref())),
            ("reason", jopt_str(self.reason.as_deref())),
            ("refused", jbool(self.is_refused())),
            ("native_check", jbool(self.is_verified())),
        ])
    }
}

fn evidence_string_field(item: &Json, keys: &[&str]) -> CResult<Option<String>> {
    for key in keys {
        if let Some(value) = item.get(*key) {
            if let Json::Str(text) = value {
                return Ok(Some(text.clone()));
            }
            if !value.is_null() {
                return err(
                    "invalid-request",
                    format!("evidence field {key:?} must be a string"),
                );
            }
        }
    }
    Ok(None)
}

fn evidence_item_kind(item: &Json) -> CResult<String> {
    Ok(match item.get("kind") {
        None | Some(Json::Null) => "native_certificate".to_string(),
        Some(Json::Str(text)) => text.clone(),
        Some(_) => return err("invalid-request", "evidence kind must be a string"),
    })
}

/// Resolve one evidence reference. Native certificates are read from an inline
/// payload or a non-protected path, checked for an optional expected SHA-256,
/// parsed, and handed to [`crate::native::check`]. Other declared kinds are
/// never promoted to established evidence.
pub fn resolve_evidence_item(
    item: &Json,
    index: usize,
    cache: &mut EvidenceCache,
) -> CResult<ResolvedEvidence> {
    let default_ref = format!("e{}", index + 1);
    if let Some(text) = item.as_str() {
        return resolve_native_certificate(
            default_ref,
            "native_certificate",
            None,
            Some(text.to_string()),
            None,
            cache,
        );
    }
    let object = obj(item, "evidence item")?;
    let _ = object;
    let reference = opt_str(item, "ref")?
        .unwrap_or(default_ref.as_str())
        .to_string();
    let kind = evidence_item_kind(item)?;
    match kind.as_str() {
        "native_certificate" | "certificate" | "certificate_inline" | "certificate_path" => {
            let path = opt_str(item, "certificate_path")?
                .or(opt_str(item, "path")?)
                .map(str::to_string);
            let inline = opt_str(item, "certificate")?
                .or(opt_str(item, "payload")?)
                .map(str::to_string);
            let expected =
                evidence_string_field(item, &["sha256", "certificate_sha256", "expected_sha256"])?;
            resolve_native_certificate(reference, &kind, path, inline, expected, cache)
        }
        "conditional" => {
            let assumptions = opt_string_array(item, "assumptions")?;
            let detail = evidence_string_field(item, &["detail", "statement"])?;
            Ok(ResolvedEvidence {
                reference,
                kind,
                status: "declared_conditional".to_string(),
                locator: None,
                reason: None,
                verified: None,
                assumptions,
                detail,
            })
        }
        "empirical" | "empirical_observation" => {
            let detail = evidence_string_field(item, &["detail", "observation", "statement"])?;
            Ok(ResolvedEvidence {
                reference,
                kind,
                status: "declared_empirical".to_string(),
                locator: None,
                reason: None,
                verified: None,
                assumptions: Vec::new(),
                detail,
            })
        }
        "prose" | "unstructured" | "unsupported" | "unresolved" => Ok(ResolvedEvidence {
            reference,
            kind,
            status: "unsupported".to_string(),
            locator: None,
            reason: Some("evidence kind is not machine-checkable".to_string()),
            verified: None,
            assumptions: Vec::new(),
            detail: evidence_string_field(item, &["detail"])?,
        }),
        other => Ok(ResolvedEvidence {
            reference,
            kind: other.to_string(),
            status: "unsupported".to_string(),
            locator: None,
            reason: Some(format!("unknown evidence kind {other:?}")),
            verified: None,
            assumptions: Vec::new(),
            detail: evidence_string_field(item, &["detail"])?,
        }),
    }
}

fn resolve_native_certificate(
    reference: String,
    kind: &str,
    path: Option<String>,
    inline: Option<String>,
    expected_sha: Option<String>,
    cache: &mut EvidenceCache,
) -> CResult<ResolvedEvidence> {
    let (bytes, source_locator) = if let Some(text) = inline {
        (text.into_bytes(), "inline".to_string())
    } else if let Some(path) = path {
        if is_protected_path(&path) {
            return Ok(ResolvedEvidence {
                reference,
                kind: kind.to_string(),
                status: "refused".to_string(),
                locator: Some(path),
                reason: Some("protected path refused by evidence policy".to_string()),
                verified: None,
                assumptions: Vec::new(),
                detail: None,
            });
        }
        match fs::read(Path::new(&path)) {
            Ok(bytes) => (bytes, path),
            Err(error) => {
                return Ok(ResolvedEvidence {
                    reference,
                    kind: kind.to_string(),
                    status: "missing".to_string(),
                    locator: Some(path),
                    reason: Some(format!("certificate path unreadable: {error}")),
                    verified: None,
                    assumptions: Vec::new(),
                    detail: None,
                })
            }
        }
    } else {
        return Ok(ResolvedEvidence {
            reference,
            kind: kind.to_string(),
            status: "missing".to_string(),
            locator: None,
            reason: Some("no certificate payload or certificate_path supplied".to_string()),
            verified: None,
            assumptions: Vec::new(),
            detail: None,
        });
    };

    let observed_sha = sha256::hex(&bytes);
    if let Some(expected) = expected_sha {
        if !expected.eq_ignore_ascii_case(&observed_sha) {
            return Ok(ResolvedEvidence {
                reference,
                kind: kind.to_string(),
                status: "refused".to_string(),
                locator: Some(format!("{}#sha256={}", source_locator, observed_sha)),
                reason: Some(format!(
                    "certificate digest mismatch: expected {expected}, observed {observed_sha}"
                )),
                verified: None,
                assumptions: Vec::new(),
                detail: None,
            });
        }
    }

    match cache.verify_bytes(&bytes) {
        Ok(verified) => {
            let locator = format!("{}#sha256={}", source_locator, verified.certificate_sha256);
            Ok(ResolvedEvidence {
                reference,
                kind: kind.to_string(),
                status: "verified".to_string(),
                locator: Some(locator),
                reason: None,
                verified: Some(verified),
                assumptions: Vec::new(),
                detail: None,
            })
        }
        Err(reason) => Ok(ResolvedEvidence {
            reference,
            kind: kind.to_string(),
            status: "refused".to_string(),
            locator: Some(format!("{}#sha256={}", source_locator, observed_sha)),
            reason: Some(reason),
            verified: None,
            assumptions: Vec::new(),
            detail: None,
        }),
    }
}

pub fn resolve_evidence_list(
    items: &[Json],
    cache: &mut EvidenceCache,
) -> CResult<Vec<ResolvedEvidence>> {
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(resolve_evidence_item(item, index, cache)?);
    }
    Ok(out)
}

/// True when any resolved evidence was refused by the native checker or
/// evidence policy. Such an outcome is fail-closed at the document level for
/// proof-carrying answers and retrieval.
pub fn any_refused(evidence: &[ResolvedEvidence]) -> bool {
    evidence.iter().any(ResolvedEvidence::is_refused)
}

pub fn compact_evidence_ref(claim_id: &str, evidence: &ResolvedEvidence) -> Json {
    let locator = evidence.locator.clone().unwrap_or_default();
    let status = evidence.status.clone();
    jobj([
        ("claim", jstr(claim_id)),
        ("ref", jstr(evidence.reference.clone())),
        ("kind", jstr(evidence.kind.clone())),
        ("status", jstr(status)),
        ("locator", jopt_str(evidence.locator.as_deref())),
        (
            "certificate_sha256",
            match &evidence.verified {
                Some(verified) => jstr(verified.certificate_sha256.clone()),
                None => Json::Null,
            },
        ),
        (
            "theorem_digest",
            match &evidence.verified {
                Some(verified) => jstr(verified.theorem_digest.clone()),
                None => Json::Null,
            },
        ),
        ("resolvable", jbool(!locator.is_empty())),
    ])
}

// ---------------------------------------------------------------------------
// Six-operation dispatch
// ---------------------------------------------------------------------------

/// Default task for each six-operation command.
pub fn default_task(operation: &str) -> Option<&'static str> {
    match operation {
        "reason" => Some("counterfactual"),
        "check" => Some("proof_answer"),
        "discover" => Some("ambiguity"),
        "generalize" => Some("context_compress"),
        "retrieve" => Some("context_retrieve"),
        "inspect" => Some("contract"),
        _ => None,
    }
}

/// Dispatch one operation/task pair to the capability implementation. The
/// six-operation vocabulary is preserved; `--task` selects the capability
/// within an operation. `contract` and `benchmark` are separate control
/// subcommands handled by the binary, though `inspect/contract` also works.
pub fn dispatch(operation: &str, task: Option<&str>, request: &Json) -> CResult<Json> {
    let task = match task {
        Some(value) => value,
        None => match default_task(operation) {
            Some(value) => value,
            None => {
                return err(
                    "unknown-operation",
                    format!("unknown operation {operation:?}"),
                )
            }
        },
    };
    let result = match (operation, task) {
        ("check", "proof_answer") | ("inspect", "proof_answer") => {
            proof_answer::check_answer(request)?
        }
        ("check", "derivation")
        | ("check", "checkpoint")
        | ("reason", "checkpoint")
        | ("inspect", "checkpoint") => checkpoint::check_checkpoints(request)?,
        ("check", "reconciliation")
        | ("inspect", "reconciliation")
        | ("reason", "reconciliation") => reconciliation::reconcile(request)?,
        ("reason", "counterfactual") => counterfactual::reason(request)?,
        ("reason", "strongest") | ("discover", "strongest") | ("generalize", "strongest") => {
            strongest::strongest(request)?
        }
        ("reason", "voi") | ("discover", "voi") => voi::plan(request)?,
        ("reason", "ambiguity") | ("discover", "ambiguity") | ("discover", "counterexample") => {
            ambiguity::resolve(request)?
        }
        ("generalize", "context_compress")
        | ("check", "context_compress")
        | ("reason", "context_compress") => context::compress_context(request)?,
        ("retrieve", "context_retrieve") | ("check", "context_retrieve") => {
            context::retrieve_context(request)?
        }
        ("retrieve", "fact") => context::retrieve_fact(request)?,
        ("inspect", "contract") => contract::contract_document()?,
        ("discover", "contract") | ("reason", "contract") | ("check", "contract") => {
            contract::contract_document()?
        }
        _ => {
            return err(
                "unknown-task",
                format!("operation {operation:?} does not support task {task:?}"),
            )
        }
    };
    Ok(result)
}

/// Compact default response used by the T11.129.9 token-budget target. It keeps
/// the decisive status/manifest fields and drops verbose per-step detail.
pub fn compact_default_response(result: &Json) -> Json {
    let schema = result.get_str("schema").unwrap_or("unknown");
    if schema == PROOF_ANSWER_SCHEMA {
        let claims: Vec<Json> = result
            .get("claims")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|claim| {
                        let binding = claim.get("binding");
                        jobj([
                            ("id", claim.get("id").cloned().unwrap_or(Json::Null)),
                            ("status", claim.get("status").cloned().unwrap_or(Json::Null)),
                            (
                                "binding_valid",
                                binding
                                    .and_then(|b| b.get("valid"))
                                    .cloned()
                                    .unwrap_or(Json::Null),
                            ),
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        return jobj([
            ("schema", jstr(COMPACT_SCHEMA)),
            ("source_schema", jstr(schema)),
            ("operation", jstr("check")),
            ("ok", result.get("ok").cloned().unwrap_or(Json::Bool(false))),
            (
                "manifest",
                result.get("manifest").cloned().unwrap_or(Json::Null),
            ),
            ("claims", jarr(claims)),
            (
                "refused_evidence_count",
                result
                    .get("evidence_refused_count")
                    .cloned()
                    .unwrap_or(Json::Null),
            ),
        ]);
    }
    jobj([
        ("schema", jstr(COMPACT_SCHEMA)),
        ("source_schema", jstr(schema)),
        ("ok", result.get("ok").cloned().unwrap_or(Json::Bool(false))),
        (
            "operation",
            result.get("operation").cloned().unwrap_or(Json::Null),
        ),
        (
            "summary",
            jstr("see full capability document for complete fields"),
        ),
    ])
}

/// Convenience wrapper used by benchmarks and tests to time an operation.
pub fn time_cresult<T, F: FnOnce() -> CResult<T>>(f: F) -> (CResult<T>, f64) {
    let start = Instant::now();
    let result = f();
    (result, start.elapsed().as_secs_f64() * 1000.0)
}

/// Common limitations stated alongside capability outputs.
pub fn common_limitations() -> Vec<String> {
    vec![
        "Not on the native verdict path; only native::check on a parsed Certificate can report an established mathematical proposition.".to_string(),
        "Declared assumptions, probabilities, weakenings and heuristic bridges are not certified by the native checker unless a certificate verifying the exact proposition is supplied.".to_string(),
        "Token counts are deterministic heuristic estimates (ceil(utf8_bytes/4)), not model tokenizer measurements.".to_string(),
    ]
}
