//! T11.137.7: hash-only allowlist for locked s2n-bignum `base.ml` shared
//! machine-semantics loaders (decision 0042 boundary).
//!
//! The locked proof trees `.bench/s2n-bignum/<arch>/proofs` are never unlocked
//! or read.  This module validates a committed allowlist whose entries record
//! the digest and byte length of the digest-matching readable loader copies
//! (`.bench/dropin/<arch>/proofs/base.ml`) together with the recorded accepted
//! observation source/digest.  A locked allowance is returned only when the
//! live `.bench/s2n-bignum/<arch>/proofs/base.ml` is not readable (metadata
//! only) and the allowlist supplies a matching entry for that arch/path.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};

pub const SCHEMA: &str = "tekmerion.isa-semantics-model-allowlist/v1";
pub const TASK: &str = "T11.137.7";
pub const REL: &str = "research/axis-a/isa-semantics-model-allowlist.json";
pub const CLASSIFICATION: &str = "shared_machine_semantics_loader_no_proofs";

const ENTRY_FIELDS: [&str; 8] = [
    "arch",
    "path",
    "sha256",
    "bytes",
    "classification",
    "hash_match_source",
    "recorded_observation_source",
    "recorded_observation_sha256",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub arch: String,
    pub path: String,
    pub sha256: String,
    pub bytes: i64,
    pub classification: String,
    pub hash_match_source: String,
    pub recorded_observation_source: String,
    pub recorded_observation_sha256: String,
}

#[derive(Debug, Clone)]
pub struct Allowlist {
    pub task: String,
    pub description: String,
    pub entries: Vec<Entry>,
}

fn is_hex64_lower(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn allowed_arch(arch: &str) -> bool {
    arch == "arm" || arch == "x86"
}

fn required_string(
    map: &std::collections::BTreeMap<String, Json>,
    key: &str,
    context: &str,
) -> Result<String, String> {
    map.get(key)
        .and_then(Json::as_str)
        .map(|s| s.to_string())
        .ok_or_else(|| format!("allowlist-malformed:{context}:missing-string:{key}"))
}

/// Strictly parse and validate an allowlist document.
pub fn parse(text: &str) -> Result<Allowlist, String> {
    let doc = json::parse_exact(text.as_bytes())
        .map_err(|error| format!("allowlist-malformed:json:{error}"))?;
    let map = doc
        .as_obj()
        .ok_or_else(|| "allowlist-malformed:root-not-object".to_string())?;
    for key in map.keys() {
        if !matches!(key.as_str(), "schema" | "task" | "description" | "entries") {
            return Err(format!("allowlist-malformed:unexpected-root-field:{key}"));
        }
    }
    let schema = map
        .get("schema")
        .and_then(Json::as_str)
        .ok_or_else(|| "allowlist-malformed:missing-schema".to_string())?;
    if schema != SCHEMA {
        return Err(format!("allowlist-malformed:schema:{schema}"));
    }
    let task = map
        .get("task")
        .and_then(Json::as_str)
        .ok_or_else(|| "allowlist-malformed:missing-task".to_string())?
        .to_string();
    if task != TASK {
        return Err(format!("allowlist-malformed:task:{task}"));
    }
    let description = map
        .get("description")
        .and_then(Json::as_str)
        .ok_or_else(|| "allowlist-malformed:missing-description".to_string())?
        .to_string();
    if description.trim().is_empty() {
        return Err("allowlist-malformed:empty-description".to_string());
    }
    let rows = map
        .get("entries")
        .and_then(Json::as_array)
        .ok_or_else(|| "allowlist-malformed:missing-entries".to_string())?;
    if rows.is_empty() {
        return Err("allowlist-malformed:empty-entries".to_string());
    }
    let mut entries = Vec::with_capacity(rows.len());
    let mut seen_arch: BTreeSet<String> = BTreeSet::new();
    let mut seen_path: BTreeSet<String> = BTreeSet::new();
    let mut seen_sha: BTreeSet<String> = BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        let context = format!("entry[{index}]");
        let fields = row
            .as_obj()
            .ok_or_else(|| format!("allowlist-malformed:{context}:not-object"))?;
        for key in fields.keys() {
            if !ENTRY_FIELDS.contains(&key.as_str()) {
                return Err(format!(
                    "allowlist-malformed:{context}:unexpected-field:{key}"
                ));
            }
        }
        let arch = required_string(fields, "arch", &context)?;
        if !allowed_arch(&arch) {
            return Err(format!("allowlist-malformed:{context}:unknown-arch:{arch}"));
        }
        let path = required_string(fields, "path", &context)?;
        let expected_path = format!("{arch}/proofs/base.ml");
        if path != expected_path {
            return Err(format!(
                "allowlist-malformed:{context}:path-mismatch:{path}!={expected_path}"
            ));
        }
        let sha256 = required_string(fields, "sha256", &context)?;
        if !is_hex64_lower(&sha256) {
            return Err(format!("allowlist-malformed:{context}:bad-sha256:{sha256}"));
        }
        let bytes = fields
            .get("bytes")
            .and_then(Json::as_i64)
            .ok_or_else(|| format!("allowlist-malformed:{context}:missing-bytes"))?;
        if bytes <= 0 || bytes > 16 * 1024 * 1024 {
            return Err(format!("allowlist-malformed:{context}:bad-bytes:{bytes}"));
        }
        let classification = required_string(fields, "classification", &context)?;
        if classification != CLASSIFICATION {
            return Err(format!(
                "allowlist-malformed:{context}:unknown-classification:{classification}"
            ));
        }
        let hash_match_source = required_string(fields, "hash_match_source", &context)?;
        let expected_source = format!(".bench/dropin/{arch}/proofs/base.ml");
        if hash_match_source != expected_source {
            return Err(format!(
                "allowlist-malformed:{context}:hash-match-source:{hash_match_source}"
            ));
        }
        let recorded_observation_source =
            required_string(fields, "recorded_observation_source", &context)?;
        if !recorded_observation_source.starts_with("research/axis-a/observations/")
            || !recorded_observation_source.ends_with("/observation.json")
            || recorded_observation_source.contains("..")
        {
            return Err(format!(
                "allowlist-malformed:{context}:recorded-observation-source:{recorded_observation_source}"
            ));
        }
        let recorded_observation_sha256 =
            required_string(fields, "recorded_observation_sha256", &context)?;
        if !is_hex64_lower(&recorded_observation_sha256) {
            return Err(format!(
                "allowlist-malformed:{context}:bad-observation-sha256:{recorded_observation_sha256}"
            ));
        }
        if !seen_arch.insert(arch.clone()) {
            return Err(format!("allowlist-duplicate:arch:{arch}"));
        }
        if !seen_path.insert(path.clone()) {
            return Err(format!("allowlist-duplicate:path:{path}"));
        }
        if !seen_sha.insert(sha256.clone()) {
            return Err(format!("allowlist-duplicate:sha256:{sha256}"));
        }
        entries.push(Entry {
            arch,
            path,
            sha256,
            bytes,
            classification,
            hash_match_source,
            recorded_observation_source,
            recorded_observation_sha256,
        });
    }
    Ok(Allowlist {
        task,
        description,
        entries,
    })
}

