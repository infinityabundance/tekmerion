//! Native ports of the XCII.703 re-emission and sweep tools (T11.131.7h):
//! * `research/experiments/xcii703/reemit_variants.py`
//! * `research/experiments/xcii703/run_sweep.py`

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use crate::tools::experiment_identity::{repo_root, resolve_path};
use crate::tools::measurement_util::py_round;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;
use crate::tools::xcii6_sweep::{
    count_ledger_lines, get_i64, get_or_null, get_str, get_truthy, parse_output_cmadd,
};

pub const EXPERIMENT: &str = "XCII.703";
pub const TASK: &str = "x86.bignum_cmadd.BIGNUM_CMADD_CORRECT";
pub const ARCH: &str = "x86";
pub const LIBRARY: &str = ".bench/xcii34/gen";
pub const CAP: &str = "8G";
pub const TIMEOUT: &str = "900";

fn sha256_bytes(data: &[u8]) -> String {
    sha256::hex(data)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

fn rel(root: &Path, path: &Path) -> String {
    let resolved = resolve_path(path);
    let root_resolved = resolve_path(root);
    match resolved.strip_prefix(&root_resolved) {
        Ok(rest) => rest.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().into_owned(),
    }
}

fn join_root(root: &Path, value: &str) -> PathBuf {
    let p = Path::new(value);
    if p.is_absolute() {
        resolve_path(p)
    } else {
        resolve_path(&root.join(p))
    }
}

fn read_json(path: &Path) -> Result<J, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("{}: {error:?}", path.display()))
}

pub fn freeze_state(root: &Path) -> Result<J, String> {
    let frozen_json = root.join("research/sealed/frozen.json");
    let cargo_lock = root.join("Cargo.lock");
    let frozen_sha = sha256_file(&frozen_json)?;
    let frozen = read_json(&frozen_json)?;
    let mut bins: BTreeMap<String, J> = BTreeMap::new();
    if let Some(entries) = frozen.get("engine_binaries").and_then(J::as_arr) {
        for entry in entries {
            if let Some(name) = get_str(entry, "name") {
                bins.insert(name.to_string(), entry.clone());
            }
        }
    }
    let mut checks: Vec<J> = Vec::new();
    for name in ["emit", "emit_x86"] {
        let expected = bins
            .get(name)
            .cloned()
            .ok_or_else(|| format!("frozen.json missing {name}"))?;
        let path_rel = get_str(&expected, "path").unwrap_or("").to_string();
        let path = root.join(&path_rel);
        let live_sha = sha256_file(&path)?;
        let live_bytes = fs::metadata(&path).map(|m| m.len() as i64).unwrap_or(0);
        let expected_sha = get_str(&expected, "sha256").unwrap_or("");
        let expected_bytes = get_i64(&expected, "bytes");
        let match_ok =
            live_sha == expected_sha && expected_bytes.map(|b| b == live_bytes).unwrap_or(true);
        checks.push(J::obj(vec![
            ("label", J::str(name)),
            ("path", J::str(path_rel)),
            ("expected_sha256", J::str(expected_sha)),
            ("live_sha256", J::str(live_sha)),
            (
                "expected_bytes",
                expected_bytes.map(J::int).unwrap_or(J::Null),
            ),
            ("live_bytes", J::int(live_bytes)),
            ("match", J::bool(match_ok)),
        ]));
    }
    let lock_sha = sha256_file(&cargo_lock)?;
    let lock_expected = frozen
        .get("cargo_lock")
        .and_then(|c| c.get("sha256"))
        .and_then(J::as_str)
        .unwrap_or("")
        .to_string();
    let lock_expected_bytes = frozen
        .get("cargo_lock")
        .and_then(|c| c.get("bytes"))
        .and_then(J::as_i64);
    let lock_live_bytes = fs::metadata(&cargo_lock)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    checks.push(J::obj(vec![
        ("label", J::str("Cargo.lock")),
        ("path", J::str("Cargo.lock")),
        ("expected_sha256", J::str(&lock_expected)),
        ("live_sha256", J::str(&lock_sha)),
        (
            "expected_bytes",
            lock_expected_bytes.map(J::int).unwrap_or(J::Null),
        ),
        ("live_bytes", J::int(lock_live_bytes)),
        ("match", J::bool(lock_sha == lock_expected)),
    ]));
    let rev = Command::new("git")
        .arg("--no-pager")
        .arg("rev-parse")
        .arg("HEAD")
        .current_dir(root)
        .output()
        .map_err(|e| format!("{e}"))?;
    if !rev.status.success() {
        return Err(format!(
            "git rev-parse HEAD failed: {}",
            String::from_utf8_lossy(&rev.stderr)
        ));
    }
    let git_revision = String::from_utf8_lossy(&rev.stdout).trim().to_string();
    let all_match = checks.iter().all(|c| get_truthy(c, "match"));
    Ok(J::obj(vec![
        ("frozen_json", J::str(rel(root, &frozen_json))),
        ("frozen_json_sha256", J::str(frozen_sha)),
        ("git_revision", J::str(git_revision)),
        ("checks", J::Arr(checks)),
        ("match", J::bool(all_match)),
    ]))
}

