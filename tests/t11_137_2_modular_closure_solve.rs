//! T11.137.2: exact modular-closure solve on the saved `tomont_p384` refusal
//! dump and independent exact verification of the emitted multiplier
//! certificate. Native Rust only; no Python, no network.
//!
//! The independent check in this test deliberately does not call any private
//! helper from `branch_explain`: it parses the dump rows and the JSON
//! certificate itself, reconstructs every referenced row from the emitted
//! dump/round/forcing rows, and recomputes
//! `residual - sum(multiplier_i * row_i)` with exact `BigRat` arithmetic.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::big_math::{BigInt, BigRat};
use tekmerion::tools::json::{self, Json};

const FIXTURE: &str = "tests/fixtures/t11_137_2/fwd_refusal_dump.txt";
const RECEIPT_DUMP: &str = "research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt";
const DUMP_SHA256: &str = "9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1";
const P384_PRIME: &str =
    "39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319";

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

fn u64_field(value: &Json, key: &str) -> Option<u64> {
    value.get(key).and_then(Json::as_u64)
}

fn bool_field(value: &Json, key: &str) -> Option<bool> {
    value.get(key).and_then(Json::as_bool)
}

fn str_field<'a>(value: &'a Json, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Json::as_str)
}

#[derive(Clone, Debug)]
struct ExactRow {
    terms: BTreeMap<i64, BigRat>,
    constant: BigRat,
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

fn parse_dump(text: &str) -> (Vec<ExactRow>, ExactRow, BTreeSet<i64>) {
    let mut rows: Vec<ExactRow> = Vec::new();
    let mut residual: Option<ExactRow> = None;
    let mut atoms: BTreeSet<i64> = BTreeSet::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("atom ") {
            let mut parts = rest.splitn(2, ' ');
            let id_text = parts.next().expect("atom id");
            let id: i64 = id_text
                .parse()
                .unwrap_or_else(|_| panic!("bad atom id {id_text:?}"));
            assert!(parts.next().is_some(), "atom line missing name");
            atoms.insert(id);
        } else if let Some(rest) = line.strip_prefix("row ") {
            let mut parts = rest.split_whitespace();
            let id_text = parts.next().expect("row id");
            let id: usize = id_text
                .parse()
                .unwrap_or_else(|_| panic!("bad row id {id_text:?}"));
            assert_eq!(id, rows.len(), "dump row ids must be contiguous");
            let c = parts.next().expect("row constant");
            let constant = parse_rat(
                c.strip_prefix("c=")
                    .unwrap_or_else(|| panic!("row constant missing c= prefix {c:?}")),
            );
            let terms: BTreeMap<i64, BigRat> = parts
                .map(|token| {
                    let (atom_text, coeff_text) = token
                        .split_once(':')
                        .unwrap_or_else(|| panic!("bad dump term {token:?}"));
                    let atom: i64 = atom_text
                        .parse()
                        .unwrap_or_else(|_| panic!("bad dump atom {atom_text:?}"));
                    (atom, parse_rat(coeff_text))
                })
                .collect();
            rows.push(ExactRow { terms, constant });
        } else if let Some(rest) = line.strip_prefix("residual ") {
            let mut parts = rest.split_whitespace();
            let c = parts.next().expect("residual constant");
            let constant = parse_rat(
                c.strip_prefix("c=")
                    .unwrap_or_else(|| panic!("residual constant missing c= prefix {c:?}")),
            );
            let mut terms = BTreeMap::new();
            for token in parts {
                let (atom_text, coeff_text) = token
                    .split_once(':')
                    .unwrap_or_else(|| panic!("bad residual term {token:?}"));
                let atom: i64 = atom_text
                    .parse()
                    .unwrap_or_else(|_| panic!("bad residual atom {atom_text:?}"));
                assert!(
                    terms.insert(atom, parse_rat(coeff_text)).is_none(),
                    "duplicate atom {atom} in residual"
                );
            }
            residual = Some(ExactRow { terms, constant });
        }
    }
    (rows, residual.expect("dump residual line"), atoms)
}

fn row_from_json(row: &Json) -> ExactRow {
    let constant = parse_rat(str_field(row, "constant").expect("row constant"));
    let terms_json = row
        .get("terms")
        .and_then(Json::as_array)
        .expect("row terms");
    let mut terms = BTreeMap::new();
    for term in terms_json {
        let atom = term.get("atom").and_then(Json::as_i64).expect("term atom");
        let coefficient = str_field(term, "coefficient").expect("term coefficient");
        assert!(
            terms.insert(atom, parse_rat(coefficient)).is_none(),
            "duplicate atom {atom} in emitted row"
        );
    }
    ExactRow { terms, constant }
}

