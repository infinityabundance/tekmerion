//! Rehearsed-path equals run-path guard (T11.120.3). **Not on the verdict path.**
//!
//! A copied driver script derives its repository root from its own location
//! (`dirname $0/..`), so a rehearsal driver copied under `.bench/` can report a
//! root that is `.bench/` while the real run uses the repository root.  Before
//! a plan-only rehearsal or a real spend launch, this module resolves every
//! path (relative, absolute, symlinks and `..`) to a canonical absolute path
//! and refuses unless the rehearsed path and the executed path are identical.
//!
//! The guard is pure native Rust, reads only the named paths, and fails closed
//! with a typed refusal code.

use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.rehearsal-path-guard/1";
pub const TASK: &str = "T11.120.3";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardCode {
    Empty,
    NulByte,
    CanonicaliseFailed,
    NotADirectory,
    NotAFile,
    OutsideRepo,
    ReservedPath,
    RehearsalRunMismatch,
    RootMismatch,
    DriverMismatch,
}

impl GuardCode {
    pub fn as_str(self) -> &'static str {
        match self {
            GuardCode::Empty => "empty-path",
            GuardCode::NulByte => "nul-byte",
            GuardCode::CanonicaliseFailed => "canonicalise-failed",
            GuardCode::NotADirectory => "not-a-directory",
            GuardCode::NotAFile => "not-a-file",
            GuardCode::OutsideRepo => "outside-repository",
            GuardCode::ReservedPath => "reserved-path",
            GuardCode::RehearsalRunMismatch => "rehearsed-run-mismatch",
            GuardCode::RootMismatch => "root-mismatch",
            GuardCode::DriverMismatch => "driver-mismatch",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardRefusal {
    pub code: GuardCode,
    pub field: String,
    pub detail: String,
}

impl GuardRefusal {
    fn new(code: GuardCode, field: impl Into<String>, detail: impl Into<String>) -> Self {
        GuardRefusal {
            code,
            field: field.into(),
            detail: detail.into(),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("ok", Json::Bool(false)),
            ("code", Json::Str(self.code.as_str().to_string())),
            ("field", Json::Str(self.field.clone())),
            ("detail", Json::Str(self.detail.clone())),
        ])
    }
}

impl std::fmt::Display for GuardRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} field={} detail={}",
            self.code.as_str(),
            self.field,
            self.detail
        )
    }
}

/// Resolve `raw` against `base` (relative paths join `base`) with symlink and
/// `..` normalisation.  The leaf need not exist; existing ancestors are
/// canonicalised by `gov_util::realpath_py`.
pub fn resolve_canonical(raw: &Path, base: &Path, field: &str) -> Result<PathBuf, GuardRefusal> {
    let text = raw.to_string_lossy();
    if text.trim().is_empty() {
        return Err(GuardRefusal::new(GuardCode::Empty, field, "path is empty"));
    }
    if text.contains('\0') {
        return Err(GuardRefusal::new(
            GuardCode::NulByte,
            field,
            "path contains a NUL byte",
        ));
    }
    let candidate = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        base.join(raw)
    };
    // realpath_py makes the path absolute, resolves existing symlinks and
    // normalises `.`/`..` lexically for the non-existent tail.
    Ok(gov_util::realpath_py(&candidate))
}

fn repo_relative(repo_canonical: &Path, path_canonical: &Path) -> Option<String> {
    path_canonical
        .strip_prefix(repo_canonical)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
}

fn ensure_inside_repo(
    repo_canonical: &Path,
    path_canonical: &Path,
    field: &str,
) -> Result<String, GuardRefusal> {
    repo_relative(repo_canonical, path_canonical).ok_or_else(|| {
        GuardRefusal::new(
            GuardCode::OutsideRepo,
            field,
            format!(
                "{} is outside repository root {}",
                path_canonical.display(),
                repo_canonical.display()
            ),
        )
    })
}

