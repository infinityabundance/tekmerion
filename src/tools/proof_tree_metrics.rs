//! Deterministic native proof-tree metrics tracker (T11.127.2).
//!
//! **Not on the verdict path.** The tracker reads committed diagnostic/capture
//! logs and derives the proof-tree counters from actual recorded markers and
//! summary lines:
//!
//! * `outer_branches` — number of `bridge:entry` outer branches;
//! * `branch_completions` — number of `bridge:done` completed branches;
//! * `split_nodes` — number of `bridge:split:node` split nodes;
//! * `max_binary_atoms_per_branch` — maximum recorded count of residual binary
//!   atoms (`bridge:solve_residual:bad_nonempty:N`) in any branch.
//!
//! Elimination effectiveness is reported as exact integer deltas between a
//! baseline and a candidate run. A rising tree is never presented as progress:
//! if any of `outer_branches`, `split_nodes` or `max_binary_atoms_per_branch`
//! rises, the comparison verdict is `tree_rising` (or `not_progress`), never
//! `progress`. Malformed, negative, unknown or mutually inconsistent counters
//! are refused fail-closed.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::json::{self, Json};
use crate::tools::sha256;

pub const SCHEMA: &str = "tekmerion.proof-tree-metrics/1";
pub const TASK: &str = "T11.127.2";

