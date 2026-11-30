//! Native checker conformance: two real identities, the trusted rules, the tamper
//! suite, determinism, and the no-process guarantee.
//!
//! The CNF/LRAT fixtures were generated offline. CaDiCaL 2.1.2 proposed the LRAT
//! refutations; `examples/native_fixtures.rs` packaged them. Neither is invoked by
//! these tests. The checker reads the committed bytes.

use std::collections::BTreeMap;

use tekmerion::native::cert::MAGIC;
use tekmerion::native::{check, check_lrat, Certificate, Error, LratError, Step, Term};
use tekmerion::native::{Blob, BlobKind, Rule};

const ADD_COMM_CERT: &str = include_str!("fixtures/native/add_comm_8.cert");
const SUB_ADD_CERT: &str = include_str!("fixtures/native/sub_add_64.cert");

fn run(text: &str) -> Result<tekmerion::native::Theorem, Error> {
    let cert = Certificate::parse(text)?;
    check(&cert)
}

fn var(width: u32, name: &str) -> Term {
    Term::var(width, name).expect("valid variable")
}

fn eq_of(left: Term, right: Term) -> Term {
    Term::eq(left, right).expect("well-sorted equality")
}

#[test]
fn proves_add_comm_8_natively() {
    let theorem = run(ADD_COMM_CERT).expect("8-bit addition commutes");
    assert_eq!(
        theorem.render(),
        "(eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))"
    );
}

#[test]
fn proves_sub_add_64_natively() {
    let theorem = run(SUB_ADD_CERT).expect("64-bit (x + y) - y = x");
    assert_eq!(
        theorem.render(),
        "(eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))"
    );
    // The stated side condition is vacuous: subtraction is modulo 2^64, so the
    // carry out is discarded. Check extreme assignments against the same
    // semantics the bit-blaster encodes.
    let x = var(64, "x");
    let y = var(64, "y");
    let sum = Term::add(x.clone(), y.clone()).unwrap();
    let identity = eq_of(Term::sub(sum, y.clone()).unwrap(), x.clone());
    for (xv, yv) in [
        (0, 0),
        (1, 0),
        (0, 1),
        (u64::MAX, 1),
        (u64::MAX, u64::MAX),
        (1 << 63, 1 << 63),
        (0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210),
    ] {
        let mut env = BTreeMap::new();
        env.insert("x".to_string(), xv);
        env.insert("y".to_string(), yv);
        assert_eq!(
            identity.eval(&env).unwrap(),
            tekmerion::native::Value::Bool(true),
            "counterexample x={xv:#x} y={yv:#x}"
        );
    }
}

#[test]
fn determinism_same_verdict_and_digest() {
    for text in [ADD_COMM_CERT, SUB_ADD_CERT] {
        let a = run(text).expect("first check");
        let b = run(text).expect("second check");
        assert_eq!(a.digest(), b.digest());
        assert_eq!(a.render(), b.render());
    }
}

#[test]
fn refl_sym_trans_congr_are_sound_and_checked() {
    let x = var(8, "x");
    let y = var(8, "y");
    let xx = eq_of(x.clone(), x.clone());
    let xy = eq_of(x.clone(), y.clone());
    let yx = eq_of(y.clone(), x.clone());

    let refl = Step::refl(0, xx.clone());
    let sym = Step::sym(1, 0, xx.clone());
    let trans = Step::trans(2, 0, 1, xx.clone());
    let congr = Step::congr(
        3,
        0,
        eq_of(
            Term::add(x.clone(), y.clone()).unwrap(),
            Term::add(x.clone(), y.clone()).unwrap(),
        ),
    );

    let cert = Certificate::new(3, vec![refl, sym, trans, congr], vec![]).expect("valid");
    let theorem = check(&cert).expect("rules check");
    assert_eq!(
        theorem.render(),
        "(eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 x) (var bv8 y)))"
    );

    // A sym step that does not exchange the sides is refused.
    let yy = eq_of(y.clone(), y.clone());
    let bad = Certificate::new(
        0,
        vec![Step::sym(0, 1, xx.clone()), Step::refl(1, yy)],
        vec![],
    )
    .expect("structurally valid");
    assert!(matches!(check(&bad), Err(Error::RuleMismatch(_))));
    let _ = (xy, yx);
}

/// The `trans`/`congr` shape refusals are reachable with a well-formed
/// certificate whose premises are reflexive. These tests exist because the
/// native mutation harness (O9.3) showed those refusals survived: nothing
/// asserted them.
#[test]
fn trans_and_congr_shape_refusals_are_asserted() {
    let x = var(8, "x");
    let y = var(8, "y");
    let xx = eq_of(x.clone(), x.clone());
    let yy = eq_of(y.clone(), y.clone());

    // trans: the premises' middle terms differ (b = y, c = x).
    let mismatch = Certificate::new(
        2,
        vec![
            Step::refl(0, yy.clone()),
            Step::refl(1, xx.clone()),
            Step::trans(2, 0, 1, yy.clone()),
        ],
        vec![],
    )
    .expect("structurally valid");
    assert!(matches!(check(&mismatch), Err(Error::RuleMismatch(_))));

    // trans: the conclusion is not the outer pair (a = y, d = y, but x = x).
    let not_outer = Certificate::new(
        2,
        vec![
            Step::refl(0, yy.clone()),
            Step::refl(1, yy.clone()),
            Step::trans(2, 0, 1, xx.clone()),
        ],
        vec![],
    )
    .expect("structurally valid");
    assert!(matches!(check(&not_outer), Err(Error::RuleMismatch(_))));

    // congr: the conclusion does not replace exactly one operand.
    let bad_congr = Certificate::new(
        1,
        vec![
            Step::refl(0, yy.clone()),
            Step::congr(
                1,
                0,
                eq_of(
                    Term::add(x.clone(), y.clone()).unwrap(),
                    Term::add(x.clone(), x.clone()).unwrap(),
                ),
            ),
        ],
        vec![],
    )
    .expect("structurally valid");
    assert!(matches!(check(&bad_congr), Err(Error::RuleMismatch(_))));
}

