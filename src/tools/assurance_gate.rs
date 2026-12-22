//! Formalised assurance acceptance gate (T11.128.5).
//!
//! **Not on the verdict path.** The gate accepts a claim only when all nine
//! applicable conditions hold simultaneously:
//!
//! 1. cryptographic authenticity / authorised signer;
//! 2. exact artifact digest integrity;
//! 3. independent proof replay;
//! 4. semantic correspondence to the actual artifact;
//! 5. assumption closure;
//! 6. defeater closure;
//! 7. dependency applicability;
//! 8. policy compliance;
//! 9. freshness / non-revocation.
//!
//! A failure in any condition produces a refused verdict with stable failure
//! codes. The acceptance predicate over the nine condition booleans is
//! exhaustively enumerated over all 2^9 states and all single-condition
//! transitions in [`exhaustive_condition_model`]; that is an executable
//! finite-state check of the gate predicate, not a mechanised proof of the
//! Rust parser or HMAC implementation.
//!
//! # Cryptography and the declared fixture boundary
//!
//! External PKI is not configured in this repository. Signature verification is
//! real HMAC-SHA-256 (RFC 2104 construction over the existing `sha2` crate),
//! verified against published RFC 4231 test vectors in the tests. Accepting
//! signatures requires a policy explicitly marked `attestation_mode:
//! "declared_test_fixture"` with `declared_test_only: true`,
//! `not_external_pki: true`, and each fixture key's digest recomputed from its
//! key bytes. An unsigned claim is always refused, and a policy in
//! `external_pki_required` mode refuses even a valid test-fixture MAC with
//! `ExternalPkiUnavailable`. Test-fixture HMAC authenticity is not a claim of
//! public-key identity or external PKI security.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use sha2::{Digest as _, Sha256};

use crate::tools::assurance_algebra::{check_evidence, Evidence, Formula, Statement};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.assurance-gate/1";
pub const CLAIM_SCHEMA: &str = "tekmerion.assurance-gate-claim/1";
pub const POLICY_SCHEMA: &str = "tekmerion.assurance-gate-policy/1";
pub const VERDICT_SCHEMA: &str = "tekmerion.assurance-gate-verdict/1";
pub const TASK: &str = "T11.128.5";
pub const CHECKER_ID: &str = "tekmerion.assurance_algebra.replay";
pub const CHECKER_DIGEST_INPUT: &str = "tekmerion.assurance_algebra.replay/v1";
pub const CONDITION_COUNT: usize = 9;

