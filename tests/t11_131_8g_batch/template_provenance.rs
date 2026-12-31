//! Native port of `tests/test_template_provenance.py` (7 tests).
//!
//! Exercises the native `template_provenance` module and CLI against the
//! committed map/rows/records plus mutated temporary copies. Counts are
//! derived from the committed documents (no hardcoded live coverage counts),
//! and the current census freshness drift is cross-checked explicitly. No
//! Python runtime is invoked.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use tekmerion::tools::csv;
use tekmerion::tools::evidence_metrics;
use tekmerion::tools::evidence_util::EvidenceContext;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::J;
use tekmerion::tools::template_provenance as tp;

use crate::support::*;

const MAX_BLOB_BYTES: u64 = 8 * 1024 * 1024;

fn map_path() -> std::path::PathBuf {
    repo_root().join(tp::MAP_JSON_REL)
}
fn rows_path() -> std::path::PathBuf {
    repo_root().join(tp::ROWS_JSON_REL)
}

fn obj_i64_map(value: &PValue) -> BTreeMap<String, i64> {
    value
        .as_obj()
        .unwrap_or_else(|| panic!("expected object, got {value:?}"))
        .iter()
        .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
        .collect()
}

fn count_rows<F: Fn(&PValue) -> String>(rows: &[PValue], key: F) -> BTreeMap<String, i64> {
    let mut out: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        *out.entry(key(row)).or_insert(0) += 1;
    }
    out
}

fn is_hex40(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn row_by_task<'a>(rows_doc: &'a PValue, task: &str) -> &'a PValue {
    pv_arr(rows_doc, &["rows"])
        .iter()
        .find(|row| row.get_str("task") == Some(task))
        .unwrap_or_else(|| panic!("missing row {task}"))
}

