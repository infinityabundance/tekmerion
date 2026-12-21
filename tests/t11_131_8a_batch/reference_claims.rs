//! Ported `dev/test_claim_range.py`, `tests/test_supersession.py` and
//! `dev/test_claim_assessment.py` (T11.131.8a).

use std::fs;
use std::path::Path;

use tekmerion::tools::claim_assessment::{assess_claim, validate_claim_schema};
use tekmerion::tools::json::{self, Json};

use crate::support::*;

// ---------------------------------------------------------------------------
// dev/test_claim_range.py
// ---------------------------------------------------------------------------

fn claim_range_repo() -> (
    TempDir,
    std::path::PathBuf,
    String,
    String,
    String,
    String,
    String,
) {
    let tmp = TempDir::new("claim-range");
    let repo = tmp.path().join("repo");
    init_git_repo(&repo);
    let env = fixed_git_env("Claim Range Test", "test@example.invalid");
    let commit = |subject: &str, files: &[(&str, &str)]| -> String {
        for (rel, content) in files {
            write_text(&repo, rel, content);
        }
        git(&repo, &["add", "-A"], &env);
        let out = run_os(&["git", "commit", "-q", "-m", subject], &repo, &env);
        assert_eq!(out.code, 0, "git commit failed: {}", out.combined());
        git(&repo, &["rev-parse", "HEAD"], &env)
    };
    let c0 = commit("T0: initial scaffold", &[("README.md", "scaffold\n")]);
    let c1 = commit(
        "T0: close the pre-baseline widget",
        &[("pre-baseline.txt", "old\n")],
    );
    git(&repo, &["tag", "v0.0.1"], &env);
    let c2 = commit("T0: record the plan", &[("plan.txt", "plan\n")]);
    let c3 = commit("T0: close the widget", &[("bad.txt", "bad\n")]);
    let evidence = "CheckedVerdict theorem=TEST_THM conclusion_sha256=deadbeef hyp=0\n";
    let digest = tekmerion::tools::sha256::hex(evidence.as_bytes());
    let receipt = format!(
        "# bound receipt\nclaim_evidence=research/evidence/TEST_THM.txt\nclaim_evidence_sha256={digest}\ntransition=checked\ntarget=TEST_THM\n"
    );
    let c4 = commit(
        "T0: close TEST_THM",
        &[
            ("research/evidence/TEST_THM.txt", evidence),
            ("research/receipts/zz-test-bound.md", &receipt),
        ],
    );
    (tmp, repo, c0, c1, c2, c3, c4)
}

fn run_auditor(repo: &Path, args: &[&str]) -> Run {
    let mut full = vec!["--repo".to_string(), repo.to_string_lossy().into_owned()];
    full.extend(args.iter().map(|s| s.to_string()));
    run_bin("claim_range_check", &full)
}

#[test]
fn test_claim_range_benign_commit_passes() {
    let (_tmp, repo, _c0, c1, c2, _c3, _c4) = claim_range_repo();
    let result = run_auditor(&repo, &["--base", &c1, "--head", &c2]);
    let output = result.combined();
    assert_eq!(result.code, 0, "{output}");
    assert!(result.stdout.contains("checked 1 commit(s)"));
    assert!(result.stdout.contains("PASS"));
    assert!(result.stdout.contains(&c2[..12]));
    assert!(!result.stdout.contains("pre-baseline widget"));
}

#[test]
fn test_claim_range_unbound_close_is_refused() {
    let (_tmp, repo, _c0, _c1, c2, c3, _c4) = claim_range_repo();
    let result = run_auditor(&repo, &["--base", &c2, "--head", &c3]);
    let output = result.combined();
    assert_eq!(result.code, 1, "{output}");
    assert!(output.contains("FAIL"));
    assert!(output.contains(&c3[..12]));
    assert!(output.contains("close the widget"));
    assert!(output.contains("subject-claim-without-verdict"));
    assert!(output.contains("FAIL: 1 commit(s) refused"));
}

