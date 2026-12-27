//! Native port of `tools/pending_repair_ledger.py` (T11.131.7d).
//!
//! Deterministic, fail-closed pending-repair ledger and repair planner over
//! admitted official rows whose committed answer artefacts use unbound
//! proof-local identifiers. Preserves CLI, refusals, ordering, hashes, source
//! provenance scan, dry-run raw-mutation guard and JSON/Markdown rendering.
//! **No Python runtime dependency; not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::tools::answer_self_containment as asc;
use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::py_json::J;
use crate::tools::sha256;

pub const COVERAGE_REL: &str = "research/axis-a/coverage.csv";
pub const SCANNER_REPORT_REL: &str = "research/axis-a/answer-self-containment.json";
pub const ALLOWLIST_REL: &str = "tools/answer_self_containment_allowlist.json";
pub const STATUS_REPORT_REL: &str = "research/axis-a/self-containment-admission-status.json";
pub const EVIDENCE_REFUSALS_REL: &str = "research/axis-a/evidence-refusals.csv";
pub const EMIT_RS_REL: &str = "src/tools/emit.rs";
pub const SHIFT_IR_REL: &str = "src/tools/shift_ir.rs";
pub const PROVENANCE_SOURCES: [&str; 2] = [EMIT_RS_REL, SHIFT_IR_REL];
pub const OBSERVATIONS_REL: &str = "research/axis-a/observations";
pub const REPORT_JSON_REL: &str = "research/axis-a/self-containment-pending-repair.json";
pub const REPORT_MD_REL: &str = "research/axis-a/self-containment-pending-repair.md";

pub const SCHEMA: &str = "tekmerion.self-containment-pending-repair.v1";
pub const SCANNER_SCHEMA: &str = "tekmerion.answer-self-containment.v1";
pub const STATUS_SCHEMA: &str = "tekmerion.self-containment-admission-status.v1";

pub const CLASS_PENDING: &str = "pending_repair_unbound";
pub const REPAIR_STATUS_PENDING: &str = "pending_repair";
pub const STRICT_STATUS_PENDING: &str = "pending_repair_unbound";
pub const STRICT_ELIGIBLE: bool = false;

pub const EXPECTED_PENDING_ROWS: usize = 33;
pub const EXPECTED_DISTINCT_NAMES: usize = 12;
pub const EXPECTED_OCCURRENCES: i64 = 37;
pub const EXPECTED_NAME_ROW_COUNTS: [(&str, usize); 2] = [("mmlemma", 3), ("swlemma", 5)];

pub const FORBIDDEN_READ_PARTS: [&str; 4] =
    ["/.bench/", "/proofs/", "/ml_files/", "/toplevel-thms/"];

pub const PROTECTED_WRITE_PATTERNS: [&str; 8] = [
    COVERAGE_REL,
    SCANNER_REPORT_REL,
    ALLOWLIST_REL,
    STATUS_REPORT_REL,
    EVIDENCE_REFUSALS_REL,
    EMIT_RS_REL,
    SHIFT_IR_REL,
    OBSERVATIONS_REL,
];

pub const REQUIRED_REFUSAL_COLUMNS: [&str; 10] = [
    "task",
    "arch",
    "target",
    "helper",
    "helper_kind",
    "defining_file",
    "defining_commit",
    "class",
    "disposition",
    "sealed_boundary_reason",
];

pub const REPAIR_EVIDENCE_KEYS: [&str; 9] = [
    "emitter_commit",
    "emission_receipt",
    "evaluator_verdict",
    "evaluator_receipt",
    "sealed_replay_receipt",
    "admission_channel",
    "admission_receipt",
    "new_answer_sha256",
    "live_scanner_status",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairError {
    Ledger(String),
    RawMutation(String),
}

impl RepairError {
    pub fn message(&self) -> &str {
        match self {
            RepairError::Ledger(message) | RepairError::RawMutation(message) => message,
        }
    }
}

pub type LedgerResult<T> = Result<T, RepairError>;

fn lerr<T>(message: impl Into<String>) -> LedgerResult<T> {
    Err(RepairError::Ledger(message.into()))
}

fn rerr<T>(message: impl Into<String>) -> LedgerResult<T> {
    Err(RepairError::RawMutation(message.into()))
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

pub fn default_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(resolved) = path.canonicalize() {
        return resolved;
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    let mut root_dir = false;
    for component in absolute.components() {
        match component {
            Component::Prefix(prefix) => parts.push(prefix.as_os_str().to_os_string()),
            Component::RootDir => root_dir = true,
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(last) = parts.last() {
                    if last != ".." {
                        parts.pop();
                    } else if !root_dir {
                        parts.push(std::ffi::OsString::from(".."));
                    }
                } else if !root_dir {
                    parts.push(std::ffi::OsString::from(".."));
                }
            }
            Component::Normal(part) => parts.push(part.to_os_string()),
        }
    }
    let mut out = PathBuf::new();
    if root_dir {
        out.push("/");
    }
    for part in parts {
        out.push(part);
    }
    out
}

fn j_obj(pairs: Vec<(&str, J)>) -> J {
    J::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn j_str(text: impl Into<String>) -> J {
    J::Str(text.into())
}

fn j_string_array(items: &[String]) -> J {
    J::Arr(items.iter().cloned().map(J::Str).collect())
}

fn json_to_j(value: &Json) -> J {
    match value {
        Json::Null => J::Null,
        Json::Bool(flag) => J::Bool(*flag),
        Json::Num(number) => J::Float(*number),
        Json::Int(number) => J::Int(*number),
        Json::UInt(number) => J::UInt(*number),
        Json::Str(text) => J::Str(text.clone()),
        Json::Arr(items) => J::Arr(items.iter().map(json_to_j).collect()),
        Json::Obj(members) => J::Obj(
            members
                .iter()
                .map(|(key, item)| (key.clone(), json_to_j(item)))
                .collect(),
        ),
    }
}

fn load_report_json(path: &Path, label: &str) -> LedgerResult<J> {
    let bytes = fs::read(path)
        .map_err(|error| RepairError::Ledger(format!("{label} unreadable: {error}")))?;
    let parsed = json::parse_exact(&bytes)
        .map_err(|error| RepairError::Ledger(format!("{label} unreadable: {error}")))?;
    Ok(json_to_j(&parsed))
}

fn is_json_object(value: &J) -> bool {
    matches!(value, J::Obj(_))
}

fn is_json_array(value: &J) -> bool {
    matches!(value, J::Arr(_))
}

fn is_python_int(value: &J) -> bool {
    matches!(value, J::Int(_) | J::UInt(_) | J::BigInt(_))
}

fn int_as_i64(value: &J) -> Option<i64> {
    if !is_python_int(value) {
        return None;
    }
    value.as_i64()
}

fn py_eq(a: &J, b: &J) -> bool {
    match (a, b) {
        (J::Null, J::Null) => true,
        (J::Bool(x), J::Bool(y)) => x == y,
        (J::Str(x), J::Str(y)) => x == y,
        (J::Arr(x), J::Arr(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(x, y)| py_eq(x, y))
        }
        (J::Obj(x), J::Obj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(key, value)| {
                    y.iter()
                        .find(|(other_key, _)| other_key == key)
                        .map(|(_, other_value)| py_eq(value, other_value))
                        .unwrap_or(false)
                })
        }
        _ => {
            if let (Some(x), Some(y)) = (a.as_bigint(), b.as_bigint()) {
                return x == y;
            }
            if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
                return x == y;
            }
            false
        }
    }
}

fn py_repr_opt(value: Option<&J>) -> String {
    value
        .map(|item| item.py_repr())
        .unwrap_or_else(|| "None".to_string())
}

fn py_str_opt(value: Option<&J>) -> String {
    value
        .map(|item| item.py_str())
        .unwrap_or_else(|| "None".to_string())
}

fn str_field<'a>(value: &'a J, key: &str) -> Option<&'a str> {
    value.get(key).and_then(J::as_str)
}

fn str_array(value: Option<&J>) -> Vec<String> {
    match value {
        Some(J::Arr(items)) => items.iter().map(J::py_str).collect(),
        _ => Vec::new(),
    }
}

fn field_string(value: &J, key: &str) -> String {
    value.get(key).map(|item| item.py_str()).unwrap_or_default()
}

fn field_bool_exact(value: &J, key: &str, expected: bool) -> bool {
    matches!(value.get(key), Some(J::Bool(flag)) if *flag == expected)
}

// ---------------------------------------------------------------------------
// Path and coverage loading
// ---------------------------------------------------------------------------

fn sha256_file(path: &Path) -> LedgerResult<String> {
    sha256::hex_file(path).map_err(RepairError::Ledger)
}

fn is_hex64_value(value: &J) -> bool {
    match value {
        J::Str(text) if text.chars().count() == 64 => text
            .to_lowercase()
            .chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase()),
        _ => false,
    }
}

