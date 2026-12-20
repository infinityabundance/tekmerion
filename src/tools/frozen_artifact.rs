//! Native port of `tools/frozen_artifact.py` (T11.131.6b).
//! XZ compression/decompression uses the system `xz` utility (no Python
//! runtime). **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const SHA_DIR: &str = "sha256";
pub const EXTENSION: &str = ".xz";
pub const DEFAULT_BUDGET_MB: f64 = 20.0;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn is_hex64(value: Option<&PValue>) -> bool {
    match value.and_then(PValue::as_str) {
        Some(text) => {
            text.len() == 64
                && text
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        }
        None => false,
    }
}

fn is_hex64_str(value: &str) -> bool {
    value.len() == 64
        && value
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn rel(root: &Path, path: &str) -> String {
    let raw = Path::new(path);
    let absolute = if raw.is_absolute() {
        crate::tools::gov_util::normpath(raw)
    } else {
        crate::tools::gov_util::normpath(&std::env::current_dir().unwrap_or_default().join(raw))
    };
    let root_norm = crate::tools::gov_util::normpath(root);
    match absolute.strip_prefix(&root_norm) {
        Ok(rest) => {
            let s = rest.to_string_lossy().replace('\\', "/");
            if s.is_empty() {
                ".".to_string()
            } else {
                s
            }
        }
        Err(_) => absolute.to_string_lossy().into_owned(),
    }
}

fn resolve(root: &Path, path: &str) -> PathBuf {
    let p = PathBuf::from(path);
    if p.is_absolute() {
        p
    } else {
        root.join(p)
    }
}

fn artifact_path(store: &str, digest: &str) -> String {
    Path::new(store)
        .join(SHA_DIR)
        .join(format!("{digest}{EXTENSION}"))
        .to_string_lossy()
        .into_owned()
}

fn load_manifest(path: &str) -> Result<PValue, String> {
    read_json_pv(Path::new(path))
}

fn engine_artifacts(manifest: &PValue) -> Vec<PValue> {
    let mut entries: Vec<PValue> = Vec::new();
    if let Some(items) = manifest.get("engine_binaries").and_then(PValue::as_arr) {
        for item in items {
            if !matches!(item, PValue::Obj(_)) {
                continue;
            }
            entries.push(PValue::obj(vec![
                ("name", item.get("name").cloned().unwrap_or(PValue::Null)),
                ("path", item.get("path").cloned().unwrap_or(PValue::Null)),
                (
                    "sha256",
                    item.get("sha256").cloned().unwrap_or(PValue::Null),
                ),
                ("bytes", item.get("bytes").cloned().unwrap_or(PValue::Null)),
                (
                    "present",
                    PValue::Bool(
                        item.get("present")
                            .and_then(PValue::as_bool)
                            .unwrap_or(false),
                    ),
                ),
            ]));
        }
    }
    entries.sort_by(|a, b| py_str(a.get("name")).cmp(&py_str(b.get("name"))));
    entries
}

fn py_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".into(),
        Some(PValue::Bool(true)) => "True".into(),
        Some(PValue::Bool(false)) => "False".into(),
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| py_repr(v))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", crate::tools::gov_util::py_repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn py_repr(value: &PValue) -> String {
    match value {
        PValue::Str(s) => crate::tools::gov_util::py_repr(s),
        other => py_str(Some(other)),
    }
}

fn run_xz(args: &[&str], input: &[u8]) -> Result<Vec<u8>, String> {
    let mut child = Command::new("xz")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("xz not found: {e}"))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "xz stdin unavailable".to_string())?;
    let data = input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });
    let output = child
        .wait_with_output()
        .map_err(|e| format!("xz wait failed: {e}"))?;
    let _ = writer.join();
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(output.stdout)
}

fn compress(data: &[u8]) -> Result<Vec<u8>, String> {
    run_xz(&["-9", "-c"], data)
}

fn decompress(blob: &[u8]) -> Result<Vec<u8>, String> {
    run_xz(&["-d", "-c"], blob)
}

