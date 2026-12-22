//! Native port of `tests/test_reserve_scope.py` (11 tests).
//! Uses the native `reserve_scope` module, native classifier binary, and
//! native reserve3 selector; no Python runtime.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::reserve_scope::{self as rs, SCHEMA};
use tekmerion::tools::sealed_reserve3_select;

use crate::support::*;

const VERDICT_LINE: &str = concat!(
    "===VERDICT=== status=checked theorem=BIGNUM_DEMONT_TEST_CORRECT ",
    "conclusion_sha256=1111111111111111111111111111111111111111111111111111111111111111 ",
    "hyp=0 frees=0 axiom_mask=1,2,3 ",
    "object_sha256=2222222222222222222222222222222222222222222222222222222222222222"
);

fn write_json(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn make_document(classes: Vec<(&str, PValue)>) -> PValue {
    PValue::obj(vec![
        ("schema", PValue::str(SCHEMA)),
        ("classes", PValue::obj(classes)),
    ])
}

fn make_witness(receipt_rel: &str, root: &Path) -> PValue {
    let receipt_path = root.join(receipt_rel);
    PValue::obj(vec![
        (
            "task",
            PValue::str("x86.bignum_demont_test.BIGNUM_DEMONT_TEST_CORRECT"),
        ),
        ("routine", PValue::str("x86.bignum_demont_test")),
        ("theorem", PValue::str("BIGNUM_DEMONT_TEST_CORRECT")),
        ("source_class", PValue::str("exposed")),
        ("arch", PValue::str("x86")),
        ("verdict", PValue::str("checked")),
        ("verdict_line", PValue::str(VERDICT_LINE)),
        ("verdict_receipt", PValue::str(receipt_rel)),
        (
            "verdict_receipt_sha256",
            PValue::str(sha256_file(&receipt_path)),
        ),
    ])
}

fn make_receipt(root: &Path, rel: &str, content: &str) -> String {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, content).unwrap();
    rel.to_string()
}

fn default_receipt(root: &Path) {
    let content = format!("Header\n\n```text\n{VERDICT_LINE}\n===RESIDUAL===\n===CLOSED===\n```\n");
    make_receipt(root, "research/receipts/verdict.md", &content);
}

fn base_v4_contract() -> PValue {
    PValue::obj(vec![
        (
            "task",
            PValue::str("x86.bignum_v4_fixture.BIGNUM_V4_FIXTURE_CORRECT"),
        ),
        ("arch", PValue::str("x86")),
        (
            "query_shape_class",
            PValue::str("forward_montgomery_conversion"),
        ),
        ("v4_supported", PValue::Bool(true)),
        (
            "operation_class",
            PValue::str("forward_montgomery_conversion"),
        ),
        (
            "preconditions",
            PValue::obj(vec![
                ("limb_count", PValue::int(6)),
                ("guard_shape", PValue::str("unguarded")),
                ("guard_bound_bits", PValue::Null),
                (
                    "reduction_requirement",
                    PValue::str("forward_multiply_mod_reduction"),
                ),
            ]),
        ),
        (
            "modulus_class",
            PValue::obj(vec![
                ("residue_class", PValue::str("multi_limb")),
                ("word_boundary_mersenne", PValue::Bool(false)),
            ]),
        ),
    ])
}

fn base_v4_metadata(contract: &PValue) -> PValue {
    PValue::obj(vec![
        ("schema", PValue::str(rs::WITNESS_METADATA_SCHEMA_V4)),
        ("rule_version", PValue::str(rs::WITNESS_RULE_VERSION_V4)),
        (
            "operation_class",
            contract.get("operation_class").unwrap().clone(),
        ),
        (
            "preconditions",
            contract.get("preconditions").unwrap().clone(),
        ),
        (
            "modulus_class",
            contract.get("modulus_class").unwrap().clone(),
        ),
    ])
}

fn witness_with_metadata(root: &Path, metadata: PValue) -> PValue {
    let mut witness = make_witness("research/receipts/verdict.md", root);
    witness.set("v4_metadata", metadata);
    witness
}

