//! Native port of `tekmerion-discovery-001/build_manifest.py` (T11.131.7i).
//!
//! Builds or verifies `tekmerion-discovery-001/manifest.json`: artefact
//! hashes/sizes, input references and the sealed-capture identities cited in
//! `CLAIMS.md`. No hash or size is hand-typed; no Python runtime is used.
//! **Not on the verdict path.**

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

const INPUT_SPEC_TASK_ID: &str = "arm.bignum_madd.BIGNUM_MADD_CORRECT";
const INPUT_SPEC_ARCH: &str = "arm";
const INPUT_SPEC_OBJECT: &str = ".bench/s2n-bignum/arm/generic/bignum_madd.o";
const INPUT_SPEC_QUERY: &str =
    ".bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt";
const TACTIC_PATH: &str = ".bench/xcii185/final/emitted.tactic";
const CAPTURE_LOG: &str = ".bench/xcii185/final/capture.log";
const RECEIPT: &str = "research/receipts/xcii185-inner-premises.md";

#[derive(Clone)]
pub struct ManifestPaths {
    pub repo: PathBuf,
    pub root: PathBuf,
}

impl ManifestPaths {
    pub fn resolve() -> Result<ManifestPaths, String> {
        let repo = if let Ok(raw) = std::env::var("TEKMERION_REPO_ROOT") {
            if !raw.trim().is_empty() {
                absolutize(Path::new(&raw))
            } else {
                default_repo()
            }
        } else {
            default_repo()
        };
        let root = repo.join("tekmerion-discovery-001");
        Ok(ManifestPaths { repo, root })
    }

    pub fn manifest(&self) -> PathBuf {
        self.root.join("manifest.json")
    }

    pub fn inputs_json(&self) -> PathBuf {
        self.root.join("inputs/inputs.json")
    }
}

fn default_repo() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if cwd.join("tekmerion-discovery-001").is_dir() {
            return absolutize(&cwd);
        }
    }
    absolutize(Path::new(env!("CARGO_MANIFEST_DIR")))
}

fn absolutize(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

fn normalize_components(path: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::RootDir => out.push("/".to_string()),
            Component::Prefix(prefix) => {
                out.push(prefix.as_os_str().to_string_lossy().into_owned());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if out.last().map(|p| p != "/" && p != "..").unwrap_or(false) {
                    out.pop();
                } else if out.is_empty() {
                    out.push("..".to_string());
                } else if out.last().map(|p| p == "/").unwrap_or(false) {
                    // parent of root stays at root
                } else {
                    out.push("..".to_string());
                }
            }
            Component::Normal(part) => out.push(part.to_string_lossy().into_owned()),
        }
    }
    out
}

fn relpath(target: &Path, base: &Path) -> String {
    let target_abs = absolutize(target);
    let base_abs = absolutize(base);
    let t = normalize_components(&target_abs);
    let b = normalize_components(&base_abs);
    let mut common = 0usize;
    while common < t.len() && common < b.len() && t[common] == b[common] {
        common += 1;
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..b.len() {
        parts.push("..".to_string());
    }
    for part in &t[common..] {
        parts.push(part.clone());
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn rel(path: &Path, root: &Path) -> String {
    relpath(path, root)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    if let Some(reason) = py_json::guard_path_reason(path) {
        return Err(format!(
            "build_manifest: refusing forbidden path {} ({reason})",
            path.display()
        ));
    }
    sha256::hex_file(path)
}

fn file_bytes(path: &Path) -> Result<u64, String> {
    fs::metadata(path)
        .map(|meta| meta.len())
        .map_err(|error| format!("build_manifest: cannot stat {}: {error}", path.display()))
}

fn safe_join(base: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if path.is_absolute() {
        return Err(format!("build_manifest: unsafe absolute path {relative:?}"));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(format!(
                    "build_manifest: unsafe path {relative:?} escapes its root"
                ));
            }
        }
    }
    Ok(base.join(path))
}

fn read_text_lossy(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path)
        .map_err(|error| format!("build_manifest: cannot read {}: {error}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn write_inputs(paths: &ManifestPaths) -> Result<J, String> {
    let mut members: Vec<(String, J)> = Vec::new();
    members.push(("task_id".to_string(), J::str(INPUT_SPEC_TASK_ID)));
    members.push(("arch".to_string(), J::str(INPUT_SPEC_ARCH)));
    members.push((
        "note".to_string(),
        J::str("Binary inputs are referenced by path and SHA-256, not copied."),
    ));
    for (key, spec) in [("object", INPUT_SPEC_OBJECT), ("query", INPUT_SPEC_QUERY)] {
        let candidate = safe_join(&paths.repo, spec)?;
        let entry = if candidate.is_file() {
            let digest = sha256_file(&candidate)?;
            let bytes = file_bytes(&candidate)?;
            J::obj(vec![
                ("path".to_string(), J::str(spec)),
                ("sha256".to_string(), J::str(digest)),
                ("bytes".to_string(), J::uint(bytes)),
                ("present".to_string(), J::bool(true)),
            ])
        } else {
            J::obj(vec![
                ("path".to_string(), J::str(spec)),
                ("sha256".to_string(), J::Null),
                ("bytes".to_string(), J::Null),
                ("present".to_string(), J::bool(false)),
            ])
        };
        members.push((key.to_string(), entry));
    }
    let entry = J::Obj(members);
    let inputs_path = paths.inputs_json();
    if let Some(parent) = inputs_path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "build_manifest: cannot create {}: {error}",
                parent.display()
            )
        })?;
    }
    let text = format!("{}\n", entry.dumps_pretty(2, false, true));
    fs::write(&inputs_path, text.as_bytes()).map_err(|error| {
        format!(
            "build_manifest: cannot write {}: {error}",
            inputs_path.display()
        )
    })?;
    Ok(entry)
}

