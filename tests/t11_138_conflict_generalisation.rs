//! T11.138.T2: conflict generalisation, cross-residue grouping, forced-binary
//! probing and non-binary affine elimination over the committed refusal dump.
//!
//! Native Rust only; no Python, no network. The tests:
//!   * check the refusal fixture is byte-identical to the receipt capture;
//!   * run `branch_elim --mode conflict` on the 6-binary-atom refusal dump and
//!     require the cross-residue fact `carry_s67 + carry_s78 = 1`, the
//!     forced-binary facts (including the previously missing `245 = 0`), an
//!     independently re-verified minimal sufficient-cause explanation for
//!     every excluded assignment, the identity-verified non-binary affine
//!     elimination, and a verified exact modular closure certificate;
//!   * verify the certificate by independently reconstructing every row and
//!     recomputing the residual minus the emitted combination with exact
//!     `BigRat` arithmetic;
//!   * exercise synthetic dumps with arbitrary atom names for cross-residue
//!     grouping, failed-literal probing and non-binary affine elimination.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::json::{self, Json};

const FIXTURE: &str = "tests/fixtures/t11_138/tomont_refusal_dump.txt";
const RECEIPT: &str = "research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt";
const FIXTURE_SHA256: &str = "768517c9f788496c576b6aa99bade28af747817f1c9fd85a1ed2d5c665ab4ef1";
const TIMEOUT_FIXTURE: &str = "tests/fixtures/t11_138/tomont_timeout_dump.txt";
const TIMEOUT_RECEIPT: &str =
    "research/receipts/t11_138_timeout_measurements/tomont_timeout_dump.txt";
const TIMEOUT_FIXTURE_SHA256: &str =
    "8a9fef9678a8a9234cbe04d8a7bcefa4f5de6d5154166f0df5460a5df49bd0c2";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_branch_elim")
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    let output = command.output().expect("run branch_elim");
    Output {
        code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn parse_json(text: &str) -> Json {
    json::parse(text.trim().as_bytes())
        .unwrap_or_else(|error| panic!("expected JSON: {error}\n{text}"))
}

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn i64_field(value: &Json, key: &str) -> Option<i64> {
    value.get(key).and_then(Json::as_i64)
}

fn parse_rat(text: &str) -> BigRat {
    if let Some((num, den)) = text.split_once('/') {
        let numerator =
            BigInt::from_decimal(num).unwrap_or_else(|| panic!("bad rational numerator {text:?}"));
        let denominator = BigInt::from_decimal(den)
            .unwrap_or_else(|| panic!("bad rational denominator {text:?}"));
        BigRat::new(numerator, denominator)
    } else {
        BigRat::from_int(
            &BigInt::from_decimal(text).unwrap_or_else(|| panic!("bad integer {text:?}")),
        )
    }
}

#[derive(Clone, Debug)]
struct ExactRow {
    terms: BTreeMap<i64, BigRat>,
    constant: BigRat,
}

fn parse_dump(text: &str) -> (Vec<ExactRow>, ExactRow) {
    let mut rows: Vec<ExactRow> = Vec::new();
    let mut residual: Option<ExactRow> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("row ") {
            let mut parts = rest.split_whitespace();
            let _id = parts.next().expect("row id");
            let c = parts.next().expect("row constant");
            let constant = parse_rat(c.strip_prefix("c=").expect("c= prefix"));
            let mut terms = BTreeMap::new();
            for token in parts {
                let (atom_text, coeff_text) = token.split_once(':').expect("dump term");
                let atom: i64 = atom_text.parse().expect("dump atom");
                assert!(terms.insert(atom, parse_rat(coeff_text)).is_none());
            }
            rows.push(ExactRow { terms, constant });
        } else if let Some(rest) = line.strip_prefix("residual ") {
            let mut parts = rest.split_whitespace();
            let c = parts.next().expect("residual constant");
            let constant = parse_rat(c.strip_prefix("c=").expect("c= prefix"));
            let mut terms = BTreeMap::new();
            for token in parts {
                let (atom_text, coeff_text) = token.split_once(':').expect("residual term");
                let atom: i64 = atom_text.parse().expect("residual atom");
                assert!(terms.insert(atom, parse_rat(coeff_text)).is_none());
            }
            residual = Some(ExactRow { terms, constant });
        }
    }
    (rows, residual.expect("dump residual line"))
}