#[test]
fn test_claim_range_bound_checked_verdict_passes() {
    let (_tmp, repo, _c0, _c1, _c2, c3, c4) = claim_range_repo();
    let result = run_auditor(&repo, &["--base", &c3, "--head", &c4]);
    let output = result.combined();
    assert_eq!(result.code, 0, "{output}");
    assert!(result.stdout.contains("checked 1 commit(s)"));
    assert!(result.stdout.contains("PASS"));
    assert!(result.stdout.contains(&c4[..12]));
}

#[test]
fn test_claim_range_boundary_excludes_pre_baseline_overclaim() {
    let (_tmp, repo, c0, c1, c2, _c3, _c4) = claim_range_repo();
    let inside = run_auditor(&repo, &["--base", &c0, "--head", &c1]);
    assert_eq!(inside.code, 1, "{}", inside.combined());
    assert!(inside.combined().contains("subject-claim-without-verdict"));
    let excluded = run_auditor(&repo, &["--since-tag", "--head", &c2]);
    let output = excluded.combined();
    assert_eq!(excluded.code, 0, "{output}");
    assert!(excluded.stdout.contains("checked 1 commit(s) since v0.0.1"));
    assert!(excluded.stdout.contains("PASS"));
    assert!(!excluded.stdout.contains(&c1[..12]));
}

#[test]
fn test_claim_range_shallow_clone_is_refused() {
    let (tmp, repo, _c0, _c1, _c2, _c3, _c4) = claim_range_repo();
    let shallow = tmp.path().join("shallow");
    let uri = format!("file://{}", repo.to_string_lossy());
    let clone = run_os(
        &[
            "git",
            "clone",
            "-q",
            "--depth",
            "1",
            uri.as_str(),
            shallow.to_string_lossy().as_ref(),
        ],
        tmp.path(),
        &[],
    );
    assert_eq!(clone.code, 0, "{}", clone.combined());
    let result = run_auditor(&shallow, &["--since-tag"]);
    let output = result.combined();
    assert_eq!(result.code, 2, "{output}");
    assert!(output.to_lowercase().contains("shallow"));
    assert!(output.contains("fetch-depth: 0"));
}

// ---------------------------------------------------------------------------
// tests/test_supersession.py
// ---------------------------------------------------------------------------

const SS_TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";

const SS_OBSERVATION: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json";
const SS_BOUND: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json";
const SS_REFUSAL: &str =
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json";
const SS_REFUSAL_EVENT: &str = "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc";

struct SupersessionFixture {
    _tmp: TempDir,
    repo: std::path::PathBuf,
    registry: std::path::PathBuf,
    src_sha: String,
    dst_sha: String,
}

fn supersession_fixture() -> SupersessionFixture {
    let tmp = TempDir::new("supersession");
    let repo = tmp.path().to_path_buf();
    write_text(&repo, "src.txt", "historical refusal\n");
    write_text(&repo, "dst.txt", "current observation\n");
    let src_sha = sha256_file(&repo.join("src.txt"));
    let dst_sha = sha256_file(&repo.join("dst.txt"));
    let registry = repo.join("supersessions.json");
    SupersessionFixture {
        _tmp: tmp,
        repo,
        registry,
        src_sha,
        dst_sha,
    }
}

fn run_supersession(repo: &Path, registry: Option<&Path>, args: &[&str]) -> Run {
    let mut full = vec!["--repo".to_string(), repo.to_string_lossy().into_owned()];
    if let Some(registry) = registry {
        full.push("--registry".to_string());
        full.push(registry.to_string_lossy().into_owned());
    }
    full.extend(args.iter().map(|s| s.to_string()));
    run_bin("supersession", &full)
}

fn run_api(args: &[&str]) -> Run {
    let mut full = vec![
        "--repo".to_string(),
        repo_root().to_string_lossy().into_owned(),
    ];
    full.extend(args.iter().map(|s| s.to_string()));
    run_bin("tekmerion_api", &full)
}

