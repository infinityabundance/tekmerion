//! Native Rust port of `research/experiments/experiment_identity.py`
//! (T11.131.7f).
//!
//! Shared experiment identity tuple, canonical hashing, freeze documents and
//! manifest stamping for the XCII.533 / XCII.534 / XCII.548 / XCII.555 sweeps.
//! No Python runtime dependency.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

/// The TEKMERION_* variables whose values change the reasoning path
/// (kept in lock-step with the Python prototype's DECLARED_ENV list).
pub const DECLARED_ENV: &[&str] = &[
    "TEKMERION_ALG_CLOSE",
    "TEKMERION_BREAK_ACC",
    "TEKMERION_BREAK_CERT",
    "TEKMERION_BREAK_P3",
    "TEKMERION_BREAK_ZT",
    "TEKMERION_DEPENDENCY_ASSEMBLY",
    "TEKMERION_DEPENDENCY_NONEMPTY",
    "TEKMERION_DSFB_BASELINE",
    "TEKMERION_EMPTY_LEMMA_INDEX",
    "TEKMERION_FAULT",
    "TEKMERION_LIVENESS",
    "TEKMERION_LOOP_CONJUNCTS",
    "TEKMERION_MADD_PROLOGUE_UNGUARDED",
    "TEKMERION_MULADD_ANSWER",
    "TEKMERION_PARTIAL",
    "TEKMERION_PARTIAL_TERMS",
    "TEKMERION_PROBLEMS",
    "TEKMERION_RECORD_ANSWERS",
    "TEKMERION_SIM_BACKEND",
    "TEKMERION_SLICE_CONTROL",
    "TEKMERION_SLICE_DEBUG",
    "TEKMERION_STRICT_ACC",
    "TEKMERION_STRICT_CERT",
    "TEKMERION_STRICT_P3",
    "TEKMERION_STRICT_ZT",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityError(pub String);

impl IdentityError {
    pub fn new(message: impl Into<String>) -> Self {
        IdentityError(message.into())
    }
}

impl std::fmt::Display for IdentityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IdentityError {}

pub type IdentityResult<T> = Result<T, IdentityError>;

/// Python `Path.resolve()`-like path resolution without requiring existence.
pub fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(canonical) = fs::canonicalize(path) {
        return canonical;
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut base = absolute.clone();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while !base.exists() {
        match base.file_name() {
            Some(name) => {
                suffix.push(name.to_os_string());
                if !base.pop() {
                    break;
                }
            }
            None => break,
        }
    }
    let mut resolved = fs::canonicalize(&base).unwrap_or(base);
    for part in suffix.into_iter().rev() {
        resolved.push(part);
    }
    resolved
}

/// Repository root used by the experiment tools. An explicit
/// `TEKMERION_REPO_ROOT` override wins; otherwise the process working
/// directory is used (the Python prototypes derived the root from `__file__`,
/// and the Rust tools are run from the repository root).
pub fn repo_root() -> PathBuf {
    if let Ok(raw) = std::env::var("TEKMERION_REPO_ROOT") {
        if !raw.trim().is_empty() {
            return resolve_path(Path::new(&raw));
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> IdentityResult<String> {
    sha256::hex_file(path).map_err(IdentityError::new)
}

/// Python-compatible dict/list equality (key order independent, numeric
/// int/float comparison).
pub fn py_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| py_eq(p, q)),
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    y.iter()
                        .find(|(ok, _)| ok == k)
                        .map(|(_, ov)| py_eq(v, ov))
                        .unwrap_or(false)
                })
        }
        (J::IntKeyObj(x), J::IntKeyObj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    y.iter()
                        .find(|(ok, _)| ok == k)
                        .map(|(_, ov)| py_eq(v, ov))
                        .unwrap_or(false)
                })
        }
        (J::Int(_) | J::UInt(_) | J::BigInt(_) | J::Float(_), _)
            if matches!(b, J::Int(_) | J::UInt(_) | J::BigInt(_) | J::Float(_)) =>
        {
            numeric_pair_eq(a, b)
        }
        _ => false,
    }
}

fn numeric_pair_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Int(x), J::Int(y)) => x == y,
        (J::UInt(x), J::UInt(y)) => x == y,
        (J::Int(x), J::UInt(y)) => *x >= 0 && *x as u64 == *y,
        (J::UInt(x), J::Int(y)) => *y >= 0 && *x == *y as u64,
        (J::BigInt(x), J::BigInt(y)) => x == y,
        (J::Int(x), J::BigInt(y)) | (J::BigInt(y), J::Int(x)) => x.to_string() == *y,
        (J::UInt(x), J::BigInt(y)) | (J::BigInt(y), J::UInt(x)) => x.to_string() == *y,
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
    }
}

