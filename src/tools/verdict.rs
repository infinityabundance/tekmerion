//! Strict adjudication for the claim-bearing path (TODO T7.24).
//!
//! The residual loop used to accept the diagnostic string `No subgoals` as a
//! fallback and did not require the capture process to terminate successfully.
//! That is a prose path into a claim.  This module removes it: a proof is
//! accepted only when the capture process exited successfully **and** printed an
//! explicit, machine-readable verdict that names the theorem.
//!
//! The types make the separation structural, not conventional:
//!
//! * [`CheckedVerdict`] has a private field and no public constructor.  The only
//!   way to obtain one is [`adjudicate`].
//! * [`Diagnostic`] is a different type.  There is no `From<Diagnostic>` for
//!   [`CheckedVerdict`], so a diagnostic cannot be used where a verdict is
//!   required, even by mistake.
//!
//! ```compile_fail
//! use tekmerion::tools::verdict::{CheckedVerdict, Diagnostic};
//! let d = Diagnostic { text: "No subgoals".to_string() };
//! let v: CheckedVerdict = d; // a diagnostic is not a verdict
//! ```
//!
//! The explicit verdict line the capture driver prints is
//!
//! ```text
//! ===VERDICT=== status=checked theorem=<name>
//! ```
//!
//! printed only from the branch where the kernel's top goal stack has no
//! remaining subgoals and no tactic exception was raised.

/// The prefix of the explicit machine-readable verdict line.
pub const VERDICT_MARKER: &str = "===VERDICT===";

/// The marker the capture driver prints when the tactic raised.  Its presence
/// is always a rejection, whatever else the transcript contains.
pub const EXCEPTION_MARKER: &str = "===TACTIC EXCEPTION===";

/// A checked theorem.  The field is private and there is no public constructor:
/// [`adjudicate`] is the only producer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckedVerdict {
    theorem: String,
}

impl CheckedVerdict {
    /// The theorem identity the kernel's verdict named.
    pub fn theorem(&self) -> &str {
        &self.theorem
    }
}

/// A diagnostic string.  This is deliberately **not** a verdict and there is no
/// conversion into one; the type-level separation prevents a diagnostic from
/// being carried into acceptance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// The diagnostic text, kept for the receipt.
    pub text: String,
}

impl Diagnostic {
    /// Wrap a diagnostic string.
    pub fn new(text: impl Into<String>) -> Diagnostic {
        Diagnostic { text: text.into() }
    }
}

/// Why an attempt was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    /// The capture process did not exit successfully.
    ProcessFailed {
        /// The exit code, when the process produced one.
        code: Option<i32>,
    },
    /// The transcript recorded a tactic exception.  Never accepted, even if the
    /// goal stack happened to be empty afterwards.
    TacticException {
        /// The diagnostic detail.
        detail: Diagnostic,
    },
    /// The process exited successfully but printed no explicit verdict.
    MissingVerdict {
        /// The diagnostic detail (what was seen instead).
        detail: Diagnostic,
    },
    /// An explicit verdict line was present but malformed or not `checked`.
    MalformedVerdict {
        /// The diagnostic detail.
        detail: Diagnostic,
    },
}

/// Parse the explicit verdict line out of a transcript.
///
/// Returns `Ok(theorem)` only for a line carrying `status=checked` and a
/// non-empty `theorem=`.  Returns `Err(detail)` for a malformed verdict line.
/// Returns `Ok(None)` when no verdict line is present at all.
fn explicit_verdict(transcript: &str) -> Result<Option<String>, String> {
    for line in transcript.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix(VERDICT_MARKER) else {
            continue;
        };
        let mut status = None;
        let mut theorem = None;
        for field in rest.split_whitespace() {
            if let Some(value) = field.strip_prefix("status=") {
                status = Some(value.to_string());
            } else if let Some(value) = field.strip_prefix("theorem=") {
                theorem = Some(value.to_string());
            }
        }
        match status.as_deref() {
            Some("checked") => match theorem {
                Some(t) if !t.is_empty() => return Ok(Some(t)),
                _ => return Err("verdict line has no theorem identity".to_string()),
            },
            Some(other) => return Err(format!("verdict status {other:?} is not `checked`")),
            None => return Err("verdict line has no status field".to_string()),
        }
    }
    Ok(None)
}