fn evaluate_v4(root: &Path, witness: &PValue, contract: &PValue) -> PValue {
    let class = if contract.get_str("query_shape_class") == Some("constant_multiply_mod") {
        "constant_multiply_mod"
    } else {
        "forward_montgomery_conversion"
    };
    let document = make_document(vec![(
        class,
        PValue::obj(vec![("witnesses", PValue::Arr(vec![witness.clone()]))]),
    )]);
    let contracts = PValue::obj(vec![
        ("schema", PValue::str(rs::TARGET_CONTRACTS_SCHEMA_V4)),
        ("rule_version", PValue::str(rs::WITNESS_RULE_VERSION_V4)),
        ("rows", PValue::Arr(vec![contract.clone()])),
    ]);
    let row = PValue::obj(vec![
        ("task", contract.get("task").unwrap().clone()),
        ("arch", contract.get("arch").unwrap().clone()),
        (
            "query_shape_class",
            contract.get("query_shape_class").unwrap().clone(),
        ),
    ]);
    rs::evaluate_candidate_v4(&row, &document, &contracts, root)
}

fn find_in_scope_ids() -> Vec<String> {
    strings(&[
        "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
        "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
        "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
    ])
}

#[test]
fn recognised_shape_without_witness_is_out_of_scope() {
    let tmp = TempDir::new("rs-witness");
    default_receipt(tmp.path());
    let document = make_document(vec![(
        "forward_montgomery_conversion",
        PValue::obj(vec![
            ("witnesses", PValue::Arr(Vec::new())),
            (
                "reason",
                PValue::str("recognised shape, no kernel-checked witness"),
            ),
        ]),
    )]);
    let row = PValue::obj(vec![
        (
            "task",
            PValue::str("arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"),
        ),
        ("arch", PValue::str("arm")),
        (
            "query_shape_class",
            PValue::str("forward_montgomery_conversion"),
        ),
    ]);
    let evaluation = rs::evaluate_candidate(&row, &document, tmp.path());
    assert_eq!(evaluation.get_bool("witness_present"), Some(false));
    assert_eq!(evaluation.get_bool("in_scope"), Some(false));
    assert!(evaluation
        .get_str("reason")
        .unwrap_or("")
        .contains("no kernel-checked witness"));
    let selected = rs::select_reserve(&[row.clone()], &document, 4, tmp.path()).unwrap();
    assert!(selected.is_empty());
    let mut rows_by_task = BTreeMap::new();
    rows_by_task.insert(
        "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT".to_string(),
        row.clone(),
    );
    let result = rs::require_witnesses(
        &strings(&["arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"]),
        &rows_by_task,
        &document,
        tmp.path(),
    );
    assert!(result.is_err());
}

#[test]
fn valid_kernel_witness_is_accepted() {
    let tmp = TempDir::new("rs-valid");
    default_receipt(tmp.path());
    let witness = make_witness("research/receipts/verdict.md", tmp.path());
    let document = make_document(vec![(
        "fixed_width_x86_demont_inverse_mod",
        PValue::obj(vec![("witnesses", PValue::Arr(vec![witness.clone()]))]),
    )]);
    let (ok, reason) = rs::validate_witness(&witness, tmp.path());
    assert!(ok, "{reason}");
    let row = PValue::obj(vec![
        (
            "task",
            PValue::str("x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT"),
        ),
        ("arch", PValue::str("x86")),
        (
            "query_shape_class",
            PValue::str("fixed_width_x86_demont_inverse_mod"),
        ),
    ]);
    let evaluation = rs::evaluate_candidate(&row, &document, tmp.path());
    assert_eq!(evaluation.get_bool("witness_present"), Some(true));
    assert_eq!(evaluation.get_bool("in_scope"), Some(true));
    let selected = rs::select_reserve(&[row.clone()], &document, 4, tmp.path()).unwrap();
    assert_eq!(
        selected,
        vec!["x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT".to_string()]
    );
    let mut rows_by_task = BTreeMap::new();
    rows_by_task.insert(
        "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT".to_string(),
        row.clone(),
    );
    rs::require_witnesses(
        &strings(&["x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT"]),
        &rows_by_task,
        &document,
        tmp.path(),
    )
    .unwrap();
    let arm_row = PValue::obj(vec![
        (
            "task",
            PValue::str("arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT"),
        ),
        ("arch", PValue::str("arm")),
        (
            "query_shape_class",
            PValue::str("fixed_width_x86_demont_inverse_mod"),
        ),
    ]);
    let arm_eval = rs::evaluate_candidate(&arm_row, &document, tmp.path());
    assert_eq!(arm_eval.get_bool("witness_present"), Some(true));
    assert_eq!(arm_eval.get_bool("in_scope"), Some(false));
}

