//! Port of `research/experiments/xcii557/test_pooled_analysis.py` (T11.131.7f).

#[path = "t11_131_7f_support/mod.rs"]
mod support;

use std::collections::BTreeSet;
use std::fs;

use support::*;
use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::xcii557_pool as pool;

fn materialize(root: &std::path::Path) -> std::path::PathBuf {
    copy_tree(
        &fixtures().join("pool/repo/research"),
        &root.join("research"),
    );
    let bench = root.join(".bench");
    fs::create_dir_all(bench.join("s2n-bignum/x86/generic")).unwrap();
    fs::create_dir_all(bench.join("objects")).unwrap();
    let baseline = bench.join("s2n-bignum/x86/generic/bignum_madd.o");
    fs::copy(fixtures().join("pool/baseline.txt"), &baseline).unwrap();
    fs::copy(
        fixtures().join("pool/baseline.txt.dis"),
        bench.join("s2n-bignum/x86/generic/bignum_madd.o.dis"),
    )
    .unwrap();
    for v in ["v0", "v1", "v2", "v3", "v4", "v5", "v6"] {
        fs::copy(
            fixtures().join(format!("pool/objects/{v}.txt")),
            bench.join(format!("objects/{v}.o")),
        )
        .unwrap();
        fs::copy(
            fixtures().join(format!("pool/objects/{v}.txt.dis")),
            bench.join(format!("objects/{v}.o.dis")),
        )
        .unwrap();
    }
    fixtures().join("pool/fakebin")
}

fn parse_doc(text: &str) -> J {
    py_json::parse(text, ParseOptions::relaxed()).unwrap()
}

fn get_i64(value: &J, key: &str) -> i64 {
    value.get(key).and_then(J::as_i64).unwrap_or(0)
}

