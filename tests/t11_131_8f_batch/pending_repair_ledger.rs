//! Ported `tests/test_pending_repair_ledger.py` (T11.131.8f).
//!
//! Exercises the native `pending_repair_ledger` library and CLI over the
//! committed ledger and bounded temporary fixture mirrors. No Python runtime.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::pending_repair_ledger as prl;
use tekmerion::tools::py_json::J;

use crate::support::*;

const TASK_PENDING: &str = "arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT";

fn j_has(value: &J, key: &str) -> bool {
    value.get(key).is_some()
}

fn j_get<'a>(value: &'a J, key: &str) -> &'a J {
    value
        .get(key)
        .unwrap_or_else(|| panic!("missing key {key}"))
}

fn j_str_of(value: &J, key: &str) -> String {
    j_get(value, key).as_str().unwrap_or("").to_string()
}

fn j_int_of(value: &J, key: &str) -> i64 {
    j_get(value, key)
        .as_i64()
        .unwrap_or_else(|| panic!("{key} not int"))
}

fn j_bool_of(value: &J, key: &str) -> bool {
    j_get(value, key)
        .as_bool()
        .unwrap_or_else(|| panic!("{key} not bool"))
}

fn j_strs(value: &J, key: &str) -> Vec<String> {
    j_get(value, key)
        .as_arr()
        .unwrap_or_else(|| panic!("{key} not array"))
        .iter()
        .map(|v| v.as_str().unwrap_or("").to_string())
        .collect()
}

fn rows_by_task(report: &J) -> BTreeMap<String, J> {
    j_get(report, "rows")
        .as_arr()
        .expect("rows array")
        .iter()
        .map(|row| (j_str_of(row, "task"), row.clone()))
        .collect()
}