fn read_capture_text(paths: &ManifestPaths) -> Result<(String, String), String> {
    let candidates = [paths.repo.join(CAPTURE_LOG), paths.repo.join(RECEIPT)];
    for candidate in candidates.iter() {
        if candidate.is_file() {
            if let Some(reason) = py_json::guard_path_reason(candidate) {
                return Err(format!(
                    "build_manifest: refusing forbidden path {} ({reason})",
                    candidate.display()
                ));
            }
            let text = read_text_lossy(candidate)?;
            if text.contains("CAPTURE_OUTCOME=") {
                return Ok((text, rel(candidate, &paths.root)));
            }
        }
    }
    Err(format!(
        "build_manifest: cannot find CAPTURE_OUTCOME in {} or {}",
        CAPTURE_LOG, RECEIPT
    ))
}

fn extract_capture_outcome_json(text: &str) -> Option<String> {
    let needle = "CAPTURE_OUTCOME=";
    for raw_line in text.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let mut search_from = 0usize;
        while let Some(offset) = line[search_from..].find(needle) {
            let after = search_from + offset + needle.len();
            if line[after..].starts_with('{') {
                if let Some(close) = line[after..].rfind('}') {
                    let end = after + close;
                    let suffix = &line[end + 1..];
                    if suffix.chars().all(|ch| ch.is_whitespace()) {
                        return Some(line[after..=end].to_string());
                    }
                }
            }
            search_from = after;
        }
    }
    None
}

fn is_capture_whitespace(ch: char) -> bool {
    ch.is_whitespace()
}

