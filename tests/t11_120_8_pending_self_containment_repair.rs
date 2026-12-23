//! T11.120.8 tests: deterministic pending self-containment repair plan,
//! sanctioned-only enforcement and honest strict-headline accounting.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::py_json::{self, ParseOptions, J};
use tekmerion::tools::self_containment_repair as scr;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11120-8-{label}-{}-{serial}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }
}

struct RepoTemp {
    rel: String,
    path: PathBuf,
}

impl RepoTemp {
    fn new(label: &str) -> RepoTemp {
        let serial = COUNTER.fetch_add(1, Ordering::SeqCst);
        let rel = format!(
            "target/t11_120_8_test_{label}_{}_{}",
            std::process::id(),
            serial
        );
        let path = repo_root().join(&rel);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        RepoTemp { rel, path }
    }
}

impl Drop for RepoTemp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn parse_j_file(path: &Path) -> J {
    let text = fs::read_to_string(path).unwrap();
    py_json::parse(&text, ParseOptions::strict_wire()).unwrap()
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

fn j_strings(value: &J, key: &str) -> Vec<String> {
    j_get(value, key)
        .as_arr()
        .unwrap_or_else(|| panic!("{key} not array"))
        .iter()
        .map(|item| item.as_str().unwrap_or("").to_string())
        .collect()
}

fn rows_by_task(plan: &J) -> std::collections::BTreeMap<String, J> {
    j_get(plan, "rows")
        .as_arr()
        .unwrap()
        .iter()
        .map(|row| (j_str_of(row, "task"), row.clone()))
        .collect()
}

#[test]
fn repair_plan_is_deterministic_and_accounts_all_33_rows() {
    let root = repo_root();
    let first = scr::derive_repair_plan(&root).expect("derive plan");
    let second = scr::derive_repair_plan(&root).expect("derive plan twice");
    assert_eq!(first.dumps_canonical(true), second.dumps_canonical(true));

    assert_eq!(j_str_of(&first, "schema"), scr::SCHEMA);
    assert_eq!(j_str_of(&first, "task"), scr::TASK);
    assert_eq!(
        j_str_of(j_get(&first, "official_coverage"), "headline"),
        "279/898"
    );
    let summary = j_get(&first, "summary");
    assert_eq!(j_int_of(summary, "pending_repair_rows"), 33);
    assert_eq!(j_int_of(summary, "distinct_unbound_identifiers"), 12);
    assert_eq!(j_int_of(summary, "unbound_identifier_occurrences"), 37);
    assert_eq!(
        j_int_of(summary, "needs_emitter_change_and_refreeze_rows"),
        33
    );
    assert_eq!(j_int_of(summary, "repairable_via_existing_generation"), 0);
    assert_eq!(j_int_of(summary, "repaired_by_sanctioned_tooling"), 0);
    assert_eq!(j_int_of(summary, "pending_after_repair"), 33);
    assert_eq!(
        j_int_of(summary, "strict_admission_eligible_rows_in_plan"),
        0
    );

    let blocker_counts = j_get(summary, "blocker_counts");
    assert_eq!(j_int_of(blocker_counts, scr::BLOCKER_SRC_CHANGE), 33);
    assert_eq!(j_int_of(blocker_counts, scr::BLOCKER_CONSULTED), 33);
    assert_eq!(j_int_of(blocker_counts, scr::BLOCKER_EMITTER_UNBOUND), 33);
    assert_eq!(j_int_of(blocker_counts, scr::BLOCKER_EVIDENCE), 33);
    assert_eq!(
        blocker_counts
            .get(scr::BLOCKER_SPENT_MANIFEST)
            .and_then(|v| v.as_i64())
            .unwrap_or(0),
        0
    );

    let rows = rows_by_task(&first);
    assert_eq!(rows.len(), 33);
    let mut name_rows: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
    for (task, row) in &rows {
        assert_eq!(
            j_str_of(row, "disposition"),
            scr::DISPOSITION_BLOCKED,
            "{task}"
        );
        assert!(j_bool_of(row, "pending_repair"), "{task}");
        assert!(!j_bool_of(row, "strict_admission_eligible"), "{task}");
        assert!(!j_bool_of(row, "repaired"), "{task}");
        assert!(
            !j_bool_of(row, "repairable_via_existing_generation"),
            "{task}"
        );
        assert_eq!(j_str_of(row, "repair_status"), "pending_repair");
        assert!(!j_strings(row, "repair_sites").is_empty(), "{task}");
        let codes = j_strings(row, "blocker_codes");
        for expected in [
            scr::BLOCKER_SRC_CHANGE,
            scr::BLOCKER_CONSULTED,
            scr::BLOCKER_EMITTER_UNBOUND,
            scr::BLOCKER_EVIDENCE,
        ] {
            assert!(
                codes.iter().any(|code| code == expected),
                "{task} missing {expected}: {codes:?}"
            );
        }
        let generation = j_get(row, "sanctioned_generation");
        assert!(j_bool_of(generation, "exists"), "{task}");
        assert!(j_bool_of(generation, "matches_answer"), "{task}");
        assert!(!j_bool_of(generation, "self_contained"), "{task}");
        for item in j_get(row, "unbound_identifiers").as_arr().unwrap() {
            let name = j_str_of(item, "name");
            *name_rows.entry(name).or_insert(0) += 1;
        }
    }
    assert_eq!(name_rows.get("mmlemma").copied(), Some(3));
    assert_eq!(name_rows.get("swlemma").copied(), Some(5));
    assert_eq!(
        rows_by_task(&first)["arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT"]
            .get("blocker_codes")
            .unwrap()
            .as_arr()
            .unwrap()
            .iter()
            .filter(|code| code.as_str() == Some(scr::BLOCKER_SPENT_MANIFEST))
            .count(),
        0
    );
}

#[test]
fn cli_write_check_tamper_and_protected_path_refusal() {
    let root = repo_root();
    let tmp = RepoTemp::new("cli");
    let json_rel = format!("{}/plan.json", tmp.rel);
    let md_rel = format!("{}/plan.md", tmp.rel);
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_self_containment_repair"))
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };

