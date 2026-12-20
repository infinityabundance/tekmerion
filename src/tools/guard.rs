//! Fail-closed modes for held-out evaluation targets.
//!
//! Three controls are deliberately kept separate:
//!
//! `develop` (the default)
//!     Development tooling must not read evaluation targets. Any path or task id
//!     whose curve or family is held out is refused, and the guard fails closed:
//!     a missing file, a directory, an unreadable file, a path outside the
//!     allowed root, or any unexpected error is a refusal, not an allow.
//!
//! `sealed-eval`
//!     The sealed run must be *able* to generate answers for the declared
//!     held-out task ids and their ELF objects, and still must never read their
//!     proof text. This mode requires an explicit manifest and a freeze tag. It
//!     allows exactly the task ids listed in the manifest and the objects those
//!     ids name, refuses every proof `.ml` of a sealed task, and refuses to run
//!     at all unless the tag resolves to the manifest's freeze commit, the
//!     manifest's optional `freeze_tag` agrees, and `tools/` is the frozen code.
//!
//! `spent`
//!     Development data that has already been disclosed is *spent*: answering it
//!     again is no longer a blind evaluation, but the guard still must not be
//!     disabled wholesale. `--spent --spent-manifest PATH` allows exactly the
//!     task ids recorded in that manifest and their objects, and still refuses
//!     to open any proof `.ml` for them. The manifest must state, per id, why
//!     the id is spent, and carry a `decision` citing `research/receipts/`.
//!
//! Held-out markers are matched case-insensitively against the requested path
//! and its fully resolved path, so a symlink with an innocent name does not
//! slip through. Defaults: `25519`, `secp256k1`, `p256k1`, `sm2`. Markers can
//! be added (never removed) with `--held-out`.
//!
//! Exit status: 0 allowed, 2 refused (fail closed).

use crate::tools::json::{self, Json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// The always-present held-out markers.
pub const DEFAULT_HELD_OUT: &[&str] = &["25519", "secp256k1", "p256k1", "sm2"];

pub const EXIT_ALLOWED: i32 = 0;
pub const EXIT_REFUSED: i32 = 2;

const DECISION_CITATION: &str = "research/receipts/";
const MANIFEST_KEYS: &[&str] = &[
    "freeze_closure",
    "freeze_commit",
    "freeze_tag",
    "sealed_ids",
    "note",
];
const SPENT_MANIFEST_KEYS: &[&str] = &["decision", "spent", "note"];

/// T11.101.3: the tracked protected, development-excluded evaluation reserve
/// manifest, resolved relative to the repo.
pub const RESERVE_MANIFEST_PATH: &str = "research/axis-a/sealed-reserve.json";
const RESERVE_SCHEMA: &str = "tekmerion.sealed-reserve.v1";
const RESERVE_KEYS: &[&str] = &[
    "schema",
    "seed",
    "seed_sha256",
    "size",
    "tasks",
    "sha256",
    "generated_for",
    "algorithm",
    "filter",
    "note",
];

/// Raised instead of opening a held-out or otherwise unsafe path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

impl Refused {
    pub(crate) fn new(msg: impl Into<String>) -> Refused {
        Refused(msg.into())
    }
}

pub type Result<T> = std::result::Result<T, Refused>;

// ---------------------------------------------------------------------------
// Path primitives
// ---------------------------------------------------------------------------

fn lexical_absolute(path: &Path) -> PathBuf {
    let mut out = if path.is_absolute() {
        PathBuf::new()
    } else {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    };
    for c in path.components() {
        match c {
            Component::RootDir => {
                out.clear();
                out.push("/");
            }
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(_) => {}
        }
    }
    out
}

/// `os.path.realpath` with `strict=False`: resolve symlinks as far as the path
/// exists, then append the remaining components lexically.
pub fn realpath(path: &Path) -> PathBuf {
    let absolute = lexical_absolute(path);
    let mut probe = absolute.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(canonical) = fs::canonicalize(&probe) {
            let mut out = canonical;
            for name in tail.iter().rev() {
                out.push(name);
            }
            return out;
        }
        let name = match probe.file_name() {
            Some(n) => n.to_os_string(),
            None => return absolute,
        };
        match probe.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                tail.push(name);
                probe = parent.to_path_buf();
            }
            _ => return absolute,
        }
    }
}

fn has_component(path: &Path, name: &str) -> bool {
    path.components()
        .any(|c| matches!(c, Component::Normal(p) if p == name))
}

fn file_name(path: &Path) -> Option<&str> {
    path.file_name().and_then(|n| n.to_str())
}

fn grandparent_name(path: &Path) -> Option<&str> {
    path.parent().and_then(|p| p.parent()).and_then(file_name)
}

fn under_root(path: &Path, root: &Path) -> bool {
    path == root || path.starts_with(root)
}

fn is_symlink(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Path and task-id primitives
// ---------------------------------------------------------------------------

/// A task id in the declared sealed-set format.
///
/// `op` is the first token of the middle component after an optional
/// `bignum_` prefix; `family` is whatever follows the first `_`. A middle
/// component with no family (e.g. `bignum_amontsqr`) yields an empty family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskId {
    pub arch: String,
    pub op: String,
    pub family: String,
}

/// Return the first held-out marker in `text`, or `None`.
pub fn marker_in(text: &str, held_out: &[String]) -> Option<String> {
    let low = text.to_lowercase();
    for marker in held_out {
        if low.contains(&marker.to_lowercase()) {
            return Some(marker.clone());
        }
    }
    None
}

pub fn canonical_task_id(arch: &str, op: &str, family: &str) -> String {
    let base = if family.is_empty() {
        format!("bignum_{op}")
    } else {
        format!("bignum_{op}_{family}")
    };
    canonical_task_id_for_base(arch, &base)
}

/// The canonical id for an already-split middle component (`arch.base.THEOREM`).
fn canonical_task_id_for_base(arch: &str, base: &str) -> String {
    format!("{arch}.{base}.{}_CORRECT", base.to_uppercase())
}

/// A non-empty operation/base token: `[a-z0-9_]+`.
///
/// This is a lexical check only. It refuses missing parts (empty tokens),
/// uppercase, path separators and `..` without granting any authority.
fn is_task_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Match a declared sealed-set id, or return `None`.
///
/// The accepted shape is `arm|x86.<token>.<TOKEN>_CORRECT`, where `<token>` is
/// a non-empty `[a-z0-9_]+` operation/base name (`bignum_demont_p256`,
/// `edwards25519_decode`, ...). Requiring the theorem to be the uppercased
/// base keeps the structural half of validation: the theorem is still tied to
/// the middle component. The grammar is a shape check, not an authority; an
/// id is allowed only when the sealed/spent manifest also lists it.
pub fn parse_task_id(task: &str) -> Option<TaskId> {
    let (arch, rest) = task.split_once('.')?;
    if arch != "arm" && arch != "x86" {
        return None;
    }
    let (base, theorem) = rest.split_once('.')?;
    if theorem.contains('.') || !is_task_token(base) {
        return None;
    }
    if theorem != format!("{}_CORRECT", base.to_uppercase()) {
        return None;
    }
    let body = base.strip_prefix("bignum_").unwrap_or(base);
    if body.is_empty() {
        return None;
    }
    let (op, family) = match body.split_once('_') {
        Some((op, family)) => (op, family),
        None => (body, ""),
    };
    if op.is_empty() {
        return None;
    }
    Some(TaskId {
        arch: arch.to_string(),
        op: op.to_string(),
        family: family.to_string(),
    })
}

/// The middle component of a proof/object file name, or `None`.
///
/// The returned base is the stem itself (`bignum_amontsqr`,
/// `edwards25519_decode`, ...). Canonicalising the stem rather than a
/// `bignum_<op>_<family>` reconstruction is what lets population-2 ids map
/// back to the sealed manifest.
fn parse_bignum_file(name: &str, ext: &str) -> Option<String> {
    let stem = name.strip_suffix(ext)?;
    if !is_task_token(stem) {
        return None;
    }
    let body = stem.strip_prefix("bignum_").unwrap_or(stem);
    if body.is_empty() || body.starts_with('_') {
        return None;
    }
    Some(stem.to_string())
}

/// The sealed id an ELF object path would answer, or `None`.
///
/// Only `<arch>/<dir>/bignum_<op>_<family>.o` under an `arm`/`x86` tree is
/// recognised. A path under a `proofs` tree is never an object.
pub fn task_id_for_object(path: &Path) -> Option<String> {
    let real = realpath(path);
    if has_component(&real, "proofs") {
        return None;
    }
    let base = parse_bignum_file(file_name(&real)?, ".o")?;
    let arch = grandparent_name(&real)?;
    if arch != "arm" && arch != "x86" {
        return None;
    }
    Some(canonical_task_id_for_base(arch, &base))
}

/// The sealed id a proof-file path would belong to, or `None`.
pub fn task_id_for_proof(path: &Path) -> Option<String> {
    let real = realpath(path);
    let base = parse_bignum_file(file_name(&real)?, ".ml")?;
    let arch = grandparent_name(&real)?;
    if arch != "arm" && arch != "x86" {
        return None;
    }
    Some(canonical_task_id_for_base(arch, &base))
}

fn looks_like_proof(path: &Path) -> bool {
    let real = realpath(path);
    real.extension().and_then(|e| e.to_str()) == Some("ml") || has_component(&real, "proofs")
}

/// Stat/root/non-empty checks shared by develop and sealed allowances.
///
/// Marker checking is the caller's job; this helper only refuses paths that
/// are not readable regular non-empty files inside `root`.
pub fn check_regular(path: &Path, root: Option<&Path>) -> Result<PathBuf> {
    if path.as_os_str().is_empty() {
        return Err(Refused::new("empty path"));
    }
    let meta = fs::metadata(path)
        .map_err(|e| Refused::new(format!("cannot stat {}: {e}", path.display())))?;
    if !meta.is_file() {
        return Err(Refused::new(format!(
            "not a regular file: {}",
            path.display()
        )));
    }
    if let Some(root) = root {
        let real = realpath(path);
        let real_root = realpath(root);
        if !under_root(&real, &real_root) {
            return Err(Refused::new(format!(
                "outside allowed root {root:?}: {}",
                real.display()
            )));
        }
    }
    if meta.len() == 0 {
        return Err(Refused::new(format!("empty file: {}", path.display())));
    }
    Ok(realpath(path))
}

/// Validate a path without opening it. This is the unreduced develop-mode
/// behaviour: every marker is refused.
pub fn check_path(path: &Path, held_out: &[String], root: Option<&Path>) -> Result<PathBuf> {
    if held_out.is_empty() {
        return Err(Refused::new("empty held-out list; refusing by default"));
    }
    if path.as_os_str().is_empty() {
        return Err(Refused::new("empty path"));
    }
    for hay in [path.to_path_buf(), realpath(path), lexical_absolute(path)] {
        let text = hay.display().to_string();
        if let Some(marker) = marker_in(&text, held_out) {
            return Err(Refused::new(format!(
                "held-out marker {marker:?} in {text}"
            )));
        }
    }
    check_regular(path, root)
}

/// Validate, then read. The check always runs before the read.
pub fn open_guarded(path: &Path, held_out: &[String], root: Option<&Path>) -> Result<Vec<u8>> {
    check_path(path, held_out, root)?;
    fs::read(path).map_err(|e| Refused::new(format!("cannot read {}: {e}", path.display())))
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from_digit((b >> 4) as u32, 16).unwrap());
        s.push(char::from_digit((b & 0xf) as u32, 16).unwrap());
    }
    s
}

fn count_lines(bytes: &[u8]) -> usize {
    let newlines = bytes.iter().filter(|&&b| b == b'\n').count();
    if !bytes.is_empty() && bytes.last() != Some(&b'\n') {
        newlines + 1
    } else {
        newlines
    }
}

