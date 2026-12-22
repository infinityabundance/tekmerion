//! Native port of `tools/variant_target_manifest.py` (T11.131.6c).
//!
//! Bound target manifests for XCII.464/XCII.533 variants: identity derivation
//! from bytes and checked verdicts, plus validation with committed-manifest
//! fallbacks. **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tools::gov_util;
use crate::tools::measurement_regex::Regex;
use crate::tools::measurement_util::PValue;
use crate::tools::sealed_common::*;
use crate::tools::sha256;

pub const TARGET_SCHEMA: &str = "tekmerion.variant-target-manifest/1";
pub const OPERATORS: [&str; 3] = [
    "register_permutation",
    "schedule_reordering",
    "instruction_substitution",
];
pub const XCI533_PREFIX: [(&str, &str); 3] = [
    ("register_permutation", "reg"),
    ("schedule_reordering", "sched"),
    ("instruction_substitution", "subst"),
];

pub const AUTHORITY_NOTE_XCII464: &str = "variant-manifest-reconciled.json supersedes the historical kernel_status interpretation of variant-manifest.json (research/experiments/xcii464/variant-manifest-errata.md): a row is checked only with a per-variant verdict transcript bound to its own object digest.";
pub const AUTHORITY_NOTE_XCII533: &str = "variant-manifest.json records per-variant kernel check results; conclusions are re-derived from the sealed verdict transcripts.";
pub const BINDING_NOTE: &str = "Each transformed implementation is bound to its own target manifest: object bytes identity (object_path/object_sha256), statement/query bytes identity (statement_path=query_path, statement_sha256=query_sha256), and a conclusion identity only when a checked per-variant kernel verdict exists. conclusion_sha256=null means no checked verdict exists and must not be read as a bound conclusion. Admission is evaluated against this variant-bound target; the original-target admission checks in src/tools/verdict.rs (ConclusionMismatch, ObjectMismatch, MissingIdentity, ...) are unchanged and not weakened.";

pub struct Config {
    pub name: &'static str,
    pub experiment: &'static str,
    pub source_manifest: &'static str,
    pub authority_manifest: &'static str,
    pub authority_note: &'static str,
    pub out: &'static str,
    pub verdict_finder: &'static str,
    pub theorem_manifest: Option<&'static str>,
}

pub fn config(name: &str) -> Option<Config> {
    match name {
        "xcii464" => Some(Config {
            name: "xcii464",
            experiment: "XCII.464",
            source_manifest: "research/experiments/xcii464/variant-manifest.json",
            authority_manifest: "research/experiments/xcii464/variant-manifest-reconciled.json",
            authority_note: AUTHORITY_NOTE_XCII464,
            out: "research/experiments/xcii464/variant-target-manifests.json",
            verdict_finder: "xcii464",
            theorem_manifest: Some("research/experiments/xcii464/manifest.json"),
        }),
        "xcii533" => Some(Config {
            name: "xcii533",
            experiment: "XCII.533",
            source_manifest: "research/experiments/xcii533/variant-manifest.json",
            authority_manifest: "research/experiments/xcii533/variant-manifest.json",
            authority_note: AUTHORITY_NOTE_XCII533,
            out: "research/experiments/xcii533/variant-target-manifests.json",
            verdict_finder: "xcii533",
            theorem_manifest: None,
        }),
        _ => None,
    }
}

const CONFIG_NAMES: [&str; 2] = ["xcii464", "xcii533"];

#[derive(Debug, Clone)]
pub struct Refusal {
    pub kind: String,
    pub message: String,
    pub record_id: Option<String>,
    pub field: Option<String>,
    pub expected: Option<String>,
    pub found: Option<String>,
}

impl Refusal {
    fn new(kind: &str, message: String) -> Refusal {
        Refusal {
            kind: kind.to_string(),
            message,
            record_id: None,
            field: None,
            expected: None,
            found: None,
        }
    }

    fn with_record_field(mut self, record_id: &str, field: &str) -> Refusal {
        self.record_id = Some(record_id.to_string());
        self.field = Some(field.to_string());
        self
    }

    fn with_field(mut self, field: &str) -> Refusal {
        self.field = Some(field.to_string());
        self
    }

