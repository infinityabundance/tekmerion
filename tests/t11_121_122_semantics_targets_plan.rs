//! T11.121.6 / .7 / .9 and T11.122.3 / .6 focused tests.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::concrete_counterexample as cc;
use tekmerion::tools::concrete_model_coverage as coverage;
use tekmerion::tools::dev_row_freeze_census as census;
use tekmerion::tools::memory_efficiency as me;
use tekmerion::tools::priority_order_ledger as ledger;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11121-{label}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn write_executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

fn fake_emitter(root: &Path) -> PathBuf {
    let path = root.join("fake-emitter.sh");
    write_executable(
        &path,
        r#"#!/bin/sh
task=""
op=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --task) shift; task="$1" ;;
    --op) shift; op="$1" ;;
  esac
  shift
done
arch="${task%%.*}"
printf 'PLAN_ONLY arch=%s task=%s op=%s out=unwritten\n' "$arch" "$task" "$op"
"#,
    );
    path
}

fn create_census_fixture(root: &Path) -> Vec<String> {
    let specs: [(&str, &str, &str, &str); 6] = [
        ("cmul", "arm", "bignum_cmul_dev_n6", "P_CMUL_DEV_N6_CORRECT"),
        (
            "cmul-real",
            "x86",
            "bignum_cmul_real_x86_p384",
            "P_CMUL_REAL_X86_P384_CORRECT",
        ),
        (
            "mod",
            "x86",
            "bignum_mod_varlen_dev_c1_n4",
            "BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT",
        ),
        ("mont", "arm", "bignum_demont_dev_n4", "P_DEV_N4_CORRECT"),
        (
            "tomont",
            "arm",
            "bignum_tomont_dev_n6",
            "P_TOMONT_DEV_N6_CORRECT",
        ),
        (
            "tomont-real",
            "arm",
            "bignum_tomont_real_p384",
            "P_TOMONT_REAL_P384_CORRECT",
        ),
    ];
    let mut tasks = Vec::new();
    for (corpus, arch, symbol, theorem) in specs {
        let dir = root.join("research/dev-corpus").join(corpus);
        fs::create_dir_all(&dir).unwrap();
        let source = format!("{symbol}.S");
        let object = format!("{symbol}.o");
        let query = format!("query_{symbol}.txt");
        let source_bytes = format!("mov x0, xzr\nret\n// {symbol}\n");
        let object_bytes = format!("object bytes for {symbol}\n");
        let query_bytes = format!("query bytes for {symbol}\n");
        fs::write(dir.join(&source), source_bytes.as_bytes()).unwrap();
        fs::write(dir.join(&object), object_bytes.as_bytes()).unwrap();
        fs::write(dir.join(&query), query_bytes.as_bytes()).unwrap();
        let object_sha = sha256::hex(object_bytes.as_bytes());
        let query_sha = sha256::hex(query_bytes.as_bytes());
        let source_sha = sha256::hex(source_bytes.as_bytes());
        let task = format!("{arch}.{symbol}.{theorem}");
        let manifest = format!(
            "{{\n  \"task\": \"fixture\",\n  \"widths\": [\n    {{\n      \"arch\": \"{arch}\",\n      \"symbol\": \"{symbol}\",\n      \"source\": \"{source}\",\n      \"source_sha256\": \"{source_sha}\",\n      \"query\": \"{query}\",\n      \"object\": \"{object}\",\n      \"theorem\": \"{theorem}\",\n      \"object_sha256\": \"{object_sha}\",\n      \"query_sha256\": \"{query_sha}\"\n    }}\n  ]\n}}\n"
        );
        fs::write(dir.join("manifest.json"), manifest).unwrap();
        if corpus != "mod" {
            let sealed = format!(
                "{{\n  \"tasks\": [\n    {{\"task\": \"{task}\", \"status\": \"valid\", \"object_sha256\": \"{object_sha}\", \"statement_sha256\": \"{query_sha}\"}}\n  ]\n}}\n"
            );
            fs::write(dir.join("sealed-manifest.json"), sealed).unwrap();
        }
        if corpus == "tomont-real" {
            let records = dir.join("construction-records");
            fs::create_dir_all(&records).unwrap();
            let record = format!(
                "{{\n  \"schema\": \"tekmerion.construction-record/1\",\n  \"task\": \"{task}\",\n  \"emitter_reproduces\": true,\n  \"object\": {{\"path\": \"research/dev-corpus/{corpus}/{object}\", \"sha256\": \"{object_sha}\"}},\n  \"statement\": {{\"source\": \"research/dev-corpus/{corpus}/{query}\", \"frozen_sha256\": \"{query_sha}\"}},\n  \"sealed_verdict\": {{\"theorem\": \"{theorem}\", \"status\": \"CHECKED\", \"object_sha256\": \"{object_sha}\", \"conclusion_sha256\": \"{source_sha}\"}},\n  \"evidence\": [{{\"kind\": \"receipt\", \"path\": \"fixture\"}}]\n}}\n"
            );
            fs::write(records.join(format!("{task}.construction.json")), record).unwrap();
        }
        tasks.push(task);
    }
    tasks
}

