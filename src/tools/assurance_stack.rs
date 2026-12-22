//! Extended assurance stack with distinct failure modes (T11.128.6).
//!
//! **Not on the verdict path.** Ten mechanisms participate in a single policy
//! evaluation, each with its own typed failure/refusal codes:
//!
//! P0: SLSA build provenance, Sigstore/private PKI signer identity and trust,
//! reproducible builds, Merkle evidence DAG, independent native proof replay.
//!
//! P1: SACM assurance-case structure, SPDX/CycloneDX inventory schema,
//! transparency-log checkpoint/inclusion, TUF metadata/threshold/rollback,
//! RFC3161 timestamp imprint/freshness.
//!
//! Real local checks are implemented where feasible: SHA-256 subject/imprint
//! comparison, HMAC-SHA-256 fixture signature verification, Merkle root and
//! inclusion-proof verification, DAG cycle/dependency checks, native
//! `Certificate::parse` + authoritative `native::check` replay under a declared
//! budget, inventory/SACM/TUF structural validation and timestamp age policy.
//!
//! External services are **not** configured. In
//! `live_external_required` policy mode the mechanisms that need a live
//! service fail closed with exact external-service blocker codes
//! (`ExternalSlsaBuilderUnavailable`, `ExternalSigstoreUnavailable`,
//! `ExternalTransparencyLogUnavailable`, `ExternalTufRepositoryUnavailable`,
//! `ExternalRfc3161TsaUnavailable`). In `declared_local_fixture` mode the
//! local fixture checks run and all signatures are declared HMAC-SHA-256 test
//! fixtures, never public-key or external PKI claims.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::native::bounded::{evaluate_certificate, Budget, Outcome};
use crate::native::{Certificate, Step, Term};
use crate::tools::assurance_gate::{hmac_sha256, hmac_sha256_hex};
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.assurance-stack/1";
pub const POLICY_SCHEMA: &str = "tekmerion.assurance-stack-policy/1";
pub const VERDICT_SCHEMA: &str = "tekmerion.assurance-stack-verdict/1";
pub const TASK: &str = "T11.128.6";
pub const MODE_DECLARED_LOCAL_FIXTURE: &str = "declared_local_fixture";
pub const MODE_LIVE_EXTERNAL_REQUIRED: &str = "live_external_required";
pub const FIXTURE_NOW: u64 = 1_766_400_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackError {
    pub code: String,
    pub message: String,
}

impl StackError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> StackError {
        StackError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for StackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for StackError {}

fn err<T>(code: &str, message: impl Into<String>) -> Result<T, StackError> {
    Err(StackError::new(code, message))
}

pub struct MechanismSpec {
    pub id: &'static str,
    pub tier: &'static str,
    pub standard: &'static str,
    pub description: &'static str,
    pub failure_codes: &'static [&'static str],
    pub external_blocker_code: Option<&'static str>,
    pub external_blocker: Option<&'static str>,
}

pub const MECHANISMS: &[MechanismSpec] = &[
    MechanismSpec {
        id: "slsa_build_provenance",
        tier: "P0",
        standard: "SLSA build provenance (local v1 predicate fixture)",
        description: "Validates declared build provenance: subject digest against artifact bytes, trustworthy builder and build type, dependency digests.",
        failure_codes: &[
            "SlsaProvenanceMalformed",
            "SlsaSubjectDigestMismatch",
            "SlsaBuilderUntrusted",
            "SlsaBuildTypeUnsupported",
            "SlsaDependencyDigestMismatch",
        ],
        external_blocker_code: Some("ExternalSlsaBuilderUnavailable"),
        external_blocker: Some("No live SLSA build platform/builder service is configured; provenance is a declared local fixture."),
    },
    MechanismSpec {
        id: "sigstore_private_pki_identity",
        tier: "P0",
        standard: "Sigstore / private PKI identity and trust (declared fixture keys)",
        description: "Verifies declared signer identity, revocation state and HMAC-SHA-256 fixture signature over the artifact digest.",
        failure_codes: &[
            "PkiSignatureInvalid",
            "PkiSignerUntrusted",
            "PkiIdentityMismatch",
            "PkiRevoked",
            "PkiFixtureOnly",
        ],
        external_blocker_code: Some("ExternalSigstoreUnavailable"),
        external_blocker: Some("No Sigstore/Fulcio/Rekor or private PKI trust root is configured; only declared HMAC fixture keys are verified locally."),
    },
    MechanismSpec {
        id: "reproducible_builds",
        tier: "P0",
        standard: "Reproducible builds (digest/metadata comparison)",
        description: "Recomputes both build output digests from declared bytes and compares bytes, digests, inputs, toolchain and builder metadata.",
        failure_codes: &[
            "ReproducibleBuildInputsInsufficient",
            "ReproducibleBuildMetadataMismatch",
            "ReproducibleBuildMismatch",
        ],
        external_blocker_code: None,
        external_blocker: None,
    },
    MechanismSpec {
        id: "merkle_evidence_dag",
        tier: "P0",
        standard: "Merkle evidence DAG",
        description: "Builds a domain-separated Merkle tree, verifies root and inclusion proofs, and checks an acyclic evidence DAG with content-bound node digests.",
        failure_codes: &[
            "MerkleStructureInvalid",
            "MerkleLeafDigestMismatch",
            "MerkleDagDigestMismatch",
            "MerkleRootMismatch",
            "MerkleInclusionProofInvalid",
            "MerkleDagDependencyMissing",
            "MerkleDagCycle",
        ],
        external_blocker_code: None,
        external_blocker: None,
    },
    MechanismSpec {
        id: "independent_proof_replay",
        tier: "P0",
        standard: "Independent proof replay (native authoritative checker)",
        description: "Decodes a native certificate and replays it through the authoritative native checker under a declared structural budget.",
        failure_codes: &[
            "ProofReplayDecodeFailed",
            "ProofReplayRefused",
            "ProofReplayTheoremMismatch",
            "ProofReplayBudgetExhausted",
        ],
        external_blocker_code: None,
        external_blocker: None,
    },
    MechanismSpec {
        id: "sacm",
        tier: "P1",
        standard: "SACM-structured assurance case (local JSON projection)",
        description: "Validates claim/argument/evidence references, evidence digest bindings and support acyclicity in a local SACM-shaped case.",
        failure_codes: &[
            "SacmStructureInvalid",
            "SacmDanglingReference",
            "SacmCycle",
            "SacmEvidenceDigestMismatch",
        ],
        external_blocker_code: None,
        external_blocker: None,
    },
    MechanismSpec {
        id: "spdx_cyclonedx_inventories",
        tier: "P1",
        standard: "SPDX/CycloneDX inventories (local schema validation)",
        description: "Validates inventory format tag, component fields and uniqueness, dependency references, cycle freedom and content-bound component digests.",
        failure_codes: &[
            "InventoryFormatUnsupported",
            "InventorySchemaInvalid",
            "InventoryComponentDuplicate",
            "InventoryDependencyMissing",
            "InventoryArtifactDigestMismatch",
            "InventoryCycle",
        ],
        external_blocker_code: None,
        external_blocker: None,
    },
    MechanismSpec {
        id: "transparency_logs",
        tier: "P1",
        standard: "Transparency logs (declared checkpoint + inclusion proof)",
        description: "Verifies a checkpoint signature with declared fixture key and the Merkle inclusion proof against the checkpoint root and size.",
        failure_codes: &[
            "TransparencyLogCheckpointInvalid",
            "TransparencyLogSignatureInvalid",
            "TransparencyLogInclusionInvalid",
        ],
        external_blocker_code: Some("ExternalTransparencyLogUnavailable"),
        external_blocker: Some("No live transparency log/Rekor endpoint is configured; only a declared local signed checkpoint fixture is verified."),
    },
    MechanismSpec {
        id: "tuf",
        tier: "P1",
        standard: "TUF metadata (declared local root/targets)",
        description: "Validates TUF root/targets structure, expiry, rollback versions, role thresholds and target digest binding under declared keys.",
        failure_codes: &[
            "TufMetadataInvalid",
            "TufRoleSignatureInvalid",
            "TufThresholdNotMet",
            "TufExpired",
            "TufRollback",
            "TufTargetDigestMismatch",
        ],
        external_blocker_code: Some("ExternalTufRepositoryUnavailable"),
        external_blocker: Some("No live TUF repository/root-update server is configured; only declared local TUF metadata is verified."),
    },
    MechanismSpec {
        id: "rfc3161_timestamps",
        tier: "P1",
        standard: "RFC3161 timestamps (declared local token fixture)",
        description: "Validates timestamp token structure, message imprint, declared-key HMAC signature, TSA allow-list and freshness/age policy.",
        failure_codes: &[
            "TimestampMalformed",
            "TimestampImprintMismatch",
            "TimestampSignatureInvalid",
            "TimestampExpired",
            "TimestampNotYetValid",
            "TimestampPolicyViolation",
        ],
        external_blocker_code: Some("ExternalRfc3161TsaUnavailable"),
        external_blocker: Some("No live RFC3161 TSA endpoint or CMS trust chain is configured; only a declared local HMAC timestamp token fixture is verified."),
    },
];

pub fn mechanism_spec(id: &str) -> Option<&'static MechanismSpec> {
    MECHANISMS.iter().find(|spec| spec.id == id)
}

// ---------------------------------------------------------------------------
// Hex, string and ID helpers
// ---------------------------------------------------------------------------

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from_digit((byte >> 4) as u32, 16).unwrap_or('0'));
        out.push(char::from_digit((byte & 0xf) as u32, 16).unwrap_or('0'));
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(text.len() / 2);
    let digit = |b: u8| -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    };
    let mut i = 0;
    while i < bytes.len() {
        let hi = digit(bytes[i])?;
        let lo = digit(bytes[i + 1])?;
        out.push((hi << 4) | lo);
        i += 2;
    }
    Some(out)
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn require_digest(value: &str, code: &str, context: &str) -> Result<(), StackError> {
    if is_lower_hex64(value) {
        Ok(())
    } else {
        err(code, format!("{context} is not a lowercase SHA-256 digest"))
    }
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for index in 0..left.len() {
        diff |= left[index] ^ right[index];
    }
    diff == 0
}

fn as_obj<'a>(
    value: &'a Json,
    code: &str,
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, StackError> {
    value
        .as_obj()
        .ok_or_else(|| StackError::new(code, format!("{context} must be an object")))
}

fn field<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    code: &str,
    context: &str,
) -> Result<&'a Json, StackError> {
    map.get(key)
        .ok_or_else(|| StackError::new(code, format!("{context} missing field {key:?}")))
}

fn field_obj<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    code: &str,
    context: &str,
) -> Result<&'a BTreeMap<String, Json>, StackError> {
    as_obj(
        field(map, key, code, context)?,
        code,
        &format!("{context}.{key}"),
    )
}

fn field_str<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    code: &str,
    context: &str,
) -> Result<&'a str, StackError> {
    field(map, key, code, context)?.as_str().ok_or_else(|| {
        StackError::new(
            code.to_string(),
            format!("{context}.{key} must be a string"),
        )
    })
}

fn field_u64(
    map: &BTreeMap<String, Json>,
    key: &str,
    code: &str,
    context: &str,
) -> Result<u64, StackError> {
    field(map, key, code, context)?.as_u64().ok_or_else(|| {
        StackError::new(
            code.to_string(),
            format!("{context}.{key} must be an unsigned integer"),
        )
    })
}

fn field_arr<'a>(
    map: &'a BTreeMap<String, Json>,
    key: &str,
    code: &str,
    context: &str,
) -> Result<&'a [Json], StackError> {
    field(map, key, code, context)?.as_array().ok_or_else(|| {
        StackError::new(
            code.to_string(),
            format!("{context}.{key} must be an array"),
        )
    })
}

fn string_array(
    value: Option<&Json>,
    code: &str,
    context: &str,
) -> Result<BTreeSet<String>, StackError> {
    let Some(value) = value else {
        return Ok(BTreeSet::new());
    };
    let items = value
        .as_array()
        .ok_or_else(|| StackError::new(code, format!("{context} must be an array")))?;
    let mut out = BTreeSet::new();
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| StackError::new(code, format!("{context} entry must be a string")))?;
        out.insert(text.to_string());
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Policy
// ---------------------------------------------------------------------------

struct TrustedSigner {
    signer_id: String,
    key_id: String,
    issuer: String,
    subject: String,
    revoked: bool,
}

struct StackPolicy {
    policy_id: String,
    policy_version: u64,
    mode: String,
    now: u64,
    allowed_builders: BTreeSet<String>,
    allowed_build_types: BTreeSet<String>,
    trusted_signers: Vec<TrustedSigner>,
    trusted_tsas: BTreeSet<String>,
    max_timestamp_age: u64,
    timestamp_max_skew: u64,
    keys: BTreeMap<String, Vec<u8>>,
}

