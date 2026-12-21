//! Native Rust port of `research/experiments/xcii533/residuals.py`
//! (T11.131.7f).
//!
//! Deterministic offline extraction of structured residuals from the recorded
//! seed-5332 schedule-failure transcripts. No HOL, no proof rerun, no object
//! mutation. Includes a Python-compatible `difflib.SequenceMatcher`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::tools::gov_util;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

pub const MANIFEST_REL: &str = "research/experiments/xcii533/variant-manifest.json";
pub const DEFAULT_JSON_REL: &str = "research/experiments/xcii533/structured-residuals.json";
pub const DEFAULT_MD_REL: &str = "research/experiments/xcii533/structured-residuals.md";
pub const OPERATOR: &str = "schedule_reordering";
pub const EXCEPTION_MARKER: &str = "===TACTIC EXCEPTION===";
pub const RESIDUAL_MARKER: &str = "===RESIDUAL===";
pub const END_MARKER: &str = "===END===";

pub const ALLOWED_OBLIGATIONS: &[&str] = &[
    "Initialisation",
    "Preservation",
    "BackEdge",
    "Exit",
    "Termination",
    "BoundaryCase",
    "Unclassified",
];

pub const EXIT_CLOSE_MARKERS: &[&str] = &[
    "TT_START",
    "TT_FOUND",
    "NCONV",
    "TT_EXTRACT",
    "PI_START",
    "PI_SPLIT",
    "PI_PRODUCT",
    "PI_HF",
    "PI_HSET",
    "PI_HA",
    "PI_DONE",
    "SPLIT:",
    "FEQ0:",
    "FEQ:",
    "PEQ1",
    "PEQ2",
    "PEQ3",
    "PEQ4",
    "PEQ5",
    "PEQ6",
    "PEQ7",
    "PEQ8",
    "PEQ9",
    "YMARK1",
    "YMARK3",
    "EXIT_CONSERVATION_UNCLOSED",
    "SPLIT_LEMMA_UNAVAILABLE",
    "SPLIT_STEP_FAILED",
    "TOTAL_TAC_FAILED",
    "FINAL_FAILED",
    "CS6_FAILED",
    "CG_FAILED",
    "TOTAL_TAC_EXN",
    "HYP_NOT_FOUND",
    "SPLIT_LEMMA_EXN",
    "BOUND_EXN",
    "ANSWER_EXCEPTION",
];

pub const EXIT_CLOSE_EXCEPTIONS: &[&str] = &["dest_eq", "hd"];

pub const CLASSIFICATION_BASIS: &str = "first-unreached canonical completion marker is TT_START (the exit-close arithmetic tactic); the transcript reached every earlier marker and the exception payload is an exit-close function";

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn normalise_ws(text: &str) -> String {
    gov_util::collapse_whitespace(text)
}

fn is_marker_char(ch: char) -> bool {
    ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'
}

/// Return the stage marker on `line`, or None.
pub fn named_marker(line: &str) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let first = chars[0];
    if !first.is_ascii_uppercase() {
        return None;
    }
    let mut i = 1usize;
    while i < chars.len() && is_marker_char(chars[i]) {
        i += 1;
    }
    if i < 2 {
        return None;
    }
    let token: String = chars[..i].iter().collect();
    let mut colon = false;
    if i < chars.len() && chars[i] == ':' {
        colon = true;
        i += 1;
    }
    let boundary_ok = i == chars.len() || chars[i].is_whitespace();
    if !boundary_ok {
        return None;
    }
    if token == "CPU" {
        return None;
    }
    Some(if colon { format!("{token}:") } else { token })
}

/// Transcript lines with CPU timing noise and blank lines removed.
pub fn non_cpu_lines(text: &str) -> Vec<String> {
    gov_util::splitlines_py(text)
        .into_iter()
        .filter(|line| !line.trim().is_empty() && !line.starts_with("CPU time"))
        .map(|line| line.trim_end_matches('\n').to_string())
        .collect()
}

#[derive(Debug, Clone)]
pub struct ParsedTranscript {
    pub exception_index: Option<usize>,
    pub raw_exception_line: Option<String>,
    pub exception_token: Option<String>,
    pub before_exception: Vec<String>,
    pub markers: Vec<String>,
    pub residual: String,
    pub trailing_steps: Vec<i64>,
}

fn failure_token(line: &str) -> Option<String> {
    let start = line.find("Failure(\"")? + "Failure(\"".len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    let token = &rest[..end];
    // The regex requires a non-empty token and a closing `")`.
    if !token.is_empty() && rest[end..].starts_with("\")") {
        Some(token.to_string())
    } else {
        None
    }
}

