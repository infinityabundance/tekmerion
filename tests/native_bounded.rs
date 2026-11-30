//! XI.F.6: the resource-bounded reference path must separate six outcomes.
//!
//! Every test here uses only public API: the committed fixtures, `Certificate`,
//! `check`, and `tekmerion::native::bounded::*`. The trusted checker is exercised
//! unchanged; this module only classifies its answers and enforces a declared
//! structural envelope before the check runs.
//!
//! The central obligation is negative: a budget firing is not a rejection, an
//! unsupported rule is not a counterexample, an integrity failure is not a failed
//! derivation, and an internal failure is not a rejection. The tests therefore
//! assert what an outcome is *not* as well as what it is.

use tekmerion::native::bounded::{
    catch_panic, classify_error, classify_result, evaluate, evaluate_certificate, Budget, Outcome,
};
use tekmerion::native::{check, Blob, BlobKind, Certificate, Error, LratError, Rule, Step, Term};
use tekmerion::Digest;

const ADD_COMM_CERT: &str = include_str!("fixtures/native/add_comm_8.cert");
const SUB_ADD_CERT: &str = include_str!("fixtures/native/sub_add_64.cert");

/// A budget comfortably above both fixtures.
fn generous() -> Budget {
    Budget {
        max_steps: 1 << 20,
        max_blob_bytes: 1 << 24,
        max_lrat_lines: 1 << 20,
    }
}

/// Replace the LRAT payload of a one-step fixture certificate, recomputing every
/// digest so that the certificate stays parseable and the only visible change is
/// the payload itself.
fn with_lrat_payload(text: &str, body: Vec<u8>) -> String {
    let cert = Certificate::parse(text).expect("fixture parses");
    let old = cert
        .blobs()
        .iter()
        .find(|b| b.kind() == BlobKind::Lrat)
        .expect("fixture has an LRAT blob")
        .digest();
    let replacement = Blob::new(BlobKind::Lrat, body);
    let new_digest = replacement.digest();

    let steps: Vec<Step> = cert
        .steps()
        .iter()
        .map(|step| match step.rule() {
            Rule::Bitblast { cnf, lrat } => {
                let lrat = if *lrat == old { new_digest } else { *lrat };
                Step::bitblast(step.id(), *cnf, lrat, step.conclusion().clone())
            }
            other => panic!("fixture step is not bitblast: {}", other.name()),
        })
        .collect();
    let blobs: Vec<Blob> = cert
        .blobs()
        .iter()
        .map(|blob| {
            if blob.digest() == old {
                replacement.clone()
            } else {
                blob.clone()
            }
        })
        .collect();

    Certificate::new(cert.theorem_id(), steps, blobs)
        .expect("rebuilt certificate is valid")
        .render()
}

/// Change the leading digit of the first hint on the last LRAT line. The last line
/// derives the empty clause, so its hints are load-bearing: the new id names no
/// clause and the LRAT checker must refuse.
fn flip_one_hint_digit(body: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(body).expect("fixture LRAT is UTF-8");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let last = lines.last_mut().expect("LRAT is non-empty");
    let clause_end = last.find(" 0 ").expect("clause terminator present");
    let hint_start = clause_end + 3;
    let hint_len = last[hint_start..]
        .find(' ')
        .expect("hint delimiter present");
    let hint_end = hint_start + hint_len;
    let mut hint = last[hint_start..hint_end].to_string();
    assert!(
        hint.bytes().all(|b| b.is_ascii_digit()),
        "hint is an integer: {hint:?}"
    );
    let first = hint.remove(0);
    let flipped = if first == '9' { '8' } else { '9' };
    hint.insert(0, flipped);
    last.replace_range(hint_start..hint_end, &hint);
    let mut out = lines.join("\n");
    out.push('\n');
    out.into_bytes()
}

#[test]
fn accepted_matches_the_trusted_checker_on_add_comm_8() {
    let outcome = evaluate(ADD_COMM_CERT, &generous());
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture parses");
    let theorem = check(&cert).expect("fixture checks");
    match &outcome {
        Outcome::Accepted {
            theorem_digest,
            proposition,
        } => {
            assert_eq!(*theorem_digest, theorem.digest());
            assert_eq!(*proposition, theorem.render());
        }
        other => panic!("expected Accepted, got {other:?}"),
    }
    // The pre-parsed entry point must agree with the textual one.
    assert_eq!(evaluate_certificate(&cert, &generous()), outcome);
}