fn assert_safe_read_path(path: &Path) -> LedgerResult<()> {
    let posix = format!("/{}", path.to_string_lossy().replace('\\', "/"));
    for part in FORBIDDEN_READ_PARTS {
        if posix.contains(part) {
            return lerr(format!(
                "forbidden proof/bench source path: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

fn assert_required_readable(root: &Path, rel: &str, label: &str) -> LedgerResult<PathBuf> {
    let path = root.join(rel);
    assert_safe_read_path(&path)?;
    if !path.is_file() {
        return lerr(format!("{label} missing: {rel}"));
    }
    Ok(path)
}

fn parse_task(task: &str) -> LedgerResult<(String, String, String)> {
    let parts: Vec<&str> = task.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.is_empty()) {
        return lerr(format!("malformed task id: {}", gov_util::py_repr(task)));
    }
    Ok((
        parts[0].to_string(),
        parts[1].to_string(),
        parts[2].to_string(),
    ))
}

fn observation_paths(task: &str) -> LedgerResult<(String, String)> {
    let (arch, base, theorem) = parse_task(task)?;
    let dir = format!("{OBSERVATIONS_REL}/{arch}__{base}__{theorem}");
    Ok((format!("{dir}/answer.fed"), format!("{dir}/statement.txt")))
}

fn parse_csv_rows(
    text: &str,
    label: &str,
) -> LedgerResult<(Vec<String>, Vec<BTreeMap<String, String>>)> {
    let records =
        csv::parse(text).map_err(|error| RepairError::Ledger(format!("{label}: {error}")))?;
    let Some((header, body)) = records.split_first() else {
        return Ok((Vec::new(), Vec::new()));
    };
    let mut rows = Vec::new();
    for record in body {
        let mut map = BTreeMap::new();
        for (index, column) in header.iter().enumerate() {
            let value = record.get(index).cloned().unwrap_or_default();
            map.insert(column.clone(), value);
        }
        rows.push(map);
    }
    Ok((header.clone(), rows))
}

fn load_coverage(root: &Path) -> LedgerResult<(Vec<BTreeMap<String, String>>, usize, String)> {
    let path = assert_required_readable(root, COVERAGE_REL, "coverage ledger")?;
    let coverage_sha = sha256_file(&path)?;
    let text = fs::read_to_string(&path).map_err(|error| RepairError::Ledger(error.to_string()))?;
    let (_header, rows) = parse_csv_rows(&text, "coverage ledger")?;
    let total = rows.len();
    let accepted: Vec<BTreeMap<String, String>> = rows
        .into_iter()
        .filter(|row| row.get("status").map(|s| s.as_str()) == Some("official_accepted"))
        .collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for row in &accepted {
        let task = row.get("task").cloned().unwrap_or_default();
        if !seen.insert(task) {
            return lerr("duplicate official_accepted task in coverage ledger");
        }
    }
    Ok((accepted, total, coverage_sha))
}

fn load_scanner_report(root: &Path, coverage_sha: &str, allowlist_sha: &str) -> LedgerResult<J> {
    let path = assert_required_readable(root, SCANNER_REPORT_REL, "scanner report")?;
    let report = load_report_json(&path, "scanner report")?;
    if !is_json_object(&report) {
        return lerr("scanner report is not an object");
    }
    let schema = report.get("schema");
    if schema.and_then(J::as_str) != Some(SCANNER_SCHEMA) {
        return lerr(format!(
            "scanner report schema {} != {}",
            py_repr_opt(schema),
            gov_util::py_repr(SCANNER_SCHEMA)
        ));
    }
    if report.get("coverage_sha256").and_then(J::as_str) != Some(coverage_sha) {
        return lerr("scanner report coverage_sha256 disagrees with committed coverage.csv");
    }
    if report.get("allowlist_sha256").and_then(J::as_str) != Some(allowlist_sha) {
        return lerr("scanner report allowlist_sha256 disagrees with committed allowlist");
    }
    let rows = report.get("rows");
    let rows_ok = matches!(rows, Some(J::Arr(items)) if !items.is_empty());
    if !rows_ok {
        return lerr("scanner report rows is not a non-empty list");
    }
    Ok(report)
}

fn load_status_report(root: &Path, coverage_sha: &str, scanner_sha: &str) -> LedgerResult<J> {
    let path = assert_required_readable(root, STATUS_REPORT_REL, "strict status report")?;
    let report = load_report_json(&path, "strict status report")?;
    if !is_json_object(&report) || report.get("schema").and_then(J::as_str) != Some(STATUS_SCHEMA) {
        return lerr("strict status report schema mismatch");
    }
    if report.get("coverage_sha256").and_then(J::as_str) != Some(coverage_sha) {
        return lerr("strict status report coverage_sha256 disagrees");
    }
    if report.get("scanner_report_sha256").and_then(J::as_str) != Some(scanner_sha) {
        return lerr("strict status report scanner_report_sha256 disagrees");
    }
    let rows_ok = matches!(report.get("rows"), Some(J::Arr(items)) if !items.is_empty());
    if !rows_ok {
        return lerr("strict status report rows is not a non-empty list");
    }
    Ok(report)
}

fn load_refusals(
    root: &Path,
    pending_tasks: &[String],
) -> LedgerResult<BTreeMap<String, BTreeMap<String, String>>> {
    let path = assert_required_readable(root, EVIDENCE_REFUSALS_REL, "evidence-refusals manifest")?;
    let text = fs::read_to_string(&path).map_err(|error| RepairError::Ledger(error.to_string()))?;
    let (header, rows) = parse_csv_rows(&text, "evidence-refusals")?;
    let header_set: BTreeSet<&str> = header.iter().map(String::as_str).collect();
    let missing_cols: Vec<&str> = REQUIRED_REFUSAL_COLUMNS
        .iter()
        .copied()
        .filter(|column| !header_set.contains(column))
        .collect();
    if !missing_cols.is_empty() {
        return lerr(format!(
            "evidence-refusals.csv missing columns: {}",
            missing_cols.join(", ")
        ));
    }
    let mut by_task: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in rows {
        let task = row.get("task").cloned().unwrap_or_default();
        if task.is_empty() {
            return lerr("evidence-refusals.csv has a row without task");
        }
        if by_task.contains_key(&task) {
            return lerr(format!("evidence-refusals.csv duplicate task {task}"));
        }
        by_task.insert(task, row);
    }
    let pending_set: BTreeSet<String> = pending_tasks.iter().cloned().collect();
    let by_task_set: BTreeSet<String> = by_task.keys().cloned().collect();
    if pending_set != by_task_set {
        let missing: Vec<String> = pending_set.difference(&by_task_set).cloned().collect();
        let extra: Vec<String> = by_task_set.difference(&pending_set).cloned().collect();
        let mut message = "evidence-refusals.csv tasks disagree with pending rows".to_string();
        if !missing.is_empty() {
            let head = &missing[..missing.len().min(5)];
            message.push_str(&format!("; missing={}", gov_util::py_list_repr(head)));
        }
        if !extra.is_empty() {
            let head = &extra[..extra.len().min(5)];
            message.push_str(&format!("; extra={}", gov_util::py_list_repr(head)));
        }
        return lerr(message);
    }
    Ok(by_task)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UnboundName {
    name: String,
    occurrences: i64,
    first_line: i64,
}

fn unbound_names_from_row(row: &J, task: &str) -> LedgerResult<Vec<UnboundName>> {
    let items = match row.get("unbound_identifiers") {
        Some(J::Arr(items)) => items,
        _ => return lerr(format!("{task}: unbound_identifiers is not a list")),
    };
    let mut names: Vec<UnboundName> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for item in items {
        if !is_json_object(item) {
            return lerr(format!("{task}: unbound identifier entry is not an object"));
        }
        let name = match item.get("name") {
            Some(J::Str(name)) if !name.is_empty() => name.clone(),
            _ => return lerr(format!("{task}: unbound identifier has no name")),
        };
        if seen.contains(&name) {
            return lerr(format!(
                "{task}: duplicate unbound identifier {}",
                gov_util::py_repr(&name)
            ));
        }
        seen.insert(name.clone());
        let occ = match item.get("occurrences") {
            Some(value) if is_python_int(value) => int_as_i64(value).unwrap_or(0),
            _ => 0,
        };
        if occ <= 0 {
            return lerr(format!(
                "{task}: bad occurrences for {}",
                gov_util::py_repr(&name)
            ));
        }
        let first_line = match item.get("first_line") {
            Some(value) if is_python_int(value) => int_as_i64(value).unwrap_or(0),
            _ => 0,
        };
        if first_line <= 0 {
            return lerr(format!(
                "{task}: bad first_line for {}",
                gov_util::py_repr(&name)
            ));
        }
        names.push(UnboundName {
            name,
            occurrences: occ,
            first_line,
        });
    }
    names.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(recorded) = row.get("unbound_count") {
        if !matches!(recorded, J::Null) {
            if !py_eq(recorded, &J::Int(names.len() as i64)) {
                return lerr(format!(
                    "{task}: unbound_count={} disagrees with {} entries",
                    recorded.py_str(),
                    names.len()
                ));
            }
        }
    }
    Ok(names)
}

// ---------------------------------------------------------------------------
// Emitter source provenance scan
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Decl {
    line: i64,
    end_line: i64,
    kind: String,
    symbol: String,
}

struct SourceIndex {
    lines: Vec<String>,
    symbols: Vec<Decl>,
    sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Origin {
    source: String,
    kind: String,
    symbol: String,
    declaration_line: i64,
    declaration_end_line: i64,
    occurrence_lines: Vec<i64>,
    origin_type: String,
    dynamic_construction: Option<String>,
}

impl Origin {
    fn to_j(&self) -> J {
        let mut pairs: Vec<(&str, J)> = vec![
            ("source", j_str(self.source.clone())),
            ("kind", j_str(self.kind.clone())),
            ("symbol", j_str(self.symbol.clone())),
            ("declaration_line", J::Int(self.declaration_line)),
            ("declaration_end_line", J::Int(self.declaration_end_line)),
            (
                "occurrence_lines",
                J::Arr(self.occurrence_lines.iter().map(|n| J::Int(*n)).collect()),
            ),
            ("origin_type", j_str(self.origin_type.clone())),
        ];
        if let Some(construction) = &self.dynamic_construction {
            pairs.push(("dynamic_construction", j_str(construction.clone())));
        }
        j_obj(pairs)
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn contains_word(line: &str, name: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let pattern: Vec<char> = name.chars().collect();
    if pattern.is_empty() || pattern.len() > chars.len() {
        return false;
    }
    for start in 0..=chars.len() - pattern.len() {
        if chars[start..start + pattern.len()] == pattern[..] {
            let before_ok = start == 0 || !is_word_char(chars[start - 1]);
            let after = start + pattern.len();
            let after_ok = after >= chars.len() || !is_word_char(chars[after]);
            if before_ok && after_ok {
                return true;
            }
        }
    }
    false
}

fn parse_decl_line(line: &str) -> Option<(String, String)> {
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    if len >= 3 && chars[0] == 'p' && chars[1] == 'u' && chars[2] == 'b' {
        i = 3;
        if i < len && chars[i] == '(' {
            i += 1;
            while i < len && chars[i] != ')' {
                i += 1;
            }
            if i >= len {
                return None;
            }
            i += 1;
        }
        let start = i;
        while i < len && chars[i].is_whitespace() {
            i += 1;
        }
        if i == start {
            return None;
        }
    }
    let kind = if i + 5 <= len && chars[i..i + 5] == ['c', 'o', 'n', 's', 't'] {
        i += 5;
        "const"
    } else if i + 2 <= len && chars[i..i + 2] == ['f', 'n'] {
        i += 2;
        "fn"
    } else {
        return None;
    };
    let start = i;
    while i < len && chars[i].is_whitespace() {
        i += 1;
    }
    if i == start {
        return None;
    }
    let sym_start = i;
    while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    if i == sym_start {
        return None;
    }
    Some((kind.to_string(), chars[sym_start..i].iter().collect()))
}

fn declaration_symbols(lines: &[String]) -> Vec<Decl> {
    let mut decls: Vec<Decl> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if let Some((kind, symbol)) = parse_decl_line(line) {
            decls.push(Decl {
                line: (index + 1) as i64,
                end_line: 0,
                kind,
                symbol,
            });
        }
    }
    let total = lines.len() as i64;
    for index in 0..decls.len() {
        let end_line = if index + 1 < decls.len() {
            decls[index + 1].line - 1
        } else {
            total
        };
        decls[index].end_line = end_line;
    }
    decls
}

fn load_source_indexes(root: &Path) -> LedgerResult<BTreeMap<String, SourceIndex>> {
    let mut indexes: BTreeMap<String, SourceIndex> = BTreeMap::new();
    for rel in PROVENANCE_SOURCES {
        let path = assert_required_readable(root, rel, "emitter source")?;
        let text =
            fs::read_to_string(&path).map_err(|error| RepairError::Ledger(error.to_string()))?;
        let lines: Vec<String> = gov_util::splitlines_py(&text)
            .iter()
            .map(|line| (*line).to_string())
            .collect();
        let symbols = declaration_symbols(&lines);
        let digest = sha256_file(&path)?;
        indexes.insert(
            rel.to_string(),
            SourceIndex {
                lines,
                symbols,
                sha256: digest,
            },
        );
    }
    Ok(indexes)
}

fn enclosing_symbol(index: &SourceIndex, line_no: i64) -> Option<&Decl> {
    index
        .symbols
        .iter()
        .find(|sym| sym.line <= line_no && line_no <= sym.end_line)
}

fn find_symbol<'a>(index: &'a SourceIndex, symbol: &str) -> Option<&'a Decl> {
    index.symbols.iter().find(|sym| sym.symbol == symbol)
}

fn literal_origins(name: &str, indexes: &BTreeMap<String, SourceIndex>) -> Vec<Origin> {
    let mut found: BTreeMap<(String, String, String, i64, i64), Origin> = BTreeMap::new();
    for (rel, index) in indexes {
        for (offset, line) in index.lines.iter().enumerate() {
            let line_no = (offset + 1) as i64;
            if line.trim_start().starts_with("//") {
                continue;
            }
            if !contains_word(line, name) {
                continue;
            }
            let Some(sym) = enclosing_symbol(index, line_no) else {
                continue;
            };
            let key = (
                rel.clone(),
                sym.kind.clone(),
                sym.symbol.clone(),
                sym.line,
                sym.end_line,
            );
            let entry = found.entry(key).or_insert_with(|| Origin {
                source: rel.clone(),
                kind: sym.kind.clone(),
                symbol: sym.symbol.clone(),
                declaration_line: sym.line,
                declaration_end_line: sym.end_line,
                occurrence_lines: Vec::new(),
                origin_type: "literal_template_reference".to_string(),
                dynamic_construction: None,
            });
            entry.occurrence_lines.push(line_no);
        }
    }
    let mut origins: Vec<Origin> = found.into_values().collect();
    for origin in &mut origins {
        origin.occurrence_lines.sort();
        origin.occurrence_lines.dedup();
    }
    origins.sort_by(origin_sort_key);
    origins
}

fn dynamic_match(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix("BIGNUM_")?;
    let (prefix, after_prefix) = if let Some(rest) = rest.strip_prefix("FROMBEBYTES_") {
        ("FROMBEBYTES", rest)
    } else if let Some(rest) = rest.strip_prefix("FROMLEBYTES_") {
        ("FROMLEBYTES", rest)
    } else {
        return None;
    };
    let limbs = after_prefix.strip_suffix("_CORRECT")?;
    if limbs.is_empty() || !limbs.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    Some((prefix.to_string(), limbs.to_string()))
}

fn span<'a>(index: &'a SourceIndex, origin: &Origin) -> &'a [String] {
    let start = (origin.declaration_line - 1).max(0) as usize;
    let end = (origin.declaration_end_line.max(0) as usize).min(index.lines.len());
    if start >= end || start >= index.lines.len() {
        &[]
    } else {
        &index.lines[start..end]
    }
}

fn dynamic_origins(name: &str, indexes: &BTreeMap<String, SourceIndex>) -> Vec<Origin> {
    let Some((prefix, limbs)) = dynamic_match(name) else {
        return Vec::new();
    };
    let Some(index) = indexes.get(EMIT_RS_REL) else {
        return Vec::new();
    };
    let Some(core) = find_symbol(index, "byte_order_core_name") else {
        return Vec::new();
    };
    let Some(derive) = find_symbol(index, "byte_order_derive") else {
        return Vec::new();
    };
    let core_span = span(index, &origin_from_decl(EMIT_RS_REL, core));
    let format_pattern = "BIGNUM_{prefix}_{limbs}_CORRECT";
    let prefix_quoted = format!("\"{prefix}\"");
    let has_format = core_span.iter().any(|line| line.contains(format_pattern));
    let has_prefix = core_span.iter().any(|line| line.contains(&prefix_quoted));
    if !(has_format && has_prefix) {
        return Vec::new();
    }
    let mut core_occ: Vec<i64> = Vec::new();
    for line_no in core.line..=core.end_line {
        let line = &index.lines[(line_no - 1) as usize];
        if line.contains("BIGNUM_{prefix}") || line.contains(&prefix_quoted) {
            core_occ.push(line_no);
        }
    }
    let mut derive_occ: Vec<i64> = Vec::new();
    for line_no in derive.line..=derive.end_line {
        let line = &index.lines[(line_no - 1) as usize];
        if line.contains("byte_order_core_name(") {
            derive_occ.push(line_no);
        }
    }
    if derive_occ.is_empty() {
        return Vec::new();
    }
    let construction = format!("BIGNUM_{prefix}_{limbs}_CORRECT");
    core_occ.sort();
    core_occ.dedup();
    derive_occ.sort();
    derive_occ.dedup();
    vec![
        Origin {
            source: EMIT_RS_REL.to_string(),
            kind: core.kind.clone(),
            symbol: core.symbol.clone(),
            declaration_line: core.line,
            declaration_end_line: core.end_line,
            occurrence_lines: core_occ,
            origin_type: "dynamic_template_construction".to_string(),
            dynamic_construction: Some(construction.clone()),
        },
        Origin {
            source: EMIT_RS_REL.to_string(),
            kind: derive.kind.clone(),
            symbol: derive.symbol.clone(),
            declaration_line: derive.line,
            declaration_end_line: derive.end_line,
            occurrence_lines: derive_occ,
            origin_type: "dynamic_template_construction".to_string(),
            dynamic_construction: Some(construction),
        },
    ]
}

fn origin_from_decl(source: &str, decl: &Decl) -> Origin {
    Origin {
        source: source.to_string(),
        kind: decl.kind.clone(),
        symbol: decl.symbol.clone(),
        declaration_line: decl.line,
        declaration_end_line: decl.end_line,
        occurrence_lines: Vec::new(),
        origin_type: String::new(),
        dynamic_construction: None,
    }
}

fn origin_sort_key(a: &Origin, b: &Origin) -> std::cmp::Ordering {
    a.source
        .cmp(&b.source)
        .then(a.declaration_line.cmp(&b.declaration_line))
        .then(a.symbol.cmp(&b.symbol))
        .then(a.kind.cmp(&b.kind))
        .then(a.occurrence_lines.cmp(&b.occurrence_lines))
}

fn name_origins(name: &str, indexes: &BTreeMap<String, SourceIndex>) -> LedgerResult<Vec<Origin>> {
    let mut origins = literal_origins(name, indexes);
    origins.extend(dynamic_origins(name, indexes));
    let mut dedup: BTreeMap<(String, String, String, i64, Vec<i64>, String), Origin> =
        BTreeMap::new();
    for origin in origins {
        let key = (
            origin.source.clone(),
            origin.kind.clone(),
            origin.symbol.clone(),
            origin.declaration_line,
            origin.occurrence_lines.clone(),
            origin.origin_type.clone(),
        );
        dedup.insert(key, origin);
    }
    let mut result: Vec<Origin> = dedup.into_values().collect();
    result.sort_by(origin_sort_key);
    if result.is_empty() {
        return lerr(format!(
            "no emitter/template provenance origin found for unbound identifier {}",
            gov_util::py_repr(name)
        ));
    }
    Ok(result)
}

fn score_origin(index: &SourceIndex, origin: &Origin, answer_text: &str) -> i64 {
    let mut score = 0i64;
    for line in span(index, origin) {
        let stripped = line.trim();
        if stripped.chars().count() >= 15 && answer_text.contains(stripped) {
            score += 1;
        }
    }
    score
}

fn origin_list_for_symbols(origins: &[Origin]) -> Vec<String> {
    let set: BTreeSet<String> = origins
        .iter()
        .map(|o| format!("{}:{}@{}", o.source, o.symbol, o.declaration_line))
        .collect();
    set.into_iter().collect()
}

fn select_row_origin(
    name: &str,
    origins: &[Origin],
    indexes: &BTreeMap<String, SourceIndex>,
    answer_text: &str,
) -> LedgerResult<(Origin, i64)> {
    let mut scored: Vec<(i64, Origin)> = Vec::new();
    for origin in origins {
        let index = indexes.get(&origin.source).unwrap();
        scored.push((score_origin(index, origin, answer_text), origin.clone()));
    }
    let best_score = scored.iter().map(|(score, _)| *score).max().unwrap_or(0);
    let mut top: Vec<Origin> = scored
        .into_iter()
        .filter(|(score, _)| *score == best_score)
        .map(|(_, origin)| origin)
        .collect();
    if best_score == 0 && origin_list_for_symbols(&top).len() > 1 {
        if top
            .iter()
            .all(|origin| origin.origin_type == "dynamic_template_construction")
        {
            let mut callers: Vec<Origin> = Vec::new();
            for (index_in_top, origin) in top.iter().enumerate() {
                let index = indexes.get(&origin.source).unwrap();
                let others: BTreeSet<String> = top
                    .iter()
                    .enumerate()
                    .filter(|(other_index, _)| *other_index != index_in_top)
                    .map(|(_, other)| other.symbol.clone())
                    .collect();
                let is_caller = span(index, origin).iter().any(|line| {
                    others
                        .iter()
                        .any(|other| line.contains(&format!("{other}(")))
                });
                if is_caller {
                    callers.push(origin.clone());
                }
            }
            if callers.len() == 1 {
                top = callers;
            }
        }
        if origin_list_for_symbols(&top).len() > 1 {
            let mut pairs: Vec<String> = top
                .iter()
                .map(|origin| format!("{}:{}", origin.source, origin.symbol))
                .collect();
            pairs.sort();
            return lerr(format!(
                "ambiguous template origin for {}: multiple candidates with zero answer overlap: {}",
                gov_util::py_repr(name),
                pairs.join(", ")
            ));
        }
    }
    top.sort_by(origin_sort_key);
    let chosen = top.into_iter().next().unwrap();
    Ok((chosen, best_score))
}

// ---------------------------------------------------------------------------
// Identifier occurrence lines and repair strategy
// ---------------------------------------------------------------------------

fn identifier_occurrence_lines(
    answer_text: &str,
    names: &BTreeSet<String>,
) -> BTreeMap<String, Vec<i64>> {
    let code = asc::strip_ocaml_surface(answer_text);
    let mut lines: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for name in names {
        lines.insert(name.clone(), Vec::new());
    }
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0usize;
    let mut line = 1i64;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            i += 1;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '\'')
            {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            if let Some(entry) = lines.get_mut(&token) {
                entry.push(line);
            }
        } else {
            i += 1;
        }
    }
    lines
}

fn repair_strategy(name: &str) -> J {
    let common_refs_mm = || -> J {
        J::Arr(vec![
            j_str("research/receipts/xcii747-answer-self-containment-audit.md"),
            j_str("research/decisions/0015-answer-self-containment-audit.md"),
            j_str("research/receipts/xcii364-bound-adjudication.md#10.4"),
        ])
    };
    let common_blockers = || -> J {
        J::Arr(vec![
            j_str("template-ported-from-consulted-proof"),
            j_str("src-change-requires-identity-refreeze-new-emission"),
        ])
    };
    if dynamic_match(name).is_some() && name.starts_with("BIGNUM_") {
        let valid = {
            let rest = name.strip_prefix("BIGNUM_").unwrap_or("");
            let prefix_ok = rest.starts_with("FROMBEBYTES_") || rest.starts_with("FROMLEBYTES_");
            let after = if let Some(rest) = rest.strip_prefix("FROMBEBYTES_") {
                rest
            } else {
                rest.strip_prefix("FROMLEBYTES_").unwrap_or("")
            };
            prefix_ok
                && after
                    .strip_suffix("_CORRECT")
                    .map(|limbs| !limbs.is_empty() && limbs.chars().all(|c| c.is_ascii_digit()))
                    .unwrap_or(false)
        };
        if valid {
            return j_obj(vec![
                (
                    "change_class",
                    j_str("inline_derived_from_bytes_core"),
                ),
                (
                    "summary",
                    j_str("Extend the derived byte-order emitter so it generates and inlines the from-bytes core theorem from allowed library primitives instead of citing the sibling routine's upstream *_CORRECT theorem; do not copy upstream proof text. The committed receipt XCII.364 §11.3 classifies these rows as human-proof-dependent and recoverable by own construction through the structural byte-order route."),
                ),
                ("recoverable_by_own_construction", J::Bool(true)),
                ("blocker_codes", common_blockers()),
                (
                    "evidence_refs",
                    J::Arr(vec![
                        j_str("research/receipts/xcii364-bound-adjudication.md#11.3"),
                        j_str("research/receipts/xcii33-byte-order.md"),
                    ]),
                ),
            ]);
        }
    }
    if name == "mmlemma" {
        return j_obj(vec![
            (
                "change_class",
                j_str("define_or_derive_proof_local_helper"),
            ),
            (
                "summary",
                j_str("Define mmlemma locally in the matched ARM template (or derive the needed congruence from allowed library primitives) instead of assuming a benchmark-preamble binding. The x86 templates and the shift-cancel generator already emit local definitions; the ARM montmul/montsqr/almost templates do not."),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            ("evidence_refs", common_refs_mm()),
        ]);
    }
    if name == "swlemma" {
        return j_obj(vec![
            (
                "change_class",
                j_str("define_or_derive_proof_local_helper"),
            ),
            (
                "summary",
                j_str("Define swlemma locally in the matched x86 template (as a WORD_RULE or from allowed library primitives) instead of assuming a benchmark-preamble binding; the shift-cancel generator already emits a local WORD_RULE definition."),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            ("evidence_refs", common_refs_mm()),
        ]);
    }
    if name == "p256k1redlemma" {
        return j_obj(vec![
            (
                "change_class",
                j_str("define_or_derive_proof_local_helper"),
            ),
            (
                "summary",
                j_str("Define p256k1redlemma locally in the matched MODMUL_P256K1 template from allowed library primitives or replace its use with an allowed rewrite; the upstream helper is target-local."),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii364-bound-adjudication.md#10.4"),
                    j_str("research/receipts/xcii16-compositional-modp.md"),
                ]),
            ),
        ]);
    }
    if name == "BIGNUM_FROM_MEMORY_LT_P521" {
        return j_obj(vec![
            (
                "change_class",
                j_str("define_or_derive_proof_local_helper"),
            ),
            (
                "summary",
                j_str("Define BIGNUM_FROM_MEMORY_LT_P521 locally in the matched ARM MONT_P521 template from allowed library primitives (the x86 MONT_X86_P521 templates already define it locally)."),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii364-bound-adjudication.md#10.4"),
                    j_str("research/receipts/xcii19-x86-montgomery.md"),
                ]),
            ),
        ]);
    }
    if name == "WORD_NEGMODINV_SEED_LEMMA_16" {
        return j_obj(vec![
            (
                "change_class",
                j_str("define_or_derive_proof_local_helper"),
            ),
            (
                "summary",
                j_str("Define the mod-16 seed congruence locally in word_newton_tactic from allowed library primitives or replace its use; the helper is a prove in the target's own proof file."),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii364-bound-adjudication.md#10.4"),
                    j_str("research/receipts/xcii35-word-functional.md"),
                ]),
            ),
        ]);
    }
    if name == "ADK_36_TAC" {
        return j_obj(vec![
            ("change_class", j_str("replace_proof_local_tactic")),
            (
                "summary",
                j_str("Replace the target-local ADK_36_TAC close in the matched KARATSUBA template with allowed library primitives/certificates or a self-contained derivation; do not import or copy the upstream tactic."),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii364-bound-adjudication.md#10.4"),
                    j_str("research/receipts/xcii14-karatsuba-3limb.md"),
                ]),
            ),
        ]);
    }
    if name == "lemma1" || name == "lemma2" {
        return j_obj(vec![
            (
                "change_class",
                j_str("define_or_derive_proof_local_helper"),
            ),
            (
                "summary",
                j_str(format!("Define/prove {name} locally in the matched shift_ir template from allowed library primitives or remove the dependency; the template is ported from the upstream shape proof.")),
            ),
            ("recoverable_by_own_construction", J::Bool(true)),
            ("blocker_codes", common_blockers()),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii364-bound-adjudication.md#10.4"),
                    j_str("research/receipts/xcii65-shift-close.md"),
                ]),
            ),
        ]);
    }
    j_obj(vec![
        (
            "change_class",
            j_str("unregistered_repair_strategy"),
        ),
        (
            "summary",
            j_str(format!("No sanctioned repair strategy is registered for {}; derive a self-contained replacement from allowed primitives and record a decision before changing the emitter.", gov_util::py_repr(name))),
        ),
        ("recoverable_by_own_construction", J::Bool(false)),
        (
            "blocker_codes",
            J::Arr(vec![
                j_str("unregistered-identifier-strategy"),
                j_str("src-change-requires-identity-refreeze-new-emission"),
            ]),
        ),
        (
            "evidence_refs",
            J::Arr(vec![j_str(
                "research/receipts/xcii364-bound-adjudication.md#10.4",
            )]),
        ),
    ])
}

