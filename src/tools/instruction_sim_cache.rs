//! Native port of `tools/instruction_sim_cache.py` (T11.131.7d).
//! **Not on the verdict path; no Python runtime dependency.**

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::instruction_sim_core as core;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, JsonError, ParseOptions, J};
use crate::tools::sha256;

pub const PROTOCOL: &str = core::PROTOCOL;
pub const SCHEMA_VERSION: u64 = core::SCHEMA_VERSION;
pub const KIND_EFFECT: &str = "instruction-effect";
pub const KIND_PREFIX: &str = "prefix-simulation";
pub const CAP_EFFECT: &str = core::CAP_EFFECT;
pub const CAP_PREFIX: &str = core::CAP_PREFIX;
pub const MODES: &[&str] = &core::MODES;
pub const MAX_ENTRY_BYTES: usize = 8 * 1024 * 1024;
pub const PROHIBITED_PROVENANCE_TERMS: &[&str] = &core::PROHIBITED_PROVENANCE_TERMS;

const DEFAULT_SOURCES: &[(&str, &str)] = &[
    ("semantics_digest", "src/tools/derive.rs"),
    ("decoder_digest", "src/tools/disasm.rs"),
    (
        "environment_digest",
        "research/sealed/sealed-clean/allowlist.json",
    ),
    ("algorithm_digest", "src/tools/instruction_sim_cache.rs"),
];

#[derive(Debug, Clone)]
pub enum CacheError {
    NotFound,
    Exists,
    Refusal { reason: String, detail: String },
    Message(String),
}

impl CacheError {
    fn refusal(reason: &str, detail: impl Into<String>) -> Self {
        CacheError::Refusal {
            reason: reason.to_string(),
            detail: detail.into(),
        }
    }
    fn message(message: impl Into<String>) -> Self {
        CacheError::Message(message.into())
    }
}

impl std::fmt::Display for CacheError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CacheError::NotFound => write!(f, "file not found"),
            CacheError::Exists => write!(f, "file exists"),
            CacheError::Refusal { reason, detail } => {
                if detail.is_empty() {
                    write!(f, "{reason}")
                } else {
                    write!(f, "{reason}: {detail}")
                }
            }
            CacheError::Message(message) => write!(f, "{message}"),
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

fn validate_hex64(value: &str, label: &str) -> Result<(), CacheError> {
    if is_lower_hex64(value) {
        Ok(())
    } else {
        Err(CacheError::message(format!(
            "{label} must be a lower-case 64-hex SHA-256 digest"
        )))
    }
}

fn validate_token(value: &str, label: &str) -> Result<(), CacheError> {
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
        Err(CacheError::message(format!(
            "{label} must be a safe token, got {}",
            gov_util::py_repr(value)
        )))
    }
}

fn j_truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Int(n)) => *n != 0,
        Some(J::UInt(n)) => *n != 0,
        Some(J::Float(f)) => *f != 0.0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        Some(J::BigInt(t)) => t != "0",
        Some(J::IntKeyObj(m)) => !m.is_empty(),
    }
}

pub fn json_eq_py(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| json_eq_py(p, q))
        }
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    y.iter()
                        .find(|(k2, _)| k2 == k)
                        .map(|(_, v2)| json_eq_py(v, v2))
                        .unwrap_or(false)
                })
        }
        (J::IntKeyObj(x), J::IntKeyObj(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y.iter())
                    .all(|((k1, v1), (k2, v2))| k1 == k2 && json_eq_py(v1, v2))
        }
        _ => {
            let num = |v: &J| -> Option<f64> {
                match v {
                    J::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
                    J::Int(n) => Some(*n as f64),
                    J::UInt(n) => Some(*n as f64),
                    J::Float(f) => Some(*f),
                    _ => None,
                }
            };
            match (num(a), num(b)) {
                (Some(x), Some(y)) => x == y,
                _ => false,
            }
        }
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

pub fn sha256_file(path: &Path) -> Result<String, CacheError> {
    sha256::hex_file(path).map_err(CacheError::message)
}

pub fn normalize_arch(arch: &str) -> Result<String, CacheError> {
    core::normalize_arch(arch).map_err(CacheError::message)
}

#[derive(Debug, Clone)]
pub struct CacheContext {
    pub semantics_digest: String,
    pub decoder_digest: String,
    pub environment_digest: String,
    pub algorithm_digest: String,
}

impl CacheContext {
    pub fn validate(
        semantics_digest: &str,
        decoder_digest: &str,
        environment_digest: &str,
        algorithm_digest: &str,
    ) -> Result<CacheContext, CacheError> {
        validate_hex64(semantics_digest, "semantics_digest")?;
        validate_hex64(decoder_digest, "decoder_digest")?;
        validate_hex64(environment_digest, "environment_digest")?;
        validate_hex64(algorithm_digest, "algorithm_digest")?;
        Ok(CacheContext {
            semantics_digest: semantics_digest.to_string(),
            decoder_digest: decoder_digest.to_string(),
            environment_digest: environment_digest.to_string(),
            algorithm_digest: algorithm_digest.to_string(),
        })
    }

    pub fn as_dict(&self) -> J {
        J::obj(vec![
            ("semantics_digest", J::str(self.semantics_digest.clone())),
            ("decoder_digest", J::str(self.decoder_digest.clone())),
            (
                "environment_digest",
                J::str(self.environment_digest.clone()),
            ),
            ("algorithm_digest", J::str(self.algorithm_digest.clone())),
        ])
    }
}

pub fn default_context(root: &Path) -> Result<J, CacheError> {
    let ctx = core::default_context(root).map_err(CacheError::message)?;
    let mut context = Vec::new();
    let mut sources = Vec::new();
    for (key, rel) in DEFAULT_SOURCES {
        let digest = match *key {
            "semantics_digest" => ctx.semantics_digest.clone(),
            "decoder_digest" => ctx.decoder_digest.clone(),
            "environment_digest" => ctx.environment_digest.clone(),
            _ => ctx.algorithm_digest.clone(),
        };
        context.push(((*key).to_string(), J::Str(digest)));
        sources.push(((*key).to_string(), J::str(*rel)));
    }
    Ok(J::obj(vec![
        ("context", J::Obj(context)),
        ("sources", J::Obj(sources)),
    ]))
}

fn digest_field(doc: &J, key: &str) -> Result<String, CacheError> {
    doc.get(key)
        .and_then(J::as_str)
        .map(|s| s.to_string())
        .ok_or_else(|| CacheError::message(format!("missing {key}")))
}

pub fn context_from_digests(doc: &J) -> Result<CacheContext, CacheError> {
    CacheContext::validate(
        &digest_field(doc, "semantics_digest")?,
        &digest_field(doc, "decoder_digest")?,
        &digest_field(doc, "environment_digest")?,
        &digest_field(doc, "algorithm_digest")?,
    )
}