#[test]
fn emitted_only_residual_and_missing_witnesses_rejected() {
    let tmp = TempDir::new("rs-invalid");
    default_receipt(tmp.path());
    let mut cases: Vec<(&str, PValue)> = Vec::new();

    let emitted_line = VERDICT_LINE.replace("status=checked", "status=emitted");
    make_receipt(
        tmp.path(),
        "research/receipts/emitted.md",
        &format!("{emitted_line}\n"),
    );
    let mut emitted = make_witness("research/receipts/emitted.md", tmp.path());
    emitted.set("verdict", PValue::str("emitted"));
    emitted.set("verdict_line", PValue::str(emitted_line.clone()));
    cases.push(("emitted", emitted));

    let residual_line = "===RESIDUAL=== Failure(\"DISCH_TAC\")";
    make_receipt(
        tmp.path(),
        "research/receipts/residual.md",
        &format!("{residual_line}\n"),
    );
    let mut residual = make_witness("research/receipts/residual.md", tmp.path());
    residual.set("verdict", PValue::str("residual"));
    residual.set("verdict_line", PValue::str(residual_line));
    cases.push(("residual", residual));

    let mut missing = make_witness("research/receipts/verdict.md", tmp.path());
    missing.set(
        "verdict_receipt",
        PValue::str("research/receipts/nonexistent.md"),
    );
    cases.push(("missing-receipt", missing));

    make_receipt(
        tmp.path(),
        "research/receipts/no-verdict.md",
        "emitted answer only\n",
    );
    cases.push((
        "missing-verdict-line",
        make_witness("research/receipts/no-verdict.md", tmp.path()),
    ));

    let mut mismatched = make_witness("research/receipts/verdict.md", tmp.path());
    mismatched.set("verdict_receipt_sha256", PValue::str("0".repeat(64)));
    cases.push(("digest-mismatch", mismatched));

    for (name, witness) in cases {
        let (ok, reason) = rs::validate_witness(&witness, tmp.path());
        assert!(!ok, "{name} unexpectedly accepted: {reason}");
        let document = make_document(vec![(
            "fixed_width_x86_demont_inverse_mod",
            PValue::obj(vec![("witnesses", PValue::Arr(vec![witness.clone()]))]),
        )]);
        let evaluation =
            rs::evaluate_class("fixed_width_x86_demont_inverse_mod", &document, tmp.path());
        assert_eq!(
            evaluation.get_bool("witness_present"),
            Some(false),
            "{name}"
        );
        let task = witness.get_str("task").unwrap_or("").to_string();
        let row = PValue::obj(vec![
            ("task", PValue::str(task.clone())),
            ("arch", PValue::str("x86")),
            (
                "query_shape_class",
                PValue::str("fixed_width_x86_demont_inverse_mod"),
            ),
        ]);
        let selected = rs::select_reserve(&[row.clone()], &document, 4, tmp.path()).unwrap();
        assert!(selected.is_empty(), "{name}");
        let mut rows_by_task = BTreeMap::new();
        rows_by_task.insert(task.clone(), row);
        let result = rs::require_witnesses(&[task], &rows_by_task, &document, tmp.path());
        assert!(result.is_err(), "{name}");
    }
}

#[test]
fn verdict_line_must_be_a_receipt_line() {
    let tmp = TempDir::new("rs-inline");
    make_receipt(
        tmp.path(),
        "research/receipts/inline.md",
        &format!("prefix {VERDICT_LINE} suffix\n"),
    );
    let witness = make_witness("research/receipts/inline.md", tmp.path());
    let (ok, reason) = rs::validate_witness(&witness, tmp.path());
    assert!(!ok);
    assert!(reason.contains("verdict line"), "{reason}");
}