fn parse_policy(value: &Json) -> Result<StackPolicy, StackError> {
    let code = "StackPolicyInvalid";
    let map = as_obj(value, code, "policy")?;
    let schema = field_str(map, "schema", code, "policy")?;
    if schema != POLICY_SCHEMA {
        return err(code, "policy schema mismatch");
    }
    let policy_id = field_str(map, "policy_id", code, "policy")?.to_string();
    if policy_id.trim().is_empty() {
        return err(code, "policy_id must not be empty");
    }
    let policy_version = field_u64(map, "policy_version", code, "policy")?;
    let mode = field_str(map, "mode", code, "policy")?.to_string();
    if mode != MODE_DECLARED_LOCAL_FIXTURE && mode != MODE_LIVE_EXTERNAL_REQUIRED {
        return err(code, format!("unknown policy mode {mode:?}"));
    }
    let now = field_u64(map, "now", code, "policy")?;
    let allowed_builders = string_array(map.get("allowed_builders"), code, "allowed_builders")?;
    let allowed_build_types =
        string_array(map.get("allowed_build_types"), code, "allowed_build_types")?;
    let trusted_tsas = string_array(map.get("trusted_tsas"), code, "trusted_tsas")?;
    let max_timestamp_age = field_u64(map, "max_timestamp_age", code, "policy")?;
    let timestamp_max_skew = field_u64(map, "timestamp_max_skew", code, "policy")?;

    let mut keys = BTreeMap::new();
    for item in field_arr(map, "keys", code, "policy")? {
        let key = as_obj(item, code, "policy.keys[]")?;
        let key_id = field_str(key, "key_id", code, "policy.key")?.to_string();
        let key_hex = field_str(key, "key_hex", code, "policy.key")?;
        let bytes = hex_decode(key_hex)
            .ok_or_else(|| StackError::new(code, format!("key {key_id:?} has bad key_hex")))?;
        if key_id.trim().is_empty() || bytes.is_empty() {
            return err(code, "policy key must have non-empty id and bytes");
        }
        if keys.insert(key_id.clone(), bytes).is_some() {
            return err(code, format!("duplicate policy key {key_id:?}"));
        }
    }
    let mut trusted_signers = Vec::new();
    for item in field_arr(map, "trusted_signers", code, "policy")? {
        let signer = as_obj(item, code, "policy.trusted_signers[]")?;
        trusted_signers.push(TrustedSigner {
            signer_id: field_str(signer, "signer_id", code, "trusted_signer")?.to_string(),
            key_id: field_str(signer, "key_id", code, "trusted_signer")?.to_string(),
            issuer: field_str(signer, "issuer", code, "trusted_signer")?.to_string(),
            subject: field_str(signer, "subject", code, "trusted_signer")?.to_string(),
            revoked: field(signer, "revoked", code, "trusted_signer")?
                .as_bool()
                .ok_or_else(|| StackError::new(code, "trusted_signer.revoked must be boolean"))?,
        });
    }
    Ok(StackPolicy {
        policy_id,
        policy_version,
        mode,
        now,
        allowed_builders,
        allowed_build_types,
        trusted_signers,
        trusted_tsas,
        max_timestamp_age,
        timestamp_max_skew,
        keys,
    })
}

// ---------------------------------------------------------------------------
// Mechanism checks
// ---------------------------------------------------------------------------

fn check_slsa(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let code = "SlsaProvenanceMalformed";
    let map = as_obj(input, code, "slsa input")?;
    let definition = field_obj(map, "buildDefinition", code, "slsa")?;
    let build_type = field_str(definition, "buildType", code, "buildDefinition")?;
    if !policy.allowed_build_types.contains(build_type) {
        return err(
            "SlsaBuildTypeUnsupported",
            format!("build type {build_type:?} is not allowed"),
        );
    }
    let _external = field_obj(definition, "externalParameters", code, "buildDefinition")?;
    let dependencies = field_arr(definition, "resolvedDependencies", code, "buildDefinition")?;
    if dependencies.is_empty() {
        return err(code, "resolvedDependencies must not be empty");
    }
    for item in dependencies {
        let dep = as_obj(item, code, "resolvedDependencies[]")?;
        let uri = field_str(dep, "uri", code, "dependency")?;
        if uri.trim().is_empty() {
            return err(code, "dependency uri must not be empty");
        }
        let digest = field_obj(dep, "digest", code, "dependency")?;
        let sha = field_str(
            digest,
            "sha256",
            "SlsaDependencyDigestMismatch",
            "dependency.digest",
        )?;
        require_digest(sha, "SlsaDependencyDigestMismatch", "dependency sha256")?;
    }
    let run = field_obj(map, "runDetails", code, "slsa")?;
    let builder = field_obj(run, "builder", code, "runDetails")?;
    let builder_id = field_str(builder, "id", code, "builder")?;
    if !policy.allowed_builders.contains(builder_id) {
        return err(
            "SlsaBuilderUntrusted",
            format!("builder {builder_id:?} is not trusted"),
        );
    }
    let metadata = field_obj(run, "metadata", code, "runDetails")?;
    let invocation = field_str(metadata, "invocationId", code, "runDetails.metadata")?;
    if invocation.trim().is_empty() {
        return err(code, "invocationId must not be empty");
    }
    let subjects = field_arr(map, "subject", code, "slsa")?;
    if subjects.len() != 1 {
        return err(code, "subject must contain exactly one entry");
    }
    let subject = as_obj(&subjects[0], code, "subject")?;
    let name = field_str(subject, "name", code, "subject")?;
    let digest = field_obj(subject, "digest", code, "subject")?;
    let declared = field_str(
        digest,
        "sha256",
        "SlsaSubjectDigestMismatch",
        "subject.digest",
    )?;
    if !is_lower_hex64(declared) {
        return err(
            "SlsaSubjectDigestMismatch",
            "subject sha256 is not a lowercase digest",
        );
    }
    let bytes_hex = field_str(map, "artifact_bytes_hex", code, "slsa")?;
    let bytes = hex_decode(bytes_hex)
        .ok_or_else(|| StackError::new(code, "artifact_bytes_hex is not valid hex"))?;
    let computed = sha256::hex(&bytes);
    if computed != declared {
        return err(
            "SlsaSubjectDigestMismatch",
            "subject digest does not match artifact bytes",
        );
    }
    Ok(format!(
        "builder={builder_id} build_type={build_type} subject={name} sha256={computed}"
    ))
}

pub fn pki_signature_hex(key: &[u8], artifact_digest: &str) -> String {
    let message = format!("tekmerion.pki.v1\n{artifact_digest}");
    hmac_sha256_hex(key, message.as_bytes())
}

fn check_pki(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let code = "PkiSignatureInvalid";
    let map = as_obj(input, code, "pki input")?;
    let signer_id = field_str(map, "signer_id", "PkiSignerUntrusted", "pki")?;
    let identity = field_obj(map, "identity", code, "pki")?;
    let issuer = field_str(identity, "issuer", "PkiIdentityMismatch", "identity")?;
    let subject = field_str(identity, "subject", "PkiIdentityMismatch", "identity")?;
    let artifact_digest = field_str(map, "artifact_digest", code, "pki")?;
    require_digest(artifact_digest, code, "pki.artifact_digest")?;
    let signature = field_obj(map, "signature", code, "pki")?;
    let key_id = field_str(signature, "key_id", "PkiSignerUntrusted", "signature")?;
    let alg = field_str(signature, "alg", "PkiFixtureOnly", "signature")?;
    if alg != "hmac-sha256" {
        return err(
            "PkiFixtureOnly",
            format!("signature algorithm {alg:?} is not the declared HMAC fixture algorithm"),
        );
    }
    let value_hex = field_str(signature, "value_hex", code, "signature")?;
    let signer = policy
        .trusted_signers
        .iter()
        .find(|s| s.signer_id == signer_id)
        .ok_or_else(|| {
            StackError::new(
                "PkiSignerUntrusted",
                format!("signer {signer_id:?} is not trusted"),
            )
        })?;
    if signer.revoked {
        return err("PkiRevoked", format!("signer {signer_id:?} is revoked"));
    }
    if signer.key_id != key_id {
        return err(
            "PkiSignerUntrusted",
            "signature key does not match trusted signer key",
        );
    }
    if signer.issuer != issuer || signer.subject != subject {
        return err(
            "PkiIdentityMismatch",
            "signer identity does not match trusted identity",
        );
    }
    let key = policy.keys.get(&signer.key_id).ok_or_else(|| {
        StackError::new(
            "PkiSignerUntrusted",
            format!("signing key {:?} is not declared in policy", signer.key_id),
        )
    })?;
    let expected = hmac_sha256(
        key,
        format!("tekmerion.pki.v1\n{artifact_digest}").as_bytes(),
    );
    let provided = hex_decode(value_hex)
        .ok_or_else(|| StackError::new("PkiSignatureInvalid", "signature hex is malformed"))?;
    if !constant_time_eq(&provided, &expected) {
        return err("PkiSignatureInvalid", "fixture signature is invalid");
    }
    Ok(format!(
        "signer={signer_id} issuer={issuer} subject={subject} key_id={key_id} artifact_sha256={artifact_digest}"
    ))
}

fn check_reproducible(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let _ = policy;
    let structure = "ReproducibleBuildInputsInsufficient";
    let map = as_obj(input, structure, "reproducible input")?;
    let read_build = |name: &str| -> Result<(Vec<u8>, String, String, String, String), StackError> {
        let build = field_obj(map, name, structure, "reproducible")?;
        let bytes_hex = field_str(build, "output_bytes_hex", structure, name)?;
        let bytes = hex_decode(bytes_hex).ok_or_else(|| {
            StackError::new(structure, format!("{name}.output_bytes_hex is invalid"))
        })?;
        let declared = field_str(build, "output_sha256", structure, name)?.to_string();
        require_digest(&declared, structure, &format!("{name}.output_sha256"))?;
        let inputs_digest = field_str(build, "inputs_digest", structure, name)?.to_string();
        require_digest(&inputs_digest, structure, &format!("{name}.inputs_digest"))?;
        let toolchain = field_str(build, "toolchain", structure, name)?.to_string();
        let builder = field_str(build, "builder", structure, name)?.to_string();
        if toolchain.trim().is_empty() || builder.trim().is_empty() {
            return err(structure, format!("{name} metadata must not be empty"));
        }
        let computed = sha256::hex(&bytes);
        if computed != declared {
            return err(
                "ReproducibleBuildMetadataMismatch",
                format!("{name}.output_sha256 does not match its declared output bytes"),
            );
        }
        Ok((bytes, computed, inputs_digest, toolchain, builder))
    };
    let (bytes_a, sha_a, inputs_a, tool_a, builder_a) = read_build("build_a")?;
    let (bytes_b, sha_b, inputs_b, tool_b, builder_b) = read_build("build_b")?;
    if inputs_a != inputs_b || tool_a != tool_b || builder_a != builder_b {
        return err(
            "ReproducibleBuildMetadataMismatch",
            "build_a and build_b metadata differ",
        );
    }
    if bytes_a != bytes_b || sha_a != sha_b {
        return err(
            "ReproducibleBuildMismatch",
            "build_a and build_b output digests/bytes differ",
        );
    }
    Ok(format!(
        "outputs_identical=true sha256={sha_a} inputs_digest={inputs_a} toolchain={tool_a}"
    ))
}

// ---------------------------------------------------------------------------
// Merkle tree and proofs
// ---------------------------------------------------------------------------

pub fn merkle_leaf_hash(data: &[u8]) -> String {
    let mut buffer = b"tekmerion.merkle.leaf/v1\n".to_vec();
    buffer.extend_from_slice(data);
    sha256::hex(&buffer)
}

pub fn merkle_node_hash(left: &str, right: &str) -> String {
    sha256::hex(format!("tekmerion.merkle.node/v1\n{left}\n{right}").as_bytes())
}

pub fn dag_node_digest(id: &str, content: &str, dependencies: &[String]) -> String {
    sha256::hex(
        format!(
            "tekmerion.merkle.dag-node/v1\n{id}\n{content}\n{}",
            dependencies.join(",")
        )
        .as_bytes(),
    )
}

fn merkle_depth(leaf_count: usize) -> usize {
    let mut count = leaf_count;
    let mut depth = 0usize;
    while count > 1 {
        count = (count + 1) / 2;
        depth += 1;
    }
    depth
}

pub struct MerkleTree {
    levels: Vec<Vec<String>>,
}

impl MerkleTree {
    pub fn build(leaf_hashes: &[String]) -> Result<MerkleTree, StackError> {
        if leaf_hashes.is_empty() {
            return err(
                "MerkleStructureInvalid",
                "Merkle tree needs at least one leaf",
            );
        }
        for leaf in leaf_hashes {
            require_digest(leaf, "MerkleStructureInvalid", "leaf hash")?;
        }
        let mut levels = vec![leaf_hashes.to_vec()];
        loop {
            let current = levels.last().expect("non-empty levels");
            if current.len() <= 1 {
                break;
            }
            let mut next = Vec::with_capacity((current.len() + 1) / 2);
            let mut index = 0usize;
            while index < current.len() {
                let left = &current[index];
                let right = current.get(index + 1).unwrap_or(left);
                next.push(merkle_node_hash(left, right));
                index += 2;
            }
            levels.push(next);
        }
        Ok(MerkleTree { levels })
    }

    pub fn root(&self) -> &str {
        &self.levels.last().expect("levels")[0]
    }

    pub fn leaf_count(&self) -> usize {
        self.levels[0].len()
    }

    pub fn proof_entries(&self, index: usize) -> Result<Vec<(String, bool)>, StackError> {
        if index >= self.leaf_count() {
            return err("MerkleInclusionProofInvalid", "leaf index out of range");
        }
        let mut idx = index;
        let mut proof = Vec::new();
        for level_index in 0..self.levels.len().saturating_sub(1) {
            let level = &self.levels[level_index];
            let sibling_index = if idx % 2 == 0 { idx + 1 } else { idx - 1 };
            let sibling = level
                .get(sibling_index)
                .cloned()
                .unwrap_or_else(|| level[idx].clone());
            let sibling_on_left = idx % 2 == 1;
            proof.push((sibling, sibling_on_left));
            idx /= 2;
        }
        Ok(proof)
    }

    pub fn proof_json(&self, index: usize) -> Result<Vec<Json>, StackError> {
        Ok(self
            .proof_entries(index)?
            .into_iter()
            .map(|(sibling, sibling_on_left)| {
                Json::object([
                    ("sibling", Json::Str(sibling)),
                    (
                        "side",
                        Json::Str(if sibling_on_left { "left" } else { "right" }.to_string()),
                    ),
                ])
            })
            .collect())
    }
}