fn row_from_normalized(combo: &Json) -> ExactRow {
    let constant = parse_rat(str_field(combo, "normalized_constant").expect("normalized constant"));
    let terms_json = combo
        .get("normalized_terms")
        .and_then(Json::as_array)
        .expect("normalized terms");
    let mut terms = BTreeMap::new();
    for term in terms_json {
        let atom = term.get("atom").and_then(Json::as_i64).expect("term atom");
        let coefficient = str_field(term, "coefficient").expect("term coefficient");
        assert!(
            terms.insert(atom, parse_rat(coefficient)).is_none(),
            "duplicate atom {atom} in normalized row"
        );
    }
    ExactRow { terms, constant }
}

fn atom_id(value: &Json, key: &str) -> Option<i64> {
    value
        .get(key)
        .and_then(|ref_atom| ref_atom.get("atom"))
        .and_then(Json::as_i64)
}

fn is_divisible(value: &BigRat, modulus: &BigInt) -> bool {
    value.denominator() == &BigInt::one() && value.numerator().floor_mod(modulus).is_zero()
}

/// Independently verify the emitted multiplier certificate. This is the
/// decisive exact check required by T11.137.2: multipliers are integers,
/// every referenced row is a valid declared row, the recomputed linear
/// combination matches, and `residual - combination` is divisible by the
/// candidate modulus in every coefficient and in the constant.
fn independently_verify_certificate(doc: &Json, dump_text: &str) -> usize {
    let (dump_rows, residual, dump_atoms) = parse_dump(dump_text);
    assert_eq!(dump_rows.len(), 292);
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(u64_field(closure, "rows"), Some(322));

    let derived = doc.get("derived_word_rows").expect("derived rows");
    let derived_entries = derived
        .get("entries")
        .and_then(Json::as_array)
        .expect("derived entries");
    let mut all_rows: Vec<Option<ExactRow>> = dump_rows.into_iter().map(Some).collect();
    let mut universe: BTreeSet<i64> = dump_atoms;
    for entry in derived_entries {
        for key in [
            "q_atom",
            "r_atom",
            "sum_atom",
            "mask_atom",
            "x_atom",
            "remainder_atom",
            "quotient_atom",
        ] {
            if let Some(atom) = atom_id(entry, key) {
                universe.insert(atom);
            }
        }
        match str_field(entry, "kind") {
            Some("quotient_remainder") => {
                if bool_field(entry, "added") == Some(true) {
                    all_rows.push(Some(row_from_json(entry.get("row").expect("entry row"))));
                }
            }
            Some("low_half_mask_remainder") => {
                if bool_field(entry, "quotient_remainder_row_added") == Some(true) {
                    // The q/r row of a mask entry is not emitted verbatim in
                    // the JSON; it is never referenced by this certificate.
                    all_rows.push(None);
                }
                if bool_field(entry, "added") == Some(true) {
                    all_rows.push(Some(row_from_json(entry.get("row").expect("mask row"))));
                }
            }
            _ => {}
        }
    }
    let derived_added = u64_field(derived, "rows_added").expect("rows_added") as usize;
    assert_eq!(all_rows.len(), 292 + derived_added);

    let rounds = doc
        .get("joint_elimination_rounds")
        .and_then(Json::as_array)
        .expect("joint rounds");
    for round in rounds {
        if let Some(combos) = round.get("combinations").and_then(Json::as_array) {
            for combo in combos {
                if let Some(id) = combo.get("new_row_id").and_then(Json::as_u64) {
                    assert_eq!(all_rows.len(), id as usize, "contiguous row ids");
                    all_rows.push(Some(row_from_normalized(combo)));
                }
            }
        }
    }
    let forcing = doc
        .get("pin_forcing_events")
        .and_then(Json::as_array)
        .expect("pin forcing events");
    for event in forcing {
        if let Some(atom) = atom_id(event, "atom") {
            universe.insert(atom);
        }
        if bool_field(event, "added_row") == Some(true) {
            all_rows.push(Some(row_from_json(event.get("row").expect("forced row"))));
        }
    }

    let multiplier_entries = closure
        .get("multipliers")
        .and_then(Json::as_array)
        .expect("multipliers");
    assert_eq!(multiplier_entries.len(), 22);
    let modulus = BigInt::from_decimal(P384_PRIME).expect("p384 modulus");

    let mut combination_terms: BTreeMap<i64, BigRat> = BTreeMap::new();
    let mut combination_constant = BigRat::zero();
    let mut referenced_rows: BTreeSet<usize> = BTreeSet::new();
    for entry in multiplier_entries {
        let row_id = u64_field(entry, "row_id").expect("row_id") as usize;
        let multiplier_text = str_field(entry, "multiplier").expect("multiplier");
        assert!(
            !multiplier_text.contains('/'),
            "multiplier {multiplier_text} is not an integer"
        );
        let multiplier =
            BigRat::from_int(&BigInt::from_decimal(multiplier_text).expect("integer multiplier"));
        let row = all_rows
            .get(row_id)
            .and_then(|row| row.as_ref())
            .unwrap_or_else(|| {
                panic!("referenced row {row_id} is missing or has no reconstructible content")
            });
        referenced_rows.insert(row_id);
        for (atom, coefficient) in row.terms.iter() {
            assert!(
                universe.contains(atom),
                "referenced row {row_id} uses unknown atom {atom}"
            );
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
    assert!(!referenced_rows.is_empty());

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
    let difference_constant = residual.constant.sub(&combination_constant);
    for (atom, coefficient) in difference_terms.iter() {
        assert!(
            is_divisible(coefficient, &modulus),
            "residual minus combination coefficient at atom {atom} is not divisible by p: {coefficient}"
        );
    }
    assert!(
        is_divisible(&difference_constant, &modulus),
        "residual minus combination constant is not divisible by p: {difference_constant}"
    );
    difference_terms.len() + 1
}

#[test]
fn t11_137_2_dump_matches_saved_digest_and_receipt_copy() {
    let fixture = fs::read(repo_root().join(FIXTURE)).expect("read fixture");
    let receipt = fs::read(repo_root().join(RECEIPT_DUMP)).expect("read receipt dump");
    assert_eq!(fixture, receipt);
    assert_eq!(fixture.len(), 41940);
    let digest = tekmerion::tools::sha256::hex(&fixture);
    assert_eq!(digest, DUMP_SHA256);
}

#[test]
fn t11_137_2_joint_modular_closure_certificate_verifies_independently() {
    let out = run(&["--mode", "joint", FIXTURE]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    assert_eq!(
        bool_field(criterion, "modular_closure_direct_met"),
        Some(true)
    );
    assert!(matches!(criterion.get("blocker"), Some(Json::Null)));

    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(bool_field(closure, "available"), Some(true));
    assert_eq!(bool_field(closure, "closed"), Some(true));
    assert_eq!(
        str_field(closure, "status"),
        Some("closed_by_exact_modular_row_combination")
    );
    assert_eq!(u64_field(closure, "basis_dimension"), Some(244));
    assert_eq!(u64_field(closure, "rows"), Some(322));
    assert_eq!(u64_field(closure, "multiplier_count"), Some(22));
    assert_eq!(u64_field(closure, "multipliers_emitted"), Some(22));
    assert_eq!(
        bool_field(closure, "exact_recomputation_identity"),
        Some(true)
    );
    assert_eq!(
        bool_field(closure, "all_coefficients_and_constant_divisible"),
        Some(true)
    );
    let verification = closure
        .get("certificate_verification")
        .expect("certificate verification");
    for key in [
        "multipliers_are_integers",
        "row_indices_valid",
        "rows_valid",
        "recomputed_combination_identity",
        "residual_minus_combination_divisible_by_modulus",
        "constant_divisible_by_modulus",
        "all_ok",
    ] {
        assert_eq!(
            bool_field(verification, key),
            Some(true),
            "verification field {key}"
        );
    }
    assert_eq!(u64_field(verification, "rows_checked"), Some(322));

    let checked = independently_verify_certificate(
        &doc,
        &fs::read_to_string(repo_root().join(FIXTURE)).unwrap(),
    );
    assert!(checked >= 1);
}

#[test]
fn t11_137_2_modular_mode_fails_closed_with_exact_remainder() {
    let out = run(&["--mode", "modular", FIXTURE]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(
        bool_field(doc.get("criterion").unwrap(), "met"),
        Some(false)
    );
    let result = doc.get("result").expect("result");
    assert_eq!(bool_field(result, "closed"), Some(false));
    let closure = result.get("closure").expect("closure");
    assert_eq!(bool_field(closure, "available"), Some(true));
    assert_eq!(bool_field(closure, "closed"), Some(false));
    assert_eq!(
        str_field(closure, "status"),
        Some("not_in_row_span_mod_candidate_modulus")
    );
    assert_eq!(u64_field(closure, "basis_dimension"), Some(218));
    assert_eq!(u64_field(closure, "rows"), Some(292));
    assert_eq!(u64_field(closure, "remainder_nonzero_count"), Some(9));
    assert_eq!(bool_field(closure, "remainder_complete"), Some(true));
    let entries = closure
        .get("remainder_entries")
        .and_then(Json::as_array)
        .expect("remainder entries");
    assert_eq!(entries.len(), 9);
    for entry in entries {
        assert!(
            str_field(entry, "remainder_coefficient_mod_modulus").is_some(),
            "remainder entry must carry its exact coefficient"
        );
        assert!(str_field(entry, "remainder_coefficient_centered").is_some());
    }
    assert_eq!(str_field(&entries[0], "name"), Some("&(val sum_s35)"));
}

#[test]
fn t11_137_2_modular_closure_has_no_target_modulus_or_atom_name_special_cases() {
    let source = fs::read_to_string(repo_root().join("src/tools/branch_explain.rs"))
        .expect("read branch_explain.rs");
    for needle in [
        P384_PRIME,
        "carry_s36",
        "sum_s35",
        "tomont_p384",
        "dev_real_p384",
    ] {
        assert!(
            !source.contains(needle),
            "branch_explain.rs must not special-case {needle:?}"
        );
    }
}

const ROOT_DUMP: &str = "tests/fixtures/t11_137_2/root_dump.txt";
const ROOT_RECEIPT_DUMP: &str = "research/receipts/t11_137_2_root_measurements/root_dump.txt";
const ROOT_DUMP_SHA256: &str = "25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c";

#[test]
fn t11_137_2_root_dump_matches_receipt_and_closes_with_exact_modular_combination() {
    let fixture = fs::read(repo_root().join(ROOT_DUMP)).expect("read root dump");
    let receipt = fs::read(repo_root().join(ROOT_RECEIPT_DUMP)).expect("read root receipt dump");
    assert_eq!(fixture, receipt);
    assert_eq!(fixture.len(), 39981);
    assert_eq!(tekmerion::tools::sha256::hex(&fixture), ROOT_DUMP_SHA256);
    let text = String::from_utf8_lossy(&fixture);
    let header = text.lines().next().expect("header");
    assert!(header.contains("n_atoms=297"));
    assert!(header.contains("n_rows=262"));
    assert!(header.contains("bad=2"));
    assert!(header.contains("split=2"));
    assert!(header.contains("tag=root_state"));

    let joint = run(&["--mode", "joint", ROOT_DUMP]);
    assert_eq!(joint.code, 0, "stderr: {}", joint.stderr);
    let doc = parse_json(&joint.stdout);
    // With generically tightened synthetic quotient/remainder bounds the
    // root joint diagnostic now retires the quotient atom and forces the
    // remainder atom (which equals carry_s36 via the low-half mask row), then
    // closes by exact modular combination.  This is an offline diagnostic;
    // the forced rows still require kernel replay.
    let closure = doc.get("modular_closure_direct").expect("modular closure");
    assert_eq!(bool_field(closure, "closed"), Some(true));
    assert_eq!(
        str_field(closure, "status"),
        Some("closed_by_exact_modular_row_combination")
    );
    assert_eq!(u64_field(closure, "rows"), Some(290));
    assert_eq!(u64_field(closure, "basis_dimension"), Some(229));
    assert_eq!(u64_field(closure, "multiplier_count"), Some(3));
    let verification = closure
        .get("certificate_verification")
        .expect("certificate verification");
    assert_eq!(bool_field(verification, "all_ok"), Some(true));
    let forced = doc
        .get("rows_summary")
        .and_then(|summary| summary.get("forced_rows"))
        .and_then(Json::as_array)
        .expect("forced rows");
    assert_eq!(forced.len(), 2);
    let forced_atoms: Vec<Option<i64>> = forced
        .iter()
        .map(|row| {
            row.get("atom")
                .and_then(|atom| atom.get("atom"))
                .and_then(Json::as_i64)
        })
        .collect();
    assert_eq!(forced_atoms, vec![Some(80), Some(1302)]);
    for row in forced {
        assert_eq!(str_field(row, "forced_value"), Some("0"));
    }
    assert_eq!(
        bool_field(doc.get("criterion").expect("criterion"), "met"),
        Some(true)
    );

    let modular = run(&["--mode", "modular", ROOT_DUMP]);
    assert_eq!(modular.code, 0, "stderr: {}", modular.stderr);
    let mdoc = parse_json(&modular.stdout);
    let result = mdoc.get("result").expect("result");
    assert_eq!(bool_field(result, "closed"), Some(false));
    let mclosure = result.get("closure").expect("closure");
    assert_eq!(u64_field(mclosure, "rows"), Some(262));
    assert_eq!(u64_field(mclosure, "remainder_nonzero_count"), Some(14));
    assert_eq!(u64_field(mclosure, "basis_dimension"), Some(203));
}
