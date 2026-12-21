//! T11.134.14 stage A acceptance tests: native branch-dump obstruction
//! explainer (residual bitval/carry-chain classification, exact carry-column
//! linear algebra, deterministic output, structured refusal, generic dumps).
//! Native Rust only; no Python invoked, no network.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

static COUNTER: AtomicU64 = AtomicU64::new(0);

const RUN11: &str = "research/receipts/t11_126_11-measurements/run11_dump.txt";
const BRANCH19: &str = "research/receipts/t11_126_11-measurements/branch19_dump.txt";
const RUN7: &str = "tests/fixtures/t11_131_7i/run7_dump.txt";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_tekmerion")
}

fn temp_dir(label: &str) -> PathBuf {
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-134-14-{label}-{}-{}-{}",
        std::process::id(),
        tekmerion::tools::proc::now_unix_ms(),
        serial
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(bin());
    command.current_dir(repo_root()).args(args);
    let output = command.output().expect("run tekmerion");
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

fn validate_schema(relative: &str, value: &Json) {
    let path = repo_root().join(relative);
    schema_validate::validate_file(&path, value)
        .unwrap_or_else(|errors| panic!("{relative} validation failed: {errors:?}"));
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

fn names_of(items: &Json, key: &str) -> Vec<String> {
    items
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| str_field(item, key).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn assert_five_questions(diagnostic: &Json) {
    validate_schema("schemas/tekmerion.diagnostic.v1.json", diagnostic);
    assert_eq!(
        str_field(diagnostic, "schema"),
        Some("tekmerion.diagnostic/1")
    );
    for field in [
        "what_happened",
        "where",
        "why",
        "what_remains_valid",
        "what_next",
    ] {
        assert!(diagnostic.get(field).is_some(), "missing {field}");
    }
    let where_doc = diagnostic.get("where").unwrap();
    for field in [
        "phase",
        "stage",
        "file",
        "branch",
        "dependency",
        "target",
        "operation",
        "unknown_reasons",
    ] {
        assert!(where_doc.get(field).is_some(), "where missing {field}");
    }
    let next = diagnostic.get("what_next").unwrap();
    if bool_field(next, "command_valid") == Some(true) {
        let command = str_field(next, "command").expect("valid command");
        tekmerion::tools::diagnostics::validate_recovery_command(command)
            .unwrap_or_else(|error| panic!("invalid recovery command {command}: {error}"));
    } else {
        assert!(str_field(next, "reason_if_no_command").is_some());
    }
}

fn assert_no_python_key_recursive(value: &Json) {
    match value {
        Json::Obj(map) => {
            for (key, item) in map {
                assert!(
                    !key.contains("python"),
                    "branch explanation must not claim/record a Python runtime invocation: {key}"
                );
                assert_no_python_key_recursive(item);
            }
        }
        Json::Arr(items) => {
            for item in items {
                assert_no_python_key_recursive(item);
            }
        }
        Json::Str(text) => {
            assert!(
                !text.contains("python3 "),
                "unexpected python3 command text: {text}"
            );
        }
        _ => {}
    }
}

#[test]
fn t11_134_14_branch53_dump_classifies_residual_bitvals_and_carry_chain() {
    let out = run(&["explain", "--branch-dump", RUN11, "--format", "json"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    validate_schema("schemas/tekmerion.obstruction-explanation.v1.json", &doc);
    assert_five_questions(doc.get("diagnostic").expect("diagnostic"));
    assert_eq!(
        str_field(&doc, "schema"),
        Some("tekmerion.obstruction-explanation/1")
    );
    assert_eq!(str_field(&doc, "record_class"), Some("branch_dump"));
    assert_eq!(str_field(&doc, "diagnostic_code"), Some("TKM-O1002"));
    assert_no_python_key_recursive(&doc);

    let branch = doc.get("branch_obstruction").expect("branch_obstruction");
    let counts = branch.get("counts").expect("counts");
    assert_eq!(u64_field(counts, "atoms"), Some(295));
    assert_eq!(u64_field(counts, "rows"), Some(305));
    assert_eq!(u64_field(counts, "bounds"), Some(590));
    assert_eq!(u64_field(counts, "bad"), Some(16));
    assert_eq!(u64_field(counts, "split"), Some(12));
    assert_eq!(u64_field(counts, "residual_binary_bitval_atoms"), Some(12));
    assert_eq!(u64_field(counts, "residual_nonbinary_bad_atoms"), Some(4));
    assert_eq!(u64_field(counts, "select_flag_rows"), Some(3));
    assert_eq!(u64_field(counts, "residual_select_flag_atoms"), Some(0));

    let residual = branch.get("residual").expect("residual");
    let binary = residual.get("binary_bitval_atoms").expect("binary atoms");
    let binary_items = binary.as_array().expect("array");
    assert_eq!(binary_items.len(), 12);
    let mut binary_names = names_of(binary, "name");
    binary_names.sort();
    assert_eq!(
        binary_names,
        vec![
            "&(bitval carry_s106)",
            "&(bitval carry_s125)",
            "&(bitval carry_s156)",
            "&(bitval carry_s30)",
            "&(bitval carry_s32)",
            "&(bitval carry_s33)",
            "&(bitval carry_s34)",
            "&(bitval carry_s42)",
            "&(bitval carry_s45)",
            "&(bitval carry_s46)",
            "&(bitval carry_s63)",
            "&(bitval carry_s94)",
        ]
    );
    for item in binary_items {
        assert_eq!(
            str_field(item, "classification"),
            Some("residual_binary_bitval_carry")
        );
        assert_eq!(bool_field(item, "split"), Some(true));
        assert_eq!(bool_field(item, "bad"), Some(true));
        assert_eq!(bool_field(item, "select_flag_pair"), Some(false));
        let bounds = item.get("bounds").unwrap();
        assert_eq!(str_field(bounds, "lo"), Some("0"));
        assert_eq!(str_field(bounds, "hi"), Some("1"));
        assert!(
            item.get("defining_rows")
                .and_then(Json::as_array)
                .is_some_and(|rows| !rows.is_empty()),
            "residual bitval must have defining rows"
        );
        assert!(item.get("component").and_then(Json::as_u64).is_some());
    }
    // Carry-out -> next carry-in links are structurally derived from the
    // carry-weight rows (base 2^64 on the out atom, -1 on the next atom).
    let by_atom = |atom: i64| {
        binary_items
            .iter()
            .find(|item| item.get("atom").and_then(Json::as_u64) == Some(atom as u64))
            .unwrap_or_else(|| panic!("missing residual atom {atom}"))
    };
    let atom66 = by_atom(66);
    let out_links = atom66
        .get("carry_out_links")
        .and_then(Json::as_array)
        .expect("carry_out_links");
    assert_eq!(out_links.len(), 1);
    assert_eq!(u64_field(&out_links[0], "row"), Some(25));
    assert_eq!(
        out_links[0].get("to").and_then(|to| u64_field(to, "atom")),
        Some(68)
    );
    let atom218 = by_atom(218);
    assert_eq!(
        atom218
            .get("carry_out_links")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .map(|link| link.get("to").and_then(|to| u64_field(to, "atom")))
            .collect::<Vec<_>>(),
        vec![Some(220)]
    );

    let nonbinary = residual
        .get("nonbinary_bad_atoms")
        .and_then(Json::as_array)
        .expect("nonbinary atoms");
    assert_eq!(nonbinary.len(), 4);
    let mut nonbinary_names = names_of(residual.get("nonbinary_bad_atoms").unwrap(), "name");
    nonbinary_names.sort();
    assert_eq!(
        nonbinary_names,
        vec![
            "&(val (word_ushr sum_s23 32))",
            "&(val a_1)",
            "&(val a_2)",
            "&(val a_5)",
        ]
    );

    let classification = branch.get("classification").expect("classification");
    let expectation = classification
        .get("expectation_check")
        .expect("expectation_check");
    assert_eq!(bool_field(expectation, "matches"), Some(false));
    assert_eq!(u64_field(expectation, "residual_component_count"), Some(7));
    assert_eq!(
        expectation
            .get("residual_component_sizes")
            .and_then(Json::as_array)
            .unwrap()
            .iter()
            .filter_map(Json::as_u64)
            .collect::<Vec<_>>(),
        vec![9, 9, 6, 9, 9, 6, 9]
    );
    let select_rows = classification
        .get("select_flags")
        .and_then(|s| s.get("rows"))
        .and_then(Json::as_array)
        .expect("select flag rows");
    assert_eq!(select_rows.len(), 3);
    assert_eq!(
        select_rows
            .iter()
            .filter_map(|row| u64_field(row, "row"))
            .collect::<Vec<_>>(),
        vec![275, 276, 277]
    );
    assert_eq!(
        classification
            .get("base")
            .and_then(|b| str_field(b, "value")),
        Some("18446744073709551616")
    );
    let carry_graph = classification.get("carry_graph").expect("carry_graph");
    assert!(u64_field(carry_graph, "edge_count").unwrap() > 0);
}

#[test]
fn t11_134_14_exact_linear_algebra_proposes_and_verifies_cancellation() {
    let out = run(&["explain", "--branch-dump", RUN11, "--format", "json"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let branch = doc.get("branch_obstruction").expect("branch_obstruction");
    let linear = branch.get("linear_algebra").expect("linear_algebra");

    let matrix = linear.get("matrix").expect("matrix");
    assert_eq!(u64_field(matrix, "rows"), Some(21));
    assert_eq!(u64_field(matrix, "columns"), Some(12));
    assert_eq!(u64_field(matrix, "rank"), Some(12));
    assert_eq!(u64_field(matrix, "left_nullity"), Some(9));

    let basis = linear.get("basis").expect("basis");
    assert_eq!(u64_field(basis, "dimension"), Some(9));
    assert_eq!(u64_field(basis, "emitted"), Some(9));
    assert_eq!(u64_field(basis, "omitted"), Some(0));
    assert_eq!(bool_field(basis, "all_verified_exact"), Some(true));
    assert_eq!(bool_field(basis, "all_cancel_carry_columns"), Some(true));
    assert_eq!(
        bool_field(basis, "all_cancel_select_flag_columns"),
        Some(true)
    );
    let entries = basis.get("entries").and_then(Json::as_array).unwrap();
    assert_eq!(entries.len(), 9);
    for entry in entries {
        let combined = entry.get("combined_row").expect("combined_row");
        assert_eq!(bool_field(combined, "carry_columns_zero"), Some(true));
        assert_eq!(bool_field(combined, "select_flag_columns_zero"), Some(true));
        assert_eq!(
            bool_field(combined, "exact_recomputation_verified"),
            Some(true)
        );
        assert!(u64_field(combined, "atom_count").unwrap() > 0);
        assert!(entry
            .get("row_multipliers")
            .and_then(Json::as_array)
            .is_some_and(|m| !m.is_empty()));
        let rounding = combined.get("integer_rounding").expect("integer rounding");
        assert_eq!(
            bool_field(rounding, "constant_divisible_by_coefficient_gcd"),
            Some(true)
        );
        assert_eq!(bool_field(rounding, "integer_inconsistent"), Some(false));
    }

    let proposal = linear.get("proposal").expect("proposal");
    assert_eq!(bool_field(proposal, "available"), Some(true));
    assert_eq!(bool_field(proposal, "verified_exact"), Some(true));
    assert_eq!(
        bool_field(proposal, "cancels_all_carry_columns"),
        Some(true)
    );
    assert_eq!(
        bool_field(proposal, "cancels_all_select_flag_columns"),
        Some(true)
    );
    assert_eq!(
        bool_field(proposal, "matches_computed_left_nullspace_basis"),
        Some(false)
    );
    assert_eq!(
        bool_field(proposal, "in_left_nullspace_of_carry_columns"),
        Some(false)
    );
    assert_eq!(str_field(proposal, "denominator"), Some("4294967296"));
    assert_eq!(
        proposal
            .get("row_multipliers")
            .and_then(Json::as_array)
            .map(|items| items.len()),
        Some(10)
    );
    assert_eq!(u64_field(proposal, "remaining_bad_count"), Some(27));
    assert_eq!(u64_field(proposal, "remaining_bad_binary_count"), Some(7));
    assert_eq!(
        bool_field(proposal, "remaining_constant_bad_mod_candidate"),
        Some(false)
    );

    let verification = linear
        .get("residual_cancellation")
        .and_then(|r| r.get("verification"))
        .expect("residual verification");
    assert_eq!(
        bool_field(verification, "exact_recomputation_identity"),
        Some(true)
    );
    assert_eq!(
        bool_field(verification, "all_carry_columns_cancelled"),
        Some(true)
    );
    assert_eq!(
        bool_field(verification, "all_select_flag_columns_cancelled"),
        Some(true)
    );
    assert!(verification
        .get("carry_columns_remaining")
        .and_then(Json::as_array)
        .is_some_and(|items| items.is_empty()));
    assert!(verification
        .get("select_flag_columns_remaining")
        .and_then(Json::as_array)
        .is_some_and(|items| items.is_empty()));
    let original_bad = verification
        .get("remaining_original_bad_atoms")
        .and_then(Json::as_array)
        .expect("original bad list");
    assert_eq!(original_bad.len(), 4);
    assert_eq!(
        names_of(
            verification.get("remaining_original_bad_atoms").unwrap(),
            "name"
        )
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .len(),
        4
    );

    let application = linear
        .get("basis_application_unit_elim")
        .expect("basis application");
    assert_eq!(bool_field(application, "available"), Some(true));
    assert_eq!(u64_field(application, "rows_added"), Some(9));
    assert_eq!(
        u64_field(application, "remaining_residual_binary_count"),
        Some(0)
    );
    assert_eq!(u64_field(application, "remaining_bad_count"), Some(10));
    assert_eq!(
        u64_field(application, "remaining_bad_binary_count"),
        Some(6)
    );
    assert_eq!(
        bool_field(application, "remaining_constant_bad_mod_candidate"),
        Some(true)
    );
    let free_names: std::collections::BTreeSet<String> =
        names_of(application.get("free_atoms").unwrap(), "name")
            .into_iter()
            .collect();
    assert_eq!(free_names.len(), 6);
    assert!(free_names.contains("&(val a_0)"));
    assert!(free_names.contains("&(val a_5)"));

    let answer = linear.get("answer").expect("answer");
    assert_eq!(bool_field(answer, "cancels_all_carry_columns"), Some(true));
    assert_eq!(
        bool_field(answer, "homogeneous_basis_cancels_all_carry_columns"),
        Some(true)
    );
    assert_eq!(bool_field(answer, "basis_verified_exact"), Some(true));
    let answer_text = str_field(answer, "answer").expect("answer text");
    assert!(answer_text.starts_with("yes:"));
    assert!(answer_text.contains("does not close the branch"));
}

#[test]
fn t11_134_14_explainer_human_json_deterministic_and_existing_explain_unchanged() {
    let first = run(&["explain", "--branch-dump", RUN11, "--format", "json"]);
    let second = run(&["explain", "--branch-dump", RUN11, "--format", "json"]);
    assert_eq!(first.code, 0, "stderr: {}", first.stderr);
    assert_eq!(second.code, 0, "stderr: {}", second.stderr);
    assert_eq!(
        first.stdout, second.stdout,
        "branch explanation must be deterministic"
    );

    let human = run(&["explain", "--branch-dump", RUN11, "--format", "human"]);
    assert_eq!(human.code, 0, "stderr: {}", human.stderr);
    for needle in [
        "branch obstruction ",
        "counts: atoms=295 rows=305 bounds=590 bad=16 split=12",
        "expectation_check: matches=false",
        "residual binary bitval atoms (12)",
        "linear_algebra: rows=21 columns=12 rank=12 left_nullity=9",
        "basis: dimension=9",
        "basis_application_unit_elim:",
        "proposal:",
        "answer: yes:",
        "diagnostic: code=TKM-O1002 outcome=INCONCLUSIVE",
        "what_happened:",
        "what_remains_valid:",
        "what_next:",
    ] {
        assert!(
            human.stdout.contains(needle),
            "human branch explain missing {needle:?}:\n{}",
            human.stdout
        );
    }

    // Existing research/failures explain path is unchanged (same schema and no
    // branch_obstruction field).
    let existing = run(&["explain", "0180002735f9", "--json"]);
    assert_eq!(existing.code, 0, "stderr: {}", existing.stderr);
    let doc = parse_json(&existing.stdout);
    validate_schema("schemas/tekmerion.obstruction-explanation.v1.json", &doc);
    assert_eq!(
        str_field(&doc, "schema"),
        Some("tekmerion.obstruction-explanation/1")
    );
    assert_eq!(str_field(&doc, "record_class"), Some("diagnosis"));
    assert_eq!(str_field(&doc, "diagnostic_code"), Some("TKM-O1001"));
    assert!(doc.get("branch_obstruction").is_none());
    assert_five_questions(doc.get("diagnostic").unwrap());

    let human_existing = run(&["explain", "0180002735f9", "--format", "human"]);
    assert_eq!(human_existing.code, 0);
    assert!(human_existing
        .stdout
        .contains("classification: obstruction_class=resource_exhaustion"));
    assert!(human_existing.stdout.contains("what_next:"));

    // Discovery/help/capabilities expose the additive option.
    let help = run(&["help", "explain", "--json"]);
    assert_eq!(help.code, 0, "stderr: {}", help.stderr);
    let help_doc = parse_json(&help.stdout);
    validate_schema("schemas/tekmerion.help.v1.json", &help_doc);
    assert!(str_field(&help_doc, "usage")
        .unwrap_or("")
        .contains("--branch-dump"));
    assert!(help_doc
        .get("options")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .any(|item| item.as_str() == Some("--branch-dump <path>")));

    let capabilities = run(&["capabilities", "--json"]);
    assert_eq!(capabilities.code, 0, "stderr: {}", capabilities.stderr);
    let cap = parse_json(&capabilities.stdout);
    let explain_support = cap
        .get("ai_contract")
        .and_then(|c| c.get("support_matrix"))
        .and_then(|m| m.get("explain"))
        .and_then(Json::as_array)
        .expect("explain support matrix");
    assert!(explain_support
        .iter()
        .any(|flag| flag.as_str() == Some("--branch-dump")));
    assert!(explain_support
        .iter()
        .any(|flag| flag.as_str() == Some("--dependencies")));
}

#[test]
fn t11_134_14_malformed_and_missing_dump_refuse_with_structured_error() {
    // Missing path: structured not-found error with five-question diagnostic.
    let missing_path = temp_dir("missing").join("does-not-exist.txt");
    let missing = run(&[
        "explain",
        "--branch-dump",
        missing_path.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(
        missing.code, 3,
        "stdout: {}\nstderr: {}",
        missing.stdout, missing.stderr
    );
    let err = parse_json(&missing.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(str_field(&err, "code"), Some("not-found"));
    assert_eq!(str_field(&err, "diagnostic_code"), Some("TKM-E0102"));
    assert_eq!(
        err.get("detail").and_then(|d| str_field(d, "reason_code")),
        Some("branch-dump-not-found")
    );
    assert_five_questions(err.get("diagnostic").expect("diagnostic"));
    let _ = fs::remove_dir_all(missing_path.parent().unwrap());

    // Existing file that is not a branch dump: structured unsupported refusal.
    let dir = temp_dir("malformed");
    let not_a_dump = dir.join("not_a_dump.txt");
    fs::write(&not_a_dump, "hello\nnot a branch dump\n").expect("write malformed dump");
    let malformed = run(&[
        "explain",
        "--branch-dump",
        not_a_dump.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(
        malformed.code, 5,
        "stdout: {}\nstderr: {}",
        malformed.stdout, malformed.stderr
    );
    let err = parse_json(&malformed.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(str_field(&err, "code"), Some("unsupported"));
    assert_eq!(str_field(&err, "diagnostic_code"), Some("TKM-E0105"));
    assert_eq!(
        err.get("detail").and_then(|d| str_field(d, "reason_code")),
        Some("branch-dump-missing-header")
    );
    assert_five_questions(err.get("diagnostic").expect("diagnostic"));

    // Header/body count mismatch: structured invalid-input refusal.
    let mismatch = dir.join("mismatch_dump.txt");
    fs::write(
        &mismatch,
        "n_atoms=2 n_rows=0 n_bounds=0 bad=0 split=0 forced=0 tag=split_refuse\n\
         atom 0 &(bitval carry_s1)\n",
    )
    .expect("write mismatch dump");
    let mismatch_out = run(&[
        "explain",
        "--branch-dump",
        mismatch.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(mismatch_out.code, 2, "stdout: {}", mismatch_out.stdout);
    let err = parse_json(&mismatch_out.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(str_field(&err, "code"), Some("invalid-input"));
    assert_eq!(str_field(&err, "diagnostic_code"), Some("TKM-E0101"));
    assert_eq!(
        err.get("detail").and_then(|d| str_field(d, "reason_code")),
        Some("branch-dump-header-mismatch")
    );
    assert_five_questions(err.get("diagnostic").expect("diagnostic"));

    // Conflicting selector + --branch-dump refuses closed.
    let conflict = run(&["explain", "0180002735f9", "--branch-dump", RUN11, "--json"]);
    assert_eq!(conflict.code, 2);
    let err = parse_json(&conflict.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(
        err.get("detail").and_then(|d| str_field(d, "reason_code")),
        Some("conflicting-branch-dump-options")
    );

    // Missing value for --branch-dump.
    let missing_value = run(&["explain", "--branch-dump", "--json"]);
    assert_eq!(missing_value.code, 2);
    let err = parse_json(&missing_value.stdout);
    validate_schema("schemas/tekmerion.cli-error.v1.json", &err);
    assert_eq!(
        err.get("detail").and_then(|d| str_field(d, "reason_code")),
        Some("missing-option-value")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn t11_134_14_generic_for_different_dumps() {
    // Branch-19 dump: different residual set, select-flag rows, row count and
    // atom count; the explainer derives them generically.
    let out = run(&["explain", "--branch-dump", BRANCH19, "--format", "json"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    validate_schema("schemas/tekmerion.obstruction-explanation.v1.json", &doc);
    let branch = doc.get("branch_obstruction").unwrap();
    let counts = branch.get("counts").unwrap();
    assert_eq!(u64_field(counts, "atoms"), Some(296));
    assert_eq!(u64_field(counts, "rows"), Some(264));
    assert_eq!(u64_field(counts, "bounds"), Some(592));
    assert_eq!(u64_field(counts, "bad"), Some(13));
    assert_eq!(u64_field(counts, "split"), Some(12));
    assert_eq!(u64_field(counts, "residual_binary_bitval_atoms"), Some(12));
    assert_eq!(u64_field(counts, "residual_nonbinary_bad_atoms"), Some(1));
    assert_eq!(u64_field(counts, "select_flag_rows"), Some(4));
    let residual = branch.get("residual").unwrap();
    let mut binary_names = names_of(residual.get("binary_bitval_atoms").unwrap(), "name");
    binary_names.sort();
    assert!(binary_names.contains(&"&(bitval carry_s48)".to_string()));
    assert!(binary_names.contains(&"&(bitval carry_s138)".to_string()));
    assert_eq!(
        names_of(residual.get("nonbinary_bad_atoms").unwrap(), "name"),
        vec!["&(val a_2)".to_string()]
    );
    let expectation = branch
        .get("classification")
        .and_then(|c| c.get("expectation_check"))
        .unwrap();
    assert_eq!(bool_field(expectation, "matches"), Some(false));
    assert_eq!(u64_field(expectation, "residual_component_count"), Some(7));
    let linear = branch.get("linear_algebra").unwrap();
    let matrix = linear.get("matrix").unwrap();
    assert_eq!(u64_field(matrix, "rows"), Some(20));
    assert_eq!(u64_field(matrix, "columns"), Some(12));
    assert_eq!(u64_field(matrix, "rank"), Some(12));
    assert_eq!(u64_field(matrix, "left_nullity"), Some(8));
    assert_eq!(
        u64_field(linear.get("basis").unwrap(), "dimension"),
        Some(8)
    );
    let proposal = linear.get("proposal").unwrap();
    assert_eq!(bool_field(proposal, "verified_exact"), Some(true));
    assert_eq!(
        bool_field(proposal, "cancels_all_carry_columns"),
        Some(true)
    );
    assert_eq!(
        bool_field(proposal, "cancels_all_select_flag_columns"),
        Some(true)
    );
    assert_eq!(str_field(proposal, "denominator"), Some("1"));
    assert_eq!(u64_field(proposal, "remaining_bad_count"), Some(14));
    assert_eq!(u64_field(proposal, "remaining_bad_binary_count"), Some(5));
    let application = linear.get("basis_application_unit_elim").unwrap();
    assert_eq!(u64_field(application, "rows_added"), Some(8));
    assert_eq!(u64_field(application, "remaining_bad_count"), Some(4));
    assert_eq!(
        u64_field(application, "remaining_residual_binary_count"),
        Some(3)
    );

    // Run-7 dump: 8 residual split atoms; generic behavior stays bounded.
    let out7 = run(&["explain", "--branch-dump", RUN7, "--format", "json"]);
    assert_eq!(out7.code, 0, "stderr: {}", out7.stderr);
    let doc7 = parse_json(&out7.stdout);
    validate_schema("schemas/tekmerion.obstruction-explanation.v1.json", &doc7);
    let branch7 = doc7.get("branch_obstruction").unwrap();
    let counts7 = branch7.get("counts").unwrap();
    assert_eq!(u64_field(counts7, "atoms"), Some(295));
    assert_eq!(u64_field(counts7, "rows"), Some(301));
    assert_eq!(u64_field(counts7, "bad"), Some(9));
    assert_eq!(u64_field(counts7, "split"), Some(8));
    assert_eq!(u64_field(counts7, "residual_binary_bitval_atoms"), Some(8));
    assert_eq!(u64_field(counts7, "select_flag_rows"), Some(3));
    let linear7 = branch7.get("linear_algebra").unwrap();
    let matrix7 = linear7.get("matrix").unwrap();
    assert_eq!(u64_field(matrix7, "columns"), Some(8));
    assert_eq!(u64_field(matrix7, "rank"), Some(8));
    assert_eq!(u64_field(matrix7, "left_nullity"), Some(7));
    assert_eq!(
        bool_field(linear7.get("proposal").unwrap(), "verified_exact"),
        Some(true)
    );
    assert_eq!(
        bool_field(
            linear7.get("proposal").unwrap(),
            "cancels_all_carry_columns"
        ),
        Some(true)
    );
}

#[test]
fn t11_134_14_no_python_subprocess_in_explainer_and_no_stray_python_files() {
    let source = fs::read_to_string(repo_root().join("src/tools/branch_explain.rs"))
        .expect("read branch_explain.rs");
    for needle in [
        "Command::new",
        "std::process::Command",
        "python3",
        "import sys",
        "subprocess",
    ] {
        assert!(
            !source.contains(needle),
            "branch_explain.rs must not contain {needle:?}"
        );
    }
    // The explainer source only reads the given dump path and never invokes an
    // external interpreter.
    assert!(source.contains("parse_dump_text"));
    assert!(!source.contains(".py\""));
}
