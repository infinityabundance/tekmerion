//! `preserve_binaries` — preserve the exact constructor binaries a capture ran
//! (T11.131.5 port of `tools/preserve_binaries.py`). **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::csv;
use crate::tools::gov_util::{self, py_repr};
use crate::tools::json::{self, Json};
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const MANIFEST_COLUMNS: [&str; 10] = [
    "role",
    "arch",
    "identity_sha256",
    "size_bytes",
    "source_path",
    "records",
    "preserved_path",
    "available",
    "retrievable",
    "note",
];

fn root_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn observations_dir(root: &Path) -> PathBuf {
    root.join("research/axis-a/observations")
}

fn census_path(root: &Path) -> PathBuf {
    root.join("research/axis-a/current-emission.csv")
}

fn driver_path(root: &Path) -> PathBuf {
    root.join("tools/sealed_capture.sh")
}

fn out_path(root: &Path) -> PathBuf {
    root.join("research/axis-a/construction-binaries.csv")
}

fn store_dir(root: &Path) -> PathBuf {
    root.join(".bench/historical-binaries")
}

fn sha256_file(path: &Path) -> String {
    sha256::hex_file(path).unwrap_or_default()
}

pub fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn rel_to(path: &Path, root: &Path) -> String {
    gov_util::relpath(path, root).to_string_lossy().into_owned()
}

fn live_digest(path: &Path) -> String {
    if path.is_file() {
        sha256_file(path)
    } else {
        String::new()
    }
}

#[derive(Debug, Clone)]
pub struct Identity {
    role: String,
    arch: String,
    identity_sha256: String,
    size_bytes: Option<i64>,
    records: i64,
    note: String,
}

fn json_bytes_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(number)) => Some(*number),
        Some(Json::UInt(number)) => i64::try_from(*number).ok(),
        Some(Json::Num(number)) if number.fract() == 0.0 => Some(*number as i64),
        Some(Json::Str(text)) => text.trim().parse().ok(),
        _ => None,
    }
}

fn json_string(value: Option<&Json>) -> String {
    match value {
        Some(Json::Str(text)) => text.clone(),
        _ => String::new(),
    }
}

fn add_identity(
    items: &mut BTreeMap<(String, String), Identity>,
    role: &str,
    arch: &str,
    sha: &str,
    size: Option<i64>,
    count: i64,
    note: &str,
) {
    let sha = sha.trim().to_ascii_lowercase();
    if !is_hex64(&sha) {
        return;
    }
    let key = (role.to_string(), sha.clone());
    let entry = items.entry(key).or_insert_with(|| Identity {
        role: role.to_string(),
        arch: arch.to_string(),
        identity_sha256: sha.clone(),
        size_bytes: size,
        records: 0,
        note: note.to_string(),
    });
    entry.records += count;
    if size.is_some() && entry.size_bytes.is_none() {
        entry.size_bytes = size;
    }
}

