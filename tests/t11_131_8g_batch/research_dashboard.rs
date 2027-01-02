//! Native port of `tools/test_research_dashboard.py` (13 tests).
//!
//! Exercises the native `research_dashboard` module and CLI over the committed
//! canonical sources and bounded temporary copies with deliberate drift.
//! Counts are derived from the committed census/dashboard status documents
//! rather than hardcoded live numbers. No Python runtime is invoked.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::J;
use tekmerion::tools::research_dashboard as rd;

use crate::support::*;

const COPY_FILES: [&str; 47] = [
    "research/axis-a/coverage-summary.json",
    "research/axis-a/coverage.csv",
    "research/axis-a/answer-self-containment.json",
    "research/axis-a/self-containment-admission-status.json",
    "research/axis-a/clean-provenance-status.json",
    "research/axis-a/template-provenance-rows.json",
    "research/axis-a/template-provenance.json",
    "research/axis-a/current-emission.csv",
    "research/axis-a/evidence-dimensions.csv",
    "research/axis-a/evidence-record-completeness.json",
    "research/axis-a/construction-exposure.json",
    "research/axis-a/disclosed-development-allowlist.json",
    "research/axis-a/sealed-reserve.json",
    "research/axis-a/sealed-reserve-spent.json",
    "research/sealed/reserve1/preregistration.json",
    "research/sealed/reserve2/preregistration.json",
    "research/sealed/reserve3/preregistration.json",
    "research/sealed/reserve3/attempt2/preregistration.json",
    "research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule_finalised.json",
    "research/axis-a/bridge-dependencies.json",
    "research/axis-a/construction-records/hand-choices.csv",
    "research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT.construction.json",
    "research/axis-a/construction-records/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.construction.json",
    "research/axis-a/construction-records/arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT.construction.json",
    "research/axis-a/construction-records/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.construction.json",
    "research/axis-a/construction-records/schema.json",
    "TODO.md",
    "research/DASHBOARD.md",
    "research/dashboard.json",
    "research/CLAIMS.md",
];

fn make_temp_root(tag: &str) -> TempDir {
    let tmp = TempDir::new(tag);
    let repo = repo_root();
    for rel in COPY_FILES {
        copy_file(&repo.join(rel), &tmp.path().join(rel));
    }
    // Drift: TODO.md was split into research/todo-open and research/todo-archive
    // after the Python test's COPY_FILES list was written; derive_metrics reads
    // those directories for the priority item (T11.105.8) and open summary, so
    // the temporary root must mirror them too.
    for dir in ["research/todo-open", "research/todo-archive"] {
        copy_dir(&repo.join(dir), &tmp.path().join(dir));
    }
    tmp
}

fn run_dash(root: &Path, args: &[&str]) -> Run {
    let mut argv: Vec<String> = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    run_bin("research_dashboard", &argv)
}

fn metrics(root: &Path) -> PValue {
    rd::derive_metrics(root).unwrap_or_else(|error| panic!("derive_metrics failed: {error}"))
}

fn sum_obj_i64(value: &PValue) -> i64 {
    value
        .as_obj()
        .unwrap_or_else(|| panic!("expected object, got {value:?}"))
        .iter()
        .map(|(_, item)| item.as_i64().unwrap_or(0))
        .sum()
}

fn row_starting<'a>(rows: &'a [Vec<String>], prefix: &str) -> &'a Vec<String> {
    rows.iter()
        .find(|row| {
            row.first()
                .map(|name| name.starts_with(prefix))
                .unwrap_or(false)
        })
        .unwrap_or_else(|| panic!("missing metric row starting with {prefix}"))
}

fn find_row<'a>(rows: &'a [Vec<String>], exact: &str) -> &'a Vec<String> {
    rows.iter()
        .find(|row| row.first().map(String::as_str) == Some(exact))
        .unwrap_or_else(|| panic!("missing metric row {exact}"))
}