#[test]
fn committed_map_counts_and_classes() {
    let repo = repo_root();
    let doc = parse_pv_file(&map_path());
    assert_eq!(pv_str(&doc, &["schema"]), tp::SCHEMA_ID);
    assert_eq!(
        pv_str(&doc, &["generated_by"]),
        "tools/template_provenance.py"
    );
    let counts = pv_path(&doc, &["counts"]);
    let templates = pv_arr(&doc, &["templates"]);
    assert_eq!(pv_i64(counts, &["templates_total"]), templates.len() as i64);
    let mut kinds = BTreeMap::new();
    let mut exposures: BTreeMap<String, i64> = BTreeMap::new();
    let mut legacy_by_exposure: BTreeMap<String, i64> = BTreeMap::new();
    let mut helpers = 0i64;
    let mut unknown_commit = 0i64;
    let mut ids: BTreeSet<String> = BTreeSet::new();
    for item in templates {
        let kind = pv_str(item, &["kind"]).to_string();
        *kinds.entry(kind).or_insert(0) += 1;
        let exposure = pv_str(item, &["exposure_class"]).to_string();
        *exposures.entry(exposure.clone()).or_insert(0) += 1;
        *legacy_by_exposure
            .entry(pv_str(item, &["legacy_exposure_class"]).to_string())
            .or_insert(0) += 1;
        if !pv_arr(item, &["proof_local_helpers"]).is_empty() {
            helpers += 1;
        }
        if pv_str(item, &["introducing_commit"]) == "unknown" {
            unknown_commit += 1;
        }
        let id = pv_str(item, &["id"]).to_string();
        assert!(ids.insert(id.clone()), "duplicate template id {id}");
        assert!(tp::ORIGIN_EXPOSURE_CLASSES.contains(&exposure.as_str()));
        assert_eq!(
            pv_str(item, &["legacy_exposure_class"]),
            tp::legacy_by_origin(&exposure)
        );
        assert!(!pv_bool(item, &["independently_built"]));
        assert!(
            is_hex40(pv_str(item, &["introducing_commit"])),
            "{}",
            pv_str(item, &["introducing_commit"])
        );
        assert_eq!(pv_str(item, &["history_status"]), "determined");
        let evidence = pv_arr(item, &["evidence"]);
        assert!(!evidence.is_empty());
        for entry in evidence {
            let path = pv_str(entry, &["path"]);
            assert!(repo.join(path).is_file(), "missing evidence path {path}");
        }
        let file = pv_str(item, &["file"]);
        assert!(repo.join(file).is_file(), "missing template file {file}");
    }
    assert_eq!(
        pv_i64(counts, &["const_templates"]),
        kinds.get("const").copied().unwrap_or(0)
    );
    assert_eq!(
        pv_i64(counts, &["dynamic_templates"]),
        kinds.get("dynamic-template-fn").copied().unwrap_or(0)
    );
    assert_eq!(
        pv_i64(counts, &["const_templates"]) + pv_i64(counts, &["dynamic_templates"]),
        pv_i64(counts, &["templates_total"])
    );
    assert_eq!(
        obj_i64_map(pv_path(counts, &["by_exposure_class"])),
        exposures
    );
    assert_eq!(
        pv_i64(counts, &["consulted_proof_derived"]),
        *exposures.get("consulted-proof-derived").unwrap_or(&0)
    );
    assert_eq!(
        pv_i64(counts, &["pre_lock_unknown"]),
        *exposures.get("pre-lock-unknown").unwrap_or(&0)
    );
    assert_eq!(
        pv_i64(counts, &["pre_lock_local_source"]),
        *exposures.get("pre-lock-local-source").unwrap_or(&0)
    );
    assert_eq!(
        pv_i64(counts, &["post_lock_no_human_proof_recorded"]),
        *exposures
            .get("post-lock-no-human-proof-recorded")
            .unwrap_or(&0)
    );
    assert_eq!(
        pv_i64(counts, &["unknown_needs_review"]),
        *exposures.get("unknown-needs-review").unwrap_or(&0)
    );
    assert_eq!(
        pv_i64(counts, &["unknown_introducing_commit"]),
        unknown_commit
    );
    assert_eq!(pv_i64(counts, &["with_proof_local_helpers"]), helpers);
    let mut expected_classes: BTreeMap<String, String> = BTreeMap::new();
    for class in tp::ORIGIN_EXPOSURE_CLASSES {
        expected_classes.insert(class.to_string(), tp::legacy_by_origin(class).to_string());
    }
    let actual_classes: BTreeMap<String, String> = pv_path(&doc, &["exposure_classes"])
        .as_obj()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
        .collect();
    assert_eq!(actual_classes, expected_classes);
    let total_legacy: i64 = legacy_by_exposure.values().sum();
    assert_eq!(total_legacy, templates.len() as i64);
    let related = pv_arr(&doc, &["related_lemma_sources"]);
    assert_eq!(
        related.len() as i64,
        pv_i64(counts, &["related_lemma_sources"])
    );
}

