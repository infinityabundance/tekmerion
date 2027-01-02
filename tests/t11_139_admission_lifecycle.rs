//! T11.139.14 — sanctioned admission lifecycle unit/integration tests.
//!
//! Covers the decision 0042 `locked_not_consulted` provenance, the recorded
//! `base.ml` semantics-digest derivation under the pinned commit, the decision
//! 0043 isolated official-evaluator receipt validator, append-only replay
//! generation, and the fail-closed missing-record cases.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tekmerion::tools::admission_lifecycle as life;
use tekmerion::tools::admit_candidates;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::sha256;

fn temp_root(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-139-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn sha_file(path: &Path) -> String {
    sha256::hex(&fs::read(path).unwrap())
}

fn lock_dir(dir: &Path) {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).unwrap();
}

fn unlock_dir(dir: &Path) {
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o755));
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn arm_semantics_fixture(root: &Path) -> PathBuf {
    let git = root.join(".bench/s2n-bignum/.git");
    write(
        &git.join("HEAD"),
        b"5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240\n",
    );
    write(
        &root.join("research/receipts/xcii25-dependency-closed-replay.json"),
        br#"{"session":{"s2n_bignum_head":"5e0fc782 Merge branch 'awslabs:main' into main","rerun_session":{"s2n_bignum_head":"5e0fc782"}},"rows":[]}"#,
    );
    write(
        &root.join("research/axis-a/coverage.csv"),
        b"task,arch,status\narm.demo.THM,arm,official_accepted\n",
    );
    write(
        &root.join("research/axis-a/isa-semantics-model-allowlist.json"),
        br#"{"schema":"tekmerion.isa-semantics-model-allowlist/v1","task":"T11.137.7","description":"fixture","entries":[{"arch":"arm","path":"arm/proofs/base.ml","sha256":"4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0","bytes":3174,"classification":"shared_machine_semantics_loader_no_proofs","hash_match_source":".bench/dropin/arm/proofs/base.ml","recorded_observation_source":"research/axis-a/observations/arm__demo__THM/observation.json","recorded_observation_sha256":"62b760090a38f9c7f0771df9024873248faf451b2d2b15cc8ef71e6cc7921cdc"}]}"#,
    );
    let obs = root.join("research/axis-a/observations/arm__demo__THM/observation.json");
    write(
        &obs,
        format!(
            "{{\"task\":\"arm.demo.THM\",\"semantics\":{{\"path\":\".bench/s2n-bignum/arm/proofs/base.ml\",\"sha256\":\"4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0\",\"bytes\":3174}}}}"
        )
        .as_bytes(),
    );
    let proofs = root.join(".bench/s2n-bignum/arm/proofs");
    write(&proofs.join("base.ml"), b"locked fixture semantics\n");
    lock_dir(&proofs);
    proofs
}

#[test]
fn semantics_derivation_reuses_recorded_digest_only_under_pinned_commit() {
    let root = temp_root("semantics");
    let proofs = arm_semantics_fixture(&root);
    let derived = life::derive_semantics_model(&root, "arm").expect("pinned commit matches");
    assert_eq!(
        derived.sha256,
        "4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0"
    );
    assert_eq!(derived.bytes, 3174);
    let first = derived.derivation.clone();
    let second = life::derive_semantics_model(&root, "arm")
        .expect("deterministic derivation")
        .derivation;
    assert_eq!(first, second, "derivation must be deterministic");
    assert_eq!(
        first.get_str("pinned_commit"),
        Some("5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240")
    );
    assert_eq!(first.get_bool("commits_match"), Some(true));

    // Pinned commit mismatch must fail closed with the exact mismatch.
    write(
        &root.join(".bench/s2n-bignum/.git/HEAD"),
        b"deadbeefdeadbeefdeadbeefdeadbeefdeadbeef\n",
    );
    let error =
        life::derive_semantics_model(&root, "arm").expect_err("commit mismatch must refuse");
    assert!(error.contains("pinned-commit-mismatch"), "{error}");
    assert!(error.contains("pinned=deadbeef"), "{error}");
    assert!(error.contains("recorded=5e0fc782"), "{error}");

    // Restore the commit and unlock the tree: derivation must fail closed
    // without reading the now-readable model.
    write(
        &root.join(".bench/s2n-bignum/.git/HEAD"),
        b"5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240\n",
    );
    unlock_dir(&proofs);
    let error = life::derive_semantics_model(&root, "arm").expect_err("unlocked tree must refuse");
    assert!(error.contains("tree-readable-or-unlocked"), "{error}");
    let _ = fs::remove_dir_all(&root);
}