fn known_emitter_history(name: &str) -> J {
    if name == "mmlemma" {
        return j_obj(vec![
            (
                "initial_emitter_commit",
                j_str("8c05be4fff0e012021e4432d9111e61ca76086d4"),
            ),
            (
                "initial_emitter_lines",
                J::Arr(vec![J::Int(5344), J::Int(5450)]),
            ),
            (
                "current_template_status",
                j_str("referenced without local definition in the ARM p384 montmul/montsqr/almost templates; the x86 templates and the shift-cancel generator emit a local definition"),
            ),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii747-answer-self-containment-audit.md"),
                    j_str("research/decisions/0015-answer-self-containment-audit.md"),
                ]),
            ),
        ]);
    }
    if name == "swlemma" {
        return j_obj(vec![
            (
                "initial_emitter_commit",
                j_str("c91ba8fb8911bd953bd6333cc1927d1f4157235a"),
            ),
            (
                "initial_emitter_lines",
                J::Arr(vec![J::Int(6477), J::Int(6606)]),
            ),
            (
                "current_template_status",
                j_str("referenced without local definition in the x86 p384 montmul/montsqr/almost/mulx templates; the shift-cancel generator emits a local WORD_RULE definition"),
            ),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii747-answer-self-containment-audit.md"),
                    j_str("research/decisions/0015-answer-self-containment-audit.md"),
                ]),
            ),
        ]);
    }
    j_obj(vec![(
        "note",
        j_str("initial emitter introduction commit is not traced in the existing receipts/decisions; current emitter source lines are recorded in emitter_origins"),
    )])
}