pub fn merkle_verify(
    root: &str,
    leaf_hash: &str,
    leaf_count: usize,
    index: usize,
    proof: &[(String, bool)],
) -> bool {
    if leaf_count == 0 || index >= leaf_count || !is_lower_hex64(root) || !is_lower_hex64(leaf_hash)
    {
        return false;
    }
    if proof.len() != merkle_depth(leaf_count) {
        return false;
    }
    let mut current = leaf_hash.to_string();
    for (sibling, sibling_on_left) in proof {
        if !is_lower_hex64(sibling) {
            return false;
        }
        current = if *sibling_on_left {
            merkle_node_hash(sibling, &current)
        } else {
            merkle_node_hash(&current, sibling)
        };
    }
    current == root
}

fn parse_merkle_proof(
    value: &Json,
    code: &str,
    context: &str,
) -> Result<Vec<(String, bool)>, StackError> {
    let entries = value
        .as_array()
        .ok_or_else(|| StackError::new(code, format!("{context} must be an array")))?;
    let mut proof = Vec::new();
    for entry in entries {
        let map = as_obj(entry, code, context)?;
        let sibling = field_str(map, "sibling", code, context)?.to_string();
        let side = field_str(map, "side", code, context)?;
        if !is_lower_hex64(&sibling) {
            return err(code, format!("{context} sibling is not a digest"));
        }
        let sibling_on_left = match side {
            "left" => true,
            "right" => false,
            _ => return err(code, format!("{context} side must be left or right")),
        };
        proof.push((sibling, sibling_on_left));
    }
    Ok(proof)
}

fn check_merkle(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let _ = policy;
    let structure = "MerkleStructureInvalid";
    let map = as_obj(input, structure, "merkle input")?;
    let leaves = field_arr(map, "leaves", structure, "merkle")?;
    if leaves.is_empty() {
        return err(structure, "leaves must not be empty");
    }
    let mut leaf_ids = BTreeMap::new();
    let mut leaf_hashes = Vec::new();
    for item in leaves {
        let leaf = as_obj(item, structure, "leaves[]")?;
        let id = field_str(leaf, "id", structure, "leaf")?.to_string();
        if id.trim().is_empty() || leaf_ids.contains_key(&id) {
            return err(structure, "leaf id is empty or duplicated");
        }
        let content = field_str(leaf, "content", structure, "leaf")?;
        if content.trim().is_empty() {
            return err(structure, "leaf content must not be empty");
        }
        let declared = field_str(leaf, "leaf_digest", "MerkleLeafDigestMismatch", "leaf")?;
        require_digest(declared, "MerkleLeafDigestMismatch", "leaf.leaf_digest")?;
        let computed = merkle_leaf_hash(content.as_bytes());
        if computed != declared {
            return err(
                "MerkleLeafDigestMismatch",
                format!("leaf {id} digest does not match its content"),
            );
        }
        let index = leaf_hashes.len();
        leaf_ids.insert(id, (index, computed.clone()));
        leaf_hashes.push(computed);
    }
    let tree = MerkleTree::build(&leaf_hashes)?;
    let expected_root = field_str(map, "expected_root", "MerkleRootMismatch", "merkle")?;
    require_digest(expected_root, "MerkleRootMismatch", "expected_root")?;
    if tree.root() != expected_root {
        return err(
            "MerkleRootMismatch",
            "computed Merkle root differs from expected_root",
        );
    }
    let inclusions = field_arr(map, "inclusion", "MerkleInclusionProofInvalid", "merkle")?;
    if inclusions.is_empty() {
        return err(
            "MerkleInclusionProofInvalid",
            "at least one inclusion proof is required",
        );
    }
    for item in inclusions {
        let inclusion = as_obj(item, "MerkleInclusionProofInvalid", "inclusion[]")?;
        let leaf_id = field_str(
            inclusion,
            "leaf_id",
            "MerkleInclusionProofInvalid",
            "inclusion",
        )?;
        let (expected_index, leaf_hash) = leaf_ids.get(leaf_id).ok_or_else(|| {
            StackError::new(
                "MerkleInclusionProofInvalid",
                format!("inclusion leaf {leaf_id:?} does not exist"),
            )
        })?;
        let index = field_u64(
            inclusion,
            "index",
            "MerkleInclusionProofInvalid",
            "inclusion",
        )? as usize;
        if index != *expected_index {
            return err(
                "MerkleInclusionProofInvalid",
                "inclusion index does not match leaf position",
            );
        }
        let proof_value = field(
            inclusion,
            "proof",
            "MerkleInclusionProofInvalid",
            "inclusion",
        )?;
        let proof = parse_merkle_proof(
            proof_value,
            "MerkleInclusionProofInvalid",
            "inclusion.proof",
        )?;
        if proof != tree.proof_entries(index)? {
            return err(
                "MerkleInclusionProofInvalid",
                "inclusion proof differs from the canonical tree proof",
            );
        }
        if !merkle_verify(expected_root, leaf_hash, leaf_hashes.len(), index, &proof) {
            return err(
                "MerkleInclusionProofInvalid",
                "inclusion proof does not verify against the root",
            );
        }
    }
    // Evidence DAG: parse, check references, cycle, then digest.
    let dag = field_arr(map, "dag", structure, "merkle")?;
    let mut dag_nodes: BTreeMap<String, (String, Vec<String>, String)> = BTreeMap::new();
    for item in dag {
        let node = as_obj(item, structure, "dag[]")?;
        let id = field_str(node, "id", structure, "dag node")?.to_string();
        if id.trim().is_empty() || dag_nodes.contains_key(&id) {
            return err(structure, "dag node id is empty or duplicated");
        }
        let content = field_str(node, "content", structure, "dag node")?.to_string();
        if content.trim().is_empty() {
            return err(structure, "dag node content must not be empty");
        }
        let deps_json = field_arr(node, "dependencies", structure, "dag node")?;
        let mut deps = Vec::new();
        for dep in deps_json {
            let dep_id = dep
                .as_str()
                .ok_or_else(|| StackError::new(structure, "dag dependency must be a string"))?
                .to_string();
            deps.push(dep_id);
        }
        let mut seen = BTreeSet::new();
        for dep in &deps {
            if !seen.insert(dep.clone()) {
                return err(structure, "duplicate dag dependency");
            }
        }
        let digest = field_str(node, "digest", "MerkleDagDigestMismatch", "dag node")?.to_string();
        require_digest(&digest, "MerkleDagDigestMismatch", "dag node digest")?;
        dag_nodes.insert(id, (content, deps, digest));
    }
    if dag.is_empty() {
        return err(structure, "dag must not be empty");
    }
    for (id, (_, deps, _)) in &dag_nodes {
        for dep in deps {
            if !dag_nodes.contains_key(dep) {
                return err(
                    "MerkleDagDependencyMissing",
                    format!("dag node {id:?} depends on missing node {dep:?}"),
                );
            }
        }
    }
    // Cycle detection via DFS colour marks.
    fn visit(
        id: &str,
        nodes: &BTreeMap<String, (String, Vec<String>, String)>,
        visiting: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> Result<(), StackError> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_string()) {
            return err("MerkleDagCycle", format!("dag cycle through {id:?}"));
        }
        if let Some((_, deps, _)) = nodes.get(id) {
            for dep in deps {
                visit(dep, nodes, visiting, done)?;
            }
        }
        visiting.remove(id);
        done.insert(id.to_string());
        Ok(())
    }
    let mut done = BTreeSet::new();
    for id in dag_nodes.keys() {
        let mut visiting = BTreeSet::new();
        visit(id, &dag_nodes, &mut visiting, &mut done)?;
    }
    for (id, (content, deps, declared)) in &dag_nodes {
        let mut sorted = deps.clone();
        sorted.sort();
        if sorted != *deps {
            return err(structure, "dag dependencies must be sorted");
        }
        let computed = dag_node_digest(id, content, deps);
        if computed != *declared {
            return err(
                "MerkleDagDigestMismatch",
                format!("dag node {id:?} digest does not match content/dependencies"),
            );
        }
    }
    Ok(format!(
        "root={} leaves={} inclusions={} dag_nodes={}",
        tree.root(),
        leaf_hashes.len(),
        inclusions.len(),
        dag_nodes.len()
    ))
}

pub fn simple_refl_certificate_text() -> String {
    let x = Term::var(8, "x").expect("valid variable");
    let eq = Term::eq(x.clone(), x).expect("valid equality");
    Certificate::new(0, vec![Step::refl(0, eq)], vec![])
        .expect("valid certificate")
        .render()
}

pub fn simple_refl_proposition() -> &'static str {
    "(eq bv8 (var bv8 x) (var bv8 x))"
}

fn forward_ref_certificate_text() -> &'static str {
    "tekmerion-native-cert v1\ntheorem 1\nstep 1 sym 2 (eq bv8 (var bv8 x) (var bv8 x))\nstep 2 refl - (eq bv8 (var bv8 x) (var bv8 x))\nend\n"
}

fn check_replay(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let _ = policy;
    let code = "ProofReplayRefused";
    let map = as_obj(input, code, "replay input")?;
    let cert_text = field_str(map, "certificate", code, "replay")?;
    let cert = Certificate::parse(cert_text)
        .map_err(|error| StackError::new("ProofReplayDecodeFailed", error.to_string()))?;
    let budget_map = field_obj(map, "budget", code, "replay")?;
    let budget = Budget {
        max_steps: field_u64(budget_map, "max_steps", code, "budget")? as usize,
        max_blob_bytes: field_u64(budget_map, "max_blob_bytes", code, "budget")? as usize,
        max_lrat_lines: field_u64(budget_map, "max_lrat_lines", code, "budget")? as usize,
    };
    match evaluate_certificate(&cert, &budget) {
        Outcome::Accepted {
            theorem_digest,
            proposition,
        } => {
            if let Some(expected) = map.get("expected_proposition") {
                if !expected.is_null() {
                    let expected = expected.as_str().ok_or_else(|| {
                        StackError::new(code, "expected_proposition must be string or null")
                    })?;
                    if expected != proposition {
                        return err(
                            "ProofReplayTheoremMismatch",
                            "replayed proposition differs from expected_proposition",
                        );
                    }
                }
            }
            Ok(format!(
                "theorem_digest={} proposition={}",
                theorem_digest.hex(),
                proposition
            ))
        }
        Outcome::BudgetExhausted {
            spent,
            limit,
            resource,
        } => err(
            "ProofReplayBudgetExhausted",
            format!("budget exhausted resource={resource} spent={spent} limit={limit}"),
        ),
        Outcome::Invalid { reason }
        | Outcome::Unsupported { reason }
        | Outcome::IntegrityFailure { reason }
        | Outcome::InternalFailure { reason } => err("ProofReplayRefused", reason),
    }
}

fn check_sacm(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let _ = policy;
    let structure = "SacmStructureInvalid";
    let map = as_obj(input, structure, "sacm input")?;
    let evidence_items = field_arr(map, "evidence", structure, "sacm")?;
    let mut evidence = BTreeMap::new();
    for item in evidence_items {
        let ev = as_obj(item, structure, "evidence[]")?;
        let id = field_str(ev, "id", structure, "evidence")?.to_string();
        if id.trim().is_empty() || evidence.contains_key(&id) {
            return err(structure, "evidence id is empty or duplicated");
        }
        let digest = field_str(ev, "digest", "SacmEvidenceDigestMismatch", "evidence")?.to_string();
        require_digest(&digest, "SacmEvidenceDigestMismatch", "evidence.digest")?;
        evidence.insert(id, digest);
    }
    let claims = field_arr(map, "claims", structure, "sacm")?;
    if claims.is_empty() {
        return err(structure, "claims must not be empty");
    }
    let mut claim_map: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    let mut claim_list = Vec::new();
    for item in claims {
        let claim = as_obj(item, structure, "claims[]")?;
        let id = field_str(claim, "id", structure, "claim")?.to_string();
        if id.trim().is_empty() || claim_map.contains_key(&id) {
            return err(structure, "claim id is empty or duplicated");
        }
        let statement = field_str(claim, "statement", structure, "claim")?;
        if statement.trim().is_empty() {
            return err(structure, "claim statement must not be empty");
        }
        let evidence_id = field_str(claim, "evidence_id", structure, "claim")?;
        let evidence_digest = field_str(
            claim,
            "evidence_digest",
            "SacmEvidenceDigestMismatch",
            "claim",
        )?;
        let supported_by = field_arr(claim, "supported_by", structure, "claim")?;
        let mut support = Vec::new();
        for dep in supported_by {
            let dep = dep
                .as_str()
                .ok_or_else(|| StackError::new(structure, "supported_by must be strings"))?;
            support.push(dep.to_string());
        }
        claim_list.push((
            id.clone(),
            evidence_id.to_string(),
            evidence_digest.to_string(),
        ));
        claim_map.insert(id, (evidence_id.to_string(), support));
    }
    for (id, evidence_id, evidence_digest) in &claim_list {
        let ev_digest = evidence.get(evidence_id).ok_or_else(|| {
            StackError::new(
                "SacmDanglingReference",
                format!("claim {id:?} references missing evidence {evidence_id:?}"),
            )
        })?;
        if ev_digest != evidence_digest {
            return err(
                "SacmEvidenceDigestMismatch",
                format!("claim {id:?} evidence digest differs from evidence record"),
            );
        }
        let (_, support) = claim_map.get(id).expect("claim exists");
        for dep in support {
            if !claim_map.contains_key(dep) {
                return err(
                    "SacmDanglingReference",
                    format!("claim {id:?} supported_by missing claim {dep:?}"),
                );
            }
        }
    }
    fn visit(
        id: &str,
        claims: &BTreeMap<String, (String, Vec<String>)>,
        visiting: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> Result<(), StackError> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_string()) {
            return err("SacmCycle", format!("SACM support cycle through {id:?}"));
        }
        if let Some((_, support)) = claims.get(id) {
            for dep in support {
                visit(dep, claims, visiting, done)?;
            }
        }
        visiting.remove(id);
        done.insert(id.to_string());
        Ok(())
    }
    let mut done = BTreeSet::new();
    for id in claim_map.keys() {
        let mut visiting = BTreeSet::new();
        visit(id, &claim_map, &mut visiting, &mut done)?;
    }
    Ok(format!(
        "claims={} evidence={} acyclic=true",
        claim_map.len(),
        evidence.len()
    ))
}

