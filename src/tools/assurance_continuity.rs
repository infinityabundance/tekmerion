//! Continuous cryptographic mathematical assurance (T11.128.7).
//!
//! **Not on the verdict path.** Prototype/simulation of continuous assurance on
//! dependency change:
//!
//! * dependency closure is computed with the existing compact certificate IR
//!   (`certificate_ir::dependent_closure`) over the claim graph;
//! * each dependency change issues an authenticated, digest-chained
//!   invalidation record (HMAC-SHA-256 over a declared test-fixture key);
//! * affected downstream claims are invalidated, while independently unaffected
//!   claims preserve their evidence and attestation digests;
//! * successful reverification (independent `assurance_algebra::check_evidence`
//!   replay over updated bindings) issues a signed replacement attestation;
//! * a policy gate checks the replacement attestation, evidence replay,
//!   dependency currency, policy version/digest, signer authorisation and
//!   revocation, and rejects tampered, stale, unreverified or unauthorised
//!   records fail-closed.
//!
//! Test-fixture HMAC keys are declared fixtures only; external PKI is absent.
//! This is a prototype simulation, not a production proof-service and not a
//! mechanised universal theorem.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use sha2::{Digest as _, Sha256};

use crate::tools::assurance_algebra::{
    check_evidence, Evidence, EvidenceBindings, Formula, Foundation, ProofPayload, ProofStep,
    Statement,
};
use crate::tools::assurance_gate::hmac_sha256_hex;
use crate::tools::big_math::BigInt;
use crate::tools::certificate_ir::{dependent_closure, IrDocument, NodeData, WeightedPremise};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.assurance-continuity/1";
pub const POLICY_SCHEMA: &str = "tekmerion.assurance-continuity-policy/1";
pub const INVALIDATION_SCHEMA: &str = "tekmerion.assurance-invalidation/1";
pub const ATTESTATION_SCHEMA: &str = "tekmerion.assurance-attestation/1";
pub const TASK: &str = "T11.128.7";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContinuityError {
    pub code: String,
    pub message: String,
}

impl ContinuityError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> ContinuityError {
        ContinuityError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ContinuityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ContinuityError {}

fn error<T>(code: &str, message: impl Into<String>) -> Result<T, ContinuityError> {
    Err(ContinuityError::new(code, message))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    out
}

fn hex_decode(text: &str) -> Result<Vec<u8>, ContinuityError> {
    if text.len() % 2 != 0 {
        return error("Malformed", "hex string has odd length");
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(text.len() / 2);
    let digit = |byte: u8| -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    };
    let mut index = 0usize;
    while index < bytes.len() {
        let hi = digit(bytes[index]).ok_or_else(|| ContinuityError::new("Malformed", "bad hex"))?;
        let lo =
            digit(bytes[index + 1]).ok_or_else(|| ContinuityError::new("Malformed", "bad hex"))?;
        out.push((hi << 4) | lo);
        index += 2;
    }
    Ok(out)
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    let a = left.as_bytes();
    let b = right.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for index in 0..a.len() {
        diff |= a[index] ^ b[index];
    }
    diff == 0
}

fn hmac_local(key: &[u8], data: &[u8]) -> String {
    hmac_sha256_hex(key, data)
}

fn digest_of_body(body: &Json) -> String {
    sha256::hex(json::encode(body).as_bytes())
}

// ---------------------------------------------------------------------------
// Policy
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct KeyFixture {
    key_id: String,
    key_bytes: Vec<u8>,
    key_digest: String,
    authorised: bool,
    revoked: bool,
}

#[derive(Debug, Clone)]
struct ContinuityPolicy {
    policy_id: String,
    policy_version: u64,
    status: String,
    keys: Vec<KeyFixture>,
    revoked_claim_ids: BTreeSet<String>,
    revoked_evidence_digests: BTreeSet<String>,
    revoked_signer_ids: BTreeSet<String>,
    digest: String,
}

fn parse_string_set(
    value: Option<&Json>,
    field: &str,
) -> Result<BTreeSet<String>, ContinuityError> {
    let Some(value) = value else {
        return Ok(BTreeSet::new());
    };
    if value.is_null() {
        return Ok(BTreeSet::new());
    }
    let items = value.as_array().ok_or_else(|| {
        ContinuityError::new("InvalidPolicy", format!("{field} must be an array"))
    })?;
    let mut out = BTreeSet::new();
    for item in items {
        let text = item.as_str().ok_or_else(|| {
            ContinuityError::new("InvalidPolicy", format!("{field} entry not string"))
        })?;
        out.insert(text.to_string());
    }
    Ok(out)
}

fn parse_policy(value: &Json) -> Result<ContinuityPolicy, ContinuityError> {
    if value.get("schema").and_then(Json::as_str) != Some(POLICY_SCHEMA) {
        return error("InvalidPolicy", "policy schema mismatch");
    }
    let policy_id = value
        .get_str("policy_id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "policy_id missing"))?
        .to_string();
    let policy_version = value
        .get_u64("policy_version")
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "policy_version missing"))?;
    let status = value.get_str("status").unwrap_or("").to_string();
    if value.get_str("attestation_mode") != Some("declared_test_fixture") {
        return error(
            "InvalidPolicy",
            "continuity prototype requires attestation_mode declared_test_fixture",
        );
    }
    let fixture = value
        .get("attestation_fixture")
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "attestation_fixture missing"))?;
    if fixture.get_bool("declared_test_only") != Some(true)
        || fixture.get_bool("not_external_pki") != Some(true)
    {
        return error(
            "InvalidPolicy",
            "fixture must declare declared_test_only=true and not_external_pki=true",
        );
    }
    let key_items = fixture
        .get("keys")
        .and_then(Json::as_array)
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "fixture keys missing"))?;
    if key_items.is_empty() {
        return error("InvalidPolicy", "fixture keys empty");
    }
    let mut keys = Vec::new();
    let mut seen = BTreeSet::new();
    for item in key_items {
        let key_id = item
            .get_str("key_id")
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| ContinuityError::new("InvalidPolicy", "key_id missing"))?
            .to_string();
        if !seen.insert(key_id.clone()) {
            return error("InvalidPolicy", "duplicate key_id");
        }
        if item.get_str("algorithm") != Some("hmac-sha256") {
            return error("InvalidPolicy", "key algorithm must be hmac-sha256");
        }
        let key_hex = item
            .get_str("key_hex")
            .ok_or_else(|| ContinuityError::new("InvalidPolicy", "key_hex missing"))?;
        let key_bytes = hex_decode(key_hex)?;
        let declared_digest = item
            .get_str("key_digest")
            .ok_or_else(|| ContinuityError::new("InvalidPolicy", "key_digest missing"))?;
        let computed = sha256::hex(&key_bytes);
        if !sha256::is_hex_digest(declared_digest)
            || declared_digest.to_ascii_lowercase() != computed
        {
            return error("InvalidPolicy", "key_digest does not match key bytes");
        }
        keys.push(KeyFixture {
            key_id,
            key_bytes,
            key_digest: computed,
            authorised: item.get_bool("authorised").unwrap_or(false),
            revoked: item.get_bool("revoked").unwrap_or(false),
        });
    }
    let digest = sha256::hex(json::encode(value).as_bytes());
    Ok(ContinuityPolicy {
        policy_id,
        policy_version,
        status,
        keys,
        revoked_claim_ids: parse_string_set(value.get("revoked_claim_ids"), "revoked_claim_ids")?,
        revoked_evidence_digests: parse_string_set(
            value.get("revoked_evidence_digests"),
            "revoked_evidence_digests",
        )?,
        revoked_signer_ids: parse_string_set(
            value.get("revoked_signer_ids"),
            "revoked_signer_ids",
        )?,
        digest,
    })
}

