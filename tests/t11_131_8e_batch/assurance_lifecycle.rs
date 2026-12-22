//! Ported `dev/assurance_lifecycle/test_lifecycle.py` (T11.131.8e).
//!
//! Exercises the native `tekmerion::tools::dev_assurance_lifecycle_lifecycle`
//! library directly. No Python runtime, no network, no kernel build.

use tekmerion::tools::dev_assurance_lifecycle_lifecycle as lc;
use tekmerion::tools::py_json::J;

use crate::support::*;

fn t(second: u32) -> String {
    format!("2026-12-11T00:00:{second:02}Z")
}

fn dg(text: &str) -> String {
    lc::digest_text(text)
}

#[derive(Clone)]
struct Rec {
    statement: &'static str,
    object: &'static str,
    cert: &'static str,
    semantics: &'static str,
    checker: &'static str,
    assumptions: Vec<&'static str>,
    defeaters: Vec<&'static str>,
    dependencies: Vec<String>,
    declared_status: &'static str,
    supersedes: Option<String>,
    artifact: Option<&'static str>,
    created_at: String,
    note: &'static str,
}

impl Default for Rec {
    fn default() -> Rec {
        Rec {
            statement: "spec",
            object: "obj",
            cert: "cert",
            semantics: "isa-v1",
            checker: "checker-1",
            assumptions: Vec::new(),
            defeaters: Vec::new(),
            dependencies: Vec::new(),
            declared_status: lc::STATE_CONSTRUCTED,
            supersedes: None,
            artifact: None,
            created_at: t(0),
            note: "",
        }
    }
}

fn record(rec: Rec) -> J {
    lc::make_record(lc::RecordInput {
        statement_digest: dg(rec.statement),
        object_digest: dg(rec.object),
        certificate_digest: dg(rec.cert),
        semantics: rec.semantics.to_string(),
        checker: rec.checker.to_string(),
        assumptions: rec.assumptions.into_iter().map(str::to_string).collect(),
        defeaters: rec.defeaters.into_iter().map(str::to_string).collect(),
        dependencies: rec.dependencies,
        declared_status: rec.declared_status.to_string(),
        supersedes: rec.supersedes,
        artifact: rec.artifact.map(str::to_string),
        created_at: rec.created_at,
        note: rec.note.to_string(),
    })
    .expect("valid record")
}

