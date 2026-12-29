//! T11.127.6 tests: measurable-progress search over explicit primitives,
//! obstruction-to-subgoal handling, discovered fraction, library reuse and
//! synthetic unseen-family transfer.

use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::json::{self, Json};
use tekmerion::tools::progress_search as ps;
use tekmerion::tools::schema_validate;
use tekmerion::tools::theory_exploration as te;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn validate_report(report: &Json) {
    schema_validate::validate_file(
        &repo_root().join("schemas/tekmerion.progress-search.v1.json"),
        report,
    )
    .expect("report schema");
}

fn telescope_library() -> te::LemmaLibrary {
    let certs = te::collect_certificates().expect("certs");
    let anti = te::anti_unify_certificates(&certs).expect("anti");
    let conjecture = te::derive_conjecture(&certs, &anti).expect("conjecture");
    te::build_library(&certs, &anti, &conjecture).expect("library")
}

#[test]
fn primitives_close_synthetic_tasks_with_guidance_traces() {
    let library = telescope_library();

    let induction_task = ps::TaskSpec {
        id: "test-induct".to_string(),
        family: tekmerion::tools::certificate_families::TransferFamily::AddCarry,
        width: 9,
        base: 10,
        coefficient: 1,
        component: ps::ComponentKind::AllWidthsInduction,
        unseen: false,
    };
    let outcome = ps::run_search(&induction_task, &library, false).expect("induct search");
    assert!(outcome.closed);
    assert!(outcome.steps.iter().any(|step| step.primitive == "induct"));
    assert_eq!(outcome.generalised_lemma_steps, 0);

    let scaled_task = ps::TaskSpec {
        id: "test-scaled".to_string(),
        family: tekmerion::tools::certificate_families::TransferFamily::AddCarry,
        width: 4,
        base: 10,
        coefficient: 1,
        component: ps::ComponentKind::ScaledTelescope,
        unseen: false,
    };
    let scaled = ps::run_search(&scaled_task, &library, false).expect("scaled search");
    assert!(scaled.closed);
    assert!(scaled.steps.iter().any(|step| step.primitive == "round"));
    assert!(scaled
        .steps
        .iter()
        .any(|step| step.primitive == "eliminate"));
    for step in &scaled.steps {
        assert!(step.guidance_after.memory_bytes > 0 || step.guidance_before.memory_bytes > 0);
    }

    let binary_task = ps::TaskSpec {
        id: "test-binary".to_string(),
        family: tekmerion::tools::certificate_families::TransferFamily::AddCarry,
        width: 3,
        base: 10,
        coefficient: 1,
        component: ps::ComponentKind::BinaryCarryIdentity,
        unseen: false,
    };
    let binary = ps::run_search(&binary_task, &library, false).expect("binary search");
    assert!(binary.closed);
    assert!(binary.steps.iter().any(|step| step.primitive == "split"));
    assert!(!binary.subgoals.is_empty());
    assert!(binary.subgoals.iter().all(|subgoal| subgoal.resolved));
    assert!(!binary.obstruction_classes.is_empty());
    assert!(binary
        .obstruction_classes
        .iter()
        .any(|class| class == "insufficient_carry_representation"
            || class == "missing_machine_state_relation"
            || class == "unclassified"));

    let telescope_task = ps::TaskSpec {
        id: "test-telescope".to_string(),
        family: tekmerion::tools::certificate_families::TransferFamily::AddCarry,
        width: 3,
        base: 10,
        coefficient: 1,
        component: ps::ComponentKind::TelescopeRelation,
        unseen: false,
    };
    let declared = ps::run_search(&telescope_task, &library, false).expect("declared");
    assert!(declared.closed);
    assert_eq!(declared.generalised_lemma_steps, 0);
    assert_eq!(declared.library_reuses, 0);
    assert!(declared
        .steps
        .iter()
        .any(|step| step.primitive == "linearise"));
    assert!(declared
        .steps
        .iter()
        .any(|step| step.primitive == "eliminate"));

    let discovered = ps::run_search(&telescope_task, &library, true).expect("discovered");
    assert!(discovered.closed);
    assert_eq!(discovered.generalised_lemma_steps, 1);
    assert_eq!(discovered.library_reuses, 1);
    assert!(discovered.steps.iter().any(|step| {
        step.primitive == "apply_library_lemma"
            && step.origin == te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES
    }));
    assert!(discovered
        .steps
        .iter()
        .all(|step| step.origin != "discovered"));
    assert!(discovered.generalised_lemma_fraction_percent_x100 > 0);
    assert_eq!(
        discovered.generalised_lemma_fraction_percent_x100,
        (discovered.generalised_lemma_steps as i64 * 10_000) / discovered.total_steps as i64
    );
    assert!(discovered.certificate_bytes > 0);
}

