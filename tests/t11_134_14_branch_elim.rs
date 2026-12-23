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

#[test]
fn t11_135_1_run11_joint_elimination_records_derived_rows_and_split_criterion() {
    let out = run(&["--mode", "joint", RUN11]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc = parse_json(&out.stdout);
    assert_eq!(str_field(&doc, "mode"), Some("joint_binary"));
    let derived = doc.get("derived_word_rows").expect("derived_word_rows");
    assert_eq!(u64_field(derived, "word_width"), Some(64));
    assert_eq!(u64_field(derived, "rows_added"), Some(24));
    let entries = derived
        .get("entries")
        .and_then(Json::as_array)
        .expect("derived entries");
    assert_eq!(entries.len(), 18);
    let mask63 = entries
        .iter()
        .find(|entry| {
            str_field(entry, "kind") == Some("low_half_mask_remainder")
                && entry.get("mask_atom").and_then(|m| u64_field(m, "atom")) == Some(63)
        })
        .expect("atom 63 low-half mask entry");
    assert_eq!(bool_field(mask63, "added"), Some(true));
    assert_eq!(str_field(mask63, "mask"), Some("4294967295"));
    assert_eq!(u64_field(mask63, "mask_exponent"), Some(32));
    assert_eq!(
        bool_field(mask63, "quotient_remainder_row_added"),
        Some(true)
    );
    let rem_bounds = mask63.get("remainder_bounds").expect("remainder bounds");
    assert_eq!(str_field(rem_bounds, "lo"), Some("0"));
    assert_eq!(str_field(rem_bounds, "hi"), Some("1"));
    let quo_bounds = mask63.get("quotient_bounds").expect("quotient bounds");
    assert_eq!(str_field(quo_bounds, "lo"), Some("0"));
    assert_eq!(str_field(quo_bounds, "hi"), Some("0"));
    let mask_row = mask63.get("row").expect("mask row");
    let mask_terms = mask_row
        .get("terms")
        .and_then(Json::as_array)
        .expect("mask terms");
    assert_eq!(mask_terms.len(), 2);
    assert_eq!(u64_field(&mask_terms[0], "atom"), Some(63));
    assert_eq!(str_field(&mask_terms[0], "coefficient"), Some("1"));
    assert_eq!(str_field(&mask_terms[1], "coefficient"), Some("-1"));

    let rounds = doc
        .get("joint_elimination_rounds")
        .and_then(Json::as_array)
        .expect("joint_elimination_rounds");
    assert_eq!(rounds.len(), 2);
    assert_eq!(str_field(&rounds[0], "status"), Some("added_rows"));
    assert_eq!(u64_field(&rounds[0], "target_column_count"), Some(19));
    let la0 = rounds[0].get("linear_algebra").expect("linear_algebra");
    assert_eq!(u64_field(la0, "relevant_rows"), Some(46));
    assert_eq!(u64_field(la0, "columns"), Some(19));
    assert_eq!(u64_field(la0, "rank"), Some(19));
    assert_eq!(u64_field(la0, "left_nullity"), Some(27));
    assert_eq!(u64_field(&rounds[0], "basis_emitted"), Some(27));
    assert_eq!(u64_field(&rounds[0], "rows_added_this_round"), Some(27));
    let combos = rounds[0]
        .get("combinations")
        .and_then(Json::as_array)
        .expect("combinations");
    assert_eq!(combos.len(), 27);
    for combo in combos {
        assert_eq!(bool_field(combo, "binary_columns_zero"), Some(true));
        assert_eq!(
            bool_field(combo, "exact_recomputation_identity"),
            Some(true)
        );
        assert_eq!(bool_field(combo, "normalization_verified"), Some(true));
        assert_eq!(bool_field(combo, "integer_inconsistent"), Some(false));
        assert_eq!(bool_field(combo, "added"), Some(true));
    }
    assert_eq!(
        str_field(&rounds[1], "status"),
        Some("fixed_point_no_new_rows")
    );
    assert_eq!(u64_field(&rounds[1], "residual_binary_bad_count"), Some(1));
    assert_eq!(u64_field(&rounds[1], "residual_bad_count"), Some(2));
    assert_eq!(bool_field(&rounds[1], "residual_constant_bad"), Some(false));
    let rem_bad = rounds[1]
        .get("residual_bad_atoms")
        .and_then(Json::as_array)
        .expect("residual_bad_atoms");
    let residual_names: Vec<&str> = rem_bad
        .iter()
        .filter_map(|atom| str_field(atom, "name"))
        .collect();
    assert_eq!(
        residual_names,
        vec!["&synthetic rem_32(sum_s157)", "&synthetic quo_32(sum_s157)"]
    );

    let final_residual = doc.get("final_residual").expect("final_residual");
    assert_eq!(
        final_residual
            .get("bad_binary_atoms")
            .and_then(Json::as_array)
            .map(|v| v.len()),
        Some(1)
    );
    assert_eq!(bool_field(final_residual, "constant_bad"), Some(false));
    assert_eq!(bool_field(final_residual, "divisible"), Some(false));
    let criterion = doc.get("criterion").expect("criterion");
    // Tightened synthetic bounds make rem_32(sum_s157) a genuine binary
    // target; it is not forced in run11, so the criterion is honestly not met.
    assert_eq!(bool_field(criterion, "met"), Some(false));
    assert_eq!(
        bool_field(criterion, "unsplit_zero_bad_binary_atoms"),
        Some(false)
    );
    assert_eq!(
        bool_field(criterion, "unsplit_constant_divisible_by_modulus"),
        Some(true)
    );
    assert_eq!(
        bool_field(criterion, "flag_split_criterion_met"),
        Some(false)
    );
    assert!(doc
        .get("pin_forcing_events")
        .and_then(Json::as_array)
        .map(|v| v.is_empty())
        .unwrap_or(false));
    let splits = doc
        .get("flag_split_cases")
        .and_then(Json::as_array)
        .expect("flag_split_cases");
    assert_eq!(splits.len(), 5);
    let active: Vec<&Json> = splits
        .iter()
        .filter(|case| bool_field(case, "active") == Some(true))
        .collect();
    assert_eq!(active.len(), 4);
    let mut active_with_rem = 0usize;
    let mut active_with_constant_bad = 0usize;
    for case in active {
        assert_eq!(bool_field(case, "criterion_met"), Some(false));
        let bad_binary = u64_field(case, "final_residual_bad_binary_count").unwrap();
        if bad_binary == 1 {
            active_with_rem += 1;
            assert_eq!(bool_field(case, "final_residual_constant_bad"), Some(false));
        } else {
            assert_eq!(bad_binary, 0);
        }
        if bool_field(case, "final_residual_constant_bad") == Some(true) {
            active_with_constant_bad += 1;
        }
    }
    assert_eq!(active_with_rem, 2);
    assert_eq!(active_with_constant_bad, 2);
    // No derived word rows: the residual binary atom remains and the
    // criterion is not claimed.
    let raw = parse_json(&run(&["--mode", "joint", "--no-joint-word-rows", RUN11]).stdout);
    assert_eq!(
        bool_field(raw.get("criterion").unwrap(), "met"),
        Some(false)
    );
    let raw_final = raw.get("final_residual").expect("raw final_residual");
    assert_eq!(
        raw_final
            .get("bad_binary_atoms")
            .and_then(Json::as_array)
            .map(|v| v.len()),
        Some(1)
    );
}

#[test]
fn t11_135_1_branch19_and_run7_joint_results_and_determinism() {
    let branch19 = parse_json(&run(&["--mode", "joint", BRANCH19]).stdout);
    assert_eq!(
        bool_field(branch19.get("criterion").unwrap(), "met"),
        Some(true)
    );
    let b19_rounds = branch19
        .get("joint_elimination_rounds")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(b19_rounds.len(), 1);
    assert_eq!(u64_field(&b19_rounds[0], "target_column_count"), Some(22));
    let la = b19_rounds[0].get("linear_algebra").unwrap();
    assert_eq!(u64_field(la, "relevant_rows"), Some(55));
    assert_eq!(u64_field(la, "columns"), Some(22));
    assert_eq!(u64_field(la, "rank"), Some(22));
    assert_eq!(u64_field(la, "left_nullity"), Some(33));
    assert_eq!(u64_field(&b19_rounds[0], "rows_added_this_round"), Some(32));
    assert_eq!(str_field(&b19_rounds[0], "status"), Some("bounded_row_cap"));
    assert_eq!(u64_field(&b19_rounds[0], "rows_added_total"), Some(32));
    let forcing = branch19
        .get("pin_forcing_events")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(forcing.len(), 4);
    assert_eq!(
        forcing[0].get("atom").and_then(|a| str_field(a, "name")),
        Some("&(bitval carry_s138)")
    );
    assert_eq!(str_field(&forcing[0], "forced_value"), Some("0"));
    assert_eq!(
        forcing[1].get("atom").and_then(|a| str_field(a, "name")),
        Some("&(bitval carry_s48)")
    );
    assert_eq!(str_field(&forcing[1], "forced_value"), Some("0"));
    assert_eq!(
        forcing[2].get("atom").and_then(|a| str_field(a, "name")),
        Some("&synthetic rem_32(sum_s127)")
    );
    assert_eq!(str_field(&forcing[2], "forced_value"), Some("0"));
    assert_eq!(
        forcing[3].get("atom").and_then(|a| str_field(a, "name")),
        Some("&synthetic rem_32(sum_s37)")
    );
    assert_eq!(str_field(&forcing[3], "forced_value"), Some("0"));
    let b19_final = branch19.get("final_residual").unwrap();
    assert_eq!(
        b19_final
            .get("bad_binary_atoms")
            .and_then(Json::as_array)
            .map(|v| v.len()),
        Some(0)
    );
    assert_eq!(
        b19_final
            .get("bad_atoms")
            .and_then(Json::as_array)
            .map(|v| v.len()),
        Some(2)
    );
    let b19_splits: Vec<&Json> = branch19
        .get("flag_split_cases")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter(|c| bool_field(c, "active") == Some(true))
        .collect();
    assert_eq!(b19_splits.len(), 4);
    for case in b19_splits {
        assert_eq!(bool_field(case, "criterion_met"), Some(true));
    }

    let run7 = parse_json(&run(&["--mode", "joint", RUN7]).stdout);
    // Tightened synthetic bounds expose an unresolved synthetic remainder
    // binary in run7, so the joint criterion is honestly not met here.
    assert_eq!(
        bool_field(run7.get("criterion").unwrap(), "met"),
        Some(false)
    );
    let r7_rounds = run7
        .get("joint_elimination_rounds")
        .and_then(Json::as_array)
        .unwrap();
    assert_eq!(r7_rounds.len(), 3);
    assert_eq!(u64_field(&r7_rounds[0], "target_column_count"), Some(16));
    assert_eq!(u64_field(&r7_rounds[0], "rows_added_this_round"), Some(27));
    assert_eq!(str_field(&r7_rounds[1], "status"), Some("added_rows"));
    assert_eq!(u64_field(&r7_rounds[1], "target_column_count"), Some(8));
    assert_eq!(u64_field(&r7_rounds[1], "rows_added_this_round"), Some(2));
    assert_eq!(
        str_field(&r7_rounds[2], "status"),
        Some("fixed_point_no_new_rows")
    );
    let r7_splits: Vec<&Json> = run7
        .get("flag_split_cases")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter(|c| bool_field(c, "active") == Some(true))
        .collect();
    assert_eq!(r7_splits.len(), 2);
    let r7_met = r7_splits
        .iter()
        .filter(|c| bool_field(c, "criterion_met") == Some(true))
        .count();
    assert_eq!(r7_met, 1);

    let a = parse_json(&run(&["--mode", "joint", RUN11]).stdout);
    let b = parse_json(&run(&["--mode", "joint", RUN11_FIXTURE]).stdout);
    assert_eq!(
        a.get("joint_elimination_rounds").unwrap(),
        b.get("joint_elimination_rounds").unwrap()
    );
    assert_eq!(a.get("result").unwrap(), b.get("result").unwrap());
    assert_eq!(a.get("criterion").unwrap(), b.get("criterion").unwrap());
    assert_eq!(
        a.get("final_residual").unwrap(),
        b.get("final_residual").unwrap()
    );
}
