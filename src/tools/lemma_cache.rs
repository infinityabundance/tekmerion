//! Native port of `tools/lemma_cache.py` (T11.131.7d).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::instruction_sim_cache::json_eq_py;
use crate::tools::py_json::{self, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const PROTOCOL: &str = "tekmerion-lemma-cache/v1";
pub const SCHEMA_VERSION: u64 = 1;
pub const ALGORITHM_VERSION: &str = "lemma-cache-incremental-v1";
pub const KIND_LEMMA: &str = "lemma";
pub const CAP_LEMMA: &str = "content-addressed-lemma";
pub const PROVENANCE_BASIS: &str = "full-lemma-identity";
pub const PROVENANCE_SOURCE_LOCAL: &str = "local-recheck";
pub const PROVENANCE_SOURCE_SEALED: &str = "sealed-task-local-recheck";
pub const MODES: &[&str] = &["development", "production", "sealed"];
pub const GRAPH_SCHEMA: &str = "tekmerion.lemma-graph/v1";
pub const REPORT_SCHEMA: &str = "tekmerion.lemma-recheck-report/v1";
pub const DEMO_SCHEMA: &str = "tekmerion.lemma-cache-demo-report/1";
pub const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
pub const RESULT_KEYS: &[&str] = &["status", "proof_digest", "steps", "axioms_used"];
pub const MATERIAL_KEYS: &[&str] = &[
    "protocol",
    "schema_version",
    "algorithm_version",
    "kind",
    "statement_digest",
    "dependency_closure",
    "semantics_digest",
    "type_context_digest",
    "definition_context_digest",
    "axiom_policy",
    "checker_id",
    "checker_digest",
    "algorithm_digest",
];
pub const PROHIBITED_PROVENANCE_TERMS: &[&str] = &[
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
];
pub const EVIDENCE_KEYS_REL: &str = "research/axis-a/evidence-keys.csv";
pub const KERNEL_LEMMAS_REL: &str = "research/axis-a/kernel-lemmas.json";
pub const CONSERVATION_LEMMAS_REL: &str = "research/axis-a/conservation-lemmas.json";

#[derive(Debug, Clone)]
pub enum LemmaError {
    NotFound,
    Exists,
    Refusal { reason: String, detail: String },
    Message(String),
}

impl LemmaError {
    fn refusal(reason: &str, detail: impl Into<String>) -> Self {
        LemmaError::Refusal {
            reason: reason.to_string(),
            detail: detail.into(),
        }
    }
    fn message(message: impl Into<String>) -> Self {
        LemmaError::Message(message.into())
    }
}

impl std::fmt::Display for LemmaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LemmaError::NotFound => write!(f, "file not found"),
            LemmaError::Exists => write!(f, "file exists"),
            LemmaError::Refusal { reason, detail } => {
                if detail.is_empty() {
                    write!(f, "{reason}")
                } else {
                    write!(f, "{reason}: {detail}")
                }
            }
            LemmaError::Message(message) => write!(f, "{message}"),
        }
    }
}

fn json_error_message(error: &JsonError) -> String {
    match error {
        JsonError::Malformed(reason) => reason.clone(),
        JsonError::DuplicateKey(key) => format!("duplicate key {key:?}"),
        JsonError::UnsupportedFloat(token) => format!("unsupported float {token}"),
        JsonError::InvalidConstant(token) => format!("invalid constant {token}"),
    }
}

fn is_lower_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_hex64(value: &str, label: &str) -> Result<(), String> {
    if is_lower_hex64(value) {
        Ok(())
    } else {
        Err(format!(
            "{label} must be a lower-case 64-hex SHA-256 digest"
        ))
    }
}

fn validate_token(value: &str, label: &str) -> Result<(), String> {
    let safe = !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if safe {
        Ok(())
    } else {
        Err(format!(
            "{label} must be a safe token, got {}",
            gov_util::py_repr(value)
        ))
    }
}