#[test]
fn report_measures_generalised_lemma_fraction_reuse_and_unseen_transfer() {
    let report = ps::build_report().expect("report");
    validate_report(&report);
    let second = ps::build_report().expect("report again");
    assert_eq!(json::encode(&report), json::encode(&second));

    let primitives = report.get_array("primitives").expect("primitives");
    assert_eq!(primitives.len(), ps::PRIMITIVES.len());
    for expected in ps::PRIMITIVES {
        assert!(primitives
            .iter()
            .any(|value| value.as_str() == Some(*expected)));
    }

    let library = report.get("library").expect("library");
    assert_eq!(library.get_u64("lemmas_before_exploration"), Some(0));
    assert_eq!(library.get_u64("lemmas_after_exploration"), Some(1));
    assert_eq!(library.get_u64("growth"), Some(1));
    assert_eq!(
        library.get_str("lemma_origin_kind"),
        Some(te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES)
    );
    assert_eq!(
        library.get_str("lemma_origin_label"),
        Some("generalised from constructed examples")
    );
    assert_eq!(library.get_bool("reuse_measured"), Some(true));
    assert!(library.get_u64("reuses_in_search").unwrap_or(0) > 0);

    let totals = report.get("totals").expect("totals");
    let train_disabled = totals.get("training_library_disabled").unwrap();
    let train_enabled = totals.get("training_library_enabled").unwrap();
    assert_eq!(train_disabled.get_u64("generalised_lemma_steps"), Some(0));
    assert!(
        train_enabled
            .get_u64("generalised_lemma_steps")
            .unwrap_or(0)
            > 0
    );
    assert!(
        train_enabled
            .get_i64("generalised_lemma_fraction_percent_x100")
            .unwrap_or(0)
            > 0
    );
    assert_eq!(
        train_disabled.get_u64("closed"),
        Some(train_disabled.get_u64("scenarios").unwrap())
    );
    assert_eq!(
        train_enabled.get_u64("closed"),
        Some(train_enabled.get_u64("scenarios").unwrap())
    );

    let unseen_enabled = totals.get("unseen_library_enabled").unwrap();
    let unseen_disabled = totals.get("unseen_library_disabled").unwrap();
    assert!(unseen_enabled.get_u64("certificate_bytes").unwrap_or(0) > 0);
    assert!(unseen_disabled.get_u64("certificate_bytes").unwrap_or(0) > 0);
    assert!(unseen_enabled.get_u64("library_reuses").unwrap_or(0) > 0);

    let transfer = report.get("transfer").expect("transfer");
    assert_eq!(
        transfer.get_str("unseen_family"),
        Some("sub_borrow_conservation")
    );
    assert_eq!(transfer.get_bool("unseen_all_closed_enabled"), Some(true));
    assert_eq!(transfer.get_bool("unseen_all_closed_disabled"), Some(true));
    assert!(transfer
        .get_str("scope")
        .unwrap_or("")
        .contains("sealed closures were not probed"));
    assert_eq!(transfer.get_u64("real_row_corpus_programs"), Some(17));
    assert_eq!(transfer.get_u64("real_row_corpus_instances"), Some(5276));
    assert!(transfer
        .get_str("real_row_corpus_note")
        .unwrap_or("")
        .contains("generalised from constructed"));

    let blockers = report.get_array("blockers").expect("blockers");
    assert!(blockers
        .iter()
        .any(|value| value.as_str().unwrap_or("").contains("sealed closures")));
    assert!(blockers.iter().any(|value| value
        .as_str()
        .unwrap_or("")
        .contains("generalised_from_constructed_examples")));
    let limitations = report.get_array("limitations").expect("limitations");
    assert!(limitations.iter().any(|value| value
        .as_str()
        .unwrap_or("")
        .contains("constructed examples")));

    let scenarios = report.get_array("scenarios").expect("scenarios");
    assert!(!scenarios.is_empty());
    let mut primitives_seen = Vec::new();
    let mut subgoals_total = 0usize;
    let mut subgoals_resolved = 0usize;
    for scenario in scenarios {
        assert_eq!(scenario.get_bool("closed"), Some(true));
        assert!(scenario.get_u64("total_steps").unwrap_or(0) > 0);
        assert!(scenario.get_u64("memory_peak_bytes").unwrap_or(0) > 0);
        let library_enabled = scenario.get_bool("library_enabled").unwrap();
        for step in scenario.get_array("steps").expect("steps") {
            let primitive = step.get_str("primitive").unwrap().to_string();
            let origin = step.get_str("origin").unwrap().to_string();
            if !primitives_seen.contains(&primitive) {
                primitives_seen.push(primitive.clone());
            }
            if origin == "discovered" {
                assert_eq!(primitive, "apply_library_lemma");
                assert!(library_enabled);
            }
            if origin == te::ORIGIN_GENERALISED_FROM_CONSTRUCTED_EXAMPLES {
                assert_eq!(primitive, "apply_library_lemma");
                assert!(library_enabled);
            }
            assert!(step.get("guidance_before").is_some());
            assert!(step.get("guidance_after").is_some());
        }
        if !library_enabled {
            assert_eq!(scenario.get_u64("generalised_lemma_steps"), Some(0));
            assert_eq!(scenario.get_u64("library_reuses"), Some(0));
        }
        for subgoal in scenario.get_array("subgoals").unwrap_or(&[]) {
            subgoals_total += 1;
            if subgoal.get_bool("resolved") == Some(true) {
                subgoals_resolved += 1;
            }
        }
    }
    for expected in ps::PRIMITIVES {
        assert!(
            primitives_seen.iter().any(|name| name == expected),
            "primitive {expected} was not exercised"
        );
    }
    assert!(subgoals_total > 0);
    assert_eq!(subgoals_total, subgoals_resolved);
}

#[test]
fn cli_output_matches_report_and_is_deterministic() {
    let report = ps::build_report().expect("report");
    let out = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["progress-search", "--json"])
        .current_dir(&repo_root())
        .output()
        .expect("run cli");
    assert!(out.status.success());
    let cli_report = json::parse_exact(&out.stdout).expect("cli json");
    validate_report(&cli_report);
    assert_eq!(json::encode(&report), json::encode(&cli_report));
    let out2 = Command::new(env!("CARGO_BIN_EXE_t11_127"))
        .args(["progress-search", "--json"])
        .current_dir(&repo_root())
        .output()
        .expect("run cli again");
    assert_eq!(out.stdout, out2.stdout);
}
