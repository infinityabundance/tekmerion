//! XCII.250 — the sealed pilot's primary endpoint is pre-registered.
//!
//! The pilot's difficulty strata predict `S1 = 0, S2 = 3, S3 = 7, S4 = 2` and
//! zero `Close` outcomes. A 0/12 run therefore cannot distinguish a working
//! engine from a broken one, so the pilot fixes a primary endpoint before any
//! run: `strict_certified_invariant_count`, measured per target against a
//! no-engine baseline at equal budget.
//!
//! These tests pin `research/sealed/endpoint.json` against the frozen manifest
//! and the pre-registered strata. They never open an upstream `.ml` proof and
//! never run a proof; they hash nothing and only parse the committed JSON.
//!
//! 1. the document is a `tekmerion.sealed.endpoint/1` pre-registration bound to
//!    the frozen manifest digest;
//! 2. the primary endpoint and baseline arm are the declared metric, env and
//!    equal budget;
//! 3. `stratum_counts` equals both the per-target labels in `strata.json` and
//!    the hardcoded `{S1:0, S2:3, S3:7, S4:2}`;
//! 4. `per_target` covers exactly the 12 frozen task ids, with no duplicate or
//!    extra, and each stratum matches `strata.json`;
//! 5. the secondary endpoint predicts `0 / 12` proved.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use tekmerion::tools::json::{parse, Json};

const FROZEN_MANIFEST_SHA256: &str =
    "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605";
const STRATA: [&str; 4] = ["S1", "S2", "S3", "S4"];
const HARDCODED_STRATUM_COUNTS: [usize; 4] = [0, 3, 7, 2];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn document(rel: &str) -> Json {
    let bytes = fs::read(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    parse(&bytes).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn array<'a>(value: &'a Json, key: &str) -> &'a [Json] {
    value
        .get(key)
        .and_then(Json::as_array)
        .unwrap_or_else(|| panic!("field {key:?} is not an array"))
}

fn string<'a>(value: &'a Json, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_else(|| panic!("field {key:?} is not a string"))
}

fn number(value: &Json, key: &str) -> f64 {
    match value.get(key) {
        Some(Json::Num(n)) => *n,
        other => panic!("field {key:?} is not a number: {other:?}"),
    }
}

fn boolean(value: &Json, key: &str) -> bool {
    match value.get(key) {
        Some(Json::Bool(flag)) => *flag,
        other => panic!("field {key:?} is not a bool: {other:?}"),
    }
}

fn stratum_index(value: &str) -> usize {
    STRATA
        .iter()
        .position(|name| *name == value)
        .unwrap_or_else(|| panic!("unknown stratum {value:?}"))
}

fn target_ids(document: &Json) -> Vec<String> {
    array(document, "targets")
        .iter()
        .map(|target| string(target, "task").to_string())
        .collect()
}

fn strata_by_task(strata: &Json) -> BTreeMap<String, String> {
    array(strata, "targets")
        .iter()
        .map(|target| {
            (
                string(target, "task").to_string(),
                string(target, "stratum").to_string(),
            )
        })
        .collect()
}

#[test]
fn the_endpoint_is_pre_registered_and_bound_to_the_frozen_manifest() {
    let endpoint = document("research/sealed/endpoint.json");
    let strata = document("research/sealed/strata.json");

    assert_eq!(
        string(&endpoint, "schema"),
        "tekmerion.sealed.endpoint/1",
        "the document declares its schema"
    );
    assert!(
        boolean(&endpoint, "pre_registration"),
        "the document is a pre-registration"
    );
    assert_eq!(
        string(&endpoint, "preregistration_date"),
        "2026-12-06",
        "the pre-registration date is fixed before any run"
    );

    let manifest = string(&endpoint, "manifest_sha256");
    assert_eq!(
        string(&endpoint, "manifest_path"),
        string(&strata, "manifest_path"),
        "the endpoint names the same manifest as strata.json"
    );
    assert_eq!(
        manifest,
        string(&strata, "manifest_sha256"),
        "the endpoint digest equals the digest recorded in strata.json"
    );
    assert_eq!(
        manifest, FROZEN_MANIFEST_SHA256,
        "the endpoint binds the frozen manifest digest"
    );
}