fn is_reserved_bench_root(rel: &str, field: &str) -> Result<(), GuardRefusal> {
    if rel == ".bench" || rel.starts_with(".bench/") {
        return Err(GuardRefusal::new(
            GuardCode::ReservedPath,
            field,
            format!("{rel} is under .bench (copied-driver root drift)"),
        ));
    }
    Ok(())
}

pub fn assert_same_path(
    rehearsed: &Path,
    executed: &Path,
    base: &Path,
    field: &str,
) -> Result<(PathBuf, PathBuf), GuardRefusal> {
    let rehearsed_c = resolve_canonical(rehearsed, base, &format!("{field}.rehearsed"))?;
    let executed_c = resolve_canonical(executed, base, &format!("{field}.executed"))?;
    if rehearsed_c != executed_c {
        return Err(GuardRefusal::new(
            GuardCode::RehearsalRunMismatch,
            field,
            format!(
                "rehearsed={} executed={}",
                rehearsed_c.display(),
                executed_c.display()
            ),
        ));
    }
    Ok((rehearsed_c, executed_c))
}

#[derive(Debug, Clone)]
pub struct PreflightRequest<'a> {
    pub repo_root: &'a Path,
    pub rehearsed_driver: &'a Path,
    pub executed_driver: &'a Path,
    pub rehearsed_root: &'a Path,
    pub executed_root: &'a Path,
    pub rehearsed_object: Option<&'a Path>,
    pub executed_object: Option<&'a Path>,
    pub rehearsed_query: Option<&'a Path>,
    pub executed_query: Option<&'a Path>,
}

#[derive(Debug, Clone)]
pub struct PreflightReceipt {
    pub schema: String,
    pub task: String,
    pub ok: bool,
    pub repo_root_canonical: String,
    pub driver_canonical: String,
    pub driver_repo_relative: String,
    pub driver_sha256: String,
    pub rehearsed_root_canonical: String,
    pub executed_root_canonical: String,
    pub object_canonical: Option<String>,
    pub query_canonical: Option<String>,
}

impl PreflightReceipt {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("schema", Json::Str(self.schema.clone())),
            ("task", Json::Str(self.task.clone())),
            ("ok", Json::Bool(self.ok)),
            (
                "repo_root_canonical",
                Json::Str(self.repo_root_canonical.clone()),
            ),
            ("driver_canonical", Json::Str(self.driver_canonical.clone())),
            (
                "driver_repo_relative",
                Json::Str(self.driver_repo_relative.clone()),
            ),
            ("driver_sha256", Json::Str(self.driver_sha256.clone())),
            (
                "rehearsed_root_canonical",
                Json::Str(self.rehearsed_root_canonical.clone()),
            ),
            (
                "executed_root_canonical",
                Json::Str(self.executed_root_canonical.clone()),
            ),
            (
                "object_canonical",
                self.object_canonical
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
            (
                "query_canonical",
                self.query_canonical
                    .clone()
                    .map(Json::Str)
                    .unwrap_or(Json::Null),
            ),
        ])
    }
}

