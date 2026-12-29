//! Ported `tests/test_marginal_cost.py` (T11.131.8e).
//!
//! Exercises the native `marginal_cost` binary and library over bounded
//! temporary git repositories and the committed artifacts. Footer parsing and
//! erratum handling are asserted through `build_metric`'s `receipts` section
//! (the parser helpers are private in the native module). No Python runtime,
//! no network, no proof/kernel run.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tekmerion::tools::marginal_cost as mc;
use tekmerion::tools::measurement_util::{read_json_py, PValue};

use crate::support::*;

fn run_tool(args: &[String]) -> Run {
    run_bin_in("marginal_cost", args, &repo_root(), &[])
}

fn build_metric_parsed(root: &Path) -> (PValue, String) {
    mc::build_metric(root).expect("metric build")
}

fn pv<'a>(value: &'a PValue, path: &[&str]) -> &'a PValue {
    pv_path(value, path)
}

fn pv_obj_map<'a>(value: &'a PValue, path: &[&str]) -> BTreeMap<String, &'a PValue> {
    pv_path(value, path)
        .as_obj()
        .map(|members| members.iter().map(|(k, v)| (k.clone(), v)).collect())
        .unwrap_or_default()
}

fn pv_strings(value: &PValue, path: &[&str]) -> Vec<String> {
    pv_path(value, path)
        .as_arr()
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn coverage_csv(rows: &[(&str, &str, &str, &str, &str, &str, &str, &str)]) -> String {
    let mut out = String::from("task,arch,op,family,status,solver,provenance,construction\n");
    for row in rows {
        out.push_str(&row.0);
        out.push(',');
        out.push_str(row.1);
        out.push(',');
        out.push_str(row.2);
        out.push(',');
        out.push_str(row.3);
        out.push(',');
        out.push_str(row.4);
        out.push(',');
        out.push_str(row.5);
        out.push(',');
        out.push_str(row.6);
        out.push(',');
        out.push_str(row.7);
        out.push('\n');
    }
    out
}

fn commit_and_tag(root: &Path, message: &str, tag: Option<&str>) -> String {
    let sha = commit_all(root, message);
    if let Some(tag) = tag {
        let env = fixed_git_env("Test Author", "test@example.invalid");
        git(root, &["tag", tag], &env);
    }
    sha
}

fn minimal_snapshot_files(
    root: &Path,
    coverage_rows: &[(&str, &str, &str, &str, &str, &str, &str, &str)],
    receipts: &[(&str, &str)],
) {
    write_text(
        root,
        "research/axis-a/coverage.csv",
        &coverage_csv(coverage_rows),
    );
    let first_task = coverage_rows[0].0;
    write_text(
        root,
        "research/axis-a/current-emission.csv",
        &format!("task,matches\n{first_task},yes\n"),
    );
    write_text(
        root,
        "research/axis-a/kernel-lemmas.json",
        "{\"lemmas\": []}\n",
    );
    write_text(
        root,
        "research/axis-a/conservation-lemmas.json",
        "{\"lemmas\": []}\n",
    );
    write_text(
        root,
        "src/tools/arith_derive/pass_close_primitives.rs",
        "pub const ALPHA: &str = alpha_text!();\n",
    );
    write_text(root, "research/dev-corpus/shared/a.ml", "let a = 1\n");
    write_text(
        root,
        "research/axis-a/construction-records/hand-choices.csv",
        "task,count,still_hand_supplied,routine_specific_hand_authored_texts,record_sha256\n",
    );
    for (path, content) in receipts {
        write_text(root, path, content);
    }
}

fn receipt_repo(tag: &str, receipts: &[(&str, &str)]) -> TempDir {
    let tmp = TempDir::new(tag);
    let root = tmp.path();
    init_git_repo(root);
    let row = (
        "arm.bignum_add.BIGNUM_ADD_CORRECT",
        "arm",
        "add",
        "f1",
        "official_accepted",
        "solver-free",
        "structural",
        "generated:research/receipts/r.md",
    );
    minimal_snapshot_files(root, &[row], receipts);
    commit_and_tag(root, "base", Some("v0.1.0"));
    write_text(root, "research/receipts/z.txt", "advance\n");
    commit_and_tag(root, "second", None);
    tmp
}

fn full_fixture_repo(root: &Path) -> String {
    init_git_repo(root);
    let task_a = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let task_b = "x86.bignum_sub.BIGNUM_SUB_CORRECT";
    let task_u = "arm.bignum_mul.BIGNUM_MUL_CORRECT";
    write_text(
        root,
        "research/axis-a/coverage.csv",
        &coverage_csv(&[
            (
                task_a,
                "arm",
                "add",
                "f1",
                "official_accepted",
                "solver-free",
                "structural",
                "generated:research/receipts/r1.md",
            ),
            (
                task_u,
                "arm",
                "mul",
                "f3",
                "unsupported",
                "solver-free",
                "structural",
                "",
            ),
        ]),
    );
    write_text(
        root,
        "research/axis-a/current-emission.csv",
        &format!("task,matches\n{task_a},yes\n"),
    );
    write_text(
        root,
        "research/axis-a/kernel-lemmas.json",
        "{\"lemmas\": [{\"id\": \"K1\"}]}\n",
    );
    write_text(
        root,
        "research/axis-a/conservation-lemmas.json",
        "{\"lemmas\": []}\n",
    );
    write_text(
        root,
        "src/tools/arith_derive/pass_close_primitives.rs",
        "pub const ALPHA: &str = alpha_text!();\npub const BETA: &str = beta_text!();\n",
    );
    write_text(root, "research/dev-corpus/shared/a.ml", "let a = 1\n");
    write_text(
        root,
        "research/receipts/r1.md",
        "# R1\n\nNo footer recorded.\n",
    );
    commit_and_tag(root, "base", Some("v0.1.0"));

    write_text(
        root,
        "research/axis-a/coverage.csv",
        &coverage_csv(&[
            (
                task_a,
                "arm",
                "add",
                "f1",
                "official_accepted",
                "solver-free",
                "structural",
                "generated:research/receipts/r1.md",
            ),
            (
                task_b,
                "x86",
                "sub",
                "f2",
                "official_accepted",
                "solver-free",
                "structural",
                "generated:research/receipts/r2.md",
            ),
            (
                task_u,
                "arm",
                "mul",
                "f3",
                "unsupported",
                "solver-free",
                "structural",
                "",
            ),
        ]),
    );
    write_text(
        root,
        "research/axis-a/current-emission.csv",
        &format!("task,matches\n{task_a},yes\n{task_b},no\n"),
    );
    write_text(
        root,
        "research/axis-a/kernel-lemmas.json",
        "{\"lemmas\": [{\"id\": \"K1\"}]}\n",
    );
    write_text(
        root,
        "src/tools/arith_derive/pass_close_primitives.rs",
        "pub const ALPHA: &str = alpha_text!();\npub const BETA: &str = beta_text!();\n\
         pub const GAMMA: &str = gamma_text!();\npub const DELTA: &str = delta_text!();\n",
    );
    write_text(root, "research/dev-corpus/shared/b.ml", "let b = 2\n");
    write_text(
        root,
        "research/receipts/r2.md",
        "# R2\n\n<!-- TEKMERION_HARNESS_SESSIONS -->\n\
         kernel_sessions=6 elapsed_s=20.000 max_session_s=6.000 nonzero_rc=0\n\
         <!-- END TEKMERION_HARNESS_SESSIONS -->\n",
    );
    let record_text = format!(
        "{{\n  \"schema\": \"tekmerion.construction-record/1\",\n  \"task\": \"{task_b}\",\n  \
         \"method\": \"templated\",\n  \"independently_constructed\": false,\n  \
         \"emitter_reproduces\": true,\n  \"hand_choices\": {{\n    \"count\": 1,\n    \
         \"still_hand_supplied\": 0,\n    \"routine_specific_hand_authored_texts\": 1,\n    \
         \"hand_authored_texts\": [\n      {{\"name\": \"T\", \"kind\": \"text\", \
         \"routine_specific\": true, \"independently_derived\": false, \
         \"used_by_emitter\": true, \"lines\": 5}},\n      {{\"name\": \"D\", \
         \"kind\": \"decision\", \"routine_specific\": true, \"independently_derived\": false, \
         \"used_by_emitter\": true, \"part_of\": \"T\"}}\n    ]\n  }},\n  \"exposure\": {{\n    \
         \"exposure_class\": \"candidate-clean\",\n    \"human_proof_consulted\": \"no\"\n  }}\n}}\n"
    );
    let record_rel = format!("research/axis-a/construction-records/{task_b}.construction.json");
    write_text(root, &record_rel, &record_text);
    let record_sha = tekmerion::tools::sha256::hex(record_text.as_bytes());
    write_text(
        root,
        "research/axis-a/construction-records/hand-choices.csv",
        &format!(
            "task,count,still_hand_supplied,routine_specific_hand_authored_texts,record_sha256\n\
             {task_b},1,0,1,{record_sha}\n"
        ),
    );
    commit_and_tag(root, "second", Some("v0.1.1"))
}

#[test]
fn numeric_and_labeled_lines_are_summed() {
    let text = "# Receipt\n\n<!-- TEKMERION_HARNESS_SESSIONS -->\n\
                kernel_sessions=2 elapsed_s=1.500 max_session_s=1.000 nonzero_rc=0\n\
                verify_ledger kernel_sessions=3 elapsed_s=2.250 max_session_s=2.000 nonzero_rc=1\n\
                <!-- END TEKMERION_HARNESS_SESSIONS -->\n";
    let tmp = receipt_repo("mc-numeric", &[("research/receipts/fixture.md", text)]);
    let (doc, _md) = build_metric_parsed(tmp.path());
    let entries = pv_arr(&doc, &["receipts", "measured"]);
    assert_eq!(entries.len(), 1);
    let item = &entries[0];
    assert_eq!(pv_str(item, &["path"]), "research/receipts/fixture.md");
    assert_eq!(pv_i64(item, &["kernel_sessions"]), 5);
    assert_eq!(pv_str(item, &["elapsed_s"]), "3.750");
    assert_eq!(pv_str(item, &["max_session_s"]), "2.000");
    assert_eq!(pv_i64(item, &["nonzero_rc"]), 1);
    let components = pv_arr(item, &["components"]);
    assert_eq!(components.len(), 2);
    assert!(components[0]
        .get("label")
        .map(PValue::is_null)
        .unwrap_or(false));
    assert_eq!(pv_str(&components[1], &["label"]), "verify_ledger");
    assert!(pv_arr(&doc, &["receipts", "skipped_blocks"]).is_empty());
}

#[test]
fn template_and_demo_blocks_are_explicitly_skipped() {
    let template = "# Erratum\n\n```text\n\
                    <!-- TEKMERION_HARNESS_SESSIONS -->\n\
                    kernel_sessions=<n> elapsed_s=<sum 3dp> max_session_s=<n> nonzero_rc=<n>\n\
                    <!-- END TEKMERION_HARNESS_SESSIONS -->\n```\n";
    let demo = "# Harness\n\n```text\n$ cat /tmp/demo-receipt.md\n\
                <!-- TEKMERION_HARNESS_SESSIONS -->\n\
                kernel_sessions=1 elapsed_s=0.024 max_session_s=0.024 nonzero_rc=0\n\
                <!-- END TEKMERION_HARNESS_SESSIONS -->\n```\n";
    let genuine = "# Verified\n\n```text\n\
                   $ tools/session_budget.py --ledger /tmp/l.jsonl \
                   --receipt research/receipts/genuine.md\n\
                   <!-- TEKMERION_HARNESS_SESSIONS -->\n\
                   kernel_sessions=7 elapsed_s=12.345 max_session_s=9.000 nonzero_rc=2\n\
                   <!-- END TEKMERION_HARNESS_SESSIONS -->\n```\n";
    let other = "# Other\n\n```text\n\
                 $ tools/session_budget.py --ledger /tmp/l.jsonl --receipt /tmp/other.md\n\
                 <!-- TEKMERION_HARNESS_SESSIONS -->\n\
                 kernel_sessions=7 elapsed_s=12.345 max_session_s=9.000 nonzero_rc=2\n\
                 <!-- END TEKMERION_HARNESS_SESSIONS -->\n```\n";
    let tmp = receipt_repo(
        "mc-skip",
        &[
            ("research/receipts/template.md", template),
            ("research/receipts/demo.md", demo),
            ("research/receipts/genuine.md", genuine),
            ("research/receipts/mine.md", other),
        ],
    );
    let (doc, _md) = build_metric_parsed(tmp.path());
    let skipped = pv_arr(&doc, &["receipts", "skipped_blocks"]);
    let reasons: BTreeMap<String, String> = skipped
        .iter()
        .map(|item| {
            (
                pv_str(item, &["path"]).to_string(),
                pv_str(item, &["reason"]).to_string(),
            )
        })
        .collect();
    assert_eq!(
        reasons
            .get("research/receipts/template.md")
            .map(String::as_str),
        Some("non-numeric-template")
    );
    assert_eq!(
        reasons.get("research/receipts/demo.md").map(String::as_str),
        Some("demo-or-quoted-other-receipt")
    );
    assert_eq!(
        reasons.get("research/receipts/mine.md").map(String::as_str),
        Some("footer-for-other-receipt")
    );
    let measured = pv_arr(&doc, &["receipts", "measured"]);
    assert_eq!(measured.len(), 1);
    assert_eq!(
        pv_str(&measured[0], &["path"]),
        "research/receipts/genuine.md"
    );
    assert_eq!(pv_i64(&measured[0], &["kernel_sessions"]), 7);
    assert_eq!(pv_str(&measured[0], &["elapsed_s"]), "12.345");
}

#[test]
fn committed_erratum_correction_is_parsed_not_hardcoded() {
    let erratum = "# Erratum\n\n\
                   - **Historical receipt left untouched:** `research/receipts/target.md`\n\n\
                   That footer was **hand-computed**, not produced by \
                   `tools/session_budget.py`.\n\n\
                   Verbatim output of `tools/session_budget.py --ledger /tmp/l.jsonl`:\n\n\
                   ```\n\
                   kernel_sessions=11 elapsed_s=99.125 max_session_s=42.000 nonzero_rc=3\n\
                   ```\n\n\
                   This erratum supersedes the footer numbers only.\n";
    let tmp = receipt_repo(
        "mc-erratum",
        &[
            ("research/receipts/erratum.md", erratum),
            (
                "research/receipts/measured.md",
                "# M\n\n<!-- TEKMERION_HARNESS_SESSIONS -->\nkernel_sessions=1 elapsed_s=1.000 max_session_s=1.000 nonzero_rc=0\n<!-- END TEKMERION_HARNESS_SESSIONS -->\n",
            ),
        ],
    );
    let (doc, _md) = build_metric_parsed(tmp.path());
    let corrections = pv_arr(&doc, &["receipts", "corrections"]);
    assert_eq!(corrections.len(), 1);
    let item = &corrections[0];
    assert_eq!(
        pv_str(item, &["target_receipt"]),
        "research/receipts/target.md"
    );
    assert_eq!(
        pv_str(item, &["correction_receipt"]),
        "research/receipts/erratum.md"
    );
    assert_eq!(pv_i64(item, &["kernel_sessions"]), 11);
    assert_eq!(pv_str(item, &["elapsed_s"]), "99.125");
    assert_eq!(pv_str(item, &["max_session_s"]), "42.000");
    assert_eq!(pv_i64(item, &["nonzero_rc"]), 3);
}

#[test]
fn fixture_metric_is_derived_not_hand_entered() {
    let tmp = TempDir::new("mc-fixture");
    let repo = tmp.path().join("repo");
    let task_a = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    let task_b = "x86.bignum_sub.BIGNUM_SUB_CORRECT";
    full_fixture_repo(&repo);
    let out_json = repo.join("out/metric.json");
    let out_md = repo.join("out/metric.md");
    let args = vec![
        "--root".to_string(),
        repo.to_string_lossy().into_owned(),
        "--out-json".to_string(),
        out_json.to_string_lossy().into_owned(),
        "--out-md".to_string(),
        out_md.to_string_lossy().into_owned(),
    ];
    let first = run_tool(&args);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let first_json = fs::read_to_string(&out_json).unwrap();
    let first_md = fs::read_to_string(&out_md).unwrap();
    let second = run_tool(&args);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(first_json, fs::read_to_string(&out_json).unwrap());
    assert_eq!(first_md, fs::read_to_string(&out_md).unwrap());

    let doc = read_json_py(&out_json).unwrap();
    let summary = pv(&doc, &["current_summary"]);
    assert_eq!(pv_i64(summary, &["coverage_rows"]), 3);
    assert_eq!(pv_i64(summary, &["accepted"]), 2);
    assert_eq!(pv_i64(summary, &["unsupported"]), 1);
    assert_eq!(pv_obj_map(summary, &["accepted_by_arch"]).len(), 2);
    assert_eq!(pv_i64(summary, &["accepted_by_arch", "arm"]), 1);
    assert_eq!(pv_i64(summary, &["accepted_by_arch", "x86"]), 1);
    assert_eq!(
        pv_i64(summary, &["accepted_by_construction_kind", "generated"]),
        2
    );
    assert_eq!(
        pv_i64(
            summary,
            &["accepted_rows_with_measured_construction_receipt"]
        ),
        1
    );
    assert_eq!(
        pv_i64(
            summary,
            &["accepted_rows_without_measured_construction_receipt"]
        ),
        1
    );
    assert_eq!(
        pv_i64(summary, &["accepted_rows_with_construction_record"]),
        1
    );
    assert_eq!(
        pv_i64(summary, &["accepted_rows_without_construction_record"]),
        1
    );
    assert_eq!(pv_i64(summary, &["receipts_with_measured_footer"]), 1);
    assert_eq!(
        pv_i64(summary, &["measured_sessions_total", "kernel_sessions"]),
        6
    );
    assert_eq!(
        pv_str(summary, &["measured_sessions_total", "elapsed_s"]),
        "20.000"
    );
    assert!(pv_bool(
        &doc,
        &["current_emission", "tasks_equal_accepted_set"]
    ));
    assert_eq!(pv_i64(&doc, &["current_emission", "matches", "no"]), 1);
    assert_eq!(pv_i64(&doc, &["current_emission", "matches", "yes"]), 1);

    assert_eq!(
        pv_i64(&doc, &["construction_records", "summary", "record_count"]),
        1
    );
    assert_eq!(
        pv_i64(
            &doc,
            &[
                "construction_records",
                "summary",
                "routine_specific_hand_authored_texts"
            ]
        ),
        1
    );
    assert_eq!(
        pv_i64(
            &doc,
            &[
                "construction_records",
                "summary",
                "routine_specific_hand_authored_decisions"
            ]
        ),
        1
    );
    assert_eq!(
        pv_str(
            &doc,
            &[
                "construction_records",
                "summary",
                "hand_choices_ledger",
                "ledger_reconciliation",
                "status"
            ]
        ),
        "ok"
    );
    let windows = pv_arr(&doc, &["windows"]);
    assert_eq!(windows.len(), 2);
    let window = &windows[0];
    assert_eq!(pv_str(window, &["id"]), "v0.1.0..v0.1.1");
    assert_eq!(pv_i64(window, &["accepted_delta"]), 1);
    assert_eq!(
        pv_strings(window, &["accepted_added"]),
        vec![task_b.to_string()]
    );
    assert_eq!(pv_i64(window, &["added_by_arch", "x86"]), 1);
    assert_eq!(pv_i64(window, &["added_by_op", "sub"]), 1);
    assert_eq!(pv_i64(window, &["added_by_family", "f2"]), 1);
    assert_eq!(
        pv_i64(window, &["new_mathematical_primitives", "total_delta"]),
        2
    );
    assert_eq!(pv_i64(window, &["shared_library_files", "delta"]), 1);
    assert_eq!(
        pv_i64(
            window,
            &[
                "construction_records",
                "deltas",
                "routine_specific_hand_authored_texts"
            ]
        ),
        1
    );
    assert_eq!(
        pv_i64(
            window,
            &["construction_records", "deltas", "hand_authored_decisions"]
        ),
        1
    );
    let linked = pv(window, &["construction_linked"]);
    assert_eq!(
        pv_str(linked, &["status"]),
        "measured-linked-construction-receipts"
    );
    assert_eq!(pv_i64(linked, &["linked_rows"]), 1);
    assert_eq!(
        pv_strings(linked, &["measured_receipts"]),
        vec!["research/receipts/r2.md".to_string()]
    );
    assert_eq!(pv_i64(linked, &["kernel_sessions"]), 6);
    assert_eq!(
        pv_str(
            linked,
            &[
                "marginal_kernel_sessions_per_additional_accepted_theorem",
                "value"
            ]
        ),
        "6.000000"
    );
    assert_eq!(
        pv_str(
            linked,
            &[
                "marginal_elapsed_s_per_additional_accepted_theorem",
                "value"
            ]
        ),
        "20.000000"
    );
    assert_eq!(
        pv_i64(
            window,
            &["all_measured_receipts_in_window", "kernel_sessions"]
        ),
        6
    );
    let head_window = &windows[1];
    assert_eq!(pv_str(head_window, &["id"]), "v0.1.1..HEAD");
    assert_eq!(pv_i64(head_window, &["accepted_delta"]), 0);
    assert_eq!(
        pv_str(head_window, &["all_measured_receipts_in_window", "status"]),
        "not-recorded"
    );
    assert!(pv(
        head_window,
        &[
            "all_measured_receipts_in_window",
            "marginal_kernel_sessions_per_additional_accepted_theorem",
            "value"
        ]
    )
    .is_null());
    assert_eq!(
        pv_str(head_window, &["construction_linked", "status"]),
        "not-recorded"
    );
    let missing = pv(&doc, &["missing_data"]);
    assert_eq!(
        pv_i64(
            missing,
            &["accepted_rows_with_measured_construction_receipt"]
        ),
        1
    );
    assert_eq!(
        pv_i64(
            missing,
            &["accepted_rows_without_measured_construction_receipt"]
        ),
        1
    );
    assert_eq!(pv_i64(missing, &["windows_total"]), 2);
    assert_eq!(
        pv_strings(missing, &["windows_with_measured_receipts"]),
        vec!["v0.1.0..v0.1.1".to_string()]
    );
    assert_eq!(
        pv_strings(missing, &["windows_without_measured_receipts"]),
        vec!["v0.1.1..HEAD".to_string()]
    );
    assert!(first_md.contains("not-recorded"));
    for item in pv_arr(&doc, &["inputs"]) {
        assert_eq!(pv_str(item, &["sha256"]).len(), 64);
    }
    let repo_text = repo.to_string_lossy().into_owned();
    assert!(!first_json.contains(&repo_text));
    assert!(!first_md.contains(&repo_text));
    let _ = task_a;
}

#[test]
fn bad_hand_choices_digest_fails_closed() {
    let tmp = TempDir::new("mc-bad-digest");
    let repo = tmp.path();
    init_git_repo(repo);
    let task = "arm.bignum_add.BIGNUM_ADD_CORRECT";
    write_text(
        repo,
        "research/axis-a/coverage.csv",
        &coverage_csv(&[(
            task,
            "arm",
            "add",
            "f1",
            "official_accepted",
            "solver-free",
            "structural",
            "generated:research/receipts/r.md",
        )]),
    );
    write_text(
        repo,
        "research/axis-a/current-emission.csv",
        &format!("task,matches\n{task},yes\n"),
    );
    write_text(
        repo,
        "research/axis-a/kernel-lemmas.json",
        "{\"lemmas\": []}\n",
    );
    write_text(
        repo,
        "research/axis-a/conservation-lemmas.json",
        "{\"lemmas\": []}\n",
    );
    write_text(repo, "research/receipts/r.md", "# R\n");
    // The tool now snapshots the shared dev-corpus library from the current
    // working tree (not only from HEAD), so the bounded fixture provides it.
    write_text(repo, "research/dev-corpus/shared/a.ml", "let a = 1\n");
    let record_text = format!(
        "{{\"task\": \"{task}\", \"method\": \"emitter\", \
         \"hand_choices\": {{\"count\": 0, \"still_hand_supplied\": 0, \
         \"hand_authored_texts\": []}}}}\n"
    );
    write_text(
        repo,
        &format!("research/axis-a/construction-records/{task}.construction.json"),
        &record_text,
    );
    write_text(
        repo,
        "research/axis-a/construction-records/hand-choices.csv",
        &format!(
            "task,count,still_hand_supplied,routine_specific_hand_authored_texts,record_sha256\n\
             {task},0,0,0,{}\n",
            "0".repeat(64)
        ),
    );
    commit_and_tag(repo, "base", Some("v0.1.0"));
    let run = run_tool(&[
        "--root".to_string(),
        repo.to_string_lossy().into_owned(),
        "--out-json".to_string(),
        repo.join("out.json").to_string_lossy().into_owned(),
        "--out-md".to_string(),
        repo.join("out.md").to_string_lossy().into_owned(),
    ]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("record-sha-mismatch"), "{}", run.stderr);
}

#[test]
fn committed_artifacts_are_fresh_and_deterministic() {
    let root = repo_root();
    let root_arg = root.to_string_lossy().into_owned();
    let checked = run_tool(&[
        "--root".into(),
        root.to_string_lossy().into_owned(),
        "--check".into(),
    ]);
    assert_eq!(checked.code, 0, "{}", checked.stderr);
    assert!(checked.stdout.contains("marginal_cost: check=ok"));
    let committed_json = root.join("research/axis-a/marginal-cost.json");
    let committed_md = root.join("research/axis-a/marginal-cost.md");
    assert!(committed_json.is_file());
    assert!(committed_md.is_file());
    let tmp = TempDir::new("mc-det");
    let out_json = tmp.path().join("a.json");
    let out_md = tmp.path().join("a.md");
    let args = vec![
        "--root".to_string(),
        root_arg,
        "--out-json".to_string(),
        out_json.to_string_lossy().into_owned(),
        "--out-md".to_string(),
        out_md.to_string_lossy().into_owned(),
    ];
    let first = run_tool(&args);
    assert_eq!(first.code, 0, "{}", first.stderr);
    let json_bytes = fs::read(&out_json).unwrap();
    let md_bytes = fs::read(&out_md).unwrap();
    let second = run_tool(&args);
    assert_eq!(second.code, 0, "{}", second.stderr);
    assert_eq!(json_bytes, fs::read(&out_json).unwrap());
    assert_eq!(md_bytes, fs::read(&out_md).unwrap());
    assert_eq!(json_bytes, fs::read(&committed_json).unwrap());
    assert_eq!(md_bytes, fs::read(&committed_md).unwrap());
}

#[test]
fn committed_metric_reconciles_with_coverage_and_ledgers() {
    let root = repo_root();
    let doc = read_json_py(&root.join("research/axis-a/marginal-cost.json")).unwrap();
    let coverage_text = fs::read_to_string(root.join("research/axis-a/coverage.csv")).unwrap();
    let coverage_rows = tekmerion::tools::csv::parse_dicts(&coverage_text).expect("coverage csv");
    let accepted: Vec<_> = coverage_rows
        .iter()
        .filter(|row| row.get("status").map(String::as_str) == Some("official_accepted"))
        .collect();
    let summary = pv(&doc, &["current_summary"]);
    assert_eq!(
        pv_i64(summary, &["coverage_rows"]),
        coverage_rows.len() as i64
    );
    assert_eq!(pv_i64(summary, &["accepted"]), accepted.len() as i64);
    assert_eq!(
        pv_i64(summary, &["unsupported"]),
        coverage_rows
            .iter()
            .filter(|row| row.get("status").map(String::as_str) == Some("unsupported"))
            .count() as i64
    );
    let sum_map = |path: &[&str]| -> i64 {
        pv_obj_map(summary, path)
            .values()
            .map(|v| v.as_i64().unwrap_or(0))
            .sum()
    };
    assert_eq!(sum_map(&["accepted_by_arch"]), accepted.len() as i64);
    assert_eq!(
        sum_map(&["accepted_by_construction_kind"]),
        accepted.len() as i64
    );
    assert_eq!(sum_map(&["accepted_by_provenance"]), accepted.len() as i64);
    assert_eq!(sum_map(&["accepted_by_solver"]), accepted.len() as i64);
    assert_eq!(
        pv_i64(
            summary,
            &["accepted_rows_with_measured_construction_receipt"]
        ) + pv_i64(
            summary,
            &["accepted_rows_without_measured_construction_receipt"]
        ),
        accepted.len() as i64
    );
    assert_eq!(
        pv_i64(summary, &["accepted_rows_with_construction_record"])
            + pv_i64(summary, &["accepted_rows_without_construction_record"]),
        accepted.len() as i64
    );
    assert_eq!(
        pv_i64(summary, &["construction_receipts_with_measured_footer"])
            + pv_i64(summary, &["construction_receipts_without_measured_footer"]),
        pv_i64(summary, &["construction_receipts_referenced"])
    );
    assert_eq!(pv_arr(&doc, &["accepted_rows"]).len(), accepted.len());
    let measured_sessions: i64 = pv_arr(&doc, &["receipts", "measured"])
        .iter()
        .map(|entry| pv_i64(entry, &["kernel_sessions"]))
        .sum();
    assert_eq!(
        measured_sessions,
        pv_i64(summary, &["measured_sessions_total", "kernel_sessions"])
    );
    for window in pv_arr(&doc, &["windows"]) {
        assert_eq!(
            pv_i64(window, &["accepted_end"]) - pv_i64(window, &["accepted_start"]),
            pv_i64(window, &["accepted_delta"])
        );
        assert_eq!(
            pv_i64(window, &["accepted_added_count"]) - pv_i64(window, &["accepted_removed_count"]),
            pv_i64(window, &["accepted_delta"])
        );
    }
    for input_entry in pv_arr(&doc, &["inputs"]) {
        let sha = pv_str(input_entry, &["sha256"]);
        assert_eq!(sha.len(), 64);
        assert!(sha.chars().all(|c| c.is_ascii_hexdigit()));
    }
    let json_text = fs::read_to_string(root.join("research/axis-a/marginal-cost.json")).unwrap();
    let md_text = fs::read_to_string(root.join("research/axis-a/marginal-cost.md")).unwrap();
    assert!(!json_text.contains("/mnt"));
    assert!(!md_text.contains("/mnt"));
}