fn step_number(line: &str) -> Option<i64> {
    let rest = line.strip_prefix("Stepping to state s")?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

pub fn parse_transcript(text: &str) -> ParsedTranscript {
    let lines = gov_util::splitlines_py(text);
    let mut exception_index: Option<usize> = None;
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == EXCEPTION_MARKER {
            exception_index = Some(index);
            break;
        }
    }
    let mut raw_exception_line: Option<String> = None;
    if let Some(index) = exception_index {
        for line in lines.iter().skip(index + 1) {
            if !line.trim().is_empty() {
                raw_exception_line = Some(line.trim().to_string());
                break;
            }
        }
    }
    let exception_token = raw_exception_line
        .as_ref()
        .map(|line| failure_token(line).unwrap_or_else(|| line.clone()));
    let before_exception = match exception_index {
        None => non_cpu_lines(text),
        Some(index) => {
            let joined = lines[..index].join("\n");
            non_cpu_lines(&joined)
        }
    };
    let markers: Vec<String> = before_exception
        .iter()
        .filter_map(|line| named_marker(line))
        .collect();
    let mut residual = String::new();
    if text.contains(RESIDUAL_MARKER) && text.contains(END_MARKER) {
        let after = text.splitn(2, RESIDUAL_MARKER).nth(1).unwrap_or("");
        let before_end = after.splitn(2, END_MARKER).next().unwrap_or("");
        residual = before_end.trim().to_string();
    }
    let mut trailing_steps: Vec<i64> = Vec::new();
    for line in before_exception.iter().rev() {
        match step_number(line) {
            Some(step) => trailing_steps.push(step),
            None => break,
        }
    }
    trailing_steps.reverse();
    ParsedTranscript {
        exception_index,
        raw_exception_line,
        exception_token,
        before_exception,
        markers,
        residual,
        trailing_steps,
    }
}

pub fn reachable_marker_prefix(
    markers: &[String],
    canonical: &[String],
) -> (usize, Option<String>) {
    let mut length = 0usize;
    while length < canonical.len() && length < markers.len() && markers[length] == canonical[length]
    {
        length += 1;
    }
    let first = if length < canonical.len() {
        Some(canonical[length].clone())
    } else {
        None
    };
    (length, first)
}

pub fn obligation_for_marker(marker: Option<&str>) -> String {
    if let Some(marker) = marker {
        if EXIT_CLOSE_MARKERS.contains(&marker) {
            return "Exit".to_string();
        }
    }
    "Unclassified".to_string()
}

fn option_repr(value: Option<&str>) -> String {
    value
        .map(gov_util::py_repr)
        .unwrap_or_else(|| "None".to_string())
}

#[derive(Debug, Clone)]
pub struct ClassificationEvidence {
    pub last_marker_before_exception: Option<String>,
    pub first_unreached_success_marker: Option<String>,
    pub markers_reached: usize,
    pub classification_basis: String,
}

/// Classify a failure from its transcript alone (fail-closed).
pub fn classify_obligation(
    parsed: &ParsedTranscript,
    canonical: &[String],
) -> (String, ClassificationEvidence) {
    let (reached, first_unreached) = reachable_marker_prefix(&parsed.markers, canonical);
    let last_marker = parsed.markers.last().cloned();
    let token = parsed.exception_token.as_deref();
    let is_exit = first_unreached
        .as_deref()
        .map(|marker| EXIT_CLOSE_MARKERS.contains(&marker))
        .unwrap_or(false)
        && token
            .map(|t| EXIT_CLOSE_EXCEPTIONS.contains(&t))
            .unwrap_or(false)
        && reached > 0
        && last_marker.is_some();
    let (obligation, basis) = if is_exit {
        ("Exit".to_string(), CLASSIFICATION_BASIS.to_string())
    } else {
        (
            "Unclassified".to_string(),
            format!(
                "insufficient transcript evidence: first-unreached marker {}, exception {}",
                option_repr(first_unreached.as_deref()),
                option_repr(token)
            ),
        )
    };
    (
        obligation,
        ClassificationEvidence {
            last_marker_before_exception: last_marker,
            first_unreached_success_marker: first_unreached,
            markers_reached: reached,
            classification_basis: basis,
        },
    )
}

/// Extract the exit postcondition from the residual goal text.
pub fn extract_expected_relation(residual: &str) -> Option<String> {
    let normalised = normalise_ws(residual);
    let low_needle = "bignum_from_memory (z,val p) s = lowdigits (a * b + c) (val p)";
    let low_capture = "lowdigits (a * b + c) (val p)";
    let overflow_needle =
        "2 EXP (64 * val p) * val (C_RETURN s) + bignum_from_memory (z,val p) s = a * b + c";
    let mut parts = Vec::new();
    if normalised.contains(low_needle) {
        parts.push(low_capture.to_string());
    }
    if normalised.contains(overflow_needle) {
        parts.push(overflow_needle.to_string());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" /\\ "))
    }
}