#[test]
fn tamper_flip_one_hint_is_rejected() {
    let text = mutate_payload(ADD_COMM_CERT, BlobKind::Lrat, |bytes| {
        let s = std::str::from_utf8(bytes).unwrap();
        let mut changed = String::new();
        let mut done = false;
        for line in s.lines() {
            if !done && !line.starts_with('d') {
                if let Some(z) = line.split(' ').position(|t| t == "0") {
                    let mut tokens: Vec<&str> = line.split(' ').collect();
                    if z + 1 < tokens.len() {
                        tokens[z + 1] = "999999";
                        changed.push_str(&tokens.join(" "));
                        changed.push('\n');
                        done = true;
                        continue;
                    }
                }
            }
            changed.push_str(line);
            changed.push('\n');
        }
        changed.into_bytes()
    });
    let err = run(&text).expect_err("tampered hint must be rejected");
    assert!(
        matches!(err, Error::Lrat(LratError::UnknownClause { .. })),
        "got {err}"
    );
    assert!(err.to_string().contains("R-L07"));
}

#[test]
fn tamper_flip_one_hint_sign_is_rejected() {
    let text = mutate_payload(ADD_COMM_CERT, BlobKind::Lrat, |bytes| {
        let s = std::str::from_utf8(bytes).unwrap();
        let mut changed = String::new();
        let mut done = false;
        for line in s.lines() {
            if !done && !line.starts_with('d') {
                if let Some(z) = line.split(' ').position(|t| t == "0") {
                    let mut tokens: Vec<String> = line.split(' ').map(|t| t.to_string()).collect();
                    if z + 1 < tokens.len() && tokens[z + 1] != "0" {
                        tokens[z + 1] = format!("-{}", tokens[z + 1]);
                        changed.push_str(&tokens.join(" "));
                        changed.push('\n');
                        done = true;
                        continue;
                    }
                }
            }
            changed.push_str(line);
            changed.push('\n');
        }
        changed.into_bytes()
    });
    let err = run(&text).expect_err("a negative (RAT) hint must be rejected");
    assert!(
        matches!(err, Error::Lrat(LratError::RatUnsupported { .. })),
        "got {err}"
    );
    assert!(err.to_string().contains("R-L10"));
}

#[test]
fn tamper_delete_a_clause_is_rejected() {
    let text = mutate_payload(ADD_COMM_CERT, BlobKind::Lrat, |bytes| {
        let s = std::str::from_utf8(bytes).unwrap();
        // Drop the first addition. Later hints reference it.
        s.lines()
            .skip(1)
            .map(|l| format!("{l}\n"))
            .collect::<String>()
            .into_bytes()
    });
    let err = run(&text).expect_err("deleted clause must be rejected");
    assert!(
        matches!(err, Error::Lrat(LratError::UnknownClause { .. })),
        "got {err}"
    );
}

#[test]
fn tamper_duplicate_field_is_rejected() {
    let mut text = String::new();
    for line in ADD_COMM_CERT.lines() {
        text.push_str(line);
        text.push('\n');
        if line.starts_with("blob lrat ") {
            text.push_str(line);
            text.push('\n');
        }
    }
    let err = Certificate::parse(&text).expect_err("duplicate blob must be rejected");
    assert!(matches!(err, Error::DuplicateBlob(_)), "got {err}");
    assert!(err.to_string().contains("R-N32"));
}

#[test]
fn tamper_duplicate_step_is_rejected() {
    let mut text = String::new();
    for line in ADD_COMM_CERT.lines() {
        text.push_str(line);
        text.push('\n');
        if line.starts_with("step ") {
            text.push_str(line);
            text.push('\n');
        }
    }
    let err = Certificate::parse(&text).expect_err("duplicate step must be rejected");
    assert!(matches!(err, Error::DuplicateStep(_)), "got {err}");
    assert!(err.to_string().contains("R-N27"));
}

#[test]
fn tamper_truncated_file_is_rejected() {
    let text = &ADD_COMM_CERT[..ADD_COMM_CERT.len() - 10];
    let err = Certificate::parse(text).expect_err("truncated certificate must be rejected");
    assert!(matches!(err, Error::Truncated), "got {err}");
    assert!(err.to_string().contains("R-N22"));
}

#[test]
fn tamper_trailing_bytes_are_rejected() {
    let text = format!("{ADD_COMM_CERT}trailing\n");
    let err = Certificate::parse(&text).expect_err("trailing bytes must be rejected");
    assert!(matches!(err, Error::TrailingGarbage), "got {err}");
    assert!(err.to_string().contains("R-N23"));
}

#[test]
fn tamper_cycle_is_rejected() {
    let x = var(8, "x");
    let y = var(8, "y");
    let xy = eq_of(x.clone(), y.clone());
    let yx = eq_of(y, x);
    let steps = vec![Step::sym(0, 1, xy), Step::sym(1, 0, yx)];
    let err = Certificate::new(0, steps, vec![]).expect_err("cycle must be rejected");
    assert!(matches!(err, Error::Cycle(_)), "got {err}");
    assert!(err.to_string().contains("R-N29"));
}

#[test]
fn tamper_unknown_rule_is_rejected() {
    let text = ADD_COMM_CERT.replacen(" bitblast ", " bogus ", 1);
    let err = Certificate::parse(&text).expect_err("unknown rule must be rejected");
    assert!(matches!(err, Error::UnknownRule(_)), "got {err}");
    assert!(err.to_string().contains("R-N26"));
}

#[test]
fn tamper_missing_step_is_rejected() {
    let x = var(8, "x");
    let y = var(8, "y");
    let yx = eq_of(y, x);
    let err = Certificate::new(0, vec![Step::sym(0, 7, yx)], vec![])
        .expect_err("dangling reference must be rejected");
    assert!(matches!(err, Error::DanglingRef(7)), "got {err}");
    assert!(err.to_string().contains("R-N28"));
}

