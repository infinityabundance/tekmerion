//! # Resource-bounded reference path (XI.F.6)
//!
//! This module *wraps* the already-trusted checker in [`crate::native::check`]. It
//! changes nothing about the trusted base: [`Certificate::parse`] and [`check`]
//! remain the only authorities on what a certificate means, and neither is
//! modified or bypassed here. What this module adds is a **classification** of the
//! checker's answer into the six mutually exclusive outcomes required by XI.F.6,
//! plus a declared structural budget that is measured before checking begins.
//!
//! ## The six outcomes
//!
//! | outcome | meaning | examples |
//! |---|---|---|
//! | [`Outcome::Accepted`] | [`check`] returned `Ok(Theorem)` | a valid fixture under a sufficient budget |
//! | [`Outcome::Invalid`] | the checker reached a definite refusal | grammar/parse errors, `RuleMismatch`, `CnfMismatch`, `BadDimacs`, `NotRup`, `NoEmptyClause`, `BadHint`, dangling/duplicate structure |
//! | [`Outcome::Unsupported`] | the input uses a construct deliberately outside the restricted trusted fragment, so no verdict about the claim is given | `LratError::RatUnsupported`, `Error::UnknownRule`, `Error::UnknownTermTag`, `Error::UnsupportedCertificateVersion` |
//! | [`Outcome::BudgetExhausted`] | the declared envelope was exceeded and no check (or an over-budget check) was performed | a certificate with more steps, blob bytes, or LRAT lines than the budget admits |
//! | [`Outcome::IntegrityFailure`] | content identity or blob accounting fails, indicating tampering or corruption rather than a failed derivation | `BlobDigestMismatch`, `BlobLengthMismatch`, `DuplicateBlob`, `BadPayloadHex` |
//! | [`Outcome::InternalFailure`] | the reference path panicked instead of returning | a caught panic in parsing or checking |
//!
//! ### `Invalid` is not falsity
//!
//! **`Invalid` means "this submission does not establish its claim"; it never
//! means "the proposition is false".** A refusal says only that the submitted
//! evidence is not accepted by this checker. The same holds for the other
//! non-`Accepted` outcomes: `BudgetExhausted` is not a rejection, `Unsupported` is
//! not a counterexample (an unsupported rule is not a refutation of anything), and
//! `InternalFailure` is not a rejection either. Only `Accepted` carries a positive
//! verdict, and it is exactly the verdict of the trusted checker.
//!
//! ### The budget is a declared envelope, not a clock
//!
//! The budget is a **declared structural envelope checked before the run**: step
//! records, summed declared blob payload bytes, and summed LRAT line counts, all
//! computed deterministically from the parsed [`Certificate`]. It is *not* a
//! preemptive real-time limit, a memory cap, or an interruption of a running
//! check. If any measured quantity strictly exceeds its limit, the outcome is
//! [`Outcome::BudgetExhausted`] and [`check`] is never called. A budget that fires
//! is a result, never a rejection and never a retry. The limits are inclusive:
//! spending *exactly* the limit is admitted.
//!
//! ### Determinism and I/O
//!
//! Outcomes are deterministic: the same input and budget always yield the same
//! variant. No environment variable, clock, randomness, filesystem, network, or
//! subprocess affects the classification. This module performs no I/O, contains no
//! `unsafe`, and adds no dependency.
//!
//! One caveat about panics: [`evaluate`] catches panics with
//! [`std::panic::catch_unwind`] and never aborts. The module itself prints nothing
//! and never touches the process-wide panic hook (doing so would change behaviour
//! for unrelated threads). A caught panic may therefore still be reported by the
//! hook that the standard library installed before unwinding began; that is the
//! runtime's behaviour, not output of this module.

use crate::native::cert::{BlobKind, Certificate};
use crate::native::check::{check, Theorem};
use crate::native::{Error, LratError};
use crate::Digest;