#[test]
fn committed_row_view_counts_and_separation() {
    let repo = repo_root();
    let doc = parse_pv_file(&rows_path());
    assert_eq!(pv_str(&doc, &["schema"]), tp::ROWS_SCHEMA_ID);
    assert_eq!(
        pv_str(&doc, &["generated_by"]),
        "tools/template_provenance.py"
    );
    let counts = pv_path(&doc, &["counts"]);
    let rows = pv_arr(&doc, &["rows"]);
    assert_eq!(pv_i64(counts, &["accepted_rows"]), rows.len() as i64);
    let matched = count_rows(rows, |r| {
        format!("{}", !pv_arr(r, &["template_ids"]).is_empty())
    });
    let matched_count = *matched.get("true").unwrap_or(&0);
    let unmatched_count = *matched.get("false").unwrap_or(&0);
    assert_eq!(pv_i64(counts, &["rows_with_template_match"]), matched_count);
    assert_eq!(
        pv_i64(counts, &["rows_without_template_match"]),
        unmatched_count
    );
    assert_eq!(
        obj_i64_map(pv_path(counts, &["rows_by_self_contained_status"])),
        count_rows(rows, |r| pv_str(r, &["self_contained_status"]).to_string())
    );
    assert_eq!(
        obj_i64_map(pv_path(
            counts,
            &["rows_by_row_construction_exposure_class"]
        )),
        count_rows(rows, |r| {
            pv_str(r, &["row_construction_exposure_class"]).to_string()
        })
    );
    assert_eq!(
        obj_i64_map(pv_path(
            counts,
            &["rows_by_template_origin_exposure_summary"]
        )),
        count_rows(rows, |r| {
            pv_str(r, &["template_origin_exposure_summary"]).to_string()
        })
    );
    assert_eq!(
        obj_i64_map(pv_path(counts, &["rows_by_origin_resolution"])),
        count_rows(rows, |r| pv_str(r, &["origin_resolution"]).to_string())
    );
    let unmatched_rows: Vec<&PValue> = rows
        .iter()
        .filter(|r| pv_arr(r, &["template_ids"]).is_empty())
        .collect();
    let unmatched_owned: Vec<PValue> = unmatched_rows.iter().map(|r| (*r).clone()).collect();
    assert_eq!(
        obj_i64_map(pv_path(
            counts,
            &["rows_without_template_match_by_origin_exposure"]
        )),
        count_rows(&unmatched_owned, |r| {
            pv_str(r, &["template_origin_exposure_summary"]).to_string()
        })
    );
    assert_eq!(
        obj_i64_map(pv_path(counts, &["rows_by_construction_lock_relation"])),
        count_rows(rows, |r| {
            pv_str(r, &["construction_lock_relation"]).to_string()
        })
    );
    let summary_counts = obj_i64_map(pv_path(
        counts,
        &["rows_by_template_origin_exposure_summary"],
    ));
    assert_eq!(summary_counts.get("unknown-needs-review"), Some(&8));
    let by_template = pv_path(&doc, &["accepted_rows_by_template"])
        .as_obj()
        .unwrap();
    assert_eq!(
        pv_i64(counts, &["templates_with_accepted_rows"]),
        by_template.len() as i64
    );
    let lock = pv_path(&doc, &["scope", "lock"]);
    assert_eq!(pv_str(lock, &["history_status"]), "determined");
    assert_eq!(
        pv_str(lock, &["commit"]),
        "84b59dba7e3a9e0da6092d7e91d288789f340dd4"
    );
    assert_eq!(pv_str(lock, &["timestamp"]), "2026-12-16T10:42:19Z");
    let lock_timestamp = pv_str(lock, &["timestamp"]);
    let tasks: Vec<String> = rows
        .iter()
        .map(|r| pv_str(r, &["task"]).to_string())
        .collect();
    let sorted_tasks: BTreeSet<String> = tasks.iter().cloned().collect();
    assert_eq!(tasks.len(), sorted_tasks.len());
    let mut sorted_vec = tasks.clone();
    sorted_vec.sort();
    assert_eq!(tasks, sorted_vec);
    for row in rows {
        assert!(!pv_bool(row, &["independently_constructed_claim"]));
        let status = pv_str(row, &["self_contained_status"]);
        assert_eq!(
            pv_bool(row, &["strict_admission_eligible"]),
            status == "self_contained"
        );
        let expected_relation = if pv_str(row, &["construction_receipt_timestamp"]) == "unknown" {
            "unknown"
        } else if pv_str(row, &["construction_receipt_timestamp"]) < lock_timestamp {
            "pre-lock"
        } else {
            "post-lock"
        };
        assert_eq!(
            pv_str(row, &["construction_lock_relation"]),
            expected_relation
        );
        if status == "unbound" {
            assert!(!pv_arr(row, &["unbound_identifiers"]).is_empty());
            assert!(!pv_bool(row, &["strict_admission_eligible"]));
        } else {
            assert!(pv_arr(row, &["unbound_identifiers"]).is_empty());
        }
        if !pv_arr(row, &["template_ids"]).is_empty() {
            assert_eq!(pv_str(row, &["origin_resolution"]), "matched-template");
            assert!(pv_path(row, &["origin_classification"]).is_null());
            assert_ne!(
                pv_str(row, &["template_origin_exposure_summary"]),
                "unknown-needs-review"
            );
            let tags = pv_arr(row, &["template_tags"]);
            assert!(!tags.is_empty());
            let tag_classes: BTreeSet<String> = tags
                .iter()
                .map(|t| pv_str(t, &["exposure_class"]).to_string())
                .collect();
            let row_classes: BTreeSet<String> = pv_arr(row, &["template_origin_exposure_classes"])
                .iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect();
            assert_eq!(tag_classes, row_classes);
        } else if pv_str(row, &["origin_resolution"]) == "unresolved" {
            let oc = pv_path(row, &["origin_classification"]);
            assert_eq!(pv_str(oc, &["status"]), "unresolved");
            assert!(!pv_str(oc, &["unresolved_reason"]).is_empty());
            assert_eq!(
                pv_str(row, &["template_origin_exposure_summary"]),
                "unknown-needs-review"
            );
        } else {
            assert_eq!(
                pv_str(row, &["origin_resolution"]),
                "classified-from-construction-receipt"
            );
            let oc = pv_path(row, &["origin_classification"]);
            assert_eq!(pv_str(oc, &["status"]), "classified");
            assert!(
                is_hex40(pv_str(oc, &["introducing_commit"])),
                "{}",
                pv_str(oc, &["introducing_commit"])
            );
            assert!(!pv_str(oc, &["route_id"]).is_empty());
            assert!(!pv_arr(oc, &["source_files"]).is_empty());
            let evidence = pv_arr(oc, &["evidence"]);
            assert!(!evidence.is_empty());
            for ev in evidence {
                let path = pv_str(ev, &["path"]);
                assert!(repo.join(path).is_file(), "missing evidence {path}");
            }
            assert_eq!(
                pv_str(row, &["template_origin_exposure_summary"]),
                pv_str(oc, &["exposure_class"])
            );
            assert_eq!(
                pv_arr(row, &["template_origin_exposure_classes"])
                    .iter()
                    .map(|v| v.as_str().unwrap_or(""))
                    .collect::<Vec<_>>(),
                vec![pv_str(oc, &["exposure_class"])]
            );
            assert!(tp::ORIGIN_EXPOSURE_CLASSES
                .contains(&pv_str(row, &["template_origin_exposure_summary"])));
            assert_eq!(
                pv_str(oc, &["lock_relation"]),
                pv_str(row, &["construction_lock_relation"])
            );
        }
    }
    let sum_rows: usize = rows
        .iter()
        .map(|r| pv_arr(r, &["template_ids"]).len())
        .sum();
    let sum_by_template: usize = by_template
        .iter()
        .map(|(_, v)| v.as_arr().map(|a| a.len()).unwrap_or(0))
        .sum();
    assert_eq!(sum_by_template, sum_rows);
}