fn store_size(store: &str) -> i64 {
    let directory = Path::new(store).join(SHA_DIR);
    let Ok(read) = fs::read_dir(&directory) else {
        return 0;
    };
    let mut total = 0i64;
    for entry in read.flatten() {
        let path = entry.path();
        if path
            .file_name()
            .map(|n| n.to_string_lossy().ends_with(EXTENSION))
            .unwrap_or(false)
        {
            if let Ok(meta) = fs::metadata(&path) {
                total += meta.len() as i64;
            }
        }
    }
    total
}

fn write_atomic(path: &str, data: &[u8], mode: Option<u32>) -> Result<(), String> {
    let target = Path::new(path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create dir: {e}"))?;
    }
    let directory = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let temporary = directory.join(format!(
        ".tmp-{}-{}{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::SeqCst),
        EXTENSION
    ));
    fs::write(&temporary, data).map_err(|e| format!("cannot write temp: {e}"))?;
    if let Some(mode) = mode {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&temporary, fs::Permissions::from_mode(mode));
        }
        #[cfg(not(unix))]
        let _ = mode;
    }
    fs::rename(&temporary, target).map_err(|e| format!("cannot replace target: {e}"))?;
    Ok(())
}

fn entry_name(entry: &PValue) -> String {
    py_str(entry.get("name"))
}

fn entry_path(entry: &PValue) -> String {
    match entry.get("path") {
        Some(PValue::Str(s)) => s.clone(),
        Some(PValue::Null) | None => String::new(),
        other => py_str(other),
    }
}

fn entry_digest(entry: &PValue) -> Option<String> {
    entry
        .get("sha256")
        .and_then(PValue::as_str)
        .map(|s| s.to_string())
}

fn entry_present(entry: &PValue) -> bool {
    entry.get("present").and_then(PValue::as_bool) == Some(true)
}

