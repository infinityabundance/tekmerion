//! Small evidence-identity primitives shared by the reference-API port
//! (T11.131.2a). **Not on the verdict path.**
//!
//! These are the *small* pure functions the developer tools need from
//! `tools/evidence_dimensions.py` and `tools/current_evidence.py`
//! (`is_hex64`, `canonical_json_sha256`, `K_proof`/`K_construction`/
//! `K_observation`, the foundational dependency-closure digest, and the
//! structured engine/kernel/observation/verdict identities). The full
//! `tools/evidence_dimensions.py` module (admission, bundle/construction-record
//! checks, withholding validation) is **not** ported in this increment; it is
//! deferred to T11.131.2b and every dependent operation returns an explicit
//! structured blocker rather than accepting.

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const KEY_MATERIAL_PREFIX: &str = "evidence-proof-key/v2\n";
pub const CONSTRUCTION_KEY_PREFIX: &str = "evidence-construction-key/v1\n";
pub const OBSERVATION_KEY_PREFIX: &str = "evidence-observation-key/v2\n";

pub const PROOF_KEY_COMPONENTS: &[&str] = &[
    "artifact",
    "statement",
    "certificate",
    "semantics",
    "dependencies",
    "target_manifest",
    "kernel",
];
pub const CONSTRUCTION_COMPONENTS: &[&str] = &["engine", "configuration"];
pub const FOUNDATIONAL_MASK: [i64; 3] = [1, 2, 3];

pub const ENGINE_IDENTITY_FIELDS: &[&str] =
    &["engine_binaries", "cargo_lock", "dependency_closure"];
pub const OBSERVATION_OPTIONAL_FIELDS: &[&str] = &["arch", "identity"];

