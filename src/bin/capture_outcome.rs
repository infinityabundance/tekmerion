//! XCII.163 / T11.30.1, T11.30.2 — a strict, typed adjudicator for capture logs.
//!
//! `tools/capture_emitted.sh` used to read the HOL exit status and then report a
//! residual count anyway, and it printed tactic exceptions without letting them
//! affect the measurement.  This binary replaces that policy with a typed
//! outcome that fails closed:
//!
//! ```text
//! Closed(CheckedTheoremId)
//! Residual(snapshot)
//! TacticFailed(reason)
//! ProcessFailed(reason)
//! Unobservable(reason)
//! ```
//!
//! The entailment rules are enforced here, not in the shell:
//!
//! * a non-zero capture exit is [`Outcome::ProcessFailed`]; it can never be a
//!   residual or a close;
//! * a tactic exception in the log is [`Outcome::TacticFailed`]; like a process
//!   failure it is never countable;
//! * an empty-goal print (`===CLOSED===`, `No subgoals`, or an empty residual
//!   block) is [`Outcome::Residual`] with zero goals, **not** a close — a close
//!   additionally needs a structured `===VERDICT=== status=checked theorem=…`
//!   line *and* a successful `adjudicate` run;
//! * a checked verdict without an admitted adjudication is
//!   [`Outcome::Unobservable`], never `Closed`;
//! * text that cannot be read as a goal stack is `Unobservable`, never zero.
//!
//! The process exit status is `0` only for [`Outcome::Closed`]; every other
//! outcome exits non-zero.  The shell wrapper therefore cannot accidentally
//! return success for a failed or unreadable capture.
//!
//! # Residual exactness (T11.31.1)
//!
//! The only goal count that is read is the one inside the unique final
//! `===RESIDUAL=== … ===END===` block.  An earlier `N subgoals` line elsewhere in
//! the transcript cannot win.  A missing, duplicated, unterminated or
//! self-contradictory residual record is `Unobservable` — the classifier never
//! guesses a count.  A theorem name in an adjudicator verdict must equal the
//! `theorem=T` field exactly; substring matches are not admission.
//!
//! # Two identities (T11.31.2, T11.31.3)
//!
//! Every record carries two digests:
//!
//! ```text
//! P = ProblemContextId = H(binary, specification, logical environment, kernel)
//! A = AttemptId        = H(P, candidate, execution environment)
//! ```
//!
//! `P` is stable across refinement attempts of the same problem (only the
//! candidate changes), so residual comparison across attempts is scoped by `P`.
//! `A` additionally binds the candidate and the execution environment (the
//! compiler, the Rust emitter executable and the linked native objects).  The
//! logical environment is hashed in **load order**; OCaml declaration order can
//! change meaning, so its hashes are never sorted.
//!
//! The encoding is canonical and unambiguous:
//!
//! ```text
//! domain  = "tekmerion.capture.problem.v1" / "tekmerion.capture.attempt.v1"
//! for each component in the fixed order above:
//!     u64be(label.len) || label || u64be(bytes.len) || bytes
//! ```
//!
//! Length prefixes on both the label and the bytes make the encoding injective:
//! moving a byte from one component to another, or between a label and its
//! payload, changes the digest.  A record that omits either identity is a usage
//! error, so no residual can be emitted without the whole context bound.
//!
//! # Usage
//!
//! ```text
//! capture_outcome classify --transcript <file> --exit-code <n> \
//!     --problem <hex> --attempt <hex> \
//!     [--adjudicate-exit <n>] [--adjudicator-log <file>]
//!
//! capture_outcome context-key --binary <f> --specification <f> \
//!     --candidate <f> --library <f> --kernel <f> --execution <f>
//! ```
//!
//! `context-key` prints `P=<hex>` and `A=<hex>`.

use std::fs;
use std::process::ExitCode;

use sha2::{Digest, Sha256};

const VERDICT_MARKER: &str = "===VERDICT===";
const EXCEPTION_MARKER: &str = "===TACTIC EXCEPTION===";
const RESIDUAL_MARKER: &str = "===RESIDUAL===";
const CLOSED_MARKER: &str = "===CLOSED===";
const END_MARKER: &str = "===END===";