pub const CONDITIONS: &[(&str, &str)] = &[
    (
        "cryptographic_authenticity",
        "cryptographic authenticity / authorised signer",
    ),
    (
        "artifact_digest_integrity",
        "exact artifact digest integrity",
    ),
    ("independent_proof_replay", "independent proof replay"),
    (
        "semantic_correspondence",
        "semantic correspondence to the actual artifact",
    ),
    ("assumption_closure", "assumption closure"),
    ("defeater_closure", "defeater closure"),
    ("dependency_applicability", "dependency applicability"),
    ("policy_compliance", "policy compliance"),
    ("freshness_non_revocation", "freshness / non-revocation"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateError {
    pub code: String,
    pub message: String,
}

impl GateError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> GateError {
        GateError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for GateError {}

fn error<T>(code: &str, message: impl Into<String>) -> Result<T, GateError> {
    Err(GateError::new(code, message))
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    out
}

fn hex_decode(text: &str) -> Result<Vec<u8>, GateError> {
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
        let hi = digit(bytes[index]).ok_or_else(|| GateError::new("Malformed", "bad hex digit"))?;
        let lo =
            digit(bytes[index + 1]).ok_or_else(|| GateError::new("Malformed", "bad hex digit"))?;
        out.push((hi << 4) | lo);
        index += 2;
    }
    Ok(out)
}

/// Real HMAC-SHA-256 (RFC 2104) using the existing `sha2` crate.
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha256::digest(key);
        key_block[..32].copy_from_slice(&digest);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0x36u8; BLOCK];
    let mut outer_pad = [0x5cu8; BLOCK];
    for index in 0..BLOCK {
        inner_pad[index] ^= key_block[index];
        outer_pad[index] ^= key_block[index];
    }
    let mut inner = Sha256::new();
    inner.update(inner_pad);
    inner.update(data);
    let inner_digest = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(outer_pad);
    outer.update(inner_digest);
    let digest = outer.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

pub fn hmac_sha256_hex(key: &[u8], data: &[u8]) -> String {
    bytes_to_hex(&hmac_sha256(key, data))
}

fn constant_time_hex_eq(left: &str, right: &str) -> bool {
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
struct GatePolicy {
    policy_id: String,
    policy_version: u64,
    status: String,
    attestation_mode: String,
    declared_test_only: bool,
    not_external_pki: bool,
    keys: Vec<KeyFixture>,
    authorised_checkers: Vec<(String, String)>,
    now: u64,
    max_evidence_age: u64,
    revoked_evidence_digests: BTreeSet<String>,
    revoked_artifact_ids: BTreeSet<String>,
    revoked_signer_ids: BTreeSet<String>,
    revoked_checker_digests: BTreeSet<String>,
    revoked_policy_ids: BTreeSet<String>,
    digest: String,
}

fn string_set(value: Option<&Json>, field: &str) -> Result<BTreeSet<String>, GateError> {
    let Some(value) = value else {
        return Ok(BTreeSet::new());
    };
    if value.is_null() {
        return Ok(BTreeSet::new());
    }
    let items = value
        .as_array()
        .ok_or_else(|| GateError::new("InvalidPolicy", format!("{field} must be an array")))?;
    let mut out = BTreeSet::new();
    for item in items {
        let text = item.as_str().ok_or_else(|| {
            GateError::new("InvalidPolicy", format!("{field} entry is not a string"))
        })?;
        out.insert(text.to_string());
    }
    Ok(out)
}

fn parse_policy(value: &Json) -> Result<GatePolicy, GateError> {
    if value.get("schema").and_then(Json::as_str) != Some(POLICY_SCHEMA) {
        return error("InvalidPolicy", "policy schema mismatch");
    }
    let policy_id = value
        .get_str("policy_id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| GateError::new("InvalidPolicy", "policy_id must be non-empty"))?
        .to_string();
    let policy_version = value
        .get_u64("policy_version")
        .ok_or_else(|| GateError::new("InvalidPolicy", "policy_version must be an integer"))?;
    let status = value.get_str("status").unwrap_or("").to_string();
    let attestation_mode = value
        .get_str("attestation_mode")
        .ok_or_else(|| GateError::new("InvalidPolicy", "attestation_mode is required"))?
        .to_string();
    if attestation_mode != "declared_test_fixture" && attestation_mode != "external_pki_required" {
        return error(
            "InvalidPolicy",
            format!("unknown attestation_mode {attestation_mode:?}"),
        );
    }
    let mut declared_test_only = false;
    let mut not_external_pki = false;
    let mut keys = Vec::new();
    if attestation_mode == "declared_test_fixture" {
        let fixture = value
            .get("attestation_fixture")
            .ok_or_else(|| GateError::new("InvalidPolicy", "attestation_fixture is required"))?;
        declared_test_only = fixture.get_bool("declared_test_only").unwrap_or(false);
        not_external_pki = fixture.get_bool("not_external_pki").unwrap_or(false);
        if !declared_test_only || !not_external_pki {
            return error(
                "InvalidPolicy",
                "declared test fixture must assert declared_test_only=true and not_external_pki=true",
            );
        }
        let key_items = fixture
            .get("keys")
            .and_then(Json::as_array)
            .ok_or_else(|| GateError::new("InvalidPolicy", "fixture keys must be an array"))?;
        if key_items.is_empty() {
            return error("InvalidPolicy", "fixture keys must not be empty");
        }
        let mut seen = BTreeSet::new();
        for item in key_items {
            let key_id = item
                .get_str("key_id")
                .filter(|id| !id.trim().is_empty())
                .ok_or_else(|| GateError::new("InvalidPolicy", "fixture key_id is required"))?
                .to_string();
            if !seen.insert(key_id.clone()) {
                return error(
                    "InvalidPolicy",
                    format!("duplicate fixture key_id {key_id:?}"),
                );
            }
            if item.get_str("algorithm") != Some("hmac-sha256") {
                return error(
                    "InvalidPolicy",
                    format!("fixture key {key_id:?} algorithm must be hmac-sha256"),
                );
            }
            let key_hex = item
                .get_str("key_hex")
                .ok_or_else(|| GateError::new("InvalidPolicy", "fixture key_hex is required"))?;
            let key_bytes = hex_decode(key_hex)
                .map_err(|error| GateError::new("InvalidPolicy", error.message))?;
            if key_bytes.is_empty() {
                return error("InvalidPolicy", "fixture key must not be empty");
            }
            let declared_digest = item
                .get_str("key_digest")
                .ok_or_else(|| GateError::new("InvalidPolicy", "fixture key_digest is required"))?;
            let computed_digest = sha256::hex(&key_bytes);
            if !sha256::is_hex_digest(declared_digest)
                || declared_digest.to_ascii_lowercase() != computed_digest
            {
                return error(
                    "InvalidPolicy",
                    format!("fixture key {key_id:?} digest does not match its key bytes"),
                );
            }
            let authorised = item.get_bool("authorised").unwrap_or(false);
            let revoked = item.get_bool("revoked").unwrap_or(false);
            keys.push(KeyFixture {
                key_id,
                key_bytes,
                key_digest: computed_digest,
                authorised,
                revoked,
            });
        }
    } else if let Some(fixture) = value.get("attestation_fixture") {
        if !fixture.is_null() {
            return error(
                "InvalidPolicy",
                "external_pki_required policy must not configure a test fixture",
            );
        }
    }
    let checker_items = value
        .get("authorised_checkers")
        .and_then(Json::as_array)
        .ok_or_else(|| GateError::new("InvalidPolicy", "authorised_checkers must be an array"))?;
    let mut authorised_checkers = Vec::new();
    for item in checker_items {
        let checker_id = item
            .get_str("checker_id")
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| GateError::new("InvalidPolicy", "checker_id is required"))?;
        let checker_digest = item
            .get_str("checker_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| GateError::new("InvalidPolicy", "checker_digest must be 64 hex"))?;
        authorised_checkers.push((checker_id.to_string(), checker_digest.to_ascii_lowercase()));
    }
    let now = value
        .get_u64("now")
        .ok_or_else(|| GateError::new("InvalidPolicy", "now must be an integer"))?;
    let max_evidence_age = value
        .get_u64("max_evidence_age")
        .ok_or_else(|| GateError::new("InvalidPolicy", "max_evidence_age must be an integer"))?;
    if max_evidence_age == 0 {
        return error("InvalidPolicy", "max_evidence_age must be positive");
    }
    let digest = sha256::hex(json::encode(value).as_bytes());
    Ok(GatePolicy {
        policy_id,
        policy_version,
        status,
        attestation_mode,
        declared_test_only,
        not_external_pki,
        keys,
        authorised_checkers,
        now,
        max_evidence_age,
        revoked_evidence_digests: string_set(
            value.get("revoked_evidence_digests"),
            "revoked_evidence_digests",
        )?,
        revoked_artifact_ids: string_set(
            value.get("revoked_artifact_ids"),
            "revoked_artifact_ids",
        )?,
        revoked_signer_ids: string_set(value.get("revoked_signer_ids"), "revoked_signer_ids")?,
        revoked_checker_digests: string_set(
            value.get("revoked_checker_digests"),
            "revoked_checker_digests",
        )?,
        revoked_policy_ids: string_set(value.get("revoked_policy_ids"), "revoked_policy_ids")?,
        digest,
    })
}

pub fn policy_digest(policy: &Json) -> String {
    sha256::hex(json::encode(policy).as_bytes())
}

pub fn checker_digest() -> String {
    sha256::hex(CHECKER_DIGEST_INPUT.as_bytes())
}

// ---------------------------------------------------------------------------
// Signing helper (declared test fixtures only)
// ---------------------------------------------------------------------------

fn authenticated_payload(claim: &Json) -> Result<Vec<u8>, GateError> {
    let Some(obj) = claim.as_obj() else {
        return error("MalformedClaim", "claim must be a JSON object");
    };
    let mut body = BTreeMap::new();
    for (key, value) in obj {
        if key == "signature" {
            continue;
        }
        body.insert(key.clone(), value.clone());
    }
    Ok(json::encode(&Json::Obj(body)).into_bytes())
}

fn first_fixture_key(policy: &Json) -> Result<(String, Vec<u8>), GateError> {
    let fixture = policy
        .get("attestation_fixture")
        .ok_or_else(|| GateError::new("InvalidPolicy", "missing test fixture"))?;
    let key = fixture
        .get("keys")
        .and_then(Json::as_array)
        .and_then(|keys| keys.first())
        .ok_or_else(|| GateError::new("InvalidPolicy", "fixture has no keys"))?;
    let key_id = key
        .get_str("key_id")
        .ok_or_else(|| GateError::new("InvalidPolicy", "fixture key missing key_id"))?
        .to_string();
    let key_hex = key
        .get_str("key_hex")
        .ok_or_else(|| GateError::new("InvalidPolicy", "fixture key missing key_hex"))?;
    let key_bytes = hex_decode(key_hex)?;
    Ok((key_id, key_bytes))
}

/// Sign a claim with the declared test-fixture key. This helper exists only
/// for declared fixtures/tests; the gate still verifies policy configuration,
/// key authorisation, key digest, revocation and HMAC independently.
pub fn sign_claim(claim: &mut Json, policy: &Json) -> Result<(), GateError> {
    let (key_id, key_bytes) = first_fixture_key(policy)?;
    let payload = authenticated_payload(claim)?;
    let mac = hmac_sha256_hex(&key_bytes, &payload);
    let signature = Json::object([
        ("key_id", Json::Str(key_id)),
        ("algorithm", Json::Str("hmac-sha256".to_string())),
        ("mac_hex", Json::Str(mac)),
    ]);
    let obj = claim
        .as_obj_mut()
        .ok_or_else(|| GateError::new("MalformedClaim", "claim must be a JSON object"))?;
    obj.insert("signature".to_string(), signature);
    Ok(())
}

// ---------------------------------------------------------------------------
// Closure digests
// ---------------------------------------------------------------------------

pub fn assumption_closure_digest(entries: &[Json]) -> Result<String, GateError> {
    let mut items = Vec::with_capacity(entries.len());
    for entry in entries {
        let formula =
            Formula::from_json(entry.get("formula").ok_or_else(|| {
                GateError::new("AssumptionClosure", "closure entry missing formula")
            })?)
            .map_err(|error| GateError::new("AssumptionClosure", error.message))?;
        let witness_digest = entry
            .get_str("witness_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| {
                GateError::new(
                    "AssumptionClosure",
                    "closure entry witness_digest must be 64 hex",
                )
            })?;
        items.push((
            json::encode(&formula.to_json()),
            Json::object([
                ("formula", formula.to_json()),
                (
                    "witness_digest",
                    Json::Str(witness_digest.to_ascii_lowercase()),
                ),
            ]),
        ));
    }
    items.sort_by(|left, right| left.0.cmp(&right.0));
    let array = Json::Arr(items.into_iter().map(|(_, item)| item).collect());
    Ok(sha256::hex(json::encode(&array).as_bytes()))
}

pub fn defeater_closure_digest(entries: &[Json]) -> Result<String, GateError> {
    let mut items = Vec::with_capacity(entries.len());
    for entry in entries {
        let id = entry
            .get_str("id")
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| GateError::new("DefeaterClosure", "defeater id is required"))?
            .to_string();
        let resolution_digest = entry
            .get_str("resolution_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| {
                GateError::new(
                    "DefeaterClosure",
                    "defeater resolution_digest must be 64 hex",
                )
            })?
            .to_ascii_lowercase();
        items.push((
            id.clone(),
            Json::object([
                ("id", Json::Str(id)),
                ("resolution_digest", Json::Str(resolution_digest)),
            ]),
        ));
    }
    items.sort_by(|left, right| left.0.cmp(&right.0));
    let array = Json::Arr(items.into_iter().map(|(_, item)| item).collect());
    Ok(sha256::hex(json::encode(&array).as_bytes()))
}

pub fn dependency_closure_digest(entries: &[Json]) -> Result<String, GateError> {
    let mut items = Vec::with_capacity(entries.len());
    for entry in entries {
        let id = entry
            .get_str("id")
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| GateError::new("DependencyApplicability", "dependency id is required"))?
            .to_string();
        let kind = entry
            .get_str("kind")
            .filter(|kind| matches!(*kind, "semantic" | "subject" | "attestation"))
            .ok_or_else(|| {
                GateError::new(
                    "DependencyApplicability",
                    "dependency kind must be semantic, subject or attestation",
                )
            })?
            .to_string();
        let current_digest = entry
            .get_str("current_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| {
                GateError::new(
                    "DependencyApplicability",
                    "dependency current_digest must be 64 hex",
                )
            })?
            .to_ascii_lowercase();
        items.push((
            format!("{kind}:{id}"),
            Json::object([
                ("id", Json::Str(id)),
                ("kind", Json::Str(kind)),
                ("current_digest", Json::Str(current_digest)),
            ]),
        ));
    }
    items.sort_by(|left, right| left.0.cmp(&right.0));
    let array = Json::Arr(items.into_iter().map(|(_, item)| item).collect());
    Ok(sha256::hex(json::encode(&array).as_bytes()))
}

// ---------------------------------------------------------------------------
// Condition evaluation
// ---------------------------------------------------------------------------