fn arr_strings(value: &J, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(J::as_arr)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn register_checked(life: &mut lc::Lifecycle, body: &J, at: &str) -> String {
    let id = life.register(body).expect("register");
    life.check(&id, &lc::verdict_for(body, "checked"), at)
        .expect("check");
    id
}

fn admit(life: &mut lc::Lifecycle, body: &J, at: &str) -> String {
    let id = register_checked(life, body, at);
    life.admit(&id, Some(&lc::admission_for(body)), at)
        .expect("admit");
    id
}

struct Base {
    life: lc::Lifecycle,
    root_body: J,
    root: String,
    composed_body: J,
    composed: String,
    control_body: J,
    control: String,
}

impl Base {
    fn new() -> Base {
        let mut life = lc::Lifecycle::new();
        let root_body = record(Rec {
            statement: "spec-root",
            object: "mc-root",
            cert: "cert-root",
            assumptions: vec!["assump-a"],
            created_at: t(1),
            ..Rec::default()
        });
        let root = admit(&mut life, &root_body, &t(2));
        let composed_body = record(Rec {
            statement: "spec-composed",
            object: "mc-composed",
            cert: "cert-composed",
            dependencies: vec![root.clone()],
            created_at: t(3),
            ..Rec::default()
        });
        let composed = admit(&mut life, &composed_body, &t(4));
        let control_body = record(Rec {
            statement: "spec-control",
            object: "mc-control",
            cert: "cert-control",
            semantics: "isa-other",
            checker: "checker-other",
            created_at: t(5),
            ..Rec::default()
        });
        let control = admit(&mut life, &control_body, &t(6));
        Base {
            life,
            root_body,
            root,
            composed_body,
            composed,
            control_body,
            control,
        }
    }

    fn register_checked(&mut self, body: &J, at: &str) -> String {
        register_checked(&mut self.life, body, at)
    }
}

fn assert_boundary(life: &mut lc::Lifecycle, affected: &[String], unaffected: &[String]) {
    let snapshot = life.snapshot(None).expect("snapshot");
    for record_id in affected {
        assert!(
            snapshot.states.contains_key(record_id),
            "invalidated record {record_id} must remain inspectable"
        );
        assert_ne!(
            snapshot.states.get(record_id).map(String::as_str),
            Some(lc::STATE_ADMITTED),
            "affected record {record_id} is still admitted"
        );
        assert!(
            !life.valid_records().unwrap().contains(record_id),
            "affected record {record_id} still valid"
        );
    }
    for record_id in unaffected {
        assert_eq!(
            snapshot.states.get(record_id).map(String::as_str),
            Some(lc::STATE_ADMITTED),
            "unaffected record {record_id} was not preserved"
        );
        assert!(
            life.valid_records().unwrap().contains(record_id),
            "unaffected record {record_id} not valid"
        );
    }
    for record_id in snapshot.stale_records() {
        assert!(!life.valid_records().unwrap().contains(&record_id));
    }
}

fn assert_restored(
    life: &mut lc::Lifecycle,
    obligation: &str,
    new_record: &str,
    old_records: &[String],
) {
    assert!(
        life.restored_obligations()
            .unwrap()
            .contains(&obligation.to_string()),
        "obligation {obligation} not restored"
    );
    assert_eq!(
        life.assurance(obligation)
            .unwrap()
            .get("assured")
            .and_then(J::as_bool),
        Some(true)
    );
    for old in old_records {
        assert_ne!(new_record, old, "restoration must use new evidence");
        assert!(
            !life.is_valid(old).unwrap(),
            "a terminal record must never become valid again"
        );
    }
}

#[test]
fn content_addressing_is_deterministic_and_excludes_no_evidence() {
    let first = record(Rec {
        statement: "spec-x",
        object: "mc-x",
        cert: "cert-x",
        created_at: t(1),
        ..Rec::default()
    });
    let second = record(Rec {
        statement: "spec-x",
        object: "mc-x",
        cert: "cert-x",
        created_at: t(1),
        ..Rec::default()
    });
    assert_eq!(lc::address(&first), lc::address(&second));
    let changed_time = record(Rec {
        statement: "spec-x",
        object: "mc-x",
        cert: "cert-x",
        created_at: t(2),
        ..Rec::default()
    });
    assert_ne!(lc::address(&first), lc::address(&changed_time));
    let changed_object = record(Rec {
        statement: "spec-x",
        object: "mc-x-v2",
        cert: "cert-x-v2",
        created_at: t(1),
        ..Rec::default()
    });
    assert_ne!(lc::address(&first), lc::address(&changed_object));
    let round_tripped = parse_j(&first.dumps_canonical(false));
    assert_eq!(lc::address(&first), lc::address(&round_tripped));
}

#[test]
fn identical_event_sequences_produce_identical_addresses() {
    fn build() -> lc::Lifecycle {
        let mut base = Base::new();
        base.life
            .invalidate_change("artifact", &dg("mc-root"), &t(10), Some("bytes changed"), None)
            .unwrap();
        base.life
    }
    let mut left = build();
    let mut right = build();
    let left_ids: Vec<String> = left
        .events()
        .iter()
        .map(|event| event.get("id").and_then(J::as_str).unwrap_or("").to_string())
        .collect();
    let right_ids: Vec<String> = right
        .events()
        .iter()
        .map(|event| event.get("id").and_then(J::as_str).unwrap_or("").to_string())
        .collect();
    assert_eq!(left_ids, right_ids);
    assert_eq!(
        left.topological_order().unwrap(),
        right.topological_order().unwrap()
    );
    assert_eq!(
        left.snapshot(None).unwrap().valid_records(),
        right.snapshot(None).unwrap().valid_records()
    );
}

#[test]
fn declared_status_does_not_confer_state() {
    let mut life = lc::Lifecycle::new();
    let body = record(Rec {
        statement: "spec-claimed",
        object: "mc-claimed",
        cert: "cert-claimed",
        declared_status: lc::STATE_ADMITTED,
        created_at: t(1),
        ..Rec::default()
    });
    let record_id = life.register(&body).unwrap();
    assert_eq!(life.state(&record_id).unwrap(), lc::STATE_CONSTRUCTED);
    assert!(!life.is_valid(&record_id).unwrap());
    let error = life
        .admit(&record_id, Some(&lc::admission_for(&body)), &t(2))
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_INTERRUPTION);
}

#[test]
fn topological_order_is_deterministic_and_dependencies_first() {
    let mut base = Base::new();
    let order = base.life.topological_order().unwrap();
    assert_eq!(order, base.life.topological_order().unwrap());
    let root_pos = order.iter().position(|id| *id == base.root).unwrap();
    let composed_pos = order.iter().position(|id| *id == base.composed).unwrap();
    assert!(root_pos < composed_pos);
    let assumption_node = format!("{}{}", lc::ASSUMPTION_PREFIX, "assump-a");
    let assumption_pos = order
        .iter()
        .position(|id| *id == assumption_node)
        .expect("assumption node present");
    assert!(assumption_pos < root_pos);
}