fn context_as_core(context: &CacheContext) -> core::CacheContext {
    core::CacheContext {
        semantics_digest: context.semantics_digest.clone(),
        decoder_digest: context.decoder_digest.clone(),
        environment_digest: context.environment_digest.clone(),
        algorithm_digest: context.algorithm_digest.clone(),
    }
}

#[derive(Debug, Clone, Default)]
pub struct CacheStats {
    pub effect_lookups: i64,
    pub effect_hits: i64,
    pub effect_misses: i64,
    pub effect_decoder_calls: i64,
    pub prefix_routine_lookups: i64,
    pub prefix_routine_hits: i64,
    pub prefix_steps_reused: i64,
    pub prefix_bytes_reused: i64,
    pub prefix_entries_written: i64,
    pub simulated_steps: i64,
    pub routines: i64,
}

impl CacheStats {
    pub fn snapshot(&self) -> BTreeMap<String, i64> {
        let mut out = BTreeMap::new();
        out.insert("effect_lookups".to_string(), self.effect_lookups);
        out.insert("effect_hits".to_string(), self.effect_hits);
        out.insert("effect_misses".to_string(), self.effect_misses);
        out.insert(
            "effect_decoder_calls".to_string(),
            self.effect_decoder_calls,
        );
        out.insert(
            "prefix_routine_lookups".to_string(),
            self.prefix_routine_lookups,
        );
        out.insert("prefix_routine_hits".to_string(), self.prefix_routine_hits);
        out.insert("prefix_steps_reused".to_string(), self.prefix_steps_reused);
        out.insert("prefix_bytes_reused".to_string(), self.prefix_bytes_reused);
        out.insert(
            "prefix_entries_written".to_string(),
            self.prefix_entries_written,
        );
        out.insert("simulated_steps".to_string(), self.simulated_steps);
        out.insert("routines".to_string(), self.routines);
        out
    }

    pub fn snapshot_json(&self) -> J {
        J::obj(
            self.snapshot()
                .into_iter()
                .map(|(k, v)| (k, J::int(v)))
                .collect::<Vec<_>>(),
        )
    }

    pub fn delta(
        before: &BTreeMap<String, i64>,
        after: &BTreeMap<String, i64>,
    ) -> BTreeMap<String, i64> {
        after
            .iter()
            .map(|(k, v)| (k.clone(), *v - *before.get(k).unwrap_or(&0)))
            .collect()
    }

    pub fn rates(counts: &BTreeMap<String, i64>) -> J {
        let lookups = *counts.get("effect_lookups").unwrap_or(&0);
        let hits = *counts.get("effect_hits").unwrap_or(&0);
        let prefix_lookups = *counts.get("prefix_routine_lookups").unwrap_or(&0);
        let prefix_hits = *counts.get("prefix_routine_hits").unwrap_or(&0);
        let reused = *counts.get("prefix_steps_reused").unwrap_or(&0);
        let simulated = *counts.get("simulated_steps").unwrap_or(&0);
        let total_steps = reused + simulated;
        let rate = |num: i64, den: i64| -> J {
            if den == 0 {
                J::Null
            } else {
                J::Float(py_round(num as f64 / den as f64, 6))
            }
        };
        J::obj(vec![
            ("effect_hit_rate", rate(hits, lookups)),
            ("prefix_routine_hit_rate", rate(prefix_hits, prefix_lookups)),
            ("prefix_step_reuse_rate", rate(reused, total_steps)),
        ])
    }
}

fn counts_json(counts: &BTreeMap<String, i64>) -> J {
    J::obj(
        counts
            .iter()
            .map(|(k, v)| (k.clone(), J::int(*v)))
            .collect::<Vec<_>>(),
    )
}

// ---------------------------------------------------------------------------
// Effects and state conversion
// ---------------------------------------------------------------------------

pub fn canonical_effect_j(effect: &J) -> Result<J, CacheError> {
    let registers_value = effect.get("registers");
    let registers: Vec<J> = match registers_value {
        None => Vec::new(),
        Some(J::Arr(items)) => items.clone(),
        _ => return Err(CacheError::message("effect registers must be a list")),
    };
    let mut clean: Vec<String> = registers
        .iter()
        .filter_map(|item| match item {
            J::Str(text) if !text.trim().is_empty() => Some(text.trim().to_lowercase()),
            _ => None,
        })
        .collect();
    clean.sort();
    clean.dedup();
    Ok(J::obj(vec![
        ("registers", J::Arr(clean.into_iter().map(J::Str).collect())),
        (
            "writes_flags",
            J::Bool(j_truthy(effect.get("writes_flags"))),
        ),
        (
            "writes_memory",
            J::Bool(j_truthy(effect.get("writes_memory"))),
        ),
        (
            "control_flow",
            J::Bool(j_truthy(effect.get("control_flow"))),
        ),
    ]))
}

fn effect_from_j(effect: &J) -> Result<core::Effect, CacheError> {
    let canonical = canonical_effect_j(effect)?;
    let registers: Vec<String> = canonical
        .get("registers")
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    Ok(core::Effect::new(
        registers,
        matches!(canonical.get("writes_flags"), Some(J::Bool(true))),
        matches!(canonical.get("writes_memory"), Some(J::Bool(true))),
        matches!(canonical.get("control_flow"), Some(J::Bool(true))),
    ))
}

fn state_to_j(state: &core::State) -> J {
    state.to_json()
}

fn state_from_j(value: &J) -> Result<core::State, CacheError> {
    let arch = value
        .get("arch")
        .and_then(J::as_str)
        .ok_or_else(|| CacheError::refusal("payload-schema-mismatch", "state"))?
        .to_string();
    let step = value
        .get("step")
        .and_then(J::as_i64)
        .filter(|n| *n >= 0)
        .ok_or_else(|| CacheError::refusal("payload-schema-mismatch", "state"))?
        as u64;
    let mut registers = BTreeMap::new();
    if let Some(members) = value.get("registers").and_then(J::as_obj) {
        for (key, item) in members {
            let text = item
                .as_str()
                .ok_or_else(|| CacheError::refusal("payload-schema-mismatch", "state"))?;
            registers.insert(key.clone(), text.to_string());
        }
    } else {
        return Err(CacheError::refusal("payload-schema-mismatch", "state"));
    }
    let flags = match value.get("flags") {
        Some(J::Null) | None => None,
        Some(J::Str(text)) => Some(text.clone()),
        _ => return Err(CacheError::refusal("payload-schema-mismatch", "state")),
    };
    let memory = value
        .get("memory")
        .and_then(J::as_str)
        .ok_or_else(|| CacheError::refusal("payload-schema-mismatch", "state"))?
        .to_string();
    let control_flow = match value.get("control_flow") {
        Some(J::Bool(b)) => *b,
        _ => return Err(CacheError::refusal("payload-schema-mismatch", "state")),
    };
    let chain = value
        .get("effect_chain_sha256")
        .and_then(J::as_str)
        .ok_or_else(|| CacheError::refusal("payload-schema-mismatch", "state"))?
        .to_string();
    Ok(core::State {
        arch,
        step,
        registers,
        flags,
        memory,
        control_flow,
        effect_chain_sha256: chain,
    })
}

