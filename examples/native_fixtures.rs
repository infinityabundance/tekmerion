//! Offline fixture generator for the native checker.
//!
//! This binary *proposes* CNF and certificate bytes. It is not part of the checker
//! path and is never invoked by `cargo test`.
//!
//! ```text
//! cargo run --offline --example native_fixtures -- cnf add_comm_8 out.cnf
//! cadical --lrat --binary=false --plain out.cnf out.lrat
//! cargo run --offline --example native_fixtures -- cert add_comm_8 out.cnf out.lrat out.cert
//! cargo run --offline --example native_fixtures -- extract out.cert out.cnf out.lrat
//! cargo run --offline --example native_fixtures -- perturb out.cert perturbed.cert
//! ```
//!
//! `extract` reads a committed certificate and writes the CNF and LRAT blobs it
//! names, byte for byte. `perturb` re-hexes the LRAT blob after changing one
//! antecedent to a syntactically valid but wrong clause id; it exists only for
//! the independent cross-check in `tests/native_crosscheck.sh`.

use std::env;
use std::fs;
use std::time::Instant;

use tekmerion::native::{bitblast, check, Blob, BlobKind, Certificate, Rule, Step, Term};

fn var(width: u32, name: &str) -> Term {
    Term::var(width, name).expect("valid variable")
}

fn proposition(name: &str) -> Term {
    match name {
        // 8-bit addition is commutative.
        "add_comm_8" => {
            let x = var(8, "x");
            let y = var(8, "y");
            let lhs = Term::add(x.clone(), y.clone()).expect("well-sorted");
            let rhs = Term::add(y, x).expect("well-sorted");
            Term::eq(lhs, rhs).expect("well-sorted")
        }
        // 64-bit: (x + y) - y = x. The side condition is vacuous under modulo
        // 2^64 semantics; the carry out is discarded by definition.
        "sub_add_64" => {
            let x = var(64, "x");
            let y = var(64, "y");
            let sum = Term::add(x.clone(), y.clone()).expect("well-sorted");
            let dif = Term::sub(sum, y).expect("well-sorted");
            Term::eq(dif, x).expect("well-sorted")
        }
        other => panic!("unknown identity {other}"),
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: native_fixtures cnf <name> <out.cnf> | cert <name> <cnf> <lrat> <out.cert> | extract <cert> <cnf-out> <lrat-out> | perturb <cert-in> <cert-out> | check <cert> [reps]");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "cnf" => {
            let prop = proposition(&args[2]);
            let cnf = bitblast(&prop).expect("bit-blast");
            fs::write(&args[3], cnf.to_dimacs()).expect("write CNF");
            println!("{}", prop.render());
        }
        "cert" => {
            let prop = proposition(&args[2]);
            let cnf_bytes = fs::read(&args[3]).expect("read CNF");
            let lrat_bytes = fs::read(&args[4]).expect("read LRAT");
            let cnf = Blob::new(BlobKind::Cnf, cnf_bytes);
            let lrat = Blob::new(BlobKind::Lrat, lrat_bytes);
            let step = Step::bitblast(0, cnf.digest(), lrat.digest(), prop.clone());
            let cert = Certificate::new(0, vec![step], vec![cnf, lrat]).expect("valid certificate");
            fs::write(&args[5], cert.render()).expect("write certificate");
            println!("{}", prop.render());
        }
        "extract" => {
            let text = fs::read_to_string(&args[2]).expect("read certificate");
            let cert = Certificate::parse(&text).expect("certificate parses");
            let (cnf_digest, lrat_digest) = cert
                .steps()
                .iter()
                .find_map(|step| match step.rule() {
                    Rule::Bitblast { cnf, lrat } => Some((*cnf, *lrat)),
                    _ => None,
                })
                .expect("a bitblast step");
            let cnf = cert
                .blob(cnf_digest, BlobKind::Cnf)
                .expect("referenced CNF blob");
            let lrat = cert
                .blob(lrat_digest, BlobKind::Lrat)
                .expect("referenced LRAT blob");
            fs::write(&args[3], cnf.bytes()).expect("write CNF");
            fs::write(&args[4], lrat.bytes()).expect("write LRAT");
            println!("cnf {} {} bytes", cnf.digest().hex(), cnf.bytes().len());
            println!("lrat {} {} bytes", lrat.digest().hex(), lrat.bytes().len());
        }
        "perturb" => {
            let text = fs::read_to_string(&args[2]).expect("read certificate");
            let cert = Certificate::parse(&text).expect("certificate parses");
            let target = cert
                .blobs()
                .iter()
                .find(|blob| blob.kind() == BlobKind::Lrat)
                .expect("an LRAT blob");
            let old_digest = target.digest();
            let new_blob = Blob::new(BlobKind::Lrat, perturb_lrat(target.bytes()));
            let new_digest = new_blob.digest();
            let steps: Vec<Step> = cert
                .steps()
                .iter()
                .map(|step| match step.rule() {
                    Rule::Bitblast { cnf, lrat } => {
                        let lrat = if *lrat == old_digest {
                            new_digest
                        } else {
                            *lrat
                        };
                        Step::bitblast(step.id(), *cnf, lrat, step.conclusion().clone())
                    }
                    _ => step.clone(),
                })
                .collect();
            let blobs: Vec<Blob> = cert
                .blobs()
                .iter()
                .filter(|blob| blob.digest() != old_digest)
                .cloned()
                .chain(std::iter::once(new_blob))
                .collect();
            let perturbed = Certificate::new(cert.theorem_id(), steps, blobs)
                .expect("rebuilt certificate is structurally valid");
            fs::write(&args[3], perturbed.render()).expect("write certificate");
            println!(
                "perturbed lrat {} -> {}",
                old_digest.hex(),
                new_digest.hex()
            );
        }
        "check" => {
            let text = fs::read_to_string(&args[2]).expect("read certificate");
            let repetitions: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
            let cert = Certificate::parse(&text).expect("certificate parses");
            let start = Instant::now();
            let mut theorem = None;
            for _ in 0..repetitions {
                theorem = Some(check(&cert).expect("certificate checks"));
            }
            let elapsed = start.elapsed();
            let theorem = theorem.expect("at least one repetition");
            println!("proposition: {}", theorem.render());
            println!("digest: {}", theorem.digest());
            println!(
                "checks: {} total: {:?} mean: {:?}",
                repetitions,
                elapsed,
                elapsed / repetitions
            );
        }
        other => panic!("unknown mode {other}"),
    }
}

/// Point the first antecedent of the empty-clause derivation at CNF clause 1.
/// The record stays syntactically valid (a positive clause id), but the hint no
/// longer propagates to a conflict, so every sound checker must refuse it.
fn perturb_lrat(bytes: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).expect("LRAT is UTF-8");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let index = lines
        .iter()
        .rposition(|line| {
            let mut fields = line.split(' ');
            matches!((fields.next(), fields.next()), (Some(id), Some("0")) if id != "d")
        })
        .expect("an empty-clause addition");
    let mut fields: Vec<String> = lines[index].split(' ').map(str::to_string).collect();
    assert!(
        fields.len() > 3,
        "the empty-clause record has an antecedent to perturb"
    );
    fields[2] = "1".to_string();
    lines[index] = fields.join(" ");
    let mut out = lines.join("\n");
    out.push('\n');
    out.into_bytes()
}