    let output = run(&[
        "--root",
        root.to_str().unwrap(),
        "--write",
        "--json",
        &json_rel,
        "--md",
        &md_rel,
    ]);
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("needs_emitter_change_and_refreeze=33"),
        "{stdout}"
    );
    assert!(stdout.contains("headline_updated=false"), "{stdout}");
    assert!(tmp.path.join("plan.json").is_file());
    assert!(tmp.path.join("plan.md").is_file());

    let output = run(&[
        "--root",
        root.to_str().unwrap(),
        "--check",
        "--json",
        &json_rel,
        "--md",
        &md_rel,
    ]);
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("plan drift=false"), "{stdout}");

    // A tampered committed report is detected as drift.
    let json_path = tmp.path.join("plan.json");
    let mut text = fs::read_to_string(&json_path).unwrap();
    text.push('\n');
    fs::write(&json_path, text).unwrap();
    let output = run(&[
        "--root",
        root.to_str().unwrap(),
        "--check",
        "--json",
        &json_rel,
        "--md",
        &md_rel,
    ]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("DRIFT:"), "{stderr}");

    // Raw-edit attempt on protected answer/ledger paths is refused by the CLI.
    for protected in [
        "research/axis-a/coverage.csv",
        "research/axis-a/answer-self-containment.json",
        "research/axis-a/observations/arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT/answer.fed",
        "src/tools/emit.rs",
    ] {
        let output = run(&[
            "--root",
            root.to_str().unwrap(),
            "--write",
            "--json",
            protected,
            "--md",
            &md_rel,
        ]);
        assert_eq!(output.status.code(), Some(2), "{protected}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("raw-mutation-refused"), "{protected}: {stderr}");
    }
    // The protected inputs are byte-identical after the refused writes.
    let written = parse_j_file(&tmp.path.join("plan.json"));
    let mut hashes = Vec::new();
    for (key, value) in j_get(&written, "source_hashes").as_obj().unwrap() {
        hashes.push((key.clone(), value.as_str().unwrap().to_string()));
    }
    for (rel, expected) in hashes {
        let actual = tekmerion::tools::sha256::hex_file(&root.join(&rel)).unwrap();
        assert_eq!(actual, expected, "{rel} changed");
    }
}

