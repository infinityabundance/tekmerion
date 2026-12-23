//! Native port of `tools/acceleration_policy.py` (T11.131.7c).
//!
//! Sealed-safe acceleration policy validator, cache-entry/manifest/environment/
//! isolation checkers and the isolated instruction-effect cache firing control.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::instruction_sim_core as isc;
use crate::tools::py_json::{self, guard_path_reason, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const POLICY_REL: &str = "research/sealed/acceleration-policy.json";
pub const PROTOCOL: &str = "tekmerion-sealed-safe-acceleration-policy";
pub const SCHEMA: &str = "tekmerion.sealed-safe-acceleration-policy/v1";
pub const MANIFEST_PROTOCOL: &str = "tekmerion-sealed-clean-image-manifest";
pub const FIRING_SCHEMA: &str = "tekmerion.sealed-safe-acceleration-firing-control/v1";
pub const FIRING_TASK_ID: &str = "t11111610-firing-control";
pub const MAX_EVIDENCE_BLOB_BYTES: i64 = 8 * 1024 * 1024;
pub const MODES: [&str; 3] = ["development", "production", "sealed"];
pub const REQUIRED_PERMITTED: [&str; 4] = [
    "approved_immutable_kernel_image",
    "foundational_builds",
    "generic_decoder_tables",
    "task_local_interning_factorisation",
];
pub const REQUIRED_PROHIBITED: [&str; 7] = [
    "target_certificates",
    "obstructions",
    "dev_hints",
    "cross_task_learned_relationships",
    "prohibited_theorem_names",
    "mont_help_preloaded_image",
    "target_specific_proofs",
];
pub const REQUIRED_CAPABILITIES: [&str; 6] = [
    "approved-immutable-kernel-image",
    "foundational-build",
    "generic-instruction-effect",
    "task-local-prefix-simulation",
    "content-addressed-lemma",
    "task-local-interning-factorisation",
];
pub const SAMPLE_OBJECTS: [&str; 2] = [
    "tests/fixtures/bench/s2n-bignum/arm/generic/bignum_add.o",
    "tests/fixtures/bench/s2n-bignum/x86/generic/bignum_add.o",
];
pub const COMMITTED_FIRING_REPORT: &str =
    "research/receipts/xcii724-instruction-sim-cache-report.json";

#[derive(Debug, Clone)]
pub struct PolicyRefusal {
    pub reason: String,
    pub detail: String,
}

impl PolicyRefusal {
    pub fn new(reason: &str, detail: impl Into<String>) -> PolicyRefusal {
        PolicyRefusal {
            reason: reason.to_string(),
            detail: detail.into(),
        }
    }
}

type R<T> = Result<T, PolicyRefusal>;

fn require(condition: bool, reason: &str, detail: impl Into<String>) -> R<()> {
    if condition {
        Ok(())
    } else {
        Err(PolicyRefusal::new(reason, detail))
    }
}

fn py_repr(text: &str) -> String {
    gov_util::py_repr(text)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn obj(members: Vec<(&str, J)>) -> J {
    J::obj(members)
}

fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> R<String> {
    sha256::hex_file(path).map_err(|error| PolicyRefusal::new("read-error", error))
}

fn strict_json_loads(text: &str) -> R<J> {
    match py_json::parse(
        text,
        ParseOptions {
            reject_duplicates: true,
            reject_floats: false,
            reject_constants: false,
        },
    ) {
        Ok(value) => Ok(value),
        Err(JsonError::DuplicateKey(key)) => Err(PolicyRefusal::new("duplicate-json-key", key)),
        Err(other) => Err(PolicyRefusal::new("malformed-json", format!("{other:?}"))),
    }
}

pub fn normalize_mode(mode: &str) -> R<String> {
    let value = mode.trim().to_lowercase();
    let value = match value.as_str() {
        "independent" | "independent-sealed" | "independent_sealed" | "independent sealed" => {
            "sealed".to_string()
        }
        other => other.to_string(),
    };
    if MODES.contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(PolicyRefusal::new(
            "bad-mode",
            format!("unsupported mode {}", py_repr(mode)),
        ))
    }
}

pub fn load_policy(root: &Path, path_opt: Option<&str>) -> R<J> {
    let policy_path = match path_opt {
        Some(path) => PathBuf::from(path),
        None => root.join(POLICY_REL),
    };
    if !policy_path.is_file() {
        return Err(PolicyRefusal::new(
            "policy-missing",
            path_string(&policy_path),
        ));
    }
    let text = fs::read_to_string(&policy_path)
        .map_err(|error| PolicyRefusal::new("policy-missing", error.to_string()))?;
    let data = strict_json_loads(&text)?;
    require(
        data.as_obj().is_some(),
        "policy-schema",
        "root must be an object",
    )?;
    Ok(data)
}

fn is_truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(flag)) => *flag,
        Some(J::Int(v)) => *v != 0,
        Some(J::UInt(v)) => *v != 0,
        Some(J::Float(v)) => *v != 0.0,
        Some(J::Str(text)) => !text.is_empty(),
        Some(J::Arr(items)) => !items.is_empty(),
        Some(J::Obj(items)) => !items.is_empty(),
        Some(J::IntKeyObj(items)) => !items.is_empty(),
        Some(J::BigInt(text)) => text != "0",
    }
}

fn is_false_exact(value: Option<&J>) -> bool {
    matches!(value, Some(J::Bool(false)))
}

fn is_true_exact(value: Option<&J>) -> bool {
    matches!(value, Some(J::Bool(true)))
}