#[test]
fn t11_121_6_compatibility_census_reports_all_dimensions_and_drift() {
    let tmp = TempDir::new("census");
    create_census_fixture(&tmp.path);
    let emitter = fake_emitter(&tmp.path);
    let report = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    assert_eq!(report.get_str("schema"), Some(census::SCHEMA));
    let rows = report.get("rows").and_then(|v| v.as_arr()).unwrap();
    assert_eq!(rows.len(), 6);
    let record_task = "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT";
    let row = rows
        .iter()
        .find(|r| r.get_str("task") == Some(record_task))
        .expect("construction-record row");
    let compat = row.get("compatibility").unwrap();
    for (dim, expected) in [
        ("constructible_under_original_specification", "yes"),
        ("reproducible_under_original_engine", "yes"),
        ("compatible_with_current_engine", "yes"),
        ("independently_checkable", "yes"),
        ("eligible_for_evidence_reuse", "yes"),
    ] {
        assert_eq!(
            compat.get(dim).and_then(|d| d.get_str("status")),
            Some(expected),
            "dimension {dim}"
        );
        assert!(!compat
            .get(dim)
            .and_then(|d| d.get_str("reason"))
            .unwrap_or("")
            .is_empty());
    }
    let no_record = rows
        .iter()
        .find(|r| r.get_str("task") == Some("arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT"))
        .unwrap();
    let no_compat = no_record.get("compatibility").unwrap();
    assert_eq!(
        no_compat
            .get("reproducible_under_original_engine")
            .and_then(|d| d.get_str("status")),
        Some("unknown")
    );
    assert_eq!(
        no_compat
            .get("eligible_for_evidence_reuse")
            .and_then(|d| d.get_str("status")),
        Some("unknown")
    );
    let counts = report.get("compatibility_counts").unwrap();
    assert_eq!(
        counts
            .get("constructible_under_original_specification")
            .and_then(|c| c.get_i64("yes")),
        Some(6)
    );
    assert_eq!(
        counts
            .get("eligible_for_evidence_reuse")
            .and_then(|c| c.get_i64("yes")),
        Some(1)
    );
    // Automatic drift detection: tamper the source; constructibility flips to no.
    let source = tmp
        .path
        .join("research/dev-corpus/tomont-real/bignum_tomont_real_p384.S");
    fs::write(&source, b"mov x0, xzr\nret\n// tampered\n").unwrap();
    let drifted = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap();
    let drifted_row = drifted
        .get("rows")
        .and_then(|v| v.as_arr())
        .unwrap()
        .iter()
        .find(|r| r.get_str("task") == Some(record_task))
        .unwrap();
    let constructible = drifted_row
        .get("compatibility")
        .and_then(|c| c.get("constructible_under_original_specification"))
        .unwrap();
    assert_eq!(constructible.get_str("status"), Some("no"));
    assert!(constructible
        .get_str("reason")
        .unwrap_or("")
        .contains("source-sha256-mismatch"));
    assert_eq!(
        drifted_row
            .get("compatibility")
            .and_then(|c| c.get("eligible_for_evidence_reuse"))
            .and_then(|d| d.get_str("status")),
        Some("no")
    );
    // Missing/renamed inputs still fail closed.
    let manifest = tmp.path.join("research/dev-corpus/mod/manifest.json");
    let renamed = tmp
        .path
        .join("research/dev-corpus/mod/manifest.json.renamed");
    fs::rename(&manifest, &renamed).unwrap();
    let err = census::build_report(&tmp.path, None, Some(&emitter), 10).unwrap_err();
    assert!(err.contains("missing-input"), "{err}");
}

