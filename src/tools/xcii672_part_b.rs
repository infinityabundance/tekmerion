//! Native port of `research/experiments/xcii672/run_part_b.py` (T11.131.7g).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use crate::tools::experiment_identity::resolve_path;
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii669_sweep::{CAP, THEOREM, TIMEOUT};
use crate::tools::xcii6_generator::{self as gen, FreezeRecord, Paths};
use crate::tools::xcii6_sweep::{
    count_ledger_lines, get_bool, get_i64, get_or_null, get_str, get_truthy, ledger_path,
    parse_output_madd, py_repr_bool, py_repr_opt, rel, sha256_file, type_truthy,
};

pub const TASK: &str = "x86.bignum_madd.BIGNUM_MADD_CORRECT";
pub const ARCH: &str = "x86";
pub const LIBRARY: &str = ".bench/xcii34/gen";
pub const XCII669_VARIANT_MANIFEST: &str = "research/experiments/xcii669/variant-manifest.json";
pub const XCII670_VARIANT_MANIFEST: &str = "research/experiments/xcii670/variant-manifest.json";

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn derive_part_b_rows(root: &Path) -> Result<(Vec<J>, J, J), String> {
    let d669 = read_json(&root.join(XCII669_VARIANT_MANIFEST))?;
    let d670 = read_json(&root.join(XCII670_VARIANT_MANIFEST))?;
    let mut rerun: BTreeSet<(String, i64)> = BTreeSet::new();
    if let Some(rows) = d670
        .get("kernel_rerun")
        .and_then(|k| k.get("variants"))
        .and_then(J::as_arr)
    {
        for v in rows {
            rerun.insert((
                get_str(v, "part").unwrap_or("").to_string(),
                get_i64(v, "index").unwrap_or(0),
            ));
        }
    }
    let variants = d669
        .get("variants")
        .and_then(J::as_arr)
        .ok_or_else(|| "xcii669 manifest missing variants".to_string())?;
    let passing: Vec<J> = variants
        .iter()
        .filter(|v| type_truthy(&get_or_null(v, "checked")))
        .cloned()
        .collect();
    let mut rows: Vec<J> = passing
        .iter()
        .filter(|v| {
            let key = (
                get_str(v, "part").unwrap_or("").to_string(),
                get_i64(v, "index").unwrap_or(0),
            );
            !rerun.contains(&key)
        })
        .cloned()
        .collect();
    if passing.len() != 26 || rerun.len() != 31 || rows.len() != 16 {
        return Err(format!(
            "run_part_b: unexpected set sizes passing={} rerun={} to_recheck={}",
            passing.len(),
            rerun.len(),
            rows.len()
        ));
    }
    rows.sort_by_key(|v| {
        (
            get_str(v, "part").unwrap_or("").to_string(),
            get_i64(v, "index").unwrap_or(0),
        )
    });
    Ok((rows, d669, d670))
}

fn command_json(cmd: &[String]) -> J {
    J::arr(cmd.iter().map(|c| J::str(c.clone())).collect())
}

struct EmitOutcome {
    cached: J,
    state: String,
}

