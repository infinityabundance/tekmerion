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
//! # Context key (T11.30.2)
//!
//! Every record carries `key`, the digest
//! `K = SHA256(binary, specification, candidate, library, kernel, compiler)`.
//! The encoding is canonical and unambiguous:
//!
//! ```text
//! domain  = "tekmerion.capture.context.v1" (length-prefixed)
//! for each component in the fixed order above:
//!     u64be(label.len) || label || u64be(bytes.len) || bytes
//! ```
//!
//! Length prefixes on both the label and the bytes make the encoding injective:
//! moving a byte from one component to another, or between a label and its
//! payload, changes the digest.  A record that omits `key` is a usage error, so
//! no residual can be emitted without its whole verification context bound.
//!
//! # Usage
//!
//! ```text
//! capture_outcome classify --transcript <file> --exit-code <n> --key <hex>
//!     [--adjudicate-exit <n>] [--adjudicator-log <file>]
//!
//! capture_outcome context-key --binary <f> --specification <f> \
//!     --candidate <f> --library <f> --kernel <f> --compiler <f>
//! ```
//!
//! `context-key` prints `K=<hex>`.

use std::fs;
use std::process::ExitCode;

use sha2::{Digest, Sha256};

const VERDICT_MARKER: &str = "===VERDICT===";
const EXCEPTION_MARKER: &str = "===TACTIC EXCEPTION===";
const RESIDUAL_MARKER: &str = "===RESIDUAL===";
const CLOSED_MARKER: &str = "===CLOSED===";
const END_MARKER: &str = "===END===";

const DOMAIN: &[u8] = b"tekmerion.capture.context.v1";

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

    fn json(&self, key: &str) -> String {
        let mut fields = vec![
            format!("\"outcome\":\"{}\"", self.tag()),
            format!("\"key\":\"{}\"", json_escape(key)),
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

/// The adjudicator admits only a `CheckedVerdict` line naming the same theorem
/// and no `Rejection`.  The adjudicator's own exit status is checked by the
/// caller; this is the log half of the requirement (T11.30.1).
fn adjudicator_admitted(log: &str, theorem: &str) -> bool {
    if log.contains("Rejection") {
        return false;
    }
    log.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("CheckedVerdict") && line.contains(&format!("theorem={theorem}"))
    })
}

/// The number of goals the kernel printed, if it printed one.
fn printed_subgoal_count(transcript: &str) -> Option<usize> {
    for line in transcript.lines() {
        let line = line.trim_start();
        let mut digits = String::new();
        for c in line.chars() {
            if c.is_ascii_digit() {
                digits.push(c);
            } else {
                break;
            }
        }
        if digits.is_empty() {
            continue;
        }
        let rest = &line[digits.len()..];
        if rest.starts_with(" subgoal") {
            return digits.parse().ok();
        }
    }
    None
}

fn residual_block(transcript: &str) -> Option<&str> {
    let start = transcript.find(RESIDUAL_MARKER)?;
    let rest = &transcript[start + RESIDUAL_MARKER.len()..];
    let end = rest.find(END_MARKER).unwrap_or(rest.len());
    Some(&rest[..end])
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

fn is_valid_key(key: &str) -> bool {
    key.len() == 64 && key.chars().all(|c| c.is_ascii_hexdigit())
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
    let subgoals = printed_subgoal_count(transcript);
    let block = residual_block(transcript);
    let has_goals = subgoals.map(|n| n > 0).unwrap_or_else(|| {
        block
            .map(|b| {
                !b.trim().is_empty() && !b.contains(CLOSED_MARKER) && !b.contains("No subgoals")
            })
            .unwrap_or(false)
    });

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

fn residual_outcome(block: Option<&str>, subgoals: Option<usize>) -> Outcome {
    let block = match block {
        Some(block) => block,
        None => {
            return Outcome::Unobservable {
                reason: "capture has no ===RESIDUAL=== block and no checked verdict".to_string(),
            }
        }
    };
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
    // A non-empty block with an explicit zero count is contradictory.
    if count == 0 && !empty_print {
        return Outcome::Unobservable {
            reason: "the residual block reports zero goals but is not an empty print".to_string(),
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

/// The canonical context key.  See the module docs for the encoding.
fn context_key(components: &[(&str, Vec<u8>)]) -> String {
    let mut hasher = Sha256::new();
    hasher.update((DOMAIN.len() as u64).to_be_bytes());
    hasher.update(DOMAIN);
    for (label, bytes) in components {
        hasher.update((label.len() as u64).to_be_bytes());
        hasher.update(label.as_bytes());
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update(bytes);
    }
    hex(&hasher.finalize())
}

fn usage() -> &'static str {
    "usage:\n\
     \x20 capture_outcome classify --transcript <file> --exit-code <n> --key <hex>\n\
     \x20     [--adjudicate-exit <n>] [--adjudicator-log <file>]\n\
     \x20 capture_outcome context-key --binary <f> --specification <f> \\\n\
     \x20     --candidate <f> --library <f> --kernel <f> --compiler <f>"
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
    // Fixed order, exactly six components.  A missing component is a usage
    // error: the key is only meaningful over the whole context.
    let order = [
        "binary",
        "specification",
        "candidate",
        "library",
        "kernel",
        "compiler",
    ];
    let mut components: Vec<(&str, Vec<u8>)> = Vec::with_capacity(order.len());
    for name in order {
        let flag = format!("--{name}");
        let path = values
            .remove(&flag)
            .ok_or_else(|| format!("{flag} is required for the context key"))?;
        let bytes = fs::read(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
        components.push((name, bytes));
    }
    if let Some(extra) = values.keys().next() {
        return Err(format!("unrecognised argument {extra:?}"));
    }
    println!("K={}", context_key(&components));
    Ok(0)
}

fn run_classify(args: &[String]) -> Result<u8, String> {
    let mut transcript_path = None;
    let mut exit_code = None;
    let mut key = None;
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
            "--key" => key = Some(take(value)?),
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
    // `--key` is mandatory: a residual record without the whole context bound is
    // invalid (T11.30.2).
    let key = key.ok_or_else(|| "--key is required (the context key K)".to_string())?;
    if !is_valid_key(&key) {
        return Err(format!("--key {key:?} is not a 64-character hex digest"));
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
    println!("{}", outcome.json(&key));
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

    const KEY: &str = "0000000000000000000000000000000000000000000000000000000000000000";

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
    fn every_residual_record_carries_the_key() {
        let transcript = "===RESIDUAL===\n2 subgoals (2 total)\n===END===\n";
        let json = classify(transcript, 0, None).json(KEY);
        assert!(json.contains(&format!("\"key\":\"{KEY}\"")));
    }

    #[test]
    fn the_key_is_length_prefixed_and_order_fixed() {
        let a = vec![("binary", b"ab".to_vec())];
        let b = vec![("binary", b"a".to_vec())];
        assert_ne!(context_key(&a), context_key(&b));
        // Moving a byte between components changes the key.
        let split_a = vec![("binary", b"a".to_vec()), ("specification", b"b".to_vec())];
        let split_b = vec![("binary", b"ab".to_vec()), ("specification", b"".to_vec())];
        assert_ne!(context_key(&split_a), context_key(&split_b));
        // Label length is part of the encoding.
        let long = vec![("binary ", b"ab".to_vec())];
        assert_ne!(context_key(&a), context_key(&long));
    }
}