#[test]
fn illegal_transitions_are_refused_with_a_typed_error() {
    let mut base = Base::new();
    let fresh = base.life.register(&record(Rec {
        statement: "spec-fresh",
        object: "mc-fresh",
        cert: "cert-fresh",
        created_at: t(20),
        ..Rec::default()
    }))
    .unwrap();
    let error = base.life.admit(&fresh, None, &t(21)).unwrap_err();
    assert_eq!(error.code, lc::CODE_ILLEGAL_TRANSITION);
    let fresh_body = base.life.record(&fresh).unwrap();
    base.life
        .check(&fresh, &lc::verdict_for(&fresh_body, "checked"), &t(22))
        .unwrap();
    let error = base
        .life
        .check(&fresh, &lc::verdict_for(&fresh_body, "checked"), &t(23))
        .unwrap_err();
    assert_eq!(error.code, lc::CODE_ILLEGAL_TRANSITION);
    let error = base
        .life
        .check(
            &base.root.clone(),
            &lc::verdict_for(&base.root_body.clone(), "checked"),
            &t(24),
        )
        .unwrap_err();
    assert_eq!(error.code, lc::CODE_ILLEGAL_TRANSITION);
    base.life
        .invalidate(&base.root.clone(), lc::CAUSE_MODIFIED_BYTES, "bytes changed", &t(25))
        .unwrap();
    let error = base
        .life
        .admit(
            &base.root.clone(),
            Some(&lc::admission_for(&base.root_body.clone())),
            &t(26),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    base.life
        .revoke(&base.composed.clone(), "certificate revoked", &t(27))
        .unwrap();
    let error = base
        .life
        .admit(
            &base.composed.clone(),
            Some(&lc::admission_for(&base.composed_body.clone())),
            &t(28),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
}

#[test]
fn superseded_record_is_not_valid_and_cannot_be_admitted() {
    let mut base = Base::new();
    let replacement_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        supersedes: Some(base.root.clone()),
        created_at: t(20),
        ..Rec::default()
    });
    let replacement = base.life.register(&replacement_body).unwrap();
    base.life
        .check(
            &replacement,
            &lc::verdict_for(&replacement_body, "checked"),
            &t(21),
        )
        .unwrap();
    base.life
        .supersede(
            &base.root.clone(),
            &replacement,
            "replacement evidence",
            &t(22),
        )
        .unwrap();
    assert_eq!(base.life.state(&base.root).unwrap(), lc::STATE_SUPERSEDED);
    assert_eq!(
        base.life
            .snapshot(None)
            .unwrap()
            .superseded_by
            .get(&base.root)
            .cloned(),
        Some(replacement.clone())
    );
    assert!(!base.life.is_valid(&base.root).unwrap());
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base
        .life
        .admit(
            &base.root.clone(),
            Some(&lc::admission_for(&base.root_body.clone())),
            &t(23),
        )
        .is_err());
    base.life
        .admit(
            &replacement,
            Some(&lc::admission_for(&replacement_body)),
            &t(24),
        )
        .unwrap();
    assert!(base.life.is_valid(&replacement).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
    assert!(!base.life.is_valid(&base.root).unwrap());
    assert_eq!(
        base.life
            .record(&base.root)
            .unwrap()
            .get("certificate_digest")
            .and_then(J::as_str),
        Some(dg("cert-root").as_str())
    );
    assert_eq!(
        base.life.why(&base.root).unwrap()[0]
            .get("kind")
            .and_then(J::as_str),
        Some("supersede")
    );
}