#[test]
fn sanctioned_only_enforcement_refuses_raw_edits_and_incomplete_evidence() {
    let root = repo_root();
    for protected in [
        "research/axis-a/coverage.csv",
        "research/axis-a/answer-self-containment.json",
        "research/axis-a/self-containment-admission-status.json",
        "tools/answer_self_containment_allowlist.json",
        "research/axis-a/evidence-refusals.csv",
        "src/tools/emit.rs",
        "src/tools/shift_ir.rs",
        "research/axis-a/observations",
        "research/axis-a/observations/arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT/answer.fed",
    ] {
        let error = scr::refuse_raw_edit(protected).unwrap_err();
        assert!(
            error.message().contains("raw-mutation-refused"),
            "{protected}: {}",
            error.message()
        );
    }
    let tmp = RepoTemp::new("write");
    let safe = format!("{}/scratch.txt", tmp.rel);
    scr::refuse_raw_edit(&safe).unwrap();
    scr::sanctioned_write_text(&root, &safe, "ok\n").unwrap();
    assert_eq!(
        fs::read_to_string(tmp.path.join("scratch.txt")).unwrap(),
        "ok\n"
    );
    for protected in [
        "research/axis-a/coverage.csv",
        "research/axis-a/observations/arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT/answer.fed",
        ".bench/anything",
        "../outside",
    ] {
        let error = scr::sanctioned_write_text(&root, protected, "bad\n").unwrap_err();
        assert!(
            error.message().contains("raw-mutation-refused"),
            "{protected}: {}",
            error.message()
        );
    }

    let plan = scr::derive_repair_plan(&root).unwrap();
    let rows = rows_by_task(&plan);
    let (task, row) = rows.iter().next().expect("one pending row");
    let old_sha = j_str_of(row, "answer_sha256");
    let coverage_before =
        tekmerion::tools::sha256::hex_file(&root.join("research/axis-a/coverage.csv")).unwrap();
    let answer_rel = j_str_of(row, "answer_path");
    let answer_before = tekmerion::tools::sha256::hex_file(&root.join(&answer_rel)).unwrap();

    // No evidence or incomplete evidence is refused.
    let empty = J::Obj(Vec::new());
    let error = scr::apply_sanctioned_evidence(&root, task, &empty).unwrap_err();
    assert!(
        error.message().contains("raw-repair-refused"),
        "{}",
        error.message()
    );

    let valid_receipts = [
        "research/receipts/xcii747-answer-self-containment-audit.md",
        "research/receipts/xcii755-self-containment-replay-gate.md",
        "research/receipts/t11_120_guards_census_metrics_adversarial.md",
        "research/receipts/xcii364-bound-adjudication.md",
    ];
    let complete = |new_sha: &str, live: &str, verdict: &str, channel: &str, receipts: &[&str]| {
        J::obj(vec![
            ("task", J::str(task.clone())),
            ("emitter_commit", J::str("deadbeef")),
            ("emission_receipt", J::str(receipts[0])),
            ("evaluator_verdict", J::str(verdict)),
            ("evaluator_receipt", J::str(receipts[1])),
            ("sealed_replay_receipt", J::str(receipts[2])),
            ("admission_channel", J::str(channel)),
            ("admission_receipt", J::str(receipts[3])),
            ("new_answer_sha256", J::str(new_sha)),
            ("live_scanner_status", J::str(live)),
        ])
    };
    let fresh = "0".repeat(64);

    let error = scr::apply_sanctioned_evidence(
        &root,
        task,
        &complete(
            &old_sha,
            "self_contained",
            "OK",
            "sanctioned",
            &valid_receipts,
        ),
    )
    .unwrap_err();
    assert!(
        error.message().contains("answer-digest-not-replaced"),
        "{}",
        error.message()
    );
    let error = scr::apply_sanctioned_evidence(
        &root,
        task,
        &complete(&fresh, "unbound", "OK", "sanctioned", &valid_receipts),
    )
    .unwrap_err();
    assert!(
        error.message().contains("live-scanner-not-clean"),
        "{}",
        error.message()
    );
    let error = scr::apply_sanctioned_evidence(
        &root,
        task,
        &complete(
            &fresh,
            "self_contained",
            "FAIL",
            "sanctioned",
            &valid_receipts,
        ),
    )
    .unwrap_err();
    assert!(
        error.message().contains("evaluator-not-ok"),
        "{}",
        error.message()
    );
    let error = scr::apply_sanctioned_evidence(
        &root,
        task,
        &complete(&fresh, "self_contained", "OK", "manual", &valid_receipts),
    )
    .unwrap_err();
    assert!(
        error.message().contains("admission-channel-not-sanctioned"),
        "{}",
        error.message()
    );
    let missing_receipts = [
        "research/receipts/t11_120_8_missing_a.md",
        "research/receipts/t11_120_8_missing_b.md",
        "research/receipts/t11_120_8_missing_c.md",
        "research/receipts/t11_120_8_missing_d.md",
    ];
    let error = scr::apply_sanctioned_evidence(
        &root,
        task,
        &complete(
            &fresh,
            "self_contained",
            "OK",
            "sanctioned",
            &missing_receipts,
        ),
    )
    .unwrap_err();
    assert!(
        error.message().contains("receipt-missing"),
        "{}",
        error.message()
    );

    // Complete sanctioned evidence is validated as a transition only; no raw
    // artifact is modified.
    let transition = scr::apply_sanctioned_evidence(
        &root,
        task,
        &complete(
            &fresh,
            "self_contained",
            "OK",
            "sanctioned",
            &valid_receipts,
        ),
    )
    .unwrap();
    assert_eq!(j_str_of(&transition, "task"), task.as_str());
    assert!(!j_bool_of(&transition, "raw_mutation"));
    assert!(j_bool_of(&transition, "receipts_verified"));
    assert!(j_bool_of(&transition, "strict_headline_unchanged"));
    assert_eq!(
        j_str_of(&transition, "transition"),
        "pending_repair -> sanctioned_repair_evidence_complete"
    );
    let coverage_after =
        tekmerion::tools::sha256::hex_file(&root.join("research/axis-a/coverage.csv")).unwrap();
    let answer_after = tekmerion::tools::sha256::hex_file(&root.join(&answer_rel)).unwrap();
    assert_eq!(coverage_before, coverage_after);
    assert_eq!(answer_before, answer_after);
}

