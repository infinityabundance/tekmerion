//! T11.134.14 stage B acceptance tests: bounded native branch-dump
//! elimination experiment (iterative row-combination rounds, exact evidence,
//! criterion verdict, deterministic dumps). Native Rust only; no Python, no
//! network, no verdict path.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};

const RUN11: &str = "research/receipts/t11_126_11-measurements/run11_dump.txt";
const RUN11_FIXTURE: &str = "tests/fixtures/t11_131_7i/run11_dump.txt";
const BRANCH19: &str = "research/receipts/t11_126_11-measurements/branch19_dump.txt";
const RUN7: &str = "tests/fixtures/t11_131_7i/run7_dump.txt";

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

fn rounds(doc: &Json) -> &[Json] {
    doc.get("rounds")
        .and_then(Json::as_array)
        .expect("rounds array")
}

#[test]
fn t11_134_14_run11_raw_rows_iteration_reaches_zero_binary_atoms() {
    let out = run(&[
        "--mode",
        "rows",
        "--round-zero-dump-residual",
        "--max-rounds",
        "8",
        RUN11,
    ]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(
        str_field(&doc, "schema"),
        Some("tekmerion.branch-elimination-experiment/1")
    );
    assert_eq!(str_field(&doc, "mode"), Some("rows_homogeneous"));
    let initial = doc.get("initial_state").expect("initial_state");
    assert_eq!(u64_field(initial, "dump_rows"), Some(305));
    assert_eq!(u64_field(initial, "residual_binary_bad_count"), Some(12));
    let rounds = rounds(&doc);
    assert_eq!(rounds.len(), 3, "expected 3 rounds (two added-row rounds)");
    // Round 0: raw dump residual 12 binary atoms, exact 9-row basis added.
    assert_eq!(u64_field(&rounds[0], "residual_binary_bad_count"), Some(12));
    assert_eq!(u64_field(&rounds[0], "residual_bad_count"), Some(16));
    assert_eq!(str_field(&rounds[0], "status"), Some("added_rows"));
    let la0 = rounds[0].get("linear_algebra").expect("linear_algebra");
    assert_eq!(u64_field(la0, "relevant_rows"), Some(21));
    assert_eq!(u64_field(la0, "columns"), Some(12));
    assert_eq!(u64_field(la0, "rank"), Some(12));
    assert_eq!(u64_field(la0, "left_nullity"), Some(9));
    assert_eq!(u64_field(&rounds[0], "basis_emitted"), Some(9));
    assert_eq!(u64_field(&rounds[0], "rows_added_this_round"), Some(9));
    // Round 1: 6 binary atoms remain, 4 more exact rows added.
    assert_eq!(u64_field(&rounds[1], "residual_binary_bad_count"), Some(6));
    assert_eq!(u64_field(&rounds[1], "residual_bad_count"), Some(10));
    assert_eq!(str_field(&rounds[1], "status"), Some("added_rows"));
    assert_eq!(u64_field(&rounds[1], "basis_emitted"), Some(4));
    assert_eq!(u64_field(&rounds[1], "rows_added_this_round"), Some(4));
    // Round 2: 0 binary atoms, one non-binary bad atom remains; not closed.
    assert_eq!(u64_field(&rounds[2], "residual_binary_bad_count"), Some(0));
    assert_eq!(u64_field(&rounds[2], "residual_bad_count"), Some(1));
    assert_eq!(
        str_field(&rounds[2], "status"),
        Some("no_binary_residual_atoms")
    );
    assert_eq!(bool_field(&rounds[2], "closed"), Some(false));
    let remaining = rounds[2]
        .get("residual_bad_atoms")
        .and_then(Json::as_array)
        .expect("residual_bad_atoms");
    assert_eq!(remaining.len(), 1);
    assert_eq!(
        str_field(&remaining[0], "name"),
        Some("&(val (word_and (word 4294967295) sum_s157))")
    );
    let criterion = doc.get("criterion").expect("criterion");
    assert_eq!(bool_field(criterion, "met"), Some(true));
    assert_eq!(bool_field(criterion, "closed"), Some(false));
    assert_eq!(
        u64_field(criterion, "minimum_residual_binary_bad_count"),
        Some(0)
    );
    // Every emitted combination is exact, zero on target columns, and
    // normalisation-verified.
    for round in rounds.iter().take(2) {
        let combos = round
            .get("combinations")
            .and_then(Json::as_array)
            .expect("combinations");
        assert!(!combos.is_empty());
        for combo in combos {
            assert_eq!(bool_field(combo, "binary_columns_zero"), Some(true));
            assert_eq!(
                bool_field(combo, "exact_recomputation_identity"),
                Some(true)
            );
            assert_eq!(bool_field(combo, "normalization_verified"), Some(true));
            assert_eq!(bool_field(combo, "integer_inconsistent"), Some(false));
            let sources = combo
                .get("source_rows")
                .and_then(Json::as_array)
                .expect("source_rows");
            assert!(!sources.is_empty());
        }
    }
    // Root state is explicitly not reconstructable.
    let root = doc
        .get("root_state_reconstruction")
        .expect("root_state_reconstruction");
    assert_eq!(bool_field(root, "possible"), Some(false));
    assert!(!root
        .get("not_in_dump")
        .and_then(Json::as_array)
        .expect("not_in_dump")
        .is_empty());
}

#[test]
fn t11_134_14_run11_default_rows_and_affine_and_modular_results() {
    let rows = parse_json(&run(&["--mode", "rows", "--max-rounds", "8", RUN11]).stdout);
    // Without the raw round zero, the first unit elimination already leaves 6.
    assert_eq!(
        u64_field(&rounds(&rows)[0], "residual_binary_bad_count"),
        Some(6)
    );
    assert_eq!(
        bool_field(rows.get("criterion").unwrap(), "met"),
        Some(true)
    );
    assert_eq!(
        u64_field(
            rows.get("criterion").unwrap(),
            "minimum_residual_binary_bad_count"
        ),
        Some(0)
    );

    let affine = parse_json(&run(&["--mode", "affine", "--max-rounds", "8", RUN11]).stdout);
    assert_eq!(
        bool_field(affine.get("criterion").unwrap(), "met"),
        Some(false)
    );
    assert_eq!(
        u64_field(
            affine.get("criterion").unwrap(),
            "minimum_residual_binary_bad_count"
        ),
        Some(6)
    );
    assert!(
        u64_field(
            affine.get("result").unwrap(),
            "final_iterated_residual_bad_count"
        )
        .unwrap_or(0)
            > 1
    );

    let modular = parse_json(&run(&["--mode", "modular", RUN11]).stdout);
    assert_eq!(
        bool_field(modular.get("criterion").unwrap(), "met"),
        Some(false)
    );
    let closure = modular
        .get("result")
        .and_then(|r| r.get("closure"))
        .expect("closure");
    assert_eq!(bool_field(closure, "closed"), Some(false));
    assert_eq!(
        str_field(closure, "status"),
        Some("not_in_row_span_mod_candidate_modulus")
    );
    assert_eq!(u64_field(closure, "remainder_nonzero_count"), Some(1));
    let remainder = closure
        .get("remainder_entries")
        .and_then(Json::as_array)
        .expect("remainder_entries");
    assert_eq!(
        str_field(&remainder[0], "name"),
        Some("&(bitval carry_s156)")
    );
}

#[test]
fn t11_134_14_generic_dumps_and_both_run11_copies() {
    for dump in [BRANCH19, RUN7] {
        let raw = parse_json(
            &run(&[
                "--mode",
                "rows",
                "--round-zero-dump-residual",
                "--max-rounds",
                "8",
                dump,
            ])
            .stdout,
        );
        let min = u64_field(
            raw.get("criterion").unwrap(),
            "minimum_residual_binary_bad_count",
        )
        .unwrap();
        if dump == BRANCH19 {
            assert_eq!(min, 3);
            assert_eq!(
                bool_field(raw.get("criterion").unwrap(), "met"),
                Some(false)
            );
        } else {
            assert_eq!(min, 0);
            assert_eq!(bool_field(raw.get("criterion").unwrap(), "met"), Some(true));
        }
        let affine = parse_json(&run(&["--mode", "affine", "--max-rounds", "8", dump]).stdout);
        assert_eq!(
            bool_field(affine.get("criterion").unwrap(), "met"),
            Some(false)
        );
        let modular = parse_json(&run(&["--mode", "modular", dump]).stdout);
        assert_eq!(
            bool_field(modular.get("criterion").unwrap(), "met"),
            Some(false)
        );
    }
    // Both committed copies of run11 are identical and produce identical
    // output (except the source file field in the header doc).
    let a = fs::read(repo_root().join(RUN11)).expect("read run11");
    let b = fs::read(repo_root().join(RUN11_FIXTURE)).expect("read run11 fixture");
    assert_eq!(a, b);
    let out_a = parse_json(&run(&["--mode", "rows", "--max-rounds", "8", RUN11]).stdout);
    let out_b = parse_json(&run(&["--mode", "rows", "--max-rounds", "8", RUN11_FIXTURE]).stdout);
    assert_eq!(
        out_a.get("rounds").expect("rounds"),
        out_b.get("rounds").expect("rounds")
    );
    assert_eq!(
        out_a.get("result").expect("result"),
        out_b.get("result").expect("result")
    );
}

#[test]
fn t11_134_14_caps_are_bounded_and_fail_closed() {
    // Basis cap: allow one combination per round; round 0 has 9 to add, so
    // the experiment stops at the bounded cap without claiming the criterion.
    let out = run(&[
        "--mode",
        "rows",
        "--round-zero-dump-residual",
        "--max-rounds",
        "8",
        "--max-basis",
        "1",
        RUN11,
    ]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    let rounds = rounds(&doc);
    assert_eq!(rounds.len(), 1);
    assert_eq!(str_field(&rounds[0], "status"), Some("bounded_row_cap"));
    assert_eq!(bool_field(&rounds[0], "combinations_capped"), Some(true));
    assert_eq!(
        bool_field(doc.get("criterion").unwrap(), "met"),
        Some(false)
    );
    assert_eq!(u64_field(&rounds[0], "rows_added_this_round"), Some(1));

    // Missing dump refused with a nonzero exit and no stdout.
    let missing = run(&["--mode", "rows", "does/not/exist.txt"]);
    assert_ne!(missing.code, 0);
    assert!(missing.stdout.is_empty());
    assert!(!missing.stderr.is_empty());

    // The experiment source never spawns a process or invokes Python.
    let source = fs::read_to_string(repo_root().join("src/tools/branch_explain.rs")).unwrap();
    assert!(!source.contains("Command::new"));
    assert!(!source.contains("python3"));
    let bin_source = fs::read_to_string(repo_root().join("src/bin/branch_elim.rs")).unwrap();
    assert!(!bin_source.contains("Command::new"));
    assert!(!bin_source.contains("python3"));
}