/// Committed run logs under `research/receipts/t11_135_1-measurements/` that
/// contain actual recorded proof-tree counters. These are the only inputs used
/// by [`build_report`]; no run is invented.
pub const COMMITTED_LOG_PATHS: &[(&str, &str)] = &[
    (
        "branch33_fix_dev_run.out",
        "research/receipts/t11_135_1-measurements/branch33_fix_dev_run.out",
    ),
    (
        "branch33_dev_run.out",
        "research/receipts/t11_135_1-measurements/branch33_dev_run.out",
    ),
    (
        "dev_run.out",
        "research/receipts/t11_135_1-measurements/dev_run.out",
    ),
    (
        "dev_run_marker_summary.txt",
        "research/receipts/t11_135_1-measurements/dev_run_marker_summary.txt",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeCounters {
    pub outer_branches: i64,
    pub branch_completions: i64,
    pub split_nodes: i64,
    pub max_binary_atoms_per_branch: i64,
}

impl TreeCounters {
    pub fn validate(&self) -> Result<(), ProofTreeError> {
        for (field, value) in [
            ("outer_branches", self.outer_branches),
            ("branch_completions", self.branch_completions),
            ("split_nodes", self.split_nodes),
            (
                "max_binary_atoms_per_branch",
                self.max_binary_atoms_per_branch,
            ),
        ] {
            if value < 0 {
                return Err(ProofTreeError::NegativeCounter { field, value });
            }
        }
        if self.branch_completions > self.outer_branches {
            return Err(ProofTreeError::InconsistentCounters {
                detail: format!(
                    "branch_completions {} exceeds outer_branches {}",
                    self.branch_completions, self.outer_branches
                ),
            });
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::object([
            ("outer_branches", Json::Int(self.outer_branches)),
            ("branch_completions", Json::Int(self.branch_completions)),
            ("split_nodes", Json::Int(self.split_nodes)),
            (
                "max_binary_atoms_per_branch",
                Json::Int(self.max_binary_atoms_per_branch),
            ),
        ])
    }

    pub fn from_json(value: &Json) -> Result<Self, ProofTreeError> {
        let field = |name: &'static str| -> Result<i64, ProofTreeError> {
            let raw = value
                .get(name)
                .ok_or(ProofTreeError::MissingCounter { field: name })?;
            raw.as_i64()
                .ok_or_else(|| ProofTreeError::MalformedCounter {
                    field: name,
                    value: json::encode(raw),
                })
        };
        let counters = TreeCounters {
            outer_branches: field("outer_branches")?,
            branch_completions: field("branch_completions")?,
            split_nodes: field("split_nodes")?,
            max_binary_atoms_per_branch: field("max_binary_atoms_per_branch")?,
        };
        counters.validate()?;
        Ok(counters)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProofTreeError {
    MissingCounter { field: &'static str },
    MalformedCounter { field: &'static str, value: String },
    NegativeCounter { field: &'static str, value: i64 },
    InconsistentCounters { detail: String },
    UnknownLabel { label: String },
    MalformedMarker { label: String, detail: String },
    MissingInput { path: String },
    Io { path: String, detail: String },
    Schema { detail: String },
}

impl std::fmt::Display for ProofTreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProofTreeError::MissingCounter { field } => {
                write!(f, "missing counter {field}")
            }
            ProofTreeError::MalformedCounter { field, value } => {
                write!(f, "malformed counter {field}={value}")
            }
            ProofTreeError::NegativeCounter { field, value } => {
                write!(f, "negative counter {field}={value}")
            }
            ProofTreeError::InconsistentCounters { detail } => {
                write!(f, "inconsistent counters: {detail}")
            }
            ProofTreeError::UnknownLabel { label } => {
                write!(f, "unknown marker label {label:?}")
            }
            ProofTreeError::MalformedMarker { label, detail } => {
                write!(f, "malformed marker {label:?}: {detail}")
            }
            ProofTreeError::MissingInput { path } => {
                write!(f, "missing input {path}")
            }
            ProofTreeError::Io { path, detail } => {
                write!(f, "cannot read {path}: {detail}")
            }
            ProofTreeError::Schema { detail } => write!(f, "schema violation: {detail}"),
        }
    }
}

impl std::error::Error for ProofTreeError {}

fn err<T>(error: ProofTreeError) -> Result<T, ProofTreeError> {
    Err(error)
}

/// Parse the one-line diagnostic summary emitted by `tomont_memory_diagnosis`:
///
/// ```text
/// tomont_memory_diagnosis: tree_counters=outer_branches=33 branch_completions=32 split_nodes=40 max_binary_atoms_per_branch=34
/// ```
///
/// Returns `Ok(None)` when the line is not a tree-counter summary. A line that
/// claims to be a tree-counter summary but has a missing, duplicate, negative
/// or non-integer field is refused.
pub fn parse_summary_line(line: &str) -> Result<Option<TreeCounters>, ProofTreeError> {
    let trimmed = line.trim();
    let Some(rest) = trimmed.strip_prefix("tomont_memory_diagnosis: tree_counters=") else {
        return Ok(None);
    };
    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    for token in rest.split_whitespace() {
        let Some((key, value)) = token.split_once('=') else {
            return err(ProofTreeError::MalformedCounter {
                field: "summary",
                value: token.to_string(),
            });
        };
        if !matches!(
            key,
            "outer_branches" | "branch_completions" | "split_nodes" | "max_binary_atoms_per_branch"
        ) {
            return err(ProofTreeError::MalformedCounter {
                field: "summary",
                value: token.to_string(),
            });
        }
        if fields.insert(key, value).is_some() {
            return err(ProofTreeError::MalformedCounter {
                field: "summary",
                value: format!("duplicate {key}"),
            });
        }
    }
    let get = |field: &'static str| -> Result<i64, ProofTreeError> {
        let Some(raw) = fields.get(field) else {
            return err(ProofTreeError::MissingCounter { field });
        };
        raw.parse::<i64>()
            .map_err(|_| ProofTreeError::MalformedCounter {
                field,
                value: (*raw).to_string(),
            })
    };
    let counters = TreeCounters {
        outer_branches: get("outer_branches")?,
        branch_completions: get("branch_completions")?,
        split_nodes: get("split_nodes")?,
        max_binary_atoms_per_branch: get("max_binary_atoms_per_branch")?,
    };
    counters.validate()?;
    Ok(Some(counters))
}

fn parse_i64_field(field: &'static str, raw: &str) -> Result<i64, ProofTreeError> {
    raw.parse::<i64>()
        .map_err(|_| ProofTreeError::MalformedCounter {
            field,
            value: raw.to_string(),
        })
}

/// Parse a capture marker log or a bare marker sequence.
///
/// Recognized labels are:
/// * `bridge:entry`
/// * `bridge:done`
/// * `bridge:split:node`
/// * `bridge:solve_residual:bad_nonempty:<N>`
/// * `bridge:solve_residual:progressed:<0|1>:<rows>`
/// * `bridge:solve_residual:<iteration>`
/// * any other `bridge:` stage label (ignored for counters, but a malformed
///   numeric suffix on a counter-bearing label is refused).
///
/// Lines may be bare labels (the committed marker sequence) or `TEK_MEM ...`
/// lines containing `label=<label>`. Non-marker lines are ignored only when
/// they do not start with `TEK_MEM` or `bridge:`.
pub fn parse_markers(text: &str) -> Result<TreeCounters, ProofTreeError> {
    let mut outer_branches: i64 = 0;
    let mut branch_completions: i64 = 0;
    let mut split_nodes: i64 = 0;
    let mut max_binary_atoms_per_branch: i64 = 0;
    let mut current_branch_max: i64 = 0;
    let mut in_last_branch_sequence = false;
    let mut marker_count: usize = 0;
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "last_branch_marker_sequence:" {
            in_last_branch_sequence = true;
            continue;
        }
        if in_last_branch_sequence && !trimmed.starts_with("bridge:") {
            in_last_branch_sequence = false;
        }
        if in_last_branch_sequence {
            // The committed capture-marker summary records only the last
            // branch's marker sequence, not the whole run. It is checked for
            // well-formedness but never added to the global counters.
            let _ = parse_marker_label(trimmed)?;
            continue;
        }
        let label = if trimmed.starts_with("TEK_MEM ") {
            let mut found: Option<&str> = None;
            for token in trimmed.split_whitespace().skip(1) {
                if let Some(value) = token.strip_prefix("label=") {
                    found = Some(value);
                }
            }
            match found {
                Some(label) => label,
                None => continue,
            }
        } else if trimmed.starts_with("bridge:") {
            trimmed
        } else {
            continue;
        };
        marker_count += 1;
        match parse_marker_label(label)? {
            MarkerKind::Entry => {
                outer_branches += 1;
                current_branch_max = 0;
            }
            MarkerKind::Done => {
                if branch_completions >= outer_branches {
                    return err(ProofTreeError::InconsistentCounters {
                        detail: format!(
                            "bridge:done without a preceding open bridge:entry at marker {marker_count}"
                        ),
                    });
                }
                branch_completions += 1;
                if current_branch_max > max_binary_atoms_per_branch {
                    max_binary_atoms_per_branch = current_branch_max;
                }
                current_branch_max = 0;
            }
            MarkerKind::SplitNode => split_nodes += 1,
            MarkerKind::BadNonempty(value) => {
                if value > current_branch_max {
                    current_branch_max = value;
                }
                if value > max_binary_atoms_per_branch {
                    max_binary_atoms_per_branch = value;
                }
            }
            MarkerKind::Other => {}
        }
    }
    let counters = TreeCounters {
        outer_branches,
        branch_completions,
        split_nodes,
        max_binary_atoms_per_branch,
    };
    counters.validate()?;
    Ok(counters)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MarkerKind {
    Entry,
    Done,
    SplitNode,
    BadNonempty(i64),
    Other,
}

fn parse_marker_label(label: &str) -> Result<MarkerKind, ProofTreeError> {
    match label {
        "bridge:entry" => Ok(MarkerKind::Entry),
        "bridge:done" => Ok(MarkerKind::Done),
        "bridge:split:node" => Ok(MarkerKind::SplitNode),
        _ => {
            if let Some(rest) = label.strip_prefix("bridge:solve_residual:bad_nonempty:") {
                let value = rest
                    .parse::<i64>()
                    .map_err(|_| ProofTreeError::MalformedMarker {
                        label: label.to_string(),
                        detail: "bad_nonempty count is not an integer".to_string(),
                    })?;
                if value < 0 {
                    return err(ProofTreeError::NegativeCounter {
                        field: "bad_nonempty",
                        value,
                    });
                }
                return Ok(MarkerKind::BadNonempty(value));
            }
            if let Some(rest) = label.strip_prefix("bridge:solve_residual:progressed:") {
                let mut parts = rest.split(':');
                let progressed = parts.next().unwrap_or("");
                let rows = parts.next().unwrap_or("");
                if !matches!(progressed, "0" | "1") || rows.parse::<i64>().is_err() {
                    return err(ProofTreeError::MalformedMarker {
                        label: label.to_string(),
                        detail: "progressed marker requires <0|1>:<rows>".to_string(),
                    });
                }
                return Ok(MarkerKind::Other);
            }
            if let Some(rest) = label.strip_prefix("bridge:solve_residual:") {
                if rest.is_empty() || rest.chars().all(|ch| ch.is_ascii_digit()) {
                    return Ok(MarkerKind::Other);
                }
                if rest.contains(':') {
                    // Other structured solve-residual stage labels are recognized
                    // prefix families; unknown numeric forms stay fail-closed via
                    // the final unknown-label check only for bridge: labels that
                    // do not match any documented family below.
                    if rest.starts_with("unit_elim_")
                        || rest.starts_with("force_atom:")
                        || rest.starts_with("try_tight:")
                    {
                        return Ok(MarkerKind::Other);
                    }
                }
                return err(ProofTreeError::UnknownLabel {
                    label: label.to_string(),
                });
            }
            if label.starts_with("bridge:tight:")
                || label.starts_with("bridge:update_tbl:")
                || label.starts_with("bridge:prove_bound:")
                || label.starts_with("bridge:force_atom:")
                || label.starts_with("bridge:force_bound:")
                || label.starts_with("bridge:decoded:")
                || label.starts_with("bridge:propagate:")
                || label.starts_with("bridge:atoms")
                || label.starts_with("bridge:propagated")
                || label.starts_with("bridge:before_")
                || label.starts_with("bridge:after_")
                || label == "bridge:combined"
            {
                return Ok(MarkerKind::Other);
            }
            err(ProofTreeError::UnknownLabel {
                label: label.to_string(),
            })
        }
    }
}

/// Parse a committed capture-marker summary that records aggregate metadata
/// lines (`bridge_entry=`, `bridge_done=`, `split_nodes=`, and optionally a
/// `bad_nonempty_histogram:` whose largest key is the maximum atoms) plus a
/// last-branch marker sequence.
pub fn parse_capture_marker_summary(text: &str) -> Result<TreeCounters, ProofTreeError> {
    let mut outer_branches: Option<i64> = None;
    let mut branch_completions: Option<i64> = None;
    let mut split_nodes: Option<i64> = None;
    let mut max_binary_atoms: Option<i64> = None;
    let mut in_histogram = false;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "bad_nonempty_histogram:" {
            in_histogram = true;
            continue;
        }
        if in_histogram {
            if !raw_line.starts_with(' ') && !raw_line.starts_with('\t') {
                in_histogram = false;
            } else {
                let mut parts = line.split_whitespace();
                if let (Some(count), Some(frequency)) = (parts.next(), parts.next()) {
                    let had =
                        count
                            .parse::<i64>()
                            .map_err(|_| ProofTreeError::MalformedCounter {
                                field: "bad_nonempty_histogram_count",
                                value: count.to_string(),
                            })?;
                    let freq =
                        frequency
                            .parse::<i64>()
                            .map_err(|_| ProofTreeError::MalformedCounter {
                                field: "bad_nonempty_histogram_frequency",
                                value: frequency.to_string(),
                            })?;
                    if had < 0 || freq < 0 {
                        return err(ProofTreeError::NegativeCounter {
                            field: "bad_nonempty_histogram",
                            value: if had < 0 { had } else { freq },
                        });
                    }
                    if max_binary_atoms.is_none() || had > max_binary_atoms.unwrap_or(0) {
                        max_binary_atoms = Some(had);
                    }
                }
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("bridge_entry=") {
            outer_branches = Some(parse_i64_field("bridge_entry", rest.trim())?);
        } else if let Some(rest) = line.strip_prefix("bridge_done=") {
            branch_completions = Some(parse_i64_field("bridge_done", rest.trim())?);
        } else if let Some(rest) = line.strip_prefix("split_nodes=") {
            split_nodes = Some(parse_i64_field("split_nodes", rest.trim())?);
        } else if let Some(rest) = line.strip_prefix("entries=") {
            outer_branches = Some(parse_i64_field("entries", rest.trim())?);
        } else if let Some(rest) = line.strip_prefix("dones=") {
            branch_completions = Some(parse_i64_field("dones", rest.trim())?);
        }
    }
    let get = |field: &'static str, value: Option<i64>| -> Result<i64, ProofTreeError> {
        match value {
            Some(value) => Ok(value),
            None => err(ProofTreeError::MissingCounter { field }),
        }
    };
    let counters = TreeCounters {
        outer_branches: get("outer_branches", outer_branches)?,
        branch_completions: get("branch_completions", branch_completions)?,
        split_nodes: get("split_nodes", split_nodes)?,
        // Capture-marker summaries may omit the histogram; then no maximum was
        // recorded and the tracker reports 0 rather than inventing one.
        max_binary_atoms_per_branch: max_binary_atoms.unwrap_or(0),
    };
    counters.validate()?;
    Ok(counters)
}

/// Which committed log format a document uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    DiagnosticSummary,
    MarkerStream,
    CaptureMarkerSummary,
}

/// Parse one committed log document, trying the diagnostic summary line first,
/// then the capture-marker summary, then a marker stream. If several formats
/// are present their counters must agree or the parse fails closed.
pub fn parse_log_text(text: &str) -> Result<(TreeCounters, LogFormat), ProofTreeError> {
    let mut candidates: Vec<(TreeCounters, LogFormat)> = Vec::new();
    for line in text.lines() {
        if let Some(counters) = parse_summary_line(line)? {
            candidates.push((counters, LogFormat::DiagnosticSummary));
        }
    }
    if text.lines().any(|line| {
        let line = line.trim();
        line.starts_with("bridge_entry=")
            || line.starts_with("entries=")
            || line.starts_with("bad_nonempty_histogram:")
    }) {
        candidates.push((
            parse_capture_marker_summary(text)?,
            LogFormat::CaptureMarkerSummary,
        ));
    }
    if text.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("bridge:") || trimmed.starts_with("TEK_MEM ")
    }) {
        let markers = parse_markers(text)?;
        // A capture-marker summary embeds a last-branch marker sequence; do
        // not treat that partial sequence as a complete marker stream.
        if !text.contains("last_branch_marker_sequence:") {
            candidates.push((markers, LogFormat::MarkerStream));
        }
    }
    if candidates.is_empty() {
        return err(ProofTreeError::MissingCounter {
            field: "tree_counters",
        });
    }
    let (first, first_format) = candidates[0].clone();
    for (other, other_format) in candidates.iter().skip(1) {
        if other != &first {
            return err(ProofTreeError::InconsistentCounters {
                detail: format!(
                    "format {first_format:?} gives {:?} but {other_format:?} gives {:?}",
                    first, other
                ),
            });
        }
    }
    Ok((first, first_format))
}