fn text_provenance_fixture(root: &Path) -> PathBuf {
    write(
        &root.join(life::DECISION_0042_REL),
        b"decision 0042 fixture body\n",
    );
    write(&root.join(life::PROOF_CONSULTATIONS_REL), b"");
    write(
        &root.join("research/receipts/xcii22-provenance-audit.json"),
        br#"{"tasks":[]}"#,
    );
    write(
        &root.join("research/receipts/t11_139_admission_lifecycle.md"),
        b"receipt fixture body\n",
    );
    let proofs = root.join(".bench/s2n-bignum/arm/proofs");
    write(&proofs.join("base.ml"), b"locked fixture semantics\n");
    lock_dir(&proofs);
    proofs
}

fn manifest_text() -> String {
    "===SEALED MANIFEST===\nmode=sealed\ntask=arm.demo.THM\narch=arm\nupstream_proof=/fixture/arm/proofs/demo.ml reachable=no read=no\n===END MANIFEST===\n".to_string()
}

#[test]
fn locked_not_consulted_happy_path_is_not_measured_and_null_overlap() {
    let root = temp_root("text-prov");
    let _proofs = text_provenance_fixture(&root);
    let manifest = manifest_text();
    let record = life::build_locked_not_consulted(
        &root,
        "arm.demo.THM",
        "arm",
        "generated:research/receipts/t11_139_admission_lifecycle.md",
        "research/axis-a/observations/arm__demo__THM/run/manifest.txt",
        &manifest,
        &[],
    )
    .expect("record builds");
    assert_eq!(record.get_str("status"), Some("locked_not_consulted"));
    assert_eq!(record.get_str("measurement"), Some("not_measured"));
    assert_eq!(record.get("overlap"), Some(&Json::Null));
    let encoded = life::json_pretty(&record).to_ascii_lowercase();
    assert!(!encoded.contains("zero overlap"));
    assert!(!encoded.contains("\"overlap\": 0"));
    assert!(!encoded.contains("\"overlap\":0"));
    // Deterministic identical build.
    let again = life::build_locked_not_consulted(
        &root,
        "arm.demo.THM",
        "arm",
        "generated:research/receipts/t11_139_admission_lifecycle.md",
        "research/axis-a/observations/arm__demo__THM/run/manifest.txt",
        &manifest,
        &[],
    )
    .unwrap();
    assert_eq!(record, again);
    let problems =
        life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, Some(&manifest));
    assert!(problems.is_empty(), "{problems:?}");
    // Validate through the on-disk manifest path (no override).
    write(
        &root.join("research/axis-a/observations/arm__demo__THM/run/manifest.txt"),
        manifest.as_bytes(),
    );
    let problems = life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, None);
    assert!(problems.is_empty(), "{problems:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn locked_not_consulted_fails_closed_on_every_access_failure() {
    let root = temp_root("text-prov-fail");
    let proofs = text_provenance_fixture(&root);
    let manifest = manifest_text();
    let record = life::build_locked_not_consulted(
        &root,
        "arm.demo.THM",
        "arm",
        "generated:research/receipts/t11_139_admission_lifecycle.md",
        "research/axis-a/observations/arm__demo__THM/run/manifest.txt",
        &manifest,
        &[],
    )
    .unwrap();
    // overlap 0 must be refused (never a numeric overlap)
    let mut tampered = record.clone();
    if let Some(map) = tampered.as_obj_mut() {
        map.insert("overlap".into(), Json::Int(0));
    }
    let problems = life::validate_locked_not_consulted(
        &root,
        "arm.demo.THM",
        "arm",
        &tampered,
        Some(&manifest),
    );
    assert!(
        problems.iter().any(|p| p.contains("overlap")),
        "{problems:?}"
    );
    // a measured token-LCS entry contradicts locked_not_consulted
    write(
        &root.join("research/receipts/xcii22-provenance-audit.json"),
        br#"{"tasks":[{"task":"arm.demo.THM","lcs_coverage":0.5}]}"#,
    );
    let problems =
        life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, Some(&manifest));
    assert!(
        problems
            .iter()
            .any(|p| p.contains("measured-token-lcs-entry-present")),
        "{problems:?}"
    );
    write(
        &root.join("research/receipts/xcii22-provenance-audit.json"),
        br#"{"tasks":[]}"#,
    );
    // proof-consultation log entry
    write(
        &root.join(life::PROOF_CONSULTATIONS_REL),
        b"{\"task\":\"arm.demo.THM\"}\n",
    );
    let problems =
        life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, Some(&manifest));
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with(life::TEXT_PROVENANCE_REFUSAL)
                && p.contains("proof-consultations-recorded")),
        "{problems:?}"
    );
    let error = life::build_locked_not_consulted(
        &root,
        "arm.demo.THM",
        "arm",
        "generated:research/receipts/t11_139_admission_lifecycle.md",
        "research/axis-a/observations/arm__demo__THM/run/manifest.txt",
        &manifest,
        &[],
    )
    .expect_err("consultation entry must refuse");
    assert!(error.starts_with(life::TEXT_PROVENANCE_REFUSAL), "{error}");
    write(&root.join(life::PROOF_CONSULTATIONS_REL), b"");
    // manifest must record reachable=no read=no
    let exposed = manifest.replace("reachable=no", "reachable=yes");
    let error = life::build_locked_not_consulted(
        &root,
        "arm.demo.THM",
        "arm",
        "generated:research/receipts/t11_139_admission_lifecycle.md",
        "research/axis-a/observations/arm__demo__THM/run/manifest.txt",
        &exposed,
        &[],
    )
    .expect_err("exposed upstream proof must refuse");
    assert!(error.starts_with(life::TEXT_PROVENANCE_REFUSAL), "{error}");
    // unlocked/readable tree
    unlock_dir(&proofs);
    let problems =
        life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, Some(&manifest));
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with(life::TEXT_PROVENANCE_REFUSAL)),
        "{problems:?}"
    );
    lock_dir(&proofs);
    // missing receipt / decision
    fs::remove_file(root.join("research/receipts/t11_139_admission_lifecycle.md")).unwrap();
    let problems =
        life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, Some(&manifest));
    assert!(
        problems
            .iter()
            .any(|p| p.contains("construction-receipt-unreadable")),
        "{problems:?}"
    );
    write(
        &root.join("research/receipts/t11_139_admission_lifecycle.md"),
        b"receipt fixture body\n",
    );
    fs::remove_file(root.join(life::DECISION_0042_REL)).unwrap();
    let problems =
        life::validate_locked_not_consulted(&root, "arm.demo.THM", "arm", &record, Some(&manifest));
    assert!(
        problems.iter().any(|p| p.contains("decision-unreadable")),
        "{problems:?}"
    );
    unlock_dir(&proofs);
    let _ = fs::remove_dir_all(&root);
}