/// A resource envelope admitted before any checking is performed.
///
/// All three limits are inclusive: a certificate that spends exactly the limit is
/// admitted, and only a *strict* excess yields [`Outcome::BudgetExhausted`]. The
/// envelope is measured from the parsed [`Certificate`], never from the clock or
/// the environment.
///
/// * `max_steps` is compared with the number of step records.
/// * `max_blob_bytes` is compared with the summed length of all blob payloads.
/// * `max_lrat_lines` is compared with the summed `b'\n'` count over every blob
///   whose kind is [`BlobKind::Lrat`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Certificate step records admitted.
    pub max_steps: usize,
    /// Summed declared payload bytes across all blobs admitted.
    pub max_blob_bytes: usize,
    /// Summed line count of LRAT blobs admitted.
    pub max_lrat_lines: usize,
}

/// The six mutually exclusive outcomes required by XI.F.6.
///
/// The enum is `#[non_exhaustive]` so that a later outcome class cannot be
/// silently conflated with an existing one. Adding a variant is a deliberate
/// event that every consumer must handle.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// [`check`] accepted the certificate and derived a theorem.
    ///
    /// `proposition` is the canonical rendering of the derived proposition and
    /// `theorem_digest` is the checker's own theorem digest. Nothing weaker than a
    /// successful `check` produces this variant.
    Accepted {
        /// Digest attached to the derived theorem by the trusted checker.
        theorem_digest: Digest,
        /// The derived proposition in canonical form.
        proposition: String,
    },
    /// The checker reached a definite refusal: the submitted evidence does not
    /// establish the claimed proposition.
    ///
    /// This includes grammar and malformed-input refusals, rule/CNF mismatches,
    /// structural certificate errors, and LRAT refutations. It is **not** a claim
    /// that the proposition is false.
    Invalid {
        /// The checker's refusal, with its stable rule identifier.
        reason: String,
    },
    /// The input uses a construct deliberately outside the restricted trusted
    /// fragment, so no verdict about the claim is given.
    ///
    /// An unsupported rule is not a counterexample. Only the four constructs named
    /// in [`classify_error`] produce this outcome.
    Unsupported {
        /// Which construct is outside the trusted fragment.
        reason: String,
    },
    /// The declared resource envelope was exceeded, so no verdict is given.
    ///
    /// This is a result, not a rejection and not a retry: the check was not
    /// performed (or would have been performed over budget). `resource` is one of
    /// `"steps"`, `"blob_bytes"`, or `"lrat_lines"`.
    BudgetExhausted {
        /// The measured quantity, always strictly greater than `limit`.
        spent: usize,
        /// The declared limit for `resource`.
        limit: usize,
        /// Which envelope dimension fired.
        resource: &'static str,
    },
    /// Content identity or blob accounting failed, which indicates tampering or
    /// corruption of the submission rather than a failed derivation.
    ///
    /// Produced by `BlobDigestMismatch`, `BlobLengthMismatch`, `DuplicateBlob`, and
    /// `BadPayloadHex` only.
    IntegrityFailure {
        /// The identity/accounting failure, with its stable rule identifier.
        reason: String,
    },
    /// The reference path panicked instead of returning an answer.
    ///
    /// The panic was caught with [`std::panic::catch_unwind`]; the process was not
    /// aborted and no rejection is implied.
    InternalFailure {
        /// A description of the caught panic payload.
        reason: String,
    },
}

/// Parse + check `text` under `budget`. Never panics outward.
///
/// This is the XI.F.6 entry point for untrusted bytes. Parsing and checking both
/// run inside [`catch_panic`]; a caught panic becomes
/// [`Outcome::InternalFailure`]. A parse refusal is classified by
/// [`classify_error`] without ever calling [`check`]. A successfully parsed
/// certificate is handed to [`evaluate_certificate`], which enforces the budget
/// before checking.
pub fn evaluate(text: &str, budget: &Budget) -> Outcome {
    let parsed = match catch_panic(|| Certificate::parse(text)) {
        Ok(parsed) => parsed,
        Err(outcome) => return outcome,
    };
    match parsed {
        Ok(cert) => evaluate_certificate(&cert, budget),
        Err(error) => classify_error(&error),
    }
}

/// Same as [`evaluate`], for an already-parsed [`Certificate`].
///
/// The envelope is measured first; if any dimension strictly exceeds its limit,
/// the result is [`Outcome::BudgetExhausted`] and [`check`] is never called.
/// Otherwise [`check`] runs inside [`catch_panic`] and its answer is classified by
/// [`classify_result`].
pub fn evaluate_certificate(cert: &Certificate, budget: &Budget) -> Outcome {
    if let Some(outcome) = enforce_budget(cert, budget) {
        return outcome;
    }
    let checked = match catch_panic(|| check(cert)) {
        Ok(checked) => checked,
        Err(outcome) => return outcome,
    };
    classify_result(checked)
}

