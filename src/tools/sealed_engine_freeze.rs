//! Native port of `tools/freeze_sealed_engine.py` (T11.131.6b).
//! **Not on the verdict path.**

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const MANIFEST_PREFIX: &str = "4437f90f";
pub const KERNEL_SCRIPTS: [&str; 6] = [
    "tools/madd_prelude_check.ml",
    "tools/madd_prelude_x86_check.ml",
    "tools/muladd_check.ml",
    "tools/montredc_check.ml",
    "tools/mul_forms_check.ml",
    "tools/telescope_check.ml",
];
pub const HOL_ENTRY: &str = ".bench/hol-light-stamp3/hol.sh";
pub const HOL_LIB: &str = ".bench/hol-light-stamp3/hol_lib.cmxa";
pub const HOL_GLOBS: [&str; 4] = [
    ".bench/xcii34/gen/x25_prelude_*.cmx",
    ".bench/xcii34/gen/x25_prelude_*.cmi",
    ".bench/xcii34/gen/x25_prelude_*.o",
    ".bench/xcii34/gen/x25_defs.*",
];
pub const ENGINE: [&str; 2] = ["emit", "emit_x86"];

fn record(root: &Path, relpath: &str) -> PValue {
    let path = root.join(relpath);
    if path.is_file() {
        if let Ok(data) = fs::read(&path) {
            return PValue::obj(vec![
                ("path", PValue::str(relpath)),
                ("present", PValue::Bool(true)),
                ("bytes", PValue::int(data.len() as i64)),
                ("sha256", PValue::str(sha256::hex(&data))),
            ]);
        }
    }
    PValue::obj(vec![
        ("path", PValue::str(relpath)),
        ("present", PValue::Bool(false)),
        ("bytes", PValue::Null),
        ("sha256", PValue::Null),
    ])
}

fn pick_engine(root: &Path, name: &str) -> Result<(String, String), String> {
    for profile in ["release", "debug"] {
        let candidate = format!("target/{profile}/{name}");
        if root.join(&candidate).is_file() {
            return Ok((profile.to_string(), candidate));
        }
    }
    Err(format!(
        "freeze_sealed_engine: no engine binary '{name}' under target/release or target/debug; build it once with cargo build --release (capped) and re-run"
    ))
}

fn unquote(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn last_equals_value(text: &str) -> String {
    text.split_once("= ")
        .map(|(_, v)| v)
        .unwrap_or("")
        .to_string()
}

fn cargo_packages(root: &Path) -> Result<Vec<(String, String)>, String> {
    let text = read_text(&root.join("Cargo.lock"))?;
    let mut packages: Vec<(String, String)> = Vec::new();
    let mut current: Option<(Option<String>, Option<String>)> = None;
    let mut flush = |current: &mut Option<(Option<String>, Option<String>)>,
                     packages: &mut Vec<(String, String)>| {
        if let Some((Some(name), Some(version))) = current.take() {
            packages.push((name, version));
        }
    };
    for raw in crate::tools::gov_util::splitlines_py(&text) {
        let line = raw.trim();
        if line == "[[package]]" {
            flush(&mut current, &mut packages);
            current = Some((None, None));
        } else if line.starts_with('[') && line.ends_with(']') {
            flush(&mut current, &mut packages);
        } else if let Some((name, version)) = current.as_mut() {
            if line.starts_with("name = ") {
                *name = Some(unquote(&last_equals_value(line)));
            } else if line.starts_with("version = ") {
                *version = Some(unquote(&last_equals_value(line)));
            }
        }
    }
    flush(&mut current, &mut packages);
    packages.sort();
    Ok(packages)
}

fn run_version(root: &Path, argv: &[String]) -> Option<String> {
    let options = SubprocessOptions {
        cwd: Some(root.to_path_buf()),
        timeout_ms: Some(60_000),
        ..SubprocessOptions::default()
    };
    let output = subprocess::run(argv, &options).ok()?;
    if output.exit_code != Some(0) {
        return None;
    }
    let stdout = output.stdout_lossy();
    let stderr = output.stderr_lossy();
    let text = if !stdout.trim().is_empty() {
        stdout.trim().to_string()
    } else {
        stderr.trim().to_string()
    };
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn toolchain(root: &Path) -> PValue {
    let rustc = run_version(root, &["rustc".to_string(), "--version".to_string()]);
    let ocaml_path = root.join(".bench/hol-light-stamp3/_opam/bin/ocamlc");
    let (ocaml, ocaml_source) = if ocaml_path.is_file() {
        (
            run_version(
                root,
                &[
                    ocaml_path.to_string_lossy().into_owned(),
                    "-version".to_string(),
                ],
            ),
            ".bench/hol-light-stamp3/_opam/bin/ocamlc".to_string(),
        )
    } else {
        (
            run_version(root, &["ocamlc".to_string(), "-version".to_string()]),
            "ocamlc (PATH)".to_string(),
        )
    };
    let opt = |value: Option<String>| value.map(PValue::str).unwrap_or(PValue::Null);
    PValue::obj(vec![
        ("rustc", opt(rustc)),
        ("ocaml", opt(ocaml)),
        ("ocaml_source", PValue::str(ocaml_source)),
    ])
}

fn glob_files(root: &Path, pattern: &str) -> Vec<PathBuf> {
    let (dir_part, file_pattern) = match pattern.rsplit_once('/') {
        Some((d, f)) => (d, f),
        None => ("", pattern),
    };
    let dir = if dir_part.is_empty() {
        root.to_path_buf()
    } else {
        root.join(dir_part)
    };
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some((prefix, suffix)) = file_pattern.split_once('*') {
        if let Ok(read) = fs::read_dir(&dir) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with(prefix) && name.ends_with(suffix) {
                    let path = entry.path();
                    if path.is_file() {
                        out.push(path);
                    }
                }
            }
        }
    } else {
        let path = dir.join(file_pattern);
        if path.is_file() {
            out.push(path);
        }
    }
    out
}