/// Resolve and compare the rehearsed and executed driver, root, and optional
/// object/query paths.  Every comparison is on canonical absolute paths.
pub fn preflight(req: &PreflightRequest<'_>) -> Result<PreflightReceipt, GuardRefusal> {
    let repo_canonical = resolve_canonical(req.repo_root, Path::new("."), "repo_root")?;
    if !repo_canonical.is_dir() {
        return Err(GuardRefusal::new(
            GuardCode::NotADirectory,
            "repo_root",
            repo_canonical.display().to_string(),
        ));
    }
    let reheared_root_c = resolve_canonical(req.rehearsed_root, &repo_canonical, "rehearsed_root")?;
    let executed_root_c = resolve_canonical(req.executed_root, &repo_canonical, "executed_root")?;
    let executed_rel = ensure_inside_repo(&repo_canonical, &executed_root_c, "executed_root")?;
    ensure_inside_repo(&repo_canonical, &reheared_root_c, "rehearsed_root")?;
    is_reserved_bench_root(&executed_rel, "executed_root")?;
    if reheared_root_c != executed_root_c {
        return Err(GuardRefusal::new(
            GuardCode::RootMismatch,
            "root",
            format!(
                "rehearsed={} executed={}",
                reheared_root_c.display(),
                executed_root_c.display()
            ),
        ));
    }
    if executed_root_c != repo_canonical {
        return Err(GuardRefusal::new(
            GuardCode::RootMismatch,
            "root",
            format!(
                "resolved root {} != repository root {}",
                executed_root_c.display(),
                repo_canonical.display()
            ),
        ));
    }

    let (_, executed_driver_c) = assert_same_path(
        req.rehearsed_driver,
        req.executed_driver,
        &repo_canonical,
        "driver",
    )?;
    let driver_rel = ensure_inside_repo(&repo_canonical, &executed_driver_c, "driver")?;
    is_reserved_bench_root(&driver_rel, "driver")?;
    if driver_rel != "tools/sealed_jail.sh" {
        return Err(GuardRefusal::new(
            GuardCode::DriverMismatch,
            "driver",
            format!("expected tools/sealed_jail.sh, resolved {driver_rel}"),
        ));
    }
    if !executed_driver_c.is_file() {
        return Err(GuardRefusal::new(
            GuardCode::NotAFile,
            "driver",
            executed_driver_c.display().to_string(),
        ));
    }

    let mut object_canonical = None;
    match (req.rehearsed_object, req.executed_object) {
        (Some(a), Some(b)) => {
            let (_, c) = assert_same_path(a, b, &repo_canonical, "object")?;
            ensure_inside_repo(&repo_canonical, &c, "object")?;
            if !c.is_file() {
                return Err(GuardRefusal::new(
                    GuardCode::NotAFile,
                    "object",
                    c.display().to_string(),
                ));
            }
            object_canonical = Some(c.to_string_lossy().into_owned());
        }
        (None, None) => {}
        _ => {
            return Err(GuardRefusal::new(
                GuardCode::RehearsalRunMismatch,
                "object",
                "one of rehearsed_object/executed_object is missing",
            ));
        }
    }
    let mut query_canonical = None;
    match (req.rehearsed_query, req.executed_query) {
        (Some(a), Some(b)) => {
            let (_, c) = assert_same_path(a, b, &repo_canonical, "query")?;
            ensure_inside_repo(&repo_canonical, &c, "query")?;
            if !c.is_file() {
                return Err(GuardRefusal::new(
                    GuardCode::NotAFile,
                    "query",
                    c.display().to_string(),
                ));
            }
            query_canonical = Some(c.to_string_lossy().into_owned());
        }
        (None, None) => {}
        _ => {
            return Err(GuardRefusal::new(
                GuardCode::RehearsalRunMismatch,
                "query",
                "one of rehearsed_query/executed_query is missing",
            ));
        }
    }
    let driver_sha256 = sha256::hex_file(&executed_driver_c).unwrap_or_default();
    Ok(PreflightReceipt {
        schema: SCHEMA.to_string(),
        task: TASK.to_string(),
        ok: true,
        repo_root_canonical: repo_canonical.to_string_lossy().into_owned(),
        driver_canonical: executed_driver_c.to_string_lossy().into_owned(),
        driver_repo_relative: driver_rel,
        driver_sha256,
        rehearsed_root_canonical: reheared_root_c.to_string_lossy().into_owned(),
        executed_root_canonical: executed_root_c.to_string_lossy().into_owned(),
        object_canonical,
        query_canonical,
    })
}

/// Convenience preflight for the plan-only spend gate: the rehearsed and
/// executed driver are both expected at `<repo>/tools/sealed_jail.sh` with root
/// `<repo>`.
pub fn preflight_plan_only(
    repo_root: &Path,
    executed_driver: &Path,
    object: Option<&Path>,
    query: Option<&Path>,
) -> Result<PreflightReceipt, GuardRefusal> {
    let expected = repo_root.join("tools/sealed_jail.sh");
    preflight(&PreflightRequest {
        repo_root,
        rehearsed_driver: &expected,
        executed_driver,
        rehearsed_root: repo_root,
        executed_root: repo_root,
        rehearsed_object: object,
        executed_object: object,
        rehearsed_query: query,
        executed_query: query,
    })
}

