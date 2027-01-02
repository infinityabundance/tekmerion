//! Ported `tests/test_tomont_memory_diagnosis.py`,
//! `tools/test_session_budget.py`, `tests/test_xcii713_report.py`,
//! `tests/test_xcii708_report.py` and `tests/test_clean_provenance_status.py`
//! (T11.131.8a).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tekmerion::tools::clean_provenance_status as cps;
use tekmerion::tools::json::{self, Json};
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::tomont_memory_diagnosis as tmd;
use tekmerion::tools::xcii713_report;

use crate::support::*;

// ---------------------------------------------------------------------------
// tests/test_tomont_memory_diagnosis.py
// ---------------------------------------------------------------------------

fn write_rss_rows(path: &Path, rows: &[Json]) {
    let text: String = rows
        .iter()
        .map(|row| format!("{}\n", json::encode(row)))
        .collect();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn rss_row(elapsed: f64, epoch: f64, current: i64, peak: i64) -> Json {
    Json::object([
        ("elapsed_s", Json::Num(elapsed)),
        ("epoch_s", Json::Num(epoch)),
        ("memory_current_bytes", Json::Int(current)),
        ("memory_peak_bytes", Json::Int(peak)),
    ])
}

fn pget<'a>(value: &'a PValue, path: &[&str]) -> &'a PValue {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    current
}

#[test]
fn test_tomont_summarize_rss_stages_splits_compile_and_runtime() {
    let tmp = TempDir::new("tomont");
    let log = tmp.path().join("rss.jsonl");
    write_rss_rows(
        &log,
        &[
            rss_row(0.0, 100.0, 2_000_000, 2_000_000),
            rss_row(5.0, 105.0, 200_000_000, 200_000_000),
            rss_row(7.0, 107.0, 340_000_000, 345_000_000),
            rss_row(8.0, 108.0, 40_000_000, 345_000_000),
            rss_row(20.0, 120.0, 270_000_000, 345_000_000),
        ],
    );
    let stage = tmd::summarize_rss_stages(Some(&log), Some(107.5)).unwrap();
    assert_eq!(
        stage.get_str("schema"),
        Some("tekmerion.rss-stage-summary/v1")
    );
    assert_eq!(stage.get_i64("compile_stage_samples"), Some(3));
    assert_eq!(stage.get_i64("runtime_stage_samples"), Some(2));
    assert_eq!(
        stage.get_i64("compile_stage_max_current_bytes"),
        Some(340_000_000)
    );
    assert_eq!(stage.get_i64("compile_stage_peak_bytes"), Some(345_000_000));
    assert_eq!(
        stage.get_i64("runtime_stage_max_current_bytes"),
        Some(270_000_000)
    );
    assert_eq!(
        stage.get_i64("runtime_stage_cumulative_peak_bytes"),
        Some(345_000_000)
    );
    assert_eq!(
        stage.get_i64("first_runtime_sample_peak_bytes"),
        Some(345_000_000)
    );
    assert_eq!(
        stage.get_i64("peak_through_first_runtime_sample_bytes"),
        Some(345_000_000)
    );
    assert_eq!(stage.get_str("peak_stage"), Some("compile"));
    assert_eq!(stage.get_f64("boundary_epoch_s"), Some(107.5));
}

#[test]
fn test_tomont_summarize_rss_stages_runtime_dominated() {
    let tmp = TempDir::new("tomont-rt");
    let log = tmp.path().join("rss.jsonl");
    write_rss_rows(
        &log,
        &[
            rss_row(0.0, 100.0, 200_000_000, 200_000_000),
            rss_row(6.0, 106.0, 250_000_000, 250_000_000),
            rss_row(20.0, 120.0, 280_000_000, 280_000_000),
        ],
    );
    let stage = tmd::summarize_rss_stages(Some(&log), Some(107.0)).unwrap();
    assert_eq!(stage.get_i64("compile_stage_peak_bytes"), Some(250_000_000));
    assert_eq!(
        stage.get_i64("first_runtime_sample_peak_bytes"),
        Some(280_000_000)
    );
    assert_eq!(
        stage.get_i64("peak_through_first_runtime_sample_bytes"),
        Some(280_000_000)
    );
    assert_eq!(
        stage.get_i64("runtime_stage_max_current_bytes"),
        Some(280_000_000)
    );
    assert_eq!(stage.get_str("peak_stage"), Some("runtime_or_unobserved"));
}

#[test]
fn test_tomont_summarize_rss_stages_first_runtime_sample_carries_compile_burst() {
    let tmp = TempDir::new("tomont-burst");
    let log = tmp.path().join("rss_burst.jsonl");
    write_rss_rows(
        &log,
        &[
            rss_row(0.0, 100.0, 2_000_000, 2_000_000),
            rss_row(5.0, 105.0, 216_000_000, 216_000_000),
            rss_row(6.0, 106.0, 60_000_000, 255_000_000),
            rss_row(20.0, 120.0, 267_000_000, 268_000_000),
        ],
    );
    let stage = tmd::summarize_rss_stages(Some(&log), Some(105.5)).unwrap();
    assert_eq!(stage.get_i64("compile_stage_peak_bytes"), Some(216_000_000));
    assert_eq!(
        stage.get_i64("first_runtime_sample_peak_bytes"),
        Some(255_000_000)
    );
    assert_eq!(
        stage.get_i64("peak_through_first_runtime_sample_bytes"),
        Some(255_000_000)
    );
    assert_eq!(
        stage.get_i64("runtime_stage_max_current_bytes"),
        Some(267_000_000)
    );
    assert_eq!(stage.get_str("peak_stage"), Some("runtime_or_unobserved"));
}