fn extract_emitted_tactic_line(text: &str) -> Option<(u64, String)> {
    let needle = "emitted tactic:";
    let mut starts: Vec<usize> = Vec::new();
    let mut from = 0usize;
    while let Some(offset) = text[from..].find(needle) {
        let pos = from + offset;
        starts.push(pos);
        from = pos + needle.len();
    }
    for start in starts {
        let line_end = text[start..]
            .find('\n')
            .map(|i| start + i)
            .unwrap_or(text.len());
        let line = &text[start..line_end];
        let mut search = 0usize;
        while let Some(offset) = line[search..].find("bytes=") {
            let after = search + offset + "bytes=".len();
            let digits: String = line[after..]
                .chars()
                .take_while(|ch| ch.is_ascii_digit())
                .collect();
            if !digits.is_empty() {
                let mut cursor = start + after + digits.len();
                let mut ws_len = 0usize;
                for ch in text[cursor..].chars() {
                    if is_capture_whitespace(ch) {
                        ws_len += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if ws_len > 0 {
                    cursor += ws_len;
                    let rest = &text[cursor..];
                    if let Some(after_prefix) = rest.strip_prefix("sha256=") {
                        let hex: String = after_prefix.chars().take(64).collect();
                        if hex.len() == 64
                            && hex
                                .chars()
                                .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase())
                        {
                            if let Ok(bytes) = digits.parse::<u64>() {
                                return Some((bytes, hex));
                            }
                        }
                    }
                }
            }
            search = after;
        }
    }
    None
}

fn extract_sealed(paths: &ManifestPaths) -> Result<J, String> {
    let (text, source) = read_capture_text(paths)?;
    let outcome_text = extract_capture_outcome_json(&text)
        .ok_or_else(|| "build_manifest: CAPTURE_OUTCOME JSON not parsable".to_string())?;
    let outcome = py_json::parse(&outcome_text, ParseOptions::relaxed())
        .map_err(|_| "build_manifest: CAPTURE_OUTCOME JSON not parsable".to_string())?;
    let get = |key: &str| -> Result<J, String> {
        outcome
            .get(key)
            .cloned()
            .ok_or_else(|| format!("build_manifest: CAPTURE_OUTCOME missing field {key:?}"))
    };
    let outcome_value = get("outcome")?;
    let subgoals = get("subgoals")?;
    let verified_close = get("verified_close")?;
    let problem_id = get("problem")?;
    let attempt_id = get("attempt")?;

    let tactic_file = safe_join(&paths.repo, TACTIC_PATH)?;
    let tactic = if tactic_file.is_file() {
        let digest = sha256_file(&tactic_file)?;
        let bytes = file_bytes(&tactic_file)?;
        J::obj(vec![
            ("path".to_string(), J::str(TACTIC_PATH)),
            ("sha256".to_string(), J::str(digest)),
            ("bytes".to_string(), J::uint(bytes)),
            ("present_at_generation".to_string(), J::bool(true)),
        ])
    } else {
        let (bytes, digest) = extract_emitted_tactic_line(&text)
            .ok_or_else(|| "build_manifest: emitted tactic line not found".to_string())?;
        J::obj(vec![
            ("path".to_string(), J::str(TACTIC_PATH)),
            ("sha256".to_string(), J::str(digest)),
            ("bytes".to_string(), J::uint(bytes)),
            ("present_at_generation".to_string(), J::bool(false)),
        ])
    };

    let snapshot = J::obj(vec![
        ("sha256".to_string(), get("snapshot_sha256")?),
        ("bytes".to_string(), get("snapshot_bytes")?),
        ("path".to_string(), J::Null),
        (
            "note".to_string(),
            J::str(
                "No standalone snapshot file in the work directory; the hash and length are the capture's CAPTURE_OUTCOME fields.",
            ),
        ),
    ]);

    Ok(J::obj(vec![
        ("outcome".to_string(), outcome_value),
        ("subgoals".to_string(), subgoals),
        ("verified_close".to_string(), verified_close),
        ("problem_id".to_string(), problem_id),
        ("attempt_id".to_string(), attempt_id),
        ("emitted_tactic".to_string(), tactic),
        ("snapshot".to_string(), snapshot),
        ("source".to_string(), J::str(source)),
        ("receipt".to_string(), J::str(RECEIPT)),
    ]))
}

fn walk_artefacts(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, String, u64)>,
) -> Result<(), String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .map_err(|error| format!("build_manifest: cannot list {}: {error}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("build_manifest: cannot list {}: {error}", dir.display()))?;
    names.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in names {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(error) => {
                return Err(format!(
                    "build_manifest: cannot stat {}: {error}",
                    path.display()
                ))
            }
        };
        if meta.is_dir() {
            let is_symlink = fs::symlink_metadata(&path)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            if !is_symlink && name != ".git" {
                dirs.push((name, path));
            }
        } else {
            files.push((name, path));
        }
    }
    for (_, path) in files {
        let relative = rel(&path, root);
        if relative == "manifest.json" {
            continue;
        }
        let digest = sha256_file(&path)?;
        let bytes = file_bytes(&path)?;
        out.push((relative, digest, bytes));
    }
    for (_, path) in dirs {
        walk_artefacts(root, &path, out)?;
    }
    Ok(())
}

fn artefacts(paths: &ManifestPaths) -> Result<Vec<(String, String, u64)>, String> {
    let mut out = Vec::new();
    walk_artefacts(&paths.root, &paths.root, &mut out)?;
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn utc_now_z() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hour, minute, second
    )
}