fn row_from_json(row: &Json) -> ExactRow {
    let constant = parse_rat(str_field(row, "constant").expect("row constant"));
    let terms_json = row
        .get("terms")
        .and_then(Json::as_array)
        .expect("row terms");
    let mut terms = BTreeMap::new();
    for term in terms_json {
        let atom = i64_field(term, "atom").expect("term atom");
        let coefficient = parse_rat(str_field(term, "coefficient").expect("term coefficient"));
        assert!(terms.insert(atom, coefficient).is_none());
    }
    ExactRow { terms, constant }
}

fn is_divisible(value: &BigRat, modulus: &BigInt) -> bool {
    value.denominator() == &BigInt::one() && value.numerator().floor_mod(modulus).is_zero()
}

fn verify_extended_certificate(doc: &Json, dump_text: &str) -> (usize, usize, usize, bool) {
    let (dump_rows, residual) = parse_dump(dump_text);
    let facts = doc
        .get("group_facts")
        .and_then(Json::as_array)
        .expect("group facts");
    let mut all_rows: Vec<ExactRow> = dump_rows.clone();
    let dump_row_count = dump_rows.len();
    for fact in facts {
        all_rows.push(row_from_json(fact.get("row").expect("fact row")));
    }
    assert_eq!(
        all_rows.len() as u64,
        u64_field(doc.get("rows_summary").expect("rows summary"), "rows_after")
            .expect("rows_after")
    );
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(bool_field(closure, "closed"), Some(true));
    assert_eq!(
        str_field(closure, "status"),
        Some("closed_by_exact_modular_row_combination")
    );
    let verification = closure
        .get("certificate_verification")
        .expect("certificate verification");
    for key in [
        "all_ok",
        "multipliers_are_integers",
        "row_indices_valid",
        "rows_valid",
        "recomputed_combination_identity",
        "residual_minus_combination_divisible_by_modulus",
        "constant_divisible_by_modulus",
    ] {
        assert_eq!(
            bool_field(verification, key),
            Some(true),
            "certificate field {key}"
        );
    }
    let modulus_text = str_field(
        doc.get("candidate_modulus").expect("candidate modulus"),
        "value",
    )
    .expect("modulus value");
    let modulus = BigInt::from_decimal(modulus_text).expect("modulus integer");
    let multiplier_entries = closure
        .get("multipliers")
        .and_then(Json::as_array)
        .expect("multipliers");
    assert!(!multiplier_entries.is_empty());
    let mut combination_terms: BTreeMap<i64, BigRat> = BTreeMap::new();
    let mut combination_constant = BigRat::zero();
    let mut referenced = 0usize;
    let mut referenced_fact_rows = 0usize;
    for entry in multiplier_entries {
        let row_id = u64_field(entry, "row_id").expect("row_id") as usize;
        assert!(row_id < all_rows.len(), "row id {row_id} out of range");
        let multiplier_text = str_field(entry, "multiplier").expect("multiplier");
        assert!(
            !multiplier_text.contains('/'),
            "multiplier {multiplier_text} is not an integer"
        );
        let multiplier =
            BigRat::from_int(&BigInt::from_decimal(multiplier_text).expect("integer multiplier"));
        let row = &all_rows[row_id];
        referenced += 1;
        if row_id >= dump_row_count {
            referenced_fact_rows += 1;
        }
        for (atom, coefficient) in row.terms.iter() {
            let product = coefficient.mul(&multiplier);
            let next = match combination_terms.get(atom) {
                Some(old) => old.add(&product),
                None => product,
            };
            if next.is_zero() {
                combination_terms.remove(atom);
            } else {
                combination_terms.insert(*atom, next);
            }
        }
        combination_constant = combination_constant.add(&row.constant.mul(&multiplier));
    }
    assert!(referenced >= 1);
    let mut difference_terms = residual.terms.clone();
    for (atom, coefficient) in combination_terms {
        let next = difference_terms
            .get(&atom)
            .cloned()
            .unwrap_or_else(BigRat::zero)
            .sub(&coefficient);
        if next.is_zero() {
            difference_terms.remove(&atom);
        } else {
            difference_terms.insert(atom, next);
        }
    }
    for (atom, coefficient) in difference_terms.iter() {
        assert!(
            is_divisible(coefficient, &modulus),
            "residual minus combination coefficient at atom {atom} is not divisible by modulus: {coefficient}"
        );
    }
    let difference_constant = residual.constant.sub(&combination_constant);
    assert!(
        is_divisible(&difference_constant, &modulus),
        "residual minus combination constant is not divisible by modulus: {difference_constant}"
    );
    let exact_zero = difference_terms.is_empty() && difference_constant.is_zero();
    (
        referenced,
        referenced_fact_rows,
        difference_terms.len(),
        exact_zero,
    )
}