pub fn pc_offsets(residual: &str) -> Vec<i64> {
    let mut values = Vec::new();
    let mut rest = residual;
    while let Some(pos) = rest.find("pc + ") {
        let after = &rest[pos + 5..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(value) = digits.parse::<i64>() {
                if !values.contains(&value) {
                    values.push(value);
                }
            }
        }
        let advance = pos + 5 + digits.len();
        if advance >= rest.len() {
            break;
        }
        rest = &rest[advance..];
    }
    values.sort();
    values
}

pub fn load_manifest(repo: &Path) -> Result<J, String> {
    let manifest_path = repo.join(MANIFEST_REL);
    let text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", manifest_path.display()))
}

fn variant_index(variant: &J) -> i64 {
    variant.get("index").and_then(J::as_i64).unwrap_or(0)
}

fn read_transcript_lossy(path: &Path) -> Result<String, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Return the unique successful marker sequence, or fail closed.
pub fn canonical_success_markers(
    variants: &[J],
    repo: &Path,
) -> Result<(Vec<String>, Vec<i64>), String> {
    let mut checked: Vec<&J> = variants
        .iter()
        .filter(|v| v.get("kernel_status").and_then(J::as_str) == Some("checked"))
        .collect();
    checked.sort_by_key(|v| variant_index(v));
    let mut sequences: Vec<(Vec<String>, Vec<i64>)> = Vec::new();
    for variant in checked {
        let workdir = variant.get("workdir").and_then(J::as_str).unwrap_or("");
        let transcript = read_transcript_lossy(&repo.join(workdir).join("verdict.transcript"))?;
        let parsed = parse_transcript(&transcript);
        let index = variant_index(variant);
        if let Some((_, indices)) = sequences
            .iter_mut()
            .find(|(sequence, _)| *sequence == parsed.markers)
        {
            indices.push(index);
        } else {
            sequences.push((parsed.markers, vec![index]));
        }
    }
    if sequences.len() != 1 {
        let entries: Vec<String> = sequences
            .iter()
            .map(|(sequence, indices)| {
                let list: Vec<String> = sequence.iter().map(|s| gov_util::py_repr(s)).collect();
                let idx: Vec<String> = indices.iter().map(|i| i.to_string()).collect();
                format!("[{}]: [{}]", list.join(", "), idx.join(", "))
            })
            .collect();
        return Err(format!(
            "checked schedule transcripts disagree on the stage-marker sequence: {{{}}}",
            entries.join(", ")
        ));
    }
    let (sequence, indices) = sequences.into_iter().next().unwrap();
    Ok((sequence, indices))
}

fn row_index(row: &J) -> i64 {
    row.get("index").and_then(J::as_i64).unwrap_or(0)
}