#[test]
fn t11_121_7_concrete_model_extended_arm_semantics() {
    let run = |lines: &[&str], regs: &[u64], mem: &BTreeMap<u64, u8>| {
        let owned: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        let routine = cc::compile_routine("probe", "arm", &owned).expect("compile");
        let mut registers = regs.to_vec();
        while registers.len() < 31 {
            registers.push(0);
        }
        cc::execute(&routine, &registers, mem, None, None).expect("execute")
    };

    // ldrb + extr big-endian assembly semantics.
    let mut mem = BTreeMap::new();
    for (i, b) in [0x01u8, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]
        .iter()
        .enumerate()
    {
        mem.insert(0x1000 + i as u64, *b);
    }
    let mut regs = vec![0u64; 31];
    regs[1] = 0x1000;
    let exec = run(
        &[
            "ldrb w2, [x1, #7]",
            "extr x3, x2, xzr, #8",
            "ldrb w2, [x1, #6]",
            "extr x3, x2, x3, #8",
            "ret",
        ],
        &regs,
        &mem,
    );
    assert_eq!(exec.registers[3], 0x0708_0000_0000_0000);

    // Shifted add/sub, lsl/lsr, umull, conditional set/negate/invert, mvn/clz.
    let exec = run(
        &[
            "mov x1, #0x100000002",
            "mov x2, #3",
            "umull x3, w1, w2",
            "adds x4, x1, x2",
            "lsl x5, x4, #4",
            "lsr x6, x5, #2",
            "cmp x2, #3",
            "cset x7, eq",
            "csetm x8, ne",
            "mvn x9, x2",
            "clz x10, x2",
            "ret",
        ],
        &[0u64; 31],
        &BTreeMap::new(),
    );
    assert_eq!(exec.registers[3], 2 * 3);
    let expected4 = 0x1_0000_0005u64;
    assert_eq!(exec.registers[4], expected4);
    assert_eq!(exec.registers[5], expected4 << 4);
    assert_eq!(exec.registers[6], (expected4 << 4) >> 2);
    assert_eq!(exec.registers[7], 1);
    assert_eq!(exec.registers[8], 0);
    assert_eq!(exec.registers[9], !3u64);
    assert_eq!(exec.registers[10], 62);

    // SP pre-index/post-index writeback and register-offset memory.
    let mut regs = vec![0u64; 31];
    regs[19] = 0xAAAA;
    regs[20] = 0xBBBB;
    regs[1] = 0x2000;
    regs[2] = 2;
    let mut mem = BTreeMap::new();
    cc::write_memory64(&mut mem, 0x2010, 0xCCCC);
    let exec = run(
        &[
            "stp x19, x20, [sp, #-16]!",
            "ldp x21, x22, [sp], #16",
            "ldr x23, [x1, x2, lsl #3]",
            "ret",
        ],
        &regs,
        &mem,
    );
    assert_eq!(exec.registers[21], 0xAAAA);
    assert_eq!(exec.registers[22], 0xBBBB);
    assert_eq!(exec.registers[23], 0xCCCC);
    assert_eq!(exec.registers[31], 0);

    // Branch rows remain honest refusals.
    let owned = vec!["cbz x0, Ldone".to_string(), "ret".to_string()];
    let error = cc::compile_routine("branch", "arm", &owned).unwrap_err();
    assert_eq!(error.reason, "unsupported-instruction");
    assert!(error.detail.contains("cbz"));
}

#[test]
fn t11_121_7_coverage_report_fixture_and_missing_inputs() {
    let tmp = TempDir::new("coverage");
    let source = tmp.path.join("probe.S");
    fs::write(&source, b"mov x0, xzr\nret\n").unwrap();
    let statement = repo_root()
        .join("research/axis-a/observations/arm__bignum_add_p25519__BIGNUM_ADD_P25519_CORRECT/statement.txt");
    let results = tmp.path.join("results.json");
    let text = format!(
        "{{\"rows\":[{{\"task\":\"arm.probe.PROBE\",\"arch\":\"arm\",\"op\":\"add\",\"inputs\":{{\"source_path\":\"{}\",\"source_present\":true,\"source_sha256\":\"{}\",\"statement_path\":\"{}\",\"object_path\":\"{}\",\"object_present\":true,\"object_sha256\":\"{}\"}},\"instruction_mutation\":{{\"status\":\"refused\",\"refusal\":{{\"reason\":\"concrete-model-unsupported\",\"detail\":\"before\"}}}}}}]}}",
        source.display(),
        sha256::hex(&fs::read(&source).unwrap()),
        statement.display(),
        source.display(),
        sha256::hex(&fs::read(&source).unwrap()),
    );
    fs::write(&results, text).unwrap();
    let report = coverage::build_report(&tmp.path, &results, false).unwrap();
    assert_eq!(
        report.get("schema").and_then(J::as_str),
        Some(coverage::SCHEMA)
    );
    let after = report.get("after").unwrap();
    assert_eq!(after.get("rows_total").and_then(J::as_i64), Some(1));
    assert_eq!(after.get("compile_supported").and_then(J::as_i64), Some(1));
    assert_eq!(after.get("spec_supported").and_then(J::as_i64), Some(1));
    let before = report.get("before").unwrap();
    assert_eq!(before.get("evaluated").and_then(J::as_i64), Some(0));
    // Deterministic.
    let again = coverage::build_report(&tmp.path, &results, false).unwrap();
    assert_eq!(report.dumps_canonical(true), again.dumps_canonical(true));
    // Missing results input fails closed.
    let missing =
        coverage::build_report(&tmp.path, &tmp.path.join("missing.json"), false).unwrap_err();
    assert!(missing.contains("missing-input"), "{missing}");
}

