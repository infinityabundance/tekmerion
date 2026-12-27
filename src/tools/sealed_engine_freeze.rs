//! Native port of `tools/freeze_sealed_engine.py` (T11.131.6b).
//!
//! T11.139.25 extends the freeze document (schema
//! `sealed-engine-freeze/v2`) to bind:
//!
//! * the complete transitive source closure actually loaded at proof
//!   construction time, derived from the authoritative loader/route
//!   definitions in `src/tools/emit.rs`, `src/tools/inline_answer.rs` and
//!   `src/tools/arith_derive/*.rs` (not a hand-maintained `bridge*.ml` glob);
//! * effective inference configuration values and defaults extracted from the
//!   loaded bridge sources and the compiled emitter source;
//! * immutable target/expected-statement/artifact-binding identities;
//! * execution-environment identities; and
//! * declared resource conditions (caps, timeouts, worker configuration)
//!   extracted from the wrapper scripts.
//!
//! Verification is fail-closed and reports field-level differences.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const SCHEMA: &str = "sealed-engine-freeze/v2";
pub const LEGACY_SCHEMA: &str = "sealed-engine-freeze/v1";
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

/// Immutable target / expected-statement / artifact-binding inputs.
pub const TARGET_IDENTITY_RECORDS: [(&str, &str); 8] = [
    ("sealed_targets", "research/sealed/targets.json"),
    ("sealed_queries", "research/sealed/queries.json"),
    (
        "sealed_harness_manifest",
        "research/sealed/harness-manifest.json",
    ),
    (
        "expected_statements",
        "research/axis-a/expected-statements.csv",
    ),
    ("artifact_bindings", "research/axis-a/artifact-bindings.csv"),
    (
        "reserve_target_contracts",
        "research/axis-a/reserve-target-contracts-v4.json",
    ),
    (
        "proof_spec_digests",
        "research/sealed/proof-spec-digests.json",
    ),
    ("problems_corpus", ".bench/problems.json"),
];

/// Execution-environment identities beyond the kernel/HOL/toolchain pins.
pub const EXECUTION_ENVIRONMENT_RECORDS: [(&str, &str); 2] = [
    ("ocamlc", ".bench/hol-light-stamp3/_opam/bin/ocamlc"),
    (
        "common_for_hollight",
        ".bench/s2n-bignum/common/for_hollight.ml",
    ),
];

/// Wrapper scripts that declare the proof-construction/verification resource
/// conditions whose effective default values are recorded explicitly.
pub const RESOURCE_SCRIPTS: [(&str, &str); 5] = [
    ("sealed_capture", "tools/sealed_capture.sh"),
    ("capture_emitted", "tools/capture_emitted.sh"),
    ("cap_cargo_direct", "tools/cap_cargo_direct.sh"),
    ("cap_cargo", "tools/cap_cargo.sh"),
    ("cap", "tools/cap.sh"),
];

const EMIT_SOURCE: &str = include_str!("emit.rs");
const INLINE_ANSWER_SOURCE: &str = include_str!("inline_answer.rs");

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

