//! Port of `research/experiments/xcii533/test_generator_defaults.py`
//! (T11.131.7f).

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::path::PathBuf;

use support::*;
use tekmerion::tools::asm_mutations as am;
use tekmerion::tools::experiment_identity::py_eq;
use tekmerion::tools::generate_variants::{self as gv, GeneratorPaths, SpecSource};
use tekmerion::tools::py_json::{self, ParseOptions, J};

fn parse_fixture(rel: &str) -> J {
    py_json::parse(&fixture_text(rel), ParseOptions::relaxed()).unwrap()
}

#[test]
fn no_argument_defaults_are_historical() {
    let (args, help) = gv::parse_args(&[]).unwrap();
    assert!(!help);
    assert_eq!(args.seed_register, 464);
    assert_eq!(args.seed_reorder, 4641);
    assert_eq!(args.seed_substitution, 4661);
    assert_eq!(args.out_root, None);
    assert_eq!(args.manifest, None);
    assert_eq!(args.tag, None);
    assert_eq!(args.experiment, "XCII.464");
    let expected = parse_fixture("generate/specs_expected.json");
    let defaults = expected.get("defaults").unwrap();
    assert_eq!(defaults.get("seed_register").and_then(J::as_i64), Some(464));
    assert_eq!(defaults.get("seed_reorder").and_then(J::as_i64), Some(4641));
    assert_eq!(
        defaults.get("seed_substitution").and_then(J::as_i64),
        Some(4661)
    );
    assert_eq!(defaults.get("tag"), Some(&J::Null));
    assert_eq!(
        defaults.get("experiment").and_then(J::as_str),
        Some("XCII.464")
    );
}

#[test]
fn default_paths_are_historical() {
    let root = repo_root();
    let paths = GeneratorPaths::new(&root);
    assert_eq!(paths.bench, root.join(".bench/xcii464"));
    assert_eq!(
        paths.s2n_obj_dir,
        root.join(".bench/s2n-bignum/x86/generic")
    );
    assert_eq!(paths.tag, "xcii464");
    assert_eq!(
        paths.manifest,
        root.join("research/experiments/xcii464/manifest.json")
    );
}

fn check_operator_selected(op: &str, source: &mut SpecSource, expected: &J) {
    let entries = expected.as_arr().unwrap();
    let max_index = entries
        .iter()
        .filter_map(|e| e.get("index").and_then(J::as_i64))
        .max()
        .unwrap_or(0) as usize;
    let mut by_index: Vec<Option<J>> = vec![None; max_index + 1];
    for position in 0..=max_index {
        let spec = source
            .next_spec()
            .unwrap_or_else(|| panic!("{op}: spec stream ended at {position}"))
            .unwrap();
        let sha = tekmerion::tools::experiment_identity::sha256_bytes(spec.source.as_bytes());
        by_index[position] = Some(J::obj(vec![
            ("source_sha256", J::str(sha)),
            ("metadata", spec.meta.clone()),
            (
                "role_map",
                spec.meta.get("role_map").cloned().unwrap_or(J::Null),
            ),
        ]));
    }
    for entry in entries {
        let index = entry.get("index").and_then(J::as_i64).unwrap() as usize;
        let actual = by_index[index].as_ref().unwrap();
        assert_eq!(
            actual.get("source_sha256"),
            entry.get("source_sha256"),
            "{op}[{index}] source sha differs"
        );
        assert!(
            py_eq(
                actual.get("metadata").unwrap(),
                entry.get("metadata").unwrap()
            ),
            "{op}[{index}] metadata differs"
        );
        let expected_role = entry.get("role_map").cloned().unwrap_or(J::Null);
        if !matches!(expected_role, J::Null) {
            assert!(
                py_eq(actual.get("role_map").unwrap(), &expected_role),
                "{op}[{index}] role_map differs"
            );
        }
    }
}