fn copy_evaluator_fixture(root: &Path) {
    let source = repo_root().join(".bench/s2n-bignum-bench");
    let target = root.join(".bench/s2n-bignum-bench");
    fs::create_dir_all(&target).unwrap();
    for (name, _) in life::OFFICIAL_EVALUATOR_PINS {
        fs::copy(source.join(name), target.join(name)).unwrap();
    }
    write(
        &target.join("problems.json"),
        b"{\"arm.demo.THM\":{\"query\":\"demo\"}}\n",
    );
    write(
        &root.join(life::DECISION_0043_REL),
        b"decision 0043 fixture body\n",
    );
}

fn valid_receipt(root: &Path, task: &str, answer_sha: &str) -> Json {
    let evaluator_files: Vec<Json> = life::OFFICIAL_EVALUATOR_PINS
        .iter()
        .map(|(name, pin)| {
            Json::object([
                ("name", Json::Str((*name).to_string())),
                (
                    "path",
                    Json::Str(format!("{}/{}", life::OFFICIAL_EVALUATOR_DIR_REL, name)),
                ),
                ("sha256", Json::Str((*pin).to_string())),
            ])
        })
        .collect();
    let problem_rel = format!("{}/problems.json", life::OFFICIAL_EVALUATOR_DIR_REL);
    let problem_sha = sha_file(&root.join(&problem_rel));
    let decision_sha = sha_file(&root.join(life::DECISION_0043_REL));
    Json::object([
        ("schema", Json::Str(life::OFFICIAL_EVAL_SCHEMA.into())),
        ("task", Json::Str(task.into())),
        (
            "decision",
            Json::object([
                ("path", Json::Str(life::DECISION_0043_REL.into())),
                ("sha256", Json::Str(decision_sha)),
            ]),
        ),
        (
            "evaluator",
            Json::object([
                ("root", Json::Str(life::OFFICIAL_EVALUATOR_DIR_REL.into())),
                ("files", Json::array(evaluator_files)),
            ]),
        ),
        (
            "problem",
            Json::object([
                ("path", Json::Str(problem_rel)),
                ("sha256", Json::Str(problem_sha)),
                ("task", Json::Str(task.into())),
            ]),
        ),
        (
            "answer",
            Json::object([
                ("sha256", Json::Str(answer_sha.into())),
                ("bytes", Json::Int(10)),
            ]),
        ),
        (
            "command",
            Json::Str(
                "tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-demo 1 && tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-demo 1"
                    .into(),
            ),
        ),
        (
            "environment",
            Json::object([
                ("isolated", Json::Bool(true)),
                ("network", Json::Bool(false)),
                ("writes_to_repository", Json::Bool(false)),
                ("workdir", Json::Str(".bench/t11_139_official_eval/demo".into())),
            ]),
        ),
        ("rc", Json::Int(0)),
        ("stdout_sha256", Json::Str("a".repeat(64))),
        ("stderr_sha256", Json::Str(sha256::hex(b""))),
        ("verdict", Json::Str("OK".into())),
    ])
}