#[test]
fn accepted_matches_the_trusted_checker_on_sub_add_64() {
    let outcome = evaluate(SUB_ADD_CERT, &generous());
    let cert = Certificate::parse(SUB_ADD_CERT).expect("fixture parses");
    let theorem = check(&cert).expect("fixture checks");
    match outcome {
        Outcome::Accepted {
            theorem_digest,
            proposition,
        } => {
            assert_eq!(theorem_digest, theorem.digest());
            assert_eq!(proposition, theorem.render());
        }
        other => panic!("expected Accepted, got {other:?}"),
    }
}

#[test]
fn step_budget_fires_before_checking() {
    // Both fixtures carry one step, so build a valid two-step certificate to make
    // `max_steps = 1` a strict excess.
    let parsed = Certificate::parse(ADD_COMM_CERT).expect("fixture parses");
    let reflexive = Term::eq(
        Term::var(8, "x").expect("valid variable"),
        Term::var(8, "x").expect("valid variable"),
    )
    .expect("well-sorted equality");
    let mut steps = parsed.steps().to_vec();
    steps.push(Step::refl(1, reflexive));
    let cert = Certificate::new(parsed.theorem_id(), steps, parsed.blobs().to_vec())
        .expect("two-step certificate is valid");
    let text = cert.render();

    let budget = Budget {
        max_steps: 1,
        ..generous()
    };
    let outcome = evaluate(&text, &budget);
    match &outcome {
        Outcome::BudgetExhausted {
            spent,
            limit,
            resource,
        } => {
            assert_eq!(*spent, 2);
            assert_eq!(*limit, 1);
            assert_eq!(*resource, "steps");
        }
        other => panic!("expected BudgetExhausted, got {other:?}"),
    }
    // A budget firing is neither an acceptance nor a rejection.
    assert_ne!(outcome, evaluate(ADD_COMM_CERT, &generous()));
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
    assert!(!matches!(outcome, Outcome::Invalid { .. }));
    // With room for both steps the same text is accepted.
    assert!(matches!(
        evaluate(
            &text,
            &Budget {
                max_steps: 2,
                ..generous()
            }
        ),
        Outcome::Accepted { .. }
    ));
}

#[test]
fn blob_byte_budget_fires_before_checking() {
    let budget = Budget {
        max_blob_bytes: 1,
        ..generous()
    };
    let outcome = evaluate(ADD_COMM_CERT, &budget);
    match &outcome {
        Outcome::BudgetExhausted {
            spent,
            limit,
            resource,
        } => {
            assert_eq!(*limit, 1);
            assert_eq!(*resource, "blob_bytes");
            assert!(*spent > 1);
        }
        other => panic!("expected BudgetExhausted, got {other:?}"),
    }
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
    assert!(!matches!(outcome, Outcome::Invalid { .. }));
}

#[test]
fn lrat_line_budget_fires_before_checking() {
    let budget = Budget {
        max_lrat_lines: 1,
        ..generous()
    };
    let outcome = evaluate(SUB_ADD_CERT, &budget);
    match &outcome {
        Outcome::BudgetExhausted {
            spent,
            limit,
            resource,
        } => {
            assert_eq!(*limit, 1);
            assert_eq!(*resource, "lrat_lines");
            // The fixture's LRAT body has 1251 newlines.
            assert_eq!(*spent, 1251);
        }
        other => panic!("expected BudgetExhausted, got {other:?}"),
    }
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
    assert!(!matches!(outcome, Outcome::Invalid { .. }));
}

#[test]
fn tampered_lrat_is_invalid_not_unsupported_or_over_budget() {
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture parses");
    let body = cert
        .blobs()
        .iter()
        .find(|b| b.kind() == BlobKind::Lrat)
        .expect("LRAT blob present")
        .bytes();
    let tampered = with_lrat_payload(ADD_COMM_CERT, flip_one_hint_digit(body));
    let outcome = evaluate(&tampered, &generous());
    match &outcome {
        Outcome::Invalid { reason } => {
            assert!(
                reason.contains("R-L07"),
                "expected the unknown-hint refusal, got {reason:?}"
            );
        }
        other => panic!("expected Invalid, got {other:?}"),
    }
    assert!(!matches!(outcome, Outcome::Unsupported { .. }));
    assert!(!matches!(outcome, Outcome::BudgetExhausted { .. }));
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
}

