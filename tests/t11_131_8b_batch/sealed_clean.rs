//! Ported `test_sealed_clean_batch` (T11.131.8b).
//!
//! Exercises native worker-pool budgeting, deterministic digests, batch reply
//! parsing, descriptor validation, the plan-only CLI and source/image policy.
//! No fork server, no HOL Light, no Python runtime.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_clean_batch as batch;
use tekmerion::tools::sealed_clean_capture as scc;

use crate::support::*;

fn gi(value: &J, key: &str) -> i64 {
    value
        .get(key)
        .and_then(J::as_i64)
        .unwrap_or_else(|| panic!("field {key} is not an integer"))
}

fn gs<'a>(value: &'a J, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(J::as_str)
        .unwrap_or_else(|| panic!("field {key} is not a string"))
}

fn response(child_pid: &str, child_wall_s: &str) -> J {
    J::obj(vec![
        ("_kind", J::str("RESULT")),
        ("batch_index", J::str("0")),
        ("id", J::str("j0")),
        ("rc", J::str("0")),
        ("child_pid", J::str(child_pid)),
        ("child_wall_s", J::str(child_wall_s)),
        ("parent_unchanged", J::str("yes")),
        ("scratch_purged", J::str("yes")),
    ])
}

fn desc(id: &str, out: &str, isolation: &str, workdir: &str) -> batch::Descriptor {
    let mut map = BTreeMap::new();
    map.insert("id".to_string(), id.to_string());
    map.insert("arch".to_string(), "arm".to_string());
    map.insert("plugin".to_string(), "/tmp/p.cmxs".to_string());
    map.insert("plugin_sha256".to_string(), "0".repeat(64));
    map.insert("out".to_string(), out.to_string());
    map.insert("isolation".to_string(), isolation.to_string());
    map.insert("workdir".to_string(), workdir.to_string());
    map.insert("cleanup".to_string(), "1".to_string());
    map
}

#[test]
fn test_sealed_clean_worker_plan_is_bounded_by_budget_memory_and_cap() {
    let p = scc::compute_worker_plan(70, 0, 16, 4, 16, 64).unwrap();
    assert_eq!(gi(&p, "max_workers"), 4);
    assert_eq!(gi(&p, "memory_budget_mb"), 16384);
    assert_eq!(gi(&p, "per_worker_memory_mb"), 4096);
    assert_eq!(
        gi(
            &scc::compute_worker_plan(70, 2, 16, 4, 16, 64).unwrap(),
            "max_workers"
        ),
        2
    );
    assert_eq!(
        gi(
            &scc::compute_worker_plan(70, 99, 16, 4, 16, 64).unwrap(),
            "max_workers"
        ),
        4
    );
    assert_eq!(
        gi(
            &scc::compute_worker_plan(70, 0, 8, 4, 16, 64).unwrap(),
            "max_workers"
        ),
        2
    );
    assert_eq!(
        gi(
            &scc::compute_worker_plan(70, 0, 16, 16, 16, 64).unwrap(),
            "max_workers"
        ),
        1
    );
    assert_eq!(
        gi(
            &scc::compute_worker_plan(70, 0, 16, 4, 16, 2).unwrap(),
            "max_workers"
        ),
        2
    );
    assert!(scc::compute_worker_plan(47, 0, 16, 4, 16, 64).is_err());
    assert!(scc::compute_worker_plan(70, 0, 8, 16, 16, 64).is_err());
    assert!(scc::compute_worker_plan(70, -1, 16, 4, 16, 64).is_err());
}