fn check_inventory(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let _ = policy;
    let structure = "InventorySchemaInvalid";
    let map = as_obj(input, structure, "inventory input")?;
    let format = field_str(map, "format", "InventoryFormatUnsupported", "inventory")?;
    if format != "spdx-json" && format != "cyclonedx-json" {
        return err(
            "InventoryFormatUnsupported",
            format!("inventory format {format:?} is not spdx-json or cyclonedx-json"),
        );
    }
    let components = field_arr(map, "components", structure, "inventory")?;
    if components.is_empty() {
        return err(structure, "components must not be empty");
    }
    let mut ids = BTreeSet::new();
    for item in components {
        let component = as_obj(item, structure, "component")?;
        let id = field_str(component, "id", structure, "component")?;
        if id.trim().is_empty() {
            return err(structure, "component id must not be empty");
        }
        if !ids.insert(id.to_string()) {
            return err(
                "InventoryComponentDuplicate",
                format!("duplicate component id {id:?}"),
            );
        }
        let name = field_str(component, "name", structure, "component")?;
        let version = field_str(component, "version", structure, "component")?;
        let purl = field_str(component, "purl", structure, "component")?;
        if name.trim().is_empty() || version.trim().is_empty() || purl.trim().is_empty() {
            return err(structure, "component name/version/purl must not be empty");
        }
        let content = field_str(component, "content", structure, "component")?;
        let digest = field_str(component, "digest", structure, "component")?;
        require_digest(digest, structure, "component.digest")?;
        let computed = sha256::hex(content.as_bytes());
        if computed != digest {
            return err(
                "InventoryArtifactDigestMismatch",
                format!("component {id:?} digest does not match its content"),
            );
        }
    }
    let root = field_str(map, "root_component", structure, "inventory")?;
    if !ids.contains(root) {
        return err(structure, "root_component does not name a component");
    }
    let dependencies = field_arr(map, "dependencies", structure, "inventory")?;
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for item in dependencies {
        let dep = as_obj(item, structure, "dependency")?;
        let from = field_str(dep, "from", structure, "dependency")?;
        let to = field_str(dep, "to", structure, "dependency")?;
        if !ids.contains(from) || !ids.contains(to) {
            return err(
                "InventoryDependencyMissing",
                format!("dependency {from:?} -> {to:?} references a missing component"),
            );
        }
        edges
            .entry(from.to_string())
            .or_default()
            .push(to.to_string());
    }
    fn visit(
        id: &str,
        edges: &BTreeMap<String, Vec<String>>,
        visiting: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> Result<(), StackError> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_string()) {
            return err(
                "InventoryCycle",
                format!("inventory dependency cycle through {id:?}"),
            );
        }
        if let Some(targets) = edges.get(id) {
            for target in targets {
                visit(target, edges, visiting, done)?;
            }
        }
        visiting.remove(id);
        done.insert(id.to_string());
        Ok(())
    }
    let mut done = BTreeSet::new();
    for id in ids.iter() {
        let mut visiting = BTreeSet::new();
        visit(id, &edges, &mut visiting, &mut done)?;
    }
    Ok(format!(
        "format={format} components={} dependencies={} root={root}",
        ids.len(),
        dependencies.len()
    ))
}

// ---------------------------------------------------------------------------
// Transparency, TUF and timestamp fixtures and checks
// ---------------------------------------------------------------------------

fn parse_proof_entries_from(value: &Json) -> Result<Vec<(String, bool)>, StackError> {
    parse_merkle_proof(value, "TransparencyLogInclusionInvalid", "inclusion.proof")
}

fn transparency_checkpoint_input(origin: &str, root: &str, log_size: u64) -> Vec<u8> {
    format!("tekmerion.transparency.checkpoint/v1\n{origin}\n{log_size}\n{root}").into_bytes()
}

fn transparency_signature_hex(key: &[u8], origin: &str, root: &str, log_size: u64) -> String {
    hmac_sha256_hex(key, &transparency_checkpoint_input(origin, root, log_size))
}

fn check_transparency(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let code = "TransparencyLogCheckpointInvalid";
    let map = as_obj(input, code, "transparency input")?;
    let log_id = field_str(map, "log_id", code, "transparency")?;
    if log_id.trim().is_empty() {
        return err(code, "log_id must not be empty");
    }
    let checkpoint = field_obj(map, "checkpoint", code, "transparency")?;
    let origin = field_str(checkpoint, "origin", code, "checkpoint")?;
    let log_size = field_u64(checkpoint, "log_size", code, "checkpoint")?;
    if log_size == 0 {
        return err(code, "log_size must be at least 1");
    }
    let root = field_str(checkpoint, "root_hash", code, "checkpoint")?;
    require_digest(root, code, "checkpoint.root_hash")?;
    let signature = field_obj(checkpoint, "signature", code, "checkpoint")?;
    let key_id = field_str(
        signature,
        "key_id",
        "TransparencyLogSignatureInvalid",
        "signature",
    )?;
    let value_hex = field_str(
        signature,
        "value_hex",
        "TransparencyLogSignatureInvalid",
        "signature",
    )?;
    let key = policy.keys.get(key_id).ok_or_else(|| {
        StackError::new(
            "TransparencyLogSignatureInvalid",
            format!("checkpoint key {key_id:?} is not declared in policy"),
        )
    })?;
    let expected = hmac_sha256(key, &transparency_checkpoint_input(origin, root, log_size));
    let provided = hex_decode(value_hex).ok_or_else(|| {
        StackError::new(
            "TransparencyLogSignatureInvalid",
            "checkpoint signature hex is malformed",
        )
    })?;
    if !constant_time_eq(&provided, &expected) {
        return err(
            "TransparencyLogSignatureInvalid",
            "checkpoint signature is invalid",
        );
    }
    let inclusion = field_obj(
        map,
        "inclusion",
        "TransparencyLogInclusionInvalid",
        "transparency",
    )?;
    let leaf_hash = field_str(
        inclusion,
        "leaf_hash",
        "TransparencyLogInclusionInvalid",
        "inclusion",
    )?;
    if !is_lower_hex64(leaf_hash) {
        return err(
            "TransparencyLogInclusionInvalid",
            "leaf_hash is not a lowercase digest",
        );
    }
    let index = field_u64(
        inclusion,
        "index",
        "TransparencyLogInclusionInvalid",
        "inclusion",
    )? as usize;
    let proof_value = field(
        inclusion,
        "proof",
        "TransparencyLogInclusionInvalid",
        "inclusion",
    )?;
    let proof = parse_proof_entries_from(proof_value)?;
    if !merkle_verify(root, leaf_hash, log_size as usize, index, &proof) {
        return err(
            "TransparencyLogInclusionInvalid",
            "inclusion proof does not verify against checkpoint root",
        );
    }
    Ok(format!(
        "log_id={log_id} size={log_size} root={root} index={index}"
    ))
}

fn tuf_signing_bytes(metadata_without_signatures: &Json) -> Vec<u8> {
    let mut body = metadata_without_signatures.clone();
    if let Some(map) = body.as_obj_mut() {
        map.remove("signatures");
    }
    json::encode(&body).into_bytes()
}

fn tuf_signature_entry(key_id: &str, key: &[u8], metadata_body: &Json) -> Json {
    let sig = hmac_sha256_hex(key, &tuf_signing_bytes(metadata_body));
    Json::object([
        ("key_id", Json::Str(key_id.to_string())),
        ("sig_hex", Json::Str(sig)),
    ])
}

fn tuf_signed_metadata(mut body: Json, signatures: Vec<Json>) -> Json {
    if let Some(map) = body.as_obj_mut() {
        map.insert("signatures".to_string(), Json::Arr(signatures));
    }
    body
}

fn parse_role_rule(
    root_map: &BTreeMap<String, Json>,
    role: &str,
) -> Result<(Vec<String>, u64), StackError> {
    let roles = field_obj(root_map, "roles", "TufMetadataInvalid", "root")?;
    let rule = field_obj(roles, role, "TufMetadataInvalid", "root.roles")?;
    let key_ids = field_arr(rule, "keyids", "TufMetadataInvalid", "role")?;
    let mut keys = Vec::new();
    for key in key_ids {
        keys.push(
            key.as_str()
                .ok_or_else(|| StackError::new("TufMetadataInvalid", "role keyid must be string"))?
                .to_string(),
        );
    }
    if keys.is_empty() {
        return err("TufMetadataInvalid", "role keyids must not be empty");
    }
    let threshold = field_u64(rule, "threshold", "TufMetadataInvalid", "role")?;
    if threshold == 0 {
        return err("TufMetadataInvalid", "role threshold must be positive");
    }
    Ok((keys, threshold))
}

fn verify_tuf_role(
    policy: &StackPolicy,
    metadata: &Json,
    allowed_keys: &[String],
    threshold: u64,
    context: &str,
) -> Result<(), StackError> {
    let map = as_obj(metadata, "TufMetadataInvalid", context)?;
    let signatures = field_arr(map, "signatures", "TufMetadataInvalid", context)?;
    let body_bytes = tuf_signing_bytes(metadata);
    let mut valid_keys = BTreeSet::new();
    for item in signatures {
        let sig = as_obj(item, "TufMetadataInvalid", context)?;
        let key_id = field_str(sig, "key_id", "TufRoleSignatureInvalid", context)?;
        if !allowed_keys.iter().any(|allowed| allowed == key_id) {
            return err(
                "TufRoleSignatureInvalid",
                format!("{context} signature key {key_id:?} is not allowed for this role"),
            );
        }
        let key = policy.keys.get(key_id).ok_or_else(|| {
            StackError::new(
                "TufRoleSignatureInvalid",
                format!("{context} key {key_id:?} is not declared in policy"),
            )
        })?;
        let sig_hex = field_str(sig, "sig_hex", "TufRoleSignatureInvalid", context)?;
        let provided = hex_decode(sig_hex).ok_or_else(|| {
            StackError::new(
                "TufRoleSignatureInvalid",
                format!("{context} signature hex malformed"),
            )
        })?;
        let expected = hmac_sha256(key, &body_bytes);
        if !constant_time_eq(&provided, &expected) {
            return err(
                "TufRoleSignatureInvalid",
                format!("{context} signature for key {key_id:?} is invalid"),
            );
        }
        valid_keys.insert(key_id.to_string());
    }
    if (valid_keys.len() as u64) < threshold {
        return err(
            "TufThresholdNotMet",
            format!(
                "{context} threshold {threshold} not met (valid signatures {})",
                valid_keys.len()
            ),
        );
    }
    Ok(())
}

fn check_tuf(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let code = "TufMetadataInvalid";
    let map = as_obj(input, code, "tuf input")?;
    let root = field_obj(map, "root", code, "tuf")?;
    let targets = field_obj(map, "targets", code, "tuf")?;
    if field_str(root, "role", code, "root")? != "root" {
        return err(code, "root metadata role must be root");
    }
    if field_str(targets, "role", code, "targets")? != "targets" {
        return err(code, "targets metadata role must be targets");
    }
    let root_version = field_u64(root, "version", code, "root")?;
    let targets_version = field_u64(targets, "version", code, "targets")?;
    if root_version == 0 || targets_version == 0 {
        return err(code, "TUF metadata versions must be positive");
    }
    let root_expires = field_u64(root, "expires_unix", code, "root")?;
    let targets_expires = field_u64(targets, "expires_unix", code, "targets")?;
    if root_expires <= policy.now || targets_expires <= policy.now {
        return err("TufExpired", "root or targets metadata is expired");
    }
    let previous_root = map
        .get("previous")
        .and_then(|prev| prev.get_u64("root"))
        .unwrap_or(0);
    let previous_targets = map
        .get("previous")
        .and_then(|prev| prev.get_u64("targets"))
        .unwrap_or(0);
    if root_version <= previous_root || targets_version <= previous_targets {
        return err(
            "TufRollback",
            "metadata version is not greater than previous version",
        );
    }
    let (root_keys, root_threshold) = parse_role_rule(root, "root")?;
    let (targets_keys, targets_threshold) = parse_role_rule(root, "targets")?;
    verify_tuf_role(
        policy,
        map.get("root").expect("root exists"),
        &root_keys,
        root_threshold,
        "root",
    )?;
    verify_tuf_role(
        policy,
        map.get("targets").expect("targets exists"),
        &targets_keys,
        targets_threshold,
        "targets",
    )?;
    let targets_list = field_arr(targets, "targets", code, "targets")?;
    if targets_list.is_empty() {
        return err(code, "targets metadata must declare at least one target");
    }
    let mut target_digests = BTreeMap::new();
    for item in targets_list {
        let target = as_obj(item, code, "target")?;
        let name = field_str(target, "name", code, "target")?;
        if name.trim().is_empty() || target_digests.contains_key(name) {
            return err(code, "target name empty or duplicated");
        }
        let sha256_hex = field_str(target, "sha256", "TufTargetDigestMismatch", "target")?;
        require_digest(sha256_hex, "TufTargetDigestMismatch", "target.sha256")?;
        target_digests.insert(name.to_string(), sha256_hex.to_string());
    }
    let artifact = field_obj(map, "artifact", "TufTargetDigestMismatch", "tuf")?;
    let artifact_name = field_str(artifact, "name", "TufTargetDigestMismatch", "artifact")?;
    let artifact_sha = field_str(artifact, "sha256", "TufTargetDigestMismatch", "artifact")?;
    let expected = target_digests.get(artifact_name).ok_or_else(|| {
        StackError::new(
            "TufTargetDigestMismatch",
            format!("artifact {artifact_name:?} is not declared in targets"),
        )
    })?;
    if expected != artifact_sha {
        return err(
            "TufTargetDigestMismatch",
            "artifact digest differs from TUF targets digest",
        );
    }
    Ok(format!(
        "root_version={root_version} targets_version={targets_version} targets={} artifact={artifact_name} sha256={artifact_sha}",
        target_digests.len()
    ))
}