fn failure(condition: &'static str, code: &str, message: impl Into<String>) -> GateError {
    GateError::new(format!("{condition}:{code}"), message)
}

fn failure_code(error: &GateError) -> String {
    error
        .code
        .split_once(':')
        .map(|(_, code)| code.to_string())
        .unwrap_or_else(|| error.code.clone())
}

fn evaluate_authenticity(claim: &Json, policy: &GatePolicy) -> Result<(), GateError> {
    let condition = "cryptographic_authenticity";
    if policy.attestation_mode != "declared_test_fixture" {
        return Err(failure(
            condition,
            "ExternalPkiUnavailable",
            "external PKI is not configured; test-fixture MAC is not accepted in this policy mode",
        ));
    }
    if !policy.declared_test_only || !policy.not_external_pki {
        return Err(failure(
            condition,
            "InvalidPolicy",
            "declared fixture policy flags are not set",
        ));
    }
    let signature = match claim.get("signature") {
        Some(value) if !value.is_null() => value,
        _ => {
            return Err(failure(
                condition,
                "Unsigned",
                "claim has no signature; unsigned evidence is always refused",
            ))
        }
    };
    if signature.get_str("algorithm") != Some("hmac-sha256") {
        return Err(failure(
            condition,
            "InvalidSignature",
            "unsupported signature algorithm",
        ));
    }
    let key_id = signature
        .get_str("key_id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| failure(condition, "UnknownSigner", "signature has no key_id"))?;
    let mac_hex = signature
        .get_str("mac_hex")
        .filter(|mac| sha256::is_hex_digest(mac))
        .ok_or_else(|| failure(condition, "InvalidSignature", "mac_hex must be 64 hex"))?
        .to_ascii_lowercase();
    let key = policy
        .keys
        .iter()
        .find(|key| key.key_id == key_id)
        .ok_or_else(|| failure(condition, "UnknownSigner", "signer key is not declared"))?;
    if key.revoked || policy.revoked_signer_ids.contains(&key.key_id) {
        return Err(failure(condition, "RevokedSigner", "signer key is revoked"));
    }
    if !key.authorised {
        return Err(failure(
            condition,
            "UnauthorizedSigner",
            "signer key is not authorised",
        ));
    }
    let payload = authenticated_payload(claim)
        .map_err(|error| failure(condition, &error.code, error.message))?;
    let expected = hmac_sha256_hex(&key.key_bytes, &payload);
    if !constant_time_hex_eq(&mac_hex, &expected) {
        return Err(failure(
            condition,
            "InvalidSignature",
            "HMAC-SHA-256 verification failed",
        ));
    }
    if sha256::hex(&key.key_bytes) != key.key_digest {
        return Err(failure(
            condition,
            "InvalidPolicy",
            "fixture key digest mismatch",
        ));
    }
    Ok(())
}

fn artifact_bytes(claim: &Json) -> Result<(String, Vec<u8>, String), GateError> {
    let artifact = claim
        .get("artifact")
        .ok_or_else(|| GateError::new("ArtifactDigest", "claim missing artifact"))?;
    let artifact_id = artifact
        .get_str("artifact_id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| GateError::new("ArtifactDigest", "artifact_id is required"))?
        .to_string();
    let bytes_hex = artifact
        .get_str("bytes_hex")
        .ok_or_else(|| GateError::new("ArtifactDigest", "artifact bytes_hex is required"))?;
    let bytes = hex_decode(bytes_hex)?;
    let claimed_digest = artifact
        .get_str("claimed_digest")
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| GateError::new("ArtifactDigest", "claimed_digest must be 64 hex"))?
        .to_ascii_lowercase();
    Ok((artifact_id, bytes, claimed_digest))
}

fn evaluate_artifact_digest(claim: &Json) -> Result<(), GateError> {
    let (_, bytes, claimed) = artifact_bytes(claim)
        .map_err(|error| failure("artifact_digest_integrity", &error.code, error.message))?;
    let computed = sha256::hex(&bytes);
    if computed != claimed {
        return Err(failure(
            "artifact_digest_integrity",
            "ArtifactDigest",
            format!("artifact digest {computed} does not match claimed {claimed}"),
        ));
    }
    Ok(())
}

fn parse_evidence(claim: &Json) -> Result<Evidence, GateError> {
    let value = claim
        .get("evidence")
        .ok_or_else(|| GateError::new("ProofReplay", "claim missing evidence"))?;
    Evidence::from_json(value).map_err(|error| {
        GateError::new("ProofReplay", format!("{}: {}", error.code, error.message))
    })
}

fn evaluate_proof_replay(
    claim: &Json,
    policy: &GatePolicy,
) -> Result<(Evidence, String), GateError> {
    let condition = "independent_proof_replay";
    let evidence =
        parse_evidence(claim).map_err(|error| failure(condition, &error.code, error.message))?;
    check_evidence(&evidence).map_err(|error| {
        failure(
            condition,
            "ProofReplay",
            format!(
                "independent replay rejected evidence: {}: {}",
                error.code, error.message
            ),
        )
    })?;
    let checker = claim
        .get("checker")
        .ok_or_else(|| failure(condition, "ProofReplay", "claim missing checker identity"))?;
    let checker_id = checker
        .get_str("checker_id")
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| failure(condition, "ProofReplay", "checker_id is required"))?;
    let claimed_digest = checker
        .get_str("checker_digest")
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| failure(condition, "ProofReplay", "checker_digest must be 64 hex"))?
        .to_ascii_lowercase();
    let computed = checker_digest();
    if checker_id != CHECKER_ID || claimed_digest != computed {
        return Err(failure(
            condition,
            "ProofReplay",
            "checker identity/digest does not match the independent replay checker",
        ));
    }
    let authorised = policy
        .authorised_checkers
        .iter()
        .any(|(id, digest)| id == CHECKER_ID && digest == &computed);
    if !authorised {
        return Err(failure(
            condition,
            "ProofReplay",
            "policy does not authorise this checker digest",
        ));
    }
    if policy.revoked_checker_digests.contains(&computed) {
        return Err(failure(condition, "Revoked", "checker digest is revoked"));
    }
    Ok((evidence, computed))
}

fn evaluate_semantic_correspondence(
    claim: &Json,
    evidence: Option<&Evidence>,
) -> Result<(), GateError> {
    let condition = "semantic_correspondence";
    let (artifact_id, bytes, _) =
        artifact_bytes(claim).map_err(|error| failure(condition, &error.code, error.message))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        failure(
            condition,
            "SemanticCorrespondence",
            "artifact bytes are not UTF-8 JSON",
        )
    })?;
    let parsed = json::parse_exact(text.as_bytes())
        .map_err(|error| failure(condition, "SemanticCorrespondence", error))?;
    if parsed.get_str("kind") != Some("prop_formula_artifact") {
        return Err(failure(
            condition,
            "SemanticCorrespondence",
            "artifact kind is not prop_formula_artifact",
        ));
    }
    if parsed.get_str("artifact_id") != Some(artifact_id.as_str()) {
        return Err(failure(
            condition,
            "SemanticCorrespondence",
            "artifact payload id does not match artifact_id",
        ));
    }
    let statement_json = parsed.get("statement").ok_or_else(|| {
        failure(
            condition,
            "SemanticCorrespondence",
            "artifact payload missing statement",
        )
    })?;
    let statement = Statement::from_json(statement_json).map_err(|error| {
        failure(
            condition,
            "SemanticCorrespondence",
            format!("artifact statement is malformed: {}", error.code),
        )
    })?;
    let computed_semantic = statement.digest();
    let claimed_semantic = claim
        .get("claimed_semantic_digest")
        .and_then(Json::as_str)
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| {
            failure(
                condition,
                "SemanticCorrespondence",
                "claimed_semantic_digest must be 64 hex",
            )
        })?
        .to_ascii_lowercase();
    if claimed_semantic != computed_semantic {
        return Err(failure(
            condition,
            "SemanticCorrespondence",
            "claimed semantic digest does not match the artifact's actual semantics",
        ));
    }
    let claimed_theorem = claim.get_str("theorem_id").ok_or_else(|| {
        failure(
            condition,
            "SemanticCorrespondence",
            "claim theorem_id missing",
        )
    })?;
    if statement.theorem_id != claimed_theorem {
        return Err(failure(
            condition,
            "SemanticCorrespondence",
            "artifact theorem_id does not match the claim theorem_id",
        ));
    }
    let Some(evidence) = evidence else {
        return Err(failure(
            condition,
            "SemanticCorrespondence",
            "evidence is unavailable for correspondence comparison",
        ));
    };
    if evidence.statement.digest() != computed_semantic
        || evidence.statement.theorem_id != claimed_theorem
    {
        return Err(failure(
            condition,
            "SemanticCorrespondence",
            "artifact semantics do not correspond to the evidence statement",
        ));
    }
    Ok(())
}