/// Load the committed allowlist from `root`.  A missing file yields `Ok(None)`;
/// unreadable or malformed content is refused.
pub fn load_optional(root: &Path) -> Result<Option<Allowlist>, String> {
    let path = root.join(REL);
    match fs::read_to_string(&path) {
        Ok(text) => parse(&text).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("allowlist-unreadable:{}: {error}", path.display())),
    }
}

impl Allowlist {
    pub fn entry_for(&self, arch: &str) -> Option<&Entry> {
        if !allowed_arch(arch) {
            return None;
        }
        let expected_path = format!("{arch}/proofs/base.ml");
        self.entries
            .iter()
            .find(|entry| entry.arch == arch && entry.path == expected_path)
    }
}

/// Repo-relative locked path for an arch (`None` for unknown arch).
pub fn locked_base_ml_rel(arch: &str) -> Option<String> {
    if allowed_arch(arch) {
        Some(format!(".bench/s2n-bignum/{arch}/proofs/base.ml"))
    } else {
        None
    }
}

/// Return the allowance for `arch` only when the live locked `base.ml` path is
/// not readable (metadata-only check; the locked file is never read).
pub fn locked_allowance(root: &Path, arch: &str) -> Result<Option<Entry>, String> {
    let Some(locked_rel) = locked_base_ml_rel(arch) else {
        return Ok(None);
    };
    let live = root.join(&locked_rel);
    if fs::metadata(&live).is_ok() {
        return Ok(None);
    }
    let Some(allowlist) = load_optional(root)? else {
        return Ok(None);
    };
    Ok(allowlist.entry_for(arch).cloned())
}