/// Adjudicate one kernel attempt.
///
/// Acceptance requires all of:
///
/// 1. the capture process exited successfully (`exit_success`),
/// 2. the transcript does not record a tactic exception, and
/// 3. an explicit `===VERDICT=== status=checked theorem=<name>` line.
///
/// Prose is never consulted: `No subgoals`, `===CLOSED===` and any other string
/// are diagnostics only and cannot produce a [`CheckedVerdict`].
pub fn adjudicate(
    exit_code: Option<i32>,
    exit_success: bool,
    transcript: &str,
) -> Result<CheckedVerdict, Rejection> {
    if !exit_success {
        return Err(Rejection::ProcessFailed { code: exit_code });
    }
    if transcript.contains(EXCEPTION_MARKER) {
        return Err(Rejection::TacticException {
            detail: Diagnostic::new("the capture recorded a tactic exception"),
        });
    }
    match explicit_verdict(transcript) {
        Ok(Some(theorem)) => Ok(CheckedVerdict { theorem }),
        Ok(None) => Err(Rejection::MissingVerdict {
            detail: Diagnostic::new(
                "the process exited successfully but printed no explicit verdict",
            ),
        }),
        Err(reason) => Err(Rejection::MalformedVerdict {
            detail: Diagnostic::new(reason),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_only_with_nonzero_exit_is_rejected() {
        let transcript = "===CLOSED===\nNo subgoals!";
        let r = adjudicate(Some(1), false, transcript);
        assert!(matches!(r, Err(Rejection::ProcessFailed { code: Some(1) })));
    }

    #[test]
    fn prose_only_with_zero_exit_is_rejected() {
        let transcript = "===CLOSED===\nNo subgoals!";
        let r = adjudicate(Some(0), true, transcript);
        assert!(matches!(r, Err(Rejection::MissingVerdict { .. })));
    }

    #[test]
    fn a_tactic_exception_is_rejected_even_with_a_verdict() {
        let transcript = "===TACTIC EXCEPTION===\n===VERDICT=== status=checked theorem=T";
        let r = adjudicate(Some(0), true, transcript);
        assert!(matches!(r, Err(Rejection::TacticException { .. })));
    }

    #[test]
    fn zero_exit_with_an_explicit_verdict_is_accepted() {
        let transcript =
            "===CLOSED===\n===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT\n";
        let v = adjudicate(Some(0), true, transcript).expect("checked verdict");
        assert_eq!(v.theorem(), "BIGNUM_ADD_CORRECT");
    }

    #[test]
    fn a_malformed_verdict_is_rejected() {
        let transcript = "===VERDICT=== status=maybe theorem=T";
        let r = adjudicate(Some(0), true, transcript);
        assert!(matches!(r, Err(Rejection::MalformedVerdict { .. })));
        let transcript = "===VERDICT=== status=checked";
        let r = adjudicate(Some(0), true, transcript);
        assert!(matches!(r, Err(Rejection::MalformedVerdict { .. })));
    }

    #[test]
    fn diagnostic_and_verdict_are_different_types() {
        // The separation is enforced by the type system (no `From<Diagnostic>`
        // for `CheckedVerdict`, private field, no public constructor).  This
        // test names it so a future refactor that collapses the types fails
        // here as well as at the compile_fail doctest.
        assert_ne!(
            std::any::type_name::<Diagnostic>(),
            std::any::type_name::<CheckedVerdict>()
        );
        // A diagnostic can only ever be produced by the non-accepting arms.
        let rejection = adjudicate(Some(0), true, "No subgoals");
        match rejection {
            Err(Rejection::MissingVerdict { detail }) => {
                assert!(detail.text.contains("no explicit verdict"));
            }
            other => panic!("expected MissingVerdict, got {other:?}"),
        }
    }
}