#[test]
fn outcome_classification_never_fakes_repair() {
    assert_eq!(
        scr::classify_repair_outcome(false, true, false),
        scr::DISPOSITION_NEEDS_EMITTER_REFRESH
    );
    assert_eq!(
        scr::classify_repair_outcome(true, false, false),
        scr::DISPOSITION_NEEDS_EMITTER_REFRESH
    );
    assert_eq!(
        scr::classify_repair_outcome(true, true, false),
        scr::DISPOSITION_REPAIRABLE
    );
    assert_eq!(
        scr::classify_repair_outcome(true, true, true),
        scr::DISPOSITION_REPAIRED
    );
}

#[cfg(unix)]
#[test]
fn sanctioned_generation_probe_scans_output_and_refuses_protected_destinations() {
    use std::os::unix::fs::PermissionsExt;

    let root = repo_root();
    let tmp = TempDir::new("probe");
    let plan = scr::derive_repair_plan(&root).unwrap();
    let rows = rows_by_task(&plan);
    let row = &rows["arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT"];

    let clean_script = tmp.path.join("emit_clean.sh");
    fs::write(&clean_script, "#!/bin/sh\nout=\"\"\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --out) shift; out=\"$1\";;\n  esac\n  shift\ndone\nprintf '(fun g -> g)\\n' > \"$out\"\n").unwrap();
    fs::set_permissions(&clean_script, fs::Permissions::from_mode(0o755)).unwrap();
    let out_dir = tmp.path.join("out_clean");
    let result =
        scr::probe_row_generation(&root, row, &out_dir, &clean_script, &clean_script).unwrap();
    assert!(j_bool_of(&result, "ok"), "probe failed: {:?}", result);
    assert!(!j_bool_of(&result, "matches_answer"));
    assert!(j_bool_of(&result, "self_contained"), "{:?}", result);
    assert!(j_strings(&result, "unbound_identifiers").is_empty());

    let unbound_script = tmp.path.join("emit_unbound.sh");
    fs::write(&unbound_script, "#!/bin/sh\nout=\"\"\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --out) shift; out=\"$1\";;\n  esac\n  shift\ndone\nprintf 'MATCH_MP_TAC mmlemma THEN SIMP_TAC[]\\n' > \"$out\"\n").unwrap();
    fs::set_permissions(&unbound_script, fs::Permissions::from_mode(0o755)).unwrap();
    let out_dir2 = tmp.path.join("out_unbound");
    let result =
        scr::probe_row_generation(&root, row, &out_dir2, &unbound_script, &unbound_script).unwrap();
    assert!(j_bool_of(&result, "ok"));
    assert!(!j_bool_of(&result, "self_contained"));
    assert!(j_strings(&result, "unbound_identifiers")
        .iter()
        .any(|name| name == "mmlemma"));

    // A probe output inside a protected observation path is refused before any
    // process is launched or directory created.
    let refused = scr::probe_row_generation(
        &root,
        row,
        &root.join("research/axis-a/observations"),
        &clean_script,
        &clean_script,
    )
    .unwrap_err();
    assert!(refused.contains("raw-mutation-refused"), "{refused}");
    let refused_bench = scr::probe_row_generation(
        &root,
        row,
        &root.join(".bench/probe-t11-120-8"),
        &clean_script,
        &clean_script,
    )
    .unwrap_err();
    assert!(
        refused_bench.contains("raw-mutation-refused"),
        "{refused_bench}"
    );
}