pub fn canonical_json(value: &J) -> String {
    value.dumps_canonical(true)
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_text(text: &str) -> String {
    sha256_bytes(text.as_bytes())
}

pub fn sha256_file(path: &Path) -> Result<String, LemmaError> {
    sha256::hex_file(path).map_err(LemmaError::message)
}

pub fn canonical_statement_digest(statement: &str) -> Result<String, String> {
    if statement.trim().is_empty() {
        return Err("statement must be a non-empty string".to_string());
    }
    Ok(sha256_text(statement))
}

pub fn resolve_statement_digest(
    statement: Option<&str>,
    statement_digest: Option<&str>,
) -> Result<String, String> {
    if let (Some(statement), Some(digest)) = (statement, statement_digest) {
        let computed = canonical_statement_digest(statement)?;
        validate_hex64(digest, "statement_digest")?;
        if computed != digest {
            return Err("statement and statement_digest disagree".to_string());
        }
        return Ok(computed);
    }
    if let Some(statement) = statement {
        return canonical_statement_digest(statement);
    }
    if let Some(digest) = statement_digest {
        validate_hex64(digest, "statement_digest")?;
        return Ok(digest.to_string());
    }
    Err("one of statement or statement_digest is required".to_string())
}

pub fn normalize_dependencies(dependencies: Option<&[String]>) -> Result<Vec<String>, String> {
    let Some(items) = dependencies else {
        return Ok(Vec::new());
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for value in items {
        validate_hex64(value, "dependency")?;
        seen.insert(value.clone());
    }
    Ok(seen.into_iter().collect())
}

#[derive(Debug, Clone)]
pub struct LemmaContext {
    pub semantics_digest: String,
    pub type_context_digest: String,
    pub definition_context_digest: String,
    pub axiom_policy: Vec<String>,
    pub checker_id: String,
    pub checker_digest: String,
    pub algorithm_digest: String,
    pub algorithm_version: String,
}

impl LemmaContext {
    pub fn new(
        semantics_digest: &str,
        type_context_digest: &str,
        definition_context_digest: &str,
        axiom_policy: Vec<String>,
        checker_id: &str,
        checker_digest: &str,
        algorithm_digest: &str,
        algorithm_version: &str,
    ) -> Result<LemmaContext, String> {
        for (label, value) in [
            ("semantics_digest", semantics_digest),
            ("type_context_digest", type_context_digest),
            ("definition_context_digest", definition_context_digest),
            ("checker_digest", checker_digest),
            ("algorithm_digest", algorithm_digest),
        ] {
            validate_hex64(value, label)?;
        }
        validate_token(checker_id, "checker_id")?;
        validate_token(algorithm_version, "algorithm_version")?;
        let mut normalized = axiom_policy;
        normalized.sort();
        for item in &normalized {
            validate_token(item, "axiom_policy entry")?;
        }
        let unique: BTreeSet<&String> = normalized.iter().collect();
        if unique.len() != normalized.len() {
            return Err("axiom_policy entries must be unique".to_string());
        }
        Ok(LemmaContext {
            semantics_digest: semantics_digest.to_string(),
            type_context_digest: type_context_digest.to_string(),
            definition_context_digest: definition_context_digest.to_string(),
            axiom_policy: normalized,
            checker_id: checker_id.to_string(),
            checker_digest: checker_digest.to_string(),
            algorithm_digest: algorithm_digest.to_string(),
            algorithm_version: algorithm_version.to_string(),
        })
    }

    pub fn as_dict(&self) -> J {
        J::obj(vec![
            ("semantics_digest", J::str(self.semantics_digest.clone())),
            (
                "type_context_digest",
                J::str(self.type_context_digest.clone()),
            ),
            (
                "definition_context_digest",
                J::str(self.definition_context_digest.clone()),
            ),
            (
                "axiom_policy",
                J::Arr(self.axiom_policy.iter().cloned().map(J::Str).collect()),
            ),
            ("checker_id", J::str(self.checker_id.clone())),
            ("checker_digest", J::str(self.checker_digest.clone())),
            ("algorithm_digest", J::str(self.algorithm_digest.clone())),
            ("algorithm_version", J::str(self.algorithm_version.clone())),
        ])
    }
}

pub fn lemma_context_from_dict(data: &J) -> Result<LemmaContext, String> {
    let req = |key: &str| -> Result<String, String> {
        data.get(key)
            .and_then(J::as_str)
            .map(|s| s.to_string())
            .ok_or_else(|| format!("missing key {key:?}"))
    };
    let axiom_policy = match data.get("axiom_policy") {
        Some(J::Arr(items)) => {
            let mut out = Vec::new();
            for item in items {
                out.push(
                    item.as_str()
                        .ok_or_else(|| "axiom_policy entries must be strings".to_string())?
                        .to_string(),
                );
            }
            out
        }
        _ => return Err("axiom_policy must be a sequence of names".to_string()),
    };
    let version = data
        .get("algorithm_version")
        .and_then(J::as_str)
        .unwrap_or(ALGORITHM_VERSION)
        .to_string();
    LemmaContext::new(
        &req("semantics_digest")?,
        &req("type_context_digest")?,
        &req("definition_context_digest")?,
        axiom_policy,
        &req("checker_id")?,
        &req("checker_digest")?,
        &req("algorithm_digest")?,
        &version,
    )
}

fn parse_relaxed(text: &str) -> Result<J, String> {
    py_json::parse(text, ParseOptions::relaxed()).map_err(|error| json_error_message(&error))
}

pub fn default_context(root: &Path) -> Result<J, String> {
    let sources = [
        ("semantics_digest", "src/tools/derive.rs"),
        ("type_context_digest", "src/obligations.rs"),
        (
            "definition_context_digest",
            "research/sealed/sealed-clean/allowlist.json",
        ),
        ("checker_digest", "src/tools/verdict.rs"),
        ("algorithm_digest", "src/tools/lemma_cache.rs"),
    ];
    let mut digests: BTreeMap<&str, String> = BTreeMap::new();
    for (key, rel) in sources {
        let path = root.join(rel);
        if !path.is_file() {
            return Err(format!(
                "default context source missing: {}",
                path.display()
            ));
        }
        digests.insert(key, sha256_file(&path).map_err(|e| e.to_string())?);
    }
    let axiom_source = root.join("research/axis-a/kernel-lemmas.json");
    if !axiom_source.is_file() {
        return Err(format!(
            "axiom policy source missing: {}",
            axiom_source.display()
        ));
    }
    let text = fs::read_to_string(&axiom_source).map_err(|e| e.to_string())?;
    let doc = parse_relaxed(&text)?;
    let axiom_ids = match doc.get("axiom_ids") {
        Some(value) if value.as_obj().map(|m| !m.is_empty()).unwrap_or(false) => value,
        _ => return Err("kernel-lemmas.json has no axiom_ids mapping".to_string()),
    };
    let mut policy: BTreeSet<String> = BTreeSet::new();
    if let Some(members) = axiom_ids.as_obj() {
        for (_, value) in members {
            policy.insert(value.py_str());
        }
    }
    let context = J::obj(vec![
        (
            "semantics_digest",
            J::str(digests["semantics_digest"].clone()),
        ),
        (
            "type_context_digest",
            J::str(digests["type_context_digest"].clone()),
        ),
        (
            "definition_context_digest",
            J::str(digests["definition_context_digest"].clone()),
        ),
        (
            "axiom_policy",
            J::Arr(policy.into_iter().map(J::Str).collect()),
        ),
        ("checker_id", J::str("verdict-checker-contract")),
        ("checker_digest", J::str(digests["checker_digest"].clone())),
        (
            "algorithm_digest",
            J::str(digests["algorithm_digest"].clone()),
        ),
        ("algorithm_version", J::str(ALGORITHM_VERSION)),
    ]);
    let mut source_members: Vec<(String, J)> = sources
        .iter()
        .map(|(key, rel)| ((*key).to_string(), J::str(*rel)))
        .collect();
    source_members.push((
        "axiom_policy".to_string(),
        J::str("research/axis-a/kernel-lemmas.json"),
    ));
    Ok(J::obj(vec![
        ("context", context),
        ("sources", J::Obj(source_members)),
        (
            "axiom_policy_source",
            J::str("research/axis-a/kernel-lemmas.json"),
        ),
    ]))
}

pub fn build_identity_material(
    statement_digest: &str,
    dependencies: Option<&[String]>,
    context: &LemmaContext,
    schema_version: i64,
) -> Result<J, String> {
    validate_hex64(statement_digest, "statement_digest")?;
    let deps = normalize_dependencies(dependencies)?;
    if schema_version < 1 {
        return Err("schema_version must be a positive integer".to_string());
    }
    let material = J::obj(vec![
        ("protocol", J::str(PROTOCOL)),
        ("schema_version", J::int(schema_version)),
        (
            "algorithm_version",
            J::str(context.algorithm_version.clone()),
        ),
        ("kind", J::str(KIND_LEMMA)),
        ("statement_digest", J::str(statement_digest)),
        (
            "dependency_closure",
            J::Arr(deps.into_iter().map(J::Str).collect()),
        ),
        ("semantics_digest", J::str(context.semantics_digest.clone())),
        (
            "type_context_digest",
            J::str(context.type_context_digest.clone()),
        ),
        (
            "definition_context_digest",
            J::str(context.definition_context_digest.clone()),
        ),
        (
            "axiom_policy",
            J::Arr(context.axiom_policy.iter().cloned().map(J::Str).collect()),
        ),
        ("checker_id", J::str(context.checker_id.clone())),
        ("checker_digest", J::str(context.checker_digest.clone())),
        ("algorithm_digest", J::str(context.algorithm_digest.clone())),
    ]);
    if let Some(members) = material.as_obj() {
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        let expected: BTreeSet<&str> = MATERIAL_KEYS.iter().copied().collect();
        if keys != expected {
            return Err("identity material schema drift".to_string());
        }
    }
    Ok(material)
}

pub fn key_for_material(material: &J) -> String {
    sha256_text(&canonical_json(material))
}

fn result_axiom_policy(material: &J) -> Result<Vec<String>, String> {
    let Some(items) = material.get("axiom_policy").and_then(J::as_arr) else {
        return Err("missing axiom_policy".to_string());
    };
    let mut out = Vec::new();
    for item in items {
        out.push(
            item.as_str()
                .ok_or_else(|| "axiom_policy entries must be strings".to_string())?
                .to_string(),
        );
    }
    Ok(out)
}

pub fn canonical_result(result: &J, axiom_policy: &[String]) -> Result<J, String> {
    let Some(members) = result.as_obj() else {
        let mut sorted: Vec<String> = RESULT_KEYS.iter().map(|s| (*s).to_string()).collect();
        sorted.sort();
        return Err(format!(
            "result must have keys {}",
            gov_util::py_list_repr(&sorted)
        ));
    };
    let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
    let expected: BTreeSet<&str> = RESULT_KEYS.iter().copied().collect();
    if keys != expected {
        let mut sorted: Vec<String> = expected.iter().map(|s| (*s).to_string()).collect();
        sorted.sort();
        return Err(format!(
            "result must have keys {}",
            gov_util::py_list_repr(&sorted)
        ));
    }
    if !matches!(result.get("status"), Some(J::Str(s)) if s == "proved") {
        return Err(format!(
            "result status must be 'proved', got {}",
            result
                .get("status")
                .map(J::py_repr)
                .unwrap_or_else(|| "None".to_string())
        ));
    }
    let proof_digest = match result.get("proof_digest") {
        Some(J::Str(text)) => {
            validate_hex64(text, "proof_digest")?;
            text.clone()
        }
        _ => return Err("proof_digest must be a lower-case 64-hex SHA-256 digest".to_string()),
    };
    let steps = match result.get("steps") {
        Some(J::Int(n)) if *n >= 0 => *n,
        Some(J::UInt(n)) => i64::try_from(*n).unwrap_or(-1),
        _ => return Err("steps must be a non-negative integer".to_string()),
    };
    if steps < 0 {
        return Err("steps must be a non-negative integer".to_string());
    }
    let axioms: Vec<String> = match result.get("axioms_used") {
        Some(J::Arr(items)) => {
            let mut out = Vec::new();
            for item in items {
                match item {
                    J::Str(text) => out.push(text.clone()),
                    _ => return Err("axioms_used entries must be strings".to_string()),
                }
            }
            out
        }
        _ => return Err("axioms_used must be a list".to_string()),
    };
    let mut normalized = axioms;
    normalized.sort();
    let unique: BTreeSet<&String> = normalized.iter().collect();
    if unique.len() != normalized.len() {
        return Err("axioms_used entries must be unique".to_string());
    }
    let policy: HashSet<&str> = axiom_policy.iter().map(String::as_str).collect();
    for item in &normalized {
        validate_token(item, "axioms_used entry")?;
        if !policy.contains(item.as_str()) {
            return Err(format!(
                "axiom {} is outside the axiom policy",
                gov_util::py_repr(item)
            ));
        }
    }
    Ok(J::obj(vec![
        ("status", J::str("proved")),
        ("proof_digest", J::str(proof_digest)),
        ("steps", J::int(steps)),
        (
            "axioms_used",
            J::Arr(normalized.into_iter().map(J::Str).collect()),
        ),
    ]))
}

// ---------------------------------------------------------------------------
// Filesystem helpers
// ---------------------------------------------------------------------------

fn path_display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn check_not_symlink(path: &Path) -> Result<(), LemmaError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(LemmaError::refusal("symlink-refused", path_display(path)))
        }
        _ => Ok(()),
    }
}

fn read_regular_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, LemmaError> {
    check_not_symlink(path)?;
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(LemmaError::NotFound)
        }
        Err(error) => {
            return Err(LemmaError::refusal(
                "unreadable-entry",
                format!("{}: {error}", path_display(path)),
            ))
        }
    };
    if !meta.is_file() {
        return Err(LemmaError::refusal("not-regular-file", path_display(path)));
    }
    if meta.len() as usize > max_bytes {
        return Err(LemmaError::refusal(
            "entry-too-large",
            format!("{}: {}", path_display(path), meta.len()),
        ));
    }
    let data = fs::read(path).map_err(|error| {
        LemmaError::refusal(
            "unreadable-entry",
            format!("{}: {error}", path_display(path)),
        )
    })?;
    if data.len() > max_bytes {
        return Err(LemmaError::refusal("entry-too-large", path_display(path)));
    }
    Ok(data)
}