const PROBLEM_DOMAIN: &[u8] = b"tekmerion.capture.problem.v1";
const ATTEMPT_DOMAIN: &[u8] = b"tekmerion.capture.attempt.v1";

/// The typed outcome.  Each variant is a different assertion about the capture;
/// the distinctions are what make a residual count admissible or not.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    /// A structured checked verdict *and* an admitted adjudication.
    Closed { theorem: String },
    /// A readable goal stack.  `subgoals` may be zero for an unadjudicated
    /// empty-goal print; that is still not a close.
    Residual {
        subgoals: usize,
        snapshot_sha256: String,
        snapshot_bytes: usize,
    },
    /// The tactic raised inside the capture.
    TacticFailed { reason: String },
    /// The capture process did not exit zero.
    ProcessFailed { reason: String },
    /// The log could not be interpreted as a residual or a close.
    Unobservable { reason: String },
}

impl Outcome {
    fn tag(&self) -> &'static str {
        match self {
            Outcome::Closed { .. } => "Closed",
            Outcome::Residual { .. } => "Residual",
            Outcome::TacticFailed { .. } => "TacticFailed",
            Outcome::ProcessFailed { .. } => "ProcessFailed",
            Outcome::Unobservable { .. } => "Unobservable",
        }
    }

    fn exit_code(&self) -> u8 {
        match self {
            Outcome::Closed { .. } => 0,
            Outcome::Residual { .. } => 20,
            Outcome::TacticFailed { .. } => 21,
            Outcome::ProcessFailed { .. } => 22,
            Outcome::Unobservable { .. } => 23,
        }
    }

    fn json(&self, problem: &str, attempt: &str) -> String {
        let mut fields = vec![
            format!("\"outcome\":\"{}\"", self.tag()),
            format!("\"problem\":\"{}\"", json_escape(problem)),
            format!("\"attempt\":\"{}\"", json_escape(attempt)),
        ];
        match self {
            Outcome::Closed { theorem } => {
                fields.push(format!("\"theorem\":\"{}\"", json_escape(theorem)));
                fields.push("\"adjudicated\":true".to_string());
            }
            Outcome::Residual {
                subgoals,
                snapshot_sha256,
                snapshot_bytes,
            } => {
                fields.push(format!("\"subgoals\":{subgoals}"));
                fields.push(format!("\"snapshot_sha256\":\"{snapshot_sha256}\""));
                fields.push(format!("\"snapshot_bytes\":{snapshot_bytes}"));
                fields.push("\"verified_close\":false".to_string());
            }
            Outcome::TacticFailed { reason }
            | Outcome::ProcessFailed { reason }
            | Outcome::Unobservable { reason } => {
                fields.push(format!("\"reason\":\"{}\"", json_escape(reason)));
            }
        }
        format!("{{{}}}", fields.join(","))
    }
}

/// A structured checked verdict: `Checked(theorem)` or a malformed verdict with
/// no theorem identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Verdict {
    Absent,
    Checked(String),
    Malformed,
}

fn structured_verdict(transcript: &str) -> Verdict {
    for line in transcript.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(VERDICT_MARKER) else {
            continue;
        };
        let mut checked = false;
        let mut theorem = None;
        for field in rest.split_whitespace() {
            if field == "status=checked" {
                checked = true;
            } else if let Some(name) = field.strip_prefix("theorem=") {
                if !name.is_empty() {
                    theorem = Some(name.to_string());
                }
            }
        }
        if checked {
            return match theorem {
                Some(name) => Verdict::Checked(name),
                None => Verdict::Malformed,
            };
        }
    }
    Verdict::Absent
}

/// The adjudicator admits only a `CheckedVerdict` line naming exactly the same
/// theorem and no `Rejection`.  The theorem field is compared as a whole
/// whitespace-separated field, so `theorem=T_EXTRA` never admits `T`.  The
/// adjudicator's own exit status is checked by the caller; this is the log half
/// of the requirement (T11.30.1).
fn adjudicator_admitted(log: &str, theorem: &str) -> bool {
    if log.contains("Rejection") {
        return false;
    }
    let target = format!("theorem={theorem}");
    log.lines().any(|line| {
        let mut fields = line.split_whitespace();
        fields.next() == Some("CheckedVerdict") && fields.any(|field| field == target.as_str())
    })
}