// ---------------------------------------------------------------------------
// Filesystem helpers
// ---------------------------------------------------------------------------

fn path_display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn check_not_symlink(path: &Path) -> Result<(), CacheError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Ok(()),
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                Err(CacheError::refusal("symlink-refused", path_display(path)))
            } else {
                Ok(())
            }
        }
    }
}

fn read_regular_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, CacheError> {
    check_not_symlink(path)?;
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(CacheError::NotFound)
        }
        Err(error) => {
            return Err(CacheError::refusal(
                "unreadable-entry",
                format!("{}: {error}", path_display(path)),
            ))
        }
    };
    if !meta.is_file() {
        return Err(CacheError::refusal("not-regular-file", path_display(path)));
    }
    if meta.len() as usize > max_bytes {
        return Err(CacheError::refusal(
            "entry-too-large",
            format!("{}: {}", path_display(path), meta.len()),
        ));
    }
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) => {
            return Err(CacheError::refusal(
                "unreadable-entry",
                format!("{}: {error}", path_display(path)),
            ))
        }
    };
    if data.len() > max_bytes {
        return Err(CacheError::refusal("entry-too-large", path_display(path)));
    }
    Ok(data)
}

fn mkdir_safe(path: &Path, mode: u32) -> Result<(), CacheError> {
    let exists = fs::symlink_metadata(path).is_ok();
    if exists {
        check_not_symlink(path)?;
        if !path.is_dir() {
            return Err(CacheError::refusal("not-a-directory", path_display(path)));
        }
        return Ok(());
    }
    fs::create_dir_all(path)
        .map_err(|error| CacheError::message(format!("{}: {error}", path_display(path))))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
    }
    Ok(())
}