fn fact_atoms(fact: &Json) -> Vec<i64> {
    fact.get("atoms")
        .and_then(Json::as_array)
        .expect("fact atoms")
        .iter()
        .map(|atom| atom.get("atom").and_then(Json::as_i64).expect("atom id"))
        .collect()
}

fn explanation_verified(fact: &Json) -> bool {
    let Some(excluded) = fact.get("excluded_assignments").and_then(Json::as_array) else {
        return false;
    };
    !excluded.is_empty()
        && excluded.iter().all(|entry| {
            entry
                .get("explanation")
                .map(|ex| {
                    bool_field(ex, "independently_verified") == Some(true)
                        && bool_field(ex, "minimal_by_single_deletion") == Some(true)
                        && ex
                            .get("premises")
                            .and_then(Json::as_array)
                            .map(|p| !p.is_empty())
                            .unwrap_or(false)
                })
                .unwrap_or(false)
        })
}

#[test]
fn t11_138_t2_refusal_dump_derives_cross_residue_and_forced_facts_and_closes() {
    let fixture = fs::read(repo_root().join(FIXTURE)).expect("read refusal fixture");
    let receipt = fs::read(repo_root().join(RECEIPT)).expect("read refusal receipt");
    assert_eq!(fixture, receipt);
    assert_eq!(fixture.len(), 57826);
    assert_eq!(tekmerion::tools::sha256::hex(&fixture), FIXTURE_SHA256);
    let text = String::from_utf8_lossy(&fixture);
    let header = text.lines().next().expect("header");
    assert!(header.contains("n_atoms=297"));
    assert!(header.contains("n_rows=315"));
    assert!(header.contains("bad=8"));
    assert!(header.contains("tag=split_refuse"));

    let out = run(&["--mode", "conflict", FIXTURE]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("conflict_generalisation"));
    assert_eq!(u64_field(&doc, "facts_derived"), Some(12));
    let facts = doc
        .get("group_facts")
        .and_then(Json::as_array)
        .expect("group facts");
    assert_eq!(facts.len(), 12);

    let mut shared_pairs: Vec<(Vec<i64>, i64)> = Vec::new();
    let mut forced: Vec<(i64, i64)> = Vec::new();
    for fact in facts {
        assert!(
            explanation_verified(fact),
            "every emitted fact must carry verified minimal sufficient-cause explanations: {fact:?}"
        );
        match str_field(fact, "kind") {
            Some("shared_sum") => {
                assert_eq!(u64_field(fact, "group_size"), Some(2));
                let atoms = fact_atoms(fact);
                let mut sorted = atoms.clone();
                sorted.sort_unstable();
                shared_pairs.push((sorted, i64_field(fact, "shared_sum").expect("shared sum")));
                let excluded = fact
                    .get("excluded_assignments")
                    .and_then(Json::as_array)
                    .expect("excluded");
                assert_eq!(excluded.len(), 2);
                let excluded_values: Vec<Vec<u64>> = excluded
                    .iter()
                    .map(|entry| {
                        entry
                            .get("values")
                            .and_then(Json::as_array)
                            .expect("values")
                            .iter()
                            .map(|v| v.as_u64().expect("assignment value"))
                            .collect()
                    })
                    .collect();
                assert!(excluded_values.contains(&vec![0, 0]));
                assert!(excluded_values.contains(&vec![1, 1]));
                // The two residues must differ (cross-residue fact).
                let residues: Vec<&str> = fact
                    .get("atom_residues")
                    .and_then(Json::as_array)
                    .expect("residues")
                    .iter()
                    .map(|entry| str_field(entry, "residue_mod_modulus").expect("residue"))
                    .collect();
                assert_eq!(residues.len(), 2);
                assert_ne!(residues[0], residues[1]);
                let row = row_from_json(fact.get("row").expect("fact row"));
                assert_eq!(row.terms.len(), 2);
                assert_eq!(row.constant, BigRat::from_int(&BigInt::from_i64(-1)));
            }
            Some("forced_binary") => {
                let atoms = fact_atoms(fact);
                assert_eq!(atoms.len(), 1);
                forced.push((
                    atoms[0],
                    i64_field(fact, "forced_value").expect("forced value"),
                ));
            }
            other => panic!("unexpected fact kind {other:?}"),
        }
    }
    assert!(
        shared_pairs.contains(&(vec![92, 99], 1)),
        "carry_s67 + carry_s78 = 1"
    );
    assert!(
        forced.contains(&(245, 0)),
        "atom 245 (word_and low mask) is forced to 0"
    );
    assert!(forced.contains(&(194, 0)));
    assert!(forced.contains(&(293, 0)));
    assert_eq!(forced.len(), 11);

    let clauses = doc
        .get("conflict_clauses")
        .and_then(Json::as_array)
        .expect("conflict clauses");
    assert!(clauses.len() >= 10);
    assert!(clauses.iter().all(|clause| clause
        .get("explanation")
        .map(|ex| bool_field(ex, "independently_verified") == Some(true))
        .unwrap_or(false)));

    let nonbinary = doc
        .get("nonbinary_affine_analysis")
        .expect("nonbinary analysis");
    let elimination = nonbinary
        .get("residual_elimination")
        .expect("residual elimination");
    assert_eq!(bool_field(elimination, "accepted"), Some(true));
    assert_eq!(bool_field(elimination, "identity_verified"), Some(true));
    let before = elimination.get("bad_counts_before").expect("before");
    let after = elimination.get("bad_counts_after").expect("after");
    assert_eq!(u64_field(before, "total"), Some(8));
    assert_eq!(u64_field(before, "nonbinary"), Some(2));
    assert!(u64_field(after, "total").expect("total") < u64_field(before, "total").expect("total"));
    assert!(
        u64_field(after, "nonbinary").expect("nb") <= u64_field(before, "nonbinary").expect("nb")
    );
    for entry in elimination
        .get("multipliers")
        .and_then(Json::as_array)
        .expect("elim multipliers")
    {
        assert!(!str_field(entry, "multiplier").unwrap().contains('/'));
    }

    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "explanations_verified"), Some(true));
    assert_eq!(
        bool_field(criterion, "affine_identity_verified"),
        Some(true)
    );
    assert_eq!(bool_field(criterion, "modular_closure_closed"), Some(true));
    assert_eq!(
        bool_field(criterion, "certificate_verification_all_ok"),
        Some(true)
    );
    assert_eq!(bool_field(criterion, "met"), Some(true));
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(u64_field(closure, "multiplier_count"), Some(18));
    let (referenced, referenced_fact_rows, _diff_terms, _exact_zero) =
        verify_extended_certificate(&doc, &text);
    assert!(referenced >= 12);
    assert!(referenced_fact_rows >= 1);
}