#[test]
fn rendering_is_deterministic_and_relative() {
    let repo = repo_root();
    let m1 = metrics(&repo);
    let m2 = metrics(&repo);
    assert_eq!(rd::render_dashboard(&m1), rd::render_dashboard(&m2));
    assert_eq!(rd::render_json(&m1), rd::render_json(&m2));
    assert_eq!(rd::render_claims_block(&m1), rd::render_claims_block(&m2));
    let rendered = format!(
        "{}{}{}",
        rd::render_dashboard(&m1),
        rd::render_json(&m1),
        rd::render_claims_block(&m1)
    );
    assert!(
        !rendered.contains(&*repo.to_string_lossy()),
        "rendered dashboard leaked absolute repo path {}",
        repo.display()
    );
    let summary = parse_pv_file(&repo.join("research/axis-a/coverage-summary.json"));
    let coverage = pv_path(&m1, &["coverage"]);
    assert_eq!(
        pv_i64(coverage, &["accepted"]),
        pv_i64(&summary, &["official_accepted"])
    );
    assert_eq!(
        pv_i64(coverage, &["unsupported"]),
        pv_i64(&summary, &["unsupported"])
    );
    assert_eq!(
        sum_obj_i64(pv_path(&m1, &["emission", "matches"])),
        pv_i64(&m1, &["emission", "rows"])
    );
    assert_eq!(
        sum_obj_i64(pv_path(
            &m1,
            &["evidence", "counts", "independently_constructed"]
        )),
        pv_i64(&m1, &["evidence", "rows"])
    );
}

#[test]
fn strict_self_containment_headline_and_fail_closed() {
    let repo = repo_root();
    let m = metrics(&repo);
    let strict = pv_path(&m, &["strict_self_containment"]);
    let status =
        parse_pv_file(&repo.join("research/axis-a/self-containment-admission-status.json"));
    let summary = pv_path(&status, &["summary"]);
    assert_eq!(
        pv_i64(strict, &["official_accepted_rows"]),
        pv_i64(pv_path(&m, &["coverage"]), &["accepted"])
    );
    assert_eq!(
        pv_i64(strict, &["official_accepted_rows"]),
        pv_i64(summary, &["official_accepted_rows"])
    );
    assert_eq!(
        pv_i64(strict, &["self_contained_accepted"]),
        pv_i64(summary, &["self_contained_accepted"])
    );
    assert_eq!(
        pv_i64(strict, &["pending_repair_unbound"]),
        pv_i64(summary, &["pending_repair_unbound"])
    );
    assert_eq!(
        pv_i64(strict, &["strict_admission_eligible_rows"]),
        pv_i64(summary, &["strict_admission_eligible_rows"])
    );
    assert_eq!(
        pv_i64(strict, &["strict_admission_ineligible_rows"]),
        pv_i64(summary, &["strict_admission_ineligible_rows"])
    );
    assert_eq!(
        pv_str(strict, &["strict_headline"]),
        pv_str(summary, &["strict_headline"])
    );
    assert_eq!(
        pv_str(strict, &["official_coverage_headline"]),
        pv_str(pv_path(summary, &["official_coverage"]), &["headline"])
    );
    let rows = rd::metric_rows(&m);
    let row = row_starting(&rows, "Strict self-containment");
    assert!(
        row[1].contains(pv_str(strict, &["strict_headline"])),
        "{}",
        row[1]
    );
    assert!(
        format!("{}{}", row[1], row[2]).contains("existing rows"),
        "{} {}",
        row[1],
        row[2]
    );

    let tmp = make_temp_root("dash-strict");
    let path = tmp
        .path()
        .join("research/axis-a/self-containment-admission-status.json");
    let mut doc = parse_j_file(&path);
    let summary_obj = doc
        .get_mut("summary")
        .unwrap_or_else(|| panic!("missing summary"));
    let current = summary_obj
        .get("pending_repair_unbound")
        .and_then(J::as_i64)
        .expect("pending_repair_unbound integer");
    summary_obj.insert("pending_repair_unbound", J::int(current - 1));
    fs::write(&path, doc.dumps_default(false)).unwrap();
    assert!(rd::derive_metrics(tmp.path()).is_err());
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("ERROR"), "{}", result.combined());
}