fn emit_once(
    config: &gen::GeneratorConfig,
    root: &Path,
    row: &J,
    answer_path: &Path,
    out_log: &Path,
    err_log: &Path,
    ledger: &Path,
) -> gen::GResult<EmitOutcome> {
    let part = get_str(row, "part").unwrap_or("");
    let idx = get_i64(row, "index").unwrap_or(0);
    let cache_path = root.join(format!(".bench/xcii672/part_b/emit/{part}_{idx:03}.json"));
    if cache_path.is_file() {
        let cached = read_json(&cache_path).map_err(gen::GenError::Runtime)?;
        let answer_value = get_or_null(&cached, "answer");
        let cached_ok = if type_truthy(&answer_value) {
            root.join(answer_value.as_str().unwrap_or("")).is_file()
        } else {
            get_i64(&cached, "rc") != Some(0)
        };
        if cached_ok {
            return Ok(EmitOutcome {
                cached,
                state: "cached".to_string(),
            });
        }
    }
    let query = resolve_path(&root.join(get_str(row, "query").unwrap_or("")));
    let obj = resolve_path(&root.join(get_str(row, "object").unwrap_or("")));
    let mut paths = Paths::new(config, root);
    paths.ledger = ledger.to_path_buf();
    let answer_abs = resolve_path(answer_path);
    let cmd = gen::capped_emitter_command(config, &paths, &obj, &query, &answer_abs);
    let output = Command::new(&cmd[0])
        .args(&cmd[1..])
        .current_dir(root)
        .env(
            "TEKMERION_CAP_LEDGER",
            resolve_path(ledger).to_string_lossy().into_owned(),
        )
        .output();
    let (rc, out, err) = match output {
        Ok(out) => (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ),
        Err(error) => (-1, String::new(), format!("{error}")),
    };
    fs::write(out_log, &out)?;
    fs::write(err_log, &err)?;
    let mut answer_sha = J::Null;
    let mut answer_bytes = J::Null;
    if rc == 0 && answer_path.is_file() {
        let blob = fs::read(answer_path)?;
        answer_sha = J::str(sha256::hex(&blob));
        answer_bytes = J::uint(blob.len() as u64);
    } else if answer_path.exists() {
        let _ = fs::remove_file(answer_path);
    }
    let cap_line = err
        .lines()
        .find(|line| line.starts_with("cap.sh:"))
        .map(J::str)
        .unwrap_or(J::Null);
    let wrote = out
        .lines()
        .find(|line| line.starts_with("wrote "))
        .map(J::str)
        .unwrap_or(J::Null);
    let cached = J::obj(vec![
        ("command", command_json(&cmd)),
        ("rc", J::int(rc as i64)),
        (
            "answer",
            if rc == 0 {
                J::str(rel(root, answer_path))
            } else {
                J::Null
            },
        ),
        ("answer_sha256", answer_sha),
        ("answer_bytes", answer_bytes),
        ("cap_line", cap_line),
        ("stdout", J::str(rel(root, out_log))),
        ("stderr", J::str(rel(root, err_log))),
        ("wrote", wrote),
    ]);
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = format!("{}\n", cached.dumps_pretty(2, false, true));
    fs::write(&cache_path, text)?;
    Ok(EmitOutcome {
        cached,
        state: "emitted".to_string(),
    })
}

