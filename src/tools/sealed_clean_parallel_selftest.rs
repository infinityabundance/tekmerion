//! Native port of `tools/sealed_clean_parallel_selftest.py` (T11.131.6g).
//!
//! Live bounded-parallel/isolation selftest for the sealed-clean batch server.
//! **Not on the verdict path.**

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use crate::tools::gov_util;
use crate::tools::library_trust_guard::{self, GuardArgs};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sealed_clean_batch as batch;
use crate::tools::sealed_clean_capture::{self as scc, Rec, StartServerOptions};
use crate::tools::sealed_clean_fork_selftest as fst;
use crate::tools::sha256;
use crate::tools::worker_cgroup;

pub const DEFAULT_IMAGE_DIR: &str = ".bench/sealed-clean/arm/image";

pub fn max_overlap(intervals: &[(f64, f64)]) -> i64 {
    let mut events: Vec<(f64, i64)> = Vec::new();
    for (start, end) in intervals {
        events.push((*start, 1));
        events.push((*end, -1));
    }
    events.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then((-a.1).cmp(&(-b.1)))
    });
    let mut cur = 0i64;
    let mut best = 0i64;
    for (_, delta) in events {
        cur += delta;
        best = best.max(cur);
    }
    best
}

fn jstr(value: &J, key: &str) -> String {
    value
        .get(key)
        .map(|v| match v {
            J::Null => String::new(),
            other => other.py_str(),
        })
        .unwrap_or_default()
}

fn jget(value: &J, key: &str) -> J {
    value.get(key).cloned().unwrap_or(J::Null)
}

fn parse_iso(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            out.insert(k.to_string(), v.to_string());
        }
    }
    out
}

fn read_sidecar(desc: &BTreeMap<String, String>) -> (String, String) {
    let out = Path::new(desc.get("out").map(|s| s.as_str()).unwrap_or(""));
    let iso = Path::new(desc.get("isolation").map(|s| s.as_str()).unwrap_or(""));
    (
        fs::read_to_string(out).unwrap_or_default(),
        fs::read_to_string(iso).unwrap_or_default(),
    )
}

fn raw_request(socket_path: &Path, fields: &[(String, String)], timeout_s: i64) -> String {
    let Ok(payload) = scc::encode_request_fields(fields) else {
        return String::new();
    };
    let Ok(mut stream) = UnixStream::connect(socket_path) else {
        return String::new();
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(timeout_s.max(1) as u64)));
    let _ = stream.write_all(&payload);
    let mut buf = Vec::new();
    let mut chunk = [0u8; 65536];
    loop {
        use std::io::Read;
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).trim().to_string()
}

fn make_descriptors(
    work_root: &Path,
    job_defs: &[(&str, &str)],
    plugins: &BTreeMap<String, (PathBuf, String)>,
    arch: &str,
) -> Vec<BTreeMap<String, String>> {
    let _ = fst::fresh_dir(work_root, 0o700);
    let mut descs = Vec::new();
    for (job_id, plugin_name) in job_defs {
        let (plugin, plugin_sha) = plugins.get(*plugin_name).cloned().unwrap();
        let job_dir = work_root.join(job_id);
        let _ = fst::fresh_dir(&job_dir, 0o700);
        let child_work = job_dir.join("child_work");
        let _ = fst::fresh_dir(&child_work, 0o700);
        let mut d = BTreeMap::new();
        d.insert("id".to_string(), job_id.to_string());
        d.insert("arch".to_string(), arch.to_string());
        d.insert("plugin".to_string(), plugin.to_string_lossy().to_string());
        d.insert("plugin_sha256".to_string(), plugin_sha);
        d.insert(
            "out".to_string(),
            job_dir
                .join("verdict.transcript")
                .to_string_lossy()
                .to_string(),
        );
        d.insert(
            "isolation".to_string(),
            job_dir.join("isolation.txt").to_string_lossy().to_string(),
        );
        d.insert(
            "workdir".to_string(),
            child_work.to_string_lossy().to_string(),
        );
        d.insert("cleanup".to_string(), "1".to_string());
        descs.push(d);
    }
    descs
}

fn desc_fields(desc: &BTreeMap<String, String>) -> Vec<(String, String)> {
    desc.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn tail_lines(text: &str, count: usize) -> Vec<J> {
    let lines: Vec<&str> = text.trim().lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..]
        .iter()
        .map(|l| J::str((*l).to_string()))
        .collect()
}