#[test]
fn revocation_is_permanent_and_the_record_stays_inspectable() {
    let mut base = Base::new();
    base.life
        .revoke(&base.root.clone(), "certificate revoked", &t(20))
        .unwrap();
    assert_eq!(base.life.state(&base.root).unwrap(), lc::STATE_REVOKED);
    assert!(!base.life.is_valid(&base.root).unwrap());
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
    let error = base
        .life
        .check(
            &base.root.clone(),
            &lc::verdict_for(&base.root_body.clone(), "checked"),
            &t(21),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    let error = base
        .life
        .admit(
            &base.root.clone(),
            Some(&lc::admission_for(&base.root_body.clone())),
            &t(22),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    assert_eq!(base.life.state(&base.root).unwrap(), lc::STATE_REVOKED);
    assert_eq!(
        base.life
            .record(&base.root)
            .unwrap()
            .get("object_digest")
            .and_then(J::as_str),
        Some(dg("mc-root").as_str())
    );
}

#[test]
fn audit_reconstruction_at_any_point() {
    let mut base = Base::new();
    let before_change = base
        .life
        .events()
        .last()
        .and_then(|e| e.get("seq"))
        .and_then(J::as_i64)
        .unwrap();
    base.life
        .invalidate_change("artifact", &dg("mc-root"), &t(10), Some("bytes changed"), None)
        .unwrap();
    let after_change = base
        .life
        .events()
        .last()
        .and_then(|e| e.get("seq"))
        .and_then(J::as_i64)
        .unwrap();
    let earlier = base.life.replay(Some(before_change)).unwrap();
    let later = base.life.replay(Some(after_change)).unwrap();
    assert_eq!(earlier.state(&base.root).unwrap(), lc::STATE_ADMITTED);
    assert_eq!(earlier.state(&base.composed).unwrap(), lc::STATE_ADMITTED);
    assert_eq!(later.state(&base.root).unwrap(), lc::STATE_INVALIDATED);
    assert_eq!(later.state(&base.composed).unwrap(), lc::STATE_INVALIDATED);
    assert_eq!(
        earlier.assurance(&dg("spec-root")).get("dirty").and_then(J::as_bool),
        Some(false)
    );
    assert_eq!(
        later.assurance(&dg("spec-root")).get("dirty").and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        later.why(&base.root)[0].get("cause").and_then(J::as_str),
        Some(lc::CAUSE_MODIFIED_BYTES)
    );
    assert_eq!(
        later.why(&base.composed)[0].get("cause").and_then(J::as_str),
        Some(lc::CAUSE_TRANSITIVE_INVALIDATION)
    );
    assert_eq!(base.life.snapshot(None).unwrap().states, later.states);
}

#[test]
fn tampered_register_event_is_refused_on_replay() {
    let mut base = Base::new();
    let mut events = base.life.events();
    let mut found = false;
    for event in events.iter_mut() {
        let kind = event.get("kind").and_then(J::as_str);
        let record_id = event.get("record").and_then(J::as_str);
        if kind == Some("register") && record_id == Some(base.root.as_str()) {
            let mut body = event.get("record_body").cloned().expect("record_body");
            body.insert("statement_digest", J::str(dg("spec-tampered")));
            event.insert("record_body", body);
            found = true;
            break;
        }
    }
    assert!(found, "no register event found");
    let error = lc::replay(&events, None).unwrap_err();
    assert_eq!(error.code, lc::CODE_INVALID_RECORD);
}

#[test]
fn incremental_plan_excludes_unaffected_records() {
    let mut base = Base::new();
    let plan = base
        .life
        .plan_reverification("artifact", &dg("mc-root"))
        .unwrap();
    let affected = arr_strings(&plan, "affected_records");
    assert_eq!(
        affected.iter().cloned().collect::<std::collections::BTreeSet<_>>(),
        [base.root.clone(), base.composed.clone()]
            .into_iter()
            .collect()
    );
    assert!(!affected.contains(&base.control));
    let obligations = arr_strings(&plan, "obligations");
    assert!(obligations.contains(&dg("spec-root")));
    assert!(obligations.contains(&dg("spec-composed")));
    assert!(!obligations.contains(&dg("spec-control")));
    assert!(arr_strings(&plan, "unaffected_records").contains(&base.control));
    let local = base
        .life
        .plan_reverification("artifact", &dg("mc-control"))
        .unwrap();
    assert_eq!(
        arr_strings(&local, "affected_records"),
        vec![base.control.clone()]
    );
    assert!(!arr_strings(&local, "affected_records").contains(&base.root));
}

#[test]
fn modified_machine_code_bytes() {
    let mut base = Base::new();
    let result = base
        .life
        .invalidate_change(
            "artifact",
            &dg("mc-root"),
            &t(10),
            Some("machine-code bytes modified"),
            None,
        )
        .unwrap();
    assert_eq!(
        arr_strings(&result, "affected")
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [base.root.clone(), base.composed.clone()].into_iter().collect()
    );
    assert!(arr_strings(&result, "preserved").contains(&base.control));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    assert!(base
        .life
        .dirty_obligations()
        .unwrap()
        .contains(&dg("spec-root")));
    let error = base
        .life
        .admit(
            &base.root.clone(),
            Some(&lc::admission_for(&base.root_body.clone())),
            &t(11),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root-v2",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        created_at: t(12),
        ..Rec::default()
    });
    let new_root = admit(&mut base.life, &new_root_body, &t(13));
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone()],
    );
    assert!(base
        .life
        .dirty_obligations()
        .unwrap()
        .contains(&dg("spec-composed")));
    assert!(!base.life.is_valid(&base.composed).unwrap());
    let new_composed_body = record(Rec {
        statement: "spec-composed",
        object: "mc-composed-v2",
        cert: "cert-composed-v2",
        dependencies: vec![new_root.clone()],
        created_at: t(14),
        ..Rec::default()
    });
    let new_composed = admit(&mut base.life, &new_composed_body, &t(15));
    assert_restored(
        &mut base.life,
        &dg("spec-composed"),
        &new_composed,
        &[base.composed.clone()],
    );
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone(), new_root, new_composed],
    );
}

