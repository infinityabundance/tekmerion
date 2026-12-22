//! Tekmerion in-toto predicate namespace (T11.128.4).
//!
//! **Not on the verdict path.** Defines the fixed predicate-type namespace
//! `https://tekmerion.dev/predicates/` and its nine v1 predicate types:
//!
//! * `formal-proof/v1`
//! * `checker-soundness/v1`
//! * `assumption-closure/v1`
//! * `defeater-status/v1`
//! * `semantic-equivalence/v1`
//! * `resource-bound/v1`
//! * `evidence-applicability/v1`
//! * `assurance-closure/v1`
//! * `evidence-invalidation/v1`
//!
//! A predicate document is strict: it carries the document schema
//! `tekmerion.in-toto-predicate/1`, an exact full predicate-type URI under the
//! fixed namespace, and a predicate object whose fields are exactly the
//! required lowercase SHA-256 digest fields for that type. Unknown namespace
//! URIs, unknown predicate types, wrong schemes, extra fields, missing digest
//! fields and malformed digests are refused fail-closed with typed codes.
//!
//! The corresponding JSON Schemas live in `schemas/` (one per predicate type
//! plus the report schema). This module is a native validator and does not read
//! those files at runtime; the test suite validates produced documents against
//! them as well.

use std::collections::BTreeSet;
use std::fmt;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.in-toto-predicates/1";
pub const DOCUMENT_SCHEMA: &str = "tekmerion.in-toto-predicate/1";
pub const TASK: &str = "T11.128.4";
pub const PREDICATE_NAMESPACE_BASE: &str = "https://tekmerion.dev/predicates/";