fn write_receipt(root: &Path, task: &str, receipt: &Json) {
    let slug = life::observation_slug(task);
    let path = root
        .join(life::OFFICIAL_EVAL_RECEIPTS_DIR_REL)
        .join(format!("{slug}.json"));
    write(&path, life::json_pretty(receipt).as_bytes());
}

#[test]
fn official_evaluator_receipt_validates_and_fails_closed_on_tamper() {
    let root = temp_root("eval-receipt");
    copy_evaluator_fixture(&root);
    let task = "arm.demo.THM";
    let answer_sha = "c".repeat(64);
    let good = valid_receipt(&root, task, &answer_sha);
    write_receipt(&root, task, &good);
    assert!(life::validate_official_evaluator_receipt(&root, task, &answer_sha).is_ok());

    // tampered evaluator digest in the receipt
    let mut bad = good.clone();
    if let Some(files) = bad
        .get_mut("evaluator")
        .and_then(|e| e.get_mut("files"))
        .and_then(Json::as_array_mut)
    {
        if let Some(map) = files[0].as_obj_mut() {
            map.insert("sha256".into(), Json::Str("0".repeat(64)));
        }
    }
    write_receipt(&root, task, &bad);
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.contains("evaluator-file-pin-mismatch"), "{error}");

    // tampered live evaluator file
    let live = root
        .join(life::OFFICIAL_EVALUATOR_DIR_REL)
        .join("assess_answer.py");
    let original = fs::read(&live).unwrap();
    write(&live, b"# tampered\n");
    write_receipt(&root, task, &good);
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.contains("evaluator-file-digest-mismatch"), "{error}");
    fs::write(&live, &original).unwrap();

    // missing field
    let mut missing = good.clone();
    if let Some(map) = missing.as_obj_mut() {
        map.remove("stdout_sha256");
    }
    write_receipt(&root, task, &missing);
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.contains("stdout-digest-missing"), "{error}");

    // not-OK verdict
    let mut failed = good.clone();
    if let Some(map) = failed.as_obj_mut() {
        map.insert("verdict".into(), Json::Str("FAIL".into()));
    }
    write_receipt(&root, task, &failed);
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.contains("verdict-not-ok"), "{error}");

    // non-zero rc
    let mut nonzero = good.clone();
    if let Some(map) = nonzero.as_obj_mut() {
        map.insert("rc".into(), Json::Int(1));
    }
    write_receipt(&root, task, &nonzero);
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.contains("rc-not-zero"), "{error}");

    // environment not isolated
    let mut unisolated = good.clone();
    if let Some(env) = unisolated.get_mut("environment").and_then(Json::as_obj_mut) {
        env.insert("isolated".into(), Json::Bool(false));
    }
    write_receipt(&root, task, &unisolated);
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.contains("environment-not-isolated"), "{error}");

    // answer digest mismatch
    let error =
        life::validate_official_evaluator_receipt(&root, task, &"e".repeat(64)).unwrap_err();
    assert!(error.contains("answer-sha256-mismatch"), "{error}");

    // missing receipt file
    fs::remove_file(
        root.join(life::OFFICIAL_EVAL_RECEIPTS_DIR_REL)
            .join(format!("{}.json", life::observation_slug(task))),
    )
    .unwrap();
    let error = life::validate_official_evaluator_receipt(&root, task, &answer_sha).unwrap_err();
    assert!(error.starts_with("missing:"), "{error}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn replay_append_is_append_only_deterministic_and_foundational() {
    let base = "{\n \"receipt\": \"fixture\",\n \"rows\": [\n  {\n   \"task\": \"arm.a.T\",\n   \"arch\": \"arm\",\n   \"status\": \"PASS\",\n   \"axiom_mask_ids\": [\n    1,\n    2,\n    3\n   ],\n   \"nhyps\": 0,\n   \"nfrees\": 0,\n   \"answer_sha256\": \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n  }\n ],\n \"other\": {\n  \"x\": 1\n }\n}\n";
    let new_row = Json::object([
        ("task", Json::Str("arm.b.T".into())),
        ("arch", Json::Str("arm".into())),
        ("status", Json::Str("PASS".into())),
        (
            "axiom_mask_ids",
            Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]),
        ),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("answer_sha256", Json::Str("b".repeat(64))),
    ]);
    let extension = Json::object([
        ("receipt", Json::Str("fixture".into())),
        ("tasks", Json::Int(1)),
        ("rows", Json::array([new_row.clone()])),
    ]);
    let first =
        life::append_replay_rows_and_extension(base, std::slice::from_ref(&new_row), &extension)
            .expect("append succeeds");
    let second =
        life::append_replay_rows_and_extension(base, std::slice::from_ref(&new_row), &extension)
            .expect("append is deterministic");
    assert_eq!(first, second);
    let parsed = json::parse_exact(first.as_bytes()).unwrap();
    let rows = parsed.get("rows").and_then(Json::as_array).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get_str("task"), Some("arm.a.T"));
    assert_eq!(rows[1].get_str("task"), Some("arm.b.T"));
    assert_eq!(parsed.get(life::REPLAY_EXTENSION_KEY), Some(&extension));
    assert_eq!(parsed.get("other").and_then(|o| o.get_i64("x")), Some(1));

    // duplicate task refuses
    let duplicate = Json::object([
        ("task", Json::Str("arm.a.T".into())),
        ("status", Json::Str("PASS".into())),
        (
            "axiom_mask_ids",
            Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]),
        ),
        ("nhyps", Json::Int(0)),
        ("nfrees", Json::Int(0)),
        ("answer_sha256", Json::Str("c".repeat(64))),
    ]);
    assert!(life::append_replay_rows_and_extension(
        base,
        std::slice::from_ref(&duplicate),
        &extension
    )
    .is_err());
    // non-foundational row refuses
    let mut bad = new_row.clone();
    if let Some(map) = bad.as_obj_mut() {
        map.insert("nhyps".into(), Json::Int(1));
    }
    assert!(
        life::append_replay_rows_and_extension(base, std::slice::from_ref(&bad), &extension)
            .is_err()
    );
    // empty append refuses
    assert!(life::append_replay_rows_and_extension(base, &[], &extension).is_err());
}