/// A residual record that cannot be read uniquely.  These are typed rejections:
/// the classifier never falls back to a guess or to an earlier line.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ResidualError {
    /// There is no `===RESIDUAL===` marker at all.
    Missing,
    /// More than one residual block (or more than one terminator).
    Duplicate,
    /// The block is not closed by `===END===`.
    Unterminated,
    /// The block carries conflicting goal-count records.
    AmbiguousCount(String),
}

impl ResidualError {
    fn reason(&self) -> String {
        match self {
            ResidualError::Missing => "capture has no ===RESIDUAL=== block".to_string(),
            ResidualError::Duplicate => {
                "capture has more than one ===RESIDUAL=== or ===END=== record".to_string()
            }
            ResidualError::Unterminated => {
                "the ===RESIDUAL=== block is not terminated by ===END===".to_string()
            }
            ResidualError::AmbiguousCount(detail) => {
                format!("the residual block carries contradictory goal-count records: {detail}")
            }
        }
    }
}

/// The unique final `===RESIDUAL=== … ===END===` block, without its markers.
/// Missing, duplicated and unterminated records are typed errors (T11.31.1).
fn residual_block(transcript: &str) -> Result<&str, ResidualError> {
    let mut starts = transcript.match_indices(RESIDUAL_MARKER);
    let Some((start, _)) = starts.next() else {
        return Err(ResidualError::Missing);
    };
    if starts.next().is_some() {
        return Err(ResidualError::Duplicate);
    }
    let rest = &transcript[start + RESIDUAL_MARKER.len()..];
    let mut ends = rest.match_indices(END_MARKER);
    let Some((end, _)) = ends.next() else {
        return Err(ResidualError::Unterminated);
    };
    if ends.next().is_some() {
        return Err(ResidualError::Duplicate);
    }
    Ok(&rest[..end])
}

/// Parse one `N subgoal[s] [(N total)]` line.  `Ok(None)` means the line is not
/// a goal-count record; `Err` means it is one but contradicts itself.
fn parse_goal_count_line(line: &str) -> Result<Option<usize>, String> {
    let digits_len = line.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits_len == 0 {
        return Ok(None);
    }
    let Ok(count) = line[..digits_len].parse::<usize>() else {
        return Ok(None);
    };
    let Some(rest) = line[digits_len..].strip_prefix(" subgoal") else {
        return Ok(None);
    };
    // `subgoals` is the plural spelling; `subgoal` is the singular.
    let rest = rest.strip_prefix('s').unwrap_or(rest).trim_end();
    if rest.is_empty() {
        return Ok(Some(count));
    }
    let Some(rest) = rest.strip_prefix(" (") else {
        return Ok(None);
    };
    let Some(total) = rest.strip_suffix(" total)") else {
        return Ok(None);
    };
    let Ok(total) = total.parse::<usize>() else {
        return Ok(None);
    };
    if total != count {
        return Err(format!(
            "the printed count {count} contradicts the printed total {total}"
        ));
    }
    Ok(Some(count))
}

/// The goal count printed *inside the residual block only* (T11.31.1).  An
/// earlier `N subgoals` line in the transcript cannot win, and more than one
/// count record in the block is a contradiction, not a choice.
fn printed_subgoal_count(block: &str) -> Result<Option<usize>, ResidualError> {
    let mut found = None;
    for line in block.lines() {
        let count = parse_goal_count_line(line.trim()).map_err(ResidualError::AmbiguousCount)?;
        let Some(count) = count else {
            continue;
        };
        if let Some(previous) = found {
            return Err(ResidualError::AmbiguousCount(format!(
                "more than one goal-count line ({previous} then {count})"
            )));
        }
        found = Some(count);
    }
    Ok(found)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn is_valid_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit())
}