#[test]
fn trivial_small_limb_witness_rejected_for_multi_limb_target() {
    let tmp = TempDir::new("rs-v4-small");
    default_receipt(tmp.path());
    let contract = base_v4_contract();
    let mut metadata = base_v4_metadata(&contract);
    metadata.set(
        "modulus_class",
        PValue::obj(vec![
            ("residue_class", PValue::str("single_small_limb")),
            ("word_boundary_mersenne", PValue::Bool(false)),
        ]),
    );
    let witness = witness_with_metadata(tmp.path(), metadata);
    let (ok, reason) = rs::validate_witness_v4(&witness, &contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("modulus_class.residue_class"), "{reason}");
    assert!(reason.contains("target='multi_limb'"), "{reason}");
    assert!(reason.contains("witness='single_small_limb'"), "{reason}");
    let evaluation = evaluate_v4(tmp.path(), &witness, &contract);
    assert_eq!(evaluation.get_bool("witness_present"), Some(false));
    assert_eq!(evaluation.get_bool("in_scope"), Some(false));
    assert!(
        evaluation
            .get_str("reason")
            .unwrap_or("")
            .contains("single_small_limb"),
        "{:?}",
        evaluation.get_str("reason")
    );
}

#[test]
fn power_of_two_shift_witness_rejected_for_multi_limb_target() {
    let tmp = TempDir::new("rs-v4-shift");
    default_receipt(tmp.path());
    let contract = base_v4_contract();
    let mut metadata = base_v4_metadata(&contract);
    metadata.set(
        "modulus_class",
        PValue::obj(vec![
            ("residue_class", PValue::str("power_of_two_shift")),
            ("word_boundary_mersenne", PValue::Bool(false)),
        ]),
    );
    let witness = witness_with_metadata(tmp.path(), metadata);
    let (ok, reason) = rs::validate_witness_v4(&witness, &contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("target='multi_limb'"), "{reason}");
    assert!(reason.contains("witness='power_of_two_shift'"), "{reason}");
    let evaluation = evaluate_v4(tmp.path(), &witness, &contract);
    assert_eq!(evaluation.get_bool("in_scope"), Some(false));
}

#[test]
fn multi_limb_witness_accepted_only_when_contract_matches() {
    let tmp = TempDir::new("rs-v4-match");
    default_receipt(tmp.path());
    let contract = base_v4_contract();
    let witness = witness_with_metadata(tmp.path(), base_v4_metadata(&contract));
    let (ok, reason) = rs::validate_witness_v4(&witness, &contract, tmp.path());
    assert!(ok, "{reason}");
    let evaluation = evaluate_v4(tmp.path(), &witness, &contract);
    assert_eq!(evaluation.get_bool("witness_present"), Some(true));
    assert_eq!(evaluation.get_bool("in_scope"), Some(true));
    assert_eq!(evaluation.get_i64("valid_witness_count"), Some(1));

    let mut guard_contract = base_v4_contract();
    guard_contract
        .get_mut("preconditions")
        .unwrap()
        .set("guard_shape", PValue::str("a_lt_p"));
    let (ok, reason) = rs::validate_witness_v4(&witness, &guard_contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("preconditions.guard_shape"), "{reason}");

    let mut width_contract = base_v4_contract();
    width_contract
        .get_mut("preconditions")
        .unwrap()
        .set("limb_count", PValue::int(9));
    let (ok, reason) = rs::validate_witness_v4(&witness, &width_contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("preconditions.limb_count"), "{reason}");

    let mut mod_contract = base_v4_contract();
    mod_contract
        .get_mut("modulus_class")
        .unwrap()
        .set("residue_class", PValue::str("power_of_two_shift"));
    let (ok, reason) = rs::validate_witness_v4(&witness, &mod_contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("modulus_class.residue_class"), "{reason}");
}