/// Lookup by requested locked `base.ml` path: returns the allowance only when
/// the path matches the requested arch's locked path and that live path is not
/// readable (locked).
pub fn allowance_for_locked_path(
    root: &Path,
    arch: &str,
    locked_rel_path: &str,
) -> Result<Option<Entry>, String> {
    let Some(expected) = locked_base_ml_rel(arch) else {
        return Ok(None);
    };
    if locked_rel_path != expected {
        return Ok(None);
    }
    locked_allowance(root, arch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn sample() -> String {
        r#"{
  "schema": "tekmerion.isa-semantics-model-allowlist/v1",
  "task": "T11.137.7",
  "description": "fixture",
  "entries": [
    {
      "arch": "arm",
      "path": "arm/proofs/base.ml",
      "sha256": "4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0",
      "bytes": 3174,
      "classification": "shared_machine_semantics_loader_no_proofs",
      "hash_match_source": ".bench/dropin/arm/proofs/base.ml",
      "recorded_observation_source": "research/axis-a/observations/arm__demo__THM/observation.json",
      "recorded_observation_sha256": "62b760090a38f9c7f0771df9024873248faf451b2d2b15cc8ef71e6cc7921cdc"
    }
  ]
}"#
        .replace(",}", "}")
    }

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "tekmerion-t11-137-allow-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_and_validates_sample() {
        let allow = parse(&sample()).expect("valid allowlist");
        assert_eq!(allow.task, TASK);
        assert_eq!(allow.entries.len(), 1);
        let entry = allow.entry_for("arm").expect("arm entry");
        assert_eq!(entry.bytes, 3174);
        assert_eq!(entry.classification, CLASSIFICATION);
        assert!(allow.entry_for("x86").is_none());
        assert!(allow.entry_for("mips").is_none());
    }

    #[test]
    fn refuses_malformed_duplicate_tamper_and_unknown_classification() {
        assert!(parse("{}").unwrap_err().contains("missing-schema"));
        assert!(parse(&sample().replace(SCHEMA, "wrong"))
            .unwrap_err()
            .contains("schema"));
        assert!(parse(&sample().replace(TASK, "T11.999.9"))
            .unwrap_err()
            .contains("task"));
        assert!(
            parse(&sample().replace("arm/proofs/base.ml", "x86/proofs/base.ml"))
                .unwrap_err()
                .contains("path-mismatch")
        );
        assert!(parse(&sample().replace("4e08e32c", "zz08e32c"))
            .unwrap_err()
            .contains("bad-sha256"));
        assert!(parse(&sample().replace("\"bytes\": 3174", "\"bytes\": 0"))
            .unwrap_err()
            .contains("bad-bytes"));
        assert!(parse(&sample().replace(CLASSIFICATION, "proof_like"))
            .unwrap_err()
            .contains("unknown-classification"));
        let dup = sample().replace("\"entries\": [", "\"entries\": [").replace(
            "    }\n  ]",
            "    },\n    {\n      \"arch\": \"arm\", \"path\": \"arm/proofs/base.ml\", \"sha256\": \"4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0\", \"bytes\": 3174, \"classification\": \"shared_machine_semantics_loader_no_proofs\", \"hash_match_source\": \".bench/dropin/arm/proofs/base.ml\", \"recorded_observation_source\": \"research/axis-a/observations/arm__demo__THM/observation.json\", \"recorded_observation_sha256\": \"62b760090a38f9c7f0771df9024873248faf451b2d2b15cc8ef71e6cc7921cdc\"\n    }\n  ]",
        );
        assert!(parse(&dup).unwrap_err().contains("duplicate"));
        assert!(parse(&sample().replace(
            "\"description\": \"fixture\",",
            "\"extra\": 1, \"description\": \"fixture\","
        ))
        .unwrap_err()
        .contains("unexpected-root-field"));
    }

    #[test]
    fn locked_allowance_requires_unreadable_live_path_and_matching_entry() {
        let root = temp_dir("locked");
        fs::create_dir_all(root.join("research/axis-a")).unwrap();
        fs::write(root.join(REL), sample()).unwrap();
        // Missing live path (not readable) => allowance applies.
        let allowance = locked_allowance(&root, "arm").unwrap().expect("allowance");
        assert_eq!(allowance.arch, "arm");
        assert!(
            allowance_for_locked_path(&root, "arm", ".bench/s2n-bignum/arm/proofs/base.ml")
                .unwrap()
                .is_some()
        );
        assert!(
            allowance_for_locked_path(&root, "arm", ".bench/s2n-bignum/x86/proofs/base.ml")
                .unwrap()
                .is_none()
        );
        // Readable live path => no allowance is returned.
        let live = root.join(".bench/s2n-bignum/arm/proofs/base.ml");
        fs::create_dir_all(live.parent().unwrap()).unwrap();
        fs::write(&live, b"readable").unwrap();
        assert!(locked_allowance(&root, "arm").unwrap().is_none());
        // No matching entry for x86 => none (blocker remains).
        let _ = fs::remove_dir_all(&root);
        let root = temp_dir("missing-entry");
        fs::create_dir_all(root.join("research/axis-a")).unwrap();
        fs::write(root.join(REL), sample()).unwrap();
        assert!(locked_allowance(&root, "x86").unwrap().is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_allowlist_is_optional_but_malformed_is_refused() {
        let root = temp_dir("optional");
        assert!(load_optional(&root).unwrap().is_none());
        assert!(locked_allowance(&root, "arm").unwrap().is_none());
        fs::create_dir_all(root.join("research/axis-a")).unwrap();
        fs::write(root.join(REL), "{not json").unwrap();
        assert!(load_optional(&root).unwrap_err().contains("malformed"));
        assert!(locked_allowance(&root, "arm")
            .unwrap_err()
            .contains("malformed"));
        let _ = fs::remove_dir_all(&root);
    }
}