fn evaluate_assumption_closure(claim: &Json, evidence: Option<&Evidence>) -> Result<(), GateError> {
    let condition = "assumption_closure";
    let closure = claim
        .get("assumption_closure")
        .ok_or_else(|| failure(condition, "AssumptionClosure", "missing assumption_closure"))?;
    let entries = closure
        .get("assumptions")
        .and_then(Json::as_array)
        .ok_or_else(|| {
            failure(
                condition,
                "AssumptionClosure",
                "assumptions must be an array",
            )
        })?;
    let claimed_digest = closure
        .get_str("closure_digest")
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| {
            failure(
                condition,
                "AssumptionClosure",
                "closure_digest must be 64 hex",
            )
        })?
        .to_ascii_lowercase();
    let computed_digest = assumption_closure_digest(entries)
        .map_err(|error| failure(condition, &failure_code(&error), error.message))?;
    if computed_digest != claimed_digest {
        return Err(failure(
            condition,
            "AssumptionClosure",
            "closure_digest does not match the canonical closure",
        ));
    }
    let mut formulas = BTreeSet::new();
    for entry in entries {
        let formula = Formula::from_json(
            entry
                .get("formula")
                .ok_or_else(|| failure(condition, "AssumptionClosure", "entry missing formula"))?,
        )
        .map_err(|error| failure(condition, "AssumptionClosure", error.message))?;
        if !formulas.insert(formula) {
            return Err(failure(
                condition,
                "AssumptionClosure",
                "duplicate assumption closure entry",
            ));
        }
        if entry.get_str("status") != Some("discharged") {
            return Err(failure(
                condition,
                "AssumptionClosure",
                "assumption is not discharged",
            ));
        }
        let witness = entry
            .get_str("witness")
            .filter(|w| !w.trim().is_empty())
            .ok_or_else(|| failure(condition, "AssumptionClosure", "entry missing witness"))?;
        let witness_digest = entry
            .get_str("witness_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| {
                failure(
                    condition,
                    "AssumptionClosure",
                    "witness_digest must be 64 hex",
                )
            })?
            .to_ascii_lowercase();
        if sha256::hex(witness.as_bytes()) != witness_digest {
            return Err(failure(
                condition,
                "AssumptionClosure",
                "witness digest does not match witness bytes",
            ));
        }
    }
    let Some(evidence) = evidence else {
        return Err(failure(
            condition,
            "AssumptionClosure",
            "evidence is unavailable for assumption closure matching",
        ));
    };
    let expected: BTreeSet<Formula> = evidence.statement.assumptions.iter().cloned().collect();
    if formulas != expected {
        return Err(failure(
            condition,
            "AssumptionClosure",
            "assumption closure does not match the evidence assumptions",
        ));
    }
    Ok(())
}

fn evaluate_defeater_closure(claim: &Json) -> Result<(), GateError> {
    let condition = "defeater_closure";
    let entries = claim
        .get("defeaters")
        .and_then(Json::as_array)
        .ok_or_else(|| failure(condition, "DefeaterClosure", "defeaters must be an array"))?;
    let claimed_digest = claim
        .get_str("defeater_closure_digest")
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| {
            failure(
                condition,
                "DefeaterClosure",
                "defeater_closure_digest must be 64 hex",
            )
        })?
        .to_ascii_lowercase();
    let computed = defeater_closure_digest(entries)
        .map_err(|error| failure(condition, &failure_code(&error), error.message))?;
    if computed != claimed_digest {
        return Err(failure(
            condition,
            "DefeaterClosure",
            "defeater closure digest mismatch",
        ));
    }
    let mut ids = BTreeSet::new();
    for entry in entries {
        let id = entry
            .get_str("id")
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| failure(condition, "DefeaterClosure", "defeater id missing"))?;
        if !ids.insert(id.to_string()) {
            return Err(failure(
                condition,
                "DefeaterClosure",
                "duplicate defeater id",
            ));
        }
        if entry.get_str("status") != Some("resolved") {
            return Err(failure(
                condition,
                "DefeaterClosure",
                "active or unresolved defeater present",
            ));
        }
        let witness = entry
            .get_str("resolution_witness")
            .filter(|w| !w.trim().is_empty())
            .ok_or_else(|| failure(condition, "DefeaterClosure", "missing resolution witness"))?;
        let digest = entry
            .get_str("resolution_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| {
                failure(
                    condition,
                    "DefeaterClosure",
                    "resolution_digest must be 64 hex",
                )
            })?
            .to_ascii_lowercase();
        if sha256::hex(witness.as_bytes()) != digest {
            return Err(failure(
                condition,
                "DefeaterClosure",
                "resolution digest does not match witness",
            ));
        }
    }
    Ok(())
}

fn evaluate_dependencies(claim: &Json, evidence: Option<&Evidence>) -> Result<(), GateError> {
    let condition = "dependency_applicability";
    let entries = claim
        .get("dependencies")
        .and_then(Json::as_array)
        .ok_or_else(|| {
            failure(
                condition,
                "DependencyApplicability",
                "dependencies must be an array",
            )
        })?;
    let claimed_digest = claim
        .get_str("dependency_closure_digest")
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| {
            failure(
                condition,
                "DependencyApplicability",
                "dependency_closure_digest must be 64 hex",
            )
        })?
        .to_ascii_lowercase();
    let computed = dependency_closure_digest(entries)
        .map_err(|error| failure(condition, &failure_code(&error), error.message))?;
    if computed != claimed_digest {
        return Err(failure(
            condition,
            "DependencyApplicability",
            "dependency closure digest mismatch",
        ));
    }
    let Some(evidence) = evidence else {
        return Err(failure(
            condition,
            "DependencyApplicability",
            "evidence is unavailable for dependency comparison",
        ));
    };
    let mut expected = BTreeSet::new();
    for (id, digest) in &evidence.bindings.semantic {
        expected.insert((
            "semantic".to_string(),
            id.clone(),
            digest.to_ascii_lowercase(),
        ));
    }
    for (id, digest) in &evidence.bindings.subject {
        expected.insert((
            "subject".to_string(),
            id.clone(),
            digest.to_ascii_lowercase(),
        ));
    }
    for (id, digest) in &evidence.bindings.attestation {
        expected.insert((
            "attestation".to_string(),
            id.clone(),
            digest.to_ascii_lowercase(),
        ));
    }
    let mut declared = BTreeSet::new();
    for entry in entries {
        let id = entry
            .get_str("id")
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| {
                failure(
                    condition,
                    "DependencyApplicability",
                    "dependency id is required",
                )
            })?;
        let kind = entry.get_str("kind").ok_or_else(|| {
            failure(
                condition,
                "DependencyApplicability",
                "dependency kind is required",
            )
        })?;
        if !matches!(kind, "semantic" | "subject" | "attestation") {
            return Err(failure(
                condition,
                "DependencyApplicability",
                "invalid dependency kind",
            ));
        }
        let current_digest = entry
            .get_str("current_digest")
            .filter(|digest| sha256::is_hex_digest(digest))
            .ok_or_else(|| {
                failure(
                    condition,
                    "DependencyApplicability",
                    "current_digest must be 64 hex",
                )
            })?
            .to_ascii_lowercase();
        if !declared.insert((kind.to_string(), id.to_string(), current_digest)) {
            return Err(failure(
                condition,
                "DependencyApplicability",
                "duplicate dependency entry",
            ));
        }
    }
    if declared != expected {
        return Err(failure(
            condition,
            "DependencyApplicability",
            "declared dependency current digests do not match the evidence bindings",
        ));
    }
    Ok(())
}

fn evaluate_policy_compliance(claim: &Json, policy: &GatePolicy) -> Result<(), GateError> {
    let condition = "policy_compliance";
    let policy_version = claim
        .get_u64("policy_version")
        .ok_or_else(|| failure(condition, "PolicyVersion", "claim policy_version missing"))?;
    if policy_version != policy.policy_version {
        return Err(failure(
            condition,
            "PolicyVersion",
            format!(
                "claim policy_version {policy_version} does not match active policy version {}",
                policy.policy_version
            ),
        ));
    }
    let policy_id = claim
        .get_str("policy_id")
        .ok_or_else(|| failure(condition, "PolicyCompliance", "claim policy_id missing"))?;
    if policy_id != policy.policy_id {
        return Err(failure(
            condition,
            "PolicyCompliance",
            "claim policy_id does not match the policy",
        ));
    }
    let claimed_digest = claim
        .get_str("policy_digest")
        .filter(|digest| sha256::is_hex_digest(digest))
        .ok_or_else(|| {
            failure(
                condition,
                "PolicyCompliance",
                "claim policy_digest must be 64 hex",
            )
        })?
        .to_ascii_lowercase();
    if claimed_digest != policy.digest {
        return Err(failure(
            condition,
            "PolicyCompliance",
            "claim policy_digest does not match the supplied policy",
        ));
    }
    if policy.status != "active" {
        return Err(failure(
            condition,
            "PolicyCompliance",
            "policy status is not active",
        ));
    }
    if policy.revoked_policy_ids.contains(&policy.policy_id) {
        return Err(failure(
            condition,
            "PolicyCompliance",
            "policy id is revoked",
        ));
    }
    Ok(())
}