#[test]
fn test_tomont_summarize_rss_stages_honest_absence() {
    let tmp = TempDir::new("tomont-absence");
    assert!(tmd::summarize_rss_stages(None, Some(100.0)).is_none());
    assert!(
        tmd::summarize_rss_stages(Some(Path::new("/nonexistent/rss.jsonl")), Some(100.0)).is_none()
    );
    assert!(tmd::summarize_rss_stages(Some(&tmp.path().join("missing.jsonl")), None).is_none());
    let bad = tmp.path().join("bad.jsonl");
    fs::write(&bad, "{not json}\n").unwrap();
    let out = tmd::summarize_rss_stages(Some(&bad), Some(100.0)).unwrap();
    assert!(out.get("error").is_some());
}

#[test]
fn test_tomont_parse_capture_records_stage_attribution_from_exe_mtime() {
    let tmp = TempDir::new("tomont-capture");
    let workdir = tmp.path().join("work");
    let capture = workdir.join("capture");
    fs::create_dir_all(&capture).unwrap();
    let rss_log = workdir.join("rss.jsonl");
    write_rss_rows(
        &rss_log,
        &[
            rss_row(0.0, 1000.0, 2_000_000, 2_000_000),
            rss_row(7.0, 1007.0, 330_000_000, 349_000_000),
            rss_row(20.0, 1020.0, 270_000_000, 349_000_000),
        ],
    );
    fs::write(
        capture.join("verdict.transcript"),
        "sealed: CHECKED: ok\n===VERDICT=== status=checked\n",
    )
    .unwrap();
    let exe = capture.join("sealed.exe");
    fs::write(&exe, b"exe").unwrap();
    let touch = run_os(
        &["touch", "-d", "@1008", exe.to_string_lossy().as_ref()],
        tmp.path(),
        &[],
    );
    assert_eq!(touch.code, 0, "{}", touch.combined());
    fs::write(
        workdir.join("meta.json"),
        format!(
            "{{\"run\":{{\"rss_log\":{}}}}}",
            json::quote_string(&rss_log.to_string_lossy())
        ),
    )
    .unwrap();
    let parsed = tmd::parse_capture(&workdir, &capture);
    let stage = pget(&parsed, &["rss_stage_attribution"]);
    assert!(!matches!(stage, PValue::Null));
    assert_eq!(stage.get_i64("compile_stage_peak_bytes"), Some(349_000_000));
    assert_eq!(
        stage.get_i64("runtime_stage_max_current_bytes"),
        Some(270_000_000)
    );
    assert_eq!(stage.get_str("peak_stage"), Some("compile"));
    assert_eq!(parsed.get_bool("checked"), Some(true));
}

#[test]
fn test_tomont_parse_capture_absent_exe_yields_no_stage_attribution() {
    let tmp = TempDir::new("tomont-noexe");
    let workdir = tmp.path().join("work2");
    let capture = workdir.join("capture");
    fs::create_dir_all(&capture).unwrap();
    let rss_log = workdir.join("rss.jsonl");
    write_rss_rows(&rss_log, &[rss_row(0.0, 1.0, 1, 1)]);
    fs::write(
        workdir.join("meta.json"),
        format!(
            "{{\"run\":{{\"rss_log\":{}}}}}",
            json::quote_string(&rss_log.to_string_lossy())
        ),
    )
    .unwrap();
    let parsed = tmd::parse_capture(&workdir, &capture);
    let stage = pget(&parsed, &["rss_stage_attribution"]);
    assert!(matches!(stage, PValue::Null));
}

#[test]
fn test_tomont_compile_policy_flags_are_known_safe() {
    assert_eq!(tmd::COMPILE_OCAMLPARAM, "_,linscan=1,nodynlink=1,compact=1");
    let tokens: Vec<&str> = tmd::COMPILE_OCAMLPARAM.split(',').collect();
    assert_eq!(tokens[0], "_");
    let rest: BTreeSet<&str> = tokens[1..].iter().copied().collect();
    assert_eq!(
        rest,
        ["linscan=1", "nodynlink=1", "compact=1"]
            .into_iter()
            .collect()
    );
    let mut env = BTreeMap::new();
    env.insert("OCAMLPARAM".to_string(), "_,verbose=1".to_string());
    tmd::apply_compile_memory_policy(&mut env);
    assert_eq!(
        env.get("OCAMLPARAM").map(String::as_str),
        Some("_,verbose=1,_,linscan=1,nodynlink=1,compact=1")
    );
}

// ---------------------------------------------------------------------------
// tools/test_session_budget.py
// ---------------------------------------------------------------------------

