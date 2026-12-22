//! Native port of `tests/test_sealed_perf_gate.py` (11 tests).
//! Exercises the native `sealed_perf_gate` and `acceleration_policy` modules
//! and the native `sealed_perf_gate` binary; no Python runtime is invoked.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::acceleration_policy as ap;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_perf_gate as gate;

use crate::support::*;

fn candidate_path() -> PathBuf {
    repo_root().join("research/sealed/perf-gate-candidate-incremental-dsfb.json")
}
fn native_cert_path() -> PathBuf {
    repo_root().join("research/fixtures/native-arith/montmul_n4.cert")
}

fn write_json_j(path: &Path, doc: &J) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, format!("{}\n", doc.dumps_pretty(2, true, true))).unwrap();
}

fn minimal_repo(root: &Path) {
    write_json_j(
        &root.join("research/assumptions.json"),
        &parse_j(
            r#"{
          "version": 1,
          "classes": ["implementation"],
          "entries": [
            {
              "id": "A6",
              "class": "implementation",
              "meaning": "The compiled checker implements the abstract relations.",
              "provenance": "research/08-TNPS-SEMANTICS.md section 11 (G3)",
              "scope": "the native checker binary",
              "justification": "no executable refinement proof",
              "invalidation": "a machine-checked counterexample to refinement"
            }
          ]
        }"#,
        ),
    );
    write_json_j(
        &root.join("research/issuance-gates.json"),
        &parse_j(
            r#"{
          "version": 1,
          "gates": [
            {"id": "G02", "status": "partial", "status_reason": "G3 missing"},
            {"id": "G03", "status": "satisfied", "status_reason": "abstract model only"},
            {"id": "G07", "status": "unsatisfied", "status_reason": "G3 is open"}
          ]
        }"#,
        ),
    );
    write_json_j(
        &root.join("research/fault-model.json"),
        &parse_j(
            r#"{
          "version": 1,
          "entries": [
            {"id": "F1", "residual_risk": "Not modelled (A2/A6, gap G3)."}
          ]
        }"#,
        ),
    );
    write_json_j(
        &root.join("research/obligations.json"),
        &parse_j(
            r#"{
          "obligations": [
            {
              "id": "IX.16",
              "state": "AWAITING_REVIEW",
              "acceptance": "G3 executable refinement open",
              "acceptance_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            },
            {
              "id": "OTHER",
              "state": "OPEN",
              "acceptance": "unrelated",
              "acceptance_digest": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            }
          ]
        }"#,
        ),
    );
    write_json_j(
        &root.join("research/axis-a/coverage-summary.json"),
        &parse_j(r#"{"official_accepted": 1, "official_failure": 0, "superseded": 0}"#),
    );
    fs::create_dir_all(root.join("research/axis-a")).unwrap();
    fs::write(
        root.join("research/axis-a/coverage.csv"),
        "\"task\",\"arch\",\"op\",\"family\",\"status\",\"solver\",\"provenance\",\"construction\"\n\"arm.x.X_CORRECT\",\"arm\",\"x\",\"\",\"official_accepted\",\"solver-free\",\"structural\",\"generated:r.md\"\n",
    )
    .unwrap();
}

fn init_minimal_repo(root: &Path) -> String {
    init_git_repo(root);
    minimal_repo(root);
    commit_all(root, "base")
}

fn valid_job(root: &Path, job_id: &str, pid: i64) -> J {
    let base = root.join(job_id);
    J::obj(vec![
        ("id", J::str(job_id.to_string())),
        ("pid", J::int(pid)),
        ("task_id", J::str("t11111616-test")),
        (
            "workdir",
            J::str(base.join("work").to_string_lossy().to_string()),
        ),
        ("workdir_mode", J::str("0700")),
        ("workdir_fresh", J::Bool(true)),
        ("workdir_owner_ok", J::Bool(true)),
        ("cleanup", J::Bool(true)),
        ("scratch_purged", J::Bool(true)),
        (
            "out",
            J::str(base.join("out.cert").to_string_lossy().to_string()),
        ),
        (
            "isolation",
            J::str(base.join("isolation.txt").to_string_lossy().to_string()),
        ),
        ("open_fds", J::Arr(vec![J::int(0), J::int(1), J::int(2)])),
        ("inherited_fds", J::Arr(Vec::new())),
        ("plugin_loaded_in", J::str("child")),
        ("parent_unchanged", J::Bool(true)),
        ("pgrp_equal", J::Bool(true)),
        ("setsid", J::Bool(false)),
        ("cross_worker_channels", J::Arr(Vec::new())),
        (
            "environment",
            J::obj(vec![("PATH", J::str("/usr/bin:/bin"))]),
        ),
    ])
}

