//! Automatic dev-row freeze-drift census check (T11.120.7).
//! **Not on the verdict path.**
//!
//! Reads only committed dev-corpus metadata (`research/dev-corpus/*/manifest.json`,
//! `sealed-manifest.json`, the committed query/object files named by each row,
//! and `research/sealed/frozen.json`).  Never opens a `.bench` proof path or an
//! answer text.  For every committed dev row it runs the frozen emitter in
//! `--plan-only` mode and reports whether the current freeze can re-emit the
//! row's route/plan without writing an answer.  Refusals are reported as
//! `drifted` with the exact emitter reason; missing or renamed inputs fail
//! closed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::json;
use crate::tools::measurement_util::PValue;

use crate::tools::sha256;
use crate::tools::subprocess::{self, SubprocessOptions};

pub const SCHEMA: &str = "tekmerion.dev-row-freeze-census/2";
pub const TASK: &str = "T11.121.6";
pub const DEFAULT_FROZEN_REL: &str = "research/sealed/frozen.json";
pub const DEFAULT_REPORT_REL: &str =
    "research/receipts/t11_120-measurements/dev_row_freeze_census.json";

pub const CORPUS_DIRS: [&str; 6] = ["cmul", "cmul-real", "mod", "mont", "tomont", "tomont-real"];
pub const SEALED_MANIFEST_CORPORA: [&str; 5] =
    ["cmul", "cmul-real", "mont", "tomont", "tomont-real"];
pub const DEFAULT_EMITTER_TIMEOUT_SECS: u64 = 30;

fn root_dir() -> PathBuf {
    std::env::var("TEKMERION_REPO_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn rel(root: &Path, path: &Path) -> String {
    gov_util::realpath_string(path)
        .strip_prefix(&format!("{}/", gov_util::realpath_string(root)))
        .map(str::to_string)
        .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"))
}

#[derive(Debug, Clone)]
pub struct HandGuidedMark {
    pub task: String,
    pub reason: String,
    pub source: String,
    pub expected_emitter_refusal: String,
    pub metadata_rel: String,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub task: String,
    pub corpus: String,
    pub arch: String,
    pub op: String,
    pub theorem: String,
    pub symbol: String,
    pub manifest_rel: String,
    pub manifest_section: String,
    pub object_rel: String,
    pub query_rel: String,
    pub source_rel: String,
    pub source_sha256_expected: Option<String>,
    pub object_sha256_expected: String,
    pub query_sha256_expected: String,
    pub sealed_manifest_rel: Option<String>,
    pub sealed_status: Option<String>,
    pub sealed_object_sha256_expected: Option<String>,
    pub sealed_statement_sha256_expected: Option<String>,
    pub construction_record_rel: Option<String>,
    pub construction_record_sha256: Option<String>,
    pub construction_record: Option<PValue>,
    pub hand_guided: Option<HandGuidedMark>,
}

pub const HAND_GUIDED_METADATA_FILE: &str = "hand-guided-rows.json";
pub const HAND_GUIDED_SCHEMA: &str = "tekmerion.dev-row-hand-guided/1";

#[derive(Debug, Clone)]
pub struct InputDigest {
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct EmitterInfo {
    pub mode: String,
    pub arm_path: PathBuf,
    pub x86_path: PathBuf,
    pub arm_rel: String,
    pub x86_rel: String,
    pub arm_sha256: String,
    pub x86_sha256: String,
    pub frozen_rel: Option<String>,
    pub frozen_sha256: Option<String>,
}

impl EmitterInfo {
    fn to_pv(&self) -> PValue {
        PValue::obj(vec![
            ("mode", PValue::str(self.mode.clone())),
            (
                "arm",
                PValue::obj(vec![
                    ("path", PValue::str(self.arm_rel.clone())),
                    ("sha256", PValue::str(self.arm_sha256.clone())),
                ]),
            ),
            (
                "x86",
                PValue::obj(vec![
                    ("path", PValue::str(self.x86_rel.clone())),
                    ("sha256", PValue::str(self.x86_sha256.clone())),
                ]),
            ),
            (
                "frozen",
                match &self.frozen_rel {
                    Some(p) => PValue::obj(vec![
                        ("path", PValue::str(p.clone())),
                        (
                            "sha256",
                            PValue::str(self.frozen_sha256.clone().unwrap_or_default()),
                        ),
                    ]),
                    None => PValue::Null,
                },
            ),
        ])
    }
}

fn section_default_arch(corpus: &str, section: &str) -> Option<&'static str> {
    if section.starts_with("x86") {
        return Some("x86");
    }
    match corpus {
        "mod" => Some("x86"),
        "mont" => Some("arm"),
        _ => None,
    }
}

fn row_op(symbol: &str) -> Option<&'static str> {
    if symbol.starts_with("bignum_demont") {
        Some("demont")
    } else if symbol.starts_with("bignum_montmul") {
        Some("montmul")
    } else if symbol.starts_with("bignum_madd") {
        Some("madd")
    } else if symbol.starts_with("bignum_cmul") {
        Some("cmul")
    } else if symbol.starts_with("bignum_mod") {
        Some("mod")
    } else if symbol.starts_with("bignum_tomont") {
        Some("tomont")
    } else {
        None
    }
}