const SB_LINE: &str = "kernel_sessions=2 elapsed_s=1.500 max_session_s=1.000 nonzero_rc=1";
const SB_START: &str = "<!-- TEKMERION_HARNESS_SESSIONS -->";
const SB_END: &str = "<!-- END TEKMERION_HARNESS_SESSIONS -->";

fn session_run(ledger_text: &str) -> (TempDir, Run) {
    let tmp = TempDir::new("session-budget");
    let ledger = tmp.path().join("ledger.jsonl");
    fs::write(&ledger, ledger_text).unwrap();
    let run = run_bin(
        "session_budget",
        &[
            "--ledger".to_string(),
            ledger.to_string_lossy().into_owned(),
        ],
    );
    (tmp, run)
}

fn session_summary(text: &str) -> String {
    let (_tmp, run) = session_run(text);
    assert_eq!(run.code, 0, "{}", run.combined());
    run.stdout.trim().to_string()
}

#[test]
fn test_session_budget_jsonl_records() {
    let text = "# comment\n\n{\"elapsed_s\":1.25,\"epoch_s\":10,\"group\":100,\"max_process_vmhwm_kb\":5,\"rc\":0,\"sampled_group_peak_rss_kb\":6}\n{\"elapsed_s\":0.5,\"epoch_s\":11,\"group\":null,\"max_process_vmhwm_kb\":2,\"rc\":2,\"sampled_group_peak_rss_kb\":3}";
    assert_eq!(
        session_summary(text),
        "kernel_sessions=2 elapsed_s=1.750 max_session_s=1.250 nonzero_rc=1"
    );
}

#[test]
fn test_session_budget_tsv_with_header() {
    assert_eq!(
        session_summary("elapsed_s\trc\tepoch_s\n0.125\t0\t1\n0.875\t3\t2\n"),
        "kernel_sessions=2 elapsed_s=1.000 max_session_s=0.875 nonzero_rc=1"
    );
}

#[test]
fn test_session_budget_key_value_records() {
    assert_eq!(
        session_summary("elapsed_s=0.2 rc=0 group=7\nelapsed_s=0.8 rc=1 group=8\n"),
        "kernel_sessions=2 elapsed_s=1.000 max_session_s=0.800 nonzero_rc=1"
    );
}

#[test]
fn test_session_budget_empty_ledger() {
    assert_eq!(
        session_summary(""),
        "kernel_sessions=0 elapsed_s=0.000 max_session_s=0.000 nonzero_rc=0"
    );
}

#[test]
fn test_session_budget_rounding_to_three_places() {
    assert!(
        session_summary("{\"elapsed_s\":0.0004,\"rc\":0}\n{\"elapsed_s\":0.0004,\"rc\":0}\n")
            .contains("elapsed_s=0.001")
    );
}

#[test]
fn test_session_budget_malformed_json_rejected() {
    let (_tmp, run) = session_run("{\"elapsed_s\":\n");
    assert_ne!(run.code, 0);
}

#[test]
fn test_session_budget_negative_elapsed_rejected() {
    let (_tmp, run) = session_run("{\"elapsed_s\":-1,\"rc\":0}\n");
    assert_ne!(run.code, 0);
}

#[test]
fn test_session_budget_missing_elapsed_rejected() {
    let (_tmp, run) = session_run("{\"rc\":0}\n");
    assert_ne!(run.code, 0);
}

fn session_receipt_cmd(ledger: &str, receipt: &Path, check: bool) -> Run {
    let tmp = TempDir::new("session-receipt-ledger");
    let ledger_path = tmp.path().join("ledger.jsonl");
    fs::write(&ledger_path, ledger).unwrap();
    let mut args = vec![
        "--ledger".to_string(),
        ledger_path.to_string_lossy().into_owned(),
        "--receipt".to_string(),
        receipt.to_string_lossy().into_owned(),
    ];
    if check {
        args.push("--check".to_string());
    }
    run_bin("session_budget", &args)
}

fn sb_ledger_for_line() -> &'static str {
    "{\"elapsed_s\":1.0,\"rc\":1}\n{\"elapsed_s\":0.5,\"rc\":0}\n"
}

#[test]
fn test_session_budget_append_preserves_prose_and_is_idempotent() {
    let tmp = TempDir::new("session-append");
    let receipt = tmp.path().join("receipt.md");
    let existing = "# Receipt\n\nExisting prose stays.\n";
    fs::write(&receipt, existing).unwrap();
    let once = session_receipt_cmd(sb_ledger_for_line(), &receipt, false);
    assert_eq!(once.code, 0, "{}", once.combined());
    let text_once = fs::read_to_string(&receipt).unwrap();
    assert!(text_once.starts_with(existing));
    assert!(text_once.contains(SB_START));
    assert!(text_once.contains(SB_LINE));
    let twice = session_receipt_cmd(sb_ledger_for_line(), &receipt, false);
    assert_eq!(twice.code, 0, "{}", twice.combined());
    assert_eq!(fs::read_to_string(&receipt).unwrap(), text_once);
}