/// `(value or "").strip().lower()` is a 64-hex digest.
pub fn is_hex64(value: Option<&str>) -> bool {
    let Some(value) = value else {
        return false;
    };
    let trimmed = value.trim().to_ascii_lowercase();
    trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn text_sha256(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

/// SHA-256 of canonical JSON (sorted keys, no whitespace, UTF-8).
pub fn canonical_json_sha256(value: &Json) -> String {
    text_sha256(&json::encode(value))
}

fn get_hex(components: &Json, name: &str) -> Option<String> {
    components
        .get(name)
        .and_then(Json::as_str)
        .filter(|s| is_hex64(Some(s)))
        .map(|s| s.trim().to_ascii_lowercase())
}

fn missing_reason(reasons: Option<&Json>, name: &str) -> String {
    reasons
        .and_then(|r| r.get_str(name))
        .filter(|s| !s.is_empty())
        .unwrap_or("unavailable")
        .to_string()
}

/// `K_proof`: SHA-256 over the seven proof components, or `unknown`.
pub fn compute_evidence_key(components: &Json, reasons: Option<&Json>) -> (String, String) {
    let mut missing = Vec::new();
    for name in PROOF_KEY_COMPONENTS {
        if get_hex(components, name).is_none() {
            missing.push(*name);
        }
    }
    if !missing.is_empty() {
        let detail: Vec<String> = missing
            .iter()
            .map(|name| format!("{name}={}", missing_reason(reasons, name)))
            .collect();
        return (
            "unknown".to_string(),
            format!("unavailable-components:{}", detail.join(",")),
        );
    }
    let mut material = String::from(KEY_MATERIAL_PREFIX);
    for name in PROOF_KEY_COMPONENTS {
        let value = get_hex(components, name).unwrap_or_default();
        material.push_str(&format!("{name}={value}\n"));
    }
    (text_sha256(&material), String::new())
}

/// `K_construction`: H(engine, configuration), or `unknown`.
pub fn compute_construction_key(components: &Json, reasons: Option<&Json>) -> (String, String) {
    let mut missing = Vec::new();
    for name in CONSTRUCTION_COMPONENTS {
        if get_hex(components, name).is_none() {
            missing.push(*name);
        }
    }
    if !missing.is_empty() {
        let detail: Vec<String> = missing
            .iter()
            .map(|name| format!("{name}={}", missing_reason(reasons, name)))
            .collect();
        return (
            "unknown".to_string(),
            format!("unavailable-components:{}", detail.join(",")),
        );
    }
    let mut material = String::from(CONSTRUCTION_KEY_PREFIX);
    for name in CONSTRUCTION_COMPONENTS {
        let value = get_hex(components, name).unwrap_or_default();
        material.push_str(&format!("{name}={value}\n"));
    }
    (text_sha256(&material), String::new())
}

/// `K_observation`: H(K_proof, K_construction, observation, transcript, verdict).
pub fn compute_observation_key(components: &Json, reasons: Option<&Json>) -> (String, String) {
    let mut construction_key = get_hex(components, "construction_key");
    let mut construction_reason = "unavailable".to_string();
    if construction_key.is_none() {
        let (derived, reason) = compute_construction_key(components, reasons);
        if is_hex64(Some(&derived)) {
            construction_key = Some(derived);
        }
        construction_reason = reason;
    }
    let inputs: Vec<(&str, Option<String>)> = vec![
        ("proof_key", get_hex(components, "proof_key")),
        ("construction_key", construction_key),
        (
            "observation_sha256",
            get_hex(components, "observation_sha256"),
        ),
        (
            "transcript_sha256",
            get_hex(components, "transcript_sha256"),
        ),
        ("verdict", get_hex(components, "verdict")),
    ];
    let mut missing = Vec::new();
    for (name, value) in &inputs {
        if value.is_none() {
            missing.push(*name);
        }
    }
    if !missing.is_empty() {
        let detail: Vec<String> = missing
            .iter()
            .map(|name| {
                if *name == "construction_key" {
                    format!("{name}={construction_reason}")
                } else {
                    format!("{name}={}", missing_reason(reasons, name))
                }
            })
            .collect();
        return (
            "unknown".to_string(),
            format!("unavailable-inputs:{}", detail.join(",")),
        );
    }
    let mut material = String::from(OBSERVATION_KEY_PREFIX);
    for (name, value) in &inputs {
        material.push_str(&format!("{name}={}\n", value.clone().unwrap_or_default()));
    }
    (text_sha256(&material), String::new())
}

/// The canonical dependency-closure digest over (mask, nhyps, nfrees).
pub fn dependency_closure_digest(mask: &[i64], nhyps: i64, nfrees: i64) -> String {
    let body = Json::object([
        (
            "axiom_mask_ids",
            Json::array(mask.iter().map(|v| Json::Int(*v))),
        ),
        ("nhyps", Json::Int(nhyps)),
        ("nfrees", Json::Int(nfrees)),
    ]);
    let material = format!("dependency-closure/v1\n{}\n", json::encode_canonical(&body));
    text_sha256(&material)
}

pub fn foundational_dependency_digest() -> String {
    dependency_closure_digest(&FOUNDATIONAL_MASK, 0, 0)
}

/// `engine_identity_from_doc`: canonical digest over engine binaries, lock and
/// dependency closure, or None when a required field is missing/malformed.
pub fn engine_identity_from_doc(doc: &Json) -> Option<String> {
    if !matches!(doc, Json::Obj(_)) {
        return None;
    }
    for name in ENGINE_IDENTITY_FIELDS {
        if doc.get(name).is_none() {
            return None;
        }
    }
    let binaries = doc.get("engine_binaries")?;
    let Json::Arr(binaries) = binaries else {
        return None;
    };
    if binaries.is_empty() || !binaries.iter().all(|v| matches!(v, Json::Obj(_))) {
        return None;
    }
    let lock = doc.get("cargo_lock")?;
    if !matches!(lock, Json::Obj(_)) {
        return None;
    }
    let closure = doc.get("dependency_closure")?;
    if !matches!(closure, Json::Arr(_)) {
        return None;
    }
    Some(canonical_json_sha256(&Json::object([
        ("engine_binaries", Json::Arr(binaries.clone())),
        ("cargo_lock", lock.clone()),
        ("dependency_closure", closure.clone()),
    ])))
}

/// `kernel_identity_from_doc`: canonical digest over `hol` + `kernel_library`.
/// A result equal to `manifest_sha256` is refused.
pub fn kernel_identity_from_doc(doc: &Json) -> Option<String> {
    if !matches!(doc, Json::Obj(_)) {
        return None;
    }
    let hol = doc.get("hol")?;
    if !matches!(hol, Json::Obj(_)) {
        return None;
    }
    let library = doc.get("kernel_library")?;
    let Json::Arr(library) = library else {
        return None;
    };
    if library.is_empty() {
        return None;
    }
    let digest = canonical_json_sha256(&Json::object([
        ("hol", hol.clone()),
        ("kernel_library", Json::Arr(library.clone())),
    ]));
    if let Some(manifest) = doc
        .get("manifest_sha256")
        .and_then(Json::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| is_hex64(Some(s)))
    {
        if digest == manifest {
            return None;
        }
    }
    Some(digest)
}

/// `observation_identity`: canonical structured-verdict digest, or None.
pub fn observation_identity(row: &Json) -> Option<String> {
    if !matches!(row, Json::Obj(_)) {
        return None;
    }
    let task = row.get_str("task").filter(|s| !s.is_empty())?;
    let status = row.get_str("status").filter(|s| !s.is_empty())?;
    let answer = row.get_str("answer_sha256")?;
    if !is_hex64(Some(answer)) {
        return None;
    }
    let mask = row.get("axiom_mask_ids")?;
    let Json::Arr(mask_items) = mask else {
        return None;
    };
    if mask_items.is_empty() {
        return None;
    }
    let nhyps = row.get("nhyps")?;
    let nfrees = row.get("nfrees")?;
    if nhyps.is_null() || nfrees.is_null() {
        return None;
    }
    let mut observation = std::collections::BTreeMap::new();
    observation.insert("task".to_string(), Json::Str(task.to_string()));
    observation.insert("status".to_string(), Json::Str(status.to_string()));
    observation.insert(
        "answer_sha256".to_string(),
        Json::Str(answer.trim().to_ascii_lowercase()),
    );
    observation.insert("axiom_mask_ids".to_string(), mask.clone());
    observation.insert("nhyps".to_string(), nhyps.clone());
    observation.insert("nfrees".to_string(), nfrees.clone());
    for field in OBSERVATION_OPTIONAL_FIELDS {
        if let Some(value) = row.get(field) {
            if !value.is_null() {
                observation.insert((*field).to_string(), value.clone());
            }
        }
    }
    Some(canonical_json_sha256(&Json::Obj(observation)))
}

/// `verdict_identity`: canonical digest of the verdict fields, or None.
pub fn verdict_identity(row: &Json) -> Option<String> {
    if !matches!(row, Json::Obj(_)) {
        return None;
    }
    let status = row.get_str("status").filter(|s| !s.is_empty())?;
    let mask = row.get("axiom_mask_ids")?;
    match mask {
        Json::Arr(items) if !items.is_empty() => {}
        _ => return None,
    }
    let nhyps = row.get("nhyps")?;
    let nfrees = row.get("nfrees")?;
    if nhyps.is_null() || nfrees.is_null() {
        return None;
    }
    Some(canonical_json_sha256(&Json::object([
        ("status", Json::Str(status.to_string())),
        ("axiom_mask_ids", mask.clone()),
        ("nhyps", nhyps.clone()),
        ("nfrees", nfrees.clone()),
    ])))
}

/// `configuration_identity` (T11.131.2a minimal shared primitive).
///
/// The complete `tools/evidence_dimensions.py` configuration identity is a pure
/// function over the same fields; this implementation matches its recorded
/// canonical shape for the flat capture/observation sources used by the
/// reference API. The full admission integration stays deferred to T11.131.2b.
pub fn configuration_identity(source: &Json) -> Option<String> {
    if !matches!(source, Json::Obj(_)) {
        return None;
    }
    let engine = source.get("engine").filter(|v| matches!(v, Json::Obj(_)));
    let kernel = source.get("kernel").filter(|v| matches!(v, Json::Obj(_)));
    let certificate = source
        .get("certificate")
        .filter(|v| matches!(v, Json::Obj(_)));
    let driver = engine
        .and_then(|e| e.get("capture_driver"))
        .filter(|v| matches!(v, Json::Obj(_)));
    let mut configuration = std::collections::BTreeMap::new();
    configuration.insert(
        "arch".to_string(),
        source.get("arch").cloned().unwrap_or(Json::Null),
    );
    let emission_path = source.get("emission_path").cloned().unwrap_or_else(|| {
        certificate
            .and_then(|c| c.get("emission_path"))
            .cloned()
            .unwrap_or(Json::Null)
    });
    configuration.insert("emission_path".to_string(), emission_path);
    let driver_map = Json::object([
        (
            "name",
            driver
                .and_then(|d| d.get("name"))
                .cloned()
                .unwrap_or(Json::Null),
        ),
        (
            "sha256_at_capture",
            driver
                .and_then(|d| d.get("sha256_at_capture"))
                .cloned()
                .unwrap_or(Json::Null),
        ),
    ]);
    configuration.insert("capture_driver".to_string(), driver_map);
    let exec_ctor = source.get("exec_ctor").cloned().unwrap_or_else(|| {
        kernel
            .and_then(|k| k.get("exec_ctor"))
            .cloned()
            .unwrap_or(Json::Null)
    });
    configuration.insert("exec_ctor".to_string(), exec_ctor);
    let retried = source.get("exec_ctor_retried").cloned().unwrap_or_else(|| {
        kernel
            .and_then(|k| k.get("exec_ctor_retried"))
            .cloned()
            .unwrap_or(Json::Null)
    });
    configuration.insert("exec_ctor_retried".to_string(), retried);
    for name in [
        "exec_ctor_switch_kind",
        "exec_ctor_automatic_retry",
        "exec_ctor_manual_switch",
        "exec_ctor_hand_choice",
        "exec_ctor_hand_choice_count",
    ] {
        let value = source
            .get(name)
            .cloned()
            .or_else(|| kernel.and_then(|k| k.get(name)).cloned());
        if let Some(value) = value {
            if !value.is_null() {
                configuration.insert(name.to_string(), value);
            }
        }
    }
    let empty_or_none = |key: &str| match configuration.get(key) {
        None | Some(Json::Null) => true,
        Some(Json::Str(s)) => s.is_empty(),
        _ => false,
    };
    let driver_empty = match configuration.get("capture_driver") {
        Some(Json::Obj(map)) => map.values().all(Json::is_null),
        _ => true,
    };
    if empty_or_none("arch")
        && empty_or_none("emission_path")
        && empty_or_none("exec_ctor")
        && driver_empty
    {
        return None;
    }
    Some(canonical_json_sha256(&Json::Obj(configuration)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_canonical_digest() {
        assert!(is_hex64(Some(&"a".repeat(64))));
        assert!(is_hex64(Some(&"A".repeat(64))));
        assert!(!is_hex64(Some("abc")));
        assert!(!is_hex64(None));
        let doc = Json::object([("b", Json::Int(2)), ("a", Json::Int(1))]);
        assert_eq!(
            canonical_json_sha256(&doc),
            sha256::hex(b"{\"a\":1,\"b\":2}")
        );
    }

    #[test]
    fn keys_match_the_reference_formula() {
        let components = Json::object([
            ("artifact", Json::Str("1".repeat(64))),
            ("statement", Json::Str("2".repeat(64))),
            ("certificate", Json::Str("3".repeat(64))),
            ("semantics", Json::Str("4".repeat(64))),
            ("dependencies", Json::Str("5".repeat(64))),
            ("target_manifest", Json::Str("6".repeat(64))),
            ("kernel", Json::Str("7".repeat(64))),
        ]);
        let (key, reason) = compute_evidence_key(&components, None);
        assert!(reason.is_empty());
        let mut material = String::from(KEY_MATERIAL_PREFIX);
        for (name, value) in [
            ("artifact", '1'),
            ("statement", '2'),
            ("certificate", '3'),
            ("semantics", '4'),
            ("dependencies", '5'),
            ("target_manifest", '6'),
            ("kernel", '7'),
        ] {
            material.push_str(&format!("{name}={}\n", value.to_string().repeat(64)));
        }
        assert_eq!(key, text_sha256(&material));

        let missing = Json::object([("artifact", Json::Str("1".repeat(64)))]);
        let (unknown, reason) = compute_evidence_key(&missing, None);
        assert_eq!(unknown, "unknown");
        assert!(reason.starts_with("unavailable-components:"));
    }

    #[test]
    fn dependency_closure_digest_and_identities() {
        let digest = foundational_dependency_digest();
        assert!(is_hex64(Some(&digest)));
        let row = Json::object([
            (
                "task",
                Json::Str("x86.bignum_add.BIGNUM_ADD_CORRECT".into()),
            ),
            ("status", Json::Str("checked".into())),
            ("answer_sha256", Json::Str("a".repeat(64))),
            (
                "axiom_mask_ids",
                Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]),
            ),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
        ]);
        assert!(observation_identity(&row).is_some());
        assert!(verdict_identity(&row).is_some());
        let doc = Json::object([
            (
                "engine_binaries",
                Json::array([Json::object([("name", Json::Str("x".into()))])]),
            ),
            (
                "cargo_lock",
                Json::object([("sha256", Json::Str("b".repeat(64)))]),
            ),
            ("dependency_closure", Json::array([Json::Str("dep".into())])),
        ]);
        assert!(engine_identity_from_doc(&doc).is_some());
        let kernel_doc = Json::object([
            (
                "hol",
                Json::object([("entry_point", Json::Str("hol.sh".into()))]),
            ),
            (
                "kernel_library",
                Json::array([Json::object(Vec::<(String, Json)>::new())]),
            ),
        ]);
        assert!(kernel_identity_from_doc(&kernel_doc).is_some());
    }
}