fn walk_rows(
    value: &PValue,
    corpus: &str,
    manifest_rel: &str,
    section: &str,
    arch_hint: Option<&str>,
    rows: &mut Vec<Row>,
) -> Result<(), String> {
    match value {
        PValue::Arr(items) => {
            for item in items {
                walk_rows(item, corpus, manifest_rel, section, arch_hint, rows)?;
            }
        }
        PValue::Obj(members) => {
            let has_row_fields = members.iter().any(|(k, _)| k == "theorem")
                && members.iter().any(|(k, _)| k == "source");
            if has_row_fields {
                let row = PValue::obj(
                    members
                        .iter()
                        .map(|(k, v)| (k.as_str(), v.clone()))
                        .collect(),
                );
                let get = |k: &str| -> Result<String, String> {
                    row.get_str(k)
                        .map(|s| s.to_string())
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| {
                            format!("{manifest_rel}: row in section {section} is missing {k}")
                        })
                };
                let source = get("source")?;
                let theorem = get("theorem")?;
                let source_sha256 = row
                    .get_str("source_sha256")
                    .map(str::to_string)
                    .filter(|s| !s.trim().is_empty());
                if let Some(sha) = &source_sha256 {
                    if !is_hex64(sha) {
                        return Err(format!(
                            "{manifest_rel}: row {theorem} has malformed source digest"
                        ));
                    }
                }
                let query = get("query")?;
                let object = get("object")?;
                let object_sha = get("object_sha256")?;
                let query_sha = get("query_sha256")?;
                if !is_hex64(&object_sha) || !is_hex64(&query_sha) {
                    return Err(format!(
                        "{manifest_rel}: row {theorem} has malformed object/query digest"
                    ));
                }
                let symbol = row
                    .get_str("symbol")
                    .map(str::to_string)
                    .or_else(|| {
                        row.get_str("mc_name")
                            .map(|s| s.strip_suffix("_mc").unwrap_or(s).to_string())
                    })
                    .or_else(|| source.rsplit_once('.').map(|(stem, _)| stem.to_string()))
                    .ok_or_else(|| format!("{manifest_rel}: row {theorem} has no symbol"))?;
                let arch = row
                    .get_str("arch")
                    .map(str::to_string)
                    .or_else(|| arch_hint.map(str::to_string))
                    .or_else(|| section_default_arch(corpus, section).map(str::to_string))
                    .ok_or_else(|| {
                        format!("{manifest_rel}: cannot determine arch for {theorem}")
                    })?;
                let op = row_op(&symbol)
                    .ok_or_else(|| format!("{manifest_rel}: cannot determine op for {symbol}"))?;
                let task = format!("{arch}.{symbol}.{theorem}");
                rows.push(Row {
                    task,
                    corpus: corpus.to_string(),
                    arch,
                    op: op.to_string(),
                    theorem,
                    symbol,
                    manifest_rel: manifest_rel.to_string(),
                    manifest_section: section.to_string(),
                    object_rel: format!("research/dev-corpus/{corpus}/{object}"),
                    query_rel: format!("research/dev-corpus/{corpus}/{query}"),
                    source_rel: format!("research/dev-corpus/{corpus}/{source}"),
                    source_sha256_expected: source_sha256,
                    object_sha256_expected: object_sha,
                    query_sha256_expected: query_sha,
                    sealed_manifest_rel: None,
                    sealed_status: None,
                    sealed_object_sha256_expected: None,
                    sealed_statement_sha256_expected: None,
                    construction_record_rel: None,
                    construction_record_sha256: None,
                    construction_record: None,
                    hand_guided: None,
                });
            } else {
                for (key, child) in members {
                    let next_section = if section.is_empty() {
                        key.clone()
                    } else {
                        format!("{section}.{key}")
                    };
                    let next_hint = if key == "x86" { Some("x86") } else { arch_hint };
                    walk_rows(child, corpus, manifest_rel, &next_section, next_hint, rows)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn collect_rows(root: &Path) -> Result<(Vec<Row>, Vec<InputDigest>), String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut inputs: Vec<InputDigest> = Vec::new();
    for corpus in CORPUS_DIRS {
        let manifest_rel = format!("research/dev-corpus/{corpus}/manifest.json");
        let manifest_path = root.join(&manifest_rel);
        let bytes = fs::read(&manifest_path)
            .map_err(|error| format!("missing-input: {manifest_rel}: {error}"))?;
        inputs.push(InputDigest {
            path: manifest_rel.clone(),
            sha256: sha256::hex(&bytes),
        });
        let doc = json::parse_exact(&bytes)
            .map_err(|error| format!("{manifest_rel}: invalid JSON: {error}"))?;
        let pv = PValue::from_json(&doc);
        let rows_before = rows.len();
        walk_rows(&pv, corpus, &manifest_rel, "", None, &mut rows)?;
        let metadata_rel = format!("research/dev-corpus/{corpus}/{HAND_GUIDED_METADATA_FILE}");
        let metadata_path = root.join(&metadata_rel);
        if metadata_path.exists() {
            let bytes = fs::read(&metadata_path)
                .map_err(|error| format!("missing-input: {metadata_rel}: {error}"))?;
            inputs.push(InputDigest {
                path: metadata_rel.clone(),
                sha256: sha256::hex(&bytes),
            });
            let doc = json::parse_exact(&bytes)
                .map_err(|error| format!("{metadata_rel}: invalid JSON: {error}"))?;
            let pv = PValue::from_json(&doc);
            let schema = pv
                .get_str("schema")
                .ok_or_else(|| format!("{metadata_rel}: schema is missing"))?;
            if schema != HAND_GUIDED_SCHEMA {
                return Err(format!(
                    "{metadata_rel}: unsupported schema {schema:?} expected {HAND_GUIDED_SCHEMA:?}"
                ));
            }
            let marks = pv
                .get("rows")
                .and_then(PValue::as_arr)
                .ok_or_else(|| format!("{metadata_rel}: rows is not an array"))?;
            for (index, mark) in marks.iter().enumerate() {
                let required = |key: &str| -> Result<String, String> {
                    mark.get_str(key)
                        .map(str::to_string)
                        .filter(|s| !s.trim().is_empty())
                        .ok_or_else(|| {
                            format!("{metadata_rel}: rows[{index}].{key} is missing or empty")
                        })
                };
                let task = required("task")?;
                let classification = required("classification")?;
                let emitter_status = required("emitter_status")?;
                let reason = required("reason")?;
                let source = required("source")?;
                let expected_emitter_refusal = required("expected_emitter_refusal")?;
                if classification != "hand-guided" {
                    return Err(format!(
                        "{metadata_rel}: rows[{index}].classification={classification:?} is unsupported"
                    ));
                }
                if emitter_status != "never_emitted" {
                    return Err(format!(
                        "{metadata_rel}: rows[{index}].emitter_status={emitter_status:?} is unsupported"
                    ));
                }
                let Some(row) = rows[rows_before..]
                    .iter_mut()
                    .find(|row| row.corpus == corpus && row.task == task)
                else {
                    return Err(format!(
                        "{metadata_rel}: rows[{index}].task {task} is not a committed dev row in {manifest_rel}"
                    ));
                };
                if row.hand_guided.is_some() {
                    return Err(format!(
                        "{metadata_rel}: duplicate hand-guided classification for {task}"
                    ));
                }
                row.hand_guided = Some(HandGuidedMark {
                    task,
                    reason,
                    source,
                    expected_emitter_refusal,
                    metadata_rel: metadata_rel.clone(),
                });
            }
        }
    }
    for corpus in SEALED_MANIFEST_CORPORA {
        let rel_path = format!("research/dev-corpus/{corpus}/sealed-manifest.json");
        let path = root.join(&rel_path);
        let bytes =
            fs::read(&path).map_err(|error| format!("missing-input: {rel_path}: {error}"))?;
        inputs.push(InputDigest {
            path: rel_path.clone(),
            sha256: sha256::hex(&bytes),
        });
        let doc = json::parse_exact(&bytes)
            .map_err(|error| format!("{rel_path}: invalid JSON: {error}"))?;
        let pv = PValue::from_json(&doc);
        let tasks = pv
            .get("tasks")
            .and_then(PValue::as_arr)
            .ok_or_else(|| format!("{rel_path}: tasks is not an array"))?;
        for (index, task_row) in tasks.iter().enumerate() {
            let task = task_row
                .get_str("task")
                .ok_or_else(|| format!("{rel_path}: tasks[{index}].task is missing"))?;
            let Some(row) = rows.iter_mut().find(|row| row.task == task) else {
                return Err(format!(
                    "{rel_path}: sealed task {task} is not present in {corpus}/manifest.json"
                ));
            };
            row.sealed_manifest_rel = Some(rel_path.clone());
            row.sealed_status = task_row.get_str("status").map(str::to_string);
            row.sealed_object_sha256_expected =
                task_row.get_str("object_sha256").map(str::to_string);
            row.sealed_statement_sha256_expected =
                task_row.get_str("statement_sha256").map(str::to_string);
        }
    }
    // Committed construction records, when present, are additional admissible
    // evidence inputs. Never read `.bench` proofs or answer texts here.
    for corpus in CORPUS_DIRS {
        let dir_rel = format!("research/dev-corpus/{corpus}/construction-records");
        let dir = root.join(&dir_rel);
        if !dir.is_dir() {
            continue;
        }
        let mut entries: Vec<(String, PathBuf)> = Vec::new();
        for entry in
            fs::read_dir(&dir).map_err(|error| format!("unreadable-input: {dir_rel}: {error}"))?
        {
            let entry = entry.map_err(|error| format!("unreadable-input: {dir_rel}: {error}"))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".construction.json") {
                entries.push((name, entry.path()));
            }
        }
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, path) in entries {
            let rel_path = format!("{dir_rel}/{name}");
            let bytes =
                fs::read(&path).map_err(|error| format!("missing-input: {rel_path}: {error}"))?;
            inputs.push(InputDigest {
                path: rel_path.clone(),
                sha256: sha256::hex(&bytes),
            });
            let doc = json::parse_exact(&bytes)
                .map_err(|error| format!("{rel_path}: invalid JSON: {error}"))?;
            let pv = PValue::from_json(&doc);
            let task = pv
                .get_str("task")
                .ok_or_else(|| format!("{rel_path}: construction record is missing task"))?;
            let Some(row) = rows.iter_mut().find(|row| row.task == task) else {
                return Err(format!(
                    "{rel_path}: construction record task {task} is not a committed dev row"
                ));
            };
            row.construction_record_rel = Some(rel_path.clone());
            row.construction_record_sha256 = Some(sha256::hex(&bytes));
            row.construction_record = Some(pv);
        }
    }
    rows.sort_by(|a, b| a.task.cmp(&b.task));
    for pair in rows.windows(2) {
        if pair[0].task == pair[1].task {
            return Err(format!("duplicate dev row task: {}", pair[0].task));
        }
    }
    if rows.is_empty() {
        return Err("no committed dev rows discovered".to_string());
    }
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((rows, inputs))
}

fn emitter_info(
    root: &Path,
    emitter_override: Option<&Path>,
    frozen_override: Option<&Path>,
) -> Result<EmitterInfo, String> {
    if let Some(emitter) = emitter_override {
        let canonical = if emitter.is_absolute() {
            gov_util::realpath_py(emitter)
        } else {
            gov_util::realpath_py(&root.join(emitter))
        };
        if !canonical.is_file() {
            return Err(format!("emitter-missing: {}", emitter.display()));
        }
        let digest =
            sha256::hex_file(&canonical).map_err(|e| format!("emitter-unreadable: {e}"))?;
        let display = rel(root, &canonical);
        return Ok(EmitterInfo {
            mode: "explicit-override".to_string(),
            arm_path: canonical.clone(),
            x86_path: canonical.clone(),
            arm_rel: display.clone(),
            x86_rel: display,
            arm_sha256: digest.clone(),
            x86_sha256: digest,
            frozen_rel: None,
            frozen_sha256: None,
        });
    }
    let frozen_rel = frozen_override
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| DEFAULT_FROZEN_REL.to_string());
    let frozen_path = if frozen_override.map(|p| p.is_absolute()).unwrap_or(false) {
        frozen_override.unwrap().to_path_buf()
    } else {
        root.join(&frozen_rel)
    };
    let bytes =
        fs::read(&frozen_path).map_err(|error| format!("missing-input: {frozen_rel}: {error}"))?;
    let frozen_sha = sha256::hex(&bytes);
    let doc = json::parse_exact(&bytes)
        .map_err(|error| format!("{frozen_rel}: invalid JSON: {error}"))?;
    let pv = PValue::from_json(&doc);
    let rows = pv
        .get("engine_binaries")
        .and_then(PValue::as_arr)
        .ok_or_else(|| format!("{frozen_rel}: engine_binaries is not an array"))?;
    let resolve = |name: &str| -> Result<(PathBuf, String, String), String> {
        let entry = rows
            .iter()
            .find(|row| row.get_str("name") == Some(name))
            .ok_or_else(|| format!("{frozen_rel}: engine binary {name} missing"))?;
        let expected = entry
            .get_str("sha256")
            .ok_or_else(|| format!("{frozen_rel}: engine binary {name} sha256 missing"))?
            .to_string();
        let path_rel = entry
            .get_str("path")
            .map(str::to_string)
            .unwrap_or_else(|| format!("target/release/{name}"));
        let path = if Path::new(&path_rel).is_absolute() {
            PathBuf::from(&path_rel)
        } else {
            root.join(&path_rel)
        };
        let canonical = gov_util::realpath_py(&path);
        if !canonical.is_file() {
            return Err(format!("frozen-emitter-absent: {path_rel}"));
        }
        let actual = sha256::hex_file(&canonical).map_err(|e| format!("{path_rel}: {e}"))?;
        if actual != expected {
            return Err(format!(
                "frozen-emitter-mismatch: {path_rel} sha256={actual} expected={expected}"
            ));
        }
        Ok((canonical, path_rel, actual))
    };
    let (arm_path, arm_rel, arm_sha) = resolve("emit")?;
    let (x86_path, x86_rel, x86_sha) = resolve("emit_x86")?;
    Ok(EmitterInfo {
        mode: "frozen".to_string(),
        arm_path,
        x86_path,
        arm_rel,
        x86_rel,
        arm_sha256: arm_sha,
        x86_sha256: x86_sha,
        frozen_rel: Some(frozen_rel),
        frozen_sha256: Some(frozen_sha),
    })
}