#[test]
fn test_session_budget_update_only_between_markers() {
    let tmp = TempDir::new("session-markers");
    let receipt = tmp.path().join("receipt.md");
    let existing = format!("# Title\n\nBefore.\n\n{SB_START}\nold line\n{SB_END}\n\nAfter.\n");
    fs::write(&receipt, &existing).unwrap();
    let run = session_receipt_cmd(sb_ledger_for_line(), &receipt, false);
    assert_eq!(run.code, 0, "{}", run.combined());
    let updated = fs::read_to_string(&receipt).unwrap();
    assert!(updated.contains("Before."));
    assert!(updated.contains("After."));
    assert!(!updated.contains("old line"));
    assert_eq!(updated.matches(SB_START).count(), 1);
}

#[test]
fn test_session_budget_missing_end_marker_refused() {
    let tmp = TempDir::new("session-noend");
    let receipt = tmp.path().join("receipt.md");
    fs::write(&receipt, format!("{SB_START}\nline\n")).unwrap();
    let run = session_receipt_cmd(sb_ledger_for_line(), &receipt, false);
    assert_ne!(run.code, 0);
}

#[test]
fn test_session_budget_duplicate_markers_refused() {
    let tmp = TempDir::new("session-dup");
    let receipt = tmp.path().join("receipt.md");
    let block = format!("{SB_START}\n{SB_LINE}\n{SB_END}\n\n");
    fs::write(&receipt, format!("{block}{block}")).unwrap();
    let run = session_receipt_cmd(sb_ledger_for_line(), &receipt, false);
    assert_ne!(run.code, 0);
}

#[test]
fn test_session_budget_update_and_check_round_trip() {
    let tmp = TempDir::new("session-roundtrip");
    let receipt = tmp.path().join("receipt.md");
    fs::write(&receipt, "# Receipt\n\nProse.\n").unwrap();
    let update = session_receipt_cmd(sb_ledger_for_line(), &receipt, false);
    assert_eq!(update.code, 0, "{}", update.combined());
    let check = session_receipt_cmd(sb_ledger_for_line(), &receipt, true);
    assert_eq!(check.code, 0, "{}", check.combined());
    let mismatch = session_receipt_cmd("{\"elapsed_s\":0.5,\"rc\":0}\n", &receipt, true);
    assert_ne!(mismatch.code, 0);
    let text = fs::read_to_string(&receipt).unwrap();
    assert!(text.contains(SB_LINE));
    assert!(text.starts_with("# Receipt\n\nProse.\n"));
}