fn run_one(
    config: &gen::GeneratorConfig,
    root: &Path,
    row: &J,
    ledger: &Path,
    env: &[(String, String)],
) -> gen::GResult<(J, f64)> {
    let part = get_str(row, "part").unwrap_or("");
    let idx = get_i64(row, "index").unwrap_or(0);
    let tag = format!("{part}_{idx:03}");
    let query = resolve_path(&root.join(get_str(row, "query").unwrap_or("")));
    let obj = resolve_path(&root.join(get_str(row, "object").unwrap_or("")));
    if sha256_file(&query).map_err(gen::GenError::Runtime)?
        != get_str(row, "query_sha256").unwrap_or("")
    {
        return Err(gen::GenError::Runtime(format!(
            "run_part_b: query digest mismatch for {tag}"
        )));
    }
    if sha256_file(&obj).map_err(gen::GenError::Runtime)?
        != get_str(row, "object_sha256").unwrap_or("")
    {
        return Err(gen::GenError::Runtime(format!(
            "run_part_b: object digest mismatch for {tag}"
        )));
    }
    let base = root.join(".bench/xcii672/part_b");
    let answer_path = base.join(format!("answer/{tag}.answer"));
    let emit_out = base.join(format!("logs/emit_{tag}.out"));
    let emit_err = base.join(format!("logs/emit_{tag}.err"));
    fs::create_dir_all(answer_path.parent().unwrap())?;
    fs::create_dir_all(emit_out.parent().unwrap())?;
    fs::create_dir_all(base.join("kernel_logs"))?;
    let outcome = emit_once(
        config,
        root,
        row,
        &answer_path,
        &emit_out,
        &emit_err,
        ledger,
    )?;
    let emit = outcome.cached;
    let emit_rc = get_i64(&emit, "rc").unwrap_or(0);
    let emit_answer = get_or_null(&emit, "answer");
    if emit_rc != 0 || !type_truthy(&emit_answer) {
        return Ok((
            J::obj(vec![
                ("tag", J::str(&tag)),
                ("part", J::str(part)),
                ("index", J::int(idx)),
                ("emit_state", J::str(&outcome.state)),
                ("emission", emit),
                ("answer_matches_xcii669", J::bool(false)),
                ("answer_bytes_match_xcii669", J::bool(false)),
                ("checked", J::bool(false)),
                ("object_bound", J::bool(false)),
                ("kernel_status", J::str("not-emitted")),
            ]),
            0.0,
        ));
    }
    let workdir = root.join(format!(".bench/xcii672/b_{part}_{idx:03}"));
    fs::create_dir_all(&workdir)?;
    let answer_abs = resolve_path(&root.join(emit_answer.as_str().unwrap_or("")));
    let command: Vec<String> = vec![
        "tools/cap.sh".into(),
        "--timeout".into(),
        TIMEOUT.into(),
        CAP.into(),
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
        answer_abs.to_string_lossy().into_owned(),
        "--exec-ctor".into(),
        "X86_MK_CORE_EXEC_RULE".into(),
        "--cap".into(),
        CAP.into(),
        "--timeout".into(),
        TIMEOUT.into(),
        "--workdir".into(),
        resolve_path(&workdir).to_string_lossy().into_owned(),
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
    let log_path = base.join(format!("kernel_logs/kernel_{tag}.log"));
    fs::write(&log_path, &combined)?;
    let parsed = parse_output_madd(&combined);
    let verdict_line = get_or_null(&parsed, "verdict_line");
    let status = get_or_null(&parsed, "status");
    let theorem = get_or_null(&parsed, "theorem");
    let hyp = get_or_null(&parsed, "hyp");
    let frees = get_or_null(&parsed, "frees");
    let axiom_mask = get_or_null(&parsed, "axiom_mask");
    let verdict_obj = get_or_null(&parsed, "verdict_object_sha256");
    let object_sha = get_str(row, "object_sha256").unwrap_or("");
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
    let mut parsed_members: Vec<(String, J)> = match parsed {
        J::Obj(members) => members,
        _ => Vec::new(),
    };
    parsed_members.push(("sealed_rc".into(), J::int(rc as i64)));
    parsed_members.push(("elapsed_s".into(), J::Float(py_round(elapsed, 3))));
    parsed_members.push(("log".into(), J::str(rel(root, &log_path))));
    parsed_members.push(("workdir".into(), J::str(rel(root, &workdir))));
    parsed_members.push(("command".into(), command_json(&command)));
    parsed_members.push(("object_bound".into(), J::bool(object_bound)));
    parsed_members.push(("kernel_status".into(), J::str(kernel_status)));
    parsed_members.push(("checked".into(), J::bool(checked)));
    let answer_sha = get_or_null(&emit, "answer_sha256");
    let answer_bytes = get_or_null(&emit, "answer_bytes");
    let old_answer_sha = get_or_null(row, "answer_sha256");
    let old_answer_bytes = get_or_null(row, "answer_bytes");
    let mut members: Vec<(String, J)> = vec![
        ("tag".into(), J::str(&tag)),
        ("part".into(), J::str(part)),
        ("index".into(), J::int(idx)),
        ("source_index".into(), get_or_null(row, "source_index")),
        ("seed".into(), get_or_null(row, "seed")),
        ("query".into(), get_or_null(row, "query")),
        ("query_sha256".into(), get_or_null(row, "query_sha256")),
        ("object".into(), get_or_null(row, "object")),
        ("object_sha256".into(), get_or_null(row, "object_sha256")),
        ("object_bytes".into(), get_or_null(row, "object_bytes")),
        ("emit_state".into(), J::str(&outcome.state)),
        ("emission".into(), emit.clone()),
        ("answer".into(), get_or_null(&emit, "answer")),
        ("answer_sha256".into(), answer_sha.clone()),
        ("answer_bytes".into(), answer_bytes.clone()),
        ("old_answer_sha256".into(), old_answer_sha.clone()),
        ("old_answer_bytes".into(), old_answer_bytes.clone()),
        (
            "answer_matches_xcii669".into(),
            J::bool(answer_sha == old_answer_sha),
        ),
        (
            "answer_bytes_match_xcii669".into(),
            J::bool(answer_bytes == old_answer_bytes),
        ),
        (
            "answer_equals_standard".into(),
            J::bool(answer_sha.as_str() == Some(config.expected_baseline_answer_sha256)),
        ),
        (
            "old_kernel_status".into(),
            get_or_null(row, "kernel_status"),
        ),
        ("old_checked".into(), get_or_null(row, "checked")),
    ];
    for (k, v) in parsed_members {
        if let Some((_, existing)) = members.iter_mut().find(|(key, _)| *key == k) {
            *existing = v;
        } else {
            members.push((k, v));
        }
    }
    Ok((J::obj(members), elapsed))
}

pub fn write_manifest(
    path: &Path,
    root: &Path,
    rows: &[J],
    results: &[J],
    freeze_before: &FreezeRecord,
    freeze_after: &FreezeRecord,
    freeze_unchanged: bool,
    ledger: J,
) -> Result<J, String> {
    let mut entries: Vec<J> = Vec::new();
    let mut total = 0i64;
    let mut checked = 0i64;
    let mut not_checked = 0i64;
    let mut answer_matches = 0i64;
    let mut answer_differs = 0i64;
    let mut admission_classes: Vec<(String, i64)> = Vec::new();
    for row in rows {
        let part = get_str(row, "part").unwrap_or("");
        let idx = get_i64(row, "index").unwrap_or(0);
        let tag = format!("{part}_{idx:03}");
        let entry = match results
            .iter()
            .find(|r| get_str(r, "tag") == Some(tag.as_str()))
        {
            None => J::obj(vec![
                ("tag", J::str(&tag)),
                ("part", J::str(part)),
                ("index", J::int(idx)),
                ("object", get_or_null(row, "object")),
                ("object_sha256", get_or_null(row, "object_sha256")),
                ("query", get_or_null(row, "query")),
                ("query_sha256", get_or_null(row, "query_sha256")),
                ("old_answer_sha256", get_or_null(row, "answer_sha256")),
                ("old_answer_bytes", get_or_null(row, "answer_bytes")),
                ("kernel_status", J::str("not-run")),
                ("checked", J::bool(false)),
                ("residual_text", J::Null),
                ("tactic_exception_text", J::Null),
                ("admission_class", J::Null),
            ]),
            Some(res) => res.clone(),
        };
        total += 1;
        if get_truthy(&entry, "checked") {
            checked += 1;
        } else if get_str(&entry, "kernel_status") == Some("not-run") {
            // not counted as not_checked
        } else {
            not_checked += 1;
        }
        if get_bool(&entry, "answer_matches_xcii669") == Some(true) {
            answer_matches += 1;
        } else if !get_or_null(&entry, "answer_sha256").is_null() {
            answer_differs += 1;
        }
        if let Some(adm) = get_str(&entry, "admission_class").filter(|s| !s.is_empty()) {
            if let Some((_, c)) = admission_classes.iter_mut().find(|(k, _)| k == adm) {
                *c += 1;
            } else {
                admission_classes.push((adm.to_string(), 1));
            }
        }
        entries.push(entry);
    }
    let manifest = J::obj(vec![
        ("manifest", J::str(rel(root, path))),
        ("experiment", J::str("XCII.672")),
        (
            "task",
            J::str("XCII.672 Part B -- re-check the 16 XCII.669 passing variants not rerun by XCII.670 against the new frozen release engine"),
        ),
        (
            "source_manifests",
            J::obj(vec![
                (
                    "xcii669_variant_manifest",
                    J::obj(vec![
                        ("path", J::str(XCII669_VARIANT_MANIFEST)),
                        (
                            "sha256",
                            J::str(sha256_file(&root.join(XCII669_VARIANT_MANIFEST))?),
                        ),
                    ]),
                ),
                (
                    "xcii670_variant_manifest",
                    J::obj(vec![
                        ("path", J::str(XCII670_VARIANT_MANIFEST)),
                        (
                            "sha256",
                            J::str(sha256_file(&root.join(XCII670_VARIANT_MANIFEST))?),
                        ),
                    ]),
                ),
            ]),
        ),
        ("freeze_before", freeze_before.to_json()),
        ("freeze_after", freeze_after.to_json()),
        ("freeze_unchanged", J::bool(freeze_unchanged)),
        ("ledger", ledger),
        (
            "counts",
            J::obj(vec![
                ("total", J::int(total)),
                ("checked", J::int(checked)),
                ("not_checked", J::int(not_checked)),
                ("answer_matches_xcii669", J::int(answer_matches)),
                ("answer_differs_xcii669", J::int(answer_differs)),
                (
                    "admission_classes",
                    J::obj(
                        admission_classes
                            .into_iter()
                            .map(|(k, v)| (k, J::int(v)))
                            .collect::<Vec<(String, J)>>(),
                    ),
                ),
            ]),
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

struct Args {
    results: String,
    manifest: String,
    ledger: String,
    max: i64,
    help: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        results: ".bench/xcii672/part_b_results.jsonl".into(),
        manifest: "research/experiments/xcii672/part_b-manifest.json".into(),
        ledger: ".bench/xcii672/sessions.jsonl".into(),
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
            "--results" => args.results = take(&mut i)?,
            "--manifest" => args.manifest = take(&mut i)?,
            "--ledger" => args.ledger = take(&mut i)?,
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

fn run_cli_inner(argv: &[String], root: &Path) -> gen::GResult<i32> {
    let args = parse_args(argv).map_err(gen::GenError::Runtime)?;
    if args.help {
        println!("usage: run_part_b.py [-h] [--results RESULTS] [--manifest MANIFEST] [--ledger LEDGER] [--max MAX]");
        return Ok(0);
    }
    let (rows, _d669, _d670) = derive_part_b_rows(root).map_err(gen::GenError::Runtime)?;
    let ledger = ledger_path(root, &args.ledger);
    if let Some(parent) = ledger.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut env = std::env::vars().collect::<Vec<(String, String)>>();
    env.retain(|(k, _)| k != "TEKMERION_CAP_LEDGER");
    env.push((
        "TEKMERION_CAP_LEDGER".to_string(),
        ledger.to_string_lossy().into_owned(),
    ));
    let results_path = root.join(&args.results);
    if let Some(parent) = results_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut results: Vec<J> = Vec::new();
    let mut done: BTreeSet<String> = BTreeSet::new();
    if results_path.is_file() {
        let text = fs::read_to_string(&results_path)?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let r = py_json::parse(line, ParseOptions::relaxed())
                .map_err(|e| gen::GenError::Runtime(format!("{e:?}")))?;
            done.insert(get_str(&r, "tag").unwrap_or("").to_string());
            results.push(r);
        }
    }
    let gen_config = &crate::tools::xcii672_generate::CONFIG;
    let gen_paths = Paths::new(gen_config, root);
    let freeze_before = gen::verify_frozen(gen_config, &gen_paths)?;
    println!(
        "part-b freeze before: {} {} {} {}",
        freeze_before.frozen_json_sha256,
        freeze_before
            .checks
            .get(0)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .checks
            .get(1)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or(""),
        freeze_before
            .checks
            .get(2)
            .map(|c| c.live_sha256.as_str())
            .unwrap_or("")
    );
    let manifest_path = root.join(&args.manifest);
    let mut new_runs = 0i64;
    for row in &rows {
        let part = get_str(row, "part").unwrap_or("");
        let idx = get_i64(row, "index").unwrap_or(0);
        let tag = format!("{part}_{idx:03}");
        if done.contains(&tag) {
            continue;
        }
        if args.max != 0 && new_runs >= args.max {
            break;
        }
        let (res, elapsed) = run_one(gen_config, root, row, &ledger, &env)?;
        {
            use std::io::Write;
            let mut handle = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&results_path)?;
            writeln!(handle, "{}", res.dumps_default(false))?;
        }
        results.push(res.clone());
        done.insert(tag.clone());
        new_runs += 1;
        println!(
            "[{:2}/16] {:<18} status={} checked={} hyp={} frees={} mask={} bound={} adm={} ans_eq_669={} rc={} {:.1}s",
            done.len(),
            tag,
            py_repr_opt(&get_or_null(&res, "kernel_status")),
            py_repr_bool(&get_or_null(&res, "checked")),
            py_repr_opt(&get_or_null(&res, "hyp")),
            py_repr_opt(&get_or_null(&res, "frees")),
            py_repr_opt(&get_or_null(&res, "axiom_mask")),
            py_repr_bool(&get_or_null(&res, "object_bound")),
            py_repr_opt(&get_or_null(&res, "admission_class")),
            py_repr_bool(&get_or_null(&res, "answer_matches_xcii669")),
            py_repr_opt(&get_or_null(&res, "sealed_rc")),
            elapsed
        );
        let ledger_info = J::obj(vec![("path", J::str(rel(root, &ledger)))]);
        write_manifest(
            &manifest_path,
            root,
            &rows,
            &results,
            &freeze_before,
            &freeze_before,
            true,
            ledger_info,
        )
        .map_err(gen::GenError::Runtime)?;
    }
    let freeze_after = gen::verify_frozen(gen_config, &gen_paths)?;
    let freeze_unchanged = FreezeRecord::freeze_identical(&freeze_before, &freeze_after);
    let ledger_info = J::obj(vec![("path", J::str(rel(root, &ledger)))]);
    let manifest = write_manifest(
        &manifest_path,
        root,
        &rows,
        &results,
        &freeze_before,
        &freeze_after,
        freeze_unchanged,
        ledger_info,
    )
    .map_err(gen::GenError::Runtime)?;
    println!(
        "part-b counts: {}",
        manifest
            .get("counts")
            .cloned()
            .unwrap_or(J::Null)
            .dumps_default(true)
    );
    println!(
        "part-b freeze unchanged: {}",
        if freeze_unchanged { "True" } else { "False" }
    );
    println!("part-b manifest: {}", args.manifest);
    Ok(if freeze_unchanged { 0 } else { 3 })
}