fn do_store(root: &Path, manifest_path: &str, store: &str, budget_mb: f64) -> i32 {
    let manifest = match load_manifest(manifest_path) {
        Ok(m) => m,
        Err(error) => {
            eprintln!("frozen_artifact: {error}");
            return 1;
        }
    };
    let entries = engine_artifacts(&manifest);
    if entries.is_empty() {
        eprintln!("store: descriptor names no engine_binaries");
        return 2;
    }
    let mut planned: Vec<(PValue, Vec<u8>, String)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for entry in &entries {
        let name = entry_name(entry);
        if !entry_present(entry) {
            errors.push(format!("{name}: descriptor marks it absent"));
            continue;
        }
        let digest_opt = entry_digest(entry);
        if !is_hex64(entry.get("sha256")) {
            errors.push(format!("{name}: descriptor digest is not 64-hex"));
            continue;
        }
        let digest = digest_opt.unwrap();
        let source = resolve(root, &entry_path(entry));
        if source.is_file() {
            let data = match fs::read(&source) {
                Ok(d) => d,
                Err(error) => {
                    errors.push(format!("{name}: source unreadable: {error}"));
                    continue;
                }
            };
            let live = sha256::hex(&data);
            if live != digest {
                errors.push(format!(
                    "{name}: source {} hashes to {live}, descriptor says {digest}; refusing to store the wrong bytes",
                    rel(root, &source.to_string_lossy())
                ));
                continue;
            }
            planned.push((entry.clone(), data, digest));
        } else {
            let stored = artifact_path(store, &digest);
            if Path::new(&stored).is_file() {
                let blob = fs::read(&stored).unwrap_or_default();
                let data = decompress(&blob).unwrap_or_default();
                if sha256::hex(&data) != digest {
                    errors.push(format!(
                        "{name}: existing store file {} is corrupt",
                        rel(root, &stored)
                    ));
                }
            } else {
                errors.push(format!(
                    "{name}: source {} is missing and no stored artifact for {digest} exists",
                    rel(root, &source.to_string_lossy())
                ));
            }
        }
    }
    if !errors.is_empty() {
        for message in errors {
            eprintln!("store: {message}");
        }
        return 1;
    }
    let mut compressed: Vec<(PValue, Vec<u8>, String, Vec<u8>)> = Vec::new();
    for (entry, data, digest) in planned {
        match compress(&data) {
            Ok(blob) => compressed.push((entry, data, digest, blob)),
            Err(error) => {
                eprintln!("store: compression failed: {error}");
                return 1;
            }
        }
    }
    let all_size: usize = compressed.iter().map(|(_, _, _, blob)| blob.len()).sum();
    let budget_bytes = (budget_mb * 1024.0 * 1024.0) as i64;
    let mut selected = compressed.clone();
    let mut skipped: Vec<(PValue, usize)> = Vec::new();
    if all_size as i64 > budget_bytes {
        let priority: Vec<_> = compressed
            .iter()
            .filter(|item| entry_name(&item.0) == "emit_x86")
            .cloned()
            .collect();
        let fallback_size: usize = priority.iter().map(|item| item.3.len()).sum();
        if priority.is_empty() || fallback_size as i64 > budget_bytes {
            eprintln!(
                "store: compressed size {all_size} B exceeds the {:.1} MB budget and no smaller run-critical subset fits",
                budget_mb
            );
            return 1;
        }
        let chosen: BTreeSet<String> = priority.iter().map(|item| entry_name(&item.0)).collect();
        skipped = compressed
            .iter()
            .filter(|item| !chosen.contains(&entry_name(&item.0)))
            .map(|item| (item.0.clone(), item.3.len()))
            .collect();
        selected = priority;
    }
    for (entry, data, digest, blob) in &selected {
        let target = artifact_path(store, digest);
        if Path::new(&target).is_file() {
            let existing_blob = fs::read(&target).unwrap_or_default();
            let existing = decompress(&existing_blob)
                .map(|d| sha256::hex(&d))
                .unwrap_or_else(|_| "".to_string());
            if existing != *digest {
                eprintln!(
                    "store: {} exists but is corrupt; rewriting",
                    rel(root, &target)
                );
                if let Err(error) = write_atomic(&target, blob, None) {
                    eprintln!("store: {error}");
                    return 1;
                }
            }
        } else if let Err(error) = write_atomic(&target, blob, None) {
            eprintln!("store: {error}");
            return 1;
        }
        let round_trip_blob = fs::read(&target).unwrap_or_default();
        let round_trip = decompress(&round_trip_blob)
            .map(|d| sha256::hex(&d))
            .unwrap_or_default();
        if round_trip != *digest {
            eprintln!(
                "store: round-trip mismatch for {}: {round_trip} != {digest}",
                entry_name(entry)
            );
            return 1;
        }
        println!(
            "store: {} digest={} uncompressed={} stored={} path={}",
            entry_name(entry),
            digest,
            data.len(),
            blob.len(),
            rel(root, &target)
        );
    }
    for (entry, size) in &skipped {
        println!(
            "store: skipped {} (compressed {} B): full set exceeds the {:.1} MB budget; only the run-critical emit_x86 is stored",
            entry_name(entry),
            size,
            budget_mb
        );
    }
    let total = store_size(store);
    println!(
        "store=ok stored={} total_store_bytes={total} budget_bytes={budget_bytes}",
        selected.len()
    );
    0
}