#[test]
fn changed_specifications() {
    let mut base = Base::new();
    let result = base
        .life
        .invalidate_change(
            "statement",
            &dg("spec-root"),
            &t(10),
            Some("specification changed"),
            None,
        )
        .unwrap();
    assert!(arr_strings(&result, "direct").contains(&base.root));
    assert!(arr_strings(&result, "transitive").contains(&base.composed));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let new_root_body = record(Rec {
        statement: "spec-root-v2",
        object: "mc-root",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        created_at: t(11),
        ..Rec::default()
    });
    let new_root = admit(&mut base.life, &new_root_body, &t(12));
    assert_eq!(
        base.life
            .assurance(&dg("spec-root-v2"))
            .unwrap()
            .get("assured")
            .and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        base.life
            .assurance(&dg("spec-root"))
            .unwrap()
            .get("dirty")
            .and_then(J::as_bool),
        Some(true)
    );
    assert!(!base.life.is_valid(&base.root).unwrap());
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
    let new_composed_body = record(Rec {
        statement: "spec-composed-v2",
        object: "mc-composed",
        cert: "cert-composed-v2",
        dependencies: vec![new_root.clone()],
        created_at: t(13),
        ..Rec::default()
    });
    let new_composed = admit(&mut base.life, &new_composed_body, &t(14));
    assert_eq!(
        base.life
            .assurance(&dg("spec-composed-v2"))
            .unwrap()
            .get("assured")
            .and_then(J::as_bool),
        Some(true)
    );
    assert_eq!(
        base.life
            .assurance(&dg("spec-composed"))
            .unwrap()
            .get("dirty")
            .and_then(J::as_bool),
        Some(true)
    );
    let restored = base.life.restored_obligations().unwrap();
    assert!(!restored.contains(&dg("spec-root")));
    assert!(!restored.contains(&dg("spec-composed")));
    assert!(base.life.is_valid(&new_root).unwrap());
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&new_composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn altered_dependencies() {
    let mut base = Base::new();
    let result = base
        .life
        .invalidate(
            &base.composed.clone(),
            lc::CAUSE_CHANGED_DEPENDENCY,
            "dependency binding altered",
            &t(10),
        )
        .unwrap();
    assert_eq!(
        arr_strings(&result, "affected")
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [base.composed.clone()].into_iter().collect()
    );
    assert_boundary(
        &mut base.life,
        &[base.composed.clone()],
        &[base.root.clone(), base.control.clone()],
    );
    assert!(base
        .life
        .dirty_obligations()
        .unwrap()
        .contains(&dg("spec-composed")));
    let new_composed_body = record(Rec {
        statement: "spec-composed",
        object: "mc-composed",
        cert: "cert-composed-v2",
        dependencies: vec![base.root.clone()],
        created_at: t(11),
        ..Rec::default()
    });
    let new_composed = admit(&mut base.life, &new_composed_body, &t(12));
    assert_restored(
        &mut base.life,
        &dg("spec-composed"),
        &new_composed,
        &[base.composed.clone()],
    );
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.root).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn invalidated_assumptions() {
    let mut base = Base::new();
    let result = base
        .life
        .invalidate_change(
            "assumption",
            "assump-a",
            &t(10),
            Some("assumption falsified"),
            None,
        )
        .unwrap();
    assert!(arr_strings(&result, "direct").contains(&base.root));
    assert!(arr_strings(&result, "transitive").contains(&base.composed));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a-v2"],
        created_at: t(11),
        ..Rec::default()
    });
    let new_root = admit(&mut base.life, &new_root_body, &t(12));
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone()],
    );
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
    let new_composed_body = record(Rec {
        statement: "spec-composed",
        object: "mc-composed",
        cert: "cert-composed-v2",
        dependencies: vec![new_root.clone()],
        created_at: t(13),
        ..Rec::default()
    });
    let new_composed = admit(&mut base.life, &new_composed_body, &t(14));
    assert_restored(
        &mut base.life,
        &dg("spec-composed"),
        &new_composed,
        &[base.composed.clone()],
    );
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn revoked_certificates() {
    let mut base = Base::new();
    let result = base
        .life
        .revoke(&base.root.clone(), "certificate revoked", &t(10))
        .unwrap();
    assert_eq!(base.life.state(&base.root).unwrap(), lc::STATE_REVOKED);
    assert!(arr_strings(&result, "transitive").contains(&base.composed));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let error = base
        .life
        .admit(
            &base.root.clone(),
            Some(&lc::admission_for(&base.root_body.clone())),
            &t(11),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        created_at: t(12),
        ..Rec::default()
    });
    let new_root = admit(&mut base.life, &new_root_body, &t(13));
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone()],
    );
    assert_eq!(base.life.state(&base.root).unwrap(), lc::STATE_REVOKED);
    assert!(!base.life.is_valid(&base.root).unwrap());
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn changed_semantic_models() {
    let mut base = Base::new();
    let result = base
        .life
        .invalidate_change(
            "semantics",
            "isa-v1",
            &t(10),
            Some("ISA model changed"),
            None,
        )
        .unwrap();
    assert!(arr_strings(&result, "direct").contains(&base.root));
    assert!(arr_strings(&result, "direct").contains(&base.composed));
    assert!(!arr_strings(&result, "affected").contains(&base.control));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root-v2",
        semantics: "isa-v2",
        assumptions: vec!["assump-a"],
        created_at: t(11),
        ..Rec::default()
    });
    let new_root = admit(&mut base.life, &new_root_body, &t(12));
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone()],
    );
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn stale_evidence_is_never_restored() {
    let mut base = Base::new();
    base.life
        .invalidate_change("artifact", &dg("mc-root"), &t(10), Some("bytes changed"), None)
        .unwrap();
    let error = base
        .life
        .check(
            &base.root.clone(),
            &lc::verdict_for(&base.root_body.clone(), "checked"),
            &t(11),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    let error = base
        .life
        .admit(
            &base.root.clone(),
            Some(&lc::admission_for(&base.root_body.clone())),
            &t(12),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    let stale_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root",
        assumptions: vec!["assump-a"],
        created_at: t(13),
        ..Rec::default()
    });
    let stale = base.life.register(&stale_body).unwrap();
    assert_ne!(stale, base.root);
    base.life
        .check(&stale, &lc::verdict_for(&stale_body, "checked"), &t(14))
        .unwrap();
    let error = base
        .life
        .admit(&stale, Some(&lc::admission_for(&stale_body)), &t(15))
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_STALE_EVIDENCE);
    assert!(!base.life.valid_records().unwrap().contains(&stale));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root-v2",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        created_at: t(16),
        ..Rec::default()
    });
    let new_root = admit(&mut base.life, &new_root_body, &t(17));
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone(), stale],
    );
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn incompatible_checker_versions() {
    let mut base = Base::new();
    let result = base
        .life
        .invalidate_change(
            "checker",
            "checker-1",
            &t(10),
            Some("checker version changed"),
            None,
        )
        .unwrap();
    assert!(arr_strings(&result, "direct").contains(&base.root));
    assert!(arr_strings(&result, "direct").contains(&base.composed));
    assert!(!arr_strings(&result, "affected").contains(&base.control));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root-v2",
        checker: "checker-2",
        assumptions: vec!["assump-a"],
        created_at: t(11),
        ..Rec::default()
    });
    let new_root = base.life.register(&new_root_body).unwrap();
    let mut old_checker_verdict = lc::verdict_for(&new_root_body, "checked");
    old_checker_verdict.insert("checker", J::str("checker-1"));
    let error = base
        .life
        .check(&new_root, &old_checker_verdict, &t(12))
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_INCOMPATIBLE_CHECKER);
    base.life
        .check(
            &new_root,
            &lc::verdict_for(&new_root_body, "checked"),
            &t(13),
        )
        .unwrap();
    base.life
        .admit(&new_root, Some(&lc::admission_for(&new_root_body)), &t(14))
        .unwrap();
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone()],
    );
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn malicious_evidence_substitution_is_refused() {
    let mut base = Base::new();
    base.life
        .invalidate(
            &base.root.clone(),
            lc::CAUSE_MODIFIED_BYTES,
            "bytes modified",
            &t(10),
        )
        .unwrap();
    let evil_body = record(Rec {
        statement: "spec-root",
        object: "mc-evil",
        cert: "cert-evil",
        assumptions: vec!["assump-a"],
        created_at: t(11),
        ..Rec::default()
    });
    let evil = base.life.register(&evil_body).unwrap();
    let error = base
        .life
        .check(
            &evil,
            &lc::verdict_for(&base.root_body.clone(), "checked"),
            &t(12),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_SUBSTITUTION);
    let error = base
        .life
        .admit(&evil, Some(&lc::admission_for(&evil_body)), &t(13))
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_INTERRUPTION);
    assert!(!base.life.valid_records().unwrap().contains(&evil));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let genuine_body = record(Rec {
        statement: "spec-root",
        object: "mc-root-v2",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        created_at: t(14),
        ..Rec::default()
    });
    let genuine = admit(&mut base.life, &genuine_body, &t(15));
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &genuine,
        &[base.root.clone(), evil],
    );
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn interrupted_verification_workflow() {
    let mut base = Base::new();
    base.life
        .invalidate_change("artifact", &dg("mc-root"), &t(10), Some("bytes changed"), None)
        .unwrap();
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root-v2",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        created_at: t(11),
        ..Rec::default()
    });
    let new_root = base.register_checked(&new_root_body, &t(12));
    assert_eq!(base.life.state(&new_root).unwrap(), lc::STATE_CHECKED);
    assert!(!base.life.is_valid(&new_root).unwrap());
    assert!(!base.life.valid_records().unwrap().contains(&new_root));
    assert_eq!(
        base.life
            .assurance(&dg("spec-root"))
            .unwrap()
            .get("dirty")
            .and_then(J::as_bool),
        Some(true)
    );
    assert!(!base
        .life
        .restored_obligations()
        .unwrap()
        .contains(&dg("spec-root")));
    assert_boundary(
        &mut base.life,
        &[base.root.clone(), base.composed.clone()],
        &[base.control.clone()],
    );
    let unstarted_body = record(Rec {
        statement: "spec-unstarted",
        object: "mc-unstarted",
        cert: "cert-unstarted",
        created_at: t(13),
        ..Rec::default()
    });
    let unstarted = base.life.register(&unstarted_body).unwrap();
    let error = base
        .life
        .admit(
            &unstarted,
            Some(&lc::admission_for(&unstarted_body)),
            &t(14),
        )
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_INTERRUPTION);
    base.life
        .admit(
            &new_root,
            Some(&lc::admission_for(&new_root_body)),
            &t(15),
        )
        .unwrap();
    assert_restored(
        &mut base.life,
        &dg("spec-root"),
        &new_root,
        &[base.root.clone()],
    );
    assert!(!base.life.is_valid(&base.root).unwrap());
    assert!(!base.life.is_valid(&base.composed).unwrap());
    assert!(base.life.is_valid(&base.control).unwrap());
}