/// Classify a checker result into the XI.F.6 outcomes.
///
/// `Ok(Theorem)` is the *only* producer of [`Outcome::Accepted`]; every error is
/// classified by [`classify_error`]. Exposed so the mapping can be tested without
/// constructing a certificate.
pub fn classify_result(result: Result<Theorem, Error>) -> Outcome {
    match result {
        Ok(theorem) => Outcome::Accepted {
            theorem_digest: theorem.digest(),
            proposition: theorem.render(),
        },
        Err(error) => classify_error(&error),
    }
}

/// Classify one checker error into the XI.F.6 outcomes.
///
/// The mapping is exhaustive and contains no wildcard arm, so a new [`Error`] or
/// [`LratError`] variant cannot be classified by accident.
///
/// * [`Outcome::Unsupported`] — exactly `LratError::RatUnsupported`,
///   `Error::UnknownRule`, `Error::UnknownTermTag`, and
///   `Error::UnsupportedCertificateVersion`.
/// * [`Outcome::IntegrityFailure`] — exactly `Error::BlobDigestMismatch`,
///   `Error::BlobLengthMismatch`, `Error::DuplicateBlob`, and
///   `Error::BadPayloadHex`.
/// * [`Outcome::Invalid`] — every other refusal, including grammar, structure, and
///   the LRAT refutations.
///
/// This is a classification of the existing checker's refusals. It is not a
/// refinement proof of the checker (`G3` remains open).
pub fn classify_error(error: &Error) -> Outcome {
    match error {
        // ---- deliberately outside the restricted trusted fragment ----------
        Error::UnknownTermTag(_)
        | Error::UnknownRule(_)
        | Error::UnsupportedCertificateVersion(_) => Outcome::Unsupported {
            reason: error.to_string(),
        },
        Error::Lrat(LratError::RatUnsupported { .. }) => Outcome::Unsupported {
            reason: error.to_string(),
        },

        // ---- content identity / blob accounting ----------------------------
        Error::DuplicateBlob(_)
        | Error::BlobDigestMismatch(_)
        | Error::BlobLengthMismatch { .. }
        | Error::BadPayloadHex => Outcome::IntegrityFailure {
            reason: error.to_string(),
        },

        // ---- definite refusals ---------------------------------------------
        // Term grammar and canonicality.
        Error::WrongTermArity { .. }
        | Error::SortMismatch { .. }
        | Error::WidthOutOfRange(_)
        | Error::WidthMismatch { .. }
        | Error::ConstOutOfRange { .. }
        | Error::BadVarName(_)
        | Error::BadNumber(_)
        | Error::NonCanonicalTerm(_)
        | Error::TrailingTermTokens
        | Error::UnexpectedEof
        | Error::UnboundVariable(_)
        // Certificate container and structure.
        | Error::BadCertificateMagic
        | Error::Truncated
        | Error::TrailingGarbage
        | Error::UnknownRecord(_)
        | Error::MalformedCertificate(_)
        | Error::DuplicateStep(_)
        | Error::DanglingRef(_)
        | Error::Cycle(_)
        | Error::WrongPremiseCount { .. }
        | Error::RuleMismatch(_)
        | Error::MissingBlob(_)
        | Error::UnknownBlob(_)
        | Error::BlobKindMismatch { .. }
        | Error::MissingTheorem(_)
        | Error::NonCanonicalCertificate
        // CNF and checking.
        | Error::BadDimacs(_)
        | Error::CnfMismatch => Outcome::Invalid {
            reason: error.to_string(),
        },

        // LRAT refusals that are refutations or grammar failures. The only
        // unsupported LRAT construct (`RatUnsupported`) is matched above.
        Error::Lrat(
            LratError::Malformed { .. }
            | LratError::Truncated { .. }
            | LratError::TrailingGarbage { .. }
            | LratError::BadInteger { .. }
            | LratError::LiteralOutOfRange { .. }
            | LratError::DuplicateClauseId { .. }
            | LratError::UnknownClause { .. }
            | LratError::DeletedClause { .. }
            | LratError::BadHint { .. }
            | LratError::NotRup { .. }
            | LratError::AmbiguousClause { .. }
            | LratError::NoEmptyClause,
        ) => Outcome::Invalid {
            reason: error.to_string(),
        },
    }
}