/// Classify a capture transcript.  `exit_code` is the capture process status,
/// `adjudicate` is the optional `(exit, log)` pair from an independent
/// adjudicator run.
fn classify(transcript: &str, exit_code: i32, adjudicate: Option<(i32, &str)>) -> Outcome {
    // 1. A non-zero process exit is the strongest fact and is never a residual.
    if exit_code != 0 {
        return Outcome::ProcessFailed {
            reason: format!("capture exited {exit_code}"),
        };
    }
    // 2. A tactic exception disqualifies any measurement.
    if transcript.contains(EXCEPTION_MARKER) {
        return Outcome::TacticFailed {
            reason: exception_reason(transcript),
        };
    }

    let verdict = structured_verdict(transcript);
    // Read the residual record exactly once.  Missing, duplicate, unterminated
    // and contradictory records are typed rejections, never guesses (T11.31.1).
    let block = match residual_block(transcript) {
        Ok(block) => block,
        Err(error) => {
            return Outcome::Unobservable {
                reason: error.reason(),
            }
        }
    };
    let subgoals = match printed_subgoal_count(block) {
        Ok(count) => count,
        Err(error) => {
            return Outcome::Unobservable {
                reason: error.reason(),
            }
        }
    };
    let empty_print =
        block.trim().is_empty() || block.contains(CLOSED_MARKER) || block.contains("No subgoals");
    let has_goals = match subgoals {
        Some(count) => count > 0,
        None => !empty_print,
    };

    match verdict {
        Verdict::Checked(theorem) => {
            if has_goals {
                // A claimed close alongside a live goal stack is contradictory.
                return Outcome::Unobservable {
                    reason: "checked verdict contradicts a non-empty residual block".to_string(),
                };
            }
            match adjudicate {
                Some((0, log)) if adjudicator_admitted(log, &theorem) => {
                    Outcome::Closed { theorem }
                }
                Some((code, _)) if code != 0 => Outcome::Unobservable {
                    reason: format!("checked verdict was not admitted: adjudicator exited {code}"),
                },
                Some((_, _)) => Outcome::Unobservable {
                    reason: "checked verdict was not admitted by the adjudicator".to_string(),
                },
                None => Outcome::Unobservable {
                    reason: "closed capture claim was not adjudicated".to_string(),
                },
            }
        }
        Verdict::Malformed => Outcome::Unobservable {
            reason: "===VERDICT=== line has no checked theorem identifier".to_string(),
        },
        Verdict::Absent => residual_outcome(block, subgoals),
    }
}

fn residual_outcome(block: &str, subgoals: Option<usize>) -> Outcome {
    // An empty-goal print is a residual with zero goals, not an acceptance.
    let empty_print =
        block.trim().is_empty() || block.contains(CLOSED_MARKER) || block.contains("No subgoals");
    let count = match subgoals {
        Some(n) => n,
        None if empty_print => 0,
        None => {
            return Outcome::Unobservable {
                reason: "the residual block is not an empty print and carries no goal count"
                    .to_string(),
            }
        }
    };
    // A non-empty block with an explicit zero count is contradictory, and so is
    // a positive count printed alongside an empty-goal marker.
    if count == 0 && !empty_print {
        return Outcome::Unobservable {
            reason: "the residual block reports zero goals but is not an empty print".to_string(),
        };
    }
    if count > 0 && empty_print {
        return Outcome::Unobservable {
            reason: "the residual block reports goals alongside an empty-goal print".to_string(),
        };
    }
    Outcome::Residual {
        subgoals: count,
        snapshot_sha256: sha256_hex(block.as_bytes()),
        snapshot_bytes: block.len(),
    }
}

fn exception_reason(transcript: &str) -> String {
    let Some(at) = transcript.find(EXCEPTION_MARKER) else {
        return "tactic exception".to_string();
    };
    let rest = transcript[at + EXCEPTION_MARKER.len()..].trim_start();
    let line = rest.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        "tactic exception (no detail)".to_string()
    } else {
        line.to_string()
    }
}

