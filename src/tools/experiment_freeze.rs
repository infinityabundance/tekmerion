//! Shared freeze verification/migration helpers for the XCII.533 / XCII.534 /
//! XCII.548 / XCII.555 pre-run freeze scripts (T11.131.7f).

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::experiment_identity::{self as identity, IdentitySpec};
use crate::tools::py_json::{self, ParseOptions, J};

pub const MIRROR_KEYS: &[&str] = &[
    "emitter_sha256",
    "pass_close_sha256",
    "git_revision",
    "src_tree_sha256",
    "src_clean",
    "seeds",
    "population_manifest_sha256",
];

pub fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn write_pretty(path: &Path, value: &J) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let text = format!("{}\n", value.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn default_path(repo: &Path, default_rel: &str, explicit: Option<&str>) -> PathBuf {
    match explicit {
        Some(value) => {
            let path = Path::new(value);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                repo.join(path)
            }
        }
        None => repo.join(default_rel),
    }
}

pub fn compute_identity(spec: &IdentitySpec, repo: &Path) -> Result<J, String> {
    identity::build_identity(spec, repo, None, None, None, None).map_err(|e| e.0)
}

pub fn compute_freeze(spec: &IdentitySpec, repo: &Path) -> Result<J, String> {
    let id = compute_identity(spec, repo)?;
    identity::freeze_record(spec, &id).map_err(|e| e.0)
}

pub fn write_freeze(spec: &IdentitySpec, path: &Path, repo: &Path) -> Result<J, String> {
    let data = compute_freeze(spec, repo)?;
    write_pretty(path, &data)?;
    Ok(data)
}

pub fn load_freeze(path: &Path) -> Result<J, String> {
    if !path.is_file() {
        return Err(format!(
            "freeze file missing: {}; run 'freeze_run.py --write' first",
            path.display()
        ));
    }
    read_json(path)
}