#[test]
fn replay_append_chooses_unique_extension_key_across_transactions() {
    let base = "{\n \"receipt\": \"fixture\",\n \"rows\": [\n  {\n   \"task\": \"arm.a.T\",\n   \"arch\": \"arm\",\n   \"status\": \"PASS\",\n   \"axiom_mask_ids\": [\n    1,\n    2,\n    3\n   ],\n   \"nhyps\": 0,\n   \"nfrees\": 0,\n   \"answer_sha256\": \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\n  }\n ],\n \"other\": {\n  \"x\": 1\n }\n}\n";
    let row = |task: &str, sha: &str| {
        Json::object([
            ("task", Json::Str(task.into())),
            ("arch", Json::Str("arm".into())),
            ("status", Json::Str("PASS".into())),
            (
                "axiom_mask_ids",
                Json::array([Json::Int(1), Json::Int(2), Json::Int(3)]),
            ),
            ("nhyps", Json::Int(0)),
            ("nfrees", Json::Int(0)),
            ("answer_sha256", Json::Str(sha.into())),
        ])
    };
    let row2 = row("arm.b.T", &"b".repeat(64));
    let row3 = row("arm.c.T", &"c".repeat(64));
    let row4 = row("arm.d.T", &"d".repeat(64));
    let extension1 = Json::object([
        ("receipt", Json::Str("fixture".into())),
        ("tasks", Json::Int(1)),
        ("rows", Json::array([row2.clone()])),
    ]);
    let extension2 = Json::object([
        ("receipt", Json::Str("fixture".into())),
        ("tasks", Json::Int(2)),
        ("rows", Json::array([row3.clone()])),
    ]);
    let extension3 = Json::object([
        ("receipt", Json::Str("fixture".into())),
        ("tasks", Json::Int(3)),
        ("rows", Json::array([row4.clone()])),
    ]);

    let first =
        life::append_replay_rows_and_extension(base, std::slice::from_ref(&row2), &extension1)
            .expect("first append succeeds");
    let second =
        life::append_replay_rows_and_extension(&first, std::slice::from_ref(&row3), &extension2)
            .expect("second append succeeds");
    let third =
        life::append_replay_rows_and_extension(&second, std::slice::from_ref(&row4), &extension3)
            .expect("third append succeeds");

    let parsed_first =
        json::parse_exact(first.as_bytes()).expect("first parses without duplicates");
    assert_eq!(parsed_first.get("t11_139_extension"), Some(&extension1));
    assert_eq!(parsed_first.get("t11_139_extension_2"), None);

    let parsed_second =
        json::parse_exact(second.as_bytes()).expect("second parses without duplicates");
    assert_eq!(parsed_second.get("t11_139_extension"), Some(&extension1));
    assert_eq!(parsed_second.get("t11_139_extension_2"), Some(&extension2));
    assert_eq!(parsed_second.get("t11_139_extension_3"), None);

    let parsed_third =
        json::parse_exact(third.as_bytes()).expect("third parses without duplicates");
    assert_eq!(parsed_third.get("t11_139_extension"), Some(&extension1));
    assert_eq!(parsed_third.get("t11_139_extension_2"), Some(&extension2));
    assert_eq!(parsed_third.get("t11_139_extension_3"), Some(&extension3));
    assert_eq!(
        parsed_third.get("receipt"),
        Some(&Json::Str("fixture".into()))
    );
    assert_eq!(
        parsed_third.get("other").and_then(|o| o.get_i64("x")),
        Some(1)
    );
    let rows = parsed_third.get("rows").and_then(Json::as_array).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].get_str("task"), Some("arm.a.T"));
    assert_eq!(rows[1].get_str("task"), Some("arm.b.T"));
    assert_eq!(rows[2].get_str("task"), Some("arm.c.T"));
    assert_eq!(rows[3].get_str("task"), Some("arm.d.T"));
    assert_eq!(&rows[1], &row2);
    assert_eq!(&rows[2], &row3);
    assert_eq!(&rows[3], &row4);
}