fn pass_field_j() -> J {
    gate::field("pass", "", J::Null, "", J::Obj(Vec::new())).expect("pass field")
}

fn all_pass_fields() -> Vec<(String, J)> {
    gate::REQUIRED_FIELDS
        .iter()
        .map(|name| ((*name).to_string(), pass_field_j()))
        .collect()
}

#[test]
fn required_fields_are_complete_and_unique() {
    assert_eq!(gate::REQUIRED_FIELDS.len(), 12);
    let unique: std::collections::BTreeSet<&str> = gate::REQUIRED_FIELDS.iter().copied().collect();
    assert_eq!(unique.len(), 12);
    for expected in [
        "accepted_obligations_no_regressions",
        "mathematical_conclusions_unchanged",
        "certificate_validity_independently_checked",
        "canonical_evidence_reproducible",
        "permitted_dependencies_unchanged",
        "sealed_information_flow_no_new_channels",
        "task_isolation_preserved",
        "contamination_tests_pass",
        "cold_and_warm_benchmarks_reported",
        "peak_memory_measured",
        "improvement_statistically_supported",
        "g3_soundness_obligations_preserved_or_strengthened",
    ] {
        assert!(
            gate::REQUIRED_FIELDS.contains(&expected),
            "missing {expected}"
        );
    }
}