fn last_nonempty_line(text: &str) -> String {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .to_string()
}

fn parse_plan_only_fields(stdout: &str) -> Option<Vec<(String, String)>> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("PLAN_ONLY ") {
            let mut fields = Vec::new();
            for token in rest.split_whitespace() {
                if let Some((k, v)) = token.split_once('=') {
                    fields.push((k.to_string(), v.to_string()));
                }
            }
            return Some(fields);
        }
    }
    None
}

fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn compat_dim(status: &str, reasons: &[String]) -> PValue {
    PValue::obj(vec![
        ("status", PValue::str(status)),
        ("reason", PValue::str(reasons.join("; "))),
    ])
}

fn census_row(root: &Path, row: &Row, emitters: &EmitterInfo, timeout_secs: u64) -> PValue {
    let object_path = root.join(&row.object_rel);
    let query_path = root.join(&row.query_rel);
    let source_path = root.join(&row.source_rel);
    let object_actual = fs::read(&object_path).ok().map(|b| sha256::hex(&b));
    let query_actual = fs::read(&query_path).ok().map(|b| sha256::hex(&b));
    let source_actual = fs::read(&source_path).ok().map(|b| sha256::hex(&b));
    let mut status = "reemitted".to_string();
    let mut reason = String::new();
    let mut returncode = PValue::Null;
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut command: Vec<String> = Vec::new();
    let (emitter_path, emitter_rel, emitter_sha) = if row.arch == "arm" {
        (&emitters.arm_path, &emitters.arm_rel, &emitters.arm_sha256)
    } else {
        (&emitters.x86_path, &emitters.x86_rel, &emitters.x86_sha256)
    };
    match (&object_actual, &query_actual) {
        (Some(got), _) if *got != row.object_sha256_expected => {
            status = "input-drift".to_string();
            reason = format!(
                "object-sha256-mismatch: expected={} actual={got}",
                row.object_sha256_expected
            );
        }
        (None, _) => {
            status = "input-drift".to_string();
            reason = format!("object-missing: {}", row.object_rel);
        }
        (_, Some(got)) if *got != row.query_sha256_expected => {
            status = "input-drift".to_string();
            reason = format!(
                "query-sha256-mismatch: expected={} actual={got}",
                row.query_sha256_expected
            );
        }
        (_, None) => {
            status = "input-drift".to_string();
            reason = format!("query-missing: {}", row.query_rel);
        }
        _ => {
            let dev_root = format!("research/dev-corpus/{}", row.corpus);
            command = vec![
                emitter_rel.clone(),
                "--task".to_string(),
                row.task.clone(),
                "--op".to_string(),
                row.op.clone(),
                "--query".to_string(),
                row.query_rel.clone(),
                "--theorem".to_string(),
                row.theorem.clone(),
                "--object".to_string(),
                row.object_rel.clone(),
                "--dev-object-root".to_string(),
                dev_root,
                "--plan-only".to_string(),
            ];
            let argv: Vec<String> = std::iter::once(emitter_path.to_string_lossy().into_owned())
                .chain(command.iter().skip(1).cloned())
                .collect();
            let options = SubprocessOptions {
                cwd: Some(root.to_path_buf()),
                timeout_ms: Some(timeout_secs * 1000),
                max_output_bytes: 256 * 1024,
                ..SubprocessOptions::default()
            };
            match subprocess::run(&argv, &options) {
                Err(error) => {
                    status = "error".to_string();
                    reason = format!("emitter-launch-error: {error}");
                }
                Ok(output) => {
                    returncode = PValue::Int(output.exit_code.unwrap_or(-1) as i64);
                    stdout = output.stdout_lossy();
                    stderr = output.stderr_lossy();
                    if output.timed_out {
                        status = "drifted".to_string();
                        reason = "plan-only-timeout".to_string();
                    } else if output.exit_code != Some(0) {
                        let emitter_reason = last_nonempty_line(&stderr);
                        let emitter_reason = if emitter_reason.is_empty() {
                            format!("rc={:?}", output.exit_code)
                        } else {
                            emitter_reason
                        };
                        if let Some(mark) = &row.hand_guided {
                            if !mark.expected_emitter_refusal.is_empty()
                                && emitter_reason.contains(&mark.expected_emitter_refusal)
                            {
                                status = "never_emitted".to_string();
                                reason = format!(
                                    "hand-guided-never-emitted-by-rust-emitter: {}; emitter-refusal: {}",
                                    mark.reason, emitter_reason
                                );
                            } else {
                                status = "drifted".to_string();
                                reason = format!(
                                    "hand-guided-refusal-signature-mismatch: expected contains={:?} actual={emitter_reason} source={} ({})",
                                    mark.expected_emitter_refusal, mark.source, mark.metadata_rel
                                );
                            }
                        } else {
                            status = "drifted".to_string();
                            reason = emitter_reason;
                        }
                    } else if let Some(fields) = parse_plan_only_fields(&stdout) {
                        let out_value = field(&fields, "out").unwrap_or("");
                        let arch_value = field(&fields, "arch").unwrap_or("");
                        let op_value = field(&fields, "op").unwrap_or("");
                        let task_value = field(&fields, "task").unwrap_or("");
                        if out_value != "unwritten" {
                            status = "drifted".to_string();
                            reason = format!("plan-only-wrote-output: out={out_value}");
                        } else if arch_value != row.arch || op_value != row.op {
                            status = "drifted".to_string();
                            reason = format!(
                                "plan-only-summary-mismatch: arch={arch_value} expected={} op={op_value} expected={}",
                                row.arch, row.op
                            );
                        } else if task_value != row.task && task_value != row.theorem {
                            status = "drifted".to_string();
                            reason = format!(
                                "plan-only-task-mismatch: task={task_value} expected={} or {}",
                                row.task, row.theorem
                            );
                        }
                    } else {
                        status = "drifted".to_string();
                        reason = "plan-only-line-missing".to_string();
                    }
                }
            }
        }
    }

    // T11.121.6 semantic compatibility dimensions. Every dimension is derived
    // only from committed metadata, source/query/object bytes, the committed
    // construction record (when present), and the frozen-emitter plan-only
    // result. Absent evidence is reported as unknown/no with an exact reason;
    // no protected proof path or answer text is ever opened.
    let mut constructible_reasons: Vec<String> = Vec::new();
    match (&row.source_sha256_expected, &source_actual) {
        (Some(expected), Some(got)) if expected == got => {}
        (Some(expected), Some(got)) => constructible_reasons.push(format!(
            "source-sha256-mismatch: expected={expected} actual={got}"
        )),
        (Some(_), None) => {
            constructible_reasons.push(format!("source-missing: {}", row.source_rel))
        }
        (None, Some(_)) => constructible_reasons.push("manifest-missing-source-sha256".to_string()),
        (None, None) => constructible_reasons.push(format!(
            "source-missing-and-manifest-missing-sha256: {}",
            row.source_rel
        )),
    }
    match &object_actual {
        Some(got) if *got == row.object_sha256_expected => {}
        Some(got) => constructible_reasons.push(format!(
            "object-sha256-mismatch: expected={} actual={got}",
            row.object_sha256_expected
        )),
        None => constructible_reasons.push(format!("object-missing: {}", row.object_rel)),
    }
    match &query_actual {
        Some(got) if *got == row.query_sha256_expected => {}
        Some(got) => constructible_reasons.push(format!(
            "query-sha256-mismatch: expected={} actual={got}",
            row.query_sha256_expected
        )),
        None => constructible_reasons.push(format!("query-missing: {}", row.query_rel)),
    }
    if let Some(sealed_rel) = &row.sealed_manifest_rel {
        match row.sealed_status.as_deref() {
            Some("valid") => {}
            Some(status) => constructible_reasons
                .push(format!("sealed-status-invalid: {status} in {sealed_rel}")),
            None => constructible_reasons.push(format!("sealed-status-missing: {sealed_rel}")),
        }
        if let Some(expected) = &row.sealed_object_sha256_expected {
            if expected != &row.object_sha256_expected {
                constructible_reasons.push(format!(
                    "sealed-object-digest-mismatch: sealed={expected} manifest={}",
                    row.object_sha256_expected
                ));
            }
        } else {
            constructible_reasons.push(format!("sealed-object-digest-missing: {sealed_rel}"));
        }
        if let Some(expected) = &row.sealed_statement_sha256_expected {
            if expected != &row.query_sha256_expected {
                constructible_reasons.push(format!(
                    "sealed-statement-digest-mismatch: sealed={expected} manifest={}",
                    row.query_sha256_expected
                ));
            }
        } else {
            constructible_reasons.push(format!("sealed-statement-digest-missing: {sealed_rel}"));
        }
    }
    let mut reproducible_reasons: Vec<String> = Vec::new();
    let mut reproducible_status = "unknown".to_string();
    let mut independent_reasons: Vec<String> = Vec::new();
    let mut independent_status = "unknown".to_string();
    let mut record_verdict_status: Option<String> = None;
    if let Some(record) = &row.construction_record {
        let record_rel = row
            .construction_record_rel
            .clone()
            .unwrap_or_else(|| "<construction-record>".to_string());
        if let Some(record_obj_sha) = record.get("object").and_then(|v| v.get_str("sha256")) {
            if record_obj_sha != row.object_sha256_expected {
                constructible_reasons.push(format!(
                    "construction-record-object-mismatch: record={record_obj_sha} manifest={}",
                    row.object_sha256_expected
                ));
            }
        } else {
            constructible_reasons.push(format!("construction-record-object-missing: {record_rel}"));
        }
        if let Some(record_stmt_sha) = record
            .get("statement")
            .and_then(|v| v.get_str("frozen_sha256"))
        {
            if record_stmt_sha != row.query_sha256_expected {
                constructible_reasons.push(format!(
                    "construction-record-statement-mismatch: record={record_stmt_sha} manifest={}",
                    row.query_sha256_expected
                ));
            }
        } else {
            constructible_reasons.push(format!(
                "construction-record-statement-missing: {record_rel}"
            ));
        }
        match record.get_bool("emitter_reproduces") {
            Some(true) => {
                reproducible_status = "yes".to_string();
                reproducible_reasons
                    .push("construction-record-emitter-reproduces=true".to_string());
            }
            Some(false) => {
                reproducible_status = "no".to_string();
                reproducible_reasons
                    .push("construction-record-emitter-reproduces=false".to_string());
            }
            None => reproducible_reasons.push(format!(
                "construction-record-emitter-reproduces-missing: {record_rel}"
            )),
        }
        let verdict = record.get("sealed_verdict");
        let verdict_status = verdict.and_then(|v| v.get_str("status"));
        record_verdict_status = verdict_status.map(str::to_string);
        match verdict_status {
            Some("CHECKED") => {
                let bound = verdict
                    .and_then(|v| v.get_str("object_sha256"))
                    .map(|s| s == row.object_sha256_expected)
                    .unwrap_or(false);
                let has_conclusion = verdict
                    .and_then(|v| v.get_str("conclusion_sha256"))
                    .map(|s| is_hex64(s))
                    .unwrap_or(false);
                let evidence_count = record
                    .get("evidence")
                    .and_then(PValue::as_arr)
                    .map(|a| a.len())
                    .unwrap_or(0);
                if bound && has_conclusion && evidence_count > 0 {
                    independent_status = "yes".to_string();
                    independent_reasons.push(
                        "construction-record-sealed-verdict=CHECKED with bound object/statement and committed evidence"
                            .to_string(),
                    );
                } else {
                    independent_status = "no".to_string();
                    independent_reasons.push(format!(
                        "construction-record-sealed-verdict-unbound: bound_object={bound} conclusion={has_conclusion} evidence_items={evidence_count}"
                    ));
                }
            }
            Some(status) => {
                independent_status = "no".to_string();
                independent_reasons.push(format!(
                    "construction-record-sealed-verdict-status={status} in {record_rel}"
                ));
            }
            None => independent_reasons.push(format!(
                "construction-record-sealed-verdict-missing: {record_rel}"
            )),
        }
    } else {
        reproducible_reasons.push("no-original-engine-reproduction-record-committed".to_string());
        independent_reasons.push("no-committed-independent-verdict-evidence".to_string());
    }
    let constructible_status = if constructible_reasons.is_empty() {
        "yes".to_string()
    } else {
        "no".to_string()
    };
    if constructible_reasons.is_empty() {
        constructible_reasons.push(
            "manifest-source-query-object-and-sealed/construction bindings match".to_string(),
        );
    }
    let mut compatible_reasons: Vec<String> = Vec::new();
    let compatible_status = if status == "reemitted" {
        compatible_reasons.push("frozen-emitter-plan-only-reemitted".to_string());
        "yes".to_string()
    } else if status == "input-drift" {
        compatible_reasons.push(format!("input-drift: {reason}"));
        "no".to_string()
    } else if status == "drifted" {
        compatible_reasons.push(format!("frozen-emitter-plan-only-drifted: {reason}"));
        "no".to_string()
    } else if status == "never_emitted" {
        compatible_reasons.push(format!(
            "hand-guided-never-emitted-by-rust-emitter: {reason}"
        ));
        "no".to_string()
    } else if status == "error" {
        compatible_reasons.push(format!("frozen-emitter-launch-error: {reason}"));
        "no".to_string()
    } else {
        compatible_reasons.push(format!("unexpected-status: {status}: {reason}"));
        "no".to_string()
    };
    let dims = [
        (
            "constructible",
            &constructible_status,
            &constructible_reasons,
        ),
        (
            "reproducible_original_engine",
            &reproducible_status,
            &reproducible_reasons,
        ),
        (
            "compatible_current_engine",
            &compatible_status,
            &compatible_reasons,
        ),
        (
            "independently_checkable",
            &independent_status,
            &independent_reasons,
        ),
    ];
    let mut eligible_reasons: Vec<String> = Vec::new();
    let mut any_no = false;
    let mut any_unknown = false;
    for (name, st, why) in dims.iter() {
        if *st == "no" {
            any_no = true;
            eligible_reasons.push(format!("{name}=no({})", why.join(", ")));
        } else if *st == "unknown" {
            any_unknown = true;
            eligible_reasons.push(format!("{name}=unknown({})", why.join(", ")));
        }
    }
    let eligible_status = if any_no {
        "no".to_string()
    } else if any_unknown {
        "unknown".to_string()
    } else {
        "yes".to_string()
    };
    if eligible_reasons.is_empty() {
        eligible_reasons.push("all-semantic-compatibility-dimensions-yes".to_string());
    }
    PValue::obj(vec![
        ("row_id", PValue::str(row.task.clone())),
        ("task", PValue::str(row.task.clone())),
        ("corpus", PValue::str(row.corpus.clone())),
        ("arch", PValue::str(row.arch.clone())),
        ("op", PValue::str(row.op.clone())),
        ("theorem", PValue::str(row.theorem.clone())),
        ("symbol", PValue::str(row.symbol.clone())),
        ("manifest", PValue::str(row.manifest_rel.clone())),
        (
            "manifest_section",
            PValue::str(row.manifest_section.clone()),
        ),
        ("object", PValue::str(row.object_rel.clone())),
        ("query", PValue::str(row.query_rel.clone())),
        ("source", PValue::str(row.source_rel.clone())),
        (
            "source_sha256_expected",
            match &row.source_sha256_expected {
                Some(v) => PValue::str(v.clone()),
                None => PValue::Null,
            },
        ),
        (
            "source_sha256_actual",
            source_actual.map(PValue::Str).unwrap_or(PValue::Null),
        ),
        (
            "sealed_manifest",
            match &row.sealed_manifest_rel {
                Some(v) => PValue::str(v.clone()),
                None => PValue::Null,
            },
        ),
        (
            "sealed_status",
            match &row.sealed_status {
                Some(v) => PValue::str(v.clone()),
                None => PValue::Null,
            },
        ),
        (
            "construction_record",
            match &row.construction_record_rel {
                Some(v) => PValue::str(v.clone()),
                None => PValue::Null,
            },
        ),
        (
            "construction_record_sha256",
            match &row.construction_record_sha256 {
                Some(v) => PValue::str(v.clone()),
                None => PValue::Null,
            },
        ),
        (
            "construction_record_verdict_status",
            match &record_verdict_status {
                Some(v) => PValue::str(v.clone()),
                None => PValue::Null,
            },
        ),
        (
            "object_sha256_expected",
            PValue::str(row.object_sha256_expected.clone()),
        ),
        (
            "object_sha256_actual",
            object_actual.map(PValue::Str).unwrap_or(PValue::Null),
        ),
        (
            "query_sha256_expected",
            PValue::str(row.query_sha256_expected.clone()),
        ),
        (
            "query_sha256_actual",
            query_actual.map(PValue::Str).unwrap_or(PValue::Null),
        ),
        ("hand_guided", PValue::Bool(row.hand_guided.is_some())),
        (
            "hand_guided_metadata",
            match &row.hand_guided {
                Some(mark) => PValue::str(mark.metadata_rel.clone()),
                None => PValue::Null,
            },
        ),
        (
            "hand_guided_source",
            match &row.hand_guided {
                Some(mark) => PValue::str(mark.source.clone()),
                None => PValue::Null,
            },
        ),
        (
            "hand_guided_reason",
            match &row.hand_guided {
                Some(mark) => PValue::str(mark.reason.clone()),
                None => PValue::Null,
            },
        ),
        (
            "hand_guided_expected_emitter_refusal",
            match &row.hand_guided {
                Some(mark) => PValue::str(mark.expected_emitter_refusal.clone()),
                None => PValue::Null,
            },
        ),
        ("status", PValue::str(status)),
        ("reason", PValue::str(reason)),
        (
            "compatibility",
            PValue::obj(vec![
                (
                    "constructible_under_original_specification",
                    compat_dim(&constructible_status, &constructible_reasons),
                ),
                (
                    "reproducible_under_original_engine",
                    compat_dim(&reproducible_status, &reproducible_reasons),
                ),
                (
                    "compatible_with_current_engine",
                    compat_dim(&compatible_status, &compatible_reasons),
                ),
                (
                    "independently_checkable",
                    compat_dim(&independent_status, &independent_reasons),
                ),
                (
                    "eligible_for_evidence_reuse",
                    compat_dim(&eligible_status, &eligible_reasons),
                ),
            ]),
        ),
        ("emitter", PValue::str(emitter_rel.clone())),
        ("emitter_sha256", PValue::str(emitter_sha.clone())),
        ("returncode", returncode),
        ("stdout", PValue::str(stdout)),
        ("stderr", PValue::str(stderr)),
        (
            "command",
            PValue::Arr(command.into_iter().map(PValue::Str).collect()),
        ),
    ])
}