#[test]
fn guarded_cmul_witness_rejected_for_full_reduction_target() {
    let tmp = TempDir::new("rs-v4-cmul");
    default_receipt(tmp.path());
    let contract = PValue::obj(vec![
        (
            "task",
            PValue::str("x86.bignum_cmul_v4_fixture.BIGNUM_CMUL_V4_FIXTURE_CORRECT"),
        ),
        ("arch", PValue::str("x86")),
        ("query_shape_class", PValue::str("constant_multiply_mod")),
        ("v4_supported", PValue::Bool(true)),
        ("operation_class", PValue::str("constant_multiply_mod")),
        (
            "preconditions",
            PValue::obj(vec![
                ("limb_count", PValue::int(6)),
                ("guard_shape", PValue::str("a_lt_p")),
                ("guard_bound_bits", PValue::Null),
                (
                    "reduction_requirement",
                    PValue::str("full_modular_reduction"),
                ),
            ]),
        ),
        (
            "modulus_class",
            PValue::obj(vec![
                ("residue_class", PValue::str("multi_limb")),
                ("word_boundary_mersenne", PValue::Bool(false)),
            ]),
        ),
    ]);
    let workspace = contract.clone();
    let mut metadata = base_v4_metadata(&contract);
    metadata.set(
        "preconditions",
        PValue::obj(vec![
            ("limb_count", PValue::int(6)),
            ("guard_shape", PValue::str("a_lt_2exp_k")),
            ("guard_bound_bits", PValue::int(320)),
            (
                "reduction_requirement",
                PValue::str("product_below_modulus"),
            ),
        ]),
    );
    metadata.set(
        "modulus_class",
        PValue::obj(vec![
            ("residue_class", PValue::str("single_small_limb")),
            ("word_boundary_mersenne", PValue::Bool(true)),
        ]),
    );
    let witness = witness_with_metadata(tmp.path(), metadata);
    let (ok, reason) = rs::validate_witness_v4(&witness, &contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("preconditions.guard_shape"), "{reason}");
    assert!(reason.contains("target='a_lt_p'"), "{reason}");
    assert!(reason.contains("witness='a_lt_2exp_k'"), "{reason}");
    assert!(
        reason.contains("preconditions.reduction_requirement"),
        "{reason}"
    );
    assert!(reason.contains("modulus_class.residue_class"), "{reason}");
    let evaluation = evaluate_v4(tmp.path(), &witness, &contract);
    assert_eq!(evaluation.get_bool("in_scope"), Some(false));
    assert!(evaluation
        .get_str("reason")
        .unwrap_or("")
        .contains("guard_shape"));

    let matching = witness_with_metadata(tmp.path(), base_v4_metadata(&workspace));
    let (ok, reason) = rs::validate_witness_v4(&matching, &workspace, tmp.path());
    assert!(ok, "{reason}");
    let eval_match = evaluate_v4(tmp.path(), &matching, &workspace);
    assert_eq!(eval_match.get_bool("in_scope"), Some(true));
}

#[test]
fn missing_or_malformed_v4_metadata_fails_closed() {
    let tmp = TempDir::new("rs-v4-missing");
    default_receipt(tmp.path());
    let contract = base_v4_contract();
    let missing = make_witness("research/receipts/verdict.md", tmp.path());
    let (ok, reason) = rs::validate_witness_v4(&missing, &contract, tmp.path());
    assert!(!ok);
    assert!(reason.contains("v4 metadata missing"), "{reason}");
    assert_eq!(
        evaluate_v4(tmp.path(), &missing, &contract).get_bool("in_scope"),
        Some(false)
    );
    let mut bad_schema_meta = base_v4_metadata(&contract);
    bad_schema_meta.set(
        "schema",
        PValue::str("tekmerion.reserve-witness-metadata/v3"),
    );
    let mut bad_rule_meta = base_v4_metadata(&contract);
    bad_rule_meta.set("rule_version", PValue::str("v3"));
    for (name, metadata) in [("schema", bad_schema_meta), ("rule_version", bad_rule_meta)] {
        let witness = witness_with_metadata(tmp.path(), metadata);
        let (ok, reason) = rs::validate_witness_v4(&witness, &contract, tmp.path());
        assert!(!ok, "{name}");
        assert!(reason.contains(name), "{name}: {reason}");
        assert_eq!(
            evaluate_v4(tmp.path(), &witness, &contract).get_bool("in_scope"),
            Some(false),
            "{name}"
        );
    }
}