#[test]
fn rat_hint_is_unsupported_not_invalid() {
    // A negative hint asks for RAT, which is deliberately outside the trusted
    // fragment. The CNF stays canonical, so checking reaches the LRAT body and
    // the unsupported construct is routed to `RatUnsupported`.
    let text = with_lrat_payload(ADD_COMM_CERT, b"1000000 1 0 -2 0\n".to_vec());
    let outcome = evaluate(&text, &generous());
    match &outcome {
        Outcome::Unsupported { reason } => {
            assert!(
                reason.contains("R-L10"),
                "expected the RAT refusal, got {reason:?}"
            );
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
    // An unsupported rule is not a counterexample and not a budget outcome.
    assert!(!matches!(outcome, Outcome::Invalid { .. }));
    assert!(!matches!(outcome, Outcome::BudgetExhausted { .. }));
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
}

#[test]
fn corrupted_blob_digest_is_an_integrity_failure() {
    // Flip one hex digit of the declared CNF digest. The payload is unchanged, so
    // the declaration no longer names its bytes: this is tampering, not a failed
    // derivation.
    let needle = "blob cnf ";
    let start = ADD_COMM_CERT.find(needle).expect("CNF blob present") + needle.len();
    let mut text = String::with_capacity(ADD_COMM_CERT.len());
    text.push_str(&ADD_COMM_CERT[..start]);
    let mut chars = ADD_COMM_CERT[start..].chars();
    let first = chars.next().expect("digest present");
    let flipped = if first == '0' { '1' } else { '0' };
    text.push(flipped);
    text.push_str(chars.as_str());
    assert_ne!(text, ADD_COMM_CERT);

    let outcome = evaluate(&text, &generous());
    match &outcome {
        Outcome::IntegrityFailure { reason } => {
            assert!(
                reason.contains("R-N33"),
                "expected a digest-mismatch refusal, got {reason:?}"
            );
        }
        other => panic!("expected IntegrityFailure, got {other:?}"),
    }
    assert!(!matches!(outcome, Outcome::Invalid { .. }));
    assert!(!matches!(outcome, Outcome::Unsupported { .. }));
}

#[test]
fn classify_result_accepts_only_a_derived_theorem() {
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture parses");
    let theorem = check(&cert).expect("fixture checks");
    let accepted = classify_result(Ok(theorem.clone()));
    match &accepted {
        Outcome::Accepted {
            theorem_digest,
            proposition,
        } => {
            assert_eq!(*theorem_digest, theorem.digest());
            assert_eq!(*proposition, theorem.render());
        }
        other => panic!("expected Accepted, got {other:?}"),
    }
    assert!(matches!(
        classify_result(Err(Error::CnfMismatch)),
        Outcome::Invalid { .. }
    ));
}

#[test]
fn classify_error_implements_the_required_mapping() {
    let digest = Digest::of_label("blob");
    let cases: [(Error, &str); 20] = [
        // Unsupported: exactly four constructs.
        (Error::UnknownRule("rat".to_string()), "unsupported"),
        (Error::UnknownTermTag("xor".to_string()), "unsupported"),
        (
            Error::UnsupportedCertificateVersion("v2".to_string()),
            "unsupported",
        ),
        (
            Error::Lrat(LratError::RatUnsupported { line: 7 }),
            "unsupported",
        ),
        // Integrity: exactly four constructs.
        (Error::BlobDigestMismatch(digest), "integrity"),
        (
            Error::BlobLengthMismatch {
                declared: 4,
                actual: 3,
            },
            "integrity",
        ),
        (Error::DuplicateBlob(digest), "integrity"),
        (Error::BadPayloadHex, "integrity"),
        // Invalid: representative refusals from every stage.
        (
            Error::RuleMismatch("premise does not entail conclusion"),
            "invalid",
        ),
        (Error::CnfMismatch, "invalid"),
        (Error::BadDimacs("bad header".to_string()), "invalid"),
        (Error::DuplicateStep(3), "invalid"),
        (Error::MissingBlob(digest), "invalid"),
        (Error::MalformedCertificate("bad field"), "invalid"),
        (Error::Lrat(LratError::NotRup { line: 2 }), "invalid"),
        (Error::Lrat(LratError::NoEmptyClause), "invalid"),
        (
            Error::Lrat(LratError::BadHint {
                line: 3,
                id: 9,
                detail: "not unit",
            }),
            "invalid",
        ),
        (
            Error::Lrat(LratError::UnknownClause { line: 4, id: 99 }),
            "invalid",
        ),
        (
            Error::Lrat(LratError::LiteralOutOfRange { line: 5, lit: 500 }),
            "invalid",
        ),
        (
            Error::Lrat(LratError::DuplicateClauseId { line: 6, id: 1 }),
            "invalid",
        ),
    ];
    for (error, expected) in cases {
        let outcome = classify_error(&error);
        assert_eq!(
            kind(&outcome),
            expected,
            "{error} classified as {outcome:?}"
        );
    }
}

/// The outcome class as a stable name. Written as an `if` chain because `Outcome`
/// is `#[non_exhaustive]` and therefore cannot be matched exhaustively from this
/// external test crate.
fn kind(outcome: &Outcome) -> &'static str {
    if matches!(outcome, Outcome::Accepted { .. }) {
        "accepted"
    } else if matches!(outcome, Outcome::Invalid { .. }) {
        "invalid"
    } else if matches!(outcome, Outcome::Unsupported { .. }) {
        "unsupported"
    } else if matches!(outcome, Outcome::BudgetExhausted { .. }) {
        "budget"
    } else if matches!(outcome, Outcome::IntegrityFailure { .. }) {
        "integrity"
    } else if matches!(outcome, Outcome::InternalFailure { .. }) {
        "internal"
    } else {
        "unknown"
    }
}

#[test]
fn a_caught_panic_is_an_internal_failure() {
    let outcome = match catch_panic(|| -> u8 { panic!("deliberate internal failure") }) {
        Ok(_) => panic!("the closure did not panic"),
        Err(outcome) => outcome,
    };
    match &outcome {
        Outcome::InternalFailure { reason } => {
            assert!(
                reason.contains("deliberate internal failure"),
                "unexpected reason: {reason:?}"
            );
        }
        other => panic!("expected InternalFailure, got {other:?}"),
    }
    // An internal failure is not a rejection and not a verdict.
    assert!(!matches!(outcome, Outcome::Invalid { .. }));
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
    // A normal return passes through unchanged.
    assert_eq!(catch_panic(|| 7u8), Ok(7));
}

#[test]
fn outcomes_are_deterministic() {
    let budget = Budget {
        max_lrat_lines: 1250,
        ..generous()
    };
    let first = evaluate(SUB_ADD_CERT, &budget);
    let second = evaluate(SUB_ADD_CERT, &budget);
    assert_eq!(first, second);
    assert!(matches!(first, Outcome::BudgetExhausted { .. }));

    let accepted_first = evaluate(ADD_COMM_CERT, &generous());
    let accepted_second = evaluate(ADD_COMM_CERT, &generous());
    assert_eq!(accepted_first, accepted_second);
}

#[test]
fn an_exact_budget_is_admitted() {
    // The fixture has exactly one step, and the limit is inclusive: spending the
    // limit is admitted, only a strict excess fires.
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture parses");
    assert_eq!(cert.steps().len(), 1);
    let outcome = evaluate(
        ADD_COMM_CERT,
        &Budget {
            max_steps: 1,
            ..generous()
        },
    );
    assert!(
        matches!(outcome, Outcome::Accepted { .. }),
        "expected Accepted at the exact limit, got {outcome:?}"
    );
}

#[test]
fn malformed_input_is_invalid_never_accepted() {
    let outcome = evaluate("not a certificate", &generous());
    assert!(
        matches!(outcome, Outcome::Invalid { .. }),
        "expected Invalid, got {outcome:?}"
    );
    assert!(!matches!(outcome, Outcome::Accepted { .. }));
    assert!(!matches!(outcome, Outcome::Unsupported { .. }));
    assert!(!matches!(outcome, Outcome::BudgetExhausted { .. }));
    assert!(!matches!(outcome, Outcome::IntegrityFailure { .. }));
    assert!(!matches!(outcome, Outcome::InternalFailure { .. }));
}