pub fn build_report(
    root: &Path,
    frozen_override: Option<&Path>,
    emitter_override: Option<&Path>,
    timeout_secs: u64,
) -> Result<PValue, String> {
    let (rows, mut inputs) = collect_rows(root)?;
    let emitters = emitter_info(root, emitter_override, frozen_override)?;
    if let (Some(path), Some(sha)) = (&emitters.frozen_rel, &emitters.frozen_sha256) {
        inputs.push(InputDigest {
            path: path.clone(),
            sha256: sha.clone(),
        });
    }
    inputs.sort_by(|a, b| a.path.cmp(&b.path));
    let row_values: Vec<PValue> = rows
        .iter()
        .map(|row| census_row(root, row, &emitters, timeout_secs))
        .collect();
    let count_status = |wanted: &str| -> i64 {
        row_values
            .iter()
            .filter(|r| r.get_str("status") == Some(wanted))
            .count() as i64
    };
    let total = row_values.len() as i64;
    let reemitted = count_status("reemitted");
    let drifted = count_status("drifted");
    let never_emitted = count_status("never_emitted");
    let input_drift = count_status("input-drift");
    let errors = count_status("error");
    let all_reemitted = total > 0 && reemitted == total;
    let zero_genuine_drift = total > 0 && drifted == 0 && input_drift == 0 && errors == 0;
    let compat_count = |field: &str, wanted: &str| -> i64 {
        row_values
            .iter()
            .filter(|r| {
                r.get("compatibility")
                    .and_then(|c| c.get(field))
                    .and_then(|d| d.get_str("status"))
                    == Some(wanted)
            })
            .count() as i64
    };
    let all_eligible = total > 0 && compat_count("eligible_for_evidence_reuse", "yes") == total;
    Ok(PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("task", PValue::str(TASK)),
        ("extends", PValue::str("T11.120.7")),
        (
            "scope",
            PValue::str(
                "Every row in the six committed research/dev-corpus manifests is checked with the frozen emitter in --plan-only mode. Only committed metadata, queries and objects are read; no .bench proof path and no answer text is opened. Plan-only writes no answer.",
            ),
        ),
        (
            "inputs",
            PValue::Arr(
                inputs
                    .iter()
                    .map(|i| {
                        PValue::obj(vec![
                            ("path", PValue::str(i.path.clone())),
                            ("sha256", PValue::str(i.sha256.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("emitters", emitters.to_pv()),
        (
            "counts",
            PValue::obj(vec![
                ("rows_total", PValue::int(total)),
                ("reemitted", PValue::int(reemitted)),
                ("drifted", PValue::int(drifted)),
                ("never_emitted", PValue::int(never_emitted)),
                ("input_drift", PValue::int(input_drift)),
                ("errors", PValue::int(errors)),
                ("all_rows_reemitted", PValue::Bool(all_reemitted)),
                ("zero_genuine_drift", PValue::Bool(zero_genuine_drift)),
            ]),
        ),
        (
            "compatibility_counts",
            PValue::obj(vec![
                ("rows_total", PValue::int(total)),
                (
                    "constructible_under_original_specification",
                    PValue::obj(vec![
                        ("yes", PValue::int(compat_count("constructible_under_original_specification", "yes"))),
                        ("no", PValue::int(compat_count("constructible_under_original_specification", "no"))),
                        ("unknown", PValue::int(compat_count("constructible_under_original_specification", "unknown"))),
                    ]),
                ),
                (
                    "reproducible_under_original_engine",
                    PValue::obj(vec![
                        ("yes", PValue::int(compat_count("reproducible_under_original_engine", "yes"))),
                        ("no", PValue::int(compat_count("reproducible_under_original_engine", "no"))),
                        ("unknown", PValue::int(compat_count("reproducible_under_original_engine", "unknown"))),
                    ]),
                ),
                (
                    "compatible_with_current_engine",
                    PValue::obj(vec![
                        ("yes", PValue::int(compat_count("compatible_with_current_engine", "yes"))),
                        ("no", PValue::int(compat_count("compatible_with_current_engine", "no"))),
                        ("unknown", PValue::int(compat_count("compatible_with_current_engine", "unknown"))),
                    ]),
                ),
                (
                    "independently_checkable",
                    PValue::obj(vec![
                        ("yes", PValue::int(compat_count("independently_checkable", "yes"))),
                        ("no", PValue::int(compat_count("independently_checkable", "no"))),
                        ("unknown", PValue::int(compat_count("independently_checkable", "unknown"))),
                    ]),
                ),
                (
                    "eligible_for_evidence_reuse",
                    PValue::obj(vec![
                        ("yes", PValue::int(compat_count("eligible_for_evidence_reuse", "yes"))),
                        ("no", PValue::int(compat_count("eligible_for_evidence_reuse", "no"))),
                        ("unknown", PValue::int(compat_count("eligible_for_evidence_reuse", "unknown"))),
                    ]),
                ),
            ]),
        ),
        ("all_rows_reemitted", PValue::Bool(all_reemitted)),
        ("zero_genuine_drift", PValue::Bool(zero_genuine_drift)),
        (
            "all_rows_eligible_for_evidence_reuse",
            PValue::Bool(all_eligible),
        ),
        ("rows", PValue::Arr(row_values)),
    ]))
}

pub fn render_json(report: &PValue) -> String {
    format!("{}\n", report.dumps_pretty(2, true, true))
}

fn usage() -> &'static str {
    "usage: dev_row_freeze_census [--root DIR] [--frozen PATH] [--emitter PATH] \
     [--out PATH] [--timeout SECS] [--write|--check|--json]"
}

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root = root_dir();
    let mut frozen: Option<PathBuf> = None;
    let mut emitter: Option<PathBuf> = None;
    let mut out = PathBuf::from(DEFAULT_REPORT_REL);
    let mut timeout = DEFAULT_EMITTER_TIMEOUT_SECS;
    let mut write = false;
    let mut check = false;
    let mut as_json = false;
    let mut i = 0usize;
    let take = |argv: &[String], i: &mut usize, flag: &str| -> Option<String> {
        *i += 1;
        match argv.get(*i) {
            Some(v) => Some(v.clone()),
            None => {
                eprintln!("dev_row_freeze_census: {flag} needs a value");
                None
            }
        }
    };
    while i < argv.len() {
        match argv[i].as_str() {
            "--root" => match take(argv, &mut i, "--root") {
                Some(v) => root = PathBuf::from(v),
                None => return 2,
            },
            "--frozen" => match take(argv, &mut i, "--frozen") {
                Some(v) => frozen = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--emitter" => match take(argv, &mut i, "--emitter") {
                Some(v) => emitter = Some(PathBuf::from(v)),
                None => return 2,
            },
            "--out" => match take(argv, &mut i, "--out") {
                Some(v) => out = PathBuf::from(v),
                None => return 2,
            },
            "--timeout" => match take(argv, &mut i, "--timeout") {
                Some(v) => match v.parse::<u64>() {
                    Ok(n) if n >= 1 => timeout = n,
                    _ => {
                        eprintln!("dev_row_freeze_census: invalid --timeout {v:?}");
                        return 2;
                    }
                },
                None => return 2,
            },
            "--write" => write = true,
            "--check" => check = true,
            "--json" => as_json = true,
            "-h" | "--help" => {
                println!("{}", usage());
                return 0;
            }
            other => {
                eprintln!(
                    "dev_row_freeze_census: unknown argument {other}\n{}",
                    usage()
                );
                return 2;
            }
        }
        i += 1;
    }
    if write && check {
        eprintln!("dev_row_freeze_census: --write and --check are mutually exclusive");
        return 2;
    }
    let report = match build_report(&root, frozen.as_deref(), emitter.as_deref(), timeout) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("dev_row_freeze_census: error: {error}");
            return 1;
        }
    };
    let json_text = render_json(&report);
    let counts = report.get("counts").cloned().unwrap_or(PValue::Null);
    let all_reemitted = report.get_bool("all_rows_reemitted") == Some(true);
    let zero_genuine_drift = report.get_bool("zero_genuine_drift") == Some(true);
    let summary = format!(
        "rows={} reemitted={} drifted={} never_emitted={} input_drift={} errors={} all_rows_reemitted={}",
        counts
            .get("rows_total")
            .map(|v| v.as_i64().unwrap_or(0))
            .unwrap_or(0),
        counts
            .get("reemitted")
            .map(|v| v.as_i64().unwrap_or(0))
            .unwrap_or(0),
        counts
            .get("drifted")
            .map(|v| v.as_i64().unwrap_or(0))
            .unwrap_or(0),
        counts
            .get("never_emitted")
            .map(|v| v.as_i64().unwrap_or(0))
            .unwrap_or(0),
        counts
            .get("input_drift")
            .map(|v| v.as_i64().unwrap_or(0))
            .unwrap_or(0),
        counts
            .get("errors")
            .map(|v| v.as_i64().unwrap_or(0))
            .unwrap_or(0),
        if all_reemitted { "true" } else { "false" }
    );
    if as_json {
        print!("{json_text}");
        return if zero_genuine_drift { 0 } else { 1 };
    }
    if write {
        let path = if out.is_absolute() {
            out.clone()
        } else {
            root.join(&out)
        };
        if let Some(parent) = path.parent() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!(
                    "dev_row_freeze_census: cannot create {}: {error}",
                    parent.display()
                );
                return 1;
            }
        }
        if let Err(error) = fs::write(&path, json_text.as_bytes()) {
            eprintln!(
                "dev_row_freeze_census: cannot write {}: {error}",
                path.display()
            );
            return 1;
        }
        println!(
            "dev_row_freeze_census: wrote {} bytes={} {}",
            out.display(),
            json_text.len(),
            summary
        );
        return 0;
    }
    if check {
        let path = if out.is_absolute() {
            out.clone()
        } else {
            root.join(&out)
        };
        let actual = fs::read(&path).ok();
        let matches = actual.as_deref() == Some(json_text.as_bytes());
        if !matches {
            println!(
                "dev_row_freeze_census: check=FAILED mismatch={} {}",
                out.display(),
                summary
            );
            return 1;
        }
        if !zero_genuine_drift {
            println!("dev_row_freeze_census: check=FAILED drift {}", summary);
            return 1;
        }
        println!(
            "dev_row_freeze_census: OK report={} {}",
            out.display(),
            summary
        );
        return 0;
    }
    println!("dev_row_freeze_census: {}", summary);
    if zero_genuine_drift {
        0
    } else {
        1
    }
}