pub fn collect_identities_with(
    root: &Path,
    observations: &Path,
    census: &Path,
) -> BTreeMap<(String, String), Identity> {
    let mut items: BTreeMap<(String, String), Identity> = BTreeMap::new();
    if observations.is_dir() {
        let mut names: Vec<String> = fs::read_dir(observations)
            .map(|read| {
                read.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        for name in names {
            let path = observations.join(&name).join("observation.json");
            if !path.is_file() {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            let Ok(record) = json::parse(&bytes) else {
                continue;
            };
            let engine = record.get("engine");
            let Some(doc) = engine.and_then(|value| value.get("doc")) else {
                continue;
            };
            if let Some(binaries) = doc.get("engine_binaries").and_then(Json::as_array) {
                for entry in binaries {
                    let Some(obj) = entry.as_obj() else {
                        continue;
                    };
                    if obj.get("name").and_then(Json::as_str) == Some("adjudicate") {
                        let sha = json_string(obj.get("sha256"));
                        let size = json_bytes_int(obj.get("bytes"));
                        add_identity(
                            &mut items,
                            "adjudicate",
                            "all",
                            &sha,
                            size,
                            1,
                            "verdict-adjudicator recorded at capture",
                        );
                    }
                }
            }
            if let Some(driver) = engine
                .and_then(|value| value.get("capture_driver"))
                .and_then(Json::as_obj)
            {
                let at_capture = {
                    let first = json_string(driver.get("sha256_at_capture"));
                    if first.is_empty() {
                        json_string(driver.get("sha256"))
                    } else {
                        first
                    }
                };
                let size = json_bytes_int(driver.get("bytes"));
                add_identity(
                    &mut items,
                    "capture-driver",
                    "all",
                    &at_capture,
                    size,
                    1,
                    "capture driver recorded at capture",
                );
            }
        }
    }
    if census.is_file() {
        if let Ok(text) = fs::read_to_string(census) {
            if let Ok(rows) = csv::parse(&text) {
                if let Some((header, body)) = rows.split_first() {
                    let task_idx = header.iter().position(|col| col == "task");
                    let sha_idx = header.iter().position(|col| col == "emitter_sha256");
                    if let (Some(task_idx), Some(sha_idx)) = (task_idx, sha_idx) {
                        let mut counts: BTreeMap<(String, String), i64> = BTreeMap::new();
                        for row in body {
                            let task = row.get(task_idx).map(String::as_str).unwrap_or("");
                            let arch = task.split_once('.').map(|(a, _)| a).unwrap_or(task);
                            let sha = row
                                .get(sha_idx)
                                .map(|s| s.trim().to_ascii_lowercase())
                                .unwrap_or_default();
                            if !is_hex64(&sha) {
                                continue;
                            }
                            *counts.entry((arch.to_string(), sha)).or_insert(0) += 1;
                        }
                        for ((arch, sha), count) in counts {
                            let role = if arch == "arm" { "emit" } else { "emit_x86" };
                            add_identity(
                                &mut items,
                                role,
                                &arch,
                                &sha,
                                None,
                                count,
                                "answer emitter recorded in the emission census",
                            );
                        }
                    }
                }
            }
        }
    }
    let _ = root;
    items
}

fn candidate_paths(role: &str, expected_path: Option<&str>, root: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = Vec::new();
    if let Some(expected) = expected_path {
        let path = Path::new(expected);
        if path.is_absolute() {
            paths.push(path.to_path_buf());
        } else {
            paths.push(root.join(path));
        }
    }
    let names: Vec<String> = match role {
        "adjudicate" => vec!["adjudicate".into()],
        "emit" | "emit_x86" => vec![role.to_string()],
        "capture-driver" => vec!["sealed_capture.sh".into()],
        other => vec![other.to_string()],
    };
    for base in [
        root.join("target/debug"),
        root.join("target/release"),
        root.join("target/debug/deps"),
        root.join("target/release/deps"),
    ] {
        for name in &names {
            let direct = base.join(name);
            if direct.is_file() {
                paths.push(direct);
            }
            let Ok(read) = fs::read_dir(&base) else {
                continue;
            };
            let mut entries: Vec<String> = read
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            entries.sort();
            for entry in entries {
                if entry == *name || entry.starts_with(&format!("{name}-")) {
                    let candidate = base.join(&entry);
                    if candidate.is_file() {
                        paths.push(candidate);
                    }
                }
            }
        }
    }
    if role == "capture-driver" {
        paths.push(driver_path(root));
    }
    let mut seen = BTreeSet::new();
    let mut unique = Vec::new();
    for path in paths {
        let key = gov_util::abspath(&path).to_string_lossy().into_owned();
        if seen.insert(key) {
            unique.push(path);
        }
    }
    unique
}

fn git_driver_versions(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut versions = Vec::new();
    let root_str = root.to_string_lossy().into_owned();
    let listing = subprocess::run(
        &[
            "git".into(),
            "--no-optional-locks".into(),
            "-C".into(),
            root_str.clone(),
            "rev-list".into(),
            "--all".into(),
            "--".into(),
            "tools/sealed_capture.sh".into(),
        ],
        &SubprocessOptions {
            max_output_bytes: 8 * 1024 * 1024,
            new_process_group: false,
            ..SubprocessOptions::default()
        },
    );
    let Ok(listing) = listing else {
        return versions;
    };
    if !listing.success {
        return versions;
    }
    let revisions: Vec<String> = listing
        .stdout_lossy()
        .split_whitespace()
        .take(200)
        .map(|s| s.to_string())
        .collect();
    for revision in revisions {
        let output = subprocess::run(
            &[
                "git".into(),
                "--no-optional-locks".into(),
                "-C".into(),
                root_str.clone(),
                "show".into(),
                format!("{}:tools/sealed_capture.sh", revision),
            ],
            &SubprocessOptions {
                max_output_bytes: 16 * 1024 * 1024,
                new_process_group: false,
                ..SubprocessOptions::default()
            },
        );
        if let Ok(output) = output {
            if output.success {
                versions.push((
                    format!(
                        "git:{}:tools/sealed_capture.sh",
                        &revision[..revision.len().min(12)]
                    ),
                    output.stdout,
                ));
            }
        }
    }
    versions
}

enum Source {
    Path(PathBuf),
    Bytes(String, Vec<u8>),
}

fn find_source(role: &str, sha: &str, size: Option<i64>, root: &Path) -> Option<Source> {
    for path in candidate_paths(role, None, root) {
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if let Some(size) = size {
            if size != 0 && meta.len() as i64 != size {
                continue;
            }
        }
        if sha256_file(&path) == sha {
            return Some(Source::Path(path));
        }
    }
    if role == "capture-driver" {
        for (source, data) in git_driver_versions(root) {
            if sha256::hex(&data) == sha {
                return Some(Source::Bytes(source, data));
            }
        }
    }
    None
}

fn preserve(store: &Path, sha: &str, found: &Source) -> (PathBuf, bool, String) {
    if fs::create_dir_all(store).is_err() {
        return (PathBuf::new(), false, "copy-failed:create-dir".to_string());
    }
    let destination = store.join(sha);
    if destination.is_file() && sha256_file(&destination) == sha {
        return (destination, true, "already-preserved".to_string());
    }
    let temporary = PathBuf::from(format!("{}.tmp", destination.to_string_lossy()));
    let copy_result = match found {
        Source::Path(path) => fs::copy(path, &temporary).map(|_| ()),
        Source::Bytes(_, data) => fs::write(&temporary, data),
    };
    if let Err(error) = copy_result {
        let _ = fs::remove_file(&temporary);
        return (PathBuf::new(), false, format!("copy-failed:{error}"));
    }
    if sha256_file(&temporary) != sha {
        let _ = fs::remove_file(&temporary);
        return (PathBuf::new(), false, "copy-digest-mismatch".to_string());
    }
    if let Err(error) = fs::rename(&temporary, &destination) {
        let _ = fs::remove_file(&temporary);
        return (PathBuf::new(), false, format!("copy-failed:{error}"));
    }
    if sha256_file(&destination) != sha {
        return (
            PathBuf::new(),
            false,
            "preserved-digest-mismatch".to_string(),
        );
    }
    (destination, true, "preserved".to_string())
}

fn live_notes(root: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert(
        "adjudicate".into(),
        live_digest(&root.join("target/debug/adjudicate")),
    );
    map.insert("emit".into(), live_digest(&root.join("target/debug/emit")));
    map.insert(
        "emit_x86".into(),
        live_digest(&root.join("target/debug/emit_x86")),
    );
    map.insert("capture-driver".into(), live_digest(&driver_path(root)));
    map
}

pub fn build_manifest_with(
    root: &Path,
    observations: &Path,
    census: &Path,
    store: &Path,
) -> Vec<Vec<String>> {
    let live = live_notes(root);
    let items = collect_identities_with(root, observations, census);
    let mut rows = Vec::new();
    for (_, item) in items {
        let role = item.role.clone();
        let sha = item.identity_sha256.clone();
        let mut size = item.size_bytes;
        let found = find_source(&role, &sha, size, root);
        let mut preserved_path = String::new();
        let mut available = "no".to_string();
        let mut retrievable = "no".to_string();
        let mut source_path = String::new();
        let note_suffix;
        if let Some(found) = &found {
            available = "yes".to_string();
            match found {
                Source::Path(path) => source_path = rel_to(path, root),
                Source::Bytes(source, _) => source_path = source.clone(),
            }
            let (destination, ok, reason) = preserve(store, &sha, found);
            if ok {
                retrievable = "yes".to_string();
                preserved_path = rel_to(&destination, root);
                if size.map(|value| value == 0).unwrap_or(true) {
                    size = fs::metadata(&destination).ok().map(|m| m.len() as i64);
                }
            }
            note_suffix = reason;
        } else {
            note_suffix = "historical-bytes-not-found".to_string();
        }
        let live_sha = live.get(&role).cloned().unwrap_or_default();
        let current = if !live_sha.is_empty() && live_sha != sha {
            format!("current-live-sha256={live_sha} (rebuilt after capture)")
        } else if !live_sha.is_empty() {
            format!("current-live-sha256={live_sha}")
        } else {
            "current-live-binary-absent".to_string()
        };
        let mut note = format!("{}; {}; {}", item.note, current, note_suffix);
        if role == "adjudicate" || role == "capture-driver" {
            note.push_str("; size-recorded-at-capture");
        } else if size.is_some() {
            note.push_str(
                "; size-measured-from-digest-matching-bytes (census records the digest only)",
            );
        }
        rows.push(vec![
            role,
            item.arch,
            sha,
            size.map(|v| v.to_string()).unwrap_or_default(),
            source_path,
            item.records.to_string(),
            preserved_path,
            available,
            retrievable,
            note,
        ]);
    }
    rows
}

pub fn validate_manifest(path: &Path, root: &Path, store: Option<&Path>) -> (bool, Vec<String>) {
    let root_abs = gov_util::abspath(root);
    let store_abs = gov_util::abspath(
        &store
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| root_abs.join(".bench/historical-binaries")),
    );
    let mut problems: Vec<String> = Vec::new();
    if !path.is_file() {
        return (false, vec![format!("manifest-missing:{}", path.display())]);
    }
    let bytes = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let rows = match csv::parse(&text) {
        Ok(rows) => rows,
        Err(error) => return (false, vec![format!("manifest-unreadable:{error}")]),
    };
    if rows.is_empty() {
        return (false, vec!["manifest-empty".to_string()]);
    }
    let header = &rows[0];
    let expected_header: Vec<String> = MANIFEST_COLUMNS.iter().map(|s| (*s).to_string()).collect();
    if header != &expected_header {
        problems.push(format!("header-mismatch:{}", header.join(",")));
        return (false, problems);
    }
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut row_count = 0usize;
    for (offset, row) in rows.iter().skip(1).enumerate() {
        let line = offset + 2;
        if row.is_empty() || row.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        row_count += 1;
        if row.len() != MANIFEST_COLUMNS.len() {
            problems.push(format!("row-{line}:column-count:{}", row.len()));
            continue;
        }
        let role = row[0].trim().to_string();
        let sha = row[2].trim().to_ascii_lowercase();
        let size_text = row[3].trim().to_string();
        let available = row[7].trim().to_string();
        let retrievable = row[8].trim().to_string();
        let preserved = row[6].trim().to_string();
        if role.is_empty() {
            problems.push(format!("row-{line}:role-empty"));
        }
        if !is_hex64(&sha) {
            problems.push(format!("row-{line}:identity-not-64-hex:{}", py_repr(&sha)));
            continue;
        }
        let key = (role.clone(), sha.clone());
        if seen.contains(&key) {
            problems.push(format!("row-{line}:duplicate-identity:{role}:{sha}"));
        }
        seen.insert(key);
        let mut size: Option<i64> = None;
        if !size_text.is_empty() {
            match size_text.parse::<i64>() {
                Ok(value) => {
                    size = Some(value);
                    if value <= 0 {
                        problems.push(format!("row-{line}:size-not-positive:{value}"));
                    }
                }
                Err(_) => problems.push(format!(
                    "row-{line}:size-not-an-integer:{}",
                    py_repr(&size_text)
                )),
            }
        }
        if available != "yes" && available != "no" {
            problems.push(format!(
                "row-{line}:available-not-yes-no:{}",
                py_repr(&available)
            ));
        }
        if retrievable != "yes" && retrievable != "no" {
            problems.push(format!(
                "row-{line}:retrievable-not-yes-no:{}",
                py_repr(&retrievable)
            ));
        }
        if available == "no" && retrievable == "yes" {
            problems.push(format!(
                "row-{line}:claims-retrievable-but-unavailable:{role}:{sha}"
            ));
        }
        if available == "no" && !preserved.is_empty() {
            problems.push(format!("row-{line}:unavailable-row-names-preserved-path"));
        }
        if retrievable == "yes" {
            if preserved.is_empty() {
                problems.push(format!("row-{line}:retrievable-without-preserved-path"));
                continue;
            }
            let preserved_path = Path::new(&preserved);
            let full = if preserved_path.is_absolute() {
                preserved_path.to_path_buf()
            } else {
                root_abs.join(preserved_path)
            };
            let full = gov_util::abspath(&full);
            if !gov_util::lexical_is_within(&full, &store_abs) {
                problems.push(format!(
                    "row-{line}:preserved-path-not-content-addressed:{preserved}"
                ));
            }
            let basename = full
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if basename != sha {
                problems.push(format!(
                    "row-{line}:preserved-name-is-not-the-identity:{preserved}"
                ));
            }
            if !full.is_file() {
                problems.push(format!("row-{line}:preserved-bytes-missing:{preserved}"));
                continue;
            }
            let actual = sha256_file(&full);
            if actual != sha {
                problems.push(format!(
                    "row-{line}:preserved-digest-mismatch:recorded={sha}:actual={actual}"
                ));
            }
            if let Some(size) = size {
                let actual_size = fs::metadata(&full).map(|m| m.len() as i64).unwrap_or(-1);
                if actual_size != size {
                    problems.push(format!(
                        "row-{line}:preserved-size-mismatch:recorded={size}:actual={actual_size}"
                    ));
                }
            }
        }
    }
    if row_count == 0 {
        problems.push("manifest-no-rows".to_string());
    }
    (problems.is_empty(), problems)
}

pub fn write_manifest(path: &Path, rows: &[Vec<String>]) -> Result<(), String> {
    let mut out = String::new();
    let write_row = |row: &[String], out: &mut String| {
        for (index, field) in row.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str(&csv::escape_field(field));
        }
        out.push_str("\r\n");
    };
    let header: Vec<String> = MANIFEST_COLUMNS.iter().map(|s| (*s).to_string()).collect();
    write_row(&header, &mut out);
    for row in rows {
        write_row(row, &mut out);
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Err(error) = fs::create_dir_all(parent) {
            return Err(format!("cannot create {}: {error}", parent.display()));
        }
    }
    fs::write(path, out).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn self_test() -> i32 {
    let mut cases: Vec<(&str, bool)> = Vec::new();
    let tmp = std::env::temp_dir().join(format!(
        "tekmerion-preserve-binaries-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let store = tmp.join(".bench/historical-binaries");
    if fs::create_dir_all(&store).is_err() {
        return 1;
    }
    let blob = b"historical-constructor";
    let sha = sha256::hex(blob);
    let preserved = store.join(&sha);
    fs::write(&preserved, blob).unwrap();
    let manifest = tmp.join("construction-binaries.csv");
    let good = vec![
        "emit".to_string(),
        "arm".to_string(),
        sha.clone(),
        blob.len().to_string(),
        "target/debug/emit".to_string(),
        "120".to_string(),
        format!(".bench/historical-binaries/{sha}"),
        "yes".to_string(),
        "yes".to_string(),
        "test row".to_string(),
    ];
    let _ = write_manifest(&manifest, &[good.clone()]);
    let (ok, problems) = validate_manifest(&manifest, &tmp, Some(&store));
    cases.push(("a valid manifest validates", ok && problems.is_empty()));
    fs::write(&preserved, b"changed").unwrap();
    let (ok, _) = validate_manifest(&manifest, &tmp, Some(&store));
    cases.push(("a changed preserved binary fails", !ok));
    let _ = fs::remove_file(&preserved);
    let (ok, _) = validate_manifest(&manifest, &tmp, Some(&store));
    cases.push(("a missing preserved binary fails", !ok));
    let mut dishonest = good.clone();
    dishonest[7] = "no".into();
    dishonest[8] = "yes".into();
    let _ = write_manifest(&manifest, &[dishonest]);
    let (ok, _) = validate_manifest(&manifest, &tmp, Some(&store));
    cases.push(("unavailable-but-retrievable is refused", !ok));
    let mut malformed = good.clone();
    malformed[2] = "not-a-digest".into();
    let _ = write_manifest(&manifest, &[malformed]);
    let (ok, _) = validate_manifest(&manifest, &tmp, Some(&store));
    cases.push(("a malformed identity is refused", !ok));
    fs::write(&manifest, "role,arch\n").unwrap();
    let (ok, _) = validate_manifest(&manifest, &tmp, Some(&store));
    cases.push(("a malformed header is refused", !ok));
    let _ = fs::remove_dir_all(&tmp);

    let failed: Vec<&str> = cases
        .iter()
        .filter(|(_, ok)| !*ok)
        .map(|(name, _)| *name)
        .collect();
    for (name, ok) in &cases {
        println!("self-test {} {name}", if *ok { "ok" } else { "FAIL" });
    }
    if !failed.is_empty() {
        println!("self-test FAILED: {} case(s)", failed.len());
        return 1;
    }
    println!("self-test ok: {} cases", cases.len());
    0
}

pub fn run_cli(args: &[String]) -> i32 {
    let root = root_dir();
    let mut out = out_path(&root);
    let mut store = store_dir(&root);
    let mut check = false;
    let mut self_test_flag = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "--store-dir" => {
                if i + 1 >= args.len() {
                    eprintln!(
                        "preserve_binaries: error: argument {}: expected one argument",
                        args[i]
                    );
                    return 2;
                }
                if args[i] == "--out" {
                    out = PathBuf::from(&args[i + 1]);
                } else {
                    store = PathBuf::from(&args[i + 1]);
                }
                i += 2;
            }
            "--check" => {
                check = true;
                i += 1;
            }
            "--self-test" => {
                self_test_flag = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: preserve_binaries [--out PATH] [--store-dir DIR] [--check] [--self-test]");
                return 0;
            }
            other => {
                eprintln!("preserve_binaries: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    if self_test_flag {
        return self_test();
    }
    if check {
        let (ok, problems) = validate_manifest(&out, &root, Some(&store));
        println!("manifest {}", rel_to(&out, &root));
        println!("valid {}", if ok { "yes" } else { "no" });
        for problem in &problems {
            println!("  problem {problem}");
        }
        return if ok { 0 } else { 1 };
    }
    let rows = build_manifest_with(&root, &observations_dir(&root), &census_path(&root), &store);
    if let Err(error) = write_manifest(&out, &rows) {
        eprintln!("preserve_binaries: {error}");
        return 1;
    }
    let available = rows.iter().filter(|row| row[7] == "yes").count();
    let retrievable = rows.iter().filter(|row| row[8] == "yes").count();
    println!("wrote {}", rel_to(&out, &root));
    println!("rows {}", rows.len());
    println!(
        "available {available} unavailable {}",
        rows.len() - available
    );
    println!(
        "retrievable {retrievable} not_retrievable {}",
        rows.len() - retrievable
    );
    for row in &rows {
        let size = if row[3].is_empty() {
            "unknown"
        } else {
            &row[3]
        };
        println!(
            "  {:<15} {} size={} records={} available={} retrievable={}",
            row[0], row[2], size, row[5], row[7], row[8]
        );
    }
    let (ok, problems) = validate_manifest(&out, &root, Some(&store));
    if !ok {
        println!("manifest validation refused:");
        for problem in &problems {
            println!("  problem {problem}");
        }
        return 1;
    }
    println!("manifest validation ok");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_manifest_roundtrip() {
        let sha = sha256::hex(b"abc");
        assert!(is_hex64(&sha));
        assert!(is_hex64(&sha.to_uppercase()));
        assert!(!is_hex64("abc"));
    }
}