#[test]
fn unmatched_route_classification_spot_checks() {
    let doc = parse_pv_file(&rows_path());
    let r = row_by_task(&doc, "x86.bignum_add.BIGNUM_ADD_CORRECT");
    assert_eq!(
        pv_str(r, &["template_origin_exposure_summary"]),
        "pre-lock-unknown"
    );
    assert_eq!(
        pv_str(r, &["origin_classification", "route_id"]),
        "src/tools/emit.rs::arith_close_x86"
    );
    assert_eq!(
        pv_str(r, &["origin_classification", "introducing_commit"]),
        "58ed4fae32bb74e570a10a2b8b48a2de056955e1"
    );
    assert_eq!(pv_str(r, &["construction_lock_relation"]), "pre-lock");
    let r = row_by_task(&doc, "arm.bignum_add.BIGNUM_ADD_CORRECT");
    assert_eq!(
        pv_str(r, &["template_origin_exposure_summary"]),
        "consulted-proof-derived"
    );
    assert!(
        pv_str(r, &["origin_classification", "human_proof_consulted"]).contains("bignum_add.ml")
    );
    let r = row_by_task(&doc, "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT");
    assert_eq!(
        pv_str(r, &["template_origin_exposure_summary"]),
        "consulted-proof-derived"
    );
    let r = row_by_task(&doc, "x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT");
    assert_eq!(
        pv_str(r, &["template_origin_exposure_summary"]),
        "pre-lock-unknown"
    );
    assert_eq!(
        pv_str(r, &["row_construction_exposure_class"]),
        "development-exposed"
    );
    assert!(pv_path(r, &["origin_classification"])
        .get("construction_exposure_override")
        .is_some());
    let r = row_by_task(
        &doc,
        "x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT",
    );
    assert_eq!(
        pv_str(r, &["template_origin_exposure_summary"]),
        "pre-lock-unknown"
    );
    assert!(
        pv_str(r, &["origin_classification", "human_proof_consulted"]).contains("exposure=unknown")
    );
    let mut needs_review: Vec<String> = pv_arr(&doc, &["rows"])
        .iter()
        .filter(|row| {
            pv_arr(row, &["template_ids"]).is_empty()
                && pv_str(row, &["template_origin_exposure_summary"]) == "unknown-needs-review"
        })
        .map(|row| pv_str(row, &["task"]).to_string())
        .collect();
    needs_review.sort();
    assert_eq!(
        needs_review,
        vec![
            "x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT".to_string(),
            "x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT".to_string(),
            "x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT".to_string(),
            "x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT".to_string(),
            "x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT".to_string(),
            "x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT".to_string(),
            "x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT".to_string(),
            "x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT".to_string(),
        ]
    );
}