fn verify_store(root: &Path, manifest: &PValue, store: &str) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let entries = engine_artifacts(manifest);
    if entries.is_empty() {
        problems.push("descriptor names no engine_binaries".to_string());
    }
    let mut _seen: BTreeSet<String> = BTreeSet::new();
    for entry in &entries {
        let name = match entry.get("name") {
            Some(PValue::Str(s)) if !s.is_empty() => s.clone(),
            Some(PValue::Bool(true)) => "True".into(),
            Some(PValue::Int(n)) => n.to_string(),
            Some(PValue::UInt(n)) => n.to_string(),
            Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
            _ => "<unnamed>".into(),
        };
        if !entry_present(entry) {
            println!("verify: {name} absent in descriptor, not checked");
            continue;
        }
        if !is_hex64(entry.get("sha256")) {
            problems.push(format!("{name}: descriptor digest is not 64-hex"));
            continue;
        }
        let digest = entry_digest(entry).unwrap();
        _seen.insert(digest.clone());
        let stored = artifact_path(store, &digest);
        if !Path::new(&stored).is_file() {
            problems.push(format!(
                "{name}: missing stored artifact {}",
                rel(root, &stored)
            ));
            println!("verify: {name} MISSING digest={digest}");
            continue;
        }
        let blob = fs::read(&stored).unwrap_or_default();
        let data = match decompress(&blob) {
            Ok(d) => d,
            Err(error) => {
                problems.push(format!(
                    "{name}: {} does not decompress: {error}",
                    rel(root, &stored)
                ));
                println!("verify: {name} BAD-ARCHIVE digest={digest}");
                continue;
            }
        };
        let actual = sha256::hex(&data);
        if actual != digest {
            problems.push(format!(
                "{name}: stored bytes hash to {actual}, descriptor says {digest}"
            ));
            println!("verify: {name} MISMATCH digest={digest} actual={actual}");
            continue;
        }
        println!(
            "verify: {name} ok digest={digest} bytes={} stored={} path={}",
            data.len(),
            blob.len(),
            rel(root, &stored)
        );
    }
    let directory = Path::new(store).join(SHA_DIR);
    if directory.is_dir() {
        let mut names: Vec<String> = fs::read_dir(&directory)
            .map(|read| {
                read.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        for name in names {
            let path = directory.join(&name);
            let path_str = path.to_string_lossy().into_owned();
            if !name.ends_with(EXTENSION) {
                problems.push(format!("{}: unexpected file", rel(root, &path_str)));
                continue;
            }
            let stem = &name[..name.len() - EXTENSION.len()];
            if !is_hex64_str(stem) {
                problems.push(format!("{}: non-digest name", rel(root, &path_str)));
                continue;
            }
            let blob = fs::read(&path).unwrap_or_default();
            let data = match decompress(&blob) {
                Ok(d) => d,
                Err(error) => {
                    problems.push(format!("{}: {error}", rel(root, &path_str)));
                    continue;
                }
            };
            let actual = sha256::hex(&data);
            if actual != stem {
                problems.push(format!(
                    "{}: content hashes to {actual}",
                    rel(root, &path_str)
                ));
            }
        }
    }
    problems
}

fn do_verify(root: &Path, manifest_path: &str, store: &str) -> i32 {
    let manifest = match load_manifest(manifest_path) {
        Ok(m) => m,
        Err(error) => {
            eprintln!("frozen_artifact: {error}");
            return 1;
        }
    };
    let problems = verify_store(root, &manifest, store);
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("verify: {problem}");
        }
        println!("verify=FAIL problems={}", problems.len());
        return 1;
    }
    let count = engine_artifacts(&manifest)
        .iter()
        .filter(|e| entry_present(e))
        .count();
    println!("verify=ok artifacts={count} store={}", rel(root, store));
    0
}