#[test]
fn current_32_active_reserve_ids_scope_matches_witnesses() {
    let root = repo_root();
    let reserve = parse_pv_file(&root.join("research/axis-a/sealed-reserve.json"));
    let tasks = reserve
        .get("tasks")
        .and_then(PValue::as_arr)
        .expect("tasks");
    assert_eq!(tasks.len(), 32);
    let in_scope_ids = find_in_scope_ids();
    let tmp = TempDir::new_in_repo("rs-current");
    let out_path = tmp.path().join("reserve-classification.json");
    let result = run_bin(
        "xcii678_classify_reserve",
        &strings(&[
            "--write",
            "--out",
            out_path.to_str().unwrap(),
            "--reserve",
            root.join("research/axis-a/sealed-reserve.json")
                .to_str()
                .unwrap(),
            "--record-reserve-path",
            "research/axis-a/sealed-reserve.json",
        ]),
    );
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    let classification = parse_pv_file(&out_path);
    let rows = classification
        .get("rows")
        .and_then(PValue::as_arr)
        .expect("rows");
    let document = rs::load_witnesses(&root, None).expect("witnesses");
    let (in_scope, evaluated) = rs::filter_in_scope(rows, &document, &root);
    assert_eq!(evaluated.len(), 32);
    assert_eq!(in_scope, in_scope_ids);
    let selected = rs::select_reserve(rows, &document, 4, &root).unwrap();
    assert_eq!(selected, in_scope_ids[..4].to_vec());
    let shape_class_by_task: BTreeMap<&str, &str> = [
        (
            "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            "forward_montgomery_conversion",
        ),
        (
            "arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT",
            "forward_montgomery_conversion",
        ),
        (
            "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
            "forward_montgomery_conversion",
        ),
        (
            "x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
            "constant_multiply_mod",
        ),
        (
            "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
            "constant_multiply_mod",
        ),
    ]
    .into_iter()
    .collect();
    for item in &evaluated {
        let task = item.get_str("task").unwrap_or("");
        let expected = in_scope_ids.iter().any(|id| id == task);
        assert_eq!(item.get_bool("witness_present"), Some(expected), "{task}");
        assert_eq!(item.get_bool("in_scope"), Some(expected), "{task}");
        if expected {
            assert_eq!(
                item.get_str("shape_class"),
                shape_class_by_task.get(task).copied(),
                "{task}"
            );
        }
    }
    let forward = rs::evaluate_class("forward_montgomery_conversion", &document, &root);
    assert_eq!(forward.get_bool("witness_present"), Some(true));
    assert_eq!(forward.get_i64("valid_witness_count"), Some(6));
    let cmul = rs::evaluate_class("constant_multiply_mod", &document, &root);
    assert_eq!(cmul.get_bool("witness_present"), Some(true));
    assert_eq!(cmul.get_i64("valid_witness_count"), Some(6));
    assert_eq!(
        pv_strings(&cmul, &["arches"]),
        vec!["arm".to_string(), "x86".to_string()]
    );
    let demont = rs::evaluate_class("fixed_width_x86_demont_inverse_mod", &document, &root);
    assert_eq!(demont.get_bool("witness_present"), Some(true));
    assert!(demont.get_i64("valid_witness_count").unwrap_or(0) >= 3);
}

#[test]
fn reserve3_selector_uses_scope_module_and_reports_witness_backed_selection() {
    let root = repo_root();
    let in_scope_ids = find_in_scope_ids();
    let selection = sealed_reserve3_select::build_selection(&root).expect("selection");
    // Native equivalent of the Python module guard: the selection records the
    // canonical scope module and its digest, and build_selection computes
    // in-scope ids through reserve_scope.
    assert_eq!(
        selection.get_str("scope_module"),
        Some("tools/reserve_scope.py")
    );
    assert_eq!(
        selection.get_str("scope_module_sha256"),
        Some(sha256_file(&root.join("tools/reserve_scope.py")).as_str())
    );
    assert_eq!(
        pv_strings(&selection, &["in_scope_ids_sorted"]),
        in_scope_ids
    );
    assert_eq!(
        pv_strings(&selection, &["selected_task_ids"]),
        in_scope_ids[..4].to_vec()
    );
    assert_eq!(selection.get_bool("spend_permitted"), Some(true));
    assert!(selection
        .get_str("spend_statement")
        .unwrap_or("")
        .contains("4 witness-backed reserve id(s) selected"));
}
