//! XI.H.3: the fifteen issuance gates are a well-formed and honest registry.
//!
//! The test enforces what the document promises: exactly fifteen gates in the
//! canonical order, one gate per named dimension, a total applicability rule,
//! evidence whose artefact paths exist, and a receipt only where a gate is
//! `satisfied`. The last two tests are the point: they refuse future
//! overclaiming on the open G3, independence and preservation gaps, and they
//! require the logic gate to say that its claim is about the model, not the
//! executable.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use tekmerion::tools::json::{parse, Json};

const DIMENSIONS: [&str; 15] = [
    "identity",
    "grammar",
    "logic",
    "foundations",
    "semantics",
    "adequacy",
    "implementation",
    "independence",
    "fault integrity",
    "adversarial scrutiny",
    "resource integrity",
    "provenance",
    "preservation",
    "assurance",
    "continuing validity",
];

const STATUSES: [&str; 4] = ["satisfied", "partial", "unsatisfied", "not_applicable"];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn registry() -> Json {
    let path = root().join("research/issuance-gates.json");
    let bytes = fs::read(&path).expect("read research/issuance-gates.json");
    parse(&bytes).expect("issuance gate registry is valid JSON")
}

fn gates(registry: &Json) -> &[Json] {
    match registry.get("gates") {
        Some(Json::Arr(values)) => values,
        _ => panic!("registry has no gates array"),
    }
}

fn string(entry: &Json, key: &str) -> String {
    entry
        .get(key)
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_string()
}

fn gate_by_id<'a>(gates: &'a [Json], id: &str) -> &'a Json {
    gates
        .iter()
        .find(|gate| string(gate, "id") == id)
        .unwrap_or_else(|| panic!("no gate {id}"))
}

fn declared_conditions(registry: &Json) -> BTreeSet<String> {
    match registry.get("applies_unless") {
        Some(Json::Arr(values)) => values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .unwrap_or_else(|| panic!("applies_unless contains a non-string"))
                    .to_string()
            })
            .collect(),
        _ => panic!("registry has no applies_unless array"),
    }
}

fn gate_evidence(gate: &Json) -> &[Json] {
    match gate.get("evidence") {
        Some(Json::Arr(values)) => values,
        _ => panic!("gate {} has no evidence array", string(gate, "id")),
    }
}

fn status(gate: &Json) -> String {
    string(gate, "status")
}

#[test]
fn registry_declares_the_issuance_policy() {
    let registry = registry();

    assert!(
        !string(&registry, "what").trim().is_empty(),
        "registry has no what"
    );
    assert!(
        !string(&registry, "claim_status").trim().is_empty(),
        "registry has no claim_status"
    );

    let policy = registry
        .get("policy")
        .expect("registry has no policy object");
    assert!(
        policy.as_obj().is_some(),
        "registry policy is not a JSON object"
    );

    assert!(
        !string(policy, "rule").trim().is_empty(),
        "policy has no rule"
    );
    assert!(
        !string(policy, "statement").trim().is_empty(),
        "policy has no statement"
    );

    for key in [
        "all_applicable_gates_required",
        "no_score_compensation",
        "no_waiver_keeps_label",
        "not_applicable_requires_rationale",
        "not_applicable_is_auditable",
    ] {
        match policy.get(key) {
            Some(Json::Bool(value)) => assert!(*value, "policy flag {key} must be true"),
            other => panic!("policy flag {key} is missing or not a boolean: {other:?}"),
        }
    }
}

#[test]
fn exactly_fifteen_gates_in_canonical_order() {
    let registry = registry();
    let gates = gates(&registry);
    assert_eq!(
        gates.len(),
        15,
        "the registry must declare exactly 15 gates"
    );

    let ids: Vec<String> = gates.iter().map(|gate| string(gate, "id")).collect();
    let expected: Vec<String> = (1..=15).map(|n| format!("G{n:02}")).collect();
    assert_eq!(ids, expected, "gate ids must be G01..G15 in order");

    let unique: BTreeSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "gate ids must be unique");
}

#[test]
fn each_of_the_fifteen_dimensions_appears_exactly_once() {
    let registry = registry();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for gate in gates(&registry) {
        *counts.entry(string(gate, "dimension")).or_insert(0) += 1;
    }

    let expected: BTreeSet<&str> = DIMENSIONS.iter().copied().collect();
    assert_eq!(
        expected.len(),
        15,
        "the dimension list itself has duplicates"
    );

    for dimension in DIMENSIONS {
        assert_eq!(
            counts.get(dimension).copied().unwrap_or(0),
            1,
            "dimension {dimension:?} must appear exactly once"
        );
    }
    let used: BTreeSet<&str> = counts.keys().map(String::as_str).collect();
    assert_eq!(
        used, expected,
        "the registry uses a dimension outside the declared fifteen"
    );
}

#[test]
fn every_gate_has_a_question_a_name_and_a_status_reason() {
    let registry = registry();
    for gate in gates(&registry) {
        let id = string(gate, "id");
        assert!(
            !string(gate, "name").trim().is_empty(),
            "gate {id} has no name"
        );
        assert!(
            !string(gate, "question").trim().is_empty(),
            "gate {id} has no question"
        );
        assert!(
            !string(gate, "status_reason").trim().is_empty(),
            "gate {id} has no status_reason"
        );
    }
}