fn usage() -> &'static str {
    "usage: rehearsal_path_guard --root DIR --rehearsed PATH --executed PATH \
     [--rehearsed-root PATH] [--executed-root PATH] \
     [--rehearsed-object PATH] [--executed-object PATH] \
     [--rehearsed-query PATH] [--executed-query PATH] [--json]"
}

fn take_value(argv: &[String], i: &mut usize, flag: &str) -> Option<String> {
    *i += 1;
    match argv.get(*i) {
        Some(v) => Some(v.clone()),
        None => {
            eprintln!("rehearsal_path_guard: {flag} needs a value");
            None
        }
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut rehearsed: Option<PathBuf> = None;
    let mut executed: Option<PathBuf> = None;
    let mut rehearsed_root: Option<PathBuf> = None;
    let mut executed_root: Option<PathBuf> = None;
    let mut rehearsed_object: Option<PathBuf> = None;
    let mut executed_object: Option<PathBuf> = None;
    let mut rehearsed_query: Option<PathBuf> = None;
    let mut executed_query: Option<PathBuf> = None;
    let mut as_json = false;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        match arg {
            "--root" => match take_value(argv, &mut i, "--root") {
                Some(v) => root = PathBuf::from(v),
                None => return 2,
            },
            "--rehearsed" => match take_value(argv, &mut i, "--rehearsed") {
                Some(v) => rehearsed = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--executed" => match take_value(argv, &mut i, "--executed") {
                Some(v) => executed = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--rehearsed-root" => match take_value(argv, &mut i, "--rehearsed-root") {
                Some(v) => rehearsed_root = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--executed-root" => match take_value(argv, &mut i, "--executed-root") {
                Some(v) => executed_root = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--rehearsed-object" => match take_value(argv, &mut i, "--rehearsed-object") {
                Some(v) => rehearsed_object = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--executed-object" => match take_value(argv, &mut i, "--executed-object") {
                Some(v) => executed_object = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--rehearsed-query" => match take_value(argv, &mut i, "--rehearsed-query") {
                Some(v) => rehearsed_query = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--executed-query" => match take_value(argv, &mut i, "--executed-query") {
                Some(v) => executed_query = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("{}", usage());
                return 0;
            }
            other => {
                eprintln!("rehearsal_path_guard: unknown argument {other}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(rehearsed) = rehearsed else {
        eprintln!("rehearsal_path_guard: --rehearsed is required\n{}", usage());
        return 2;
    };
    let Some(executed) = executed else {
        eprintln!("rehearsal_path_guard: --executed is required\n{}", usage());
        return 2;
    };
    let root = root.clone();
    let rroot = rehearsed_root.unwrap_or_else(|| root.clone());
    let eroot = executed_root.unwrap_or_else(|| root.clone());
    let request = PreflightRequest {
        repo_root: &root,
        rehearsed_driver: &rehearsed,
        executed_driver: &executed,
        rehearsed_root: &rroot,
        executed_root: &eroot,
        rehearsed_object: rehearsed_object.as_deref(),
        executed_object: executed_object.as_deref(),
        rehearsed_query: rehearsed_query.as_deref(),
        executed_query: executed_query.as_deref(),
    };
    match preflight(&request) {
        Ok(receipt) => {
            if as_json {
                println!("{}", json::encode_pretty(&receipt.to_json(), 2));
            } else {
                println!(
                    "PATH_GUARD OK repo={} driver={} root={} sha256={}",
                    receipt.repo_root_canonical,
                    receipt.driver_repo_relative,
                    receipt.executed_root_canonical,
                    receipt.driver_sha256
                );
            }
            0
        }
        Err(refusal) => {
            if as_json {
                println!("{}", json::encode_pretty(&refusal.to_json(), 2));
            } else {
                eprintln!("rehearsal_path_guard: REFUSED {}", refusal);
            }
            2
        }
    }
}