/// Run `f`, converting a caught panic into [`Outcome::InternalFailure`].
///
/// `Ok(value)` is an ordinary return. `Err(outcome)` is always
/// `Outcome::InternalFailure` whose `reason` describes the panic payload. The
/// process is not aborted and this function prints nothing. This is exposed so the
/// panic-to-outcome mapping is testable without forcing a panic inside the
/// trusted checker.
pub fn catch_panic<T>(f: impl FnOnce() -> T) -> Result<T, Outcome> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => Ok(value),
        Err(payload) => Err(Outcome::InternalFailure {
            reason: describe_panic(&*payload),
        }),
    }
}

/// Enforce the declared envelope, returning the firing outcome if any non-zero
/// dimension is strictly over its limit.
///
/// The order is fixed (`steps`, then `blob_bytes`, then `lrat_lines`) so the
/// reported `resource` is deterministic when several dimensions fire at once.
fn enforce_budget(cert: &Certificate, budget: &Budget) -> Option<Outcome> {
    let steps = cert.steps().len();
    if steps > budget.max_steps {
        return Some(Outcome::BudgetExhausted {
            spent: steps,
            limit: budget.max_steps,
            resource: "steps",
        });
    }

    let mut blob_bytes = 0usize;
    let mut lrat_lines = 0usize;
    for blob in cert.blobs() {
        blob_bytes = blob_bytes.saturating_add(blob.bytes().len());
        if blob.kind() == BlobKind::Lrat {
            lrat_lines =
                lrat_lines.saturating_add(blob.bytes().iter().filter(|&&b| b == b'\n').count());
        }
    }

    if blob_bytes > budget.max_blob_bytes {
        return Some(Outcome::BudgetExhausted {
            spent: blob_bytes,
            limit: budget.max_blob_bytes,
            resource: "blob_bytes",
        });
    }
    if lrat_lines > budget.max_lrat_lines {
        return Some(Outcome::BudgetExhausted {
            spent: lrat_lines,
            limit: budget.max_lrat_lines,
            resource: "lrat_lines",
        });
    }
    None
}

fn describe_panic(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        format!("caught panic: {text}")
    } else if let Some(text) = payload.downcast_ref::<String>() {
        format!("caught panic: {text}")
    } else {
        "caught panic with a non-string payload".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compile-time-ish exhaustive check: this match has no wildcard arm, so
    /// adding an `Outcome` variant forces this test to be updated. It lives
    /// in-crate because `Outcome` is `#[non_exhaustive]` and an integration test
    /// (a separate crate) could not match it without a wildcard.
    #[test]
    fn every_outcome_variant_is_named_exactly_once() {
        let names: Vec<&'static str> = [
            Outcome::Accepted {
                theorem_digest: Digest::of_label("t"),
                proposition: String::new(),
            },
            Outcome::Invalid {
                reason: String::new(),
            },
            Outcome::Unsupported {
                reason: String::new(),
            },
            Outcome::BudgetExhausted {
                spent: 0,
                limit: 0,
                resource: "steps",
            },
            Outcome::IntegrityFailure {
                reason: String::new(),
            },
            Outcome::InternalFailure {
                reason: String::new(),
            },
        ]
        .iter()
        .map(|outcome| match outcome {
            Outcome::Accepted { .. } => "Accepted",
            Outcome::Invalid { .. } => "Invalid",
            Outcome::Unsupported { .. } => "Unsupported",
            Outcome::BudgetExhausted { .. } => "BudgetExhausted",
            Outcome::IntegrityFailure { .. } => "IntegrityFailure",
            Outcome::InternalFailure { .. } => "InternalFailure",
        })
        .collect();
        assert_eq!(
            names,
            [
                "Accepted",
                "Invalid",
                "Unsupported",
                "BudgetExhausted",
                "IntegrityFailure",
                "InternalFailure",
            ]
        );
    }
}