fn mkdir_safe(path: &Path, mode: u32) -> Result<(), LemmaError> {
    if fs::symlink_metadata(path).is_ok() {
        check_not_symlink(path)?;
        if !path.is_dir() {
            return Err(LemmaError::refusal("not-a-directory", path_display(path)));
        }
        return Ok(());
    }
    fs::create_dir_all(path).map_err(|error| LemmaError::message(error.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
    Ok(())
}

fn write_exclusive(path: &Path, data: &[u8], mode: u32) -> Result<(), LemmaError> {
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(LemmaError::Exists)
        }
        Err(error) => return Err(LemmaError::message(error.to_string())),
    };
    if let Err(error) = file.write_all(data).and_then(|_| file.flush()) {
        let _ = fs::remove_file(path);
        return Err(LemmaError::message(error.to_string()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
    Ok(())
}

fn canonicalize_missing(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    let mut trailing: Vec<String> = Vec::new();
    let mut current = path.to_path_buf();
    while !current.exists() {
        let Some(name) = current
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
        else {
            break;
        };
        trailing.push(name);
        let Some(parent) = current.parent() else {
            break;
        };
        current = parent.to_path_buf();
    }
    let mut base = fs::canonicalize(&current).unwrap_or(current);
    for part in trailing.iter().rev() {
        base.push(part);
    }
    base
}

fn strict_json_loads(text: &str) -> Result<J, LemmaError> {
    match py_json::parse(text, ParseOptions::strict_duplicates_only()) {
        Ok(value) => Ok(value),
        Err(JsonError::DuplicateKey(key)) => Err(LemmaError::refusal(
            "malformed-entry",
            format!("duplicate key {}", gov_util::py_repr(&key)),
        )),
        Err(error) => Err(LemmaError::refusal(
            "malformed-entry",
            json_error_message(&error),
        )),
    }
}

// ---------------------------------------------------------------------------
// Lemma cache
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct CacheStats {
    pub lookups: i64,
    pub hits: i64,
    pub misses: i64,
    pub writes: i64,
    pub idempotent_writes: i64,
}

impl CacheStats {
    pub fn snapshot(&self) -> BTreeMap<String, i64> {
        let mut out = BTreeMap::new();
        out.insert("lookups".to_string(), self.lookups);
        out.insert("hits".to_string(), self.hits);
        out.insert("misses".to_string(), self.misses);
        out.insert("writes".to_string(), self.writes);
        out.insert("idempotent_writes".to_string(), self.idempotent_writes);
        out
    }
}

#[derive(Debug, Clone)]
pub struct LemmaCache {
    pub root: PathBuf,
    pub context: LemmaContext,
    pub mode: String,
    pub task_id: String,
    pub namespace: String,
    pub namespace_dir: PathBuf,
    pub entries_dir: PathBuf,
    pub stats: CacheStats,
}

impl LemmaCache {
    pub fn new(
        root: &Path,
        context: &LemmaContext,
        mode: &str,
        task_id: &str,
        namespace: Option<&str>,
    ) -> Result<LemmaCache, LemmaError> {
        if !MODES.contains(&mode) {
            return Err(LemmaError::message(format!(
                "unsupported cache mode {}",
                gov_util::py_repr(mode)
            )));
        }
        validate_token(task_id, "task_id").map_err(LemmaError::message)?;
        let namespace = namespace
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("task-{task_id}"));
        validate_token(&namespace, "namespace").map_err(LemmaError::message)?;
        let derived = format!("task-{task_id}");
        if mode == "sealed" && namespace != derived {
            return Err(LemmaError::refusal(
                "sealed-namespace-refused",
                format!(
                    "sealed mode requires task-local namespace {}",
                    gov_util::py_repr(&derived)
                ),
            ));
        }
        if namespace != derived && !namespace.starts_with(&format!("task-{task_id}-")) {
            return Err(LemmaError::refusal(
                "namespace-outside-task",
                format!(
                    "namespace {} does not bind task {}",
                    gov_util::py_repr(&namespace),
                    gov_util::py_repr(task_id)
                ),
            ));
        }
        let root = canonicalize_missing(root);
        mkdir_safe(&root, 0o700)?;
        let mode_dir = root.join(mode);
        mkdir_safe(&mode_dir, 0o700)?;
        let namespace_dir = mode_dir.join(&namespace);
        mkdir_safe(&namespace_dir, 0o700)?;
        let mut cache = LemmaCache {
            root,
            context: context.clone(),
            mode: mode.to_string(),
            task_id: task_id.to_string(),
            namespace,
            namespace_dir: namespace_dir.clone(),
            entries_dir: PathBuf::new(),
            stats: CacheStats::default(),
        };
        cache.ensure_namespace_identity()?;
        cache.entries_dir = namespace_dir.join("entries");
        mkdir_safe(&cache.entries_dir, 0o700)?;
        Ok(cache)
    }

    fn namespace_identity(&self) -> J {
        J::obj(vec![
            ("protocol", J::str(PROTOCOL)),
            ("schema_version", J::int(SCHEMA_VERSION as i64)),
            ("mode", J::str(self.mode.clone())),
            ("namespace", J::str(self.namespace.clone())),
            ("task_id", J::str(self.task_id.clone())),
        ])
    }

    fn ensure_namespace_identity(&mut self) -> Result<(), LemmaError> {
        let identity_path = self.namespace_dir.join(".namespace.json");
        let expected = self.namespace_identity();
        let expected_bytes = format!("{}\n", canonical_json(&expected));
        if fs::symlink_metadata(&identity_path).is_ok() {
            let raw = read_regular_file(&identity_path, 65536)?;
            let text = String::from_utf8(raw)
                .map_err(|error| LemmaError::refusal("malformed-entry", error.to_string()))?;
            let actual = strict_json_loads(&text)?;
            if !json_eq_py(&actual, &expected) {
                return Err(LemmaError::refusal(
                    "namespace-identity-mismatch",
                    path_display(&identity_path),
                ));
            }
            return Ok(());
        }
        match write_exclusive(&identity_path, expected_bytes.as_bytes(), 0o444) {
            Ok(()) => Ok(()),
            Err(LemmaError::Exists) => self.ensure_namespace_identity(),
            Err(error) => Err(error),
        }
    }

    fn material(
        &self,
        statement: Option<&str>,
        statement_digest: Option<&str>,
        dependencies: Option<&[String]>,
    ) -> Result<(String, J), String> {
        let digest = resolve_statement_digest(statement, statement_digest)?;
        let material =
            build_identity_material(&digest, dependencies, &self.context, SCHEMA_VERSION as i64)?;
        Ok((key_for_material(&material), material))
    }

    pub fn lemma_key(
        &self,
        statement: Option<&str>,
        statement_digest: Option<&str>,
        dependencies: Option<&[String]>,
    ) -> Result<(String, J), String> {
        self.material(statement, statement_digest, dependencies)
    }

    fn entry_path(&self, key: &str) -> Result<PathBuf, LemmaError> {
        validate_hex64(key, "key").map_err(LemmaError::message)?;
        Ok(self.entries_dir.join(format!("{KIND_LEMMA}-{key}.json")))
    }

    fn expected_capability(&self) -> &'static str {
        CAP_LEMMA
    }
    fn expected_basis(&self) -> &'static str {
        PROVENANCE_BASIS
    }
    fn expected_source(&self) -> &'static str {
        if self.mode == "sealed" {
            PROVENANCE_SOURCE_SEALED
        } else {
            PROVENANCE_SOURCE_LOCAL
        }
    }

    fn validate_provenance(&self, provenance: &J, capability: &str) -> Result<(), LemmaError> {
        let Some(members) = provenance.as_obj() else {
            return Err(LemmaError::refusal(
                "entry-schema-mismatch",
                "provenance type",
            ));
        };
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if keys != ["source", "basis", "tags"].into_iter().collect() {
            return Err(LemmaError::refusal(
                "entry-schema-mismatch",
                "provenance keys",
            ));
        }
        let source = provenance.get("source").and_then(J::as_str);
        let basis = provenance.get("basis").and_then(J::as_str);
        let (Some(source), Some(basis)) = (source, basis) else {
            return Err(LemmaError::refusal(
                "entry-schema-mismatch",
                "provenance types",
            ));
        };
        let tags: Vec<String> = match provenance.get("tags") {
            Some(J::Arr(items)) => {
                let mut out = Vec::new();
                for item in items {
                    match item {
                        J::Str(text) => out.push(text.clone()),
                        _ => {
                            return Err(LemmaError::refusal(
                                "entry-schema-mismatch",
                                "provenance tags",
                            ))
                        }
                    }
                }
                out
            }
            _ => {
                return Err(LemmaError::refusal(
                    "entry-schema-mismatch",
                    "provenance tags",
                ))
            }
        };
        let mut parts = vec![source.to_string(), basis.to_string()];
        parts.extend(tags);
        let haystack = parts.join(" ").to_lowercase();
        for term in PROHIBITED_PROVENANCE_TERMS {
            if haystack.contains(term) {
                return Err(LemmaError::refusal(
                    "prohibited-provenance",
                    format!("term {} is forbidden", gov_util::py_repr(term)),
                ));
            }
        }
        if basis != self.expected_basis() {
            return Err(LemmaError::refusal(
                "provenance-basis-mismatch",
                format!(
                    "expected {}, got {}",
                    gov_util::py_repr(self.expected_basis()),
                    gov_util::py_repr(basis)
                ),
            ));
        }
        if capability != self.expected_capability() {
            return Err(LemmaError::refusal(
                "capability-refused",
                format!(
                    "expected {}, got {}",
                    gov_util::py_repr(self.expected_capability()),
                    gov_util::py_repr(capability)
                ),
            ));
        }
        if source != self.expected_source() {
            let reason = if self.mode == "sealed" {
                "sealed-provenance-refused"
            } else {
                "provenance-source-refused"
            };
            return Err(LemmaError::refusal(
                reason,
                format!("source {}", gov_util::py_repr(source)),
            ));
        }
        Ok(())
    }

    fn validate_scope(&self, scope: &J) -> Result<(), LemmaError> {
        let Some(members) = scope.as_obj() else {
            return Err(LemmaError::refusal("entry-schema-mismatch", "scope type"));
        };
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if keys != ["mode", "namespace", "task_id"].into_iter().collect() {
            return Err(LemmaError::refusal("entry-schema-mismatch", "scope keys"));
        }
        let scope_mode = scope.get("mode").and_then(J::as_str);
        let scope_namespace = scope.get("namespace").and_then(J::as_str);
        let scope_task = scope.get("task_id").and_then(J::as_str);
        let (Some(scope_mode), Some(scope_namespace), Some(scope_task)) =
            (scope_mode, scope_namespace, scope_task)
        else {
            return Err(LemmaError::refusal("entry-schema-mismatch", "scope types"));
        };
        if self.mode == "sealed" {
            if scope_mode != "sealed" {
                return Err(LemmaError::refusal(
                    "sealed-cross-task-reuse",
                    format!(
                        "non-sealed scope {} refused in sealed mode",
                        gov_util::py_repr(scope_mode)
                    ),
                ));
            }
            if scope_task != self.task_id || scope_namespace != self.namespace {
                return Err(LemmaError::refusal(
                    "sealed-cross-task-reuse",
                    format!(
                        "scope task={} namespace={} != current task={} namespace={}",
                        gov_util::py_repr(scope_task),
                        gov_util::py_repr(scope_namespace),
                        gov_util::py_repr(&self.task_id),
                        gov_util::py_repr(&self.namespace)
                    ),
                ));
            }
            return Ok(());
        }
        if scope_mode != self.mode
            || scope_task != self.task_id
            || scope_namespace != self.namespace
        {
            return Err(LemmaError::refusal(
                "scope-mismatch",
                format!(
                    "scope {} does not match mode={} task={} namespace={}",
                    scope.py_repr(),
                    gov_util::py_repr(&self.mode),
                    gov_util::py_repr(&self.task_id),
                    gov_util::py_repr(&self.namespace)
                ),
            ));
        }
        Ok(())
    }

    fn validate_payload(&self, payload: &J, material: &J) -> Result<(), LemmaError> {
        let Some(members) = payload.as_obj() else {
            return Err(LemmaError::refusal(
                "payload-schema-mismatch",
                "payload type",
            ));
        };
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if keys != ["statement_digest", "result"].into_iter().collect() {
            return Err(LemmaError::refusal(
                "payload-schema-mismatch",
                "payload keys",
            ));
        }
        if !matches!(
            (payload.get("statement_digest"), material.get("statement_digest")),
            (Some(J::Str(a)), Some(J::Str(b))) if a == b
        ) {
            return Err(LemmaError::refusal("payload-mismatch", "statement digest"));
        }
        let Some(result) = payload.get("result") else {
            return Err(LemmaError::refusal(
                "payload-schema-mismatch",
                "result missing",
            ));
        };
        let policy = result_axiom_policy(material).unwrap_or_default();
        let normalized = canonical_result(result, &policy)
            .map_err(|error| LemmaError::refusal("payload-schema-mismatch", error))?;
        if canonical_json(result) != canonical_json(&normalized) {
            return Err(LemmaError::refusal(
                "payload-schema-mismatch",
                "result not canonical",
            ));
        }
        Ok(())
    }

    fn validate_entry(
        &self,
        entry: &J,
        expected_key: &str,
        expected_material: &J,
    ) -> Result<J, LemmaError> {
        let Some(members) = entry.as_obj() else {
            return Err(LemmaError::refusal("entry-schema-mismatch", "root"));
        };
        let required: BTreeSet<&str> = [
            "protocol",
            "schema_version",
            "kind",
            "key",
            "key_material",
            "scope",
            "capability",
            "provenance",
            "payload",
            "payload_sha256",
            "entry_sha256",
        ]
        .into_iter()
        .collect();
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if keys != required {
            let mut diff: Vec<String> = keys
                .symmetric_difference(&required)
                .map(|s| (*s).to_string())
                .collect();
            diff.sort();
            return Err(LemmaError::refusal(
                "entry-schema-mismatch",
                format!("keys={}", gov_util::py_list_repr(&diff)),
            ));
        }
        if !matches!(entry.get("protocol"), Some(J::Str(s)) if s == PROTOCOL) {
            return Err(LemmaError::refusal(
                "protocol-mismatch",
                entry
                    .get("protocol")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string()),
            ));
        }
        let version_ok = match entry.get("schema_version") {
            Some(J::Int(n)) => *n == SCHEMA_VERSION as i64,
            Some(J::UInt(n)) => *n == SCHEMA_VERSION,
            Some(J::Float(f)) => *f == SCHEMA_VERSION as f64,
            _ => false,
        };
        if !version_ok {
            return Err(LemmaError::refusal(
                "schema-version-mismatch",
                entry
                    .get("schema_version")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string()),
            ));
        }
        if !matches!(entry.get("kind"), Some(J::Str(s)) if s == KIND_LEMMA) {
            return Err(LemmaError::refusal(
                "kind-mismatch",
                entry
                    .get("kind")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string()),
            ));
        }
        let body = J::Obj(
            members
                .iter()
                .filter(|(k, _)| k != "entry_sha256")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        if !matches!(
            entry.get("entry_sha256"),
            Some(J::Str(s)) if s == &sha256_text(&canonical_json(&body))
        ) {
            return Err(LemmaError::refusal("entry-hash-mismatch", expected_key));
        }
        if !matches!(entry.get("key"), Some(J::Str(s)) if s == expected_key) {
            return Err(LemmaError::refusal("key-mismatch", expected_key));
        }
        let material = entry.get("key_material");
        let material_ok = match material {
            Some(value) if value.as_obj().is_some() => json_eq_py(value, expected_material),
            _ => false,
        };
        if !material_ok {
            return Err(LemmaError::refusal("key-material-mismatch", expected_key));
        }
        let material = material.unwrap();
        if key_for_material(material) != expected_key {
            return Err(LemmaError::refusal("key-digest-mismatch", expected_key));
        }
        let Some(scope) = entry.get("scope") else {
            return Err(LemmaError::refusal("entry-schema-mismatch", "scope type"));
        };
        if scope.as_obj().is_none() {
            return Err(LemmaError::refusal("entry-schema-mismatch", "scope type"));
        }
        self.validate_scope(scope)?;
        let capability = match entry.get("capability").and_then(J::as_str) {
            Some(text) => text,
            None => {
                return Err(LemmaError::refusal(
                    "entry-schema-mismatch",
                    "capability type",
                ))
            }
        };
        let Some(provenance) = entry.get("provenance") else {
            return Err(LemmaError::refusal(
                "entry-schema-mismatch",
                "provenance type",
            ));
        };
        if provenance.as_obj().is_none() {
            return Err(LemmaError::refusal(
                "entry-schema-mismatch",
                "provenance type",
            ));
        }
        self.validate_provenance(provenance, capability)?;
        let Some(payload) = entry.get("payload") else {
            return Err(LemmaError::refusal(
                "payload-schema-mismatch",
                "payload type",
            ));
        };
        if payload.as_obj().is_none() {
            return Err(LemmaError::refusal(
                "payload-schema-mismatch",
                "payload type",
            ));
        }
        if !matches!(
            entry.get("payload_sha256"),
            Some(J::Str(s)) if s == &sha256_text(&canonical_json(payload))
        ) {
            return Err(LemmaError::refusal("payload-hash-mismatch", expected_key));
        }
        self.validate_payload(payload, material)?;
        Ok(payload.clone())
    }

    fn read_payload(&self, key: &str, material: &J) -> Result<Option<J>, LemmaError> {
        let path = self.entry_path(key)?;
        check_not_symlink(&path)?;
        let raw = match read_regular_file(&path, MAX_ENTRY_BYTES) {
            Ok(raw) => raw,
            Err(LemmaError::NotFound) => return Ok(None),
            Err(error) => return Err(error),
        };
        let text = String::from_utf8(raw)
            .map_err(|error| LemmaError::refusal("malformed-entry", error.to_string()))?;
        let entry = strict_json_loads(&text)?;
        self.validate_entry(&entry, key, material).map(Some)
    }

    fn store_payload(&mut self, key: &str, material: &J, payload: &J) -> Result<bool, LemmaError> {
        self.validate_payload(payload, material)?;
        let payload_sha = sha256_text(&canonical_json(payload));
        let entry_body = J::obj(vec![
            ("protocol", J::str(PROTOCOL)),
            ("schema_version", J::int(SCHEMA_VERSION as i64)),
            ("kind", J::str(KIND_LEMMA)),
            ("key", J::str(key)),
            ("key_material", material.clone()),
            (
                "scope",
                J::obj(vec![
                    ("mode", J::str(self.mode.clone())),
                    ("namespace", J::str(self.namespace.clone())),
                    ("task_id", J::str(self.task_id.clone())),
                ]),
            ),
            ("capability", J::str(self.expected_capability())),
            (
                "provenance",
                J::obj(vec![
                    ("source", J::str(self.expected_source())),
                    ("basis", J::str(self.expected_basis())),
                    ("tags", J::Arr(Vec::new())),
                ]),
            ),
            ("payload", payload.clone()),
            ("payload_sha256", J::str(payload_sha)),
        ]);
        let entry_sha = sha256_text(&canonical_json(&entry_body));
        let mut entry = entry_body;
        if let Some(members) = entry.as_obj_mut() {
            members.push(("entry_sha256".to_string(), J::Str(entry_sha)));
        }
        let data = format!("{}\n", canonical_json(&entry));
        let path = self.entry_path(key)?;
        let exists = fs::symlink_metadata(&path).is_ok();
        let mut verify_existing = || -> Result<bool, LemmaError> {
            let existing_payload = self.read_payload(key, material)?;
            if existing_payload.is_none() {
                return Err(LemmaError::refusal("entry-schema-mismatch", "root"));
            }
            let existing_raw = read_regular_file(&path, MAX_ENTRY_BYTES)?;
            let text = String::from_utf8(existing_raw)
                .map_err(|error| LemmaError::refusal("malformed-entry", error.to_string()))?;
            let existing_entry = strict_json_loads(&text)?;
            if canonical_json(&existing_entry) != canonical_json(&entry) {
                return Err(LemmaError::refusal("immutable-entry-conflict", key));
            }
            self.stats.idempotent_writes += 1;
            Ok(false)
        };
        if exists {
            return verify_existing();
        }
        match write_exclusive(&path, data.as_bytes(), 0o444) {
            Ok(()) => {
                self.stats.writes += 1;
                Ok(true)
            }
            Err(LemmaError::Exists) => verify_existing(),
            Err(error) => Err(error),
        }
    }

    pub fn get_material(&mut self, material: &J) -> Result<Option<J>, LemmaError> {
        let key = key_for_material(material);
        self.stats.lookups += 1;
        let payload = self.read_payload(&key, material)?;
        match payload {
            None => {
                self.stats.misses += 1;
                Ok(None)
            }
            Some(payload) => {
                self.stats.hits += 1;
                Ok(Some(payload))
            }
        }
    }

    pub fn get(
        &mut self,
        statement: Option<&str>,
        statement_digest: Option<&str>,
        dependencies: Option<&[String]>,
    ) -> Result<Option<J>, LemmaError> {
        let (_, material) = self
            .material(statement, statement_digest, dependencies)
            .map_err(LemmaError::message)?;
        self.get_material(&material)
    }

    pub fn store_result_material(
        &mut self,
        material: &J,
        result: &J,
    ) -> Result<(bool, J), LemmaError> {
        let key = key_for_material(material);
        let policy = result_axiom_policy(material)
            .map_err(|error| LemmaError::refusal("invalid-recheck-result", error))?;
        let normalized = canonical_result(result, &policy)
            .map_err(|error| LemmaError::refusal("invalid-recheck-result", error))?;
        let payload = J::obj(vec![
            (
                "statement_digest",
                material.get("statement_digest").cloned().unwrap_or(J::Null),
            ),
            ("result", normalized),
        ]);
        let written = self.store_payload(&key, material, &payload)?;
        Ok((written, payload))
    }

    pub fn put_result(
        &mut self,
        statement: Option<&str>,
        statement_digest: Option<&str>,
        dependencies: Option<&[String]>,
        result: &J,
    ) -> Result<bool, LemmaError> {
        let (_, material) = self
            .material(statement, statement_digest, dependencies)
            .map_err(LemmaError::message)?;
        let (written, _) = self.store_result_material(&material, result)?;
        Ok(written)
    }
}