fn records_obj(root: &Path, pairs: &[(&str, &str)]) -> PValue {
    PValue::obj(
        pairs
            .iter()
            .map(|(key, rel)| (*key, record(root, rel)))
            .collect(),
    )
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

// ---------------------------------------------------------------------------
// Authoritative loaded construction-source closure (T11.139.25)
// ---------------------------------------------------------------------------

/// Ocaml `(* ... *)` comment stripper (nested), preserving string literals and
/// newlines.  String contents are kept so env-var scans still see them.
fn strip_ocaml_comments(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut in_backtick = false;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        if depth > 0 {
            if ch == '(' && next == Some('*') {
                depth += 1;
                i += 2;
                continue;
            }
            if ch == '*' && next == Some(')') {
                depth -= 1;
                i += 2;
                continue;
            }
            if ch == '\n' {
                out.push('\n');
            }
            i += 1;
            continue;
        }
        if in_string {
            out.push(ch);
            if ch == '\\' {
                if let Some(n) = next {
                    out.push(n);
                    i += 2;
                    continue;
                }
            }
            if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if in_backtick {
            out.push(ch);
            if ch == '\\' {
                if let Some(n) = next {
                    out.push(n);
                    i += 2;
                    continue;
                }
            }
            if ch == '`' {
                in_backtick = false;
            }
            i += 1;
            continue;
        }
        if ch == '(' && next == Some('*') {
            depth = 1;
            i += 2;
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '`' {
            // HOL Light backtick quotations can contain `(*` / `*)`
            // sequences (for example the multiplicative operator term).
            in_backtick = true;
            out.push(ch);
            i += 1;
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// Extract simple double-quoted string literals from a code fragment (line
/// comments skipped; escapes resolved).
fn string_literals(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if bytes[i] == b'"' {
            i += 1;
            let mut literal = String::new();
            while i < bytes.len() {
                let byte = bytes[i];
                if byte == b'\\' && i + 1 < bytes.len() {
                    let escaped = bytes[i + 1];
                    match escaped {
                        b'"' => literal.push('"'),
                        b'\\' => literal.push('\\'),
                        b'n' => literal.push('\n'),
                        b't' => literal.push('\t'),
                        b'r' => literal.push('\r'),
                        other => literal.push(other as char),
                    }
                    i += 2;
                    continue;
                }
                if byte == b'"' {
                    i += 1;
                    break;
                }
                literal.push(byte as char);
                i += 1;
            }
            out.push(literal);
            continue;
        }
        i += 1;
    }
    out
}

fn between_after<'a>(source: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let at = source.find(start)? + start.len();
    let rest = &source[at..];
    let close = rest.find(end)?;
    Some(&rest[..close])
}

fn route_support_definition() -> Result<&'static str, String> {
    let marker = "pub fn route_support_sources";
    let at = EMIT_SOURCE
        .find(marker)
        .ok_or_else(|| "emit.rs: route_support_sources definition not found".to_string())?;
    let rest = &EMIT_SOURCE[at..];
    let end = rest
        .find("\n}")
        .ok_or_else(|| "emit.rs: route_support_sources end not found".to_string())?;
    Ok(&rest[..end + 2])
}

fn resolve_source_path(root: &Path, spec: &str) -> Option<String> {
    let spec_path = Path::new(spec);
    if spec_path.is_absolute() {
        let rel = spec_path.strip_prefix(root).ok()?;
        if spec_path.is_file() {
            return Some(rel.to_string_lossy().replace('\\', "/"));
        }
        return None;
    }
    let bases = [
        root.to_path_buf(),
        root.join(".bench/hol-light"),
        root.join(".bench/s2n-bignum"),
        root.join(".bench/hol-light-stamp3"),
    ];
    for base in bases {
        let candidate = base.join(spec_path);
        if candidate.is_file() {
            if let Ok(rel) = candidate.strip_prefix(root) {
                return Some(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    None
}

fn directive_paths(stripped: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in stripped.lines() {
        let trimmed = line.trim();
        let rest = if let Some(r) = trimmed.strip_prefix("loadt") {
            r
        } else if let Some(r) = trimmed.strip_prefix("needs") {
            r
        } else if let Some(r) = trimmed.strip_prefix("#use") {
            r
        } else if let Some(r) = trimmed.strip_prefix("#load") {
            r
        } else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some(open) = rest.find('"') {
            if let Some(close) = rest[open + 1..].find('"') {
                out.push(rest[open + 1..open + 1 + close].to_string());
            }
        }
    }
    out
}

/// Derive the complete transitive loaded construction-source closure from the
/// authoritative loader/route definitions (compiled constants plus the
/// loader source embedded above), then follow any `loadt`/`needs`/`#use`/
/// `#load` directives in those files.
pub fn construction_source_paths(root: &Path) -> Result<Vec<String>, String> {
    let mut paths: BTreeSet<String> = BTreeSet::new();

    // 1. ANSWER_SOURCES: compiled constant and the authoritative source block.
    for path in crate::tools::emit::ANSWER_SOURCES {
        paths.insert((*path).to_string());
    }
    if let Some(block) = between_after(EMIT_SOURCE, "pub const ANSWER_SOURCES: &[&str] = &[", "];")
    {
        for literal in string_literals(block) {
            if literal.ends_with(".ml") {
                paths.insert(literal);
            }
        }
    }

    // 2. route_support_sources: every branch. Paths are parsed from the
    // authoritative function body and, for each marker token found there, the
    // compiled route predicate is also consulted.
    let route_body = route_support_definition()?;
    for literal in string_literals(route_body) {
        if literal.starts_with("tools/") && literal.ends_with(".ml") {
            paths.insert(literal);
        } else if literal.starts_with("BRIDGE_") {
            for path in crate::tools::emit::route_support_sources(&literal) {
                paths.insert((*path).to_string());
            }
        }
    }

    // 3. inline_answer.rs source list (same five files; kept for completeness).
    if let Some(block) = between_after(INLINE_ANSWER_SOURCE, "const SOURCES: [&str; 5] = [", "];") {
        for literal in string_literals(block) {
            if literal.ends_with(".ml") {
                paths.insert(literal);
            }
        }
    }

    // 4. arith_derive loaded library scripts (compiled constants).
    for path in [
        crate::tools::arith_derive::MADD_CORE_SCRIPT,
        crate::tools::arith_derive::MADD_PRELUDE_SCRIPT,
        crate::tools::arith_derive::MADD_PRELUDE_X86_SCRIPT,
        crate::tools::arith_derive::MADD_BRIDGE_X86_SCRIPT,
        crate::tools::arith_derive::CMADD_LIBRARY_SCRIPT,
        crate::tools::arith_derive::CMADD_TACTIC_TEMPLATE,
    ] {
        paths.insert(path.to_string());
    }

    // 5. Transitive directives in any loaded source.
    let mut queue: Vec<String> = paths.iter().cloned().collect();
    let mut scanned: BTreeSet<String> = BTreeSet::new();
    while let Some(rel) = queue.pop() {
        if !scanned.insert(rel.clone()) {
            continue;
        }
        let path = root.join(&rel);
        if !path.is_file() {
            continue;
        }
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let stripped = strip_ocaml_comments(&text);
        for spec in directive_paths(&stripped) {
            if !spec.ends_with(".ml") {
                continue;
            }
            let resolved = resolve_source_path(root, &spec).ok_or_else(|| {
                format!(
                    "transitive include {spec:?} referenced by {rel} not found under repository"
                )
            })?;
            if paths.insert(resolved.clone()) {
                queue.push(resolved);
            }
        }
    }

    Ok(paths.into_iter().collect())
}

fn closure_material(entries: &[PValue]) -> String {
    let mut material = String::new();
    for entry in entries {
        let path = entry.get_str("path").unwrap_or("");
        let present = if entry.get_bool("present").unwrap_or(false) {
            "1"
        } else {
            "0"
        };
        let bytes = entry
            .get_i64("bytes")
            .map(|value| value.to_string())
            .unwrap_or_else(|| "null".to_string());
        let digest = entry.get_str("sha256").unwrap_or("null");
        material.push_str(&format!("{path}\0{present}\0{bytes}\0{digest}\n"));
    }
    material
}

fn construction_sources_block(root: &Path) -> Result<(PValue, PValue, PValue, String), String> {
    let paths = construction_source_paths(root)?;
    let mut entries: Vec<PValue> = paths.iter().map(|path| record(root, path)).collect();
    entries.sort_by(|a, b| {
        a.get_str("path")
            .unwrap_or("")
            .cmp(b.get_str("path").unwrap_or(""))
    });
    let count = PValue::int(entries.len() as i64);
    let digest = sha256::hex(closure_material(&entries).as_bytes());
    Ok((
        PValue::Arr(entries),
        count,
        PValue::str(digest.clone()),
        digest,
    ))
}

// ---------------------------------------------------------------------------
// Effective inference configuration (T11.139.25)
// ---------------------------------------------------------------------------

fn parse_ocaml_int_constants(stripped: &str) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for line in stripped.lines() {
        if !line.starts_with("let ") {
            continue;
        }
        let rest = &line["let ".len()..];
        let Some((name, rhs)) = rest.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if !name.starts_with("fwd_")
            || name.len() <= 4
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            continue;
        }
        let mut value = rhs.trim();
        if let Some(inner) = value.strip_suffix(";;") {
            value = inner.trim();
        }
        if value.is_empty() || !value.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if let Ok(number) = value.parse::<i64>() {
            out.insert(name.to_string(), number);
        }
    }
    out
}

fn parse_mask_pairs_default(stripped: &str) -> Result<bool, String> {
    let start = stripped
        .find("let fwd_disable_mask_pairs")
        .ok_or_else(|| "tools/bridge_fwd_mont.ml: fwd_disable_mask_pairs not found".to_string())?;
    let rest = &stripped[start..];
    let end = rest.find(";;").ok_or_else(|| {
        "tools/bridge_fwd_mont.ml: fwd_disable_mask_pairs not terminated".to_string()
    })?;
    let block = &rest[..end];
    if !block.contains("TEKMERION_FWD_DISABLE_MASK_PAIRS") || !block.contains("<> \"0\"") {
        return Err(
            "tools/bridge_fwd_mont.ml: TEKMERION_FWD_DISABLE_MASK_PAIRS switch text changed"
                .to_string(),
        );
    }
    let tail = block
        .split_once("with Not_found ->")
        .map(|(_, tail)| tail.trim_start())
        .ok_or_else(|| {
            "tools/bridge_fwd_mont.ml: fwd_disable_mask_pairs Not_found default not found"
                .to_string()
        })?;
    if tail.starts_with("true") {
        Ok(true)
    } else if tail.starts_with("false") {
        Ok(false)
    } else {
        Err("tools/bridge_fwd_mont.ml: fwd_disable_mask_pairs default is not a bool".to_string())
    }
}

fn first_quoted(text: &str) -> Option<String> {
    let open = text.find('"')?;
    let close = text[open + 1..].find('"')?;
    Some(text[open + 1..open + 1 + close].to_string())
}

fn parse_ocaml_string_default(
    stripped: &str,
    let_name: &str,
    env_name: &str,
) -> Result<String, String> {
    let marker = format!("let {let_name}");
    let start = stripped
        .find(&marker)
        .ok_or_else(|| format!("OCaml definition {let_name} not found"))?;
    let rest = &stripped[start..];
    let end = rest
        .find(";;")
        .ok_or_else(|| format!("OCaml definition {let_name} not terminated"))?;
    let block = &rest[..end];
    if !block.contains(env_name) {
        return Err(format!(
            "OCaml definition {let_name} no longer reads {env_name}"
        ));
    }
    let tail = block
        .split_once("with Not_found ->")
        .map(|(_, tail)| tail)
        .ok_or_else(|| format!("OCaml definition {let_name} has no Not_found default"))?;
    first_quoted(tail).ok_or_else(|| format!("OCaml definition {let_name} default is not a string"))
}

fn ocaml_env_vars(stripped: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in stripped.lines() {
        let mut search = 0usize;
        while let Some(pos) = line[search..].find("Sys.getenv") {
            let rest = &line[search + pos + "Sys.getenv".len()..];
            if let Some(name) = first_quoted(rest) {
                if name.starts_with("TEKMERION_")
                    && name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                {
                    out.insert(name);
                }
            }
            search += pos + "Sys.getenv".len();
        }
    }
    out
}

fn is_env_name(text: &str) -> bool {
    text.starts_with("TEKMERION_")
        && text.len() > "TEKMERION_".len()
        && text
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn emitter_env_vars_from_source(source: &str) -> Result<Vec<String>, String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    for raw in source.lines() {
        let line = raw.trim();
        if line.starts_with("//") {
            continue;
        }
        let relevant = line.contains("std::env::var")
            || line.contains("std::env::var_os")
            || line.contains("_ENV: &str")
            || line.contains("PROBLEMS_ENV");
        if !relevant {
            continue;
        }
        for literal in string_literals(line) {
            if is_env_name(&literal) {
                out.insert(literal);
            }
        }
    }
    if out.is_empty() {
        return Err("emit.rs: no emitter environment variables extracted".to_string());
    }
    Ok(out.into_iter().collect())
}

fn require_source(snippet: &str) -> Result<(), String> {
    if EMIT_SOURCE.contains(snippet) {
        Ok(())
    } else {
        Err(format!(
            "emit.rs: expected effective-default source snippet not found: {snippet:?}"
        ))
    }
}

fn break_mode_name(mode: crate::tools::emit::BreakMode) -> &'static str {
    use crate::tools::emit::BreakMode;
    match mode {
        BreakMode::Off => "off",
        BreakMode::Negate => "negate",
        BreakMode::Noop => "noop",
        BreakMode::Absent => "absent",
    }
}

fn emitter_defaults() -> Result<PValue, String> {
    use crate::tools::emit;
    require_source("Err(_) => Ok(SimBackend::Tekmerion),")?;
    require_source("Ok(v) if v.is_empty() || v == \"tekmerion\" => Ok(SimBackend::Tekmerion),")?;
    require_source("std::env::var(DEPENDENCY_ASSEMBLY_ENV).ok().as_deref() == Some(\"1\")")?;
    require_source("std::env::var(DEPENDENCY_NONEMPTY_ENV).ok().as_deref() == Some(\"1\")")?;
    Ok(PValue::obj(vec![
        ("sim_backend", PValue::str("tekmerion")),
        ("strict_p3", PValue::Bool(emit::strict_p3_flag(None))),
        ("strict_acc", PValue::Bool(emit::strict_acc_flag(None))),
        ("strict_zt", PValue::Bool(emit::strict_zt_flag(None))),
        ("strict_cert", PValue::Bool(emit::strict_cert_flag(None))),
        (
            "break_zt",
            PValue::str(break_mode_name(emit::break_mode(None))),
        ),
        (
            "break_p3",
            PValue::str(break_mode_name(emit::break_mode(None))),
        ),
        (
            "break_acc",
            PValue::str(break_mode_name(emit::break_mode(None))),
        ),
        (
            "break_cert",
            PValue::str(break_mode_name(emit::break_mode(None))),
        ),
        (
            "dsfb_baseline",
            PValue::Bool(emit::dsfb_baseline_flag(None)),
        ),
        ("dependency_assembly", PValue::Bool(false)),
        ("dependency_nonempty", PValue::Bool(false)),
        ("partial", PValue::Bool(false)),
        ("muladd_answer", PValue::Bool(false)),
        ("madd_prologue_unguarded", PValue::Bool(false)),
        ("alg_close", PValue::Null),
        ("problems_env", PValue::Null),
        ("loop_conjuncts", PValue::str("all")),
    ]))
}

fn effective_inference_config(root: &Path) -> Result<PValue, String> {
    let fwd_path = root.join("tools/bridge_fwd_mont.ml");
    let fwd_src = fs::read_to_string(&fwd_path)
        .map_err(|error| format!("{}: {error}", fwd_path.display()))?;
    let fwd_stripped = strip_ocaml_comments(&fwd_src);
    let constants = parse_ocaml_int_constants(&fwd_stripped);
    if !constants.contains_key("fwd_split_limit") {
        return Err("tools/bridge_fwd_mont.ml: fwd_split_limit not found".to_string());
    }
    if !constants.contains_key("fwd_wc_sim_samples") {
        return Err("tools/bridge_fwd_mont.ml: fwd_wc_sim_samples not found".to_string());
    }
    let mask_pairs_disabled_default = parse_mask_pairs_default(&fwd_stripped)?;

    let bridge_path = root.join("tools/bridge.ml");
    let bridge_src = fs::read_to_string(&bridge_path)
        .map_err(|error| format!("{}: {error}", bridge_path.display()))?;
    let bridge_stripped = strip_ocaml_comments(&bridge_src);
    let slice_control_default = parse_ocaml_string_default(
        &bridge_stripped,
        "bridge_slice_control",
        "TEKMERION_SLICE_CONTROL",
    )?;

    let mut bridge_env_vars: BTreeSet<String> = BTreeSet::new();
    for rel in construction_source_paths(root)? {
        let path = root.join(&rel);
        if let Ok(text) = fs::read_to_string(&path) {
            let stripped = strip_ocaml_comments(&text);
            for name in ocaml_env_vars(&stripped) {
                bridge_env_vars.insert(name);
            }
        }
    }

    let emitter_env_vars = emitter_env_vars_from_source(EMIT_SOURCE)?;
    let emitter_defaults = emitter_defaults()?;

    Ok(PValue::obj(vec![
        (
            "authority",
            PValue::obj(vec![
                (
                    "bridge_numeric_constants",
                    PValue::str("tools/bridge_fwd_mont.ml (extracted top-level fwd_* integer constants)"),
                ),
                (
                    "bridge_switches",
                    PValue::str("tools/bridge_fwd_mont.ml fwd_disable_mask_pairs default; tools/bridge.ml bridge_slice_control default; Sys.getenv scan of loaded construction sources"),
                ),
                (
                    "emitter",
                    PValue::str("src/tools/emit.rs embedded at freeze time (env names and effective defaults)"),
                ),
            ]),
        ),
        (
            "bridge_numeric_constants",
            PValue::Obj(
                constants
                    .into_iter()
                    .map(|(name, value)| (name, PValue::int(value)))
                    .collect(),
            ),
        ),
        (
            "bridge_switches",
            PValue::obj(vec![
                (
                    "fwd_disable_mask_pairs_default",
                    PValue::Bool(mask_pairs_disabled_default),
                ),
                (
                    "mask_pairs_enabled_when_unset",
                    PValue::Bool(!mask_pairs_disabled_default),
                ),
                (
                    "bridge_slice_control_default",
                    PValue::str(slice_control_default),
                ),
                (
                    "bridge_env_vars",
                    PValue::Arr(bridge_env_vars.into_iter().map(PValue::str).collect()),
                ),
            ]),
        ),
        (
            "emitter_env_vars",
            PValue::Arr(emitter_env_vars.into_iter().map(PValue::str).collect()),
        ),
        ("emitter_defaults", emitter_defaults),
    ]))
}

// ---------------------------------------------------------------------------
// Resource conditions (T11.139.25)
// ---------------------------------------------------------------------------

fn extract_shell_default(text: &str, marker: &str, source: &str) -> Result<String, String> {
    let at = text
        .find(marker)
        .ok_or_else(|| format!("{source}: resource default marker {marker:?} not found"))?;
    let rest = &text[at + marker.len()..];
    let end = rest
        .find('}')
        .ok_or_else(|| format!("{source}: resource default {marker:?} not terminated"))?;
    let value = rest[..end].trim();
    if value.is_empty() {
        return Err(format!("{source}: resource default {marker:?} is empty"));
    }
    Ok(value.to_string())
}

fn parse_i64_default(value: &str, label: &str) -> Result<i64, String> {
    value
        .parse::<i64>()
        .map_err(|_| format!("resource condition {label} is not an integer: {value:?}"))
}

fn resource_conditions(root: &Path) -> Result<PValue, String> {
    let capture_path = root.join("tools/sealed_capture.sh");
    let capture = fs::read_to_string(&capture_path)
        .map_err(|error| format!("{}: {error}", capture_path.display()))?;
    let capture_cap = extract_shell_default(
        &capture,
        "TEKMERION_CAPTURE_CAP:-",
        "tools/sealed_capture.sh",
    )?;
    let capture_timeout = parse_i64_default(
        &extract_shell_default(
            &capture,
            "TEKMERION_CAPTURE_TIMEOUT:-",
            "tools/sealed_capture.sh",
        )?,
        "proof_capture_timeout_default_s",
    )?;

    let emitted_path = root.join("tools/capture_emitted.sh");
    let emitted = fs::read_to_string(&emitted_path)
        .map_err(|error| format!("{}: {error}", emitted_path.display()))?;
    let emitted_cap = extract_shell_default(
        &emitted,
        "TEKMERION_CAPTURE_CAP:-",
        "tools/capture_emitted.sh",
    )?;
    let emitted_timeout = parse_i64_default(
        &extract_shell_default(
            &emitted,
            "TEKMERION_CAPTURE_TIMEOUT:-",
            "tools/capture_emitted.sh",
        )?,
        "capture_emitted_timeout_default_s",
    )?;

    let direct_path = root.join("tools/cap_cargo_direct.sh");
    let direct = fs::read_to_string(&direct_path)
        .map_err(|error| format!("{}: {error}", direct_path.display()))?;
    let cargo_cap = extract_shell_default(
        &direct,
        "TEKMERION_CARGO_CAP:-",
        "tools/cap_cargo_direct.sh",
    )?;
    let cargo_timeout = parse_i64_default(
        &extract_shell_default(
            &direct,
            "TEKMERION_CARGO_TIMEOUT:-",
            "tools/cap_cargo_direct.sh",
        )?,
        "cargo_timeout_default_s",
    )?;

    let cargo_path = root.join("tools/cap_cargo.sh");
    let cargo = fs::read_to_string(&cargo_path)
        .map_err(|error| format!("{}: {error}", cargo_path.display()))?;
    let jobs = parse_i64_default(
        &extract_shell_default(&cargo, "CARGO_BUILD_JOBS:=", "tools/cap_cargo.sh")?,
        "cargo_build_jobs",
    )?;
    let threads = parse_i64_default(
        &extract_shell_default(&cargo, "RUST_TEST_THREADS:=", "tools/cap_cargo.sh")?,
        "rust_test_threads",
    )?;

    let cap_path = root.join("tools/cap.sh");
    let cap = fs::read_to_string(&cap_path)
        .map_err(|error| format!("{}: {error}", cap_path.display()))?;
    if !cap.contains("flock -n") || !cap.contains(".heavy.lock") {
        return Err(
            "tools/cap.sh: single heavy-session lock text changed; worker policy unverified"
                .to_string(),
        );
    }

    Ok(PValue::obj(vec![
        ("proof_memory_cap_default", PValue::str(capture_cap)),
        (
            "proof_capture_timeout_default_s",
            PValue::int(capture_timeout),
        ),
        (
            "capture_emitted_memory_cap_default",
            PValue::str(emitted_cap),
        ),
        (
            "capture_emitted_timeout_default_s",
            PValue::int(emitted_timeout),
        ),
        ("cargo_memory_cap_default", PValue::str(cargo_cap)),
        ("cargo_timeout_default_s", PValue::int(cargo_timeout)),
        ("cargo_build_jobs", PValue::int(jobs)),
        ("rust_test_threads", PValue::int(threads)),
        ("single_heavy_session_lock", PValue::Bool(true)),
        ("worker_policy", PValue::str("sequential_one_heavy_session")),
        ("sources", records_obj(root, &RESOURCE_SCRIPTS)),
    ]))
}

// ---------------------------------------------------------------------------
// Document build
// ---------------------------------------------------------------------------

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

    let (sources_arr, source_count, source_digest, _) = construction_sources_block(root)?;
    let inference = effective_inference_config(root)?;
    let target_identity = records_obj(root, &TARGET_IDENTITY_RECORDS);
    let execution_environment = records_obj(root, &EXECUTION_ENVIRONMENT_RECORDS);
    let resource = resource_conditions(root)?;

    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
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
        ("construction_sources", sources_arr),
        ("construction_source_count", source_count),
        ("construction_source_closure_sha256", source_digest),
        ("inference_config", inference),
        ("target_identity", target_identity),
        ("execution_environment", execution_environment),
        ("resource_conditions", resource),
        ("egress", PValue::str("unverified")),
        (
            "note",
            PValue::str(
                "This file pins the permitted engine, library, kernel scripts, dependency closure, loaded construction-source closure, effective inference configuration, target/expected-statement identities, execution environment and resource conditions. Egress of these bytes off the host is not verified here.",
            ),
        ),
    ]))
}