// ---------------------------------------------------------------------------
// Ledger derivation
// ---------------------------------------------------------------------------

pub fn derive_ledger(root: &Path) -> LedgerResult<J> {
    let root = resolve_path(root);
    let (accepted_rows, total_coverage_rows, coverage_sha) = load_coverage(&root)?;
    let accepted_tasks: Vec<String> = accepted_rows
        .iter()
        .map(|row| row.get("task").cloned().unwrap_or_default())
        .collect();
    let mut accepted_by_task: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for row in &accepted_rows {
        accepted_by_task.insert(row.get("task").cloned().unwrap_or_default(), row.clone());
    }

    let allowlist_path = assert_required_readable(&root, ALLOWLIST_REL, "scanner allowlist")?;
    let allowlist_sha = sha256_file(&allowlist_path)?;
    let scanner_path = root.join(SCANNER_REPORT_REL);
    let scanner = load_scanner_report(&root, &coverage_sha, &allowlist_sha)?;
    let scanner_sha = sha256_file(&scanner_path)?;
    let status = load_status_report(&root, &coverage_sha, &scanner_sha)?;
    let indexes = load_source_indexes(&root)?;

    let scanner_rows = scanner
        .get("rows")
        .and_then(J::as_arr)
        .unwrap_or(&[])
        .to_vec();
    let mut scanner_by_task: BTreeMap<String, J> = BTreeMap::new();
    for raw in &scanner_rows {
        if !is_json_object(raw) {
            return lerr("scanner row is not an object");
        }
        let task = match raw.get("task") {
            Some(J::Str(task)) if !task.is_empty() => task.clone(),
            _ => return lerr("scanner row has no task"),
        };
        if scanner_by_task.contains_key(&task) {
            return lerr(format!("duplicate scanner row for task {task}"));
        }
        scanner_by_task.insert(task, raw.clone());
    }
    let accepted_set: BTreeSet<String> = accepted_tasks.iter().cloned().collect();
    let scanner_set: BTreeSet<String> = scanner_by_task.keys().cloned().collect();
    if scanner_set != accepted_set {
        let missing: Vec<String> = accepted_set.difference(&scanner_set).cloned().collect();
        let extra: Vec<String> = scanner_set.difference(&accepted_set).cloned().collect();
        let mut message = "scanner rows disagree with official_accepted rows".to_string();
        if !missing.is_empty() {
            let head = &missing[..missing.len().min(5)];
            message.push_str(&format!("; missing={}", gov_util::py_list_repr(head)));
        }
        if !extra.is_empty() {
            let head = &extra[..extra.len().min(5)];
            message.push_str(&format!("; extra={}", gov_util::py_list_repr(head)));
        }
        return lerr(message);
    }

    let mut pending_scanner_rows: Vec<J> = Vec::new();
    let sorted_accepted: BTreeSet<String> = accepted_tasks.iter().cloned().collect();
    for task in &sorted_accepted {
        let row = scanner_by_task.get(task).unwrap();
        let status_value = row.get("status");
        match status_value.and_then(J::as_str) {
            Some("self_contained") | Some("unbound") => {}
            _ => {
                return lerr(format!(
                    "{task}: unclassified scanner status {}",
                    py_repr_opt(status_value)
                ))
            }
        }
        if status_value.and_then(J::as_str) == Some("unbound") {
            pending_scanner_rows.push(row.clone());
        }
    }
    let pending_tasks: Vec<String> = pending_scanner_rows
        .iter()
        .map(|row| {
            row.get("task")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string()
        })
        .collect();
    if pending_tasks.len() != EXPECTED_PENDING_ROWS {
        return lerr(format!(
            "pending repair rows = {}, expected {EXPECTED_PENDING_ROWS}",
            pending_tasks.len()
        ));
    }
    let scanner_summary = match scanner.get("summary") {
        Some(value) if is_json_object(value) => value.clone(),
        _ => return lerr("scanner report summary is not an object"),
    };
    if !py_eq(
        scanner_summary.get("accepted_rows").unwrap_or(&J::Null),
        &J::Int(accepted_tasks.len() as i64),
    ) {
        return lerr("scanner summary accepted_rows disagrees with coverage");
    }
    if !py_eq(
        scanner_summary.get("unbound_rows").unwrap_or(&J::Null),
        &J::Int(pending_tasks.len() as i64),
    ) {
        return lerr("scanner summary unbound_rows disagrees with derived rows");
    }

    let refusals_by_task = load_refusals(&root, &pending_tasks)?;
    let refusal_sha = sha256_file(&root.join(EVIDENCE_REFUSALS_REL))?;
    let mut status_by_task: BTreeMap<String, J> = BTreeMap::new();
    if let Some(rows) = status.get("rows").and_then(J::as_arr) {
        for row in rows {
            if is_json_object(row) {
                if let Some(task) = row.get("task").and_then(J::as_str) {
                    status_by_task.insert(task.to_string(), row.clone());
                }
            }
        }
    }

    let (library_symbols, _cfg) = asc::load_allowlist(&root)
        .map_err(|error| RepairError::Ledger(format!("scanner allowlist unreadable: {error}")))?;

    let evidence_refs_sorted: Vec<String> = [
        "research/axis-a/answer-self-containment.json",
        "research/axis-a/coverage.csv",
        "research/axis-a/evidence-refusals.csv",
        "research/axis-a/self-containment-admission-status.json",
        "research/receipts/xcii747-answer-self-containment-audit.md",
        "research/receipts/xcii364-bound-adjudication.md",
        "research/decisions/0015-answer-self-containment-audit.md",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect::<BTreeSet<String>>()
    .into_iter()
    .collect();

    let mut rows_out: Vec<(J, String)> = Vec::new();
    let mut name_tasks: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut name_occ: BTreeMap<String, i64> = BTreeMap::new();
    let mut total_occurrences: i64 = 0;

    for scanner_row in &pending_scanner_rows {
        let task = scanner_row
            .get("task")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let (arch, base, theorem) = parse_task(&task)?;
        let (expected_answer_rel, expected_query_rel) = observation_paths(&task)?;
        let scanner_answer_path = scanner_row.get("answer_path");
        if scanner_answer_path.and_then(J::as_str) != Some(expected_answer_rel.as_str()) {
            return lerr(format!(
                "{task}: scanner answer_path {} != {}",
                py_repr_opt(scanner_answer_path),
                gov_util::py_repr(&expected_answer_rel)
            ));
        }
        let scanner_query_path = scanner_row.get("query_path");
        if scanner_query_path.and_then(J::as_str) != Some(expected_query_rel.as_str()) {
            return lerr(format!(
                "{task}: scanner query_path {} != {}",
                py_repr_opt(scanner_query_path),
                gov_util::py_repr(&expected_query_rel)
            ));
        }
        let answer_path = root.join(&expected_answer_rel);
        let query_path = root.join(&expected_query_rel);
        assert_safe_read_path(&answer_path)?;
        assert_safe_read_path(&query_path)?;
        if !answer_path.is_file() || !query_path.is_file() {
            return lerr(format!("{task}: missing committed answer/query artefact"));
        }
        let answer_bytes = fs::read(&answer_path).map_err(|error| {
            RepairError::Ledger(format!("cannot read {}: {error}", answer_path.display()))
        })?;
        let answer_sha = sha256::hex(&answer_bytes);
        if scanner_row.get("answer_sha256").and_then(J::as_str) != Some(answer_sha.as_str()) {
            return lerr(format!(
                "{task}: scanner answer_sha256 disagrees with answer.fed"
            ));
        }
        let expected_bytes_j = scanner_row.get("answer_bytes").cloned().unwrap_or(J::Null);
        if !py_eq(&expected_bytes_j, &J::Int(answer_bytes.len() as i64)) {
            return lerr(format!(
                "{task}: scanner answer_bytes disagrees with answer.fed"
            ));
        }
        let query_sha = sha256_file(&query_path)?;
        if scanner_row.get("query_sha256").and_then(J::as_str) != Some(query_sha.as_str()) {
            return lerr(format!(
                "{task}: scanner query_sha256 disagrees with statement.txt"
            ));
        }
        let answer_text = String::from_utf8(answer_bytes.clone()).map_err(|error| {
            RepairError::Ledger(format!("{task}: non-UTF8 answer/query: {error}"))
        })?;
        let query_text = fs::read_to_string(&query_path).map_err(|error| {
            RepairError::Ledger(format!("{task}: non-UTF8 answer/query: {error}"))
        })?;

        let scanned = asc::scan_answer(&task, &answer_text, &query_text, &library_symbols);
        if let Some(prohibited) = scanned
            .get("prohibited_constructs")
            .and_then(Json::as_array)
        {
            if !prohibited.is_empty() {
                let joined: Vec<String> = prohibited
                    .iter()
                    .map(|item| item.as_str().unwrap_or("").to_string())
                    .collect();
                return lerr(format!(
                    "{task}: prohibited constructs present: {}",
                    joined.join(",")
                ));
            }
        }
        if scanned.get_str("status") != Some("unbound") {
            let status_repr = scanned
                .get_str("status")
                .map(gov_util::py_repr)
                .unwrap_or_else(|| "None".to_string());
            return lerr(format!(
                "{task}: live scanner status {status_repr} != 'unbound'"
            ));
        }
        let scanner_items = unbound_names_from_row(scanner_row, &task)?;
        let live_j = json_to_j(&scanned);
        let live_items = unbound_names_from_row(&live_j, &task)?;
        if scanner_items != live_items {
            return lerr(format!(
                "{task}: live scanner unbound identifiers disagree with committed report"
            ));
        }
        let names: BTreeSet<String> = scanner_items.iter().map(|item| item.name.clone()).collect();
        let occurrence_lines = identifier_occurrence_lines(&answer_text, &names);
        let mut unbound: Vec<J> = Vec::new();
        for item in &scanner_items {
            let lines = occurrence_lines
                .get(&item.name)
                .cloned()
                .unwrap_or_default();
            if lines.len() as i64 != item.occurrences {
                return lerr(format!(
                    "{task}: occurrence line count for {} = {}, expected {}",
                    gov_util::py_repr(&item.name),
                    lines.len(),
                    item.occurrences
                ));
            }
            if lines.is_empty() || lines[0] != item.first_line {
                return lerr(format!(
                    "{task}: first_line for {} disagrees with live scan",
                    gov_util::py_repr(&item.name)
                ));
            }
            unbound.push(j_obj(vec![
                ("name", j_str(item.name.clone())),
                ("occurrences", J::Int(item.occurrences)),
                ("first_line", J::Int(item.first_line)),
                ("lines", J::Arr(lines.iter().map(|n| J::Int(*n)).collect())),
            ]));
        }
        unbound.sort_by(|a, b| {
            a.get("name")
                .and_then(J::as_str)
                .unwrap_or("")
                .cmp(b.get("name").and_then(J::as_str).unwrap_or(""))
        });

        let status_row = match status_by_task.get(&task) {
            Some(row) => row.clone(),
            None => return lerr(format!("{task}: missing from strict status report")),
        };
        let sorted_names: Vec<String> = names.iter().cloned().collect();
        let status_names = status_row.get("unbound_identifiers");
        if !py_eq(
            status_names.unwrap_or(&J::Null),
            &j_string_array(&sorted_names),
        ) {
            return lerr(format!("{task}: strict status unbound names disagree"));
        }
        if status_row.get("classification").and_then(J::as_str) != Some(CLASS_PENDING)
            || status_row.get("status").and_then(J::as_str) != Some("unbound")
            || !field_bool_exact(&status_row, "strict_admission_eligible", false)
            || !field_bool_exact(&status_row, "pending_repair", true)
        {
            return lerr(format!(
                "{task}: strict status does not mark row pending_repair_unbound/ineligible"
            ));
        }

        let refusal = refusals_by_task.get(&task).unwrap();
        let coverage_row = accepted_by_task.get(&task).unwrap();
        let coverage_field = |key: &str| -> J {
            coverage_row
                .get(key)
                .map(|value| j_str(value.clone()))
                .unwrap_or(J::Null)
        };
        let refusal_field = |key: &str| -> J {
            refusal
                .get(key)
                .map(|value| j_str(value.clone()))
                .unwrap_or(J::Null)
        };
        let row_j = j_obj(vec![
            ("task", j_str(task.clone())),
            ("arch", j_str(arch.clone())),
            ("base", j_str(base.clone())),
            ("theorem", j_str(theorem.clone())),
            ("answer_path", j_str(expected_answer_rel.clone())),
            ("answer_sha256", j_str(answer_sha.clone())),
            ("answer_bytes", J::Int(answer_bytes.len() as i64)),
            ("query_path", j_str(expected_query_rel.clone())),
            ("query_sha256", j_str(query_sha.clone())),
            (
                "unbound_identifiers",
                J::Arr(unbound.clone()),
            ),
            ("unbound_count", J::Int(unbound.len() as i64)),
            ("strict_status", j_str(STRICT_STATUS_PENDING)),
            ("classification", j_str(CLASS_PENDING)),
            (
                "strict_admission_eligible",
                J::Bool(STRICT_ELIGIBLE),
            ),
            ("pending_repair", J::Bool(true)),
            ("repair_status", j_str(REPAIR_STATUS_PENDING)),
            ("repair_blocked", J::Bool(true)),
            (
                "coverage_row",
                j_obj(vec![
                    ("arch", coverage_field("arch")),
                    ("op", coverage_field("op")),
                    ("family", coverage_field("family")),
                    ("status", coverage_field("status")),
                    ("solver", coverage_field("solver")),
                    ("provenance", coverage_field("provenance")),
                    ("construction", coverage_field("construction")),
                ]),
            ),
            (
                "evidence_refusal",
                j_obj(vec![
                    ("helper", refusal_field("helper")),
                    ("helper_kind", refusal_field("helper_kind")),
                    ("defining_file", refusal_field("defining_file")),
                    ("defining_commit", refusal_field("defining_commit")),
                    ("class", refusal_field("class")),
                    ("disposition", refusal_field("disposition")),
                    (
                        "sealed_boundary_reason",
                        refusal_field("sealed_boundary_reason"),
                    ),
                    (
                        "source",
                        j_str(format!(
                            "{EVIDENCE_REFUSALS_REL} committed metadata; defining proof file not read"
                        )),
                    ),
                ]),
            ),
            ("evidence_refs", j_string_array(&evidence_refs_sorted)),
        ]);
        rows_out.push((row_j, answer_text));

        for item in &scanner_items {
            name_tasks
                .entry(item.name.clone())
                .or_default()
                .insert(task.clone());
            *name_occ.entry(item.name.clone()).or_insert(0) += item.occurrences;
            total_occurrences += item.occurrences;
        }
    }

    let sorted_names: Vec<String> = name_tasks.keys().cloned().collect();
    let mut provenance_by_name: BTreeMap<String, J> = BTreeMap::new();
    let mut origins_by_name: BTreeMap<String, Vec<Origin>> = BTreeMap::new();
    for name in &sorted_names {
        let origins = name_origins(name, &indexes)?;
        origins_by_name.insert(name.clone(), origins.clone());
        let tasks: Vec<String> = name_tasks[name].iter().cloned().collect();
        let mut helper_rows: Vec<&BTreeMap<String, String>> = tasks
            .iter()
            .filter(|task| {
                refusals_by_task
                    .get(*task)
                    .and_then(|row| row.get("helper"))
                    .map(|helper| helper == name)
                    .unwrap_or(false)
            })
            .map(|task| refusals_by_task.get(task).unwrap())
            .collect();
        let mut inherited_from: Option<String> = None;
        if helper_rows.is_empty() {
            let candidates: Vec<&BTreeMap<String, String>> = tasks
                .iter()
                .filter(|task| {
                    refusals_by_task
                        .get(*task)
                        .and_then(|row| row.get("helper"))
                        .map(|helper| !helper.is_empty())
                        .unwrap_or(false)
                })
                .map(|task| refusals_by_task.get(task).unwrap())
                .collect();
            if let Some(first) = candidates.first() {
                if let Some(helper) = first.get("helper") {
                    if !helper.is_empty() {
                        inherited_from = Some(helper.clone());
                    }
                }
                if let Some(helper) = &inherited_from {
                    helper_rows = tasks
                        .iter()
                        .filter(|task| {
                            refusals_by_task
                                .get(*task)
                                .and_then(|row| row.get("helper"))
                                .map(|value| value == helper)
                                .unwrap_or(false)
                        })
                        .map(|task| refusals_by_task.get(task).unwrap())
                        .collect();
                }
            }
        }
        let upstream = if !helper_rows.is_empty() {
            let collect = |key: &str| -> Vec<String> {
                helper_rows
                    .iter()
                    .map(|row| row.get(key).cloned().unwrap_or_default())
                    .collect::<BTreeSet<String>>()
                    .into_iter()
                    .collect()
            };
            let mut pairs: Vec<(&str, J)> = vec![
                ("helper_kind", j_string_array(&collect("helper_kind"))),
                ("defining_files", j_string_array(&collect("defining_file"))),
                (
                    "defining_commits",
                    j_string_array(&collect("defining_commit")),
                ),
                ("class", j_string_array(&collect("class"))),
                ("dispositions", j_string_array(&collect("disposition"))),
                (
                    "sealed_boundary_reasons",
                    j_string_array(&collect("sealed_boundary_reason")),
                ),
                (
                    "source",
                    j_str(format!(
                        "{EVIDENCE_REFUSALS_REL} committed metadata; defining proof files not read"
                    )),
                ),
                (
                    "receipt",
                    j_str("research/receipts/xcii364-bound-adjudication.md#10"),
                ),
            ];
            if let Some(inherited) = &inherited_from {
                pairs.push(("inherited_from_same_task_helper", j_str(inherited.clone())));
                pairs.push((
                    "note",
                    j_str(format!(
                        "not the recorded first-error helper; helper metadata inherited from the same task's recorded helper {}",
                        gov_util::py_repr(inherited)
                    )),
                ));
            }
            j_obj(pairs)
        } else {
            j_obj(vec![
                (
                    "note",
                    j_str("no committed evidence-refusals metadata for this identifier"),
                ),
                ("source", j_str(EVIDENCE_REFUSALS_REL)),
            ])
        };
        let known_history = known_emitter_history(name);
        let strategy = repair_strategy(name);
        let rows_count = name_tasks[name].len() as i64;
        let occurrences = *name_occ.get(name).unwrap_or(&0);
        provenance_by_name.insert(
            name.clone(),
            j_obj(vec![
                ("identifier", j_str(name.clone())),
                ("rows", J::Int(rows_count)),
                ("occurrences", J::Int(occurrences)),
                ("tasks", j_string_array(&tasks)),
                ("upstream_helper", upstream),
                ("known_emitter_history", known_history),
                (
                    "emitter_origins",
                    J::Arr(origins.iter().map(Origin::to_j).collect()),
                ),
                ("repair_strategy", strategy),
            ]),
        );
    }

    #[derive(Default)]
    struct TemplateGroup {
        template_key: String,
        source: String,
        symbol: String,
        kind: String,
        declaration_line: i64,
        declaration_end_line: i64,
        identifiers: BTreeSet<String>,
        tasks: BTreeSet<String>,
        change_classes: BTreeSet<String>,
        blocker_codes: BTreeSet<String>,
        repair_summaries: BTreeSet<String>,
    }

    let mut template_groups: BTreeMap<String, TemplateGroup> = BTreeMap::new();
    let mut rows_final: Vec<J> = Vec::new();
    for (row_j, answer_text) in &rows_out {
        let mut required_changes: Vec<J> = Vec::new();
        let row_task = row_j
            .get("task")
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let unbound_items = row_j
            .get("unbound_identifiers")
            .and_then(J::as_arr)
            .unwrap_or(&[])
            .to_vec();
        for item in &unbound_items {
            let name = item
                .get("name")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let provenance = provenance_by_name.get(&name).unwrap();
            let origins = origins_by_name.get(&name).unwrap();
            let (chosen, match_score) = select_row_origin(&name, origins, &indexes, answer_text)?;
            let strategy = provenance.get("repair_strategy").unwrap();
            let change_class = strategy
                .get("change_class")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let summary = strategy
                .get("summary")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string();
            let recoverable = matches!(
                strategy.get("recoverable_by_own_construction"),
                Some(J::Bool(true))
            );
            let blocker_codes = strategy
                .get("blocker_codes")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new()));
            let strategy_evidence_refs = strategy
                .get("evidence_refs")
                .cloned()
                .unwrap_or_else(|| J::Arr(Vec::new()));
            let template_key = format!("{}:{}", chosen.source, chosen.symbol);
            let change = j_obj(vec![
                ("identifier", j_str(name.clone())),
                ("change_class", j_str(change_class.clone())),
                ("template_source", j_str(chosen.source.clone())),
                ("template_symbol", j_str(chosen.symbol.clone())),
                ("template_kind", j_str(chosen.kind.clone())),
                ("template_declaration_line", J::Int(chosen.declaration_line)),
                (
                    "template_declaration_end_line",
                    J::Int(chosen.declaration_end_line),
                ),
                (
                    "name_occurrence_lines_in_template",
                    J::Arr(chosen.occurrence_lines.iter().map(|n| J::Int(*n)).collect()),
                ),
                ("answer_overlap_match_lines", J::Int(match_score)),
                ("shared_template_key", j_str(template_key.clone())),
                ("summary", j_str(summary.clone())),
                ("recoverable_by_own_construction", J::Bool(recoverable)),
                ("blocker_codes", blocker_codes.clone()),
                ("evidence_refs", strategy_evidence_refs),
                (
                    "candidate_emitter_origins",
                    j_string_array(
                        &origins
                            .iter()
                            .map(|o| format!("{}:{}@{}", o.source, o.symbol, o.declaration_line))
                            .collect::<Vec<_>>(),
                    ),
                ),
                (
                    "known_emitter_history",
                    provenance
                        .get("known_emitter_history")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "upstream_helper",
                    provenance
                        .get("upstream_helper")
                        .cloned()
                        .unwrap_or(J::Null),
                ),
            ]);
            required_changes.push(change);
            let group = template_groups
                .entry(template_key.clone())
                .or_insert_with(|| TemplateGroup {
                    template_key: template_key.clone(),
                    source: chosen.source.clone(),
                    symbol: chosen.symbol.clone(),
                    kind: chosen.kind.clone(),
                    declaration_line: chosen.declaration_line,
                    declaration_end_line: chosen.declaration_end_line,
                    ..TemplateGroup::default()
                });
            group.identifiers.insert(name.clone());
            group.tasks.insert(row_task.clone());
            group.change_classes.insert(change_class);
            if let Some(codes) = blocker_codes.as_arr() {
                for code in codes {
                    if let Some(text) = code.as_str() {
                        group.blocker_codes.insert(text.to_string());
                    }
                }
            }
            group.repair_summaries.insert(summary);
        }
        let mut row_final = row_j.clone();
        let template_symbols: Vec<String> = required_changes
            .iter()
            .filter_map(|change| {
                change
                    .get("template_symbol")
                    .and_then(J::as_str)
                    .map(|s| s.to_string())
            })
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect();
        let mut row_blockers: BTreeSet<String> = BTreeSet::new();
        for change in &required_changes {
            if let Some(codes) = change.get("blocker_codes").and_then(J::as_arr) {
                for code in codes {
                    if let Some(text) = code.as_str() {
                        row_blockers.insert(text.to_string());
                    }
                }
            }
        }
        row_final.insert("required_template_changes", J::Arr(required_changes));
        row_final.insert("template_symbols", j_string_array(&template_symbols));
        row_final.insert(
            "blocker_codes",
            j_string_array(&row_blockers.into_iter().collect::<Vec<_>>()),
        );
        rows_final.push(row_final);
    }

    let mut name_groups: BTreeMap<String, J> = BTreeMap::new();
    for name in &sorted_names {
        let provenance = provenance_by_name.get(name).unwrap();
        let tasks: Vec<String> = name_tasks[name].iter().cloned().collect();
        let change_class = provenance
            .get("repair_strategy")
            .and_then(|s| s.get("change_class"))
            .and_then(J::as_str)
            .unwrap_or("")
            .to_string();
        let origins = origins_by_name.get(name).unwrap();
        name_groups.insert(
            name.clone(),
            j_obj(vec![
                ("rows", J::Int(name_tasks[name].len() as i64)),
                ("occurrences", J::Int(*name_occ.get(name).unwrap_or(&0))),
                ("tasks", j_string_array(&tasks)),
                ("change_classes", j_string_array(&vec![change_class])),
                (
                    "emitter_origins",
                    j_string_array(
                        &origins
                            .iter()
                            .map(|o| format!("{}:{}@{}", o.source, o.symbol, o.declaration_line))
                            .collect::<Vec<_>>(),
                    ),
                ),
            ]),
        );
    }

    let mut template_groups_list: Vec<J> = Vec::new();
    for key in template_groups.keys() {
        let group = &template_groups[key];
        template_groups_list.push(j_obj(vec![
            ("template_key", j_str(group.template_key.clone())),
            ("source", j_str(group.source.clone())),
            ("symbol", j_str(group.symbol.clone())),
            ("kind", j_str(group.kind.clone())),
            ("declaration_line", J::Int(group.declaration_line)),
            ("declaration_end_line", J::Int(group.declaration_end_line)),
            (
                "identifiers",
                j_string_array(&group.identifiers.iter().cloned().collect::<Vec<_>>()),
            ),
            (
                "tasks",
                j_string_array(&group.tasks.iter().cloned().collect::<Vec<_>>()),
            ),
            ("row_count", J::Int(group.tasks.len() as i64)),
            (
                "change_classes",
                j_string_array(&group.change_classes.iter().cloned().collect::<Vec<_>>()),
            ),
            (
                "blocker_codes",
                j_string_array(&group.blocker_codes.iter().cloned().collect::<Vec<_>>()),
            ),
            (
                "repair_summaries",
                j_string_array(&group.repair_summaries.iter().cloned().collect::<Vec<_>>()),
            ),
        ]));
    }

    let distinct_names = provenance_by_name.len();
    if distinct_names != EXPECTED_DISTINCT_NAMES {
        return lerr(format!(
            "distinct unbound identifiers = {distinct_names}, expected {EXPECTED_DISTINCT_NAMES}"
        ));
    }
    if total_occurrences != EXPECTED_OCCURRENCES {
        return lerr(format!(
            "unbound occurrences = {total_occurrences}, expected {EXPECTED_OCCURRENCES}"
        ));
    }
    for (name, expected_rows) in EXPECTED_NAME_ROW_COUNTS {
        let actual = name_tasks.get(name).map(|set| set.len()).unwrap_or(0);
        if actual != expected_rows {
            return lerr(format!(
                "unbound identifier {} rows = {actual}, expected {expected_rows}",
                gov_util::py_repr(name)
            ));
        }
    }
    if rows_final.len() != EXPECTED_PENDING_ROWS {
        return lerr(format!(
            "pending repair rows = {}, expected {EXPECTED_PENDING_ROWS}",
            rows_final.len()
        ));
    }
    if !py_eq(
        scanner_summary
            .get("distinct_unbound_identifiers")
            .unwrap_or(&J::Null),
        &J::Int(distinct_names as i64),
    ) {
        return lerr("scanner summary distinct_unbound_identifiers disagrees");
    }
    if !py_eq(
        scanner_summary
            .get("unbound_identifier_occurrences")
            .unwrap_or(&J::Null),
        &J::Int(total_occurrences),
    ) {
        return lerr("scanner summary unbound_identifier_occurrences disagrees");
    }
    let mut expected_names_pairs: Vec<(String, J)> = Vec::new();
    for name in &sorted_names {
        let group = name_groups.get(name).unwrap();
        expected_names_pairs.push((
            name.clone(),
            j_obj(vec![
                ("rows", group.get("rows").cloned().unwrap_or(J::Null)),
                (
                    "occurrences",
                    group.get("occurrences").cloned().unwrap_or(J::Null),
                ),
            ]),
        ));
    }
    let expected_names = J::Obj(expected_names_pairs);
    if !py_eq(
        scanner_summary.get("unbound_names").unwrap_or(&J::Null),
        &expected_names,
    ) {
        return lerr("scanner summary unbound_names disagrees with derived rows");
    }

    let status_sha = sha256_file(&root.join(STATUS_REPORT_REL))?;
    let emit_sha = indexes.get(EMIT_RS_REL).unwrap().sha256.clone();
    let shift_sha = indexes.get(SHIFT_IR_REL).unwrap().sha256.clone();
    let source_hashes = j_obj(vec![
        (COVERAGE_REL, j_str(coverage_sha.clone())),
        (SCANNER_REPORT_REL, j_str(scanner_sha.clone())),
        (ALLOWLIST_REL, j_str(allowlist_sha.clone())),
        (STATUS_REPORT_REL, j_str(status_sha)),
        (EVIDENCE_REFUSALS_REL, j_str(refusal_sha.clone())),
        (EMIT_RS_REL, j_str(emit_sha)),
        (SHIFT_IR_REL, j_str(shift_sha)),
    ]);

    let blockers = J::Arr(vec![
        j_obj(vec![
            ("code", j_str("consulted-proof-derived-templates")),
            (
                "detail",
                j_str("The unbound names originate in emitter/template sources ported from earlier consulted-proof work (evidence-refusals.csv classifies every helper as forbidden/target-local; receipt XCII.364 §10 and decision 0015). A repair must derive replacements from allowed library primitives without reading or copying proof text."),
            ),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("research/receipts/xcii364-bound-adjudication.md#10"),
                    j_str("research/receipts/xcii747-answer-self-containment-audit.md"),
                    j_str("research/decisions/0015-answer-self-containment-audit.md"),
                ]),
            ),
        ]),
        j_obj(vec![
            ("code", j_str("src-change-requires-identity-refreeze")),
            (
                "detail",
                j_str("Changing the repair sites in src/tools/emit.rs or src/tools/shift_ir.rs is a src/** change requiring the repository identity/refreeze protocol and a fresh sanctioned emission; this task is pure Python and does not touch src/**."),
            ),
            (
                "evidence_refs",
                J::Arr(vec![
                    j_str("AGENTS.md"),
                    j_str("research/decisions/0015-answer-self-containment-audit.md"),
                ]),
            ),
        ]),
        j_obj(vec![
            ("code", j_str("emission-evaluator-sealed-replay-not-run")),
            (
                "detail",
                j_str("Regenerating the 33 answers requires running the emitter, the official evaluator, dependency-closed/sealed replay and sanctioned admission on new bytes (cargo/HOL/kernel work outside this task). No answer.fed is rewritten here."),
            ),
            (
                "evidence_refs",
                J::Arr(vec![j_str(
                    "research/receipts/xcii755-self-containment-replay-gate.md",
                )]),
            ),
        ]),
        j_obj(vec![
            ("code", j_str("historical-answer-bytes-and-ledger-immutable")),
            (
                "detail",
                j_str(format!("The committed answer.fed files are historical evidence and coverage.csv is the OTS-anchored official ledger. Raw mutation is refused; pending rows remain official_accepted ({}/{}) until a sanctioned repair admission updates them through the proper tooling.", accepted_tasks.len(), total_coverage_rows)),
            ),
            (
                "evidence_refs",
                J::Arr(vec![j_str("research/axis-a/coverage.csv")]),
            ),
        ]),
    ]);

    let dry_run_ledger = j_obj(vec![
        (
            "source_hashes",
            j_obj(vec![(COVERAGE_REL, j_str(coverage_sha.clone()))]),
        ),
        ("rows", J::Arr(rows_final.clone())),
    ]);
    let dry_run = verify_dry_run_plan(&root, &dry_run_ledger)?;

    let workflow = J::Arr(vec![
        j_str("1. Change the emitter/template source (src/tools/emit.rs or src/tools/shift_ir.rs) so the generated answer defines or derives each unbound helper from allowed library primitives instead of citing a proof-local name; this src/** change requires the identity/refreeze protocol."),
        j_str("2. Regenerate the answer with the sanctioned emitter/tooling and record the emission receipt/commit."),
        j_str("3. Run the official evaluator and the dependency-closed/sealed replay and admission tooling (tools/evidence_dimensions.py and the sanctioned admission workflow) on the new answer bytes."),
        j_str("4. Update accepted evidence/coverage only through sanctioned admission; never edit answer.fed or coverage.csv directly."),
    ]);
    let raw_mutation_policy = j_str("Raw mutation of answer.fed, coverage.csv or coverage/evidence ledgers is refused; require_sanctioned_repair refuses to mark a pending row repaired/self-contained without complete sanctioned evidence.");
    let protected_paths = J::Arr(
        PROTECTED_WRITE_PATTERNS
            .iter()
            .map(|p| j_str((*p).to_string()))
            .collect(),
    );
    let shared_groups: Vec<J> = template_groups_list
        .iter()
        .map(|group| {
            j_obj(vec![
                (
                    "template_key",
                    group.get("template_key").cloned().unwrap_or(J::Null),
                ),
                ("source", group.get("source").cloned().unwrap_or(J::Null)),
                ("symbol", group.get("symbol").cloned().unwrap_or(J::Null)),
                (
                    "declaration_line",
                    group.get("declaration_line").cloned().unwrap_or(J::Null),
                ),
                (
                    "identifiers",
                    group.get("identifiers").cloned().unwrap_or(J::Null),
                ),
                (
                    "row_count",
                    group.get("row_count").cloned().unwrap_or(J::Null),
                ),
                ("tasks", group.get("tasks").cloned().unwrap_or(J::Null)),
                (
                    "change_classes",
                    group.get("change_classes").cloned().unwrap_or(J::Null),
                ),
                (
                    "repair_summaries",
                    group.get("repair_summaries").cloned().unwrap_or(J::Null),
                ),
            ])
        })
        .collect();
    let mut plan_name_groups: Vec<(String, J)> = Vec::new();
    for name in &sorted_names {
        let group = name_groups.get(name).unwrap();
        plan_name_groups.push((
            name.clone(),
            j_obj(vec![
                ("rows", group.get("rows").cloned().unwrap_or(J::Null)),
                (
                    "occurrences",
                    group.get("occurrences").cloned().unwrap_or(J::Null),
                ),
                ("tasks", group.get("tasks").cloned().unwrap_or(J::Null)),
            ]),
        ));
    }
    let repair_plan = j_obj(vec![
        ("sanctioned_workflow", workflow),
        ("raw_mutation_policy", raw_mutation_policy),
        ("protected_write_paths", protected_paths),
        ("dry_run", dry_run),
        ("blockers", blockers),
        ("shared_repair_groups", J::Arr(shared_groups)),
        ("name_groups", J::Obj(plan_name_groups)),
    ]);

    let official_coverage = j_obj(vec![
        (
            "official_accepted_rows",
            J::Int(accepted_tasks.len() as i64),
        ),
        ("total_rows", J::Int(total_coverage_rows as i64)),
        (
            "headline",
            j_str(format!("{}/{}", accepted_tasks.len(), total_coverage_rows)),
        ),
    ]);
    let expected = j_obj(vec![
        ("pending_repair_rows", J::Int(EXPECTED_PENDING_ROWS as i64)),
        (
            "distinct_unbound_identifiers",
            J::Int(EXPECTED_DISTINCT_NAMES as i64),
        ),
        (
            "unbound_identifier_occurrences",
            J::Int(EXPECTED_OCCURRENCES),
        ),
        (
            "name_row_counts",
            j_obj(vec![("mmlemma", J::Int(3)), ("swlemma", J::Int(5))]),
        ),
    ]);
    let summary = j_obj(vec![
        (
            "official_accepted_rows",
            J::Int(accepted_tasks.len() as i64),
        ),
        ("pending_repair_rows", J::Int(rows_final.len() as i64)),
        (
            "distinct_unbound_identifiers",
            J::Int(distinct_names as i64),
        ),
        ("unbound_identifier_occurrences", J::Int(total_occurrences)),
        ("strict_admission_eligible_rows", J::Int(0)),
        (
            "strict_admission_ineligible_rows",
            J::Int(rows_final.len() as i64),
        ),
        (
            "repair_status_counts",
            j_obj(vec![(
                REPAIR_STATUS_PENDING,
                J::Int(rows_final.len() as i64),
            )]),
        ),
        (
            "name_row_counts",
            j_obj(vec![("mmlemma", J::Int(3)), ("swlemma", J::Int(5))]),
        ),
        ("name_groups", J::Obj(name_groups.into_iter().collect())),
    ]);
    let note = format!(
        "Pending-repair ledger for unbound official_accepted rows. The official ledger remains {}/{} and no coverage cell or answer.fed file is edited; repairs require sanctioned emitter regeneration and admission.",
        accepted_tasks.len(),
        total_coverage_rows
    );
    Ok(j_obj(vec![
        ("schema", j_str(SCHEMA)),
        ("dimension", j_str("self_containment_pending_repair_ledger")),
        ("separate_from_official_coverage", J::Bool(true)),
        ("coverage_mutated", J::Bool(false)),
        ("raw_answer_mutated", J::Bool(false)),
        ("note", j_str(note)),
        ("coverage_path", j_str(COVERAGE_REL)),
        ("coverage_sha256", j_str(coverage_sha)),
        ("official_coverage", official_coverage),
        ("expected", expected),
        ("source_hashes", source_hashes),
        ("summary", summary),
        (
            "provenance_by_name",
            J::Obj(provenance_by_name.into_iter().collect()),
        ),
        ("template_groups", J::Arr(template_groups_list)),
        ("repair_plan", repair_plan),
        ("rows", J::Arr(rows_final)),
    ]))
}