pub fn build(paths: &ManifestPaths) -> Result<(), String> {
    let inputs = write_inputs(paths)?;
    let sealed_capture = extract_sealed(paths)?;
    let sealed_subgoals_text = sealed_capture
        .get("subgoals")
        .map(py_int_text)
        .unwrap_or_else(|| "None".to_string());
    let sealed_snapshot_prefix: String = sealed_capture
        .get("snapshot")
        .and_then(|s| s.get("sha256"))
        .and_then(J::as_str)
        .unwrap_or("")
        .chars()
        .take(12)
        .collect();
    let artefacts = artefacts(paths)?;
    let artefacts_json: Vec<J> = artefacts
        .iter()
        .map(|(path, digest, bytes)| {
            J::obj(vec![
                ("path".to_string(), J::str(path)),
                ("sha256".to_string(), J::str(digest)),
                ("bytes".to_string(), J::uint(*bytes)),
            ])
        })
        .collect();
    let manifest = J::obj(vec![
        (
            "schema".to_string(),
            J::str("tekmerion-discovery-001/manifest@1"),
        ),
        ("root".to_string(), J::str("tekmerion-discovery-001")),
        ("generated_utc".to_string(), J::str(utc_now_z())),
        (
            "inputs".to_string(),
            J::str(rel(&paths.inputs_json(), &paths.root)),
        ),
        ("sealed_capture".to_string(), sealed_capture),
        ("artefacts".to_string(), J::Arr(artefacts_json)),
    ]);
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(paths.manifest(), text.as_bytes()).map_err(|error| {
        format!(
            "build_manifest: cannot write {}: {error}",
            paths.manifest().display()
        )
    })?;

    println!(
        "manifest: wrote {} ({} artefacts, sealed subgoals={}, snapshot={})",
        rel(&paths.manifest(), &paths.root),
        artefacts.len(),
        sealed_subgoals_text,
        sealed_snapshot_prefix
    );
    let input_prefix = |key: &str| -> String {
        match inputs.get(key).and_then(|v| v.get("sha256")) {
            Some(J::Str(text)) => text.chars().take(12).collect(),
            _ => "absent".to_string(),
        }
    };
    println!(
        "inputs: object={} query={}",
        input_prefix("object"),
        input_prefix("query")
    );
    Ok(())
}

fn py_int_text(value: &J) -> String {
    match value {
        J::Int(v) => v.to_string(),
        J::UInt(v) => v.to_string(),
        J::BigInt(text) => text.clone(),
        other => other.py_str(),
    }
}

fn int_field(value: &J) -> Option<J> {
    match value {
        J::Int(v) => Some(J::int(*v)),
        J::UInt(v) => Some(J::uint(*v)),
        J::BigInt(text) => Some(J::BigInt(text.clone())),
        _ => None,
    }
}

fn text_field(value: &J, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(J::as_str)
        .map(|s| s.to_string())
        .ok_or_else(|| format!("build_manifest: missing string field {key:?}"))
}