#[test]
fn source_tags_schema_and_construction_records() {
    let repo = repo_root();
    let map_doc = parse_pv_file(&map_path());
    let rows_doc = parse_pv_file(&rows_path());
    let map_sha = sha256_file(&map_path());
    assert_eq!(tp::check_tags(&repo, &map_doc), 0);
    assert_eq!(tp::check_schema(&repo), 0);
    assert_eq!(
        tp::check_construction_records(&repo, &map_doc, &rows_doc, &map_sha),
        0
    );
    // Census freshness drift (documented in T11.131.6f): adding Rust source
    // files changes emitter-source identity after the committed census was
    // recorded. Assert the exact recorded/current cross-check when stale, or
    // accept an empty problem list if the census is later refreshed.
    let problems = tp::census_freshness_problems(&repo);
    let census_text = fs::read_to_string(repo.join(tp::CURRENT_EMISSION_REL)).unwrap();
    let census_rows = csv::parse(&census_text).unwrap();
    let source_idx = census_rows[0]
        .iter()
        .position(|c| c == "emitter_source_sha256")
        .expect("emitter_source_sha256 column");
    let recorded: BTreeSet<String> = census_rows
        .iter()
        .skip(1)
        .filter(|row| row.len() > source_idx)
        .map(|row| row[source_idx].trim().to_lowercase())
        .collect();
    let current = evidence_metrics::emitter_source_identity(&EvidenceContext::new(repo.clone()));
    if recorded.len() == 1 && recorded.contains(&current) {
        assert!(problems.is_empty(), "{problems:?}");
    } else {
        let recorded_list = recorded
            .iter()
            .map(|s| format!("'{s}'"))
            .collect::<Vec<_>>()
            .join(", ");
        let expected = format!(
            "current-emission.csv emitter_source_sha256 is stale: recorded=[{recorded_list}] current={current}"
        );
        assert_eq!(problems, vec![expected]);
    }
    let records_dir = repo.join(tp::RECORDS_DIR_REL);
    let mut records: Vec<std::path::PathBuf> = fs::read_dir(&records_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.ends_with(".construction.json"))
                .unwrap_or(false)
        })
        .collect();
    records.sort();
    assert!(!records.is_empty());
    for path in records {
        let record = parse_pv_file(&path);
        let task = pv_str(&record, &["task"]).to_string();
        let row = row_by_task(&rows_doc, &task);
        if pv_arr(row, &["template_ids"]).is_empty() {
            // An unresolved row has no matched template tags; the schema
            // requires a non-empty templates array whenever the tag exists, so
            // the honest state is to omit template_provenance.
            assert!(
                record.get("template_provenance").is_none(),
                "{task}: unresolved construction record must not carry template_provenance"
            );
            continue;
        }
        let tag = pv_path(&record, &["template_provenance"]);
        assert_eq!(pv_str(tag, &["schema"]), tp::CONSTRUCTION_TAG_SCHEMA);
        assert_eq!(pv_str(tag, &["map"]), tp::MAP_JSON_REL);
        assert_eq!(pv_str(tag, &["map_sha256"]), map_sha);
        assert!(!pv_arr(tag, &["templates"]).is_empty());
        assert!(pv_bool(tag, &["self_contained_claim_separate"]));
        assert!(!pv_bool(tag, &["independently_built_claim"]));
        assert!(tp::LEGACY_EXPOSURE_CLASSES
            .contains(&pv_str(tag, &["row_construction_exposure_class"])));
        for entry in pv_arr(tag, &["templates"]) {
            assert!(tp::ORIGIN_EXPOSURE_CLASSES.contains(&pv_str(entry, &["exposure_class"])));
            assert!(!pv_arr(entry, &["evidence"]).is_empty());
        }
    }
}