#[test]
fn concurrent_artefact_modification() {
    let mut life = lc::Lifecycle::new();
    life.observe("mc-root", &dg("mc-root"), &t(0)).unwrap();
    let root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root",
        assumptions: vec!["assump-a"],
        artifact: Some("mc-root"),
        created_at: t(1),
        ..Rec::default()
    });
    let root = admit(&mut life, &root_body, &t(2));
    let composed_body = record(Rec {
        statement: "spec-composed",
        object: "mc-composed",
        cert: "cert-composed",
        dependencies: vec![root.clone()],
        created_at: t(4),
        ..Rec::default()
    });
    let composed = admit(&mut life, &composed_body, &t(5));
    let control_body = record(Rec {
        statement: "spec-control",
        object: "mc-control",
        cert: "cert-control",
        semantics: "isa-other",
        checker: "checker-other",
        created_at: t(7),
        ..Rec::default()
    });
    let control = admit(&mut life, &control_body, &t(8));
    life.observe("mc-root", &dg("mc-root-v2"), &t(10)).unwrap();
    let result = life
        .invalidate_change(
            "artifact",
            &dg("mc-root"),
            &t(11),
            Some("concurrent artefact write"),
            Some(lc::CAUSE_CONCURRENT_MODIFICATION),
        )
        .unwrap();
    assert_eq!(
        arr_strings(&result, "affected")
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [root.clone(), composed.clone()].into_iter().collect()
    );
    assert!(arr_strings(&result, "preserved").contains(&control));
    assert_boundary(
        &mut life,
        &[root.clone(), composed.clone()],
        &[control.clone()],
    );
    let stale_body = record(Rec {
        statement: "spec-root",
        object: "mc-root",
        cert: "cert-root",
        assumptions: vec!["assump-a"],
        artifact: Some("mc-root"),
        created_at: t(12),
        ..Rec::default()
    });
    let stale = life.register(&stale_body).unwrap();
    let error = life
        .check(&stale, &lc::verdict_for(&stale_body, "checked"), &t(13))
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_CONCURRENT_MODIFICATION);
    let new_root_body = record(Rec {
        statement: "spec-root",
        object: "mc-root-v2",
        cert: "cert-root-v2",
        assumptions: vec!["assump-a"],
        artifact: Some("mc-root"),
        created_at: t(14),
        ..Rec::default()
    });
    let new_root = life.register(&new_root_body).unwrap();
    life.check(
        &new_root,
        &lc::verdict_for(&new_root_body, "checked"),
        &t(15),
    )
    .unwrap();
    life.admit(&new_root, Some(&lc::admission_for(&new_root_body)), &t(16))
        .unwrap();
    assert_restored(&mut life, &dg("spec-root"), &new_root, &[root, stale]);
    assert!(!life.is_valid(&composed).unwrap());
    assert!(life.is_valid(&control).unwrap());
}