fn timestamp_signing_input(token_body: &Json) -> Vec<u8> {
    let mut out = b"tekmerion.timestamp.v1\n".to_vec();
    out.extend_from_slice(json::encode(token_body).as_bytes());
    out
}

fn timestamp_signed_token(mut body: Json, key_id: &str, key: &[u8]) -> Json {
    let signature = hmac_sha256_hex(key, &timestamp_signing_input(&body));
    if let Some(map) = body.as_obj_mut() {
        map.insert(
            "signature".to_string(),
            Json::object([
                ("key_id", Json::Str(key_id.to_string())),
                ("value_hex", Json::Str(signature)),
            ]),
        );
    }
    body
}

fn check_timestamp(policy: &StackPolicy, input: &Json) -> Result<String, StackError> {
    let code = "TimestampMalformed";
    let map = as_obj(input, code, "timestamp input")?;
    let artifact_sha = field_str(
        map,
        "artifact_sha256",
        "TimestampImprintMismatch",
        "timestamp",
    )?;
    require_digest(artifact_sha, "TimestampImprintMismatch", "artifact_sha256")?;
    let token = field_obj(map, "token", code, "timestamp")?;
    let imprint = field_obj(token, "message_imprint", code, "token")?;
    let alg = field_str(imprint, "alg", code, "message_imprint")?;
    if alg != "sha256" {
        return err(code, "timestamp imprint alg must be sha256");
    }
    let digest = field_str(
        imprint,
        "digest",
        "TimestampImprintMismatch",
        "message_imprint",
    )?;
    if !is_lower_hex64(digest) {
        return err(
            "TimestampImprintMismatch",
            "timestamp imprint digest is not lowercase hex64",
        );
    }
    if digest != artifact_sha {
        return err(
            "TimestampImprintMismatch",
            "timestamp message imprint differs from artifact_sha256",
        );
    }
    let gen_time = field_u64(token, "gen_time_unix", code, "token")?;
    let serial = field_str(token, "serial", code, "token")?;
    if serial.trim().is_empty() {
        return err(code, "timestamp serial must not be empty");
    }
    let tsa_id = field_str(token, "tsa_id", code, "token")?;
    if !policy.trusted_tsas.contains(tsa_id) {
        return err(
            "TimestampPolicyViolation",
            format!("TSA {tsa_id:?} is not trusted by policy"),
        );
    }
    let signature = field_obj(token, "signature", "TimestampSignatureInvalid", "token")?;
    let key_id = field_str(
        signature,
        "key_id",
        "TimestampSignatureInvalid",
        "signature",
    )?;
    let value_hex = field_str(
        signature,
        "value_hex",
        "TimestampSignatureInvalid",
        "signature",
    )?;
    let key = policy.keys.get(key_id).ok_or_else(|| {
        StackError::new(
            "TimestampSignatureInvalid",
            format!("timestamp key {key_id:?} is not declared in policy"),
        )
    })?;
    let body = {
        let mut body_map = token.clone();
        body_map.remove("signature");
        Json::Obj(body_map)
    };
    let expected = hmac_sha256(key, &timestamp_signing_input(&body));
    let provided = hex_decode(value_hex).ok_or_else(|| {
        StackError::new(
            "TimestampSignatureInvalid",
            "timestamp signature hex is malformed",
        )
    })?;
    if !constant_time_eq(&provided, &expected) {
        return err(
            "TimestampSignatureInvalid",
            "timestamp fixture signature is invalid",
        );
    }
    if gen_time > policy.now.saturating_add(policy.timestamp_max_skew) {
        return err("TimestampNotYetValid", "timestamp genTime is in the future");
    }
    let age = policy.now.saturating_sub(gen_time);
    if age > policy.max_timestamp_age {
        return err(
            "TimestampExpired",
            format!(
                "timestamp age {age} exceeds max_timestamp_age {}",
                policy.max_timestamp_age
            ),
        );
    }
    Ok(format!(
        "tsa_id={tsa_id} gen_time_unix={gen_time} age={age} imprint={digest}"
    ))
}

fn evaluate_mechanism(
    spec: &MechanismSpec,
    policy: &StackPolicy,
    input: &Json,
) -> Result<String, StackError> {
    match spec.id {
        "slsa_build_provenance" => check_slsa(policy, input),
        "sigstore_private_pki_identity" => check_pki(policy, input),
        "reproducible_builds" => check_reproducible(policy, input),
        "merkle_evidence_dag" => check_merkle(policy, input),
        "independent_proof_replay" => check_replay(policy, input),
        "sacm" => check_sacm(policy, input),
        "spdx_cyclonedx_inventories" => check_inventory(policy, input),
        "transparency_logs" => check_transparency(policy, input),
        "tuf" => check_tuf(policy, input),
        "rfc3161_timestamps" => check_timestamp(policy, input),
        other => err("UnknownMechanism", format!("unknown mechanism {other:?}")),
    }
}

pub fn evaluate_stack(policy_json: &Json, inputs: &Json) -> Result<Json, StackError> {
    let policy = parse_policy(policy_json)?;
    let input_map = inputs
        .as_obj()
        .ok_or_else(|| StackError::new("StackInputInvalid", "stack inputs must be an object"))?;
    let mut participants = Vec::new();
    let mut failure_codes = Vec::new();
    let mut all_accepted = true;
    for spec in MECHANISMS {
        let input = input_map.get(spec.id).unwrap_or(&Json::Null);
        let (outcome, failure_code, detail, blocker) = if policy.mode == MODE_LIVE_EXTERNAL_REQUIRED
        {
            if let (Some(blocker_code), Some(blocker_text)) =
                (spec.external_blocker_code, spec.external_blocker)
            {
                (
                    "blocked",
                    Some(blocker_code.to_string()),
                    blocker_text.to_string(),
                    Some(blocker_text.to_string()),
                )
            } else {
                match evaluate_mechanism(spec, &policy, input) {
                    Ok(detail) => ("accepted", None, detail, None),
                    Err(error) => ("refused", Some(error.code), error.message, None),
                }
            }
        } else {
            match evaluate_mechanism(spec, &policy, input) {
                Ok(detail) => ("accepted", None, detail, None),
                Err(error) => ("refused", Some(error.code), error.message, None),
            }
        };
        if outcome != "accepted" {
            all_accepted = false;
            if let Some(code) = &failure_code {
                failure_codes.push(Json::Str(code.clone()));
            }
        }
        participants.push(Json::object([
            ("mechanism", Json::Str(spec.id.to_string())),
            ("tier", Json::Str(spec.tier.to_string())),
            ("standard", Json::Str(spec.standard.to_string())),
            ("required", Json::Bool(true)),
            ("outcome", Json::Str(outcome.to_string())),
            (
                "failure_code",
                failure_code.map(Json::Str).unwrap_or(Json::Null),
            ),
            ("detail", Json::Str(detail)),
            (
                "external_blocker",
                blocker.map(Json::Str).unwrap_or(Json::Null),
            ),
        ]));
    }
    Ok(Json::object([
        ("schema", Json::Str(VERDICT_SCHEMA.to_string())),
        ("policy_id", Json::Str(policy.policy_id.clone())),
        ("policy_version", Json::UInt(policy.policy_version)),
        ("mode", Json::Str(policy.mode.clone())),
        (
            "policy_digest",
            Json::Str(sha256::hex(json::encode(policy_json).as_bytes())),
        ),
        (
            "inputs_digest",
            Json::Str(sha256::hex(json::encode(inputs).as_bytes())),
        ),
        ("accepted", Json::Bool(all_accepted)),
        ("participant_count", Json::UInt(participants.len() as u64)),
        ("participants", Json::Arr(participants)),
        ("failure_codes", Json::Arr(failure_codes)),
    ]))
}

// ---------------------------------------------------------------------------
// Fixtures and report
// ---------------------------------------------------------------------------

pub fn fixture_policy() -> Json {
    let keys = [
        ("pki-key-1", b"tekmerion-pki-fixture-key/v1".as_slice()),
        (
            "log-key-1",
            b"tekmerion-transparency-fixture-key/v1".as_slice(),
        ),
        ("tuf-key-1", b"tekmerion-tuf-fixture-key/v1".as_slice()),
        ("tsa-key-1", b"tekmerion-tsa-fixture-key/v1".as_slice()),
    ];
    let key_entries: Vec<Json> = keys
        .iter()
        .map(|(id, bytes)| {
            Json::object([
                ("key_id", Json::Str((*id).to_string())),
                ("key_hex", Json::Str(hex_encode(bytes))),
            ])
        })
        .collect();
    Json::object([
        ("schema", Json::Str(POLICY_SCHEMA.to_string())),
        (
            "policy_id",
            Json::Str("fixture-assurance-stack-policy".to_string()),
        ),
        ("policy_version", Json::UInt(1)),
        ("mode", Json::Str(MODE_DECLARED_LOCAL_FIXTURE.to_string())),
        ("now", Json::UInt(FIXTURE_NOW)),
        (
            "allowed_builders",
            Json::Arr(vec![Json::Str(
                "https://tekmerion.dev/builders/local-fixture".to_string(),
            )]),
        ),
        (
            "allowed_build_types",
            Json::Arr(vec![Json::Str(
                "https://tekmerion.dev/build-types/local-fixture/v1".to_string(),
            )]),
        ),
        (
            "trusted_signers",
            Json::Arr(vec![Json::object([
                ("signer_id", Json::Str("fixture-signer".to_string())),
                ("key_id", Json::Str("pki-key-1".to_string())),
                ("issuer", Json::Str("tekmerion-fixture".to_string())),
                ("subject", Json::Str("signer@example.test".to_string())),
                ("revoked", Json::Bool(false)),
            ])]),
        ),
        (
            "trusted_tsas",
            Json::Arr(vec![Json::Str(
                "https://tekmerion.dev/tsa/fixture".to_string(),
            )]),
        ),
        ("max_timestamp_age", Json::UInt(3600)),
        ("timestamp_max_skew", Json::UInt(60)),
        ("keys", Json::Arr(key_entries)),
    ])
}

fn fixture_slsa_input() -> Json {
    let artifact = b"slsa-fixture-artifact";
    let artifact_sha = sha256::hex(artifact);
    let dep_sha = sha256::hex(b"fixture-dependency-content");
    Json::object([
        (
            "buildDefinition",
            Json::object([
                (
                    "buildType",
                    Json::Str("https://tekmerion.dev/build-types/local-fixture/v1".to_string()),
                ),
                (
                    "externalParameters",
                    Json::object([
                        ("source", Json::Str("fixture-repo".to_string())),
                        (
                            "commit",
                            Json::Str("0123456789abcdef0123456789abcdef01234567".to_string()),
                        ),
                    ]),
                ),
                (
                    "resolvedDependencies",
                    Json::Arr(vec![Json::object([
                        ("uri", Json::Str("pkg:generic/fixture-dep@1.0".to_string())),
                        ("digest", Json::object([("sha256", Json::Str(dep_sha))])),
                    ])]),
                ),
            ]),
        ),
        (
            "runDetails",
            Json::object([
                (
                    "builder",
                    Json::object([(
                        "id",
                        Json::Str("https://tekmerion.dev/builders/local-fixture".to_string()),
                    )]),
                ),
                (
                    "metadata",
                    Json::object([
                        (
                            "invocationId",
                            Json::Str("fixture-invocation-1".to_string()),
                        ),
                        ("finishedOn", Json::Str("2026-12-22T00:00:00Z".to_string())),
                    ]),
                ),
            ]),
        ),
        (
            "subject",
            Json::Arr(vec![Json::object([
                ("name", Json::Str("fixture-artifact.bin".to_string())),
                (
                    "digest",
                    Json::object([("sha256", Json::Str(artifact_sha))]),
                ),
            ])]),
        ),
        ("artifact_bytes_hex", Json::Str(hex_encode(artifact))),
    ])
}

fn fixture_pki_input(policy: &StackPolicy) -> Json {
    let artifact_digest = sha256::hex(b"pki-fixture-artifact");
    let key = policy.keys.get("pki-key-1").expect("pki fixture key");
    Json::object([
        ("signer_id", Json::Str("fixture-signer".to_string())),
        (
            "identity",
            Json::object([
                ("issuer", Json::Str("tekmerion-fixture".to_string())),
                ("subject", Json::Str("signer@example.test".to_string())),
            ]),
        ),
        ("artifact_digest", Json::Str(artifact_digest.clone())),
        (
            "signature",
            Json::object([
                ("key_id", Json::Str("pki-key-1".to_string())),
                ("alg", Json::Str("hmac-sha256".to_string())),
                (
                    "value_hex",
                    Json::Str(pki_signature_hex(key, &artifact_digest)),
                ),
            ]),
        ),
    ])
}