fn copy_tree_ml(src: &Path, dst: &Path, root: &Path) {
    if !src.is_dir() {
        return;
    }
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            copy_tree_ml(&path, dst, root);
        } else if path.extension().and_then(|e| e.to_str()) == Some("ml") {
            let rel = path.strip_prefix(root).unwrap();
            let target = dst.join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn make_fixture(tmp: &Path) -> PathBuf {
    let root = repo_root();
    for rel in [
        prl::COVERAGE_REL,
        prl::SCANNER_REPORT_REL,
        prl::ALLOWLIST_REL,
        prl::STATUS_REPORT_REL,
        prl::EVIDENCE_REFUSALS_REL,
        prl::EMIT_RS_REL,
        prl::SHIFT_IR_REL,
    ] {
        copy_file(&root.join(rel), &tmp.join(rel));
    }
    let scanner = parse_j_file(&root.join(prl::SCANNER_REPORT_REL));
    let rows = j_get(&scanner, "rows").as_arr().expect("scanner rows");
    for row in rows {
        if j_str_of(row, "status") != "unbound" {
            continue;
        }
        for key in ["answer_path", "query_path"] {
            let rel = j_str_of(row, key);
            copy_file(&root.join(&rel), &tmp.join(&rel));
        }
    }
    for prefix in ["tools", "research/dev-corpus", "tests"] {
        copy_tree_ml(&root.join(prefix), tmp, &root);
    }
    tmp.to_path_buf()
}

fn run_tool(root: &Path, args: &[String]) -> Run {
    let mut full = vec!["--root".to_string(), root.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    run_bin_in("pending_repair_ledger", &full, &repo_root(), &[])
}

fn mutate_json_file(path: &Path, mutate: impl FnOnce(&mut J)) {
    let text = fs::read_to_string(path).unwrap();
    let mut doc = parse_j(&text);
    mutate(&mut doc);
    fs::write(path, doc.dumps_canonical(true)).unwrap();
}

#[test]
fn exact_counts_and_shared_name_groups() {
    let report = prl::derive_ledger(&repo_root()).expect("derive ledger");
    let summary = j_get(&report, "summary");
    assert_eq!(j_int_of(summary, "pending_repair_rows"), 33);
    assert_eq!(j_int_of(summary, "distinct_unbound_identifiers"), 12);
    assert_eq!(j_int_of(summary, "unbound_identifier_occurrences"), 37);
    assert_eq!(j_int_of(summary, "official_accepted_rows"), 293);
    assert_eq!(j_int_of(summary, "strict_admission_eligible_rows"), 0);
    assert_eq!(j_int_of(summary, "strict_admission_ineligible_rows"), 33);
    let repair_counts = j_get(summary, "repair_status_counts");
    assert_eq!(j_int_of(repair_counts, "pending_repair"), 33);
    assert_eq!(
        j_str_of(j_get(&report, "official_coverage"), "headline"),
        "293/898"
    );
    assert!(!j_bool_of(&report, "coverage_mutated"));
    assert!(!j_bool_of(&report, "raw_answer_mutated"));

    let name_groups = j_get(j_get(&report, "repair_plan"), "name_groups");
    assert_eq!(j_int_of(j_get(name_groups, "mmlemma"), "rows"), 3);
    assert_eq!(j_int_of(j_get(name_groups, "swlemma"), "rows"), 5);
    assert_eq!(j_int_of(j_get(name_groups, "lemma1"), "rows"), 2);
    assert_eq!(j_int_of(j_get(name_groups, "lemma1"), "occurrences"), 3);
    assert_eq!(j_int_of(j_get(name_groups, "lemma2"), "rows"), 1);
    assert_eq!(
        j_int_of(j_get(name_groups, "BIGNUM_FROMBEBYTES_4_CORRECT"), "rows"),
        4
    );
    assert_eq!(j_get(summary, "name_groups").as_obj().unwrap().len(), 12);
    let rows = rows_by_task(&report);
    assert_eq!(rows.len(), 33);
    let sum_rows: i64 = name_groups
        .as_obj()
        .unwrap()
        .iter()
        .map(|(_, info)| j_int_of(info, "rows"))
        .sum();
    let sum_unbound: i64 = rows
        .values()
        .map(|row| j_int_of(row, "unbound_count"))
        .sum();
    assert_eq!(sum_rows, sum_unbound);
}

#[test]
fn per_row_required_fields_and_ineligibility() {
    let report = prl::derive_ledger(&repo_root()).expect("derive ledger");
    let rows = rows_by_task(&report);
    let required = [
        "task",
        "arch",
        "base",
        "theorem",
        "answer_path",
        "answer_sha256",
        "answer_bytes",
        "unbound_identifiers",
        "unbound_count",
        "required_template_changes",
        "evidence_refs",
        "strict_status",
        "classification",
        "strict_admission_eligible",
        "pending_repair",
        "repair_status",
        "repair_blocked",
        "blocker_codes",
        "template_symbols",
    ];
    let root = repo_root();
    for (task, row) in &rows {
        for key in required {
            assert!(j_has(row, key), "{task} missing {key}");
        }
        assert_eq!(
            *task,
            format!(
                "{}.{}.{}",
                j_str_of(row, "arch"),
                j_str_of(row, "base"),
                j_str_of(row, "theorem")
            )
        );
        let answer_path = root.join(j_str_of(row, "answer_path"));
        assert!(answer_path.is_file(), "{}", answer_path.display());
        let raw = fs::read(&answer_path).unwrap();
        assert_eq!(j_int_of(row, "answer_bytes"), raw.len() as i64);
        assert_eq!(j_str_of(row, "answer_sha256"), sha256_file(&answer_path));
        assert_eq!(j_str_of(row, "strict_status"), "pending_repair_unbound");
        assert_eq!(j_str_of(row, "classification"), "pending_repair_unbound");
        assert!(!j_bool_of(row, "strict_admission_eligible"));
        assert!(j_bool_of(row, "pending_repair"));
        assert_eq!(j_str_of(row, "repair_status"), "pending_repair");
        assert!(j_bool_of(row, "repair_blocked"));
        assert!(!j_strs(row, "blocker_codes").is_empty());
        let evidence_refs = j_strs(row, "evidence_refs");
        assert!(!evidence_refs.is_empty());
        for reference in evidence_refs {
            let path = reference.split('#').next().unwrap_or("");
            assert!(root.join(path).is_file(), "{reference}");
        }
        assert!(j_int_of(row, "unbound_count") > 0);
        let unbound = j_get(row, "unbound_identifiers").as_arr().unwrap();
        assert_eq!(j_int_of(row, "unbound_count"), unbound.len() as i64);
        let changes = j_get(row, "required_template_changes").as_arr().unwrap();
        let mut change_ids: Vec<String> =
            changes.iter().map(|c| j_str_of(c, "identifier")).collect();
        change_ids.sort();
        let mut unbound_names: Vec<String> = unbound.iter().map(|u| j_str_of(u, "name")).collect();
        unbound_names.sort();
        assert_eq!(change_ids, unbound_names);
        for item in unbound {
            let lines: Vec<i64> = j_get(item, "lines")
                .as_arr()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            assert_eq!(lines.len() as i64, j_int_of(item, "occurrences"));
            let mut sorted = lines.clone();
            sorted.sort();
            assert_eq!(lines, sorted);
            assert_eq!(j_int_of(item, "first_line"), lines[0]);
            assert!(lines.iter().all(|n| *n > 0));
        }
        for change in changes {
            let template_source = j_str_of(change, "template_source");
            assert!(prl::PROVENANCE_SOURCES.contains(&template_source.as_str()));
            let source_text = fs::read_to_string(root.join(&template_source)).unwrap();
            let line_count = source_text.lines().count() as i64;
            let decl_start = j_int_of(change, "template_declaration_line");
            let decl_end = j_int_of(change, "template_declaration_end_line");
            assert!(decl_start >= 1);
            assert!(decl_start <= decl_end);
            assert!(decl_end <= line_count);
            assert!(!j_strs(change, "name_occurrence_lines_in_template").is_empty());
            assert!(!j_strs(change, "candidate_emitter_origins").is_empty());
            assert!(j_has(change, "known_emitter_history"));
            assert!(j_has(change, "upstream_helper"));
            assert!(!j_strs(change, "blocker_codes").is_empty());
            assert!(!j_str_of(change, "summary").is_empty());
        }
        let mut template_symbols = j_strs(row, "template_symbols");
        template_symbols.sort();
        let mut change_symbols: Vec<String> = j_get(row, "required_template_changes")
            .as_arr()
            .unwrap()
            .iter()
            .map(|c| j_str_of(c, "template_symbol"))
            .collect();
        change_symbols.sort();
        change_symbols.dedup();
        assert_eq!(template_symbols, change_symbols);
    }
}

#[test]
fn repair_groups_and_provenance_mapping() {
    let report = prl::derive_ledger(&repo_root()).expect("derive ledger");
    let rows = rows_by_task(&report);
    let groups = j_get(&report, "template_groups").as_arr().unwrap();
    assert!(!groups.is_empty());
    let mut group_tasks: BTreeSet<String> = BTreeSet::new();
    for group in groups {
        let tasks = j_strs(group, "tasks");
        assert_eq!(j_int_of(group, "row_count"), tasks.len() as i64);
        assert!(!j_strs(group, "identifiers").is_empty());
        assert!(!j_strs(group, "change_classes").is_empty());
        assert!(!j_strs(group, "repair_summaries").is_empty());
        group_tasks.extend(tasks);
    }
    assert_eq!(group_tasks, rows.keys().cloned().collect::<BTreeSet<_>>());

    let by_symbol: BTreeMap<(String, String), &J> = groups
        .iter()
        .map(|g| ((j_str_of(g, "source"), j_str_of(g, "symbol")), g))
        .collect();
    let emit = by_symbol
        .get(&(
            "src/tools/emit.rs".to_string(),
            "byte_order_derive".to_string(),
        ))
        .expect("emit byte_order_derive group");
    assert_eq!(j_int_of(emit, "row_count"), 16);
    let shift = by_symbol
        .get(&(
            "src/tools/shift_ir.rs".to_string(),
            "shift_small_shr_tactic".to_string(),
        ))
        .expect("shift_small_shr_tactic group");
    assert_eq!(j_strs(shift, "identifiers"), vec!["lemma1", "lemma2"]);

    let prov_names = j_get(&report, "provenance_by_name");
    assert_eq!(prov_names.as_obj().unwrap().len(), 12);
    assert_eq!(j_int_of(j_get(prov_names, "mmlemma"), "rows"), 3);
    assert_eq!(j_int_of(j_get(prov_names, "swlemma"), "rows"), 5);
    for (_, prov) in prov_names.as_obj().unwrap() {
        assert!(!j_str_of(prov, "identifier").is_empty());
        let origins = j_get(prov, "emitter_origins").as_arr().unwrap();
        assert!(!origins.is_empty());
        for origin in origins {
            let source = j_str_of(origin, "source");
            assert!(prl::PROVENANCE_SOURCES.contains(&source.as_str()));
            assert!(!j_strs(origin, "occurrence_lines").is_empty());
            let line_count = fs::read_to_string(repo_root().join(&source))
                .unwrap()
                .lines()
                .count() as i64;
            assert!(j_int_of(origin, "declaration_end_line") <= line_count);
        }
        assert!(j_has(prov, "repair_strategy"));
        assert!(j_has(prov, "upstream_helper"));
        assert!(j_has(prov, "known_emitter_history"));
    }
    let mm = j_get(prov_names, "mmlemma");
    assert_eq!(
        j_str_of(j_get(mm, "known_emitter_history"), "initial_emitter_commit"),
        "8c05be4fff0e012021e4432d9111e61ca76086d4"
    );
    let sw = j_get(prov_names, "swlemma");
    assert_eq!(
        j_str_of(j_get(sw, "known_emitter_history"), "initial_emitter_commit"),
        "c91ba8fb8911bd953bd6333cc1927d1f4157235a"
    );
    let mm_symbols: Vec<String> = j_get(mm, "emitter_origins")
        .as_arr()
        .unwrap()
        .iter()
        .map(|o| j_str_of(o, "symbol"))
        .collect();
    assert!(mm_symbols.contains(&"MONT_P384_MUL_CLOSE".to_string()));
    assert!(mm_symbols.contains(&"MONT_AMONTMUL_P384_ALT_CLOSE".to_string()));
    let sw_symbols: Vec<String> = j_get(sw, "emitter_origins")
        .as_arr()
        .unwrap()
        .iter()
        .map(|o| j_str_of(o, "symbol"))
        .collect();
    assert!(sw_symbols.contains(&"MONT_X86_P384_MUL_CLOSE".to_string()));
    assert!(sw_symbols.contains(&"MONT_X86_AMONTMUL_P384_ALT_CLOSE".to_string()));

    let mm_row = rows
        .get("arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT")
        .unwrap();
    assert_eq!(
        j_str_of(
            &j_get(mm_row, "required_template_changes").as_arr().unwrap()[0],
            "template_symbol"
        ),
        "MONT_P384_MUL_CLOSE"
    );
    let sw_row = rows
        .get("x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT")
        .unwrap();
    assert_eq!(
        j_str_of(
            &j_get(sw_row, "required_template_changes").as_arr().unwrap()[0],
            "template_symbol"
        ),
        "MONT_X86_MULX_P384_MONTMUL_CLOSE"
    );
}

#[test]
fn mismatch_and_missing_inputs_fail_closed() {
    let tmp = TempDir::new("prl-fail");
    let root = make_fixture(tmp.path());
    let report = prl::derive_ledger(&root).expect("initial fixture ledger");
    let rows = rows_by_task(&report);

    // Missing coverage ledger
    let cov = root.join(prl::COVERAGE_REL);
    let original = fs::read(&cov).unwrap();
    fs::remove_file(&cov).unwrap();
    assert!(prl::derive_ledger(&root).is_err());
    let proc = run_tool(&root, &["--check".to_string()]);
    assert_eq!(proc.code, 2);
    assert!(proc.stderr.contains("REFUSED"), "{}", proc.stderr);
    fs::write(&cov, &original).unwrap();

    // Missing scanner report
    let scanner_path = root.join(prl::SCANNER_REPORT_REL);
    let original_scanner = fs::read(&scanner_path).unwrap();
    fs::remove_file(&scanner_path).unwrap();
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&scanner_path, &original_scanner).unwrap();

    // Scanner summary count disagreement
    mutate_json_file(&scanner_path, |doc| {
        doc.get_mut("summary")
            .unwrap()
            .insert("unbound_rows", J::int(32));
    });
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&scanner_path, &original_scanner).unwrap();

    // Answer bytes changed without scanner refresh
    let target_answer = root.join(j_str_of(&rows[TASK_PENDING], "answer_path"));
    let original_answer = fs::read(&target_answer).unwrap();
    let mut changed = original_answer.clone();
    changed.push(b'\n');
    fs::write(&target_answer, &changed).unwrap();
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&target_answer, &original_answer).unwrap();

    // Strict status forged to eligible for a pending row
    let status_path = root.join(prl::STATUS_REPORT_REL);
    let original_status = fs::read(&status_path).unwrap();
    mutate_json_file(&status_path, |doc| {
        if let Some(rows) = doc.get_mut("rows").and_then(J::as_arr_mut) {
            for row in rows.iter_mut() {
                if row.get("task").and_then(J::as_str) == Some(TASK_PENDING) {
                    row.insert("strict_admission_eligible", J::bool(true));
                    row.insert("classification", J::str("self_contained_accepted"));
                    break;
                }
            }
        }
    });
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&status_path, &original_status).unwrap();

    // Evidence-refusals manifest missing a task
    let refusals_path = root.join(prl::EVIDENCE_REFUSALS_REL);
    let original_refusals = fs::read_to_string(&refusals_path).unwrap();
    let lines: Vec<&str> = original_refusals.lines().collect();
    let without_row: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| !line.starts_with(&format!("{TASK_PENDING},")))
        .collect();
    assert_eq!(without_row.len(), lines.len() - 1);
    fs::write(&refusals_path, without_row.join("\n") + "\n").unwrap();
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&refusals_path, &original_refusals).unwrap();

    // Coverage change without scanner refresh
    let cov_text = String::from_utf8(original.clone()).unwrap();
    let changed_cov = cov_text.replacen("\"official_accepted\"", "\"unsupported\"", 1);
    fs::write(&cov, changed_cov).unwrap();
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&cov, &original).unwrap();

    // Missing allowlist source file changes live scan result -> refuse
    let allow = root.join(prl::ALLOWLIST_REL);
    let original_allow = fs::read(&allow).unwrap();
    let mut allow_changed = original_allow.clone();
    allow_changed.push(b' ');
    fs::write(&allow, &allow_changed).unwrap();
    assert!(prl::derive_ledger(&root).is_err());
    fs::write(&allow, &original_allow).unwrap();
}