#[test]
fn default_seed_specs_match_recorded_manifest_sample() {
    let expected = parse_fixture("generate/specs_expected.json");
    let selected = expected.get("default_selected").unwrap();
    let original = fixture_text("generate/original.S");
    let plain = fixture_text("generate/original.clean.S");

    let mut source = SpecSource::register(&original, gv::SEED);
    check_operator_selected(
        "register_permutation",
        &mut source,
        selected.get("register_permutation").unwrap(),
    );
    let mut source = SpecSource::schedule(&plain, gv::SEED_REORDER);
    check_operator_selected(
        "schedule_reordering",
        &mut source,
        selected.get("schedule_reordering").unwrap(),
    );
    let mut source = SpecSource::substitution(&plain, gv::SEED_SUBST);
    check_operator_selected(
        "instruction_substitution",
        &mut source,
        selected.get("instruction_substitution").unwrap(),
    );
}

#[test]
fn held_out_first_specs_match_python_and_overrides_change_sequence() {
    let expected = parse_fixture("generate/specs_expected.json");
    let held = expected.get("held_out_first").unwrap();
    let original = fixture_text("generate/original.S");
    let plain = fixture_text("generate/original.clean.S");
    for (name, source) in [
        ("register_5331", SpecSource::register(&original, 5331)),
        ("register_5334", SpecSource::register(&original, 5334)),
        ("schedule_5332", SpecSource::schedule(&plain, 5332)),
        ("schedule_5335", SpecSource::schedule(&plain, 5335)),
        ("substitution_5333", SpecSource::substitution(&plain, 5333)),
        ("substitution_5336", SpecSource::substitution(&plain, 5336)),
    ] {
        let mut source = source;
        let spec = source.next_spec().unwrap().unwrap();
        let sha = tekmerion::tools::experiment_identity::sha256_bytes(spec.source.as_bytes());
        let want = held.get(name).unwrap();
        assert_eq!(
            sha,
            want.get("source_sha256").and_then(J::as_str).unwrap(),
            "{name} source sha"
        );
        assert!(
            py_eq(&spec.meta, want.get("meta").unwrap()),
            "{name} metadata"
        );
    }

    let first_default = SpecSource::register(&original, 464)
        .next_spec()
        .unwrap()
        .unwrap();
    let first_held = SpecSource::register(&original, 5331)
        .next_spec()
        .unwrap()
        .unwrap();
    assert!(!py_eq(
        first_default.meta.get("canonical_perm_index").unwrap(),
        first_held.meta.get("canonical_perm_index").unwrap()
    ));
    let a: Vec<String> = am::generate_reorders(&am::parse(&plain), 4641, 50, 3)
        .iter()
        .map(|s| s.get("source").unwrap().as_str().unwrap().to_string())
        .collect();
    let b: Vec<String> = am::generate_reorders(&am::parse(&plain), 5332, 50, 3)
        .iter()
        .map(|s| s.get("source").unwrap().as_str().unwrap().to_string())
        .collect();
    assert_ne!(a, b);
    let a: Vec<String> = am::generate_substitutions(&am::parse(&plain), 4661, 50)
        .iter()
        .map(|s| s.get("source").unwrap().as_str().unwrap().to_string())
        .collect();
    let b: Vec<String> = am::generate_substitutions(&am::parse(&plain), 5333, 50)
        .iter()
        .map(|s| s.get("source").unwrap().as_str().unwrap().to_string())
        .collect();
    assert_ne!(a, b);
}