fn fixture_reproducible_input() -> Json {
    let output = b"reproducible-fixture-output";
    let digest = sha256::hex(output);
    let inputs_digest = sha256::hex(b"reproducible-fixture-inputs");
    let build = |name: &str| {
        Json::object([
            ("output_bytes_hex", Json::Str(hex_encode(output))),
            ("output_sha256", Json::Str(digest.clone())),
            ("inputs_digest", Json::Str(inputs_digest.clone())),
            ("toolchain", Json::Str("rustc-fixture-0".to_string())),
            ("builder", Json::Str(name.to_string())),
        ])
    };
    Json::object([
        ("build_a", build("fixture-builder")),
        ("build_b", build("fixture-builder")),
    ])
}

fn fixture_merkle_input() -> Result<Json, StackError> {
    let leaf_specs = [
        ("ev1", "evidence one"),
        ("ev2", "evidence two"),
        ("ev3", "evidence three"),
    ];
    let mut leaves = Vec::new();
    let mut hashes = Vec::new();
    for (id, content) in leaf_specs {
        let digest = merkle_leaf_hash(content.as_bytes());
        leaves.push(Json::object([
            ("id", Json::Str(id.to_string())),
            ("content", Json::Str(content.to_string())),
            ("leaf_digest", Json::Str(digest.clone())),
        ]));
        hashes.push(digest);
    }
    let tree = MerkleTree::build(&hashes)?;
    let inclusion = Json::Arr(vec![
        Json::object([
            ("leaf_id", Json::Str("ev2".to_string())),
            ("index", Json::UInt(1)),
            ("proof", Json::Arr(tree.proof_json(1)?)),
        ]),
        Json::object([
            ("leaf_id", Json::Str("ev3".to_string())),
            ("index", Json::UInt(2)),
            ("proof", Json::Arr(tree.proof_json(2)?)),
        ]),
    ]);
    let n1_content = "root evidence node";
    let n1_digest = dag_node_digest("n1", n1_content, &[]);
    let n2_content = "dependent evidence node";
    let n2_deps = vec!["n1".to_string()];
    let n2_digest = dag_node_digest("n2", n2_content, &n2_deps);
    let dag = Json::Arr(vec![
        Json::object([
            ("id", Json::Str("n1".to_string())),
            ("content", Json::Str(n1_content.to_string())),
            ("dependencies", Json::Arr(Vec::new())),
            ("digest", Json::Str(n1_digest)),
        ]),
        Json::object([
            ("id", Json::Str("n2".to_string())),
            ("content", Json::Str(n2_content.to_string())),
            ("dependencies", Json::Arr(vec![Json::Str("n1".to_string())])),
            ("digest", Json::Str(n2_digest)),
        ]),
    ]);
    Ok(Json::object([
        ("leaves", Json::Arr(leaves)),
        ("expected_root", Json::Str(tree.root().to_string())),
        ("inclusion", inclusion),
        ("dag", dag),
    ]))
}

fn fixture_replay_input() -> Json {
    Json::object([
        ("certificate", Json::Str(simple_refl_certificate_text())),
        (
            "expected_proposition",
            Json::Str(simple_refl_proposition().to_string()),
        ),
        (
            "budget",
            Json::object([
                ("max_steps", Json::UInt(1000)),
                ("max_blob_bytes", Json::UInt(100_000)),
                ("max_lrat_lines", Json::UInt(10_000)),
            ]),
        ),
    ])
}

fn fixture_sacm_input() -> Json {
    let e1 = sha256::hex(b"sacm-evidence-one");
    let e2 = sha256::hex(b"sacm-evidence-two");
    Json::object([
        (
            "evidence",
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("e1".to_string())),
                    ("digest", Json::Str(e1.clone())),
                ]),
                Json::object([
                    ("id", Json::Str("e2".to_string())),
                    ("digest", Json::Str(e2.clone())),
                ]),
            ]),
        ),
        (
            "claims",
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("c1".to_string())),
                    (
                        "statement",
                        Json::Str("top-level assurance claim".to_string()),
                    ),
                    ("evidence_id", Json::Str("e1".to_string())),
                    ("evidence_digest", Json::Str(e1)),
                    ("supported_by", Json::Arr(vec![Json::Str("c2".to_string())])),
                ]),
                Json::object([
                    ("id", Json::Str("c2".to_string())),
                    (
                        "statement",
                        Json::Str("supporting assurance claim".to_string()),
                    ),
                    ("evidence_id", Json::Str("e2".to_string())),
                    ("evidence_digest", Json::Str(e2)),
                    ("supported_by", Json::Arr(Vec::new())),
                ]),
            ]),
        ),
    ])
}

fn fixture_inventory_input() -> Json {
    let a = "artifact-a";
    let b = "artifact-b";
    Json::object([
        ("format", Json::Str("spdx-json".to_string())),
        (
            "components",
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("pkg-a".to_string())),
                    ("name", Json::Str("package-a".to_string())),
                    ("version", Json::Str("1.0.0".to_string())),
                    ("purl", Json::Str("pkg:generic/package-a@1.0.0".to_string())),
                    ("content", Json::Str(a.to_string())),
                    ("digest", Json::Str(sha256::hex(a.as_bytes()))),
                ]),
                Json::object([
                    ("id", Json::Str("pkg-b".to_string())),
                    ("name", Json::Str("package-b".to_string())),
                    ("version", Json::Str("2.0.0".to_string())),
                    ("purl", Json::Str("pkg:generic/package-b@2.0.0".to_string())),
                    ("content", Json::Str(b.to_string())),
                    ("digest", Json::Str(sha256::hex(b.as_bytes()))),
                ]),
            ]),
        ),
        (
            "dependencies",
            Json::Arr(vec![Json::object([
                ("from", Json::Str("pkg-a".to_string())),
                ("to", Json::Str("pkg-b".to_string())),
            ])]),
        ),
        ("root_component", Json::Str("pkg-a".to_string())),
    ])
}

fn fixture_transparency_input(policy: &StackPolicy) -> Result<Json, StackError> {
    let contents = ["log-leaf-one", "log-leaf-two", "log-leaf-three"];
    let hashes: Vec<String> = contents
        .iter()
        .map(|content| merkle_leaf_hash(content.as_bytes()))
        .collect();
    let tree = MerkleTree::build(&hashes)?;
    let root = tree.root().to_string();
    let log_size = hashes.len() as u64;
    let origin = "tekmerion.fixture.transparency";
    let key = policy.keys.get("log-key-1").expect("log fixture key");
    let signature = transparency_signature_hex(key, origin, &root, log_size);
    Ok(Json::object([
        ("log_id", Json::Str("fixture-transparency-log".to_string())),
        (
            "checkpoint",
            Json::object([
                ("origin", Json::Str(origin.to_string())),
                ("log_size", Json::UInt(log_size)),
                ("root_hash", Json::Str(root)),
                (
                    "signature",
                    Json::object([
                        ("key_id", Json::Str("log-key-1".to_string())),
                        ("value_hex", Json::Str(signature)),
                    ]),
                ),
            ]),
        ),
        (
            "inclusion",
            Json::object([
                ("leaf_hash", Json::Str(hashes[1].clone())),
                ("index", Json::UInt(1)),
                ("proof", Json::Arr(tree.proof_json(1)?)),
            ]),
        ),
    ]))
}

fn fixture_tuf_input(policy: &StackPolicy) -> Json {
    let key = policy.keys.get("tuf-key-1").expect("tuf fixture key");
    let expires = policy.now + 86_400;
    let root_body = Json::object([
        ("role", Json::Str("root".to_string())),
        ("version", Json::UInt(2)),
        ("expires_unix", Json::UInt(expires)),
        (
            "roles",
            Json::object([
                (
                    "root",
                    Json::object([
                        (
                            "keyids",
                            Json::Arr(vec![Json::Str("tuf-key-1".to_string())]),
                        ),
                        ("threshold", Json::UInt(1)),
                    ]),
                ),
                (
                    "targets",
                    Json::object([
                        (
                            "keyids",
                            Json::Arr(vec![Json::Str("tuf-key-1".to_string())]),
                        ),
                        ("threshold", Json::UInt(1)),
                    ]),
                ),
            ]),
        ),
    ]);
    let root = tuf_signed_metadata(
        root_body.clone(),
        vec![tuf_signature_entry("tuf-key-1", key, &root_body)],
    );
    let artifact_sha = sha256::hex(b"tuf-fixture-artifact");
    let targets_body = Json::object([
        ("role", Json::Str("targets".to_string())),
        ("version", Json::UInt(1)),
        ("expires_unix", Json::UInt(expires)),
        (
            "targets",
            Json::Arr(vec![Json::object([
                ("name", Json::Str("artifact.bin".to_string())),
                ("sha256", Json::Str(artifact_sha.clone())),
            ])]),
        ),
    ]);
    let targets = tuf_signed_metadata(
        targets_body.clone(),
        vec![tuf_signature_entry("tuf-key-1", key, &targets_body)],
    );
    Json::object([
        ("root", root),
        ("targets", targets),
        (
            "previous",
            Json::object([("root", Json::UInt(1)), ("targets", Json::UInt(0))]),
        ),
        (
            "artifact",
            Json::object([
                ("name", Json::Str("artifact.bin".to_string())),
                ("sha256", Json::Str(artifact_sha)),
            ]),
        ),
    ])
}

fn fixture_timestamp_input(policy: &StackPolicy) -> Json {
    let key = policy.keys.get("tsa-key-1").expect("tsa fixture key");
    let artifact_sha = sha256::hex(b"timestamp-fixture-artifact");
    let body = Json::object([
        (
            "message_imprint",
            Json::object([
                ("alg", Json::Str("sha256".to_string())),
                ("digest", Json::Str(artifact_sha.clone())),
            ]),
        ),
        ("gen_time_unix", Json::UInt(policy.now.saturating_sub(100))),
        ("serial", Json::Str("fixture-serial-1".to_string())),
        (
            "tsa_id",
            Json::Str("https://tekmerion.dev/tsa/fixture".to_string()),
        ),
    ]);
    let token = timestamp_signed_token(body, "tsa-key-1", key);
    Json::object([
        ("artifact_sha256", Json::Str(artifact_sha)),
        ("token", token),
    ])
}

pub fn fixture_inputs(policy_json: &Json) -> Result<Json, StackError> {
    let policy = parse_policy(policy_json)?;
    Ok(Json::object([
        ("slsa_build_provenance", fixture_slsa_input()),
        ("sigstore_private_pki_identity", fixture_pki_input(&policy)),
        ("reproducible_builds", fixture_reproducible_input()),
        ("merkle_evidence_dag", fixture_merkle_input()?),
        ("independent_proof_replay", fixture_replay_input()),
        ("sacm", fixture_sacm_input()),
        ("spdx_cyclonedx_inventories", fixture_inventory_input()),
        ("transparency_logs", fixture_transparency_input(&policy)?),
        ("tuf", fixture_tuf_input(&policy)),
        ("rfc3161_timestamps", fixture_timestamp_input(&policy)),
    ]))
}

fn set_path(value: &mut Json, path: &[&str], new_value: Json) -> bool {
    let Some((first, rest)) = path.split_first() else {
        *value = new_value;
        return true;
    };
    let Some(map) = value.as_obj_mut() else {
        return false;
    };
    if rest.is_empty() {
        map.insert((*first).to_string(), new_value);
        return true;
    }
    map.get_mut(*first)
        .map(|child| set_path(child, rest, new_value))
        .unwrap_or(false)
}

fn remove_path(value: &mut Json, path: &[&str]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    let Some(map) = value.as_obj_mut() else {
        return false;
    };
    if rest.is_empty() {
        return map.remove(*first).is_some();
    }
    map.get_mut(*first)
        .map(|child| remove_path(child, rest))
        .unwrap_or(false)
}

struct AdversarialCase {
    name: &'static str,
    mechanism: &'static str,
    expected_code: &'static str,
    inputs: Json,
    policy: Json,
}