fn hol_library(root: &Path) -> Vec<PValue> {
    let mut paths: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    paths.insert(HOL_LIB.to_string());
    for pattern in HOL_GLOBS {
        for path in glob_files(root, pattern) {
            let rel = path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"));
            paths.insert(rel);
        }
    }
    paths.iter().map(|p| record(root, p)).collect()
}

fn manifest_digest(root: &Path) -> Result<(String, String), String> {
    let manifest = root.join("research/sealed/targets.json");
    if !manifest.is_file() {
        return Err(format!(
            "freeze_sealed_engine: missing manifest {}",
            manifest.display()
        ));
    }
    let text = read_text(&manifest)?;
    let digest = sha256::hex(text.as_bytes());
    if !digest.starts_with(MANIFEST_PREFIX) {
        return Err(format!(
            "freeze_sealed_engine: targets.json digest {digest} does not carry the frozen prefix {MANIFEST_PREFIX}"
        ));
    }
    let prefix = digest[..MANIFEST_PREFIX.len()].to_string();
    Ok((digest, prefix))
}

fn build_document(root: &Path) -> Result<PValue, String> {
    let (digest, prefix) = manifest_digest(root)?;
    let mut binaries: Vec<PValue> = Vec::new();
    let mut profiles: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for name in ENGINE {
        let (profile, path) = pick_engine(root, name)?;
        profiles.insert(profile.clone());
        let mut entry = record(root, &path);
        entry.set("name", PValue::str(name));
        entry.set("profile", PValue::str(profile));
        binaries.push(entry);
    }
    binaries.sort_by(|a, b| {
        a.get_str("path")
            .unwrap_or("")
            .cmp(b.get_str("path").unwrap_or(""))
    });
    let closure = cargo_packages(root)?;
    let dependency_closure: Vec<PValue> = closure
        .iter()
        .map(|(name, version)| {
            PValue::obj(vec![
                ("name", PValue::str(name.clone())),
                ("version", PValue::str(version.clone())),
            ])
        })
        .collect();
    let mut kernel_paths: Vec<&str> = KERNEL_SCRIPTS.to_vec();
    kernel_paths.sort_unstable();
    let kernel: Vec<PValue> = kernel_paths.iter().map(|p| record(root, p)).collect();
    let hol = PValue::obj(vec![
        ("entry_point", record(root, HOL_ENTRY)),
        ("library", PValue::Arr(hol_library(root))),
    ]);
    let engine_profile = if profiles.len() == 1 {
        profiles.iter().next().cloned().unwrap_or_default()
    } else {
        format!(
            "mixed ({})",
            profiles.clone().into_iter().collect::<Vec<_>>().join(", ")
        )
    };
    let dependency_count = closure.len() as i64;
    Ok(PValue::obj(vec![
        ("schema", PValue::str("sealed-engine-freeze/v1")),
        (
            "generated_by",
            PValue::str("tools/freeze_sealed_engine.py"),
        ),
        ("manifest_sha256", PValue::str(digest)),
        ("manifest_sha256_prefix", PValue::str(prefix)),
        ("engine_profile", PValue::str(engine_profile)),
        ("engine_binaries", PValue::Arr(binaries)),
        ("cargo_lock", record(root, "Cargo.lock")),
        ("dependency_closure", PValue::Arr(dependency_closure)),
        ("dependency_count", PValue::int(dependency_count)),
        ("kernel_library", PValue::Arr(kernel)),
        ("hol", hol),
        ("toolchain", toolchain(root)),
        ("egress", PValue::str("unverified")),
        (
            "note",
            PValue::str(
                "This file pins the permitted engine, library, kernel scripts and dependency closure. Egress of these bytes off the host is not verified here.",
            ),
        ),
    ]))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut out = root.join("research/sealed/frozen.json");
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("freeze_sealed_engine: error: --out requires a value");
                    return 2;
                }
                out = PathBuf::from(&argv[i]);
            }
            "-h" | "--help" => {
                println!("usage: freeze_sealed_engine [-h] [--out OUT]");
                return 0;
            }
            other => {
                eprintln!("freeze_sealed_engine: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let document = match build_document(&root) {
        Ok(doc) => doc,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let text = json_indent2_sorted(&document);
    if let Err(error) = write_text(&out, &text) {
        eprintln!("{error}");
        return 1;
    }
    let binaries = document
        .get("engine_binaries")
        .and_then(PValue::as_arr)
        .map(|rows| {
            rows.iter()
                .map(|entry| {
                    format!(
                        "{}@{}",
                        entry.get_str("name").unwrap_or(""),
                        entry.get_str("profile").unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let dependencies = document.get_i64("dependency_count").unwrap_or(0);
    let ocaml = document
        .get("toolchain")
        .and_then(|t| t.get("ocaml"))
        .and_then(PValue::as_str)
        .map(|s| s.to_string())
        .unwrap_or_else(|| "None".to_string());
    println!(
        "freeze_sealed_engine: wrote {} (engine={}, dependencies={}, ocaml={})",
        out.display(),
        binaries,
        dependencies,
        ocaml
    );
    0
}