/// Build the current freeze document for `root` (used by tests and verification).
pub fn build_document_for_root(root: &Path) -> Result<PValue, String> {
    build_document(root)
}

// ---------------------------------------------------------------------------
// Fail-closed verification (T11.139.25)
// ---------------------------------------------------------------------------

fn compact(value: &PValue) -> String {
    value.dumps_compact(true, true)
}

fn diff_values(path: &str, recorded: &PValue, current: &PValue, errors: &mut Vec<String>) {
    if recorded == current {
        return;
    }
    match (recorded, current) {
        (PValue::Obj(rec), PValue::Obj(cur)) => {
            let mut keys: BTreeSet<String> = BTreeSet::new();
            for (key, _) in rec {
                keys.insert(key.clone());
            }
            for (key, _) in cur {
                keys.insert(key.clone());
            }
            for key in keys {
                let rec_value = rec.iter().find(|(k, _)| *k == key).map(|(_, v)| v);
                let cur_value = cur.iter().find(|(k, _)| *k == key).map(|(_, v)| v);
                let child = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match (rec_value, cur_value) {
                    (Some(r), Some(c)) => diff_values(&child, r, c, errors),
                    (None, Some(_)) => errors.push(format!(
                        "{child}: missing from the recorded freeze (new effective value)"
                    )),
                    (Some(_), None) => errors.push(format!(
                        "{child}: recorded in the freeze but absent from the current effective state"
                    )),
                    (None, None) => {}
                }
            }
        }
        (PValue::Arr(rec), PValue::Arr(cur)) => {
            if rec.len() != cur.len() {
                errors.push(format!(
                    "{path}: recorded entries={} current entries={}",
                    rec.len(),
                    cur.len()
                ));
            }
            for (index, (r, c)) in rec.iter().zip(cur.iter()).enumerate() {
                diff_values(&format!("{path}[{index}]"), r, c, errors);
            }
        }
        _ => errors.push(format!(
            "{path}: recorded={} current={}",
            compact(recorded),
            compact(current)
        )),
    }
}