/// Python `repr(value)` for an optional JSON value.
pub fn py_repr_of_opt(value: Option<&J>) -> String {
    value.map(J::py_repr).unwrap_or_else(|| "None".to_string())
}

/// Python `isinstance(value, dict)` for our JSON value.
fn is_object(value: &J) -> bool {
    matches!(value, J::Obj(_) | J::IntKeyObj(_))
}

fn object_get<'a>(value: &'a J, key: &str) -> Option<&'a J> {
    value.get(key)
}

fn object_entries(value: &J) -> Vec<(String, &J)> {
    match value {
        J::Obj(members) => members.iter().map(|(k, v)| (k.clone(), v)).collect(),
        J::IntKeyObj(members) => members.iter().map(|(k, v)| (k.to_string(), v)).collect(),
        _ => Vec::new(),
    }
}

fn object_sorted_keys(value: &J) -> Vec<String> {
    let mut keys: BTreeSet<String> = BTreeSet::new();
    for (key, _) in object_entries(value) {
        keys.insert(key);
    }
    keys.into_iter().collect()
}

/// Python `json.dumps(value, sort_keys=True, separators=(",", ":"),
/// ensure_ascii=True, allow_nan=False)`.
pub fn canonical_json(value: &J) -> IdentityResult<String> {
    fn check(value: &J) -> IdentityResult<()> {
        match value {
            J::Float(f) if !f.is_finite() => Err(IdentityError::new(
                "Out of range float values are not JSON compliant",
            )),
            J::Arr(items) => {
                for item in items {
                    check(item)?;
                }
                Ok(())
            }
            J::Obj(items) => {
                for (_, item) in items {
                    check(item)?;
                }
                Ok(())
            }
            J::IntKeyObj(items) => {
                for (_, item) in items {
                    check(item)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    check(value)?;
    Ok(value.dumps_canonical(true))
}

/// `sha256(canonical JSON of identity)`.
pub fn experiment_id(identity: &J) -> IdentityResult<String> {
    let encoded = canonical_json(identity)?;
    Ok(sha256_bytes(encoded.as_bytes()))
}

fn git(repo: &Path, args: &[&str], binary: bool) -> IdentityResult<Vec<u8>> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|error| IdentityError::new(format!("git {} failed: {error}", args.join(" "))))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(IdentityError::new(format!(
            "git {} failed: {}",
            args.join(" "),
            stderr.trim()
        )));
    }
    if binary {
        Ok(output.stdout)
    } else {
        Ok(output.stdout)
    }
}

fn git_text(repo: &Path, args: &[&str]) -> IdentityResult<String> {
    let raw = git(repo, args, false)?;
    let text = String::from_utf8_lossy(&raw);
    Ok(text.trim().to_string())
}

pub fn git_revision(repo: &Path) -> IdentityResult<String> {
    git_text(repo, &["rev-parse", "HEAD"])
}

pub fn git_tree_oid(repo: &Path, revision: &str, relpath: &str) -> IdentityResult<String> {
    let spec = format!("{revision}:{relpath}");
    let oid = git_text(repo, &["rev-parse", &spec])?;
    if oid.len() != 40
        || !oid
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(IdentityError::new(format!(
            "git rev-parse {revision}:{relpath} returned a non-40-hex id: {}",
            crate::tools::gov_util::py_repr(&oid)
        )));
    }
    Ok(oid)
}

fn porcelain_src(repo: &Path) -> IdentityResult<String> {
    git_text(
        repo,
        &[
            "status",
            "--porcelain",
            "--untracked-files=all",
            "--",
            "src",
        ],
    )
}

/// True when the working tree has no changes or untracked files under src/.
pub fn src_worktree_clean(repo: &Path) -> IdentityResult<bool> {
    Ok(porcelain_src(repo)?.is_empty())
}

/// Refuse when `src/` is dirty, naming the first offending path.
pub fn require_clean_src(repo: &Path) -> IdentityResult<bool> {
    let dirty = porcelain_src(repo)?;
    if !dirty.is_empty() {
        let first = dirty.lines().next().unwrap_or("");
        return Err(IdentityError::new(format!(
            "working tree is dirty under src/: {first} (a frozen identity needs a clean src/)"
        )));
    }
    Ok(true)
}