fn first_key(policy: &Json) -> Result<(String, Vec<u8>), ContinuityError> {
    let key = policy
        .get("attestation_fixture")
        .and_then(|fixture| fixture.get("keys"))
        .and_then(Json::as_array)
        .and_then(|keys| keys.first())
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "fixture key missing"))?;
    let key_id = key
        .get_str("key_id")
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "key_id missing"))?
        .to_string();
    let key_hex = key
        .get_str("key_hex")
        .ok_or_else(|| ContinuityError::new("InvalidPolicy", "key_hex missing"))?;
    Ok((key_id, hex_decode(key_hex)?))
}

fn sign_payload(policy: &Json, payload: &str) -> Result<Json, ContinuityError> {
    let (key_id, key_bytes) = first_key(policy)?;
    let mac = hmac_local(&key_bytes, payload.as_bytes());
    Ok(Json::object([
        ("key_id", Json::Str(key_id)),
        ("algorithm", Json::Str("hmac-sha256".to_string())),
        ("mac_hex", Json::Str(mac)),
    ]))
}

fn verify_signature(
    policy: &ContinuityPolicy,
    signature: &Json,
    payload: &str,
) -> Result<(), ContinuityError> {
    if signature.get_str("algorithm") != Some("hmac-sha256") {
        return error("InvalidSignature", "unsupported signature algorithm");
    }
    let key_id = signature
        .get_str("key_id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| ContinuityError::new("UnknownSigner", "signature missing key_id"))?;
    let mac_hex = signature
        .get_str("mac_hex")
        .filter(|mac| sha256::is_hex_digest(mac))
        .ok_or_else(|| ContinuityError::new("InvalidSignature", "mac_hex must be 64 hex"))?
        .to_ascii_lowercase();
    let key = policy
        .keys
        .iter()
        .find(|key| key.key_id == key_id)
        .ok_or_else(|| ContinuityError::new("UnknownSigner", "unknown signer key"))?;
    if key.revoked || policy.revoked_signer_ids.contains(&key.key_id) {
        return error("RevokedSigner", "signer key is revoked");
    }
    if !key.authorised {
        return error("UnauthorizedSigner", "signer key is not authorised");
    }
    if sha256::hex(&key.key_bytes) != key.key_digest {
        return error("InvalidPolicy", "fixture key digest mismatch");
    }
    let expected = hmac_local(&key.key_bytes, payload.as_bytes());
    if !constant_time_eq(&mac_hex, &expected) {
        return error("InvalidSignature", "HMAC-SHA-256 verification failed");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Claim state and evidence graph
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ClaimState {
    id: String,
    statement: Statement,
    dependencies: Vec<String>,
    evidence: Evidence,
    status: String,
    generation: u64,
    attestation: Option<Json>,
    attestation_digest: Option<String>,
    invalidation_history: Vec<String>,
}

fn claim_digest(claim: &ClaimState) -> String {
    claim.evidence.digest()
}

fn binding_map_json(evidence: &Evidence) -> Json {
    let mut map = BTreeMap::new();
    for (id, digest) in &evidence.bindings.semantic {
        map.insert(format!("semantic:{id}"), Json::Str(digest.clone()));
    }
    for (id, digest) in &evidence.bindings.subject {
        map.insert(format!("subject:{id}"), Json::Str(digest.clone()));
    }
    for (id, digest) in &evidence.bindings.attestation {
        map.insert(format!("attestation:{id}"), Json::Str(digest.clone()));
    }
    Json::Obj(map)
}

fn make_evidence(
    theorem_id: &str,
    atom_name: &str,
    semantic: BTreeMap<String, String>,
) -> Result<Evidence, ContinuityError> {
    let atom = Formula::atom(atom_name);
    let statement = Statement::new(theorem_id, vec![atom.clone()], atom.clone())
        .map_err(|error| ContinuityError::new("Fixture", error.message))?;
    let evidence = Evidence {
        statement,
        foundation: Foundation::NaturalDeduction,
        proof: ProofPayload::NaturalDeduction(vec![ProofStep::Assume(atom)]),
        bindings: EvidenceBindings {
            semantic,
            subject: BTreeMap::new(),
            attestation: BTreeMap::new(),
        },
        lineage: Vec::new(),
    };
    check_evidence(&evidence).map_err(|error| {
        ContinuityError::new("Fixture", format!("{}: {}", error.code, error.message))
    })?;
    Ok(evidence)
}

fn initial_claims(
    old_a: &str,
    old_e: &str,
) -> Result<BTreeMap<String, ClaimState>, ContinuityError> {
    let mut claims = BTreeMap::new();
    let b = make_evidence(
        "continuity.claim.b",
        "p",
        BTreeMap::from([("dep_a".to_string(), old_a.to_string())]),
    )?;
    let c = make_evidence(
        "continuity.claim.c",
        "p",
        BTreeMap::from([("dep_a".to_string(), old_a.to_string())]),
    )?;
    let b_statement_digest = b.statement.digest();
    let c_statement_digest = c.statement.digest();
    let f = make_evidence(
        "continuity.claim.f",
        "p",
        BTreeMap::from([
            ("dep_a".to_string(), old_a.to_string()),
            ("claim_b".to_string(), b_statement_digest),
            ("claim_c".to_string(), c_statement_digest),
        ]),
    )?;
    let d = make_evidence(
        "continuity.claim.d",
        "r",
        BTreeMap::from([("dep_e".to_string(), old_e.to_string())]),
    )?;
    let e = make_evidence(
        "continuity.claim.e",
        "r",
        BTreeMap::from([("dep_e".to_string(), old_e.to_string())]),
    )?;
    let u = make_evidence("continuity.claim.u", "s", BTreeMap::new())?;
    for (id, evidence, dependencies) in [
        ("claim_b", b, vec!["dep_a".to_string()]),
        ("claim_c", c, vec!["dep_a".to_string()]),
        (
            "claim_f",
            f,
            vec!["claim_b".to_string(), "claim_c".to_string()],
        ),
        ("claim_d", d, vec!["dep_e".to_string()]),
        ("claim_e", e, vec!["dep_e".to_string()]),
        ("claim_u", u, Vec::new()),
    ] {
        claims.insert(
            id.to_string(),
            ClaimState {
                id: id.to_string(),
                statement: evidence.statement.clone(),
                dependencies,
                evidence,
                status: "valid".to_string(),
                generation: 0,
                attestation: None,
                attestation_digest: None,
                invalidation_history: Vec::new(),
            },
        );
    }
    Ok(claims)
}

fn build_graph(claims: &BTreeMap<String, ClaimState>) -> Result<IrDocument, ContinuityError> {
    let mut doc = IrDocument::new();
    for dependency in ["dep_a", "dep_e"] {
        doc.add_node(
            dependency,
            Vec::new(),
            format!("dependency:{dependency}"),
            NodeData::Composition { terms: Vec::new() },
        )
        .map_err(|error| ContinuityError::new("Fixture", error.to_string()))?;
    }
    for (id, claim) in claims {
        let terms = claim
            .dependencies
            .iter()
            .map(|dependency| {
                WeightedPremise::new(dependency.clone(), BigInt::from_i64(1), BigInt::from_i64(1))
            })
            .collect();
        doc.add_node(
            id.clone(),
            claim.dependencies.clone(),
            format!("claim:{}", claim.statement.theorem_id),
            NodeData::Composition { terms },
        )
        .map_err(|error| ContinuityError::new("Fixture", error.to_string()))?;
    }
    Ok(doc)
}

fn dependent_claim_ids(
    doc: &IrDocument,
    changed: &str,
    claims: &BTreeMap<String, ClaimState>,
) -> Result<Vec<String>, ContinuityError> {
    let affected = dependent_closure(doc, &[changed.to_string()])
        .map_err(|error| ContinuityError::new("DependencyClosure", error.to_string()))?;
    Ok(affected
        .into_iter()
        .filter(|id| claims.contains_key(id))
        .collect())
}

// ---------------------------------------------------------------------------
// Invalidation records and attestations
// ---------------------------------------------------------------------------

fn invalidation_body(record: &Json) -> Option<Json> {
    let obj = record.as_obj()?;
    let mut body = BTreeMap::new();
    for (key, value) in obj {
        if key == "record_digest" || key == "signature" {
            continue;
        }
        body.insert(key.clone(), value.clone());
    }
    Some(Json::Obj(body))
}

fn attestation_body(attestation: &Json) -> Option<Json> {
    let obj = attestation.as_obj()?;
    let mut body = BTreeMap::new();
    for (key, value) in obj {
        if key == "attestation_digest" || key == "signature" {
            continue;
        }
        body.insert(key.clone(), value.clone());
    }
    Some(Json::Obj(body))
}

#[allow(clippy::too_many_arguments)]
fn build_invalidation_record(
    policy: &Json,
    sequence: u64,
    change_id: &str,
    changed_dependency: &str,
    change_kind: &str,
    old_digest: &str,
    new_digest: &str,
    affected: &[String],
    unaffected: &[String],
    previous_record_digest: &str,
    issued_at_epoch: u64,
) -> Result<Json, ContinuityError> {
    let parsed = parse_policy(policy)?;
    if parsed.status != "active" {
        return error("PolicyCompliance", "policy is not active");
    }
    let body = Json::object([
        ("schema", Json::Str(INVALIDATION_SCHEMA.to_string())),
        ("sequence", Json::UInt(sequence)),
        ("change_id", Json::Str(change_id.to_string())),
        (
            "changed_dependency",
            Json::Str(changed_dependency.to_string()),
        ),
        ("change_kind", Json::Str(change_kind.to_string())),
        ("old_digest", Json::Str(old_digest.to_string())),
        ("new_digest", Json::Str(new_digest.to_string())),
        (
            "affected_claims",
            Json::Arr(affected.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "unaffected_claims",
            Json::Arr(unaffected.iter().cloned().map(Json::Str).collect()),
        ),
        (
            "previous_record_digest",
            Json::Str(previous_record_digest.to_string()),
        ),
        ("policy_id", Json::Str(parsed.policy_id.clone())),
        ("policy_version", Json::UInt(parsed.policy_version)),
        ("issued_at_epoch", Json::UInt(issued_at_epoch)),
    ]);
    let record_digest = digest_of_body(&body);
    let signature = sign_payload(policy, &record_digest)?;
    let mut obj = body.as_obj().cloned().unwrap_or_default();
    obj.insert("record_digest".to_string(), Json::Str(record_digest));
    obj.insert("signature".to_string(), signature);
    Ok(Json::Obj(obj))
}

fn verify_invalidation_record(
    record: &Json,
    policy_json: &Json,
    expected_previous: &str,
) -> Result<(), ContinuityError> {
    if record.get_str("schema") != Some(INVALIDATION_SCHEMA) {
        return error("RecordSchema", "invalidation record schema mismatch");
    }
    let policy = parse_policy(policy_json)?;
    let Some(body) = invalidation_body(record) else {
        return error("RecordMalformed", "record is not a JSON object");
    };
    let computed = digest_of_body(&body);
    let declared = record
        .get_str("record_digest")
        .ok_or_else(|| ContinuityError::new("RecordMalformed", "record_digest missing"))?;
    if computed != declared {
        return error(
            "RecordDigestMismatch",
            "record_digest does not match the canonical body",
        );
    }
    let previous = record
        .get_str("previous_record_digest")
        .ok_or_else(|| ContinuityError::new("ChainMismatch", "previous_record_digest missing"))?;
    if previous != expected_previous {
        return error(
            "ChainMismatch",
            "previous_record_digest does not match the expected chain head",
        );
    }
    if record.get_str("policy_id") != Some(policy.policy_id.as_str())
        || record.get_u64("policy_version") != Some(policy.policy_version)
    {
        return error(
            "PolicyCompliance",
            "record policy id/version does not match the active policy",
        );
    }
    if policy.revoked_claim_ids.iter().any(|claim| {
        record
            .get("affected_claims")
            .and_then(Json::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Json::as_str)
                    .any(|item| item == claim)
            })
            .unwrap_or(false)
    }) {
        return error("Revoked", "record references a revoked claim id");
    }
    let signature = record
        .get("signature")
        .ok_or_else(|| ContinuityError::new("InvalidSignature", "signature missing"))?;
    verify_signature(&policy, signature, declared)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn build_attestation(
    claim_id: &str,
    generation: u64,
    evidence: &Evidence,
    previous_attestation_digest: &str,
    invalidation_record_digest: &str,
    policy: &Json,
    verified_at_epoch: u64,
) -> Result<(Json, String), ContinuityError> {
    let parsed = parse_policy(policy)?;
    if parsed.status != "active" {
        return error("PolicyCompliance", "policy is not active");
    }
    let body = Json::object([
        ("schema", Json::Str(ATTESTATION_SCHEMA.to_string())),
        ("claim_id", Json::Str(claim_id.to_string())),
        ("generation", Json::UInt(generation)),
        ("evidence_digest", Json::Str(evidence.digest())),
        ("statement_digest", Json::Str(evidence.statement.digest())),
        ("dependency_digests", binding_map_json(evidence)),
        ("policy_id", Json::Str(parsed.policy_id.clone())),
        ("policy_version", Json::UInt(parsed.policy_version)),
        ("policy_digest", Json::Str(parsed.digest.clone())),
        (
            "invalidation_record_digest",
            Json::Str(invalidation_record_digest.to_string()),
        ),
        (
            "previous_attestation_digest",
            Json::Str(previous_attestation_digest.to_string()),
        ),
        ("verified_at_epoch", Json::UInt(verified_at_epoch)),
    ]);
    let attestation_digest = digest_of_body(&body);
    let signature = sign_payload(policy, &attestation_digest)?;
    let mut obj = body.as_obj().cloned().unwrap_or_default();
    obj.insert(
        "attestation_digest".to_string(),
        Json::Str(attestation_digest.clone()),
    );
    obj.insert("signature".to_string(), signature);
    Ok((Json::Obj(obj), attestation_digest))
}

fn verify_attestation_policy(attestation: &Json, policy_json: &Json, claim: &ClaimState) -> Json {
    let mut codes: BTreeSet<String> = BTreeSet::new();
    let mut record = |code: &str, codes: &mut BTreeSet<String>| {
        codes.insert(code.to_string());
    };
    let mut conditions: BTreeMap<String, bool> = BTreeMap::new();
    for key in [
        "authenticated_signer",
        "policy_compliance",
        "evidence_replay",
        "dependency_currency",
        "claim_reverified",
        "freshness_chain",
        "non_revocation",
    ] {
        conditions.insert(key.to_string(), true);
    }
    let policy = match parse_policy(policy_json) {
        Ok(policy) => Some(policy),
        Err(error) => {
            record(&error.code, &mut codes);
            None
        }
    };
    if attestation.get_str("schema") != Some(ATTESTATION_SCHEMA) {
        record("AttestationSchema", &mut codes);
    }
    let Some(body) = attestation_body(attestation) else {
        record("AttestationMalformed", &mut codes);
        conditions.insert("authenticated_signer".to_string(), false);
        return policy_verdict(&codes, &conditions);
    };
    let computed = digest_of_body(&body);
    let declared = attestation
        .get_str("attestation_digest")
        .unwrap_or("")
        .to_string();
    if computed != declared {
        record("AttestationDigestMismatch", &mut codes);
    }
    if let Some(policy) = policy.as_ref() {
        // Signer authenticity
        match attestation.get("signature") {
            Some(signature) => {
                if let Err(error) = verify_signature(policy, signature, &declared) {
                    record(&error.code, &mut codes);
                    conditions.insert("authenticated_signer".to_string(), false);
                }
            }
            None => {
                record("InvalidSignature", &mut codes);
                conditions.insert("authenticated_signer".to_string(), false);
            }
        }
        // Policy compliance
        if attestation.get_str("policy_id") != Some(policy.policy_id.as_str())
            || attestation.get_u64("policy_version") != Some(policy.policy_version)
            || attestation.get_str("policy_digest") != Some(policy.digest.as_str())
            || policy.status != "active"
        {
            record("PolicyCompliance", &mut codes);
            conditions.insert("policy_compliance".to_string(), false);
        }
        // Claim state
        if attestation.get_str("claim_id") != Some(claim.id.as_str()) {
            record("UnknownClaim", &mut codes);
            conditions.insert("claim_reverified".to_string(), false);
        }
        match claim.status.as_str() {
            "valid" | "reverified" => {}
            _ => {
                record("NotReverified", &mut codes);
                conditions.insert("claim_reverified".to_string(), false);
            }
        }
        if claim.attestation_digest.as_deref() != Some(declared.as_str()) {
            record("StaleAttestation", &mut codes);
            conditions.insert("freshness_chain".to_string(), false);
        }
        if attestation.get_str("previous_attestation_digest").is_none() {
            record("FreshnessChain", &mut codes);
            conditions.insert("freshness_chain".to_string(), false);
        }
        // Evidence replay and digest binding
        match check_evidence(&claim.evidence) {
            Ok(check) => {
                if attestation.get_str("evidence_digest") != Some(check.evidence_digest.as_str())
                    || attestation.get_str("statement_digest")
                        != Some(check.statement_digest.as_str())
                {
                    record("EvidenceDigestMismatch", &mut codes);
                    conditions.insert("evidence_replay".to_string(), false);
                }
            }
            Err(_) => {
                record("EvidenceInvalid", &mut codes);
                conditions.insert("evidence_replay".to_string(), false);
            }
        }
        // Dependency currency
        let expected = binding_map_json(&claim.evidence);
        if attestation
            .get("dependency_digests")
            .map(|value| json::encode(value))
            != Some(json::encode(&expected))
        {
            record("DependencyNotCurrent", &mut codes);
            conditions.insert("dependency_currency".to_string(), false);
        }
        // Non-revocation
        if policy.revoked_claim_ids.contains(&claim.id)
            || policy
                .revoked_evidence_digests
                .contains(&claim.evidence.digest())
        {
            record("Revoked", &mut codes);
            conditions.insert("non_revocation".to_string(), false);
        }
        if let Some(signature) = attestation.get("signature") {
            if let Some(key_id) = signature.get_str("key_id") {
                if policy.revoked_signer_ids.contains(key_id) {
                    record("RevokedSigner", &mut codes);
                    conditions.insert("non_revocation".to_string(), false);
                }
            }
        }
    } else {
        for condition in conditions.values_mut() {
            *condition = false;
        }
    }
    policy_verdict(&codes, &conditions)
}

fn policy_verdict(codes: &BTreeSet<String>, conditions: &BTreeMap<String, bool>) -> Json {
    let accepted = codes.is_empty() && conditions.values().all(|value| *value);
    let mut conditions_json = BTreeMap::new();
    for (key, value) in conditions {
        conditions_json.insert(key.clone(), Json::Bool(*value));
    }
    Json::object([
        (
            "verdict",
            Json::Str(if accepted { "accepted" } else { "refused" }.to_string()),
        ),
        ("accepted", Json::Bool(accepted)),
        ("conditions", Json::Obj(conditions_json)),
        (
            "failure_codes",
            Json::Arr(codes.iter().cloned().map(Json::Str).collect()),
        ),
    ])
}

fn reverify_claim(
    claim: &mut ClaimState,
    changed_dependency: &str,
    old_digest: &str,
    new_digest: &str,
    record_digest: &str,
    policy: &Json,
    epoch: u64,
) -> Result<String, ContinuityError> {
    let mut next = claim.clone();
    let mut updated = false;
    for map in [
        &mut next.evidence.bindings.semantic,
        &mut next.evidence.bindings.subject,
        &mut next.evidence.bindings.attestation,
    ] {
        if let Some(value) = map.get_mut(changed_dependency) {
            if value == old_digest {
                *value = new_digest.to_string();
                updated = true;
            }
        }
    }
    let _ = updated;
    next.evidence
        .lineage
        .push(format!("reverified_after:{record_digest}"));
    check_evidence(&next.evidence).map_err(|error| {
        ContinuityError::new("ProofReplay", format!("{}: {}", error.code, error.message))
    })?;
    let previous = next
        .attestation_digest
        .clone()
        .unwrap_or_else(|| "genesis".to_string());
    let generation = next.generation + 1;
    let (attestation, attestation_digest) = build_attestation(
        &next.id,
        generation,
        &next.evidence,
        &previous,
        record_digest,
        policy,
        epoch,
    )?;
    next.generation = generation;
    next.status = "reverified".to_string();
    next.attestation = Some(attestation.clone());
    next.attestation_digest = Some(attestation_digest.clone());
    next.invalidation_history.push(record_digest.to_string());
    let gate = verify_attestation_policy(&attestation, policy, &next);
    if gate.get_bool("accepted") != Some(true) {
        return error(
            "PolicyGateRefused",
            format!(
                "replacement attestation refused by policy gate: {}",
                json::encode(&gate)
            ),
        );
    }
    *claim = next;
    Ok(attestation_digest)
}

fn make_initial_attestation(
    claim: &mut ClaimState,
    policy: &Json,
    epoch: u64,
) -> Result<String, ContinuityError> {
    let (attestation, digest) = build_attestation(
        &claim.id,
        1,
        &claim.evidence,
        "genesis",
        "genesis",
        policy,
        epoch,
    )?;
    claim.generation = 1;
    claim.attestation = Some(attestation);
    claim.attestation_digest = Some(digest.clone());
    Ok(digest)
}

// ---------------------------------------------------------------------------
// Fixture policy and report
// ---------------------------------------------------------------------------

fn fixture_policy() -> Json {
    let key_bytes = [
        b"tekmerion-t11-128-7-fixture-seed".as_slice(),
        b"key".as_slice(),
    ]
    .concat();
    let seed = sha256::hex(&key_bytes);
    let key = Sha256::digest(seed.as_bytes());
    let mut key_arr = [0u8; 32];
    key_arr.copy_from_slice(&key);
    let key_hex = bytes_to_hex(&key_arr);
    let key_digest = sha256::hex(&key_arr);
    Json::object([
        ("schema", Json::Str(POLICY_SCHEMA.to_string())),
        (
            "policy_id",
            Json::Str("t11.128.7-declared-test-fixture-policy".to_string()),
        ),
        ("policy_version", Json::UInt(1)),
        ("status", Json::Str("active".to_string())),
        (
            "attestation_mode",
            Json::Str("declared_test_fixture".to_string()),
        ),
        (
            "attestation_fixture",
            Json::object([
                ("declared_test_only", Json::Bool(true)),
                ("not_external_pki", Json::Bool(true)),
                (
                    "keys",
                    Json::Arr(vec![Json::object([
                        ("key_id", Json::Str("continuity-test-signer-1".to_string())),
                        ("algorithm", Json::Str("hmac-sha256".to_string())),
                        ("key_hex", Json::Str(key_hex)),
                        ("key_digest", Json::Str(key_digest)),
                        ("authorised", Json::Bool(true)),
                        ("revoked", Json::Bool(false)),
                    ])]),
                ),
            ]),
        ),
        ("require_authentication", Json::Bool(true)),
        ("require_reverification", Json::Bool(true)),
        ("require_previous_chain", Json::Bool(true)),
        ("revoked_claim_ids", Json::Arr(Vec::new())),
        ("revoked_evidence_digests", Json::Arr(Vec::new())),
        ("revoked_signer_ids", Json::Arr(Vec::new())),
    ])
}

fn claim_state_snapshot_json(claim: &ClaimState) -> Json {
    Json::object([
        ("id", Json::Str(claim.id.clone())),
        ("theorem_id", Json::Str(claim.statement.theorem_id.clone())),
        ("statement_digest", Json::Str(claim.statement.digest())),
        ("evidence_digest", Json::Str(claim_digest(claim))),
        (
            "attestation_digest",
            match &claim.attestation_digest {
                Some(digest) => Json::Str(digest.clone()),
                None => Json::Null,
            },
        ),
        ("status", Json::Str(claim.status.clone())),
        ("generation", Json::UInt(claim.generation)),
        (
            "dependencies",
            Json::Arr(claim.dependencies.iter().cloned().map(Json::Str).collect()),
        ),
    ])
}

fn change_record_json(
    record: &Json,
    affected: &[String],
    unaffected: &[String],
    replacement_attestations: &[Json],
    unaffected_preserved: bool,
    closure_matches_expected: bool,
) -> Json {
    let mut obj = record.as_obj().cloned().unwrap_or_default();
    obj.insert(
        "affected_claims".to_string(),
        Json::Arr(affected.iter().cloned().map(Json::Str).collect()),
    );
    obj.insert(
        "unaffected_claims".to_string(),
        Json::Arr(unaffected.iter().cloned().map(Json::Str).collect()),
    );
    obj.insert(
        "replacement_attestations".to_string(),
        Json::Arr(replacement_attestations.to_vec()),
    );
    obj.insert(
        "unaffected_preserved".to_string(),
        Json::Bool(unaffected_preserved),
    );
    obj.insert(
        "closure_matches_expected".to_string(),
        Json::Bool(closure_matches_expected),
    );
    Json::Obj(obj)
}

pub fn build_report() -> Result<Json, ContinuityError> {
    let policy = fixture_policy();
    let old_a = sha256::hex(b"continuity:dep_a:v1");
    let new_a = sha256::hex(b"continuity:dep_a:v2");
    let old_e = sha256::hex(b"continuity:dep_e:v1");
    let new_e = sha256::hex(b"continuity:dep_e:v2");
    let genesis_digest = sha256::hex(b"continuity:genesis");
    let epoch = 100u64;
    let mut claims = initial_claims(&old_a, &old_e)?;
    // Initial attestations for every claim.
    let claim_ids: Vec<String> = claims.keys().cloned().collect();
    for id in &claim_ids {
        let claim = claims.get_mut(id).expect("claim");
        make_initial_attestation(claim, &policy, epoch)?;
    }
    let initial_digests: BTreeMap<String, (String, String)> = claims
        .iter()
        .map(|(id, claim)| {
            (
                id.clone(),
                (
                    claim_digest(claim),
                    claim.attestation_digest.clone().unwrap_or_default(),
                ),
            )
        })
        .collect();
    let initial_claim_snapshots: Vec<Json> = claim_ids
        .iter()
        .map(|id| claim_state_snapshot_json(claims.get(id).expect("claim")))
        .collect();
    let doc = build_graph(&claims)?;

    // --- First dependency change: dep_a old -> new ---
    let affected_a = dependent_claim_ids(&doc, "dep_a", &claims)?;
    let expected_affected_a = vec![
        "claim_b".to_string(),
        "claim_c".to_string(),
        "claim_f".to_string(),
    ];
    let closure_a_ok = affected_a == expected_affected_a;
    let changed_a = {
        let mut set = BTreeSet::new();
        set.insert("dep_a".to_string());
        set
    };
    let unaffected_a: Vec<String> = claims
        .keys()
        .filter(|id| !affected_a.contains(id) && !changed_a.contains(*id))
        .cloned()
        .collect();
    let record1 = build_invalidation_record(
        &policy,
        1,
        "change-1",
        "dep_a",
        "semantic",
        &old_a,
        &new_a,
        &affected_a,
        &unaffected_a,
        &genesis_digest,
        epoch,
    )?;
    let record1_digest = record1.get_str("record_digest").unwrap_or("").to_string();
    verify_invalidation_record(&record1, &policy, &genesis_digest)?;
    let mut replacements_a = Vec::new();
    let mut reverify_a = Vec::new();
    for id in &affected_a {
        let claim = claims.get_mut(id).expect("affected claim");
        match reverify_claim(
            claim,
            "dep_a",
            &old_a,
            &new_a,
            &record1_digest,
            &policy,
            epoch,
        ) {
            Ok(attestation_digest) => {
                reverify_a.push(Json::object([
                    ("claim_id", Json::Str(id.clone())),
                    ("attestation_digest", Json::Str(attestation_digest.clone())),
                    ("generation", Json::UInt(claim.generation)),
                    (
                        "gate",
                        verify_attestation_policy(
                            claim.attestation.as_ref().expect("attestation"),
                            &policy,
                            claim,
                        ),
                    ),
                ]));
                let mut item = claim.attestation.clone().unwrap_or(Json::Null);
                if let Some(obj) = item.as_obj_mut() {
                    obj.insert(
                        "policy_gate_verdict".to_string(),
                        Json::Str("accepted".to_string()),
                    );
                }
                replacements_a.push(item);
            }
            Err(error) => {
                reverify_a.push(Json::object([
                    ("claim_id", Json::Str(id.clone())),
                    ("error_code", Json::Str(error.code)),
                    ("message", Json::Str(error.message)),
                ]));
            }
        }
    }
    let unaffected_a_preserved = unaffected_a.iter().all(|id| {
        initial_digests
            .get(id)
            .map(|(evidence, attestation)| {
                let claim = claims.get(id).expect("unaffected");
                claim_digest(claim) == *evidence
                    && claim.attestation_digest.as_deref() == Some(attestation.as_str())
                    && claim.status == "valid"
            })
            .unwrap_or(false)
    });
    let change1_record_json = change_record_json(
        &record1,
        &affected_a,
        &unaffected_a,
        &replacements_a,
        unaffected_a_preserved,
        closure_a_ok,
    );

    // Snapshot of claims after change 1 so change 2 preservation can be checked.
    let after_change1: BTreeMap<String, (String, String)> = claims
        .iter()
        .map(|(id, claim)| {
            (
                id.clone(),
                (
                    claim_digest(claim),
                    claim.attestation_digest.clone().unwrap_or_default(),
                ),
            )
        })
        .collect();

    // --- Second dependency change: dep_e old -> new (chain continues) ---
    let affected_e = dependent_claim_ids(&doc, "dep_e", &claims)?;
    let expected_affected_e = vec!["claim_d".to_string(), "claim_e".to_string()];
    let closure_e_ok = affected_e == expected_affected_e;
    let changed_e = {
        let mut set = BTreeSet::new();
        set.insert("dep_e".to_string());
        set
    };
    let unaffected_e: Vec<String> = claims
        .keys()
        .filter(|id| !affected_e.contains(id) && !changed_e.contains(*id))
        .cloned()
        .collect();
    let record2 = build_invalidation_record(
        &policy,
        2,
        "change-2",
        "dep_e",
        "semantic",
        &old_e,
        &new_e,
        &affected_e,
        &unaffected_e,
        &record1_digest,
        epoch,
    )?;
    let record2_digest = record2.get_str("record_digest").unwrap_or("").to_string();
    verify_invalidation_record(&record2, &policy, &record1_digest)?;
    let mut replacements_e = Vec::new();
    let mut reverify_e = Vec::new();
    for id in &affected_e {
        let claim = claims.get_mut(id).expect("affected claim");
        match reverify_claim(
            claim,
            "dep_e",
            &old_e,
            &new_e,
            &record2_digest,
            &policy,
            epoch,
        ) {
            Ok(attestation_digest) => {
                reverify_e.push(Json::object([
                    ("claim_id", Json::Str(id.clone())),
                    ("attestation_digest", Json::Str(attestation_digest.clone())),
                    ("generation", Json::UInt(claim.generation)),
                    (
                        "gate",
                        verify_attestation_policy(
                            claim.attestation.as_ref().expect("attestation"),
                            &policy,
                            claim,
                        ),
                    ),
                ]));
                let mut item = claim.attestation.clone().unwrap_or(Json::Null);
                if let Some(obj) = item.as_obj_mut() {
                    obj.insert(
                        "policy_gate_verdict".to_string(),
                        Json::Str("accepted".to_string()),
                    );
                }
                replacements_e.push(item);
            }
            Err(error) => {
                reverify_e.push(Json::object([
                    ("claim_id", Json::Str(id.clone())),
                    ("error_code", Json::Str(error.code)),
                    ("message", Json::Str(error.message)),
                ]));
            }
        }
    }
    let unaffected_e_preserved = unaffected_e.iter().all(|id| {
        after_change1
            .get(id)
            .map(|(evidence, attestation)| {
                let claim = claims.get(id).expect("unaffected");
                claim_digest(claim) == *evidence
                    && claim.attestation_digest.as_deref() == Some(attestation.as_str())
            })
            .unwrap_or(false)
    });
    let change2_record_json = change_record_json(
        &record2,
        &affected_e,
        &unaffected_e,
        &replacements_e,
        unaffected_e_preserved,
        closure_e_ok,
    );

    // --- Tamper and gate refusal cases ---
    let mut tamper_cases = Vec::new();
    let mut tamper_refused = 0usize;
    let mut push_tamper = |name: &str,
                           expected: &str,
                           result: Result<(), ContinuityError>,
                           tamper_cases: &mut Vec<Json>,
                           tamper_refused: &mut usize| {
        let (code, refused) = match result {
            Ok(()) => ("accepted".to_string(), false),
            Err(error) => (error.code.clone(), error.code == expected),
        };
        if refused {
            *tamper_refused += 1;
        }
        tamper_cases.push(Json::object([
            ("name", Json::Str(name.to_string())),
            ("expected_code", Json::Str(expected.to_string())),
            ("actual_code", Json::Str(code)),
            ("refused_as_expected", Json::Bool(refused)),
        ]));
    };

    // 1. record digest tamper
    let mut tampered_record1 = record1.clone();
    if let Some(obj) = tampered_record1.as_obj_mut() {
        obj.insert(
            "new_digest".to_string(),
            Json::Str(sha256::hex(b"tampered")),
        );
    }
    push_tamper(
        "invalidation-record-digest-tamper",
        "RecordDigestMismatch",
        verify_invalidation_record(&tampered_record1, &policy, &genesis_digest),
        &mut tamper_cases,
        &mut tamper_refused,
    );
    // 2. record signature tamper
    let mut bad_sig_record = record1.clone();
    if let Some(signature) = bad_sig_record
        .as_obj_mut()
        .and_then(|obj| obj.get_mut("signature"))
    {
        if let Some(obj) = signature.as_obj_mut() {
            obj.insert(
                "mac_hex".to_string(),
                Json::Str(sha256::hex(b"tampered-mac")),
            );
        }
    }
    push_tamper(
        "invalidation-record-signature-tamper",
        "InvalidSignature",
        verify_invalidation_record(&bad_sig_record, &policy, &genesis_digest),
        &mut tamper_cases,
        &mut tamper_refused,
    );
    // 3. chain tamper
    push_tamper(
        "invalidation-chain-tamper",
        "ChainMismatch",
        verify_invalidation_record(&record2, &policy, &genesis_digest),
        &mut tamper_cases,
        &mut tamper_refused,
    );

    // 4. attestation digest tamper
    let claim_b = claims.get("claim_b").expect("claim_b");
    let replacement_b = claim_b
        .attestation
        .clone()
        .expect("replacement attestation");
    let mut tampered_attestation = replacement_b.clone();
    if let Some(obj) = tampered_attestation.as_obj_mut() {
        obj.insert(
            "evidence_digest".to_string(),
            Json::Str(sha256::hex(b"tampered-evidence")),
        );
    }
    let gate_tampered = verify_attestation_policy(&tampered_attestation, &policy, claim_b);
    let gate_tampered_ok = gate_tampered
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Json::as_str)
                .any(|code| code == "AttestationDigestMismatch")
        })
        .unwrap_or(false);
    if gate_tampered_ok {
        tamper_refused += 1;
    }
    tamper_cases.push(Json::object([
        ("name", Json::Str("attestation-digest-tamper".to_string())),
        (
            "expected_code",
            Json::Str("AttestationDigestMismatch".to_string()),
        ),
        (
            "actual_code",
            Json::Str(
                if gate_tampered_ok {
                    "AttestationDigestMismatch"
                } else {
                    "other"
                }
                .to_string(),
            ),
        ),
        ("refused_as_expected", Json::Bool(gate_tampered_ok)),
    ]));

    // 5. attestation signature tamper
    let mut bad_sig_attestation = replacement_b.clone();
    if let Some(signature) = bad_sig_attestation
        .as_obj_mut()
        .and_then(|obj| obj.get_mut("signature"))
    {
        if let Some(obj) = signature.as_obj_mut() {
            obj.insert(
                "mac_hex".to_string(),
                Json::Str(sha256::hex(b"bad-attestation-mac")),
            );
        }
    }
    let gate_bad_sig = verify_attestation_policy(&bad_sig_attestation, &policy, claim_b);
    let gate_bad_sig_ok = gate_bad_sig
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Json::as_str)
                .any(|code| code == "InvalidSignature")
        })
        .unwrap_or(false);
    if gate_bad_sig_ok {
        tamper_refused += 1;
    }
    tamper_cases.push(Json::object([
        (
            "name",
            Json::Str("attestation-signature-tamper".to_string()),
        ),
        ("expected_code", Json::Str("InvalidSignature".to_string())),
        (
            "actual_code",
            Json::Str(
                if gate_bad_sig_ok {
                    "InvalidSignature"
                } else {
                    "other"
                }
                .to_string(),
            ),
        ),
        ("refused_as_expected", Json::Bool(gate_bad_sig_ok)),
    ]));

    // 6. stale/initial attestation against current claim generation
    let initial_b_attestation = initial_digests
        .get("claim_b")
        .map(|(_, _)| ())
        .and_then(|_| {
            // Build a fresh initial-style attestation for claim_b's current
            // claim? Instead use the first replacement and present it for a
            // claim whose current attestation digest differs.
            None::<Json>
        });
    let _ = initial_b_attestation;
    let mut stale_claim = claim_b.clone();
    stale_claim.attestation_digest = Some(sha256::hex(b"different-current-attestation"));
    let gate_stale = verify_attestation_policy(&replacement_b, &policy, &stale_claim);
    let gate_stale_ok = gate_stale
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Json::as_str)
                .any(|code| code == "StaleAttestation")
        })
        .unwrap_or(false);
    if gate_stale_ok {
        tamper_refused += 1;
    }
    tamper_cases.push(Json::object([
        ("name", Json::Str("stale-attestation".to_string())),
        ("expected_code", Json::Str("StaleAttestation".to_string())),
        (
            "actual_code",
            Json::Str(
                if gate_stale_ok {
                    "StaleAttestation"
                } else {
                    "other"
                }
                .to_string(),
            ),
        ),
        ("refused_as_expected", Json::Bool(gate_stale_ok)),
    ]));

    // 7. unreverified claim replacement attempt
    let mut invalidated_claim = claim_b.clone();
    invalidated_claim.status = "invalidated".to_string();
    let (forged_attestation, forged_digest) = build_attestation(
        &invalidated_claim.id,
        invalidated_claim.generation,
        &invalidated_claim.evidence,
        "genesis",
        &record1_digest,
        &policy,
        epoch,
    )?;
    invalidated_claim.attestation_digest = Some(forged_digest);
    let gate_unreverified =
        verify_attestation_policy(&forged_attestation, &policy, &invalidated_claim);
    let gate_unreverified_ok = gate_unreverified
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Json::as_str)
                .any(|code| code == "NotReverified")
        })
        .unwrap_or(false);
    if gate_unreverified_ok {
        tamper_refused += 1;
    }
    tamper_cases.push(Json::object([
        ("name", Json::Str("unreverified-replacement".to_string())),
        ("expected_code", Json::Str("NotReverified".to_string())),
        (
            "actual_code",
            Json::Str(
                if gate_unreverified_ok {
                    "NotReverified"
                } else {
                    "other"
                }
                .to_string(),
            ),
        ),
        ("refused_as_expected", Json::Bool(gate_unreverified_ok)),
    ]));

    // 8. revoked signer policy
    let mut revoked_policy = policy.clone();
    if let Some(obj) = revoked_policy.as_obj_mut() {
        obj.insert(
            "revoked_signer_ids".to_string(),
            Json::Arr(vec![Json::Str("continuity-test-signer-1".to_string())]),
        );
    }
    let (revoked_attestation, revoked_attestation_digest) = build_attestation(
        &claim_b.id,
        claim_b.generation,
        &claim_b.evidence,
        "genesis",
        &record1_digest,
        &revoked_policy,
        epoch,
    )?;
    let mut revoked_state = claim_b.clone();
    revoked_state.attestation_digest = Some(revoked_attestation_digest);
    let gate_revoked =
        verify_attestation_policy(&revoked_attestation, &revoked_policy, &revoked_state);
    let gate_revoked_ok = gate_revoked
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Json::as_str)
                .any(|code| code == "RevokedSigner")
        })
        .unwrap_or(false);
    if gate_revoked_ok {
        tamper_refused += 1;
    }
    tamper_cases.push(Json::object([
        ("name", Json::Str("revoked-signer".to_string())),
        ("expected_code", Json::Str("RevokedSigner".to_string())),
        (
            "actual_code",
            Json::Str(
                if gate_revoked_ok {
                    "RevokedSigner"
                } else {
                    "other"
                }
                .to_string(),
            ),
        ),
        ("refused_as_expected", Json::Bool(gate_revoked_ok)),
    ]));

    // 9. unauthorised signer policy
    let mut unauth_policy = policy.clone();
    if let Some(keys) = unauth_policy
        .get_mut("attestation_fixture")
        .and_then(|fixture| fixture.get_mut("keys"))
        .and_then(Json::as_array_mut)
    {
        if let Some(key) = keys.first_mut() {
            if let Some(obj) = key.as_obj_mut() {
                obj.insert("authorised".to_string(), Json::Bool(false));
            }
        }
    }
    let (unauth_attestation, unauth_digest) = build_attestation(
        &claim_b.id,
        claim_b.generation,
        &claim_b.evidence,
        "genesis",
        &record1_digest,
        &unauth_policy,
        epoch,
    )?;
    let mut unauth_state = claim_b.clone();
    unauth_state.attestation_digest = Some(unauth_digest);
    let gate_unauth = verify_attestation_policy(&unauth_attestation, &unauth_policy, &unauth_state);
    let gate_unauth_ok = gate_unauth
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(Json::as_str)
                .any(|code| code == "UnauthorizedSigner")
        })
        .unwrap_or(false);
    if gate_unauth_ok {
        tamper_refused += 1;
    }
    tamper_cases.push(Json::object([
        ("name", Json::Str("unauthorised-signer".to_string())),
        ("expected_code", Json::Str("UnauthorizedSigner".to_string())),
        (
            "actual_code",
            Json::Str(
                if gate_unauth_ok {
                    "UnauthorizedSigner"
                } else {
                    "other"
                }
                .to_string(),
            ),
        ),
        ("refused_as_expected", Json::Bool(gate_unauth_ok)),
    ]));

    // 10. failed reverification on an invalid proof (no replacement issued)
    let mut broken_claim = make_evidence(
        "continuity.claim.broken",
        "p",
        BTreeMap::from([("dep_a".to_string(), old_a.clone())]),
    )?;
    broken_claim.proof = ProofPayload::NaturalDeduction(Vec::new());
    let mut broken_state = ClaimState {
        id: "claim_broken".to_string(),
        statement: broken_claim.statement.clone(),
        dependencies: vec!["dep_a".to_string()],
        evidence: broken_claim,
        status: "invalidated".to_string(),
        generation: 1,
        attestation: None,
        attestation_digest: None,
        invalidation_history: Vec::new(),
    };
    let failed_reverify = reverify_claim(
        &mut broken_state,
        "dep_a",
        &old_a,
        &new_a,
        &record1_digest,
        &policy,
        epoch,
    );
    let failed_reverify_json = match failed_reverify {
        Ok(attestation_digest) => Json::object([
            ("replacement_issued", Json::Bool(true)),
            ("attestation_digest", Json::Str(attestation_digest)),
        ]),
        Err(error) => Json::object([
            ("replacement_issued", Json::Bool(false)),
            ("error_code", Json::Str(error.code)),
            ("message", Json::Str(error.message)),
        ]),
    };

    // Counts derived from actual execution.
    let total_claims = claims.len();
    let replacements_count = replacements_a.len() + replacements_e.len();
    let accepted_gate = reverify_a
        .iter()
        .chain(reverify_e.iter())
        .filter(|item| item.get("gate").and_then(|gate| gate.get_bool("accepted")) == Some(true))
        .count();
    let unaffected_checks: usize = unaffected_a.len() + unaffected_e.len();
    let chain_links_verified =
        verify_invalidation_record(&record2, &policy, &record1_digest).is_ok();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native continuous-assurance prototype simulation: existing certificate_ir dependency closure, real HMAC-SHA-256 over declared test-fixture keys, independent algebra replay and fail-closed policy gate; not on the verdict path"
                    .to_string(),
            ),
        ),
        (
            "policy",
            Json::object([
                ("policy_id", Json::Str("t11.128.7-declared-test-fixture-policy".to_string())),
                ("policy_version", Json::UInt(1)),
                ("policy_digest", Json::Str(parse_policy(&policy)?.digest)),
                ("attestation_mode", Json::Str("declared_test_fixture".to_string())),
                ("declared_test_only", Json::Bool(true)),
                ("not_external_pki", Json::Bool(true)),
            ]),
        ),
        (
            "initial_claims",
            Json::Arr(initial_claim_snapshots),
        ),
        (
            "dependency_changes",
            Json::Arr(vec![
                Json::object([
                    ("sequence", Json::UInt(1)),
                    ("change_id", Json::Str("change-1".to_string())),
                    ("changed_dependency", Json::Str("dep_a".to_string())),
                    ("old_digest", Json::Str(old_a.clone())),
                    ("new_digest", Json::Str(new_a.clone())),
                    ("record", change1_record_json),
                    ("reverify_outcomes", Json::Arr(reverify_a)),
                ]),
                Json::object([
                    ("sequence", Json::UInt(2)),
                    ("change_id", Json::Str("change-2".to_string())),
                    ("changed_dependency", Json::Str("dep_e".to_string())),
                    ("old_digest", Json::Str(old_e.clone())),
                    ("new_digest", Json::Str(new_e.clone())),
                    ("record", change2_record_json),
                    ("reverify_outcomes", Json::Arr(reverify_e)),
                ]),
            ]),
        ),
        (
            "chain",
            Json::object([
                ("genesis_digest", Json::Str(genesis_digest)),
                ("record1_digest", Json::Str(record1_digest.clone())),
                ("record2_digest", Json::Str(record2_digest.clone())),
                ("record_count", Json::UInt(2)),
                ("record2_previous_matches_record1", Json::Bool(
                    record2.get_str("previous_record_digest") == Some(record1_digest.as_str())
                )),
                ("both_records_verified", Json::Bool(chain_links_verified)),
            ]),
        ),
        (
            "final_claims",
            Json::Arr(
                claim_ids
                    .iter()
                    .map(|id| claim_state_snapshot_json(claims.get(id).expect("claim")))
                    .collect(),
            ),
        ),
        (
            "tamper_refusals",
            Json::Arr(tamper_cases.clone()),
        ),
        ("tamper_case_count", Json::UInt(tamper_refused as u64)),
        (
            "failed_reverification",
            failed_reverify_json.clone(),
        ),
        (
            "counts",
            Json::object([
                ("claims", Json::UInt(total_claims as u64)),
                ("first_change_affected", Json::UInt(affected_a.len() as u64)),
                ("first_change_unaffected", Json::UInt(unaffected_a.len() as u64)),
                ("second_change_affected", Json::UInt(affected_e.len() as u64)),
                ("second_change_unaffected", Json::UInt(unaffected_e.len() as u64)),
                ("invalidation_records", Json::UInt(2)),
                (
                    "replacement_attestations",
                    Json::UInt(replacements_count as u64),
                ),
                ("policy_gate_accepted", Json::UInt(accepted_gate as u64)),
                (
                    "unaffected_preserved_checks",
                    Json::UInt(unaffected_checks as u64),
                ),
                (
                    "tamper_cases_refused",
                    Json::UInt(tamper_refused as u64),
                ),
            ]),
        ),
        (
            "invariants",
            Json::object([
                (
                    "dependency_closure_matches_expected_first",
                    Json::Bool(closure_a_ok),
                ),
                (
                    "dependency_closure_matches_expected_second",
                    Json::Bool(closure_e_ok),
                ),
                (
                    "unaffected_proofs_preserved_first",
                    Json::Bool(unaffected_a_preserved),
                ),
                (
                    "unaffected_proofs_preserved_second",
                    Json::Bool(unaffected_e_preserved),
                ),
                (
                    "all_replacements_gated",
                    Json::Bool(accepted_gate == replacements_count && replacements_count > 0),
                ),
                (
                    "failed_reverification_issued_no_attestation",
                    Json::Bool(
                        failed_reverify_json.get_bool("replacement_issued") == Some(false)
                    ),
                ),
                (
                    "all_tamper_cases_refused",
                    Json::Bool(tamper_refused == tamper_cases.len()),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Prototype simulation on a declared small claim graph; dependency closure reuses certificate_ir::dependent_closure but the policy gate and HMAC fixtures are not an external PKI or production service."
                        .to_string(),
                ),
                Json::Str(
                    "Signatures are real HMAC-SHA-256 over declared test-fixture keys, not public-key signatures; external PKI is absent."
                        .to_string(),
                ),
                Json::Str(
                    "Reverification independently replays the small propositional evidence model; no HOL Light/OCaml kernel proof or production emitter integration is claimed."
                        .to_string(),
                ),
                Json::Str(
                    "No network, no protected target access, no new dependency and no verdict-path change."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
