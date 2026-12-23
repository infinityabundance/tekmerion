//! T11.136.14 tests: decision 0036 compliance ledger checker.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use tekmerion::tools::decision_0036_audit as audit;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::schema_validate;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load_ledger() -> Json {
    let path = repo_root().join(audit::DEFAULT_JSON_REL);
    let bytes = fs::read(&path).expect("read committed ledger");
    json::parse(&bytes).expect("parse committed ledger")
}

fn obj_mut(doc: &mut Json) -> &mut BTreeMap<String, Json> {
    doc.as_obj_mut().expect("object")
}

fn modules_mut(doc: &mut Json) -> &mut Vec<Json> {
    obj_mut(doc)
        .get_mut("modules")
        .expect("modules")
        .as_array_mut()
        .expect("array")
}

fn refresh_summary(doc: &mut Json) {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut total = 0i64;
    for module in modules_mut(doc).iter() {
        total += 1;
        let status = module.get_str("status").unwrap_or("").to_string();
        *counts.entry(status).or_insert(0) += 1;
    }
    let summary = obj_mut(doc)
        .get_mut("summary")
        .expect("summary")
        .as_obj_mut()
        .expect("summary object");
    summary.insert("total".to_string(), Json::Int(total));
    for status in audit::VALID_STATUSES {
        summary.insert(
            status.to_string(),
            Json::Int(*counts.get(status).unwrap_or(&0)),
        );
    }
}

#[test]
fn committed_ledger_schema_fields_counts_and_git_universe() {
    let root = repo_root();
    let doc = load_ledger();
    let schema_path = root.join("schemas/tekmerion.decision-0036-module-audit.v1.json");
    schema_validate::validate_file(&schema_path, &doc).expect("ledger schema");
    let summary = audit::validate_ledger(&root, &doc).expect("ledger validation");
    assert_eq!(summary.total, 45);
    assert_eq!(summary.counts.get("wired_production_path"), Some(&1));
    assert_eq!(summary.counts.get("wired_shared_path"), Some(&1));
    assert_eq!(
        summary.counts.get("prototype_awaiting_integration"),
        Some(&28)
    );
    assert_eq!(summary.counts.get("diagnostic_tool"), Some(&15));
    audit::validate_against_git(&root, &doc).expect("git universe check");

    let out = Command::new(env!("CARGO_BIN_EXE_decision_0036_audit"))
        .args(["--root", root.to_str().unwrap(), "--check", "--git-check"])
        .output()
        .expect("run decision_0036_audit");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("decision_0036_audit: OK modules=45 wired_production=1 wired_shared=1 prototypes=28 diagnostic=15"),
        "{stdout}"
    );
}