fn hash_component(hasher: &mut Sha256, label: &str, bytes: &[u8]) {
    hasher.update((label.len() as u64).to_be_bytes());
    hasher.update(label.as_bytes());
    hasher.update((bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
}

/// `P = H(binary, specification, logical environment, kernel)`.  Stable across
/// refinement attempts: only the candidate and the execution environment change.
fn problem_context_id(
    binary: &[u8],
    specification: &[u8],
    logical_environment: &[u8],
    kernel: &[u8],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update((PROBLEM_DOMAIN.len() as u64).to_be_bytes());
    hasher.update(PROBLEM_DOMAIN);
    hash_component(&mut hasher, "binary", binary);
    hash_component(&mut hasher, "specification", specification);
    hash_component(&mut hasher, "logical_environment", logical_environment);
    hash_component(&mut hasher, "kernel", kernel);
    hex(&hasher.finalize())
}

/// `A = H(P, candidate, execution environment)`.  Binds the problem identity so
/// an attempt cannot be transplanted to another problem.
fn attempt_id(problem: &str, candidate: &[u8], execution_environment: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update((ATTEMPT_DOMAIN.len() as u64).to_be_bytes());
    hasher.update(ATTEMPT_DOMAIN);
    hash_component(&mut hasher, "problem", problem.as_bytes());
    hash_component(&mut hasher, "candidate", candidate);
    hash_component(&mut hasher, "execution_environment", execution_environment);
    hex(&hasher.finalize())
}

fn usage() -> &'static str {
    "usage:\n\
     \x20 capture_outcome classify --transcript <file> --exit-code <n> \\\n\
     \x20     --problem <hex> --attempt <hex> \\\n\
     \x20     [--adjudicate-exit <n>] [--adjudicator-log <file>]\n\
     \x20 capture_outcome context-key --binary <f> --specification <f> \\\n\
     \x20     --candidate <f> --library <f> --kernel <f> --execution <f>"
}

fn run(args: &[String]) -> Result<u8, String> {
    let mode = args.first().map(String::as_str).unwrap_or("classify");
    match mode {
        "-h" | "--help" | "help" => {
            println!("{}", usage());
            Ok(0)
        }
        "context-key" => run_context_key(&args[1..]),
        "classify" => run_classify(&args[1..]),
        other => Err(format!("unknown mode {other:?}")),
    }
}

fn run_context_key(args: &[String]) -> Result<u8, String> {
    let mut values: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        i += 1;
        let value = args.get(i).ok_or_else(|| format!("{flag} needs a value"))?;
        i += 1;
        values.insert(flag.to_string(), value.clone());
    }
    // Six input components: four belong to the problem identity and two to the
    // attempt identity.  A missing component is a usage error: each identity is
    // only meaningful over its whole context.
    let order = [
        "binary",
        "specification",
        "candidate",
        "library",
        "kernel",
        "execution",
    ];
    let mut components: std::collections::BTreeMap<&str, Vec<u8>> =
        std::collections::BTreeMap::new();
    for name in order {
        let flag = format!("--{name}");
        let path = values
            .remove(&flag)
            .ok_or_else(|| format!("{flag} is required for the context key"))?;
        let bytes = fs::read(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
        components.insert(name, bytes);
    }
    if let Some(extra) = values.keys().next() {
        return Err(format!("unrecognised argument {extra:?}"));
    }
    let component =
        |name: &str| -> &[u8] { components.get(name).map(Vec::as_slice).unwrap_or_default() };
    // The logical environment (`library`) is hashed in the order the caller
    // supplies it.  The caller records lemma hashes in load order and never
    // sorts them (T11.31.3).
    let problem = problem_context_id(
        component("binary"),
        component("specification"),
        component("library"),
        component("kernel"),
    );
    let attempt = attempt_id(&problem, component("candidate"), component("execution"));
    println!("P={problem}");
    println!("A={attempt}");
    Ok(0)
}

fn run_classify(args: &[String]) -> Result<u8, String> {
    let mut transcript_path = None;
    let mut exit_code = None;
    let mut problem = None;
    let mut attempt = None;
    let mut adjudicate_exit = None;
    let mut adjudicator_log = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args.get(i + 1);
        let take = |value: Option<&String>| -> Result<String, String> {
            value
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--transcript" => transcript_path = Some(take(value)?),
            "--exit-code" => {
                let raw = take(value)?;
                exit_code = Some(
                    raw.parse()
                        .map_err(|_| format!("--exit-code {raw:?} is not an integer"))?,
                );
            }
            "--problem" => problem = Some(take(value)?),
            "--attempt" => attempt = Some(take(value)?),
            "--adjudicate-exit" => {
                let raw = take(value)?;
                adjudicate_exit = Some(
                    raw.parse()
                        .map_err(|_| format!("--adjudicate-exit {raw:?} is not an integer"))?,
                );
            }
            "--adjudicator-log" => adjudicator_log = Some(take(value)?),
            other => return Err(format!("unknown argument {other:?}")),
        }
        i += 2;
    }
    // `--exit-code` is mandatory: an omitted status must not look like zero.
    let exit_code = exit_code.ok_or_else(|| "--exit-code is required".to_string())?;
    // Both identities are mandatory: a record without the whole context bound is
    // invalid (T11.31.2).
    let problem = problem.ok_or_else(|| "--problem is required (the problem id P)".to_string())?;
    if !is_valid_digest(&problem) {
        return Err(format!(
            "--problem {problem:?} is not a 64-character hex digest"
        ));
    }
    let attempt = attempt.ok_or_else(|| "--attempt is required (the attempt id A)".to_string())?;
    if !is_valid_digest(&attempt) {
        return Err(format!(
            "--attempt {attempt:?} is not a 64-character hex digest"
        ));
    }
    let transcript = match transcript_path {
        Some(path) => fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?,
        None => return Err("--transcript is required".to_string()),
    };
    let log = match &adjudicator_log {
        Some(path) => {
            Some(fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?)
        }
        None => None,
    };
    let adjudicate = match (adjudicate_exit, log.as_deref()) {
        (Some(code), Some(log)) => Some((code, log)),
        (None, Some(_)) => return Err("--adjudicator-log needs --adjudicate-exit".to_string()),
        (Some(_), None) => return Err("--adjudicate-exit needs --adjudicator-log".to_string()),
        (None, None) => None,
    };
    let outcome = classify(&transcript, exit_code, adjudicate);
    println!("{}", outcome.json(&problem, &attempt));
    Ok(outcome.exit_code())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("capture_outcome: {message}");
            eprintln!("{}", usage());
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBLEM: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    const ATTEMPT: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    fn identities(
        binary: &[u8],
        specification: &[u8],
        candidate: &[u8],
        library: &[u8],
        kernel: &[u8],
        execution: &[u8],
    ) -> (String, String) {
        let problem = problem_context_id(binary, specification, library, kernel);
        let attempt = attempt_id(&problem, candidate, execution);
        (problem, attempt)
    }

    #[test]
    fn a_nonzero_exit_is_process_failed_even_with_a_residual() {
        let transcript = "===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        let outcome = classify(transcript, 1, None);
        assert!(matches!(outcome, Outcome::ProcessFailed { .. }));
        assert_eq!(outcome.exit_code(), 22);
    }

    #[test]
    fn a_tactic_exception_is_tactic_failed() {
        let transcript =
            "===TACTIC EXCEPTION===\nFailure(\"boom\")\n===RESIDUAL===\n1 subgoal\n===END===\n";
        let outcome = classify(transcript, 0, None);
        assert!(matches!(outcome, Outcome::TacticFailed { .. }));
    }

    #[test]
    fn an_empty_goal_print_is_a_zero_residual_not_a_close() {
        let transcript = "===RESIDUAL===\n===CLOSED===\n===END===\n";
        let outcome = classify(transcript, 0, None);
        match outcome {
            Outcome::Residual { subgoals, .. } => assert_eq!(subgoals, 0),
            other => panic!("expected Residual, got {other:?}"),
        }
    }

    #[test]
    fn a_checked_verdict_needs_an_admitted_adjudication() {
        let transcript =
            "===RESIDUAL===\n===CLOSED===\n===VERDICT=== status=checked theorem=T\n===END===\n";
        assert!(matches!(
            classify(transcript, 0, None),
            Outcome::Unobservable { .. }
        ));
        assert!(matches!(
            classify(transcript, 0, Some((1, "Rejection: bad"))),
            Outcome::Unobservable { .. }
        ));
        let admitted = classify(transcript, 0, Some((0, "CheckedVerdict theorem=T hyp=0")));
        assert!(matches!(admitted, Outcome::Closed { .. }));
        assert_eq!(admitted.exit_code(), 0);
    }

    #[test]
    fn an_earlier_goal_count_is_not_reported() {
        // The first `5 subgoals` is outside the residual block; only the final
        // block's `1 subgoal` may be reported (T11.31.1).
        let transcript = "5 subgoals (5 total)\n\
                         0 [`earlier output`]\n\
                         ===RESIDUAL===\n\
                         1 subgoal (1 total)\n\
                         0 [`final goal`]\n\
                         ===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Residual { subgoals, .. } => assert_eq!(subgoals, 1),
            other => panic!("expected Residual(1), got {other:?}"),
        }
    }

    #[test]
    fn a_duplicate_residual_block_is_rejected() {
        let transcript = "===RESIDUAL===\n1 subgoal (1 total)\n===END===\n\
                         ===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Unobservable { reason } => {
                assert!(reason.contains("more than one"), "reason={reason}")
            }
            other => panic!("expected Unobservable, got {other:?}"),
        }
    }

    #[test]
    fn a_contradictory_goal_count_is_rejected() {
        let transcript = "===RESIDUAL===\n1 subgoal (1 total)\n2 subgoals (2 total)\n===END===\n";
        match classify(transcript, 0, None) {
            Outcome::Unobservable { reason } => {
                assert!(reason.contains("contradictory"), "reason={reason}")
            }
            other => panic!("expected Unobservable, got {other:?}"),
        }
    }

    #[test]
    fn a_theorem_name_must_match_exactly() {
        let transcript =
            "===RESIDUAL===\n===CLOSED===\n===VERDICT=== status=checked theorem=T\n===END===\n";
        // A superstring must not be admitted by substring matching.
        assert!(matches!(
            classify(
                transcript,
                0,
                Some((0, "CheckedVerdict theorem=T_EXTRA hyp=0"))
            ),
            Outcome::Unobservable { .. }
        ));
        assert!(matches!(
            classify(transcript, 0, Some((0, "CheckedVerdict theorem=XT hyp=0"))),
            Outcome::Unobservable { .. }
        ));
        // The exact field still admits.
        assert!(matches!(
            classify(transcript, 0, Some((0, "CheckedVerdict theorem=T hyp=0"))),
            Outcome::Closed { .. }
        ));
    }

    #[test]
    fn every_residual_record_carries_both_identities() {
        let transcript = "===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        let json = classify(transcript, 0, None).json(PROBLEM, ATTEMPT);
        assert!(json.contains(&format!("\"problem\":\"{PROBLEM}\"")));
        assert!(json.contains(&format!("\"attempt\":\"{ATTEMPT}\"")));
    }

    #[test]
    fn changing_the_candidate_changes_the_attempt_but_not_the_problem() {
        let base = identities(b"bin", b"spec", b"cand", b"lib", b"kernel", b"exec");
        let refined = identities(b"bin", b"spec", b"cand2", b"lib", b"kernel", b"exec");
        assert_eq!(
            base.0, refined.0,
            "P must be stable across refinement attempts"
        );
        assert_ne!(base.1, refined.1, "changing the candidate must change A");

        let other_binary = identities(b"bin2", b"spec", b"cand", b"lib", b"kernel", b"exec");
        assert_ne!(base.0, other_binary.0, "changing the binary must change P");
        assert_ne!(
            base.1, other_binary.1,
            "changing the binary must change A as well"
        );
    }

    #[test]
    fn reordering_two_lemma_files_changes_the_key() {
        // The logical environment is hashed in load order, never sorted.
        let ordered = identities(
            b"bin",
            b"spec",
            b"cand",
            b"lemma_a\nlemma_b\n",
            b"kernel",
            b"exec",
        );
        let reordered = identities(
            b"bin",
            b"spec",
            b"cand",
            b"lemma_b\nlemma_a\n",
            b"kernel",
            b"exec",
        );
        assert_ne!(
            ordered.0, reordered.0,
            "reordering lemma files must change P"
        );
        assert_ne!(
            ordered.1, reordered.1,
            "reordering lemma files must change A through P"
        );
    }

    #[test]
    fn the_identity_encoding_is_length_prefixed_and_order_fixed() {
        let a = problem_context_id(b"ab", b"spec", b"lib", b"kernel");
        let b = problem_context_id(b"a", b"spec", b"lib", b"kernel");
        assert_ne!(a, b);
        // Moving a byte between components changes the identity.
        let split_a = problem_context_id(b"a", b"b", b"lib", b"kernel");
        let split_b = problem_context_id(b"ab", b"", b"lib", b"kernel");
        assert_ne!(split_a, split_b);
        // The attempt binds the problem identity, so a different P changes A.
        let attempt_a = attempt_id(&a, b"cand", b"exec");
        let attempt_b = attempt_id(&b, b"cand", b"exec");
        assert_ne!(attempt_a, attempt_b);
    }
}