#[test]
fn t11_138_t2_timeout_state_dump_closes_with_verified_multipliers() {
    let fixture = fs::read(repo_root().join(TIMEOUT_FIXTURE)).expect("read timeout fixture");
    let receipt = fs::read(repo_root().join(TIMEOUT_RECEIPT)).expect("read timeout receipt");
    assert_eq!(fixture, receipt);
    assert_eq!(fixture.len(), 55673);
    assert_eq!(
        tekmerion::tools::sha256::hex(&fixture),
        TIMEOUT_FIXTURE_SHA256
    );
    let text = String::from_utf8_lossy(&fixture);
    let header = text.lines().next().expect("header");
    assert!(header.contains("n_atoms=295"));
    assert!(header.contains("n_rows=333"));
    assert!(header.contains("n_bounds=590"));
    assert!(header.contains("bad=10"));
    assert!(header.contains("split=10"));
    assert!(header.contains("forced=95"));
    assert!(header.contains("tag=timeout_signal_-11"));

    let out = run(&["--mode", "conflict", TIMEOUT_FIXTURE]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("conflict_generalisation"));
    assert_eq!(u64_field(&doc, "facts_derived"), Some(40));
    let facts = doc
        .get("group_facts")
        .and_then(Json::as_array)
        .expect("group facts");
    assert_eq!(facts.len(), 40);
    assert!(facts.iter().all(explanation_verified));
    let summary = doc.get("rows_summary").expect("rows summary");
    assert_eq!(u64_field(summary, "rows_before"), Some(333));
    assert_eq!(u64_field(summary, "rows_added"), Some(40));
    assert_eq!(u64_field(summary, "rows_after"), Some(373));
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(bool_field(closure, "closed"), Some(true));
    assert_eq!(u64_field(closure, "multiplier_count"), Some(9));
    assert_eq!(u64_field(closure, "new_residual_bad_count"), Some(0));
    assert_eq!(u64_field(closure, "new_residual_binary_bad_count"), Some(0));
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "explanations_verified"), Some(true));
    assert_eq!(
        bool_field(criterion, "certificate_verification_all_ok"),
        Some(true)
    );
    assert_eq!(bool_field(criterion, "modular_closure_closed"), Some(true));
    assert_eq!(bool_field(criterion, "met"), Some(true));
    let (referenced, referenced_fact_rows, _diff_terms, _exact_zero) =
        verify_extended_certificate(&doc, &text);
    assert_eq!(referenced, 9);
    assert!(referenced_fact_rows >= 1);
}