fn fixture_adversarial_cases(
    policy_json: &Json,
    inputs: &Json,
) -> Result<Vec<AdversarialCase>, StackError> {
    let policy = parse_policy(policy_json)?;
    let tuf_key = policy.keys.get("tuf-key-1").expect("tuf key").clone();
    let tsa_key = policy.keys.get("tsa-key-1").expect("tsa key").clone();
    let mut cases: Vec<AdversarialCase> = Vec::new();
    let mut add = |name: &'static str,
                   mechanism: &'static str,
                   expected_code: &'static str,
                   inputs: Json,
                   policy: Json| {
        cases.push(AdversarialCase {
            name,
            mechanism,
            expected_code,
            inputs,
            policy,
        });
    };

    // SLSA
    {
        let mut v = inputs.clone();
        remove_path(&mut v, &["slsa_build_provenance", "buildDefinition"]);
        add(
            "slsa_malformed_missing_definition",
            "slsa_build_provenance",
            "SlsaProvenanceMalformed",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["slsa_build_provenance", "artifact_bytes_hex"],
            Json::Str(hex_encode(b"tampered-artifact")),
        );
        add(
            "slsa_subject_digest_mismatch",
            "slsa_build_provenance",
            "SlsaSubjectDigestMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["slsa_build_provenance", "runDetails", "builder", "id"],
            Json::Str("https://evil.example/builder".to_string()),
        );
        add(
            "slsa_untrusted_builder",
            "slsa_build_provenance",
            "SlsaBuilderUntrusted",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["slsa_build_provenance", "buildDefinition", "buildType"],
            Json::Str("https://tekmerion.dev/build-types/unsupported/v1".to_string()),
        );
        add(
            "slsa_unsupported_build_type",
            "slsa_build_provenance",
            "SlsaBuildTypeUnsupported",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &[
                "slsa_build_provenance",
                "buildDefinition",
                "resolvedDependencies",
            ],
            Json::Arr(vec![Json::object([
                ("uri", Json::Str("pkg:generic/fixture-dep@1.0".to_string())),
                (
                    "digest",
                    Json::object([("sha256", Json::Str("zz".to_string()))]),
                ),
            ])]),
        );
        add(
            "slsa_dependency_digest_invalid",
            "slsa_build_provenance",
            "SlsaDependencyDigestMismatch",
            v,
            policy_json.clone(),
        );
    }

    // PKI
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sigstore_private_pki_identity", "signature", "value_hex"],
            Json::Str("0".repeat(64)),
        );
        add(
            "pki_invalid_signature",
            "sigstore_private_pki_identity",
            "PkiSignatureInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sigstore_private_pki_identity", "signer_id"],
            Json::Str("unknown-signer".to_string()),
        );
        add(
            "pki_untrusted_signer",
            "sigstore_private_pki_identity",
            "PkiSignerUntrusted",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sigstore_private_pki_identity", "identity", "subject"],
            Json::Str("other@example.test".to_string()),
        );
        add(
            "pki_identity_mismatch",
            "sigstore_private_pki_identity",
            "PkiIdentityMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sigstore_private_pki_identity", "identity", "subject"],
            Json::Str("signer@example.test".to_string()),
        );
        let mut revoked_policy = policy_json.clone();
        set_path(
            &mut revoked_policy,
            &["trusted_signers"],
            Json::Arr(vec![Json::object([
                ("signer_id", Json::Str("fixture-signer".to_string())),
                ("key_id", Json::Str("pki-key-1".to_string())),
                ("issuer", Json::Str("tekmerion-fixture".to_string())),
                ("subject", Json::Str("signer@example.test".to_string())),
                ("revoked", Json::Bool(true)),
            ])]),
        );
        add(
            "pki_revoked_signer",
            "sigstore_private_pki_identity",
            "PkiRevoked",
            v,
            revoked_policy,
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sigstore_private_pki_identity", "signature", "alg"],
            Json::Str("ecdsa-p256".to_string()),
        );
        add(
            "pki_non_fixture_algorithm",
            "sigstore_private_pki_identity",
            "PkiFixtureOnly",
            v,
            policy_json.clone(),
        );
    }

    // Reproducible
    {
        let mut v = inputs.clone();
        remove_path(
            &mut v,
            &["reproducible_builds", "build_b", "output_bytes_hex"],
        );
        add(
            "reproducible_insufficient_inputs",
            "reproducible_builds",
            "ReproducibleBuildInputsInsufficient",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["reproducible_builds", "build_b", "inputs_digest"],
            Json::Str("a".repeat(64)),
        );
        add(
            "reproducible_metadata_mismatch",
            "reproducible_builds",
            "ReproducibleBuildMetadataMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let other = b"different-reproducible-output";
        set_path(
            &mut v,
            &["reproducible_builds", "build_b", "output_bytes_hex"],
            Json::Str(hex_encode(other)),
        );
        set_path(
            &mut v,
            &["reproducible_builds", "build_b", "output_sha256"],
            Json::Str(sha256::hex(other)),
        );
        add(
            "reproducible_output_mismatch",
            "reproducible_builds",
            "ReproducibleBuildMismatch",
            v,
            policy_json.clone(),
        );
    }

    // Merkle
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["merkle_evidence_dag", "leaves"],
            Json::Arr(Vec::new()),
        );
        add(
            "merkle_structure_invalid",
            "merkle_evidence_dag",
            "MerkleStructureInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["merkle_evidence_dag", "leaves"],
            Json::Arr(vec![Json::object([
                ("id", Json::Str("ev1".to_string())),
                ("content", Json::Str("evidence one".to_string())),
                ("leaf_digest", Json::Str("a".repeat(64))),
            ])]),
        );
        add(
            "merkle_leaf_digest_mismatch",
            "merkle_evidence_dag",
            "MerkleLeafDigestMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["merkle_evidence_dag", "dag"],
            Json::Arr(vec![Json::object([
                ("id", Json::Str("n1".to_string())),
                ("content", Json::Str("root evidence node".to_string())),
                ("dependencies", Json::Arr(Vec::new())),
                ("digest", Json::Str("b".repeat(64))),
            ])]),
        );
        add(
            "merkle_dag_digest_mismatch",
            "merkle_evidence_dag",
            "MerkleDagDigestMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["merkle_evidence_dag", "expected_root"],
            Json::Str("c".repeat(64)),
        );
        add(
            "merkle_root_mismatch",
            "merkle_evidence_dag",
            "MerkleRootMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["merkle_evidence_dag", "inclusion"],
            Json::Arr(vec![Json::object([
                ("leaf_id", Json::Str("ev2".to_string())),
                ("index", Json::UInt(1)),
                (
                    "proof",
                    Json::Arr(vec![Json::object([
                        ("sibling", Json::Str("d".repeat(64))),
                        ("side", Json::Str("left".to_string())),
                    ])]),
                ),
            ])]),
        );
        add(
            "merkle_inclusion_invalid",
            "merkle_evidence_dag",
            "MerkleInclusionProofInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["merkle_evidence_dag", "dag"],
            Json::Arr(vec![Json::object([
                ("id", Json::Str("n1".to_string())),
                ("content", Json::Str("root evidence node".to_string())),
                (
                    "dependencies",
                    Json::Arr(vec![Json::Str("missing".to_string())]),
                ),
                (
                    "digest",
                    Json::Str(dag_node_digest(
                        "n1",
                        "root evidence node",
                        &["missing".to_string()],
                    )),
                ),
            ])]),
        );
        add(
            "merkle_dag_dependency_missing",
            "merkle_evidence_dag",
            "MerkleDagDependencyMissing",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let deps1 = vec!["n2".to_string()];
        let deps2 = vec!["n1".to_string()];
        set_path(
            &mut v,
            &["merkle_evidence_dag", "dag"],
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("n1".to_string())),
                    ("content", Json::Str("a".to_string())),
                    ("dependencies", Json::Arr(vec![Json::Str("n2".to_string())])),
                    ("digest", Json::Str(dag_node_digest("n1", "a", &deps1))),
                ]),
                Json::object([
                    ("id", Json::Str("n2".to_string())),
                    ("content", Json::Str("b".to_string())),
                    ("dependencies", Json::Arr(vec![Json::Str("n1".to_string())])),
                    ("digest", Json::Str(dag_node_digest("n2", "b", &deps2))),
                ]),
            ]),
        );
        add(
            "merkle_dag_cycle",
            "merkle_evidence_dag",
            "MerkleDagCycle",
            v,
            policy_json.clone(),
        );
    }

    // Replay
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["independent_proof_replay", "certificate"],
            Json::Str("not a certificate".to_string()),
        );
        add(
            "replay_decode_failed",
            "independent_proof_replay",
            "ProofReplayDecodeFailed",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["independent_proof_replay", "certificate"],
            Json::Str(forward_ref_certificate_text().to_string()),
        );
        set_path(
            &mut v,
            &["independent_proof_replay", "expected_proposition"],
            Json::Null,
        );
        add(
            "replay_checker_refused",
            "independent_proof_replay",
            "ProofReplayRefused",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["independent_proof_replay", "expected_proposition"],
            Json::Str("(eq bv8 (var bv8 x) (var bv8 y))".to_string()),
        );
        add(
            "replay_theorem_mismatch",
            "independent_proof_replay",
            "ProofReplayTheoremMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["independent_proof_replay", "budget", "max_steps"],
            Json::UInt(0),
        );
        add(
            "replay_budget_exhausted",
            "independent_proof_replay",
            "ProofReplayBudgetExhausted",
            v,
            policy_json.clone(),
        );
    }

    // SACM
    {
        let mut v = inputs.clone();
        set_path(&mut v, &["sacm", "claims"], Json::Arr(Vec::new()));
        add(
            "sacm_structure_invalid",
            "sacm",
            "SacmStructureInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sacm", "claims"],
            Json::Arr(vec![Json::object([
                ("id", Json::Str("c1".to_string())),
                ("statement", Json::Str("claim".to_string())),
                ("evidence_id", Json::Str("e1".to_string())),
                (
                    "evidence_digest",
                    Json::Str(sha256::hex(b"sacm-evidence-one")),
                ),
                (
                    "supported_by",
                    Json::Arr(vec![Json::Str("missing".to_string())]),
                ),
            ])]),
        );
        add(
            "sacm_dangling_reference",
            "sacm",
            "SacmDanglingReference",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let d1 = sha256::hex(b"sacm-evidence-one");
        let d2 = sha256::hex(b"sacm-evidence-two");
        set_path(
            &mut v,
            &["sacm", "claims"],
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("c1".to_string())),
                    ("statement", Json::Str("claim one".to_string())),
                    ("evidence_id", Json::Str("e1".to_string())),
                    ("evidence_digest", Json::Str(d1)),
                    ("supported_by", Json::Arr(vec![Json::Str("c2".to_string())])),
                ]),
                Json::object([
                    ("id", Json::Str("c2".to_string())),
                    ("statement", Json::Str("claim two".to_string())),
                    ("evidence_id", Json::Str("e2".to_string())),
                    ("evidence_digest", Json::Str(d2)),
                    ("supported_by", Json::Arr(vec![Json::Str("c1".to_string())])),
                ]),
            ]),
        );
        add("sacm_cycle", "sacm", "SacmCycle", v, policy_json.clone());
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["sacm", "claims"],
            Json::Arr(vec![Json::object([
                ("id", Json::Str("c1".to_string())),
                ("statement", Json::Str("claim".to_string())),
                ("evidence_id", Json::Str("e1".to_string())),
                ("evidence_digest", Json::Str("a".repeat(64))),
                ("supported_by", Json::Arr(Vec::new())),
            ])]),
        );
        add(
            "sacm_evidence_digest_mismatch",
            "sacm",
            "SacmEvidenceDigestMismatch",
            v,
            policy_json.clone(),
        );
    }

    // Inventory
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "format"],
            Json::Str("swid".to_string()),
        );
        add(
            "inventory_format_unsupported",
            "spdx_cyclonedx_inventories",
            "InventoryFormatUnsupported",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "root_component"],
            Json::Str("missing".to_string()),
        );
        add(
            "inventory_schema_invalid",
            "spdx_cyclonedx_inventories",
            "InventorySchemaInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let a = "artifact-a";
        let b = "artifact-b";
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "components"],
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("pkg-a".to_string())),
                    ("name", Json::Str("package-a".to_string())),
                    ("version", Json::Str("1.0.0".to_string())),
                    ("purl", Json::Str("pkg:generic/package-a@1.0.0".to_string())),
                    ("content", Json::Str(a.to_string())),
                    ("digest", Json::Str(sha256::hex(a.as_bytes()))),
                ]),
                Json::object([
                    ("id", Json::Str("pkg-a".to_string())),
                    ("name", Json::Str("package-b".to_string())),
                    ("version", Json::Str("2.0.0".to_string())),
                    ("purl", Json::Str("pkg:generic/package-b@2.0.0".to_string())),
                    ("content", Json::Str(b.to_string())),
                    ("digest", Json::Str(sha256::hex(b.as_bytes()))),
                ]),
            ]),
        );
        add(
            "inventory_component_duplicate",
            "spdx_cyclonedx_inventories",
            "InventoryComponentDuplicate",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "dependencies"],
            Json::Arr(vec![Json::object([
                ("from", Json::Str("pkg-a".to_string())),
                ("to", Json::Str("missing".to_string())),
            ])]),
        );
        add(
            "inventory_dependency_missing",
            "spdx_cyclonedx_inventories",
            "InventoryDependencyMissing",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "components"],
            Json::Arr(vec![Json::object([
                ("id", Json::Str("pkg-a".to_string())),
                ("name", Json::Str("package-a".to_string())),
                ("version", Json::Str("1.0.0".to_string())),
                ("purl", Json::Str("pkg:generic/package-a@1.0.0".to_string())),
                ("content", Json::Str("artifact-a".to_string())),
                ("digest", Json::Str("a".repeat(64))),
            ])]),
        );
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "dependencies"],
            Json::Arr(Vec::new()),
        );
        add(
            "inventory_artifact_digest_mismatch",
            "spdx_cyclonedx_inventories",
            "InventoryArtifactDigestMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let a = "artifact-a";
        let b = "artifact-b";
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "components"],
            Json::Arr(vec![
                Json::object([
                    ("id", Json::Str("pkg-a".to_string())),
                    ("name", Json::Str("package-a".to_string())),
                    ("version", Json::Str("1.0.0".to_string())),
                    ("purl", Json::Str("pkg:generic/package-a@1.0.0".to_string())),
                    ("content", Json::Str(a.to_string())),
                    ("digest", Json::Str(sha256::hex(a.as_bytes()))),
                ]),
                Json::object([
                    ("id", Json::Str("pkg-b".to_string())),
                    ("name", Json::Str("package-b".to_string())),
                    ("version", Json::Str("2.0.0".to_string())),
                    ("purl", Json::Str("pkg:generic/package-b@2.0.0".to_string())),
                    ("content", Json::Str(b.to_string())),
                    ("digest", Json::Str(sha256::hex(b.as_bytes()))),
                ]),
            ]),
        );
        set_path(
            &mut v,
            &["spdx_cyclonedx_inventories", "dependencies"],
            Json::Arr(vec![
                Json::object([
                    ("from", Json::Str("pkg-a".to_string())),
                    ("to", Json::Str("pkg-b".to_string())),
                ]),
                Json::object([
                    ("from", Json::Str("pkg-b".to_string())),
                    ("to", Json::Str("pkg-a".to_string())),
                ]),
            ]),
        );
        add(
            "inventory_cycle",
            "spdx_cyclonedx_inventories",
            "InventoryCycle",
            v,
            policy_json.clone(),
        );
    }

    // Transparency
    {
        let mut v = inputs.clone();
        remove_path(&mut v, &["transparency_logs", "checkpoint"]);
        add(
            "transparency_checkpoint_invalid",
            "transparency_logs",
            "TransparencyLogCheckpointInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["transparency_logs", "checkpoint", "signature", "value_hex"],
            Json::Str("0".repeat(64)),
        );
        add(
            "transparency_signature_invalid",
            "transparency_logs",
            "TransparencyLogSignatureInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let root = inputs
            .get("transparency_logs")
            .and_then(|m| m.get("checkpoint"))
            .and_then(|m| m.get_str("root_hash"))
            .unwrap_or_default()
            .to_string();
        let log_size = inputs
            .get("transparency_logs")
            .and_then(|m| m.get("checkpoint"))
            .and_then(|m| m.get_u64("log_size"))
            .unwrap_or(0);
        if log_size > 1 {
            let proof = inputs
                .get("transparency_logs")
                .and_then(|m| m.get("inclusion"))
                .and_then(|m| m.get("proof"))
                .and_then(Json::as_array)
                .map(|items| items.to_vec())
                .unwrap_or_default();
            let mut altered = Vec::new();
            for entry in proof {
                let mut entry = entry.clone();
                if entry.get_str("side") == Some("left") {
                    set_path(&mut entry, &["side"], Json::Str("right".to_string()));
                } else {
                    set_path(&mut entry, &["side"], Json::Str("left".to_string()));
                }
                altered.push(entry);
            }
            set_path(
                &mut v,
                &["transparency_logs", "inclusion", "proof"],
                Json::Arr(altered),
            );
        }
        let _ = (root, log_size);
        add(
            "transparency_inclusion_invalid",
            "transparency_logs",
            "TransparencyLogInclusionInvalid",
            v,
            policy_json.clone(),
        );
    }

    // TUF
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["tuf", "targets", "role"],
            Json::Str("snapshot".to_string()),
        );
        add(
            "tuf_metadata_invalid",
            "tuf",
            "TufMetadataInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["tuf", "root", "signatures"],
            Json::Arr(vec![Json::object([
                ("key_id", Json::Str("tuf-key-1".to_string())),
                ("sig_hex", Json::Str("0".repeat(64))),
            ])]),
        );
        add(
            "tuf_role_signature_invalid",
            "tuf",
            "TufRoleSignatureInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let mut root_body = inputs
            .get("tuf")
            .and_then(|m| m.get("root"))
            .cloned()
            .ok_or_else(|| StackError::new("TufMetadataInvalid", "fixture missing tuf root"))?;
        if let Some(map) = root_body.as_obj_mut() {
            map.remove("signatures");
        }
        set_path(
            &mut root_body,
            &["roles"],
            Json::object([
                (
                    "root",
                    Json::object([
                        (
                            "keyids",
                            Json::Arr(vec![Json::Str("tuf-key-1".to_string())]),
                        ),
                        ("threshold", Json::UInt(2)),
                    ]),
                ),
                (
                    "targets",
                    Json::object([
                        (
                            "keyids",
                            Json::Arr(vec![Json::Str("tuf-key-1".to_string())]),
                        ),
                        ("threshold", Json::UInt(1)),
                    ]),
                ),
            ]),
        );
        let signed = tuf_signed_metadata(
            root_body.clone(),
            vec![tuf_signature_entry("tuf-key-1", &tuf_key, &root_body)],
        );
        set_path(&mut v, &["tuf", "root"], signed);
        add(
            "tuf_threshold_not_met",
            "tuf",
            "TufThresholdNotMet",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["tuf", "root", "expires_unix"],
            Json::UInt(policy.now),
        );
        add("tuf_expired", "tuf", "TufExpired", v, policy_json.clone());
    }
    {
        let mut v = inputs.clone();
        set_path(&mut v, &["tuf", "root", "version"], Json::UInt(1));
        add("tuf_rollback", "tuf", "TufRollback", v, policy_json.clone());
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["tuf", "artifact", "sha256"],
            Json::Str("a".repeat(64)),
        );
        add(
            "tuf_target_digest_mismatch",
            "tuf",
            "TufTargetDigestMismatch",
            v,
            policy_json.clone(),
        );
    }

    // Timestamp
    {
        let mut v = inputs.clone();
        remove_path(&mut v, &["rfc3161_timestamps", "token", "message_imprint"]);
        add(
            "timestamp_malformed",
            "rfc3161_timestamps",
            "TimestampMalformed",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["rfc3161_timestamps", "artifact_sha256"],
            Json::Str("a".repeat(64)),
        );
        add(
            "timestamp_imprint_mismatch",
            "rfc3161_timestamps",
            "TimestampImprintMismatch",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["rfc3161_timestamps", "token", "signature", "value_hex"],
            Json::Str("0".repeat(64)),
        );
        add(
            "timestamp_signature_invalid",
            "rfc3161_timestamps",
            "TimestampSignatureInvalid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let body = {
            let mut token = inputs
                .get("rfc3161_timestamps")
                .and_then(|m| m.get("token"))
                .cloned()
                .ok_or_else(|| StackError::new("TimestampMalformed", "fixture missing token"))?;
            if let Some(map) = token.as_obj_mut() {
                map.remove("signature");
            }
            set_path(
                &mut token,
                &["gen_time_unix"],
                Json::UInt(policy.now.saturating_sub(policy.max_timestamp_age + 1)),
            );
            token
        };
        set_path(
            &mut v,
            &["rfc3161_timestamps", "token"],
            timestamp_signed_token(body, "tsa-key-1", &tsa_key),
        );
        add(
            "timestamp_expired",
            "rfc3161_timestamps",
            "TimestampExpired",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        let body = {
            let mut token = inputs
                .get("rfc3161_timestamps")
                .and_then(|m| m.get("token"))
                .cloned()
                .ok_or_else(|| StackError::new("TimestampMalformed", "fixture missing token"))?;
            if let Some(map) = token.as_obj_mut() {
                map.remove("signature");
            }
            set_path(
                &mut token,
                &["gen_time_unix"],
                Json::UInt(policy.now.saturating_add(policy.timestamp_max_skew + 1)),
            );
            token
        };
        set_path(
            &mut v,
            &["rfc3161_timestamps", "token"],
            timestamp_signed_token(body, "tsa-key-1", &tsa_key),
        );
        add(
            "timestamp_not_yet_valid",
            "rfc3161_timestamps",
            "TimestampNotYetValid",
            v,
            policy_json.clone(),
        );
    }
    {
        let mut v = inputs.clone();
        set_path(
            &mut v,
            &["rfc3161_timestamps", "token", "tsa_id"],
            Json::Str("https://evil.example/tsa".to_string()),
        );
        add(
            "timestamp_untrusted_tsa",
            "rfc3161_timestamps",
            "TimestampPolicyViolation",
            v,
            policy_json.clone(),
        );
    }

    Ok(cases)
}