#[test]
fn test_session_budget_cli_update_and_check() {
    let tmp = TempDir::new("session-cli");
    let ledger = tmp.path().join("ledger.jsonl");
    let receipt = tmp.path().join("receipt.md");
    fs::write(
        &ledger,
        "{\"elapsed_s\":0.25,\"rc\":0}\n{\"elapsed_s\":0.75,\"rc\":2}\n",
    )
    .unwrap();
    let update = run_bin(
        "session_budget",
        &[
            "--ledger".to_string(),
            ledger.to_string_lossy().into_owned(),
            "--receipt".to_string(),
            receipt.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(update.code, 0, "{}", update.combined());
    assert_eq!(
        update.stdout.trim(),
        "kernel_sessions=2 elapsed_s=1.000 max_session_s=0.750 nonzero_rc=1"
    );
    let check = run_bin(
        "session_budget",
        &[
            "--ledger".to_string(),
            ledger.to_string_lossy().into_owned(),
            "--receipt".to_string(),
            receipt.to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(check.code, 0, "{}", check.combined());
    fs::write(&ledger, "{\"elapsed_s\":0.5,\"rc\":0}\n").unwrap();
    let drift = run_bin(
        "session_budget",
        &[
            "--ledger".to_string(),
            ledger.to_string_lossy().into_owned(),
            "--receipt".to_string(),
            receipt.to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(drift.code, 1, "{}", drift.combined());
}

// ---------------------------------------------------------------------------
// tests/test_xcii713_report.py
// ---------------------------------------------------------------------------

#[test]
fn test_xcii713_report_regenerates_byte_for_byte() {
    let root = repo_root();
    let x713 = root.join("research/experiments/xcii713");
    let built = xcii713_report::build_document(&root).unwrap();
    let committed_json = fs::read_to_string(x713.join("report.json")).unwrap();
    let rendered = xcii713_report::render_json(&built.document);
    assert_eq!(parse_json_text(&rendered), parse_json_text(&committed_json));
    assert_eq!(rendered, committed_json);
    assert_eq!(
        fs::read_to_string(x713.join("report.md")).unwrap(),
        built.markdown
    );
}

#[test]
fn test_xcii713_report_binds_captured_carry_bound_digest() {
    let root = repo_root();
    let built = xcii713_report::build_document(&root).unwrap();
    let demo = built.document.get("demo").unwrap();
    let fields = demo.get("fields").unwrap();
    assert_eq!(
        demo.get("body_sha256").and_then(|v| v.as_str()),
        fields
            .get("report_canonical_sha256")
            .and_then(|v| v.as_str())
    );
    assert_eq!(fields.get("closed").and_then(|v| v.as_str()), Some("true"));
    assert_eq!(fields.get("minimal").and_then(|v| v.as_str()), Some("true"));
    assert_eq!(
        fields.get("relationships").and_then(|v| v.as_str()),
        Some("1")
    );
    assert_eq!(
        fields.get("lifted_equations").and_then(|v| v.as_str()),
        Some("6")
    );
    assert_eq!(
        fields.get("carry_recursions").and_then(|v| v.as_str()),
        Some("5")
    );
}

// ---------------------------------------------------------------------------
// tests/test_xcii708_report.py
// ---------------------------------------------------------------------------

fn json_path<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .unwrap_or_else(|| panic!("missing path {}", path.join(".")));
    }
    current
}

#[test]
fn test_xcii708_report_reproduces_deterministically() {
    // The committed xcii708 report was refreshed to the native source path in
    // T11.131.8 (the historical receipt records the earlier Python `--check`
    // MISMATCH rc=1). The native renderer is deterministic; `--check` now
    // confirms the committed JSON and Markdown are current.
    let first = tekmerion::tools::xcii708_report::build_report(&repo_root()).unwrap();
    let second = tekmerion::tools::xcii708_report::build_report(&repo_root()).unwrap();
    assert_eq!(
        tekmerion::tools::xcii708_report::render_json(&first),
        tekmerion::tools::xcii708_report::render_json(&second)
    );
    assert_eq!(
        tekmerion::tools::xcii708_report::render_md(&first),
        tekmerion::tools::xcii708_report::render_md(&second)
    );
    let run = run_bin("experiment_xcii708_report", &["--check".to_string()]);
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(run.stdout.contains("report: OK"), "{}", run.stdout);
    assert!(repo_root()
        .join("research/experiments/xcii708/report.md")
        .is_file());
}

#[test]
fn test_xcii708_measured_scaling_values_match_xcii695() {
    let report = parse_json_file(&repo_root().join("research/experiments/xcii708/report.json"));
    let scaling = parse_json_file(&repo_root().join("research/experiments/xcii695/scaling.json"));
    let measured = json_path(&report, &["scaling_measured"]);
    let widths = measured.get_array("widths").unwrap();
    let ns: Vec<i64> = widths.iter().map(|row| row.get_i64("n").unwrap()).collect();
    assert_eq!(ns, vec![4, 5, 6, 7, 8, 9]);
    let scaling_rows: BTreeMap<i64, &Json> = scaling
        .get_array("widths")
        .unwrap()
        .iter()
        .map(|row| (row.get_i64("n").unwrap(), row))
        .collect();
    for row in widths {
        let n = row.get_i64("n").unwrap();
        let source = scaling_rows.get(&n).unwrap();
        assert_eq!(row.get_i64("peak_rss_kb"), source.get_i64("peak_rss_kb"));
        assert_eq!(row.get_str("cap"), source.get_str("cap"));
        assert_eq!(
            row.get_i64("answer_bytes"),
            json_path(source, &["tactic"]).get_i64("bytes")
        );
    }
    let local = scaling
        .get_array("consecutive_ratios")
        .unwrap()
        .iter()
        .find(|item| item.get_i64("from") == Some(8) && item.get_i64("to") == Some(9))
        .unwrap();
    assert_eq!(
        measured.get("local_exponent_8_to_9").and_then(Json::as_f64),
        local.get("local_exponent").and_then(Json::as_f64)
    );
}

#[test]
fn test_xcii708_no_invented_rsa_memory_claim() {
    let report = parse_json_file(&repo_root().join("research/experiments/xcii708/report.json"));
    let extrapolation = json_path(&report, &["extrapolation_honesty"]);
    assert!(extrapolation
        .get("rsa_memory_claim")
        .map(Json::is_null)
        .unwrap_or(false));
    assert!(extrapolation
        .get_str("rsa_memory_claim_status")
        .unwrap()
        .contains("not made"));
    for item in extrapolation.get_array("illustrative_ratios_only").unwrap() {
        assert_eq!(
            item.get_str("status"),
            Some("hypothetical_unmeasured_not_a_memory_prediction")
        );
    }
    let md =
        fs::read_to_string(repo_root().join("research/experiments/xcii708/report.md")).unwrap();
    assert!(!md.contains("predicted RSA memory"));
}

#[test]
fn test_xcii708_preloaded_image_is_wall_time_only() {
    let report = parse_json_file(&repo_root().join("research/experiments/xcii708/report.json"));
    let pre = json_path(&report, &["preloaded_image"]);
    assert_eq!(
        pre.get("baseline_commit_helper_load_elapsed_s")
            .and_then(Json::as_f64),
        Some(643.404)
    );
    assert_eq!(
        pre.get("preloaded_image_elapsed_s").and_then(Json::as_f64),
        Some(47.366)
    );
    assert_eq!(
        pre.get_i64("baseline_commit_helper_load_peak_rss_kb"),
        Some(40236)
    );
    assert_eq!(pre.get_i64("preloaded_image_peak_rss_kb"), Some(40068));
    assert!(pre
        .get_str("interpretation")
        .unwrap()
        .contains("wall time only"));
}

#[test]
fn test_xcii708_prototype_counts_and_scope() {
    let report = parse_json_file(&repo_root().join("research/experiments/xcii708/report.json"));
    let proto = json_path(&report, &["compact_certificate_prototype"]);
    let concrete: Vec<i64> = proto
        .get_array("concrete_widths")
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    assert_eq!(concrete, vec![4, 5, 6, 7, 8, 9]);
    let structural: Vec<i64> = proto
        .get_array("structural_only_widths")
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    assert_eq!(structural, (10..17).collect::<Vec<_>>());
    assert_eq!(proto.get_bool("kernel_proofs_run"), Some(false));
    assert!(proto
        .get("measured_rsa_memory")
        .map(Json::is_null)
        .unwrap_or(false));
    let widths: BTreeMap<i64, &Json> = proto
        .get_array("widths")
        .unwrap()
        .iter()
        .map(|row| (row.get_i64("width").unwrap(), row))
        .collect();
    for width in 4..=16i64 {
        let row = widths.get(&width).unwrap();
        assert_eq!(row.get_i64("local_steps"), Some(width * width));
        assert_eq!(row.get_i64("links"), Some(width * (width - 1)));
        assert_eq!(row.get_i64("max_live_boundaries"), Some(1));
        assert_eq!(row.get_i64("retained_derived_theorems"), Some(0));
        assert_eq!(row.get_str("checked"), Some("yes"));
    }
    let refusals = proto.get("refusal_demonstrations").unwrap();
    for key in [
        "refusal_missing_link",
        "refusal_overbroad_link",
        "refusal_carry_mismatch",
        "refusal_weight_mismatch",
        "refusal_modulus_mismatch",
    ] {
        assert!(refusals.get(key).is_some(), "{key}");
    }
}

#[test]
fn test_xcii708_boundary_audit_is_clean() {
    let report = parse_json_file(&repo_root().join("research/experiments/xcii708/report.json"));
    let boundary = json_path(&report, &["arith_boundary"]);
    assert_eq!(boundary.get_str("check"), Some("ok"));
    assert!(boundary.get_array("refusals").unwrap().is_empty());
    assert!(
        json_path(boundary, &["emit"])
            .get_i64("proof_string_blocks")
            .unwrap()
            > 0
    );
    let modules = boundary.get_obj("dedicated_modules").unwrap();
    assert!(modules.contains_key("src/tools/arith_derive/compact_certificate.rs"));
}

// ---------------------------------------------------------------------------
// tests/test_clean_provenance_status.py
// ---------------------------------------------------------------------------

const CPS_TASK_INCLUDED: &str = "x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT";
const CPS_TASK_EXCLUDED_MIXED: &str = "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT";

fn cps_fixture() -> TempDir {
    let tmp = TempDir::new("cps");
    let root = tmp.path();
    for rel in [
        cps::COVERAGE_REL,
        cps::ROWS_REL,
        cps::MAP_REL,
        cps::SCANNER_REPORT_REL,
        cps::STRICT_STATUS_REL,
        cps::REPORT_JSON_REL,
        cps::REPORT_MD_REL,
        "research/decisions/0002-constructor-development-without-human-proofs.md",
    ] {
        copy_file(&repo_root().join(rel), &root.join(rel));
    }
    copy_dir(
        &repo_root().join("research/axis-a/construction-records"),
        &root.join("research/axis-a/construction-records"),
    );
    tmp
}

fn pv_list<'a>(value: &'a PValue, key: &str) -> &'a [PValue] {
    value
        .get_arr(key)
        .unwrap_or_else(|| panic!("missing array {key}"))
}

#[test]
fn test_clean_provenance_exact_counts_and_third_headline() {
    let report = cps::derive_status(&repo_root()).unwrap();
    let c = report.get("counts").unwrap();
    assert_eq!(c.get_i64("official_accepted_rows"), Some(293));
    assert_eq!(c.get_i64("strict_self_contained_accepted"), Some(260));
    assert_eq!(c.get_i64("strict_pending_repair"), Some(33));
    // The committed template-provenance rows resolve the construction-receipt
    // commit for the admitted post-lock rows (17 post-lock rows: 1 included
    // clean row + 16 excluded rows).
    assert_eq!(c.get_i64("post_lock_rows_exact_boundary"), Some(17));
    assert_eq!(c.get_i64("included_rows"), Some(1));
    assert_eq!(c.get_i64("excluded_post_lock_rows"), Some(16));
    assert_eq!(c.get_i64("unmatched_rows_classified"), Some(171));
    assert_eq!(c.get_i64("unmatched_rows_unresolved"), Some(8));
    assert_eq!(report.get_str("schema"), Some(cps::SCHEMA));
    assert_eq!(
        report.get("rule").unwrap().get_str("id"),
        Some(cps::RULE_ID)
    );
    assert_eq!(
        report.get_bool("separate_from_official_coverage"),
        Some(true)
    );
    assert_eq!(
        report.get_bool("separate_from_strict_self_containment"),
        Some(true)
    );
    assert_eq!(
        report.get_bool("independently_constructed_claim"),
        Some(false)
    );
    assert_eq!(report.get_bool("goal_metric"), Some(true));
    assert_eq!(report.get_bool("coverage_mutated"), Some(false));
    let lock = report.get("lock").unwrap();
    assert_eq!(
        lock.get_str("commit"),
        Some("84b59dba7e3a9e0da6092d7e91d288789f340dd4")
    );
    assert_eq!(lock.get_str("timestamp"), Some("2026-12-16T10:42:19Z"));
    let third = report.get("third_headline").unwrap();
    let tasks: Vec<&str> = pv_list(third, "tasks")
        .iter()
        .filter_map(PValue::as_str)
        .collect();
    assert_eq!(tasks, vec![CPS_TASK_INCLUDED]);
    assert!(report
        .get_str("headline")
        .unwrap()
        .contains("1 post-lock clean-provenance self-contained accepted"));
    let included = pv_list(&report, "included_rows");
    assert_eq!(included.len(), 1);
}

#[test]
fn test_clean_provenance_included_row_and_exclusions() {
    let report = cps::derive_status(&repo_root()).unwrap();
    let row = &pv_list(&report, "included_rows")[0];
    assert_eq!(row.get_str("task"), Some(CPS_TASK_INCLUDED));
    assert_eq!(
        row.get_str("origin_exposure_summary"),
        Some("post-lock-no-human-proof-recorded")
    );
    let classes: Vec<&str> = pv_list(row, "origin_exposure_classes")
        .iter()
        .filter_map(PValue::as_str)
        .collect();
    assert_eq!(classes, vec!["post-lock-no-human-proof-recorded"]);
    assert_eq!(row.get_str("self_contained_status"), Some("self_contained"));
    assert_eq!(row.get_bool("strict_admission_eligible"), Some(true));
    assert_eq!(row.get_str("construction_lock_relation"), Some("post-lock"));
    assert_eq!(
        row.get_str("construction_receipt"),
        Some("research/receipts/xcii682-deamont-admission.md")
    );
    assert_eq!(
        row.get_str("construction_record_exposure_class"),
        Some("development-exposed")
    );
    assert_eq!(
        row.get_str("construction_record_human_proof_consulted"),
        Some("no")
    );
    let excluded_rows = pv_list(&report, "excluded_post_lock_rows");
    let excluded: BTreeMap<&str, &PValue> = excluded_rows
        .iter()
        .map(|row| (row.get_str("task").unwrap(), row))
        .collect();
    let expected: BTreeSet<&str> = [
        "arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
        "arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
        "arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT",
        "arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
        "arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT",
        "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT",
        "x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT",
        "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT",
        "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT",
        "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT",
        "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT",
        "x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT",
        "x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT",
        "x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT",
        "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT",
        "x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT",
    ]
    .into_iter()
    .collect();
    assert_eq!(excluded.keys().copied().collect::<BTreeSet<_>>(), expected);
    let reasons: Vec<&str> = pv_list(excluded[CPS_TASK_EXCLUDED_MIXED], "exclusion_reasons")
        .iter()
        .filter_map(PValue::as_str)
        .collect();
    assert!(reasons.iter().any(|reason| reason.contains("mixed")));
    assert!(reasons
        .iter()
        .any(|reason| reason.contains("consulted-proof-derived")));
    let sens = report.get("lock_boundary_sensitivity").unwrap();
    assert_eq!(sens.get_i64("post_lock_rows"), Some(5));
    assert_eq!(sens.get_i64("included_rows"), Some(1));
    assert_eq!(sens.get_i64("excluded_rows"), Some(4));
    let cal_tasks: BTreeSet<&str> = pv_list(sens, "calendar_excluded")
        .iter()
        .filter_map(|row| row.get_str("task"))
        .collect();
    assert!(cal_tasks.contains(CPS_TASK_EXCLUDED_MIXED));
    assert!(cal_tasks.contains("x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT"));
}

fn cps_tool(root: &Path, args: &[&str]) -> Run {
    let mut full = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    full.extend(args.iter().map(|s| s.to_string()));
    run_bin("clean_provenance_status", &full)
}

#[test]
fn test_clean_provenance_write_check_deterministic_and_detects_drift() {
    let tmp = cps_fixture();
    let root = tmp.path();
    let first = cps_tool(root, &["--write"]);
    assert_eq!(first.code, 0, "{}", first.combined());
    assert!(first.stdout.contains("included=1"));
    assert!(first.stdout.contains(CPS_TASK_INCLUDED));
    let json_path = root.join(cps::REPORT_JSON_REL);
    let md_path = root.join(cps::REPORT_MD_REL);
    let j1 = fs::read(&json_path).unwrap();
    let m1 = fs::read(&md_path).unwrap();
    let second = cps_tool(root, &["--write"]);
    assert_eq!(second.code, 0, "{}", second.combined());
    assert_eq!(fs::read(&json_path).unwrap(), j1);
    assert_eq!(fs::read(&md_path).unwrap(), m1);
    let check = cps_tool(root, &["--check"]);
    assert_eq!(check.code, 0, "{}", check.combined());
    assert!(check.stdout.contains("clean_provenance_status: OK"));
    assert!(check.stdout.contains("included=1"));
    let mut md = fs::read_to_string(&md_path).unwrap();
    md.push_str("drift\n");
    fs::write(&md_path, md).unwrap();
    let drift = cps_tool(root, &["--check"]);
    assert_eq!(drift.code, 1, "{}", drift.combined());
    assert!(drift.stderr.contains("DRIFT"));
}

fn mutate_json(path: &Path, mutate: impl FnOnce(&mut Json)) {
    let mut doc = parse_json_file(path);
    mutate(&mut doc);
    fs::write(path, json::encode(&doc)).unwrap();
}

#[test]
fn test_clean_provenance_fail_closed_on_missing_or_malformed_inputs() {
    let tmp = cps_fixture();
    let root = tmp.path();
    fs::remove_file(root.join(cps::SCANNER_REPORT_REL)).unwrap();
    assert!(cps::derive_status(root).is_err());
    let proc = cps_tool(root, &["--check"]);
    assert_eq!(proc.code, 2, "{}", proc.combined());
    assert!(proc.stderr.contains("REFUSED"));

    let tmp = cps_fixture();
    let root = tmp.path();
    mutate_json(&root.join(cps::ROWS_REL), |doc| {
        if let Some(rows) = doc.get_mut("rows").and_then(Json::as_array_mut) {
            rows.remove(0);
        }
    });
    assert!(cps::derive_status(root).is_err());

    let tmp = cps_fixture();
    let root = tmp.path();
    mutate_json(&root.join(cps::ROWS_REL), |doc| {
        if let Some(scope) = doc.get_mut("scope") {
            if let Some(lock) = scope.get_mut("lock") {
                if let Some(obj) = lock.as_obj_mut() {
                    obj.insert("history_status".into(), Json::Str("unknown".into()));
                }
            }
        }
    });
    assert!(cps::derive_status(root).is_err());

    let tmp = cps_fixture();
    let root = tmp.path();
    mutate_json(&root.join(cps::SCANNER_REPORT_REL), |doc| {
        if let Some(rows) = doc.get_mut("rows").and_then(Json::as_array_mut) {
            for row in rows.iter_mut() {
                if row.get_str("task") == Some(CPS_TASK_INCLUDED) {
                    if let Some(obj) = row.as_obj_mut() {
                        obj.insert("status".into(), Json::Str("unbound".into()));
                        obj.insert(
                            "unbound_identifiers".into(),
                            Json::array([Json::object([
                                ("name", Json::Str("x".into())),
                                ("occurrences", Json::Int(1)),
                            ])]),
                        );
                    }
                }
            }
        }
    });
    let report = cps::derive_status(root).unwrap();
    let counts = report.get("counts").unwrap();
    assert_eq!(counts.get_i64("included_rows"), Some(0));
    assert_eq!(counts.get_i64("post_lock_rows_exact_boundary"), Some(17));
    assert_eq!(counts.get_i64("excluded_post_lock_rows"), Some(17));
}

#[test]
fn test_clean_provenance_no_mutation_of_protected_inputs() {
    let protected = [
        "research/axis-a/coverage.csv",
        "research/axis-a/coverage-summary.json",
        "research/axis-a/answer-self-containment.json",
        "research/axis-a/self-containment-admission-status.json",
        "research/axis-a/template-provenance-rows.json",
        "research/axis-a/template-provenance.json",
        "research/axis-a/evidence-dimensions.csv",
    ];
    let before: BTreeMap<&str, String> = protected
        .iter()
        .map(|rel| (*rel, sha256_file(&repo_root().join(rel))))
        .collect();
    let _ = cps::derive_status(&repo_root()).unwrap();
    let proc = cps_tool(&repo_root(), &["--check"]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    for rel in protected {
        assert_eq!(
            sha256_file(&repo_root().join(rel)),
            before[rel],
            "{rel} mutated"
        );
    }
}

#[test]
fn test_clean_provenance_dashboard_claims_and_committed_reports() {
    let root = repo_root();
    let dash = parse_json_file(&root.join("research/dashboard.json"));
    let clean = dash.get("clean_provenance").unwrap();
    assert_eq!(clean.get_i64("count"), Some(1));
    let tasks: Vec<&str> = clean
        .get_array("tasks")
        .unwrap()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    assert_eq!(tasks, vec![CPS_TASK_INCLUDED]);
    let headline = "1 post-lock clean-provenance self-contained accepted";
    assert!(clean.get_str("headline").unwrap().contains(headline));
    assert_eq!(
        clean.get_bool("separate_from_official_coverage"),
        Some(true)
    );
    assert_eq!(
        clean.get_bool("separate_from_strict_self_containment"),
        Some(true)
    );
    assert_eq!(
        clean.get_bool("independently_constructed_claim"),
        Some(false)
    );
    assert_eq!(clean.get_bool("goal_metric"), Some(true));
    assert!(fs::read_to_string(root.join("research/DASHBOARD.md"))
        .unwrap()
        .contains(headline));
    let claims = fs::read_to_string(root.join("research/CLAIMS.md")).unwrap();
    assert!(claims.contains(headline));
    assert!(claims.contains("260 self-contained accepted + 33 pending repair"));
    assert!(claims.contains("293 / 898"));
    let dash_check = run_bin("research_dashboard", &["--check".to_string()]);
    assert_eq!(dash_check.code, 0, "{}", dash_check.combined());
    let tool_check = cps_tool(&root, &["--check"]);
    assert_eq!(tool_check.code, 0, "{}", tool_check.combined());
}