/// Parse a file at `path` as a committed proof-tree log.
pub fn parse_log_file(path: &Path) -> Result<(TreeCounters, LogFormat), ProofTreeError> {
    let text = fs::read_to_string(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            ProofTreeError::MissingInput {
                path: path.display().to_string(),
            }
        } else {
            ProofTreeError::Io {
                path: path.display().to_string(),
                detail: error.to_string(),
            }
        }
    })?;
    parse_log_text(&text)
}

/// The progress verdict for a baseline -> candidate comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EliminationComparison {
    pub baseline: TreeCounters,
    pub candidate: TreeCounters,
    pub atoms_reduced: i64,
    pub split_nodes_delta: i64,
    pub outer_branches_delta: i64,
    pub branch_completions_delta: i64,
    pub progress: bool,
    pub tree_rising: bool,
    pub verdict: String,
    pub atoms_reduced_percent_x100: i64,
}

impl EliminationComparison {
    pub fn to_json(&self) -> Json {
        Json::object([
            ("baseline", self.baseline.to_json()),
            ("candidate", self.candidate.to_json()),
            ("atoms_reduced", Json::Int(self.atoms_reduced)),
            ("split_nodes_delta", Json::Int(self.split_nodes_delta)),
            ("outer_branches_delta", Json::Int(self.outer_branches_delta)),
            (
                "branch_completions_delta",
                Json::Int(self.branch_completions_delta),
            ),
            ("progress", Json::Bool(self.progress)),
            ("tree_rising", Json::Bool(self.tree_rising)),
            ("verdict", Json::Str(self.verdict.clone())),
            (
                "atoms_reduced_percent_x100",
                Json::Int(self.atoms_reduced_percent_x100),
            ),
        ])
    }
}