#[test]
fn t11_138_t2_conflict_inference_is_behavioural_with_arbitrary_names() {
    // Synthetic cross-residue pair: x + u = 1, y + v = 1, u + v = 1 with
    // x,y,u,v in 0..1; residual 2x + 3y + 5u with modulus candidate 5.
    // x and y have different residues (2 vs 3); bounds propagation refutes
    // (0,0) and (1,1), leaving x + y = 1. Atom names are arbitrary.
    let dump = "n_atoms=4 n_rows=3 n_bounds=8 bad=2 split=2 forced=0 tag=synthetic\n\
atom 0 &(zz_x)\n\
atom 1 &(qq_y)\n\
atom 2 &(mm_u)\n\
atom 3 &(nn_v)\n\
row 0 c=-1 0:1 2:1\n\
row 1 c=-1 1:1 3:1\n\
row 2 c=-1 2:1 3:1\n\
bound 0 0 0\n\
bound 1 0 1\n\
bound 2 1 0\n\
bound 3 1 1\n\
bound 4 2 0\n\
bound 5 2 1\n\
bound 6 3 0\n\
bound 7 3 1\n\
bad 0\n\
bad 1\n\
split 0\n\
split 1\n\
residual c=0 0:2 1:3 2:5\n";
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_138_conflict_{}.txt",
        std::process::id()
    ));
    fs::write(&path, dump).expect("write synthetic dump");
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "conflict"])
        .arg(&path)
        .output()
        .expect("run branch_elim");
    let _ = fs::remove_file(&path);
    assert!(
        output.status.success(),
        "branch_elim failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let doc = parse_json(&stdout);
    assert_eq!(u64_field(&doc, "facts_derived"), Some(1));
    let facts = doc
        .get("group_facts")
        .and_then(Json::as_array)
        .expect("facts");
    assert_eq!(facts.len(), 1);
    assert_eq!(str_field(&facts[0], "kind"), Some("shared_sum"));
    assert_eq!(i64_field(&facts[0], "shared_sum"), Some(1));
    assert_eq!(fact_atoms(&facts[0]), vec![0, 1]);
    assert!(explanation_verified(&facts[0]));

    // Failed-literal forced binary fact: t + z = 0 with z in 0..0, so t = 0.
    let forced_dump = "n_atoms=2 n_rows=1 n_bounds=4 bad=1 split=0 forced=0 tag=synthetic\n\
atom 0 &(tt_t)\n\
atom 1 &(yy_z)\n\
row 0 c=0 0:1 1:1\n\
bound 0 0 0\n\
bound 1 0 1\n\
bound 2 1 0\n\
bound 3 1 0\n\
bad 0\n\
residual c=0 0:1 1:5\n";
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_138_conflict_forced_{}.txt",
        std::process::id()
    ));
    fs::write(&path, forced_dump).expect("write forced dump");
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "conflict"])
        .arg(&path)
        .output()
        .expect("run branch_elim");
    let _ = fs::remove_file(&path);
    assert!(
        output.status.success(),
        "branch_elim failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let forced_doc = parse_json(&String::from_utf8_lossy(&output.stdout));
    let forced_facts = forced_doc
        .get("group_facts")
        .and_then(Json::as_array)
        .expect("forced facts");
    assert_eq!(forced_facts.len(), 1);
    assert_eq!(str_field(&forced_facts[0], "kind"), Some("forced_binary"));
    assert_eq!(fact_atoms(&forced_facts[0]), vec![0]);
    assert_eq!(i64_field(&forced_facts[0], "forced_value"), Some(0));
    assert!(explanation_verified(&forced_facts[0]));
    assert_eq!(
        bool_field(forced_doc.get("criterion").expect("criterion"), "met"),
        Some(true)
    );
}