pub fn verify(paths: &ManifestPaths) -> Result<i32, String> {
    let manifest_text = read_text_lossy(&paths.manifest())?;
    let manifest = py_json::parse(&manifest_text, ParseOptions::relaxed())
        .map_err(|error| format!("build_manifest: invalid manifest.json: {error:?}"))?;
    let mut ok = true;

    let artefacts = manifest
        .get("artefacts")
        .and_then(J::as_arr)
        .ok_or_else(|| "build_manifest: manifest missing artefacts array".to_string())?;
    for entry in artefacts {
        let relative = text_field(entry, "path")?;
        let expected_sha = text_field(entry, "sha256")?;
        let expected_bytes = entry
            .get("bytes")
            .and_then(int_field)
            .ok_or_else(|| format!("build_manifest: artefact {relative:?} missing bytes"))?;
        let path = safe_join(&paths.root, &relative)?;
        if !path.is_file() {
            println!("MISSING  {}", relative);
            ok = false;
            continue;
        }
        let digest = sha256_file(&path)?;
        let bytes = file_bytes(&path)?;
        if digest != expected_sha || py_int_text(&expected_bytes) != bytes.to_string() {
            println!(
                "MISMATCH {}: expected {}/{} got {}/{}",
                relative,
                expected_sha,
                py_int_text(&expected_bytes),
                digest,
                bytes
            );
            ok = false;
        }
    }

    let inputs_rel = text_field(&manifest, "inputs")?;
    let inputs_path = safe_join(&paths.root, &inputs_rel)?;
    let inputs_text = read_text_lossy(&inputs_path)?;
    let inputs = py_json::parse(&inputs_text, ParseOptions::relaxed())
        .map_err(|error| format!("build_manifest: invalid inputs json: {error:?}"))?;
    for key in ["object", "query"] {
        let entry = inputs
            .get(key)
            .ok_or_else(|| format!("build_manifest: inputs missing {key:?}"))?;
        let present = entry.get("present").and_then(J::as_bool).unwrap_or(false);
        if !present {
            println!("INPUT ABSENT {} (recorded as absent)", key);
            continue;
        }
        let relative = text_field(entry, "path")?;
        let expected_sha = text_field(entry, "sha256")?;
        let expected_bytes = entry
            .get("bytes")
            .and_then(int_field)
            .ok_or_else(|| format!("build_manifest: input {key} missing bytes"))?;
        let path = safe_join(&paths.repo, &relative)?;
        if !path.is_file() {
            println!("INPUT MISSING {}: {}", key, relative);
            ok = false;
            continue;
        }
        let digest = sha256_file(&path)?;
        let bytes = file_bytes(&path)?;
        if digest != expected_sha || py_int_text(&expected_bytes) != bytes.to_string() {
            println!(
                "INPUT MISMATCH {}: expected {}/{} got {}/{}",
                key,
                expected_sha,
                py_int_text(&expected_bytes),
                digest,
                bytes
            );
            ok = false;
        }
    }

    let sealed_tactic = manifest
        .get("sealed_capture")
        .and_then(|s| s.get("emitted_tactic"))
        .ok_or_else(|| {
            "build_manifest: manifest missing sealed_capture.emitted_tactic".to_string()
        })?;
    let tactic_rel = text_field(sealed_tactic, "path")?;
    let expected_sha = text_field(sealed_tactic, "sha256")?;
    let expected_bytes = sealed_tactic
        .get("bytes")
        .and_then(int_field)
        .ok_or_else(|| "build_manifest: emitted_tactic missing bytes".to_string())?;
    let tactic_path = safe_join(&paths.repo, &tactic_rel)?;
    if tactic_path.is_file() {
        let digest = sha256_file(&tactic_path)?;
        let bytes = file_bytes(&tactic_path)?;
        if digest != expected_sha || py_int_text(&expected_bytes) != bytes.to_string() {
            println!(
                "SEALED MISMATCH {}: expected {}/{} got {}/{}",
                tactic_rel,
                expected_sha,
                py_int_text(&expected_bytes),
                digest,
                bytes
            );
            ok = false;
        } else {
            println!("sealed artefact OK: {} {} {}", tactic_rel, digest, bytes);
        }
    } else {
        println!(
            "sealed artefact absent (recorded hash not recomputed): {}",
            tactic_rel
        );
    }

    let snapshot = manifest
        .get("sealed_capture")
        .and_then(|s| s.get("snapshot"))
        .ok_or_else(|| "build_manifest: manifest missing sealed_capture.snapshot".to_string())?;
    let snap_sha = text_field(snapshot, "sha256")?;
    let snap_bytes = snapshot
        .get("bytes")
        .and_then(int_field)
        .map(|v| py_int_text(&v))
        .unwrap_or_else(|| "None".to_string());
    println!(
        "snapshot recorded: {} {} (no standalone file)",
        snap_sha, snap_bytes
    );

    if ok {
        println!("manifest verify: OK ({} artefacts)", artefacts.len());
        Ok(0)
    } else {
        println!("manifest verify: FAILED");
        Ok(1)
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let paths = match ManifestPaths::resolve() {
        Ok(paths) => paths,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    let result = if argv
        .first()
        .map(|arg| arg == "--verify" || arg == "-v")
        .unwrap_or(false)
    {
        verify(&paths)
    } else {
        build(&paths).map(|_| 0)
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_capture_outcome_and_tactic_line() {
        let text = "header\nemitted tactic: /x bytes=123 sha256=0000000000000000000000000000000000000000000000000000000000000000\nCAPTURE_OUTCOME={\"outcome\":\"Residual\",\"problem\":\"p\",\"attempt\":\"a\",\"subgoals\":5,\"snapshot_sha256\":\"s\",\"snapshot_bytes\":7,\"verified_close\":false}\n";
        assert_eq!(
            extract_capture_outcome_json(text).unwrap(),
            "{\"outcome\":\"Residual\",\"problem\":\"p\",\"attempt\":\"a\",\"subgoals\":5,\"snapshot_sha256\":\"s\",\"snapshot_bytes\":7,\"verified_close\":false}"
        );
        let (bytes, digest) = extract_emitted_tactic_line(text).unwrap();
        assert_eq!(bytes, 123);
        assert_eq!(digest.len(), 64);
    }
}