/// Compare two runs. The candidate is progress only when the residual binary
/// atom maximum strictly falls and no tree metric (outer branches, split
/// nodes, branch completions) rises. A rising tree is reported as
/// `tree_rising` and never as progress, even when the atom count falls.
pub fn compare_runs(
    baseline: &TreeCounters,
    candidate: &TreeCounters,
) -> Result<EliminationComparison, ProofTreeError> {
    baseline.validate()?;
    candidate.validate()?;
    let atoms_reduced =
        baseline.max_binary_atoms_per_branch - candidate.max_binary_atoms_per_branch;
    let split_nodes_delta = candidate.split_nodes - baseline.split_nodes;
    let outer_branches_delta = candidate.outer_branches - baseline.outer_branches;
    let branch_completions_delta = candidate.branch_completions - baseline.branch_completions;
    let tree_rising = split_nodes_delta > 0
        || outer_branches_delta > 0
        || branch_completions_delta > 0
        || candidate.max_binary_atoms_per_branch > baseline.max_binary_atoms_per_branch;
    let progress = !tree_rising && atoms_reduced > 0;
    let verdict = if progress {
        "progress"
    } else if tree_rising {
        "tree_rising"
    } else {
        "not_progress"
    };
    let atoms_reduced_percent_x100 = if baseline.max_binary_atoms_per_branch > 0 {
        (atoms_reduced * 10_000) / baseline.max_binary_atoms_per_branch
    } else {
        0
    };
    Ok(EliminationComparison {
        baseline: baseline.clone(),
        candidate: candidate.clone(),
        atoms_reduced,
        split_nodes_delta,
        outer_branches_delta,
        branch_completions_delta,
        progress,
        tree_rising,
        verdict: verdict.to_string(),
        atoms_reduced_percent_x100,
    })
}