#[test]
fn tamper_cnf_is_rejected() {
    let text = mutate_payload(ADD_COMM_CERT, BlobKind::Cnf, |bytes| {
        let s = std::str::from_utf8(bytes).unwrap();
        let mut lines: Vec<String> = s.lines().map(|l| l.to_string()).collect();
        // Flip the sign of the last literal of the first clause. The result is
        // still canonical DIMACS but is not the bit-blast of the proposition.
        lines[1] = "-1 -9 17 0".to_string();
        let mut out = String::new();
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
        out.into_bytes()
    });
    let err = run(&text).expect_err("non-canonical CNF must be rejected");
    assert!(matches!(err, Error::CnfMismatch), "got {err}");
    assert!(err.to_string().contains("R-N51"));
}

#[test]
fn tamper_lrat_trailing_garbage_is_rejected() {
    let text = mutate_payload(ADD_COMM_CERT, BlobKind::Lrat, |bytes| {
        let s = std::str::from_utf8(bytes).unwrap();
        format!("{s}1 0 0\n").into_bytes()
    });
    let err = run(&text).expect_err("garbage after empty clause must be rejected");
    assert!(
        matches!(err, Error::Lrat(LratError::TrailingGarbage { .. })),
        "got {err}"
    );
}

#[test]
fn tamper_lrat_unknown_literal_is_rejected() {
    let text = mutate_payload(ADD_COMM_CERT, BlobKind::Lrat, |bytes| {
        let s = std::str::from_utf8(bytes).unwrap();
        let mut done = false;
        let mut out = String::new();
        for line in s.lines() {
            if !done && !line.starts_with('d') {
                let mut tokens: Vec<&str> = line.split(' ').collect();
                tokens[1] = "200";
                out.push_str(&tokens.join(" "));
                out.push('\n');
                done = true;
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out.into_bytes()
    });
    let err = run(&text).expect_err("out-of-range literal must be rejected");
    assert!(
        matches!(err, Error::Lrat(LratError::LiteralOutOfRange { .. })),
        "got {err}"
    );
}

#[test]
fn lrat_truncation_is_rejected_directly() {
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture");
    let cnf_bytes = cert
        .blobs()
        .iter()
        .find(|b| b.kind() == BlobKind::Cnf)
        .unwrap()
        .bytes();
    let cnf = tekmerion::native::Cnf::parse_dimacs(cnf_bytes).expect("canonical CNF");
    let mut proof = String::from_utf8(
        cert.blobs()
            .iter()
            .find(|b| b.kind() == BlobKind::Lrat)
            .unwrap()
            .bytes()
            .to_vec(),
    )
    .unwrap();
    proof.pop(); // remove the final newline
    let err = check_lrat(&cnf, &proof).expect_err("truncated LRAT must be rejected");
    assert!(matches!(err, LratError::Truncated { .. }), "got {err}");
}

#[test]
fn lrat_small_refutation_accepts_and_deletion_is_honoured() {
    let cnf = tekmerion::native::Cnf::parse_dimacs(b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n")
        .expect("small CNF");
    let proof = "4 1 0 3 1 0\n5 0 4 3 2 0\n";
    let stats = check_lrat(&cnf, proof).expect("valid RUP refutation");
    assert_eq!(stats.additions, 2);
    assert_eq!(stats.hints, 5);

    // Deleting a clause that the refutation still needs is refused.
    let deleted = "4 1 0 3 1 0\nd 3 0\n5 0 4 3 2 0\n";
    let err = check_lrat(&cnf, deleted).expect_err("deleted hint must fail");
    assert!(matches!(err, LratError::DeletedClause { .. }), "got {err}");
}

#[test]
fn lrat_bad_hint_and_missing_empty_clause_are_rejected() {
    let cnf = tekmerion::native::Cnf::parse_dimacs(b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n")
        .expect("small CNF");
    // The second use of clause 1 is satisfied, not unit.
    let bad = "4 1 0 1 1 0\n5 0 4 3 2 0\n";
    let err = check_lrat(&cnf, bad).expect_err("satisfied hint must fail");
    assert!(matches!(err, LratError::BadHint { .. }), "got {err}");

    let no_empty = "4 1 0 3 1 0\n";
    let err = check_lrat(&cnf, no_empty).expect_err("missing empty clause must fail");
    assert!(matches!(err, LratError::NoEmptyClause), "got {err}");
}

#[test]
fn lrat_negative_zero_is_rejected() {
    let cnf = tekmerion::native::Cnf::parse_dimacs(b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n")
        .expect("small CNF");
    let err =
        check_lrat(&cnf, "4 -0 1 0 3 1 0\n5 0 4 3 2 0\n").expect_err("-0 is not a canonical zero");
    assert!(matches!(err, LratError::BadInteger { .. }), "got {err}");
}

/// The 2-variable, 3-clause CNF shared by the direct LRAT refusal tests:
/// clause 1 is (1 2), clause 2 is (-1 2), clause 3 is (-2).
fn small_cnf() -> tekmerion::native::Cnf {
    tekmerion::native::Cnf::parse_dimacs(b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n").expect("small CNF")
}

#[test]
fn lrat_lone_newline_is_truncated() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "\n").expect_err("a lone newline carries no clause");
    assert_eq!(err, LratError::Truncated { line: 1 });
}

#[test]
fn lrat_blank_line_is_malformed() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "4 1 0 3 1 0\n\n5 0 4 3 2 0\n").expect_err("blank line");
    assert_eq!(
        err,
        LratError::Malformed {
            line: 2,
            detail: "empty line",
        }
    );
}

#[test]
fn lrat_deletion_of_absent_or_repeated_clause_is_refused() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "d 99 0\n").expect_err("deleting an absent clause");
    assert_eq!(err, LratError::UnknownClause { line: 1, id: 99 });

    let err = check_lrat(&cnf, "d 1 0\nd 1 0\n").expect_err("deleting a clause twice");
    assert_eq!(err, LratError::DeletedClause { line: 2, id: 1 });
}