/// Validate, open read-only, and return a digest line.
pub fn describe(path: &Path, root: Option<&Path>, policy: &GuardPolicy) -> Result<String> {
    policy.check_path(path, root)?;
    let bytes =
        fs::read(path).map_err(|e| Refused::new(format!("cannot read {}: {e}", path.display())))?;
    let mut digest = Sha256::new();
    digest.update(&bytes);
    Ok(format!(
        "allowed: {} sha256={} lines={}",
        realpath(path).display(),
        hex(&digest.finalize()),
        count_lines(&bytes)
    ))
}

// ---------------------------------------------------------------------------
// Sealed manifest and freeze verification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedManifest {
    pub path: PathBuf,
    pub freeze_commit: String,
    pub sealed_ids: BTreeSet<String>,
    pub freeze_tag: Option<String>,
    /// Repo-relative path of a freeze-closure manifest (XIII.C). When present,
    /// `verify_freeze` enforces the Rust producer's closure instead of the
    /// legacy `tools/` scope.
    pub freeze_closure: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpentManifest {
    /// An allow-list of disclosed development ids, each with its reason.
    pub path: PathBuf,
    pub spent: BTreeMap<String, String>,
    pub decision: String,
    pub note: String,
}

/// The tracked protected, development-excluded evaluation reserve (T11.101.3).
///
/// The reserve is an exact-id refusal, not a substring marker: a task id is
/// either in the sealed `tasks` set or it is not.  Its digest binds the task
/// list so a hand edit of one id is a load refusal, not a silent widening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedReserve {
    pub path: PathBuf,
    pub seed: String,
    pub seed_sha256: Option<String>,
    pub size: usize,
    pub tasks: BTreeSet<String>,
    pub sha256: String,
}

/// Canonical digest of a reserve task set: `sha256` of the sorted ids, one per
/// line, each terminated by `\n`.
pub fn reserve_tasks_digest(tasks: &BTreeSet<String>) -> String {
    let mut material = String::new();
    for task in tasks {
        material.push_str(task);
        material.push('\n');
    }
    hex(&Sha256::digest(material.as_bytes()))
}

/// Resolve the tracked reserve manifest relative to a repository root.
pub fn default_reserve_path(repo: &Path) -> PathBuf {
    repo.join(RESERVE_MANIFEST_PATH)
}

/// Load and strictly validate the tracked protected evaluation reserve manifest.
///
/// Fail closed on anything: a missing/invalid schema, an unknown key, a size
/// that disagrees with the task count, a duplicate or malformed id, a missing
/// or mismatched digest, or a `seed_sha256` that is not the digest of `seed`.
pub fn load_sealed_reserve(path: &Path) -> Result<SealedReserve> {
    manifest_header(path, "reserve")?;
    let payload = read_manifest_json(path, "reserve")?;
    let obj = payload
        .as_obj()
        .ok_or_else(|| Refused::new("reserve manifest must be a JSON object"))?;

    let unknown = unknown_keys(obj, RESERVE_KEYS);
    if !unknown.is_empty() {
        return Err(Refused::new(format!(
            "reserve manifest has unknown keys: {unknown:?}"
        )));
    }

    match obj.get("schema") {
        Some(Json::Str(s)) if s == RESERVE_SCHEMA => {}
        other => {
            return Err(Refused::new(format!(
                "reserve schema must be {RESERVE_SCHEMA:?}, got {}",
                other
                    .map(json_value_label)
                    .unwrap_or_else(|| "None".to_string())
            )))
        }
    }

    let seed = match obj.get("seed") {
        Some(Json::Str(s)) if !s.trim().is_empty() => s.clone(),
        _ => return Err(Refused::new("reserve manifest needs a non-empty seed")),
    };
    let seed_sha256 = match obj.get("seed_sha256") {
        None => None,
        Some(Json::Str(s)) if is_hex64(s) => Some(s.clone()),
        Some(_) => return Err(Refused::new("reserve seed_sha256 must be 64 lowercase hex")),
    };
    if let Some(recorded) = &seed_sha256 {
        let computed = hex(&Sha256::digest(seed.as_bytes()));
        if recorded != &computed {
            return Err(Refused::new(format!(
                "reserve seed_sha256 {recorded} is not sha256(seed) {computed}"
            )));
        }
    }

    let raw = match obj.get("tasks") {
        Some(Json::Arr(a)) if !a.is_empty() => a,
        _ => return Err(Refused::new("reserve tasks must be a non-empty list")),
    };
    let mut tasks = BTreeSet::new();
    for value in raw {
        let task = match value {
            Json::Str(s) => s,
            _ => return Err(Refused::new("reserve task ids must be strings")),
        };
        if parse_task_id(task).is_none() {
            return Err(Refused::new(format!(
                "reserve id is not in the declared format: {task:?}"
            )));
        }
        if !tasks.insert(task.clone()) {
            return Err(Refused::new(format!("duplicate reserve id: {task:?}")));
        }
    }

    let size = match obj.get("size") {
        Some(Json::Num(n)) if *n >= 0.0 && n.fract() == 0.0 => *n as usize,
        _ => return Err(Refused::new("reserve size must be a non-negative integer")),
    };
    if size != tasks.len() {
        return Err(Refused::new(format!(
            "reserve size {size} does not match {} task ids",
            tasks.len()
        )));
    }

    let recorded = match obj.get("sha256") {
        Some(Json::Str(s)) if is_hex64(s) => s.clone(),
        _ => return Err(Refused::new("reserve manifest needs a 64-hex sha256")),
    };
    let computed = reserve_tasks_digest(&tasks);
    if recorded != computed {
        return Err(Refused::new(format!(
            "reserve sha256 {recorded} does not match the task list {computed}"
        )));
    }

    let note = match obj.get("note") {
        None => String::new(),
        Some(Json::Str(s)) => s.clone(),
        Some(_) => return Err(Refused::new("reserve note must be a string")),
    };
    let _ = note;

    Ok(SealedReserve {
        path: realpath(path),
        seed,
        seed_sha256,
        size,
        tasks,
        sha256: recorded,
    })
}

/// A per-arch emitter binary and its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmitterDigest {
    pub path: String,
    pub sha256: String,
}

/// The freeze attestation produced *outside* the jail (T11.91.3, T11.93.3).
///
/// It records everything `verify_freeze` needs from a repository with `.git`
/// and a working tree: the manifest bytes, the freeze tag/commit, the `tools/`
/// tree **as committed at the freeze commit**, the population manifest, and each
/// emitter binary. Inside the jail the emitter checks only what it can see: the
/// manifest digest, its own binary digest, and the manifest's task membership.
/// The git checks are skipped because the outside attestation already performed
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeAttestation {
    /// Location this attestation was read from.
    pub path: PathBuf,
    pub manifest_path: String,
    pub manifest_sha256: String,
    pub freeze_tag: String,
    pub freeze_commit: String,
    /// The commit whose `tools/` tree was digested (normally the freeze commit).
    pub source_commit: String,
    /// sha256 over `path NUL blob-object-id NL` for every entry in
    /// `<source_commit>:tools`, read from the commit tree and not the working
    /// tree. A dirty working tree cannot move it.
    pub tools_tree_digest: String,
    pub population_manifest_path: String,
    pub population_manifest_sha256: String,
    pub emitters: BTreeMap<String, EmitterDigest>,
    pub note: String,
}

const ATTESTATION_PROTOCOL: &str = "tekmerion-freeze-attestation";
const ATTESTATION_KEYS: &[&str] = &[
    "protocol",
    "version",
    "manifest_path",
    "manifest_sha256",
    "freeze_tag",
    "freeze_commit",
    "source_commit",
    "tools_tree_digest",
    "population_manifest_path",
    "population_manifest_sha256",
    "emitters",
    "note",
];
const EMITTER_KEYS: &[&str] = &["path", "sha256"];

fn read_manifest_json(path: &Path, noun: &str) -> Result<Json> {
    let bytes = fs::read(path).map_err(|e| {
        Refused::new(format!(
            "cannot parse {noun} manifest {}: {e}",
            path.display()
        ))
    })?;
    match json::parse(&bytes) {
        Ok(j) => Ok(j),
        Err(e) if e.starts_with("duplicate object key") => {
            Err(Refused::new(format!("duplicate key in {noun} manifest")))
        }
        Err(e) => Err(Refused::new(format!(
            "cannot parse {noun} manifest {}: {e}",
            path.display()
        ))),
    }
}

fn manifest_header(path: &Path, noun: &str) -> Result<()> {
    if path.as_os_str().is_empty() {
        return Err(Refused::new(format!("no {noun} manifest given")));
    }
    if is_symlink(path) {
        return Err(Refused::new(format!(
            "{noun} manifest may not be a symlink: {}",
            path.display()
        )));
    }
    let meta = fs::metadata(path).map_err(|e| {
        Refused::new(format!(
            "cannot stat {noun} manifest {}: {e}",
            path.display()
        ))
    })?;
    if !meta.is_file() {
        return Err(Refused::new(format!(
            "{noun} manifest is not a regular file: {}",
            path.display()
        )));
    }
    if meta.len() == 0 {
        return Err(Refused::new(format!(
            "{noun} manifest is empty: {}",
            path.display()
        )));
    }
    Ok(())
}

fn unknown_keys(payload: &BTreeMap<String, Json>, allowed: &[&str]) -> Vec<String> {
    payload
        .keys()
        .filter(|k| !allowed.contains(&k.as_str()))
        .cloned()
        .collect()
}