// ---------------------------------------------------------------------------
// Dry-run guard and raw mutation refusal
// ---------------------------------------------------------------------------

pub fn verify_dry_run_plan(root: &Path, ledger: &J) -> LedgerResult<J> {
    let root = resolve_path(root);
    let source_hashes = ledger.get("source_hashes");
    let rows = ledger.get("rows");
    if !matches!(source_hashes, Some(value) if is_json_object(value))
        || !matches!(rows, Some(value) if is_json_array(value))
    {
        return lerr("dry-run ledger is missing source_hashes/rows");
    }
    let source_hashes = source_hashes.unwrap();
    let rows = rows.unwrap().as_arr().unwrap_or(&[]);
    let coverage_expected_value = source_hashes.get(COVERAGE_REL).cloned().unwrap_or(J::Null);
    if !is_hex64_value(&coverage_expected_value) {
        return lerr("dry-run ledger missing coverage sha256");
    }
    let coverage_expected = coverage_expected_value.as_str().unwrap_or("").to_string();
    let coverage_path = root.join(COVERAGE_REL);
    if !coverage_path.is_file() {
        return rerr("raw-mutation-check: coverage ledger missing");
    }
    let coverage_actual = sha256_file(&coverage_path)?;
    if coverage_actual != coverage_expected {
        return rerr(format!(
            "raw-mutation-check: coverage.csv changed (expected {coverage_expected}, actual {coverage_actual})"
        ));
    }
    let mut checked = 0i64;
    for row in rows {
        if !is_json_object(row) {
            return lerr("dry-run row is not an object");
        }
        if !field_bool_exact(row, "strict_admission_eligible", false)
            || row.get("repair_status").and_then(J::as_str) != Some(REPAIR_STATUS_PENDING)
            || !field_bool_exact(row, "pending_repair", true)
        {
            return rerr(format!(
                "raw-repair-refused:row-not-pending:task={}",
                py_str_opt(row.get("task"))
            ));
        }
        let answer_rel = row.get("answer_path");
        let expected_sha = row.get("answer_sha256");
        let expected_bytes = row.get("answer_bytes");
        let answer_rel_str = answer_rel.and_then(J::as_str);
        if answer_rel_str.is_none() || !expected_sha.map(is_hex64_value).unwrap_or(false) {
            return lerr(format!(
                "dry-run row missing answer path/hash: {}",
                py_str_opt(row.get("task"))
            ));
        }
        let answer_rel = answer_rel_str.unwrap().to_string();
        let expected_sha = expected_sha.unwrap().as_str().unwrap_or("").to_string();
        let answer_path = root.join(&answer_rel);
        assert_safe_read_path(&answer_path)?;
        if !answer_path.is_file() {
            return rerr(format!("raw-mutation-check: answer missing: {answer_rel}"));
        }
        let raw = fs::read(&answer_path).map_err(|error| {
            RepairError::Ledger(format!("cannot read {}: {error}", answer_path.display()))
        })?;
        let actual_sha = sha256::hex(&raw);
        let bytes_match = match expected_bytes {
            Some(value) => py_eq(value, &J::Int(raw.len() as i64)),
            None => false,
        };
        if actual_sha != expected_sha || !bytes_match {
            return rerr(format!(
                "raw-mutation-check: answer.fed changed ({answer_rel}: expected {expected_sha}/{}, actual {actual_sha}/{})",
                py_str_opt(expected_bytes),
                raw.len()
            ));
        }
        checked += 1;
    }
    Ok(j_obj(vec![
        ("coverage_sha256_unchanged", J::Bool(true)),
        ("answer_hashes_unchanged", J::Bool(true)),
        ("answer_files_checked", J::Int(checked)),
        ("raw_mutation_detected", J::Bool(false)),
        ("would_mutate_raw_artifacts", J::Bool(false)),
    ]))
}