/// Return `identity` with the `src/` tree binding filled in.
pub fn bind_src(identity: &J, repo: &Path) -> IdentityResult<J> {
    let revision = identity
        .get("git_revision")
        .and_then(J::as_str)
        .ok_or_else(|| IdentityError::new("identity has no git_revision"))?;
    let tree = git_tree_oid(repo, revision, "src")?;
    let clean = src_worktree_clean(repo)?;
    let mut bound = identity.clone();
    bound.insert("src_tree_sha256", J::str(tree));
    bound.insert("src_clean", J::bool(clean));
    Ok(bound)
}

/// sha256 of `relpath` as it exists in `revision`'s tree, or None.
pub fn git_blob_sha256(repo: &Path, revision: &str, relpath: &str) -> Option<String> {
    let spec = format!("{revision}:{relpath}");
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("show")
        .arg(&spec)
        .current_dir(repo)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(sha256_bytes(&output.stdout))
}

fn flatten(value: &J, prefix: &str, out: &mut BTreeMap<String, J>) {
    if is_object(value) {
        for key in object_sorted_keys(value) {
            let child = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            if let Some(child_value) = object_get(value, &key) {
                flatten(child_value, &child, out);
            }
        }
    } else {
        out.insert(prefix.to_string(), value.clone());
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IdentityDiff {
    pub key: String,
    pub frozen: J,
    pub live: J,
}

/// Every leaf that differs between the frozen and live identity tuples.
pub fn diff_identity(frozen: &J, live: &J) -> Vec<IdentityDiff> {
    let mut f = BTreeMap::new();
    let mut l = BTreeMap::new();
    flatten(frozen, "", &mut f);
    flatten(live, "", &mut l);
    let mut keys: BTreeSet<String> = BTreeSet::new();
    keys.extend(f.keys().cloned());
    keys.extend(l.keys().cloned());
    let mut changed = Vec::new();
    for key in keys {
        let fv = f.get(&key);
        let lv = l.get(&key);
        let different = match (fv, lv) {
            (Some(a), Some(b)) => !py_eq(a, b),
            _ => true,
        };
        if different {
            changed.push(IdentityDiff {
                key,
                frozen: fv.cloned().unwrap_or_else(|| J::str("<absent>")),
                live: lv
                    .cloned()
                    .unwrap_or_else(|| J::Str("<absent>".to_string())),
            });
        }
    }
    changed
}

#[derive(Debug, Clone)]
pub struct IdentitySpec {
    pub deliverable: String,
    pub experiment: String,
    pub emitter_path: String,
    pub pass_close_path: String,
    pub generator_path: String,
    pub population_path: String,
    pub manifest_path: String,
    pub hol_entry_files: Vec<String>,
    pub library_files: Vec<String>,
    pub seeds: Vec<(String, J)>,
    pub budgets: Vec<(String, String)>,
}

impl IdentitySpec {
    pub fn budget(&self, name: &str) -> Option<&str> {
        self.budgets
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn kernel_block(spec: &IdentitySpec, repo: &Path) -> IdentityResult<J> {
    let mut hol = Vec::new();
    for rel in &spec.hol_entry_files {
        let path = repo.join(rel);
        if !path.is_file() {
            return Err(IdentityError::new(format!(
                "kernel entry file missing: {rel}"
            )));
        }
        hol.push((rel.clone(), J::str(sha256_file(&path)?)));
    }
    let mut lib = Vec::new();
    for rel in &spec.library_files {
        let path = repo.join(rel);
        if !path.is_file() {
            return Err(IdentityError::new(format!("library file missing: {rel}")));
        }
        lib.push((rel.clone(), J::str(sha256_file(&path)?)));
    }
    Ok(J::obj(vec![
        ("hol_entry", J::obj(hol)),
        ("library_digests", J::obj(lib)),
    ]))
}

fn configuration() -> J {
    J::obj(
        DECLARED_ENV
            .iter()
            .map(|name| match std::env::var(name) {
                Ok(value) => ((*name).to_string(), J::Str(value)),
                Err(_) => ((*name).to_string(), J::Null),
            })
            .collect::<Vec<_>>(),
    )
}

#[allow(dead_code)]
fn read_population_seeds(rel: &str, repo: &Path) -> IdentityResult<Vec<(String, J)>> {
    let population = repo.join(rel);
    if !population.is_file() {
        return Err(IdentityError::new(format!(
            "population manifest missing: {rel}"
        )));
    }
    let text = fs::read_to_string(&population)
        .map_err(|error| IdentityError::new(format!("{}: {error}", population.display())))?;
    let data = py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| IdentityError::new(format!("{}: {error:?}", population.display())))?;
    let recorded = data.get("seeds");
    let mut out = Vec::new();
    if let Some(J::Obj(members)) = recorded {
        if members.is_empty() {
            return Ok(out);
        }
        for (name, value) in members {
            out.push((name.clone(), value.clone()));
        }
    }
    Ok(out)
}

fn seeds_from_spec(spec: &IdentitySpec, repo: &Path) -> IdentityResult<Vec<(String, J)>> {
    let population = repo.join(&spec.population_path);
    if !population.is_file() {
        return Err(IdentityError::new(format!(
            "population manifest missing: {}",
            spec.population_path
        )));
    }
    let text = fs::read_to_string(&population)
        .map_err(|error| IdentityError::new(format!("{}: {error}", population.display())))?;
    let data = py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| IdentityError::new(format!("{}: {error:?}", population.display())))?;
    let recorded: Vec<(String, J)> = match data.get("seeds") {
        Some(J::Obj(members)) => members.clone(),
        _ => Vec::new(),
    };
    let mut seeds = Vec::new();
    for (name, value) in &spec.seeds {
        if let Some((_, recorded_value)) = recorded.iter().find(|(key, _)| key == name) {
            if !py_eq(recorded_value, value) {
                return Err(IdentityError::new(format!(
                    "seeds.{name}: preregistered {} but the population manifest records {}",
                    value.py_str(),
                    recorded_value.py_str()
                )));
            }
        }
        seeds.push((name.clone(), value.clone()));
    }
    Ok(seeds)
}

/// Build the full identity tuple for `spec` from the live tree.
pub fn build_identity(
    spec: &IdentitySpec,
    repo: &Path,
    revision_override: Option<&str>,
    emitter_override: Option<&str>,
    pass_close_override: Option<&str>,
    seeds_override: Option<&J>,
) -> IdentityResult<J> {
    let revision = match revision_override {
        Some(value) => value.to_string(),
        None => git_revision(repo)?,
    };

    for rel in [&spec.emitter_path, &spec.pass_close_path] {
        if !repo.join(rel).is_file() {
            return Err(IdentityError::new(format!("required file missing: {rel}")));
        }
    }

    let generator = match git_blob_sha256(repo, &revision, &spec.generator_path) {
        Some(value) => value,
        None => sha256_file(&repo.join(&spec.generator_path))?,
    };

    let population = repo.join(&spec.population_path);
    if !population.is_file() {
        return Err(IdentityError::new(format!(
            "population manifest missing: {}",
            spec.population_path
        )));
    }

    let emitter_sha = match emitter_override {
        Some(value) => value.to_string(),
        None => sha256_file(&repo.join(&spec.emitter_path))?,
    };
    let pass_close_sha = match pass_close_override {
        Some(value) => value.to_string(),
        None => sha256_file(&repo.join(&spec.pass_close_path))?,
    };
    let src_tree = git_tree_oid(repo, &revision, "src")?;
    let src_clean = src_worktree_clean(repo)?;
    let population_sha = sha256_file(&population)?;
    let seeds = match seeds_override {
        Some(value) => match value {
            J::Obj(members) => members.clone(),
            _ => Vec::new(),
        },
        None => seeds_from_spec(spec, repo)?,
    };
    let kernel = kernel_block(spec, repo)?;
    let config = configuration();
    let cap = spec
        .budget("cap")
        .ok_or_else(|| IdentityError::new("spec budgets missing cap"))?;
    let timeout = spec
        .budget("timeout")
        .ok_or_else(|| IdentityError::new("spec budgets missing timeout"))?;

    Ok(J::obj(vec![
        ("emitter_sha256", J::str(emitter_sha)),
        ("pass_close_sha256", J::str(pass_close_sha)),
        ("git_revision", J::str(revision)),
        ("src_tree_sha256", J::str(src_tree)),
        ("src_clean", J::bool(src_clean)),
        ("generator_sha256", J::str(generator)),
        ("population_manifest_sha256", J::str(population_sha)),
        ("seeds", J::obj(seeds)),
        ("kernel", kernel),
        ("configuration", config),
        (
            "budgets",
            J::obj(vec![("cap", J::str(cap)), ("timeout", J::str(timeout))]),
        ),
    ]))
}

/// The on-disk freeze document that carries an identity and its id.
pub fn freeze_record(spec: &IdentitySpec, identity: &J) -> IdentityResult<J> {
    let seeds = match identity.get("seeds") {
        Some(J::Obj(members)) => members.clone(),
        _ => Vec::new(),
    };
    Ok(J::obj(vec![
        ("schema", J::str("tekmerion-sweep-freeze/2")),
        ("deliverable", J::str(&spec.deliverable)),
        ("experiment", J::str(&spec.experiment)),
        ("emitter_path", J::str(&spec.emitter_path)),
        ("pass_close_path", J::str(&spec.pass_close_path)),
        ("generator_path", J::str(&spec.generator_path)),
        ("population_manifest_path", J::str(&spec.population_path)),
        ("manifest_path", J::str(&spec.manifest_path)),
        (
            "emitter_sha256",
            identity.get("emitter_sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "pass_close_sha256",
            identity
                .get("pass_close_sha256")
                .cloned()
                .unwrap_or(J::Null),
        ),
        (
            "git_revision",
            identity.get("git_revision").cloned().unwrap_or(J::Null),
        ),
        (
            "src_tree_sha256",
            identity.get("src_tree_sha256").cloned().unwrap_or(J::Null),
        ),
        (
            "src_clean",
            identity.get("src_clean").cloned().unwrap_or(J::Null),
        ),
        ("seeds", J::obj(seeds)),
        (
            "population_manifest_sha256",
            identity
                .get("population_manifest_sha256")
                .cloned()
                .unwrap_or(J::Null),
        ),
        ("identity", identity.clone()),
        ("experiment_id", J::str(experiment_id(identity)?)),
    ]))
}

/// Write `experiment_id` into a per-variant manifest and every row.
pub fn stamp_manifest(manifest_path: &Path, freeze_path: &Path, _repo: &Path) -> IdentityResult<J> {
    let freeze_text = fs::read_to_string(freeze_path)
        .map_err(|error| IdentityError::new(format!("{}: {error}", freeze_path.display())))?;
    let freeze = py_json::parse(&freeze_text, ParseOptions::relaxed())
        .map_err(|error| IdentityError::new(format!("{}: {error:?}", freeze_path.display())))?;
    if freeze.get("experiment_id").is_none() || freeze.get("identity").is_none() {
        return Err(IdentityError::new(format!(
            "{} has no identity; rewrite it first",
            freeze_path.display()
        )));
    }
    let identity = freeze.get("identity").cloned().unwrap_or(J::Null);
    let expected = experiment_id(&identity)?;
    let recorded = freeze
        .get("experiment_id")
        .and_then(J::as_str)
        .unwrap_or("");
    if recorded != expected {
        return Err(IdentityError::new(format!(
            "{} experiment_id does not hash its identity",
            freeze_path.display()
        )));
    }

    if !manifest_path.is_file() {
        return Err(IdentityError::new(format!(
            "variant manifest missing: {}",
            manifest_path.display()
        )));
    }
    let manifest_text = fs::read_to_string(manifest_path)
        .map_err(|error| IdentityError::new(format!("{}: {error}", manifest_path.display())))?;
    let mut data = py_json::parse(&manifest_text, ParseOptions::relaxed())
        .map_err(|error| IdentityError::new(format!("{}: {error:?}", manifest_path.display())))?;
    let experiment_id_value = freeze.get("experiment_id").cloned().unwrap_or(J::Null);
    data.insert("experiment_id", experiment_id_value.clone());
    data.insert("freeze", freeze);
    if let Some(J::Arr(rows)) = data.get_mut("variants") {
        for row in rows.iter_mut() {
            row.insert("experiment_id", experiment_id_value.clone());
        }
    }
    let text = format!("{}\n", data.dumps_pretty(2, false, true));
    fs::write(manifest_path, text).map_err(|error| {
        IdentityError::new(format!("cannot write {}: {error}", manifest_path.display()))
    })?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_json_sorts_and_compacts() {
        let value = J::obj(vec![
            ("b", J::int(1)),
            ("a", J::obj(vec![("z", J::bool(true)), ("y", J::Null)])),
        ]);
        assert_eq!(
            canonical_json(&value).unwrap(),
            r#"{"a":{"y":null,"z":true},"b":1}"#
        );
    }

    #[test]
    fn diff_walks_all_leaves() {
        let frozen = J::obj(vec![
            ("a", J::int(1)),
            ("k", J::obj(vec![("x", J::str("one"))])),
        ]);
        let live = J::obj(vec![
            ("a", J::int(2)),
            ("k", J::obj(vec![("x", J::str("two")), ("y", J::int(3))])),
        ]);
        let diff = diff_identity(&frozen, &live);
        let keys: Vec<&str> = diff.iter().map(|d| d.key.as_str()).collect();
        assert_eq!(keys, vec!["a", "k.x", "k.y"]);
    }

    #[test]
    fn declared_env_matches_recorded_python_tuple() {
        assert_eq!(DECLARED_ENV.len(), 25);
        assert_eq!(DECLARED_ENV[0], "TEKMERION_ALG_CLOSE");
        assert_eq!(DECLARED_ENV[24], "TEKMERION_STRICT_ZT");
    }
}