pub(crate) fn is_hex40(s: &str) -> bool {
    s.len() == 40
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_clean_relative(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('/')
        && !s
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

pub(crate) fn valid_tag(tag: &str) -> bool {
    !tag.is_empty() && !tag.chars().any(char::is_whitespace)
}

/// Load and strictly validate a sealed manifest. Fail closed on anything.
pub fn load_sealed_manifest(path: &Path) -> Result<SealedManifest> {
    manifest_header(path, "sealed")?;
    let payload = read_manifest_json(path, "sealed")?;
    let obj = payload
        .as_obj()
        .ok_or_else(|| Refused::new("sealed manifest must be a JSON object"))?;

    let unknown = unknown_keys(obj, MANIFEST_KEYS);
    if !unknown.is_empty() {
        return Err(Refused::new(format!(
            "sealed manifest has unknown keys: {unknown:?}"
        )));
    }

    let commit = match obj.get("freeze_commit") {
        Some(Json::Str(s)) if is_hex40(s) => s.clone(),
        _ => {
            return Err(Refused::new(
                "freeze_commit must be a 40-character lowercase hex sha1",
            ))
        }
    };

    let raw_ids = match obj.get("sealed_ids") {
        Some(Json::Arr(v)) if !v.is_empty() => v,
        _ => return Err(Refused::new("sealed_ids must be a non-empty JSON list")),
    };

    let mut seen = BTreeSet::new();
    for item in raw_ids {
        let id = match item.as_str() {
            Some(s) => s,
            None => {
                return Err(Refused::new(format!(
                    "sealed id is not a string: {}",
                    json_value_label(item)
                )))
            }
        };
        if parse_task_id(id).is_none() {
            return Err(Refused::new(format!(
                "sealed id is not in the declared format: {id:?}"
            )));
        }
        if !seen.insert(id.to_string()) {
            return Err(Refused::new(format!("duplicate sealed id: {id:?}")));
        }
    }

    let freeze_tag = match obj.get("freeze_tag") {
        None | Some(Json::Null) => None,
        Some(Json::Str(tag)) if valid_tag(tag) => Some(tag.clone()),
        other => {
            return Err(Refused::new(format!(
                "freeze_tag is not a valid tag name: {}",
                other.map(json_value_label).unwrap_or_default()
            )))
        }
    };

    let freeze_closure = match obj.get("freeze_closure") {
        None | Some(Json::Null) => None,
        Some(Json::Str(rel)) if is_clean_relative(rel) => Some(rel.clone()),
        other => {
            return Err(Refused::new(format!(
                "freeze_closure is not a clean repo-relative path: {}",
                other.map(json_value_label).unwrap_or_default()
            )))
        }
    };

    let note = match obj.get("note") {
        None => String::new(),
        Some(Json::Str(s)) => s.clone(),
        Some(_) => return Err(Refused::new("note must be a string")),
    };

    Ok(SealedManifest {
        path: realpath(path),
        freeze_commit: commit,
        sealed_ids: seen,
        freeze_tag,
        freeze_closure,
        note,
    })
}

/// Load and strictly validate a spent manifest. Fail closed on anything.
///
/// A spent allowance is a scope decision, not a secrecy one, so no freeze tag
/// is involved; the evidence that the scope decision was made is the `decision`
/// string, which must cite a receipt, and a per-id reason.
pub fn load_spent_manifest(path: &Path) -> Result<SpentManifest> {
    manifest_header(path, "spent")?;
    let payload = read_manifest_json(path, "spent")?;
    let obj = payload
        .as_obj()
        .ok_or_else(|| Refused::new("spent manifest must be a JSON object"))?;

    let unknown = unknown_keys(obj, SPENT_MANIFEST_KEYS);
    if !unknown.is_empty() {
        return Err(Refused::new(format!(
            "spent manifest has unknown keys: {unknown:?}"
        )));
    }

    let decision = match obj.get("decision") {
        Some(Json::Str(s)) if !s.trim().is_empty() => s.clone(),
        _ => return Err(Refused::new("spent manifest needs a non-empty decision")),
    };
    if !decision.contains(DECISION_CITATION) {
        return Err(Refused::new(format!(
            "spent manifest decision must cite a path under {DECISION_CITATION}"
        )));
    }

    let raw = match obj.get("spent") {
        Some(Json::Obj(m)) if !m.is_empty() => m,
        _ => return Err(Refused::new("spent must be a non-empty JSON object")),
    };

    let mut spent = BTreeMap::new();
    for (task, reason) in raw {
        if parse_task_id(task).is_none() {
            return Err(Refused::new(format!(
                "spent id is not in the declared format: {task:?}"
            )));
        }
        match reason {
            Json::Str(r) if !r.trim().is_empty() => {
                spent.insert(task.clone(), r.clone());
            }
            _ => return Err(Refused::new(format!("spent id {task:?} has no reason"))),
        }
    }

    let note = match obj.get("note") {
        None => String::new(),
        Some(Json::Str(s)) => s.clone(),
        Some(_) => return Err(Refused::new("note must be a string")),
    };

    Ok(SpentManifest {
        path: realpath(path),
        spent,
        decision,
        note,
    })
}

fn json_value_label(v: &Json) -> String {
    match v {
        Json::Null => "None".to_string(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => n.to_string(),
        Json::Int(n) => n.to_string(),
        Json::UInt(n) => n.to_string(),
        Json::Str(s) => format!("{s:?}"),
        Json::Arr(_) => "[]".to_string(),
        Json::Obj(_) => "{}".to_string(),
    }
}

fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(repo)
        .output();
    let output = match output {
        Ok(o) => o,
        Err(e) => {
            return Err(Refused::new(format!(
                "cannot run git in {}: {e}",
                repo.display()
            )))
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        let first = detail.trim().lines().next().unwrap_or("").to_string();
        let shown = if first.is_empty() {
            format!("exit {}", output.status.code().unwrap_or(-1))
        } else {
            first
        };
        return Err(Refused::new(format!(
            "git {} failed in {}: {shown}",
            args.join(" "),
            repo.display()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Refuse unless the tag, the manifest commit and the tools tree agree.
pub fn verify_freeze(manifest: &SealedManifest, freeze_tag: &str, repo: &Path) -> Result<()> {
    if !valid_tag(freeze_tag) {
        return Err(Refused::new(format!(
            "--freeze-tag is not a valid tag name: {freeze_tag:?}"
        )));
    }
    if let Some(manifest_tag) = &manifest.freeze_tag {
        if manifest_tag != freeze_tag {
            return Err(Refused::new(format!(
                "manifest freeze_tag {manifest_tag:?} does not match --freeze-tag {freeze_tag:?}"
            )));
        }
    }

    let spec = format!("{freeze_tag}^{{commit}}");
    let got = git(repo, &["rev-parse", "--verify", &spec])?
        .trim()
        .to_lowercase();
    if got != manifest.freeze_commit {
        return Err(Refused::new(format!(
            "tag {freeze_tag:?} resolves to {got:?}, but the manifest records {:?}",
            manifest.freeze_commit
        )));
    }

    // A closure-carrying manifest binds the Rust producer: the sealed executable
    // is compiled from these sources. A manifest without one is a freeze v4
    // record, whose scope was `tools/` only; it is verified under that scope and
    // never silently upgraded.
    match &manifest.freeze_closure {
        Some(rel) => {
            let closure = crate::tools::freeze::load(&repo.join(rel))?;
            if closure.tag != freeze_tag {
                return Err(Refused::new(format!(
                    "freeze closure names tag {:?}, but --freeze-tag is {freeze_tag:?}",
                    closure.tag
                )));
            }
            crate::tools::freeze::check_tag(repo, &closure, rel)?;
            crate::tools::freeze::verify_source(repo, &closure)?;
            // A sealed run must bind the TEKMERION_* configuration that changes
            // the reasoning path, not only the file hashes (XVII.A3). `freeze
            // verify` checked this; the sealed path itself did not.
            match &closure.configuration {
                Some(config) => crate::tools::config::verify_live(config)?,
                None => eprintln!(
                    "{}",
                    crate::tools::freeze::configuration_warning(&closure)
                        .expect("a configuration-less closure has a warning")
                ),
            }
            crate::tools::freeze::verify_runtime(repo, &closure)?;
            Ok(())
        }
        None => {
            eprintln!(
                "warning: freeze manifest has no freeze_closure; the legacy scope (tools/) \
                 does not bind the Rust producer in src/tools, src/bin or target/release. \
                 See research/receipts/ix59-freeze-closure.md."
            );

            let dirty = git(
                repo,
                &[
                    "status",
                    "--porcelain",
                    "--untracked-files=no",
                    "--",
                    "tools",
                ],
            )?
            .trim()
            .to_string();
            if !dirty.is_empty() {
                let first = dirty.lines().next().unwrap_or("");
                return Err(Refused::new(format!(
                    "working tree has changes to tracked files under tools/: {first}"
                )));
            }

            // Cleanliness is not enough: the tree must *be* the frozen code. Without
            // this, a later commit could change the emitters and still be accepted
            // under an older freeze tag.
            let changed = git(
                repo,
                &[
                    "diff",
                    "--name-only",
                    &manifest.freeze_commit,
                    "--",
                    "tools",
                ],
            )?
            .trim()
            .to_string();
            if !changed.is_empty() {
                let first = changed.lines().next().unwrap_or("");
                let short: String = manifest.freeze_commit.chars().take(12).collect();
                return Err(Refused::new(format!(
                    "tools/ differs from the freezer commit {short}: {first}"
                )));
            }
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Freeze attestation (T11.91.3)
// ---------------------------------------------------------------------------

fn required_string<'a>(obj: &'a BTreeMap<String, Json>, key: &str, noun: &str) -> Result<&'a str> {
    match obj.get(key) {
        Some(Json::Str(s)) if !s.is_empty() => Ok(s),
        _ => Err(Refused::new(format!(
            "{noun} {key} must be a non-empty string"
        ))),
    }
}

fn required_hex<'a>(
    obj: &'a BTreeMap<String, Json>,
    key: &str,
    len: usize,
    noun: &str,
) -> Result<&'a str> {
    let value = required_string(obj, key, noun)?;
    let ok = match len {
        40 => is_hex40(value),
        64 => is_hex64(value),
        _ => false,
    };
    if !ok {
        return Err(Refused::new(format!(
            "{noun} {key} must be a {len}-character lowercase hex digest"
        )));
    }
    Ok(value)
}

/// Parse a freeze attestation from bytes. Strict: unknown keys and any
/// malformed field are refused.
pub(crate) fn parse_freeze_attestation(bytes: &[u8], path: &Path) -> Result<FreezeAttestation> {
    let payload = match json::parse(bytes) {
        Ok(j) => j,
        Err(e) if e.starts_with("duplicate object key") => {
            return Err(Refused::new("duplicate key in freeze attestation"))
        }
        Err(e) => {
            return Err(Refused::new(format!(
                "cannot parse freeze attestation {}: {e}",
                path.display()
            )))
        }
    };
    let obj = payload
        .as_obj()
        .ok_or_else(|| Refused::new("freeze attestation must be a JSON object"))?;

    let unknown = unknown_keys(obj, ATTESTATION_KEYS);
    if !unknown.is_empty() {
        return Err(Refused::new(format!(
            "freeze attestation has unknown keys: {unknown:?}"
        )));
    }

    match obj.get("protocol") {
        Some(Json::Str(s)) if s == ATTESTATION_PROTOCOL => {}
        _ => {
            return Err(Refused::new(format!(
                "freeze attestation protocol must be {ATTESTATION_PROTOCOL:?}"
            )))
        }
    }
    match obj.get("version") {
        Some(Json::Num(n)) if *n == 2.0 => {}
        _ => return Err(Refused::new("freeze attestation version must be 2")),
    }

    let manifest_path = required_string(obj, "manifest_path", "freeze attestation")?.to_string();
    let manifest_sha256 =
        required_hex(obj, "manifest_sha256", 64, "freeze attestation")?.to_string();
    let freeze_tag = required_string(obj, "freeze_tag", "freeze attestation")?.to_string();
    if !valid_tag(&freeze_tag) {
        return Err(Refused::new(format!(
            "freeze attestation freeze_tag is not a valid tag name: {freeze_tag:?}"
        )));
    }
    let freeze_commit = required_hex(obj, "freeze_commit", 40, "freeze attestation")?.to_string();
    let source_commit = required_hex(obj, "source_commit", 40, "freeze attestation")?.to_string();
    let tools_tree_digest =
        required_hex(obj, "tools_tree_digest", 64, "freeze attestation")?.to_string();
    let population_manifest_path =
        required_string(obj, "population_manifest_path", "freeze attestation")?.to_string();
    let population_manifest_sha256 =
        required_hex(obj, "population_manifest_sha256", 64, "freeze attestation")?.to_string();

    let raw_emitters = match obj.get("emitters") {
        Some(Json::Obj(m)) if !m.is_empty() => m,
        _ => {
            return Err(Refused::new(
                "freeze attestation emitters must be a non-empty JSON object",
            ))
        }
    };
    let mut emitters = BTreeMap::new();
    for (arch, value) in raw_emitters {
        if arch != "arm" && arch != "x86" {
            return Err(Refused::new(format!(
                "freeze attestation names an unsupported emitter arch {arch:?}"
            )));
        }
        let entry = value.as_obj().ok_or_else(|| {
            Refused::new(format!(
                "freeze attestation emitter {arch:?} must be a JSON object"
            ))
        })?;
        let unknown = unknown_keys(entry, EMITTER_KEYS);
        if !unknown.is_empty() {
            return Err(Refused::new(format!(
                "freeze attestation emitter {arch:?} has unknown keys: {unknown:?}"
            )));
        }
        let emitter_path = required_string(entry, "path", "emitter")?.to_string();
        let emitter_sha256 = required_hex(entry, "sha256", 64, "emitter")?.to_string();
        emitters.insert(
            arch.clone(),
            EmitterDigest {
                path: emitter_path,
                sha256: emitter_sha256,
            },
        );
    }

    let note = match obj.get("note") {
        None => String::new(),
        Some(Json::Str(s)) => s.clone(),
        Some(_) => return Err(Refused::new("freeze attestation note must be a string")),
    };

    Ok(FreezeAttestation {
        path: realpath(path),
        manifest_path,
        manifest_sha256,
        freeze_tag,
        freeze_commit,
        source_commit,
        tools_tree_digest,
        population_manifest_path,
        population_manifest_sha256,
        emitters,
        note,
    })
}

/// Load and strictly validate a freeze attestation.
pub fn load_freeze_attestation(path: &Path) -> Result<FreezeAttestation> {
    manifest_header(path, "freeze attestation")?;
    let bytes = fs::read(path).map_err(|e| {
        Refused::new(format!(
            "cannot read freeze attestation {}: {e}",
            path.display()
        ))
    })?;
    parse_freeze_attestation(&bytes, path)
}

fn file_sha256(path: &Path) -> Result<String> {
    let bytes =
        fs::read(path).map_err(|e| Refused::new(format!("cannot read {}: {e}", path.display())))?;
    let mut digest = Sha256::new();
    digest.update(&bytes);
    Ok(hex(&digest.finalize()))
}

fn rel_slash(path: &Path) -> String {
    let mut out = String::new();
    for component in path.components() {
        if let Component::Normal(part) = component {
            if !out.is_empty() {
                out.push('/');
            }
            out.push_str(&part.to_string_lossy());
        }
    }
    out
}

fn repo_relative(repo: &Path, path: &Path) -> String {
    let root = realpath(repo);
    let abs = realpath(path);
    match abs.strip_prefix(&root) {
        Ok(rel) => rel_slash(rel),
        Err(_) => abs.display().to_string(),
    }
}

fn resolve_repo_path(repo: &Path, stored: &str) -> PathBuf {
    let path = Path::new(stored);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        repo.join(path)
    }
}

fn collect_tools(repo: &Path, dir: &Path, hasher: &mut Sha256) -> Result<()> {
    let mut entries = fs::read_dir(dir)
        .map_err(|e| Refused::new(format!("cannot read {}: {e}", dir.display())))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| Refused::new(format!("cannot read {}: {e}", dir.display())))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| Refused::new(format!("cannot stat {}: {e}", path.display())))?;
        let rel_path = path.strip_prefix(repo).map_err(|_| {
            Refused::new(format!(
                "{} is outside the repository root {}",
                path.display(),
                repo.display()
            ))
        })?;
        let rel = rel_slash(rel_path);
        if meta.file_type().is_dir() {
            collect_tools(repo, &path, hasher)?;
        } else if meta.file_type().is_symlink() {
            let target = fs::read_link(&path)
                .map_err(|e| Refused::new(format!("cannot read link {}: {e}", path.display())))?;
            hasher.update(rel.as_bytes());
            hasher.update(b"\0link\0");
            hasher.update(target.to_string_lossy().as_bytes());
            hasher.update(b"\n");
        } else if meta.is_file() {
            let digest = file_sha256(&path)?;
            hasher.update(rel.as_bytes());
            hasher.update(b"\0");
            hasher.update(digest.as_bytes());
            hasher.update(b"\n");
        } else {
            return Err(Refused::new(format!(
                "tools entry is not a file, directory or symlink: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

/// A deterministic digest of the `tools/` tree.
///
/// Every regular file contributes `relpath NUL sha256 NL`; a symlink contributes
/// `relpath NUL "link" NUL target NL`. Entries are sorted by name at every level.
pub fn tools_tree_digest(repo: &Path) -> Result<String> {
    let tools = repo.join("tools");
    if !tools.is_dir() {
        return Err(Refused::new(format!(
            "tools/ is not a directory: {}",
            tools.display()
        )));
    }
    let mut hasher = Sha256::new();
    collect_tools(repo, &tools, &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

/// A deterministic digest of `tools/` **as committed** at `commit` (T11.93.3).
///
/// The listing comes from `git ls-tree -r <commit> -- tools`, so the digest is
/// independent of the working tree: an uncommitted edit cannot move it, and a
/// later commit is invisible until it is named. Every blob contributes
/// `path NUL object-id NL`, sorted by path. This is the digest the freeze
/// attestation records; a working-tree digest would let the harness that ran
/// differ from the frozen code (the XCII.535 gap).
pub fn tools_tree_digest_at(repo: &Path, commit: &str) -> Result<String> {
    if !is_hex40(commit) {
        return Err(Refused::new(format!(
            "freeze commit is not a 40-character lowercase hex id: {commit:?}"
        )));
    }
    let listing = git(
        repo,
        &["ls-tree", "-r", "--full-tree", commit, "--", "tools"],
    )?;
    let mut entries: Vec<(String, String)> = Vec::new();
    for line in listing.lines() {
        if line.is_empty() {
            continue;
        }
        let (meta, path) = line
            .split_once('\t')
            .ok_or_else(|| Refused::new(format!("unexpected git ls-tree line: {line:?}")))?;
        let mut parts = meta.split_whitespace();
        let _mode = parts.next();
        let kind = parts.next();
        let oid = parts.next();
        match (kind, oid) {
            (Some("blob"), Some(oid)) => entries.push((path.to_string(), oid.to_string())),
            (Some(kind), Some(oid)) => entries.push((path.to_string(), format!("{kind}:{oid}"))),
            _ => {
                return Err(Refused::new(format!(
                    "unexpected git ls-tree entry: {line:?}"
                )))
            }
        }
    }
    if entries.is_empty() {
        return Err(Refused::new(format!(
            "commit {commit} has no tools/ entries to digest"
        )));
    }
    entries.sort();
    let mut hasher = Sha256::new();
    for (path, oid) in entries {
        hasher.update(path.as_bytes());
        hasher.update(b"\0");
        hasher.update(oid.as_bytes());
        hasher.update(b"\n");
    }
    Ok(hex(&hasher.finalize()))
}

/// Refuse when any tracked or untracked file under `scopes` is dirty.
///
/// An attestation is written *from* a working tree, so the binaries it hashes
/// must be the ones the frozen commit built. A dirty `tools/` or `src/` means
/// the tree no longer corresponds to the freeze, and the attestation refuses.
fn require_clean_worktree(repo: &Path, scopes: &[&str]) -> Result<()> {
    let mut args: Vec<&str> = vec!["status", "--porcelain", "--untracked-files=all", "--"];
    args.extend_from_slice(scopes);
    let dirty = git(repo, &args)?.trim().to_string();
    if !dirty.is_empty() {
        let first = dirty.lines().next().unwrap_or("");
        return Err(Refused::new(format!(
            "working tree is not clean under {}: {first}",
            scopes.join(" or ")
        )));
    }
    Ok(())
}

/// Verify that the tag resolves to the manifest's freeze commit. This is the
/// repository half of `verify_freeze`; it needs git and is therefore only run
/// outside the jail.
fn verify_freeze_identity(manifest: &SealedManifest, freeze_tag: &str, repo: &Path) -> Result<()> {
    if !valid_tag(freeze_tag) {
        return Err(Refused::new(format!(
            "--freeze-tag is not a valid tag name: {freeze_tag:?}"
        )));
    }
    if let Some(manifest_tag) = &manifest.freeze_tag {
        if manifest_tag != freeze_tag {
            return Err(Refused::new(format!(
                "manifest freeze_tag {manifest_tag:?} does not match --freeze-tag {freeze_tag:?}"
            )));
        }
    }
    let spec = format!("{freeze_tag}^{{commit}}");
    let got = git(repo, &["rev-parse", "--verify", &spec])?
        .trim()
        .to_lowercase();
    if got != manifest.freeze_commit {
        return Err(Refused::new(format!(
            "tag {freeze_tag:?} resolves to {got:?}, but the manifest records {:?}",
            manifest.freeze_commit
        )));
    }
    Ok(())
}

/// Build a freeze attestation from the real repository (git available).
pub fn attestation_from_repo(
    manifest: &SealedManifest,
    freeze_tag: &str,
    repo: &Path,
    population_manifest: &Path,
    emitters: &BTreeMap<String, PathBuf>,
    note: &str,
) -> Result<FreezeAttestation> {
    verify_freeze_identity(manifest, freeze_tag, repo)?;
    // T11.93.3: an attestation claims that the frozen commit's `tools/` is what
    // ran. Refuse to write one from a tree that has moved under us.
    require_clean_worktree(repo, &["tools", "src"])?;
    if emitters.is_empty() {
        return Err(Refused::new("no emitter binary given for the attestation"));
    }
    let mut emitter_digests = BTreeMap::new();
    for (arch, path) in emitters {
        if arch != "arm" && arch != "x86" {
            return Err(Refused::new(format!("unsupported emitter arch {arch:?}")));
        }
        if !path.is_file() {
            return Err(Refused::new(format!(
                "emitter not found: {}",
                path.display()
            )));
        }
        emitter_digests.insert(
            arch.clone(),
            EmitterDigest {
                path: repo_relative(repo, path),
                sha256: file_sha256(path)?,
            },
        );
    }
    Ok(FreezeAttestation {
        path: PathBuf::new(),
        manifest_path: repo_relative(repo, &manifest.path),
        manifest_sha256: file_sha256(&manifest.path)?,
        freeze_tag: freeze_tag.to_string(),
        freeze_commit: manifest.freeze_commit.clone(),
        source_commit: manifest.freeze_commit.clone(),
        tools_tree_digest: tools_tree_digest_at(repo, &manifest.freeze_commit)?,
        population_manifest_path: repo_relative(repo, population_manifest),
        population_manifest_sha256: file_sha256(population_manifest)?,
        emitters: emitter_digests,
        note: note.to_string(),
    })
}

/// Serialise an attestation canonically (compact JSON, sorted keys, newline).
fn encode_freeze_attestation(att: &FreezeAttestation) -> String {
    let mut emitters = BTreeMap::new();
    for (arch, emitter) in &att.emitters {
        let mut entry = BTreeMap::new();
        entry.insert("path".to_string(), Json::Str(emitter.path.clone()));
        entry.insert("sha256".to_string(), Json::Str(emitter.sha256.clone()));
        emitters.insert(arch.clone(), Json::Obj(entry));
    }
    let mut obj = BTreeMap::new();
    obj.insert(
        "protocol".to_string(),
        Json::Str(ATTESTATION_PROTOCOL.to_string()),
    );
    obj.insert("version".to_string(), Json::Num(2.0));
    obj.insert(
        "manifest_path".to_string(),
        Json::Str(att.manifest_path.clone()),
    );
    obj.insert(
        "manifest_sha256".to_string(),
        Json::Str(att.manifest_sha256.clone()),
    );
    obj.insert("freeze_tag".to_string(), Json::Str(att.freeze_tag.clone()));
    obj.insert(
        "freeze_commit".to_string(),
        Json::Str(att.freeze_commit.clone()),
    );
    obj.insert(
        "source_commit".to_string(),
        Json::Str(att.source_commit.clone()),
    );
    obj.insert(
        "tools_tree_digest".to_string(),
        Json::Str(att.tools_tree_digest.clone()),
    );
    obj.insert(
        "population_manifest_path".to_string(),
        Json::Str(att.population_manifest_path.clone()),
    );
    obj.insert(
        "population_manifest_sha256".to_string(),
        Json::Str(att.population_manifest_sha256.clone()),
    );
    obj.insert("emitters".to_string(), Json::Obj(emitters));
    obj.insert("note".to_string(), Json::Str(att.note.clone()));
    format!("{}\n", json::encode(&Json::Obj(obj)))
}

/// Write an attestation to disk.
pub fn write_freeze_attestation(att: &FreezeAttestation, out: &Path) -> Result<()> {
    if out.as_os_str().is_empty() {
        return Err(Refused::new("no attestation output path given"));
    }
    let text = encode_freeze_attestation(att);
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| Refused::new(format!("{}: {e}", parent.display())))?;
        }
    }
    fs::write(out, text).map_err(|e| Refused::new(format!("{}: {e}", out.display())))
}

/// Verify an attestation against the real repository. Refuses on any mismatch.
pub fn verify_freeze_attestation(
    att: &FreezeAttestation,
    repo: &Path,
    manifest_override: Option<&Path>,
    population_override: Option<&Path>,
) -> Result<()> {
    let manifest_path = match manifest_override {
        Some(path) => path.to_path_buf(),
        None => resolve_repo_path(repo, &att.manifest_path),
    };
    let manifest = load_sealed_manifest(&manifest_path)?;
    let manifest_sha256 = file_sha256(&manifest.path)?;
    if manifest_sha256 != att.manifest_sha256 {
        return Err(Refused::new(format!(
            "sealed manifest digest {manifest_sha256} does not match the freeze attestation ({})",
            att.manifest_sha256
        )));
    }
    verify_freeze_identity(&manifest, &att.freeze_tag, repo)?;
    if manifest.freeze_commit != att.freeze_commit {
        return Err(Refused::new(format!(
            "manifest freeze commit {} does not match the freeze attestation ({})",
            manifest.freeze_commit, att.freeze_commit
        )));
    }
    if att.source_commit != manifest.freeze_commit {
        return Err(Refused::new(format!(
            "attested source commit {} is not the freeze commit {}",
            att.source_commit, manifest.freeze_commit
        )));
    }
    let tools_tree_digest = tools_tree_digest_at(repo, &att.source_commit)?;
    if tools_tree_digest != att.tools_tree_digest {
        return Err(Refused::new(format!(
            "tools/ tree digest at {} is {tools_tree_digest}, which does not match the \
             freeze attestation ({})",
            att.source_commit, att.tools_tree_digest
        )));
    }
    let population_path = match population_override {
        Some(path) => path.to_path_buf(),
        None => resolve_repo_path(repo, &att.population_manifest_path),
    };
    let population_sha256 = file_sha256(&population_path)?;
    if population_sha256 != att.population_manifest_sha256 {
        return Err(Refused::new(format!(
            "population manifest digest {population_sha256} does not match the freeze attestation ({})",
            att.population_manifest_sha256
        )));
    }
    if att.emitters.is_empty() {
        return Err(Refused::new("freeze attestation has no emitters"));
    }
    for (arch, emitter) in &att.emitters {
        let path = resolve_repo_path(repo, &emitter.path);
        if !path.is_file() {
            return Err(Refused::new(format!(
                "{arch} emitter not found: {}",
                path.display()
            )));
        }
        let actual = file_sha256(&path)?;
        if actual != emitter.sha256 {
            return Err(Refused::new(format!(
                "{arch} emitter digest {actual} does not match the freeze attestation ({})",
                emitter.sha256
            )));
        }
    }
    Ok(())
}

/// The in-jail checks that replace the git half of `verify_freeze`.
///
/// The manifest digest and the emitter digest are compared directly; the tag
/// and commit are checked for internal consistency with the manifest. No git is
/// invoked, and no path outside the jail is read.
pub(crate) fn check_attestation_pins(
    att: &FreezeAttestation,
    manifest_sha256: &str,
    manifest_freeze_commit: &str,
    manifest_freeze_tag: Option<&str>,
    arch: &str,
    emitter_sha256: &str,
) -> Result<()> {
    if manifest_sha256 != att.manifest_sha256 {
        return Err(Refused::new(format!(
            "sealed manifest digest {manifest_sha256} does not match the freeze attestation ({})",
            att.manifest_sha256
        )));
    }
    if manifest_freeze_commit != att.freeze_commit {
        return Err(Refused::new(format!(
            "manifest freeze commit {manifest_freeze_commit} does not match the freeze attestation ({})",
            att.freeze_commit
        )));
    }
    if let Some(tag) = manifest_freeze_tag {
        if tag != att.freeze_tag {
            return Err(Refused::new(format!(
                "manifest freeze tag {tag:?} does not match the freeze attestation ({:?})",
                att.freeze_tag
            )));
        }
    }
    let emitter = att.emitters.get(arch).ok_or_else(|| {
        Refused::new(format!(
            "the freeze attestation has no emitter digest for arch {arch:?}"
        ))
    })?;
    if emitter_sha256 != emitter.sha256 {
        return Err(Refused::new(format!(
            "emitter digest {emitter_sha256} does not match the freeze attestation ({})",
            emitter.sha256
        )));
    }
    Ok(())
}

/// Load, verify and return a sealed policy from an attestation, without git.
pub fn sealed_policy_attested(
    manifest_path: &Path,
    attestation_path: &Path,
    arch: &str,
    expected_tag: Option<&str>,
    repo: &Path,
    held_out: &[String],
) -> Result<GuardPolicy> {
    let manifest = load_sealed_manifest(manifest_path)?;
    let att = load_freeze_attestation(attestation_path)?;
    if let Some(tag) = expected_tag {
        if tag != att.freeze_tag {
            return Err(Refused::new(format!(
                "--freeze-tag {tag:?} does not match the freeze attestation ({:?})",
                att.freeze_tag
            )));
        }
    }
    let manifest_sha256 = file_sha256(&manifest.path)?;
    let exe = std::env::current_exe()
        .map_err(|e| Refused::new(format!("cannot resolve the emitter binary: {e}")))?;
    let emitter_sha256 = file_sha256(&exe)?;
    check_attestation_pins(
        &att,
        &manifest_sha256,
        &manifest.freeze_commit,
        manifest.freeze_tag.as_deref(),
        arch,
        &emitter_sha256,
    )?;
    GuardPolicy::new(
        Mode::SealedEval,
        Some(Manifest::Sealed(manifest)),
        repo,
        held_out,
    )
}

// ---------------------------------------------------------------------------
// Policy object shared by the guard command and the emitters
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Develop,
    SealedEval,
    Spent,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Develop => "develop",
            Mode::SealedEval => "sealed-eval",
            Mode::Spent => "spent",
        }
    }

    pub fn parse(name: &str) -> Option<Mode> {
        match name {
            "develop" => Some(Mode::Develop),
            "sealed-eval" => Some(Mode::SealedEval),
            "spent" => Some(Mode::Spent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Manifest {
    Sealed(SealedManifest),
    Spent(SpentManifest),
}

/// Mode + manifest + markers. Immutable for the life of one process.
#[derive(Debug, Clone)]
pub struct GuardPolicy {
    mode: Mode,
    manifest: Option<Manifest>,
    repo: PathBuf,
    held_out: Vec<String>,
    /// Develop-only additional root for `--object`.  It is consulted *in
    /// addition* to the caller's root (the benchmark tree), so a development
    /// routine under `research/dev-corpus/` can be read directly without the
    /// scratch-repo workaround.  It is never set outside `develop` mode: the
    /// CLI refuses the declaring flag in `sealed-eval`/`spent`.
    dev_object_root: Option<PathBuf>,
}

impl GuardPolicy {
    pub fn new(
        mode: Mode,
        manifest: Option<Manifest>,
        repo: &Path,
        held_out: &[String],
    ) -> Result<GuardPolicy> {
        if held_out.is_empty() {
            return Err(Refused::new("empty held-out list; refusing by default"));
        }
        match (mode, &manifest) {
            (Mode::SealedEval, Some(Manifest::Sealed(_))) => {}
            (Mode::SealedEval, _) => {
                return Err(Refused::new("sealed-eval requires a sealed manifest"))
            }
            (Mode::Spent, Some(Manifest::Spent(_))) => {}
            (Mode::Spent, _) => return Err(Refused::new("spent requires a spent manifest")),
            (Mode::Develop, _) => {}
        }
        Ok(GuardPolicy {
            mode,
            manifest,
            repo: repo.to_path_buf(),
            held_out: held_out.to_vec(),
            dev_object_root: None,
        })
    }

    /// Declare the develop-only object root.  It is refused unless the policy
    /// is `develop`, so a sealed/spent run can never widen its object set.
    pub fn set_dev_object_root(&mut self, root: Option<PathBuf>) -> Result<()> {
        if root.is_some() && self.mode != Mode::Develop {
            return Err(Refused::new(format!(
                "--dev-object-root is develop-only; it is refused in {} mode",
                self.mode.name()
            )));
        }
        self.dev_object_root = root;
        Ok(())
    }

    /// The develop-only object root, if one was declared.
    pub fn dev_object_root(&self) -> Option<&Path> {
        self.dev_object_root.as_deref()
    }

    /// Construct from a mode *name*, for callers that parse the mode from text.
    pub fn new_named(
        mode: &str,
        manifest: Option<Manifest>,
        repo: &Path,
        held_out: &[String],
    ) -> Result<GuardPolicy> {
        let parsed = Mode::parse(mode)
            .ok_or_else(|| Refused::new(format!("unknown guard mode: {mode:?}")))?;
        GuardPolicy::new(parsed, manifest, repo, held_out)
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn repo(&self) -> &Path {
        &self.repo
    }

    pub fn held_out(&self) -> &[String] {
        &self.held_out
    }

    pub fn sealed(&self) -> bool {
        self.mode == Mode::SealedEval
    }

    pub fn spent(&self) -> bool {
        self.mode == Mode::Spent
    }

    /// Does the mode admit any held-out marker at all?
    pub fn admitted(&self) -> bool {
        matches!(self.mode, Mode::SealedEval | Mode::Spent)
    }

    fn manifest_noun(&self) -> &'static str {
        match self.mode {
            Mode::Spent => "spent",
            _ => "sealed",
        }
    }

    fn marker(&self, text: &str) -> Option<String> {
        marker_in(text, &self.held_out)
    }

    fn listed(&self, task: Option<&str>) -> bool {
        if !self.admitted() {
            return false;
        }
        let task = match task {
            Some(t) => t,
            None => return false,
        };
        match &self.manifest {
            Some(Manifest::Sealed(m)) => m.sealed_ids.contains(task),
            Some(Manifest::Spent(m)) => m.spent.contains_key(task),
            None => false,
        }
    }

    /// Load the protected evaluation reserve for this policy's repo, if it exists.
    ///
    /// A missing file yields `Ok(None)`; the caller (`reserve_check`) decides
    /// whether absence is allowed for the mode. A file that exists but does not
    /// validate is a refusal (fail closed), never a silent empty reserve.
    fn load_reserve(&self) -> Result<Option<SealedReserve>> {
        let path = default_reserve_path(&self.repo);
        if !path.exists() {
            return Ok(None);
        }
        load_sealed_reserve(&path).map(Some)
    }

    /// Refuse an exact id that is frozen in the protected evaluation reserve.
    ///
    /// The manifest is **mandatory** in the evaluation modes (`sealed-eval` and
    /// `spent`): if it is absent there this refuses, so deleting the tracked
    /// file cannot silently re-admit every reserved id. In `develop` mode
    /// absence is permitted on purpose: development tooling must keep working
    /// on a tree without repo state, and `develop` does not admit held-out
    /// markers anyway. The asymmetry is deliberate, not an oversight.
    ///
    /// This runs before any marker or manifest allowance, so neither the
    /// disclosed spent allow-list nor `--spent` can re-admit a reserved id.
    fn reserve_check(&self, task: Option<&str>) -> Result<()> {
        let task = match task {
            Some(t) if !t.is_empty() => t,
            _ => return Ok(()),
        };
        let reserve = match self.load_reserve()? {
            Some(reserve) => reserve,
            None => {
                if self.admitted() {
                    return Err(Refused::new(format!(
                        "reserve manifest {RESERVE_MANIFEST_PATH} is absent and is mandatory in {} mode; refusing (fail closed)",
                        self.mode.name()
                    )));
                }
                // Develop mode: a tree without repo state is allowed, by design.
                return Ok(());
            }
        };
        if reserve.tasks.contains(task) {
            return Err(Refused::new(format!(
                "reserve task {task:?} is sealed in {RESERVE_MANIFEST_PATH}; refused in {} mode",
                self.mode.name()
            )));
        }
        Ok(())
    }

    /// Allow a task id only if it is not held out or is manifest-listed.
    pub fn check_task(&self, task: &str) -> Result<()> {
        self.check_task_opt(Some(task))
    }

    /// As [`GuardPolicy::check_task`], for callers whose id may be absent.
    pub fn check_task_opt(&self, task: Option<&str>) -> Result<()> {
        let task = match task {
            Some(t) if !t.is_empty() => t,
            other => {
                return Err(Refused::new(format!(
                    "task id is not a non-empty string: {}",
                    match other {
                        None => "None".to_string(),
                        Some(s) => format!("{s:?}"),
                    }
                )))
            }
        };
        self.reserve_check(Some(task))?;
        let marker = match self.marker(task) {
            Some(m) => m,
            None => return Ok(()),
        };
        if !self.admitted() {
            return Err(Refused::new(format!(
                "held-out marker {marker:?} in task {task:?}"
            )));
        }
        if parse_task_id(task).is_none() {
            return Err(Refused::new(format!(
                "held-out task id is not in the declared task-id format: {task:?}"
            )));
        }
        if !self.listed(Some(task)) {
            return Err(Refused::new(format!(
                "held-out task id {task:?} is not in the {} manifest",
                self.manifest_noun()
            )));
        }
        Ok(())
    }

    /// Allow a held-out ELF object only when its task id is manifest-listed.
    pub fn check_object(&self, path: &Path, root: Option<&Path>) -> Result<PathBuf> {
        if path.as_os_str().is_empty() {
            return Err(Refused::new("empty path"));
        }
        let text = path.display().to_string();
        if looks_like_proof(path) {
            return Err(Refused::new(format!("not an object path: {text}")));
        }
        if let Some(task) = task_id_for_object(path) {
            self.reserve_check(Some(&task))?;
        }
        let marker = match self.marker(&text) {
            Some(m) => m,
            None => {
                // Develop-only additive allowance: an object under the
                // declared development root is readable even though the
                // caller's root is the benchmark tree.  Every other path
                // falls through to the caller's root, so a path outside both
                // is still refused.
                if self.mode == Mode::Develop {
                    if let Some(dev) = &self.dev_object_root {
                        let real = realpath(path);
                        if under_root(&real, &realpath(dev)) {
                            return check_regular(path, Some(dev));
                        }
                    }
                }
                return check_path(path, &self.held_out, root);
            }
        };
        if !self.admitted() {
            return Err(Refused::new(format!(
                "held-out marker {marker:?} in {text}"
            )));
        }
        let task = match task_id_for_object(path) {
            Some(t) => t,
            None => {
                return Err(Refused::new(format!(
                    "held-out path is not a declared bignum object: {text}"
                )))
            }
        };
        if !self.listed(Some(&task)) {
            return Err(Refused::new(format!(
                "object {text} belongs to {task:?}, which is not in the {} manifest",
                self.manifest_noun()
            )));
        }
        let root = match root {
            Some(r) => r,
            None => {
                return Err(Refused::new(format!(
                    "{} object allowance for {text} requires an allowed root",
                    self.manifest_noun()
                )))
            }
        };
        check_regular(path, Some(root))
    }

    /// A listed task's proof text is never readable, in any mode.
    pub fn check_proof(&self, path: &Path, root: Option<&Path>) -> Result<PathBuf> {
        if path.as_os_str().is_empty() {
            return Err(Refused::new("empty path"));
        }
        let text = path.display().to_string();
        let task = task_id_for_proof(path);
        self.reserve_check(task.as_deref())?;
        if self.listed(task.as_deref()) {
            let shown = match &task {
                Some(t) => format!("'{t}'"),
                None => "None".to_string(),
            };
            return Err(Refused::new(format!(
                "{} proof file is never readable: {text} ({shown})",
                self.manifest_noun()
            )));
        }
        if let Some(marker) = self.marker(&text) {
            return Err(Refused::new(format!(
                "held-out marker {marker:?} in proof path {text}"
            )));
        }
        check_path(path, &self.held_out, root)
    }

    /// Generic path entry point: proofs are never objects.
    pub fn check_path(&self, path: &Path, root: Option<&Path>) -> Result<PathBuf> {
        if path.as_os_str().is_empty() {
            return Err(Refused::new("empty path"));
        }
        if looks_like_proof(path) {
            return self.check_proof(path, root);
        }
        if let Some(task) = task_id_for_object(path) {
            self.reserve_check(Some(&task))?;
        }
        let text = path.display().to_string();
        if self.marker(&text).is_some() {
            return self.check_object(path, root);
        }
        check_path(path, &self.held_out, root)
    }
}

/// The default held-out markers as owned strings.
pub fn default_held_out() -> Vec<String> {
    DEFAULT_HELD_OUT.iter().map(|s| s.to_string()).collect()
}

/// A develop-mode policy with the default markers.
pub fn develop_policy() -> GuardPolicy {
    GuardPolicy {
        mode: Mode::Develop,
        manifest: None,
        repo: repo_root(),
        held_out: default_held_out(),
        dev_object_root: None,
    }
}

/// A develop-mode policy over an explicit marker list.
pub fn develop_policy_with(held_out: &[String]) -> GuardPolicy {
    GuardPolicy {
        mode: Mode::Develop,
        manifest: None,
        repo: repo_root(),
        held_out: held_out.to_vec(),
        dev_object_root: None,
    }
}

/// Load, verify and return a sealed policy; refuses on any mismatch.
pub fn sealed_policy(
    manifest_path: &Path,
    freeze_tag: &str,
    repo: &Path,
    held_out: &[String],
) -> Result<GuardPolicy> {
    let manifest = load_sealed_manifest(manifest_path)?;
    verify_freeze(&manifest, freeze_tag, repo)?;
    GuardPolicy::new(
        Mode::SealedEval,
        Some(Manifest::Sealed(manifest)),
        repo,
        held_out,
    )
}

/// Load and return a spent policy. No freeze tag is involved.
pub fn spent_policy(manifest_path: &Path, repo: &Path, held_out: &[String]) -> Result<GuardPolicy> {
    let manifest = load_spent_manifest(manifest_path)?;
    GuardPolicy::new(Mode::Spent, Some(Manifest::Spent(manifest)), repo, held_out)
}

// ---------------------------------------------------------------------------
// CLI plumbing shared by the emitters
// ---------------------------------------------------------------------------

/// The mode flags every emitter accepts.
#[derive(Debug, Clone, Default)]
pub struct ModeArgs {
    pub develop: bool,
    pub sealed_eval: bool,
    pub sealed_manifest: Option<String>,
    pub freeze_tag: Option<String>,
    /// T11.91.3: when set, `sealed-eval` verifies the staged attestation and
    /// skips the git checks that cannot run inside the jail.
    pub freeze_attestation: Option<String>,
    pub spent: bool,
    pub spent_manifest: Option<String>,
    pub held_out: Vec<String>,
    /// Develop-only additional object root (`--dev-object-root PATH`).
    pub dev_object_root: Option<String>,
}

/// Build the policy named by parsed CLI arguments. Fail closed.
pub fn policy_from_args(args: &ModeArgs, repo: &Path) -> Result<GuardPolicy> {
    policy_from_args_for_arch(args, repo, None)
}

/// As [`policy_from_args`], with the emitter's architecture available so an
/// attestation can select the matching emitter digest.
pub fn policy_from_args_for_arch(
    args: &ModeArgs,
    repo: &Path,
    arch: Option<&str>,
) -> Result<GuardPolicy> {
    let mut held_out = default_held_out();
    held_out.extend(args.held_out.iter().cloned());

    let chosen: Vec<&str> = [
        (Mode::Develop.name(), args.develop),
        (Mode::SealedEval.name(), args.sealed_eval),
        (Mode::Spent.name(), args.spent),
    ]
    .iter()
    .filter(|(_, on)| *on)
    .map(|(name, _)| *name)
    .collect();
    if chosen.len() > 1 {
        return Err(Refused::new(format!(
            "guard modes are mutually exclusive: {}",
            chosen.join(", ")
        )));
    }

    if args.dev_object_root.is_some() && args.spent {
        return Err(Refused::new(
            "--dev-object-root is develop-only; it is refused with --spent",
        ));
    }
    if args.dev_object_root.is_some() && args.sealed_eval {
        return Err(Refused::new(
            "--dev-object-root is develop-only; it is refused with --sealed-eval",
        ));
    }

    if args.spent {
        let path = args
            .spent_manifest
            .as_deref()
            .ok_or_else(|| Refused::new("--spent requires --spent-manifest PATH"))?;
        if args.sealed_manifest.is_some() {
            return Err(Refused::new(
                "--sealed-manifest requires --sealed-eval, not --spent",
            ));
        }
        if args.freeze_tag.is_some() {
            return Err(Refused::new("--freeze-tag requires --sealed-eval"));
        }
        if args.freeze_attestation.is_some() {
            return Err(Refused::new(
                "--freeze-attestation requires --sealed-eval, not --spent",
            ));
        }
        return spent_policy(Path::new(path), repo, &held_out);
    }

    if !args.sealed_eval {
        if args.sealed_manifest.is_some()
            || args.freeze_tag.is_some()
            || args.freeze_attestation.is_some()
        {
            return Err(Refused::new(
                "--sealed-manifest, --freeze-tag and --freeze-attestation require --sealed-eval",
            ));
        }
        if args.spent_manifest.is_some() {
            return Err(Refused::new("--spent-manifest requires --spent"));
        }
        let mut policy = GuardPolicy::new(Mode::Develop, None, repo, &held_out)?;
        if let Some(root) = &args.dev_object_root {
            let declared = PathBuf::from(root);
            let declared = if declared.is_absolute() {
                declared
            } else {
                repo.join(declared)
            };
            policy.set_dev_object_root(Some(declared))?;
        }
        return Ok(policy);
    }
    if args.spent_manifest.is_some() {
        return Err(Refused::new(
            "--spent-manifest requires --spent, not --sealed-eval",
        ));
    }
    let manifest = args
        .sealed_manifest
        .as_deref()
        .ok_or_else(|| Refused::new("--sealed-eval requires --sealed-manifest PATH"))?;

    if let Some(attestation) = args.freeze_attestation.as_deref() {
        let arch = arch
            .ok_or_else(|| Refused::new("--freeze-attestation requires an emitter architecture"))?;
        return sealed_policy_attested(
            Path::new(manifest),
            Path::new(attestation),
            arch,
            args.freeze_tag.as_deref(),
            repo,
            &held_out,
        );
    }

    let tag = args
        .freeze_tag
        .as_deref()
        .ok_or_else(|| Refused::new("--sealed-eval requires --freeze-tag TAG"))?;
    sealed_policy(Path::new(manifest), tag, repo, &held_out)
}

/// The repository root used by the CLI.
///
/// The port walks up from the working directory to a directory holding both
/// `tools/` and `Cargo.toml`, so a binary built once can verify a checked-out
/// freeze the way the Python tool did; it falls back to the crate manifest
/// directory.
pub fn repo_root() -> PathBuf {
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("tools").is_dir() && dir.join("Cargo.toml").is_file() {
            return dir;
        }
        match dir.parent() {
            Some(parent) if parent != dir => dir = parent.to_path_buf(),
            _ => break,
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

/// A parsed `--flag value` / `--flag=value` argument pair.
pub fn take_value(args: &[String], i: &mut usize, flag: &str) -> Option<String> {
    let arg = &args[*i];
    if let Some(v) = arg.strip_prefix(&format!("{flag}=")) {
        return Some(v.to_string());
    }
    if arg == flag {
        if let Some(v) = args.get(*i + 1) {
            *i += 1;
            return Some(v.clone());
        }
    }
    None
}

fn parse_emitter_specs(specs: &[String], repo: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut emitters = BTreeMap::new();
    for (arch, path) in [
        ("arm", repo.join("target/release/emit")),
        ("x86", repo.join("target/release/emit_x86")),
    ] {
        if path.is_file() {
            emitters.insert(arch.to_string(), path);
        }
    }
    for spec in specs {
        let (arch, path) = spec
            .split_once('=')
            .ok_or_else(|| Refused::new(format!("--emitter must be ARCH=PATH, got {spec:?}")))?;
        if arch != "arm" && arch != "x86" {
            return Err(Refused::new(format!(
                "--emitter names an unsupported arch {arch:?}"
            )));
        }
        let path = PathBuf::from(path);
        let path = if path.is_absolute() {
            path
        } else {
            repo.join(path)
        };
        emitters.insert(arch.to_string(), path);
    }
    if emitters.is_empty() {
        return Err(Refused::new(
            "no emitter binary given and none found under target/release",
        ));
    }
    Ok(emitters)
}

/// `--attest` / `--verify-attestation`: the repository-side guard mode.
fn attestation_command(
    attest: bool,
    verify: Option<&str>,
    mode: &ModeArgs,
    attestation_out: Option<&str>,
    population_manifest: Option<&str>,
    emitter_specs: &[String],
    repo: &Path,
) -> i32 {
    let result: Result<String> = (|| {
        if attest && verify.is_some() {
            return Err(Refused::new(
                "--attest and --verify-attestation are mutually exclusive",
            ));
        }
        if mode.develop || mode.sealed_eval || mode.spent {
            return Err(Refused::new(
                "--attest/--verify-attestation may not be combined with a guard mode flag",
            ));
        }
        if attest {
            if mode.freeze_attestation.is_some() {
                return Err(Refused::new(
                    "--attest writes an attestation; do not also pass --freeze-attestation",
                ));
            }
            let manifest_path = mode
                .sealed_manifest
                .as_deref()
                .ok_or_else(|| Refused::new("--attest requires --sealed-manifest PATH"))?;
            let tag = mode
                .freeze_tag
                .as_deref()
                .ok_or_else(|| Refused::new("--attest requires --freeze-tag TAG"))?;
            let population = population_manifest
                .ok_or_else(|| Refused::new("--attest requires --population-manifest PATH"))?;
            let out = attestation_out
                .ok_or_else(|| Refused::new("--attest requires --attestation-out PATH"))?;
            let manifest = load_sealed_manifest(Path::new(manifest_path))?;
            let emitters = parse_emitter_specs(emitter_specs, repo)?;
            let att = attestation_from_repo(
                &manifest,
                tag,
                repo,
                Path::new(population),
                &emitters,
                "T11.91.3 sealed jail freeze attestation",
            )?;
            write_freeze_attestation(&att, Path::new(out))?;
            Ok(format!(
                "ATTESTATION_WROTE path={out} manifest_sha256={} freeze_tag={} freeze_commit={} source_commit={} tools_tree_digest={} emitters={}",
                att.manifest_sha256,
                att.freeze_tag,
                att.freeze_commit,
                att.source_commit,
                att.tools_tree_digest,
                att.emitters.keys().cloned().collect::<Vec<_>>().join(",")
            ))
        } else {
            let path = verify.expect("--verify-attestation has a path");
            let att = load_freeze_attestation(Path::new(path))?;
            if let Some(tag) = mode.freeze_tag.as_deref() {
                if tag != att.freeze_tag {
                    return Err(Refused::new(format!(
                        "--freeze-tag {tag:?} does not match the freeze attestation ({:?})",
                        att.freeze_tag
                    )));
                }
            }
            verify_freeze_attestation(
                &att,
                repo,
                mode.sealed_manifest.as_deref().map(Path::new),
                population_manifest.map(Path::new),
            )?;
            Ok(format!(
                "ATTESTATION_VERIFIED path={path} freeze_tag={} source_commit={} tools_tree_digest={} emitters={}",
                att.freeze_tag,
                att.source_commit,
                att.tools_tree_digest,
                att.emitters.keys().cloned().collect::<Vec<_>>().join(",")
            ))
        }
    })();
    match result {
        Ok(line) => {
            println!("{line}");
            EXIT_ALLOWED
        }
        Err(e) => {
            eprintln!("REFUSED: {e}");
            EXIT_REFUSED
        }
    }
}

pub fn run(argv: &[String]) -> i32 {
    let mut paths: Vec<String> = Vec::new();
    let mut root: Option<PathBuf> = None;
    let mut list = false;
    let mut mode = ModeArgs::default();
    let mut extra_markers: Vec<String> = Vec::new();
    let mut attest = false;
    let mut verify_attestation: Option<String> = None;
    let mut attestation_out: Option<String> = None;
    let mut population_manifest: Option<String> = None;
    let mut emitter_specs: Vec<String> = Vec::new();

    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        if let Some(v) = take_value(argv, &mut i, "--root") {
            root = Some(PathBuf::from(v));
        } else if let Some(v) = take_value(argv, &mut i, "--held-out") {
            extra_markers.push(v);
        } else if let Some(v) = take_value(argv, &mut i, "--sealed-manifest") {
            mode.sealed_manifest = Some(v);
        } else if let Some(v) = take_value(argv, &mut i, "--freeze-tag") {
            mode.freeze_tag = Some(v);
        } else if let Some(v) = take_value(argv, &mut i, "--freeze-attestation") {
            mode.freeze_attestation = Some(v);
        } else if let Some(v) = take_value(argv, &mut i, "--verify-attestation") {
            verify_attestation = Some(v);
        } else if let Some(v) = take_value(argv, &mut i, "--attestation-out") {
            attestation_out = Some(v);
        } else if let Some(v) = take_value(argv, &mut i, "--population-manifest") {
            population_manifest = Some(v);
        } else if let Some(v) = take_value(argv, &mut i, "--emitter") {
            emitter_specs.push(v);
        } else if let Some(v) = take_value(argv, &mut i, "--spent-manifest") {
            mode.spent_manifest = Some(v);
        } else {
            match arg.as_str() {
                "--develop" => mode.develop = true,
                "--sealed-eval" => mode.sealed_eval = true,
                "--spent" => mode.spent = true,
                "--attest" => attest = true,
                "--list" => list = true,
                other if other.starts_with("--") => {
                    eprintln!("REFUSED: unknown option {other}");
                    return EXIT_REFUSED;
                }
                other => paths.push(other.to_string()),
            }
        }
        i += 1;
    }

    let repo = repo_root();
    if attest || verify_attestation.is_some() {
        return attestation_command(
            attest,
            verify_attestation.as_deref(),
            &mode,
            attestation_out.as_deref(),
            population_manifest.as_deref(),
            &emitter_specs,
            &repo,
        );
    }

    let mut markers = default_held_out();
    markers.extend(extra_markers.iter().cloned());

    if list {
        for marker in &markers {
            println!("{marker}");
        }
        return EXIT_ALLOWED;
    }

    mode.held_out = extra_markers;
    let policy = match policy_from_args(&mode, &repo) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("REFUSED: {e}");
            return EXIT_REFUSED;
        }
    };

    if paths.is_empty() {
        eprintln!("REFUSED: no path given (fail closed)");
        return EXIT_REFUSED;
    }

    let mut status = EXIT_ALLOWED;
    for path in &paths {
        match describe(Path::new(path), root.as_deref(), &policy) {
            Ok(line) => println!("{line}"),
            Err(e) => {
                status = EXIT_REFUSED;
                eprintln!("REFUSED: {e}");
            }
        }
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::json;

    const POPULATION2_MANIFEST: &str =
        include_str!("../../research/sealed/population2/guard-manifest.json");

    fn population_ids() -> Vec<String> {
        let doc = json::parse(POPULATION2_MANIFEST.as_bytes()).expect("population manifest parses");
        let obj = doc.as_obj().expect("population manifest is an object");
        let ids = obj
            .get("sealed_ids")
            .expect("sealed_ids is present")
            .as_array()
            .expect("sealed_ids is a list");
        ids.iter()
            .map(|v| v.as_str().expect("sealed id is a string").to_string())
            .collect()
    }

    fn population_policy() -> GuardPolicy {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("research/sealed/population2/guard-manifest.json");
        let manifest = load_sealed_manifest(&path).expect("population manifest loads");
        GuardPolicy::new(
            Mode::SealedEval,
            Some(Manifest::Sealed(manifest)),
            Path::new("."),
            &default_held_out(),
        )
        .expect("sealed policy constructs")
    }

    #[test]
    fn the_population_ids_parse_under_the_extended_grammar() {
        let ids = population_ids();
        assert_eq!(ids.len(), 35, "the preregistered population has 35 ids");
        for id in &ids {
            let parsed =
                parse_task_id(id).unwrap_or_else(|| panic!("population id refused: {id:?}"));
            assert_eq!(parsed.arch, id.split('.').next().unwrap());
        }
    }

    #[test]
    fn the_old_grammar_remains_a_subset() {
        let parsed = parse_task_id("x86.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT")
            .expect("the old format still parses");
        assert_eq!(parsed.arch, "x86");
        assert_eq!(parsed.op, "add");
        assert_eq!(parsed.family, "p25519");

        let parsed = parse_task_id("arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT")
            .expect("a family-less population id parses");
        assert_eq!(parsed.op, "amontsqr");
        assert_eq!(parsed.family, "");
    }

    #[test]
    fn malformed_ids_are_refused() {
        for bad in [
            "arm.bignum_add_p25519",                                 // missing theorem
            "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT.extra", // extra part
            "ARM.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",       // uppercase arch
            "arm.Bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",       // uppercase base
            "arm/bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",       // path separator
            "arm..BIGNUM__CORRECT",                                  // empty part / `..`
            "arm.foo..BAR",                                          // empty theorem
            "arm.bignum_add_p25519.bignum_add_p25519_correct",       // lowercase theorem
            "mips.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT",      // unknown arch
            "arm.bignum_add_p25519.BIGNUM_SUB_P25519_CORRECT",       // theorem mismatch
        ] {
            assert!(
                parse_task_id(bad).is_none(),
                "malformed id was accepted: {bad:?}"
            );
        }
    }

    #[test]
    fn a_valid_shape_is_still_not_authority() {
        let policy = population_policy();
        // Same shape as a listed id, but absent from this manifest.
        let err = policy
            .check_task("arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT")
            .expect_err("an unlisted valid-shape id is refused");
        assert!(
            err.to_string().contains("not in the sealed manifest"),
            "unexpected refusal: {err}"
        );
        // A listed id of the same shape is admitted.
        assert!(policy
            .check_task("arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT")
            .is_ok());
    }

    #[test]
    fn a_listed_proof_path_is_never_readable() {
        let policy = population_policy();
        for proof in [
            "arm/proofs/bignum_amontsqr.ml",
            "x86/proofs/bignum_demont.ml",
            "arm/proofs/edwards25519_encode.ml",
        ] {
            let err = policy
                .check_proof(Path::new(proof), None)
                .expect_err("a listed proof is refused before it is read");
            assert!(
                err.to_string().contains("proof file is never readable"),
                "unexpected refusal for {proof}: {err}"
            );
        }
    }

    #[test]
    fn develop_mode_still_refuses_held_out_markers() {
        let policy = develop_policy();
        let err = policy
            .check_task("arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT")
            .expect_err("develop mode refuses a held-out marker");
        assert!(
            err.to_string().contains("held-out marker"),
            "unexpected refusal: {err}"
        );
        // No marker means develop mode never consulted the grammar before and
        // still does not; this is unchanged behaviour, not an admission.
        assert!(policy
            .check_task("arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT")
            .is_ok());
    }

    fn sample_attestation() -> FreezeAttestation {
        let mut emitters = BTreeMap::new();
        emitters.insert(
            "arm".to_string(),
            EmitterDigest {
                path: "target/release/emit".to_string(),
                sha256: "d".repeat(64),
            },
        );
        emitters.insert(
            "x86".to_string(),
            EmitterDigest {
                path: "target/release/emit_x86".to_string(),
                sha256: "e".repeat(64),
            },
        );
        FreezeAttestation {
            path: PathBuf::from("attestation.json"),
            manifest_path: "research/sealed/population2/guard-manifest-xcii534.json".to_string(),
            manifest_sha256: "a".repeat(64),
            freeze_tag: "freeze-sealed-population2-xcii534".to_string(),
            freeze_commit: "88f4d745d63bf3d21ea28889c29237c160b8cdc1".to_string(),
            source_commit: "88f4d745d63bf3d21ea28889c29237c160b8cdc1".to_string(),
            tools_tree_digest: "b".repeat(64),
            population_manifest_path: "research/sealed/population2/harness-manifest-jail2.json"
                .to_string(),
            population_manifest_sha256: "c".repeat(64),
            emitters,
            note: "unit test".to_string(),
        }
    }

    #[test]
    fn an_attestation_round_trips_through_the_parser() {
        let att = sample_attestation();
        let encoded = encode_freeze_attestation(&att);
        let parsed = parse_freeze_attestation(encoded.as_bytes(), Path::new("attestation.json"))
            .expect("a well-formed attestation parses");
        assert_eq!(parsed.manifest_path, att.manifest_path);
        assert_eq!(parsed.manifest_sha256, att.manifest_sha256);
        assert_eq!(parsed.freeze_tag, att.freeze_tag);
        assert_eq!(parsed.freeze_commit, att.freeze_commit);
        assert_eq!(parsed.source_commit, att.source_commit);
        assert_eq!(parsed.tools_tree_digest, att.tools_tree_digest);
        assert_eq!(
            parsed.population_manifest_sha256,
            att.population_manifest_sha256
        );
        assert_eq!(parsed.emitters, att.emitters);
    }

    #[test]
    fn an_attestation_with_unknown_keys_is_refused() {
        let text = "{\"protocol\":\"tekmerion-freeze-attestation\",\"version\":1,\"extra\":true}";
        let err = parse_freeze_attestation(text.as_bytes(), Path::new("attestation.json"))
            .expect_err("an unknown key is refused");
        assert!(
            err.to_string().contains("unknown keys"),
            "unexpected refusal: {err}"
        );
    }

    #[test]
    fn a_mismatched_manifest_digest_is_refused() {
        let att = sample_attestation();
        let err = check_attestation_pins(
            &att,
            &"f".repeat(64),
            &att.freeze_commit,
            Some(&att.freeze_tag),
            "arm",
            &att.emitters["arm"].sha256,
        )
        .expect_err("a manifest digest mismatch is refused");
        assert!(
            err.to_string().contains("manifest digest"),
            "unexpected refusal: {err}"
        );
    }

    #[test]
    fn a_mismatched_emitter_digest_is_refused() {
        let att = sample_attestation();
        let err = check_attestation_pins(
            &att,
            &att.manifest_sha256,
            &att.freeze_commit,
            Some(&att.freeze_tag),
            "arm",
            &"0".repeat(64),
        )
        .expect_err("an emitter digest mismatch is refused");
        assert!(
            err.to_string().contains("emitter digest"),
            "unexpected refusal: {err}"
        );
    }

    #[test]
    fn an_emitter_arch_absent_from_the_attestation_is_refused() {
        let mut att = sample_attestation();
        att.emitters.remove("x86");
        let err = check_attestation_pins(
            &att,
            &att.manifest_sha256,
            &att.freeze_commit,
            Some(&att.freeze_tag),
            "x86",
            &"e".repeat(64),
        )
        .expect_err("an absent emitter arch is refused");
        assert!(
            err.to_string().contains("no emitter digest for arch"),
            "unexpected refusal: {err}"
        );
    }

    #[test]
    fn a_manifest_tag_that_disagrees_with_the_attestation_is_refused() {
        let att = sample_attestation();
        let err = check_attestation_pins(
            &att,
            &att.manifest_sha256,
            &att.freeze_commit,
            Some("freeze-some-other-tag"),
            "arm",
            &att.emitters["arm"].sha256,
        )
        .expect_err("a tag mismatch is refused");
        assert!(
            err.to_string().contains("freeze tag"),
            "unexpected refusal: {err}"
        );
    }

    // -----------------------------------------------------------------------
    // T11.101.3 protected evaluation reserve
    // -----------------------------------------------------------------------

    fn repo_reserve() -> SealedReserve {
        let path = default_reserve_path(Path::new(env!("CARGO_MANIFEST_DIR")));
        load_sealed_reserve(&path).expect("the tracked reserve manifest loads")
    }

    fn temp_reserve_repo(tag: &str, contents: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let repo = std::env::temp_dir().join(format!(
            "tekmerion-guard-reserve-{}-{tag}-{nonce}",
            std::process::id()
        ));
        let dir = repo.join("research/axis-a");
        fs::create_dir_all(&dir).expect("temp reserve dir");
        fs::write(dir.join("sealed-reserve.json"), contents).expect("temp reserve file");
        repo
    }

    #[test]
    fn a_reserve_id_is_refused_in_develop_mode() {
        let reserve = repo_reserve();
        let id = reserve
            .tasks
            .iter()
            .next()
            .expect("the reserve is non-empty")
            .clone();
        let err = develop_policy()
            .check_task(&id)
            .expect_err("a reserve id is refused in develop mode");
        assert!(
            err.to_string().contains("reserve task"),
            "unexpected refusal: {err}"
        );
    }

    #[test]
    fn a_non_reserve_id_is_not_refused() {
        let reserve = repo_reserve();
        let id = "arm.bignum_add.BIGNUM_ADD_CORRECT";
        assert!(!reserve.tasks.contains(id), "test id must not be reserved");
        develop_policy()
            .check_task(id)
            .expect("a non-reserve, non-marker id is still allowed");
    }

    #[test]
    fn a_malformed_reserve_file_is_refused() {
        let repo = temp_reserve_repo("malformed", "{\"schema\":\"wrong\"}\n");
        let policy = GuardPolicy::new(Mode::Develop, None, &repo, &default_held_out())
            .expect("a develop policy constructs");
        let err = policy
            .check_task("arm.bignum_add.BIGNUM_ADD_CORRECT")
            .expect_err("a malformed reserve must fail closed");
        assert!(
            err.to_string().contains("reserve"),
            "unexpected refusal: {err}"
        );
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn a_reserved_id_cannot_be_smuggled_through_spent() {
        let reserve = repo_reserve();
        let id = reserve
            .tasks
            .iter()
            .next()
            .expect("the reserve is non-empty")
            .clone();
        let manifest = SpentManifest {
            path: PathBuf::from("smuggle.json"),
            spent: BTreeMap::from([(id.clone(), "disclosed for a test".to_string())]),
            decision: "test fixture under research/receipts/".to_string(),
            note: String::new(),
        };
        let policy = GuardPolicy::new(
            Mode::Spent,
            Some(Manifest::Spent(manifest)),
            Path::new(env!("CARGO_MANIFEST_DIR")),
            &default_held_out(),
        )
        .expect("a spent policy constructs");
        let err = policy
            .check_task(&id)
            .expect_err("a spent allowance cannot re-admit a reserve id");
        assert!(
            err.to_string().contains("reserve task"),
            "unexpected refusal: {err}"
        );
    }

    /// A repository-shaped temp tree that carries **no** reserve manifest.
    fn temp_repo_without_reserve(tag: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let repo = std::env::temp_dir().join(format!(
            "tekmerion-guard-reserve-{}-no-reserve-{tag}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(repo.join("research/axis-a")).expect("temp repo dir");
        repo
    }

    fn sealed_policy_in(repo: &Path) -> GuardPolicy {
        let manifest = SealedManifest {
            path: repo.join("sealed-manifest.json"),
            freeze_commit: "0".repeat(40),
            sealed_ids: BTreeSet::new(),
            freeze_tag: None,
            freeze_closure: None,
            note: String::new(),
        };
        GuardPolicy::new(
            Mode::SealedEval,
            Some(Manifest::Sealed(manifest)),
            repo,
            &default_held_out(),
        )
        .expect("a sealed-eval policy constructs")
    }

    fn spent_policy_in(repo: &Path) -> GuardPolicy {
        let manifest = SpentManifest {
            path: repo.join("spent.json"),
            spent: BTreeMap::new(),
            decision: "test fixture under research/receipts/".to_string(),
            note: String::new(),
        };
        GuardPolicy::new(
            Mode::Spent,
            Some(Manifest::Spent(manifest)),
            repo,
            &default_held_out(),
        )
        .expect("a spent policy constructs")
    }

    #[test]
    fn sealed_eval_without_a_reserve_manifest_is_refused() {
        let repo = temp_repo_without_reserve("sealed");
        let policy = sealed_policy_in(&repo);
        let err = policy
            .check_task("arm.bignum_add.BIGNUM_ADD_CORRECT")
            .expect_err("sealed-eval requires the reserve manifest to be present");
        let message = err.to_string();
        assert!(
            message.contains(RESERVE_MANIFEST_PATH),
            "the refusal names the expected manifest path: {message}"
        );
        assert!(
            message.contains("sealed-eval"),
            "the refusal names the mode: {message}"
        );
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn spent_without_a_reserve_manifest_is_refused() {
        let repo = temp_repo_without_reserve("spent");
        let policy = spent_policy_in(&repo);
        let err = policy
            .check_task("arm.bignum_add.BIGNUM_ADD_CORRECT")
            .expect_err("spent requires the reserve manifest to be present");
        let message = err.to_string();
        assert!(
            message.contains(RESERVE_MANIFEST_PATH),
            "the refusal names the expected manifest path: {message}"
        );
        assert!(
            message.contains("spent"),
            "the refusal names the mode: {message}"
        );
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn develop_without_a_reserve_manifest_is_allowed() {
        let repo = temp_repo_without_reserve("develop");
        let policy = GuardPolicy::new(Mode::Develop, None, &repo, &default_held_out())
            .expect("a develop policy constructs");
        policy
            .check_task("arm.bignum_add.BIGNUM_ADD_CORRECT")
            .expect("develop mode permits a tree without repo state");
        let _ = fs::remove_dir_all(&repo);
    }

    #[test]
    fn a_reserve_id_is_refused_in_sealed_eval_mode() {
        let reserve = repo_reserve();
        let id = reserve
            .tasks
            .iter()
            .next()
            .expect("the reserve is non-empty")
            .clone();
        let policy = sealed_policy_in(Path::new(env!("CARGO_MANIFEST_DIR")));
        let err = policy
            .check_task(&id)
            .expect_err("a sealed-eval allowance cannot re-admit a reserve id");
        assert!(
            err.to_string().contains("reserve task"),
            "unexpected refusal: {err}"
        );
    }
}