fn is_protected_write_path(rel: &str) -> bool {
    let replaced = rel.replace('\\', "/");
    let normalized = replaced
        .trim_start_matches(|ch| ch == '.' || ch == '/')
        .to_string();
    for pattern in PROTECTED_WRITE_PATTERNS {
        if normalized == pattern || normalized.starts_with(&format!("{pattern}/")) {
            return true;
        }
        if pattern.starts_with(&format!("{normalized}/")) {
            return true;
        }
    }
    if normalized.ends_with("/answer.fed")
        || normalized.starts_with(&format!("{OBSERVATIONS_REL}/"))
    {
        return true;
    }
    false
}

pub fn refuse_raw_mutation(path: &str) -> LedgerResult<()> {
    let text = path.replace('\\', "/");
    if is_protected_write_path(&text) {
        return rerr(format!(
            "raw-mutation-refused: {text} is a protected accepted-answer/ledger path; repairs must go through sanctioned emitter regeneration and admission tooling"
        ));
    }
    Ok(())
}

pub fn require_sanctioned_repair(row: &J, evidence: Option<&J>) -> LedgerResult<J> {
    if !is_json_object(row) {
        return rerr("raw-repair-refused:row-not-object");
    }
    let task_value = row.get("task").cloned().unwrap_or_else(|| j_str("?"));
    let task_display = task_value.py_str();
    if !field_bool_exact(row, "strict_admission_eligible", false)
        || row.get("repair_status").and_then(J::as_str) != Some(REPAIR_STATUS_PENDING)
    {
        return rerr(format!(
            "raw-repair-refused:row-not-pending-or-not-ineligible:task={task_display}"
        ));
    }
    let Some(evidence) = evidence.filter(|value| is_json_object(value)) else {
        return rerr(format!(
            "raw-repair-refused:missing-sanctioned-evidence:task={task_display}"
        ));
    };
    let mut missing: Vec<String> = Vec::new();
    for key in REPAIR_EVIDENCE_KEYS {
        let valid = match evidence.get(key) {
            Some(J::Str(text)) => !text.trim().is_empty(),
            _ => false,
        };
        if !valid {
            missing.push(key.to_string());
        }
    }
    if !missing.is_empty() {
        return rerr(format!(
            "raw-repair-refused:incomplete-evidence:task={task_display}:missing={}",
            missing.join(",")
        ));
    }
    let old_sha = row.get("answer_sha256");
    let new_sha_value = evidence
        .get("new_answer_sha256")
        .cloned()
        .unwrap_or(J::Null);
    let new_sha_ok = is_hex64_value(&new_sha_value);
    let same_digest = match old_sha {
        Some(old) => py_eq(&new_sha_value, old),
        None => false,
    };
    if !new_sha_ok || same_digest {
        return rerr(format!(
            "raw-repair-refused:answer-digest-not-replaced:task={task_display}"
        ));
    }
    if evidence.get("live_scanner_status").and_then(J::as_str) != Some("self_contained") {
        return rerr(format!(
            "raw-repair-refused:live-scanner-not-clean:task={task_display}"
        ));
    }
    if evidence.get("evaluator_verdict").and_then(J::as_str) != Some("OK") {
        return rerr(format!(
            "raw-repair-refused:evaluator-not-ok:task={task_display}"
        ));
    }
    if evidence.get("admission_channel").and_then(J::as_str) != Some("sanctioned") {
        return rerr(format!(
            "raw-repair-refused:admission-channel-not-sanctioned:task={task_display}"
        ));
    }
    let receipt_keys = [
        "emission_receipt",
        "evaluator_receipt",
        "sealed_replay_receipt",
        "admission_receipt",
    ];
    for key in receipt_keys {
        let receipt_rel = evidence.get(key).and_then(J::as_str).unwrap_or("");
        if !receipt_rel.starts_with("research/receipts/") {
            return rerr(format!(
                "raw-repair-refused:{key}-not-a-receipt:task={task_display}"
            ));
        }
    }
    for key in receipt_keys {
        let receipt_rel = evidence.get(key).and_then(J::as_str).unwrap_or("");
        assert_safe_read_path(Path::new(receipt_rel))?;
    }
    Ok(j_obj(vec![
        ("task", task_value),
        (
            "transition",
            j_str("pending_repair -> sanctioned_repair_evidence_complete"),
        ),
        ("raw_mutation", J::Bool(false)),
        ("new_answer_sha256", new_sha_value),
    ]))
}