#[test]
fn negative_mutations_are_refused() {
    let repo = repo_root();
    let map_doc = parse_pv_file(&map_path());
    let rows_doc = parse_pv_file(&rows_path());
    let map_sha = sha256_file(&map_path());
    let tmp = TempDir::new("tp-negative");
    let root = tmp.path();
    for rel in tp::TAG_FILES {
        let dest = root.join(rel);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::copy(repo.join(rel), &dest).unwrap();
    }
    assert_eq!(tp::check_tags(root, &map_doc), 0);
    let emit = root.join(tp::EMIT_REL);
    let original_emit = fs::read_to_string(&emit).unwrap();
    let mut lines: Vec<String> = original_emit.lines().map(str::to_string).collect();
    let tagged = lines
        .iter()
        .position(|line| line.contains("// TEMPLATE_PROVENANCE"))
        .expect("tagged line");
    lines[tagged] = "// TEMPLATE_PROVENANCE tampered".to_string();
    fs::write(&emit, format!("{}\n", lines.join("\n"))).unwrap();
    assert_ne!(tp::check_tags(root, &map_doc), 0);
    fs::write(&emit, &original_emit).unwrap();

    let src_records = repo.join(tp::RECORDS_DIR_REL);
    let dst_records = root.join(tp::RECORDS_DIR_REL);
    copy_dir(&src_records, &dst_records);
    assert_eq!(
        tp::check_construction_records(root, &map_doc, &rows_doc, &map_sha),
        0
    );
    assert_eq!(tp::check_schema(root), 0);
    let mut record_paths: Vec<std::path::PathBuf> = fs::read_dir(&dst_records)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.ends_with(".construction.json"))
                .unwrap_or(false)
        })
        .collect();
    record_paths.sort();
    let record_path = &record_paths[0];
    let mut record = parse_j_file(record_path);
    if let Some(provenance) = record.get_mut("template_provenance") {
        provenance.insert("independently_built_claim", J::Bool(true));
    }
    fs::write(
        record_path,
        format!("{}\n", record.dumps_pretty(2, false, true)),
    )
    .unwrap();
    assert_ne!(
        tp::check_construction_records(root, &map_doc, &rows_doc, &map_sha),
        0
    );
    let schema_path = root.join(tp::SCHEMA_REL);
    let mut schema = parse_j_file(&schema_path);
    if let Some(J::Obj(props)) = schema.get_mut("properties") {
        props.retain(|(key, _)| key != "template_provenance");
    }
    fs::write(
        &schema_path,
        format!("{}\n", schema.dumps_pretty(2, false, true)),
    )
    .unwrap();
    assert_ne!(tp::check_schema(root), 0);
}

#[test]
fn helper_detection_and_report_limits() {
    let (refs, defs) =
        tp::helpers_in("let mmlemma_comm = prove(`!x. x`, let swlemma = prove(`!x. x`, mmlemma)");
    assert_eq!(refs, vec!["mmlemma", "mmlemma_comm", "swlemma"]);
    assert_eq!(defs, vec!["mmlemma_comm", "swlemma"]);
    for rel in [
        tp::MAP_JSON_REL,
        tp::MAP_MD_REL,
        tp::ROWS_JSON_REL,
        tp::ROWS_MD_REL,
    ] {
        let path = repo_root().join(rel);
        assert!(fs::metadata(&path).unwrap().len() < MAX_BLOB_BYTES, "{rel}");
    }
    let header =
        "Deterministic output of `tools/template_provenance.py --write`; do not hand-edit.";
    let map_md = fs::read_to_string(repo_root().join(tp::MAP_MD_REL)).unwrap();
    assert!(map_md.contains(header));
    let rows_md = fs::read_to_string(repo_root().join(tp::ROWS_MD_REL)).unwrap();
    assert!(rows_md.contains(header));
}