pub const ALL_DIGEST_FIELDS: &[&str] = &[
    "theorem_digest",
    "certificate_digest",
    "semantics_digest",
    "checker_digest",
    "assumption_digest",
    "defeater_digest",
    "dependency_digest",
    "sarif_digest",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredicateError {
    pub code: String,
    pub message: String,
}

impl PredicateError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> PredicateError {
        PredicateError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for PredicateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for PredicateError {}

fn err<T>(code: &str, message: impl Into<String>) -> Result<T, PredicateError> {
    Err(PredicateError::new(code, message))
}

#[derive(Debug, Clone, Copy)]
pub struct PredicateSpec {
    pub local_name: &'static str,
    pub predicate_type: &'static str,
    pub required_digests: &'static [&'static str],
    pub schema_file: &'static str,
    pub description: &'static str,
}

pub const PREDICATE_TYPES: &[PredicateSpec] = &[
    PredicateSpec {
        local_name: "formal-proof/v1",
        predicate_type: "https://tekmerion.dev/predicates/formal-proof/v1",
        required_digests: &[
            "theorem_digest",
            "certificate_digest",
            "semantics_digest",
            "checker_digest",
        ],
        schema_file: "schemas/tekmerion.predicate-formal-proof.v1.json",
        description: "A checked theorem: the theorem, certificate, semantics and checker identities are all bound by digest.",
    },
    PredicateSpec {
        local_name: "checker-soundness/v1",
        predicate_type: "https://tekmerion.dev/predicates/checker-soundness/v1",
        required_digests: &["checker_digest", "semantics_digest", "certificate_digest"],
        schema_file: "schemas/tekmerion.predicate-checker-soundness.v1.json",
        description: "A checker-soundness claim binding the checker executable, the formal semantics and the certificate fragment.",
    },
    PredicateSpec {
        local_name: "assumption-closure/v1",
        predicate_type: "https://tekmerion.dev/predicates/assumption-closure/v1",
        required_digests: &["theorem_digest", "assumption_digest", "dependency_digest"],
        schema_file: "schemas/tekmerion.predicate-assumption-closure.v1.json",
        description: "Closure of a theorem's assumptions against its dependency set.",
    },
    PredicateSpec {
        local_name: "defeater-status/v1",
        predicate_type: "https://tekmerion.dev/predicates/defeater-status/v1",
        required_digests: &["theorem_digest", "defeater_digest", "dependency_digest"],
        schema_file: "schemas/tekmerion.predicate-defeater-status.v1.json",
        description: "Status of a defeater attached to a theorem and its dependency context.",
    },
    PredicateSpec {
        local_name: "semantic-equivalence/v1",
        predicate_type: "https://tekmerion.dev/predicates/semantic-equivalence/v1",
        required_digests: &["theorem_digest", "semantics_digest", "certificate_digest"],
        schema_file: "schemas/tekmerion.predicate-semantic-equivalence.v1.json",
        description: "Semantic correspondence between an artifact's meaning, a theorem and its certificate.",
    },
    PredicateSpec {
        local_name: "resource-bound/v1",
        predicate_type: "https://tekmerion.dev/predicates/resource-bound/v1",
        required_digests: &[
            "theorem_digest",
            "certificate_digest",
            "checker_digest",
            "dependency_digest",
        ],
        schema_file: "schemas/tekmerion.predicate-resource-bound.v1.json",
        description: "Resource envelope under which a certificate was accepted, bound to theorem, certificate, checker and dependencies.",
    },
    PredicateSpec {
        local_name: "evidence-applicability/v1",
        predicate_type: "https://tekmerion.dev/predicates/evidence-applicability/v1",
        required_digests: &[
            "theorem_digest",
            "certificate_digest",
            "semantics_digest",
            "assumption_digest",
            "dependency_digest",
        ],
        schema_file: "schemas/tekmerion.predicate-evidence-applicability.v1.json",
        description: "Whether evidence remains applicable to its subject after change, scoped by assumptions and dependencies.",
    },
    PredicateSpec {
        local_name: "assurance-closure/v1",
        predicate_type: "https://tekmerion.dev/predicates/assurance-closure/v1",
        required_digests: &[
            "theorem_digest",
            "certificate_digest",
            "semantics_digest",
            "checker_digest",
            "assumption_digest",
            "defeater_digest",
            "dependency_digest",
            "sarif_digest",
        ],
        schema_file: "schemas/tekmerion.predicate-assurance-closure.v1.json",
        description: "Complete assurance closure over all eight evidence dimensions, including the SARIF projection digest.",
    },
    PredicateSpec {
        local_name: "evidence-invalidation/v1",
        predicate_type: "https://tekmerion.dev/predicates/evidence-invalidation/v1",
        required_digests: &[
            "theorem_digest",
            "certificate_digest",
            "dependency_digest",
            "sarif_digest",
        ],
        schema_file: "schemas/tekmerion.predicate-evidence-invalidation.v1.json",
        description: "Invalidation of downstream evidence after a dependency change, including the SARIF finding projection.",
    },
];

pub fn all_specs() -> &'static [PredicateSpec] {
    PREDICATE_TYPES
}

pub fn find_spec(predicate_type: &str) -> Option<&'static PredicateSpec> {
    PREDICATE_TYPES
        .iter()
        .find(|spec| spec.predicate_type == predicate_type)
}

/// Parse and validate a full predicate-type URI under the fixed namespace.
pub fn parse_predicate_type(uri: &str) -> Result<&'static PredicateSpec, PredicateError> {
    if uri.is_empty() || uri.chars().any(char::is_whitespace) {
        return err(
            "PredicateMalformed",
            "predicate type is empty or contains whitespace",
        );
    }
    let Some(local) = uri.strip_prefix(PREDICATE_NAMESPACE_BASE) else {
        return err(
            "PredicateNamespaceInvalid",
            format!("predicate type {uri:?} is not under {PREDICATE_NAMESPACE_BASE:?}"),
        );
    };
    PREDICATE_TYPES
        .iter()
        .find(|spec| spec.local_name == local && spec.predicate_type == uri)
        .ok_or_else(|| {
            PredicateError::new(
                "PredicateTypeUnknown",
                format!("predicate type {uri:?} is not a recognised Tekmerion v1 predicate type"),
            )
        })
}