#[test]
fn construction_record_is_deterministic_and_valid() {
    let root = repo_root();
    let task = "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT";
    let object_rel = ".bench/s2n-bignum/arm/p256/bignum_montsqr_p256_alt.o";
    let object_sha = sha_file(&root.join(object_rel));
    let statement_sha = "b".repeat(64);
    let expected_sha = "c".repeat(64);
    let answer_sha = "d".repeat(64);
    let inputs = life::ConstructionInputs {
        task,
        arch: "arm",
        theorem: "BIGNUM_AMONTSQR_P256_ALT_CORRECT",
        object_rel,
        object_sha: &object_sha,
        statement_source: ".bench/problems.json#arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.query",
        statement_file_sha: &statement_sha,
        expected_conclusion_sha: &expected_sha,
        answer_sha: &answer_sha,
        answer_bytes: 10,
        solver_label: "solver-free",
        receipt_rel: admit_candidates::CONSTRUCTION_RECEIPT_REL,
    };
    let first = life::build_construction_record(&root, &inputs).expect("record builds");
    let second = life::build_construction_record(&root, &inputs).expect("deterministic build");
    assert_eq!(first, second);
    let record_path = root
        .join("research/axis-a/construction-records")
        .join(format!("{task}.construction.json"));
    let problems = life::validate_construction_record(&root, &first, &record_path);
    assert!(problems.is_empty(), "{problems:?}");
    let bad_sha = "e".repeat(64);
    let bad = life::ConstructionInputs {
        object_sha: &bad_sha,
        ..inputs
    };
    assert!(life::build_construction_record(&root, &bad).is_err());
}