#[test]
fn cli_check_passes() {
    let repo = repo_root();
    let result = run_bin_strings("template_provenance", &["--check"], &repo, &[]);
    let problems = tp::census_freshness_problems(&repo);
    if problems.is_empty() {
        assert_eq!(result.code, 0, "{}{}", result.stderr, result.stdout);
        let map_doc = parse_pv_file(&map_path());
        let rows_doc = parse_pv_file(&rows_path());
        let counts = pv_path(&map_doc, &["counts"]);
        let rcounts = pv_path(&rows_doc, &["counts"]);
        let resolution = pv_path(rcounts, &["rows_by_origin_resolution"]);
        let expected = format!(
            "template_provenance: OK templates={} consulted={} pre_lock_unknown={} unknown_needs_review={} rows={} rows_matched={} rows_classified={} rows_unresolved={} tags=ok schema=ok records=ok census=ok",
            pv_i64(counts, &["templates_total"]),
            pv_i64(counts, &["consulted_proof_derived"]),
            pv_i64(counts, &["pre_lock_unknown"]),
            pv_i64(counts, &["unknown_needs_review"]),
            pv_i64(rcounts, &["accepted_rows"]),
            pv_i64(rcounts, &["rows_with_template_match"]),
            resolution
                .get("classified-from-construction-receipt")
                .and_then(PValue::as_i64)
                .unwrap_or(0),
            resolution
                .get("unresolved")
                .and_then(PValue::as_i64)
                .unwrap_or(0)
        );
        assert!(result.stdout.contains(&expected), "{}", result.stdout);
    } else {
        // Current committed census is stale relative to the source tree
        // (documented in T11.131.6f); --check fails closed with the exact
        // census error rather than claiming OK.
        assert_eq!(result.code, 1, "{}{}", result.stderr, result.stdout);
        assert!(result.stdout.is_empty(), "{}", result.stdout);
        for problem in problems {
            assert!(
                result
                    .stderr
                    .contains(&format!("template_provenance: CENSUS ERROR {problem}")),
                "{}",
                result.stderr
            );
        }
    }
}

#[test]
fn refresh_evidence_paths_rebinds_only_the_named_digest_and_fails_closed() {
    let repo = repo_root();
    let tmp = TempDir::new("tp-refresh-evidence");
    let root = tmp.path();
    copy_dir(
        &repo.join(tp::RECORDS_DIR_REL),
        &root.join(tp::RECORDS_DIR_REL),
    );
    let rel = "research/axis-a/sealed-reserve-spent.json";
    fs::create_dir_all(root.join("research/axis-a")).unwrap();
    fs::copy(repo.join(rel), root.join(rel)).unwrap();
    let expected = tekmerion::tools::sha256::hex(&fs::read(repo.join(rel)).unwrap());
    let zeros = "0".repeat(64);
    let record_path = root
        .join(tp::RECORDS_DIR_REL)
        .join("x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json");
    let mut record = parse_j_file(&record_path);
    let evidence = record.get_mut("evidence").and_then(J::as_arr_mut).unwrap();
    let item = evidence
        .iter_mut()
        .find(|item| item.get_str("path") == Some(rel))
        .expect("evidence item for the reserve spent map");
    item.get_mut("sha256")
        .unwrap()
        .clone_from(&J::Str(zeros.clone()));
    fs::write(
        &record_path,
        format!("{}\n", record.dumps_pretty(2, false, true)),
    )
    .unwrap();
    assert_eq!(
        tp::refresh_evidence_paths(root, &[rel.to_string()]).unwrap(),
        1
    );
    let refreshed = parse_j_file(&record_path);
    let sha = refreshed
        .get("evidence")
        .and_then(J::as_arr)
        .unwrap()
        .iter()
        .find(|item| item.get_str("path") == Some(rel))
        .and_then(|item| item.get_str("sha256"))
        .unwrap()
        .to_string();
    assert_eq!(sha, expected);
    assert!(!fs::read_to_string(&record_path).unwrap().contains(&zeros));
    // A second run is an idempotent no-op.
    assert_eq!(
        tp::refresh_evidence_paths(root, &[rel.to_string()]).unwrap(),
        0
    );
    // A missing evidence path fails closed without writing.
    assert!(
        tp::refresh_evidence_paths(root, &["research/axis-a/does-not-exist.json".to_string()])
            .is_err()
    );
}