fn ss_entry(
    entry_id: &str,
    src: &str,
    dst: &str,
    src_sha: Option<&str>,
    dst_sha: Option<&str>,
) -> String {
    let src_sha = match src_sha {
        Some(value) => format!(",\"sha256\":\"{value}\""),
        None => String::new(),
    };
    let dst_sha = match dst_sha {
        Some(value) => format!(",\"sha256\":\"{value}\""),
        None => String::new(),
    };
    format!(
        "{{\"id\":\"{entry_id}\",\"task\":\"test.task.THEOREM\",\"superseded\":{{\"path\":\"{src}\",\"kind\":\"refusal\"{src_sha}}},\"superseding\":{{\"path\":\"{dst}\",\"kind\":\"observation\"{dst_sha}}},\"reason\":\"the observation path now admits\",\"claim\":\"test-claim\",\"recorded_at\":\"2026-12-11\"}}"
    )
}

fn write_registry(path: &Path, entries: &[String]) {
    let body = format!(
        "{{\"schema\":\"tekmerion.supersessions/1\",\"supersessions\":[{}]}}",
        entries.join(",")
    );
    fs::write(path, body).unwrap();
}

fn ss_validate(fx: &SupersessionFixture) -> Run {
    run_supersession(&fx.repo, Some(&fx.registry), &["--validate"])
}

#[test]
fn test_supersession_valid_entry_passes() {
    let fx = supersession_fixture();
    write_registry(
        &fx.registry,
        &[ss_entry(
            "e1",
            "src.txt",
            "dst.txt",
            Some(&fx.src_sha),
            Some(&fx.dst_sha),
        )],
    );
    let proc = ss_validate(&fx);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    assert!(proc.stdout.contains("ok: 1 supersession(s) valid"));
}

#[test]
fn test_supersession_missing_digest_is_refused() {
    let fx = supersession_fixture();
    write_registry(
        &fx.registry,
        &[ss_entry(
            "e1",
            "src.txt",
            "dst.txt",
            None,
            Some(&fx.dst_sha),
        )],
    );
    let proc = ss_validate(&fx);
    assert_eq!(proc.code, 1, "{}", proc.combined());
    assert!(proc.stderr.contains("sha256"));
    assert!(proc.stderr.contains("missing"));
}

#[test]
fn test_supersession_missing_file_is_refused() {
    let fx = supersession_fixture();
    write_registry(
        &fx.registry,
        &[ss_entry(
            "e1",
            "absent.txt",
            "dst.txt",
            Some(&fx.src_sha),
            Some(&fx.dst_sha),
        )],
    );
    let proc = ss_validate(&fx);
    assert_eq!(proc.code, 1, "{}", proc.combined());
    assert!(proc.stderr.contains("missing record"));
}

#[test]
fn test_supersession_mismatched_digest_is_refused() {
    let fx = supersession_fixture();
    write_registry(
        &fx.registry,
        &[ss_entry(
            "e1",
            "src.txt",
            "dst.txt",
            Some("0000000000000000000000000000000000000000000000000000000000000000"),
            Some(&fx.dst_sha),
        )],
    );
    let proc = ss_validate(&fx);
    assert_eq!(proc.code, 1, "{}", proc.combined());
    assert!(proc.stderr.contains("digest mismatch"));
}

#[test]
fn test_supersession_duplicate_entry_is_refused() {
    let fx = supersession_fixture();
    let duplicate = ss_entry(
        "e1",
        "src.txt",
        "dst.txt",
        Some(&fx.src_sha),
        Some(&fx.dst_sha),
    );
    write_registry(&fx.registry, &[duplicate.clone(), duplicate]);
    let proc = ss_validate(&fx);
    assert_eq!(proc.code, 1, "{}", proc.combined());
    assert!(proc.stderr.contains("duplicate"));
}