fn tail_chars(text: &str, count: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= count {
        text.to_string()
    } else {
        chars[chars.len() - count..].iter().collect()
    }
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = scc::repo_root();
    let mut image_dir = root.join(DEFAULT_IMAGE_DIR);
    let mut workdir = root.join(".bench/t1111164/parallel_selftest");
    let mut cap = "16G".to_string();
    let mut timeout: i64 = 300;
    let mut workers: i64 = 0;
    let mut memory_budget_gb: i64 = 16;
    let mut per_worker_memory_gb: i64 = scc::DEFAULT_PER_WORKER_MEMORY_GB;
    let mut heavy_cap_gb: i64 = 16;
    let mut available_cores: i64 = 0;
    let mut i = 0usize;
    while i < argv.len() {
        let key = argv[i].as_str();
        let mut take = || -> Option<String> {
            if i + 1 >= argv.len() {
                return None;
            }
            let v = argv[i + 1].clone();
            i += 2;
            Some(v)
        };
        match key {
            "--image-dir" => image_dir = PathBuf::from(take().unwrap_or_default()),
            "--workdir" => workdir = PathBuf::from(take().unwrap_or_default()),
            "--cap" => cap = take().unwrap_or_default(),
            "--timeout" => timeout = take().and_then(|v| v.parse().ok()).unwrap_or(300),
            "--workers" => workers = take().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--memory-budget-gb" => {
                memory_budget_gb = take().and_then(|v| v.parse().ok()).unwrap_or(16)
            }
            "--per-worker-memory-gb" => {
                per_worker_memory_gb = take()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(scc::DEFAULT_PER_WORKER_MEMORY_GB)
            }
            "--heavy-cap-gb" => heavy_cap_gb = take().and_then(|v| v.parse().ok()).unwrap_or(16),
            "--available-cores" => {
                available_cores = take().and_then(|v| v.parse().ok()).unwrap_or(0)
            }
            "-h" | "--help" => return 0,
            other => {
                eprintln!("sealed_clean_parallel_selftest: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let image_dir = scc::resolve_path(&image_dir);
    let work = scc::resolve_path(&workdir);
    if work.exists() {
        let _ = fs::remove_dir_all(&work);
    }
    if let Err(e) = fs::create_dir_all(&work) {
        eprintln!("sealed_clean_parallel_selftest: {e}");
        return 1;
    }
    let server_bin = image_dir
        .parent()
        .unwrap_or(Path::new("/"))
        .join("bin/sealed_clean_server.exe");
    if !server_bin.is_file() {
        eprintln!(
            "parallel selftest: missing server binary {}",
            server_bin.display()
        );
        return 1;
    }
    let image_manifest = match fs::read_to_string(image_dir.join("manifest.json"))
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        Some(doc) => doc,
        None => {
            eprintln!("parallel selftest: cannot read image manifest");
            return 1;
        }
    };
    let available_gb = match scc::available_memory_gb() {
        Ok(v) => v,
        Err(message) => {
            eprintln!("parallel selftest: refused: {message}");
            return 1;
        }
    };
    let cores = if available_cores > 0 {
        available_cores
    } else {
        scc::available_cores()
    };
    let worker_plan = match scc::compute_worker_plan_with_cores(
        available_gb,
        cores,
        workers,
        memory_budget_gb,
        per_worker_memory_gb,
        heavy_cap_gb,
        64,
    ) {
        Ok(plan) => plan,
        Err(message) => {
            eprintln!("parallel selftest: refused: {message}");
            return 1;
        }
    };
    let max_workers = worker_plan
        .get("max_workers")
        .and_then(J::as_i64)
        .unwrap_or(1);
    let memory_budget_mb = worker_plan
        .get("memory_budget_mb")
        .and_then(J::as_i64)
        .unwrap_or(0);
    let per_worker_memory_mb = worker_plan
        .get("per_worker_memory_mb")
        .and_then(J::as_i64)
        .unwrap_or(0);
    let per_worker_bytes = per_worker_memory_mb * 1024 * 1024;
    let alloc_target = per_worker_bytes + 512 * 1024 * 1024;
    if alloc_target > 6 * 1024 * 1024 * 1024 {
        eprintln!("parallel selftest: per-worker allocation probe would be too large");
        return 1;
    }
    let mut checks: Vec<J> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    let mut check =
        |name: &str, ok: bool, detail: J, checks: &mut Vec<J>, failures: &mut Vec<String>| {
            checks.push(J::obj([
                ("name", J::str(name.to_string())),
                ("ok", J::Bool(ok)),
                ("detail", detail.clone()),
            ]));
            if !ok {
                failures.push(name.to_string());
            }
            println!(
                "SELFTEST_CHECK name={name} ok={} {}",
                if ok { "yes" } else { "no" },
                detail.dumps_default(true)
            );
        };

    let object_abs = scc::resolve_path(&root.join(".bench/s2n-bignum/arm/generic/bignum_add.o"));
    let decode_src = format!(
        "open Hol_lib;;\nopen Hol_loader;;\nopen X25_prelude_arm;;\nopen X25_defs;;\nlet () =\n  let mc = define_from_elf \"selftest_decode_mc\" {} in\n  let th0 = ARM_MK_EXEC_RULE mc in\n  ignore th0;\n  Printf.printf \"PLUGIN_DECODE_OK constants=%d axioms=%d definitions=%d\\n%!\"\n    (List.length (constants ())) (List.length (axioms ()))\n    (List.length (definitions ()))\n",
        scc::ocaml_string(&object_abs.to_string_lossy())
    );
    let mutate_src = "open Hol_lib;;\nlet () =\n  let _ = new_definition `sealed_clean_child_probe = 42` in\n  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n  Sealed_clean_meta.sentinel := 12345;\n  Printf.printf \"PLUGIN_MUTATE present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n".to_string();
    let clean_src = "open Hol_lib;;\nlet () =\n  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n  Printf.printf \"PLUGIN_CLEAN present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n".to_string();
    let scratch_write_src = "let () =\n  let oc = open_out \"task_secret.txt\" in\n  output_string oc \"worker-secret\"; close_out oc;\n  let files = Sys.readdir \".\" |> Array.to_list |> List.sort compare in\n  Printf.printf \"PLUGIN_SCRATCH_WRITE files=%s\\n%!\" (String.concat \",\" files)\n".to_string();
    let scratch_probe_src = "let () =\n  let files = Sys.readdir \".\" |> Array.to_list |> List.sort compare in\n  Printf.printf \"PLUGIN_SCRATCH_PROBE empty=%b files=%s\\n%!\"\n    (files = []) (String.concat \",\" files)\n".to_string();
    let alloc_probe_src = format!(
        "let () =\n  try\n    let chunk = 16 * 1024 * 1024 in\n    let total = ref 0 in\n    let keep = ref [] in\n    let rec loop () =\n      if !total < {alloc_target} then begin\n        let b = Bytes.create chunk in\n        Bytes.fill b 0 chunk 'x';\n        keep := b :: !keep;\n        total := !total + chunk;\n        loop ()\n      end\n    in\n    loop ();\n    Printf.printf \"PLUGIN_ALLOC_SUCCEEDED len=%d\\n%!\" !total\n  with exn ->\n    Printf.printf \"PLUGIN_ALLOC_BLOCKED exn=%s\\n%!\" (Printexc.to_string exn)\n"
    );
    let bad_token_src =
        "let () = Printf.printf \"PLUGIN_BAD %s\\n%!\" \"Marshal.from_string\"\n".to_string();
    let trivial_src = "let () = Printf.printf \"PLUGIN_TRIVIAL_OK\\n%!\"\n".to_string();
    let plugin_sources = [
        ("decode", decode_src),
        ("mutate", mutate_src),
        ("clean", clean_src),
        ("scratch_write", scratch_write_src),
        ("scratch_probe", scratch_probe_src),
        ("alloc_probe", alloc_probe_src),
        ("bad_token", bad_token_src),
        ("trivial", trivial_src),
    ];
    let mut plugins: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
    for (name, source) in plugin_sources {
        match fst::compile_plugin(
            &image_dir,
            &work.join("plugins").join(name),
            name,
            &source,
            &cap,
            timeout,
        ) {
            Ok(pair) => {
                plugins.insert(name.to_string(), pair);
            }
            Err(message) => {
                eprintln!("{message}");
                return 1;
            }
        }
    }

    let cgroup_host = match worker_cgroup::probe_delegated_parent() {
        Ok(host) => host,
        Err(reason) => {
            eprintln!("parallel selftest: refused: {reason}");
            return 1;
        }
    };
    let socket_path = work.join("batch.sock");
    let server_log = work.join("server.log");
    let t0 = Instant::now();
    let started = scc::start_server(StartServerOptions {
        image_dir: &image_dir,
        server_bin: &server_bin,
        socket_path: &socket_path,
        log_path: &server_log,
        timeout_s: timeout,
        pass_fds: Vec::new(),
        env: None,
        max_workers: Some(max_workers),
        memory_budget_mb: Some(memory_budget_mb),
        per_worker_memory_mb: Some(per_worker_memory_mb),
    });
    let mut proc = match started {
        Ok(p) => p,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let parent_init_wall = t0.elapsed().as_secs_f64();
    let ready_fields = proc.ready_fields.clone();
    let server_pid = ready_fields
        .get("pid")
        .cloned()
        .unwrap_or_else(|| proc.pid.to_string());
    let log_text = fs::read_to_string(&server_log).unwrap_or_default();
    let ready_i64 = |key: &str| -> i64 {
        ready_fields
            .get(key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(-1)
    };
    let cgroup_root = ready_fields.get("cgroup_root").cloned().unwrap_or_default();
    let cgroup_check = J::obj([
        (
            "delegated_parent",
            J::str(
                cgroup_host
                    .delegated_parent
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ),
        ),
        ("server_cgroup_root", J::str(cgroup_root.clone())),
        (
            "blockers",
            J::Arr(cgroup_host.blockers.into_iter().map(J::str).collect()),
        ),
    ]);
    check(
        "cgroup_v2_host_preflight_and_server_root",
        !cgroup_root.is_empty()
            && Path::new(&cgroup_root).is_dir()
            && cgroup_check
                .get("delegated_parent")
                .and_then(J::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false),
        cgroup_check,
        &mut checks,
        &mut failures,
    );
    check(
        "server_ready_bounded_worker_config",
        log_text.contains("SEALED_CLEAN_SERVER_READY")
            && ready_i64("max_workers") == max_workers
            && ready_i64("memory_budget_mb") == memory_budget_mb
            && ready_i64("per_worker_memory_mb") == per_worker_memory_mb
            && !cgroup_root.is_empty(),
        J::obj([
            ("worker_plan", worker_plan.clone()),
            (
                "ready",
                J::obj(
                    ready_fields
                        .iter()
                        .map(|(k, v)| (k.clone(), J::str(v.clone())))
                        .collect::<Vec<_>>(),
                ),
            ),
            (
                "parent_init_wall_s",
                J::Float((parent_init_wall * 1e6).round() / 1e6),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let job_defs: Vec<(&str, &str)> = vec![
        ("j0-mutate", "mutate"),
        ("j1-clean", "clean"),
        ("j2-scratch-write", "scratch_write"),
        ("j3-scratch-probe", "scratch_probe"),
        ("j4-decode-a", "decode"),
        ("j5-decode-b", "decode"),
        ("j6-decode-c", "decode"),
        ("j7-decode-d", "decode"),
    ];

    let serial_descs = make_descriptors(&work.join("serial"), &job_defs, &plugins, "arm");
    let mut serial_records: Vec<J> = Vec::new();
    let mut serial_responses: Vec<J> = Vec::new();
    let t_serial0 = Instant::now();
    for (idx, desc) in serial_descs.iter().enumerate() {
        let resp = scc::send_request(&socket_path, &desc_fields(desc), timeout)
            .map(|r| r.to_j())
            .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]));
        let (transcript, isolation) = read_sidecar(desc);
        let rec = batch::deterministic_job_record(
            idx,
            desc.get("id").unwrap(),
            "plugin",
            &resp,
            &transcript,
            &isolation,
            desc.get("plugin_sha256").unwrap(),
            None,
        );
        serial_records.push(rec);
        serial_responses.push(resp);
    }
    let serial_wall = t_serial0.elapsed().as_secs_f64();
    let serial_digest = batch::deterministic_results_digest(&serial_records);
    let serial_sum: f64 = serial_responses
        .iter()
        .map(|r| jstr(r, "child_wall_s").parse::<f64>().unwrap_or(0.0))
        .sum();
    let transcript_for = |descs: &[BTreeMap<String, String>], job_id: &str| -> String {
        for d in descs {
            if d.get("id").map(|s| s.as_str()) == Some(job_id) {
                return fs::read_to_string(d.get("out").unwrap()).unwrap_or_default();
            }
        }
        String::new()
    };
    let serial_ok = serial_responses.iter().all(|r| {
        jstr(r, "_kind") == "RESULT" && jstr(r, "rc") == "0" && jstr(r, "parent_unchanged") == "yes"
    }) && transcript_for(&serial_descs, "j0-mutate")
        .contains("PLUGIN_MUTATE present=true sentinel=12345")
        && transcript_for(&serial_descs, "j1-clean")
            .contains("PLUGIN_CLEAN present=false sentinel=0")
        && transcript_for(&serial_descs, "j2-scratch-write")
            .contains("PLUGIN_SCRATCH_WRITE files=task_secret.txt")
        && transcript_for(&serial_descs, "j3-scratch-probe")
            .contains("PLUGIN_SCRATCH_PROBE empty=true files=");
    check(
        "serial_reference_checked",
        serial_ok,
        J::obj([
            ("serial_wall_s", J::Float((serial_wall * 1e6).round() / 1e6)),
            ("serial_digest", J::str(serial_digest.clone())),
            (
                "sum_child_wall_s",
                J::Float((serial_sum * 1e6).round() / 1e6),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let parallel_descs = make_descriptors(&work.join("parallel1"), &job_defs, &plugins, "arm");
    let t_par0 = Instant::now();
    let wire: Vec<Vec<(String, String)>> = parallel_descs.iter().map(desc_fields).collect();
    let batch_resp = scc::send_batch_request(&socket_path, "selftest-par1", &wire, timeout)
        .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]));
    let parallel_wall = t_par0.elapsed().as_secs_f64();
    let results: Vec<J> = batch_resp
        .get("results")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let end_rec = batch_resp
        .get("end")
        .cloned()
        .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
    let mut parallel_records: Vec<J> = Vec::new();
    let mut intervals: Vec<(f64, f64)> = Vec::new();
    let mut parallel_ok = batch_resp.get("_kind").and_then(J::as_str) == Some("BATCH")
        && results.len() == job_defs.len();
    if parallel_ok {
        for (idx, (desc, res)) in parallel_descs.iter().zip(results.iter()).enumerate() {
            if jstr(res, "batch_index") != idx.to_string()
                || jstr(res, "id") != desc.get("id").unwrap().as_str()
            {
                parallel_ok = false;
            }
            let (transcript, isolation) = read_sidecar(desc);
            parallel_records.push(batch::deterministic_job_record(
                idx,
                desc.get("id").unwrap(),
                "plugin",
                res,
                &transcript,
                &isolation,
                desc.get("plugin_sha256").unwrap(),
                None,
            ));
            let start = jstr(res, "child_start_epoch");
            let end = jstr(res, "child_end_epoch");
            if !start.is_empty() && !end.is_empty() {
                if let (Ok(s), Ok(e)) = (start.parse::<f64>(), end.parse::<f64>()) {
                    intervals.push((s, e));
                }
            }
        }
    }
    let parallel_digest = batch::deterministic_results_digest(&parallel_records);
    let overlap = max_overlap(&intervals);
    let max_active = end_rec
        .get("max_active")
        .and_then(|v| v.as_str())
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(-1);
    check(
        "parallel_batch_matches_serial_content_and_order",
        parallel_ok
            && parallel_digest == serial_digest
            && parallel_records
                .iter()
                .map(|r| jstr(r, "id"))
                .collect::<Vec<_>>()
                == parallel_descs
                    .iter()
                    .map(|d| d.get("id").unwrap().clone())
                    .collect::<Vec<_>>(),
        J::obj([
            ("serial_digest", J::str(serial_digest.clone())),
            ("parallel_digest", J::str(parallel_digest.clone())),
            (
                "parallel_wall_s",
                J::Float((parallel_wall * 1e6).round() / 1e6),
            ),
            ("serial_wall_s", J::Float((serial_wall * 1e6).round() / 1e6)),
            (
                "speedup_serial_over_parallel",
                if parallel_wall > 0.0 {
                    J::Float(((serial_wall / parallel_wall) * 1000.0).round() / 1000.0)
                } else {
                    J::Null
                },
            ),
        ]),
        &mut checks,
        &mut failures,
    );
    check(
        "parallel_batch_was_actually_concurrent_and_bounded",
        jstr(&end_rec, "_kind") == "BATCH_END"
            && (2..=max_workers).contains(&max_active)
            && (2..=max_workers).contains(&overlap),
        J::obj([
            ("max_workers", J::int(max_workers)),
            ("max_active", J::int(max_active)),
            ("interval_overlap", J::int(overlap)),
            ("end", end_rec.clone()),
            (
                "parallel_wall_s",
                J::Float((parallel_wall * 1e6).round() / 1e6),
            ),
        ]),
        &mut checks,
        &mut failures,
    );
    let all_unchanged = results
        .iter()
        .all(|r| jstr(r, "parent_unchanged") == "yes" && jstr(r, "scratch_purged") == "yes");
    let all_empty = parallel_descs.iter().all(|d| {
        let wd = Path::new(d.get("workdir").unwrap());
        !wd.join("task_secret.txt").exists()
            && fs::read_dir(wd)
                .map(|mut it| it.next().is_none())
                .unwrap_or(false)
    });
    let mut workdir_entries = Vec::new();
    for d in &parallel_descs {
        let wd = Path::new(d.get("workdir").unwrap());
        let mut entries: Vec<String> = fs::read_dir(wd)
            .map(|read| {
                read.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        entries.sort();
        workdir_entries.push((
            d.get("id").unwrap().clone(),
            J::Arr(entries.into_iter().map(J::str).collect()),
        ));
    }
    check(
        "parallel_results_parent_unchanged_and_scratch_purged",
        all_unchanged && all_empty,
        J::obj([
            ("job_count", J::int(results.len() as i64)),
            ("workdir_entries_after", J::obj(workdir_entries)),
        ]),
        &mut checks,
        &mut failures,
    );
    let mut iso_checks: Vec<J> = Vec::new();
    let mut child_pids: Vec<String> = Vec::new();
    for (idx, (desc, res)) in parallel_descs.iter().zip(results.iter()).enumerate() {
        let (_tr, iso_text) = read_sidecar(desc);
        let iso = parse_iso(&iso_text);
        let check_field = |key: &str| iso.get(key).map(|s| s.as_str()).unwrap_or("");
        let iso_ok = check_field("isolation_open_fds_after_close") == "0,1,2"
            && check_field("isolation_open_fds_at_work") == "0,1,2"
            && check_field("isolation_ppid") == server_pid
            && check_field("isolation_pid") != server_pid
            && iso.get("isolation_pgid") == iso.get("isolation_sid")
            && check_field("isolation_memory_limit_kind") == "cgroup-v2"
            && check_field("isolation_memory_max_bytes") == per_worker_bytes.to_string()
            && check_field("isolation_memory_swap_max_bytes") == "0"
            && check_field("isolation_cgroup").starts_with(&format!("{cgroup_root}/job-"))
            && check_field("isolation_job_id") == desc.get("id").unwrap()
            && check_field("isolation_batch_index") == idx.to_string()
            && check_field("isolation_sentinel_seen") == "0"
            && check_field("isolation_plugin_sha256") == desc.get("plugin_sha256").unwrap();
        iso_checks.push(J::obj([
            ("id", J::str(desc.get("id").unwrap().clone())),
            ("ok", J::Bool(iso_ok)),
            (
                "memory_max_bytes",
                J::str(check_field("isolation_memory_max_bytes").to_string()),
            ),
            (
                "memory_limit_kind",
                J::str(check_field("isolation_memory_limit_kind").to_string()),
            ),
            (
                "cgroup",
                J::str(check_field("isolation_cgroup").to_string()),
            ),
        ]));
        child_pids.push(jstr(res, "child_pid"));
    }
    let unique_pids: BTreeSet<String> = child_pids.iter().cloned().collect();
    let unique_cgroups: BTreeSet<String> = iso_checks
        .iter()
        .map(|c| {
            c.get("cgroup")
                .and_then(J::as_str)
                .unwrap_or("")
                .to_string()
        })
        .collect();
    check(
        "parallel_isolation_fds_group_cgroup_and_distinct_pids",
        iso_checks
            .iter()
            .all(|c| c.get("ok").and_then(J::as_bool) == Some(true))
            && unique_pids.len() == child_pids.len()
            && unique_cgroups.len() == iso_checks.len(),
        J::obj([
            ("isolations", J::Arr(iso_checks)),
            (
                "child_pids",
                J::Arr(child_pids.into_iter().map(J::str).collect()),
            ),
            ("server_pid", J::str(server_pid.clone())),
            ("expected_memory_max_bytes", J::int(per_worker_bytes)),
            ("expected_memory_limit_kind", J::str("cgroup-v2")),
            ("expected_memory_swap_max_bytes", J::int(0)),
        ]),
        &mut checks,
        &mut failures,
    );
    check(
        "no_cross_worker_definition_sentinel_or_scratch_leak",
        transcript_for(&parallel_descs, "j0-mutate")
            .contains("PLUGIN_MUTATE present=true sentinel=12345")
            && transcript_for(&parallel_descs, "j1-clean")
                .contains("PLUGIN_CLEAN present=false sentinel=0")
            && transcript_for(&parallel_descs, "j2-scratch-write")
                .contains("PLUGIN_SCRATCH_WRITE files=task_secret.txt")
            && transcript_for(&parallel_descs, "j3-scratch-probe")
                .contains("PLUGIN_SCRATCH_PROBE empty=true files="),
        J::obj([
            (
                "mutate",
                J::str(
                    transcript_for(&parallel_descs, "j0-mutate")
                        .trim()
                        .to_string(),
                ),
            ),
            (
                "clean",
                J::str(
                    transcript_for(&parallel_descs, "j1-clean")
                        .trim()
                        .to_string(),
                ),
            ),
            (
                "scratch_write",
                J::str(
                    transcript_for(&parallel_descs, "j2-scratch-write")
                        .trim()
                        .to_string(),
                ),
            ),
            (
                "scratch_probe",
                J::str(
                    transcript_for(&parallel_descs, "j3-scratch-probe")
                        .trim()
                        .to_string(),
                ),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let parallel2_descs = make_descriptors(&work.join("parallel2"), &job_defs, &plugins, "arm");
    let t_par2 = Instant::now();
    let wire2: Vec<Vec<(String, String)>> = parallel2_descs.iter().map(desc_fields).collect();
    let batch_resp2 = scc::send_batch_request(&socket_path, "selftest-par2", &wire2, timeout)
        .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]));
    let parallel2_wall = t_par2.elapsed().as_secs_f64();
    let results2: Vec<J> = batch_resp2
        .get("results")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let mut records2: Vec<J> = Vec::new();
    if batch_resp2.get("_kind").and_then(J::as_str) == Some("BATCH")
        && results2.len() == job_defs.len()
    {
        for (idx, (desc, res)) in parallel2_descs.iter().zip(results2.iter()).enumerate() {
            let (transcript, isolation) = read_sidecar(desc);
            records2.push(batch::deterministic_job_record(
                idx,
                desc.get("id").unwrap(),
                "plugin",
                res,
                &transcript,
                &isolation,
                desc.get("plugin_sha256").unwrap(),
                None,
            ));
        }
    }
    let digest2 = batch::deterministic_results_digest(&records2);
    check(
        "parallel_batch_repeat_digest_identical",
        batch_resp2.get("_kind").and_then(J::as_str) == Some("BATCH") && digest2 == parallel_digest,
        J::obj([
            ("parallel1_digest", J::str(parallel_digest.clone())),
            ("parallel2_digest", J::str(digest2.clone())),
            (
                "parallel2_wall_s",
                J::Float((parallel2_wall * 1e6).round() / 1e6),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let alloc_dir = make_descriptors(
        &work.join("alloc"),
        &[("alloc", "alloc_probe")],
        &plugins,
        "arm",
    );
    let alloc_resp = scc::send_request(&socket_path, &desc_fields(&alloc_dir[0]), timeout)
        .map(|r| r.to_j())
        .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]));
    let (alloc_tr, alloc_iso) = read_sidecar(&alloc_dir[0]);
    let alloc_iso_d = parse_iso(&alloc_iso);
    let alloc_rc = jstr(&alloc_resp, "rc");
    let alloc_oom_kill = jstr(&alloc_resp, "memory_oom_kill");
    let alloc_oom_killed =
        alloc_oom_kill != "0" && alloc_oom_kill != "unknown" && alloc_oom_kill != "";
    let alloc_blocked = (alloc_rc == "0" && alloc_tr.contains("PLUGIN_ALLOC_BLOCKED"))
        || ((matches!(alloc_rc.as_str(), "121" | "134" | "137" | "139") || alloc_oom_killed)
            && !alloc_tr.contains("PLUGIN_ALLOC_SUCCEEDED"));
    check(
        "per_worker_memory_cap_enforced_in_child",
        jstr(&alloc_resp, "_kind") == "RESULT"
            && alloc_blocked
            && !alloc_tr.contains("PLUGIN_ALLOC_SUCCEEDED")
            && alloc_iso_d
                .get("isolation_memory_limit_kind")
                .map(String::as_str)
                == Some("cgroup-v2")
            && alloc_iso_d
                .get("isolation_memory_max_bytes")
                .map(String::as_str)
                == Some(per_worker_bytes.to_string().as_str())
            && alloc_iso_d
                .get("isolation_memory_swap_max_bytes")
                .map(String::as_str)
                == Some("0"),
        J::obj([
            ("response", alloc_resp.clone()),
            ("transcript", J::str(alloc_tr.trim().to_string())),
            (
                "memory_limit_kind",
                J::str(
                    alloc_iso_d
                        .get("isolation_memory_limit_kind")
                        .cloned()
                        .unwrap_or_default(),
                ),
            ),
            (
                "memory_max_bytes",
                J::str(
                    alloc_iso_d
                        .get("isolation_memory_max_bytes")
                        .cloned()
                        .unwrap_or_default(),
                ),
            ),
            ("memory_swap_max_bytes", J::str("0")),
            ("memory_oom_kill", J::str(alloc_oom_kill)),
            (
                "memory_peak_bytes",
                J::str(jstr(&alloc_resp, "memory_peak_bytes")),
            ),
            ("alloc_target_bytes", J::int(alloc_target)),
        ]),
        &mut checks,
        &mut failures,
    );

    let heavy_mb = per_worker_memory_mb + 512;
    let heavy_dir = make_descriptors(
        &work.join("heavy"),
        &[("heavy", "trivial")],
        &plugins,
        "arm",
    );
    let mut heavy_desc = heavy_dir[0].clone();
    heavy_desc.insert("memory_mb".to_string(), heavy_mb.to_string());
    let heavy_resp = scc::send_request(&socket_path, &desc_fields(&heavy_desc), timeout)
        .map(|r| r.to_j())
        .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]));
    let (heavy_tr, heavy_iso) = read_sidecar(&heavy_desc);
    let heavy_iso_d = parse_iso(&heavy_iso);
    check(
        "heavy_job_requests_higher_per_job_cgroup_limit",
        jstr(&heavy_resp, "_kind") == "RESULT"
            && jstr(&heavy_resp, "rc") == "0"
            && heavy_tr.contains("PLUGIN_TRIVIAL_OK")
            && heavy_iso_d
                .get("isolation_memory_max_bytes")
                .map(String::as_str)
                == Some((heavy_mb * 1024 * 1024).to_string().as_str())
            && heavy_iso_d
                .get("isolation_memory_swap_max_bytes")
                .map(String::as_str)
                == Some("0"),
        J::obj([
            ("response", heavy_resp.clone()),
            ("transcript", J::str(heavy_tr.trim().to_string())),
            ("requested_memory_mb", J::int(heavy_mb)),
            (
                "memory_max_bytes",
                J::str(
                    heavy_iso_d
                        .get("isolation_memory_max_bytes")
                        .cloned()
                        .unwrap_or_default(),
                ),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let adversarial = |label: &str, descs: &[BTreeMap<String, String>]| -> J {
        let wire: Vec<Vec<(String, String)>> = descs.iter().map(desc_fields).collect();
        scc::send_batch_request(&socket_path, &format!("adv-{label}"), &wire, timeout)
            .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]))
    };
    let mut fresh = make_descriptors(
        &work.join("adv_bad_sha"),
        &[("ok", "trivial"), ("bad", "trivial")],
        &plugins,
        "arm",
    );
    fresh[1].insert("plugin_sha256".to_string(), "0".repeat(64));
    let r_bad_sha = adversarial("badsha", &fresh);
    check(
        "batch_refuses_wrong_sha_before_spawn",
        jstr(&r_bad_sha, "_kind") == "REFUSED"
            && jstr(&r_bad_sha, "reason").starts_with("job-1:plugin-sha256-mismatch")
            && !Path::new(fresh[0].get("out").unwrap()).exists()
            && !Path::new(fresh[1].get("out").unwrap()).exists(),
        J::obj([("response", r_bad_sha.clone())]),
        &mut checks,
        &mut failures,
    );
    let fresh = make_descriptors(
        &work.join("adv_bad_token"),
        &[("bad", "bad_token")],
        &plugins,
        "arm",
    );
    let r_bad_tok = adversarial("badtok", &fresh);
    check(
        "batch_refuses_prohibited_plugin_token",
        jstr(&r_bad_tok, "_kind") == "REFUSED"
            && jstr(&r_bad_tok, "reason").starts_with("job-0:prohibited-plugin-token:"),
        J::obj([("response", r_bad_tok.clone())]),
        &mut checks,
        &mut failures,
    );
    let mut fresh = make_descriptors(
        &work.join("adv_wrong_arch"),
        &[("wrongarch", "trivial")],
        &plugins,
        "arm",
    );
    fresh[0].insert("arch".to_string(), "x86".to_string());
    let r_wrong_arch = adversarial("wrongarch", &fresh);
    check(
        "batch_refuses_wrong_arch",
        jstr(&r_wrong_arch, "_kind") == "REFUSED"
            && jstr(&r_wrong_arch, "reason") == "job-0:arch-mismatch",
        J::obj([("response", r_wrong_arch.clone())]),
        &mut checks,
        &mut failures,
    );
    let mut fresh = make_descriptors(
        &work.join("adv_dup_id"),
        &[("same", "trivial"), ("x", "trivial")],
        &plugins,
        "arm",
    );
    let first_id = fresh[0].get("id").unwrap().clone();
    fresh[1].insert("id".to_string(), first_id);
    let r_dup = adversarial("dupid", &fresh);
    check(
        "batch_refuses_duplicate_id",
        jstr(&r_dup, "_kind") == "REFUSED"
            && jstr(&r_dup, "reason").starts_with("batch-duplicate-id:"),
        J::obj([("response", r_dup.clone())]),
        &mut checks,
        &mut failures,
    );
    let mut fresh = make_descriptors(
        &work.join("adv_overlap"),
        &[("a", "trivial"), ("b", "trivial")],
        &plugins,
        "arm",
    );
    let first_out = fresh[0].get("out").unwrap().clone();
    fresh[1].insert("out".to_string(), first_out);
    let r_overlap = adversarial("overlap", &fresh);
    check(
        "batch_refuses_path_overlap",
        jstr(&r_overlap, "_kind") == "REFUSED"
            && jstr(&r_overlap, "reason") == "batch-path-overlap",
        J::obj([("response", r_overlap.clone())]),
        &mut checks,
        &mut failures,
    );
    let raw_text = raw_request(
        &socket_path,
        &[
            ("batch".to_string(), "1".to_string()),
            ("batch_id".to_string(), "badcount".to_string()),
            ("job_count".to_string(), "0".to_string()),
        ],
        timeout,
    );
    check(
        "batch_refuses_bad_job_count",
        raw_text.contains("REFUSED reason=job-count-out-of-range"),
        J::obj([("reply", J::str(raw_text.trim().to_string()))]),
        &mut checks,
        &mut failures,
    );
    let fresh = make_descriptors(
        &work.join("adv_missing_job"),
        &[("only", "trivial")],
        &plugins,
        "arm",
    );
    let mut raw_fields: Vec<(String, String)> = vec![
        ("batch".to_string(), "1".to_string()),
        ("batch_id".to_string(), "missingjob".to_string()),
        ("job_count".to_string(), "2".to_string()),
    ];
    for (k, v) in fresh[0].iter() {
        raw_fields.push((format!("job.0.{k}"), v.clone()));
    }
    let raw_text2 = raw_request(&socket_path, &raw_fields, timeout);
    check(
        "batch_refuses_missing_job_index",
        raw_text2.contains("REFUSED reason=job-1:missing-key:"),
        J::obj([("reply", J::str(raw_text2.trim().to_string()))]),
        &mut checks,
        &mut failures,
    );
    let clean_dir = make_descriptors(
        &work.join("post_adv_clean"),
        &[("clean-after", "clean")],
        &plugins,
        "arm",
    );
    let clean_resp = scc::send_request(&socket_path, &desc_fields(&clean_dir[0]), timeout)
        .map(|r| r.to_j())
        .unwrap_or_else(|e| J::obj([("_kind", J::str("ERROR")), ("raw", J::str(e))]));
    let (clean_tr, _) = read_sidecar(&clean_dir[0]);
    check(
        "parent_clean_after_adversarial_refusals",
        jstr(&clean_resp, "_kind") == "RESULT"
            && jstr(&clean_resp, "rc") == "0"
            && jstr(&clean_resp, "parent_unchanged") == "yes"
            && clean_tr.contains("PLUGIN_CLEAN present=false sentinel=0"),
        J::obj([
            ("response", clean_resp.clone()),
            ("transcript", J::str(clean_tr.trim().to_string())),
        ]),
        &mut checks,
        &mut failures,
    );

    let mut cli_jobs: Vec<J> = Vec::new();
    let (plugin, plugin_sha) = plugins.get("decode").cloned().unwrap();
    for i in 0..2 {
        cli_jobs.push(J::obj([
            ("id", J::str(format!("cli-decode-{i}"))),
            ("arch", J::str("arm")),
            ("plugin", J::str(plugin.to_string_lossy().to_string())),
            ("plugin_sha256", J::str(plugin_sha.clone())),
        ]));
    }
    let cli_spec = work.join("cli_spec.json");
    let spec_doc = J::obj([
        ("batch_id", J::str("cli-demo")),
        ("arch", J::str("arm")),
        ("jobs", J::Arr(cli_jobs)),
    ]);
    let _ = fs::write(
        &cli_spec,
        format!("{}\n", spec_doc.dumps_pretty(2, true, true)),
    );
    let cli_work = work.join("cli_batch");
    let cli_bin = scc::sibling_tool("sealed_clean_batch").unwrap_or_default();
    let cli = if cli_bin.is_file() {
        Command::new(&cli_bin)
            .args([
                "--spec".as_ref(),
                cli_spec.as_os_str(),
                "--image-dir".as_ref(),
                image_dir.as_os_str(),
                "--server-socket".as_ref(),
                socket_path.as_os_str(),
                "--server-log".as_ref(),
                server_log.as_os_str(),
                "--workdir".as_ref(),
                cli_work.as_os_str(),
                "--batch-id".as_ref(),
                "cli-demo".as_ref(),
                "--timeout".as_ref(),
                timeout.to_string().as_ref(),
            ])
            .output()
    } else {
        Err(std::io::Error::other("missing sealed_clean_batch binary"))
    };
    let (cli_rc, cli_out, cli_err) = match cli {
        Ok(o) => (
            o.status.code().unwrap_or(1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(e) => (1, String::new(), format!("{e}")),
    };
    let cli_manifest_path = cli_work.join("batch-manifest.deterministic.json");
    let cli_manifest = fs::read_to_string(&cli_manifest_path)
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
        .unwrap_or_else(|| J::obj(Vec::<(String, J)>::new()));
    let cli_jobs_manifest = cli_manifest
        .get("jobs")
        .and_then(J::as_arr)
        .map(|a| a.to_vec())
        .unwrap_or_default();
    let cli_ids: Vec<String> = cli_jobs_manifest.iter().map(|j| jstr(j, "id")).collect();
    let cli_indices: Vec<i64> = cli_jobs_manifest
        .iter()
        .map(|j| j.get("index").and_then(J::as_i64).unwrap_or(-1))
        .collect();
    let cli_digest_expected = batch::deterministic_results_digest(&cli_jobs_manifest);
    check(
        "batch_cli_prebuilt_decode_manifest_ordered",
        cli_rc == 0
            && jstr(&cli_manifest, "protocol") == batch::BATCH_PROTOCOL
            && cli_ids == vec!["cli-decode-0", "cli-decode-1"]
            && cli_indices == vec![0, 1]
            && jstr(&cli_manifest, "deterministic_results_digest") == cli_digest_expected,
        J::obj([
            ("rc", J::int(cli_rc as i64)),
            ("stdout_tail", J::Arr(tail_lines(&cli_out, 3))),
            ("stderr_tail", J::Arr(tail_lines(&cli_err, 3))),
            (
                "manifest_digest",
                jget(&cli_manifest, "deterministic_results_digest"),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let meta_path = image_dir
        .parent()
        .unwrap_or(Path::new("/"))
        .join("build/sealed_clean_meta.ml");
    let image_tool = scc::sibling_tool("sealed_clean_image").unwrap_or_default();
    let audit = if image_tool.is_file() {
        let mut cmd = Command::new(&image_tool);
        cmd.arg("audit").arg("--image").arg(&image_dir);
        if meta_path.is_file() {
            cmd.arg("--meta").arg(&meta_path);
        }
        cmd.output()
    } else {
        Err(std::io::Error::other("missing"))
    };
    let (audit_rc, audit_out, audit_err) = match audit {
        Ok(o) => (
            o.status.code().unwrap_or(1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(e) => (1, String::new(), format!("{e}")),
    };
    check(
        "image_audit_clean_with_batch_server",
        audit_rc == 0 && audit_out.contains("SEALED_CLEAN_IMAGE_AUDIT_OK"),
        J::obj([
            ("stdout", J::str(audit_out.trim().to_string())),
            ("stderr_tail", J::Arr(tail_lines(&audit_err, 2))),
        ]),
        &mut checks,
        &mut failures,
    );
    let capture_bin = scc::sibling_tool("sealed_clean_capture").unwrap_or_default();
    let driver_args = vec![
        "--task".to_string(),
        "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
        "--arch".to_string(),
        "arm".to_string(),
        "--statement".to_string(),
        root.join("research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt")
            .to_string_lossy()
            .to_string(),
        "--object".to_string(),
        root.join(".bench/s2n-bignum/arm/generic/bignum_add.o")
            .to_string_lossy()
            .to_string(),
        "--answer".to_string(),
        root.join(
            "research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer",
        )
        .to_string_lossy()
        .to_string(),
        "--image-dir".to_string(),
        image_dir.to_string_lossy().to_string(),
        "--workdir".to_string(),
        work.join("capture_refusal").to_string_lossy().to_string(),
        "--cap".to_string(),
        cap.clone(),
        "--timeout".to_string(),
        timeout.to_string(),
    ];
    let (d_extra_rc, d_extra_err) = if capture_bin.is_file() {
        match Command::new(&capture_bin)
            .args(&driver_args)
            .args(["--extra-module", "mont_help"])
            .output()
        {
            Ok(o) => (
                o.status.code().unwrap_or(1),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            ),
            Err(e) => (1, format!("{e}")),
        }
    } else {
        (1, "missing capture binary".to_string())
    };
    check(
        "capture_driver_still_refuses_mont_help",
        d_extra_rc == 3 && d_extra_err.contains("not in the sealed-clean allowlist"),
        J::obj([
            ("rc", J::int(d_extra_rc as i64)),
            ("stderr_tail", J::Arr(tail_lines(&d_extra_err, 2))),
        ]),
        &mut checks,
        &mut failures,
    );
    let preloaded = work.join("preloaded_fixture");
    let _ = fs::create_dir_all(&preloaded);
    if let Ok(data) = fs::read(image_dir.join("lib/x25_prelude_arm.ml")) {
        let _ = fs::write(preloaded.join("x25_prelude_arm.ml"), data);
    }
    let _ = fs::write(preloaded.join("x25_prelude_arm.cmx"), b"");
    let _ = fs::write(preloaded.join("x25_defs.cmx"), b"");
    let _ = fs::write(
        preloaded.join("TEKMERION_PRELOADED_IMAGE_MARKER"),
        "format=tekmerion-preloaded-image-marker/v1\nmarker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\nkernel_replay=no\n",
    );
    let _ = fs::write(
        preloaded.join("mont_help.ml"),
        "let tekmerion_preloaded_image_marker = \"TEKMERION_PRELOADED_IMAGE_MARKER_V1\";;\nlet entries = Marshal.from_string \"x\" 0;;\n",
    );
    let _ = fs::write(preloaded.join("mont_help.cmx"), b"");
    let _ = fs::write(preloaded.join("mont_help.cmi"), b"");
    let guard_bin = scc::sibling_tool("library_trust_guard").unwrap_or_default();
    let (g_pre_rc, g_pre_err) = if guard_bin.is_file() {
        match Command::new(&guard_bin)
            .args([
                "--task",
                "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT",
                "--arch",
                "arm",
                "--object",
                root.join("research/dev-corpus/mont/bignum_montmul_dev_n4.o")
                    .to_string_lossy()
                    .as_ref(),
                "--statement",
                root.join("research/dev-corpus/mont/query_montmul_n4.txt")
                    .to_string_lossy()
                    .as_ref(),
                "--manifest",
                root.join("research/dev-corpus/mont/sealed-manifest.json")
                    .to_string_lossy()
                    .as_ref(),
                "--extra-module",
                "mont_help",
                "--library-dir",
                preloaded.to_string_lossy().as_ref(),
            ])
            .output()
        {
            Ok(o) => (
                o.status.code().unwrap_or(1),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            ),
            Err(e) => (1, format!("{e}")),
        }
    } else {
        let parsed = GuardArgs {
            task: "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT".to_string(),
            arch: "arm".to_string(),
            library_dir: preloaded.clone(),
            object: root
                .join("research/dev-corpus/mont/bignum_montmul_dev_n4.o")
                .to_string_lossy()
                .to_string(),
            statement: root
                .join("research/dev-corpus/mont/query_montmul_n4.txt")
                .to_string_lossy()
                .to_string(),
            manifest: root
                .join("research/dev-corpus/mont/sealed-manifest.json")
                .to_string_lossy()
                .to_string(),
            extra_modules: vec!["mont_help".to_string()],
            allow_preloaded_image_dev_corpus: false,
            repo_root: root.clone(),
        };
        let (code, _out, err) = library_trust_guard::evaluate_guard(&parsed);
        (code, err)
    };
    check(
        "trust_guard_still_refuses_preloaded_mont_help_library",
        g_pre_rc == 3 && g_pre_err.contains("preloaded-image-forbidden"),
        J::obj([
            ("rc", J::int(g_pre_rc as i64)),
            ("stderr_tail", J::Arr(tail_lines(&g_pre_err, 1))),
        ]),
        &mut checks,
        &mut failures,
    );
    let proof_log = root.join("research/axis-a/proof-consultations.jsonl");
    let proof_lines = fs::read_to_string(&proof_log)
        .map(|t| t.lines().count())
        .unwrap_or(0);
    check(
        "proof_exposure_log_zero",
        proof_log.is_file() && proof_lines == 0,
        J::obj([
            ("path", J::str(proof_log.to_string_lossy().to_string())),
            ("lines", J::int(proof_lines as i64)),
        ]),
        &mut checks,
        &mut failures,
    );

    proc.terminate();
    let server_log_text = fs::read_to_string(&server_log).unwrap_or_default();
    let parent_lines = server_log_text.matches("SEALED_CLEAN_PARENT").count();
    let parent_yes_count = server_log_text.matches("parent_unchanged=yes").count();
    let progress_lines = server_log_text
        .matches("SEALED_CLEAN_BATCH_PROGRESS")
        .count();
    check(
        "warm_server_log_all_parent_unchanged",
        parent_lines >= job_defs.len() * 2 + 4
            && parent_yes_count == parent_lines
            && progress_lines > 0,
        J::obj([
            ("parent_lines", J::int(parent_lines as i64)),
            ("parent_unchanged_yes", J::int(parent_yes_count as i64)),
            ("progress_lines", J::int(progress_lines as i64)),
        ]),
        &mut checks,
        &mut failures,
    );

    let manifest_sha = image_manifest
        .get("manifest_sha256")
        .and_then(J::as_str)
        .map(|s| s.to_string())
        .unwrap_or_else(|| sha256::hex_file(&image_dir.join("manifest.json")).unwrap_or_default());
    let report = J::obj([
        (
            "protocol",
            J::str("tekmerion-sealed-clean-parallel-selftest/v1"),
        ),
        ("image_dir", J::str(image_dir.to_string_lossy().to_string())),
        (
            "freeze_digest",
            image_manifest
                .get("freeze_digest")
                .cloned()
                .unwrap_or(J::Null),
        ),
        ("manifest_sha256", J::str(manifest_sha)),
        ("worker_plan", worker_plan),
        (
            "parent_init_wall_s",
            J::Float((parent_init_wall * 1e6).round() / 1e6),
        ),
        ("serial_wall_s", J::Float((serial_wall * 1e6).round() / 1e6)),
        (
            "parallel_wall_s",
            J::Float((parallel_wall * 1e6).round() / 1e6),
        ),
        (
            "parallel2_wall_s",
            J::Float((parallel2_wall * 1e6).round() / 1e6),
        ),
        ("serial_digest", J::str(serial_digest)),
        ("parallel_digest", J::str(parallel_digest)),
        ("parallel2_digest", J::str(digest2)),
        ("checks", J::Arr(checks.clone())),
        (
            "failures",
            J::Arr(failures.iter().cloned().map(J::str).collect()),
        ),
        ("ok", J::Bool(failures.is_empty())),
    ]);
    let report_path = work.join("report.json");
    let _ = fs::write(
        &report_path,
        format!("{}\n", report.dumps_pretty(2, true, true)),
    );
    println!(
        "sealed_clean_parallel_selftest: checks={} failures={} report={}",
        checks.len(),
        failures.len(),
        report_path.display()
    );
    if !failures.is_empty() {
        eprintln!(
            "sealed_clean_parallel_selftest: FAIL {}",
            failures.join(",")
        );
        return 1;
    }
    println!("SEALED_CLEAN_PARALLEL_SELFTEST_OK");
    0
}

#[allow(dead_code)]
fn _unused() {
    let _ = gov_util::py_repr("");
    let _ = Rec::new("x");
    let _ = tail_chars("", 0);
}