#[test]
fn t11_138_t2_conflict_inference_has_no_name_or_literal_special_cases() {
    let source = fs::read_to_string(repo_root().join("src/tools/branch_explain.rs"))
        .expect("read branch_explain.rs");
    for needle in [
        "carry_s48",
        "carry_s37",
        "carry_s198",
        "sum_s37",
        "tomont_p384",
        "dev_real_p384",
        "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319",
    ] {
        assert!(
            !source.contains(needle),
            "branch_explain.rs must not special-case {needle:?}"
        );
    }
    let ocaml = fs::read_to_string(repo_root().join("tools/bridge_fwd_mont.ml"))
        .expect("read bridge_fwd_mont.ml");
    for needle in [
        "carry_s34",
        "carry_s35",
        "carry_s42",
        "carry_s45",
        "sum_s37",
        "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319",
    ] {
        assert!(
            !ocaml.contains(needle),
            "bridge_fwd_mont.ml must not special-case {needle:?}"
        );
    }
}

#[test]
fn t11_138_t2_conflict_inference_is_deterministic() {
    let first = run(&["--mode", "conflict", FIXTURE]);
    let second = run(&["--mode", "conflict", FIXTURE]);
    assert_eq!(first.code, 0);
    assert_eq!(second.code, 0);
    assert_eq!(first.stdout, second.stdout);
}