// ---------------------------------------------------------------------------
// Incremental re-checking
// ---------------------------------------------------------------------------

pub fn local_rechecker(_node: &J, material: &J) -> J {
    let proof_material = J::obj(vec![
        ("protocol", J::str("tekmerion-isolated-lemma-recheck/v1")),
        ("identity_material", material.clone()),
    ]);
    let deps_len = material
        .get("dependency_closure")
        .and_then(J::as_arr)
        .map(|a| a.len() as i64)
        .unwrap_or(0);
    let axioms = material
        .get("axiom_policy")
        .cloned()
        .unwrap_or_else(|| J::Arr(Vec::new()));
    J::obj(vec![
        ("status", J::str("proved")),
        (
            "proof_digest",
            J::str(sha256_text(&canonical_json(&proof_material))),
        ),
        ("steps", J::int(1 + deps_len)),
        ("axioms_used", axioms),
    ])
}

pub fn validate_graph(graph: &J) -> Result<J, String> {
    let Some(members) = graph.as_obj() else {
        return Err("graph must be an object with exact keys schema, nodes".to_string());
    };
    let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
    if keys != ["schema", "nodes"].into_iter().collect() {
        return Err("graph must be an object with exact keys schema, nodes".to_string());
    }
    if !matches!(graph.get("schema"), Some(J::Str(s)) if s == GRAPH_SCHEMA) {
        return Err(format!(
            "unsupported graph schema {}",
            graph
                .get("schema")
                .map(J::py_repr)
                .unwrap_or_else(|| "None".to_string())
        ));
    }
    let raw_nodes = match graph.get("nodes") {
        Some(J::Arr(items)) if !items.is_empty() => items.clone(),
        _ => return Err("graph nodes must be a non-empty list".to_string()),
    };
    let mut nodes: BTreeMap<String, J> = BTreeMap::new();
    for (index, raw) in raw_nodes.iter().enumerate() {
        if raw.as_obj().is_none() {
            return Err(format!("node {index} must be an object"));
        }
        let node_id = match raw.get("id").and_then(J::as_str) {
            Some(text) => {
                validate_token(text, &format!("node[{index}].id"))?;
                text.to_string()
            }
            None => return Err(format!("node[{index}].id must be a safe token, got None")),
        };
        if nodes.contains_key(&node_id) {
            return Err(format!("duplicate node id {}", gov_util::py_repr(&node_id)));
        }
        let kind = match raw.get("kind").and_then(J::as_str) {
            Some(kind) if matches!(kind, "lemma" | "obligation" | "artifact") => kind.to_string(),
            other => {
                return Err(format!(
                    "node {} has invalid kind {}",
                    gov_util::py_repr(&node_id),
                    match other {
                        Some(k) => gov_util::py_repr(k),
                        None => "None".to_string(),
                    }
                ))
            }
        };
        if kind == "artifact" {
            let raw_keys: BTreeSet<&str> = raw
                .as_obj()
                .map(|m| m.iter().map(|(k, _)| k.as_str()).collect())
                .unwrap_or_default();
            if raw_keys != ["id", "kind", "digest"].into_iter().collect() {
                return Err(format!(
                    "artifact node {} has invalid keys",
                    gov_util::py_repr(&node_id)
                ));
            }
            let digest = match raw.get("digest").and_then(J::as_str) {
                Some(text) => {
                    validate_hex64(
                        text,
                        &format!("node {} digest", gov_util::py_repr(&node_id)),
                    )?;
                    text.to_string()
                }
                None => {
                    return Err(format!(
                        "node {} digest must be a lower-case 64-hex SHA-256 digest",
                        gov_util::py_repr(&node_id)
                    ))
                }
            };
            nodes.insert(
                node_id.clone(),
                J::obj(vec![
                    ("id", J::str(node_id)),
                    ("kind", J::str("artifact")),
                    ("digest", J::str(digest)),
                ]),
            );
            continue;
        }
        let allowed: BTreeSet<&str> = ["id", "kind", "statement", "statement_digest", "depends_on"]
            .into_iter()
            .collect();
        let raw_keys: BTreeSet<&str> = raw
            .as_obj()
            .map(|m| m.iter().map(|(k, _)| k.as_str()).collect())
            .unwrap_or_default();
        let extra: Vec<String> = raw_keys
            .difference(&allowed)
            .map(|s| (*s).to_string())
            .collect();
        if !extra.is_empty() {
            let mut sorted = extra;
            sorted.sort();
            return Err(format!(
                "node {} has unknown keys {}",
                gov_util::py_repr(&node_id),
                gov_util::py_list_repr(&sorted)
            ));
        }
        let statement = raw.get("statement").and_then(J::as_str);
        let statement_digest = raw.get("statement_digest").and_then(J::as_str);
        if statement.is_none() && statement_digest.is_none() {
            return Err(format!(
                "node {} needs statement or statement_digest",
                gov_util::py_repr(&node_id)
            ));
        }
        let digest = resolve_statement_digest(statement, statement_digest)?;
        let depends_raw = raw.get("depends_on");
        let mut depends: Vec<String> = Vec::new();
        match depends_raw {
            None => {}
            Some(J::Arr(items)) => {
                for item in items {
                    match item {
                        J::Str(text) => depends.push(text.clone()),
                        _ => {
                            return Err(format!(
                                "node {} depends_on must be a list of ids",
                                gov_util::py_repr(&node_id)
                            ))
                        }
                    }
                }
            }
            _ => {
                return Err(format!(
                    "node {} depends_on must be a list of ids",
                    gov_util::py_repr(&node_id)
                ))
            }
        }
        depends.sort();
        depends.dedup();
        if depends.iter().any(|d| d == &node_id) {
            return Err(format!(
                "node {} depends on itself",
                gov_util::py_repr(&node_id)
            ));
        }
        let mut fields = vec![
            ("id".to_string(), J::str(node_id.clone())),
            ("kind".to_string(), J::str(kind.clone())),
            ("statement_digest".to_string(), J::str(digest)),
            (
                "depends_on".to_string(),
                J::Arr(depends.into_iter().map(J::Str).collect()),
            ),
        ];
        if let Some(statement) = statement {
            fields.push(("statement".to_string(), J::str(statement)));
        }
        nodes.insert(node_id.clone(), J::Obj(fields));
    }
    for (pid, node) in &nodes {
        if let Some(deps) = node.get("depends_on").and_then(J::as_arr) {
            for dep in deps {
                let dep_id = dep.as_str().unwrap_or("");
                let Some(dep_node) = nodes.get(dep_id) else {
                    return Err(format!(
                        "node {} depends on unknown node {}",
                        gov_util::py_repr(pid),
                        gov_util::py_repr(dep_id)
                    ));
                };
                if dep_node.get("kind").and_then(J::as_str) == Some("artifact")
                    && node.get("kind").and_then(J::as_str) == Some("artifact")
                {
                    return Err("artifact nodes cannot depend on artifacts".to_string());
                }
            }
        }
    }
    topological_order(&nodes)?;
    Ok(J::obj(vec![
        ("schema", J::str(GRAPH_SCHEMA)),
        ("nodes", J::Arr(nodes.into_values().collect())),
    ]))
}