fn select_pair<'a>(
    failure: &J,
    checked: &[&'a J],
    by_answer: &[(String, Vec<&'a J>)],
) -> Result<(&'a J, bool), String> {
    let answer = failure.get("answer_sha256").and_then(J::as_str);
    let fail_index = row_index(failure);
    if let Some(answer) = answer {
        if let Some((_, candidates)) = by_answer.iter().find(|(digest, _)| digest == answer) {
            if !candidates.is_empty() {
                let candidate = candidates
                    .iter()
                    .min_by_key(|row| ((row_index(row) - fail_index).abs(), row_index(row)))
                    .copied()
                    .unwrap();
                return Ok((candidate, true));
            }
        }
    }
    let candidate = checked
        .iter()
        .min_by_key(|row| ((row_index(row) - fail_index).abs(), row_index(row)))
        .copied()
        .ok_or_else(|| "no successful schedule row to pair with".to_string())?;
    Ok((candidate, false))
}

// ---------------------------------------------------------------------------
// Python difflib.SequenceMatcher (autojunk=False)
// ---------------------------------------------------------------------------

fn find_longest_match(
    a: &[&str],
    b: &[&str],
    b2j: &BTreeMap<String, Vec<usize>>,
    alo: usize,
    ahi: usize,
    blo: usize,
    bhi: usize,
) -> (usize, usize, usize) {
    let mut besti = alo;
    let mut bestj = blo;
    let mut bestsize = 0usize;
    let mut j2len: BTreeMap<usize, usize> = BTreeMap::new();
    for i in alo..ahi {
        let mut newj2len: BTreeMap<usize, usize> = BTreeMap::new();
        if let Some(indices) = b2j.get(a[i]) {
            for &j in indices {
                if j < blo {
                    continue;
                }
                if j >= bhi {
                    break;
                }
                let previous = if j > 0 {
                    j2len.get(&(j - 1)).copied().unwrap_or(0)
                } else {
                    0
                };
                let k = previous + 1;
                newj2len.insert(j, k);
                if k > bestsize {
                    besti = i + 1 - k;
                    bestj = j + 1 - k;
                    bestsize = k;
                }
            }
        }
        j2len = newj2len;
    }
    while besti > alo && bestj > blo && a[besti - 1] == b[bestj - 1] {
        besti -= 1;
        bestj -= 1;
        bestsize += 1;
    }
    while besti + bestsize < ahi
        && bestj + bestsize < bhi
        && a[besti + bestsize] == b[bestj + bestsize]
    {
        bestsize += 1;
    }
    (besti, bestj, bestsize)
}

fn matching_blocks(a: &[&str], b: &[&str]) -> Vec<(usize, usize, usize)> {
    let la = a.len();
    let lb = b.len();
    if la == 0 || lb == 0 {
        return vec![(0, 0, 0)];
    }
    let mut b2j: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, item) in b.iter().enumerate() {
        b2j.entry((*item).to_string()).or_default().push(i);
    }
    let mut blocks: Vec<(usize, usize, usize)> = Vec::new();
    let mut queue: Vec<(usize, usize, usize, usize)> = vec![(0, la, 0, lb)];
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, k) = find_longest_match(a, b, &b2j, alo, ahi, blo, bhi);
        if k > 0 {
            blocks.push((i, j, k));
            if alo < i && blo < j {
                queue.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                queue.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    blocks.sort();
    let mut non_adjacent: Vec<(usize, usize, usize)> = Vec::new();
    let mut i1 = 0usize;
    let mut j1 = 0usize;
    let mut k1 = 0usize;
    for (i2, j2, k2) in blocks {
        if i1 + k1 == i2 && j1 + k1 == j2 {
            k1 += k2;
        } else {
            if k1 > 0 {
                non_adjacent.push((i1, j1, k1));
            }
            i1 = i2;
            j1 = j2;
            k1 = k2;
        }
    }
    if k1 > 0 {
        non_adjacent.push((i1, j1, k1));
    }
    non_adjacent.push((la, lb, 0));
    non_adjacent
}

fn opcodes(a: &[&str], b: &[&str]) -> Vec<(String, usize, usize, usize, usize)> {
    let blocks = matching_blocks(a, b);
    let mut answer = Vec::new();
    let mut i = 0usize;
    let mut j = 0usize;
    for (ai, bj, size) in blocks {
        let tag = if i < ai && j < bj {
            Some("replace")
        } else if i < ai {
            Some("delete")
        } else if j < bj {
            Some("insert")
        } else {
            None
        };
        if let Some(tag) = tag {
            answer.push((tag.to_string(), i, ai, j, bj));
        }
        i = ai + size;
        j = bj + size;
        if size > 0 {
            answer.push(("equal".to_string(), ai, i, bj, j));
        }
    }
    answer
}

fn earliest_divergence(failure_text: &str, success_text: &str, canonical: &[String]) -> J {
    let failure_part = failure_text.splitn(2, END_MARKER).next().unwrap_or("");
    let success_part = success_text.splitn(2, END_MARKER).next().unwrap_or("");
    let failure_lines = non_cpu_lines(failure_part);
    let success_lines = non_cpu_lines(success_part);
    let fail_refs: Vec<&str> = failure_lines.iter().map(String::as_str).collect();
    let ok_refs: Vec<&str> = success_lines.iter().map(String::as_str).collect();
    let codes = opcodes(&fail_refs, &ok_refs);
    let first = codes.iter().find(|(tag, ..)| tag != "equal");
    let Some((tag, fail_start, fail_end, ok_start, ok_end)) = first else {
        return J::obj(vec![
            ("divergence_noncpu_line_fail", J::Null),
            ("divergence_noncpu_line_ok", J::Null),
            ("first_divergent_success_marker", J::Null),
            ("earliest_divergent_obligation", J::str("Unclassified")),
            ("divergence_context", J::arr(Vec::new())),
        ]);
    };
    let mut first_marker: Option<String> = None;
    for line in success_lines.iter().skip(*ok_start) {
        let marker = named_marker(line);
        if let Some(marker) = &marker {
            if canonical.contains(marker) || EXIT_CLOSE_MARKERS.contains(&marker.as_str()) {
                first_marker = Some(marker.clone());
                break;
            }
        }
    }
    let context_start = ok_start.saturating_sub(3);
    let context_end = (*ok_end + 3).min(success_lines.len());
    let context: Vec<J> = success_lines[context_start..context_end]
        .iter()
        .map(|s| J::str(s))
        .collect();
    let fail_segment: Vec<J> = failure_lines[*fail_start..*fail_end]
        .iter()
        .take(6)
        .map(|s| J::str(s))
        .collect();
    let ok_segment: Vec<J> = success_lines[*ok_start..*ok_end]
        .iter()
        .take(6)
        .map(|s| J::str(s))
        .collect();
    J::obj(vec![
        ("divergence_tag", J::str(tag)),
        ("divergence_noncpu_line_fail", J::uint(*fail_start as u64)),
        ("divergence_noncpu_line_fail_segment", J::arr(fail_segment)),
        ("divergence_noncpu_line_ok", J::uint(*ok_start as u64)),
        ("divergence_noncpu_line_ok_segment", J::arr(ok_segment)),
        (
            "first_divergent_success_marker",
            first_marker.clone().map(J::str).unwrap_or(J::Null),
        ),
        (
            "earliest_divergent_obligation",
            J::str(obligation_for_marker(first_marker.as_deref())),
        ),
        ("divergence_context", J::arr(context)),
    ])
}

fn sorted_counter(counter: &BTreeMap<String, i64>) -> J {
    J::obj(
        counter
            .iter()
            .map(|(key, count)| (key.clone(), J::uint(*count as u64)))
            .collect::<Vec<_>>(),
    )
}

fn increment(counter: &mut BTreeMap<String, i64>, key: &str) {
    *counter.entry(key.to_string()).or_insert(0) += 1;
}

/// Build the complete structured-residual document.
pub fn build_document(repo: &Path) -> Result<J, String> {
    let manifest_path = repo.join(MANIFEST_REL);
    let manifest = load_manifest(repo)?;
    let variants = manifest
        .get("variants")
        .and_then(J::as_arr)
        .ok_or_else(|| "manifest has no variants".to_string())?;
    let schedule_rows: Vec<J> = variants
        .iter()
        .filter(|row| row.get("operator").and_then(J::as_str) == Some(OPERATOR))
        .cloned()
        .collect();
    let mut failed: Vec<J> = schedule_rows
        .iter()
        .filter(|row| row.get("kernel_status").and_then(J::as_str) == Some("tactic-failed"))
        .cloned()
        .collect();
    failed.sort_by_key(row_index);
    let mut checked: Vec<J> = schedule_rows
        .iter()
        .filter(|row| row.get("kernel_status").and_then(J::as_str) == Some("checked"))
        .cloned()
        .collect();
    checked.sort_by_key(row_index);

    let mut by_answer: Vec<(String, Vec<&J>)> = Vec::new();
    for row in &checked {
        if let Some(digest) = row.get("answer_sha256").and_then(J::as_str) {
            if let Some((_, rows)) = by_answer.iter_mut().find(|(d, _)| d == digest) {
                rows.push(row);
            } else {
                by_answer.push((digest.to_string(), vec![row]));
            }
        }
    }

    let (canonical, canonical_indices) = canonical_success_markers(&schedule_rows, repo)?;

    let mut failures: Vec<J> = Vec::new();
    for row in &failed {
        let workdir = row.get("workdir").and_then(J::as_str).unwrap_or("");
        let transcript_path = repo.join(workdir).join("verdict.transcript");
        let transcript_text = read_transcript_lossy(&transcript_path)?;
        let parsed = parse_transcript(&transcript_text);
        let (obligation, evidence) = classify_obligation(&parsed, &canonical);

        let checked_refs: Vec<&J> = checked.iter().collect();
        let (pair_row, answer_match) = select_pair(row, &checked_refs, &by_answer)?;
        let pair_workdir = pair_row.get("workdir").and_then(J::as_str).unwrap_or("");
        let pair_text = read_transcript_lossy(&repo.join(pair_workdir).join("verdict.transcript"))?;
        let divergence = earliest_divergence(&transcript_text, &pair_text, &canonical);

        let residual = parsed.residual.clone();
        let relation = extract_expected_relation(&residual);
        let observed_relation = if relation.is_none() {
            "unresolved (no exit postcondition parsed from the residual)"
        } else {
            "unresolved: the residual goal is the full correctness statement; no postcondition instance was produced"
        };

        let transcript_rel = format!("{}/verdict.transcript", workdir.trim_end_matches('/'));
        let step_pc = parsed
            .trailing_steps
            .last()
            .map(|s| J::str(format!("s{s}")))
            .unwrap_or(J::Null);
        let raw_exception = parsed
            .raw_exception_line
            .clone()
            .map(J::str)
            .unwrap_or(J::Null);
        let failure_tactic = parsed
            .exception_token
            .clone()
            .map(J::str)
            .unwrap_or(J::Null);
        let residual_sha = if residual.is_empty() {
            J::Null
        } else {
            J::str(sha256_bytes(residual.as_bytes()))
        };
        let evidence_json = J::obj(vec![
            (
                "last_marker_before_exception",
                evidence
                    .last_marker_before_exception
                    .clone()
                    .map(J::str)
                    .unwrap_or(J::Null),
            ),
            (
                "first_unreached_success_marker",
                evidence
                    .first_unreached_success_marker
                    .clone()
                    .map(J::str)
                    .unwrap_or(J::Null),
            ),
            ("markers_reached", J::uint(evidence.markers_reached as u64)),
            (
                "classification_basis",
                J::str(&evidence.classification_basis),
            ),
            (
                "trailing_step_sequence",
                J::arr(parsed.trailing_steps.iter().map(|s| J::int(*s)).collect()),
            ),
            ("residual_goal_sha256", residual_sha),
            ("residual_goal_bytes", J::uint(residual.len() as u64)),
            (
                "pc_offsets_in_residual",
                J::arr(pc_offsets(&residual).into_iter().map(J::int).collect()),
            ),
        ]);

        let mut pair_members: Vec<(String, J)> = vec![
            ("success_index".to_string(), J::int(row_index(pair_row))),
            (
                "success_object_sha256".to_string(),
                pair_row.get("object_sha256").cloned().unwrap_or(J::Null),
            ),
            (
                "success_answer_sha256".to_string(),
                pair_row.get("answer_sha256").cloned().unwrap_or(J::Null),
            ),
            ("answer_digest_match".to_string(), J::bool(answer_match)),
            (
                "pair_basis".to_string(),
                J::str(if answer_match {
                    "identical answer digest; nearest successful row by index"
                } else {
                    "no identical answer digest; nearest successful schedule row in the same operator family"
                }),
            ),
        ];
        if let Some(members) = divergence.as_obj() {
            pair_members.extend(members.iter().map(|(k, v)| (k.clone(), v.clone())));
        }

        failures.push(J::obj(vec![
            ("index", J::int(row_index(row))),
            (
                "object_sha256",
                row.get("object_sha256").cloned().unwrap_or(J::Null),
            ),
            (
                "answer_sha256",
                row.get("answer_sha256").cloned().unwrap_or(J::Null),
            ),
            ("failing_tactic", failure_tactic),
            ("obligation", J::str(obligation)),
            ("step_pc", step_pc),
            ("pc", J::Null),
            ("expected_relation", relation.map(J::str).unwrap_or(J::Null)),
            ("observed_relation", J::str(observed_relation)),
            ("transcript_sha256", J::str(sha256_file(&transcript_path)?)),
            ("transcript_path", J::str(transcript_rel)),
            ("exception", raw_exception.clone()),
            ("raw_line", raw_exception),
            ("evidence", evidence_json),
            ("pair", J::obj(pair_members)),
        ]));
    }

    let mut by_obligation: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_tactic: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_pair: BTreeMap<String, i64> = BTreeMap::new();
    for row in &failures {
        let obligation = row
            .get("obligation")
            .and_then(J::as_str)
            .unwrap_or("Unclassified");
        let tactic = row
            .get("failing_tactic")
            .and_then(J::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown");
        increment(&mut by_obligation, obligation);
        increment(&mut by_tactic, tactic);
        increment(&mut by_pair, &format!("{obligation}/{tactic}"));
    }
    let unclassified_without_raw_line = failures
        .iter()
        .filter(|row| {
            row.get("obligation").and_then(J::as_str) == Some("Unclassified")
                && row
                    .get("raw_line")
                    .and_then(J::as_str)
                    .map(|s| s.is_empty())
                    .unwrap_or(true)
        })
        .count();

    let mut exit_markers: Vec<&str> = EXIT_CLOSE_MARKERS.to_vec();
    exit_markers.sort();
    let mut exit_exceptions: Vec<&str> = EXIT_CLOSE_EXCEPTIONS.to_vec();
    exit_exceptions.sort();
    let seed = manifest
        .get("seeds")
        .and_then(|seeds| seeds.get(OPERATOR))
        .cloned()
        .unwrap_or(J::Null);

    Ok(J::obj(vec![
        ("schema", J::str("xcii533-structured-residuals-v1")),
        ("task", J::str("T11.92.6")),
        (
            "source",
            J::obj(vec![
                ("manifest", J::str(MANIFEST_REL)),
                ("manifest_sha256", J::str(sha256_file(&manifest_path)?)),
                ("operator", J::str(OPERATOR)),
                ("seed", seed),
                ("total_rows", J::uint(schedule_rows.len() as u64)),
                ("checked_rows", J::uint(checked.len() as u64)),
                ("failed_rows", J::uint(failed.len() as u64)),
                (
                    "canonical_success_markers",
                    J::arr(canonical.iter().map(|s| J::str(s)).collect()),
                ),
                (
                    "canonical_success_indices",
                    J::arr(canonical_indices.iter().map(|i| J::int(*i)).collect()),
                ),
                (
                    "exit_close_markers",
                    J::arr(exit_markers.iter().map(|s| J::str(*s)).collect()),
                ),
                (
                    "exit_close_exceptions",
                    J::arr(exit_exceptions.iter().map(|s| J::str(*s)).collect()),
                ),
            ]),
        ),
        ("failures", J::arr(failures)),
        (
            "summary",
            J::obj(vec![
                ("by_obligation", sorted_counter(&by_obligation)),
                ("by_failing_tactic", sorted_counter(&by_tactic)),
                (
                    "by_obligation_and_tactic",
                    sorted_counter(&by_pair),
                ),
                (
                    "unclassified_without_raw_line",
                    J::uint(unclassified_without_raw_line as u64),
                ),
            ]),
        ),
        (
            "boundary",
            J::str("These rows are development inputs extracted from the recorded seed 5332 transcripts.  Seed 5332 is now a development seed.  The next honest measurement must come from a fresh seed (5334)."),
        ),
    ]))
}

fn short_digest(value: Option<&str>) -> String {
    match value {
        Some(digest) if !digest.is_empty() => digest.chars().take(12).collect(),
        _ => "—".to_string(),
    }
}

fn j_get_str<'a>(value: &'a J, key: &str) -> Option<&'a str> {
    value.get(key).and_then(J::as_str)
}

fn j_get_i64(value: &J, key: &str) -> Option<i64> {
    value.get(key).and_then(J::as_i64)
}

/// Render the human-readable Markdown report.
pub fn render_markdown(document: &J) -> String {
    let source = document.get("source").cloned().unwrap_or(J::Null);
    let summary = document.get("summary").cloned().unwrap_or(J::Null);
    let failures = document.get("failures").and_then(J::as_arr).unwrap_or(&[]);
    let mut lines: Vec<String> = Vec::new();
    let mut add = |line: &str| lines.push(line.to_string());

    add("# XCII.533 structured residuals (T11.92.6, P0)");
    add("");
    add(&format!(
        "Deterministic extraction from the recorded seed-5332 `schedule_reordering` transcripts. No HOL run, no rebuild, no re-execution. Manifest: `{}` (sha256 `{}`).",
        j_get_str(&source, "manifest").unwrap_or(""),
        j_get_str(&source, "manifest_sha256").unwrap_or("")
    ));
    add("");
    add(&format!(
        "Rows: {} total, {} checked, {} failed. Every failed row has a structured record below; none was dropped.",
        j_get_i64(&source, "total_rows").unwrap_or(0),
        j_get_i64(&source, "checked_rows").unwrap_or(0),
        j_get_i64(&source, "failed_rows").unwrap_or(0)
    ));
    add("");

    add("## Summary by obligation class");
    add("");
    add("| obligation | failures |");
    add("| --- | ---: |");
    if let Some(J::Obj(members)) = summary.get("by_obligation") {
        for (obligation, count) in members {
            add(&format!("| `{obligation}` | {} |", count.py_str()));
        }
    }
    add(&format!(
        "| **all** | **{}** |",
        j_get_i64(&source, "failed_rows").unwrap_or(0)
    ));
    add("");

    add("## Summary by failing tactic");
    add("");
    add("| failing tactic (exception payload) | failures |");
    add("| --- | ---: |");
    if let Some(J::Obj(members)) = summary.get("by_failing_tactic") {
        for (tactic, count) in members {
            add(&format!("| `{tactic}` | {} |", count.py_str()));
        }
    }
    add(&format!(
        "| **all** | **{}** |",
        j_get_i64(&source, "failed_rows").unwrap_or(0)
    ));
    add("");

    add("### Obligation × tactic");
    add("");
    add("| obligation / tactic | failures |");
    add("| --- | ---: |");
    if let Some(J::Obj(members)) = summary.get("by_obligation_and_tactic") {
        for (key, count) in members {
            let (obligation, tactic) = key.split_once('/').unwrap_or((key.as_str(), ""));
            add(&format!(
                "| `{obligation}` / `{tactic}` | {} |",
                count.py_str()
            ));
        }
    }
    add("");

    add("## Earliest divergence");
    add("");
    add("Each failure is paired with a successful schedule row that has the identical answer digest (all 25 have one). The table records the first non-CPU-line divergence and the proof obligation it falls in.");
    add("");
    add("| fail idx | exception | pair idx | answer digest match | first unreached marker | earliest divergent obligation | divergence line (fail/ok) |");
    add("| ---: | --- | ---: | :---: | --- | --- | --- |");
    for row in failures {
        let pair = row.get("pair").cloned().unwrap_or(J::Null);
        let evidence = row.get("evidence").cloned().unwrap_or(J::Null);
        let failing_tactic = j_get_str(row, "failing_tactic").unwrap_or("None");
        let match_text = if pair
            .get("answer_digest_match")
            .and_then(J::as_bool)
            .unwrap_or(false)
        {
            "yes"
        } else {
            "no"
        };
        let marker = j_get_str(&evidence, "first_unreached_success_marker").unwrap_or("None");
        let obligation = j_get_str(&pair, "earliest_divergent_obligation").unwrap_or("None");
        let fail_line = pair
            .get("divergence_noncpu_line_fail")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        let ok_line = pair
            .get("divergence_noncpu_line_ok")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        add(&format!(
            "| {} | `{failing_tactic}` | {} | {match_text} | `{marker}` | `{obligation}` | {fail_line} / {ok_line} |",
            j_get_i64(row, "index").unwrap_or(0),
            j_get_i64(&pair, "success_index").unwrap_or(0)
        ));
    }
    add("");

    add("## Per-failure records");
    add("");
    add("| idx | object sha256 | answer sha256 | failing tactic | obligation | step | transcript sha256 |");
    add("| ---: | --- | --- | --- | --- | --- | --- |");
    for row in failures {
        let step = row
            .get("step_pc")
            .map(J::py_str)
            .unwrap_or_else(|| "None".to_string());
        add(&format!(
            "| {} | `{}` | `{}` | `{}` | `{}` | `{step}` | `{}` |",
            j_get_i64(row, "index").unwrap_or(0),
            short_digest(j_get_str(row, "object_sha256")),
            short_digest(j_get_str(row, "answer_sha256")),
            j_get_str(row, "failing_tactic").unwrap_or("None"),
            j_get_str(row, "obligation").unwrap_or("None"),
            short_digest(j_get_str(row, "transcript_sha256"))
        ));
    }
    add("");

    add("## Classification evidence");
    add("");
    add("All 25 failures reach the last pre-completion marker `NESTED_PRODUCT_BRIDGE` and then fail before the first exit-close marker `TT_START`. The exception payload is `dest_eq` (13) or `hd` (12); both are functions called by the exit-close arithmetic (`total_tac`) in the frozen `sealed.ml`. The first non-CPU-line divergence from the paired successful transcript is at that same boundary in every case. Therefore the earliest divergent obligation is `Exit` for all 25 rows.");
    add("");
    add("The extractor is fail-closed: a transcript whose first unreached marker is not an exit-close marker, or whose exception payload is not an exit-close function, is recorded as `Unclassified` with its raw exception line. No obligation is inferred from the row index.");
    add("");
    add("## Boundary");
    add("");
    add(j_get_str(document, "boundary").unwrap_or(""));
    add("");
    add("These are development inputs: they describe how the recorded seed-5332 proofs failed, not a new held-out measurement. The 25 rows remain `refused`/`tactic-failed` in the frozen manifest; this document does not change their status.");
    add("");
    add("## Reproduction");
    add("");
    add("```");
    add("python3 research/experiments/xcii533/residuals.py --write");
    add("python3 research/experiments/xcii533/test_residuals.py");
    add("```");
    add("");
    lines.join("\n")
}

pub fn render_json(document: &J) -> String {
    format!("{}\n", document.dumps_pretty(2, true, true))
}

pub fn write_outputs(document: &J, repo: &Path) -> Result<(), String> {
    let json_path = repo.join(DEFAULT_JSON_REL);
    let md_path = repo.join(DEFAULT_MD_REL);
    if let Some(parent) = json_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&json_path, render_json(document))
        .map_err(|error| format!("cannot write {}: {error}", json_path.display()))?;
    fs::write(&md_path, render_markdown(document))
        .map_err(|error| format!("cannot write {}: {error}", md_path.display()))
}