pub fn validate_namespace(uri: &str) -> Result<&'static PredicateSpec, PredicateError> {
    parse_predicate_type(uri)
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn exact_keys(
    value: &Json,
    expected: &[&str],
    context: &str,
    missing_code: &str,
    extra_code: &str,
) -> Result<(), PredicateError> {
    let map = value.as_obj().ok_or_else(|| {
        PredicateError::new("PredicateMalformed", format!("{context} must be an object"))
    })?;
    for key in expected {
        if !map.contains_key(*key) {
            return err(missing_code, format!("{context} missing field {key:?}"));
        }
    }
    for key in map.keys() {
        if !expected.contains(&key.as_str()) {
            return err(extra_code, format!("{context} has unknown field {key:?}"));
        }
    }
    Ok(())
}

/// Validate a typed predicate document fail-closed.
pub fn validate_document(doc: &Json) -> Result<&'static PredicateSpec, PredicateError> {
    if doc.as_obj().is_none() {
        return err("PredicateMalformed", "predicate document must be an object");
    }
    exact_keys(
        doc,
        &["schema", "predicateType", "predicate"],
        "predicate document",
        "MissingField",
        "PredicateFieldUnknown",
    )?;
    let schema = doc
        .get_str("schema")
        .ok_or_else(|| PredicateError::new("PredicateMalformed", "schema must be a string"))?;
    if schema != DOCUMENT_SCHEMA {
        return err(
            "PredicateDocumentSchema",
            format!("predicate document schema {schema:?} != {DOCUMENT_SCHEMA:?}"),
        );
    }
    let predicate_type = doc.get_str("predicateType").ok_or_else(|| {
        PredicateError::new("PredicateMalformed", "predicateType must be a string")
    })?;
    let spec = parse_predicate_type(predicate_type)?;
    let predicate = doc.get("predicate").ok_or_else(|| {
        PredicateError::new("MissingField", "predicate document missing predicate")
    })?;
    if predicate.as_obj().is_none() {
        return err("PredicateMalformed", "predicate must be an object");
    }
    exact_keys(
        predicate,
        spec.required_digests,
        "predicate",
        "PredicateDigestMissing",
        "PredicateFieldUnknown",
    )?;
    for field in spec.required_digests {
        let value = predicate.get_str(field).ok_or_else(|| {
            PredicateError::new(
                "PredicateDigestInvalid",
                format!("predicate field {field:?} must be a string digest"),
            )
        })?;
        if !is_lower_hex64(value) {
            return err(
                "PredicateDigestInvalid",
                format!("predicate field {field:?} is not a lowercase SHA-256 digest"),
            );
        }
    }
    Ok(spec)
}

pub fn fixture_document(spec: &PredicateSpec) -> Json {
    let mut predicate = Vec::new();
    for field in spec.required_digests {
        let digest =
            sha256::hex(format!("tekmerion.fixture/{}:{field}", spec.local_name).as_bytes());
        predicate.push((*field, Json::Str(digest)));
    }
    Json::object([
        ("schema", Json::Str(DOCUMENT_SCHEMA.to_string())),
        ("predicateType", Json::Str(spec.predicate_type.to_string())),
        ("predicate", Json::object(predicate)),
    ])
}

pub fn document_digest(doc: &Json) -> String {
    sha256::hex(json::encode(doc).as_bytes())
}

fn refused_code(doc: &Json) -> Option<String> {
    match validate_document(doc) {
        Ok(_) => None,
        Err(error) => Some(error.code),
    }
}

fn with_predicate_type(mut doc: Json, value: &str) -> Json {
    if let Some(map) = doc.as_obj_mut() {
        map.insert("predicateType".to_string(), Json::Str(value.to_string()));
    }
    doc
}

fn with_predicate_field(mut doc: Json, field: &str, value: Option<Json>) -> Json {
    if let Some(map) = doc.as_obj_mut() {
        if let Some(predicate) = map.get_mut("predicate").and_then(Json::as_obj_mut) {
            match value {
                Some(v) => {
                    predicate.insert(field.to_string(), v);
                }
                None => {
                    predicate.remove(field);
                }
            }
        }
    }
    doc
}