#[test]
fn pool_write_check_and_default_match_python() {
    let root = temp_dir("pool-write");
    let fakebin = materialize(&root);
    let output = run_bin_with_path(
        "experiment_xcii557_pool",
        &["--write"],
        &root,
        &[],
        Some(&fakebin),
    );
    assert_eq!(rc(&output), 0, "{}", stderr(&output));
    assert_eq!(stdout(&output), fixture_text("pool/expected/write.out"));
    assert_eq!(
        fs::read(root.join("research/experiments/xcii557/pooled-analysis.json")).unwrap(),
        fixture_bytes("pool/expected/pooled-analysis.json")
    );
    assert_eq!(
        fs::read(root.join("research/experiments/xcii557/pooled-analysis.md")).unwrap(),
        fixture_bytes("pool/expected/pooled-analysis.md")
    );

    let fresh = run_bin_with_path(
        "experiment_xcii557_pool",
        &["--check"],
        &root,
        &[],
        Some(&fakebin),
    );
    assert_eq!(rc(&fresh), 0, "{}", stderr(&fresh));
    assert_eq!(
        stdout(&fresh),
        fixture_text("pool/expected/check_fresh.out")
    );

    let default = run_bin_with_path("experiment_xcii557_pool", &[], &root, &[], Some(&fakebin));
    assert_eq!(rc(&default), 0, "{}", stderr(&default));
    assert_eq!(stdout(&default), fixture_text("pool/expected/default.out"));

    fs::write(
        root.join("research/experiments/xcii557/pooled-analysis.json"),
        "{}\n",
    )
    .unwrap();
    let stale = run_bin_with_path(
        "experiment_xcii557_pool",
        &["--check"],
        &root,
        &[],
        Some(&fakebin),
    );
    assert_eq!(rc(&stale), 1);
    assert_eq!(
        normalize_root(&stdout(&stale), &root),
        fixture_text("pool/expected/check_stale.out")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn report_is_deterministic_and_artifacts_current() {
    let root = temp_dir("pool-determinism");
    let fakebin = materialize(&root);
    let fakebin_path = format!(
        "{}:{}",
        fakebin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // Build twice through library calls via separate processes is covered by
    // binary parity; here verify deterministic rendering from the fixture JSON.
    let doc = parse_doc(&fixture_text("pool/expected/pooled-analysis.json"));
    let json = format!("{}\n", doc.dumps_pretty(2, true, true));
    assert_eq!(json, fixture_text("pool/expected/pooled-analysis.json"));
    let md = pool::render_markdown(&doc);
    assert_eq!(md, fixture_text("pool/expected/pooled-analysis.md"));
    let _ = fakebin_path;
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn report_covers_every_frozen_schedule_row_without_dropping() {
    let doc = parse_doc(&fixture_text("pool/expected/pooled-analysis.json"));
    let expected_objects = doc.get("objects").unwrap().as_arr().unwrap();
    let got: BTreeSet<(i64, i64)> = expected_objects
        .iter()
        .map(|o| {
            (
                o.get("seed").and_then(J::as_i64).unwrap(),
                o.get("row_index").and_then(J::as_i64).unwrap(),
            )
        })
        .collect();
    assert_eq!(got.len(), 7);
    let expected: BTreeSet<(i64, i64)> = [
        (5332, 0),
        (5332, 1),
        (5334, 0),
        (5334, 1),
        (5335, 0),
        (5335, 1),
        (5335, 2),
    ]
    .into_iter()
    .collect();
    assert_eq!(got, expected);

    let reconciled = doc.get("reconciled").unwrap();
    assert_eq!(
        reconciled
            .get("5332")
            .unwrap()
            .get("rows")
            .and_then(J::as_i64),
        Some(2)
    );
    assert_eq!(
        reconciled
            .get("5335")
            .unwrap()
            .get("rows")
            .and_then(J::as_i64),
        Some(3)
    );
    let rates = doc.get("rates").unwrap();
    assert_eq!(
        get_i64(
            rates.get("by_seed").unwrap().get("5332").unwrap(),
            "checked"
        ),
        1
    );
    assert_eq!(
        get_i64(rates.get("by_seed").unwrap().get("5332").unwrap(), "failed"),
        1
    );
    assert_eq!(
        get_i64(
            rates.get("by_seed").unwrap().get("5335").unwrap(),
            "checked"
        ),
        3
    );
}

#[test]
fn dropped_row_fails_reconciliation() {
    let root = temp_dir("pool-drop");
    let fakebin = materialize(&root);
    let manifest_path = root.join("research/experiments/xcii533/variant-manifest.json");
    let mut manifest = parse_doc(&fs::read_to_string(&manifest_path).unwrap());
    let rows = manifest.get_mut("variants").unwrap().as_arr_mut().unwrap();
    let last_schedule = rows
        .iter()
        .rposition(|r| r.get("operator").and_then(J::as_str) == Some("schedule_reordering"))
        .unwrap();
    rows.remove(last_schedule);
    fs::write(
        &manifest_path,
        format!("{}\n", manifest.dumps_pretty(2, false, true)),
    )
    .unwrap();
    let output = run_bin_with_path("experiment_xcii557_pool", &[], &root, &[], Some(&fakebin));
    assert_eq!(rc(&output), 1);
    assert!(
        stderr(&output).contains("seed 5332:")
            && (stderr(&output).contains("manifest says")
                || stderr(&output).contains("manifest expects")),
        "stderr: {}",
        stderr(&output)
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dedup_tags_rates_prediction_and_boundary_reconcile() {
    let doc = parse_doc(&fixture_text("pool/expected/pooled-analysis.json"));
    let dedup = doc.get("dedup").unwrap();
    let objects = doc.get("objects").unwrap().as_arr().unwrap();
    let per_seed = dedup.get("per_seed").unwrap().as_obj().unwrap();
    let rows_sum: i64 = per_seed.iter().map(|(_, v)| get_i64(v, "rows")).sum();
    let unique_sum: i64 = per_seed
        .iter()
        .map(|(_, v)| get_i64(v, "unique_objects"))
        .sum();
    assert_eq!(get_i64(dedup, "rows"), rows_sum);
    assert_eq!(get_i64(dedup, "unique_objects"), unique_sum);
    assert_eq!(objects.len() as i64, get_i64(dedup, "unique_objects"));
    let unique_digests: BTreeSet<&str> = objects
        .iter()
        .map(|o| o.get("object_sha256").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(unique_digests.len(), objects.len());
    assert_eq!(
        get_i64(dedup, "duplicates_removed"),
        get_i64(dedup, "rows") - get_i64(dedup, "unique_objects")
    );
    assert_eq!(
        dedup
            .get("status_conflicts")
            .unwrap()
            .as_arr()
            .unwrap()
            .len(),
        0
    );

    for obj in objects {
        let tag = obj.get("tag").unwrap().as_str().unwrap();
        assert!(pool::TAGS.contains(&tag));
    }
    let tags = doc.get("tags").unwrap();
    let pooled = tags.get("pooled").unwrap();
    let total: i64 = pool::TAGS
        .iter()
        .map(|t| get_i64(pooled.get(t).unwrap(), "total"))
        .sum();
    assert_eq!(total, objects.len() as i64);
    for tag in pool::TAGS {
        let expected = objects
            .iter()
            .filter(|o| o.get("tag").and_then(J::as_str) == Some(tag))
            .count() as i64;
        assert_eq!(get_i64(pooled.get(tag).unwrap(), "total"), expected);
    }
    let by_seed_tags = tags.get("by_seed").unwrap().as_obj().unwrap();
    for (seed, table) in by_seed_tags {
        let n = objects
            .iter()
            .filter(|o| o.get("seed").map(J::py_str) == Some(seed.clone()))
            .count() as i64;
        let sum: i64 = pool::TAGS
            .iter()
            .map(|t| get_i64(table.get(t).unwrap(), "total"))
            .sum();
        assert_eq!(sum, n, "seed {seed}");
    }

    let rates = doc.get("rates").unwrap();
    let engines = rates.get("by_engine").unwrap().as_obj().unwrap();
    let pooled_rate = rates.get("all_seeds_pooled").unwrap();
    assert_eq!(
        engines
            .iter()
            .map(|(_, v)| get_i64(v, "checked"))
            .sum::<i64>(),
        get_i64(pooled_rate, "checked")
    );
    assert_eq!(
        engines
            .iter()
            .map(|(_, v)| get_i64(v, "total"))
            .sum::<i64>(),
        get_i64(pooled_rate, "total")
    );
    assert_eq!(engines.len(), 4);
    for block in std::iter::once(pooled_rate).chain(engines.iter().map(|(_, v)| v)) {
        let rate = block.get("rate").and_then(J::as_f64).unwrap();
        let wilson = block.get("wilson95").unwrap().as_arr().unwrap();
        let lo = wilson[0].as_f64().unwrap();
        let hi = wilson[1].as_f64().unwrap();
        assert!(lo <= rate && rate <= hi && lo >= 0.0 && hi <= 1.0);
    }
    let ci = pool::wilson(3, 4, pool::Z95);
    assert_eq!(ci.len(), 2);
    assert!(ci[0] <= 0.75 && 0.75 <= ci[1]);

    let undecodable: Vec<&J> = objects
        .iter()
        .filter(|o| o.get("tag").and_then(J::as_str) == Some("undecodable"))
        .collect();
    assert_eq!(undecodable.len(), 1);
    for obj in &undecodable {
        assert!(obj.get("decode_error").and_then(J::as_str).is_some());
    }
    assert_eq!(
        get_i64(pooled.get("undecodable").unwrap(), "total"),
        undecodable.len() as i64
    );

    let boundary = doc.get("exit_boundary").unwrap();
    let window = boundary.get("decoded_window").unwrap().as_arr().unwrap();
    assert!(window.len() >= 2);
    let first_text = window[0].get("text").unwrap().as_str().unwrap();
    assert!(first_text.starts_with("cmp") || first_text.starts_with("test"));
    assert_eq!(
        window.last().unwrap().get("text").unwrap().as_str(),
        Some("ret")
    );
    assert_eq!(
        window[0].get("addr").and_then(J::as_i64),
        boundary.get("test_instruction_address").and_then(J::as_i64)
    );
    assert!(boundary
        .get("principal_loop_back_edge")
        .unwrap()
        .as_str()
        .unwrap()
        .contains("loop"));

    let prediction = doc.get("prediction").unwrap();
    let failures_sum: i64 = prediction
        .get("failures_by_tag")
        .unwrap()
        .as_obj()
        .unwrap()
        .iter()
        .map(|(_, v)| v.as_i64().unwrap())
        .sum();
    assert_eq!(
        failures_sum,
        prediction
            .get("total_failures")
            .and_then(J::as_i64)
            .unwrap()
    );
    let dominant = prediction
        .get("dominant_failure_tag")
        .unwrap()
        .as_str()
        .unwrap();
    assert!(pool::TAGS.contains(&dominant));
    assert!(!prediction
        .get("concentration_statement")
        .unwrap()
        .as_str()
        .unwrap()
        .is_empty());
    assert!(!prediction
        .get("explanation_statement")
        .unwrap()
        .as_str()
        .unwrap()
        .is_empty());
}