fn compare_construction_sources(recorded: &PValue, current: &PValue, errors: &mut Vec<String>) {
    let (Some(rec), Some(cur)) = (recorded.as_arr(), current.as_arr()) else {
        errors.push("construction_sources: not an array".to_string());
        return;
    };
    let mut rec_map: BTreeMap<String, &PValue> = BTreeMap::new();
    let mut cur_map: BTreeMap<String, &PValue> = BTreeMap::new();
    for entry in rec {
        let path = entry.get_str("path").unwrap_or("").to_string();
        if rec_map.insert(path.clone(), entry).is_some() {
            errors.push(format!(
                "construction_sources: duplicate recorded path (loaded closure must list each source once): {path}"
            ));
        }
    }
    for entry in cur {
        let path = entry.get_str("path").unwrap_or("").to_string();
        if cur_map.insert(path.clone(), entry).is_some() {
            errors.push(format!(
                "construction_sources: duplicate current closure path: {path}"
            ));
        }
    }
    for (path, cur_entry) in &cur_map {
        match rec_map.get(path) {
            None => errors.push(format!(
                "construction_sources: unbound loaded source not recorded in freeze: {path}"
            )),
            Some(rec_entry) => {
                if *rec_entry != *cur_entry {
                    let rec_present = rec_entry.get_bool("present").unwrap_or(false);
                    let cur_present = cur_entry.get_bool("present").unwrap_or(false);
                    if rec_present && !cur_present {
                        errors.push(format!(
                            "construction_sources: bound source removed or missing: {path}"
                        ));
                    }
                    diff_values(
                        &format!("construction_sources[{path}]"),
                        rec_entry,
                        cur_entry,
                        errors,
                    );
                }
            }
        }
    }
    for path in rec_map.keys() {
        if !cur_map.contains_key(path) {
            errors.push(format!(
                "construction_sources: recorded source is not in the current loaded closure: {path}"
            ));
        }
    }
}