/// Single-phase freeze check shared by XCII.533/534/548/555.
pub fn check_single_identity(
    frozen: &J,
    path: &Path,
    spec: &IdentitySpec,
    repo: &Path,
    live_override: Option<&J>,
    missing_identity_suffix: bool,
) -> Result<(), String> {
    let recorded = match frozen.get("identity") {
        Some(J::Obj(_)) => frozen.get("identity").cloned().unwrap_or(J::Null),
        _ => {
            return Err(if missing_identity_suffix {
                format!(
                    "freeze has no identity block: {}; run 'freeze_run.py --write'",
                    path.display()
                )
            } else {
                format!("freeze has no identity block: {}", path.display())
            })
        }
    };
    let expected = identity::experiment_id(&recorded).map_err(|e| e.0)?;
    let actual = frozen.get("experiment_id");
    let matches = actual
        .and_then(J::as_str)
        .map(|s| s == expected)
        .unwrap_or(false);
    if !matches {
        let actual_text = actual.map(J::py_str).unwrap_or_else(|| "None".to_string());
        return Err(format!(
            "experiment_id {actual_text} does not hash its identity ({expected})"
        ));
    }
    for key in MIRROR_KEYS {
        if let Some(value) = frozen.get(key) {
            let recorded_value = recorded.get(key).cloned().unwrap_or(J::Null);
            if !identity::py_eq(value, &recorded_value) {
                return Err(format!(
                    "freeze {key} does not match identity.{key} (frozen={} identity={})",
                    value.py_repr(),
                    identity::py_repr_of_opt(recorded.get(key))
                ));
            }
        }
    }
    let live = match live_override {
        Some(value) => value.clone(),
        None => compute_identity(spec, repo)?,
    };
    let changed = identity::diff_identity(&recorded, &live);
    if !changed.is_empty() {
        let detail = changed
            .iter()
            .map(|diff| {
                format!(
                    "{} frozen={} live={}",
                    diff.key,
                    diff.frozen.py_repr(),
                    diff.live.py_repr()
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("freeze mismatch: {detail}"));
    }
    Ok(())
}

pub fn spec_seeds_json(spec: &IdentitySpec) -> J {
    J::obj(spec.seeds.clone())
}

/// Legacy digest-only freeze migration shared by XCII.533/534/548.
pub fn migrate(
    spec: &IdentitySpec,
    legacy_path: &Path,
    path: &Path,
    repo: &Path,
) -> Result<J, String> {
    let legacy = read_json(legacy_path)?;
    let revision = legacy
        .get("git_revision")
        .and_then(J::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or(identity::git_revision(repo).map_err(|e| e.0)?);
    let seeds = match legacy.get("seeds") {
        Some(J::Obj(members)) if !members.is_empty() => J::obj(members.clone()),
        _ => spec_seeds_json(spec),
    };
    let recorded_population = legacy
        .get("population_manifest_sha256")
        .filter(|v| !matches!(v, J::Null));
    let emitter_override = legacy.get("emitter_sha256").and_then(J::as_str);
    let pass_override = legacy.get("pass_close_sha256").and_then(J::as_str);
    let identity_value = identity::build_identity(
        spec,
        repo,
        Some(&revision),
        emitter_override,
        pass_override,
        Some(&seeds),
    )
    .map_err(|e| e.0)?;
    if let Some(recorded) = recorded_population {
        let live = identity_value
            .get("population_manifest_sha256")
            .cloned()
            .unwrap_or(J::Null);
        if !identity::py_eq(recorded, &live) {
            return Err(format!(
                "legacy population_manifest_sha256 does not match the live file (legacy={} live={})",
                recorded.py_str(),
                live.py_str()
            ));
        }
    }
    let data = identity::freeze_record(spec, &identity_value).map_err(|e| e.0)?;
    write_pretty(path, &data)?;
    Ok(data)
}

/// Python `dict` repr for an optional JSON value (`None` when absent).
pub fn option_repr(value: Option<&J>) -> String {
    value.map(J::py_repr).unwrap_or_else(|| "None".to_string())
}

/// Python `str()` for an optional JSON value (`None` when absent).
pub fn option_str(value: Option<&J>) -> String {
    value.map(J::py_str).unwrap_or_else(|| "None".to_string())
}

fn arg_path(root: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn clean_and_check(spec: &IdentitySpec, path: &Path, repo: &Path) -> Result<J, String> {
    crate::tools::experiment_identity::require_clean_src(repo).map_err(|e| e.0)?;
    let frozen = load_freeze(path)?;
    check_single_identity(&frozen, path, spec, repo, None, true)?;
    Ok(frozen)
}

/// CLI shared by `xcii534/freeze_run.py` and `xcii548/freeze_run.py`.
pub fn run_standard_freeze_cli(
    spec: &IdentitySpec,
    default_freeze: &str,
    argv: &[String],
    root: &Path,
) -> i32 {
    let mut write = false;
    let mut check = false;
    let mut migrate_legacy: Option<String> = None;
    let mut stamp_manifest: Option<String> = None;
    let mut file: Option<String> = None;
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => {
                (name.to_string(), Some(value.to_string()))
            }
            _ => (arg.clone(), None),
        };
        let value_of = |i: &mut usize| -> Result<String, String> {
            match inline.clone() {
                Some(value) => Ok(value),
                None => {
                    *i += 1;
                    if *i >= argv.len() {
                        Err(format!("argument {name}: expected one argument"))
                    } else {
                        Ok(argv[*i].clone())
                    }
                }
            }
        };
        match name.as_str() {
            "--write" => write = true,
            "--check" => check = true,
            "--migrate" => match value_of(&mut i) {
                Ok(value) => migrate_legacy = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "--stamp-manifest" => match value_of(&mut i) {
                Ok(value) => stamp_manifest = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "--file" => match value_of(&mut i) {
                Ok(value) => file = Some(value),
                Err(error) => {
                    eprintln!("freeze_run.py: error: {error}");
                    return 2;
                }
            },
            "-h" | "--help" => {
                println!("usage: freeze_run.py [-h] (--write | --check | --migrate OLD | --stamp-manifest MANIFEST) [--file FILE]");
                return 0;
            }
            other => {
                eprintln!("freeze_run.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let modes = usize::from(write)
        + usize::from(check)
        + usize::from(migrate_legacy.is_some())
        + usize::from(stamp_manifest.is_some());
    if modes == 0 {
        eprintln!("freeze_run.py: error: one of the arguments --write --check --migrate --stamp-manifest is required");
        return 2;
    }
    if modes > 1 {
        eprintln!("freeze_run.py: error: the arguments --write --check --migrate --stamp-manifest are mutually exclusive");
        return 2;
    }
    let path = default_path(root, default_freeze, file.as_deref());
    if let Some(manifest_arg) = stamp_manifest {
        let manifest_path = arg_path(root, &manifest_arg);
        return match crate::tools::experiment_identity::stamp_manifest(&manifest_path, &path, root)
        {
            Ok(data) => {
                let experiment_id = option_str(data.get("experiment_id"));
                let rows = data
                    .get("variants")
                    .and_then(J::as_arr)
                    .map(|items| items.len())
                    .unwrap_or(0);
                println!(
                    "stamped manifest: {manifest_arg} experiment_id= {experiment_id} rows= {rows}"
                );
                0
            }
            Err(error) => {
                eprintln!("{}", error.0);
                1
            }
        };
    }
    if let Some(legacy_arg) = migrate_legacy {
        let legacy_path = arg_path(root, &legacy_arg);
        return match migrate(spec, &legacy_path, &path, root) {
            Ok(data) => {
                let id = option_str(data.get("experiment_id"));
                let payload = J::obj(vec![("experiment_id", J::str(id))]);
                println!("migrated freeze: {}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    if write {
        return match write_freeze(spec, &path, root) {
            Ok(data) => {
                let id = option_str(data.get("experiment_id"));
                let payload = J::obj(vec![("experiment_id", J::str(id))]);
                println!("wrote freeze: {}", payload.dumps_default(true));
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        };
    }
    match clean_and_check(spec, &path, root) {
        Ok(frozen) => {
            let id = option_str(frozen.get("experiment_id"));
            println!("freeze matches experiment_id={id}");
            0
        }
        Err(error) => {
            eprintln!("freeze check FAILED: {error}");
            1
        }
    }
}
