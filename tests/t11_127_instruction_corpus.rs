//! T11.127.5 tests: deterministic instruction-grammar corpus generator, exact
//! arithmetic-oracle specifications, generated/private separation and
//! capability-scaled difficulty.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::instruction_corpus as ic;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.instruction-corpus.v1.json"),
        report,
    )
    .expect("report schema");
}

#[test]
fn generator_is_deterministic_from_seed_and_config() {
    let first = ic::generate_corpus(0x1234_5678, 3, 3).expect("first");
    let second = ic::generate_corpus(0x1234_5678, 3, 3).expect("second");
    assert_eq!(first, second);
    assert_eq!(first.len(), 3);
    for (a, b) in first.iter().zip(second.iter()) {
        assert_eq!(a.program_digest, b.program_digest);
        assert_eq!(a.spec_digest, b.spec_digest);
        assert_eq!(a.config_digest, b.config_digest);
        assert!(a.id.starts_with("gen-"));
        assert_eq!(a.source, ic::CorpusSource::Generated);
    }
    let other = ic::generate_corpus(0x1234_5679, 3, 3).expect("other seed");
    assert_ne!(first[0].id, other[0].id);
    // Same seed but different difficulty changes config digest.
    let harder = ic::generate_corpus(0x1234_5678, 4, 2).expect("harder");
    assert_ne!(first[0].config_digest, harder[0].config_digest);
}

#[test]
fn exact_oracle_specifications_hold_and_tampering_is_detected() {
    for level in 1..=5u8 {
        let entries =
            ic::generate_corpus(ic::DEFAULT_SEED ^ level as u64, level, 2).expect("corpus");
        for entry in &entries {
            assert!(!entry.spec.is_empty());
            for case in &entry.spec {
                let recomputed =
                    ic::evaluate_program_exact(&entry.program, &case.a, &case.b, case.flag)
                        .expect("oracle recompute");
                assert_eq!(recomputed.output, case.output);
                assert_eq!(recomputed.final_carry, case.final_carry);
                assert_eq!(recomputed.equations, case.equations);
                for equation in &case.equations {
                    assert!(
                        equation.holds(),
                        "equation must hold: {:?}",
                        equation.kind()
                    );
                }
                let mut tampered = case.equations[0].clone();
                match &mut tampered {
                    ic::ExactEquation::AddStep { result, .. } => *result = result.wrapping_add(1),
                    ic::ExactEquation::SubStep { result, .. } => *result = result.wrapping_add(1),
                    ic::ExactEquation::MaskStep { output, .. } => *output ^= 1,
                    ic::ExactEquation::ShiftLeftStep { output, .. } => *output ^= 1,
                    ic::ExactEquation::ShiftRightStep { output, .. } => *output ^= 1,
                    ic::ExactEquation::SelectStep { output, .. } => *output ^= 1,
                }
                assert!(!tampered.holds(), "tampered equation must fail exact check");
            }
        }
    }
}

#[test]
fn generated_and_private_corpora_are_separated() {
    let generated = ic::generate_corpus(ic::DEFAULT_SEED, 2, 3).expect("generated");
    let private = vec![ic::synthetic_private_fixture().expect("private fixture")];
    let separation = ic::check_separation(&generated, &private).expect("separated");
    assert!(separation.passed);
    assert_eq!(separation.generated_count, 3);
    assert_eq!(separation.private_count, 1);
    assert!(separation.generated_prefix_valid);
    assert!(separation.private_prefix_valid);
    assert!(separation.disjoint_ids);
    assert!(separation.sources_valid);

    // A private entry masquerading as generated is refused.
    let mut bad_private = private.clone();
    bad_private[0].id = "gen-masquerade".to_string();
    assert!(ic::check_separation(&generated, &bad_private).is_err());

    // A private source in the generated bucket is refused.
    let mut bad_generated = generated.clone();
    bad_generated[0].source = ic::CorpusSource::Private;
    assert!(ic::check_separation(&bad_generated, &private).is_err());

    // Duplicate generated id is refused.
    let mut duplicate = generated.clone();
    duplicate[1].id = duplicate[0].id.clone();
    assert!(ic::check_separation(&duplicate, &private).is_err());
}