pub fn freeze_unchanged(before: &J, after: &J) -> bool {
    let before_sha = get_str(before, "frozen_json_sha256");
    let after_sha = get_str(after, "frozen_json_sha256");
    if before_sha != after_sha {
        return false;
    }
    let hashes = |v: &J| -> Vec<Option<String>> {
        v.get("checks")
            .and_then(J::as_arr)
            .map(|items| {
                items
                    .iter()
                    .map(|c| get_str(c, "live_sha256").map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default()
    };
    hashes(before) == hashes(after)
}

pub fn classify_refusal(text: &str) -> (&'static str, Option<String>) {
    let stripped = text.trim();
    if stripped.is_empty() {
        return ("none", None);
    }
    let low = stripped.to_lowercase();
    let class = if low.contains("cmadd-shape-refused") {
        "cmadd-shape-refused"
    } else if low.contains("refused at close") || low.contains("refused at close:") {
        "refused-at-close"
    } else if low.contains("refused:") {
        "refused-other"
    } else {
        "other-error"
    };
    (class, Some(stripped.to_string()))
}

// ---------------------------------------------------------------------------
// reemit_variants.py
// ---------------------------------------------------------------------------

fn rendered_cmd(repo: &Path, cmd: &[String]) -> J {
    let mut out = Vec::new();
    for (index, arg) in cmd.iter().enumerate() {
        if index == 0 {
            out.push(J::str(
                resolve_path(Path::new(arg)).to_string_lossy().into_owned(),
            ));
        } else if Path::new(arg).exists() {
            out.push(J::str(rel(repo, Path::new(arg))));
        } else {
            out.push(J::str(arg.clone()));
        }
    }
    J::Arr(out)
}

pub fn run_reemit_cli(argv: &[String]) -> i32 {
    if argv.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: reemit_variants.py [-h]");
        return 0;
    }
    if let Some(other) = argv.first() {
        eprintln!("reemit_variants.py: error: unrecognized arguments: {other}");
        return 2;
    }
    let root = repo_root();
    let here = root.join("research/experiments/xcii703");
    match run_reemit(&root, &here) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

pub fn run_reemit(root: &Path, here: &Path) -> Result<i32, String> {
    let source_manifest = root.join("research/experiments/xcii691/generator-manifest.json");
    let out_root = root.join(".bench/xcii703");
    let manifest_out = here.join("reemit-manifest.json");
    let emit = root.join("target/release/emit_x86");
    let source = read_json(&source_manifest)?;
    let before = freeze_state(root)?;
    if !get_truthy(&before, "match") {
        eprintln!("reemit: frozen engine does not match research/sealed/frozen.json");
        eprintln!("{}", before.dumps_pretty(2, false, true));
        return Ok(2);
    }
    let selected: Vec<J> = source
        .get("operators")
        .and_then(|o| o.get("instruction_substitution"))
        .and_then(|s| s.get("variants"))
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    if selected.len() != 8 {
        eprintln!(
            "reemit: expected 8 substitution variants, found {}",
            selected.len()
        );
        return Ok(2);
    }
    let ans_dir = out_root.join("answer");
    let log_dir = out_root.join("logs");
    let _ = fs::create_dir_all(&ans_dir);
    let _ = fs::create_dir_all(&log_dir);
    let mut variants: Vec<J> = Vec::new();
    let mut ordered = selected.clone();
    ordered.sort_by_key(|v| get_i64(v, "index").unwrap_or(0));
    for variant in ordered {
        let index = get_i64(&variant, "index").unwrap_or(0);
        let name = format!("instruction_substitution_{index:03}");
        let object_rel = get_str(&variant, "object").unwrap_or("").to_string();
        let query_rel = get_str(&variant, "generated_query")
            .unwrap_or("")
            .to_string();
        let obj_path = join_root(root, &object_rel);
        let query_path = join_root(root, &query_rel);
        let obj_sha = sha256_file(&obj_path)?;
        let query_sha = sha256_file(&query_path)?;
        if obj_sha != get_str(&variant, "object_sha256").unwrap_or("") {
            eprintln!("reemit: {name}: object sha differs from XCII.691 manifest");
            return Ok(2);
        }
        if query_sha != get_str(&variant, "generated_query_sha256").unwrap_or("") {
            eprintln!("reemit: {name}: query sha differs from XCII.691 manifest");
            return Ok(2);
        }
        let out_path = ans_dir.join(format!("{name}.answer"));
        if out_path.exists() {
            let _ = fs::remove_file(&out_path);
        }
        let cmd = vec![
            emit.to_string_lossy().into_owned(),
            "--task".to_string(),
            TASK.to_string(),
            "--query".to_string(),
            resolve_path(&query_path).to_string_lossy().into_owned(),
            "--object".to_string(),
            resolve_path(&obj_path).to_string_lossy().into_owned(),
            "--mode".to_string(),
            "answer".to_string(),
            "--out".to_string(),
            resolve_path(&out_path).to_string_lossy().into_owned(),
        ];
        let started = Instant::now();
        let output = Command::new(&cmd[0])
            .args(&cmd[1..])
            .current_dir(root)
            .output()
            .map_err(|e| format!("{e}"))?;
        let elapsed = py_round(started.elapsed().as_secs_f64(), 3);
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let out_log = log_dir.join(format!("{name}.generated.out"));
        let err_log = log_dir.join(format!("{name}.generated.err"));
        fs::write(&out_log, stdout.as_bytes()).map_err(|e| format!("{e}"))?;
        fs::write(&err_log, stderr.as_bytes()).map_err(|e| format!("{e}"))?;
        let rc = output.status.code().unwrap_or(-1);
        let emitted = rc == 0 && out_path.is_file();
        let (refusal_class, refusal_text) = if emitted {
            ("none".to_string(), J::Null)
        } else {
            let (class, text) = classify_refusal(&stderr);
            (class.to_string(), text.map(J::str).unwrap_or(J::Null))
        };
        let (answer_sha, answer_bytes) = if emitted {
            (
                J::str(sha256_file(&out_path)?),
                J::int(fs::metadata(&out_path).map(|m| m.len() as i64).unwrap_or(0)),
            )
        } else {
            (J::Null, J::Null)
        };
        let metadata = variant
            .get("metadata")
            .filter(|m| matches!(m, J::Obj(_)))
            .cloned()
            .unwrap_or(J::obj(Vec::<(String, J)>::new()));
        let row = J::obj(vec![
            ("operator", J::str("instruction_substitution")),
            ("index", J::int(index)),
            ("name", J::str(&name)),
            ("source_manifest", J::str(rel(root, &source_manifest))),
            ("source_manifest_variant_object", J::str(&object_rel)),
            ("source_manifest_variant_query", J::str(&query_rel)),
            ("object", J::str(rel(root, &obj_path))),
            ("object_sha256", J::str(&obj_sha)),
            (
                "object_bytes",
                J::int(fs::metadata(&obj_path).map(|m| m.len() as i64).unwrap_or(0)),
            ),
            ("query", J::str(rel(root, &query_path))),
            ("query_sha256", J::str(&query_sha)),
            (
                "query_bytes",
                J::int(
                    fs::metadata(&query_path)
                        .map(|m| m.len() as i64)
                        .unwrap_or(0),
                ),
            ),
            (
                "derived_code_span",
                get_or_null(&variant, "derived_code_span"),
            ),
            (
                "derived_exit_label",
                get_or_null(&variant, "derived_exit_label"),
            ),
            ("substitution_kind", get_or_null(&metadata, "kind")),
            ("substitution_index", get_or_null(&metadata, "index")),
            ("substitution_original", get_or_null(&metadata, "original")),
            (
                "substitution_replacement",
                get_or_null(&metadata, "replacement"),
            ),
            (
                "source_xiic691_emitter_rc",
                get_or_null(&variant, "emitter_rc"),
            ),
            (
                "source_xiic691_answer_sha256",
                variant.get("answer_sha256").cloned().unwrap_or(J::Null),
            ),
            (
                "source_xiic691_answer_bytes",
                variant.get("answer_bytes").cloned().unwrap_or(J::Null),
            ),
            ("emitter_command", rendered_cmd(root, &cmd)),
            ("emitter_rc", J::int(rc as i64)),
            ("emitted", J::bool(emitted)),
            ("refusal_class", J::str(refusal_class)),
            ("refusal_text", refusal_text),
            (
                "answer",
                if emitted {
                    J::str(rel(root, &out_path))
                } else {
                    J::Null
                },
            ),
            ("answer_sha256", answer_sha.clone()),
            ("answer_bytes", answer_bytes.clone()),
            ("stdout", J::str(&stdout)),
            ("stderr", J::str(&stderr)),
            ("stdout_log", J::str(rel(root, &out_log))),
            ("stderr_log", J::str(rel(root, &err_log))),
            ("elapsed_s", J::Float(elapsed)),
        ]);
        let kind_py = match get_str(&metadata, "kind") {
            Some(s) => s.to_string(),
            None => "None".to_string(),
        };
        println!(
            "[{index:03}] rc={rc} emitted={} bytes={} sha={} kind={kind_py}",
            if emitted { "True" } else { "False" },
            match &answer_bytes {
                J::Null => "None".to_string(),
                v => v.py_str(),
            },
            match &answer_sha {
                J::Null => "None".to_string(),
                v => v.py_str(),
            }
        );
        variants.push(row);
    }
    let after = freeze_state(root)?;
    let unchanged = freeze_unchanged(&before, &after);
    let emitted_count = variants.iter().filter(|v| get_truthy(v, "emitted")).count() as i64;
    let manifest = J::obj(vec![
        ("manifest", J::str(rel(root, &manifest_out))),
        ("experiment", J::str(EXPERIMENT)),
        ("task", J::str(TASK)),
        ("source_manifest", J::str(rel(root, &source_manifest))),
        (
            "source_manifest_sha256",
            J::str(sha256_file(&source_manifest)?),
        ),
        (
            "source_variant_manifest",
            J::str("research/experiments/xcii691/variant-manifest.json"),
        ),
        ("freeze_before", before),
        ("freeze_after", after),
        ("freeze_unchanged", J::bool(unchanged)),
        ("variants", J::Arr(variants.clone())),
        (
            "counts",
            J::obj(vec![
                ("total", J::int(variants.len() as i64)),
                ("emitted", J::int(emitted_count)),
                ("refused", J::int(variants.len() as i64 - emitted_count)),
            ]),
        ),
    ]);
    let _ = fs::create_dir_all(here);
    fs::write(
        &manifest_out,
        format!("{}\n", manifest.dumps_pretty(2, false, true)).as_bytes(),
    )
    .map_err(|e| format!("{e}"))?;
    println!(
        "wrote {} emitted={}/{} freeze_unchanged={}",
        rel(root, &manifest_out),
        emitted_count,
        variants.len(),
        if unchanged { "True" } else { "False" }
    );
    Ok(0)
}

// ---------------------------------------------------------------------------
// run_sweep.py
// ---------------------------------------------------------------------------

fn memory_check(root: &Path) -> J {
    let guard = Command::new("tools/mem_guard.sh")
        .arg("--cap")
        .arg(CAP)
        .current_dir(root)
        .output();
    let free = Command::new("free").arg("-g").current_dir(root).output();
    let (rc, guard_text) = match guard {
        Ok(o) => (
            o.status.code().unwrap_or(-1) as i64,
            format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
            .trim()
            .to_string(),
        ),
        Err(error) => (-1, format!("{error}")),
    };
    let free_text = match free {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    };
    let allow = rc == 0 && guard_text.contains("verdict=allow");
    J::obj(vec![
        ("mem_guard_rc", J::int(rc)),
        ("mem_guard", J::str(guard_text)),
        ("free_g", J::str(free_text)),
        ("allow", J::bool(allow)),
    ])
}

fn py_opt(value: Option<&J>) -> String {
    match value {
        None | Some(J::Null) => "None".to_string(),
        Some(v) => v.py_str(),
    }
}

pub fn run_sweep_cli(argv: &[String]) -> i32 {
    if argv.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: run_sweep.py [-h]");
        return 0;
    }
    if let Some(other) = argv.first() {
        eprintln!("run_sweep.py: error: unrecognized arguments: {other}");
        return 2;
    }
    let root = repo_root();
    let here = root.join("research/experiments/xcii703");
    match run_sweep(&root, &here) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

pub fn run_sweep(root: &Path, here: &Path) -> Result<i32, String> {
    let out_root = root.join(".bench/xcii703");
    let reemit_manifest = here.join("reemit-manifest.json");
    let variant_manifest = here.join("variant-manifest.json");
    let sweep_freeze = here.join("sweep-freeze.json");
    let results_jsonl = out_root.join("results.jsonl");
    let ledger = out_root.join("sessions.jsonl");
    let reemit = read_json(&reemit_manifest)?;
    let mut variants: Vec<J> = reemit
        .get("variants")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    variants.sort_by_key(|v| get_i64(v, "index").unwrap_or(0));
    let before = freeze_state(root)?;
    let ledger_before = count_ledger_lines(&ledger);
    let freeze = J::obj(vec![
        ("experiment", J::str(EXPERIMENT)),
        ("task", J::str(TASK)),
        ("manifest", J::str(rel(root, &reemit_manifest))),
        ("manifest_sha256", J::str(sha256_file(&reemit_manifest)?)),
        ("freeze_before", before.clone()),
        ("ledger", J::str(rel(root, &ledger))),
        ("ledger_records_before", J::int(ledger_before)),
        ("cap", J::str(CAP)),
        ("timeout_s", J::int(TIMEOUT.parse::<i64>().unwrap_or(900))),
        ("library_dir", J::str(LIBRARY)),
    ]);
    let _ = fs::create_dir_all(here);
    fs::write(
        &sweep_freeze,
        format!("{}\n", freeze.dumps_pretty(2, false, true)).as_bytes(),
    )
    .map_err(|e| format!("{e}"))?;
    if !get_truthy(&before, "match") {
        println!("sweep: frozen engine does not match research/sealed/frozen.json");
        return Ok(2);
    }
    println!(
        "sweep: ledger={} records_before={ledger_before}",
        rel(root, &ledger)
    );
    let rev = get_str(&before, "git_revision").unwrap_or("");
    let frozen_sha = get_str(&before, "frozen_json_sha256").unwrap_or("");
    println!(
        "sweep: freeze ok rev={} frozen={}",
        rev.chars().take(12).collect::<String>(),
        frozen_sha.chars().take(12).collect::<String>()
    );
    let log_dir = out_root.join("logs");
    let _ = fs::create_dir_all(&log_dir);
    let _ = fs::create_dir_all(&out_root);
    let mut results: Vec<J> = Vec::new();
    let mut stop_reason = "completed all 8 variants".to_string();
    let mut capped_any = false;
    for (pos, variant) in variants.iter().enumerate() {
        let index = get_i64(variant, "index").unwrap_or(0);
        let name = get_str(variant, "name").unwrap_or("").to_string();
        let memory = memory_check(root);
        let workdir = out_root.join(format!("sealed_instruction_substitution_{index:03}"));
        let log_path = log_dir.join(format!("kernel_subst_{index:03}.log"));
        if !get_truthy(&memory, "allow") {
            stop_reason = format!(
                "memory guard refused before {name}: {}",
                get_str(&memory, "mem_guard").unwrap_or("")
            );
            println!(
                "[{:02}/08] {name} memory-refused: {}",
                pos + 1,
                get_str(&memory, "mem_guard").unwrap_or("")
            );
            break;
        }
        if !get_truthy(variant, "emitted") {
            let result = J::obj(vec![
                ("operator", J::str("instruction_substitution")),
                ("index", J::int(index)),
                ("name", J::str(&name)),
                ("object", get_or_null(variant, "object")),
                ("object_sha256", get_or_null(variant, "object_sha256")),
                ("query", get_or_null(variant, "query")),
                ("query_sha256", get_or_null(variant, "query_sha256")),
                ("answer", J::Null),
                ("answer_sha256", J::Null),
                ("emitted", J::bool(false)),
                ("kernel_status", J::str("not-emitted")),
                ("checked", J::bool(false)),
                ("object_bound", J::bool(false)),
                ("sealed_rc", J::Null),
                ("elapsed_s", J::Float(0.0)),
                ("memory_before", memory),
            ]);
            results.push(result);
            println!("[{:02}/08] {name} not-emitted", pos + 1);
            continue;
        }
        let _ = fs::create_dir_all(&workdir);
        let statement = resolve_path(&join_root(root, get_str(variant, "query").unwrap_or("")))
            .to_string_lossy()
            .into_owned();
        let obj = resolve_path(&join_root(root, get_str(variant, "object").unwrap_or("")))
            .to_string_lossy()
            .into_owned();
        let answer = resolve_path(&join_root(root, get_str(variant, "answer").unwrap_or("")))
            .to_string_lossy()
            .into_owned();
        let command = vec![
            "tools/cap.sh".to_string(),
            "--timeout".to_string(),
            TIMEOUT.to_string(),
            CAP.to_string(),
            "--".to_string(),
            "tools/sealed_capture.sh".to_string(),
            "--task".to_string(),
            TASK.to_string(),
            "--arch".to_string(),
            ARCH.to_string(),
            "--statement".to_string(),
            statement,
            "--library-dir".to_string(),
            LIBRARY.to_string(),
            "--object".to_string(),
            obj,
            "--answer".to_string(),
            answer,
            "--exec-ctor".to_string(),
            "X86_MK_CORE_EXEC_RULE".to_string(),
            "--cap".to_string(),
            CAP.to_string(),
            "--timeout".to_string(),
            TIMEOUT.to_string(),
            "--workdir".to_string(),
            resolve_path(&workdir).to_string_lossy().into_owned(),
        ];
        let started = Instant::now();
        let output = Command::new(&command[0])
            .args(&command[1..])
            .current_dir(root)
            .env("TEKMERION_CAP_LEDGER", resolve_path(&ledger))
            .output();
        let elapsed = started.elapsed().as_secs_f64();
        let output = match output {
            Ok(o) => o,
            Err(error) => {
                let result = J::obj(vec![
                    ("operator", J::str("instruction_substitution")),
                    ("index", J::int(index)),
                    ("name", J::str(&name)),
                    ("kernel_status", J::str("no-verdict")),
                    ("note", J::str(format!("{error}"))),
                    ("checked", J::bool(false)),
                    ("object_bound", J::bool(false)),
                    ("sealed_rc", J::Null),
                    ("elapsed_s", J::Float(0.0)),
                    ("log", J::Null),
                    ("workdir", J::Null),
                    ("memory_before", memory),
                ]);
                results.push(result);
                continue;
            }
        };
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let _ = fs::write(&log_path, combined.as_bytes());
        let rc = output.status.code().unwrap_or(-1);
        let parsed = parse_output_cmadd(&combined);
        let mut members: Vec<(String, J)> = match parsed {
            J::Obj(m) => m,
            _ => Vec::new(),
        };
        let insert_or_push = |members: &mut Vec<(String, J)>, key: &str, value: J| {
            if let Some((_, existing)) = members.iter_mut().find(|(k, _)| k == key) {
                *existing = value;
            } else {
                members.push((key.to_string(), value));
            }
        };
        insert_or_push(&mut members, "operator", J::str("instruction_substitution"));
        insert_or_push(&mut members, "index", J::int(index));
        insert_or_push(&mut members, "name", J::str(&name));
        insert_or_push(&mut members, "object", get_or_null(variant, "object"));
        insert_or_push(
            &mut members,
            "object_sha256",
            get_or_null(variant, "object_sha256"),
        );
        insert_or_push(&mut members, "query", get_or_null(variant, "query"));
        insert_or_push(
            &mut members,
            "query_sha256",
            get_or_null(variant, "query_sha256"),
        );
        insert_or_push(&mut members, "answer", get_or_null(variant, "answer"));
        insert_or_push(
            &mut members,
            "answer_sha256",
            get_or_null(variant, "answer_sha256"),
        );
        insert_or_push(
            &mut members,
            "answer_bytes",
            get_or_null(variant, "answer_bytes"),
        );
        insert_or_push(&mut members, "emitted", J::bool(true));
        insert_or_push(&mut members, "sealed_rc", J::int(rc as i64));
        insert_or_push(&mut members, "elapsed_s", J::Float(py_round(elapsed, 3)));
        insert_or_push(&mut members, "log", J::str(rel(root, &log_path)));
        insert_or_push(&mut members, "workdir", J::str(rel(root, &workdir)));
        insert_or_push(
            &mut members,
            "command",
            J::Arr(command.iter().map(|s| J::str(s.clone())).collect()),
        );
        insert_or_push(&mut members, "memory_before", memory);
        let obj_sha = get_str(variant, "object_sha256").unwrap_or("");
        let bound = members
            .iter()
            .find(|(k, _)| k == "verdict_object_sha256")
            .and_then(|(_, v)| v.as_str())
            == Some(obj_sha);
        insert_or_push(&mut members, "object_bound", J::bool(bound));
        let verdict_line_present = members
            .iter()
            .find(|(k, _)| k == "verdict_line")
            .map(|(_, v)| !matches!(v, J::Null))
            .unwrap_or(false);
        let status_value = members
            .iter()
            .find(|(k, _)| k == "status")
            .and_then(|(_, v)| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());
        let tactic_exception = members
            .iter()
            .find(|(k, _)| k == "tactic_exception")
            .map(|(_, v)| matches!(v, J::Bool(true)))
            .unwrap_or(false);
        let residual_marker = members
            .iter()
            .find(|(k, _)| k == "residual_marker")
            .map(|(_, v)| matches!(v, J::Bool(true)))
            .unwrap_or(false);
        let closed = members
            .iter()
            .find(|(k, _)| k == "closed")
            .map(|(_, v)| matches!(v, J::Bool(true)))
            .unwrap_or(false);
        let kernel_status = if verdict_line_present {
            status_value.unwrap_or_else(|| "verdict-no-status".to_string())
        } else if combined.contains("cap.sh: TIMEOUT") || rc == 124 {
            "capped".to_string()
        } else if tactic_exception {
            "tactic-failed".to_string()
        } else if combined.contains("COMPILE FAILED") {
            "compile-failed".to_string()
        } else if combined.contains("LINK FAILED") {
            "link-failed".to_string()
        } else if residual_marker && !closed {
            "residual-goals".to_string()
        } else {
            "no-verdict".to_string()
        };
        insert_or_push(&mut members, "kernel_status", J::str(&kernel_status));
        let field = |members: &Vec<(String, J)>, key: &str| -> String {
            members
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        let checked = kernel_status == "checked"
            && field(&members, "hyp") == "0"
            && field(&members, "frees") == "0"
            && field(&members, "axiom_mask") == "1,2,3"
            && bound;
        insert_or_push(&mut members, "checked", J::bool(checked));
        let row = J::obj(members);
        results.push(row.clone());
        let status = get_str(&row, "kernel_status").unwrap_or("");
        println!(
            "[{:02}/08] {name} {status} hyp={} frees={} mask={} bound={} adm={} {:.1}s",
            pos + 1,
            py_opt(row.get("hyp")),
            py_opt(row.get("frees")),
            py_opt(row.get("axiom_mask")),
            py_opt(row.get("object_bound")),
            py_opt(row.get("admission_class")),
            row.get("elapsed_s").and_then(J::as_f64).unwrap_or(elapsed)
        );
        {
            use std::io::Write;
            let mut handle = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&results_jsonl)
                .map_err(|e| format!("{e}"))?;
            writeln!(handle, "{}", row.dumps_default(false)).map_err(|e| format!("{e}"))?;
        }
        if status == "capped" {
            capped_any = true;
            stop_reason = format!("cap fired on {name}; recorded and stopped without rerun");
            break;
        }
    }
    let after = freeze_state(root)?;
    let unchanged = freeze_unchanged(&before, &after);
    let ledger_after = count_ledger_lines(&ledger);
    let run_count = results.len() as i64;
    let count_status = |status: &str| -> i64 {
        results
            .iter()
            .filter(|r| get_str(r, "kernel_status") == Some(status))
            .count() as i64
    };
    let emitted_count = results.iter().filter(|r| get_truthy(r, "emitted")).count() as i64;
    let checked_count = results.iter().filter(|r| get_truthy(r, "checked")).count() as i64;
    let counts = J::obj(vec![
        ("total", J::int(variants.len() as i64)),
        ("run", J::int(run_count)),
        ("emitted", J::int(emitted_count)),
        ("kernel_checked", J::int(checked_count)),
        ("residual_goals", J::int(count_status("residual-goals"))),
        ("tactic_failed", J::int(count_status("tactic-failed"))),
        ("capped", J::int(count_status("capped"))),
        ("not_run", J::int(variants.len() as i64 - run_count)),
    ]);
    let mut freeze = freeze;
    freeze.insert("freeze_after", after.clone());
    freeze.insert("freeze_unchanged", J::bool(unchanged));
    freeze.insert("ledger_records_after", J::int(ledger_after));
    freeze.insert("stop", J::str(&stop_reason));
    freeze.insert("capped", J::bool(capped_any));
    freeze.insert("counts", counts.clone());
    fs::write(
        &sweep_freeze,
        format!("{}\n", freeze.dumps_pretty(2, false, true)).as_bytes(),
    )
    .map_err(|e| format!("{e}"))?;
    let manifest = J::obj(vec![
        ("manifest", J::str(rel(root, &variant_manifest))),
        ("experiment", J::str(EXPERIMENT)),
        ("task", J::str(TASK)),
        ("reemit_manifest", J::str(rel(root, &reemit_manifest))),
        (
            "reemit_manifest_sha256",
            J::str(sha256_file(&reemit_manifest)?),
        ),
        ("sweep_freeze", J::str(rel(root, &sweep_freeze))),
        ("sweep_freeze_sha256", J::str(sha256_file(&sweep_freeze)?)),
        ("dev_exposed", J::bool(true)),
        ("held_out_claim", J::bool(false)),
        ("freeze_before", before),
        ("freeze_after", after),
        ("freeze_unchanged", J::bool(unchanged)),
        ("stop", J::str(&stop_reason)),
        ("counts", counts),
        ("variants", J::Arr(results)),
    ]);
    fs::write(
        &variant_manifest,
        format!("{}\n", manifest.dumps_pretty(2, false, true)).as_bytes(),
    )
    .map_err(|e| format!("{e}"))?;
    println!(
        "sweep: freeze unchanged after run: {}",
        if unchanged { "True" } else { "False" }
    );
    let counts_text = manifest
        .get("counts")
        .cloned()
        .unwrap_or(J::Null)
        .dumps_default(true);
    println!("counts: {counts_text}");
    println!("stop: {stop_reason}");
    Ok(if capped_any { 1 } else { 0 })
}

#[allow(dead_code)]
fn _unused(data: &[u8]) -> String {
    sha256_bytes(data)
}
