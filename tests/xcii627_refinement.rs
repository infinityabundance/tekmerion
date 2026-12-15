//! T11.104.13: executable correspondence checks for the native checker.
//!
//! This file is **not** a refinement proof. It records, on concrete inputs, the
//! parts of the Lean model (`verification/tnps/Ale04.lean` + `G2More.lean` +
//! `ProdEnc.lean` + `Ale02.lean`) that can be checked by execution:
//!
//! 1. The two committed certificates are accepted by the Rust checker and
//!    return the exact proposition that the Lean `Ale04.checkStr` returned when
//!    run on the same bytes (translated by `nameNat`); the Lean output is
//!    quoted in the assertions. The fixtures also satisfy the two syntactic
//!    assumptions the model uses in that comparison: premises precede their
//!    conclusions in id order, and the LRAT payload is canonical (no trailing
//!    spaces, no empty deletion record).
//! 2. Three inputs that the Rust checker used to accept while the Lean
//!    `Ale04.checkStr` rejects them (forward premise reference, LRAT trailing
//!    space, empty LRAT deletion `d 0`) are now pinned as **rejections** in Rust
//!    too. They were the three known divergences of
//!    `research/receipts/xcii627-rust-refinement.md`; see
//!    `research/receipts/xcii651-rust-checker-alignment.md`.

use std::fs;
use std::path::Path;

use tekmerion::native::{
    check, check_lrat, Blob, BlobKind, Certificate, Cnf, Error, LratError, Rule, Step, Term,
};

fn fixture_text(name: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("native")
            .join(name),
    )
    .expect("read fixture")
}

/// The injective positional encoding of `Ale04.nameNat` (`encBase = 2^32 + 1`).
/// The fixture names are one character, so `u128` is ample; overflow is an
/// explicit panic rather than a silent wrap.
fn name_nat(name: &str) -> u128 {
    const BASE: u128 = 4_294_967_297;
    let mut acc: u128 = 0;
    for c in name.chars().rev() {
        let code = c as u32 as u128;
        acc = (code + 1)
            .checked_add(acc.checked_mul(BASE).expect("nameNat overflow in fixture"))
            .expect("nameNat overflow in fixture");
    }
    acc
}

/// Render a Rust `Term` in the printed syntax of the Lean `Tnps.Term` that
/// `Ale04.toTnps` produces (variable names mapped to `name_nat`).
fn model_term(term: &Term) -> String {
    model_term_child(term, false)
}

fn model_term_child(term: &Term, child: bool) -> String {
    let body = match term {
        Term::Bool(true) => "Term.tru".to_string(),
        Term::Bool(false) => "Term.fls".to_string(),
        Term::Not(inner) => format!("Term.not {}", model_term_child(inner, true)),
        Term::Eq { width, left, right } => format!(
            "Term.eq {width} {} {}",
            model_term_child(left, true),
            model_term_child(right, true)
        ),
        Term::Add { width, left, right } => format!(
            "Term.add {width} {} {}",
            model_term_child(left, true),
            model_term_child(right, true)
        ),
        Term::Sub { width, left, right } => format!(
            "Term.sub {width} {} {}",
            model_term_child(left, true),
            model_term_child(right, true)
        ),
        Term::Var { width, name } => format!("Term.var {width} {}", name_nat(name)),
        Term::Const { width, value } => format!("Term.const {width} {value}"),
    };
    if child {
        format!("({body})")
    } else {
        body
    }
}

fn lrat_blob(cert: &Certificate) -> &Blob {
    cert.blobs()
        .iter()
        .find(|b| b.kind() == BlobKind::Lrat)
        .expect("fixture has an LRAT blob")
}

/// Rebuild the certificate after rewriting the LRAT payload, recomputing both
/// the blob digest and the bitblast step's declared LRAT digest.
fn rewrite_lrat(cert: &Certificate, f: impl FnOnce(&str) -> String) -> String {
    let target = lrat_blob(cert);
    let old = target.digest();
    let text = std::str::from_utf8(target.bytes()).expect("fixture LRAT is UTF-8");
    let new_blob = Blob::new(BlobKind::Lrat, f(text).into_bytes());
    let new_digest = new_blob.digest();
    let steps: Vec<Step> = cert
        .steps()
        .iter()
        .map(|s| match s.rule() {
            Rule::Bitblast { cnf, lrat } => Step::bitblast(
                s.id(),
                *cnf,
                if *lrat == old { new_digest } else { *lrat },
                s.conclusion().clone(),
            ),
            _ => s.clone(),
        })
        .collect();
    let blobs: Vec<Blob> = cert
        .blobs()
        .iter()
        .filter(|b| b.digest() != old)
        .cloned()
        .chain(std::iter::once(new_blob))
        .collect();
    Certificate::new(cert.theorem_id(), steps, blobs)
        .expect("rebuilt certificate is structurally valid")
        .render()
}