fn evaluate_freshness(
    claim: &Json,
    policy: &GatePolicy,
    evidence: Option<&Evidence>,
    artifact_id: Option<&str>,
    signer_key_id: Option<&str>,
) -> Result<(), GateError> {
    let condition = "freshness_non_revocation";
    let issued_at = claim
        .get_u64("issued_at")
        .ok_or_else(|| failure(condition, "Stale", "issued_at missing"))?;
    let expires_at = claim
        .get_u64("expires_at")
        .ok_or_else(|| failure(condition, "Stale", "expires_at missing"))?;
    if issued_at > expires_at {
        return Err(failure(condition, "Stale", "issued_at is after expires_at"));
    }
    if policy.now < issued_at {
        return Err(failure(
            condition,
            "NotYetValid",
            "evidence is not yet valid at policy.now",
        ));
    }
    if policy.now >= expires_at {
        return Err(failure(
            condition,
            "Expired",
            "evidence has expired at policy.now",
        ));
    }
    if policy.now - issued_at > policy.max_evidence_age {
        return Err(failure(
            condition,
            "Stale",
            "evidence is older than max_evidence_age",
        ));
    }
    let Some(evidence) = evidence else {
        return Err(failure(
            condition,
            "Revoked",
            "evidence digest unavailable for non-revocation check",
        ));
    };
    let evidence_digest = evidence.digest();
    if policy.revoked_evidence_digests.contains(&evidence_digest) {
        return Err(failure(condition, "Revoked", "evidence digest is revoked"));
    }
    if let Some(artifact_id) = artifact_id {
        if policy.revoked_artifact_ids.contains(artifact_id) {
            return Err(failure(condition, "Revoked", "artifact id is revoked"));
        }
    }
    if let Some(key_id) = signer_key_id {
        if policy.revoked_signer_ids.contains(key_id) {
            return Err(failure(condition, "Revoked", "signer key is revoked"));
        }
    }
    Ok(())
}

/// Acceptance predicate over the nine condition results.
pub fn verdict_from_condition_bits(bits: &[bool; CONDITION_COUNT]) -> bool {
    bits.iter().all(|bit| *bit)
}

fn condition_bits_from_map(map: &BTreeMap<String, bool>) -> [bool; CONDITION_COUNT] {
    let mut bits = [false; CONDITION_COUNT];
    for (index, (name, _)) in CONDITIONS.iter().enumerate() {
        bits[index] = map.get(*name).copied().unwrap_or(false);
    }
    bits
}