#[test]
fn lrat_deletion_annotation_is_checked() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "4 d 3 0\n").expect_err("annotation without an addition");
    assert_eq!(
        err,
        LratError::Malformed {
            line: 1,
            detail: "deletion annotation does not follow that clause id",
        }
    );

    let err = check_lrat(&cnf, "4 1 0 3 1 0\n4 d 99 0\n")
        .expect_err("annotation deleting an absent clause");
    assert_eq!(err, LratError::UnknownClause { line: 2, id: 99 });

    let err = check_lrat(&cnf, "4 1 0 3 1 0\n4 d 3 0\n4 d 3 0\n")
        .expect_err("annotation deleting a clause twice");
    assert_eq!(err, LratError::DeletedClause { line: 3, id: 3 });
}

#[test]
fn lrat_clause_id_shape_is_checked() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "0 1 0 3 1 0\n").expect_err("clause id zero");
    assert_eq!(
        err,
        LratError::BadInteger {
            line: 1,
            token: "0".to_string(),
        }
    );

    let err = check_lrat(&cnf, "3 1 0 3 1 0\n").expect_err("reused clause id");
    assert_eq!(err, LratError::DuplicateClauseId { line: 1, id: 3 });

    let err = check_lrat(&cnf, "04 1 0 3 1 0\n").expect_err("non-canonical clause id");
    assert_eq!(
        err,
        LratError::BadInteger {
            line: 1,
            token: "04".to_string(),
        }
    );
}

#[test]
fn lrat_field_separators_are_strict() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "4 1 0 3 1 0 junk\n").expect_err("tokens after hint terminator");
    assert_eq!(
        err,
        LratError::Malformed {
            line: 1,
            detail: "tokens after the hint terminator",
        }
    );

    let err = check_lrat(&cnf, "d \n").expect_err("missing deletion ids");
    assert_eq!(
        err,
        LratError::Malformed {
            line: 1,
            detail: "missing field",
        }
    );

    let err = check_lrat(&cnf, "d  1 0\n").expect_err("empty field");
    assert_eq!(
        err,
        LratError::Malformed {
            line: 1,
            detail: "empty field",
        }
    );
}

#[test]
fn lrat_deletion_list_is_checked() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "d 3 0 extra\n").expect_err("tokens after deletion terminator");
    assert_eq!(
        err,
        LratError::Malformed {
            line: 1,
            detail: "tokens after deletion terminator",
        }
    );

    let err = check_lrat(&cnf, "d 3\n").expect_err("unterminated deletion list");
    assert_eq!(err, LratError::Truncated { line: 1 });
}

#[test]
fn lrat_ambiguous_clauses_are_refused() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "4 1 1 0 3 1 0\n").expect_err("repeated literal");
    assert_eq!(
        err,
        LratError::AmbiguousClause {
            line: 1,
            detail: "repeated literal",
        }
    );

    let err = check_lrat(&cnf, "4 1 -1 0 3 1 0\n").expect_err("tautological clause");
    assert_eq!(
        err,
        LratError::AmbiguousClause {
            line: 1,
            detail: "tautological clause",
        }
    );
}

#[test]
fn lrat_truncated_literal_and_hint_lists_are_refused() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "4 1\n").expect_err("unterminated literal list");
    assert_eq!(err, LratError::Truncated { line: 1 });

    let err = check_lrat(&cnf, "4 1 0 3\n").expect_err("unterminated hint list");
    assert_eq!(err, LratError::Truncated { line: 1 });
}

#[test]
fn lrat_rup_failures_are_refused() {
    let cnf = small_cnf();
    let err = check_lrat(&cnf, "4 1 2 0 1 3 2 0\n").expect_err("first hint already conflicts");
    assert!(
        matches!(
            err,
            LratError::BadHint { line: 1, id: 1, detail }
                if detail == "conflicts before the final hint"
        ),
        "got {err}"
    );

    let err = check_lrat(&cnf, "4 0 1 0\n").expect_err("non-unit hint on the empty clause");
    assert!(
        matches!(
            err,
            LratError::BadHint { line: 1, id: 1, detail } if detail == "is not unit"
        ),
        "got {err}"
    );

    let err = check_lrat(&cnf, "4 1 0 3 0\n").expect_err("unit hints that never conflict");
    assert_eq!(err, LratError::NotRup { line: 1 });
}

#[test]
fn hand_built_ill_typed_terms_are_refused_not_panicked() {
    let bad = Term::Add {
        width: 8,
        left: Box::new(Term::Bool(true)),
        right: Box::new(Term::Bool(false)),
    };
    let conclusion = Term::Eq {
        width: 8,
        left: Box::new(bad.clone()),
        right: Box::new(bad),
    };
    let err = Certificate::new(0, vec![Step::refl(0, conclusion)], vec![])
        .expect_err("ill-typed conclusion must be refused");
    assert!(matches!(err, Error::SortMismatch { .. }), "got {err}");

    let err = tekmerion::native::bitblast(&Term::Const {
        width: 100,
        value: 0,
    })
    .expect_err("out-of-range width must be refused");
    assert!(matches!(err, Error::WidthOutOfRange(100)), "got {err}");
}

#[test]
fn tamper_reused_proof_for_a_different_statement_is_rejected() {
    // Keeping the CNF/LRAT but changing the claimed proposition must fail: the
    // attached CNF is recomputed from the proposition and compared exactly.
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture");
    let x = var(8, "x");
    let wrong = eq_of(
        Term::add(x.clone(), Term::constant(8, 1).unwrap()).unwrap(),
        x,
    );
    let steps: Vec<Step> = cert
        .steps()
        .iter()
        .map(|s| match s.rule() {
            Rule::Bitblast { cnf, lrat } => Step::bitblast(s.id(), *cnf, *lrat, wrong.clone()),
            _ => s.clone(),
        })
        .collect();
    let cert = Certificate::new(cert.theorem_id(), steps, cert.blobs().to_vec())
        .expect("structurally valid");
    let err = check(&cert).expect_err("transplanted proof must be rejected");
    assert!(matches!(err, Error::CnfMismatch), "got {err}");
}