fn topological_order(nodes: &BTreeMap<String, J>) -> Result<Vec<String>, String> {
    let mut indegree: BTreeMap<String, i64> = nodes.keys().map(|k| (k.clone(), 0)).collect();
    let mut dependents: BTreeMap<String, BTreeSet<String>> =
        nodes.keys().map(|k| (k.clone(), BTreeSet::new())).collect();
    for (node_id, node) in nodes {
        if let Some(deps) = node.get("depends_on").and_then(J::as_arr) {
            for dep in deps {
                let dep_id = dep.as_str().unwrap_or("").to_string();
                if let Some(entry) = indegree.get_mut(node_id) {
                    *entry += 1;
                }
                if let Some(set) = dependents.get_mut(&dep_id) {
                    set.insert(node_id.clone());
                }
            }
        }
    }
    let mut ready: BTreeSet<String> = indegree
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order: Vec<String> = Vec::new();
    while let Some(current) = ready.iter().next().cloned() {
        ready.remove(&current);
        order.push(current.clone());
        if let Some(children) = dependents.get(&current) {
            for child in children.iter() {
                let count = indegree.get_mut(child).unwrap();
                *count -= 1;
                if *count == 0 {
                    ready.insert(child.clone());
                }
            }
        }
    }
    if order.len() != nodes.len() {
        return Err("graph has a dependency cycle".to_string());
    }
    Ok(order)
}

fn graph_identities(
    graph: &J,
    context: &LemmaContext,
) -> Result<
    (
        BTreeMap<String, J>,
        BTreeMap<String, String>,
        BTreeMap<String, J>,
        Vec<String>,
    ),
    String,
> {
    let mut node_map = BTreeMap::new();
    if let Some(items) = graph.get("nodes").and_then(J::as_arr) {
        for node in items {
            if let Some(id) = node.get("id").and_then(J::as_str) {
                node_map.insert(id.to_string(), node.clone());
            }
        }
    }
    let order = topological_order(&node_map)?;
    let mut identities: BTreeMap<String, String> = BTreeMap::new();
    let mut materials: BTreeMap<String, J> = BTreeMap::new();
    for node_id in &order {
        let node = &node_map[node_id];
        if node.get("kind").and_then(J::as_str) == Some("artifact") {
            let material = J::obj(vec![
                ("protocol", J::str(PROTOCOL)),
                ("schema_version", J::int(SCHEMA_VERSION as i64)),
                ("kind", J::str("artifact")),
                ("digest", node.get("digest").cloned().unwrap_or(J::Null)),
            ]);
            identities.insert(node_id.clone(), sha256_text(&canonical_json(&material)));
            continue;
        }
        let mut dep_identities: Vec<String> = Vec::new();
        if let Some(deps) = node.get("depends_on").and_then(J::as_arr) {
            for dep in deps {
                let dep_id = dep.as_str().unwrap_or("");
                if let Some(identity) = identities.get(dep_id) {
                    dep_identities.push(identity.clone());
                }
            }
        }
        let dep_ids = normalize_dependencies(Some(&dep_identities))?;
        let statement_digest = node
            .get("statement_digest")
            .and_then(J::as_str)
            .ok_or_else(|| {
                format!(
                    "node {} missing statement_digest",
                    gov_util::py_repr(node_id)
                )
            })?;
        let material = build_identity_material(
            statement_digest,
            Some(&dep_ids),
            context,
            SCHEMA_VERSION as i64,
        )?;
        materials.insert(node_id.clone(), material.clone());
        identities.insert(node_id.clone(), key_for_material(&material));
    }
    Ok((node_map, identities, materials, order))
}