#[test]
fn asm_analysis_matches_python_sample() {
    let expected = parse_fixture("generate/asm_sample_expected.json");
    for entry in expected.as_arr().unwrap() {
        let line = entry.get("line").unwrap().as_str().unwrap();
        let actual = am::analyze(line);
        if entry.get("kind").and_then(J::as_str) == Some("fixed") {
            assert!(!actual.instr, "line {line:?}");
            assert_eq!(actual.text, entry.get("text").unwrap().as_str().unwrap());
            continue;
        }
        assert!(actual.instr, "line {line:?}");
        let strings = |items: &[J]| -> Vec<String> {
            items
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(actual.mnem, entry.get("mnem").unwrap().as_str().unwrap());
        assert_eq!(
            actual.operands,
            strings(entry.get("operands").unwrap().as_arr().unwrap())
        );
        assert_eq!(
            actual.reads.into_iter().collect::<Vec<_>>(),
            strings(entry.get("reads").unwrap().as_arr().unwrap())
        );
        assert_eq!(
            actual.writes.into_iter().collect::<Vec<_>>(),
            strings(entry.get("writes").unwrap().as_arr().unwrap())
        );
        assert_eq!(
            actual.reads_flags.into_iter().collect::<Vec<_>>(),
            strings(entry.get("reads_flags").unwrap().as_arr().unwrap())
        );
        assert_eq!(
            actual.writes_flags.into_iter().collect::<Vec<_>>(),
            strings(entry.get("writes_flags").unwrap().as_arr().unwrap())
        );
        assert_eq!(
            actual.mem_read,
            entry.get("mem_read").unwrap().as_bool().unwrap()
        );
        assert_eq!(
            actual.mem_write,
            entry.get("mem_write").unwrap().as_bool().unwrap()
        );
        assert_eq!(
            actual.control,
            entry.get("control").unwrap().as_bool().unwrap()
        );
    }
}

#[test]
fn refusal_summary_and_selection_match_python() {
    let refusals = parse_fixture("generate/refusal_expected.json");
    for (sample, want) in refusals.as_obj().unwrap() {
        assert_eq!(
            gv::classify_refusal(sample),
            want.as_str().unwrap(),
            "sample {sample:?}"
        );
    }

    let mut results: Vec<J> = Vec::new();
    for (i, rc) in [0, 0, 1, 0, 1].iter().enumerate() {
        let (answer, sha, bytes) = if *rc == 0 {
            (
                J::str(format!("ans/{i}")),
                J::str(if i == 0 {
                    "1".repeat(64)
                } else if i == 1 {
                    "2".repeat(64)
                } else {
                    "1".repeat(64)
                }),
                J::uint(5),
            )
        } else {
            (J::Null, J::Null, J::Null)
        };
        results.push(J::obj(vec![
            ("index", J::uint(i as u64)),
            ("emitter_rc", J::int(*rc)),
            ("route_lines", J::arr(Vec::new())),
            ("wrote", J::Null),
            ("answer", answer),
            ("answer_sha256", sha),
            ("answer_bytes", bytes),
            ("contains_MADD_PASS_CARRIES", J::bool(false)),
            ("contains_literal_PASS_CLOSE_TACTIC", J::bool(false)),
            (
                "refusal_class",
                if *rc == 0 {
                    J::Null
                } else if i == 2 {
                    J::str("refused-at-close")
                } else {
                    J::str("other-error")
                },
            ),
            (
                "refusal_text",
                if *rc == 0 { J::Null } else { J::str("err") },
            ),
            ("duplicate_of", J::arr(Vec::new())),
        ]));
    }
    let selected = gv::select_semantics(&results, None);
    let mut copy = results.clone();
    let summary = gv::summarise(&mut copy);
    let expected = parse_fixture("generate/summarise_expected.json");
    assert!(py_eq(&summary, expected.get("summary").unwrap()));
    let expected_dups = expected.get("duplicate_of").unwrap().as_arr().unwrap();
    for (idx, row) in copy.iter().enumerate() {
        assert!(py_eq(row.get("duplicate_of").unwrap(), &expected_dups[idx]));
    }
    let want_selected: Vec<usize> = expected
        .get("selected")
        .unwrap()
        .as_arr()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap() as usize)
        .collect();
    assert_eq!(selected, want_selected);
    let _ = PathBuf::new();
}
