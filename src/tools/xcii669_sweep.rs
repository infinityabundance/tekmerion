//! Native port of `research/experiments/xcii669/run_sweep.py` (T11.131.7g).
//!
//! Part A stages and emits the 27 transferred XCII.464 schedule rows once
//! through the capped frozen emitter; Part B kernel-checks those plus the 20
//! fresh-seed rows one at a time through `tools/cap.sh`. No kernel proof is run
//! unless this binary is invoked with the real frozen engine.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::tools::experiment_identity::resolve_path;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii6_generator::{self as gen, FreezeRecord, GeneratorConfig, Paths};
use crate::tools::xcii6_sweep::{
    classify_count_madd, count_ledger_lines, get_i64, get_or_null, get_str, get_truthy,
    ledger_path, parse_output_madd, py_repr_bool, py_repr_opt, rate_table, rel, sha256_file,
    type_truthy, Counts,
};

pub const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
pub const THEOREM: &str = "BIGNUM_MADD_CORRECT";
pub const ARCH: &str = "x86";
pub const LIBRARY: &str = ".bench/xcii34/gen";
pub const CAP: &str = "12G";
pub const TIMEOUT: &str = "900";
pub const STANDARD_ANSWER_SHA256: &str =
    "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927";
pub const XCII542_TRANSFERRED: [i64; 27] = [
    1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 22, 23, 24, 25, 28, 42, 43, 44, 45, 46, 47, 48,
    49,
];
pub const XCII464_VARIANT_MANIFEST: &str = "research/experiments/xcii464/variant-manifest.json";
pub const XCII533_VARIANT_MANIFEST: &str = "research/experiments/xcii533/variant-manifest.json";
pub const XCII542_RECEIPT: &str = "research/receipts/xcii542-verdict-transfer.md";

pub const DEFAULT_GENERATOR_MANIFEST: &str = "research/experiments/xcii669/generator-manifest.json";
pub const DEFAULT_PART_A_PLAN: &str = ".bench/xcii669/part_a_plan.json";
pub const DEFAULT_RESULTS: &str = ".bench/xcii669/results.jsonl";
pub const DEFAULT_VARIANT_MANIFEST: &str = "research/experiments/xcii669/variant-manifest.json";
pub const DEFAULT_LEDGER: &str = ".bench/xcii669/sessions.jsonl";

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

