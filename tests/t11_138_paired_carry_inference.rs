//! T11.138: generic paired binary-atom inference over committed branch dumps.
//!
//! Native Rust only; no Python, no network. The tests:
//!   * run the offline paired-carry mirror on the new root dump (12 binary
//!     residual atoms in 6 coefficient-mod-p pairs) and require 6 pair facts
//!     with shared sum 1 plus an independently verified exact modular
//!     multiplier certificate whose remainder is zero modulo p;
//!   * run it on the older root dump and require its 2 residual binary atoms
//!     to be forced to 0 with a verified modular closure;
//!   * exercise a synthetic dump with arbitrary atom names (no atom-name,
//!     modulus-literal, target or routine special cases).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::json::{self, Json};

const NEW_ROOT: &str = "tests/fixtures/t11_138/root_new_dump.txt";
const NEW_RECEIPT: &str = "research/receipts/t11_138_measurements/root_new_dump.txt";
const NEW_SHA256: &str = "f53e33f00d2ef21c868087652a88526a75fb303c9c63e32000e8d1b3b7c50428";
const OLD_ROOT: &str = "tests/fixtures/t11_137_2/root_dump.txt";
const OLD_SHA256: &str = "25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c";
const TOMONT_BRANCH3: &str = "tests/fixtures/t11_138/tomont_refusal_dump.txt";
const TOMONT_BRANCH3_RECEIPT: &str =
    "research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt";
const TOMONT_BRANCH3_SHA256: &str =
    "768517c9f788496c576b6aa99bade28af747817f1c9fd85a1ed2d5c665ab4ef1";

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
                assert!(
                    terms.insert(atom, parse_rat(coeff_text)).is_none(),
                    "duplicate atom {atom} in dump row"
                );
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
                assert!(
                    terms.insert(atom, parse_rat(coeff_text)).is_none(),
                    "duplicate atom {atom} in residual"
                );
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
        assert!(
            terms.insert(atom, coefficient).is_none(),
            "duplicate atom {atom} in fact row"
        );
    }
    ExactRow { terms, constant }
}

fn is_divisible(value: &BigRat, modulus: &BigInt) -> bool {
    value.denominator() == &BigInt::one() && value.numerator().floor_mod(modulus).is_zero()
}