#[test]
fn test_sealed_clean_deterministic_digest_stable_across_timing_and_pids() {
    let resp_a = response("100", "0.450000");
    let resp_b = response("999", "0.123000");
    let iso_a = format!(
        "isolation_pid=100\nisolation_ppid=50\nisolation_cwd=/tmp/a\n\
isolation_open_fds_after_close=0,1,2\nisolation_open_fds_at_work=0,1,2\n\
isolation_sentinel_seen=0\nisolation_plugin_sha256={}\n\
isolation_memory_limit_kind=cgroup-v2\nisolation_memory_max_bytes=4294967296\n\
isolation_memory_swap_max_bytes=0\nisolation_batch_index=0\n",
        "a".repeat(64)
    );
    let iso_b = format!(
        "isolation_pid=999\nisolation_ppid=50\nisolation_cwd=/tmp/b\n\
isolation_open_fds_after_close=0,1,2\nisolation_open_fds_at_work=0,1,2\n\
isolation_sentinel_seen=0\nisolation_plugin_sha256={}\n\
isolation_memory_limit_kind=cgroup-v2\nisolation_memory_max_bytes=4294967296\n\
isolation_memory_swap_max_bytes=0\nisolation_batch_index=1\n",
        "a".repeat(64)
    );
    let plugin_sha = "a".repeat(64);
    let rec_a = batch::deterministic_job_record(
        0,
        "j0",
        "plugin",
        &resp_a,
        "SAME\n",
        &iso_a,
        &plugin_sha,
        None,
    );
    let rec_b = batch::deterministic_job_record(
        0,
        "j0",
        "plugin",
        &resp_b,
        "SAME\n",
        &iso_b,
        &plugin_sha,
        None,
    );
    assert_eq!(rec_a, rec_b);
    assert_eq!(
        batch::deterministic_results_digest(&[rec_a.clone()]),
        batch::deterministic_results_digest(&[rec_b.clone()])
    );
    let mut rec_changed = rec_a.clone();
    rec_changed.insert("transcript_sha256", J::str("0".repeat(64)));
    assert_ne!(
        batch::deterministic_results_digest(&[rec_a.clone()]),
        batch::deterministic_results_digest(&[rec_changed])
    );
    let t_a = "A\nCPU time (user): 0.001\nB\n";
    let t_b = "A\nCPU time (user): 0.999\nB\n";
    assert_eq!(
        batch::normalize_transcript_for_digest(t_a),
        batch::normalize_transcript_for_digest(t_b)
    );
    assert_eq!(
        batch::deterministic_job_record(0, "j0", "plugin", &resp_a, t_a, &iso_a, &plugin_sha, None),
        batch::deterministic_job_record(0, "j0", "plugin", &resp_b, t_b, &iso_b, &plugin_sha, None)
    );
    let rec1 = batch::deterministic_job_record(
        1,
        "j1",
        "plugin",
        &resp_a,
        "SAME\n",
        &iso_a,
        &plugin_sha,
        None,
    );
    let d_ab = batch::deterministic_results_digest(&[rec_a, rec1.clone()]);
    let d_ba = batch::deterministic_results_digest(&[rec1, rec_b]);
    assert_ne!(d_ab, d_ba);
    assert_eq!(
        batch::deterministic_isolation(&iso_a),
        batch::deterministic_isolation(&iso_b)
    );
}

#[test]
fn test_sealed_clean_parse_reply_lines_and_request_encoding() {
    let text = "BATCH_BEGIN batch_id=b1 job_count=2 max_workers=4 memory_budget_mb=16384 per_worker_memory_mb=4096\n\
RESULT batch_index=0 id=a rc=0 child_pid=1 child_wall_s=0.1 parent_unchanged=yes scratch_purged=yes\n\
RESULT batch_index=1 id=b rc=0 child_pid=2 child_wall_s=0.2 parent_unchanged=yes scratch_purged=yes\n\
BATCH_END batch_id=b1 job_count=2 completed=2 max_active=2 max_workers=4\n";
    let recs = scc::parse_reply_lines(text);
    let kinds: Vec<&str> = recs
        .iter()
        .map(|rec| rec.get("_kind").unwrap_or(""))
        .collect();
    assert_eq!(kinds, vec!["BATCH_BEGIN", "RESULT", "RESULT", "BATCH_END"]);
    assert_eq!(recs[1].get("batch_index"), Some("0"));
    assert_eq!(recs[2].get("id"), Some("b"));
    assert_eq!(recs[3].get("max_active"), Some("2"));
    let refusal = scc::parse_reply_lines("REFUSED reason=batch-job-1:plugin-sha256-mismatch");
    assert_eq!(refusal[0].get("_kind"), Some("REFUSED"));
    assert_eq!(
        refusal[0].get("reason"),
        Some("batch-job-1:plugin-sha256-mismatch")
    );
    let encoded = scc::encode_request_fields(&[("id".to_string(), "x\nmalformed=1".to_string())]);
    assert!(encoded.is_err());
}

#[test]
fn test_sealed_clean_descriptor_validation_and_path_overlap() {
    let base = desc("j0", "/tmp/j0/out", "/tmp/j0/iso", "/tmp/j0/work");
    let other = desc("j1", "/tmp/j1/out", "/tmp/j1/iso", "/tmp/j1/work");
    batch::validate_descriptors(&[base.clone(), other.clone()]).unwrap();
    batch::validate_descriptors(&[base.clone(), other.clone()]).unwrap();
    let mut dup = other.clone();
    dup.insert("id".to_string(), "j0".to_string());
    assert!(batch::validate_descriptors(&[base.clone(), dup]).is_err());
    let mut out_overlap = other.clone();
    out_overlap.insert("out".to_string(), "/tmp/j0/out".to_string());
    assert!(batch::validate_descriptors(&[base.clone(), out_overlap]).is_err());
    let mut work_overlap = other;
    work_overlap.insert("workdir".to_string(), "/tmp/j0/work".to_string());
    assert!(batch::validate_descriptors(&[base.clone(), work_overlap]).is_err());
    let mut relative = base;
    relative.insert("out".to_string(), "relative/out".to_string());
    assert!(batch::validate_descriptors(&[relative]).is_err());
}