pub fn evaluate_claim(claim: &Json, policy_json: &Json) -> Json {
    let mut failures: Vec<Json> = Vec::new();
    let mut condition_map: BTreeMap<String, bool> = BTreeMap::new();
    let mut failure_codes: BTreeSet<String> = BTreeSet::new();
    let mut policy: Option<GatePolicy> = None;
    let mut evidence: Option<Evidence> = None;

    // Parse policy first. Any policy parse failure refuses everything.
    match parse_policy(policy_json) {
        Ok(parsed) => policy = Some(parsed),
        Err(error) => {
            failure_codes.insert("InvalidPolicy".to_string());
            failures.push(Json::object([
                ("condition", Json::Str("policy_compliance".to_string())),
                ("code", Json::Str("InvalidPolicy".to_string())),
                ("message", Json::Str(error.message.clone())),
            ]));
        }
    }

    let claim_ok = claim.as_obj().is_some();
    if !claim_ok {
        failures.push(Json::object([
            ("condition", Json::Str("all".to_string())),
            ("code", Json::Str("MalformedClaim".to_string())),
            (
                "message",
                Json::Str("claim must be a JSON object".to_string()),
            ),
        ]));
        failure_codes.insert("MalformedClaim".to_string());
    }

    let mut record_failure = |condition: &'static str,
                              error: &GateError,
                              failures: &mut Vec<Json>,
                              codes: &mut BTreeSet<String>| {
        let code = failure_code(error);
        codes.insert(code.clone());
        failures.push(Json::object([
            ("condition", Json::Str(condition.to_string())),
            ("code", Json::Str(code)),
            ("message", Json::Str(error.message.clone())),
        ]));
    };

    if let Some(policy) = policy.as_ref() {
        if claim_ok {
            // 1. authenticity
            match evaluate_authenticity(claim, policy) {
                Ok(()) => {
                    condition_map.insert("cryptographic_authenticity".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("cryptographic_authenticity".to_string(), false);
                    record_failure(
                        "cryptographic_authenticity",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 2. artifact digest
            match evaluate_artifact_digest(claim) {
                Ok(()) => {
                    condition_map.insert("artifact_digest_integrity".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("artifact_digest_integrity".to_string(), false);
                    record_failure(
                        "artifact_digest_integrity",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 3. independent proof replay (also parses evidence)
            match evaluate_proof_replay(claim, policy) {
                Ok((parsed, _checker_digest)) => {
                    condition_map.insert("independent_proof_replay".to_string(), true);
                    evidence = Some(parsed);
                }
                Err(error) => {
                    condition_map.insert("independent_proof_replay".to_string(), false);
                    record_failure(
                        "independent_proof_replay",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                    // Attempt best-effort parse for downstream condition checks.
                    evidence = parse_evidence(claim).ok();
                }
            }
            // 4. semantic correspondence
            match evaluate_semantic_correspondence(claim, evidence.as_ref()) {
                Ok(()) => {
                    condition_map.insert("semantic_correspondence".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("semantic_correspondence".to_string(), false);
                    record_failure(
                        "semantic_correspondence",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 5. assumption closure
            match evaluate_assumption_closure(claim, evidence.as_ref()) {
                Ok(()) => {
                    condition_map.insert("assumption_closure".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("assumption_closure".to_string(), false);
                    record_failure(
                        "assumption_closure",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 6. defeater closure
            match evaluate_defeater_closure(claim) {
                Ok(()) => {
                    condition_map.insert("defeater_closure".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("defeater_closure".to_string(), false);
                    record_failure(
                        "defeater_closure",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 7. dependency applicability
            match evaluate_dependencies(claim, evidence.as_ref()) {
                Ok(()) => {
                    condition_map.insert("dependency_applicability".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("dependency_applicability".to_string(), false);
                    record_failure(
                        "dependency_applicability",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 8. policy compliance
            match evaluate_policy_compliance(claim, policy) {
                Ok(()) => {
                    condition_map.insert("policy_compliance".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("policy_compliance".to_string(), false);
                    record_failure(
                        "policy_compliance",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
            // 9. freshness / non-revocation
            let artifact_id = claim
                .get("artifact")
                .and_then(|artifact| artifact.get_str("artifact_id"));
            let signer_key_id = claim
                .get("signature")
                .and_then(|signature| signature.get_str("key_id"));
            match evaluate_freshness(claim, policy, evidence.as_ref(), artifact_id, signer_key_id) {
                Ok(()) => {
                    condition_map.insert("freshness_non_revocation".to_string(), true);
                }
                Err(error) => {
                    condition_map.insert("freshness_non_revocation".to_string(), false);
                    record_failure(
                        "freshness_non_revocation",
                        &error,
                        &mut failures,
                        &mut failure_codes,
                    );
                }
            }
        } else {
            for (name, _) in CONDITIONS {
                condition_map.insert((*name).to_string(), false);
            }
        }
    } else {
        for (name, _) in CONDITIONS {
            condition_map.insert((*name).to_string(), false);
        }
    }

    // Ensure every condition is present (fail closed for missing).
    for (name, _) in CONDITIONS {
        condition_map.entry((*name).to_string()).or_insert(false);
    }
    let bits = condition_bits_from_map(&condition_map);
    let assured = claim_ok && policy.is_some() && verdict_from_condition_bits(&bits);
    let mut conditions_json = BTreeMap::new();
    for (name, _) in CONDITIONS {
        conditions_json.insert(
            (*name).to_string(),
            Json::Bool(condition_map.get(*name).copied().unwrap_or(false)),
        );
    }
    let evidence_digest = evidence
        .as_ref()
        .map(|evidence| Json::Str(evidence.digest()))
        .unwrap_or(Json::Null);
    Json::object([
        ("schema", Json::Str(VERDICT_SCHEMA.to_string())),
        (
            "claim_id",
            Json::Str(claim.get_str("claim_id").unwrap_or("").to_string()),
        ),
        (
            "verdict",
            Json::Str(if assured { "assured" } else { "refused" }.to_string()),
        ),
        ("unconditional_assurance", Json::Bool(assured)),
        ("conditions", Json::Obj(conditions_json)),
        (
            "failure_codes",
            Json::Arr(failure_codes.into_iter().map(Json::Str).collect()),
        ),
        ("failures", Json::Arr(failures)),
        ("evidence_digest", evidence_digest),
        (
            "policy_version",
            policy
                .as_ref()
                .map(|p| Json::UInt(p.policy_version))
                .unwrap_or(Json::Null),
        ),
        (
            "policy_digest",
            policy
                .as_ref()
                .map(|p| Json::Str(p.digest.clone()))
                .unwrap_or(Json::Null),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Exhaustive finite-state condition model
// ---------------------------------------------------------------------------

fn bits_from_mask(mask: usize) -> [bool; CONDITION_COUNT] {
    let mut bits = [false; CONDITION_COUNT];
    for index in 0..CONDITION_COUNT {
        bits[index] = ((mask >> index) & 1) == 1;
    }
    bits
}

pub fn exhaustive_condition_model() -> Json {
    let mut states = 0usize;
    let mut transitions = 0usize;
    let mut violations = 0usize;
    let mut assured_states = 0usize;
    let total_states = 1usize << CONDITION_COUNT;
    for mask in 0..total_states {
        let bits = bits_from_mask(mask);
        states += 1;
        let verdict = verdict_from_condition_bits(&bits);
        if verdict {
            assured_states += 1;
        }
        let all_true = bits.iter().all(|bit| *bit);
        if verdict != all_true {
            violations += 1;
        }
        for index in 0..CONDITION_COUNT {
            // Transition: a condition fails (revocation, expiry, tamper, ...).
            let mut cleared = bits;
            cleared[index] = false;
            transitions += 1;
            if verdict_from_condition_bits(&cleared) && cleared.iter().any(|bit| !*bit) {
                violations += 1;
            }
            // Transition: a condition becomes satisfied.
            let mut set = bits;
            set[index] = true;
            transitions += 1;
            if verdict_from_condition_bits(&set) && set.iter().any(|bit| !*bit) {
                violations += 1;
            }
        }
    }
    Json::object([
        ("condition_count", Json::UInt(CONDITION_COUNT as u64)),
        ("states_enumerated", Json::UInt(states as u64)),
        ("assured_states", Json::UInt(assured_states as u64)),
        ("transitions_checked", Json::UInt(transitions as u64)),
        ("violations", Json::UInt(violations as u64)),
        ("all_invariants_hold", Json::Bool(violations == 0)),
        (
            "scope",
            Json::Str(
                "exhaustive enumeration of the nine-condition acceptance predicate and all single-condition transitions; executable checks, not a mechanised proof of the Rust parser or HMAC implementation"
                    .to_string(),
            ),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Fixtures and report
// ---------------------------------------------------------------------------

pub fn fixture_policy() -> Json {
    let key_bytes = hmac_sha256(b"tekmerion-t11-128-5-fixture-seed", b"key");
    let key_hex = bytes_to_hex(&key_bytes);
    let key_digest = sha256::hex(&key_bytes);
    let policy = Json::object([
        ("schema", Json::Str(POLICY_SCHEMA.to_string())),
        (
            "policy_id",
            Json::Str("t11.128.5-declared-test-fixture-policy".to_string()),
        ),
        ("policy_version", Json::UInt(3)),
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
                        ("key_id", Json::Str("gate-test-signer-1".to_string())),
                        ("algorithm", Json::Str("hmac-sha256".to_string())),
                        ("key_hex", Json::Str(key_hex)),
                        ("key_digest", Json::Str(key_digest)),
                        ("authorised", Json::Bool(true)),
                        ("revoked", Json::Bool(false)),
                    ])]),
                ),
            ]),
        ),
        (
            "authorised_checkers",
            Json::Arr(vec![Json::object([
                ("checker_id", Json::Str(CHECKER_ID.to_string())),
                ("checker_digest", Json::Str(checker_digest())),
            ])]),
        ),
        ("now", Json::UInt(100)),
        ("max_evidence_age", Json::UInt(50)),
        ("revoked_evidence_digests", Json::Arr(Vec::new())),
        ("revoked_artifact_ids", Json::Arr(Vec::new())),
        ("revoked_signer_ids", Json::Arr(Vec::new())),
        ("revoked_checker_digests", Json::Arr(Vec::new())),
        ("revoked_policy_ids", Json::Arr(Vec::new())),
    ]);
    policy
}

fn p_formula() -> Formula {
    Formula::atom("p")
}

fn q_formula() -> Formula {
    Formula::atom("q")
}

pub fn fixture_claim() -> Result<Json, GateError> {
    let policy = fixture_policy();
    let p = p_formula();
    let imp = Formula::imp(p.clone(), q_formula());
    let statement = Statement::new(
        "gate.fixture.modus_ponens",
        vec![p.clone(), imp.clone()],
        q_formula(),
    )
    .map_err(|error| GateError::new("Fixture", error.message))?;
    let evidence = Evidence {
        statement: statement.clone(),
        foundation: crate::tools::assurance_algebra::Foundation::NaturalDeduction,
        proof: crate::tools::assurance_algebra::ProofPayload::NaturalDeduction(vec![
            crate::tools::assurance_algebra::ProofStep::Assume(imp.clone()),
            crate::tools::assurance_algebra::ProofStep::Assume(p.clone()),
            crate::tools::assurance_algebra::ProofStep::Mp {
                implication: 0,
                antecedent: 1,
            },
        ]),
        bindings: crate::tools::assurance_algebra::EvidenceBindings {
            semantic: BTreeMap::from([(
                "dep.implication".to_string(),
                sha256::hex(b"gate:dep:implication:v1"),
            )]),
            subject: BTreeMap::from([(
                "dep.artifact".to_string(),
                sha256::hex(b"gate:dep:artifact:v1"),
            )]),
            attestation: BTreeMap::from([(
                "dep.checker".to_string(),
                sha256::hex(b"gate:dep:checker:v1"),
            )]),
        },
        lineage: Vec::new(),
    };
    let artifact_payload = Json::object([
        ("kind", Json::Str("prop_formula_artifact".to_string())),
        ("artifact_id", Json::Str("gate-artifact-1".to_string())),
        ("statement", statement.to_json()),
    ]);
    let bytes = json::encode(&artifact_payload).into_bytes();
    let artifact_digest = sha256::hex(&bytes);
    let semantic_digest = statement.digest();
    let closure_entries: Vec<Json> = statement
        .assumptions
        .iter()
        .map(|formula| {
            let witness = format!("discharge:{}", json::encode(&formula.to_json()));
            let witness_digest = sha256::hex(witness.as_bytes());
            Json::object([
                ("formula", formula.to_json()),
                ("status", Json::Str("discharged".to_string())),
                ("witness", Json::Str(witness)),
                ("witness_digest", Json::Str(witness_digest)),
            ])
        })
        .collect();
    let closure_digest = assumption_closure_digest(&closure_entries)
        .map_err(|error| GateError::new("Fixture", error.message))?;
    let defeaters = vec![{
        let witness = "resolved:no-active-defeaters".to_string();
        let digest = sha256::hex(witness.as_bytes());
        Json::object([
            ("id", Json::Str("defeater-1".to_string())),
            ("status", Json::Str("resolved".to_string())),
            ("resolution_witness", Json::Str(witness)),
            ("resolution_digest", Json::Str(digest)),
        ])
    }];
    let defeater_digest = defeater_closure_digest(&defeaters)
        .map_err(|error| GateError::new("Fixture", error.message))?;
    let mut dependency_entries = Vec::new();
    for (id, digest) in &evidence.bindings.semantic {
        dependency_entries.push(Json::object([
            ("id", Json::Str(id.clone())),
            ("kind", Json::Str("semantic".to_string())),
            ("current_digest", Json::Str(digest.clone())),
        ]));
    }
    for (id, digest) in &evidence.bindings.subject {
        dependency_entries.push(Json::object([
            ("id", Json::Str(id.clone())),
            ("kind", Json::Str("subject".to_string())),
            ("current_digest", Json::Str(digest.clone())),
        ]));
    }
    for (id, digest) in &evidence.bindings.attestation {
        dependency_entries.push(Json::object([
            ("id", Json::Str(id.clone())),
            ("kind", Json::Str("attestation".to_string())),
            ("current_digest", Json::Str(digest.clone())),
        ]));
    }
    let dependency_digest = dependency_closure_digest(&dependency_entries)
        .map_err(|error| GateError::new("Fixture", error.message))?;
    let mut claim = Json::object([
        ("schema", Json::Str(CLAIM_SCHEMA.to_string())),
        ("claim_id", Json::Str("gate-claim-1".to_string())),
        ("theorem_id", Json::Str(statement.theorem_id.clone())),
        (
            "artifact",
            Json::object([
                ("artifact_id", Json::Str("gate-artifact-1".to_string())),
                ("bytes_hex", Json::Str(bytes_to_hex(&bytes))),
                ("claimed_digest", Json::Str(artifact_digest)),
            ]),
        ),
        ("claimed_semantic_digest", Json::Str(semantic_digest)),
        ("evidence", evidence.to_json()),
        (
            "checker",
            Json::object([
                ("checker_id", Json::Str(CHECKER_ID.to_string())),
                ("checker_digest", Json::Str(checker_digest())),
            ]),
        ),
        (
            "assumption_closure",
            Json::object([
                ("assumptions", Json::Arr(closure_entries)),
                ("closure_digest", Json::Str(closure_digest)),
            ]),
        ),
        ("defeaters", Json::Arr(defeaters)),
        ("defeater_closure_digest", Json::Str(defeater_digest)),
        ("dependencies", Json::Arr(dependency_entries)),
        ("dependency_closure_digest", Json::Str(dependency_digest)),
        (
            "policy_id",
            Json::Str("t11.128.5-declared-test-fixture-policy".to_string()),
        ),
        ("policy_version", Json::UInt(3)),
        ("policy_digest", Json::Str(policy_digest(&policy))),
        ("issued_at", Json::UInt(80)),
        ("expires_at", Json::UInt(120)),
    ]);
    sign_claim(&mut claim, &policy).map_err(|error| GateError::new("Fixture", error.message))?;
    Ok(claim)
}

fn claim_mut(claim: &mut Json) -> &mut BTreeMap<String, Json> {
    claim.as_obj_mut().expect("claim object")
}

fn evidence_step_tamper(claim: &mut Json) {
    let obj = claim_mut(claim);
    let evidence = obj.get_mut("evidence").expect("evidence");
    let proof = evidence.get_mut("proof").expect("proof");
    let steps = proof
        .as_obj_mut()
        .expect("proof object")
        .get_mut("steps")
        .expect("steps")
        .as_array_mut()
        .expect("steps array");
    steps.clear();
}

fn resign_ok(claim: &mut Json, policy: &Json) -> Result<(), GateError> {
    sign_claim(claim, policy)
}

fn adversarial_case(name: &str, expected_code: &str, claim: &Json, policy: &Json) -> Json {
    let verdict = evaluate_claim(claim, policy);
    let refused = verdict.get_str("verdict") == Some("refused");
    let codes: Vec<String> = verdict
        .get("failure_codes")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let contains_expected = codes.iter().any(|code| code == expected_code);
    Json::object([
        ("name", Json::Str(name.to_string())),
        ("expected_code", Json::Str(expected_code.to_string())),
        (
            "verdict",
            Json::Str(verdict.get_str("verdict").unwrap_or("").to_string()),
        ),
        (
            "unconditional_assurance",
            Json::Bool(verdict.get_bool("unconditional_assurance").unwrap_or(false)),
        ),
        (
            "failure_codes",
            Json::Arr(codes.iter().cloned().map(Json::Str).collect()),
        ),
        ("contains_expected_code", Json::Bool(contains_expected)),
        (
            "refused_as_expected",
            Json::Bool(
                refused
                    && contains_expected
                    && verdict.get_bool("unconditional_assurance") != Some(true),
            ),
        ),
    ])
}

pub fn build_report() -> Result<Json, GateError> {
    let policy = fixture_policy();
    let claim = fixture_claim()?;
    let valid_verdict = evaluate_claim(&claim, &policy);
    let valid_ok = valid_verdict.get_str("verdict") == Some("assured")
        && valid_verdict.get_bool("unconditional_assurance") == Some(true);
    let evidence_digest = Evidence::from_json(
        claim
            .get("evidence")
            .ok_or_else(|| GateError::new("Fixture", "fixture claim missing evidence"))?,
    )
    .map_err(|error| GateError::new("Fixture", error.message))?
    .digest();

    let mut adversarial = Vec::new();
    let mut refused_cases = 0usize;

    // 1. unsigned
    let mut unsigned = claim.clone();
    claim_mut(&mut unsigned).remove("signature");
    let case = adversarial_case("unsigned", "Unsigned", &unsigned, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 2. invalid signature
    let mut bad_sig = claim.clone();
    if let Some(signature) = claim_mut(&mut bad_sig).get_mut("signature") {
        let mac = signature.get_str("mac_hex").unwrap_or("").to_string();
        let mut chars: Vec<char> = mac.chars().collect();
        if let Some(first) = chars.first_mut() {
            *first = if *first == '0' { '1' } else { '0' };
        }
        let flipped: String = chars.into_iter().collect();
        signature
            .as_obj_mut()
            .expect("signature object")
            .insert("mac_hex".to_string(), Json::Str(flipped));
    }
    let case = adversarial_case("invalid-signature", "InvalidSignature", &bad_sig, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 3. unknown signer
    let mut unknown_signer = claim.clone();
    if let Some(signature) = claim_mut(&mut unknown_signer).get_mut("signature") {
        signature
            .as_obj_mut()
            .expect("signature object")
            .insert("key_id".to_string(), Json::Str("unknown-key".to_string()));
    }
    let case = adversarial_case("unknown-signer", "UnknownSigner", &unknown_signer, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 4. unauthorised signer
    let mut unauth_policy = policy.clone();
    if let Some(keys) = unauth_policy
        .get_mut("attestation_fixture")
        .and_then(|fixture| fixture.get_mut("keys"))
        .and_then(Json::as_array_mut)
    {
        if let Some(key) = keys.first_mut() {
            key.as_obj_mut()
                .expect("key object")
                .insert("authorised".to_string(), Json::Bool(false));
        }
    }
    let mut unauth_claim = claim.clone();
    claim_mut(&mut unauth_claim).insert(
        "policy_digest".to_string(),
        Json::Str(policy_digest(&unauth_policy)),
    );
    resign_ok(&mut unauth_claim, &unauth_policy)?;
    let case = adversarial_case(
        "unauthorised-signer",
        "UnauthorizedSigner",
        &unauth_claim,
        &unauth_policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 5. artifact digest tamper
    let mut bad_artifact = claim.clone();
    if let Some(artifact) = claim_mut(&mut bad_artifact).get_mut("artifact") {
        artifact.as_obj_mut().expect("artifact object").insert(
            "claimed_digest".to_string(),
            Json::Str(sha256::hex(b"tampered")),
        );
    }
    resign_ok(&mut bad_artifact, &policy)?;
    let case = adversarial_case(
        "artifact-digest-tamper",
        "ArtifactDigest",
        &bad_artifact,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 6. proof replay tamper
    let mut bad_proof = claim.clone();
    evidence_step_tamper(&mut bad_proof);
    resign_ok(&mut bad_proof, &policy)?;
    let case = adversarial_case("proof-replay-tamper", "ProofReplay", &bad_proof, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 7. semantic correspondence mismatch: artifact statement changed with a
    // valid new digest while the evidence/claimed semantics stay old.
    let mut bad_semantic = claim.clone();
    let original_bytes_hex = bad_semantic
        .get("artifact")
        .and_then(|artifact| artifact.get_str("bytes_hex"))
        .unwrap_or("")
        .to_string();
    let original_bytes = hex_decode(&original_bytes_hex)
        .map_err(|error| GateError::new("Fixture", error.message))?;
    let parsed_artifact =
        json::parse_exact(&original_bytes).map_err(|error| GateError::new("Fixture", error))?;
    let mut changed_artifact = parsed_artifact.clone();
    changed_artifact.as_obj_mut().expect("artifact").insert(
        "statement".to_string(),
        Statement::new("gate.fixture.modus_ponens", vec![p_formula()], p_formula())
            .map_err(|error| GateError::new("Fixture", error.message))?
            .to_json(),
    );
    let changed_bytes = json::encode(&changed_artifact).into_bytes();
    let changed_digest = sha256::hex(&changed_bytes);
    if let Some(artifact) = claim_mut(&mut bad_semantic).get_mut("artifact") {
        let obj = artifact.as_obj_mut().expect("artifact object");
        obj.insert(
            "bytes_hex".to_string(),
            Json::Str(bytes_to_hex(&changed_bytes)),
        );
        obj.insert("claimed_digest".to_string(), Json::Str(changed_digest));
    }
    resign_ok(&mut bad_semantic, &policy)?;
    let case = adversarial_case(
        "semantic-correspondence-mismatch",
        "SemanticCorrespondence",
        &bad_semantic,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 8. assumption closure conditional
    let mut bad_assumptions = claim.clone();
    if let Some(closure) = claim_mut(&mut bad_assumptions).get_mut("assumption_closure") {
        if let Some(entries) = closure.get_mut("assumptions").and_then(Json::as_array_mut) {
            if let Some(first) = entries.first_mut() {
                first
                    .as_obj_mut()
                    .expect("entry")
                    .insert("status".to_string(), Json::Str("conditional".to_string()));
            }
        }
    }
    resign_ok(&mut bad_assumptions, &policy)?;
    let case = adversarial_case(
        "assumption-closure-conditional",
        "AssumptionClosure",
        &bad_assumptions,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 9. defeater closure active
    let mut bad_defeaters = claim.clone();
    if let Some(entries) = claim_mut(&mut bad_defeaters)
        .get_mut("defeaters")
        .and_then(Json::as_array_mut)
    {
        if let Some(first) = entries.first_mut() {
            first
                .as_obj_mut()
                .expect("defeater")
                .insert("status".to_string(), Json::Str("active".to_string()));
        }
    }
    resign_ok(&mut bad_defeaters, &policy)?;
    let case = adversarial_case(
        "defeater-closure-active",
        "DefeaterClosure",
        &bad_defeaters,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 10. dependency applicability mismatch
    let mut bad_dependencies = claim.clone();
    if let Some(entries) = claim_mut(&mut bad_dependencies)
        .get_mut("dependencies")
        .and_then(Json::as_array_mut)
    {
        if let Some(first) = entries.first_mut() {
            first.as_obj_mut().expect("dependency").insert(
                "current_digest".to_string(),
                Json::Str(sha256::hex(b"changed")),
            );
        }
    }
    resign_ok(&mut bad_dependencies, &policy)?;
    let case = adversarial_case(
        "dependency-not-applicable",
        "DependencyApplicability",
        &bad_dependencies,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 11. policy version mismatch
    let mut bad_version = claim.clone();
    claim_mut(&mut bad_version).insert("policy_version".to_string(), Json::UInt(2));
    resign_ok(&mut bad_version, &policy)?;
    let case = adversarial_case(
        "policy-version-mismatch",
        "PolicyVersion",
        &bad_version,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 12. policy digest mismatch
    let mut bad_policy_digest = claim.clone();
    claim_mut(&mut bad_policy_digest).insert(
        "policy_digest".to_string(),
        Json::Str(sha256::hex(b"wrong-policy")),
    );
    resign_ok(&mut bad_policy_digest, &policy)?;
    let case = adversarial_case(
        "policy-digest-mismatch",
        "PolicyCompliance",
        &bad_policy_digest,
        &policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 13. expired
    let mut expired = claim.clone();
    claim_mut(&mut expired).insert("expires_at".to_string(), Json::UInt(100));
    resign_ok(&mut expired, &policy)?;
    let case = adversarial_case("expired-evidence", "Expired", &expired, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 14. not yet valid
    let mut not_yet = claim.clone();
    claim_mut(&mut not_yet).insert("issued_at".to_string(), Json::UInt(110));
    claim_mut(&mut not_yet).insert("expires_at".to_string(), Json::UInt(150));
    resign_ok(&mut not_yet, &policy)?;
    let case = adversarial_case("not-yet-valid", "NotYetValid", &not_yet, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 15. stale (older than max_evidence_age)
    let mut stale = claim.clone();
    claim_mut(&mut stale).insert("issued_at".to_string(), Json::UInt(0));
    claim_mut(&mut stale).insert("expires_at".to_string(), Json::UInt(200));
    resign_ok(&mut stale, &policy)?;
    let case = adversarial_case("stale-evidence", "Stale", &stale, &policy);
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 16. revoked evidence digest
    let mut revoked_policy = policy.clone();
    revoked_policy.as_obj_mut().expect("policy").insert(
        "revoked_evidence_digests".to_string(),
        Json::Arr(vec![Json::Str(evidence_digest.clone())]),
    );
    let mut revoked_claim = claim.clone();
    claim_mut(&mut revoked_claim).insert(
        "policy_digest".to_string(),
        Json::Str(policy_digest(&revoked_policy)),
    );
    resign_ok(&mut revoked_claim, &revoked_policy)?;
    let case = adversarial_case(
        "revoked-evidence",
        "Revoked",
        &revoked_claim,
        &revoked_policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 17. revoked signer
    let mut revoked_signer_policy = policy.clone();
    revoked_signer_policy.as_obj_mut().expect("policy").insert(
        "revoked_signer_ids".to_string(),
        Json::Arr(vec![Json::Str("gate-test-signer-1".to_string())]),
    );
    let mut revoked_signer_claim = claim.clone();
    claim_mut(&mut revoked_signer_claim).insert(
        "policy_digest".to_string(),
        Json::Str(policy_digest(&revoked_signer_policy)),
    );
    resign_ok(&mut revoked_signer_claim, &revoked_signer_policy)?;
    let case = adversarial_case(
        "revoked-signer",
        "RevokedSigner",
        &revoked_signer_claim,
        &revoked_signer_policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 18. external PKI unavailable
    let mut external_policy = policy.clone();
    external_policy.as_obj_mut().expect("policy").insert(
        "attestation_mode".to_string(),
        Json::Str("external_pki_required".to_string()),
    );
    external_policy
        .as_obj_mut()
        .expect("policy")
        .remove("attestation_fixture");
    let mut external_claim = claim.clone();
    claim_mut(&mut external_claim).insert(
        "policy_digest".to_string(),
        Json::Str(policy_digest(&external_policy)),
    );
    let case = adversarial_case(
        "external-pki-unavailable",
        "ExternalPkiUnavailable",
        &external_claim,
        &external_policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    // 19. invalid fixture policy (key digest tampered)
    let mut invalid_policy = policy.clone();
    if let Some(keys) = invalid_policy
        .get_mut("attestation_fixture")
        .and_then(|fixture| fixture.get_mut("keys"))
        .and_then(Json::as_array_mut)
    {
        if let Some(key) = keys.first_mut() {
            key.as_obj_mut().expect("key").insert(
                "key_digest".to_string(),
                Json::Str(sha256::hex(b"wrong-key-digest")),
            );
        }
    }
    let case = adversarial_case(
        "invalid-fixture-policy-digest",
        "InvalidPolicy",
        &claim,
        &invalid_policy,
    );
    if case.get_bool("refused_as_expected") == Some(true) {
        refused_cases += 1;
    }
    adversarial.push(case);

    let model = exhaustive_condition_model();
    let adversarial_count = adversarial.len();
    let conditions_json: Vec<Json> = CONDITIONS
        .iter()
        .map(|(id, description)| {
            Json::object([
                ("id", Json::Str((*id).to_string())),
                ("description", Json::Str((*description).to_string())),
            ])
        })
        .collect();

    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "native fail-closed assurance acceptance gate; real HMAC-SHA-256 over declared test-fixture keys only; not on the verdict path"
                    .to_string(),
            ),
        ),
        ("conditions", Json::Arr(conditions_json)),
        (
            "verification_primitives",
            Json::object([
                ("signature_algorithm", Json::Str("hmac-sha256".to_string())),
                ("signature_standard", Json::Str("RFC 2104 HMAC construction over SHA-256; verified against RFC 4231 test vectors in tests".to_string())),
                ("signature_scope", Json::Str("declared test fixture only; external PKI is not configured and unsigned claims are always refused".to_string())),
                ("proof_replay", Json::Str("crate::tools::assurance_algebra::check_evidence over the parsed evidence".to_string())),
                ("checker_id", Json::Str(CHECKER_ID.to_string())),
                ("checker_digest", Json::Str(checker_digest())),
            ]),
        ),
        (
            "fixture_policy",
            Json::object([
                ("policy_id", Json::Str("t11.128.5-declared-test-fixture-policy".to_string())),
                ("policy_version", Json::UInt(3)),
                ("policy_digest", Json::Str(policy_digest(&policy))),
                ("attestation_mode", Json::Str("declared_test_fixture".to_string())),
                ("declared_test_only", Json::Bool(true)),
                ("not_external_pki", Json::Bool(true)),
                ("now", Json::UInt(100)),
                ("max_evidence_age", Json::UInt(50)),
            ]),
        ),
        (
            "valid_fixture_verdict",
            valid_verdict,
        ),
        ("valid_fixture_assured", Json::Bool(valid_ok)),
        (
            "adversarial_cases",
            Json::Arr(adversarial),
        ),
        (
            "adversarial_case_count",
            Json::UInt(adversarial_count as u64),
        ),
        (
            "adversarial_summary",
            Json::object([
                ("cases", Json::UInt(adversarial_count as u64)),
                ("refused_as_expected", Json::UInt(refused_cases as u64)),
                (
                    "all_refused_as_expected",
                    Json::Bool(refused_cases == adversarial_count),
                ),
            ]),
        ),
        ("exhaustive_finite_state_model", model),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "External PKI is not configured; signatures are real HMAC-SHA-256 test-fixture MACs, not public-key identities, and unsigned claims are refused."
                        .to_string(),
                ),
                Json::Str(
                    "The exhaustive check enumerates the nine-condition acceptance predicate and single-condition transitions (512 states); it is an executable finite-state check, not a mechanised proof of every Rust parser or cryptographic path."
                        .to_string(),
                ),
                Json::Str(
                    "Semantic correspondence is checked against the declared small propositional artifact/evidence model; it does not establish correspondence for arbitrary production artifacts."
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