/// Verify a recorded freeze document against the current tree. Returns all
/// fail-closed differences; an empty result means the freeze is complete and
/// matches the authoritative loader/config/target/resource state.
pub fn verify_document(root: &Path, recorded: &PValue) -> Result<(), Vec<String>> {
    let mut errors = Vec::new();
    let fresh = match build_document(root) {
        Ok(doc) => doc,
        Err(error) => return Err(vec![format!("cannot build current freeze: {error}")]),
    };
    let rec_schema = recorded.get_str("schema").unwrap_or("");
    let cur_schema = fresh.get_str("schema").unwrap_or("");
    if rec_schema != cur_schema {
        errors.push(format!(
            "schema: recorded={rec_schema:?} current={cur_schema:?} (legacy schema {LEGACY_SCHEMA:?} is refused fail-closed)"
        ));
    }
    if let (Some(rec), Some(cur)) = (
        recorded.get("construction_sources"),
        fresh.get("construction_sources"),
    ) {
        compare_construction_sources(rec, cur, &mut errors);
    }
    let rec_keys: BTreeSet<String> = recorded
        .as_obj()
        .map(|members| members.iter().map(|(k, _)| k.clone()).collect())
        .unwrap_or_default();
    let cur_keys: BTreeSet<String> = fresh
        .as_obj()
        .map(|members| members.iter().map(|(k, _)| k.clone()).collect())
        .unwrap_or_default();
    for key in rec_keys.union(&cur_keys) {
        if key == "construction_sources" && recorded.get(key).is_some() && fresh.get(key).is_some()
        {
            continue;
        }
        match (recorded.get(key), fresh.get(key)) {
            (Some(rec), Some(cur)) => diff_values(key, rec, cur, &mut errors),
            (None, Some(_)) => errors.push(format!(
                "{key}: missing from the recorded freeze (new effective field)"
            )),
            (Some(_), None) => errors.push(format!(
                "{key}: recorded in the freeze but absent from the current effective state"
            )),
            (None, None) => {}
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Read and verify a freeze document from disk.
pub fn verify_frozen_file(root: &Path, manifest: &Path) -> Result<(), Vec<String>> {
    let recorded = match read_json_pv(manifest) {
        Ok(doc) => doc,
        Err(error) => {
            return Err(vec![format!(
                "cannot read freeze document {}: {error}",
                manifest.display()
            )])
        }
    };
    verify_document(root, &recorded)
}

fn usage() {
    println!("usage: freeze_sealed_engine [-h] [--out OUT]");
    println!("       freeze_sealed_engine --verify [--manifest MANIFEST]");
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let mut out = root.join("research/sealed/frozen.json");
    let mut verify = false;
    let mut manifest = root.join("research/sealed/frozen.json");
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
            "--verify" => verify = true,
            "--manifest" => {
                i += 1;
                if i >= argv.len() {
                    eprintln!("freeze_sealed_engine: error: --manifest requires a value");
                    return 2;
                }
                let candidate = PathBuf::from(&argv[i]);
                manifest = if candidate.is_absolute() {
                    candidate
                } else {
                    root.join(candidate)
                };
            }
            "-h" | "--help" => {
                usage();
                return 0;
            }
            other => {
                eprintln!("freeze_sealed_engine: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        i += 1;
    }
    if verify {
        match verify_frozen_file(&root, &manifest) {
            Ok(()) => {
                println!(
                    "freeze_sealed_engine: verify=ok manifest={}",
                    manifest.display()
                );
                0
            }
            Err(errors) => {
                for error in &errors {
                    eprintln!("freeze_sealed_engine: verify FAIL: {error}");
                }
                println!(
                    "freeze_sealed_engine: verify=fail manifest={} errors={}",
                    manifest.display(),
                    errors.len()
                );
                1
            }
        }
    } else {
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
}