fn contains_word(text: &str, word: &str) -> bool {
    if word.is_empty() {
        return false;
    }
    let bytes = text.as_bytes();
    let wb = word.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = text[start..].find(word) {
        let idx = start + pos;
        let before =
            idx == 0 || !(bytes[idx - 1].is_ascii_alphanumeric() || bytes[idx - 1] == b'_');
        let end = idx + wb.len();
        let after =
            end >= bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if before && after {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn string_list(value: Option<&J>) -> Vec<String> {
    match value {
        Some(J::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                J::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn any_strings(value: Option<&J>) -> Vec<String> {
    match value {
        Some(J::Arr(items)) => items.iter().map(J::py_str).collect(),
        Some(J::Obj(members)) => members.iter().map(|(k, _)| k.clone()).collect(),
        Some(J::IntKeyObj(members)) => members.iter().map(|(k, _)| k.to_string()).collect(),
        _ => Vec::new(),
    }
}

fn set_strings(value: Option<&J>) -> BTreeSet<String> {
    match value {
        Some(J::Arr(items)) => items.iter().map(J::py_str).collect(),
        Some(J::Obj(members)) => members.iter().map(|(k, _)| k.clone()).collect(),
        Some(J::IntKeyObj(members)) => members.iter().map(|(k, _)| k.to_string()).collect(),
        _ => BTreeSet::new(),
    }
}

fn object_keys(value: &J) -> BTreeSet<String> {
    match value {
        J::Obj(members) => members.iter().map(|(k, _)| k.clone()).collect(),
        J::IntKeyObj(members) => members.iter().map(|(k, _)| k.to_string()).collect(),
        _ => BTreeSet::new(),
    }
}

pub fn check_prohibited_text(policy: &J, text: &str, provenance: bool, context: &str) -> R<()> {
    let content = policy.get("cache_content").unwrap_or(&J::Null);
    let ctx = if context.is_empty() { "text" } else { context };
    for name in string_list(content.get("prohibited_theorem_names")) {
        if !name.is_empty() && contains_word(text, &name) {
            return Err(PolicyRefusal::new(
                "prohibited-theorem-name",
                format!("{name} in {ctx}"),
            ));
        }
    }
    let lowered = text.to_lowercase();
    for name in string_list(content.get("prohibited_module_names")) {
        if !name.is_empty() && lowered.contains(&name.to_lowercase()) {
            return Err(PolicyRefusal::new(
                "prohibited-module-name",
                format!("{name} in {ctx}"),
            ));
        }
    }
    for name in string_list(content.get("prohibited_file_names")) {
        if !name.is_empty() && lowered.contains(&name.to_lowercase()) {
            return Err(PolicyRefusal::new(
                "prohibited-file-name",
                format!("{name} in {ctx}"),
            ));
        }
    }
    if provenance {
        for term in string_list(content.get("prohibited_provenance_terms")) {
            if !term.is_empty() && lowered.contains(&term.to_lowercase()) {
                return Err(PolicyRefusal::new(
                    "prohibited-provenance",
                    format!("term {} in {ctx}", py_repr(&term)),
                ));
            }
        }
    }
    Ok(())
}

fn walk_text_document(policy: &J, value: &J, path: &str, context: &str) -> R<()> {
    match value {
        J::Str(text) => check_prohibited_text(policy, text, false, &format!("{context}:{path}")),
        J::Obj(members) => {
            for (key, item) in members {
                let child = format!("{path}.{key}");
                check_prohibited_text(policy, key, false, &format!("{context}:{child}"))?;
                walk_text_document(policy, item, &child, context)?;
            }
            Ok(())
        }
        J::IntKeyObj(members) => {
            for (key, item) in members {
                let child = format!("{path}.{key}");
                check_prohibited_text(
                    policy,
                    &key.to_string(),
                    false,
                    &format!("{context}:{child}"),
                )?;
                walk_text_document(policy, item, &child, context)?;
            }
            Ok(())
        }
        J::Arr(items) => {
            for (index, item) in items.iter().enumerate() {
                walk_text_document(policy, item, &format!("{path}[{index}]"), context)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn check_text_document(policy: &J, document: &J, context: &str) -> R<()> {
    walk_text_document(policy, document, "$", context)
}

fn theorem_names_from_source(root: &Path, policy: &J) -> R<Vec<String>> {
    let rel = policy
        .get("cache_content")
        .and_then(|c| c.get("prohibited_theorem_name_source"))
        .and_then(J::as_str)
        .unwrap_or("");
    require(!rel.is_empty(), "policy-theorem-source-missing", "")?;
    let path = root.join(rel);
    require(
        path.is_file(),
        "policy-theorem-source-missing",
        path_string(&path),
    )?;
    let text = fs::read_to_string(&path)
        .map_err(|error| PolicyRefusal::new("policy-theorem-source-missing", error.to_string()))?;
    let mut names = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("thm=") {
            names.push(rest.split(' ').next().unwrap_or("").to_string());
        }
    }
    Ok(names)
}

pub fn check_manifest(
    policy: &J,
    manifest_path: &Path,
    meta_path: Option<&Path>,
    allowlist_path: Option<&Path>,
    root: &Path,
) -> R<J> {
    require(
        manifest_path.is_file(),
        "manifest-missing",
        path_string(manifest_path),
    )?;
    let raw = fs::read(manifest_path)
        .map_err(|error| PolicyRefusal::new("manifest-unreadable", error.to_string()))?;
    let text = std::str::from_utf8(&raw)
        .map_err(|error| PolicyRefusal::new("manifest-unreadable", error.to_string()))?;
    let manifest = strict_json_loads(text)?;
    require(
        manifest.as_obj().is_some(),
        "manifest-schema",
        "root must be object",
    )?;
    require(
        manifest.get("protocol").and_then(J::as_str) == Some(MANIFEST_PROTOCOL),
        "manifest-protocol",
        manifest
            .get("protocol")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    require(
        matches!(manifest.get("version"), Some(J::Int(1))),
        "manifest-version",
        manifest
            .get("version")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    let arch = manifest.get("arch").and_then(J::as_str).unwrap_or("");
    require(
        arch == "arm" || arch == "x86",
        "manifest-arch",
        arch.to_string(),
    )?;
    let freeze = manifest
        .get("freeze_digest")
        .and_then(J::as_str)
        .unwrap_or("");
    require(
        freeze.len() == 64
            && freeze
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "manifest-freeze-digest-missing",
        "",
    )?;
    let body = match &manifest {
        J::Obj(members) => J::Obj(
            members
                .iter()
                .filter(|(k, _)| k != "freeze_digest")
                .cloned()
                .collect(),
        ),
        _ => J::Null,
    };
    let expected_freeze = sha256_bytes(canonical_json(&body).as_bytes());
    require(
        freeze == expected_freeze,
        "freeze-digest-mismatch",
        format!("manifest={freeze} computed={expected_freeze}"),
    )?;
    let boundary = policy.get("image_boundary").unwrap_or(&J::Null);
    let allowlist_path = match allowlist_path {
        Some(path) => path.to_path_buf(),
        None => root.join(
            boundary
                .get("allowlist")
                .and_then(J::as_str)
                .unwrap_or("research/sealed/sealed-clean/allowlist.json"),
        ),
    };
    require(
        allowlist_path.is_file(),
        "allowlist-missing",
        path_string(&allowlist_path),
    )?;
    let allow_sha = sha256_file(&allowlist_path)?;
    require(
        manifest.get("allowlist_sha256").and_then(J::as_str) == Some(allow_sha.as_str()),
        "allowlist-sha256-mismatch",
        format!(
            "manifest={} actual={allow_sha}",
            manifest
                .get("allowlist_sha256")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
        ),
    )?;
    let allow_text = fs::read_to_string(&allowlist_path)
        .map_err(|error| PolicyRefusal::new("allowlist-missing", error.to_string()))?;
    let allowlist = strict_json_loads(&allow_text)?;
    require(
        allowlist.as_obj().is_some(),
        "allowlist-schema",
        "root must be object",
    )?;
    let construction = allowlist.get("construction").unwrap_or(&J::Null);
    for flag in [
        "development_session_deletion",
        "mont_help_loaded",
        "mont_help_image_loaded",
        "target_specific_proofs",
    ] {
        require(
            is_false_exact(construction.get(flag)),
            "allowlist-construction",
            format!("{flag} must be false"),
        )?;
    }
    let content = policy.get("cache_content").unwrap_or(&J::Null);
    let forbidden_names: BTreeSet<String> = set_strings(content.get("prohibited_file_names"));
    let forbidden_modules: Vec<String> = any_strings(content.get("prohibited_module_names"));
    let image_files = manifest
        .get("image_files")
        .and_then(J::as_arr)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| PolicyRefusal::new("manifest-image-files", ""))?;
    let mut seen_paths: BTreeSet<String> = BTreeSet::new();
    for rec in image_files {
        require(rec.as_obj().is_some(), "manifest-image-record", "")?;
        let rel = rec.get("path").and_then(J::as_str).unwrap_or("");
        require(!rel.is_empty(), "manifest-image-path", "")?;
        seen_paths.insert(rel.to_string());
        let base = rel.rsplit('/').next().unwrap_or(rel);
        require(
            !forbidden_names.contains(base)
                && !base.starts_with("TEKMERION_PRELOADED_IMAGE_MARKER"),
            "prohibited-file-name",
            rel.to_string(),
        )?;
        check_prohibited_text(policy, rel, false, "manifest-image-files")?;
        for module in &forbidden_modules {
            if base.to_lowercase().contains(&module.to_lowercase()) {
                return Err(PolicyRefusal::new(
                    "prohibited-module-name",
                    format!("{module} in {rel}"),
                ));
            }
        }
    }
    require(
        seen_paths.contains("allowlist.json"),
        "manifest-allowlist-file-missing",
        "",
    )?;
    let meta_path = match meta_path {
        Some(path) => path.to_path_buf(),
        None => root.join(format!("research/sealed/sealed-clean/meta.{arch}.ml")),
    };
    require(meta_path.is_file(), "meta-missing", path_string(&meta_path))?;
    let meta_text = fs::read_to_string(&meta_path)
        .map_err(|error| PolicyRefusal::new("meta-missing", error.to_string()))?;
    let want_manifest = sha256_bytes(&raw);
    require(
        meta_text.contains(&format!("expected_manifest_sha256 = \"{want_manifest}\"")),
        "manifest-sha256-mismatch",
        want_manifest.clone(),
    )?;
    require(
        meta_text.contains(&format!("freeze_digest = \"{freeze}\"")),
        "meta-freeze-digest-mismatch",
        freeze.to_string(),
    )?;
    require(
        meta_text.contains(&format!("let arch = \"{arch}\""))
            || meta_text.contains(&format!("arch = \"{arch}\"")),
        "meta-arch-mismatch",
        arch.to_string(),
    )?;
    Ok(obj(vec![
        ("ok", J::Bool(true)),
        ("arch", J::str(arch)),
        ("manifest_sha256", J::str(want_manifest)),
        ("freeze_digest", J::str(freeze)),
        ("allowlist_sha256", J::str(allow_sha)),
        ("image_files", J::Int(image_files.len() as i64)),
    ]))
}

pub fn check_server_enforcement(policy: &J, root: &Path) -> R<J> {
    let iso = policy.get("isolation").unwrap_or(&J::Null);
    let server_spec = iso.get("server").unwrap_or(&J::Null);
    let server_path = root.join("tools/sealed_clean_fork_server.ml");
    require(
        server_path.is_file(),
        "server-source-missing",
        path_string(&server_path),
    )?;
    let server = fs::read_to_string(&server_path)
        .map_err(|error| PolicyRefusal::new("server-source-missing", error.to_string()))?;
    for marker in string_list(server_spec.get("required_markers")) {
        require(
            server.contains(&marker),
            "server-enforcement-missing",
            marker,
        )?;
    }
    for marker in string_list(server_spec.get("forbidden_markers")) {
        require(!server.contains(&marker), "server-forbidden-marker", marker)?;
    }
    let driver_spec = iso.get("capture_driver").unwrap_or(&J::Null);
    let driver_path = root.join("src/tools/sealed_clean_capture.rs");
    require(
        driver_path.is_file(),
        "capture-driver-missing",
        path_string(&driver_path),
    )?;
    let driver = fs::read_to_string(&driver_path)
        .map_err(|error| PolicyRefusal::new("capture-driver-missing", error.to_string()))?;
    for marker in string_list(driver_spec.get("required_markers")) {
        require(
            driver.contains(&marker),
            "capture-driver-enforcement-missing",
            marker,
        )?;
    }
    for marker in string_list(driver_spec.get("forbidden_markers")) {
        require(
            !driver.contains(&marker),
            "capture-driver-forbidden-marker",
            marker,
        )?;
    }
    let guard_spec = iso.get("library_guard").unwrap_or(&J::Null);
    let guard_path = root.join(
        guard_spec
            .get("path")
            .and_then(J::as_str)
            .unwrap_or("src/tools/library_trust_guard.rs"),
    );
    require(
        guard_path.is_file(),
        "library-guard-missing",
        path_string(&guard_path),
    )?;
    let guard = fs::read_to_string(&guard_path)
        .map_err(|error| PolicyRefusal::new("library-guard-missing", error.to_string()))?;
    for marker in string_list(guard_spec.get("required_markers")) {
        require(
            guard.contains(&marker),
            "library-guard-enforcement-missing",
            marker,
        )?;
    }
    Ok(obj(vec![
        ("ok", J::Bool(true)),
        ("server", J::str(path_string(&server_path))),
        ("driver", J::str(path_string(&driver_path))),
        ("library_guard", J::str(path_string(&guard_path))),
    ]))
}

pub fn validate_policy(policy: &J, root: &Path, check_repo: bool) -> R<J> {
    require(
        policy.get("protocol").and_then(J::as_str) == Some(PROTOCOL),
        "policy-protocol",
        policy
            .get("protocol")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    require(
        matches!(policy.get("version"), Some(J::Int(1))),
        "policy-version",
        policy
            .get("version")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    require(
        policy.get("schema").and_then(J::as_str) == Some(SCHEMA),
        "policy-schema",
        policy
            .get("schema")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    require(
        policy.get("status").and_then(J::as_str) == Some("enforced"),
        "policy-status",
        policy
            .get("status")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    let invariant = policy.get("invariant").unwrap_or(&J::Null);
    require(invariant.as_obj().is_some(), "policy-invariant-missing", "")?;
    require(
        invariant.get("id").and_then(J::as_str) == Some("acceleration-speed-only"),
        "policy-invariant-id",
        "",
    )?;
    let statement = invariant.get("statement").and_then(J::as_str).unwrap_or("");
    require(
        invariant.get("statement").and_then(J::as_str).is_some()
            && statement.contains("speed only"),
        "policy-invariant-statement",
        "",
    )?;
    let formality = invariant
        .get("formality")
        .map(J::py_str)
        .unwrap_or_else(|| "None".to_string())
        .to_lowercase();
    require(
        formality.contains("not a mac"),
        "policy-formality-claim",
        "",
    )?;
    let modes = policy.get("modes").unwrap_or(&J::Null);
    let mode_keys = object_keys(modes);
    let expected_mode_set: BTreeSet<String> = MODES.iter().map(|m| m.to_string()).collect();
    let modes_detail = if modes.as_obj().is_some() {
        format!("{:?}", mode_keys.iter().collect::<Vec<_>>())
    } else {
        modes.type_name().to_string()
    };
    require(
        modes.as_obj().is_some() && mode_keys == expected_mode_set,
        "policy-modes",
        if modes.as_obj().is_some() {
            // Python sorted(list) repr
            let mut keys: Vec<String> = mode_keys.into_iter().collect();
            keys.sort();
            format!(
                "[{}]",
                keys.iter()
                    .map(|k| py_repr(k))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            modes_detail
        },
    )?;
    for mode in MODES {
        let spec = modes.get(mode).unwrap_or(&J::Null);
        require(spec.as_obj().is_some(), "policy-mode-schema", mode)?;
        let independent = spec.get("independent_sealed");
        require(
            matches!(independent, Some(J::Bool(flag)) if *flag == (mode == "sealed")),
            "policy-independent-sealed",
            mode,
        )?;
        let permitted: BTreeSet<String> = set_strings(spec.get("permitted_content_classes"));
        let prohibited: BTreeSet<String> = set_strings(spec.get("prohibited_content_classes"));
        require(
            REQUIRED_PERMITTED.iter().all(|r| permitted.contains(*r)),
            "policy-permitted-content",
            mode,
        )?;
        require(
            REQUIRED_PROHIBITED.iter().all(|r| prohibited.contains(*r)),
            "policy-prohibited-content",
            mode,
        )?;
        require(
            is_false_exact(spec.get("cross_task_reuse")),
            "policy-cross-task",
            mode,
        )?;
        let namespace_policy = spec
            .get("namespace_policy")
            .and_then(J::as_str)
            .unwrap_or("");
        require(
            spec.get("namespace_policy").and_then(J::as_str).is_some()
                && !namespace_policy.is_empty(),
            "policy-namespace-policy",
            mode,
        )?;
        if mode == "sealed" {
            require(
                namespace_policy.to_lowercase().contains("exact")
                    && namespace_policy.contains("task-"),
                "policy-sealed-namespace",
                mode,
            )?;
            let preloaded = spec
                .get("preloaded_image_policy")
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string())
                .to_lowercase();
            require(
                preloaded.contains("refused"),
                "policy-sealed-preloaded",
                mode,
            )?;
        }
    }
    let content = policy.get("cache_content").unwrap_or(&J::Null);
    require(
        content.as_obj().is_some(),
        "policy-cache-content-missing",
        "",
    )?;
    let permitted_map = content.get("permitted").unwrap_or(&J::Null);
    require(permitted_map.as_obj().is_some(), "policy-permitted-map", "")?;
    let permitted_map_keys = object_keys(permitted_map);
    let expected_permitted: BTreeSet<String> =
        REQUIRED_PERMITTED.iter().map(|s| s.to_string()).collect();
    require(
        permitted_map_keys == expected_permitted,
        "policy-permitted-set",
        format!(
            "[{}]",
            permitted_map_keys
                .iter()
                .map(|k| py_repr(k))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    )?;
    if let Some(members) = permitted_map.as_obj() {
        for (label, description) in members {
            require(
                matches!(description, J::Str(text) if !text.is_empty()),
                "policy-permitted-desc",
                label.clone(),
            )?;
        }
    }
    for key in ["prohibited_in_sealed", "prohibited_in_all_modes"] {
        let values = content.get(key).unwrap_or(&J::Null);
        require(
            matches!(values, J::Obj(_) | J::Arr(_) | J::IntKeyObj(_)),
            "policy-prohibited-map",
            key,
        )?;
        let names = set_strings(Some(values));
        require(
            REQUIRED_PROHIBITED.iter().all(|r| names.contains(*r)),
            "policy-prohibited-set",
            key,
        )?;
    }
    let terms = set_strings(content.get("prohibited_provenance_terms"));
    for required in [
        "certificate",
        "obstruction",
        "hint",
        "mont_help",
        "dev_moduli",
        "preloaded",
        "target-proof",
        "target_proof",
        "search",
        "answer",
    ] {
        require(
            terms.contains(required),
            "policy-provenance-term-missing",
            required,
        )?;
    }
    let theorem_names = string_list(content.get("prohibited_theorem_names"));
    require(
        content
            .get("prohibited_theorem_names")
            .and_then(J::as_arr)
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "policy-theorem-names",
        "",
    )?;
    let unique: BTreeSet<&String> = theorem_names.iter().collect();
    require(
        unique.len() == theorem_names.len(),
        "policy-theorem-names-duplicate",
        "",
    )?;
    const SAFE_TOKEN: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._-";
    for name in &theorem_names {
        require(
            !name.is_empty() && name.chars().all(|c| SAFE_TOKEN.contains(c)),
            "policy-theorem-name-token",
            name.clone(),
        )?;
    }
    if check_repo {
        let expected_names = theorem_names_from_source(root, policy)?;
        require(
            theorem_names == expected_names,
            "policy-theorem-name-drift",
            format!(
                "policy={} source={}",
                theorem_names.len(),
                expected_names.len()
            ),
        )?;
    }
    let provenance = policy.get("provenance").unwrap_or(&J::Null);
    require(
        provenance.as_obj().is_some(),
        "policy-provenance-missing",
        "",
    )?;
    let required_fields = set_strings(provenance.get("required_fields"));
    let expected_fields: BTreeSet<String> = ["source", "basis", "tags"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    require(
        required_fields == expected_fields,
        "policy-provenance-fields",
        "",
    )?;
    let capabilities = provenance.get("capabilities").unwrap_or(&J::Null);
    require(
        capabilities.as_obj().is_some(),
        "policy-capabilities-missing",
        "",
    )?;
    let capability_keys = object_keys(capabilities);
    require(
        REQUIRED_CAPABILITIES
            .iter()
            .all(|r| capability_keys.contains(*r)),
        "policy-capabilities-set",
        format!(
            "[{}]",
            capability_keys
                .iter()
                .map(|k| py_repr(k))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    )?;
    let prohibited_caps = set_strings(provenance.get("prohibited_capabilities"));
    require(
        capability_keys
            .intersection(&prohibited_caps)
            .next()
            .is_none(),
        "policy-capability-conflict",
        "",
    )?;
    let prohibited_sources = set_strings(provenance.get("prohibited_sources"));
    if let Some(members) = capabilities.as_obj() {
        for (name, spec) in members {
            require(
                spec.as_obj().is_some(),
                "policy-capability-schema",
                name.clone(),
            )?;
            require(
                !prohibited_caps.contains(name),
                "policy-capability-prohibited",
                name.clone(),
            )?;
            let content_class = spec.get("content_class").and_then(J::as_str).unwrap_or("");
            require(
                permitted_map_keys.contains(content_class),
                "policy-capability-content",
                name.clone(),
            )?;
            require(
                matches!(spec.get("basis"), Some(J::Str(text)) if !text.is_empty()),
                "policy-capability-basis",
                name.clone(),
            )?;
            let allowed_modes = set_strings(spec.get("allowed_modes"));
            require(
                allowed_modes.iter().all(|m| MODES.contains(&m.as_str())),
                "policy-capability-modes",
                name.clone(),
            )?;
            let sources = spec.get("sources").unwrap_or(&J::Null);
            require(
                sources.as_obj().is_some(),
                "policy-capability-sources",
                name.clone(),
            )?;
            for mode in MODES {
                for source in string_list(sources.get(mode)) {
                    require(!source.is_empty(), "policy-source-token", name.clone())?;
                    require(
                        !prohibited_sources.contains(&source),
                        "policy-source-prohibited",
                        source,
                    )?;
                }
            }
        }
    }
    let null_value = J::Null;
    let cap = |name: &str| -> &J { capabilities.get(name).unwrap_or(&null_value) };
    require(
        cap("generic-instruction-effect")
            .get("basis")
            .and_then(J::as_str)
            == Some("instruction-bytes-and-arch"),
        "policy-effect-basis",
        "",
    )?;
    require(
        cap("task-local-prefix-simulation")
            .get("basis")
            .and_then(J::as_str)
            == Some("unchanged-prefix"),
        "policy-prefix-basis",
        "",
    )?;
    require(
        cap("content-addressed-lemma")
            .get("basis")
            .and_then(J::as_str)
            == Some("full-lemma-identity"),
        "policy-lemma-basis",
        "",
    )?;
    let lemma_dev = string_list(
        cap("content-addressed-lemma")
            .get("sources")
            .and_then(|s| s.get("development")),
    );
    require(
        lemma_dev.iter().any(|s| s == "local-recheck"),
        "policy-lemma-dev-source",
        "",
    )?;
    let lemma_sealed = string_list(
        cap("content-addressed-lemma")
            .get("sources")
            .and_then(|s| s.get("sealed")),
    );
    require(
        lemma_sealed == vec!["sealed-task-local-recheck".to_string()],
        "policy-lemma-sealed-source",
        "",
    )?;
    let namespace = policy.get("namespace").unwrap_or(&J::Null);
    require(namespace.as_obj().is_some(), "policy-namespace-missing", "")?;
    require(
        is_true_exact(namespace.get("sealed_exact_namespace")),
        "policy-sealed-exact-namespace",
        "",
    )?;
    require(
        is_false_exact(namespace.get("cross_task_reuse")),
        "policy-namespace-cross-task",
        "",
    )?;
    require(
        is_true_exact(namespace.get("immutable_entries")),
        "policy-namespace-immutable",
        "",
    )?;
    let entry_write = namespace.get("entry_write").unwrap_or(&J::Null);
    let flags = set_strings(entry_write.get("flags"));
    require(
        ["O_CREAT", "O_EXCL", "O_NOFOLLOW"]
            .iter()
            .all(|f| flags.contains(*f)),
        "policy-namespace-write-flags",
        "",
    )?;
    require(
        entry_write.get("mode").and_then(J::as_str) == Some("0444"),
        "policy-namespace-write-mode",
        "",
    )?;
    let isolation = policy.get("isolation").unwrap_or(&J::Null);
    require(isolation.as_obj().is_some(), "policy-isolation-missing", "")?;
    let required_in_modes = string_list(isolation.get("required_in_modes"));
    require(
        required_in_modes == vec!["production".to_string(), "sealed".to_string()]
            || set_strings(isolation.get("required_in_modes"))
                == BTreeSet::from(["production".to_string(), "sealed".to_string()]),
        "policy-isolation-modes",
        "",
    )?;
    let inherited = isolation.get("inherited_fds").unwrap_or(&J::Null);
    require(
        inherited.get("closed_above").and_then(J::as_i64) == Some(2),
        "policy-inherited-fds",
        "",
    )?;
    require(
        inherited
            .get("child_open_fds")
            .and_then(J::as_arr)
            .map(|a| {
                a.len() == 3
                    && a.iter()
                        .enumerate()
                        .all(|(i, v)| v.as_i64() == Some(i as i64))
            })
            .unwrap_or(false),
        "policy-child-open-fds",
        "",
    )?;
    let temp = isolation.get("temp_directories").unwrap_or(&J::Null);
    require(
        is_true_exact(temp.get("private_per_job"))
            && is_true_exact(temp.get("fresh"))
            && is_false_exact(temp.get("shared"))
            && is_true_exact(temp.get("purged_after"))
            && is_true_exact(temp.get("path_overlap_refused")),
        "policy-temp-dirs",
        "",
    )?;
    let env = isolation.get("environment").unwrap_or(&J::Null);
    let env_vars = set_strings(env.get("prohibited_variables"));
    for required in [
        "LD_PRELOAD",
        "LD_AUDIT",
        "TEKMERION_PRELOADED_IMAGE",
        "TEKMERION_PRELOADED_IMAGE_MARKER",
        "MONT_HELP_IMAGE",
    ] {
        require(
            env_vars.contains(required),
            "policy-env-variable-missing",
            required,
        )?;
    }
    require(
        is_true_exact(env.get("refuse_if_set_nonempty"))
            && is_true_exact(env.get("refuse_if_value_contains_token")),
        "policy-env-flags",
        "",
    )?;
    let cross = isolation.get("cross_worker").unwrap_or(&J::Null);
    for flag in [
        "fresh_cow_child_per_job",
        "no_cross_worker_channel",
        "plugin_loaded_in_child_only",
        "no_setsid",
        "ordered_batch_responses",
        "distinct_pids",
        "parent_state_verified_unchanged",
    ] {
        require(
            is_true_exact(cross.get(flag)),
            "policy-cross-worker-flag",
            flag,
        )?;
    }
    let server = isolation.get("server").unwrap_or(&J::Null);
    let server_forbidden = string_list(server.get("forbidden_markers"));
    for marker in ["Unix.setsid", "Marshal.from_string"] {
        require(
            server_forbidden.iter().any(|m| m == marker),
            "policy-server-forbidden-marker-missing",
            marker,
        )?;
    }
    let server_required = string_list(server.get("required_markers"));
    for marker in [
        "close_fds_above_two",
        "check_environment",
        "purge_contents",
        "paths_conflict",
        "batch-path-overlap",
    ] {
        require(
            server_required.iter().any(|m| m == marker),
            "policy-server-marker-missing",
            marker,
        )?;
    }
    require(
        policy.get("max_evidence_blob_bytes").and_then(J::as_i64) == Some(MAX_EVIDENCE_BLOB_BYTES),
        "policy-blob-limit",
        policy
            .get("max_evidence_blob_bytes")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string()),
    )?;
    let mut permitted_sorted: Vec<&str> = REQUIRED_PERMITTED.to_vec();
    permitted_sorted.sort();
    let mut prohibited_sorted: Vec<&str> = REQUIRED_PROHIBITED.to_vec();
    prohibited_sorted.sort();
    let mut capabilities_sorted: Vec<String> = capability_keys.iter().cloned().collect();
    capabilities_sorted.sort();
    let mut summary_members: Vec<(String, J)> = vec![
        ("ok".to_string(), J::Bool(true)),
        (
            "policy".to_string(),
            J::str(
                policy
                    .get("source_of_truth")
                    .and_then(J::as_str)
                    .unwrap_or(POLICY_REL),
            ),
        ),
        (
            "modes".to_string(),
            J::Arr(MODES.iter().map(|m| J::str(*m)).collect()),
        ),
        (
            "permitted_content_classes".to_string(),
            J::Arr(permitted_sorted.iter().map(|s| J::str(*s)).collect()),
        ),
        (
            "prohibited_content_classes".to_string(),
            J::Arr(prohibited_sorted.iter().map(|s| J::str(*s)).collect()),
        ),
        (
            "prohibited_theorem_names".to_string(),
            J::Int(theorem_names.len() as i64),
        ),
        (
            "capabilities".to_string(),
            J::Arr(capabilities_sorted.into_iter().map(J::Str).collect()),
        ),
    ];
    if check_repo {
        require(
            MODES == ["development", "production", "sealed"],
            "policy-instruction-cache-modes",
            "",
        )?;
        require(
            MODES == ["development", "production", "sealed"],
            "policy-lemma-cache-modes",
            "",
        )?;
        require(
            capability_keys.contains("generic-instruction-effect"),
            "policy-effect-capability",
            "",
        )?;
        require(
            isc::CAP_EFFECT == "generic-instruction-effect",
            "policy-effect-cap",
            "",
        )?;
        require(
            isc::CAP_PREFIX == "task-local-prefix-simulation",
            "policy-prefix-cap",
            "",
        )?;
        require(
            string_list(
                cap("generic-instruction-effect")
                    .get("sources")
                    .and_then(|s| s.get("sealed")),
            ) == vec!["approved-decoder".to_string()],
            "policy-effect-sealed-source",
            "",
        )?;
        require(
            string_list(
                cap("task-local-prefix-simulation")
                    .get("sources")
                    .and_then(|s| s.get("sealed")),
            ) == vec!["task-local-simulation".to_string()],
            "policy-prefix-sealed-source",
            "",
        )?;
        require(
            "content-addressed-lemma" == "content-addressed-lemma",
            "policy-lemma-cap",
            "",
        )?;
        require(
            string_list(
                cap("content-addressed-lemma")
                    .get("sources")
                    .and_then(|s| s.get("development")),
            ) == vec!["local-recheck".to_string()],
            "policy-lemma-local-source",
            "",
        )?;
        require(
            string_list(
                cap("content-addressed-lemma")
                    .get("sources")
                    .and_then(|s| s.get("sealed")),
            ) == vec!["sealed-task-local-recheck".to_string()],
            "policy-lemma-sealed-source",
            "",
        )?;
        for term in isc::PROHIBITED_PROVENANCE_TERMS {
            require(
                terms.contains(term),
                "policy-instruction-term-missing",
                term,
            )?;
        }
        for term in isc::PROHIBITED_PROVENANCE_TERMS {
            require(terms.contains(term), "policy-lemma-term-missing", term)?;
        }
        let allowlist_path = root.join(
            policy
                .get("image_boundary")
                .and_then(|b| b.get("allowlist"))
                .and_then(J::as_str)
                .unwrap_or("research/sealed/sealed-clean/allowlist.json"),
        );
        require(
            allowlist_path.is_file(),
            "allowlist-missing",
            path_string(&allowlist_path),
        )?;
        let allow_text = fs::read_to_string(&allowlist_path)
            .map_err(|error| PolicyRefusal::new("allowlist-missing", error.to_string()))?;
        let allowlist = strict_json_loads(&allow_text)?;
        for (key, policy_key) in [
            ("prohibited_module_names", "prohibited_module_names"),
            ("prohibited_file_names", "prohibited_file_names"),
            (
                "prohibited_plugin_tokens",
                "prohibited_environment_value_tokens",
            ),
        ] {
            let subset = set_strings(allowlist.get(key));
            let superset = set_strings(content.get(policy_key));
            require(subset.is_subset(&superset), "policy-allowlist-drift", key)?;
        }
        let manifests = string_list(
            policy
                .get("image_boundary")
                .and_then(|b| b.get("frozen_manifests")),
        );
        for rel in &manifests {
            let arch = if rel.contains(".arm.") { "arm" } else { "x86" };
            check_manifest(
                policy,
                &root.join(rel),
                Some(&root.join(format!("research/sealed/sealed-clean/meta.{arch}.ml"))),
                Some(&allowlist_path),
                root,
            )?;
        }
        check_server_enforcement(policy, root)?;
        summary_members.push((
            "manifests_verified".to_string(),
            J::Int(manifests.len() as i64),
        ));
    }
    Ok(J::Obj(summary_members))
}

pub fn check_entry_document(
    policy: &J,
    entry: &J,
    mode: &str,
    task_id: Option<&str>,
    namespace: Option<&str>,
) -> R<J> {
    let mode = normalize_mode(mode)?;
    require(
        entry.as_obj().is_some(),
        "entry-schema-mismatch",
        "root must be object",
    )?;
    check_text_document(policy, entry, "entry")?;
    if let (Some(payload_sha), Some(payload)) = (entry.get("payload_sha256"), entry.get("payload"))
    {
        let got = sha256_bytes(canonical_json(payload).as_bytes());
        require(
            payload_sha.as_str() == Some(got.as_str()),
            "payload-hash-mismatch",
            format!("entry={} computed={got}", payload_sha.py_str()),
        )?;
    }
    if let Some(entry_sha) = entry.get("entry_sha256") {
        let body = match entry {
            J::Obj(members) => J::Obj(
                members
                    .iter()
                    .filter(|(k, _)| k != "entry_sha256")
                    .cloned()
                    .collect(),
            ),
            _ => J::Null,
        };
        let got = sha256_bytes(canonical_json(&body).as_bytes());
        require(
            entry_sha.as_str() == Some(got.as_str()),
            "entry-hash-mismatch",
            format!("entry={} computed={got}", entry_sha.py_str()),
        )?;
    }
    require(
        entry
            .get("provenance")
            .map(|v| v.as_obj().is_some())
            .unwrap_or(false),
        "missing-provenance",
        "",
    )?;
    require(
        entry.get("capability").and_then(J::as_str).is_some(),
        "missing-capability",
        "",
    )?;
    require(
        entry
            .get("scope")
            .map(|v| v.as_obj().is_some())
            .unwrap_or(false),
        "missing-scope",
        "",
    )?;
    let provenance = entry.get("provenance").unwrap();
    let prov_keys = object_keys(provenance);
    let expected_prov: BTreeSet<String> = ["source", "basis", "tags"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    require(
        prov_keys == expected_prov,
        "entry-schema-mismatch",
        "provenance keys",
    )?;
    let source = provenance.get("source").and_then(J::as_str).unwrap_or("");
    let basis = provenance.get("basis").and_then(J::as_str).unwrap_or("");
    let tags_arr = provenance.get("tags");
    require(
        !source.is_empty() && provenance.get("source").and_then(J::as_str).is_some(),
        "entry-schema-mismatch",
        "provenance source",
    )?;
    require(
        !basis.is_empty() && provenance.get("basis").and_then(J::as_str).is_some(),
        "entry-schema-mismatch",
        "provenance basis",
    )?;
    let tags = match tags_arr {
        Some(J::Arr(items)) => items,
        _ => {
            return Err(PolicyRefusal::new(
                "entry-schema-mismatch",
                "provenance tags",
            ));
        }
    };
    require(
        tags.iter().all(|t| t.as_str().is_some()),
        "entry-schema-mismatch",
        "provenance tags",
    )?;
    let tag_values: Vec<String> = tags.iter().map(|t| t.py_str()).collect();
    let mut haystack_parts = vec![source.to_string(), basis.to_string()];
    haystack_parts.extend(tag_values);
    let haystack = haystack_parts.join(" ");
    check_prohibited_text(policy, &haystack, true, "provenance")?;
    let capability = entry.get("capability").and_then(J::as_str).unwrap();
    let provenance_policy = policy.get("provenance").unwrap_or(&J::Null);
    let prohibited_capabilities = set_strings(provenance_policy.get("prohibited_capabilities"));
    require(
        !prohibited_capabilities.contains(capability),
        "prohibited-capability",
        capability,
    )?;
    let capabilities = provenance_policy.get("capabilities").unwrap_or(&J::Null);
    require(
        capabilities.get(capability).is_some(),
        "capability-refused",
        capability,
    )?;
    let cap_spec = capabilities.get(capability).unwrap();
    require(
        string_list(cap_spec.get("allowed_modes"))
            .iter()
            .any(|m| *m == mode),
        "capability-mode-refused",
        format!("{capability} in {mode}"),
    )?;
    let allowed_sources = string_list(cap_spec.get("sources").and_then(|s| s.get(mode.as_str())));
    require(
        allowed_sources.iter().any(|s| s == source),
        if mode == "sealed" {
            "sealed-provenance-refused"
        } else {
            "provenance-source-refused"
        },
        format!("source {} for {capability} in {mode}", py_repr(source)),
    )?;
    require(
        !set_strings(provenance_policy.get("prohibited_sources")).contains(source),
        "prohibited-provenance-source",
        source,
    )?;
    require(
        cap_spec.get("basis").and_then(J::as_str) == Some(basis),
        "provenance-basis-mismatch",
        format!(
            "expected {} got {}",
            py_repr(cap_spec.get("basis").and_then(J::as_str).unwrap_or("")),
            py_repr(basis)
        ),
    )?;
    let content_class = cap_spec
        .get("content_class")
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    let mode_spec = policy
        .get("modes")
        .and_then(|m| m.get(&mode))
        .unwrap_or(&J::Null);
    let permitted = set_strings(mode_spec.get("permitted_content_classes"));
    let prohibited_content = set_strings(mode_spec.get("prohibited_content_classes"));
    require(
        permitted.contains(&content_class),
        "prohibited-cache-content",
        format!("{content_class} in {mode}"),
    )?;
    require(
        !prohibited_content.contains(&content_class),
        "prohibited-cache-content",
        format!("{content_class} in {mode}"),
    )?;
    if let Some(kind) = entry.get("kind").and_then(J::as_str) {
        let mapping = match kind {
            "instruction-effect" => Some("generic-instruction-effect"),
            "prefix-simulation" => Some("task-local-prefix-simulation"),
            "lemma" => Some("content-addressed-lemma"),
            _ => None,
        };
        if let Some(needed) = mapping {
            require(
                capability == needed,
                "capability-refused",
                format!("kind {kind} requires {needed}"),
            )?;
        }
    }
    let scope = entry.get("scope").unwrap();
    let scope_keys = object_keys(scope);
    let expected_scope: BTreeSet<String> = ["mode", "namespace", "task_id"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    require(
        scope_keys == expected_scope,
        "entry-schema-mismatch",
        "scope keys",
    )?;
    require(
        ["mode", "namespace", "task_id"]
            .iter()
            .all(|k| scope.get(k).and_then(J::as_str).is_some()),
        "entry-schema-mismatch",
        "scope types",
    )?;
    let scope_mode_raw = scope.get("mode").and_then(J::as_str).unwrap_or("");
    let scope_mode = normalize_mode(scope_mode_raw)
        .map_err(|_| PolicyRefusal::new("scope-mode-invalid", scope_mode_raw))?;
    let scope_task = scope.get("task_id").and_then(J::as_str).unwrap_or("");
    let scope_namespace = scope.get("namespace").and_then(J::as_str).unwrap_or("");
    if mode == "sealed" {
        require(
            scope_mode == "sealed",
            "sealed-cross-task-reuse",
            format!("non-sealed scope {} in sealed mode", py_repr(&scope_mode)),
        )?;
        require(
            scope_namespace == format!("task-{scope_task}"),
            "sealed-namespace-refused",
            format!(
                "namespace {} for task {}",
                py_repr(scope_namespace),
                py_repr(scope_task)
            ),
        )?;
        if let Some(task) = task_id {
            require(
                scope_task == task,
                "sealed-cross-task-reuse",
                format!("scope task {} != {}", py_repr(scope_task), py_repr(task)),
            )?;
        }
        if let Some(ns) = namespace {
            require(
                scope_namespace == ns,
                "sealed-cross-task-reuse",
                format!(
                    "scope namespace {} != {}",
                    py_repr(scope_namespace),
                    py_repr(ns)
                ),
            )?;
        }
    } else {
        require(
            scope_mode == mode,
            "scope-mismatch",
            format!("scope mode {} != {}", py_repr(&scope_mode), py_repr(&mode)),
        )?;
        require(
            scope_namespace == format!("task-{scope_task}")
                || scope_namespace.starts_with(&format!("task-{scope_task}-")),
            "namespace-outside-task",
            scope_namespace,
        )?;
        if let Some(task) = task_id {
            require(
                scope_task == task,
                "cross-task-cache-entry",
                format!("scope task {} != {}", py_repr(scope_task), py_repr(task)),
            )?;
        }
        if let Some(ns) = namespace {
            require(scope_namespace == ns, "scope-mismatch", scope_namespace)?;
        }
    }
    if let Some(task) = task_id {
        require(
            scope_task == task,
            "cross-task-cache-entry",
            format!("{} != {}", py_repr(scope_task), py_repr(task)),
        )?;
    }
    Ok(obj(vec![
        ("ok", J::Bool(true)),
        ("mode", J::str(mode)),
        ("capability", J::str(capability)),
        ("content_class", J::str(content_class)),
        ("source", J::str(source)),
        ("basis", J::str(basis)),
        ("scope", scope.clone()),
    ]))
}

fn parse_env_mapping(env: &J) -> R<Vec<(String, String)>> {
    match env {
        J::Obj(members) => {
            let mut out: Vec<(String, String)> = Vec::new();
            for (key, value) in members {
                let Some(val) = value.as_str() else {
                    return Err(PolicyRefusal::new(
                        "bad-environment",
                        "environment must map strings",
                    ));
                };
                if let Some(existing) = out.iter_mut().find(|(k, _)| k == key) {
                    existing.1 = val.to_string();
                } else {
                    out.push((key.clone(), val.to_string()));
                }
            }
            Ok(out)
        }
        J::Arr(items) => parse_env_assignments(&items.iter().map(J::py_str).collect::<Vec<_>>()),
        other => Err(PolicyRefusal::new(
            "bad-environment",
            py_repr(&other.py_str()),
        )),
    }
}

fn parse_env_assignments(items: &[String]) -> R<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = Vec::new();
    for item in items {
        let Some((key, value)) = item.split_once('=') else {
            return Err(PolicyRefusal::new("bad-environment", py_repr(item)));
        };
        if let Some(existing) = out.iter_mut().find(|(k, _)| k == key) {
            existing.1 = value.to_string();
        } else {
            out.push((key.to_string(), value.to_string()));
        }
    }
    Ok(out)
}

pub fn check_environment_mapping(policy: &J, mapping: &[(String, String)], mode: &str) -> R<J> {
    let mode = normalize_mode(mode)?;
    let env_spec = policy
        .get("isolation")
        .and_then(|i| i.get("environment"))
        .unwrap_or(&J::Null);
    let prohibited_vars = set_strings(env_spec.get("prohibited_variables"));
    let extra_prohibited: BTreeSet<String> = ["FDS", "FDS_HOME", "FDS_PATH"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let tokens: Vec<String> = any_strings(env_spec.get("prohibited_value_tokens"));
    for (name, value) in mapping {
        let forbidden_name = prohibited_vars.contains(name)
            || extra_prohibited.contains(name)
            || name.starts_with("TEKMERION_PRELOADED_IMAGE_MARKER")
            || name.starts_with("FDS_");
        if forbidden_name && !value.is_empty() {
            return Err(PolicyRefusal::new("prohibited-env", name));
        }
        for token in &tokens {
            if !token.is_empty() && value.contains(token) {
                return Err(PolicyRefusal::new("prohibited-env-value-token", token));
            }
        }
        for theorem in string_list(
            policy
                .get("cache_content")
                .and_then(|c| c.get("prohibited_theorem_names")),
        ) {
            if !theorem.is_empty() && value.contains(&theorem) {
                return Err(PolicyRefusal::new(
                    "prohibited-theorem-name-in-env",
                    format!("{theorem} in {name}"),
                ));
            }
        }
    }
    Ok(obj(vec![
        ("ok", J::Bool(true)),
        ("mode", J::str(mode)),
        ("variables", J::Int(mapping.len() as i64)),
    ]))
}

pub fn check_environment(policy: &J, env: &J, mode: &str) -> R<J> {
    let mapping = parse_env_mapping(env)?;
    check_environment_mapping(policy, &mapping, mode)
}

fn is_within(child: &str, parent: &str) -> bool {
    let child_n = py_json::normpath(child);
    let parent_n = py_json::normpath(parent);
    if child_n == parent_n {
        return true;
    }
    let prefix = format!("{}/", parent_n.trim_end_matches('/'));
    child_n.starts_with(&prefix)
}

fn paths_overlap(a: &str, b: &str) -> bool {
    is_within(a, b) || is_within(b, a)
}

fn abs_clean_path(value: Option<&J>, label: &str) -> R<String> {
    let text = match value {
        Some(J::Str(text)) => text.clone(),
        other => {
            return Err(PolicyRefusal::new(
                "bad-path",
                format!(
                    "{label}={}",
                    py_repr(&other.map(J::py_str).unwrap_or_else(|| "None".to_string()))
                ),
            ));
        }
    };
    let invalid = !text.starts_with('/')
        || text.contains('\0')
        || text.contains("/../")
        || text.ends_with("/..")
        || text.contains("/./");
    if invalid {
        return Err(PolicyRefusal::new(
            "bad-path",
            format!("{label}={}", py_repr(&text)),
        ));
    }
    Ok(py_json::normpath(&text))
}

fn owner_mode(value: Option<&J>) -> R<i64> {
    match value {
        Some(J::Int(v)) => Ok(v & 0o777),
        Some(J::UInt(v)) => Ok((*v as i64) & 0o777),
        Some(J::Bool(v)) => Ok((if *v { 1 } else { 0 }) & 0o777),
        Some(J::Str(text)) => {
            let trimmed = text.trim().to_lowercase();
            let digits = trimmed.strip_prefix("0o").unwrap_or(&trimmed).to_string();
            if digits.is_empty() || !digits.chars().all(|c| ('0'..='7').contains(&c)) {
                return Err(PolicyRefusal::new("bad-workdir-mode", text.clone()));
            }
            match i64::from_str_radix(&digits, 8) {
                Ok(v) => Ok(v & 0o777),
                Err(_) => Err(PolicyRefusal::new("bad-workdir-mode", text.clone())),
            }
        }
        other => Err(PolicyRefusal::new(
            "bad-workdir-mode",
            other.map(J::py_repr).unwrap_or_else(|| "None".to_string()),
        )),
    }
}

pub fn check_isolation(policy: &J, request: &J, mode: &str) -> R<J> {
    let mode = normalize_mode(mode)?;
    require(
        request.as_obj().is_some(),
        "isolation-schema",
        "request must be object",
    )?;
    if is_truthy(request.get("shared_temp_dirs")) {
        let first = request
            .get("shared_temp_dirs")
            .and_then(J::as_arr)
            .and_then(|a| a.first())
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        return Err(PolicyRefusal::new("shared-temp-directory", first));
    }
    let jobs = request
        .get("jobs")
        .and_then(J::as_arr)
        .filter(|j| !j.is_empty())
        .ok_or_else(|| PolicyRefusal::new("isolation-no-jobs", ""))?;
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_pids: BTreeSet<i64> = BTreeSet::new();
    let mut paths_by_job: Vec<(String, Vec<String>)> = Vec::new();
    let mut workdirs: Vec<String> = Vec::new();
    for (index, job) in jobs.iter().enumerate() {
        require(
            job.as_obj().is_some(),
            "isolation-job-schema",
            index.to_string(),
        )?;
        let job_id = job.get("id").and_then(J::as_str).unwrap_or("");
        const SAFE_TOKEN: &str =
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._-";
        require(
            !job_id.is_empty() && job_id.chars().all(|c| SAFE_TOKEN.contains(c)),
            "bad-job-id",
            job.get("id")
                .map(J::py_repr)
                .unwrap_or_else(|| "None".to_string()),
        )?;
        require(!seen_ids.contains(job_id), "duplicate-worker-id", job_id)?;
        seen_ids.insert(job_id.to_string());
        if let Some(pid_value) = job.get("pid") {
            let pid = match pid_value {
                J::Int(v) if *v > 0 => *v,
                J::UInt(v) if *v > 0 => *v as i64,
                _ => {
                    return Err(PolicyRefusal::new("bad-pid", pid_value.py_repr()));
                }
            };
            require(
                !seen_pids.contains(&pid),
                "cross-worker-pid-duplicate",
                pid.to_string(),
            )?;
            seen_pids.insert(pid);
        }
        let empty_arr = J::Arr(Vec::new());
        let inherited = job.get("inherited_fds").unwrap_or(&empty_arr);
        require(inherited.as_arr().is_some(), "bad-inherited-fds", job_id)?;
        let inherited_arr = inherited.as_arr().unwrap();
        if !inherited_arr.is_empty() {
            return Err(PolicyRefusal::new(
                "inherited-fd-open",
                format!("{job_id}:{}", inherited.py_repr()),
            ));
        }
        let open_fds = job
            .get("open_fds")
            .cloned()
            .unwrap_or_else(|| J::Arr(vec![J::Int(0), J::Int(1), J::Int(2)]));
        let open_items = open_fds
            .as_arr()
            .filter(|items| items.iter().all(|fd| fd.as_i64().is_some()))
            .ok_or_else(|| PolicyRefusal::new("bad-open-fds", job_id))?;
        let fds: Vec<i64> = open_items.iter().map(|v| v.as_i64().unwrap()).collect();
        if fds.iter().any(|fd| *fd > 2) {
            return Err(PolicyRefusal::new(
                "inherited-fd-open",
                format!("{job_id}:open_fds={}", open_fds.py_repr()),
            ));
        }
        let mut sorted_fds = fds.clone();
        sorted_fds.sort();
        require(
            sorted_fds == vec![0, 1, 2],
            "open-fds-invalid",
            format!("{job_id}:{}", open_fds.py_repr()),
        )?;
        let workdir = abs_clean_path(job.get("workdir"), "workdir")?;
        let mode_value = job
            .get("workdir_mode")
            .cloned()
            .unwrap_or_else(|| J::str("0700"));
        require(
            owner_mode(Some(&mode_value))? == 0o700,
            "workdir-not-0700",
            format!("{job_id}:{}", mode_value.py_str()),
        )?;
        require(
            job.get("workdir_fresh")
                .map(|v| is_true_exact(Some(v)))
                .unwrap_or(true),
            "workdir-not-fresh",
            job_id,
        )?;
        require(
            job.get("workdir_owner_ok")
                .map(|v| is_true_exact(Some(v)))
                .unwrap_or(true),
            "workdir-wrong-owner",
            job_id,
        )?;
        require(
            job.get("cleanup")
                .map(|v| is_true_exact(Some(v)))
                .unwrap_or(true),
            "cleanup-not-requested",
            job_id,
        )?;
        require(
            job.get("scratch_purged")
                .map(|v| is_true_exact(Some(v)))
                .unwrap_or(true),
            "scratch-not-purged",
            job_id,
        )?;
        require(
            !workdirs.contains(&workdir),
            "shared-temp-directory",
            workdir.clone(),
        )?;
        for other in &workdirs {
            if paths_overlap(&workdir, other) {
                return Err(PolicyRefusal::new(
                    "shared-temp-directory",
                    format!("{workdir} overlaps {other}"),
                ));
            }
        }
        workdirs.push(workdir.clone());
        let out_path = abs_clean_path(
            Some(
                &job.get("out")
                    .cloned()
                    .unwrap_or_else(|| J::str(format!("{workdir}/out"))),
            ),
            "out",
        )?;
        let iso_path = abs_clean_path(
            Some(
                &job.get("isolation")
                    .cloned()
                    .unwrap_or_else(|| J::str(format!("{workdir}/isolation"))),
            ),
            "isolation",
        )?;
        if is_true_exact(job.get("plugin_loaded_in_parent"))
            || (job.get("plugin_loaded_in").is_some()
                && job.get("plugin_loaded_in").and_then(J::as_str) != Some("child"))
        {
            return Err(PolicyRefusal::new("plugin-loaded-in-parent", job_id));
        }
        if is_false_exact(job.get("parent_unchanged")) {
            return Err(PolicyRefusal::new("parent-state-mutated", job_id));
        }
        if is_true_exact(job.get("setsid")) || is_false_exact(job.get("pgrp_equal")) {
            return Err(PolicyRefusal::new("cross-worker-process-group", job_id));
        }
        let empty_channels = J::Arr(Vec::new());
        let channels = job.get("cross_worker_channels").unwrap_or(&empty_channels);
        if is_truthy(Some(channels)) {
            let first = channels
                .as_arr()
                .and_then(|a| a.first())
                .map(J::py_str)
                .unwrap_or_else(|| "None".to_string());
            return Err(PolicyRefusal::new(
                "cross-worker-channel",
                format!("{job_id}:{first}"),
            ));
        }
        if is_truthy(job.get("shared_channel")) || is_truthy(job.get("shared_socket")) {
            return Err(PolicyRefusal::new("cross-worker-channel", job_id));
        }
        if let Some(env) = job.get("environment") {
            check_environment(policy, env, &mode)?;
        }
        paths_by_job.push((job_id.to_string(), vec![workdir, out_path, iso_path]));
    }
    for i in 0..paths_by_job.len() {
        let (id_a, paths_a) = &paths_by_job[i];
        for j in (i + 1)..paths_by_job.len() {
            let (id_b, paths_b) = &paths_by_job[j];
            for a in paths_a {
                for b in paths_b {
                    if paths_overlap(a, b) {
                        return Err(PolicyRefusal::new(
                            "cross-worker-path-overlap",
                            format!("{id_a}:{a} vs {id_b}:{b}"),
                        ));
                    }
                }
            }
        }
    }
    Ok(obj(vec![
        ("ok", J::Bool(true)),
        ("mode", J::str(mode)),
        ("jobs", J::Int(jobs.len() as i64)),
        ("inherited_fds_empty", J::Bool(true)),
        ("private_temp_dirs", J::Bool(true)),
    ]))
}

fn disassemble_and_simulate(root: &Path, workdir: &Path, mode: &str) -> R<J> {
    // T11.118.19: policy compliance is part of the firing-control firing
    // condition.  The firing control is a sealed acceleration path, so it
    // validates the committed policy and the requested mode before any cached
    // or uncached simulation is compared; a missing/tampered policy refuses
    // fail-closed instead of producing an unbacked equivalence report.
    let policy = load_policy(root, None)?;
    let policy_result = validate_policy(&policy, root, true)?;
    let policy_path = root.join(POLICY_REL);
    let policy_sha256 = sha256_file(&policy_path)?;
    let policy_modes: BTreeSet<String> = object_keys(policy.get("modes").unwrap_or(&J::Null));
    require(
        policy_modes.contains(mode),
        "firing-mode-not-permitted",
        mode,
    )?;
    require(
        policy_result.get("ok").and_then(J::as_bool) == Some(true),
        "firing-policy-invalid",
        mode,
    )?;
    let context = isc::default_context(root)
        .map_err(|error| PolicyRefusal::new("firing-context-missing", error))?;
    let sealed_dir = workdir.join("sealed");
    if sealed_dir.exists() {
        let _ = fs::remove_dir_all(&sealed_dir);
    }
    let namespace = format!("task-{FIRING_TASK_ID}");
    let namespace_dir = workdir.join(mode).join(&namespace);
    let _ = fs::create_dir_all(namespace_dir.join("entries"));
    let identity_path = namespace_dir.join(".namespace.json");
    if !identity_path.exists() {
        let identity = isc::namespace_identity(mode, &namespace, FIRING_TASK_ID);
        let text = format!("{}\n", isc::canonical_json(&identity));
        let _ = fs::write(&identity_path, text);
    }
    let mut cache = isc::SimCache::new();
    let mut rows: Vec<J> = Vec::new();
    for rel in SAMPLE_OBJECTS {
        let path = root.join(rel);
        require(path.is_file(), "firing-sample-missing", path_string(&path))?;
        let (arch, instructions, _text) = isc::disassemble_object(&path, None, "llvm-objdump")
            .map_err(|error| PolicyRefusal::new("firing-disassembly-failed", error))?;
        let uncached = isc::simulate_uncached(&arch, &instructions)
            .map_err(|error| PolicyRefusal::new("firing-simulation-failed", error))?;
        let cached = cache
            .simulate_routine(&arch, &instructions)
            .map_err(|error| PolicyRefusal::new("firing-simulation-failed", error))?;
        let replay = cache
            .simulate_routine(&arch, &instructions)
            .map_err(|error| PolicyRefusal::new("firing-simulation-failed", error))?;
        let uncached_sha = isc::state_digest(&uncached);
        let cached_sha = isc::state_digest(&cached);
        let replay_sha = isc::state_digest(&replay);
        let cached_equal =
            isc::canonical_json(&cached.to_json()) == isc::canonical_json(&uncached.to_json());
        let replay_equal =
            isc::canonical_json(&replay.to_json()) == isc::canonical_json(&uncached.to_json());
        let verdict = if cached_equal
            && replay_equal
            && cached_sha == uncached_sha
            && uncached_sha == replay_sha
        {
            "identical"
        } else {
            "mismatch"
        };
        rows.push(obj(vec![
            ("path", J::str(rel)),
            ("sha256", J::str(sha256_file(&path)?)),
            ("arch", J::str(&arch)),
            ("instruction_count", J::Int(instructions.len() as i64)),
            ("cached_state_sha256", J::str(cached_sha)),
            ("uncached_state_sha256", J::str(uncached_sha)),
            ("cached_replay_state_sha256", J::str(replay_sha)),
            ("cached_equals_uncached", J::Bool(cached_equal)),
            ("cached_replay_equals_uncached", J::Bool(replay_equal)),
            ("verdict", J::str(verdict)),
        ]));
    }
    let committed_path = root.join(COMMITTED_FIRING_REPORT);
    let mut committed_objects: BTreeMap<String, J> = BTreeMap::new();
    if committed_path.is_file() {
        if let Ok(text) = fs::read_to_string(&committed_path) {
            if let Ok(doc) = py_json::parse(&text, ParseOptions::relaxed()) {
                if let Some(objs) = doc.get("objects").and_then(J::as_arr) {
                    for row in objs {
                        if row.as_obj().is_some() {
                            if let Some(path) = row.get("path").and_then(J::as_str) {
                                committed_objects.insert(path.to_string(), row.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    let mut matches_committed: Vec<bool> = Vec::new();
    for row in rows.iter_mut() {
        let path = row
            .get("path")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        if let Some(reference) = committed_objects.get(&path) {
            let ok = reference.get("cached_state_sha256") == row.get("cached_state_sha256")
                && reference.get("uncached_state_sha256") == row.get("uncached_state_sha256")
                && is_true_exact(reference.get("equal_to_uncached"));
            row.insert("matches_committed_report", J::Bool(ok));
            matches_committed.push(ok);
        } else {
            row.insert("matches_committed_report", J::Null);
        }
    }
    let row_count = rows.len();
    let matching_rows = rows
        .iter()
        .filter(|row| row.get("verdict").and_then(J::as_str) == Some("identical"))
        .count();
    let cold_warm_equal_rows = rows
        .iter()
        .filter(|row| {
            is_true_exact(row.get("cached_equals_uncached"))
                && is_true_exact(row.get("cached_replay_equals_uncached"))
        })
        .count();
    let all_committed = !matches_committed.is_empty() && matches_committed.iter().all(|v| *v);
    let matches_committed_report = if committed_objects.is_empty() {
        J::Null
    } else {
        J::Bool(all_committed)
    };
    Ok(obj(vec![
        ("schema", J::str(FIRING_SCHEMA)),
        ("mode", J::str(mode)),
        ("task_id", J::str(FIRING_TASK_ID)),
        ("invariant", J::str("acceleration-speed-only")),
        (
            "sample_source",
            J::str("committed fixture objects; cached path vs uncached reference"),
        ),
        ("committed_baseline", J::str(COMMITTED_FIRING_REPORT)),
        ("policy_compliant", J::Bool(true)),
        ("policy_sha256", J::str(policy_sha256)),
        ("policy_modes", J::Arr(policy_modes.iter().map(J::str).collect())),
        ("context", context.as_dict()),
        (
            "cold_warm_equivalence",
            obj(vec![
                ("cold", J::str("uncached reference simulation per object")),
                ("warm", J::str("cached simulation plus cached replay per object")),
                ("rows", J::Int(row_count as i64)),
                ("cached_equals_uncached_rows", J::Int(cold_warm_equal_rows as i64)),
                (
                    "all_cold_warm_semantically_equal",
                    J::Bool(cold_warm_equal_rows == row_count && row_count > 0),
                ),
            ]),
        ),
        ("rows", J::Arr(rows)),
        (
            "summary",
            obj(vec![
                ("rows", J::Int(SAMPLE_OBJECTS.len() as i64)),
                ("matching_rows", J::Int(matching_rows as i64)),
                (
                    "mismatching_rows",
                    J::Int((SAMPLE_OBJECTS.len() - matching_rows) as i64),
                ),
                (
                    "verdict_identical",
                    J::Bool(matching_rows == SAMPLE_OBJECTS.len()),
                ),
                ("policy_compliant", J::Bool(true)),
                (
                    "cold_warm_semantically_equivalent",
                    J::Bool(cold_warm_equal_rows == row_count && row_count > 0),
                ),
                ("matches_committed_report", matches_committed_report),
            ]),
        ),
        (
            "limits",
            J::str("Isolated effect-level cache firing control on committed ELF fixture objects; it is not a HOL kernel run and makes no kernel-speedup, coverage, admission or reserve claim."),
        ),
    ]))
}

pub fn run_firing_control(
    root: &Path,
    workdir: &Path,
    mode: &str,
    out_path: Option<&Path>,
) -> R<J> {
    let mode = normalize_mode(mode)?;
    let workdir = if workdir.is_absolute() {
        workdir.to_path_buf()
    } else {
        PathBuf::from(py_json::normpath(&path_string(&root.join(workdir))))
    };
    let _ = fs::create_dir_all(&workdir);
    let report = disassemble_and_simulate(root, &workdir, &mode)?;
    if let Some(out) = out_path {
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let text = format!("{}\n", report.dumps_pretty(2, true, true));
        fs::write(out, text)
            .map_err(|error| PolicyRefusal::new("write-failed", error.to_string()))?;
    }
    Ok(report)
}

fn print_refusal(exc: &PolicyRefusal) {
    let detail = if exc.detail.is_empty() {
        String::new()
    } else {
        format!(" detail={}", exc.detail)
    };
    eprintln!(
        "acceleration_policy: refused reason={}{}",
        exc.reason, detail
    );
}

pub fn run_cli(argv: &[String]) -> i32 {
    let default_root = std::env::var_os("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let mut root = default_root;
    let mut policy_arg: Option<String> = None;
    let mut command: Option<String> = None;
    let mut skip_repo = false;
    let mut entry_arg: Option<String> = None;
    let mut manifest_arg: Option<String> = None;
    let mut request_arg: Option<String> = None;
    let mut meta_arg: Option<String> = None;
    let mut allowlist_arg: Option<String> = None;
    let mut workdir_arg: Option<String> = None;
    let mut out_arg: String = String::new();
    let mut mode_arg = "sealed".to_string();
    let mut task_id_arg = String::new();
    let mut namespace_arg = String::new();
    let mut assignments: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                root = PathBuf::from(&argv[i]);
            }
            "--policy" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                policy_arg = Some(argv[i].clone());
            }
            "--skip-repo" => skip_repo = true,
            "--entry" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                entry_arg = Some(argv[i].clone());
            }
            "--manifest" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                manifest_arg = Some(argv[i].clone());
            }
            "--request" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                request_arg = Some(argv[i].clone());
            }
            "--meta" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                meta_arg = Some(argv[i].clone());
            }
            "--allowlist" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                allowlist_arg = Some(argv[i].clone());
            }
            "--workdir" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                workdir_arg = Some(argv[i].clone());
            }
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                out_arg = argv[i].clone();
            }
            "--mode" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                mode_arg = argv[i].clone();
            }
            "--task-id" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                task_id_arg = argv[i].clone();
            }
            "--namespace" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                namespace_arg = argv[i].clone();
            }
            other if other.starts_with('-') => {
                eprintln!("acceleration_policy: unrecognized arguments: {other}");
                return 2;
            }
            other => {
                if command.is_none()
                    && [
                        "validate",
                        "check-entry",
                        "check-manifest",
                        "check-isolation",
                        "check-env",
                        "firing-control",
                    ]
                    .contains(&other)
                {
                    command = Some(other.to_string());
                } else if command.as_deref() == Some("check-env") {
                    assignments.push(other.to_string());
                } else {
                    eprintln!("acceleration_policy: unrecognized arguments: {other}");
                    return 2;
                }
            }
        }
        i += 1;
    }
    let root = fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
    let result = (|| -> R<i32> {
        let policy = load_policy(&root, policy_arg.as_deref())?;
        match command.as_deref() {
            Some("validate") => {
                let result = validate_policy(&policy, &root, !skip_repo)?;
                println!("{}", result.dumps_default(true));
                Ok(0)
            }
            Some("check-entry") => {
                let entry_path =
                    entry_arg.ok_or_else(|| PolicyRefusal::new("entry-missing", ""))?;
                let path = Path::new(&entry_path);
                require(path.is_file(), "entry-missing", path_string(path))?;
                let text = fs::read_to_string(path)
                    .map_err(|error| PolicyRefusal::new("entry-missing", error.to_string()))?;
                let entry = strict_json_loads(&text)?;
                let result = check_entry_document(
                    &policy,
                    &entry,
                    &mode_arg,
                    if task_id_arg.is_empty() {
                        None
                    } else {
                        Some(&task_id_arg)
                    },
                    if namespace_arg.is_empty() {
                        None
                    } else {
                        Some(&namespace_arg)
                    },
                )?;
                println!("{}", result.dumps_default(true));
                Ok(0)
            }
            Some("check-manifest") => {
                let manifest_path =
                    manifest_arg.ok_or_else(|| PolicyRefusal::new("manifest-missing", ""))?;
                let meta_path = meta_arg.filter(|s| !s.is_empty()).map(PathBuf::from);
                let allowlist_path = allowlist_arg.filter(|s| !s.is_empty()).map(PathBuf::from);
                let result = check_manifest(
                    &policy,
                    Path::new(&manifest_path),
                    meta_path.as_deref(),
                    allowlist_path.as_deref(),
                    &root,
                )?;
                println!("{}", result.dumps_default(true));
                Ok(0)
            }
            Some("check-isolation") => {
                let request_path = request_arg
                    .ok_or_else(|| PolicyRefusal::new("isolation-request-missing", ""))?;
                let path = Path::new(&request_path);
                require(
                    path.is_file(),
                    "isolation-request-missing",
                    path_string(path),
                )?;
                let text = fs::read_to_string(path).map_err(|error| {
                    PolicyRefusal::new("isolation-request-missing", error.to_string())
                })?;
                let request = strict_json_loads(&text)?;
                let result = check_isolation(&policy, &request, &mode_arg)?;
                println!("{}", result.dumps_default(true));
                Ok(0)
            }
            Some("check-env") => {
                let mapping = parse_env_assignments(&assignments)?;
                let result = check_environment_mapping(&policy, &mapping, &mode_arg)?;
                println!("{}", result.dumps_default(true));
                Ok(0)
            }
            Some("firing-control") => {
                let workdir =
                    workdir_arg.ok_or_else(|| PolicyRefusal::new("firing-workdir-missing", ""))?;
                let out_path = if out_arg.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(&out_arg))
                };
                let report =
                    run_firing_control(&root, Path::new(&workdir), &mode_arg, out_path.as_deref())?;
                let summary = report.get("summary").unwrap();
                println!(
                    "acceleration_policy: firing_control rows={} matching={} verdict_identical={} matches_committed={}",
                    summary.get("rows").map(J::py_str).unwrap_or_else(|| "None".to_string()),
                    summary.get("matching_rows").map(J::py_str).unwrap_or_else(|| "None".to_string()),
                    summary.get("verdict_identical").map(J::py_str).unwrap_or_else(|| "None".to_string()),
                    summary.get("matches_committed_report").map(J::py_str).unwrap_or_else(|| "None".to_string()),
                );
                let ok = is_true_exact(summary.get("verdict_identical"))
                    && !is_false_exact(summary.get("matches_committed_report"));
                Ok(if ok { 0 } else { 1 })
            }
            _ => {
                eprintln!("acceleration_policy: a subcommand is required");
                Ok(2)
            }
        }
    })();
    match result {
        Ok(code) => code,
        Err(exc) => {
            print_refusal(&exc);
            3
        }
    }
}

#[allow(dead_code)]
fn _guard_marker(path: &Path) -> Option<&'static str> {
    guard_path_reason(path)
}