// ---------------------------------------------------------------------------
// Output rendering
// ---------------------------------------------------------------------------

pub fn render_json(report: &J) -> String {
    let mut text = report.dumps_pretty(1, true, true);
    text.push('\n');
    text
}

fn fmt_lines(lines: &[i64]) -> String {
    lines
        .iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn join_backticks(items: &[String]) -> String {
    items
        .iter()
        .map(|item| format!("`{item}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn value_strings(value: &J, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(J::as_arr)
        .map(|items| items.iter().map(J::py_str).collect())
        .unwrap_or_default()
}

fn value_int(value: &J, key: &str) -> i64 {
    value.get(key).and_then(int_as_i64).unwrap_or(0)
}

fn value_bool_lower(value: &J, key: &str) -> &'static str {
    if matches!(value.get(key), Some(J::Bool(true))) {
        "true"
    } else {
        "false"
    }
}

fn value_str(value: &J, key: &str) -> String {
    value.get(key).map(|item| item.py_str()).unwrap_or_default()
}

pub fn render_markdown(report: &J) -> String {
    let summary = report.get("summary").cloned().unwrap_or(J::Null);
    let coverage = report.get("official_coverage").cloned().unwrap_or(J::Null);
    let provenance = report.get("provenance_by_name").cloned().unwrap_or(J::Null);
    let repair_plan = report.get("repair_plan").cloned().unwrap_or(J::Null);
    let mut lines: Vec<String> = Vec::new();
    lines.push("# Pending-repair ledger for unbound accepted rows (T11.119.5)".to_string());
    lines.push(String::new());
    lines.push("Generated by `tools/pending_repair_ledger.py` from committed".to_string());
    lines.push(
        "`research/axis-a/coverage.csv` (`official_accepted` rows), the committed".to_string(),
    );
    lines.push(
        "`research/axis-a/answer-self-containment.json` scanner report plus a live".to_string(),
    );
    lines.push(
        "scan of the committed answer artefacts, the committed strict status report,".to_string(),
    );
    lines.push("the committed `research/axis-a/evidence-refusals.csv` metadata, and a".to_string());
    lines.push(
        "read-only source scan of `src/tools/emit.rs` and `src/tools/shift_ir.rs`.".to_string(),
    );
    lines.push("No `answer.fed` file and no coverage cell is edited.".to_string());
    lines.push(String::new());
    lines.push(format!("- schema: `{}`", value_str(report, "schema")));
    lines.push(format!(
        "- official coverage: **{}** (`{}`, `{}`)",
        value_str(&coverage, "headline"),
        value_str(report, "coverage_path"),
        value_str(report, "coverage_sha256")
    ));
    lines.push(format!(
        "- pending-repair rows: **{}**",
        value_int(&summary, "pending_repair_rows")
    ));
    lines.push(format!(
        "- distinct unbound identifiers: **{}**",
        value_int(&summary, "distinct_unbound_identifiers")
    ));
    lines.push(format!(
        "- unbound identifier occurrences: **{}**",
        value_int(&summary, "unbound_identifier_occurrences")
    ));
    lines.push(format!(
        "- strict admission eligible among pending: **{}**",
        value_int(&summary, "strict_admission_eligible_rows")
    ));
    lines.push(format!(
        "- strict admission ineligible (pending repair): **{}**",
        value_int(&summary, "strict_admission_ineligible_rows")
    ));
    lines.push("- repair status: `pending_repair` for every pending row; `strict_admission_eligible = false` for every pending row".to_string());
    lines.push(String::new());
    lines.push("## Source hashes".to_string());
    lines.push(String::new());
    lines.push("| source | sha256 |".to_string());
    lines.push("|---|---|".to_string());
    let source_hashes = report.get("source_hashes").cloned().unwrap_or(J::Null);
    for rel in sorted_keys_of(&source_hashes) {
        let digest = source_hashes.get(&rel).map(J::py_str).unwrap_or_default();
        lines.push(format!("| `{rel}` | `{digest}` |"));
    }
    lines.push(String::new());
    lines.push("## Name / row group summary".to_string());
    lines.push(String::new());
    lines.push("| identifier | rows | occurrences | upstream helper kind | repair class | emitter origins |".to_string());
    lines.push("|---|---:|---:|---|---|---|".to_string());
    for name in sorted_keys_of(&provenance) {
        let prov = provenance.get(&name).cloned().unwrap_or(J::Null);
        let upstream = prov.get("upstream_helper").cloned().unwrap_or(J::Null);
        let mut kinds = value_strings(&upstream, "helper_kind").join(", ");
        if kinds.is_empty() {
            kinds = "—".to_string();
        }
        if let Some(inherited) = upstream
            .get("inherited_from_same_task_helper")
            .and_then(J::as_str)
        {
            kinds = format!("{kinds} (inherited from `{inherited}`)");
        }
        let origins_text = prov
            .get("emitter_origins")
            .and_then(J::as_arr)
            .map(|items| {
                items
                    .iter()
                    .map(|o| {
                        format!(
                            "`{}:{}@{}`",
                            value_str(o, "source"),
                            value_str(o, "symbol"),
                            value_int(o, "declaration_line")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let strategy = prov.get("repair_strategy").cloned().unwrap_or(J::Null);
        lines.push(format!(
            "| `{name}` | {} | {} | {kinds} | `{}` | {origins_text} |",
            value_int(&prov, "rows"),
            value_int(&prov, "occurrences"),
            value_str(&strategy, "change_class")
        ));
    }
    lines.push(String::new());
    lines.push("## Shared template / repair groups".to_string());
    lines.push(String::new());
    lines.push(
        "Rows sharing the same template/name can be repaired by one template change.".to_string(),
    );
    lines.push(String::new());
    lines.push(
        "| template | kind | declared line | identifiers | rows | tasks | change classes |"
            .to_string(),
    );
    lines.push("|---|---|---:|---|---:|---|---|".to_string());
    let template_groups = report
        .get("template_groups")
        .and_then(J::as_arr)
        .unwrap_or(&[])
        .to_vec();
    for group in &template_groups {
        let tasks = join_backticks(&value_strings(group, "tasks"));
        let ids = join_backticks(&value_strings(group, "identifiers"));
        let classes = join_backticks(&value_strings(group, "change_classes"));
        lines.push(format!(
            "| `{}:{}` | {} | {} | {ids} | {} | {tasks} | {classes} |",
            value_str(group, "source"),
            value_str(group, "symbol"),
            value_str(group, "kind"),
            value_int(group, "declaration_line"),
            value_int(group, "row_count")
        ));
    }
    lines.push(String::new());
    lines.push("Shared name groups (explicit):".to_string());
    lines.push(String::new());
    let plan_name_groups = repair_plan.get("name_groups").cloned().unwrap_or(J::Null);
    for name in sorted_keys_of(&plan_name_groups) {
        let ng = plan_name_groups.get(&name).cloned().unwrap_or(J::Null);
        let tasks = join_backticks(&value_strings(&ng, "tasks"));
        lines.push(format!(
            "- `{name}`: **{} rows**, {} occurrences — {tasks}",
            value_int(&ng, "rows"),
            value_int(&ng, "occurrences")
        ));
    }
    lines.push(String::new());
    lines.push("## Row ledger".to_string());
    lines.push(String::new());
    lines.push("| task | arch | base | theorem | answer path | bytes | answer sha256 | unbound (name x occurrences @ lines) | status | eligible | repair status | template change(s) |".to_string());
    lines.push("|---|---|---|---|---|---:|---|---|---|---|---|---|".to_string());
    for row in report.get("rows").and_then(J::as_arr).unwrap_or(&[]).iter() {
        let unbound = row
            .get("unbound_identifiers")
            .and_then(J::as_arr)
            .map(|items| {
                items
                    .iter()
                    .map(|u| {
                        let line_values: Vec<i64> = u
                            .get("lines")
                            .and_then(J::as_arr)
                            .map(|lines| lines.iter().filter_map(int_as_i64).collect())
                            .unwrap_or_default();
                        format!(
                            "`{}` x{} @ L{}",
                            value_str(u, "name"),
                            value_int(u, "occurrences"),
                            fmt_lines(&line_values)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        let changes = row
            .get("required_template_changes")
            .and_then(J::as_arr)
            .map(|items| {
                items
                    .iter()
                    .map(|c| {
                        format!(
                            "`{}` -> `{}:{}:{}`",
                            value_str(c, "identifier"),
                            value_str(c, "template_source"),
                            value_str(c, "template_symbol"),
                            value_int(c, "template_declaration_line")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        lines.push(format!(
            "| `{}` | {} | {} | {} | `{}` | {} | `{}` | {unbound} | `{}` | {} | `{}` | {changes} |",
            value_str(row, "task"),
            value_str(row, "arch"),
            value_str(row, "base"),
            value_str(row, "theorem"),
            value_str(row, "answer_path"),
            value_int(row, "answer_bytes"),
            value_str(row, "answer_sha256"),
            value_str(row, "strict_status"),
            value_bool_lower(row, "strict_admission_eligible"),
            value_str(row, "repair_status")
        ));
    }
    lines.push(String::new());
    lines.push("## Provenance by identifier".to_string());
    lines.push(String::new());
    for name in sorted_keys_of(&provenance) {
        let prov = provenance.get(&name).cloned().unwrap_or(J::Null);
        lines.push(format!("### `{name}`"));
        lines.push(String::new());
        let tasks = join_backticks(&value_strings(&prov, "tasks"));
        lines.push(format!(
            "- rows: **{}**; occurrences: **{}**; tasks: {tasks}",
            value_int(&prov, "rows"),
            value_int(&prov, "occurrences")
        ));
        let upstream = prov.get("upstream_helper").cloned().unwrap_or(J::Null);
        if upstream.get("helper_kind").is_some() {
            lines.push(format!(
                "- upstream helper metadata: kind={}; class={}; defining files={}; defining commits={}",
                join_backticks(&value_strings(&upstream, "helper_kind")),
                join_backticks(&value_strings(&upstream, "class")),
                join_backticks(&value_strings(&upstream, "defining_files")),
                join_backticks(&value_strings(&upstream, "defining_commits"))
            ));
            if let Some(inherited) = upstream
                .get("inherited_from_same_task_helper")
                .and_then(J::as_str)
            {
                lines.push(format!(
                    "- note: {} (`{inherited}`)",
                    value_str(&upstream, "note")
                ));
            }
        } else {
            lines.push(format!(
                "- upstream helper metadata: {}",
                upstream
                    .get("note")
                    .and_then(J::as_str)
                    .unwrap_or("not recorded")
            ));
        }
        let known = prov
            .get("known_emitter_history")
            .cloned()
            .unwrap_or(J::Null);
        if known.get("initial_emitter_commit").is_some() {
            let line_numbers: Vec<String> = known
                .get("initial_emitter_lines")
                .and_then(J::as_arr)
                .map(|items| items.iter().map(J::py_str).collect())
                .unwrap_or_default();
            let refs = join_backticks(&value_strings(&known, "evidence_refs"));
            lines.push(format!(
                "- known emitter history: initial commit `{}` at lines {}; evidence: {refs}",
                value_str(&known, "initial_emitter_commit"),
                line_numbers.join(", ")
            ));
        } else {
            lines.push(format!(
                "- known emitter history: {}",
                known
                    .get("note")
                    .and_then(J::as_str)
                    .unwrap_or("not traced")
            ));
        }
        lines.push("- emitter/template origins (current read-only source scan):".to_string());
        if let Some(origins) = prov.get("emitter_origins").and_then(J::as_arr) {
            for origin in origins {
                let occurrence_lines: Vec<i64> = origin
                    .get("occurrence_lines")
                    .and_then(J::as_arr)
                    .map(|items| items.iter().filter_map(int_as_i64).collect())
                    .unwrap_or_default();
                let origin_type = origin
                    .get("origin_type")
                    .and_then(J::as_str)
                    .unwrap_or("literal_template_reference");
                lines.push(format!(
                    "  - `{}:{}` ({}, declared lines {}–{}); occurrence lines {}; origin `{origin_type}`",
                    value_str(origin, "source"),
                    value_str(origin, "symbol"),
                    value_str(origin, "kind"),
                    value_int(origin, "declaration_line"),
                    value_int(origin, "declaration_end_line"),
                    fmt_lines(&occurrence_lines)
                ));
            }
        }
        let strategy = prov.get("repair_strategy").cloned().unwrap_or(J::Null);
        lines.push(format!(
            "- repair class: `{}`; recoverable by own construction: {}; blocker codes: {}",
            value_str(&strategy, "change_class"),
            value_bool_lower(&strategy, "recoverable_by_own_construction"),
            join_backticks(&value_strings(&strategy, "blocker_codes"))
        ));
        lines.push(format!(
            "- repair requirement: {}",
            value_str(&strategy, "summary")
        ));
        lines.push(String::new());
    }
    lines.push("## Sanctioned repair workflow, blockers and raw-mutation guard".to_string());
    lines.push(String::new());
    lines.push("### Sanctioned workflow (planned, not applied here)".to_string());
    lines.push(String::new());
    for step in repair_plan
        .get("sanctioned_workflow")
        .and_then(J::as_arr)
        .unwrap_or(&[])
        .iter()
    {
        lines.push(format!("- {}", step.py_str()));
    }
    lines.push(String::new());
    lines.push("### Blockers".to_string());
    lines.push(String::new());
    for blocker in repair_plan
        .get("blockers")
        .and_then(J::as_arr)
        .unwrap_or(&[])
        .iter()
    {
        lines.push(format!(
            "- `{}`: {}",
            value_str(blocker, "code"),
            value_str(blocker, "detail")
        ));
    }
    lines.push(String::new());
    lines.push("### Raw-mutation refusal and dry-run checker".to_string());
    lines.push(String::new());
    lines.push(format!(
        "- policy: {}",
        value_str(&repair_plan, "raw_mutation_policy")
    ));
    lines.push(format!(
        "- protected write paths: {}",
        join_backticks(&value_strings(&repair_plan, "protected_write_paths"))
    ));
    let dry_run = repair_plan.get("dry_run").cloned().unwrap_or(J::Null);
    lines.push(format!(
        "- dry-run verification: {}",
        dry_run.dumps_default(true)
    ));
    lines.push("- `refuse_raw_mutation(path)` refuses protected answer/ledger paths; `verify_dry_run_plan(root, ledger)` verifies coverage.csv and every answer.fed hash are unchanged; `require_sanctioned_repair(...)` refuses to mark a pending row repaired/self-contained without complete sanctioned evidence.".to_string());
    lines.push(String::new());
    lines.push("## Limits".to_string());
    lines.push(String::new());
    lines.push(
        "- The 33 rows remain `official_accepted` in `research/axis-a/coverage.csv`;".to_string(),
    );
    lines.push(format!(
        "  official coverage remains **{}** and no coverage cell is edited.",
        value_str(&coverage, "headline")
    ));
    lines.push("  They are tracked here as `pending_repair_unbound` with".to_string());
    lines.push("  `strict_admission_eligible = false`.".to_string());
    lines.push(
        "- No raw answer or ledger edit was performed; no repair is faked. Actual".to_string(),
    );
    lines.push(
        "  repair is blocked by the consulted-proof-derived emitter templates and".to_string(),
    );
    lines.push(
        "  the `src/**` identity/refreeze plus emission/evaluator/sealed-replay/".to_string(),
    );
    lines.push("  admission workflow.".to_string());
    lines.push(
        "- Provenance lines come from a read-only scan of current `src/tools/emit.rs`".to_string(),
    );
    lines.push(
        "  and `src/tools/shift_ir.rs`; upstream defining-file/commit metadata comes".to_string(),
    );
    lines.push(
        "  from committed `research/axis-a/evidence-refusals.csv` only, and those".to_string(),
    );
    lines.push("  proof files were not read.".to_string());
    lines.push(
        "- The tool uses only Python stdlib and committed Python tooling; no proof".to_string(),
    );
    lines.push(
        "  file, `.bench` file, network, cargo, OCaml, HOL or kernel command was used.".to_string(),
    );
    lines.push(String::new());
    lines.join("\n")
}

fn sorted_keys_of(value: &J) -> Vec<String> {
    match value {
        J::Obj(members) => {
            let set: BTreeSet<String> = members.iter().map(|(k, _)| k.clone()).collect();
            set.into_iter().collect()
        }
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

pub fn run_cli(argv: &[String]) -> i32 {
    let mut root_arg = default_repo_root().display().to_string();
    let mut write = false;
    let mut check = false;
    let mut json_arg = REPORT_JSON_REL.to_string();
    let mut md_arg = REPORT_MD_REL.to_string();
    let mut index = 0usize;
    while index < argv.len() {
        let argument = &argv[index];
        let (flag, inline_value) = match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value.to_string())),
            None => (argument.as_str(), None),
        };
        let mut take_value = |name: &str| -> Option<String> {
            if let Some(value) = inline_value.clone() {
                return Some(value);
            }
            if index + 1 < argv.len() {
                index += 1;
                Some(argv[index].clone())
            } else {
                eprintln!(
                    "pending_repair_ledger.py: error: argument {name}: expected one argument"
                );
                None
            }
        };
        match flag {
            "--root" => {
                let Some(value) = take_value("--root") else {
                    return 2;
                };
                root_arg = value;
            }
            "--write" => {
                if inline_value.is_some() {
                    eprintln!("pending_repair_ledger.py: error: argument --write: ignored explicit argument");
                    return 2;
                }
                write = true;
            }
            "--check" => {
                if inline_value.is_some() {
                    eprintln!("pending_repair_ledger.py: error: argument --check: ignored explicit argument");
                    return 2;
                }
                check = true;
            }
            "--json" => {
                let Some(value) = take_value("--json") else {
                    return 2;
                };
                json_arg = value;
            }
            "--md" => {
                let Some(value) = take_value("--md") else {
                    return 2;
                };
                md_arg = value;
            }
            other => {
                eprintln!("pending_repair_ledger.py: error: unrecognized arguments: {other}");
                return 2;
            }
        }
        index += 1;
    }
    let root = resolve_path(Path::new(&root_arg));
    for target in [&json_arg, &md_arg] {
        if let Err(error) = refuse_raw_mutation(target) {
            eprintln!("pending_repair_ledger: REFUSED: {}", error.message());
            return 2;
        }
    }
    let report = match derive_ledger(&root) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("pending_repair_ledger: REFUSED: {}", error.message());
            return 2;
        }
    };
    let json_text = render_json(&report);
    let md_text = render_markdown(&report);
    let json_path = root.join(&json_arg);
    let md_path = root.join(&md_arg);
    let summary = report.get("summary").cloned().unwrap_or(J::Null);
    let headline = report
        .get("official_coverage")
        .and_then(|v| v.get("headline"))
        .map(J::py_str)
        .unwrap_or_default();
    if write {
        if let Err(error) = verify_dry_run_plan(&root, &report) {
            eprintln!("pending_repair_ledger: REFUSED: {}", error.message());
            return 2;
        }
        if let Some(parent) = json_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Some(parent) = md_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Err(error) = fs::write(&json_path, &json_text) {
            eprintln!("pending_repair_ledger: REFUSED: {error}");
            return 2;
        }
        if let Err(error) = fs::write(&md_path, &md_text) {
            eprintln!("pending_repair_ledger: REFUSED: {error}");
            return 2;
        }
        println!(
            "pending_repair_ledger: wrote {} ({} bytes), {} ({} bytes); pending_repair_rows={} distinct_unbound_identifiers={} unbound_identifier_occurrences={} official_coverage={headline}",
            json_arg,
            json_text.len(),
            md_arg,
            md_text.len(),
            value_int(&summary, "pending_repair_rows"),
            value_int(&summary, "distinct_unbound_identifiers"),
            value_int(&summary, "unbound_identifier_occurrences")
        );
        return 0;
    }
    if check {
        let mut drift: Vec<String> = Vec::new();
        let json_matches = fs::read_to_string(&json_path)
            .map(|text| text == json_text)
            .unwrap_or(false);
        if !json_matches {
            drift.push(json_arg.clone());
        }
        let md_matches = fs::read_to_string(&md_path)
            .map(|text| text == md_text)
            .unwrap_or(false);
        if !md_matches {
            drift.push(md_arg.clone());
        }
        if !drift.is_empty() {
            eprintln!("pending_repair_ledger: DRIFT: {}", drift.join(", "));
            return 1;
        }
        if let Err(error) = verify_dry_run_plan(&root, &report) {
            eprintln!("pending_repair_ledger: REFUSED: {}", error.message());
            return 2;
        }
        println!(
            "pending_repair_ledger: OK pending_repair_rows={} distinct_unbound_identifiers={} unbound_identifier_occurrences={} official_coverage={headline} dry_run_unchanged=true",
            value_int(&summary, "pending_repair_rows"),
            value_int(&summary, "distinct_unbound_identifiers"),
            value_int(&summary, "unbound_identifier_occurrences")
        );
        return 0;
    }
    println!(
        "pending_repair_ledger: pending_repair_rows={} distinct_unbound_identifiers={} unbound_identifier_occurrences={} official_coverage={headline} strict_eligible={}",
        value_int(&summary, "pending_repair_rows"),
        value_int(&summary, "distinct_unbound_identifiers"),
        value_int(&summary, "unbound_identifier_occurrences"),
        value_int(&summary, "strict_admission_eligible_rows")
    );
    0
}