#[cfg(unix)]
#[test]
fn probe_cli_identifies_repairable_candidates_without_marking_repaired() {
    use std::os::unix::fs::PermissionsExt;

    let root = repo_root();
    let tmp = TempDir::new("probe_cli");
    let script = tmp.path.join("emit_clean.sh");
    fs::write(&script, "#!/bin/sh\nout=\"\"\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --out) shift; out=\"$1\";;\n  esac\n  shift\ndone\nprintf '(fun g -> g)\\n' > \"$out\"\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let out_dir = tmp.path.join("probe_out");
    let output = Command::new(env!("CARGO_BIN_EXE_self_containment_repair"))
        .args([
            "--root",
            root.to_str().unwrap(),
            "--probe-generation",
            "--probe-out",
            out_dir.to_str().unwrap(),
            "--emit-bin",
            script.to_str().unwrap(),
            "--emit-x86-bin",
            script.to_str().unwrap(),
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("probe self_contained=33"), "{stdout}");
    assert!(
        stdout.contains("needs_emitter_change_and_refreeze=0"),
        "{stdout}"
    );
    assert!(stdout.contains("repairable=33"), "{stdout}");
    assert!(stdout.contains("repaired=0"), "{stdout}");
    assert!(stdout.contains("pending_after=33"), "{stdout}");
    assert!(stdout.contains("headline_updated=false"), "{stdout}");
    assert!(
        stdout.contains("246 self-contained accepted + 33 pending repair"),
        "{stdout}"
    );
}

#[test]
fn derived_byte_order_rows_emit_self_contained_answers() {
    let root = repo_root();
    let plan = scr::derive_repair_plan(&root).unwrap();
    let rows = rows_by_task(&plan);
    let byte_order: Vec<(&String, &J)> = rows
        .iter()
        .filter(|(_, row)| {
            j_get(row, "unbound_identifiers")
                .as_arr()
                .unwrap()
                .iter()
                .any(|item| {
                    let name = j_str_of(item, "name");
                    name.starts_with("BIGNUM_FROMBEBYTES_")
                        || name.starts_with("BIGNUM_FROMLEBYTES_")
                })
        })
        .collect();
    assert_eq!(
        byte_order.len(),
        16,
        "expected the 16 byte-order derived rows"
    );
    let (symbols, _cfg) = tekmerion::tools::answer_self_containment::load_allowlist(&root).unwrap();
    let tmp = TempDir::new("byte_order");
    let mut failures: Vec<String> = Vec::new();
    for (task, row) in &byte_order {
        let arch = j_str_of(row, "arch");
        let bin = if arch == "x86" {
            env!("CARGO_BIN_EXE_emit_x86")
        } else {
            env!("CARGO_BIN_EXE_emit")
        };
        let out = tmp.path.join(format!("{}.answer", task.replace('.', "_")));
        let output = Command::new(bin)
            .args([
                "--task",
                task.as_str(),
                "--mode",
                "answer",
                "--out",
                out.to_str().unwrap(),
            ])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{task}: emit failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let answer = fs::read_to_string(&out).unwrap();
        let query = fs::read_to_string(root.join(j_str_of(row, "query_path"))).unwrap();
        let scanned = tekmerion::tools::answer_self_containment::scan_answer(
            task.as_str(),
            &answer,
            &query,
            &symbols,
        );
        let status = scanned.get_str("status").unwrap_or("");
        if status != "self_contained" {
            let names: Vec<String> = scanned
                .get("unbound_identifiers")
                .and_then(|v| v.as_array())
                .unwrap_or(&[])
                .iter()
                .filter_map(|item| item.get_str("name").map(str::to_string))
                .collect();
            failures.push(format!("{task}: status={status} unbound={names:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn strict_headline_is_unchanged_and_reported_honestly() {
    let root = repo_root();
    let plan = scr::derive_repair_plan(&root).unwrap();
    let status = parse_j_file(&root.join("research/axis-a/self-containment-admission-status.json"));
    let status_summary = j_get(&status, "summary");
    let status_headline = j_str_of(status_summary, "strict_headline");
    assert_eq!(
        status_headline,
        "246 self-contained accepted + 33 pending repair"
    );
    assert_eq!(j_str_of(&plan, "strict_headline"), status_headline);
    assert!(j_bool_of(&plan, "strict_headline_honest"));
    assert!(!j_bool_of(&plan, "headline_updated"));

    let update = j_get(&plan, "headline_update");
    assert_eq!(j_str_of(update, "previous"), status_headline);
    assert_eq!(j_str_of(update, "current"), status_headline);
    assert!(!j_bool_of(update, "changed"));
    assert!(j_bool_of(update, "honest"));
    let statement = j_str_of(update, "statement");
    assert!(statement.contains("not raised toward 279"), "{statement}");

    let strict = j_get(&plan, "strict_admission");
    assert_eq!(j_int_of(strict, "self_contained_accepted"), 246);
    assert_eq!(j_int_of(strict, "pending_repair_unbound"), 33);
    assert_eq!(j_int_of(strict, "repaired_by_sanctioned_tooling"), 0);
    assert_eq!(
        j_int_of(strict, "needs_emitter_change_and_refreeze_rows"),
        33
    );
    let clean = j_get(&plan, "clean_provenance");
    assert!(j_bool_of(clean, "separate_from_strict_self_containment"));
    assert_eq!(j_int_of(clean, "strict_self_contained_accepted"), 246);
    assert_eq!(j_int_of(clean, "strict_pending_repair"), 33);
    assert_eq!(j_int_of(clean, "included_rows"), 1);
    assert_eq!(j_int_of(strict, "pending_after_repair"), 33);
    assert!(j_bool_of(strict, "status_report_unchanged"));

    let rows = j_get(&plan, "rows").as_arr().unwrap();
    let eligible = rows
        .iter()
        .filter(|row| j_bool_of(row, "strict_admission_eligible"))
        .count();
    let repaired = rows.iter().filter(|row| j_bool_of(row, "repaired")).count();
    let pending = rows
        .iter()
        .filter(|row| j_bool_of(row, "pending_repair"))
        .count();
    assert_eq!(eligible, 0);
    assert_eq!(repaired, 0);
    assert_eq!(pending, 33);
}