#[test]
fn term_grammar_refuses_unknown_and_ambiguous_encodings() {
    assert!(matches!(
        Term::parse("(xor bv8 (var bv8 x) (var bv8 y))"),
        Err(Error::UnknownTermTag(_))
    ));
    assert!(matches!(
        Term::parse("(var bv8 9x)"),
        Err(Error::BadVarName(_))
    ));
    assert!(matches!(
        Term::parse("(var bv8 x )"),
        Err(Error::NonCanonicalTerm(_))
    ));
    assert!(matches!(
        Term::parse("(const bv8 300)"),
        Err(Error::ConstOutOfRange { .. })
    ));
    assert!(matches!(
        Term::parse("(eq bv8 true false)"),
        Err(Error::SortMismatch { .. })
    ));
    assert!(matches!(
        Term::parse("(add bv8 (var bv4 x) (var bv8 y))"),
        Err(Error::WidthMismatch { .. })
    ));
    assert!(matches!(
        Term::parse("(var bv0 x)"),
        Err(Error::WidthOutOfRange(0))
    ));
    assert!(matches!(
        Term::parse("(var bv65 x)"),
        Err(Error::WidthOutOfRange(65))
    ));
}

#[test]
fn bitblast_agrees_with_semantics_on_small_cases() {
    // A valid identity must bit-blast to UNSAT; a false one must remain SAT.
    let x2 = var(2, "x");
    let one = Term::constant(2, 1).unwrap();
    let wrong = eq_of(Term::add(x2.clone(), one.clone()).unwrap(), x2.clone());
    assert!(
        cnf_satisfiable(&tekmerion::native::bitblast(&wrong).unwrap()),
        "x + 1 = x is false and must not be refutable"
    );

    let x3 = var(3, "x");
    let y3 = var(3, "y");
    let comm = eq_of(
        Term::add(x3.clone(), y3.clone()).unwrap(),
        Term::add(y3.clone(), x3.clone()).unwrap(),
    );
    assert!(!cnf_satisfiable(
        &tekmerion::native::bitblast(&comm).unwrap()
    ));

    let non_identity = eq_of(
        Term::add(Term::add(x3.clone(), y3.clone()).unwrap(), y3.clone()).unwrap(),
        x3.clone(),
    );
    assert!(cnf_satisfiable(
        &tekmerion::native::bitblast(&non_identity).unwrap()
    ));

    // Closed terms exercise literal folding and wrap-around.
    let sum = Term::add(Term::constant(2, 3).unwrap(), Term::constant(2, 1).unwrap()).unwrap();
    assert!(!cnf_satisfiable(
        &tekmerion::native::bitblast(&eq_of(sum, Term::constant(2, 0).unwrap())).unwrap()
    ));
    let wrong_closed = eq_of(
        Term::add(Term::constant(2, 1).unwrap(), Term::constant(2, 1).unwrap()).unwrap(),
        Term::constant(2, 3).unwrap(),
    );
    assert!(cnf_satisfiable(
        &tekmerion::native::bitblast(&wrong_closed).unwrap()
    ));
}

fn cnf_satisfiable(cnf: &tekmerion::native::Cnf) -> bool {
    let mut assign = vec![0i8; cnf.num_vars() as usize + 1];
    dpll(cnf.clauses(), &mut assign)
}