#[test]
fn transitive_dependency_invalidation() {
    let mut life = lc::Lifecycle::new();
    let a_body = record(Rec {
        statement: "spec-a",
        object: "mc-a",
        cert: "cert-a",
        created_at: t(1),
        ..Rec::default()
    });
    let a = admit(&mut life, &a_body, &t(2));
    let b_body = record(Rec {
        statement: "spec-b",
        object: "mc-b",
        cert: "cert-b",
        dependencies: vec![a.clone()],
        created_at: t(3),
        ..Rec::default()
    });
    let b = admit(&mut life, &b_body, &t(4));
    let c_body = record(Rec {
        statement: "spec-c",
        object: "mc-c",
        cert: "cert-c",
        dependencies: vec![b.clone()],
        created_at: t(5),
        ..Rec::default()
    });
    let c = admit(&mut life, &c_body, &t(6));
    let control_body = record(Rec {
        statement: "spec-control",
        object: "mc-control",
        cert: "cert-control",
        semantics: "isa-other",
        checker: "checker-other",
        created_at: t(7),
        ..Rec::default()
    });
    let control = admit(&mut life, &control_body, &t(8));

    let plan = life
        .plan_reverification("artifact", &dg("mc-a"))
        .unwrap();
    assert_eq!(
        arr_strings(&plan, "affected_records")
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [a.clone(), b.clone(), c.clone()].into_iter().collect()
    );
    assert!(!arr_strings(&plan, "affected_records").contains(&control));
    let result = life
        .invalidate_change(
            "artifact",
            &dg("mc-a"),
            &t(10),
            Some("root bytes changed"),
            None,
        )
        .unwrap();
    assert_eq!(
        arr_strings(&result, "affected")
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [a.clone(), b.clone(), c.clone()].into_iter().collect()
    );
    assert_boundary(
        &mut life,
        &[a.clone(), b.clone(), c.clone()],
        &[control.clone()],
    );
    assert_eq!(
        life.dirty_obligations()
            .unwrap()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [dg("spec-a"), dg("spec-b"), dg("spec-c")]
            .into_iter()
            .collect()
    );
    let a2_body = record(Rec {
        statement: "spec-a",
        object: "mc-a-v2",
        cert: "cert-a-v2",
        created_at: t(11),
        ..Rec::default()
    });
    let a2 = life.register(&a2_body).unwrap();
    life.check(&a2, &lc::verdict_for(&a2_body, "checked"), &t(12))
        .unwrap();
    let b2_body = record(Rec {
        statement: "spec-b",
        object: "mc-b-v2",
        cert: "cert-b-v2",
        dependencies: vec![a2.clone()],
        created_at: t(13),
        ..Rec::default()
    });
    let b2 = life.register(&b2_body).unwrap();
    life.check(&b2, &lc::verdict_for(&b2_body, "checked"), &t(14))
        .unwrap();
    let error = life
        .admit(&b2, Some(&lc::admission_for(&b2_body)), &t(15))
        .unwrap_err();
    assert_eq!(error.cause, lc::CAUSE_CHANGED_DEPENDENCY);
    assert!(!life.valid_records().unwrap().contains(&b2));
    life.admit(&a2, Some(&lc::admission_for(&a2_body)), &t(16))
        .unwrap();
    life.admit(&b2, Some(&lc::admission_for(&b2_body)), &t(17))
        .unwrap();
    let c2_body = record(Rec {
        statement: "spec-c",
        object: "mc-c-v2",
        cert: "cert-c-v2",
        dependencies: vec![b2.clone()],
        created_at: t(18),
        ..Rec::default()
    });
    let c2 = life.register(&c2_body).unwrap();
    life.check(&c2, &lc::verdict_for(&c2_body, "checked"), &t(19))
        .unwrap();
    life.admit(&c2, Some(&lc::admission_for(&c2_body)), &t(20))
        .unwrap();
    for (obligation, new_record) in [
        (dg("spec-a"), &a2),
        (dg("spec-b"), &b2),
        (dg("spec-c"), &c2),
    ] {
        assert!(life.restored_obligations().unwrap().contains(&obligation));
        assert_eq!(
            life.assurance(&obligation)
                .unwrap()
                .get("assured")
                .and_then(J::as_bool),
            Some(true)
        );
        assert_ne!(new_record, &String::new());
    }
    for old in [a, b, c] {
        assert!(!life.is_valid(&old).unwrap());
    }
    assert!(life.is_valid(&control).unwrap());
}