#[test]
fn third_headline_clean_provenance_and_fail_closed() {
    let repo = repo_root();
    let m = metrics(&repo);
    let clean = pv_path(&m, &["clean_provenance"]);
    let status = parse_pv_file(&repo.join("research/axis-a/clean-provenance-status.json"));
    let included = pv_arr(&status, &["included_rows"]);
    let expected_tasks: Vec<String> = included
        .iter()
        .map(|row| pv_str(row, &["task"]).to_string())
        .collect();
    assert_eq!(
        pv_i64(clean, &["count"]),
        included.len() as i64,
        "clean provenance count"
    );
    let tasks: Vec<String> = pv_arr(clean, &["tasks"])
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(tasks, expected_tasks);
    assert_eq!(pv_str(clean, &["headline"]), pv_str(&status, &["headline"]));
    let count = pv_i64(clean, &["count"]);
    assert!(
        pv_str(clean, &["headline"]).contains(&format!(
            "{count} post-lock clean-provenance self-contained accepted"
        )),
        "{}",
        pv_str(clean, &["headline"])
    );
    let counts = pv_path(&status, &["counts"]);
    assert_eq!(
        pv_i64(clean, &["post_lock_rows_exact_boundary"]),
        pv_i64(counts, &["post_lock_rows_exact_boundary"])
    );
    assert_eq!(
        pv_i64(clean, &["excluded_post_lock_rows"]),
        pv_arr(&status, &["excluded_post_lock_rows"]).len() as i64
    );
    assert!(pv_bool(clean, &["separate_from_official_coverage"]));
    assert!(pv_bool(clean, &["separate_from_strict_self_containment"]));
    assert!(!pv_bool(clean, &["independently_constructed_claim"]));
    assert!(pv_bool(clean, &["goal_metric"]));
    let rows = rd::metric_rows(&m);
    let row = row_starting(&rows, "Third headline: post-lock clean-provenance");
    for task in &expected_tasks {
        assert!(row[1].contains(task), "{}", row[1]);
    }
    let accepted = pv_i64(pv_path(&m, &["coverage"]), &["accepted"]);
    let self_contained = pv_i64(
        pv_path(&m, &["strict_self_containment"]),
        &["self_contained_accepted"],
    );
    assert!(
        row[1].contains(&format!("{accepted} historical")),
        "{}",
        row[1]
    );
    assert!(
        row[1].contains(&format!("{self_contained} strict self-contained")),
        "{}",
        row[1]
    );
    assert!(row[1].contains("independent-construction"), "{}", row[1]);
    assert!(
        row[2].contains(pv_str(pv_path(&status, &["rule"]), &["id"])),
        "{}",
        row[2]
    );

    let tmp = make_temp_root("dash-clean-empty");
    let path = tmp
        .path()
        .join("research/axis-a/clean-provenance-status.json");
    let mut doc = parse_j_file(&path);
    doc.insert("included_rows", J::arr(vec![]));
    fs::write(&path, doc.dumps_default(false)).unwrap();
    assert!(rd::derive_metrics(tmp.path()).is_err());
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("ERROR"), "{}", result.combined());

    let tmp2 = make_temp_root("dash-clean-mixed");
    let path2 = tmp2
        .path()
        .join("research/axis-a/clean-provenance-status.json");
    let mut doc2 = parse_j_file(&path2);
    doc2.get_mut("included_rows")
        .unwrap_or_else(|| panic!("missing included_rows"))
        .as_arr_mut()
        .unwrap_or_else(|| panic!("included_rows is not an array"))[0]
        .insert("origin_exposure_summary", J::str("mixed"));
    fs::write(&path2, doc2.dumps_default(false)).unwrap();
    assert!(rd::derive_metrics(tmp2.path()).is_err());
}

#[test]
fn canonical_values_match_ledgers() {
    let repo = repo_root();
    let summary = parse_pv_file(&repo.join("research/axis-a/coverage-summary.json"));
    let m = metrics(&repo);
    let coverage = pv_path(&m, &["coverage"]);
    assert_eq!(
        pv_i64(coverage, &["accepted"]),
        pv_i64(&summary, &["official_accepted"])
    );
    assert_eq!(
        pv_i64(coverage, &["unsupported"]),
        pv_i64(&summary, &["unsupported"])
    );
    assert_eq!(pv_i64(coverage, &["total"]), pv_i64(&summary, &["total"]));
    assert_eq!(
        pv_i64(&summary, &["official_accepted"]) + pv_i64(&summary, &["unsupported"]),
        pv_i64(&summary, &["total"])
    );
}

#[test]
fn committed_dashboard_and_json_are_current() {
    let repo = repo_root();
    let m = metrics(&repo);
    assert_eq!(
        fs::read_to_string(repo.join("research/DASHBOARD.md")).unwrap(),
        rd::render_dashboard(&m)
    );
    assert_eq!(
        fs::read_to_string(repo.join("research/dashboard.json")).unwrap(),
        rd::render_json(&m)
    );
    let claims = fs::read_to_string(repo.join("research/CLAIMS.md")).unwrap();
    assert!(claims.contains(&rd::render_claims_block(&m)));
    let result = run_dash(&repo, &["--check"]);
    assert_eq!(result.code, 0, "{}{}", result.stdout, result.stderr);
    assert!(
        result.stdout.contains("research_dashboard: OK"),
        "{}",
        result.stdout
    );
}