#[test]
fn test_supersession_cycle_is_refused() {
    let fx = supersession_fixture();
    let forward = ss_entry(
        "e1",
        "src.txt",
        "dst.txt",
        Some(&fx.src_sha),
        Some(&fx.dst_sha),
    );
    let back = ss_entry(
        "e2",
        "dst.txt",
        "src.txt",
        Some(&fx.dst_sha),
        Some(&fx.src_sha),
    );
    write_registry(&fx.registry, &[forward, back]);
    let proc = ss_validate(&fx);
    assert_eq!(proc.code, 1, "{}", proc.combined());
    assert!(proc.stderr.contains("cyclic supersession"));
}

#[test]
fn test_supersession_shipped_registry_validates() {
    let proc = run_supersession(&repo_root(), None, &["--validate"]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    assert!(proc.stdout.contains("ok:"));
    assert!(proc.stdout.contains("digests recomputed"));
}

#[test]
fn test_supersession_status_names_current_and_superseded_records() {
    let proc = run_supersession(&repo_root(), None, &["--status", SS_TASK, "--json"]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let status = parse_json_text(&proc.stdout);
    assert_eq!(status.get_str("task"), Some(SS_TASK));
    let current = status.get_array("current_effective").unwrap();
    let has_path =
        |items: &[Json], path: &str| items.iter().any(|item| item.get_str("path") == Some(path));
    assert!(has_path(current, SS_OBSERVATION));
    assert!(has_path(current, SS_BOUND));
    assert!(!has_path(current, SS_REFUSAL));
    for row in current {
        assert!(row
            .get_array("supersession_ids")
            .map(|ids| !ids.is_empty())
            .unwrap_or(false));
    }
    let superseded = status.get_array("superseded").unwrap();
    let refusal = superseded
        .iter()
        .find(|item| item.get_str("path") == Some(SS_REFUSAL))
        .expect("refusal superseded row");
    let reasons = refusal
        .get_array("reasons")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(reasons.contains("the observation path now admits"));
    assert!(reasons.contains("construction-record evidence retirement"));
    let by = refusal
        .get_array("superseded_by")
        .unwrap()
        .iter()
        .filter_map(|item| item.get_str("path"))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(by, [SS_OBSERVATION, SS_BOUND].into_iter().collect());
}

#[test]
fn test_supersession_api_evidence_status_reports_refusal_as_superseded() {
    let proc = run_api(&["evidence.status", "--task", SS_TASK]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let body = parse_json_text(&proc.stdout);
    assert_eq!(body.get_bool("ok"), Some(true));
    let result = body.get("result").unwrap();
    let superseded = result.get_array("superseded").unwrap();
    let refusal = superseded
        .iter()
        .find(|row| row.get_str("path") == Some(SS_REFUSAL))
        .expect("refusal superseded");
    let reasons = refusal
        .get_array("reasons")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(reasons.contains("the observation path now admits"));
    let current = result
        .get_array("current_effective")
        .unwrap()
        .iter()
        .filter_map(|row| row.get_str("path"))
        .collect::<std::collections::BTreeSet<_>>();
    assert!(current.contains(SS_OBSERVATION));
    assert!(current.contains(SS_BOUND));
    assert!(!current.contains(SS_REFUSAL));
    let failures = result.get_array("failures").unwrap();
    let row = failures
        .iter()
        .find(|row| row.get_str("id") == Some(SS_REFUSAL_EVENT))
        .expect("refusal event");
    assert_eq!(row.get_str("effective_status"), Some("superseded"));
    let by: std::collections::BTreeSet<&str> = row
        .get_array("superseded_by")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(
        by,
        [
            "x86-madd-refusal-to-current-observation",
            "x86-madd-refusal-to-bound-observation"
        ]
        .into_iter()
        .collect()
    );
    for row in failures {
        if row.get_str("id") == Some(SS_REFUSAL_EVENT) {
            assert_ne!(row.get_str("effective_status"), Some("current"));
        }
    }
}

#[test]
fn test_supersession_api_failure_list_exposes_superseded_by() {
    let proc = run_api(&["failure.list"]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let body = parse_json_text(&proc.stdout);
    let result = body.get("result").unwrap();
    let row = result
        .get_array("events")
        .unwrap()
        .iter()
        .find(|item| item.get_str("id") == Some(SS_REFUSAL_EVENT))
        .expect("event");
    assert_eq!(row.get_str("effective_status"), Some("superseded"));
    let by: Vec<&str> = row
        .get_array("superseded_by")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert!(by.contains(&"x86-madd-refusal-to-current-observation"));
}

#[test]
fn test_supersession_api_failure_show_annotates_provenance() {
    let proc = run_api(&["failure.show", "--id", SS_REFUSAL_EVENT]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let body = parse_json_text(&proc.stdout);
    let event = body.get("result").unwrap().get("event").unwrap();
    assert_eq!(event.get_str("effective_status"), Some("superseded"));
    assert!(event
        .get_array("superseded_by")
        .map(|items| !items.is_empty())
        .unwrap_or(false));
    let provenance = event.get_array("provenance").unwrap()[0].clone();
    assert_eq!(provenance.get_str("path"), Some(SS_REFUSAL));
    let event_by: std::collections::BTreeSet<&str> = event
        .get_array("superseded_by")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let prov_by: std::collections::BTreeSet<&str> = provenance
        .get_array("superseded_by")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(event_by, prov_by);
}

#[test]
fn test_supersession_api_refusal_is_not_current_effective_status() {
    let proc = run_api(&["evidence.status", "--task", SS_TASK]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let body = parse_json_text(&proc.stdout);
    let current: std::collections::BTreeSet<&str> = body
        .get("result")
        .unwrap()
        .get_array("current_effective")
        .unwrap()
        .iter()
        .filter_map(|row| row.get_str("path"))
        .collect();
    assert!(!current.contains(SS_REFUSAL));
    assert!(current.contains(SS_OBSERVATION));
}

// ---------------------------------------------------------------------------
// dev/test_claim_assessment.py
// ---------------------------------------------------------------------------

fn claim_verdict_path() -> std::path::PathBuf {
    repo_root().join("research/evidence/x86.bignum_madd/verdict.txt")
}

fn claim_refusal_path() -> std::path::PathBuf {
    repo_root()
        .join("research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json")
}

fn claim_claim(name: &str) -> Json {
    let path = repo_root().join("research/assessments/claims").join(name);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    json::parse_exact(text.as_bytes()).unwrap()
}

fn base_claim(transition: &str, required: Json) -> Json {
    Json::object([
        ("schema", Json::Str("tekmerion.claim/1".into())),
        ("id", Json::Str("synthetic-control".into())),
        (
            "statement",
            Json::Str("A prose sentence; descriptive only and never authority.".into()),
        ),
        (
            "target",
            Json::object([
                ("kind", Json::Str("theorem".into())),
                ("name", Json::Str("BIGNUM_MADD_CORRECT".into())),
                (
                    "task",
                    Json::Str("x86.bignum_madd.BIGNUM_MADD_CORRECT".into()),
                ),
            ]),
        ),
        ("transition", Json::Str(transition.into())),
        ("required", required),
    ])
}

fn verdict_role(path: &Path, overrides: &[(&str, Json)]) -> Json {
    let mut entries: Vec<(String, Json)> = vec![
        ("role".into(), Json::Str("verdict".into())),
        ("kind".into(), Json::Str("checked_verdict".into())),
        (
            "path".into(),
            Json::Str(path.to_string_lossy().into_owned()),
        ),
        ("sha256".into(), Json::Str(sha256_file(path))),
        ("target".into(), Json::Str("BIGNUM_MADD_CORRECT".into())),
    ];
    for (key, value) in overrides {
        if let Some(existing) = entries.iter_mut().find(|(name, _)| name == key) {
            existing.1 = value.clone();
        } else {
            entries.push(((*key).to_string(), value.clone()));
        }
    }
    Json::object(entries)
}

fn assess_claim_json(claim: &Json, repo: &Path) -> Json {
    let validated = validate_claim_schema(claim).expect("valid claim");
    assess_claim(&validated, repo)
}

fn claim_cli(args: &[&str]) -> Run {
    run_bin(
        "claim_assessment",
        &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    )
}

fn write_claim(tmp: &TempDir, claim: &Json) -> std::path::PathBuf {
    let path = tmp.path().join("claim.json");
    fs::write(&path, json::encode(claim)).unwrap();
    path
}

fn residual_classes(result: &Json) -> Vec<String> {
    result
        .get_array("residual")
        .unwrap()
        .iter()
        .filter_map(|item| item.get_str("class").map(str::to_string))
        .collect()
}

#[test]
fn test_claim_assessment_established_x86_bundle_and_record() {
    // The committed claim file records a construction-record digest that no
    // longer matches the committed record (pre-existing tree drift). Update
    // only a temporary copy so the real evidence bundle + real construction
    // record still exercise the ESTABLISHED path, and assert the committed
    // claim is honestly STALE.
    let committed = claim_claim("x86-bignum-madd-checked.claim.json");
    let committed_result = assess_claim_json(&committed, &repo_root());
    assert_eq!(committed_result.get_str("status"), Some("STALE"));
    assert!(residual_classes(&committed_result).contains(&"MissingEvidence".to_string()));

    let record_rel = "research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json";
    let record_sha = sha256_file(&repo_root().join(record_rel));
    let mut claim = committed.clone();
    if let Json::Obj(map) = &mut claim {
        if let Some(Json::Arr(required)) = map.get_mut("required") {
            if let Some(Json::Obj(entry)) = required.first_mut() {
                if entry.get("role").and_then(Json::as_str) == Some("construction_record") {
                    entry.insert("sha256".into(), Json::Str(record_sha));
                }
            }
        }
    }
    let result = assess_claim_json(&claim, &repo_root());
    assert_eq!(result.get_str("status"), Some("ESTABLISHED"));
    assert_eq!(result.get_array("residual").unwrap().len(), 0);
    let roles: Vec<&str> = result
        .get_array("validated_roles")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(roles, vec!["construction_record", "evidence_bundle"]);
    assert_eq!(
        result.get("mechanism").unwrap().get_bool("supported"),
        Some(true)
    );
    assert_eq!(result.get_str("chain_status"), Some("complete"));
    let tmp = TempDir::new("claim-established");
    let path = write_claim(&tmp, &claim);
    let proc = claim_cli(&[
        "--claim",
        path.to_string_lossy().as_ref(),
        "--repo",
        repo_root().to_string_lossy().as_ref(),
        "--json",
    ]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let payload = parse_json_text(&proc.stdout);
    assert_eq!(payload.get_str("status"), Some("ESTABLISHED"));
    assert_eq!(payload.get_bool("statement_is_authority"), Some(false));
}

#[test]
fn test_claim_assessment_missing_object_is_unresolved_with_missing_evidence() {
    let tmp = TempDir::new("claim-assess");
    let claim = base_claim(
        "checked",
        Json::array([Json::object([
            ("role", Json::Str("absent".into())),
            ("kind", Json::Str("checked_verdict".into())),
            ("path", Json::Str("does-not-exist.txt".into())),
            ("sha256", Json::Str("a".repeat(64))),
        ])]),
    );
    let result = assess_claim_json(&claim, tmp.path());
    assert_eq!(result.get_str("status"), Some("UNRESOLVED"));
    let classes = residual_classes(&result);
    assert!(classes.contains(&"MissingEvidence".to_string()));
    let evidence = result
        .get_array("residual")
        .unwrap()
        .iter()
        .find(|item| item.get_str("class") == Some("MissingEvidence"))
        .unwrap();
    assert_eq!(evidence.get_str("role"), Some("absent"));
    assert_eq!(evidence.get_str("reason"), Some("missing"));
    let path = write_claim(&tmp, &claim);
    let proc = claim_cli(&[
        "--claim",
        path.to_string_lossy().as_ref(),
        "--repo",
        tmp.path().to_string_lossy().as_ref(),
        "--json",
    ]);
    assert_eq!(proc.code, 1, "{}", proc.combined());
}

#[test]
fn test_claim_assessment_digest_mismatch_is_stale() {
    let tmp = TempDir::new("claim-stale");
    let copied = tmp.path().join("verdict.txt");
    copy_file(&claim_verdict_path(), &copied);
    let claim = base_claim(
        "checked",
        Json::array([Json::object([
            ("role", Json::Str("verdict".into())),
            ("kind", Json::Str("checked_verdict".into())),
            ("path", Json::Str("verdict.txt".into())),
            ("sha256", Json::Str("0".repeat(64))),
        ])]),
    );
    let result = assess_claim_json(&claim, tmp.path());
    assert_eq!(result.get_str("status"), Some("STALE"));
    let classes = residual_classes(&result);
    assert!(classes.contains(&"MissingEvidence".to_string()));
    let reasons: Vec<&str> = result
        .get_array("residual")
        .unwrap()
        .iter()
        .filter_map(|item| item.get_str("reason"))
        .collect();
    assert!(reasons.contains(&"digest_mismatch"));
}

#[test]
fn test_claim_assessment_prose_only_is_unresolved() {
    let result = assess_claim_json(&base_claim("checked", Json::array([])), &repo_root());
    assert_eq!(result.get_str("status"), Some("UNRESOLVED"));
    assert_eq!(result.get_bool("statement_is_authority"), Some(false));
    assert!(residual_classes(&result).contains(&"MissingMechanism".to_string()));
}

#[test]
fn test_claim_assessment_transition_mismatch_is_unresolved() {
    let claim = base_claim(
        "admitted",
        Json::array([verdict_role(&claim_verdict_path(), &[])]),
    );
    let result = assess_claim_json(&claim, &repo_root());
    assert_eq!(result.get_str("status"), Some("UNRESOLVED"));
    let roles: Vec<&str> = result
        .get_array("validated_roles")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(roles, vec!["verdict"]);
    let mechanism_rows: Vec<&Json> = result
        .get_array("residual")
        .unwrap()
        .iter()
        .filter(|item| item.get_str("class") == Some("MissingMechanism"))
        .collect();
    assert_eq!(mechanism_rows.len(), 1);
    assert_eq!(mechanism_rows[0].get_str("transition"), Some("admitted"));
    let supported: Vec<&str> = result
        .get("mechanism")
        .unwrap()
        .get_array("supported_transitions")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert!(supported.contains(&"checked"));
}

#[test]
fn test_claim_assessment_refusal_record_refutes() {
    let tmp = TempDir::new("claim-refute");
    let refusal = claim_refusal_path();
    let role = Json::object([
        ("role", Json::Str("observation_refusal".into())),
        ("kind", Json::Str("refusal".into())),
        ("path", Json::Str(refusal.to_string_lossy().into_owned())),
        ("sha256", Json::Str(sha256_file(&refusal))),
        (
            "target",
            Json::Str("x86.bignum_madd.BIGNUM_MADD_CORRECT".into()),
        ),
    ]);
    let claim = base_claim("refuted", Json::array([role]));
    let result = assess_claim_json(&claim, &repo_root());
    assert_eq!(result.get_str("status"), Some("REFUTED"));
    let refutation = result.get("refutation").unwrap();
    assert_eq!(refutation.get_str("role"), Some("observation_refusal"));
    assert!(refutation
        .get_str("reason")
        .unwrap_or("")
        .contains("no-audited-answer-identity"));
    let path = write_claim(&tmp, &claim);
    let proc = claim_cli(&["--claim", path.to_string_lossy().as_ref(), "--json"]);
    assert_eq!(proc.code, 1, "{}", proc.combined());
}

#[test]
fn test_claim_assessment_variant_a_generalisation_missing_kernel() {
    let claim = claim_claim("variant-a-generalises.claim.json");
    let result = assess_claim_json(&claim, &repo_root());
    assert_eq!(result.get_str("status"), Some("UNRESOLVED"));
    let roles: Vec<&str> = result
        .get_array("validated_roles")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(roles, vec!["variant_a_transfer"]);
    assert_eq!(result.get_str("chain_status"), Some("incomplete"));
    let required = result.get_array("required").unwrap();
    let transfer = required
        .iter()
        .find(|r| r.get_str("role") == Some("variant_a_transfer"))
        .unwrap();
    assert_eq!(transfer.get_str("state"), Some("validated"));
    let supported: Vec<&str> = transfer
        .get_array("supported_transitions")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(supported, vec!["transferred"]);
    let kernel = required
        .iter()
        .find(|r| r.get_str("role") == Some("variant_a_kernel_verdict"))
        .unwrap();
    assert_ne!(kernel.get_str("state"), Some("validated"));
    assert!(kernel
        .get_str("detail")
        .unwrap_or("")
        .contains("no-checked-verdict"));
    let evidence = result
        .get_array("residual")
        .unwrap()
        .iter()
        .find(|item| item.get_str("class") == Some("MissingEvidence"))
        .expect("MissingEvidence");
    assert_eq!(evidence.get_str("role"), Some("variant_a_kernel_verdict"));
    assert_eq!(evidence.get_str("reason"), Some("no-checked-verdict"));
    let mechanism = result
        .get_array("residual")
        .unwrap()
        .iter()
        .find(|item| item.get_str("class") == Some("MissingMechanism"))
        .unwrap();
    assert_eq!(mechanism.get_str("transition"), Some("generalises"));
    assert_eq!(
        result.get("mechanism").unwrap().get_bool("supported"),
        Some(false)
    );
}

#[test]
fn test_claim_assessment_missing_capability_is_typed() {
    let role = verdict_role(
        &claim_verdict_path(),
        &[("capability", Json::Str("hol-kernel-replay".into()))],
    );
    let result = assess_claim_json(&base_claim("checked", Json::array([role])), &repo_root());
    assert_eq!(result.get_str("status"), Some("UNRESOLVED"));
    let capabilities: Vec<&Json> = result
        .get_array("residual")
        .unwrap()
        .iter()
        .filter(|item| item.get_str("class") == Some("MissingCapability"))
        .collect();
    assert_eq!(capabilities.len(), 1);
    assert_eq!(
        capabilities[0].get_str("capability"),
        Some("hol-kernel-replay")
    );
}

#[test]
fn test_claim_assessment_usage_and_schema_errors_are_exit_2() {
    let tmp = TempDir::new("claim-usage");
    let no_claim = claim_cli(&["--json"]);
    assert_eq!(no_claim.code, 2, "{}", no_claim.combined());
    let bad = tmp.path().join("bad.json");
    fs::write(&bad, "{not json").unwrap();
    let proc = claim_cli(&["--claim", bad.to_string_lossy().as_ref()]);
    assert_eq!(proc.code, 2, "{}", proc.combined());
    let mut wrong = base_claim("checked", Json::array([]));
    wrong = match wrong {
        Json::Obj(mut map) => {
            map.insert("schema".to_string(), Json::Str("not-a-claim".into()));
            Json::Obj(map)
        }
        other => other,
    };
    let path = write_claim(&tmp, &wrong);
    let proc = claim_cli(&["--claim", path.to_string_lossy().as_ref()]);
    assert_eq!(proc.code, 2, "{}", proc.combined());
}

#[test]
fn test_claim_assessment_cli_self_test() {
    let proc = claim_cli(&["--self-test"]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    assert!(proc.stdout.contains("self-test ok"));
}