/// Independently reconstruct the extended row set (dump rows + emitted fact
/// rows), recompute `residual - sum(multiplier_i * row_i)` with exact
/// `BigRat` arithmetic, and require every coefficient and the constant to be
/// divisible by the emitted candidate modulus.
fn verify_certificate(doc: &Json, dump_text: &str) -> (usize, usize, usize, bool) {
    let (dump_rows, residual) = parse_dump(dump_text);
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
    let facts = doc
        .get("paired_facts")
        .and_then(Json::as_array)
        .expect("paired facts");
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

#[test]
fn t11_138_new_root_dump_matches_receipt_and_derives_six_pair_facts() {
    let fixture = fs::read(repo_root().join(NEW_ROOT)).expect("read new root fixture");
    let receipt = fs::read(repo_root().join(NEW_RECEIPT)).expect("read new root receipt");
    assert_eq!(fixture, receipt);
    assert_eq!(fixture.len(), 55699);
    assert_eq!(tekmerion::tools::sha256::hex(&fixture), NEW_SHA256);
    let text = String::from_utf8_lossy(&fixture);
    let header = text.lines().next().expect("header");
    assert!(header.contains("n_atoms=297"));
    assert!(header.contains("n_rows=278"));
    assert!(header.contains("bad=12"));
    assert!(header.contains("tag=root_state"));

    let out = run(&["--mode", "paired", NEW_ROOT]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("paired_carry"));
    assert_eq!(
        doc.get("initial_bad_atoms")
            .and_then(Json::as_array)
            .map(|v| v.len()),
        Some(12)
    );
    assert_eq!(u64_field(&doc, "facts_derived"), Some(6));
    let facts = doc
        .get("paired_facts")
        .and_then(Json::as_array)
        .expect("paired facts");
    assert_eq!(facts.len(), 6);
    let mut seen_pairs: Vec<Vec<i64>> = Vec::new();
    for fact in facts {
        assert_eq!(u64_field(fact, "group_size"), Some(2));
        assert_eq!(i64_field(fact, "shared_sum"), Some(1));
        let atoms = fact_atoms(fact);
        assert_eq!(atoms.len(), 2);
        let mut sorted = atoms.clone();
        sorted.sort_unstable();
        seen_pairs.push(sorted);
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
        let survivors = fact
            .get("surviving_assignments")
            .and_then(Json::as_array)
            .expect("survivors");
        assert_eq!(survivors.len(), 2);
        for entry in survivors {
            assert_eq!(i64_field(entry, "sum"), Some(1));
        }
        let row = row_from_json(fact.get("row").expect("fact row"));
        assert_eq!(row.terms.len(), 2);
        assert_eq!(row.constant, BigRat::from_int(&BigInt::from_i64(-1)));
        for (atom, coeff) in row.terms.iter() {
            assert!(atoms.contains(atom));
            assert_eq!(coeff, &BigRat::one());
        }
    }
    seen_pairs.sort();
    seen_pairs.dedup();
    assert_eq!(seen_pairs.len(), 6, "six distinct pair facts");
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    assert_eq!(bool_field(criterion, "modular_closure_closed"), Some(true));
    assert_eq!(
        bool_field(criterion, "certificate_verification_all_ok"),
        Some(true)
    );
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(u64_field(closure, "multiplier_count"), Some(6));
    let (referenced, referenced_fact_rows, _diff_terms, _exact_zero) =
        verify_certificate(&doc, &text);
    assert!(referenced >= 6);
    assert!(referenced_fact_rows >= 6);
}

#[test]
fn t11_138_old_root_dump_forces_both_residual_atoms_to_zero() {
    let fixture = fs::read(repo_root().join(OLD_ROOT)).expect("read old root fixture");
    assert_eq!(tekmerion::tools::sha256::hex(&fixture), OLD_SHA256);
    let text = String::from_utf8_lossy(&fixture);
    let out = run(&["--mode", "paired", OLD_ROOT]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(u64_field(&doc, "facts_derived"), Some(2));
    let facts = doc
        .get("paired_facts")
        .and_then(Json::as_array)
        .expect("paired facts");
    assert_eq!(facts.len(), 2);
    for fact in facts {
        assert_eq!(u64_field(fact, "group_size"), Some(1));
        assert_eq!(i64_field(fact, "shared_sum"), Some(0));
        let atoms = fact_atoms(fact);
        assert_eq!(atoms.len(), 1);
        let excluded = fact
            .get("excluded_assignments")
            .and_then(Json::as_array)
            .expect("excluded");
        assert_eq!(excluded.len(), 1);
        assert_eq!(
            excluded[0]
                .get("values")
                .and_then(Json::as_array)
                .map(|v| v.iter().map(|x| x.as_u64().unwrap()).collect::<Vec<_>>()),
            Some(vec![1])
        );
        let survivors = fact
            .get("surviving_assignments")
            .and_then(Json::as_array)
            .expect("survivors");
        assert_eq!(survivors.len(), 1);
        assert_eq!(
            survivors[0]
                .get("values")
                .and_then(Json::as_array)
                .map(|v| v.iter().map(|x| x.as_u64().unwrap()).collect::<Vec<_>>()),
            Some(vec![0])
        );
        let row = row_from_json(fact.get("row").expect("fact row"));
        assert_eq!(row.terms.len(), 1);
        assert_eq!(row.constant, BigRat::zero());
        assert_eq!(
            row.terms.get(&atoms[0]),
            Some(&BigRat::one()),
            "forced-zero row is atom = 0"
        );
    }
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(u64_field(closure, "multiplier_count"), Some(2));
    let (_referenced, referenced_fact_rows, _diff_terms, _exact_zero) =
        verify_certificate(&doc, &text);
    assert_eq!(referenced_fact_rows, 2);
}

#[test]
fn t11_138_tomont_refusal_branch3_reduces_to_three_atoms_and_closes() {
    let fixture = fs::read(repo_root().join(TOMONT_BRANCH3)).expect("read branch-3 fixture");
    let receipt =
        fs::read(repo_root().join(TOMONT_BRANCH3_RECEIPT)).expect("read branch-3 receipt");
    assert_eq!(fixture, receipt);
    assert_eq!(
        tekmerion::tools::sha256::hex(&fixture),
        TOMONT_BRANCH3_SHA256
    );
    let text = String::from_utf8_lossy(&fixture);
    let out = run(&["--mode", "paired", TOMONT_BRANCH3]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let reduction = doc
        .get("paired_modular_reduction")
        .expect("paired modular reduction");
    assert_eq!(str_field(reduction, "status"), Some("reduced"));
    assert!(
        u64_field(reduction, "reduced_residual_atom_count").unwrap_or(0) > 0,
        "reduced residual is nonempty"
    );
    let initial_bad = doc
        .get("initial_bad_atoms")
        .and_then(Json::as_array)
        .expect("initial bad atoms");
    let ids: Vec<i64> = initial_bad
        .iter()
        .map(|entry| entry.get("atom").and_then(Json::as_i64).expect("atom id"))
        .collect();
    let names: Vec<String> = initial_bad
        .iter()
        .map(|entry| {
            entry
                .get("name")
                .and_then(Json::as_str)
                .expect("atom name")
                .to_string()
        })
        .collect();
    assert_eq!(ids, vec![92, 99, 245]);
    assert!(names[0].contains("carry_s67"), "names: {names:?}");
    assert!(names[1].contains("carry_s78"), "names: {names:?}");
    assert!(names[2].contains("word_and") && names[2].contains("sum_s37"));
    assert_eq!(
        u64_field(doc.get("grouping").expect("grouping"), "ordered_candidates"),
        Some(3)
    );
    assert_eq!(u64_field(&doc, "facts_derived"), Some(2));
    let facts = doc
        .get("paired_facts")
        .and_then(Json::as_array)
        .expect("facts");
    assert_eq!(facts.len(), 2);
    let pair = facts
        .iter()
        .find(|fact| u64_field(fact, "group_size") == Some(2))
        .expect("pair fact");
    assert_eq!(i64_field(pair, "shared_sum"), Some(1));
    let mut pair_atoms = fact_atoms(pair);
    pair_atoms.sort_unstable();
    assert_eq!(pair_atoms, vec![92, 99]);
    let single = facts
        .iter()
        .find(|fact| u64_field(fact, "group_size") == Some(1))
        .expect("singleton fact");
    assert_eq!(i64_field(single, "shared_sum"), Some(0));
    assert_eq!(fact_atoms(single), vec![245]);
    let single_row = row_from_json(single.get("row").expect("singleton row"));
    assert_eq!(single_row.terms.len(), 1);
    assert_eq!(single_row.terms.get(&245), Some(&BigRat::one()));
    assert_eq!(single_row.constant, BigRat::zero());
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    assert_eq!(bool_field(criterion, "modular_closure_closed"), Some(true));
    assert_eq!(
        bool_field(criterion, "certificate_verification_all_ok"),
        Some(true)
    );
    let parity = doc
        .get("paired_parity_reduction")
        .expect("paired parity reduction");
    assert_eq!(str_field(parity, "status"), Some("reduced"));
    assert_eq!(u64_field(parity, "classes"), Some(6));
    assert_eq!(u64_field(parity, "atoms_in_classes"), Some(17));
    assert_eq!(u64_field(parity, "substituted_atoms"), Some(5));
    assert_eq!(u64_field(parity, "residual_atom_count_before"), Some(26));
    assert_eq!(u64_field(parity, "residual_atom_count_after"), Some(25));
    assert_eq!(u64_field(parity, "binary_atoms_total"), Some(89));
    assert_eq!(
        u64_field(parity, "independent_binary_decisions_total"),
        Some(78)
    );
    assert_eq!(u64_field(parity, "unresolved_binary_bad_atoms"), Some(3));
    assert_eq!(
        u64_field(parity, "independent_binary_decisions_residual"),
        Some(3)
    );
    assert_eq!(
        u64_field(parity, "reduction_in_residual_binary_decisions"),
        Some(0)
    );
    let (_referenced, referenced_fact_rows, _diff_terms, _exact_zero) =
        verify_certificate(&doc, &text);
    assert_eq!(referenced_fact_rows, 2);
}

#[test]
fn t11_138_paired_inference_is_behavioural_with_arbitrary_names() {
    // Synthetic pair: 2x + 2y = 2 with x,y in 0..1, a non-bad atom u with
    // coefficient 2 giving modulus candidate 2, and residual x + y - 1 + 2u.
    // The row vanishes modulo 2, so exact modular reduction cannot close the
    // residual; bounds propagation on the integer row refutes (0,0) and
    // (1,1), leaving x + y = 1, and the derived fact closes the residual
    // modulo 2 (the remaining 2u is divisible by 2). Atom names are arbitrary
    // and deliberately do not look like carries.
    let dump = "n_atoms=3 n_rows=1 n_bounds=6 bad=2 split=2 forced=0 tag=synthetic\n\
atom 0 &(zz_x)\n\
atom 1 &(qq_y)\n\
atom 2 &(mm_u)\n\
row 0 c=-2 0:2 1:2\n\
bound 0 0 0\n\
bound 1 0 1\n\
bound 2 1 0\n\
bound 3 1 1\n\
bound 4 2 0\n\
bound 5 2 1\n\
bad 0\n\
bad 1\n\
split 0\n\
split 1\n\
residual c=-1 0:1 1:1 2:2\n";
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_138_paired_{}.txt",
        std::process::id()
    ));
    fs::write(&path, dump).expect("write synthetic dump");
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "paired"])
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
        .get("paired_facts")
        .and_then(Json::as_array)
        .expect("facts");
    assert_eq!(facts.len(), 1);
    assert_eq!(i64_field(&facts[0], "shared_sum"), Some(1));
    assert_eq!(fact_atoms(&facts[0]), vec![0, 1]);
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    let (referenced, _fact_rows, diff_terms, exact_zero) = verify_certificate(&doc, &dump);
    assert!(referenced >= 1);
    assert!(diff_terms <= 1 || exact_zero);

    // Free binary atoms with no rows: no shared sum is derived and the
    // criterion stays false (fail-closed, never a fabricated restriction).
    let free_dump = "n_atoms=3 n_rows=0 n_bounds=6 bad=2 split=2 forced=0 tag=synthetic\n\
atom 0 &(zz_x)\n\
atom 1 &(qq_y)\n\
atom 2 &(mm_u)\n\
bound 0 0 0\n\
bound 1 0 1\n\
bound 2 1 0\n\
bound 3 1 1\n\
bound 4 2 0\n\
bound 5 2 1\n\
bad 0\n\
bad 1\n\
split 0\n\
split 1\n\
residual c=3 0:2 1:2 2:5\n";
    let path = std::env::temp_dir().join(format!(
        "tekmerion_t11_138_paired_free_{}.txt",
        std::process::id()
    ));
    fs::write(&path, free_dump).expect("write free synthetic dump");
    let output = Command::new(bin())
        .current_dir(repo_root())
        .args(["--mode", "paired"])
        .arg(&path)
        .output()
        .expect("run branch_elim");
    let _ = fs::remove_file(&path);
    assert!(output.status.success());
    let free_doc = parse_json(&String::from_utf8_lossy(&output.stdout));
    assert_eq!(u64_field(&free_doc, "facts_derived"), Some(0));
    assert_eq!(
        bool_field(free_doc.get("criterion").expect("criterion"), "met"),
        Some(false)
    );
}

#[test]
fn t11_138_paired_inference_has_no_name_or_literal_special_cases() {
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
}