#[test]
fn deterministic_write_check_and_drift() {
    let tmp = TempDir::new("prl-write");
    let root = make_fixture(tmp.path());
    let first = run_tool(&root, &["--write".to_string()]);
    assert_eq!(first.code, 0, "{}", first.combined());
    assert!(
        first.stdout.contains("pending_repair_rows=33"),
        "{}",
        first.stdout
    );
    let json_path = root.join(prl::REPORT_JSON_REL);
    let md_path = root.join(prl::REPORT_MD_REL);
    assert!(json_path.is_file());
    assert!(md_path.is_file());
    let j1 = fs::read(&json_path).unwrap();
    let m1 = fs::read(&md_path).unwrap();
    let second = run_tool(&root, &["--write".to_string()]);
    assert_eq!(second.code, 0, "{}", second.combined());
    assert_eq!(fs::read(&json_path).unwrap(), j1);
    assert_eq!(fs::read(&md_path).unwrap(), m1);

    let check = run_tool(&root, &["--check".to_string()]);
    assert_eq!(check.code, 0, "{}", check.combined());
    assert!(
        check.stdout.contains("pending_repair_ledger: OK"),
        "{}",
        check.stdout
    );
    assert!(
        check.stdout.contains("dry_run_unchanged=true"),
        "{}",
        check.stdout
    );
    let md_text = fs::read_to_string(&md_path).unwrap();
    fs::write(&md_path, md_text + "drift\n").unwrap();
    let drift = run_tool(&root, &["--check".to_string()]);
    assert_eq!(drift.code, 1);
    assert!(drift.stderr.contains("DRIFT"), "{}", drift.stderr);

    let cov = root.join(prl::COVERAGE_REL);
    let before = fs::read(&cov).unwrap();
    let guarded = run_tool(
        &root,
        &[
            "--write".to_string(),
            "--json".to_string(),
            prl::COVERAGE_REL.to_string(),
            "--md".to_string(),
            prl::REPORT_MD_REL.to_string(),
        ],
    );
    assert_eq!(guarded.code, 2);
    assert!(guarded.stderr.contains("REFUSED"), "{}", guarded.stderr);
    assert_eq!(fs::read(&cov).unwrap(), before);
}