fn write_exclusive(path: &Path, data: &[u8], mode: u32) -> Result<(), CacheError> {
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(CacheError::Exists)
        }
        Err(error) => {
            return Err(CacheError::refusal(
                "unreadable-entry",
                format!("{}: {error}", path_display(path)),
            ))
        }
    };
    if let Err(error) = file.write_all(data).and_then(|_| file.flush()) {
        let _ = fs::remove_file(path);
        return Err(CacheError::message(error.to_string()));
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

fn strict_json_loads(text: &str) -> Result<J, CacheError> {
    match py_json::parse(text, ParseOptions::strict_duplicates_only()) {
        Ok(value) => Ok(value),
        Err(JsonError::DuplicateKey(key)) => Err(CacheError::refusal(
            "malformed-entry",
            format!("duplicate key {}", gov_util::py_repr(&key)),
        )),
        Err(error) => Err(CacheError::refusal(
            "malformed-entry",
            json_error_message(&error),
        )),
    }
}

// ---------------------------------------------------------------------------
// Instruction cache
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct InstructionSimCache {
    pub root: PathBuf,
    pub context: CacheContext,
    pub mode: String,
    pub task_id: String,
    pub namespace: String,
    pub entries_dir: PathBuf,
    pub namespace_dir: PathBuf,
    pub stats: CacheStats,
}

fn key_material(
    kind: &str,
    arch: &str,
    bytes_sha256: &str,
    bytes_length: usize,
    context: &CacheContext,
    extra: Option<Vec<(String, J)>>,
) -> Result<J, CacheError> {
    let mut members = vec![
        ("protocol".to_string(), J::str(PROTOCOL)),
        ("schema_version".to_string(), J::int(SCHEMA_VERSION as i64)),
        ("kind".to_string(), J::str(kind)),
        ("arch".to_string(), J::str(normalize_arch(arch)?)),
        ("bytes_sha256".to_string(), J::str(bytes_sha256)),
        ("bytes_length".to_string(), J::int(bytes_length as i64)),
        (
            "semantics_digest".to_string(),
            J::str(context.semantics_digest.clone()),
        ),
        (
            "decoder_digest".to_string(),
            J::str(context.decoder_digest.clone()),
        ),
        (
            "environment_digest".to_string(),
            J::str(context.environment_digest.clone()),
        ),
        (
            "algorithm_digest".to_string(),
            J::str(context.algorithm_digest.clone()),
        ),
    ];
    if let Some(extra) = extra {
        members.extend(extra);
    }
    Ok(J::obj(members))
}

pub fn key_for_material(material: &J) -> String {
    sha256_text(&canonical_json(material))
}

impl InstructionSimCache {
    pub fn new(
        root: &Path,
        context: &CacheContext,
        mode: &str,
        task_id: &str,
        namespace: Option<&str>,
    ) -> Result<InstructionSimCache, CacheError> {
        if !MODES.contains(&mode) {
            return Err(CacheError::message(format!(
                "unsupported cache mode {}",
                gov_util::py_repr(mode)
            )));
        }
        validate_token(task_id, "task_id")?;
        let namespace = namespace
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("task-{task_id}"));
        validate_token(&namespace, "namespace")?;
        let derived = format!("task-{task_id}");
        if mode == "sealed" && namespace != derived {
            return Err(CacheError::refusal(
                "sealed-namespace-refused",
                format!(
                    "sealed mode requires task-local namespace {}",
                    gov_util::py_repr(&derived)
                ),
            ));
        }
        if namespace != derived && !namespace.starts_with(&format!("task-{task_id}-")) {
            return Err(CacheError::refusal(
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
        let mut cache = InstructionSimCache {
            root,
            context: context.clone(),
            mode: mode.to_string(),
            task_id: task_id.to_string(),
            namespace,
            entries_dir: PathBuf::new(),
            namespace_dir: namespace_dir.clone(),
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

    fn ensure_namespace_identity(&mut self) -> Result<(), CacheError> {
        let identity_path = self.namespace_dir.join(".namespace.json");
        let expected = self.namespace_identity();
        let expected_bytes = format!("{}\n", canonical_json(&expected));
        if fs::symlink_metadata(&identity_path).is_ok() {
            let raw = read_regular_file(&identity_path, 65536)?;
            let text = String::from_utf8(raw)
                .map_err(|error| CacheError::refusal("malformed-entry", error.to_string()))?;
            let actual = strict_json_loads(&text)?;
            if !json_eq_py(&actual, &expected) {
                return Err(CacheError::refusal(
                    "namespace-identity-mismatch",
                    path_display(&identity_path),
                ));
            }
            return Ok(());
        }
        match write_exclusive(&identity_path, expected_bytes.as_bytes(), 0o444) {
            Ok(()) => Ok(()),
            Err(CacheError::Exists) => self.ensure_namespace_identity(),
            Err(error) => Err(error),
        }
    }

    fn effect_material(&self, arch: &str, raw_bytes: &[u8]) -> Result<(String, J), CacheError> {
        if raw_bytes.is_empty() {
            return Err(CacheError::message(
                "instruction bytes must be non-empty bytes",
            ));
        }
        let material = key_material(
            KIND_EFFECT,
            arch,
            &sha256_bytes(raw_bytes),
            raw_bytes.len(),
            &self.context,
            None,
        )?;
        Ok((key_for_material(&material), material))
    }

    fn prefix_material(
        &self,
        arch: &str,
        prefix_bytes: &[u8],
        instruction_count: usize,
        initial_state_sha256: &str,
    ) -> Result<(String, J), CacheError> {
        if prefix_bytes.is_empty() {
            return Err(CacheError::message("prefix bytes must be non-empty bytes"));
        }
        if instruction_count < 1 {
            return Err(CacheError::message("instruction_count must be >= 1"));
        }
        validate_hex64(initial_state_sha256, "initial_state_digest")?;
        let material = key_material(
            KIND_PREFIX,
            arch,
            &sha256_bytes(prefix_bytes),
            prefix_bytes.len(),
            &self.context,
            Some(vec![
                (
                    "instruction_count".to_string(),
                    J::int(instruction_count as i64),
                ),
                (
                    "initial_state_digest".to_string(),
                    J::str(initial_state_sha256),
                ),
            ]),
        )?;
        Ok((key_for_material(&material), material))
    }

    pub fn effect_key(&self, arch: &str, raw_bytes: &[u8]) -> Result<(String, J), CacheError> {
        self.effect_material(arch, raw_bytes)
    }

    pub fn prefix_key(
        &self,
        arch: &str,
        prefix_bytes: &[u8],
        instruction_count: usize,
        initial_state_sha256: &str,
    ) -> Result<(String, J), CacheError> {
        self.prefix_material(arch, prefix_bytes, instruction_count, initial_state_sha256)
    }

    fn expected_capability(&self, kind: &str) -> &'static str {
        if kind == KIND_EFFECT {
            CAP_EFFECT
        } else {
            CAP_PREFIX
        }
    }

    fn expected_basis(&self, kind: &str) -> &'static str {
        if kind == KIND_EFFECT {
            "instruction-bytes-and-arch"
        } else {
            "unchanged-prefix"
        }
    }

    fn provenance_source(&self, kind: &str) -> &'static str {
        if kind == KIND_EFFECT {
            "approved-decoder"
        } else {
            "task-local-simulation"
        }
    }

    fn validate_provenance(
        &self,
        kind: &str,
        provenance: &J,
        capability: &str,
    ) -> Result<(), CacheError> {
        let Some(members) = provenance.as_obj() else {
            return Err(CacheError::refusal(
                "entry-schema-mismatch",
                "provenance type",
            ));
        };
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if keys != ["source", "basis", "tags"].into_iter().collect() {
            return Err(CacheError::refusal(
                "entry-schema-mismatch",
                "provenance keys",
            ));
        }
        let source = provenance.get("source").and_then(J::as_str);
        let basis = provenance.get("basis").and_then(J::as_str);
        let (Some(source), Some(basis)) = (source, basis) else {
            return Err(CacheError::refusal(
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
                            return Err(CacheError::refusal(
                                "entry-schema-mismatch",
                                "provenance tags",
                            ))
                        }
                    }
                }
                out
            }
            _ => {
                return Err(CacheError::refusal(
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
                return Err(CacheError::refusal(
                    "prohibited-provenance",
                    format!("term {} is forbidden", gov_util::py_repr(term)),
                ));
            }
        }
        if basis != self.expected_basis(kind) {
            return Err(CacheError::refusal(
                "provenance-basis-mismatch",
                format!(
                    "expected {}, got {}",
                    gov_util::py_repr(self.expected_basis(kind)),
                    gov_util::py_repr(basis)
                ),
            ));
        }
        if capability != self.expected_capability(kind) {
            return Err(CacheError::refusal(
                "capability-refused",
                format!(
                    "expected {}, got {}",
                    gov_util::py_repr(self.expected_capability(kind)),
                    gov_util::py_repr(capability)
                ),
            ));
        }
        let allowed = if self.mode == "sealed" {
            vec![self.provenance_source(kind)]
        } else {
            vec!["approved-decoder", "task-local-simulation"]
        };
        if !allowed.contains(&source) {
            let reason = if self.mode == "sealed" {
                "sealed-provenance-refused"
            } else {
                "provenance-source-refused"
            };
            return Err(CacheError::refusal(
                reason,
                format!("source {}", gov_util::py_repr(source)),
            ));
        }
        Ok(())
    }

    fn validate_scope(&self, scope: &J) -> Result<(), CacheError> {
        let Some(members) = scope.as_obj() else {
            return Err(CacheError::refusal("entry-schema-mismatch", "scope type"));
        };
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if keys != ["mode", "namespace", "task_id"].into_iter().collect() {
            return Err(CacheError::refusal("entry-schema-mismatch", "scope keys"));
        }
        let scope_mode = scope.get("mode").and_then(J::as_str);
        let scope_namespace = scope.get("namespace").and_then(J::as_str);
        let scope_task = scope.get("task_id").and_then(J::as_str);
        let (Some(scope_mode), Some(scope_namespace), Some(scope_task)) =
            (scope_mode, scope_namespace, scope_task)
        else {
            return Err(CacheError::refusal("entry-schema-mismatch", "scope types"));
        };
        if self.mode == "sealed" {
            if scope_mode != "sealed" {
                return Err(CacheError::refusal(
                    "sealed-cross-task-reuse",
                    format!(
                        "non-sealed scope {} refused in sealed mode",
                        gov_util::py_repr(scope_mode)
                    ),
                ));
            }
            if scope_task != self.task_id || scope_namespace != self.namespace {
                return Err(CacheError::refusal(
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
            return Err(CacheError::refusal(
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

    fn validate_payload(&self, kind: &str, payload: &J, material: &J) -> Result<(), CacheError> {
        let Some(members) = payload.as_obj() else {
            return Err(CacheError::refusal(
                "payload-schema-mismatch",
                "payload type",
            ));
        };
        let keys: BTreeSet<&str> = members.iter().map(|(k, _)| k.as_str()).collect();
        if kind == KIND_EFFECT {
            if keys
                != ["arch", "instruction_bytes_sha256", "effect"]
                    .into_iter()
                    .collect()
            {
                return Err(CacheError::refusal(
                    "payload-schema-mismatch",
                    "effect keys",
                ));
            }
            if !matches!(
                (payload.get("arch"), material.get("arch")),
                (Some(J::Str(a)), Some(J::Str(b))) if a == b
            ) {
                return Err(CacheError::refusal("payload-mismatch", "arch"));
            }
            if !matches!(
                (
                    payload.get("instruction_bytes_sha256"),
                    material.get("bytes_sha256")
                ),
                (Some(J::Str(a)), Some(J::Str(b))) if a == b
            ) {
                return Err(CacheError::refusal("payload-mismatch", "bytes"));
            }
            let Some(effect) = payload.get("effect") else {
                return Err(CacheError::refusal(
                    "payload-schema-mismatch",
                    "effect type",
                ));
            };
            if effect.as_obj().is_none() {
                return Err(CacheError::refusal(
                    "payload-schema-mismatch",
                    "effect type",
                ));
            }
            let canonical = canonical_effect_j(effect)
                .map_err(|_| CacheError::refusal("payload-schema-mismatch", "effect type"))?;
            if !json_eq_py(&canonical, effect) {
                return Err(CacheError::refusal(
                    "payload-schema-mismatch",
                    "effect canonical",
                ));
            }
            return Ok(());
        }
        if kind == KIND_PREFIX {
            if keys
                != [
                    "arch",
                    "prefix_sha256",
                    "instruction_count",
                    "initial_state_digest",
                    "state",
                ]
                .into_iter()
                .collect()
            {
                return Err(CacheError::refusal(
                    "payload-schema-mismatch",
                    "prefix keys",
                ));
            }
            if !matches!(
                (payload.get("arch"), material.get("arch")),
                (Some(J::Str(a)), Some(J::Str(b))) if a == b
            ) {
                return Err(CacheError::refusal("payload-mismatch", "arch"));
            }
            if !matches!(
                (payload.get("prefix_sha256"), material.get("bytes_sha256")),
                (Some(J::Str(a)), Some(J::Str(b))) if a == b
            ) {
                return Err(CacheError::refusal("payload-mismatch", "prefix bytes"));
            }
            let count_matches = match (
                payload.get("instruction_count"),
                material.get("instruction_count"),
            ) {
                (Some(a), Some(b)) => json_eq_py(a, b),
                _ => false,
            };
            if !count_matches {
                return Err(CacheError::refusal("payload-mismatch", "instruction count"));
            }
            if !matches!(
                (
                    payload.get("initial_state_digest"),
                    material.get("initial_state_digest")
                ),
                (Some(J::Str(a)), Some(J::Str(b))) if a == b
            ) {
                return Err(CacheError::refusal("payload-mismatch", "initial state"));
            }
            let Some(state) = payload.get("state") else {
                return Err(CacheError::refusal("payload-schema-mismatch", "state type"));
            };
            let Some(state_members) = state.as_obj() else {
                return Err(CacheError::refusal("payload-schema-mismatch", "state type"));
            };
            let required: BTreeSet<&str> = [
                "arch",
                "step",
                "registers",
                "flags",
                "memory",
                "control_flow",
                "effect_chain_sha256",
            ]
            .into_iter()
            .collect();
            let state_keys: BTreeSet<&str> =
                state_members.iter().map(|(k, _)| k.as_str()).collect();
            if state_keys != required {
                return Err(CacheError::refusal("payload-schema-mismatch", "state keys"));
            }
            if !matches!(
                (state.get("arch"), material.get("arch")),
                (Some(J::Str(a)), Some(J::Str(b))) if a == b
            ) {
                return Err(CacheError::refusal("payload-mismatch", "state arch"));
            }
            let step_matches = match (state.get("step"), material.get("instruction_count")) {
                (Some(a), Some(b)) => json_eq_py(a, b),
                _ => false,
            };
            if !step_matches {
                return Err(CacheError::refusal("payload-mismatch", "state step"));
            }
            return Ok(());
        }
        Err(CacheError::refusal("unsupported-kind", kind))
    }

    fn validate_entry(
        &self,
        entry: &J,
        kind: &str,
        expected_key: &str,
        expected_material: &J,
    ) -> Result<J, CacheError> {
        let Some(members) = entry.as_obj() else {
            return Err(CacheError::refusal("entry-schema-mismatch", "root"));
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
            let diff: Vec<String> = keys
                .symmetric_difference(&required)
                .map(|s| (*s).to_string())
                .collect();
            let mut sorted = diff;
            sorted.sort();
            return Err(CacheError::refusal(
                "entry-schema-mismatch",
                format!("keys={}", gov_util::py_list_repr(&sorted)),
            ));
        }
        if !matches!(entry.get("protocol"), Some(J::Str(s)) if s == PROTOCOL) {
            return Err(CacheError::refusal(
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
            return Err(CacheError::refusal(
                "schema-version-mismatch",
                entry
                    .get("schema_version")
                    .map(J::py_str)
                    .unwrap_or_else(|| "None".to_string()),
            ));
        }
        if !matches!(entry.get("kind"), Some(J::Str(s)) if s == kind) {
            return Err(CacheError::refusal(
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
            return Err(CacheError::refusal("entry-hash-mismatch", expected_key));
        }
        if !matches!(entry.get("key"), Some(J::Str(s)) if s == expected_key) {
            return Err(CacheError::refusal("key-mismatch", expected_key));
        }
        let material = entry.get("key_material");
        let material_ok = match material {
            Some(value) if value.as_obj().is_some() => json_eq_py(value, expected_material),
            _ => false,
        };
        if !material_ok {
            return Err(CacheError::refusal("key-material-mismatch", expected_key));
        }
        let material = material.unwrap();
        if key_for_material(material) != expected_key {
            return Err(CacheError::refusal("key-digest-mismatch", expected_key));
        }
        let Some(scope) = entry.get("scope") else {
            return Err(CacheError::refusal("entry-schema-mismatch", "scope type"));
        };
        if scope.as_obj().is_none() {
            return Err(CacheError::refusal("entry-schema-mismatch", "scope type"));
        }
        self.validate_scope(scope)?;
        let capability = match entry.get("capability").and_then(J::as_str) {
            Some(text) => text,
            None => {
                return Err(CacheError::refusal(
                    "entry-schema-mismatch",
                    "capability type",
                ))
            }
        };
        let Some(provenance) = entry.get("provenance") else {
            return Err(CacheError::refusal(
                "entry-schema-mismatch",
                "provenance type",
            ));
        };
        if provenance.as_obj().is_none() {
            return Err(CacheError::refusal(
                "entry-schema-mismatch",
                "provenance type",
            ));
        }
        self.validate_provenance(kind, provenance, capability)?;
        let Some(payload) = entry.get("payload") else {
            return Err(CacheError::refusal(
                "payload-schema-mismatch",
                "payload type",
            ));
        };
        if payload.as_obj().is_none() {
            return Err(CacheError::refusal(
                "payload-schema-mismatch",
                "payload type",
            ));
        }
        if !matches!(
            entry.get("payload_sha256"),
            Some(J::Str(s)) if s == &sha256_text(&canonical_json(payload))
        ) {
            return Err(CacheError::refusal("payload-hash-mismatch", expected_key));
        }
        self.validate_payload(kind, payload, material)?;
        Ok(payload.clone())
    }

    fn entry_path(&self, kind: &str, key: &str) -> PathBuf {
        self.entries_dir.join(format!("{kind}-{key}.json"))
    }

    fn read_payload(
        &self,
        kind: &str,
        expected_key: &str,
        expected_material: &J,
    ) -> Result<Option<J>, CacheError> {
        let path = self.entry_path(kind, expected_key);
        check_not_symlink(&path)?;
        let raw = match read_regular_file(&path, MAX_ENTRY_BYTES) {
            Ok(raw) => raw,
            Err(CacheError::NotFound) => return Ok(None),
            Err(error) => return Err(error),
        };
        let text = String::from_utf8(raw)
            .map_err(|error| CacheError::refusal("malformed-entry", error.to_string()))?;
        let entry = strict_json_loads(&text)?;
        self.validate_entry(&entry, kind, expected_key, expected_material)
            .map(Some)
    }

    fn store_payload(
        &self,
        kind: &str,
        key: &str,
        material: &J,
        payload: &J,
    ) -> Result<bool, CacheError> {
        let payload_sha = sha256_text(&canonical_json(payload));
        let entry_body = J::obj(vec![
            ("protocol", J::str(PROTOCOL)),
            ("schema_version", J::int(SCHEMA_VERSION as i64)),
            ("kind", J::str(kind)),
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
            ("capability", J::str(self.expected_capability(kind))),
            (
                "provenance",
                J::obj(vec![
                    ("source", J::str(self.provenance_source(kind))),
                    ("basis", J::str(self.expected_basis(kind))),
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
        let path = self.entry_path(kind, key);
        let exists = fs::symlink_metadata(&path).is_ok();
        let verify_existing = || -> Result<bool, CacheError> {
            let existing_payload = self.read_payload(kind, key, material)?;
            if existing_payload.is_none() {
                return Err(CacheError::refusal("entry-schema-mismatch", "root"));
            }
            let existing_raw = read_regular_file(&path, MAX_ENTRY_BYTES)?;
            let text = String::from_utf8(existing_raw)
                .map_err(|error| CacheError::refusal("malformed-entry", error.to_string()))?;
            let existing_entry = strict_json_loads(&text)?;
            if canonical_json(&existing_entry) != canonical_json(&entry) {
                return Err(CacheError::refusal("immutable-entry-conflict", key));
            }
            Ok(false)
        };
        if exists {
            return verify_existing();
        }
        match write_exclusive(&path, data.as_bytes(), 0o444) {
            Ok(()) => Ok(true),
            Err(CacheError::Exists) => verify_existing(),
            Err(error) => Err(error),
        }
    }

    fn effect_payload(
        &self,
        arch: &str,
        raw_bytes: &[u8],
        effect: &J,
    ) -> Result<(String, J, J), CacheError> {
        let (key, material) = self.effect_material(arch, raw_bytes)?;
        let canonical = canonical_effect_j(effect)?;
        let payload = J::obj(vec![
            ("arch", material.get("arch").cloned().unwrap_or(J::Null)),
            (
                "instruction_bytes_sha256",
                material.get("bytes_sha256").cloned().unwrap_or(J::Null),
            ),
            ("effect", canonical),
        ]);
        Ok((key, material, payload))
    }

    pub fn get_effect(&mut self, arch: &str, raw_bytes: &[u8]) -> Result<Option<J>, CacheError> {
        let (key, material) = self.effect_material(arch, raw_bytes)?;
        self.stats.effect_lookups += 1;
        let payload = self.read_payload(KIND_EFFECT, &key, &material)?;
        match payload {
            None => {
                self.stats.effect_misses += 1;
                Ok(None)
            }
            Some(payload) => {
                self.stats.effect_hits += 1;
                Ok(payload.get("effect").cloned())
            }
        }
    }

    pub fn put_effect(
        &mut self,
        arch: &str,
        raw_bytes: &[u8],
        effect: &J,
    ) -> Result<bool, CacheError> {
        let (key, material, payload) = self.effect_payload(arch, raw_bytes, effect)?;
        self.store_payload(KIND_EFFECT, &key, &material, &payload)
    }

    pub fn decode_effect(
        &mut self,
        arch: &str,
        raw_bytes: &[u8],
        decoder: Option<&mut dyn FnMut(&str, &[u8]) -> Result<J, CacheError>>,
    ) -> Result<J, CacheError> {
        if let Some(cached) = self.get_effect(arch, raw_bytes)? {
            return Ok(cached);
        }
        self.stats.effect_decoder_calls += 1;
        let raw_effect = match decoder {
            Some(func) => func(arch, raw_bytes)?,
            None => {
                return Err(CacheError::message(
                    "explicit decoder required without instruction context",
                ))
            }
        };
        let effect = canonical_effect_j(&raw_effect)?;
        self.put_effect(arch, raw_bytes, &effect)?;
        Ok(effect)
    }

    fn prefix_payload(
        &self,
        arch: &str,
        prefix_bytes: &[u8],
        instruction_count: usize,
        initial_state_sha256: &str,
        state: &core::State,
    ) -> Result<(String, J, J), CacheError> {
        let (key, material) =
            self.prefix_material(arch, prefix_bytes, instruction_count, initial_state_sha256)?;
        let payload = J::obj(vec![
            ("arch", material.get("arch").cloned().unwrap_or(J::Null)),
            (
                "prefix_sha256",
                material.get("bytes_sha256").cloned().unwrap_or(J::Null),
            ),
            ("instruction_count", J::int(instruction_count as i64)),
            ("initial_state_digest", J::str(initial_state_sha256)),
            ("state", state_to_j(state)),
        ]);
        Ok((key, material, payload))
    }

    pub fn get_prefix(
        &mut self,
        arch: &str,
        prefix_bytes: &[u8],
        instruction_count: usize,
        initial_state_sha256: &str,
    ) -> Result<Option<J>, CacheError> {
        let (key, material) =
            self.prefix_material(arch, prefix_bytes, instruction_count, initial_state_sha256)?;
        self.stats.prefix_routine_lookups += 1;
        let payload = self.read_payload(KIND_PREFIX, &key, &material)?;
        match payload {
            None => Ok(None),
            Some(payload) => {
                self.stats.prefix_routine_hits += 1;
                Ok(payload.get("state").cloned())
            }
        }
    }

    pub fn put_prefix(
        &mut self,
        arch: &str,
        prefix_bytes: &[u8],
        instruction_count: usize,
        initial_state_sha256: &str,
        state: &core::State,
    ) -> Result<bool, CacheError> {
        let (key, material, payload) = self.prefix_payload(
            arch,
            prefix_bytes,
            instruction_count,
            initial_state_sha256,
            state,
        )?;
        let wrote = self.store_payload(KIND_PREFIX, &key, &material, &payload)?;
        if wrote {
            self.stats.prefix_entries_written += 1;
        }
        Ok(wrote)
    }

    fn existing_prefix_keys(&self) -> Result<HashSet<String>, CacheError> {
        let prefix = format!("{KIND_PREFIX}-");
        let suffix = ".json";
        let mut keys = HashSet::new();
        let entries = fs::read_dir(&self.entries_dir)
            .map_err(|error| CacheError::refusal("unreadable-entries-dir", error.to_string()))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&prefix) && name.ends_with(suffix) {
                let key = &name[prefix.len()..name.len() - suffix.len()];
                if is_lower_hex64(key) {
                    keys.insert(key.to_string());
                }
            }
        }
        Ok(keys)
    }

    pub fn simulate_routine(
        &mut self,
        arch: &str,
        instructions: &[core::Instruction],
        mut raw_decoder: Option<&mut dyn FnMut(&str, &[u8]) -> Result<J, CacheError>>,
        store_prefixes: bool,
    ) -> Result<core::State, CacheError> {
        let arch = normalize_arch(arch)?;
        self.stats.routines += 1;
        let initial = core::initial_state(&arch).map_err(CacheError::message)?;
        let initial_digest = core::state_digest(&initial);
        let count = instructions.len();
        if count == 0 {
            return Ok(initial);
        }
        let mut prefix_bytes_list: Vec<Vec<u8>> = Vec::with_capacity(count + 1);
        prefix_bytes_list.push(Vec::new());
        for instruction in instructions {
            let mut next = prefix_bytes_list.last().cloned().unwrap_or_default();
            next.extend_from_slice(&instruction.raw_bytes);
            prefix_bytes_list.push(next);
        }
        let mut state = initial;
        let mut start = 0usize;
        self.stats.prefix_routine_lookups += 1;
        let cached_keys = self.existing_prefix_keys()?;
        for prefix_count in (1..=count).rev() {
            let (key, material) = self.prefix_material(
                &arch,
                &prefix_bytes_list[prefix_count],
                prefix_count,
                &initial_digest,
            )?;
            if !cached_keys.contains(&key) {
                continue;
            }
            if let Some(payload) = self.read_payload(KIND_PREFIX, &key, &material)? {
                let state_j = payload.get("state").cloned().unwrap_or(J::Null);
                state = state_from_j(&state_j)?;
                start = prefix_count;
                self.stats.prefix_routine_hits += 1;
                self.stats.prefix_steps_reused += prefix_count as i64;
                self.stats.prefix_bytes_reused += prefix_bytes_list[prefix_count].len() as i64;
                break;
            }
        }
        let core_context = context_as_core(&self.context);
        for index in start..count {
            let instruction = &instructions[index];
            let effect = if let Some(decoder) = raw_decoder.as_deref_mut() {
                self.decode_effect(&arch, &instruction.raw_bytes, Some(decoder))?
            } else {
                let cached = self.get_effect(&arch, &instruction.raw_bytes)?;
                if let Some(cached) = cached {
                    cached
                } else {
                    self.stats.effect_decoder_calls += 1;
                    let decoded = core::decode_instruction_effect(
                        &arch,
                        &instruction.mnemonic,
                        &instruction.operands,
                    )
                    .map_err(|_| CacheError::message("unsupported instruction"))?;
                    let effect_j = decoded.to_json();
                    self.put_effect(&arch, &instruction.raw_bytes, &effect_j)?;
                    effect_j
                }
            };
            let effect_obj = effect_from_j(&effect)?;
            state = core::apply_instruction(&state, &arch, &instruction.raw_bytes, &effect_obj)
                .map_err(CacheError::message)?;
            self.stats.simulated_steps += 1;
            if store_prefixes {
                self.put_prefix(
                    &arch,
                    &prefix_bytes_list[index + 1],
                    index + 1,
                    &initial_digest,
                    &state,
                )?;
            }
        }
        let _ = core_context;
        Ok(state)
    }
}

// ---------------------------------------------------------------------------
// Measurement
// ---------------------------------------------------------------------------

fn relative_or_absolute(path: &Path, root: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| canonicalize_missing(path));
    let root_resolved = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    if let Some(rel) = resolved.strip_prefix(&root_resolved).ok() {
        let parts: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        return parts.join("/");
    }
    resolved.to_string_lossy().into_owned()
}

fn resolve_object_path(root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        canonicalize_missing(path)
    } else {
        let root_resolved = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        canonicalize_missing(&root_resolved.join(path))
    }
}

pub struct MeasureOptions<'a> {
    pub cache_root: PathBuf,
    pub mode: String,
    pub task_id: String,
    pub context: CacheContext,
    pub passes: i64,
    pub objdump: String,
    pub root: PathBuf,
    pub _marker: std::marker::PhantomData<&'a ()>,
}

pub fn measure_objects(objects: &[PathBuf], options: MeasureOptions<'_>) -> Result<J, CacheError> {
    if options.passes < 1 {
        return Err(CacheError::message("passes must be >= 1"));
    }
    let mut cache = InstructionSimCache::new(
        &options.cache_root,
        &options.context,
        &options.mode,
        &options.task_id,
        None,
    )?;
    struct Decoded {
        path: PathBuf,
        relpath: String,
        arch: String,
        sha256: String,
        instructions: Vec<core::Instruction>,
    }
    let mut decoded: Vec<Decoded> = Vec::new();
    for path in objects {
        let path = resolve_object_path(&options.root, path);
        let (arch, instructions, _text) =
            core::disassemble_object(&path, None, &options.objdump).map_err(CacheError::message)?;
        let relpath = relative_or_absolute(&path, &options.root);
        let sha = sha256_file(&path)?;
        decoded.push(Decoded {
            path,
            relpath,
            arch,
            sha256: sha,
            instructions,
        });
    }
    let mut reference: Vec<(core::State, String)> = Vec::new();
    let mut equivalence_ok = true;
    for item in &decoded {
        let uncached =
            core::simulate_uncached(&item.arch, &item.instructions).map_err(CacheError::message)?;
        let digest = core::state_digest(&uncached);
        reference.push((uncached, digest));
    }
    let mut pass_records: Vec<J> = Vec::new();
    let mut object_records: Vec<J> = Vec::new();
    for pass_index in 1..=options.passes {
        let before = cache.stats.snapshot();
        for (item_index, item) in decoded.iter().enumerate() {
            let cached_state =
                cache.simulate_routine(&item.arch, &item.instructions, None, true)?;
            let cached_json = state_to_j(&cached_state);
            let cached_sha = core::state_digest(&cached_state);
            let uncached_sha = reference[item_index].1.clone();
            let equal = canonical_json(&cached_json)
                == canonical_json(&state_to_j(&reference[item_index].0));
            if !equal {
                equivalence_ok = false;
            }
            if pass_index == 1 {
                let bytes: Vec<u8> = item
                    .instructions
                    .iter()
                    .flat_map(|ins| ins.raw_bytes.clone())
                    .collect();
                let _ = &item.path;
                object_records.push(J::obj(vec![
                    ("path", J::str(item.relpath.clone())),
                    ("sha256", J::str(item.sha256.clone())),
                    ("arch", J::str(item.arch.clone())),
                    ("instruction_count", J::int(item.instructions.len() as i64)),
                    ("instruction_bytes_sha256", J::str(sha256_bytes(&bytes))),
                    ("cached_state_sha256", J::str(cached_sha)),
                    ("uncached_state_sha256", J::str(uncached_sha)),
                    ("equal_to_uncached", J::Bool(equal)),
                ]));
            }
        }
        let after = cache.stats.snapshot();
        let delta = CacheStats::delta(&before, &after);
        pass_records.push(J::obj(vec![
            ("pass", J::int(pass_index)),
            ("stats", counts_json(&delta)),
            ("rates", CacheStats::rates(&delta)),
        ]));
    }
    let totals = cache.stats.snapshot();
    let report = J::obj(vec![
        ("protocol", J::str(PROTOCOL)),
        ("schema_version", J::int(SCHEMA_VERSION as i64)),
        ("mode", J::str(options.mode.clone())),
        ("task_id", J::str(options.task_id.clone())),
        ("context", options.context.as_dict()),
        ("passes", J::Arr(pass_records)),
        ("objects", J::Arr(object_records)),
        (
            "totals",
            J::obj(vec![
                ("stats", counts_json(&totals)),
                ("rates", CacheStats::rates(&totals)),
            ]),
        ),
        ("equivalence_ok", J::Bool(equivalence_ok)),
    ]);
    Ok(report)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn parse_int(text: &str) -> Result<i64, String> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| format!("invalid int value: {text:?}"))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = default_root().to_string_lossy().into_owned();
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!(
                        "instruction_sim_cache.py: error: argument --root: expected one argument"
                    );
                    return 2;
                }
                root = argv[i].clone();
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: instruction_sim_cache.py [--root ROOT] {{context,measure}} ...");
                return 0;
            }
            _ => break,
        }
    }
    if i >= argv.len() {
        eprintln!("instruction_sim_cache.py: error: the following arguments are required: command");
        return 2;
    }
    let command = argv[i].clone();
    i += 1;
    let root_path = {
        let raw = PathBuf::from(&root);
        if raw.is_absolute() {
            canonicalize_missing(&raw)
        } else {
            canonicalize_missing(&raw)
        }
    };
    if command == "context" {
        if i < argv.len() {
            eprintln!(
                "instruction_sim_cache.py: error: unrecognized arguments: {}",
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
                eprintln!("instruction_sim_cache: error: {error}");
                2
            }
        }
    } else if command == "measure" {
        let mut objects: Vec<String> = Vec::new();
        let mut workdir: Option<String> = None;
        let mut mode = "development".to_string();
        let mut task_id = "t11.116.5-measure".to_string();
        let mut passes = 2i64;
        let mut objdump = "llvm-objdump".to_string();
        let mut out = String::new();
        let mut overrides: BTreeMap<&'static str, String> = BTreeMap::new();
        while i < argv.len() {
            let arg = argv[i].clone();
            let (key, inline) = match arg.strip_prefix("--") {
                Some(rest) => match rest.split_once('=') {
                    Some((k, v)) => (k.to_string(), Some(v.to_string())),
                    None => (rest.to_string(), None),
                },
                None => {
                    eprintln!("instruction_sim_cache.py: error: unrecognized arguments: {arg}");
                    return 2;
                }
            };
            if key == "objects" {
                let mut collected: Vec<String> = Vec::new();
                if let Some(v) = inline {
                    collected.push(v);
                } else {
                    i += 1;
                    while i < argv.len() && !argv[i].starts_with("--") {
                        collected.push(argv[i].clone());
                        i += 1;
                    }
                    i -= 1;
                }
                if collected.is_empty() {
                    eprintln!("instruction_sim_cache.py: error: argument --objects: expected at least one argument");
                    return 2;
                }
                objects.extend(collected);
                i += 1;
                continue;
            }
            let value = match inline {
                Some(v) => v,
                None => {
                    i += 1;
                    if i >= argv.len() {
                        eprintln!(
                            "instruction_sim_cache.py: error: argument --{key}: expected one argument"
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
                "passes" => match parse_int(&value) {
                    Ok(n) => passes = n,
                    Err(error) => {
                        eprintln!("instruction_sim_cache.py: error: argument --passes: {error}");
                        return 2;
                    }
                },
                "objdump" => objdump = value,
                "out" => out = value,
                "semantics-digest" => {
                    overrides.insert("semantics_digest", value);
                }
                "decoder-digest" => {
                    overrides.insert("decoder_digest", value);
                }
                "environment-digest" => {
                    overrides.insert("environment_digest", value);
                }
                "algorithm-digest" => {
                    overrides.insert("algorithm_digest", value);
                }
                _ => {
                    eprintln!("instruction_sim_cache.py: error: unrecognized arguments: --{key}");
                    return 2;
                }
            }
            i += 1;
        }
        if objects.is_empty() {
            eprintln!(
                "instruction_sim_cache.py: error: the following arguments are required: --objects"
            );
            return 2;
        }
        if workdir.is_none() {
            eprintln!(
                "instruction_sim_cache.py: error: the following arguments are required: --workdir"
            );
            return 2;
        }
        if !MODES.contains(&mode.as_str()) {
            eprintln!(
                "instruction_sim_cache.py: error: argument --mode: invalid choice: {mode:?} (choose from 'development', 'production', 'sealed')"
            );
            return 2;
        }
        let result: Result<(), (CacheError, i32)> = (|| {
            let defaults = default_context(&root_path).map_err(|e| (e, 3))?;
            let mut digests = defaults
                .get("context")
                .cloned()
                .ok_or_else(|| (CacheError::message("default context missing"), 3))?;
            if let Some(members) = digests.as_obj_mut() {
                for (key, value) in overrides {
                    if let Some((_, slot)) = members.iter_mut().find(|(k, _)| k == key) {
                        *slot = J::Str(value);
                    } else {
                        members.push((key.to_string(), J::Str(value)));
                    }
                }
            }
            let context = context_from_digests(&digests).map_err(|e| (e, 3))?;
            let report = measure_objects(
                &objects.iter().map(PathBuf::from).collect::<Vec<_>>(),
                MeasureOptions {
                    cache_root: PathBuf::from(workdir.clone().unwrap_or_default()),
                    mode: mode.clone(),
                    task_id: task_id.clone(),
                    context,
                    passes,
                    objdump: objdump.clone(),
                    root: root_path.clone(),
                    _marker: std::marker::PhantomData,
                },
            )
            .map_err(|e| (e, 3))?;
            let text = report.dumps_pretty(2, true, true) + "\n";
            if !out.is_empty() {
                let out_path = PathBuf::from(&out);
                if let Some(parent) = out_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = fs::create_dir_all(parent);
                    }
                }
                fs::write(&out_path, text.as_bytes())
                    .map_err(|e| (CacheError::message(e.to_string()), 3))?;
            }
            print!("{text}");
            if matches!(report.get("equivalence_ok"), Some(J::Bool(true))) {
                Ok(())
            } else {
                Err((CacheError::message(""), 1))
            }
        })();
        match result {
            Ok(()) => 0,
            Err((error, code)) => {
                if code != 1 {
                    eprintln!("instruction_sim_cache: refused/error: {error}");
                }
                code
            }
        }
    } else {
        eprintln!("instruction_sim_cache.py: error: argument command: invalid choice: {command:?}");
        2
    }
}