#[test]
fn test_sealed_clean_batch_cli_plan_only_uses_bounded_worker_plan() {
    let tmp = TempDir::new("sealed-clean-plan");
    let t = tmp.path();
    let image = t.join("image");
    fs::create_dir_all(&image).unwrap();
    fs::write(
        image.join("manifest.json"),
        format!(
            "{{\"arch\": \"arm\", \"freeze_digest\": \"{}\"}}",
            "f".repeat(64)
        ),
    )
    .unwrap();
    let spec = t.join("spec.json");
    fs::write(
        &spec,
        r#"{
  "batch_id": "plan-test",
  "arch": "arm",
  "jobs": [
    {"id": "a", "task": "arm.x.X_CORRECT"},
    {"id": "b", "task": "arm.y.Y_CORRECT"}
  ]
}"#,
    )
    .unwrap();
    let res = run_bin(
        "sealed_clean_batch",
        &[
            "--spec".to_string(),
            spec.to_string_lossy().into_owned(),
            "--image-dir".to_string(),
            image.to_string_lossy().into_owned(),
            "--workdir".to_string(),
            t.join("w").to_string_lossy().into_owned(),
            "--plan-only".to_string(),
            "--available-gb".to_string(),
            "70".to_string(),
            "--available-cores".to_string(),
            "4".to_string(),
        ],
    );
    assert_eq!(res.code, 0, "{}", res.combined());
    let summary = parse_j(&res.stdout);
    assert_eq!(gi(summary.get("worker_plan").unwrap(), "max_workers"), 4);
    let job_ids: Vec<String> = summary
        .get("job_ids")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(job_ids, vec!["a".to_string(), "b".to_string()]);
    let low = run_bin(
        "sealed_clean_batch",
        &[
            "--spec".to_string(),
            spec.to_string_lossy().into_owned(),
            "--image-dir".to_string(),
            image.to_string_lossy().into_owned(),
            "--workdir".to_string(),
            t.join("w").to_string_lossy().into_owned(),
            "--plan-only".to_string(),
            "--available-gb".to_string(),
            "40".to_string(),
        ],
    );
    assert_eq!(low.code, 3, "{}", low.combined());
    assert!(
        low.stderr.contains("insufficient-available-memory"),
        "{}",
        low.combined()
    );
}

#[test]
fn test_sealed_clean_server_and_image_sources_have_batch_and_bounds() {
    let tools = repo_root().join("tools");
    let server = fs::read_to_string(tools.join("sealed_clean_fork_server.ml")).unwrap();
    for needle in [
        "max_batch_jobs",
        "max_workers_hard_limit",
        "--max-workers",
        "--memory-budget-mb",
        "--per-worker-memory-mb",
        "create_server_cgroup",
        "create_child_cgroup",
        "join_cgroup_and_verify",
        "memory.max",
        "memory.swap.max",
        "memory_mb",
        "handle_batch",
        "BATCH_BEGIN",
        "BATCH_END",
        "batch_index",
        "paths_conflict",
        "batch-path-overlap",
        "job-count-out-of-range",
        "invalid-max-workers",
        "worker-budget-zero",
        "SEALED_CLEAN_BATCH_PROGRESS",
        "isolation_memory_limit_kind",
        "isolation_memory_max_bytes",
        "isolation_memory_swap_max_bytes",
        "isolation_cgroup",
    ] {
        assert!(server.contains(needle), "server missing {needle}");
    }
    assert!(!server.contains("set_rlimit_as_mb"));
    assert!(!server.contains("isolation_rlimit_as_bytes"));
    assert!(!server.contains("Unix.setsid"));
    assert!(!server.contains("Marshal.from_string"));
    let image_src =
        fs::read_to_string(repo_root().join("src/tools/sealed_clean_image.rs")).unwrap();
    assert!(image_src.contains("RLIMIT_SOURCE"));
    assert!(image_src.contains("sealed_clean_rlimit.c"));
    let build = fs::read_to_string(tools.join("build_sealed_clean_image.sh")).unwrap();
    assert!(build.contains("sealed_clean_rlimit.c"));
    assert!(build.contains("sealed_clean_rlimit.o"));
    for arch in ["arm", "x86"] {
        let manifest = parse_j_file(
            &repo_root().join(format!("research/sealed/sealed-clean/manifest.{arch}.json")),
        );
        let paths: BTreeSet<String> = manifest
            .get("image_files")
            .and_then(J::as_arr)
            .expect("image_files array")
            .iter()
            .map(|rec| gs(rec, "path").to_string())
            .collect();
        assert!(paths.contains("src/sealed_clean_rlimit.c"));
        assert!(paths.contains("src/sealed_clean_server.ml"));
        assert!(
            !paths.iter().any(|p| p.to_lowercase().contains("mont_help")),
            "mont_help path present in {arch} manifest"
        );
    }
}