fn python_list_ints(items: &[i64]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub fn derive_xcii542_set(root: &Path) -> Result<(J, Vec<J>), String> {
    let data = read_json(&root.join(XCII464_VARIANT_MANIFEST))?;
    let rows: Vec<J> = data
        .get("variants")
        .and_then(J::as_arr)
        .ok_or_else(|| "manifest missing variants".to_string())?
        .iter()
        .filter(|v| get_str(v, "operator") == Some("schedule_reordering"))
        .cloned()
        .collect();
    let mut derived: Vec<i64> = rows
        .iter()
        .filter(|v| get_str(v, "answer_sha256") == Some(STANDARD_ANSWER_SHA256))
        .filter_map(|v| get_i64(v, "index"))
        .collect();
    derived.sort();
    if derived != XCII542_TRANSFERRED {
        return Err(format!(
            "run_sweep: manifest-derived transferred set {} differs from the brief/XCII.542 set {}",
            python_list_ints(&derived),
            python_list_ints(&XCII542_TRANSFERRED)
        ));
    }
    Ok((data, rows))
}

pub fn prepare_part_a(
    config: &GeneratorConfig,
    root: &Path,
    plan_path: &Path,
    ledger: &Path,
    generator_manifest: &Path,
) -> gen::GResult<J> {
    let _ = generator_manifest;
    let mut paths = Paths::new(config, root);
    paths.ledger = ledger.to_path_buf();
    let freeze_before = gen::verify_frozen(config, &paths)?;
    let (data464, rows464) = derive_xcii542_set(root).map_err(gen::GenError::Runtime)?;
    let data533 =
        read_json(&root.join(XCII533_VARIANT_MANIFEST)).map_err(gen::GenError::Runtime)?;
    let rows533: Vec<J> = data533
        .get("variants")
        .and_then(J::as_arr)
        .map(|rows| {
            rows.iter()
                .filter(|v| get_str(v, "operator") == Some("schedule_reordering"))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let receipt_path = root.join(XCII542_RECEIPT);
    let receipt_present = receipt_path.is_file();
    let mut receipt_info: Vec<(String, J)> = vec![
        ("path".into(), J::str(rel(root, &receipt_path))),
        ("present".into(), J::bool(receipt_present)),
        (
            "sha256".into(),
            if receipt_present {
                J::str(sha256_file(&receipt_path).map_err(gen::GenError::Runtime)?)
            } else {
                J::Null
            },
        ),
    ];
    if receipt_present {
        let text = fs::read_to_string(&receipt_path)?;
        let missing_tokens: Vec<i64> = XCII542_TRANSFERRED
            .iter()
            .copied()
            .filter(|idx| !text.contains(&format!("{idx:03}")) && !text.contains(&format!("{idx}")))
            .collect();
        receipt_info.push((
            "all_listed_indices_token_present".into(),
            J::bool(missing_tokens.is_empty()),
        ));
        receipt_info.push((
            "missing_index_tokens".into(),
            J::arr(missing_tokens.into_iter().map(J::int).collect()),
        ));
    }
    let receipt_info = J::obj(receipt_info);

    let answer_dir = root.join(".bench/xcii669/answer");
    let log_dir = root.join(".bench/xcii669/transferred_logs");
    let s2n_dir = root.join(".bench/s2n-bignum/x86/generic");
    fs::create_dir_all(&answer_dir)?;
    fs::create_dir_all(&log_dir)?;
    fs::create_dir_all(&s2n_dir)?;

    let mut rows: Vec<J> = Vec::new();
    let mut missing: Vec<J> = Vec::new();
    for idx in XCII542_TRANSFERRED {
        let Some(row) = rows464
            .iter()
            .find(|v| get_i64(v, "index") == Some(idx))
            .cloned()
        else {
            missing.push(J::obj(vec![
                ("index", J::int(idx)),
                ("reason", J::str("manifest-row-missing")),
            ]));
            continue;
        };
        let mut obj_src = root.join(get_str(&row, "object_path").unwrap_or(""));
        let mut query_src = root.join(get_str(&row, "query_path").unwrap_or(""));
        let obj_sha = get_str(&row, "object_sha256").unwrap_or("");
        if !obj_src.is_file() || !query_src.is_file() {
            let mut alt_found: Option<J> = None;
            for cand in rows533
                .iter()
                .filter(|v| get_str(v, "object_sha256") == Some(obj_sha))
            {
                let co = root.join(get_str(cand, "object_path").unwrap_or(""));
                let cq = root.join(get_str(cand, "query_path").unwrap_or(""));
                if co.is_file() && cq.is_file() {
                    alt_found = Some(cand.clone());
                    break;
                }
            }
            if let Some(alt) = alt_found {
                obj_src = root.join(get_str(&alt, "object_path").unwrap_or(""));
                query_src = root.join(get_str(&alt, "query_path").unwrap_or(""));
            } else {
                missing.push(J::obj(vec![
                    ("index", J::int(idx)),
                    ("reason", J::str("object-or-query-missing")),
                    ("object", get_or_null(&row, "object_path")),
                    ("query", get_or_null(&row, "query_path")),
                ]));
                continue;
            }
        }
        let query_sha = get_str(&row, "query_sha256").unwrap_or("");
        if sha256_file(&obj_src).map_err(gen::GenError::Runtime)? != obj_sha {
            missing.push(J::obj(vec![
                ("index", J::int(idx)),
                ("reason", J::str("object-sha256-mismatch")),
                ("object", get_or_null(&row, "object_path")),
            ]));
            continue;
        }
        if sha256_file(&query_src).map_err(gen::GenError::Runtime)? != query_sha {
            missing.push(J::obj(vec![
                ("index", J::int(idx)),
                ("reason", J::str("query-sha256-mismatch")),
                ("query", get_or_null(&row, "query_path")),
            ]));
            continue;
        }
        let staged = s2n_dir.join(format!("bignum_madd_xcii669_{idx:03}.o"));
        fs::write(&staged, fs::read(&obj_src)?)?;
        if sha256_file(&staged).map_err(gen::GenError::Runtime)? != obj_sha {
            return Err(gen::GenError::Runtime(format!(
                "run_sweep: staged object digest changed for {idx}"
            )));
        }
        let answer_path =
            answer_dir.join(format!("transferred_schedule_reordering_{idx:03}.answer"));
        let (cmd, rc, out, err) = gen::run_emitter_capped(
            config,
            &paths,
            &resolve_path(&staged),
            &resolve_path(&query_src),
            &resolve_path(&answer_path),
        );
        let out_path = log_dir.join(format!("emit_{idx:03}.out"));
        let err_path = log_dir.join(format!("emit_{idx:03}.err"));
        fs::write(&out_path, &out)?;
        fs::write(&err_path, &err)?;
        let mut answer_sha = J::Null;
        let mut answer_bytes = J::Null;
        let mut answer_sha_str: Option<String> = None;
        if rc == 0 && answer_path.is_file() {
            let blob = fs::read(&answer_path)?;
            let digest = sha256::hex(&blob);
            answer_sha_str = Some(digest.clone());
            answer_sha = J::str(digest);
            answer_bytes = J::uint(blob.len() as u64);
        } else if answer_path.exists() {
            let _ = fs::remove_file(&answer_path);
        }
        let cap_line = err
            .lines()
            .find(|line| line.starts_with("cap.sh:"))
            .map(J::str)
            .unwrap_or(J::Null);
        let xcii533_matches: Vec<J> = rows533
            .iter()
            .filter(|v| get_str(v, "object_sha256") == Some(obj_sha))
            .map(|v| {
                J::obj(vec![
                    ("index", get_or_null(v, "index")),
                    ("kernel_status", get_or_null(v, "kernel_status")),
                    ("admission_class", get_or_null(v, "admission_class")),
                ])
            })
            .collect();
        let answer_equals_standard = answer_sha_str.as_deref() == Some(STANDARD_ANSWER_SHA256);
        let old_answer_sha = get_or_null(&row, "answer_sha256");
        let answer_matches_old = answer_sha_str.as_deref() == old_answer_sha.as_str();
        let old_status = get_or_null(&row, "kernel_status");
        let row_json = J::obj(vec![
            ("part", J::str("transferred")),
            ("operator", J::str("schedule_reordering")),
            ("index", J::int(idx)),
            ("source_index", J::int(idx)),
            (
                "seed",
                data464
                    .get("seeds")
                    .and_then(|s| s.get("schedule_reordering"))
                    .cloned()
                    .unwrap_or(J::Null),
            ),
            ("object", J::str(rel(root, &staged))),
            ("object_sha256", J::str(obj_sha)),
            ("object_bytes", J::uint(fs::metadata(&staged)?.len())),
            ("original_object_source", get_or_null(&row, "object_path")),
            ("query", get_or_null(&row, "query_path")),
            ("query_sha256", J::str(query_sha)),
            (
                "query_equals_frozen",
                J::bool(query_sha == config.expected_frozen_query_sha256),
            ),
            (
                "emitter_command",
                J::arr(cmd.iter().map(|c| J::str(c.clone())).collect()),
            ),
            ("emitter_rc", J::int(rc as i64)),
            ("emitter_cap_line", cap_line),
            ("emitter_stdout", J::str(rel(root, &out_path))),
            ("emitter_stderr", J::str(rel(root, &err_path))),
            (
                "answer",
                if rc == 0 {
                    J::str(rel(root, &answer_path))
                } else {
                    J::Null
                },
            ),
            ("answer_sha256", answer_sha),
            ("answer_bytes", answer_bytes),
            ("answer_equals_standard", J::bool(answer_equals_standard)),
            ("old_manifest_answer_sha256", old_answer_sha),
            (
                "old_manifest_answer_bytes",
                get_or_null(&row, "answer_bytes"),
            ),
            (
                "answer_matches_old_manifest_answer",
                J::bool(answer_matches_old),
            ),
            (
                "metadata",
                J::obj(vec![
                    ("xcii542_transferred", J::bool(true)),
                    ("old_xcii464_verdict_status", old_status),
                    (
                        "old_xcii533_versions",
                        if xcii533_matches.is_empty() {
                            J::arr(Vec::new())
                        } else {
                            J::arr(xcii533_matches)
                        },
                    ),
                ]),
            ),
        ]);
        println!(
            "part-a emit {idx:03}: rc={rc} answer={} standard_match={} object={}",
            answer_sha_str
                .as_deref()
                .map(|s| &s[..s.len().min(12)])
                .unwrap_or("None"),
            answer_equals_standard,
            &obj_sha[..obj_sha.len().min(12)]
        );
        rows.push(row_json);
    }

    let freeze_after = gen::verify_frozen(config, &paths)?;
    let freeze_unchanged = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_unchanged {
        return Err(gen::GenError::Runtime(
            "run_sweep: freeze changed during Part A emission".to_string(),
        ));
    }
    let emitted_count = rows
        .iter()
        .filter(|r| get_i64(r, "emitter_rc") == Some(0))
        .count();
    let rows_available = rows.len();
    let matches_std: Vec<i64> = rows
        .iter()
        .filter(|r| get_truthy(r, "answer_equals_standard"))
        .filter_map(|r| get_i64(r, "index"))
        .collect();
    let differs_std: Vec<i64> = rows
        .iter()
        .filter(|r| !get_truthy(r, "answer_equals_standard"))
        .filter_map(|r| get_i64(r, "index"))
        .collect();
    let matches_old: Vec<i64> = rows
        .iter()
        .filter(|r| get_truthy(r, "answer_matches_old_manifest_answer"))
        .filter_map(|r| get_i64(r, "index"))
        .collect();
    let differs_old: Vec<i64> = rows
        .iter()
        .filter(|r| !get_truthy(r, "answer_matches_old_manifest_answer"))
        .filter_map(|r| get_i64(r, "index"))
        .collect();
    let manifest_derived_targets: Vec<J> = rows464
        .iter()
        .filter(|v| get_str(v, "answer_sha256") == Some(STANDARD_ANSWER_SHA256))
        .map(|v| get_or_null(v, "index"))
        .collect();
    let plan = J::obj(vec![
        ("part", J::str("transferred")),
        ("experiment", J::str("XCII.669")),
        ("task", J::str(TASK)),
        ("standard_answer_sha256", J::str(STANDARD_ANSWER_SHA256)),
        (
            "xcII542_targets",
            J::arr(XCII542_TRANSFERRED.iter().map(|i| J::int(*i)).collect()),
        ),
        ("manifest_derived_targets", J::arr(manifest_derived_targets)),
        (
            "source_manifests",
            J::obj(vec![
                (
                    "xcii464_variant_manifest",
                    J::obj(vec![
                        ("path", J::str(XCII464_VARIANT_MANIFEST)),
                        (
                            "sha256",
                            J::str(
                                sha256_file(&root.join(XCII464_VARIANT_MANIFEST))
                                    .map_err(gen::GenError::Runtime)?,
                            ),
                        ),
                        ("schedule_rows", J::uint(rows464.len() as u64)),
                    ]),
                ),
                (
                    "xcii533_variant_manifest",
                    J::obj(vec![
                        ("path", J::str(XCII533_VARIANT_MANIFEST)),
                        (
                            "sha256",
                            J::str(
                                sha256_file(&root.join(XCII533_VARIANT_MANIFEST))
                                    .map_err(gen::GenError::Runtime)?,
                            ),
                        ),
                        ("schedule_rows", J::uint(rows533.len() as u64)),
                    ]),
                ),
                ("xcii542_receipt", receipt_info),
            ]),
        ),
        ("missing", J::arr(missing.clone())),
        ("rows_requested", J::uint(XCII542_TRANSFERRED.len() as u64)),
        ("rows_available", J::uint(rows_available as u64)),
        ("emitted", J::uint(emitted_count as u64)),
        (
            "answer_matches_standard",
            J::arr(matches_std.iter().map(|i| J::int(*i)).collect()),
        ),
        (
            "answer_differs_standard",
            J::arr(differs_std.iter().map(|i| J::int(*i)).collect()),
        ),
        (
            "answer_matches_old_manifest",
            J::arr(matches_old.iter().map(|i| J::int(*i)).collect()),
        ),
        (
            "answer_differs_old_manifest",
            J::arr(differs_old.iter().map(|i| J::int(*i)).collect()),
        ),
        ("freeze_before", freeze_before.to_json()),
        ("freeze_after", freeze_after.to_json()),
        ("freeze_unchanged", J::bool(freeze_unchanged)),
        ("variants", J::arr(rows)),
    ]);
    if let Some(parent) = plan_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = format!("{}\n", plan.dumps_pretty(2, false, true));
    fs::write(plan_path, text)?;
    println!(
        "part-a plan: requested={} available={} missing={} emitted={} standard_match={} standard_differs={}",
        XCII542_TRANSFERRED.len(),
        plan.get("rows_available").and_then(J::as_i64).unwrap_or(0),
        missing.len(),
        emitted_count,
        matches_std.len(),
        differs_std.len()
    );
    Ok(plan)
}

pub fn load_fresh_plan(path: &Path) -> Result<(J, Vec<J>), String> {
    let data = read_json(path)?;
    let block = data
        .get("operators")
        .and_then(|ops| ops.get("schedule_reordering"))
        .ok_or_else(|| "generator manifest missing schedule_reordering".to_string())?;
    let variants = block
        .get("variants")
        .and_then(J::as_arr)
        .ok_or_else(|| "schedule_reordering missing variants".to_string())?;
    let seed = data
        .get("seeds")
        .and_then(|s| s.get("schedule_reordering"))
        .cloned()
        .unwrap_or(J::Null);
    let mut items = Vec::new();
    for v in variants {
        items.push(J::obj(vec![
            ("part", J::str("fresh")),
            ("operator", J::str("schedule_reordering")),
            ("index", get_or_null(v, "index")),
            ("candidate_index", get_or_null(v, "candidate_index")),
            ("seed", seed.clone()),
            ("object", get_or_null(v, "object")),
            ("object_sha256", get_or_null(v, "object_sha256")),
            ("object_bytes", get_or_null(v, "object_bytes")),
            ("query", get_or_null(v, "generated_query")),
            ("query_sha256", get_or_null(v, "generated_query_sha256")),
            (
                "query_equals_frozen",
                get_or_null(v, "generated_query_equals_frozen"),
            ),
            ("emitter_command", get_or_null(v, "emitter_command")),
            ("emitter_rc", get_or_null(v, "emitter_rc")),
            ("emitter_cap_line", get_or_null(v, "emitter_cap_line")),
            ("emitter_stdout", get_or_null(v, "emitter_stdout")),
            ("emitter_stderr", get_or_null(v, "emitter_stderr")),
            ("answer", get_or_null(v, "answer")),
            ("answer_sha256", get_or_null(v, "answer_sha256")),
            ("answer_bytes", get_or_null(v, "answer_bytes")),
            ("emitter_refusal_class", get_or_null(v, "refusal_class")),
            ("emitter_refusal_text", get_or_null(v, "refusal_text")),
            ("metadata", get_or_null(v, "metadata")),
        ]));
    }
    Ok((data, items))
}

pub fn run_one_madd(
    item: &J,
    root: &Path,
    ledger: &Path,
    env: &[(String, String)],
    log_dir: &Path,
    workdir: &Path,
    note: &str,
    cap: &str,
    timeout: &str,
) -> (J, f64) {
    let idx = get_i64(item, "index").unwrap_or(0);
    let log_path = log_dir.join(format!("kernel_{idx:03}.log"));
    if get_i64(item, "emitter_rc") != Some(0) || !type_truthy(&get_or_null(item, "answer")) {
        return (
            J::obj(vec![
                ("kernel_status", J::str("not-emitted")),
                ("note", J::str(note)),
                ("checked", J::bool(false)),
                ("object_bound", J::bool(false)),
                ("sealed_rc", J::Null),
                ("elapsed_s", J::Float(0.0)),
                ("log", J::Null),
                ("workdir", J::Null),
            ]),
            0.0,
        );
    }
    let _ = fs::create_dir_all(workdir);
    let _ = fs::create_dir_all(log_dir);
    let query = resolve_path(&root.join(get_str(item, "query").unwrap_or("")));
    let obj = resolve_path(&root.join(get_str(item, "object").unwrap_or("")));
    let answer = resolve_path(&root.join(get_str(item, "answer").unwrap_or("")));
    let command: Vec<String> = vec![
        "tools/cap.sh".into(),
        "--timeout".into(),
        timeout.into(),
        cap.into(),
        "--".into(),
        "tools/sealed_capture.sh".into(),
        "--task".into(),
        TASK.into(),
        "--arch".into(),
        ARCH.into(),
        "--statement".into(),
        query.to_string_lossy().into_owned(),
        "--library-dir".into(),
        LIBRARY.into(),
        "--object".into(),
        obj.to_string_lossy().into_owned(),
        "--answer".into(),
        answer.to_string_lossy().into_owned(),
        "--exec-ctor".into(),
        "X86_MK_CORE_EXEC_RULE".into(),
        "--cap".into(),
        cap.into(),
        "--timeout".into(),
        timeout.into(),
        "--workdir".into(),
        resolve_path(workdir).to_string_lossy().into_owned(),
    ];
    let mut cmd = Command::new(&command[0]);
    cmd.args(&command[1..]).current_dir(root);
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.env(
        "TEKMERION_CAP_LEDGER",
        resolve_path(ledger).to_string_lossy().into_owned(),
    );
    let started = Instant::now();
    let output = cmd.output();
    let elapsed = started.elapsed().as_secs_f64();
    let (rc, combined) = match output {
        Ok(out) => (
            out.status.code().unwrap_or(-1),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        ),
        Err(error) => (-1, format!("{error}")),
    };
    let _ = fs::write(&log_path, &combined);
    let parsed = parse_output_madd(&combined);
    let verdict_line = get_or_null(&parsed, "verdict_line");
    let status = get_or_null(&parsed, "status");
    let theorem = get_or_null(&parsed, "theorem");
    let hyp = get_or_null(&parsed, "hyp");
    let frees = get_or_null(&parsed, "frees");
    let axiom_mask = get_or_null(&parsed, "axiom_mask");
    let verdict_obj = get_or_null(&parsed, "verdict_object_sha256");
    let object_sha = get_str(item, "object_sha256").unwrap_or("");
    let object_bound = verdict_obj.as_str() == Some(object_sha);
    let tactic = get_truthy(&parsed, "tactic_exception");
    let residual = get_truthy(&parsed, "residual_marker");
    let closed = get_truthy(&parsed, "closed");
    let kernel_status = if !verdict_line.is_null() {
        match status.as_str() {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => "verdict-no-status".to_string(),
        }
    } else if combined.contains("cap.sh: TIMEOUT") || rc == 124 {
        "capped".to_string()
    } else if tactic {
        "tactic-failed".to_string()
    } else if combined.contains("COMPILE FAILED") {
        "compile-failed".to_string()
    } else if combined.contains("LINK FAILED") {
        "link-failed".to_string()
    } else if residual && !closed {
        "residual-goals".to_string()
    } else {
        "no-verdict".to_string()
    };
    let checked = kernel_status == "checked"
        && theorem.as_str() == Some(THEOREM)
        && hyp.as_str() == Some("0")
        && frees.as_str() == Some("0")
        && axiom_mask.as_str() == Some("1,2,3")
        && object_bound;
    let mut members: Vec<(String, J)> = match parsed {
        J::Obj(members) => members,
        _ => Vec::new(),
    };
    members.push(("sealed_rc".into(), J::int(rc as i64)));
    members.push(("elapsed_s".into(), J::Float(py_round(elapsed, 3))));
    members.push(("log".into(), J::str(rel(root, &log_path))));
    members.push(("workdir".into(), J::str(rel(root, workdir))));
    members.push((
        "command".into(),
        J::arr(command.iter().map(|c| J::str(c.clone())).collect()),
    ));
    members.push(("object_bound".into(), J::bool(object_bound)));
    members.push(("kernel_status".into(), J::str(kernel_status)));
    members.push(("checked".into(), J::bool(checked)));
    (J::obj(members), elapsed)
}

fn inc_admission(map: &mut Vec<(String, i64)>, key: &str) {
    if let Some((_, c)) = map.iter_mut().find(|(k, _)| k == key) {
        *c += 1;
    } else {
        map.push((key.to_string(), 1));
    }
}

pub fn write_manifest_669(
    path: &Path,
    root: &Path,
    generator_manifest: &Path,
    generator_data: &J,
    part_a_plan_path: &Path,
    part_a_plan: &J,
    items: &[J],
    rows: &[J],
    stop: &str,
    freeze_before: &FreezeRecord,
    freeze_after: &FreezeRecord,
    freeze_unchanged: bool,
    ledger_info: J,
) -> Result<J, String> {
    let mut entries: Vec<J> = Vec::new();
    let counter_names = [
        "transferred",
        "fresh",
        "overall",
        "operator_schedule_reordering",
        "transferred_schedule_reordering",
        "fresh_schedule_reordering",
    ];
    let mut counts: Vec<(String, Counts)> = counter_names
        .iter()
        .map(|n| ((*n).to_string(), Counts::default()))
        .collect();
    let mut admission: Vec<(String, i64)> = Vec::new();
    let mut admission_by_part: Vec<(String, Vec<(String, i64)>)> = vec![
        ("transferred".to_string(), Vec::new()),
        ("fresh".to_string(), Vec::new()),
    ];
    for item in items {
        let part = get_str(item, "part").unwrap_or("");
        let op = get_str(item, "operator").unwrap_or("");
        let idx = get_i64(item, "index").unwrap_or(0);
        let row = rows
            .iter()
            .find(|r| get_str(r, "part") == Some(part) && get_i64(r, "index") == Some(idx))
            .cloned()
            .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
        let status = get_str(&row, "kernel_status")
            .unwrap_or("not-run")
            .to_string();
        let log_value = get_or_null(&row, "log");
        let transcript_sha = if type_truthy(&log_value) {
            J::str(sha256_file(&root.join(log_value.as_str().unwrap_or("")))?)
        } else {
            J::Null
        };
        let mut note_value = get_or_null(&row, "note");
        if status == "not-run" && !type_truthy(&note_value) {
            note_value = J::str(stop);
        }
        let entry = J::obj(vec![
            ("part", J::str(part)),
            ("operator", J::str(op)),
            ("index", J::int(idx)),
            ("source_index", get_or_null(item, "source_index")),
            ("candidate_index", get_or_null(item, "candidate_index")),
            ("seed", get_or_null(item, "seed")),
            ("object", get_or_null(item, "object")),
            ("object_sha256", get_or_null(item, "object_sha256")),
            ("object_bytes", get_or_null(item, "object_bytes")),
            ("query", get_or_null(item, "query")),
            ("query_sha256", get_or_null(item, "query_sha256")),
            (
                "query_equals_frozen",
                get_or_null(item, "query_equals_frozen"),
            ),
            ("emitter_rc", get_or_null(item, "emitter_rc")),
            (
                "emitted",
                J::bool(
                    get_i64(item, "emitter_rc") == Some(0)
                        && type_truthy(&get_or_null(item, "answer")),
                ),
            ),
            ("emitter_command", get_or_null(item, "emitter_command")),
            ("emitter_cap_line", get_or_null(item, "emitter_cap_line")),
            ("emitter_stdout", get_or_null(item, "emitter_stdout")),
            ("emitter_stderr", get_or_null(item, "emitter_stderr")),
            (
                "emitter_refusal_class",
                get_or_null(item, "emitter_refusal_class"),
            ),
            (
                "emitter_refusal_text",
                get_or_null(item, "emitter_refusal_text"),
            ),
            ("answer", get_or_null(item, "answer")),
            ("answer_sha256", get_or_null(item, "answer_sha256")),
            ("answer_bytes", get_or_null(item, "answer_bytes")),
            (
                "answer_equals_standard",
                get_or_null(item, "answer_equals_standard"),
            ),
            (
                "old_manifest_answer_sha256",
                get_or_null(item, "old_manifest_answer_sha256"),
            ),
            (
                "answer_matches_old_manifest_answer",
                get_or_null(item, "answer_matches_old_manifest_answer"),
            ),
            ("kernel_status", J::str(status)),
            ("verdict_line", get_or_null(&row, "verdict_line")),
            ("status", get_or_null(&row, "status")),
            ("theorem", get_or_null(&row, "theorem")),
            ("hyp", get_or_null(&row, "hyp")),
            ("frees", get_or_null(&row, "frees")),
            ("axiom_mask", get_or_null(&row, "axiom_mask")),
            ("axiom_mask_ok", get_or_null(&row, "axiom_mask_ok")),
            ("conclusion_sha256", get_or_null(&row, "conclusion_sha256")),
            (
                "verdict_object_sha256",
                get_or_null(&row, "verdict_object_sha256"),
            ),
            (
                "object_bound",
                row.get("object_bound").cloned().unwrap_or(J::bool(false)),
            ),
            (
                "checked",
                row.get("checked").cloned().unwrap_or(J::bool(false)),
            ),
            ("admission_class", get_or_null(&row, "admission_class")),
            ("rejection_line", get_or_null(&row, "rejection_line")),
            ("closed", get_or_null(&row, "closed")),
            ("residual_marker", get_or_null(&row, "residual_marker")),
            ("tactic_exception", get_or_null(&row, "tactic_exception")),
            ("residual_text", get_or_null(&row, "residual_text")),
            (
                "tactic_exception_text",
                get_or_null(&row, "tactic_exception_text"),
            ),
            ("sealed_rc", get_or_null(&row, "sealed_rc")),
            ("kernel_rc", get_or_null(&row, "kernel_rc")),
            ("kernel_cap_line", get_or_null(&row, "kernel_cap_line")),
            ("outer_cap_line", get_or_null(&row, "outer_cap_line")),
            ("elapsed_s", get_or_null(&row, "elapsed_s")),
            ("log", log_value),
            ("transcript_sha256", transcript_sha),
            ("workdir", get_or_null(&row, "workdir")),
            ("note", note_value),
            ("metadata", get_or_null(item, "metadata")),
        ]);
        let keys = [
            part.to_string(),
            "overall".to_string(),
            "operator_schedule_reordering".to_string(),
            format!("{part}_schedule_reordering"),
        ];
        for key in &keys {
            if let Some((_, counter)) = counts.iter_mut().find(|(name, _)| name == key) {
                classify_count_madd(&entry, counter);
            }
        }
        if let Some(adm) = get_str(&entry, "admission_class").filter(|s| !s.is_empty()) {
            inc_admission(&mut admission, adm);
            if let Some((_, part_map)) = admission_by_part.iter_mut().find(|(name, _)| name == part)
            {
                inc_admission(part_map, adm);
            }
        }
        entries.push(entry);
    }
    let counts_obj = J::obj(
        counts
            .iter()
            .map(|(name, c)| (name.clone(), c.to_json()))
            .collect::<Vec<_>>(),
    );
    let overall_json = counts
        .iter()
        .find(|(name, _)| name == "overall")
        .map(|(_, c)| c.to_json())
        .unwrap_or(J::Null);
    let pass_rates = J::obj(vec![
        (
            "transferred",
            rate_table(&counts.iter().find(|(n, _)| n == "transferred").unwrap().1),
        ),
        (
            "fresh",
            rate_table(&counts.iter().find(|(n, _)| n == "fresh").unwrap().1),
        ),
        (
            "overall",
            rate_table(&counts.iter().find(|(n, _)| n == "overall").unwrap().1),
        ),
        (
            "operator:schedule_reordering",
            rate_table(
                &counts
                    .iter()
                    .find(|(n, _)| n == "operator_schedule_reordering")
                    .unwrap()
                    .1,
            ),
        ),
        (
            "transferred/schedule_reordering",
            rate_table(
                &counts
                    .iter()
                    .find(|(n, _)| n == "transferred_schedule_reordering")
                    .unwrap()
                    .1,
            ),
        ),
        (
            "fresh/schedule_reordering",
            rate_table(
                &counts
                    .iter()
                    .find(|(n, _)| n == "fresh_schedule_reordering")
                    .unwrap()
                    .1,
            ),
        ),
    ]);
    let manifest = J::obj(vec![
        ("manifest", J::str(rel(root, path))),
        ("experiment", J::str("XCII.669")),
        (
            "task",
            J::str("XCII.669 x86 bignum_madd schedule robustness: sealed-kernel verification of 27 transferred XCII.464 rows and a fresh-seed schedule-reordering population under the frozen release engine"),
        ),
        ("generator_manifest", J::str(rel(root, generator_manifest))),
        (
            "generator_manifest_sha256",
            J::str(sha256_file(generator_manifest)?),
        ),
        ("part_a_plan", J::str(rel(root, part_a_plan_path))),
        (
            "part_a_plan_sha256",
            if part_a_plan_path.is_file() {
                J::str(sha256_file(part_a_plan_path)?)
            } else {
                J::Null
            },
        ),
        (
            "seeds",
            generator_data.get("seeds").cloned().unwrap_or(J::Null),
        ),
        (
            "operators_order",
            J::arr(vec![J::str("schedule_reordering")]),
        ),
        ("freeze_before", freeze_before.to_json()),
        ("freeze_after", freeze_after.to_json()),
        ("freeze_unchanged", J::bool(freeze_unchanged)),
        ("ledger", ledger_info),
        ("stop", J::str(stop)),
        (
            "part_a",
            J::obj(vec![
                (
                    "standard_answer_sha256",
                    J::str(STANDARD_ANSWER_SHA256),
                ),
                (
                    "xcII542_targets",
                    J::arr(XCII542_TRANSFERRED.iter().map(|i| J::int(*i)).collect()),
                ),
                ("missing", get_or_null(part_a_plan, "missing")),
                (
                    "rows_requested",
                    get_or_null(part_a_plan, "rows_requested"),
                ),
                (
                    "rows_available",
                    get_or_null(part_a_plan, "rows_available"),
                ),
                (
                    "answer_matches_standard",
                    get_or_null(part_a_plan, "answer_matches_standard"),
                ),
                (
                    "answer_differs_standard",
                    get_or_null(part_a_plan, "answer_differs_standard"),
                ),
                (
                    "answer_matches_old_manifest",
                    get_or_null(part_a_plan, "answer_matches_old_manifest"),
                ),
                (
                    "answer_differs_old_manifest",
                    get_or_null(part_a_plan, "answer_differs_old_manifest"),
                ),
                (
                    "source_manifests",
                    get_or_null(part_a_plan, "source_manifests"),
                ),
            ]),
        ),
        (
            "part_b",
            J::obj(vec![
                (
                    "target",
                    generator_data
                        .get("targets")
                        .and_then(|t| t.get("schedule_reordering"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "candidate_budget",
                    generator_data
                        .get("targets")
                        .and_then(|t| t.get("schedule_reordering_candidate_budget"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_prior_manifests",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("prior_manifests"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_prior_digests_union_count",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("prior_digests_union_count"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_all_distinct",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("all_distinct"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
                (
                    "dedupe_prior_overlap_selected",
                    generator_data
                        .get("dedupe")
                        .and_then(|d| d.get("prior_overlap_selected"))
                        .cloned()
                        .unwrap_or(J::Null),
                ),
            ]),
        ),
        ("counts", counts_obj),
        ("overall_counts", overall_json),
        ("pass_rates", pass_rates),
        (
            "admission_class_counts",
            J::obj(
                admission
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect::<Vec<_>>(),
            ),
        ),
        (
            "admission_class_counts_by_part",
            J::obj(
                admission_by_part
                    .into_iter()
                    .map(|(part, map)| {
                        (
                            part,
                            J::obj(
                                map.into_iter()
                                    .map(|(k, v)| (k, J::int(v)))
                                    .collect::<Vec<(String, J)>>(),
                            ),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
        ),
        ("variants", J::arr(entries)),
    ]);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = format!("{}\n", manifest.dumps_pretty(2, false, true));
    fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(manifest)
}

pub fn run_cli(argv: &[String], root: &Path) -> i32 {
    match run_cli_inner(argv, root) {
        Ok(code) => code,
        Err(gen::GenError::Die(message)) => {
            eprintln!("generate_madd_variants: {message} (refusing; nothing is fetched)");
            2
        }
        Err(gen::GenError::Runtime(message)) => {
            eprintln!("{message}");
            1
        }
    }
}

struct Args {
    generator_manifest: String,
    part_a_plan: String,
    results: String,
    write_manifest: String,
    ledger: String,
    prepare: bool,
    part: String,
    max: i64,
    help: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        generator_manifest: DEFAULT_GENERATOR_MANIFEST.into(),
        part_a_plan: DEFAULT_PART_A_PLAN.into(),
        results: DEFAULT_RESULTS.into(),
        write_manifest: DEFAULT_VARIANT_MANIFEST.into(),
        ledger: DEFAULT_LEDGER.into(),
        prepare: false,
        part: "all".into(),
        max: 0,
        help: false,
    };
    let mut i = 0usize;
    while i < argv.len() {
        let arg = &argv[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let mut take = |i: &mut usize| -> Result<String, String> {
            if let Some(v) = inline.clone() {
                return Ok(v);
            }
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| format!("argument {flag}: expected one argument"))
        };
        match flag {
            "-h" | "--help" => args.help = true,
            "--generator-manifest" => args.generator_manifest = take(&mut i)?,
            "--part-a-plan" => args.part_a_plan = take(&mut i)?,
            "--results" => args.results = take(&mut i)?,
            "--write-manifest" => args.write_manifest = take(&mut i)?,
            "--ledger" => args.ledger = take(&mut i)?,
            "--prepare-part-a" => args.prepare = true,
            "--part" => {
                let value = take(&mut i)?;
                if !["all", "transferred", "fresh"].contains(&value.as_str()) {
                    return Err(format!(
                        "argument --part: invalid choice: '{value}' (choose from 'all', 'transferred', 'fresh')"
                    ));
                }
                args.part = value;
            }
            "--max" => {
                let value = take(&mut i)?;
                args.max = value
                    .parse::<i64>()
                    .map_err(|_| format!("argument --max: invalid int value: '{value}'"))?;
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(args)
}

fn run_cli_inner(argv: &[String], root: &Path) -> gen::GResult<i32> {
    let args = parse_args(argv).map_err(gen::GenError::Runtime)?;
    if args.help {
        println!("usage: run_sweep.py [-h] [--generator-manifest GENERATOR_MANIFEST] [--part-a-plan PART_A_PLAN] [--results RESULTS] [--write-manifest WRITE_MANIFEST] [--ledger LEDGER] [--prepare-part-a] [--part {{all,transferred,fresh}}] [--max MAX]");
        return Ok(0);
    }
    let generator_manifest = root.join(&args.generator_manifest);
    let part_a_plan_path = root.join(&args.part_a_plan);
    let ledger_arg = ledger_path(root, &args.ledger);
    if let Some(parent) = ledger_arg.parent() {
        fs::create_dir_all(parent)?;
    }
    std::env::set_var(
        "TEKMERION_CAP_LEDGER",
        ledger_arg.to_string_lossy().into_owned(),
    );

    if args.prepare {
        let gen_config = &crate::tools::xcii669_generate::CONFIG;
        prepare_part_a(
            gen_config,
            root,
            &part_a_plan_path,
            &ledger_arg,
            &generator_manifest,
        )?;
        return Ok(0);
    }
    if !generator_manifest.is_file() {
        eprintln!(
            "run_sweep: missing generator manifest {}",
            generator_manifest.display()
        );
        return Ok(2);
    }
    if !part_a_plan_path.is_file() {
        eprintln!(
            "run_sweep: missing Part A plan {}; run --prepare-part-a first",
            part_a_plan_path.display()
        );
        return Ok(2);
    }
    let (generator_data, fresh_items) =
        load_fresh_plan(&generator_manifest).map_err(gen::GenError::Runtime)?;
    let part_a_plan = read_json(&part_a_plan_path).map_err(gen::GenError::Runtime)?;
    let mut items: Vec<J> = part_a_plan
        .get("variants")
        .and_then(J::as_arr)
        .map(|rows| rows.to_vec())
        .unwrap_or_default();
    items.extend(fresh_items);
    match args.part.as_str() {
        "transferred" => items.retain(|i| get_str(i, "part") == Some("transferred")),
        "fresh" => items.retain(|i| get_str(i, "part") == Some("fresh")),
        _ => {}
    }
    let ledger_before = count_ledger_lines(&ledger_arg);
    let mut env = std::env::vars().collect::<Vec<(String, String)>>();
    env.retain(|(k, _)| k != "TEKMERION_CAP_LEDGER");
    env.push((
        "TEKMERION_CAP_LEDGER".to_string(),
        ledger_arg.to_string_lossy().into_owned(),
    ));
    println!(
        "sweep: ledger={} records_before={ledger_before}",
        rel(root, &ledger_arg)
    );
    let gen_config = &crate::tools::xcii669_generate::CONFIG;
    let gen_paths = Paths::new(gen_config, root);
    let freeze_before = gen::verify_frozen(gen_config, &gen_paths)?;
    println!(
        "sweep: freeze ok emit_x86={} Cargo.lock={} rev={}",
        freeze_before
            .checks
            .get(0)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .checks
            .get(2)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .git_revision
            .as_deref()
            .unwrap_or("")
            .chars()
            .take(12)
            .collect::<String>()
    );
    let results_path = root.join(&args.results);
    if let Some(parent) = results_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut rows: Vec<J> = Vec::new();
    let mut done: BTreeSet<(String, i64)> = BTreeSet::new();
    if results_path.is_file() {
        let text = fs::read_to_string(&results_path)?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let row = py_json::parse(line, ParseOptions::relaxed())
                .map_err(|e| gen::GenError::Runtime(format!("{e:?}")))?;
            done.insert((
                get_str(&row, "part").unwrap_or("").to_string(),
                get_i64(&row, "index").unwrap_or(0),
            ));
            rows.push(row);
        }
    }
    let manifest_path = root.join(&args.write_manifest);
    let mut new_runs = 0i64;
    for item in &items {
        let key = (
            get_str(item, "part").unwrap_or("").to_string(),
            get_i64(item, "index").unwrap_or(0),
        );
        if done.contains(&key) {
            continue;
        }
        if args.max != 0 && new_runs >= args.max {
            break;
        }
        let part = get_str(item, "part").unwrap_or("fresh");
        let short = if part == "transferred" {
            "transferred"
        } else {
            "fresh"
        };
        let log_dir = root.join(format!(".bench/xcii669/{short}_logs"));
        let workdir = root.join(format!(".bench/xcii669/{short}_{:03}", key.1));
        let (row, elapsed) = run_one_madd(
            item,
            root,
            &ledger_arg,
            &env,
            &log_dir,
            &workdir,
            "emitter refused this variant; no answer to check",
            CAP,
            TIMEOUT,
        );
        let mut full_members: Vec<(String, J)> = vec![
            ("part".to_string(), J::str(part)),
            (
                "operator".to_string(),
                J::str(get_str(item, "operator").unwrap_or("")),
            ),
            ("index".to_string(), J::int(key.1)),
            ("seed".to_string(), get_or_null(item, "seed")),
        ];
        if let J::Obj(members) = &row {
            for (k, v) in members {
                if let Some((_, existing)) = full_members.iter_mut().find(|(e, _)| e == k) {
                    *existing = v.clone();
                } else {
                    full_members.push((k.clone(), v.clone()));
                }
            }
        }
        let full = J::obj(full_members);
        {
            use std::io::Write;
            let mut handle = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&results_path)?;
            writeln!(handle, "{}", full.dumps_default(false))?;
        }
        rows.push(full.clone());
        done.insert(key.clone());
        new_runs += 1;
        println!(
            "[{:3}/{}] {:<11} {:<24} {:03} {:<12} hyp={} frees={} mask={} theorem={} bound={} adm={} rc={} {:.1}s",
            done.len(),
            items.len(),
            part,
            get_str(item, "operator").unwrap_or(""),
            key.1,
            get_str(&full, "kernel_status").unwrap_or(""),
            py_repr_opt(&get_or_null(&full, "hyp")),
            py_repr_opt(&get_or_null(&full, "frees")),
            py_repr_opt(&get_or_null(&full, "axiom_mask")),
            py_repr_opt(&get_or_null(&full, "theorem")),
            py_repr_bool(&get_or_null(&full, "object_bound")),
            py_repr_opt(&get_or_null(&full, "admission_class")),
            py_repr_opt(&get_or_null(&full, "sealed_rc")),
            elapsed
        );
        let ledger_info = J::obj(vec![
            ("path", J::str(rel(root, &ledger_arg))),
            ("records_before", J::int(ledger_before)),
            ("records_after", J::int(count_ledger_lines(&ledger_arg))),
        ]);
        write_manifest_669(
            &manifest_path,
            root,
            &generator_manifest,
            &generator_data,
            &part_a_plan_path,
            &part_a_plan,
            &items,
            &rows,
            "in progress",
            &freeze_before,
            &freeze_before,
            true,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
    }
    let freeze_after = gen::verify_frozen(gen_config, &gen_paths)?;
    let freeze_unchanged = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    if !freeze_unchanged {
        eprintln!("sweep: FREEZE CHANGED DURING RUN");
        let ledger_info = J::obj(vec![
            ("path", J::str(rel(root, &ledger_arg))),
            ("records_before", J::int(ledger_before)),
            ("records_after", J::int(count_ledger_lines(&ledger_arg))),
        ]);
        write_manifest_669(
            &manifest_path,
            root,
            &generator_manifest,
            &generator_data,
            &part_a_plan_path,
            &part_a_plan,
            &items,
            &rows,
            "freeze changed during run",
            &freeze_before,
            &freeze_after,
            false,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
        return Ok(3);
    }
    println!("sweep: freeze unchanged after run");
    let attempted: BTreeSet<(String, i64)> = rows
        .iter()
        .map(|r| {
            (
                get_str(r, "part").unwrap_or("").to_string(),
                get_i64(r, "index").unwrap_or(0),
            )
        })
        .collect();
    let all_done = items.iter().all(|item| {
        attempted.contains(&(
            get_str(item, "part").unwrap_or("").to_string(),
            get_i64(item, "index").unwrap_or(0),
        ))
    });
    let stop = if all_done {
        format!("completed all {} variants", items.len())
    } else {
        format!("stopped after {}/{} variants", attempted.len(), items.len())
    };
    let ledger_after = count_ledger_lines(&ledger_arg);
    let ledger_info = J::obj(vec![
        ("path", J::str(rel(root, &ledger_arg))),
        ("records_before", J::int(ledger_before)),
        ("records_after", J::int(ledger_after)),
        (
            "records_added_by_invocation",
            J::int(ledger_after - ledger_before),
        ),
    ]);
    let manifest = write_manifest_669(
        &manifest_path,
        root,
        &generator_manifest,
        &generator_data,
        &part_a_plan_path,
        &part_a_plan,
        &items,
        &rows,
        &stop,
        &freeze_before,
        &freeze_after,
        freeze_unchanged,
        ledger_info,
    )
    .map_err(gen::GenError::Runtime)?;
    let dump = |key: &str| {
        manifest
            .get(key)
            .cloned()
            .unwrap_or(J::Null)
            .dumps_default(true)
    };
    println!("counts: {}", dump("counts"));
    println!("overall: {}", dump("overall_counts"));
    println!("pass_rates: {}", dump("pass_rates"));
    println!("admission_class_counts: {}", dump("admission_class_counts"));
    println!("stop: {stop}");
    println!("manifest: {}", args.write_manifest);
    Ok(0)
}