fn do_list(root: &Path, manifest_path: &str, store: &str) -> i32 {
    let manifest = match load_manifest(manifest_path) {
        Ok(m) => m,
        Err(error) => {
            eprintln!("frozen_artifact: {error}");
            return 1;
        }
    };
    let entries = engine_artifacts(&manifest);
    let directory = Path::new(store).join(SHA_DIR);
    let mut known: BTreeSet<String> = BTreeSet::new();
    for entry in &entries {
        let name = entry_name(entry);
        let digest = entry.get("sha256").cloned().unwrap_or(PValue::Null);
        if let Some(d) = digest.as_str() {
            known.insert(d.to_string());
        }
        let stored = match digest.as_str() {
            Some(d) if is_hex64_str(d) => artifact_path(store, d),
            _ => String::new(),
        };
        let status = if !stored.is_empty() && Path::new(&stored).is_file() {
            "stored"
        } else {
            "missing"
        };
        let size = if status == "stored" {
            fs::metadata(&stored).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        println!(
            "{name}\t{status}\t{}\tstored_bytes={size}",
            py_str(Some(&digest))
        );
    }
    println!(
        "store={} total_store_bytes={}",
        rel(root, store),
        store_size(store)
    );
    if directory.is_dir() {
        let mut names: Vec<String> = fs::read_dir(&directory)
            .map(|read| {
                read.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        for name in names {
            let stem = if name.len() >= EXTENSION.len() && name.ends_with(EXTENSION) {
                name[..name.len() - EXTENSION.len()].to_string()
            } else {
                name.clone()
            };
            if !known.contains(&stem) {
                let path = directory.join(&name);
                let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                println!("extra\t{stem}\tstored_bytes={size}");
            }
        }
    }
    0
}

fn do_restore(
    root: &Path,
    manifest_path: &str,
    store: &str,
    name: Option<&str>,
    digest: Option<&str>,
    destination: &str,
    executable: bool,
) -> i32 {
    let manifest = match load_manifest(manifest_path) {
        Ok(m) => m,
        Err(error) => {
            eprintln!("frozen_artifact: {error}");
            return 1;
        }
    };
    let entries = engine_artifacts(&manifest);
    let mut digest = digest.map(|s| s.to_string());
    if digest.is_none() {
        let Some(name_value) = name.filter(|n| !n.is_empty()) else {
            eprintln!("restore: pass --name or --digest");
            return 2;
        };
        let matches: Vec<&PValue> = entries
            .iter()
            .filter(|e| entry_name(e) == name_value)
            .collect();
        if matches.is_empty() {
            eprintln!(
                "restore: descriptor names no artifact {}",
                crate::tools::gov_util::py_repr(name_value)
            );
            return 2;
        }
        if matches.len() > 1 {
            eprintln!(
                "restore: descriptor names {} more than once",
                crate::tools::gov_util::py_repr(name_value)
            );
            return 2;
        }
        digest = Some(py_str(matches[0].get("sha256")));
    }
    let digest = digest.unwrap();
    if !is_hex64_str(&digest) {
        eprintln!(
            "restore: {} is not a SHA-256 digest",
            crate::tools::gov_util::py_repr(&digest)
        );
        return 2;
    }
    if let Some(name_value) = name.filter(|n| !n.is_empty()) {
        let named: Vec<&PValue> = entries
            .iter()
            .filter(|e| entry_name(e) == name_value)
            .collect();
        if !named.is_empty() {
            let named_digest = named[0].get_str("sha256").unwrap_or("");
            if named_digest != digest {
                eprintln!(
                    "restore: {name_value} descriptor digest {named_digest} does not match requested {digest}"
                );
                return 1;
            }
        }
    }
    let stored = artifact_path(store, &digest);
    if !Path::new(&stored).is_file() {
        eprintln!("restore: missing stored artifact {}", rel(root, &stored));
        return 1;
    }
    let blob = fs::read(&stored).unwrap_or_default();
    let data = match decompress(&blob) {
        Ok(d) => d,
        Err(error) => {
            eprintln!(
                "restore: {} does not decompress: {error}",
                rel(root, &stored)
            );
            return 1;
        }
    };
    let actual = sha256::hex(&data);
    if actual != digest {
        eprintln!(
            "restore: {} hashes to {actual}, expected {digest}",
            rel(root, &stored)
        );
        return 1;
    }
    let mode = if executable { Some(0o755) } else { None };
    if let Err(error) = write_atomic(destination, &data, mode) {
        eprintln!("restore: {error}");
        return 1;
    }
    let restored = sha256::hex_file(Path::new(destination)).unwrap_or_default();
    if restored != digest {
        eprintln!("restore: wrote {destination} but it hashes to {restored}, expected {digest}");
        return 1;
    }
    println!(
        "restore=ok name={} digest={digest} bytes={} to={destination}",
        name.filter(|n| !n.is_empty()).unwrap_or("-"),
        data.len()
    );
    0
}

fn self_test() -> i32 {
    let mut failures = 0usize;
    let mut check = |condition: bool, label: &str| {
        if !condition {
            failures += 1;
        }
        println!(
            "frozen_artifact self-test {} {label}",
            if condition { "ok" } else { "FAIL" }
        );
    };
    let root = root_abs();
    let bytes = b"tekmerion frozen artifact self-test\n".repeat(64);
    let digest = sha256::hex(&bytes);
    let manifest = PValue::obj(vec![(
        "engine_binaries",
        PValue::Arr(vec![PValue::obj(vec![
            ("name", PValue::str("emit_x86")),
            ("path", PValue::str("target/release/emit_x86")),
            ("sha256", PValue::str(digest.clone())),
            ("bytes", PValue::int(bytes.len() as i64)),
            ("present", PValue::Bool(true)),
        ])]),
    )]);
    let tmp = std::env::temp_dir().join(format!(
        "frozen-artifact-selftest-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let store = tmp.join("store").to_string_lossy().into_owned();
    let target = artifact_path(&store, &digest);
    let compressed = compress(&bytes).unwrap_or_default();
    let _ = write_atomic(&target, &compressed, None);
    let problems = verify_store(&root, &manifest, &store);
    check(problems.is_empty(), "valid store verifies");
    let _ = fs::remove_file(&target);
    let problems = verify_store(&root, &manifest, &store);
    check(
        problems.iter().any(|p| p.contains("missing")),
        "missing artifact fails",
    );
    let _ = write_atomic(&target, &compress(b"wrong bytes").unwrap_or_default(), None);
    let problems = verify_store(&root, &manifest, &store);
    check(
        problems
            .iter()
            .any(|p| p.contains("MISMATCH") || p.to_lowercase().contains("hash")),
        "mismatched artifact fails",
    );
    let _ = write_atomic(&target, &compressed, None);
    let manifest_path = tmp.join("frozen.json");
    fs::write(&manifest_path, json_indent2_sorted(&manifest)).unwrap();
    let destination = tmp.join("restored");
    let rc = do_restore(
        &root,
        &manifest_path.to_string_lossy(),
        &store,
        Some("emit_x86"),
        None,
        &destination.to_string_lossy(),
        true,
    );
    check(
        rc == 0 && sha256::hex_file(&destination).unwrap_or_default() == digest,
        "restore reproduces the digest",
    );
    let _ = fs::remove_dir_all(&tmp);
    println!(
        "frozen_artifact self-test {} ({failures} failure(s))",
        if failures == 0 { "ok" } else { "FAILED" }
    );
    if failures == 0 {
        0
    } else {
        1
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let default_manifest = root.join("research/sealed/frozen.json");
    let default_store = root.join("research/sealed/artifacts");
    let mut self_test_flag = false;
    let mut command: Option<String> = None;
    let mut manifest = default_manifest.to_string_lossy().into_owned();
    let mut store = default_store.to_string_lossy().into_owned();
    let mut budget_mb = DEFAULT_BUDGET_MB;
    let mut name: Option<String> = None;
    let mut digest: Option<String> = None;
    let mut to: Option<String> = None;
    let mut executable = true;
    let mut i = 0usize;
    while i < argv.len() {
        match argv[i].as_str() {
            "--self-test" => self_test_flag = true,
            "--manifest" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                manifest = argv[i].clone();
            }
            "--store" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                store = argv[i].clone();
            }
            "--budget-mb" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                budget_mb = match argv[i].parse::<f64>() {
                    Ok(v) => v,
                    Err(_) => {
                        eprintln!(
                            "frozen_artifact: error: argument --budget-mb: invalid float value: '{}'",
                            argv[i]
                        );
                        return 2;
                    }
                };
            }
            "--name" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                name = Some(argv[i].clone());
            }
            "--digest" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                digest = Some(argv[i].clone());
            }
            "--to" => {
                i += 1;
                if i >= argv.len() {
                    return 2;
                }
                to = Some(argv[i].clone());
            }
            "--no-executable" => executable = false,
            "-h" | "--help" => {
                println!(
                    "usage: frozen_artifact [-h] [--self-test] {{store,verify,list,restore}} ..."
                );
                return 0;
            }
            other
                if command.is_none()
                    && matches!(other, "store" | "verify" | "list" | "restore") =>
            {
                command = Some(other.to_string());
            }
            other => {
                eprintln!("frozen_artifact: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    if self_test_flag {
        return self_test();
    }
    match command.as_deref() {
        Some("store") => do_store(&root, &manifest, &store, budget_mb),
        Some("verify") => do_verify(&root, &manifest, &store),
        Some("list") => do_list(&root, &manifest, &store),
        Some("restore") => {
            let Some(to_value) = to else {
                eprintln!("frozen_artifact: error: restore requires --to");
                return 2;
            };
            do_restore(
                &root,
                &manifest,
                &store,
                name.as_deref(),
                digest.as_deref(),
                &to_value,
                executable,
            )
        }
        _ => {
            println!("usage: frozen_artifact [-h] [--self-test] {{store,verify,list,restore}} ...");
            2
        }
    }
}