fn dpll(clauses: &[Vec<i32>], assign: &mut [i8]) -> bool {
    loop {
        let mut progress = false;
        for clause in clauses {
            let mut open = 0usize;
            let mut last = 0i32;
            let mut satisfied = false;
            for &lit in clause {
                match assign[lit.unsigned_abs() as usize] {
                    0 => {
                        open += 1;
                        last = lit;
                    }
                    v if (v > 0) == (lit > 0) => {
                        satisfied = true;
                        break;
                    }
                    _ => {}
                }
            }
            if satisfied {
                continue;
            }
            if open == 0 {
                return false;
            }
            if open == 1 {
                assign[last.unsigned_abs() as usize] = if last > 0 { 1 } else { -1 };
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }

    for clause in clauses {
        let mut satisfied = false;
        let mut target = None;
        for &lit in clause {
            let v = lit.unsigned_abs() as usize;
            match assign[v] {
                0 => {
                    target = Some(v);
                    break;
                }
                x if (x > 0) == (lit > 0) => {
                    satisfied = true;
                    break;
                }
                _ => {}
            }
        }
        if satisfied {
            continue;
        }
        if let Some(v) = target {
            let mut trial = assign.to_vec();
            trial[v] = 1;
            if dpll(clauses, &mut trial) {
                assign.copy_from_slice(&trial);
                return true;
            }
            assign[v] = -1;
            return dpll(clauses, assign);
        }
    }
    true
}

#[test]
fn checker_path_contains_no_process_spawning() {
    let modules: [(&str, &str); 6] = [
        ("native/mod.rs", include_str!("../src/native/mod.rs")),
        ("native/logic.rs", include_str!("../src/native/logic.rs")),
        (
            "native/bitblast.rs",
            include_str!("../src/native/bitblast.rs"),
        ),
        ("native/lrat.rs", include_str!("../src/native/lrat.rs")),
        ("native/cert.rs", include_str!("../src/native/cert.rs")),
        ("native/check.rs", include_str!("../src/native/check.rs")),
    ];
    for (name, src) in modules {
        for needle in ["std::process", "process::", "Command", "spawn("] {
            assert!(
                !src.contains(needle),
                "checker module {name} contains process-spawning token {needle:?}"
            );
        }
    }
}

/// Rebuild a certificate after replacing one payload blob. The step digest and the
/// blob digest are recomputed, so the only change the checker can see is the
/// payload itself.
fn mutate_payload<F>(text: &str, kind: BlobKind, f: F) -> String
where
    F: FnOnce(&[u8]) -> Vec<u8>,
{
    let cert = Certificate::parse(text).expect("fixture parses");
    let target = cert
        .blobs()
        .iter()
        .find(|b| b.kind() == kind)
        .expect("payload present");
    let old_digest = target.digest();
    let new_blob = Blob::new(kind, f(target.bytes()));
    let new_digest = new_blob.digest();

    let steps: Vec<Step> = cert
        .steps()
        .iter()
        .map(|s| match s.rule() {
            Rule::Bitblast { cnf, lrat } => {
                let cnf = if *cnf == old_digest { new_digest } else { *cnf };
                let lrat = if *lrat == old_digest {
                    new_digest
                } else {
                    *lrat
                };
                Step::bitblast(s.id(), cnf, lrat, s.conclusion().clone())
            }
            _ => s.clone(),
        })
        .collect();
    let blobs: Vec<Blob> = cert
        .blobs()
        .iter()
        .filter(|b| b.digest() != old_digest)
        .cloned()
        .chain(std::iter::once(new_blob))
        .collect();
    Certificate::new(cert.theorem_id(), steps, blobs)
        .expect("rebuilt certificate is structurally valid")
        .render()
}

/// TNPS §1.7 (P1): an accepted DIMACS input is exactly its own canonical
/// rendering. `Term::parse` and `Certificate::parse` already enforced this;
/// `Cnf::parse_dimacs` now does too, so the property holds by construction
/// rather than only through the individual structural checks.
#[test]
fn dimacs_acceptance_is_exactly_the_canonical_rendering() {
    let good: [&[u8]; 3] = [
        b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n",
        b"p cnf 1 1\n0\n",
        b"p cnf 3 1\n1 -2 3 0\n",
    ];
    for bytes in good {
        let cnf = tekmerion::native::Cnf::parse_dimacs(bytes).expect("canonical CNF");
        assert_eq!(cnf.to_dimacs().as_bytes(), bytes);
    }

    let bad: [&[u8]; 4] = [
        b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0",
        b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n\n",
        b"p cnf 2 3\n 1 2 0\n-1 2 0\n-2 0\n",
        b"p cnf 2 3\n1 2 0\n-1 2 0\n-2  0\n",
    ];
    for bytes in bad {
        assert!(
            tekmerion::native::Cnf::parse_dimacs(bytes).is_err(),
            "non-canonical DIMACS accepted: {bytes:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// O9.3 certificate-container refusal sites.
//
// Each test below targets one `Err(..)` expression in `src/native/cert.rs`
// that the native refusal-mutation harness (`bin mutate_native`) reported as
// surviving: nothing reached the site, so replacing it with `Ok(todo!())` went
// unnoticed. Each assertion names the `Error` variant and message the guarded
// branch produces, so a test maps to a source line.
//
// Two sites are unreachable through the public API and are therefore recorded
// as equivalent mutants instead of tested:
//   * `Certificate::new`'s `BlobDigestMismatch` re-check (around line 241): a
//     `Blob` can only be built by `Blob::new` (which recomputes the digest) or
//     by `parse_blob` (which checks the digest at line ~586 before constructing
//     it). Its stored digest therefore always names its bytes.
//   * `WrongPremiseCount` (around line 294): every `Step` constructor sets
//     `premises` to exactly `rule.arity()`, and the fields are private, so the
//     guard never fires for a value reachable from outside the module.
// ---------------------------------------------------------------------------

#[test]
fn cert_construct_rejects_unknown_theorem() {
    let x = var(8, "x");
    let err = Certificate::new(7, vec![Step::refl(0, eq_of(x.clone(), x))], vec![])
        .expect_err("a theorem id that names no step must be rejected");
    assert!(matches!(err, Error::MissingTheorem(7)), "got {err}");
    assert!(err.to_string().contains("R-N38"));
}

#[test]
fn cert_step_conclusion_must_be_boolean() {
    let err = Certificate::new(0, vec![Step::refl(0, var(8, "x"))], vec![])
        .expect_err("a word-sorted conclusion must be rejected");
    match err {
        Error::RuleMismatch(m) => assert_eq!(m, "a step conclusion must be Boolean"),
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_refl_requires_identical_equality() {
    let x = var(8, "x");
    let y = var(8, "y");
    let err = Certificate::new(0, vec![Step::refl(0, eq_of(x, y))], vec![])
        .expect_err("refl over distinct sides must be rejected");
    match err {
        Error::RuleMismatch(m) => {
            assert_eq!(m, "refl requires an equality with identical sides")
        }
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_equational_rule_requires_equality_conclusion() {
    let x = var(8, "x");
    let xx = eq_of(x.clone(), x);
    // `sym` whose conclusion is Boolean but not an equality.
    let err = Certificate::new(
        1,
        vec![Step::refl(0, xx), Step::sym(1, 0, Term::Bool(true))],
        vec![],
    )
    .expect_err("sym over a non-equality conclusion must be rejected");
    match err {
        Error::RuleMismatch(m) => assert_eq!(m, "this rule requires an equality conclusion"),
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_blob_lookup_checks_kind() {
    let cert = Certificate::parse(ADD_COMM_CERT).expect("fixture parses");
    let cnf = cert
        .blobs()
        .iter()
        .find(|b| b.kind() == BlobKind::Cnf)
        .expect("cnf blob present");
    let err = cert
        .blob(cnf.digest(), BlobKind::Lrat)
        .expect_err("looking up a CNF blob as LRAT must be refused");
    match err {
        Error::BlobKindMismatch { expected, found } => {
            assert_eq!((expected, found), ("lrat", "cnf"))
        }
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_bitblast_digest_kind_clash_is_rejected() {
    let x = var(8, "x");
    let prop = eq_of(x.clone(), x);
    let p = Blob::new(BlobKind::Cnf, vec![1]).digest();
    let q = Blob::new(BlobKind::Cnf, vec![2]).digest();
    let r = Blob::new(BlobKind::Cnf, vec![3]).digest();

    // Same digest first seen as an LRAT reference, then reused as CNF.
    let err = Certificate::new(
        0,
        vec![
            Step::bitblast(0, p, q, prop.clone()),
            Step::bitblast(1, q, r, prop.clone()),
        ],
        vec![],
    )
    .expect_err("a digest reused across kinds must be refused");
    match err {
        Error::BlobKindMismatch { expected, found } => {
            assert_eq!((expected, found), ("cnf", "lrat"))
        }
        other => panic!("got {other}"),
    }

    // Same digest first seen as a CNF reference, then reused as LRAT.
    let err = Certificate::new(
        0,
        vec![
            Step::bitblast(0, p, q, prop.clone()),
            Step::bitblast(1, r, p, prop),
        ],
        vec![],
    )
    .expect_err("a digest reused across kinds must be refused");
    match err {
        Error::BlobKindMismatch { expected, found } => {
            assert_eq!((expected, found), ("lrat", "cnf"))
        }
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_blob_kind_must_match_reference() {
    let x = var(8, "x");
    let prop = eq_of(x.clone(), x);
    // A blob whose content digest is referenced as CNF but which is stored as
    // LRAT: the presence check must compare the blob's declared kind.
    let mislabelled = Blob::new(BlobKind::Lrat, b"mislabelled".to_vec());
    let cnf_digest = mislabelled.digest();
    let lrat = Blob::new(BlobKind::Lrat, b"real lrat".to_vec());
    let lrat_digest = lrat.digest();
    let err = Certificate::new(
        0,
        vec![Step::bitblast(0, cnf_digest, lrat_digest, prop)],
        vec![mislabelled, lrat],
    )
    .expect_err("a blob present under the wrong kind must be refused");
    match err {
        Error::BlobKindMismatch { expected, found } => {
            assert_eq!((expected, found), ("cnf", "lrat"))
        }
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_unreferenced_blob_is_rejected() {
    let x = var(8, "x");
    let xx = eq_of(x.clone(), x);
    let err = Certificate::new(
        0,
        vec![Step::refl(0, xx)],
        vec![Blob::new(BlobKind::Cnf, b"unused".to_vec())],
    )
    .expect_err("a blob no step references must be refused");
    assert!(matches!(err, Error::UnknownBlob(_)), "got {err}");
    assert!(err.to_string().contains("R-N36"));
}

#[test]
fn cert_parse_truncation_boundaries_are_asserted() {
    // No terminal newline at all.
    assert!(matches!(Certificate::parse(MAGIC), Err(Error::Truncated)));
    // A lone newline: newline-terminated but with no content.
    assert!(matches!(Certificate::parse("\n"), Err(Error::Truncated)));
    // The magic line with no theorem line after it.
    let magic_only = format!("{MAGIC}\n");
    assert!(matches!(
        Certificate::parse(&magic_only),
        Err(Error::Truncated)
    ));
}

#[test]
fn cert_parse_rejects_bad_magic() {
    let err = Certificate::parse("not-a-certificate\n").expect_err("bad magic must be refused");
    assert!(matches!(err, Error::BadCertificateMagic), "got {err}");
    assert!(err.to_string().contains("R-N20"));
}

#[test]
fn cert_parse_rejects_unknown_record() {
    let text = format!("{MAGIC}\ntheorem 0\nbanana\nend\n");
    let err = Certificate::parse(&text).expect_err("unknown record must be refused");
    assert!(matches!(err, Error::UnknownRecord(_)), "got {err}");
    assert!(err.to_string().contains("R-N24"));
}

#[test]
fn cert_parse_requires_end_line() {
    let text = format!("{MAGIC}\ntheorem 0\n");
    let err = Certificate::parse(&text).expect_err("missing end must be refused");
    assert!(matches!(err, Error::Truncated), "got {err}");
}

#[test]
fn cert_parse_rejects_records_after_end() {
    // Two `end` lines: the loop stops at the first, `lines.last()` is still
    // `end`, so the extra-record guard fires rather than the last-line check.
    let text = format!("{MAGIC}\ntheorem 0\nend\nend\n");
    let err = Certificate::parse(&text).expect_err("two end lines must be refused");
    assert!(matches!(err, Error::TrailingGarbage), "got {err}");
    assert!(err.to_string().contains("R-N23"));
}

#[test]
fn cert_parse_rejects_non_canonical_order() {
    let x = var(8, "x");
    let term = eq_of(x.clone(), x).render();
    // Two refl steps with identical conclusions, written out of id order; the
    // canonical rendering sorts by id, so this input cannot round-trip.
    let text = format!("{MAGIC}\ntheorem 0\nstep 1 refl - {term}\nstep 0 refl - {term}\nend\n");
    let err = Certificate::parse(&text).expect_err("non-canonical step order must be refused");
    assert!(matches!(err, Error::NonCanonicalCertificate), "got {err}");
    assert!(err.to_string().contains("R-N39"));
}

#[test]
fn cert_parse_refl_requires_dash() {
    let x = var(8, "x");
    let term = eq_of(x.clone(), x).render();
    let text = format!("{MAGIC}\ntheorem 0\nstep 0 refl 5 {term}\nend\n");
    let err = Certificate::parse(&text).expect_err("refl with a premise field must be refused");
    match err {
        Error::MalformedCertificate(m) => {
            assert_eq!(m, "refl takes '-' where premises would go")
        }
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_parse_blob_length_mismatch() {
    let zero = "0".repeat(64);
    let text = format!("{MAGIC}\ntheorem 0\nblob cnf {zero} 2 00\nend\n");
    let err = Certificate::parse(&text).expect_err("declared length must match payload");
    match err {
        Error::BlobLengthMismatch { declared, actual } => {
            assert_eq!((declared, actual), (2, 1))
        }
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_parse_blob_digest_mismatch() {
    let zero = "0".repeat(64);
    let text = format!("{MAGIC}\ntheorem 0\nblob cnf {zero} 1 ff\nend\n");
    let err = Certificate::parse(&text).expect_err("declared digest must name the bytes");
    assert!(matches!(err, Error::BlobDigestMismatch(_)), "got {err}");
    assert!(err.to_string().contains("R-N33"));
}

#[test]
fn cert_parse_missing_field() {
    // `step ` with no fields at all.
    let text = format!("{MAGIC}\ntheorem 0\nstep \nend\n");
    let err = Certificate::parse(&text).expect_err("an empty step record must be refused");
    match err {
        Error::MalformedCertificate(m) => assert_eq!(m, "missing field"),
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_parse_empty_field() {
    let x = var(8, "x");
    let term = eq_of(x.clone(), x).render();
    // Two spaces after `step` leave an empty first field.
    let text = format!("{MAGIC}\ntheorem 0\nstep  0 refl - {term}\nend\n");
    let err = Certificate::parse(&text).expect_err("an empty field separator must be refused");
    match err {
        Error::MalformedCertificate(m) => assert_eq!(m, "empty field"),
        other => panic!("got {other}"),
    }
}

#[test]
fn cert_parse_rejects_non_canonical_u32() {
    let text = format!("{MAGIC}\ntheorem 01\nend\n");
    let err = Certificate::parse(&text).expect_err("a leading zero is not canonical");
    assert!(matches!(err, Error::BadNumber(_)), "got {err}");
    assert!(err.to_string().contains("R-N08"));
}

#[test]
fn cert_parse_rejects_non_canonical_usize() {
    let zero = "0".repeat(64);
    let text = format!("{MAGIC}\ntheorem 0\nblob cnf {zero} 01 00\nend\n");
    let err = Certificate::parse(&text).expect_err("a leading zero length is not canonical");
    assert!(matches!(err, Error::BadNumber(_)), "got {err}");
    assert!(err.to_string().contains("R-N08"));
}

// ---------------------------------------------------------------------------
// O9.3 bit-blaster refusal sites.
//
// Each test below targets one `Err(..)` expression in `src/native/bitblast.rs`
// that the native refusal-mutation harness (`bin mutate_native`) reported as
// surviving. The assertion names the `Error` variant and message the guarded
// branch produces, so each test maps to a source line.
//
// Six sites are unreachable through the public API (`bitblast` and the strict
// DIMACS parser are the only entry points) and are recorded as equivalent
// mutants instead of tested:
//   * line 151 (`input is not the canonical DIMACS rendering`): every earlier
//     check in `parse_dimacs` already forces the input to consist solely of
//     canonical decimal fields separated by single spaces, one clause per
//     line, each terminated by `0`, with the declared counts matching. Because
//     `to_dimacs` re-renders exactly those same values, an accepted input is
//     always byte-identical to its rendering, so this comparison cannot differ.
//   * lines 364, 375 and 397 (`WidthMismatch` in `bits`/`bool_lit`): `bitblast`
//     calls `Term::validate` first, which already refuses any `add`/`sub`/`eq`
//     whose operand widths differ from each other or from the declared width
//     (`logic.rs`, R-N05). `bits` therefore always returns exactly `width` bits
//     for a validated operand, so these re-checks cannot fire.
//   * lines 382 and 404 (`SortMismatch` catch-alls in `bits` and `bool_lit`):
//     the same `validate` pass refuses any Boolean-sorted operand where a word
//     is required and any word-sorted proposition where a Boolean is required,
//     so neither catch-all is reachable from a value that `bitblast` accepts.
// ---------------------------------------------------------------------------

fn assert_bad_dimacs(input: &[u8], expected: &str) {
    match tekmerion::native::Cnf::parse_dimacs(input) {
        Err(Error::BadDimacs(msg)) => assert!(
            msg.contains(expected),
            "expected BadDimacs containing {expected:?} for {input:?}, got {msg:?}"
        ),
        Err(other) => panic!("expected BadDimacs {expected:?} for {input:?}, got {other:?}"),
        Ok(cnf) => panic!("expected BadDimacs {expected:?} for {input:?}, parsed {cnf:?}"),
    }
}

#[test]
fn dimacs_refuses_empty_input() {
    // line 76: a lone newline is the only length-1 input that ends in `\n`.
    assert_bad_dimacs(b"\n", "empty input");
}

#[test]
fn dimacs_refuses_extra_header_fields() {
    // line 94: the header is exactly `p cnf <vars> <clauses>`.
    assert_bad_dimacs(b"p cnf 1 0 extra\n", "extra header fields");
}

#[test]
fn dimacs_refuses_too_many_variables() {
    // line 99: `MAX_VARS` is `i32::MAX`; one more must be refused, not allocated.
    assert_bad_dimacs(b"p cnf 2147483648 0\n", "too many variables");
}

#[test]
fn dimacs_refuses_too_many_clauses() {
    // line 102: `MAX_CLAUSES` is 4_000_000; one more must be refused.
    assert_bad_dimacs(b"p cnf 1 4000001\n", "too many clauses");
}

#[test]
fn dimacs_refuses_tokens_after_clause_terminator() {
    // line 114: nothing may follow the terminating `0` on a clause line.
    assert_bad_dimacs(b"p cnf 1 1\n1 0 1\n", "tokens after clause terminator");
}

#[test]
fn dimacs_refuses_literal_beyond_variable_count() {
    // line 123: a literal may not exceed the declared variable count.
    assert_bad_dimacs(b"p cnf 1 1\n2 0\n", "exceeds variable count");
}

#[test]
fn dimacs_refuses_unterminated_clause() {
    // line 131: every clause line must end in `0`.
    assert_bad_dimacs(b"p cnf 1 1\n1\n", "not terminated by 0");
}

#[test]
fn dimacs_refuses_more_clauses_than_declared() {
    // line 136: a clause line beyond the declared count is refused.
    assert_bad_dimacs(b"p cnf 1 0\n1 0\n", "more clauses than declared");
}

#[test]
fn dimacs_refuses_fewer_clauses_than_declared() {
    // line 141: the file must contain exactly the declared clause count.
    assert_bad_dimacs(b"p cnf 1 2\n1 0\n", "declared 2 clauses, found 1");
}

#[test]
fn dimacs_refuses_non_canonical_variable_count() {
    // line 162: `parse_canonical_u32` rejects a leading zero in the header.
    assert_bad_dimacs(b"p cnf 01 0\n", "bad variable count");
}

#[test]
fn dimacs_refuses_non_canonical_clause_count() {
    // line 171: `parse_canonical_usize` rejects a leading zero in the header.
    assert_bad_dimacs(b"p cnf 1 01\n", "bad clause count");
}

#[test]
fn bitblast_refuses_non_boolean_proposition() {
    // line 197: the top-level proposition must have sort `Bool`.
    let err = tekmerion::native::bitblast(&var(8, "x"))
        .expect_err("a bit-vector is not a Boolean proposition");
    assert_eq!(
        err,
        Error::SortMismatch {
            expected: "Bool",
            found: "BitVec",
        }
    );
}