pub fn build_report() -> Result<Json, PredicateError> {
    let mut type_entries = Vec::new();
    let mut verified = 0u64;
    for spec in PREDICATE_TYPES {
        let doc = fixture_document(spec);
        validate_document(&doc)?;
        verified += 1;
        type_entries.push(Json::object([
            ("local_name", Json::Str(spec.local_name.to_string())),
            ("predicate_type", Json::Str(spec.predicate_type.to_string())),
            (
                "required_digests",
                Json::Arr(
                    spec.required_digests
                        .iter()
                        .map(|field| Json::Str((*field).to_string()))
                        .collect(),
                ),
            ),
            ("schema_file", Json::Str(spec.schema_file.to_string())),
            ("description", Json::Str(spec.description.to_string())),
            ("fixture_digest", Json::Str(document_digest(&doc))),
        ]));
    }

    let formal = find_spec("https://tekmerion.dev/predicates/formal-proof/v1")
        .expect("formal-proof predicate spec");
    let base_doc = fixture_document(formal);
    let mut cases: Vec<(&str, Json, &str)> = Vec::new();
    cases.push((
        "unknown_predicate_type",
        with_predicate_type(
            base_doc.clone(),
            "https://tekmerion.dev/predicates/unknown/v1",
        ),
        "PredicateTypeUnknown",
    ));
    cases.push((
        "wrong_scheme_namespace",
        with_predicate_type(
            base_doc.clone(),
            "http://tekmerion.dev/predicates/formal-proof/v1",
        ),
        "PredicateNamespaceInvalid",
    ));
    cases.push((
        "foreign_host_namespace",
        with_predicate_type(
            base_doc.clone(),
            "https://evil.example/predicates/formal-proof/v1",
        ),
        "PredicateNamespaceInvalid",
    ));
    cases.push((
        "extra_path_under_namespace",
        with_predicate_type(
            base_doc.clone(),
            "https://tekmerion.dev/predicates/formal-proof/v1/extra",
        ),
        "PredicateTypeUnknown",
    ));
    cases.push((
        "uppercase_local_name",
        with_predicate_type(
            base_doc.clone(),
            "https://tekmerion.dev/predicates/Formal-Proof/v1",
        ),
        "PredicateTypeUnknown",
    ));
    cases.push((
        "wrong_version_v2",
        with_predicate_type(
            base_doc.clone(),
            "https://tekmerion.dev/predicates/formal-proof/v2",
        ),
        "PredicateTypeUnknown",
    ));
    cases.push((
        "missing_required_digest",
        with_predicate_field(base_doc.clone(), "theorem_digest", None),
        "PredicateDigestMissing",
    ));
    cases.push((
        "invalid_digest_value",
        with_predicate_field(
            base_doc.clone(),
            "theorem_digest",
            Some(Json::Str("zzzz".to_string())),
        ),
        "PredicateDigestInvalid",
    ));
    cases.push((
        "uppercase_digest_value",
        with_predicate_field(
            base_doc.clone(),
            "theorem_digest",
            Some(Json::Str("A".repeat(64))),
        ),
        "PredicateDigestInvalid",
    ));
    cases.push((
        "unknown_predicate_field",
        with_predicate_field(
            base_doc.clone(),
            "unexpected_digest",
            Some(Json::Str("a".repeat(64))),
        ),
        "PredicateFieldUnknown",
    ));
    let mut wrong_schema = base_doc.clone();
    if let Some(map) = wrong_schema.as_obj_mut() {
        map.insert(
            "schema".to_string(),
            Json::Str("tekmerion.in-toto-predicate/2".to_string()),
        );
    }
    cases.push((
        "wrong_document_schema",
        wrong_schema,
        "PredicateDocumentSchema",
    ));
    let mut extra_doc_field = base_doc.clone();
    if let Some(map) = extra_doc_field.as_obj_mut() {
        map.insert(
            "namespace".to_string(),
            Json::Str(PREDICATE_NAMESPACE_BASE.to_string()),
        );
    }
    cases.push((
        "unknown_document_field",
        extra_doc_field,
        "PredicateFieldUnknown",
    ));
    let mut missing_predicate = base_doc.clone();
    if let Some(map) = missing_predicate.as_obj_mut() {
        map.remove("predicate");
    }
    cases.push((
        "missing_predicate_object",
        missing_predicate,
        "MissingField",
    ));
    let mut bad_type = base_doc.clone();
    if let Some(map) = bad_type.as_obj_mut() {
        map.insert("predicateType".to_string(), Json::Int(7));
    }
    cases.push(("non_string_predicate_type", bad_type, "PredicateMalformed"));

    let mut refusal_entries = Vec::new();
    let mut refused_as_expected = 0u64;
    for (name, doc, expected) in &cases {
        let actual = refused_code(doc);
        let ok = actual.as_deref() == Some(*expected);
        if ok {
            refused_as_expected += 1;
        }
        refusal_entries.push(Json::object([
            ("case", Json::Str((*name).to_string())),
            ("expected_code", Json::Str((*expected).to_string())),
            (
                "actual_code",
                actual
                    .map(Json::Str)
                    .unwrap_or_else(|| Json::Str("accepted".to_string())),
            ),
            ("refused_as_expected", Json::Bool(ok)),
        ]));
    }

    // Uniqueness and consistency of the declared specs.
    let mut locals = BTreeSet::new();
    let mut uris = BTreeSet::new();
    let mut all_specs_valid = true;
    for spec in PREDICATE_TYPES {
        if !locals.insert(spec.local_name) || !uris.insert(spec.predicate_type) {
            all_specs_valid = false;
        }
        if spec.predicate_type != format!("{PREDICATE_NAMESPACE_BASE}{}", spec.local_name) {
            all_specs_valid = false;
        }
        for field in spec.required_digests {
            if !ALL_DIGEST_FIELDS.contains(field) {
                all_specs_valid = false;
            }
        }
    }

    let case_count = refusal_entries.len() as u64;
    Ok(Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "Executable predicate-namespace validator and schema registry; not on the verdict path and not an external attestation service."
                    .to_string(),
            ),
        ),
        ("namespace_base", Json::Str(PREDICATE_NAMESPACE_BASE.to_string())),
        (
            "predicate_type_count",
            Json::UInt(PREDICATE_TYPES.len() as u64),
        ),
        (
            "all_digest_fields",
            Json::Arr(
                ALL_DIGEST_FIELDS
                    .iter()
                    .map(|field| Json::Str((*field).to_string()))
                    .collect(),
            ),
        ),
        ("predicate_types", Json::Arr(type_entries)),
        (
            "validation_summary",
            Json::object([
                ("valid_documents", Json::UInt(verified)),
                ("all_valid", Json::Bool(verified == PREDICATE_TYPES.len() as u64)),
                ("namespace_and_field_consistency", Json::Bool(all_specs_valid)),
            ]),
        ),
        ("refusal_cases", Json::Arr(refusal_entries)),
        ("refusal_case_count", Json::UInt(case_count)),
        (
            "refusal_summary",
            Json::object([
                ("all_refused_as_expected", Json::Bool(refused_as_expected == case_count)),
                ("cases", Json::UInt(case_count)),
                ("refused_as_expected", Json::UInt(refused_as_expected)),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "Native namespace validator and schema registry only; no network resolution of the namespace URI is performed or implied."
                        .to_string(),
                ),
                Json::Str(
                    "Predicate digests bind identities only; validity of the underlying theorem or certificate is established by the native checker, not by this module."
                        .to_string(),
                ),
                Json::Str(
                    "No external in-toto attestation service or Sigstore verification is configured."
                        .to_string(),
                ),
            ]),
        ),
    ]))
}