#[test]
fn audit_document_regeneration_preserves_prior_tasks() {
    let root = repo_root();
    let replay =
        fs::read_to_string(root.join("research/receipts/xcii25-dependency-closed-replay.json"))
            .unwrap();
    let coverage = fs::read_to_string(root.join("research/axis-a/coverage.csv")).unwrap();
    let (doc, first) = life::build_audit_document(&root, &replay, &coverage).expect("audit builds");
    let (_doc2, second) =
        life::build_audit_document(&root, &replay, &coverage).expect("deterministic");
    assert_eq!(first, second);
    let tasks = doc.get("tasks").and_then(Json::as_array).unwrap();
    assert_eq!(tasks.len(), 293);
    assert!(doc
        .get("missing")
        .and_then(Json::as_array)
        .unwrap()
        .is_empty());
}

#[test]
fn missing_records_never_pass_silently() {
    let dir = temp_root("missing");
    let problem = life::validate_locked_not_consulted(
        &dir,
        "arm.x.THM",
        "arm",
        &Json::object(Vec::<(String, Json)>::new()),
        None,
    );
    assert!(problem
        .iter()
        .any(|p| p.starts_with(life::TEXT_PROVENANCE_REFUSAL)));
    let error =
        life::validate_official_evaluator_receipt(&dir, "arm.x.THM", &"a".repeat(64)).unwrap_err();
    assert!(error.starts_with("missing:"), "{error}");
    // The established admission checker reports every missing component.
    fs::create_dir_all(dir.join("research/axis-a")).unwrap();
    fs::create_dir_all(dir.join("research/receipts")).unwrap();
    write(
        &dir.join("research/receipts/xcii329-accepted-identity-audit.json"),
        br#"{"tasks":[]}"#,
    );
    write(
        &dir.join("research/receipts/xcii25-dependency-closed-replay.json"),
        br#"{"rows":[]}"#,
    );
    let problems = admit_candidates::existing_admission_requirements(
        &dir,
        "arm.x.THM",
        "arm",
        "x",
        "THM",
        &"a".repeat(64),
    );
    let joined = problems.join("\n");
    for needle in [
        "audit-identity-row-missing",
        "dependency-closed-replay-row-missing",
        "current-emission-row-missing",
        "construction-record-missing",
        "evidence-dimensions-row-missing",
        "evidence-keys-row-missing",
        "bound-observation-missing",
        "official-evaluator-ok-verdict-missing",
    ] {
        assert!(joined.contains(needle), "missing {needle} in {joined}");
    }
    let _ = fs::remove_dir_all(&dir);
}