#[test]
fn committed_fixtures_match_the_lean_check_str_statements() {
    let cases = [
        (
            "add_comm_8.cert",
            "Term.eq 8 (Term.add 8 (Term.var 8 121) (Term.var 8 122)) \
             (Term.add 8 (Term.var 8 122) (Term.var 8 121))",
        ),
        (
            "sub_add_64.cert",
            "Term.eq 64 (Term.sub 64 (Term.add 64 (Term.var 64 121) (Term.var 64 122)) \
             (Term.var 64 122)) (Term.var 64 121)",
        ),
    ];
    for (name, expected) in cases {
        let text = fixture_text(name);
        let cert = Certificate::parse(&text).expect("fixture parses");
        let theorem = check(&cert).expect("fixture is accepted");
        let translated = model_term(theorem.proposition());
        let expected = expected.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            translated, expected,
            "{name}: Rust proposition translated by nameNat differs from Lean checkStr"
        );

        // Premises resolve to earlier ids in these certificates, which is the
        // input-order precondition of `Ale04.checkedB`.
        for step in cert.steps() {
            for premise in step.premises() {
                assert!(
                    *premise < step.id(),
                    "{name}: premise {premise} is not before step {}",
                    step.id()
                );
            }
        }

        // The LRAT payload of the fixtures is in the canonical Lean grammar:
        // no trailing/leading/double space and no empty deletion record.
        let lrat = std::str::from_utf8(lrat_blob(&cert).bytes()).expect("UTF-8 LRAT");
        for (i, line) in lrat.lines().enumerate() {
            assert!(!line.is_empty(), "{name}: empty LRAT line {}", i + 1);
            assert!(
                !line.starts_with(' ') && !line.ends_with(' ') && !line.contains("  "),
                "{name}: non-canonical LRAT spacing at line {}",
                i + 1
            );
            assert!(
                line != "d 0" && !line.ends_with(" d 0"),
                "{name}: empty deletion record at line {}",
                i + 1
            );
        }
    }
}

#[test]
fn boundary_witnesses_rejected_by_rust_and_lean_model() {
    // (a) Forward reference: step 1 names premise 2. This is structurally an
    // acyclic certificate, but Lean `Ale04.checkedB` checks steps in ascending
    // id order and requires premises to be in the checked prefix, so Rust must
    // reject it too.
    let x = Term::var(8, "x").expect("var");
    let eqxx = Term::eq(x.clone(), x).expect("eq");
    let forward = Certificate::new(
        1,
        vec![Step::sym(1, 2, eqxx.clone()), Step::refl(2, eqxx.clone())],
        vec![],
    )
    .expect("acyclic forward reference is structurally valid");
    let err = check(&forward).expect_err("Rust must reject the forward premise reference");
    assert!(matches!(err, Error::DanglingRef(2)), "got {err}");
    println!("forward reference (rust): REJECT: {err}");

    // Valid backward-reference controls remain accepted.
    let backward = Certificate::new(
        2,
        vec![Step::refl(1, eqxx.clone()), Step::sym(2, 1, eqxx.clone())],
        vec![],
    )
    .expect("backward reference is structurally valid");
    assert_eq!(
        check(&backward)
            .expect("backward premise reference is accepted")
            .proposition()
            .render(),
        "(eq bv8 (var bv8 x) (var bv8 x))"
    );

    // (b) LRAT trailing space after the final hint terminator. `G2.parseFile`'s
    // `fieldsOn SP` rejects the empty trailing field, so Rust rejects it too.
    let base = fixture_text("add_comm_8.cert");
    let cert = Certificate::parse(&base).expect("fixture parses");
    let trailing = rewrite_lrat(&cert, |s| {
        let mut out = String::new();
        for (i, line) in s.lines().enumerate() {
            out.push_str(line);
            if i == 0 {
                out.push(' ');
            }
            out.push('\n');
        }
        out
    });
    let err = check(&Certificate::parse(&trailing).expect("Rust parses the container"))
        .expect_err("Rust must reject an LRAT line with trailing space");
    assert!(
        matches!(err, Error::Lrat(LratError::Malformed { line: 1, .. })),
        "got {err}"
    );
    println!("lrat trailing space (rust): REJECT: {err}");

    // (c) Empty deletion record `d 0`. `G2.parseDel` refuses an empty list, so
    // Rust does too.
    let empty_del = rewrite_lrat(&cert, |s| format!("d 0\n{s}"));
    let err = check(&Certificate::parse(&empty_del).expect("Rust parses the container"))
        .expect_err("Rust must reject an empty LRAT deletion list");
    assert!(
        matches!(err, Error::Lrat(LratError::Malformed { line: 1, .. })),
        "got {err}"
    );
    println!("lrat empty deletion (rust): REJECT: {err}");

    // Direct LRAT witnesses on the one-clause CNF `[[]]` (the bitblast of `true`).
    let cnf = tekmerion::native::bitblast(&Term::Bool(true)).expect("bitblast true");
    assert!(check_lrat(&cnf, "2 0 1 0\n").is_ok());
    let err = check_lrat(&cnf, "2 0 1 0 \n").expect_err("trailing space rejected");
    assert!(
        matches!(err, LratError::Malformed { line: 1, .. }),
        "got {err}"
    );
    let err = check_lrat(&cnf, "d 0\n2 0 1 0\n").expect_err("empty deletion rejected");
    assert!(
        matches!(err, LratError::Malformed { line: 1, .. }),
        "got {err}"
    );

    // A non-empty deletion list is still valid: deleting the unused clause 1
    // leaves the refutation intact.
    let deletion_cnf = Cnf::parse_dimacs(b"p cnf 2 3\n1 2 0\n-1 2 0\n-2 0\n").expect("small CNF");
    assert!(check_lrat(&deletion_cnf, "4 1 0 3 1 0\nd 1 0\n5 0 4 3 2 0\n").is_ok());

    // No known Rust-accepted / Lean-rejected divergence remains in this file.
}