#[test]
fn difficulty_rises_with_capability_and_configures_generator() {
    let mut previous = 0u8;
    for score in [0u32, 5, 9, 10, 24, 25, 49, 50, 99, 100, 150, 1000] {
        let level = ic::difficulty_for_capability(score);
        assert!(level.level >= previous);
        previous = level.level;
        assert!(level.min_capability_score <= score);
    }
    assert_eq!(ic::difficulty_for_capability(0).level, 1);
    assert_eq!(ic::difficulty_for_capability(10).level, 2);
    assert_eq!(ic::difficulty_for_capability(25).level, 3);
    assert_eq!(ic::difficulty_for_capability(50).level, 4);
    assert_eq!(ic::difficulty_for_capability(100).level, 5);
    for pair in ic::DIFFICULTY_LEVELS.windows(2) {
        assert!(pair[1].max_width >= pair[0].max_width);
        assert!(pair[1].max_stages >= pair[0].max_stages);
        assert!(pair[1].allowed_ops.len() >= pair[0].allowed_ops.len());
    }
    let top = ic::difficulty_for_level(5).expect("level 5");
    let entries = ic::generate_corpus(ic::DEFAULT_SEED, 5, 4).expect("top corpus");
    for entry in &entries {
        assert!(entry.program.width >= top.min_width && entry.program.width <= top.max_width);
        assert!(
            entry.program.ops.len() >= top.min_stages && entry.program.ops.len() <= top.max_stages
        );
        assert_eq!(entry.difficulty, 5);
    }
}

#[test]
fn sample_report_is_deterministic_schema_valid_and_cli_reproducible() {
    let report = ic::build_report().expect("report");
    validate_report(&report);
    let second = ic::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let separation = report.get("separation").expect("separation");
    assert_eq!(separation.get_bool("passed"), Some(true));
    assert_eq!(separation.get_u64("generated_count"), Some(5));
    assert_eq!(separation.get_u64("private_count"), Some(1));
    let oracle = report.get("oracle_measurements").expect("oracle");
    assert_eq!(oracle.get_bool("all_equations_hold"), Some(true));
    assert!(oracle.get_u64("equations_checked").unwrap_or(0) > 0);
    assert!(oracle.get_u64("oracle_cases").unwrap_or(0) >= 10);

    let ledger = report.get("provenance_ledger").expect("ledger");
    assert_eq!(ledger.get_u64("seed"), Some(ic::DEFAULT_SEED));
    assert_eq!(ledger.get_str("prng"), Some("SplitMix64"));
    assert_eq!(ledger.get_str("ledger_digest").unwrap_or("").len(), 64);
    let configs = ledger.get_array("configs").expect("configs");
    assert_eq!(configs.len(), 5);
    let digests = ledger.get_array("item_digests").expect("item digests");
    assert_eq!(digests.len(), 6);
    for item in digests {
        assert_eq!(item.get_str("program_digest").unwrap_or("").len(), 64);
        assert_eq!(item.get_str("spec_digest").unwrap_or("").len(), 64);
        assert_eq!(item.get_str("config_digest").unwrap_or("").len(), 64);
    }

    let scaling = report.get("difficulty_scaling").expect("scaling");
    assert_eq!(scaling.get_bool("nondecreasing"), Some(true));
    assert_eq!(
        scaling.get_array("levels").map(|items| items.len()),
        Some(5)
    );

    let generated = report.get_array("generated_corpus").expect("generated");
    assert_eq!(generated.len(), 5);
    for entry in generated {
        assert_eq!(entry.get_str("source"), Some("generated"));
        assert!(entry.get_str("id").unwrap_or("").starts_with("gen-"));
    }
    let private = report.get_array("private_corpus").expect("private");
    assert_eq!(private.len(), 1);
    assert_eq!(private[0].get_str("source"), Some("private"));
    assert!(private[0]
        .get_str("id")
        .unwrap_or("")
        .starts_with("private-"));

    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["instruction-corpus", "--json"])
        .current_dir(&repo_root())
        .output()
        .expect("run cli");
    assert!(out.status.success());
    let cli_report = json::parse_exact(&out.stdout).expect("cli json");
    validate_report(&cli_report);
    assert_eq!(json::encode(&report), json::encode(&cli_report));
}