fn read_required(root: &Path, rel: &str) -> Result<String, ProofTreeError> {
    let path = root.join(rel);
    fs::read_to_string(&path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            ProofTreeError::MissingInput {
                path: rel.to_string(),
            }
        } else {
            ProofTreeError::Io {
                path: rel.to_string(),
                detail: error.to_string(),
            }
        }
    })
}

/// Build the deterministic measurement report from committed logs. The report
/// contains the extracted numbers and file digests, not a synthetic run.
pub fn build_report(root: &Path) -> Result<Json, ProofTreeError> {
    let mut runs: Vec<Json> = Vec::new();
    let mut parsed: Vec<(String, TreeCounters)> = Vec::new();
    for (label, rel) in COMMITTED_LOG_PATHS {
        let text = read_required(root, rel)?;
        let (counters, format) = parse_log_text(&text)?;
        let bytes = fs::read(root.join(rel)).map_err(|error| ProofTreeError::Io {
            path: (*rel).to_string(),
            detail: error.to_string(),
        })?;
        let digest = sha256::hex(&bytes);
        let closure_percent_x100 = if counters.outer_branches > 0 {
            (counters.branch_completions * 10_000) / counters.outer_branches
        } else {
            0
        };
        runs.push(Json::object([
            ("id", Json::Str((*label).to_string())),
            ("path", Json::Str((*rel).to_string())),
            ("sha256", Json::Str(digest)),
            ("bytes", Json::UInt(bytes.len() as u64)),
            (
                "format",
                Json::Str(
                    match format {
                        LogFormat::DiagnosticSummary => "diagnostic_summary",
                        LogFormat::MarkerStream => "marker_stream",
                        LogFormat::CaptureMarkerSummary => "capture_marker_summary",
                    }
                    .to_string(),
                ),
            ),
            ("counters", counters.to_json()),
            (
                "derived",
                Json::object([
                    (
                        "closure_ratio_percent_x100",
                        Json::Int(closure_percent_x100),
                    ),
                    (
                        "splits_per_outer_branch_x100",
                        Json::Int(if counters.outer_branches > 0 {
                            (counters.split_nodes * 10_000) / counters.outer_branches
                        } else {
                            0
                        }),
                    ),
                ]),
            ),
        ]));
        parsed.push(((*label).to_string(), counters));
    }
    let mut comparisons: Vec<Json> = Vec::new();
    let pairs = [
        ("dev_run.out", "branch33_fix_dev_run.out"),
        ("branch33_dev_run.out", "branch33_fix_dev_run.out"),
        ("dev_run_marker_summary.txt", "branch33_fix_dev_run.out"),
    ];
    for (base_id, cand_id) in pairs {
        let base = parsed
            .iter()
            .find(|(id, _)| id == base_id)
            .map(|(_, counters)| counters.clone());
        let cand = parsed
            .iter()
            .find(|(id, _)| id == cand_id)
            .map(|(_, counters)| counters.clone());
        if let (Some(base), Some(cand)) = (base, cand) {
            let comparison = compare_runs(&base, &cand)?;
            let obj = match comparison.to_json() {
                Json::Obj(mut members) => {
                    members.insert("baseline_id".to_string(), Json::Str(base_id.to_string()));
                    members.insert("candidate_id".to_string(), Json::Str(cand_id.to_string()));
                    Json::Obj(members)
                }
                other => other,
            };
            comparisons.push(obj);
        }
    }
    let report = Json::object([
        ("schema", Json::Str(SCHEMA.to_string())),
        ("task", Json::Str(TASK.to_string())),
        (
            "authority",
            Json::Str(
                "read-only deterministic derivation from committed diagnostic logs; not on the verdict path"
                    .to_string(),
            ),
        ),
        ("logs", Json::Arr(runs)),
        ("comparisons", Json::Arr(comparisons)),
        (
            "metrics",
            Json::object([
                ("outer_branches", Json::Str("bridge:entry count".to_string())),
                ("branch_completions", Json::Str("bridge:done count".to_string())),
                ("split_nodes", Json::Str("bridge:split:node count".to_string())),
                (
                    "max_binary_atoms_per_branch",
                    Json::Str(
                        "maximum bridge:solve_residual:bad_nonempty:N observed in a branch"
                            .to_string(),
                    ),
                ),
                (
                    "elimination_effectiveness",
                    Json::Str(
                        "atoms_reduced / baseline max_binary_atoms_per_branch; progress requires strict atom decrease with no rising tree metric"
                            .to_string(),
                    ),
                ),
            ]),
        ),
        (
            "limitations",
            Json::Arr(vec![
                Json::Str(
                    "the committed logs record failure runs (run_rc=5, verdict_checked=False); this report does not claim a closed proof"
                        .to_string(),
                ),
                Json::Str(
                    "the committed branch33 and dev_run logs have identical split_nodes=40 and dev_run_marker_summary split_nodes=40; the branch33_fix run records split_nodes=41, which the tracker reports as tree_rising rather than progress"
                        .to_string(),
                ),
                Json::Str(
                    "marker logs sampled stepwise can undercount a short peak if markers were not recorded; the tracker reports only recorded counters"
                        .to_string(),
                ),
            ]),
        ),
    ]);
    Ok(report)
}