fn affected_nodes(node_map: &BTreeMap<String, J>, changed_ids: &[String]) -> HashSet<String> {
    let mut dependents: BTreeMap<String, BTreeSet<String>> = node_map
        .keys()
        .map(|k| (k.clone(), BTreeSet::new()))
        .collect();
    for (node_id, node) in node_map {
        if let Some(deps) = node.get("depends_on").and_then(J::as_arr) {
            for dep in deps {
                let dep_id = dep.as_str().unwrap_or("").to_string();
                if let Some(set) = dependents.get_mut(&dep_id) {
                    set.insert(node_id.clone());
                }
            }
        }
    }
    let mut affected: HashSet<String> = HashSet::new();
    let mut stack: Vec<String> = changed_ids.to_vec();
    while let Some(current) = stack.pop() {
        if affected.contains(&current) {
            continue;
        }
        affected.insert(current.clone());
        if let Some(children) = dependents.get(&current) {
            stack.extend(children.iter().cloned());
        }
    }
    affected
}

pub fn recheck_graph(
    cache: &mut LemmaCache,
    graph: &J,
    changed_ids: &[String],
    allow_revalidate: bool,
) -> Result<J, LemmaError> {
    let graph_doc = validate_graph(graph).map_err(LemmaError::message)?;
    let (node_map, identities, materials, order) =
        graph_identities(&graph_doc, &cache.context).map_err(LemmaError::message)?;
    let mut changed: Vec<String> = changed_ids.to_vec();
    changed.sort();
    changed.dedup();
    for node_id in &changed {
        if !node_map.contains_key(node_id) {
            return Err(LemmaError::message(format!(
                "changed node {} is not in the graph",
                gov_util::py_repr(node_id)
            )));
        }
    }
    let affected = affected_nodes(&node_map, &changed);
    let mut cache_lookups = 0i64;
    let mut cache_hits = 0i64;
    let mut cache_misses = 0i64;
    let mut forced_revalidations = 0i64;
    let mut rechecker_calls = 0i64;
    let mut reused = 0i64;
    let mut revalidated = 0i64;
    let mut reused_ids: Vec<String> = Vec::new();
    let mut revalidated_ids: Vec<String> = Vec::new();
    let mut nodes_report: Vec<J> = Vec::new();
    for node_id in &order {
        let node = &node_map[node_id];
        if node.get("kind").and_then(J::as_str) == Some("artifact") {
            nodes_report.push(J::obj(vec![
                ("id", J::str(node_id.clone())),
                ("kind", J::str("artifact")),
                ("affected", J::Bool(affected.contains(node_id))),
                ("action", J::str("artifact")),
                ("reused", J::Bool(false)),
                (
                    "identity",
                    J::str(identities.get(node_id).cloned().unwrap_or_default()),
                ),
            ]));
            continue;
        }
        let material = materials
            .get(node_id)
            .ok_or_else(|| LemmaError::message(format!("missing material for {node_id}")))?
            .clone();
        let key = identities.get(node_id).cloned().unwrap_or_default();
        let is_affected = affected.contains(node_id);
        let (action, payload) = if !allow_revalidate {
            if is_affected {
                return Err(LemmaError::refusal(
                    "admission-refused-affected-node",
                    format!("{node_id} key={key}"),
                ));
            }
            cache_lookups += 1;
            let payload = cache.get_material(&material)?;
            let Some(payload) = payload else {
                cache_misses += 1;
                return Err(LemmaError::refusal(
                    "admission-refused-cache-miss",
                    format!("{node_id} key={key}"),
                ));
            };
            cache_hits += 1;
            reused += 1;
            reused_ids.push(node_id.clone());
            ("reused".to_string(), payload)
        } else if is_affected {
            forced_revalidations += 1;
            let result = local_rechecker(node, &material);
            let (_, payload) = cache.store_result_material(&material, &result)?;
            rechecker_calls += 1;
            revalidated += 1;
            revalidated_ids.push(node_id.clone());
            ("revalidated".to_string(), payload)
        } else {
            cache_lookups += 1;
            let payload = cache.get_material(&material)?;
            if let Some(payload) = payload {
                cache_hits += 1;
                reused += 1;
                reused_ids.push(node_id.clone());
                ("reused".to_string(), payload)
            } else {
                cache_misses += 1;
                let result = local_rechecker(node, &material);
                let (_, payload) = cache.store_result_material(&material, &result)?;
                rechecker_calls += 1;
                revalidated += 1;
                revalidated_ids.push(node_id.clone());
                ("revalidated".to_string(), payload)
            }
        };
        let proof_digest = payload
            .get("result")
            .and_then(|r| r.get("proof_digest"))
            .cloned()
            .unwrap_or(J::Null);
        nodes_report.push(J::obj(vec![
            ("id", J::str(node_id.clone())),
            (
                "kind",
                J::str(node.get("kind").and_then(J::as_str).unwrap_or("")),
            ),
            ("affected", J::Bool(is_affected)),
            ("action", J::str(action.clone())),
            ("reused", J::Bool(action == "reused")),
            ("identity", J::str(key)),
            ("proof_digest", proof_digest),
        ]));
    }
    let select = |kind: &str, impacted: bool| -> Vec<String> {
        let mut ids: Vec<String> = node_map
            .iter()
            .filter(|(id, node)| {
                node.get("kind").and_then(J::as_str) == Some(kind)
                    && (affected.contains(*id) == impacted)
            })
            .map(|(id, _)| id.clone())
            .collect();
        ids.sort();
        ids
    };
    reused_ids.sort();
    revalidated_ids.sort();
    changed.sort();
    let counts = J::obj(vec![
        ("cache_lookups", J::int(cache_lookups)),
        ("cache_hits", J::int(cache_hits)),
        ("cache_misses", J::int(cache_misses)),
        ("forced_revalidations", J::int(forced_revalidations)),
        ("rechecker_calls", J::int(rechecker_calls)),
        ("reused", J::int(reused)),
        ("revalidated", J::int(revalidated)),
    ]);
    let mut report = J::obj(vec![
        ("schema", J::str(REPORT_SCHEMA)),
        ("protocol", J::str(PROTOCOL)),
        ("schema_version", J::int(SCHEMA_VERSION as i64)),
        ("algorithm_version", J::str(ALGORITHM_VERSION)),
        ("mode", J::str(cache.mode.clone())),
        ("task_id", J::str(cache.task_id.clone())),
        ("context", cache.context.as_dict()),
        (
            "changed_nodes",
            J::Arr(changed.into_iter().map(J::Str).collect()),
        ),
        (
            "affected_obligations",
            J::Arr(select("obligation", true).into_iter().map(J::Str).collect()),
        ),
        (
            "affected_lemmas",
            J::Arr(select("lemma", true).into_iter().map(J::Str).collect()),
        ),
        (
            "unaffected_obligations",
            J::Arr(
                select("obligation", false)
                    .into_iter()
                    .map(J::Str)
                    .collect(),
            ),
        ),
        (
            "unaffected_lemmas",
            J::Arr(select("lemma", false).into_iter().map(J::Str).collect()),
        ),
        (
            "affected_artifacts",
            J::Arr(select("artifact", true).into_iter().map(J::Str).collect()),
        ),
        (
            "unaffected_artifacts",
            J::Arr(select("artifact", false).into_iter().map(J::Str).collect()),
        ),
        (
            "reused",
            J::Arr(reused_ids.into_iter().map(J::Str).collect()),
        ),
        (
            "revalidated",
            J::Arr(revalidated_ids.into_iter().map(J::Str).collect()),
        ),
        ("counts", counts),
        ("nodes", J::Arr(nodes_report)),
        ("admission_ok", J::Bool(true)),
    ]);
    let digest = sha256_text(&canonical_json(&report));
    if let Some(members) = report.as_obj_mut() {
        members.push(("report_digest".to_string(), J::Str(digest)));
    }
    Ok(report)
}

// ---------------------------------------------------------------------------
// Demo
// ---------------------------------------------------------------------------

pub fn build_demo_graph(root: &Path) -> Result<J, String> {
    let evidence_path = root.join(EVIDENCE_KEYS_REL);
    let text = fs::read_to_string(&evidence_path)
        .map_err(|error| format!("{}: {error}", evidence_path.display()))?;
    let rows = csv::parse_dicts(&text)?;
    if rows.is_empty() {
        return Err("evidence-keys.csv has no rows".to_string());
    }
    let mut artifacts: BTreeSet<String> = BTreeSet::new();
    for row in &rows {
        let artifact = row
            .get("artifact")
            .ok_or_else(|| "missing artifact column".to_string())?;
        validate_hex64(artifact, "evidence artifact")?;
        artifacts.insert(artifact.clone());
    }
    let mut nodes: Vec<J> = artifacts
        .iter()
        .map(|digest| {
            J::obj(vec![
                ("id", J::str(format!("artifact-{digest}"))),
                ("kind", J::str("artifact")),
                ("digest", J::str(digest.clone())),
            ])
        })
        .collect();
    for row in &rows {
        let task = row.get("task").cloned().unwrap_or_default();
        validate_token(&task, "evidence task")?;
        let statement = row.get("statement").cloned().unwrap_or_default();
        validate_hex64(&statement, "evidence statement")?;
        let artifact = row.get("artifact").cloned().unwrap_or_default();
        validate_hex64(&artifact, "evidence artifact")?;
        nodes.push(J::obj(vec![
            ("id", J::str(task)),
            ("kind", J::str("obligation")),
            ("statement_digest", J::str(statement)),
            (
                "depends_on",
                J::Arr(vec![J::str(format!("artifact-{artifact}"))]),
            ),
        ]));
    }
    let mut lemma_records: Vec<(String, J, Option<String>)> = Vec::new();
    let kernel_text =
        fs::read_to_string(root.join(KERNEL_LEMMAS_REL)).map_err(|error| error.to_string())?;
    let kernel = parse_relaxed(&kernel_text)?;
    if let Some(lemmas) = kernel.get("lemmas").and_then(J::as_arr) {
        for lemma in lemmas {
            let lemma_id_raw = lemma
                .get("id")
                .and_then(J::as_str)
                .ok_or_else(|| "kernel lemma missing id".to_string())?;
            let lemma_id = format!("kernel-{lemma_id_raw}");
            let derived = lemma.get("derived_from").and_then(J::as_str);
            let depends = match derived {
                Some(value) => vec![J::str(format!("kernel-{value}"))],
                None => Vec::new(),
            };
            let statement = lemma
                .get("statement")
                .and_then(J::as_str)
                .ok_or_else(|| format!("{lemma_id} missing statement"))?
                .to_string();
            let node = J::obj(vec![
                ("id", J::str(lemma_id.clone())),
                ("kind", J::str("lemma")),
                ("statement", J::str(statement)),
                ("depends_on", J::Arr(depends)),
            ]);
            let declared = lemma
                .get("statement_sha256")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            lemma_records.push((lemma_id, node, declared));
        }
    }
    let conservation_text = fs::read_to_string(root.join(CONSERVATION_LEMMAS_REL))
        .map_err(|error| error.to_string())?;
    let conservation = parse_relaxed(&conservation_text)?;
    if let Some(lemmas) = conservation.get("lemmas").and_then(J::as_arr) {
        for lemma in lemmas {
            let name = lemma
                .get("name")
                .and_then(J::as_str)
                .ok_or_else(|| "conservation lemma missing name".to_string())?;
            let lemma_id = format!("conservation-{name}");
            let statement = lemma
                .get("statement")
                .and_then(J::as_str)
                .ok_or_else(|| format!("{lemma_id} missing statement"))?
                .to_string();
            let node = J::obj(vec![
                ("id", J::str(lemma_id.clone())),
                ("kind", J::str("lemma")),
                ("statement", J::str(statement)),
                ("depends_on", J::Arr(Vec::new())),
            ]);
            let declared = lemma
                .get("statement_sha256")
                .and_then(J::as_str)
                .map(|s| s.to_string());
            lemma_records.push((lemma_id, node, declared));
        }
    }
    for (lemma_id, mut node, declared) in lemma_records {
        let statement = node
            .get("statement")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let digest = canonical_statement_digest(&statement)?;
        if let Some(declared) = declared {
            validate_hex64(&declared, &format!("{lemma_id} statement_sha256"))?;
            if digest != declared {
                return Err(format!(
                    "{lemma_id} statement digest disagrees with committed record"
                ));
            }
        }
        if let Some(members) = node.as_obj_mut() {
            members.push(("statement_digest".to_string(), J::Str(digest)));
        }
        nodes.push(node);
    }
    validate_graph(&J::obj(vec![
        ("schema", J::str(GRAPH_SCHEMA)),
        ("nodes", J::Arr(nodes)),
    ]))
}