#[test]
fn missing_fields_nonexistent_modules_and_bad_wiring_fail_closed() {
    let root = repo_root();
    let base = load_ledger();
    audit::validate_ledger(&root, &base).expect("base valid");

    let mut empty_purpose = base.clone();
    modules_mut(&mut empty_purpose)[0]
        .as_obj_mut()
        .unwrap()
        .insert("purpose".to_string(), Json::Str(String::new()));
    let error = audit::validate_ledger(&root, &empty_purpose).unwrap_err();
    assert!(error.contains("purpose"), "{error}");

    let mut empty_blocker = base.clone();
    modules_mut(&mut empty_blocker)[0]
        .as_obj_mut()
        .unwrap()
        .insert("blocker".to_string(), Json::Str(String::new()));
    let error = audit::validate_ledger(&root, &empty_blocker).unwrap_err();
    assert!(error.contains("blocker"), "{error}");

    let mut empty_plan = base.clone();
    modules_mut(&mut empty_plan)[0]
        .as_obj_mut()
        .unwrap()
        .insert("integration_plan".to_string(), Json::Str(String::new()));
    let error = audit::validate_ledger(&root, &empty_plan).unwrap_err();
    assert!(error.contains("integration_plan"), "{error}");

    let mut missing_file = base.clone();
    modules_mut(&mut missing_file)[0]
        .as_obj_mut()
        .unwrap()
        .insert(
            "path".to_string(),
            Json::Str("src/tools/does_not_exist.rs".to_string()),
        );
    let error = audit::validate_ledger(&root, &missing_file).unwrap_err();
    assert!(error.contains("does not exist"), "{error}");

    let mut unknown_status = base.clone();
    modules_mut(&mut unknown_status)[0]
        .as_obj_mut()
        .unwrap()
        .insert("status".to_string(), Json::Str("accepted".to_string()));
    let error = audit::validate_ledger(&root, &unknown_status).unwrap_err();
    assert!(error.contains("unknown status"), "{error}");

    // Wired module with no evidence is refused.
    let mut wired_without_evidence = base.clone();
    let canonical = modules_mut(&mut wired_without_evidence)
        .iter_mut()
        .find(|module| module.get_str("path") == Some("src/tools/canonical_equivalence.rs"))
        .expect("canonical module");
    canonical
        .as_obj_mut()
        .unwrap()
        .insert("wiring_evidence".to_string(), Json::Arr(Vec::new()));
    refresh_summary(&mut wired_without_evidence);
    let error = audit::validate_ledger(&root, &wired_without_evidence).unwrap_err();
    assert!(
        error.contains("requires checked wiring_evidence"),
        "{error}"
    );

    // Wired evidence whose needle is not present in the evidence source fails.
    let mut bad_needle = base.clone();
    let canonical = modules_mut(&mut bad_needle)
        .iter_mut()
        .find(|module| module.get_str("path") == Some("src/tools/canonical_equivalence.rs"))
        .expect("canonical module");
    let evidence = canonical
        .as_obj_mut()
        .unwrap()
        .get_mut("wiring_evidence")
        .unwrap()
        .as_array_mut()
        .unwrap();
    evidence[0].as_obj_mut().unwrap().insert(
        "needle".to_string(),
        Json::Str("this needle does not exist".to_string()),
    );
    let error = audit::validate_ledger(&root, &bad_needle).unwrap_err();
    assert!(error.contains("needle"), "{error}");

    // Non-wired module claiming wiring evidence is refused.
    let mut fake_wiring = base.clone();
    let prototype = modules_mut(&mut fake_wiring)
        .iter_mut()
        .find(|module| module.get_str("path") == Some("src/tools/theory_exploration.rs"))
        .expect("theory module");
    prototype.as_obj_mut().unwrap().insert(
        "wiring_evidence".to_string(),
        Json::Arr(vec![Json::object([
            ("path", Json::Str("src/tools/emit.rs".to_string())),
            ("needle", Json::Str("emit_canonical_preflight".to_string())),
        ])]),
    );
    let error = audit::validate_ledger(&root, &fake_wiring).unwrap_err();
    assert!(error.contains("must not claim wiring_evidence"), "{error}");
}

#[test]
fn unlisted_module_wrong_attribution_and_stale_markdown_fail_closed() {
    let root = repo_root();
    let mut missing_entry = load_ledger();
    let modules = modules_mut(&mut missing_entry);
    let removed_path = modules[0].get_str("path").expect("path").to_string();
    modules.remove(0);
    refresh_summary(&mut missing_entry);
    audit::validate_ledger(&root, &missing_entry).expect("summary matches remaining modules");
    let error = audit::validate_against_git(&root, &missing_entry).unwrap_err();
    assert!(
        error.contains("unlisted relevant module") && error.contains(&removed_path),
        "{error}"
    );

    let mut wrong_commit = load_ledger();
    let bench = modules_mut(&mut wrong_commit)
        .iter_mut()
        .find(|module| module.get_str("path") == Some("src/tools/memory_efficiency/bench.rs"))
        .expect("bench module");
    bench.as_obj_mut().unwrap().insert(
        "introduced_by_commit".to_string(),
        Json::Str("6380c68fa8f9eb7f4597e895b8f4ba315882fffd".to_string()),
    );
    let error = audit::validate_against_git(&root, &wrong_commit).unwrap_err();
    assert!(
        error.contains("src/tools/memory_efficiency/bench.rs")
            && (error.contains("attributed to") || error.contains("not in the added set")),
        "{error}"
    );

    // Missing summary count fails deterministic checking.
    let mut bad_summary = load_ledger();
    obj_mut(&mut bad_summary)
        .get_mut("summary")
        .unwrap()
        .as_obj_mut()
        .unwrap()
        .insert("total".to_string(), Json::Int(44));
    let error = audit::validate_ledger(&root, &bad_summary).unwrap_err();
    assert!(error.contains("summary.total"), "{error}");

    // The committed markdown must match the deterministic renderer.
    let doc = load_ledger();
    let rendered = audit::render_markdown(&root, &doc).expect("render markdown");
    let committed = fs::read_to_string(root.join(audit::DEFAULT_MD_REL)).expect("committed md");
    assert_eq!(committed, rendered);
}