#[test]
fn t11_121_9_priority_ledger_maps_nine_directions_and_continuous_foundations() {
    let root = repo_root();
    let report = ledger::build_report(&root).unwrap();
    assert_eq!(
        report.get("schema").and_then(J::as_str),
        Some(ledger::SCHEMA)
    );
    let order = report.get("priority_order").and_then(J::as_arr).unwrap();
    assert_eq!(order.len(), 9);
    let ids: Vec<String> = order
        .iter()
        .map(|row| row.get("id").and_then(J::as_str).unwrap_or("").to_string())
        .collect();
    for required in [
        "production-snapshots",
        "certified-canonicalisation",
        "bounded-live-state-construction",
        "repair-33-pending-rows",
        "certified-generalisation",
        "integrated-bound-synthesis",
        "dependency-directed-invalidation",
        "dsfb-production-integration",
        "capability-portfolio-execution",
    ] {
        assert!(ids.contains(&required.to_string()), "missing {required}");
    }
    let continuous = report
        .get("continuous_foundations")
        .and_then(J::as_arr)
        .unwrap();
    assert_eq!(continuous.len(), 2);
    let principle = report.get("principle").unwrap();
    assert!(principle
        .get("mathematical_verdict_first")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("mathematical verdict first"));
    assert!(principle
        .get("resource_failure_is_not_mathematical_failure")
        .and_then(J::as_str)
        .unwrap_or("")
        .contains("no_verdict_resource"));
    assert!(ledger::render_markdown(&report).contains("Continuous foundations"));
    let digest = report.get("ledger_digest_sha256").unwrap().as_str();
    assert_eq!(digest.unwrap().len(), 64);
    // Missing evidence fails closed.
    let empty = TempDir::new("ledger-empty");
    let err = ledger::build_report(&empty.path).unwrap_err();
    assert!(err.contains("missing evidence path"), "{err}");
}

#[test]
fn t11_122_3_target_ladder_is_measured_and_labels_hol_pipeline_honestly() {
    let root = repo_root();
    let report = me::run_benchmark(Some(&root)).unwrap();
    let ladder = report.get("target_ladder").unwrap();
    assert_eq!(
        ladder
            .get("targets")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(4)
    );
    let pairs = ladder.get("pairs").and_then(|v| v.as_array()).unwrap();
    assert!(!pairs.is_empty());
    let mut saw_chain_64 = false;
    for pair in pairs {
        let status = pair.get("status").and_then(|v| v.as_str()).unwrap_or("");
        assert!(
            status == "not-achieved-2x"
                || status == "achieved-2x"
                || status == "achieved-10x"
                || status == "achieved-50x"
                || status == "achieved-100x",
            "status {status}"
        );
        assert_eq!(
            pair.get("rust_to_hol_pipeline").and_then(|v| v.as_str()),
            Some("not-measured")
        );
        assert_eq!(
            pair.get("matched_regression_gate")
                .and_then(|g| g.get("pass"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(
            pair.get("baseline_measured")
                .and_then(|v| v.as_u64())
                .unwrap_or(0)
                > 0
        );
        if pair
            .get("matched_obligation")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .contains("liveness.chain_64")
        {
            saw_chain_64 = true;
            assert_eq!(
                pair.get("highest_target_achieved").and_then(|v| v.as_u64()),
                Some(10)
            );
            assert_eq!(
                pair.get("baseline_measured").and_then(|v| v.as_u64()),
                Some(16384)
            );
            assert_eq!(
                pair.get("candidate_measured").and_then(|v| v.as_u64()),
                Some(512)
            );
        }
    }
    assert!(saw_chain_64, "missing chain_64 matched liveness pair");
    let hol = ladder.get("hol_pipeline").unwrap();
    assert_eq!(hol.get("measured").and_then(|v| v.as_bool()), Some(false));
    let summary = ladder.get("summary").unwrap();
    let pairs_total = summary.get("pairs_total").and_then(|v| v.as_i64()).unwrap();
    assert_eq!(pairs_total as usize, pairs.len());
    assert!(
        summary
            .get("achieved_100x")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            >= 1
    );
}
