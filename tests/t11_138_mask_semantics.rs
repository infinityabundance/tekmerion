//! T11.138: generic meaning-based mask inference offline mirror.
//!
//! Native Rust only; no external interpreter. The test runs the offline mask
//! mirror on the saved `tomont_p256` refusal dump and requires:
//!   * one mask word with carry bit `carry_s107`, two `word_and` constants,
//!     and the three derived rows `w = (2^64-1)*c`, `word_and(K1,w) = K1*c`,
//!     `word_and(K2,w) = K2*c`;
//!   * three leftover bad atoms plus the mask carry atom in the decision set;
//!   * exactly four surviving cases over those four decisions, with both
//!     mask goals (`w = (2^64-1)*c` and both `word_and` goals) holding in
//!     every surviving case;
//!   * no atom-name, target, modulus or literal special case in the mirror.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::big_math::BigInt;
use tekmerion::tools::json::{self, Json};

const DUMP: &str =
    "research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt";
const DUMP_SHA256: &str = "d23dea1c489419c6d2284a629350d2934b7df1b22b4472fa709e9b1238fcb827";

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

fn big(text: &str) -> BigInt {
    BigInt::from_decimal(text).unwrap_or_else(|| panic!("bad integer {text:?}"))
}

fn atom_id(ref_json: &Json) -> i64 {
    i64_field(ref_json, "atom").expect("atom id")
}

fn atom_name(ref_json: &Json) -> String {
    str_field(ref_json, "name").expect("atom name").to_string()
}

fn row_terms(row: &Json) -> BTreeMap<i64, BigInt> {
    let mut out = BTreeMap::new();
    let terms = row
        .get("terms")
        .and_then(Json::as_array)
        .expect("row terms");
    for term in terms {
        let atom = i64_field(term, "atom").expect("term atom");
        let coeff = big(str_field(term, "coefficient").expect("term coeff"));
        out.insert(atom, coeff);
    }
    out
}

#[test]
fn t11_138_mask_semantics_closes_p256_dump_state() {
    let bytes = fs::read(repo_root().join(DUMP)).expect("read saved refusal dump");
    assert_eq!(
        tekmerion::tools::sha256::hex(&bytes),
        DUMP_SHA256,
        "saved refusal dump digest changed"
    );
    let out = run(&["--mode", "mask", DUMP]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("mask_semantics"));

    let facts = doc
        .get("mask_facts")
        .and_then(Json::as_array)
        .expect("mask facts");
    assert_eq!(facts.len(), 1, "one mask word expected");
    let fact = &facts[0];
    let word_atom = atom_id(fact.get("word_atom").expect("word atom"));
    let carry_atom = atom_id(fact.get("carry_atom").expect("carry atom"));
    assert!(atom_name(fact.get("word_atom").unwrap()).contains("sum_s107"));
    assert!(atom_name(fact.get("carry_atom").unwrap()).contains("carry_s107"));
    assert_eq!(str_field(fact, "polarity"), Some("normal"));
    assert_eq!(u64_field(fact, "bits"), Some(64));
    let base = big(str_field(fact, "base").expect("base"));
    assert_eq!(base, BigInt::one().shl(64));
    let constants = fact
        .get("constants")
        .and_then(Json::as_array)
        .expect("constants");
    assert_eq!(constants.len(), 2);
    let mut k_values = Vec::new();
    let mut and_atoms = Vec::new();
    for entry in constants {
        k_values.push(big(str_field(entry, "constant").expect("constant")));
        let atom_json = entry.get("atom").expect("constant atom");
        and_atoms.push(atom_id(atom_json));
        assert!(atom_name(atom_json).contains("word_and"));
    }
    assert_eq!(
        k_values,
        vec![big("18446744069414584321"), big("4294967295")]
    );

    // Derived rows are exactly va = (B-1)*c and aK = K*c.
    let derived = doc
        .get("derived_rows")
        .and_then(Json::as_array)
        .expect("derived rows");
    assert_eq!(derived.len(), 3);
    let bm1 = base.sub(&BigInt::one());
    let mut saw_value = false;
    let mut saw_and = vec![false; and_atoms.len()];
    for item in derived {
        let row = item.get("row").expect("derived row");
        let constant = big(str_field(row, "constant").expect("row constant"));
        let terms = row_terms(row);
        assert_eq!(constant, BigInt::zero());
        if terms.get(&word_atom) == Some(&BigInt::one())
            && terms.get(&carry_atom) == Some(&bm1.neg())
            && terms.len() == 2
        {
            saw_value = true;
        }
        for (idx, (a_k, k)) in and_atoms.iter().zip(k_values.iter()).enumerate() {
            if terms.get(a_k) == Some(&BigInt::one())
                && terms.get(&carry_atom) == Some(&k.neg())
                && terms.len() == 2
            {
                saw_and[idx] = true;
            }
        }
    }
    assert!(saw_value, "value row w = (2^64-1)*c missing");
    assert!(saw_and.iter().all(|seen| *seen), "word_and rows missing");

    assert_eq!(u64_field(&doc, "leftover_bad_atoms_count"), Some(3));
    let leftover = doc
        .get("leftover_bad_atoms")
        .and_then(Json::as_array)
        .expect("leftover atoms");
    assert_eq!(leftover.len(), 3);
    for entry in leftover {
        assert!(
            !atom_name(entry).contains("carry_s107"),
            "mask carry is not a leftover"
        );
    }
    let mask_carries = doc
        .get("mask_carry_atoms")
        .and_then(Json::as_array)
        .expect("mask carries");
    assert_eq!(mask_carries.len(), 1);
    assert_eq!(atom_id(&mask_carries[0]), carry_atom);
    let decisions = doc
        .get("decision_atoms")
        .and_then(Json::as_array)
        .expect("decision atoms");
    assert_eq!(decisions.len(), 4);
    let decision_ids: Vec<i64> = decisions.iter().map(atom_id).collect();
    assert!(decision_ids.contains(&carry_atom));
    for entry in leftover {
        assert!(decision_ids.contains(&atom_id(entry)));
    }
    assert_eq!(u64_field(&doc, "surviving_case_count"), Some(4));
    assert_eq!(bool_field(&doc, "word_relation_goal_holds"), Some(true));
    assert_eq!(bool_field(&doc, "word_and_goals_hold"), Some(true));
    assert_eq!(bool_field(&doc, "both_goals_hold"), Some(true));
}

#[test]
fn t11_138_mask_inference_has_no_name_or_literal_special_cases() {
    let source = fs::read_to_string(repo_root().join("src/tools/branch_explain.rs"))
        .expect("read branch_explain.rs");
    for needle in [
        "carry_s107",
        "carry_s113",
        "sum_s107",
        "sum_s94",
        "tomont_p256",
        "115792089210356248762697446949407573530086143415290314195533631308867097853951",
        "18446744069414584321",
        "18446744073709551615",
    ] {
        assert!(
            !source.contains(needle),
            "branch_explain.rs must not special-case {needle:?}"
        );
    }
}