#[test]
fn the_primary_endpoint_and_baseline_arm_are_fixed() {
    let endpoint = document("research/sealed/endpoint.json");
    let primary = endpoint
        .get("primary_endpoint")
        .expect("primary_endpoint is present");

    assert_eq!(
        string(primary, "metric"),
        "strict_certified_invariant_count",
        "the primary metric counts strictly certified invariants"
    );
    assert_eq!(
        string(primary, "unit"),
        "per_target",
        "the primary metric is measured per target"
    );

    // The definition must name the strict flags and the positive control that
    // fires, so a strict count cannot be mistaken for a lenient one.
    let definition = string(primary, "definition");
    for token in [
        "TEKMERION_STRICT_P3",
        "TEKMERION_STRICT_ACC",
        "TEKMERION_STRICT_ZT",
        "TacticFailed",
        "NO_TAC",
    ] {
        assert!(
            definition.contains(token),
            "the definition names {token}, got {definition:?}"
        );
    }
    assert_eq!(
        string(primary, "success_criterion"),
        "at least one target yields a strictly certified invariant that its baseline arm does not",
        "the success criterion is success short of closure"
    );

    let baseline = endpoint
        .get("baseline_arm")
        .expect("baseline_arm is present");
    assert_eq!(
        string(baseline, "env"),
        "TEKMERION_DSFB_BASELINE",
        "the baseline arm is gated by TEKMERION_DSFB_BASELINE"
    );
    assert!(
        boolean(baseline, "budget_equals_primary"),
        "the baseline arm runs at the primary budget"
    );
    assert!(
        !string(baseline, "scope_note").trim().is_empty(),
        "the baseline arm states its honest scope note"
    );

    let secondary = endpoint
        .get("secondary_endpoint")
        .expect("secondary_endpoint is present");
    assert_eq!(
        string(secondary, "metric"),
        "full_target_proved",
        "the secondary metric is the whole-target outcome"
    );
    assert_eq!(
        number(secondary, "expected_proved"),
        0.0,
        "the strata predict zero proved targets"
    );
    assert_eq!(
        number(secondary, "expected_total"),
        12.0,
        "the pilot has 12 frozen targets"
    );
}

#[test]
fn stratum_counts_match_strata_and_the_hardcoded_prediction() {
    let endpoint = document("research/sealed/endpoint.json");
    let strata = document("research/sealed/strata.json");

    let mut recomputed = [0usize; 4];
    for target in array(&strata, "targets") {
        recomputed[stratum_index(string(target, "stratum"))] += 1;
    }
    assert_eq!(
        recomputed, HARDCODED_STRATUM_COUNTS,
        "the per-target labels in strata.json are {HARDCODED_STRATUM_COUNTS:?}"
    );

    let counts = endpoint
        .get("stratum_counts")
        .expect("stratum_counts is present");
    let recorded = strata
        .get("stratum_counts")
        .expect("strata.json records stratum_counts");
    for (index, name) in STRATA.iter().enumerate() {
        assert_eq!(
            number(counts, name) as usize,
            recomputed[index],
            "endpoint stratum_counts[{name}] matches the labels in strata.json"
        );
        assert_eq!(
            number(counts, name) as usize,
            HARDCODED_STRATUM_COUNTS[index],
            "endpoint stratum_counts[{name}] matches the hardcoded prediction"
        );
        assert_eq!(
            number(counts, name),
            number(recorded, name),
            "endpoint stratum_counts[{name}] matches strata.json"
        );
    }
}

#[test]
fn per_target_covers_exactly_the_frozen_targets_with_matching_strata() {
    let endpoint = document("research/sealed/endpoint.json");
    let targets = document("research/sealed/targets.json");
    let strata = document("research/sealed/strata.json");

    let frozen = target_ids(&targets);
    assert_eq!(frozen.len(), 12, "targets.json lists exactly 12 targets");
    let by_task = strata_by_task(&strata);
    assert_eq!(
        by_task.len(),
        12,
        "strata.json classifies exactly 12 targets"
    );

    let entries = array(&endpoint, "per_target");
    assert_eq!(entries.len(), 12, "per_target has exactly 12 entries");

    let mut seen = BTreeSet::new();
    for entry in entries {
        let task = string(entry, "task").to_string();
        assert!(
            seen.insert(task.clone()),
            "per_target repeats the target {task}"
        );

        let stratum = string(entry, "stratum");
        let recorded = by_task
            .get(&task)
            .unwrap_or_else(|| panic!("per_target task {task} is not in strata.json"));
        assert_eq!(
            stratum, recorded,
            "{task}: the per_target stratum matches strata.json"
        );

        assert_eq!(
            string(entry, "expected_full"),
            "refused",
            "{task}: the secondary prediction is a refusal, not a closure"
        );
        let primary = string(entry, "expected_primary");
        assert!(
            matches!(primary, "observe" | "baseline-refuses"),
            "{task}: expected_primary is observe or baseline-refuses, got {primary:?}"
        );
    }

    let expected: BTreeSet<String> = frozen.iter().cloned().collect();
    assert_eq!(
        seen, expected,
        "per_target covers exactly the frozen target ids, with no duplicate or extra"
    );

    let order: Vec<String> = entries
        .iter()
        .map(|entry| string(entry, "task").to_string())
        .collect();
    assert_eq!(order, frozen, "per_target keeps the targets.json order");
}