#[test]
fn raw_edit_refusal_and_dry_run_hash_guard() {
    let report = prl::derive_ledger(&repo_root()).expect("real ledger");
    let rows = rows_by_task(&report);
    let row = &rows[TASK_PENDING];
    for protected in [
        prl::COVERAGE_REL.to_string(),
        j_str_of(row, "answer_path"),
        prl::EVIDENCE_REFUSALS_REL.to_string(),
        prl::STATUS_REPORT_REL.to_string(),
        prl::SCANNER_REPORT_REL.to_string(),
    ] {
        assert!(prl::refuse_raw_mutation(&protected).is_err(), "{protected}");
    }
    prl::refuse_raw_mutation(prl::REPORT_JSON_REL).expect("report json path allowed");
    prl::refuse_raw_mutation(prl::REPORT_MD_REL).expect("report md path allowed");

    assert!(prl::require_sanctioned_repair(row, None).is_err());
    assert!(
        prl::require_sanctioned_repair(row, Some(&J::obj([("raw_edit", J::bool(true))]))).is_err()
    );
    let mut forged = row.clone();
    forged.insert("strict_admission_eligible", J::bool(true));
    assert!(prl::require_sanctioned_repair(&forged, None).is_err());

    let partial = J::obj([
        ("emitter_commit", J::str("abc1234")),
        (
            "emission_receipt",
            J::str("research/receipts/fake-emission.md"),
        ),
        ("evaluator_verdict", J::str("OK")),
        (
            "evaluator_receipt",
            J::str("research/receipts/fake-eval.md"),
        ),
        (
            "sealed_replay_receipt",
            J::str("research/receipts/fake-replay.md"),
        ),
        ("admission_channel", J::str("sanctioned")),
        (
            "admission_receipt",
            J::str("research/receipts/fake-admission.md"),
        ),
        ("new_answer_sha256", J::str(j_str_of(row, "answer_sha256"))),
        ("live_scanner_status", J::str("self_contained")),
    ]);
    assert!(prl::require_sanctioned_repair(row, Some(&partial)).is_err());
    let mut partial2 = partial.clone();
    partial2.insert("new_answer_sha256", J::str("0".repeat(64)));
    partial2.insert("live_scanner_status", J::str("unbound"));
    assert!(prl::require_sanctioned_repair(row, Some(&partial2)).is_err());
    let mut partial3 = partial2;
    partial3.insert("live_scanner_status", J::str("self_contained"));
    partial3.insert("admission_channel", J::str("raw-edit"));
    assert!(prl::require_sanctioned_repair(row, Some(&partial3)).is_err());

    let tmp = TempDir::new("prl-dry");
    let root = make_fixture(tmp.path());
    let ledger = prl::derive_ledger(&root).expect("fixture ledger");
    let dry = prl::verify_dry_run_plan(&root, &ledger).expect("dry run");
    assert!(j_bool_of(&dry, "coverage_sha256_unchanged"));
    assert!(j_bool_of(&dry, "answer_hashes_unchanged"));
    assert_eq!(j_int_of(&dry, "answer_files_checked"), 33);
    assert!(!j_bool_of(&dry, "raw_mutation_detected"));

    let answer_path = root.join(j_str_of(row, "answer_path"));
    let original_answer = fs::read(&answer_path).unwrap();
    let mut changed = original_answer.clone();
    changed.push(b'\n');
    fs::write(&answer_path, &changed).unwrap();
    assert!(prl::verify_dry_run_plan(&root, &ledger).is_err());
    fs::write(&answer_path, &original_answer).unwrap();

    let cov_path = root.join(prl::COVERAGE_REL);
    let original_cov = fs::read(&cov_path).unwrap();
    let mut changed_cov = original_cov.clone();
    changed_cov.push(b'\n');
    fs::write(&cov_path, changed_cov).unwrap();
    assert!(prl::verify_dry_run_plan(&root, &ledger).is_err());
    fs::write(&cov_path, &original_cov).unwrap();
}

