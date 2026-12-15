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
//! 2. Three inputs that the Rust checker accepts but the Lean `Ale04.checkStr`
//!    rejects are constructed and pinned as boundary witnesses. They are
//!    defects of the refinement statement as currently worded, not wins: the
//!    refinement obligation must either exclude them (assumptions) or the Rust
//!    checker / Lean model must be aligned (named missing steps in
//!    `research/receipts/xcii627-rust-refinement.md`).

use std::fs;
use std::path::Path;

use tekmerion::native::{check, check_lrat, Blob, BlobKind, Certificate, Rule, Step, Term};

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
fn boundary_witnesses_accepted_by_rust_rejected_by_lean_model() {
    // (a) Forward reference: step 1 names premise 2. Rust builds a Kahn
    // topological order [2, 1] and accepts; `Ale04.checkedB` checks the step
    // list in ascending id order and requires the premise in the prefix.
    let x = Term::var(8, "x").expect("var");
    let eqxx = Term::eq(x.clone(), x).expect("eq");
    let forward = Certificate::new(
        1,
        vec![Step::sym(1, 2, eqxx.clone()), Step::refl(2, eqxx)],
        vec![],
    )
    .expect("acyclic forward reference is structurally valid");
    assert_eq!(
        check(&forward)
            .expect("Rust accepts the acyclic forward reference")
            .proposition()
            .render(),
        "(eq bv8 (var bv8 x) (var bv8 x))"
    );
    assert!(forward
        .steps()
        .iter()
        .any(|s| s.premises().iter().any(|p| *p >= s.id())));

    // (b) LRAT trailing space after the final hint terminator. Rust's token
    // splitter accepts `...0 \n`; `G2.parseFile`'s `fieldsOn SP` rejects the
    // empty trailing field.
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
    assert!(check(&Certificate::parse(&trailing).expect("Rust parses")).is_ok());

    // (c) Empty deletion record `d 0`. Rust's `parse_ids` returns an empty list
    // and treats it as a no-op deletion; `G2.parseDel` refuses an empty list.
    let empty_del = rewrite_lrat(&cert, |s| format!("d 0\n{s}"));
    assert!(check(&Certificate::parse(&empty_del).expect("Rust parses")).is_ok());

    // Direct LRAT witnesses on the one-clause CNF `[[]]` (the bitblast of `true`).
    let cnf = tekmerion::native::bitblast(&Term::Bool(true)).expect("bitblast true");
    assert!(check_lrat(&cnf, "2 0 1 0\n").is_ok());
    assert!(
        check_lrat(&cnf, "2 0 1 0 \n").is_ok(),
        "trailing space accepted"
    );
    assert!(
        check_lrat(&cnf, "d 0\n2 0 1 0\n").is_ok(),
        "empty deletion accepted"
    );
}