    fn with_expected_found(mut self, expected: Option<&str>, found: Option<&str>) -> Refusal {
        self.expected = expected.map(|s| s.to_string());
        self.found = found.map(|s| s.to_string());
        self
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}

fn pv_repr(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Bool(true)) => "True".to_string(),
        Some(PValue::Bool(false)) => "False".to_string(),
        Some(PValue::Str(s)) => gov_util::py_repr(s),
        Some(PValue::Int(n)) => n.to_string(),
        Some(PValue::UInt(n)) => n.to_string(),
        Some(PValue::Float(n)) => crate::tools::measurement_util::py_float_repr(*n),
        Some(PValue::Arr(items)) => format!(
            "[{}]",
            items
                .iter()
                .map(|v| pv_repr(Some(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(PValue::Obj(members)) => format!(
            "{{{}}}",
            members
                .iter()
                .map(|(k, v)| format!("{}: {}", gov_util::py_repr(k), pv_repr(Some(v))))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn pv_str(value: Option<&PValue>) -> String {
    match value {
        None | Some(PValue::Null) => "None".to_string(),
        Some(PValue::Str(s)) => s.clone(),
        other => pv_repr(other),
    }
}

fn truthy(value: Option<&PValue>) -> bool {
    match value {
        None | Some(PValue::Null) => false,
        Some(PValue::Bool(b)) => *b,
        Some(PValue::Int(n)) => *n != 0,
        Some(PValue::UInt(n)) => *n != 0,
        Some(PValue::Float(n)) => *n != 0.0,
        Some(PValue::Str(s)) => !s.is_empty(),
        Some(PValue::Arr(items)) => !items.is_empty(),
        Some(PValue::Obj(items)) => !items.is_empty(),
    }
}

pub fn is_hex64(value: Option<&PValue>) -> bool {
    matches!(value, Some(PValue::Str(s)) if s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

pub fn is_hex64_str(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn rel(root: &Path, path: &Path) -> String {
    match rel_to(root, path) {
        Ok(r) => r,
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

fn load_json_doc(path: &Path, what: &str) -> Result<PValue, Refusal> {
    if !path.is_file() {
        return Err(Refusal::new(
            "MissingInput",
            format!("{what} missing: {}", path.display()),
        ));
    }
    let text = fs::read_to_string(path)
        .map_err(|e| Refusal::new("MissingInput", format!("{}: {e}", path.display())))?;
    crate::tools::measurement_util::read_json_str_py_loose(&text)
        .map_err(|e| Refusal::new("MalformedManifest", format!("{}: {e}", path.display())))
}

fn verdict_regex() -> Regex {
    Regex::new(
        r"===VERDICT===\s+status=(\S+)\s+theorem=(\S+)\s+conclusion_sha256=([0-9a-f]{64})\s+hyp=(\d+)\s+frees=(\d+)\s+axiom_mask=([\d,]+)\s+object_sha256=([0-9a-f]{64})",
    )
    .expect("verdict regex")
}

#[derive(Debug, Clone)]
struct ParsedVerdict {
    status: String,
    theorem: String,
    conclusion_sha256: String,
    hyp: i64,
    frees: i64,
    axiom_mask: String,
    object_sha256: String,
    transcript_sha256: String,
    path: PathBuf,
}

impl ParsedVerdict {
    fn full_checked(&self) -> bool {
        self.status == "checked" && self.hyp == 0 && self.frees == 0 && self.axiom_mask == "1,2,3"
    }
}

fn parse_verdict_records(data: &[u8], path: &Path) -> Vec<ParsedVerdict> {
    let text = String::from_utf8_lossy(data).into_owned();
    let sha = sha256_bytes(data);
    let re = verdict_regex();
    let mut out = Vec::new();
    for m in re.find_iter(&text) {
        let Some(status) = m.group(&text, 1) else {
            continue;
        };
        let Some(theorem) = m.group(&text, 2) else {
            continue;
        };
        let Some(conclusion) = m.group(&text, 3) else {
            continue;
        };
        let Some(hyp) = m.group(&text, 4) else {
            continue;
        };
        let Some(frees) = m.group(&text, 5) else {
            continue;
        };
        let Some(mask) = m.group(&text, 6) else {
            continue;
        };
        let Some(object) = m.group(&text, 7) else {
            continue;
        };
        out.push(ParsedVerdict {
            status: status.to_string(),
            theorem: theorem.to_string(),
            conclusion_sha256: conclusion.to_string(),
            hyp: hyp.parse().unwrap_or(0),
            frees: frees.parse().unwrap_or(0),
            axiom_mask: mask.to_string(),
            object_sha256: object.to_string(),
            transcript_sha256: sha.clone(),
            path: path.to_path_buf(),
        });
    }
    out
}

fn record_label(record: &PValue) -> String {
    let operator = record.get("operator");
    let index = record.get("index");
    if matches!(operator, Some(PValue::Str(_)))
        && matches!(index, Some(PValue::Int(_)) | Some(PValue::UInt(_)))
    {
        return format!(
            "{}:{:03}",
            pv_str(operator),
            index.and_then(PValue::as_i64).unwrap_or(0)
        );
    }
    let rid = record.get("id");
    if matches!(rid, Some(PValue::Str(s)) if !s.is_empty()) {
        return pv_str(rid);
    }
    "<unknown>".to_string()
}

fn require_nonempty_str(record: &PValue, field: &str, label: &str) -> Result<String, Refusal> {
    let Some(value) = record.get(field) else {
        return Err(Refusal::new(
            "MissingIdentity",
            format!(
                "{label}: bound identity field {} is absent",
                gov_util::py_repr(field)
            ),
        )
        .with_record_field(label, field));
    };
    match value.as_str() {
        Some(s) if !s.is_empty() => Ok(s.to_string()),
        _ => Err(Refusal::new(
            "MalformedIdentity",
            format!(
                "{label}: bound identity field {} must be a non-empty string",
                gov_util::py_repr(field)
            ),
        )
        .with_record_field(label, field)),
    }
}

fn require_digest(record: &PValue, field: &str, label: &str) -> Result<String, Refusal> {
    let Some(value) = record.get(field) else {
        return Err(Refusal::new(
            "MissingIdentity",
            format!(
                "{label}: bound digest field {} is absent",
                gov_util::py_repr(field)
            ),
        )
        .with_record_field(label, field));
    };
    match value.as_str() {
        Some(s) if !s.is_empty() => {
            if !is_hex64_str(s) {
                return Err(Refusal::new(
                    "MalformedIdentity",
                    format!(
                        "{label}: bound digest field {} is not 64 lowercase hex characters",
                        gov_util::py_repr(field)
                    ),
                )
                .with_record_field(label, field));
            }
            Ok(s.to_string())
        }
        _ => Err(Refusal::new(
            "MissingIdentity",
            format!(
                "{label}: bound digest field {} is null/empty",
                gov_util::py_repr(field)
            ),
        )
        .with_record_field(label, field)),
    }
}

fn verdict_candidates(root: &Path, finder: &str, operator: &str, index: i64) -> Vec<PathBuf> {
    if finder == "xcii464" {
        if operator == "register_permutation" {
            return vec![root.join(format!(
                ".bench/xcii474/sealed_{index:03}/verdict.transcript"
            ))];
        }
        if operator == "schedule_reordering" {
            return vec![
                root.join(format!(".bench/xcii516/run_{index:03}.log")),
                root.join(format!(
                    ".bench/xcii516/sealed_{index:03}/verdict.transcript"
                )),
                root.join(format!(".bench/xcii515/run_{index:03}.log")),
                root.join(format!(
                    ".bench/xcii515/sealed_{index:03}/verdict.transcript"
                )),
                root.join(format!(".bench/xcii512/run_{index:03}.log")),
                root.join(format!(
                    ".bench/xcii512/sealed_{index:03}/verdict.transcript"
                )),
                root.join(format!(".bench/xcii510/sealed/{index:03}.log")),
            ];
        }
        return vec![
            root.join(format!(
                ".bench/xcii521/sealed_{index:03}/verdict.transcript"
            )),
            root.join(format!(
                ".bench/xcii520/sealed/final_{index:03}/verdict.transcript"
            )),
            root.join(format!(
                ".bench/xcii520/sealed/{index:03}/verdict.transcript"
            )),
            root.join(format!(
                ".bench/xcii519/sealed_new_{index:03}/verdict.transcript"
            )),
            root.join(format!(
                ".bench/xcii519/sealed_{index:03}/verdict.transcript"
            )),
        ];
    }
    let prefix = XCI533_PREFIX
        .iter()
        .find(|(op, _)| *op == operator)
        .map(|(_, p)| *p)
        .unwrap_or("reg");
    vec![root.join(format!(
        ".bench/xcii533/sealed_{prefix}_{index:03}/verdict.transcript"
    ))]
}

fn find_checked_verdict(
    root: &Path,
    finder: &str,
    operator: &str,
    index: i64,
    object_sha: &str,
) -> Result<(Option<ParsedVerdict>, Option<String>, bool), Refusal> {
    let mut any_exists = false;
    let mut wrong_object: Option<ParsedVerdict> = None;
    for path in verdict_candidates(root, finder, operator, index) {
        if !path.is_file() {
            continue;
        }
        any_exists = true;
        let data = fs::read(&path)
            .map_err(|e| Refusal::new("MissingInput", format!("{}: {e}", path.display())))?;
        for record in parse_verdict_records(&data, &path) {
            if !record.full_checked() {
                continue;
            }
            if record.object_sha256 == object_sha {
                let r = rel(root, &path);
                return Ok((Some(record), Some(r), true));
            }
            if wrong_object.is_none() {
                wrong_object = Some(record);
            }
        }
    }
    if let Some(wrong) = wrong_object {
        return Err(Refusal::new(
            "VerdictObjectMismatch",
            format!(
                "checked verdict {} binds object {}, variant object is {object_sha}",
                rel(root, &wrong.path),
                wrong.object_sha256
            ),
        )
        .with_expected_found(Some(object_sha), Some(&wrong.object_sha256)));
    }
    Ok((None, None, any_exists))
}

pub fn variant_map(manifest: &PValue) -> Result<BTreeMap<(String, i64), PValue>, Refusal> {
    let mut out = BTreeMap::new();
    if let Some(PValue::Arr(items)) = manifest.get("variants") {
        for entry in items {
            let operator = entry
                .get("operator")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string();
            let index = entry.get("index").and_then(PValue::as_i64).unwrap_or(0);
            let key = (operator.clone(), index);
            if out.contains_key(&key) {
                return Err(Refusal::new(
                    "DuplicateVariant",
                    format!("source manifest has duplicate variant {operator}:{index}"),
                ));
            }
            out.insert(key, entry.clone());
        }
    }
    Ok(out)
}

fn recompute_or_fallback(
    root: &Path,
    relpath: &str,
    recorded_sha: Option<&PValue>,
    what: &str,
    record_id: &str,
) -> Result<(String, String), Refusal> {
    let kind = if what == "object" {
        "ObjectDigestMismatch"
    } else {
        "QueryDigestMismatch"
    };
    let field = format!("{what}_sha256");
    let path = root.join(relpath);
    let recorded_str = recorded_sha.and_then(PValue::as_str);
    if path.is_file() {
        let digest = sha256_file(&path).map_err(|e| Refusal::new(kind, e))?;
        if let Some(recorded) = recorded_sha {
            if !is_hex64(Some(recorded)) {
                return Err(Refusal::new(
                    "MalformedIdentity",
                    format!(
                        "{record_id}: committed manifest {what} digest is malformed: {}",
                        pv_repr(Some(recorded))
                    ),
                ));
            }
            let recorded = recorded_str.unwrap_or("");
            if digest != recorded {
                return Err(Refusal::new(
                    kind,
                    format!(
                        "{record_id}: {what} bytes {relpath} hash to {digest}, committed manifest records {recorded}"
                    ),
                ));
            }
        }
        return Ok((digest, "bytes".to_string()));
    }
    if recorded_sha.is_none() || matches!(recorded_sha, Some(PValue::Null)) {
        return Err(Refusal::new(
            "MissingIdentity",
            format!(
                "{record_id}: {what} {relpath} is absent and the committed manifest has no digest"
            ),
        ));
    }
    if !is_hex64(recorded_sha) {
        return Err(Refusal::new(
            "MalformedIdentity",
            format!(
                "{record_id}: committed manifest fallback {what} digest for {relpath} is malformed"
            ),
        ));
    }
    Ok((
        recorded_str.unwrap_or("").to_string(),
        "committed-manifest-fallback".to_string(),
    ))
}

fn authority_status(auth: &PValue, record_id: &str) -> Result<(bool, Option<String>), Refusal> {
    let status = auth.get("kernel_status");
    let conclusion = auth.get("conclusion_sha256");
    let Some(status_str) = status.and_then(PValue::as_str).filter(|s| !s.is_empty()) else {
        return Err(Refusal::new(
            "MissingIdentity",
            format!("{record_id}: authority manifest kernel_status is absent/malformed"),
        ));
    };
    if status_str == "checked" {
        if !is_hex64(conclusion) {
            return Err(Refusal::new(
                "MalformedIdentity",
                format!(
                    "{record_id}: authority manifest marks checked but conclusion_sha256 is malformed"
                ),
            ));
        }
        return Ok((
            true,
            Some(
                conclusion
                    .and_then(PValue::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
        ));
    }
    if conclusion.is_some() && !conclusion.unwrap().is_null() {
        return Err(Refusal::new(
            "ConclusionForUnchecked",
            format!(
                "{record_id}: authority manifest status {} but conclusion_sha256 is non-null",
                gov_util::py_repr(status_str)
            ),
        ));
    }
    Ok((false, None))
}

#[derive(Clone, Default)]
struct Counts {
    total: i64,
    checked: i64,
    not_checked: i64,
    conclusions_bound: i64,
    conclusions_null: i64,
    object_recomputed_from_bytes: i64,
    object_committed_manifest_fallback: i64,
    statement_recomputed_from_bytes: i64,
    statement_committed_manifest_fallback: i64,
    verdict_recomputed_from_bytes: i64,
    conclusion_committed_manifest_fallback: i64,
    source_conclusion_superseded: i64,
}

impl Counts {
    fn to_pvalue(&self) -> PValue {
        PValue::obj(vec![
            ("total", PValue::int(self.total)),
            ("checked", PValue::int(self.checked)),
            ("not_checked", PValue::int(self.not_checked)),
            ("conclusions_bound", PValue::int(self.conclusions_bound)),
            ("conclusions_null", PValue::int(self.conclusions_null)),
            (
                "object_recomputed_from_bytes",
                PValue::int(self.object_recomputed_from_bytes),
            ),
            (
                "object_committed_manifest_fallback",
                PValue::int(self.object_committed_manifest_fallback),
            ),
            (
                "statement_recomputed_from_bytes",
                PValue::int(self.statement_recomputed_from_bytes),
            ),
            (
                "statement_committed_manifest_fallback",
                PValue::int(self.statement_committed_manifest_fallback),
            ),
            (
                "verdict_recomputed_from_bytes",
                PValue::int(self.verdict_recomputed_from_bytes),
            ),
            (
                "conclusion_committed_manifest_fallback",
                PValue::int(self.conclusion_committed_manifest_fallback),
            ),
            (
                "source_conclusion_superseded",
                PValue::int(self.source_conclusion_superseded),
            ),
        ])
    }

    fn tally(&mut self, record: &PValue) {
        self.total += 1;
        let checked = record.get("kernel_status").and_then(PValue::as_str) == Some("checked");
        if checked {
            self.checked += 1;
        } else {
            self.not_checked += 1;
        }
        let conclusion_present = match record.get("conclusion_sha256") {
            None | Some(PValue::Null) => false,
            Some(_) => true,
        };
        if conclusion_present {
            self.conclusions_bound += 1;
        } else {
            self.conclusions_null += 1;
        }
        if record.get("object_origin").and_then(PValue::as_str) == Some("bytes") {
            self.object_recomputed_from_bytes += 1;
        } else {
            self.object_committed_manifest_fallback += 1;
        }
        if record.get("statement_origin").and_then(PValue::as_str) == Some("bytes") {
            self.statement_recomputed_from_bytes += 1;
        } else {
            self.statement_committed_manifest_fallback += 1;
        }
        match record.get("conclusion_source").and_then(PValue::as_str) {
            Some("verdict-transcript") => self.verdict_recomputed_from_bytes += 1,
            Some("committed-manifest-fallback") => self.conclusion_committed_manifest_fallback += 1,
            _ => {}
        }
        if record
            .get("source_conclusion_superseded")
            .and_then(PValue::as_bool)
            == Some(true)
        {
            self.source_conclusion_superseded += 1;
        }
    }
}

fn rel_path_option(path: Option<&str>) -> PValue {
    path.map(|s| PValue::str(s)).unwrap_or(PValue::Null)
}

pub fn build_target_manifest(config_name: &str, root: &Path) -> Result<PValue, Refusal> {
    let cfg = config(config_name).ok_or_else(|| {
        Refusal::new("Usage", format!("unknown experiment config: {config_name}"))
    })?;
    let source_path = root.join(cfg.source_manifest);
    let authority_path = root.join(cfg.authority_manifest);
    if !source_path.is_file() {
        return Err(Refusal::new(
            "MissingInput",
            format!("variant manifest missing: {}", cfg.source_manifest),
        ));
    }
    if !authority_path.is_file() {
        return Err(Refusal::new(
            "MissingInput",
            format!(
                "authority variant manifest missing: {}",
                cfg.authority_manifest
            ),
        ));
    }
    let source = load_json_doc(&source_path, "variant manifest")?;
    let authority = load_json_doc(&authority_path, "authority variant manifest")?;
    let source_sha = sha256_file(&source_path).map_err(|e| Refusal::new("MissingInput", e))?;
    let authority_sha =
        sha256_file(&authority_path).map_err(|e| Refusal::new("MissingInput", e))?;
    let source_map = variant_map(&source)?;
    let authority_map = variant_map(&authority)?;
    let source_keys: BTreeSet<(String, i64)> = source_map.keys().cloned().collect();
    let authority_keys: BTreeSet<(String, i64)> = authority_map.keys().cloned().collect();
    if source_keys != authority_keys {
        let only_source: Vec<(String, i64)> = source_keys
            .difference(&authority_keys)
            .take(3)
            .cloned()
            .collect();
        let only_auth: Vec<(String, i64)> = authority_keys
            .difference(&source_keys)
            .take(3)
            .cloned()
            .collect();
        let fmt_keys = |items: &[(String, i64)]| {
            let inner = items
                .iter()
                .map(|(op, idx)| format!("({}, {idx})", gov_util::py_repr(op)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{inner}]")
        };
        return Err(Refusal::new(
            "SourceIdentityMismatch",
            format!(
                "{config_name}: source and authority manifests differ in variant keys (only-source={}, only-authority={})",
                fmt_keys(&only_source),
                fmt_keys(&only_auth)
            ),
        ));
    }
    for (key, source_entry) in &source_map {
        let auth_entry = &authority_map[key];
        for field in ["object_path", "object_sha256", "query_path", "query_sha256"] {
            if source_entry.get(field) != auth_entry.get(field) {
                return Err(Refusal::new(
                    "SourceIdentityMismatch",
                    format!(
                        "{config_name}: {}:{:03} {field} differs between source and authority manifests",
                        key.0, key.1
                    ),
                ));
            }
        }
    }
    let operators_order: Vec<String> = source
        .get("operators_order")
        .and_then(PValue::as_arr)
        .filter(|v| !v.is_empty())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_else(|| OPERATORS.iter().map(|s| s.to_string()).collect());
    let mut targets: Vec<PValue> = Vec::new();
    let mut fallbacks: Vec<PValue> = Vec::new();
    let mut theorem_values: BTreeSet<String> = BTreeSet::new();
    let mut counts: Vec<(String, Counts)> = operators_order
        .iter()
        .map(|op| (op.clone(), Counts::default()))
        .collect();

    for operator in &operators_order {
        let mut variants: Vec<PValue> = source
            .get("variants")
            .and_then(PValue::as_arr)
            .map(|items| {
                items
                    .iter()
                    .filter(|e| {
                        e.get("operator").and_then(PValue::as_str) == Some(operator.as_str())
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        variants.sort_by_key(|e| e.get("index").and_then(PValue::as_i64).unwrap_or(0));
        for source_entry in variants {
            let index = source_entry
                .get("index")
                .and_then(PValue::as_i64)
                .unwrap_or(0);
            let key = (operator.clone(), index);
            let auth_entry = authority_map.get(&key).cloned().unwrap_or(PValue::Null);
            let record_id = format!("{}:{operator}:{index:03}", config_name);
            let object_path = source_entry
                .get("object_path")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string();
            let (object_sha, object_origin) = recompute_or_fallback(
                root,
                &object_path,
                source_entry.get("object_sha256"),
                "object",
                &record_id,
            )?;
            if object_origin != "bytes" {
                fallbacks.push(PValue::obj(vec![
                    ("id", PValue::str(record_id.clone())),
                    ("field", PValue::str("object_sha256")),
                    ("path", PValue::str(object_path.clone())),
                    ("source", PValue::str(object_origin.clone())),
                ]));
            }
            let query_path = source_entry
                .get("query_path")
                .and_then(PValue::as_str)
                .unwrap_or("")
                .to_string();
            let (query_sha, query_origin) = recompute_or_fallback(
                root,
                &query_path,
                source_entry.get("query_sha256"),
                "query",
                &record_id,
            )?;
            if query_origin != "bytes" {
                fallbacks.push(PValue::obj(vec![
                    ("id", PValue::str(record_id.clone())),
                    ("field", PValue::str("query_sha256")),
                    ("path", PValue::str(query_path.clone())),
                    ("source", PValue::str(query_origin.clone())),
                ]));
            }
            let (auth_checked, auth_conclusion) = authority_status(&auth_entry, &record_id)?;
            let (verdict, verdict_path, transcript_exists) =
                find_checked_verdict(root, cfg.verdict_finder, operator, index, &object_sha)?;
            let mut conclusion: Option<String>;
            let mut conclusion_source: Option<String>;
            let mut verdict_path_out: Option<String>;
            let mut verdict_sha: Option<String>;
            let mut verdict_object_sha: Option<String>;
            if let Some(v) = &verdict {
                if !auth_checked {
                    return Err(Refusal::new(
                        "ConclusionMismatch",
                        format!(
                            "{record_id}: checked verdict exists but authority manifest does not record checked"
                        ),
                    ));
                }
                if Some(v.conclusion_sha256.as_str()) != auth_conclusion.as_deref() {
                    return Err(Refusal::new(
                        "ConclusionMismatch",
                        format!(
                            "{record_id}: verdict conclusion {} disagrees with authority manifest {}",
                            v.conclusion_sha256,
                            auth_conclusion.as_deref().unwrap_or("None")
                        ),
                    ));
                }
                conclusion = Some(v.conclusion_sha256.clone());
                conclusion_source = Some("verdict-transcript".to_string());
                theorem_values.insert(v.theorem.clone());
                verdict_sha = Some(v.transcript_sha256.clone());
                verdict_object_sha = Some(v.object_sha256.clone());
                verdict_path_out = verdict_path.clone();
            } else if auth_checked {
                if transcript_exists {
                    return Err(Refusal::new(
                        "VerdictNotChecked",
                        format!(
                            "{record_id}: authority manifest records checked but the transcript has no full checked verdict bound to object {object_sha}"
                        ),
                    ));
                }
                conclusion = auth_conclusion.clone();
                conclusion_source = Some("committed-manifest-fallback".to_string());
                verdict_path_out = None;
                verdict_sha = None;
                verdict_object_sha = None;
                fallbacks.push(PValue::obj(vec![
                    ("id", PValue::str(record_id.clone())),
                    ("field", PValue::str("conclusion_sha256")),
                    ("path", PValue::str(cfg.authority_manifest)),
                    ("source", PValue::str("committed-manifest-fallback")),
                ]));
            } else {
                conclusion = None;
                conclusion_source = None;
                verdict_path_out = None;
                verdict_sha = None;
                verdict_object_sha = None;
            }
            let source_conclusion = source_entry.get("conclusion_sha256");
            let superseded = match source_conclusion {
                None | Some(PValue::Null) => false,
                Some(v) => v.as_str() != conclusion.as_deref(),
            };
            let _ = &mut conclusion;
            let _ = &mut conclusion_source;
            let record = PValue::obj(vec![
                ("id", PValue::str(record_id.clone())),
                ("experiment", PValue::str(cfg.experiment)),
                ("operator", PValue::str(operator.clone())),
                ("index", PValue::int(index)),
                ("theorem", PValue::Null),
                ("object_path", PValue::str(object_path)),
                ("object_sha256", PValue::str(object_sha)),
                ("object_origin", PValue::str(object_origin)),
                ("statement_path", PValue::str(query_path.clone())),
                ("statement_sha256", PValue::str(query_sha.clone())),
                ("statement_origin", PValue::str(query_origin.clone())),
                ("query_path", PValue::str(query_path)),
                ("query_sha256", PValue::str(query_sha)),
                ("query_origin", PValue::str(query_origin)),
                (
                    "kernel_status",
                    PValue::str(if conclusion.is_some() {
                        "checked"
                    } else {
                        "not-checked"
                    }),
                ),
                (
                    "conclusion_sha256",
                    conclusion
                        .as_ref()
                        .map(|s| PValue::str(s.clone()))
                        .unwrap_or(PValue::Null),
                ),
                (
                    "conclusion_source",
                    conclusion_source
                        .as_ref()
                        .map(|s| PValue::str(s.clone()))
                        .unwrap_or(PValue::Null),
                ),
                ("verdict_path", rel_path_option(verdict_path_out.as_deref())),
                ("verdict_sha256", rel_path_option(verdict_sha.as_deref())),
                (
                    "verdict_object_sha256",
                    rel_path_option(verdict_object_sha.as_deref()),
                ),
                ("source_conclusion_superseded", PValue::Bool(superseded)),
            ]);
            if let Some((_, c)) = counts.iter_mut().find(|(op, _)| op == operator) {
                c.tally(&record);
            }
            targets.push(record);
        }
    }
    if theorem_values.is_empty() {
        for source_doc in [&authority, &source] {
            if let Some(PValue::Arr(items)) = source_doc.get("variants") {
                let re = Regex::new(r"\btheorem=([A-Za-z_][A-Za-z0-9_]*)").unwrap();
                for entry in items {
                    if let Some(line) = entry.get("verdict_line").and_then(PValue::as_str) {
                        if let Some(m) = re.find(line) {
                            if let Some(g) = m.group(line, 1) {
                                theorem_values.insert(g.to_string());
                            }
                        }
                    }
                }
            }
        }
        if let Some(theorem_manifest) = cfg.theorem_manifest {
            let theorem_path = root.join(theorem_manifest);
            if theorem_path.is_file() {
                let text = fs::read(&theorem_path)
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default();
                let re = Regex::new(r"\b(?:theorem|task)=([A-Za-z_][A-Za-z0-9_]*)").unwrap();
                for m in re.find_iter(&text) {
                    if let Some(g) = m.group(&text, 1) {
                        theorem_values.insert(g.to_string());
                    }
                }
            }
        }
    }
    if theorem_values.is_empty() {
        return Err(Refusal::new(
            "MissingIdentity",
            format!(
                "{config_name}: no checked verdict transcript was available to derive the theorem name"
            ),
        ));
    }
    if theorem_values.len() != 1 {
        let list: Vec<String> = theorem_values.iter().cloned().collect();
        return Err(Refusal::new(
            "TheoremMismatch",
            format!(
                "{config_name}: checked verdicts disagree on the theorem name: {}",
                gov_util::py_list_repr(&list)
            ),
        ));
    }
    let theorem = theorem_values.iter().next().cloned().unwrap_or_default();
    for record in &mut targets {
        record.set("theorem", PValue::str(theorem.clone()));
    }
    targets.sort_by(|a, b| {
        (
            a.get("operator").and_then(PValue::as_str).unwrap_or(""),
            a.get("index").and_then(PValue::as_i64).unwrap_or(0),
        )
            .cmp(&(
                b.get("operator").and_then(PValue::as_str).unwrap_or(""),
                b.get("index").and_then(PValue::as_i64).unwrap_or(0),
            ))
    });
    let mut all_counts = Counts::default();
    for record in &targets {
        all_counts.tally(record);
    }
    counts.push(("all".to_string(), all_counts.clone()));
    fallbacks.sort_by(|a, b| {
        (
            a.get("id").and_then(PValue::as_str).unwrap_or(""),
            a.get("field").and_then(PValue::as_str).unwrap_or(""),
        )
            .cmp(&(
                b.get("id").and_then(PValue::as_str).unwrap_or(""),
                b.get("field").and_then(PValue::as_str).unwrap_or(""),
            ))
    });
    let byte_recomputation = PValue::obj(vec![
        (
            "object_recomputed_from_bytes",
            PValue::int(all_counts.object_recomputed_from_bytes),
        ),
        (
            "object_committed_manifest_fallback",
            PValue::int(all_counts.object_committed_manifest_fallback),
        ),
        (
            "statement_recomputed_from_bytes",
            PValue::int(all_counts.statement_recomputed_from_bytes),
        ),
        (
            "statement_committed_manifest_fallback",
            PValue::int(all_counts.statement_committed_manifest_fallback),
        ),
        (
            "verdict_recomputed_from_bytes",
            PValue::int(all_counts.verdict_recomputed_from_bytes),
        ),
        (
            "conclusion_committed_manifest_fallback",
            PValue::int(all_counts.conclusion_committed_manifest_fallback),
        ),
        ("fallbacks", PValue::arr(fallbacks)),
    ]);
    let counts_value = PValue::Obj(
        counts
            .iter()
            .map(|(name, c)| (name.clone(), c.to_pvalue()))
            .collect(),
    );
    Ok(PValue::obj(vec![
        ("schema", PValue::str(TARGET_SCHEMA)),
        ("manifest", PValue::str(rel(root, &root.join(cfg.out)))),
        ("deliverable", PValue::str("T11.103.7")),
        ("experiment", PValue::str(cfg.experiment)),
        ("source_variant_manifest", PValue::str(cfg.source_manifest)),
        ("source_variant_manifest_sha256", PValue::str(source_sha)),
        (
            "authority_variant_manifest",
            PValue::str(cfg.authority_manifest),
        ),
        (
            "authority_variant_manifest_sha256",
            PValue::str(authority_sha),
        ),
        ("authority_note", PValue::str(cfg.authority_note)),
        ("theorem", PValue::str(theorem)),
        (
            "operators_order",
            PValue::Arr(operators_order.into_iter().map(PValue::str).collect()),
        ),
        ("binding_note", PValue::str(BINDING_NOTE)),
        ("byte_recomputation", byte_recomputation),
        ("counts", counts_value),
        ("targets", PValue::Arr(targets)),
    ]))
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn verify_digest(
    root: &Path,
    relpath: &str,
    bound_sha: &str,
    kind: &str,
    what: &str,
    fallback_sha: Option<&str>,
    record_id: &str,
    field: &str,
    check_bytes: bool,
    fallbacks: &mut Vec<PValue>,
) -> Result<bool, Refusal> {
    let path = root.join(relpath);
    if check_bytes && path.is_file() {
        let found = sha256_file(&path).map_err(|e| Refusal::new(kind, e))?;
        if found != bound_sha {
            return Err(Refusal::new(
                kind,
                format!(
                    "{record_id}: {what} {relpath} bytes hash to {found}, bound manifest says {bound_sha}"
                ),
            )
            .with_record_field(record_id, field)
            .with_expected_found(Some(bound_sha), Some(&found)));
        }
        return Ok(true);
    }
    let Some(fallback) = fallback_sha else {
        return Err(Refusal::new(
            "UnverifiableIdentity",
            format!(
                "{record_id}: {what} bytes absent/not checked ({relpath}) and no committed-manifest digest available"
            ),
        ));
    };
    if !is_hex64_str(fallback) {
        return Err(Refusal::new(
            "MalformedIdentity",
            format!("{record_id}: committed-manifest fallback digest for {what} is malformed"),
        ));
    }
    if fallback != bound_sha {
        return Err(Refusal::new(
            kind,
            format!(
                "{record_id}: {what} bound digest {bound_sha} disagrees with committed-manifest digest {fallback} (bytes not recomputed: {relpath})"
            ),
        )
        .with_record_field(record_id, field)
        .with_expected_found(Some(fallback), Some(bound_sha)));
    }
    fallbacks.push(PValue::obj(vec![
        ("id", PValue::str(record_id)),
        ("field", PValue::str(field)),
        ("path", PValue::str(relpath)),
        ("source", PValue::str("committed-manifest-fallback")),
    ]));
    Ok(false)
}

pub fn validate_record(
    record: &PValue,
    root: &Path,
    source_record: Option<&PValue>,
    authority_record: Option<&PValue>,
    experiment: Option<&str>,
    expected_theorem: Option<&str>,
    check_bytes: bool,
) -> Result<PValue, Refusal> {
    if record.as_obj().is_none() {
        return Err(Refusal::new(
            "MalformedIdentity",
            "target record is not a JSON object".to_string(),
        ));
    }
    let label = record_label(record);
    let record_id = require_nonempty_str(record, "id", &label)?;
    let exp = require_nonempty_str(record, "experiment", &record_id)?;
    if let Some(expected) = experiment {
        if exp != expected {
            return Err(Refusal::new(
                "IdentityMismatch",
                format!(
                    "{record_id}: record experiment {} != manifest experiment {}",
                    gov_util::py_repr(&exp),
                    gov_util::py_repr(expected)
                ),
            )
            .with_record_field(&record_id, "experiment"));
        }
    }
    let operator = require_nonempty_str(record, "operator", &record_id)?;
    if !OPERATORS.contains(&operator.as_str()) {
        return Err(Refusal::new(
            "MalformedIdentity",
            format!(
                "{record_id}: unknown operator {}",
                gov_util::py_repr(&operator)
            ),
        )
        .with_record_field(&record_id, "operator"));
    }
    if record.get("index").is_none() {
        return Err(
            Refusal::new("MissingIdentity", format!("{record_id}: index is absent"))
                .with_record_field(&record_id, "index"),
        );
    }
    let index = record.get("index").cloned().unwrap_or(PValue::Null);
    let index_i = match &index {
        PValue::Int(n) if *n >= 0 => *n,
        PValue::UInt(_) => index.as_i64().unwrap_or(-1),
        _ => -1,
    };
    if index_i < 0 {
        return Err(Refusal::new(
            "MalformedIdentity",
            format!("{record_id}: index must be a non-negative integer"),
        )
        .with_record_field(&record_id, "index"));
    }
    let expected_id = format!(
        "{}:{operator}:{index_i:03}",
        exp.to_lowercase().replace('.', "")
    );
    if record_id != expected_id {
        return Err(Refusal::new(
            "MalformedIdentity",
            format!("{record_id}: id does not match experiment/operator/index ({expected_id})"),
        )
        .with_record_field(&record_id, "id"));
    }
    if let Some(src) = source_record {
        let src_op = src.get("operator").cloned().unwrap_or(PValue::Null);
        let src_idx = src.get("index").cloned().unwrap_or(PValue::Null);
        if src_op != PValue::Str(operator.clone()) || src_idx != index {
            return Err(Refusal::new(
                "IdentityMismatch",
                format!(
                    "{record_id}: source manifest record is {}:{}",
                    pv_str(src.get("operator")),
                    pv_str(src.get("index"))
                ),
            )
            .with_record_field(&record_id, "index"));
        }
    }
    let theorem = require_nonempty_str(record, "theorem", &record_id)?;
    if let Some(expected) = expected_theorem {
        if theorem != expected {
            return Err(Refusal::new(
                "TheoremMismatch",
                format!(
                    "{record_id}: theorem {} != manifest theorem {}",
                    gov_util::py_repr(&theorem),
                    gov_util::py_repr(expected)
                ),
            )
            .with_record_field(&record_id, "theorem")
            .with_expected_found(Some(expected), Some(&theorem)));
        }
    }
    let object_path = require_nonempty_str(record, "object_path", &record_id)?;
    let statement_path = require_nonempty_str(record, "statement_path", &record_id)?;
    let query_path = require_nonempty_str(record, "query_path", &record_id)?;
    let object_sha = require_digest(record, "object_sha256", &record_id)?;
    let statement_sha = require_digest(record, "statement_sha256", &record_id)?;
    let query_sha = require_digest(record, "query_sha256", &record_id)?;
    if let Some(src) = source_record {
        if src.get("object_path").and_then(PValue::as_str) != Some(object_path.as_str()) {
            return Err(Refusal::new(
                "IdentityMismatch",
                format!(
                    "{record_id}: object_path {object_path} != source manifest {}",
                    pv_str(src.get("object_path"))
                ),
            )
            .with_record_field(&record_id, "object_path"));
        }
        if src.get("query_path").and_then(PValue::as_str) != Some(query_path.as_str()) {
            return Err(Refusal::new(
                "IdentityMismatch",
                format!(
                    "{record_id}: query_path {query_path} != source manifest {}",
                    pv_str(src.get("query_path"))
                ),
            )
            .with_record_field(&record_id, "query_path"));
        }
    }
    if statement_path != query_path {
        return Err(Refusal::new(
            "StatementQueryMismatch",
            format!("{record_id}: statement_path {statement_path} != query_path {query_path}"),
        )
        .with_record_field(&record_id, "statement_path"));
    }
    let fallback_source = source_record.or(authority_record);
    let fallback_object = fallback_source
        .and_then(|s| s.get("object_sha256"))
        .and_then(PValue::as_str);
    let fallback_query = fallback_source
        .and_then(|s| s.get("query_sha256"))
        .and_then(PValue::as_str);
    let mut fallbacks: Vec<PValue> = Vec::new();
    let object_recomputed = verify_digest(
        root,
        &object_path,
        &object_sha,
        "ObjectDigestMismatch",
        "object",
        fallback_object,
        &record_id,
        "object_sha256",
        check_bytes,
        &mut fallbacks,
    )?;
    let statement_recomputed = verify_digest(
        root,
        &statement_path,
        &statement_sha,
        "StatementDigestMismatch",
        "statement",
        fallback_query,
        &record_id,
        "statement_sha256",
        check_bytes,
        &mut fallbacks,
    )?;
    let query_recomputed = verify_digest(
        root,
        &query_path,
        &query_sha,
        "QueryDigestMismatch",
        "query",
        fallback_query,
        &record_id,
        "query_sha256",
        check_bytes,
        &mut fallbacks,
    )?;
    if statement_sha != query_sha {
        return Err(Refusal::new(
            "StatementQueryMismatch",
            format!("{record_id}: statement_sha256 {statement_sha} != query_sha256 {query_sha}"),
        )
        .with_record_field(&record_id, "statement_sha256"));
    }
    if record.get("kernel_status").is_none() {
        return Err(Refusal::new(
            "MissingIdentity",
            format!("{record_id}: kernel_status is absent"),
        )
        .with_record_field(&record_id, "kernel_status"));
    }
    let status = record.get("kernel_status").cloned().unwrap_or(PValue::Null);
    let status_str = status.as_str().unwrap_or("");
    if status_str != "checked" && status_str != "not-checked" {
        return Err(Refusal::new(
            "MalformedIdentity",
            format!("{record_id}: kernel_status must be 'checked' or 'not-checked'"),
        )
        .with_record_field(&record_id, "kernel_status"));
    }
    if record.get("conclusion_sha256").is_none() {
        return Err(Refusal::new(
            "MissingIdentity",
            format!("{record_id}: conclusion_sha256 is absent"),
        )
        .with_record_field(&record_id, "conclusion_sha256"));
    }
    let conclusion_value = record
        .get("conclusion_sha256")
        .cloned()
        .unwrap_or(PValue::Null);
    let auth = authority_record.or(source_record);
    let mut auth_checked: Option<bool> = None;
    let mut auth_conclusion: Option<String> = None;
    if let Some(auth) = auth {
        let auth_status = auth.get("kernel_status");
        let auth_conclusion_val = auth.get("conclusion_sha256");
        if auth_status.and_then(PValue::as_str) == Some("checked") {
            if !is_hex64(auth_conclusion_val) {
                return Err(Refusal::new(
                    "MalformedIdentity",
                    format!(
                        "{record_id}: authority manifest marks checked but conclusion is malformed"
                    ),
                )
                .with_record_field(&record_id, "conclusion_sha256"));
            }
            auth_checked = Some(true);
            auth_conclusion = auth_conclusion_val
                .and_then(PValue::as_str)
                .map(|s| s.to_string());
        } else {
            if auth_conclusion_val.is_some() && !auth_conclusion_val.unwrap().is_null() {
                return Err(Refusal::new(
                    "ConclusionForUnchecked",
                    format!(
                        "{record_id}: authority manifest status {} but conclusion non-null",
                        pv_repr(auth_status)
                    ),
                )
                .with_record_field(&record_id, "conclusion_sha256"));
            }
            auth_checked = Some(false);
        }
    }
    let mut report = PValue::obj(vec![
        ("id", PValue::str(record_id.clone())),
        ("checked", PValue::Bool(status_str == "checked")),
        ("object_recomputed", PValue::Bool(object_recomputed)),
        ("statement_recomputed", PValue::Bool(statement_recomputed)),
        ("query_recomputed", PValue::Bool(query_recomputed)),
        ("verdict_recomputed", PValue::Bool(false)),
        ("fallbacks", PValue::arr(fallbacks.clone())),
    ]);
    if status_str == "not-checked" {
        if !conclusion_value.is_null() {
            return Err(Refusal::new(
                "ConclusionForUnchecked",
                format!("{record_id}: kernel_status=not-checked requires conclusion_sha256=null"),
            )
            .with_record_field(&record_id, "conclusion_sha256"));
        }
        if auth_checked == Some(true) {
            return Err(Refusal::new(
                "KernelStatusMismatch",
                format!(
                    "{record_id}: bound record is not-checked but authority manifest records checked"
                ),
            )
            .with_record_field(&record_id, "kernel_status"));
        }
        if let Some(verdict_path) = record.get("verdict_path") {
            if !verdict_path.is_null() {
                let Some(vp) = verdict_path.as_str().filter(|s| !s.is_empty()) else {
                    return Err(Refusal::new(
                        "MalformedIdentity",
                        format!("{record_id}: verdict_path must be null or a non-empty string"),
                    )
                    .with_record_field(&record_id, "verdict_path"));
                };
                let vpath = root.join(vp);
                if check_bytes && vpath.is_file() {
                    let data = fs::read(&vpath).unwrap_or_default();
                    let records = parse_verdict_records(&data, &vpath);
                    if records
                        .iter()
                        .any(|r| r.full_checked() && r.object_sha256 == object_sha)
                    {
                        return Err(Refusal::new(
                            "KernelStatusMismatch",
                            format!(
                                "{record_id}: bound not-checked but {vp} has a checked verdict for this object"
                            ),
                        )
                        .with_record_field(&record_id, "kernel_status"));
                    }
                }
            }
        }
        return Ok(report);
    }
    let conclusion = require_digest(record, "conclusion_sha256", &record_id)?;
    if let Some(_) = auth {
        if auth_checked != Some(true) {
            return Err(Refusal::new(
                "KernelStatusMismatch",
                format!(
                    "{record_id}: bound record is checked but authority manifest does not record checked"
                ),
            )
            .with_record_field(&record_id, "kernel_status"));
        }
        if auth_conclusion.as_deref() != Some(conclusion.as_str()) {
            return Err(Refusal::new(
                "ConclusionMismatch",
                format!(
                    "{record_id}: conclusion_sha256 {conclusion} != authority manifest {}",
                    auth_conclusion.as_deref().unwrap_or("None")
                ),
            )
            .with_record_field(&record_id, "conclusion_sha256")
            .with_expected_found(Some(&conclusion), auth_conclusion.as_deref()));
        }
    }
    let verdict_path = record.get("verdict_path");
    if let Some(vp_value) = verdict_path.filter(|v| !v.is_null()) {
        let Some(vp) = vp_value.as_str().filter(|s| !s.is_empty()) else {
            return Err(Refusal::new(
                "MalformedIdentity",
                format!("{record_id}: verdict_path must be null or a non-empty string"),
            )
            .with_record_field(&record_id, "verdict_path"));
        };
        let vpath = root.join(vp);
        if check_bytes && vpath.is_file() {
            let data = fs::read(&vpath).unwrap_or_default();
            if let Some(stored) = record.get("verdict_sha256").filter(|v| !v.is_null()) {
                if !is_hex64(Some(stored)) {
                    return Err(Refusal::new(
                        "MalformedIdentity",
                        format!("{record_id}: verdict_sha256 is not 64 lowercase hex characters"),
                    )
                    .with_record_field(&record_id, "verdict_sha256"));
                }
                let stored = stored.as_str().unwrap_or("");
                let found = sha256_bytes(&data);
                if found != stored {
                    return Err(Refusal::new(
                        "VerdictDigestMismatch",
                        format!(
                            "{record_id}: verdict transcript {vp} hashes to {found}, bound manifest says {stored}"
                        ),
                    )
                    .with_record_field(&record_id, "verdict_sha256")
                    .with_expected_found(Some(stored), Some(&found)));
                }
            }
            let records = parse_verdict_records(&data, &vpath);
            let full: Vec<&ParsedVerdict> = records.iter().filter(|r| r.full_checked()).collect();
            if full.is_empty() {
                return Err(Refusal::new(
                    "VerdictNotChecked",
                    format!("{record_id}: verdict transcript {vp} has no full checked verdict"),
                )
                .with_record_field(&record_id, "verdict_path"));
            }
            let matching: Vec<&&ParsedVerdict> = full
                .iter()
                .filter(|r| r.object_sha256 == object_sha)
                .collect();
            if matching.is_empty() {
                let found = &full[0].object_sha256;
                return Err(Refusal::new(
                    "VerdictObjectMismatch",
                    format!(
                        "{record_id}: verdict binds object {found}, bound target object is {object_sha}"
                    ),
                )
                .with_record_field(&record_id, "verdict_path")
                .with_expected_found(Some(&object_sha), Some(found)));
            }
            let mut conclusions: BTreeSet<String> = BTreeSet::new();
            for m in &matching {
                conclusions.insert(m.conclusion_sha256.clone());
            }
            if conclusions.len() != 1 {
                let list: Vec<String> = conclusions.into_iter().collect();
                return Err(Refusal::new(
                    "ConclusionMismatch",
                    format!(
                        "{record_id}: matching checked verdicts disagree on conclusion: {}",
                        gov_util::py_list_repr(&list)
                    ),
                )
                .with_record_field(&record_id, "conclusion_sha256"));
            }
            let verdict = matching[0];
            if verdict.theorem != theorem {
                return Err(Refusal::new(
                    "VerdictTheoremMismatch",
                    format!(
                        "{record_id}: verdict theorem {} != bound theorem {}",
                        gov_util::py_repr(&verdict.theorem),
                        gov_util::py_repr(&theorem)
                    ),
                )
                .with_record_field(&record_id, "theorem")
                .with_expected_found(Some(&theorem), Some(&verdict.theorem)));
            }
            if verdict.conclusion_sha256 != conclusion {
                return Err(Refusal::new(
                    "ConclusionMismatch",
                    format!(
                        "{record_id}: bound conclusion_sha256 {conclusion} != verdict conclusion {}",
                        verdict.conclusion_sha256
                    ),
                )
                .with_record_field(&record_id, "conclusion_sha256")
                .with_expected_found(Some(&conclusion), Some(&verdict.conclusion_sha256)));
            }
            if let Some(stored_vobj) = record.get("verdict_object_sha256").filter(|v| !v.is_null())
            {
                if !is_hex64(Some(stored_vobj)) {
                    return Err(Refusal::new(
                        "MalformedIdentity",
                        format!(
                            "{record_id}: verdict_object_sha256 is not 64 lowercase hex characters"
                        ),
                    )
                    .with_record_field(&record_id, "verdict_object_sha256"));
                }
                let stored_vobj = stored_vobj.as_str().unwrap_or("");
                if stored_vobj != verdict.object_sha256 {
                    return Err(Refusal::new(
                        "VerdictObjectMismatch",
                        format!(
                            "{record_id}: recorded verdict_object_sha256 {stored_vobj} != verdict object {}",
                            verdict.object_sha256
                        ),
                    )
                    .with_record_field(&record_id, "verdict_object_sha256")
                    .with_expected_found(Some(&verdict.object_sha256), Some(stored_vobj)));
                }
            }
            report.set("verdict_recomputed", PValue::Bool(true));
        } else if auth_checked == Some(true)
            && auth_conclusion.as_deref() == Some(conclusion.as_str())
        {
            fallbacks.push(PValue::obj(vec![
                ("id", PValue::str(record_id.clone())),
                ("field", PValue::str("verdict_path")),
                ("path", PValue::str(vp)),
                ("source", PValue::str("committed-manifest-fallback")),
            ]));
        } else {
            return Err(Refusal::new(
                "MissingVerdict",
                format!(
                    "{record_id}: verdict transcript {vp} is absent and no committed verdict conclusion fallback matches"
                ),
            )
            .with_record_field(&record_id, "verdict_path"));
        }
    } else if auth_checked == Some(true) && auth_conclusion.as_deref() == Some(conclusion.as_str())
    {
        fallbacks.push(PValue::obj(vec![
            ("id", PValue::str(record_id.clone())),
            ("field", PValue::str("verdict_path")),
            ("path", PValue::Null),
            ("source", PValue::str("committed-manifest-fallback")),
        ]));
    } else {
        return Err(Refusal::new(
            "MissingIdentity",
            format!(
                "{record_id}: checked target has no verdict_path and no authority conclusion fallback"
            ),
        )
        .with_record_field(&record_id, "verdict_path"));
    }
    report.set("fallbacks", PValue::arr(fallbacks));
    Ok(report)
}

pub fn validate_manifest(
    data: &PValue,
    root: &Path,
    config_name: Option<&str>,
    check_bytes: bool,
) -> Result<PValue, Refusal> {
    if data.as_obj().is_none() {
        return Err(Refusal::new(
            "MalformedManifest",
            "manifest is not a JSON object".to_string(),
        ));
    }
    let schema = data.get("schema");
    if schema.and_then(PValue::as_str) != Some(TARGET_SCHEMA) {
        return Err(Refusal::new(
            "MalformedManifest",
            format!(
                "manifest schema {} != expected {}",
                pv_repr(schema),
                gov_util::py_repr(TARGET_SCHEMA)
            ),
        ));
    }
    let experiment = data.get("experiment");
    let experiment_str = experiment.and_then(PValue::as_str);
    let experiment_plain = experiment_str.unwrap_or("");
    let mut selected_config = config_name.map(|s| s.to_string());
    if selected_config.is_none() {
        for name in CONFIG_NAMES {
            if let Some(cfg) = config(name) {
                if Some(cfg.experiment) == experiment_str {
                    selected_config = Some(name.to_string());
                    break;
                }
            }
        }
    }
    let Some(config_name) = selected_config.as_deref() else {
        return Err(Refusal::new(
            "MalformedManifest",
            format!(
                "cannot identify experiment config for {}",
                pv_repr(experiment)
            ),
        ));
    };
    let Some(cfg) = config(config_name) else {
        return Err(Refusal::new(
            "MalformedManifest",
            format!(
                "cannot identify experiment config for {}",
                pv_repr(experiment)
            ),
        ));
    };
    if experiment_str != Some(cfg.experiment) {
        return Err(Refusal::new(
            "MalformedManifest",
            format!(
                "manifest experiment {} != config experiment {}",
                pv_repr(experiment),
                gov_util::py_repr(cfg.experiment)
            ),
        ));
    }
    let theorem_value = data.get("theorem");
    let theorem = match theorem_value {
        Some(PValue::Str(s)) if !s.is_empty() => s.clone(),
        _ => {
            return Err(Refusal::new(
                "MissingIdentity",
                "manifest theorem is absent/malformed".to_string(),
            ))
        }
    };
    let source_path = root.join(cfg.source_manifest);
    let authority_path = root.join(cfg.authority_manifest);
    if !source_path.is_file() {
        return Err(Refusal::new(
            "MissingInput",
            format!("variant manifest missing: {}", cfg.source_manifest),
        ));
    }
    if !authority_path.is_file() {
        return Err(Refusal::new(
            "MissingInput",
            format!(
                "authority variant manifest missing: {}",
                cfg.authority_manifest
            ),
        ));
    }
    let source = load_json_doc(&source_path, "variant manifest")?;
    let authority = load_json_doc(&authority_path, "authority variant manifest")?;
    let source_map = variant_map(&source)?;
    let authority_map = variant_map(&authority)?;
    let targets = match data.get("targets") {
        Some(PValue::Arr(items)) => items.clone(),
        _ => {
            return Err(Refusal::new(
                "MalformedManifest",
                "manifest targets must be a list".to_string(),
            ))
        }
    };
    let mut seen: BTreeSet<(String, i64)> = BTreeSet::new();
    let mut fallbacks: Vec<PValue> = Vec::new();
    let mut accepted = 0i64;
    let mut checked = 0i64;
    let mut not_checked = 0i64;
    let mut object_bytes = 0i64;
    let mut statement_bytes = 0i64;
    let mut query_bytes = 0i64;
    let mut verdict_bytes = 0i64;
    for record in &targets {
        if record.as_obj().is_none() {
            return Err(Refusal::new(
                "MalformedIdentity",
                "target record is not a JSON object".to_string(),
            ));
        }
        let operator = record.get("operator").and_then(PValue::as_str);
        let index = record
            .get("index")
            .filter(|v| matches!(v, PValue::Int(_) | PValue::UInt(_)))
            .and_then(PValue::as_i64);
        let key = match (operator, index) {
            (Some(op), Some(idx)) => Some((op.to_string(), idx)),
            _ => None,
        };
        if let Some(k) = &key {
            if seen.contains(k) {
                return Err(Refusal::new(
                    "DuplicateRecord",
                    format!(
                        "{experiment_plain}: duplicate target record {}:{:03}",
                        k.0, k.1
                    ),
                ));
            }
            seen.insert(k.clone());
        }
        let report = validate_record(
            record,
            root,
            key.as_ref().and_then(|k| source_map.get(k)),
            key.as_ref().and_then(|k| authority_map.get(k)),
            experiment_str,
            Some(&theorem),
            check_bytes,
        )?;
        let Some(k) = key else {
            return Err(Refusal::new(
                "MalformedIdentity",
                "target record has malformed operator/index".to_string(),
            ));
        };
        if !source_map.contains_key(&k) {
            return Err(Refusal::new(
                "UnknownRecord",
                format!(
                    "{experiment_plain}: target record {}:{:03} is not in the source manifest",
                    k.0, k.1
                ),
            ));
        }
        if !authority_map.contains_key(&k) {
            return Err(Refusal::new(
                "UnknownRecord",
                format!(
                    "{experiment_plain}: target record {}:{:03} is not in the authority manifest",
                    k.0, k.1
                ),
            ));
        }
        accepted += 1;
        let is_checked = report.get("checked").and_then(PValue::as_bool) == Some(true);
        if is_checked {
            checked += 1;
        } else {
            not_checked += 1;
        }
        if report.get("object_recomputed").and_then(PValue::as_bool) == Some(true) {
            object_bytes += 1;
        }
        if report.get("statement_recomputed").and_then(PValue::as_bool) == Some(true) {
            statement_bytes += 1;
        }
        if report.get("query_recomputed").and_then(PValue::as_bool) == Some(true) {
            query_bytes += 1;
        }
        if report.get("verdict_recomputed").and_then(PValue::as_bool) == Some(true) {
            verdict_bytes += 1;
        }
        if let Some(PValue::Arr(items)) = report.get("fallbacks") {
            fallbacks.extend(items.iter().cloned());
        }
    }
    let mut missing: Vec<&(String, i64)> =
        source_map.keys().filter(|k| !seen.contains(*k)).collect();
    missing.sort();
    if let Some((operator, index)) = missing.first() {
        return Err(Refusal::new(
            "MissingVariant",
            format!(
                "{experiment_plain}: source manifest variant {operator}:{index:03} has no target record"
            ),
        ));
    }
    fallbacks.sort_by(|a, b| {
        (
            a.get("id").and_then(PValue::as_str).unwrap_or(""),
            a.get("field").and_then(PValue::as_str).unwrap_or(""),
        )
            .cmp(&(
                b.get("id").and_then(PValue::as_str).unwrap_or(""),
                b.get("field").and_then(PValue::as_str).unwrap_or(""),
            ))
    });
    Ok(PValue::obj(vec![
        (
            "manifest",
            data.get("manifest").cloned().unwrap_or(PValue::Null),
        ),
        ("experiment", PValue::str(cfg.experiment)),
        ("records", PValue::int(targets.len() as i64)),
        ("accepted", PValue::int(accepted)),
        ("checked", PValue::int(checked)),
        ("not_checked", PValue::int(not_checked)),
        ("object_recomputed_from_bytes", PValue::int(object_bytes)),
        (
            "statement_recomputed_from_bytes",
            PValue::int(statement_bytes),
        ),
        ("query_recomputed_from_bytes", PValue::int(query_bytes)),
        ("verdict_recomputed_from_bytes", PValue::int(verdict_bytes)),
        ("fallbacks", PValue::arr(fallbacks)),
    ]))
}

impl Refusal {
    fn with_record_id(mut self, report: &PValue) -> Refusal {
        if let Some(id) = report.get("id").and_then(PValue::as_str) {
            self.message = format!("{self} (record_id={id})");
        }
        self
    }
}

// ---------------------------------------------------------------------------
// Summaries and CLI
// ---------------------------------------------------------------------------

fn get_i64(doc: &PValue, key: &str) -> i64 {
    doc.get(key).and_then(PValue::as_i64).unwrap_or(0)
}

fn print_generation_summary(config_name: &str, header: &PValue) {
    let counts = header.get("counts").cloned().unwrap_or(PValue::Null);
    let all = counts.get("all").cloned().unwrap_or(PValue::Null);
    println!(
        "{config_name}: {} bound target(s) from {}",
        get_i64(&all, "total"),
        header
            .get("source_variant_manifest")
            .and_then(PValue::as_str)
            .unwrap_or("")
    );
    println!(
        "operator                  total checked not-checked concl-bound concl-null object-bytes statement-bytes verdict-bytes superseded"
    );
    let order: Vec<String> = header
        .get("operators_order")
        .and_then(PValue::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    for operator in &order {
        let c = counts.get(operator).cloned().unwrap_or(PValue::Null);
        println!(
            "{:<25} {:>5} {:>7} {:>11} {:>11} {:>10} {:>12} {:>15} {:>13} {:>10}",
            operator,
            get_i64(&c, "total"),
            get_i64(&c, "checked"),
            get_i64(&c, "not_checked"),
            get_i64(&c, "conclusions_bound"),
            get_i64(&c, "conclusions_null"),
            get_i64(&c, "object_recomputed_from_bytes"),
            get_i64(&c, "statement_recomputed_from_bytes"),
            get_i64(&c, "verdict_recomputed_from_bytes"),
            get_i64(&c, "source_conclusion_superseded"),
        );
    }
    println!(
        "{:<25} {:>5} {:>7} {:>11} {:>11} {:>10} {:>12} {:>15} {:>13} {:>10}",
        "all",
        get_i64(&all, "total"),
        get_i64(&all, "checked"),
        get_i64(&all, "not_checked"),
        get_i64(&all, "conclusions_bound"),
        get_i64(&all, "conclusions_null"),
        get_i64(&all, "object_recomputed_from_bytes"),
        get_i64(&all, "statement_recomputed_from_bytes"),
        get_i64(&all, "verdict_recomputed_from_bytes"),
        get_i64(&all, "source_conclusion_superseded"),
    );
    let br = header
        .get("byte_recomputation")
        .cloned()
        .unwrap_or(PValue::Null);
    let fallbacks = br.get("fallbacks").and_then(PValue::as_arr).unwrap_or(&[]);
    let total = get_i64(&all, "total");
    let checked = get_i64(&all, "checked");
    println!(
        "  theorem={} object_recomputed={}/{} statement_recomputed={}/{} verdict_recomputed={}/{} fallbacks={}",
        header.get("theorem").and_then(PValue::as_str).unwrap_or(""),
        get_i64(&br, "object_recomputed_from_bytes"),
        total,
        get_i64(&br, "statement_recomputed_from_bytes"),
        total,
        get_i64(&br, "verdict_recomputed_from_bytes"),
        checked,
        fallbacks.len(),
    );
    for item in fallbacks {
        println!(
            "  not-recomputed-from-bytes: {} {} ({}) via {}",
            pv_str(item.get("id")),
            pv_str(item.get("field")),
            pv_str(item.get("path")),
            pv_str(item.get("source")),
        );
    }
    println!(
        "  wrote {}",
        header
            .get("manifest")
            .and_then(PValue::as_str)
            .unwrap_or("")
    );
}

fn print_validation_report(config_name: &str, report: &PValue) {
    let records = get_i64(report, "records");
    let checked = get_i64(report, "checked");
    println!(
        "{config_name}: accepted {}/{} bound target(s) (checked={}, not-checked={}; object-bytes={}/{}, statement-bytes={}/{}, query-bytes={}/{}, verdict-bytes={}/{}; fallbacks={})",
        get_i64(report, "accepted"),
        records,
        checked,
        get_i64(report, "not_checked"),
        get_i64(report, "object_recomputed_from_bytes"),
        records,
        get_i64(report, "statement_recomputed_from_bytes"),
        records,
        get_i64(report, "query_recomputed_from_bytes"),
        records,
        get_i64(report, "verdict_recomputed_from_bytes"),
        checked,
        report.get("fallbacks").and_then(PValue::as_arr).map(|v| v.len()).unwrap_or(0),
    );
    if let Some(PValue::Arr(items)) = report.get("fallbacks") {
        for item in items {
            println!(
                "  not-recomputed-from-bytes: {} {} ({}) via {}",
                pv_str(item.get("id")),
                pv_str(item.get("field")),
                pv_str(item.get("path")),
                pv_str(item.get("source")),
            );
        }
    }
}

fn option_value(argv: &[String], flag: &str) -> Result<Option<String>, Refusal> {
    let Some(pos) = argv.iter().position(|a| a == flag) else {
        return Ok(None);
    };
    match argv.get(pos + 1) {
        Some(value) => Ok(Some(value.clone())),
        None => Err(Refusal::new("Usage", format!("{flag} needs a value"))),
    }
}

fn run_inner(argv: &[String]) -> Result<i32, Refusal> {
    let root_arg = option_value(argv, "--root")?;
    let evidence_arg = option_value(argv, "--experiment")?;
    let path_arg = option_value(argv, "--path")?;
    let checking = argv.iter().any(|a| a == "--check" || a == "--validate");
    let root = match root_arg {
        Some(value) => PathBuf::from(value),
        None => repo_root(),
    };
    let selected: Vec<String> = match evidence_arg {
        Some(ref value) => {
            if config(value).is_none() {
                eprintln!(
                    "variant_target_manifest: unknown experiment {} (known: {})",
                    gov_util::py_repr(value),
                    CONFIG_NAMES.join(", ")
                );
                return Ok(2);
            }
            vec![value.clone()]
        }
        None => CONFIG_NAMES.iter().map(|s| s.to_string()).collect(),
    };
    if checking {
        let mut reports: Vec<(String, PValue)> = Vec::new();
        if let Some(path_arg) = path_arg {
            let target_path = PathBuf::from(&path_arg);
            if !target_path.is_file() {
                return Err(Refusal::new(
                    "MissingInput",
                    format!("target manifest missing: {path_arg}"),
                ));
            }
            let data = load_json_doc(&target_path, "target manifest")?;
            let selected = if evidence_arg.is_none() {
                let mut inferred = None;
                for name in CONFIG_NAMES {
                    if let Some(cfg) = config(name) {
                        if data.get("experiment").and_then(PValue::as_str) == Some(cfg.experiment) {
                            inferred = Some(name.to_string());
                            break;
                        }
                    }
                }
                let Some(inferred) = inferred else {
                    return Err(Refusal::new(
                        "MalformedManifest",
                        format!("cannot infer experiment from manifest {path_arg}"),
                    ));
                };
                vec![inferred]
            } else {
                selected
            };
            for name in selected {
                let report = validate_manifest(&data, &root, Some(&name), true)?;
                reports.push((name, report));
            }
        } else {
            for name in &selected {
                let cfg = config(name).unwrap();
                let target_path = root.join(cfg.out);
                if !target_path.is_file() {
                    return Err(Refusal::new(
                        "MissingInput",
                        format!("target manifest missing: {}", cfg.out),
                    ));
                }
                let data = load_json_doc(&target_path, "target manifest")?;
                let report = validate_manifest(&data, &root, Some(name), true)?;
                reports.push((name.clone(), report));
            }
        }
        for (name, report) in reports {
            print_validation_report(&name, &report);
        }
        return Ok(0);
    }
    for name in &selected {
        let header = build_target_manifest(name, &root)?;
        let cfg = config(name).unwrap();
        let out_path = root.join(cfg.out);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| Refusal::new("MissingInput", format!("{}: {e}", parent.display())))?;
        }
        let text = format!("{}\n", header.dumps_pretty(2, false, true));
        fs::write(&out_path, text.as_bytes())
            .map_err(|e| Refusal::new("MissingInput", format!("{}: {e}", out_path.display())))?;
        print_generation_summary(name, &header);
    }
    Ok(0)
}

pub fn run_cli(argv: &[String]) -> i32 {
    match run_inner(argv) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("variant_target_manifest: REFUSED: {error}");
            1
        }
    }
}