#[test]
fn no_mutation_of_coverage_evidence_answer_inputs() {
    let root = repo_root();
    let protected = [
        prl::COVERAGE_REL,
        prl::SCANNER_REPORT_REL,
        prl::STATUS_REPORT_REL,
        prl::EVIDENCE_REFUSALS_REL,
        prl::ALLOWLIST_REL,
        prl::EMIT_RS_REL,
        prl::SHIFT_IR_REL,
        "research/axis-a/coverage-summary.json",
        "research/axis-a/evidence-dimensions.csv",
    ];
    let report = prl::derive_ledger(&root).expect("real ledger");
    let rows = j_get(&report, "rows").as_arr().unwrap();
    let mut protected_list: Vec<String> = protected.iter().map(|s| s.to_string()).collect();
    for row in rows {
        protected_list.push(j_str_of(row, "answer_path"));
        protected_list.push(j_str_of(row, "query_path"));
    }
    let before: BTreeMap<String, String> = protected_list
        .iter()
        .map(|rel| (rel.clone(), sha256_file(&root.join(rel))))
        .collect();
    let dry = prl::verify_dry_run_plan(&root, &report).expect("dry run");
    assert_eq!(j_int_of(&dry, "answer_files_checked"), 33);
    let proc = run_tool(&root, &["--check".to_string()]);
    assert_eq!(proc.code, 0, "{}", proc.combined());
    let after: BTreeMap<String, String> = protected_list
        .iter()
        .map(|rel| (rel.clone(), sha256_file(&root.join(rel))))
        .collect();
    assert_eq!(before, after);
}