#[test]
fn write_twice_is_byte_identical_on_copy() {
    let tmp = make_temp_root("dash-write");
    let committed: BTreeMap<String, Vec<u8>> = [
        "research/DASHBOARD.md",
        "research/dashboard.json",
        "research/CLAIMS.md",
    ]
    .iter()
    .map(|rel| ((*rel).to_string(), fs::read(tmp.path().join(rel)).unwrap()))
    .collect();
    let first = run_dash(tmp.path(), &[]);
    assert_eq!(first.code, 0, "{}{}", first.stdout, first.stderr);
    let after_first: BTreeMap<String, Vec<u8>> = committed
        .keys()
        .map(|rel| (rel.clone(), fs::read(tmp.path().join(rel)).unwrap()))
        .collect();
    let second = run_dash(tmp.path(), &[]);
    assert_eq!(second.code, 0, "{}{}", second.stdout, second.stderr);
    let after_second: BTreeMap<String, Vec<u8>> = committed
        .keys()
        .map(|rel| (rel.clone(), fs::read(tmp.path().join(rel)).unwrap()))
        .collect();
    assert_eq!(after_first, after_second);
    assert_eq!(after_second, committed);
    let check = run_dash(tmp.path(), &["--check"]);
    assert_eq!(check.code, 0, "{}{}", check.stdout, check.stderr);
}

#[test]
fn reserve_spend_status_is_derived() {
    let repo = repo_root();
    let m = metrics(&repo);
    let res = pv_path(&m, &["reserve"]);
    let spent = parse_pv_file(&repo.join("research/axis-a/sealed-reserve-spent.json"));
    let spent_map = pv_path(&spent, &["spent"]);
    let mut spent_keys: Vec<String> = spent_map
        .as_obj()
        .unwrap_or_else(|| panic!("spent is not an object"))
        .iter()
        .map(|(key, _)| key.clone())
        .collect();
    spent_keys.sort();
    assert_eq!(pv_str(res, &["spent_status"]), "recorded");
    assert_eq!(pv_i64(res, &["spent_count"]), spent_keys.len() as i64);
    let res_spent_tasks: Vec<String> = pv_arr(res, &["spent_tasks"])
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(res_spent_tasks, spent_keys);
    assert_eq!(
        pv_i64(res, &["active_size"]),
        pv_i64(&spent, &["active_size"])
    );
    assert_eq!(
        pv_str(res, &["active_task_list_sha256"]),
        pv_str(&spent, &["active_task_list_sha256"])
    );
    assert_eq!(
        pv_str(res, &["archived_v1"]),
        pv_str(&spent, &["archived_v1"])
    );
    assert_eq!(
        pv_str(res, &["archived_v1_sha256"]),
        pv_str(&spent, &["archived_v1_sha256"])
    );
    assert_eq!(
        pv_str(res, &["archived_v1_ots"]),
        pv_str(&spent, &["archived_v1_ots"])
    );
    assert_eq!(
        pv_str(res, &["archived_v1_ots_sha256"]),
        pv_str(&spent, &["archived_v1_ots_sha256"])
    );
    assert_eq!(pv_str(res, &["run_label"]), pv_str(&spent, &["run_label"]));
    assert_eq!(
        pv_str(res, &["preregistration"]),
        pv_str(&spent, &["preregistration"])
    );
    assert!(pv_bool(res, &["preregistration_present"]));
    let source = pv_str(res, &["source"]);
    assert!(source.contains("sealed-reserve.json"));
    assert!(source.contains("sealed-reserve-spent.json"));
    let rows = rd::metric_rows(&m);
    let row = find_row(&rows, "Sealed evaluation reserve");
    assert!(row[1].contains("spent status recorded"), "{}", row[1]);
    assert!(!row[1].contains("not recorded"), "{}", row[1]);
    assert!(
        row[1].contains(&pv_i64(res, &["spent_count"]).to_string()),
        "{}",
        row[1]
    );
    assert!(row[3].contains("sealed-reserve.json"), "{}", row[3]);
    assert!(row[3].contains("sealed-reserve-spent.json"), "{}", row[3]);
}