pub fn check_outputs(document: &J, repo: &Path) -> usize {
    let json_path = repo.join(DEFAULT_JSON_REL);
    let md_path = repo.join(DEFAULT_MD_REL);
    let expected_json = render_json(document);
    let expected_md = render_markdown(document);
    let mut problems = 0usize;
    let json_ok = fs::read_to_string(&json_path)
        .map(|text| text == expected_json)
        .unwrap_or(false);
    if !json_ok {
        eprintln!("stale: {DEFAULT_JSON_REL}");
        problems += 1;
    }
    let md_ok = fs::read_to_string(&md_path)
        .map(|text| text == expected_md)
        .unwrap_or(false);
    if !md_ok {
        eprintln!("stale: {DEFAULT_MD_REL}");
        problems += 1;
    }
    problems
}

pub fn run_cli(args: &[String], repo: &Path) -> i32 {
    if args.len() != 1 || (args[0] != "--write" && args[0] != "--check") {
        eprintln!("usage: residuals.py --write | --check");
        return 2;
    }
    let document = match build_document(repo) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("{error}");
            return 1;
        }
    };
    if args[0] == "--write" {
        if let Err(error) = write_outputs(&document, repo) {
            eprintln!("{error}");
            return 1;
        }
        let summary = document.get("summary").cloned().unwrap_or(J::Null);
        let payload = J::obj(vec![
            (
                "failures",
                J::uint(
                    document
                        .get("failures")
                        .and_then(J::as_arr)
                        .map(|a| a.len())
                        .unwrap_or(0) as u64,
                ),
            ),
            (
                "by_obligation",
                summary.get("by_obligation").cloned().unwrap_or(J::Null),
            ),
            (
                "by_failing_tactic",
                summary.get("by_failing_tactic").cloned().unwrap_or(J::Null),
            ),
        ]);
        println!("{}", payload.dumps_default(true));
        0
    } else if check_outputs(&document, repo) > 0 {
        1
    } else {
        0
    }
}