pub fn build_report() -> Result<Json, StackError> {
    let policy = fixture_policy();
    let inputs = fixture_inputs(&policy)?;
    let valid = evaluate_stack(&policy, &inputs)?;
    let valid_accepted = valid.get_bool("accepted") == Some(true);

    // Check failure-code uniqueness across mechanisms.
    let mut seen_codes: BTreeMap<String, String> = BTreeMap::new();
    let mut duplicate_codes = Vec::new();
    for spec in MECHANISMS {
        for code in spec.failure_codes {
            if let Some(previous) = seen_codes.insert((*code).to_string(), spec.id.to_string()) {
                duplicate_codes.push(format!("{code} shared by {previous} and {}", spec.id));
            }
        }
        if let Some(blocker_code) = spec.external_blocker_code {
            if let Some(previous) = seen_codes.insert(blocker_code.to_string(), spec.id.to_string())
            {
                duplicate_codes.push(format!(
                    "{blocker_code} shared by {previous} and {}",
                    spec.id
                ));
            }
        }
    }
    let codes_unique = duplicate_codes.is_empty();

    let cases = fixture_adversarial_cases(&policy, &inputs)?;
    let mut case_entries = Vec::new();
    let mut refused_as_expected = 0u64;
    for case in &cases {
        let verdict = evaluate_stack(&case.policy, &case.inputs)?;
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
        let actual = codes
            .iter()
            .find(|code| code.as_str() == case.expected_code)
            .cloned()
            .or_else(|| codes.first().cloned())
            .unwrap_or_default();
        let ok = verdict.get_bool("accepted") == Some(false)
            && codes.iter().any(|code| code == case.expected_code);
        if ok {
            refused_as_expected += 1;
        }
        case_entries.push(Json::object([
            ("case", Json::Str(case.name.to_string())),
            ("mechanism", Json::Str(case.mechanism.to_string())),
            ("expected_code", Json::Str(case.expected_code.to_string())),
            ("actual_code", Json::Str(actual)),
            (
                "accepted",
                Json::Bool(verdict.get_bool("accepted") == Some(true)),
            ),
            ("refused_as_expected", Json::Bool(ok)),
        ]));
    }

    // Live external-required mode must fail closed with exact blockers.
    let mut external_policy = policy.clone();
    set_path(
        &mut external_policy,
        &["mode"],
        Json::Str(MODE_LIVE_EXTERNAL_REQUIRED.to_string()),
    );
    let external_verdict = evaluate_stack(&external_policy, &inputs)?;
    let external_blockers: Vec<Json> = external_verdict
        .get("participants")
        .and_then(Json::as_array)
        .map(|participants| {
            participants
                .iter()
                .filter(|p| p.get_str("outcome") == Some("blocked"))
                .map(|p| {
                    Json::object([
                        (
                            "mechanism",
                            Json::Str(p.get_str("mechanism").unwrap_or("").to_string()),
                        ),
                        (
                            "blocker_code",
                            Json::Str(p.get_str("failure_code").unwrap_or("").to_string()),
                        ),
                        (
                            "external_blocker",
                            Json::Str(p.get_str("external_blocker").unwrap_or("").to_string()),
                        ),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();

    let mechanism_entries: Vec<Json> = MECHANISMS
        .iter()
        .map(|spec| {
            Json::object([
                ("id", Json::Str(spec.id.to_string())),
                ("tier", Json::Str(spec.tier.to_string())),
                ("standard", Json::Str(spec.standard.to_string())),
                ("description", Json::Str(spec.description.to_string())),
                (
                    "failure_codes",
                    Json::Arr(
                        spec.failure_codes
                            .iter()
                            .map(|code| Json::Str((*code).to_string()))
                            .collect(),
                    ),
                ),
                (
                    "external_blocker_code",
                    spec.external_blocker_code
                        .map(|c| Json::Str(c.to_string()))
                        .unwrap_or(Json::Null),
                ),
                (
                    "external_blocker",
                    spec.external_blocker
                        .map(|c| Json::Str(c.to_string()))
                        .unwrap_or(Json::Null),
                ),
            ])
        })
        .collect();

    let case_count = case_entries.len() as u64;
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "Policy-participating assurance-stack checks with distinct failure codes; not on the verdict path. Signatures use declared HMAC-SHA-256 fixture keys; external services are absent."
                    .to_string(),
            ),
        ),
        (
            "policy_summary",
            Json::object([
                ("schema", Json::Str(POLICY_SCHEMA.to_string())),
                ("policy_id", Json::Str("fixture-assurance-stack-policy".to_string())),
                ("policy_version", Json::UInt(1)),
                ("mode", Json::Str(MODE_DECLARED_LOCAL_FIXTURE.to_string())),
                ("now", Json::UInt(FIXTURE_NOW)),
            ]),
        ),
        ("mechanism_count", Json::UInt(MECHANISMS.len() as u64)),
        ("p0_count", Json::UInt(MECHANISMS.iter().filter(|m| m.tier == "P0").count() as u64)),
        ("p1_count", Json::UInt(MECHANISMS.iter().filter(|m| m.tier == "P1").count() as u64)),
        ("mechanisms", Json::Arr(mechanism_entries)),
        (
            "failure_code_uniqueness",
            Json::object([
                ("all_distinct", Json::Bool(codes_unique)),
                ("duplicate_codes", Json::Arr(duplicate_codes.iter().map(|s| Json::Str(s.clone())).collect())),
                ("total_codes", Json::UInt(seen_codes.len() as u64)),
            ]),
        ),
        ("valid_verdict", valid.clone()),
        ("valid_stack_accepted", Json::Bool(valid_accepted)),
        ("adversarial_cases", Json::Arr(case_entries)),
        ("adversarial_case_count", Json::UInt(case_count)),
        (
            "adversarial_summary",
            Json::object([
                ("all_refused_as_expected", Json::Bool(refused_as_expected == case_count)),
                ("cases", Json::UInt(case_count)),
                ("refused_as_expected", Json::UInt(refused_as_expected)),
            ]),
        ),
        ("external_mode_verdict", external_verdict.clone()),
        ("external_blockers", Json::Arr(external_blockers)),
        ("external_blocker_count", Json::UInt(
            external_verdict
                .get("participants")
                .and_then(Json::as_array)
                .map(|participants| {
                    participants
                        .iter()
                        .filter(|p| p.get_str("outcome") == Some("blocked"))
                        .count() as u64
                })
                .unwrap_or(0),
        )),
        (
            "external_mode_refused",
            Json::Bool(external_verdict.get_bool("accepted") == Some(false)),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "All signatures are declared HMAC-SHA-256 test-fixture signatures, not public-key, Sigstore, TUF-root or CMS/RFC3161 production signatures."
                        .to_string(),
                ),
                Json::Str(
                    "Live SLSA builders, Sigstore/private PKI trust, transparency logs, TUF repositories and RFC3161 TSAs are absent; live_external_required mode fails closed with the recorded blocker codes."
                        .to_string(),
                ),
                Json::Str(
                    "Reproducible-build comparison uses declared output bytes and metadata; it is not a full independent rebuild of the project."
                        .to_string(),
                ),
                Json::Str(
                    "Mechanism checks bind identities and local declarations; theorem validity is decided only by the native checker."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