#[test]
fn every_applicability_rule_is_total_and_declared() {
    let registry = registry();
    let declared = declared_conditions(&registry);
    assert!(
        !declared.is_empty(),
        "no applies_unless condition is declared"
    );

    let meanings = registry
        .get("condition_meanings")
        .expect("registry has no condition_meanings object");
    assert!(
        meanings.as_obj().is_some(),
        "condition_meanings is not a JSON object"
    );
    for condition in &declared {
        let meaning = meanings
            .get(condition)
            .and_then(Json::as_str)
            .unwrap_or_default();
        assert!(
            !meaning.trim().is_empty(),
            "declared condition {condition} has no meaning"
        );
    }

    for gate in gates(&registry) {
        let id = string(gate, "id");
        let applicability = gate
            .get("applicability")
            .unwrap_or_else(|| panic!("gate {id} has no applicability object"));
        assert!(
            applicability.as_obj().is_some(),
            "gate {id} applicability is not a JSON object"
        );
        match applicability.get("kind").and_then(Json::as_str) {
            Some("always") => {}
            Some("unless") => {
                let condition = applicability
                    .get("condition")
                    .and_then(Json::as_str)
                    .unwrap_or_default();
                assert!(
                    !condition.trim().is_empty(),
                    "gate {id} has an unless rule with no condition"
                );
                assert!(
                    declared.contains(condition),
                    "gate {id} uses an undeclared condition {condition:?}"
                );
            }
            other => panic!("gate {id} has a non-total applicability kind {other:?}"),
        }
    }
}

#[test]
fn every_gate_cites_existing_artefacts_with_non_empty_checks() {
    let registry = registry();
    for gate in gates(&registry) {
        let id = string(gate, "id");
        let evidence = gate_evidence(gate);
        assert!(!evidence.is_empty(), "gate {id} cites no evidence");

        for item in evidence {
            let claim = item.get("claim").and_then(Json::as_str).unwrap_or_default();
            assert!(
                !claim.trim().is_empty(),
                "gate {id} has an evidence item with no claim"
            );

            let artefact = item
                .get("artefact")
                .and_then(Json::as_str)
                .unwrap_or_default();
            assert!(
                !artefact.trim().is_empty(),
                "gate {id} has an evidence item with no artefact"
            );
            let path = Path::new(artefact);
            assert!(
                !path.is_absolute(),
                "gate {id} cites an absolute artefact path {artefact}"
            );
            assert!(
                !path
                    .components()
                    .any(|component| matches!(component, Component::ParentDir)),
                "gate {id} cites a parent-relative artefact path {artefact}"
            );
            assert!(
                root().join(artefact).exists(),
                "gate {id} cites a missing artefact {artefact}"
            );

            let check = item.get("check").and_then(Json::as_str).unwrap_or_default();
            assert!(
                !check.trim().is_empty(),
                "gate {id} cites artefact {artefact} with no check"
            );
        }
    }
}

#[test]
fn only_satisfied_gates_carry_an_existing_receipt() {
    let registry = registry();
    for gate in gates(&registry) {
        let id = string(gate, "id");
        let status = status(gate);
        let receipt = gate.get("receipt").and_then(Json::as_str);

        if status == "satisfied" {
            let receipt = receipt.unwrap_or_else(|| panic!("satisfied gate {id} has no receipt"));
            assert!(
                !receipt.trim().is_empty(),
                "satisfied gate {id} has an empty receipt"
            );
            assert!(
                receipt.starts_with("research/receipts/"),
                "gate {id} receipt {receipt} is not under research/receipts/"
            );
            assert!(
                root().join(receipt).exists(),
                "gate {id} cites a missing receipt {receipt}"
            );
        } else {
            assert!(
                receipt.is_none(),
                "gate {id} has status {status} but carries a receipt"
            );
        }
    }
}

#[test]
fn statuses_come_from_the_declared_set() {
    let registry = registry();
    for gate in gates(&registry) {
        let id = string(gate, "id");
        let status = status(gate);
        assert!(
            STATUSES.contains(&status.as_str()),
            "gate {id} has unknown status {status:?}"
        );
        if status == "not_applicable" {
            assert!(
                !string(gate, "status_reason").trim().is_empty(),
                "not_applicable gate {id} has no written rationale"
            );
        }
    }
}

#[test]
fn the_guard_against_overclaiming_holds() {
    let registry = registry();
    let gates = gates(&registry);

    // G07 implementation: the Rust checker is not verified; G3 is open.
    // G08 independence: only two checkers exist and they share the bit-blaster.
    // G13 preservation: no capsule or archive exists.
    for id in ["G07", "G08", "G13"] {
        let gate = gate_by_id(gates, id);
        let status = status(gate);
        assert!(
            status == "unsatisfied" || status == "partial",
            "gate {id} must not be satisfied while its gap is open, got {status:?}"
        );
    }

    // G09 fault integrity and G15 continuing validity are at most partial.
    for id in ["G09", "G15"] {
        let gate = gate_by_id(gates, id);
        let status = status(gate);
        assert!(
            status == "partial" || status == "unsatisfied",
            "gate {id} must not be satisfied, got {status:?}"
        );
    }
}

#[test]
fn the_logic_gate_scopes_its_claim_to_the_abstract_model() {
    let registry = registry();
    let gate = gate_by_id(gates(&registry), "G03");
    assert_eq!(
        status(gate),
        "satisfied",
        "G03 is satisfied only in the scope of the abstract model"
    );

    let reason = string(gate, "status_reason").to_lowercase();
    assert!(
        reason.contains("model"),
        "G03 status_reason must name the model scope"
    );
    assert!(
        reason.contains("not the executable"),
        "G03 status_reason must state that the claim is not about the executable"
    );
}