fn strip_timings(value: &J) -> J {
    match value {
        J::Obj(members) => J::Obj(
            members
                .iter()
                .filter(|(k, _)| k != "elapsed_s" && k != "deterministic_digest")
                .map(|(k, v)| (k.clone(), strip_timings(v)))
                .collect(),
        ),
        J::Arr(items) => J::Arr(items.iter().map(strip_timings).collect()),
        other => other.clone(),
    }
}

pub fn run_demo(root: &Path, workdir: &Path, mode: &str, task_id: &str) -> Result<J, LemmaError> {
    let root = canonicalize_missing(root);
    let workdir = canonicalize_missing(workdir);
    let cache_root = workdir.join("cache");
    if fs::symlink_metadata(&cache_root).is_ok() {
        return Err(LemmaError::refusal(
            "demo-workdir-not-fresh",
            format!(
                "{} already exists; use a fresh workdir",
                cache_root.display()
            ),
        ));
    }
    fs::create_dir_all(&workdir).map_err(|error| LemmaError::message(error.to_string()))?;
    let context_doc = default_context(&root).map_err(LemmaError::message)?;
    let context = lemma_context_from_dict(
        context_doc
            .get("context")
            .ok_or_else(|| LemmaError::message("context missing"))?,
    )
    .map_err(LemmaError::message)?;
    let graph = build_demo_graph(&root).map_err(LemmaError::message)?;
    let nodes: Vec<J> = graph
        .get("nodes")
        .and_then(J::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    let artifact_count = nodes
        .iter()
        .filter(|n| n.get("kind").and_then(J::as_str) == Some("artifact"))
        .count() as i64;
    let obligation_count = nodes
        .iter()
        .filter(|n| n.get("kind").and_then(J::as_str) == Some("obligation"))
        .count() as i64;
    let lemma_count = nodes
        .iter()
        .filter(|n| n.get("kind").and_then(J::as_str) == Some("lemma"))
        .count() as i64;
    let total_cached = obligation_count + lemma_count;

    let mut cache = LemmaCache::new(&cache_root, &context, mode, task_id, None)?;
    let started = Instant::now();
    let report_cold = recheck_graph(&mut cache, &graph, &[], true)?;
    let elapsed_cold = started.elapsed().as_secs_f64();
    let mut warm_cache = LemmaCache::new(&cache_root, &context, mode, task_id, None)?;
    let started = Instant::now();
    let report_warm = recheck_graph(&mut warm_cache, &graph, &[], true)?;
    let elapsed_warm = started.elapsed().as_secs_f64();

    let mut dependents: BTreeMap<String, i64> = BTreeMap::new();
    for node in &nodes {
        if node.get("kind").and_then(J::as_str) == Some("artifact") {
            continue;
        }
        if let Some(deps) = node.get("depends_on").and_then(J::as_arr) {
            for dep in deps {
                if let Some(dep_id) = dep.as_str() {
                    if dep_id.starts_with("artifact-") {
                        *dependents.entry(dep_id.to_string()).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    let mut dependent_list: Vec<(String, i64)> = dependents.into_iter().collect();
    dependent_list.sort_by(|a, b| (-a.1, a.0.clone()).cmp(&(-b.1, b.0.clone())));
    let Some((artifact_id, dependent_count)) = dependent_list.first().cloned() else {
        return Err(LemmaError::message("no artifact dependents"));
    };
    let mut artifact_graph = graph.clone();
    let old_artifact_digest = {
        let nodes_mut = artifact_graph
            .get_mut("nodes")
            .and_then(J::as_arr_mut)
            .ok_or_else(|| LemmaError::message("graph nodes missing"))?;
        let node = nodes_mut
            .iter_mut()
            .find(|n| n.get("id").and_then(J::as_str) == Some(artifact_id.as_str()))
            .ok_or_else(|| LemmaError::message("artifact node missing"))?;
        let old = node
            .get("digest")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let new_digest = sha256_text(&format!("T11.116.6 demo artifact change:{old}"));
        if let Some(members) = node.as_obj_mut() {
            for (key, value) in members.iter_mut() {
                if key == "digest" {
                    *value = J::str(new_digest.clone());
                }
            }
        }
        old
    };
    let new_artifact_digest = sha256_text(&format!(
        "T11.116.6 demo artifact change:{old_artifact_digest}"
    ));
    let started = Instant::now();
    let report_artifact = recheck_graph(
        &mut warm_cache,
        &artifact_graph,
        &[artifact_id.clone()],
        true,
    )?;
    let elapsed_artifact = started.elapsed().as_secs_f64();

    let mut lemma_candidates: Vec<String> = Vec::new();
    for node in &nodes {
        if node.get("kind").and_then(J::as_str) != Some("lemma") {
            continue;
        }
        let node_id = node.get("id").and_then(J::as_str).unwrap_or("");
        let depended = nodes.iter().any(|other| {
            other.get("kind").and_then(J::as_str) == Some("lemma")
                && other
                    .get("depends_on")
                    .and_then(J::as_arr)
                    .map(|deps| deps.iter().any(|d| d.as_str() == Some(node_id)))
                    .unwrap_or(false)
        });
        if depended {
            lemma_candidates.push(node_id.to_string());
        }
    }
    lemma_candidates.sort();
    let lemma_id = lemma_candidates
        .first()
        .cloned()
        .ok_or_else(|| LemmaError::message("no lemma candidates"))?;
    let mut lemma_graph = graph.clone();
    {
        let nodes_mut = lemma_graph
            .get_mut("nodes")
            .and_then(J::as_arr_mut)
            .ok_or_else(|| LemmaError::message("graph nodes missing"))?;
        let node = nodes_mut
            .iter_mut()
            .find(|n| n.get("id").and_then(J::as_str) == Some(lemma_id.as_str()))
            .ok_or_else(|| LemmaError::message("lemma node missing"))?;
        let statement = format!(
            "{} (* T11.116.6 demo lemma change *)",
            node.get("statement").and_then(J::as_str).unwrap_or("")
        );
        let digest = canonical_statement_digest(&statement).map_err(LemmaError::message)?;
        if let Some(members) = node.as_obj_mut() {
            for (key, value) in members.iter_mut() {
                if key == "statement" {
                    *value = J::str(statement.clone());
                } else if key == "statement_digest" {
                    *value = J::str(digest.clone());
                }
            }
        }
    }
    let started = Instant::now();
    let report_lemma = recheck_graph(&mut warm_cache, &lemma_graph, &[lemma_id.clone()], true)?;
    let elapsed_lemma = started.elapsed().as_secs_f64();

    let scenario = |report: &J, elapsed: f64, changed: Vec<J>| -> J {
        let report_counts = report.get("counts").cloned().unwrap_or(J::Null);
        let len_of = |key: &str| -> i64 {
            report
                .get(key)
                .and_then(J::as_arr)
                .map(|a| a.len() as i64)
                .unwrap_or(0)
        };
        let list_of = |key: &str| -> J {
            report
                .get(key)
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new()))
        };
        J::obj(vec![
            ("changed_nodes", J::Arr(changed)),
            ("counts", report_counts),
            (
                "affected_obligations",
                J::int(len_of("affected_obligations")),
            ),
            ("affected_lemmas", J::int(len_of("affected_lemmas"))),
            (
                "unaffected_obligations",
                J::int(len_of("unaffected_obligations")),
            ),
            ("unaffected_lemmas", J::int(len_of("unaffected_lemmas"))),
            ("affected_obligation_ids", list_of("affected_obligations")),
            ("affected_lemma_ids", list_of("affected_lemmas")),
            (
                "admission_ok",
                J::Bool(matches!(report.get("admission_ok"), Some(J::Bool(true)))),
            ),
            (
                "report_digest",
                J::str(
                    report
                        .get("report_digest")
                        .and_then(J::as_str)
                        .unwrap_or(""),
                ),
            ),
            ("elapsed_s", J::Float(elapsed)),
        ])
    };
    let counts_key = |report: &J, key: &str| -> i64 {
        report
            .get("counts")
            .and_then(|c| c.get(key))
            .and_then(J::as_i64)
            .unwrap_or(0)
    };
    let mut report = J::obj(vec![
        ("schema", J::str(DEMO_SCHEMA)),
        ("protocol", J::str(PROTOCOL)),
        ("schema_version", J::int(SCHEMA_VERSION as i64)),
        ("algorithm_version", J::str(ALGORITHM_VERSION)),
        ("mode", J::str(mode)),
        ("task_id", J::str(task_id)),
        ("context", context.as_dict()),
        (
            "context_sources",
            context_doc.get("sources").cloned().unwrap_or(J::Null),
        ),
        (
            "axiom_policy_source",
            context_doc
                .get("axiom_policy_source")
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "graph",
            J::obj(vec![
                (
                    "sources",
                    J::Arr(vec![
                        J::str(EVIDENCE_KEYS_REL),
                        J::str(KERNEL_LEMMAS_REL),
                        J::str(CONSERVATION_LEMMAS_REL),
                    ]),
                ),
                ("nodes", J::int(nodes.len() as i64)),
                ("artifacts", J::int(artifact_count)),
                ("obligations", J::int(obligation_count)),
                ("lemmas", J::int(lemma_count)),
                ("cached_obligations_and_lemmas", J::int(total_cached)),
            ]),
        ),
        (
            "changes",
            J::obj(vec![
                ("artifact_node", J::str(artifact_id.clone())),
                ("artifact_dependents", J::int(dependent_count)),
                ("artifact_old_digest", J::str(old_artifact_digest.clone())),
                ("artifact_new_digest", J::str(new_artifact_digest)),
                ("lemma_node", J::str(lemma_id.clone())),
            ]),
        ),
        (
            "scenarios",
            J::obj(vec![
                ("cold", scenario(&report_cold, elapsed_cold, Vec::new())),
                ("warm", scenario(&report_warm, elapsed_warm, Vec::new())),
                (
                    "incremental_artifact",
                    scenario(
                        &report_artifact,
                        elapsed_artifact,
                        vec![J::str(artifact_id.clone())],
                    ),
                ),
                (
                    "incremental_lemma",
                    scenario(&report_lemma, elapsed_lemma, vec![J::str(lemma_id.clone())]),
                ),
            ]),
        ),
        (
            "reuse_savings",
            J::obj(vec![
                ("cached_obligations_and_lemmas", J::int(total_cached)),
                (
                    "cold_rechecker_calls",
                    J::int(counts_key(&report_cold, "rechecker_calls")),
                ),
                (
                    "warm_rechecker_calls",
                    J::int(counts_key(&report_warm, "rechecker_calls")),
                ),
                (
                    "incremental_artifact_rechecker_calls",
                    J::int(counts_key(&report_artifact, "rechecker_calls")),
                ),
                (
                    "incremental_lemma_rechecker_calls",
                    J::int(counts_key(&report_lemma, "rechecker_calls")),
                ),
                (
                    "warm_rechecker_calls_avoided",
                    J::int(total_cached - counts_key(&report_warm, "rechecker_calls")),
                ),
                (
                    "incremental_artifact_rechecker_calls_avoided",
                    J::int(total_cached - counts_key(&report_artifact, "rechecker_calls")),
                ),
                (
                    "incremental_lemma_rechecker_calls_avoided",
                    J::int(total_cached - counts_key(&report_lemma, "rechecker_calls")),
                ),
            ]),
        ),
    ]);
    let deterministic = sha256_text(&canonical_json(&strip_timings(&report)));
    if let Some(members) = report.as_obj_mut() {
        members.push(("deterministic_digest".to_string(), J::Str(deterministic)));
    }
    Ok(report)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn parse_relaxed_public(text: &str) -> Result<J, String> {
    parse_relaxed(text)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = default_root().to_string_lossy().into_owned();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("lemma_cache.py: error: argument --root: expected one argument");
                    return 2;
                }
                root = argv[i].clone();
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: lemma_cache.py [--root ROOT] {{context,recheck,demo}} ...");
                return 0;
            }
            _ => break,
        }
    }
    if i >= argv.len() {
        eprintln!("lemma_cache.py: error: the following arguments are required: command");
        return 2;
    }
    let command = argv[i].clone();
    i += 1;
    let root_path = canonicalize_missing(Path::new(&root));
    match command.as_str() {
        "context" => {
            if i < argv.len() {
                eprintln!(
                    "lemma_cache.py: error: unrecognized arguments: {}",
                    argv[i..].join(" ")
                );
                return 2;
            }
            match default_context(&root_path) {
                Ok(doc) => {
                    println!("{}", canonical_json(&doc));
                    0
                }
                Err(error) => {
                    eprintln!("lemma_cache: error: {error}");
                    2
                }
            }
        }
        "recheck" => {
            let mut graph_path: Option<String> = None;
            let mut changed: Vec<String> = Vec::new();
            let mut workdir: Option<String> = None;
            let mut mode = "development".to_string();
            let mut task_id = "t11.116.6-recheck".to_string();
            let mut admit_only = false;
            let mut out = String::new();
            while i < argv.len() {
                let arg = argv[i].clone();
                let (key, inline) = match arg.strip_prefix("--") {
                    Some(rest) => match rest.split_once('=') {
                        Some((k, v)) => (k.to_string(), Some(v.to_string())),
                        None => (rest.to_string(), None),
                    },
                    None => {
                        eprintln!("lemma_cache.py: error: unrecognized arguments: {arg}");
                        return 2;
                    }
                };
                if key == "admit-only" {
                    admit_only = true;
                    i += 1;
                    continue;
                }
                let value = match inline {
                    Some(v) => v,
                    None => {
                        i += 1;
                        if i >= argv.len() {
                            eprintln!(
                                "lemma_cache.py: error: argument --{key}: expected one argument"
                            );
                            return 2;
                        }
                        argv[i].clone()
                    }
                };
                match key.as_str() {
                    "graph" => graph_path = Some(value),
                    "changed" => changed.push(value),
                    "workdir" => workdir = Some(value),
                    "mode" => mode = value,
                    "task-id" => task_id = value,
                    "out" => out = value,
                    _ => {
                        eprintln!("lemma_cache.py: error: unrecognized arguments: --{key}");
                        return 2;
                    }
                }
                i += 1;
            }
            if graph_path.is_none() || workdir.is_none() {
                eprintln!(
                    "lemma_cache.py: error: the following arguments are required: --graph, --workdir"
                );
                return 2;
            }
            if !MODES.contains(&mode.as_str()) {
                eprintln!("lemma_cache.py: error: argument --mode: invalid choice: {mode:?}");
                return 2;
            }
            let result: Result<J, LemmaError> = (|| {
                let text = fs::read_to_string(graph_path.as_ref().unwrap())
                    .map_err(|error| LemmaError::message(error.to_string()))?;
                let graph = parse_relaxed_public(&text).map_err(LemmaError::message)?;
                let context_doc = default_context(&root_path).map_err(LemmaError::message)?;
                let context = lemma_context_from_dict(
                    context_doc
                        .get("context")
                        .ok_or_else(|| LemmaError::message("context missing"))?,
                )
                .map_err(LemmaError::message)?;
                let mut cache = LemmaCache::new(
                    Path::new(workdir.as_ref().unwrap()),
                    &context,
                    &mode,
                    &task_id,
                    None,
                )?;
                recheck_graph(&mut cache, &graph, &changed, !admit_only)
            })();
            match result {
                Ok(report) => {
                    let text = report.dumps_pretty(2, true, true) + "\n";
                    if !out.is_empty() {
                        let out_path = PathBuf::from(&out);
                        if let Some(parent) = out_path.parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = fs::create_dir_all(parent);
                            }
                        }
                        if let Err(error) = fs::write(&out_path, text.as_bytes()) {
                            eprintln!("lemma_cache: refused/error: {error}");
                            return 3;
                        }
                    }
                    print!("{text}");
                    if matches!(report.get("admission_ok"), Some(J::Bool(true))) {
                        0
                    } else {
                        1
                    }
                }
                Err(error) => {
                    eprintln!("lemma_cache: refused/error: {error}");
                    3
                }
            }
        }
        "demo" => {
            let mut workdir: Option<String> = None;
            let mut mode = "development".to_string();
            let mut task_id = "t11.116.6-demo".to_string();
            let mut out = String::new();
            while i < argv.len() {
                let arg = argv[i].clone();
                let (key, inline) = match arg.strip_prefix("--") {
                    Some(rest) => match rest.split_once('=') {
                        Some((k, v)) => (k.to_string(), Some(v.to_string())),
                        None => (rest.to_string(), None),
                    },
                    None => {
                        eprintln!("lemma_cache.py: error: unrecognized arguments: {arg}");
                        return 2;
                    }
                };
                let value = match inline {
                    Some(v) => v,
                    None => {
                        i += 1;
                        if i >= argv.len() {
                            eprintln!(
                                "lemma_cache.py: error: argument --{key}: expected one argument"
                            );
                            return 2;
                        }
                        argv[i].clone()
                    }
                };
                match key.as_str() {
                    "workdir" => workdir = Some(value),
                    "mode" => mode = value,
                    "task-id" => task_id = value,
                    "out" => out = value,
                    _ => {
                        eprintln!("lemma_cache.py: error: unrecognized arguments: --{key}");
                        return 2;
                    }
                }
                i += 1;
            }
            let Some(workdir) = workdir else {
                eprintln!("lemma_cache.py: error: the following arguments are required: --workdir");
                return 2;
            };
            if !MODES.contains(&mode.as_str()) {
                eprintln!("lemma_cache.py: error: argument --mode: invalid choice: {mode:?}");
                return 2;
            }
            match run_demo(&root_path, Path::new(&workdir), &mode, &task_id) {
                Ok(report) => {
                    let text = report.dumps_pretty(2, true, true) + "\n";
                    if !out.is_empty() {
                        let out_path = PathBuf::from(&out);
                        if let Some(parent) = out_path.parent() {
                            if !parent.as_os_str().is_empty() {
                                let _ = fs::create_dir_all(parent);
                            }
                        }
                        if let Err(error) = fs::write(&out_path, text.as_bytes()) {
                            eprintln!("lemma_cache: refused/error: {error}");
                            return 3;
                        }
                    }
                    print!("{text}");
                    0
                }
                Err(error) => {
                    eprintln!("lemma_cache: refused/error: {error}");
                    3
                }
            }
        }
        other => {
            eprintln!("lemma_cache.py: error: argument command: invalid choice: {other:?}");
            2
        }
    }
}