pub fn render_markdown(report: &Json) -> String {
    let mut out = String::new();
    out.push_str("# T11.127.2 proof-tree metrics\n\n");
    out.push_str("> Generated deterministically from committed logs under `research/receipts/t11_135_1-measurements/`. No run is invented. Not on the verdict path.\n\n");
    out.push_str("## Extracted runs\n\n");
    out.push_str("| run | outer_branches | branch_completions | split_nodes | max_binary_atoms_per_branch | sha256 |\n");
    out.push_str("|---|---:|---:|---:|---:|---|\n");
    if let Some(logs) = report.get_array("logs") {
        for log in logs {
            let id = log.get_str("id").unwrap_or("");
            let counters = log.get("counters");
            let num = |key: &str| {
                counters
                    .and_then(|c| c.get(key))
                    .and_then(Json::as_i64)
                    .unwrap_or(0)
            };
            let sha = log.get_str("sha256").unwrap_or("");
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | `{}` |\n",
                id,
                num("outer_branches"),
                num("branch_completions"),
                num("split_nodes"),
                num("max_binary_atoms_per_branch"),
                &sha[..sha.len().min(16)]
            ));
        }
    }
    out.push_str("\n## Elimination comparisons\n\n");
    if let Some(comparisons) = report.get_array("comparisons") {
        for comparison in comparisons {
            let base = comparison.get_str("baseline_id").unwrap_or("");
            let cand = comparison.get_str("candidate_id").unwrap_or("");
            let verdict = comparison.get_str("verdict").unwrap_or("");
            let atoms = comparison.get_i64("atoms_reduced").unwrap_or(0);
            let splits = comparison.get_i64("split_nodes_delta").unwrap_or(0);
            let branches = comparison.get_i64("outer_branches_delta").unwrap_or(0);
            out.push_str(&format!(
                "- `{}` -> `{}`: verdict=`{}`, atoms_reduced={}, split_nodes_delta={}, outer_branches_delta={}\n",
                base, cand, verdict, atoms, splits, branches
            ));
        }
    }
    out.push_str(
        "\nA rising tree is reported as `tree_rising` and is never presented as progress.\n",
    );
    out
}

pub fn validate_report(report: &Json, schema_path: &Path) -> Result<(), ProofTreeError> {
    crate::tools::schema_validate::validate_file(schema_path, report).map_err(|errors| {
        ProofTreeError::Schema {
            detail: errors.join("; "),
        }
    })
}