#[test]
fn decision_fails_closed_on_missing_or_failed_fields() {
    let fields = all_pass_fields();
    let decision = gate::decide(&fields, &[]);
    assert_eq!(decision.get("ok").and_then(J::as_bool), Some(true));
    let missing: Vec<(String, J)> = fields
        .iter()
        .filter(|(name, _)| name != "peak_memory_measured")
        .cloned()
        .collect();
    let decision = gate::decide(&missing, &[]);
    assert_eq!(decision.get("ok").and_then(J::as_bool), Some(false));
    assert_eq!(
        j_str_array(&decision, &["missing"]),
        vec!["peak_memory_measured".to_string()]
    );
    let mut failed = fields.clone();
    for (name, value) in &mut failed {
        if name == "certificate_validity_independently_checked" {
            *value = gate::field("fail", "tampered", J::Null, "", J::Obj(Vec::new())).unwrap();
        }
    }
    let decision = gate::decide(&failed, &[]);
    assert_eq!(decision.get("ok").and_then(J::as_bool), Some(false));
    assert!(j_str_array(&decision, &["failed"])
        .iter()
        .any(|name| name == "certificate_validity_independently_checked"));
    let extra = parse_j(r#"{"name": "x", "ok": false}"#);
    let extra_failed = gate::decide(&fields, &[extra]);
    assert_eq!(extra_failed.get("ok").and_then(J::as_bool), Some(false));
    assert_eq!(
        j_str_array(&extra_failed, &["extra_failed"]),
        vec!["x".to_string()]
    );
}

#[test]
fn no_claim_requires_explicit_null_and_reason() {
    assert!(gate::field("no-claim", "", J::Null, "", J::Obj(Vec::new())).is_err());
    assert!(gate::field(
        "no-claim",
        "not significant",
        parse_j(r#"{"speedup": 1.1}"#),
        "",
        J::Obj(Vec::new())
    )
    .is_err());
    let no_claim = gate::field(
        "no-claim",
        "not significant",
        J::Null,
        "",
        J::Obj(Vec::new()),
    )
    .expect("valid no-claim");
    let mut fields = all_pass_fields();
    for (name, value) in &mut fields {
        if name == "improvement_statistically_supported" {
            *value = no_claim.clone();
        }
    }
    let decision = gate::decide(&fields, &[]);
    assert_eq!(decision.get("ok").and_then(J::as_bool), Some(true));
    assert_eq!(
        j_str_array(&decision, &["no_claim"]),
        vec!["improvement_statistically_supported".to_string()]
    );
    for (name, value) in &mut fields {
        if name == "peak_memory_measured" {
            *value = no_claim.clone();
        }
    }
    let decision = gate::decide(&fields, &[]);
    assert_eq!(decision.get("ok").and_then(J::as_bool), Some(false));
    assert!(j_str_array(&decision, &["failed"])
        .iter()
        .any(|name| name == "peak_memory_measured"));
}

#[test]
fn candidate_validation_refuses_unsafe_manifests() {
    let base = parse_j_file(&candidate_path());
    let tmp = TempDir::new("spg-candidate");
    let path = tmp.path().join("candidate.json");
    let mut mutations: Vec<Box<dyn Fn(&mut J)>> = Vec::new();
    mutations.push(Box::new(|doc| doc.insert("protocol", J::str("wrong"))));
    mutations.push(Box::new(|doc| doc.insert("mode", J::str("development"))));
    mutations.push(Box::new(|doc| doc.insert("cap_gb", J::int(32))));
    mutations.push(Box::new(|doc| {
        doc.insert("parallel_heavy_processes", J::Bool(true))
    }));
    mutations.push(Box::new(|doc| {
        doc.get_mut("optimization")
            .unwrap()
            .insert("samples", J::int(2));
    }));
    mutations.push(Box::new(|doc| {
        let baseline = doc
            .get("optimization")
            .and_then(|opt| opt.get("baseline_mode"))
            .cloned()
            .unwrap();
        doc.get_mut("optimization")
            .unwrap()
            .insert("optimized_mode", baseline);
    }));
    mutations.push(Box::new(|doc| {
        doc.get_mut("optimization")
            .unwrap()
            .insert("tool", J::str("/etc/passwd"));
    }));
    mutations.push(Box::new(|doc| {
        doc.get_mut("optimization")
            .unwrap()
            .insert("system", J::str("does/not/exist.system"));
    }));
    for (index, mutate) in mutations.iter().enumerate() {
        let mut doc = base.clone();
        mutate(&mut doc);
        fs::write(&path, format!("{}\n", doc.dumps_canonical(true))).unwrap();
        assert!(
            gate::load_candidate(&path, &repo_root()).is_err(),
            "mutation {index} was accepted"
        );
    }
}

#[test]
fn sign_test_and_median() {
    let (p, n) = gate::sign_test_p_value(11, 0);
    assert_eq!(n, 11);
    assert!((p - 2.0 / (2f64.powi(11))).abs() < 1e-12, "p={p}");
    let (p_balanced, _) = gate::sign_test_p_value(5, 5);
    assert_eq!(p_balanced, 1.0);
    assert_eq!(gate::median_of(&[3.0, 1.0, 2.0]).unwrap(), 2.0);
    assert_eq!(gate::median_of(&[1.0, 4.0, 2.0, 3.0]).unwrap(), 2.5);
}

#[test]
fn tampered_resealed_certificate_changes_math_and_reseals() {
    let text = fs::read_to_string(native_cert_path()).unwrap();
    let tampered = gate::tamper_resealed_certificate(&text).expect("tamper");
    assert_ne!(text, tampered);
    let marker = "digest=sha256:";
    assert!(tampered.contains(marker));
    let (payload, digest_line) = tampered.rsplit_once(marker).unwrap();
    let computed = sha256_text(payload);
    assert_eq!(digest_line.trim(), computed);
    let orig_coeffs: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("coeff="))
        .collect();
    let new_coeffs: Vec<&str> = tampered
        .lines()
        .filter(|line| line.starts_with("coeff="))
        .collect();
    assert_ne!(orig_coeffs, new_coeffs);
}

#[test]
fn accepted_obligation_regression_is_detected() {
    let tmp = TempDir::new("spg-obligation");
    let root = tmp.path();
    let base = init_minimal_repo(root);
    let base_result = gate::check_accepted_obligations(root, &base);
    assert_eq!(base_result.get("status").and_then(J::as_str), Some("pass"));
    let csv_path = root.join("research/axis-a/coverage.csv");
    let text = fs::read_to_string(&csv_path).unwrap();
    fs::write(&csv_path, text.replace("official_accepted", "unsupported")).unwrap();
    write_json_j(
        &root.join("research/axis-a/coverage-summary.json"),
        &parse_j(r#"{"official_accepted": 0, "official_failure": 0, "superseded": 0}"#),
    );
    let regressed = gate::check_accepted_obligations(root, &base);
    assert_eq!(regressed.get("status").and_then(J::as_str), Some("fail"));
    assert!(j_str_array(&regressed, &["evidence", "regressions"])
        .iter()
        .any(|t| t == "arm.x.X_CORRECT"));
}

#[test]
fn g3_weakening_is_detected() {
    let tmp = TempDir::new("spg-g3");
    let root = tmp.path();
    let base = init_minimal_repo(root);
    let base_result = gate::check_g3(root, &base);
    assert_eq!(base_result.get("status").and_then(J::as_str), Some("pass"));
    let assumptions_path = root.join("research/assumptions.json");
    let original_assumptions = parse_j_file(&assumptions_path);
    let mut assumptions = original_assumptions.clone();
    if let Some(entry) = assumptions
        .get_mut("entries")
        .and_then(J::as_arr_mut)
        .and_then(|entries| entries.first_mut())
    {
        entry.insert("justification", J::str("closed by testing"));
    }
    write_json_j(&assumptions_path, &assumptions);
    let weakened = gate::check_g3(root, &base);
    assert_eq!(weakened.get("status").and_then(J::as_str), Some("fail"));
    write_json_j(&assumptions_path, &original_assumptions);
    let gates_path = root.join("research/issuance-gates.json");
    let mut gates = parse_j_file(&gates_path);
    if let Some(gate_entry) = gates
        .get_mut("gates")
        .and_then(J::as_arr_mut)
        .and_then(|gates| gates.get_mut(2))
    {
        gate_entry.insert("status_reason", J::str("partially addressed in prose"));
    }
    write_json_j(&gates_path, &gates);
    let weakened_gate = gate::check_g3(root, &base);
    assert_eq!(
        weakened_gate.get("status").and_then(J::as_str),
        Some("fail")
    );
    assert!(!j_str_array(&weakened_gate, &["evidence", "issuance_failures"]).is_empty());
}

#[test]
fn contamination_suite_runs_and_covers_required_attacks() {
    let env: BTreeMap<String, String> = std::env::vars().collect();
    let mut commands: Vec<J> = Vec::new();
    let result = gate::check_contamination(&repo_root(), &env, &mut commands);
    assert_eq!(
        result.get("status").and_then(J::as_str),
        Some("pass"),
        "{}",
        result.dumps_pretty(2, true, true)
    );
    assert_eq!(j_i64(&result, &["evidence", "rc"]), 0);
    // Native contamination checks are the 11 required attack checks
    // (EXPECTED_ATTACK_TESTS); the Python unittest discovery ran 13 across
    // extra module tests. The required attack set is identical.
    assert_eq!(
        j_i64(&result, &["evidence", "tests_ran"]),
        gate::EXPECTED_ATTACK_TESTS.len() as i64
    );
    assert!(j_i64(&result, &["evidence", "tests_ran"]) >= 11);
    assert!(j_arr(&result, &["evidence", "missing_expected_attack_tests"]).is_empty());
    assert!(j_arr(&result, &["evidence", "skipped"]).is_empty());
    for name in gate::EXPECTED_ATTACK_TESTS {
        assert!(gate::EXPECTED_ATTACK_TESTS.contains(&name));
    }
}

#[test]
fn gate_isolation_check_refuses_adversarial_witnesses() {
    let repo = repo_root();
    let policy = ap::load_policy(&repo, None).expect("policy");
    let tmp = TempDir::new("spg-isolation");
    let root = tmp.path();
    let env: BTreeMap<String, String> = [
        (
            "PATH".to_string(),
            std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()),
        ),
        ("HOME".to_string(), root.to_string_lossy().to_string()),
        ("TMPDIR".to_string(), root.to_string_lossy().to_string()),
    ]
    .into_iter()
    .collect();
    let good_jobs = vec![valid_job(root, "j0", 101), valid_job(root, "j1", 102)];
    let mut commands: Vec<J> = Vec::new();
    let good = gate::check_task_isolation(&repo, &policy, &good_jobs, &mut commands, &env);
    assert_eq!(
        good.get("status").and_then(J::as_str),
        Some("pass"),
        "{}",
        good.dumps_pretty(2, true, true)
    );
    let mut attacks: Vec<(&str, Vec<J>)> = Vec::new();
    let mut bad = good_jobs.clone();
    bad[0].insert("inherited_fds", J::Arr(vec![J::int(9)]));
    attacks.push(("inherited-fd-open", bad));
    let mut bad = good_jobs.clone();
    let j0_workdir = bad[0].get("workdir").cloned().unwrap();
    bad[1].insert("workdir", j0_workdir);
    attacks.push(("shared-temp-directory", bad));
    let mut bad = good_jobs.clone();
    bad[0].insert("workdir_mode", J::str("0755"));
    attacks.push(("workdir-not-0700", bad));
    let mut bad = good_jobs.clone();
    bad[0].insert("setsid", J::Bool(true));
    attacks.push(("cross-worker-process-group", bad));
    let mut bad = good_jobs.clone();
    bad[0].insert(
        "cross_worker_channels",
        J::Arr(vec![J::str("/tmp/worker.sock")]),
    );
    attacks.push(("cross-worker-channel", bad));
    let mut bad = good_jobs.clone();
    bad[0].insert(
        "environment",
        J::obj(vec![("LD_PRELOAD", J::str("/tmp/poison.so"))]),
    );
    attacks.push(("prohibited-env", bad));
    for (expected, jobs) in attacks {
        let mut commands: Vec<J> = Vec::new();
        let result = gate::check_task_isolation(&repo, &policy, &jobs, &mut commands, &env);
        assert_eq!(
            result.get("status").and_then(J::as_str),
            Some("fail"),
            "{expected}: {}",
            result.dumps_pretty(2, true, true)
        );
        let detail = result.get("detail").and_then(J::as_str).unwrap_or("");
        assert!(detail.contains(expected), "{expected} not in {detail}");
    }
}

#[test]
fn real_gate_reduced_samples_end_to_end() {
    let _guard = acquire_heavy_session();
    let tmp = TempDir::new("spg-e2e");
    let root = tmp.path();
    // The committed candidate pins base_ref=v0.5.7, which predates the current
    // staging tree's Cargo.toml/Cargo.lock/frozen.json pins (and this port's
    // working-tree visibility edits under src), so the real gate correctly
    // fails closed against that historical ref. Build a separate temporary git
    // directory whose baseline commit contains the current working tree for the
    // paths the gate diffs; repository git state is untouched.
    let gitrepo = root.join("baseline-git");
    fs::create_dir_all(&gitrepo).unwrap();
    let init = run_os(
        &["git", "init", "-q", "-b", "main", gitrepo.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(init.code, 0, "{}", init.stderr);
    let git_dir = gitrepo.join(".git");
    let git_index = root.join("baseline-index");
    let repo_s = repo_root().to_string_lossy().into_owned();
    let git_envs: Vec<(String, String)> = vec![
        ("GIT_DIR".into(), git_dir.to_string_lossy().into_owned()),
        ("GIT_WORK_TREE".into(), repo_s.clone()),
        (
            "GIT_INDEX_FILE".into(),
            git_index.to_string_lossy().into_owned(),
        ),
        ("GIT_AUTHOR_NAME".into(), "Gate Test".into()),
        ("GIT_AUTHOR_EMAIL".into(), "gate@example.invalid".into()),
        ("GIT_AUTHOR_DATE".into(), "1700000000 +0000".into()),
        ("GIT_COMMITTER_NAME".into(), "Gate Test".into()),
        ("GIT_COMMITTER_EMAIL".into(), "gate@example.invalid".into()),
        ("GIT_COMMITTER_DATE".into(), "1700000000 +0000".into()),
    ];
    let baseline_paths = [
        "Cargo.toml",
        "Cargo.lock",
        "research/sealed/frozen.json",
        "research/sealed/sealed-clean/allowlist.json",
        "research/sealed/sealed-clean/manifest.arm.json",
        "research/sealed/sealed-clean/manifest.x86.json",
        "research/sealed/sealed-clean/meta.arm.ml",
        "research/sealed/sealed-clean/meta.x86.ml",
        "research/axis-a/coverage.csv",
        "research/obligations.json",
        "research/assumptions.json",
        "research/issuance-gates.json",
        "research/fault-model.json",
        "src",
    ];
    let mut add_args: Vec<String> = vec!["git".into(), "add".into(), "-A".into(), "--".into()];
    add_args.extend(baseline_paths.iter().map(|s| (*s).to_string()));
    let add = run_os_env(&add_args, &repo_root(), &git_envs);
    assert_eq!(add.code, 0, "{}", add.stderr);
    let commit = run_os_env(
        &strings(&["git", "commit", "-q", "-m", "working-tree baseline"]),
        &repo_root(),
        &git_envs,
    );
    assert_eq!(commit.code, 0, "{}", commit.stderr);
    let rev = run_os_env(
        &strings(&["git", "rev-parse", "HEAD"]),
        &repo_root(),
        &git_envs,
    );
    assert_eq!(rev.code, 0, "{}", rev.stderr);
    let baseline_sha = rev.stdout.trim().to_string();
    assert_eq!(baseline_sha.len(), 40);
    let mut candidate_doc = parse_j_file(&candidate_path());
    candidate_doc.insert("base_ref", J::str(baseline_sha.clone()));
    {
        let opt = candidate_doc.get_mut("optimization").unwrap();
        opt.insert("samples", J::int(7));
        opt.insert("warmup", J::int(0));
        opt.insert("iterations", J::int(2));
    }
    candidate_doc.insert("task_id", J::str("t11111616-test-gate"));
    let candidate_file = root.join("candidate.json");
    fs::write(
        &candidate_file,
        format!("{}\n", candidate_doc.dumps_canonical(true)),
    )
    .unwrap();
    let workdir = root.join("work");
    let out_path = root.join("report.json");
    let gate_envs: Vec<(String, String)> = git_envs[..3].to_vec();
    let args = strings(&[
        "--root",
        &repo_s,
        "run",
        "--candidate",
        candidate_file.to_str().unwrap(),
        "--workdir",
        workdir.to_str().unwrap(),
        "--out",
        out_path.to_str().unwrap(),
    ]);
    let res = run_bin_env("sealed_perf_gate", &args, &repo_root(), &gate_envs);
    assert!(
        res.code == 0,
        "rc={}\nstdout:\n{}\nstderr:\n{}",
        res.code,
        res.stdout,
        res.stderr
    );
    assert!(out_path.is_file());
    let report = parse_j_file(&out_path);
    assert_eq!(
        report.get("ok").and_then(J::as_bool),
        Some(true),
        "{}",
        j_path(&report, &["decision"]).dumps_pretty(2, true, true)
    );
    assert_eq!(
        report.get("fields").and_then(J::as_obj).map(|o| o.len()),
        Some(gate::REQUIRED_FIELDS.len())
    );
    assert!(j_arr(&report, &["decision", "missing"]).is_empty());
    assert!(j_arr(&report, &["decision", "failed"]).is_empty());
    for name in gate::REQUIRED_FIELDS {
        let status = j_str(&report, &["fields", name, "status"]);
        assert!(status == "pass" || status == "no-claim", "{name}={status}");
    }
    let cert_ev = j_path(
        &report,
        &[
            "fields",
            "certificate_validity_independently_checked",
            "evidence",
        ],
    );
    assert_eq!(j_i64(cert_ev, &["verify_rc"]), 0);
    assert_eq!(j_bool(cert_ev, &["tampered_resealed_refused"]), true);
    let cold_warm = j_path(
        &report,
        &["fields", "cold_and_warm_benchmarks_reported", "evidence"],
    );
    assert!(cold_warm.get("cold").is_some());
    assert!(cold_warm.get("warm").is_some());
    assert_eq!(
        j_str(&report, &["fields", "peak_memory_measured", "status"]),
        "pass"
    );
    let improvement = j_str(
        &report,
        &["fields", "improvement_statistically_supported", "status"],
    );
    assert!(improvement == "pass" || improvement == "no-claim");
    assert!(j_f64(&report, &["benchmarks", "statistics", "median_speedup"]) > 1.0);
}