#[test]
fn missing_spent_manifest_falls_back() {
    let tmp = make_temp_root("dash-nospent");
    fs::remove_file(tmp.path().join("research/axis-a/sealed-reserve-spent.json")).unwrap();
    let m = metrics(tmp.path());
    let res = pv_path(&m, &["reserve"]);
    assert!(pv_str(res, &["spent_status"]).contains("not recorded"));
    assert_eq!(pv_i64(res, &["spent_count"]), 0);
    let sources: Vec<String> = pv_arr(res, &["sources"])
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(
        sources,
        vec!["research/axis-a/sealed-reserve.json".to_string()]
    );
}

#[test]
fn malformed_spent_manifest_is_flagged() {
    let tmp = make_temp_root("dash-badspent");
    let path = tmp.path().join("research/axis-a/sealed-reserve-spent.json");
    let mut doc = parse_j_file(&path);
    let current = doc
        .get("active_size")
        .and_then(J::as_i64)
        .expect("active_size integer");
    doc.insert("active_size", J::int(current - 1));
    fs::write(&path, doc.dumps_default(false)).unwrap();
    assert!(rd::derive_metrics(tmp.path()).is_err());
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("ERROR"), "{}", result.combined());
}

#[test]
fn check_detects_dashboard_json_drift() {
    let tmp = make_temp_root("dash-json-drift");
    let path = tmp.path().join("research/dashboard.json");
    let text = fs::read_to_string(&path).unwrap();
    let m = metrics(tmp.path());
    let accepted = pv_i64(pv_path(&m, &["coverage"]), &["accepted"]);
    let target = format!("\"accepted\": {accepted}");
    assert!(text.contains(&target), "missing {target}");
    let replacement = format!("\"accepted\": {}", accepted - 1);
    fs::write(&path, text.replacen(&target, &replacement, 1)).unwrap();
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("DRIFT"), "{}", result.combined());
}

#[test]
fn check_detects_claims_block_drift() {
    let tmp = make_temp_root("dash-claims-drift");
    let path = tmp.path().join("research/CLAIMS.md");
    let text = fs::read_to_string(&path).unwrap();
    let m = metrics(tmp.path());
    let coverage = pv_path(&m, &["coverage"]);
    let accepted = pv_i64(coverage, &["accepted"]);
    let total = pv_i64(coverage, &["total"]);
    let target = format!("{accepted} / {total}");
    assert!(text.contains(&target), "missing {target}");
    let replacement = format!("{} / {total}", accepted - 1);
    fs::write(&path, text.replacen(&target, &replacement, 1)).unwrap();
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("DRIFT"), "{}", result.combined());
}

#[test]
fn check_detects_claims_prose_drift() {
    let tmp = make_temp_root("dash-prose-drift");
    let path = tmp.path().join("research/CLAIMS.md");
    let text = fs::read_to_string(&path).unwrap();
    let m = metrics(tmp.path());
    let indep = pv_path(&m, &["evidence", "counts", "independently_constructed"]);
    let no = pv_i64(indep, &["no"]);
    let unknown = pv_i64(indep, &["unknown"]);
    let target = format!("yes = 0, no = {no}, unknown = {unknown}");
    assert!(text.contains(&target), "missing {target}");
    // Derived replacement (one fewer no/unknown) guarantees drift without
    // hardcoding a stale historical count pair.
    let replacement = format!(
        "yes = 0, no = {}, unknown = {}",
        no.saturating_sub(1),
        unknown.saturating_sub(1)
    );
    fs::write(&path, text.replacen(&target, &replacement, 1)).unwrap();
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("DRIFT"), "{}", result.combined());
}

#[test]
fn check_detects_corrupted_canonical_ledger() {
    let tmp = make_temp_root("dash-ledger-drift");
    let path = tmp.path().join("research/axis-a/coverage-summary.json");
    let mut doc = parse_j_file(&path);
    let current = doc
        .get("official_accepted")
        .and_then(J::as_i64)
        .expect("official_accepted integer");
    doc.insert("official_accepted", J::int(current - 1));
    fs::write(&path, format!("{}\n", doc.dumps_pretty(2, false, false))).unwrap();
    let result = run_dash(tmp.path(), &["--check"]);
    assert_ne!(result.code, 0);
    assert!(result.combined().contains("ERROR"), "{}", result.combined());
}
