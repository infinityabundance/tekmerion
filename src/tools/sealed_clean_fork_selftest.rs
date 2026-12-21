//! Native port of `tools/sealed_clean_fork_selftest.py` (T11.131.6g).
//!
//! Live isolation/adversarial selftest for the sealed-clean fork server.
//! **Not on the verdict path.**

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::tools::gov_util;
use crate::tools::library_trust_guard::{self, GuardArgs};
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sealed_clean_capture::{self as scc, StartServerOptions};
use crate::tools::sealed_clean_image;
use crate::tools::sha256;

pub const DEFAULT_IMAGE_DIR: &str = ".bench/sealed-clean/arm/image";

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256::hex_file(path)
}

pub fn fresh_dir(path: &Path, mode: u32) -> Result<(), String> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub fn copy_dir_recursive(source: &Path, target: &Path) -> Result<(), String> {
    fs::create_dir_all(target).map_err(|e| format!("{}: {e}", target.display()))?;
    let read = fs::read_dir(source).map_err(|e| format!("{}: {e}", source.display()))?;
    for entry in read.flatten() {
        let path = entry.path();
        let dest = target.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &dest)?;
        } else {
            fs::copy(&path, &dest).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

pub fn compile_plugin(
    image_dir: &Path,
    build_dir: &Path,
    name: &str,
    source: &str,
    cap: &str,
    timeout: i64,
) -> Result<(PathBuf, String), String> {
    if build_dir.exists() {
        fs::remove_dir_all(build_dir).map_err(|e| format!("{}: {e}", build_dir.display()))?;
    }
    fs::create_dir_all(build_dir).map_err(|e| format!("{}: {e}", build_dir.display()))?;
    fs::write(build_dir.join(format!("{name}.ml")), source).map_err(|e| format!("{e}"))?;
    let h = scc::h_default();
    let b = h.join("_opam/bin");
    let lib = image_dir.join("lib");
    let parent_build = image_dir.parent().unwrap_or(Path::new("/")).join("build");
    let pp = format!(
        "camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"{}\" pa_j.cmo",
        h.display()
    );
    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("PATH".to_string(), format!("{}:/usr/bin:/bin", b.display()));
    env.insert(
        "CAML_LD_LIBRARY_PATH".to_string(),
        h.join("_opam/lib/stublibs").to_string_lossy().to_string(),
    );
    env.insert(
        "LD_LIBRARY_PATH".to_string(),
        format!(
            "{}:/usr/lib/x86_64-linux-gnu",
            h.join("_opam/lib/stublibs").display()
        ),
    );
    env.insert(
        "OCAMLPATH".to_string(),
        h.join("_opam/lib").to_string_lossy().to_string(),
    );
    env.insert("HOLLIGHT_DIR".to_string(), h.to_string_lossy().to_string());
    let mut logs = Vec::new();
    let cap_sh = scc::tools_dir().join("cap.sh");
    let steps: Vec<(&str, Vec<String>)> = vec![
        (
            "compile",
            vec![
                b.join("ocamlopt.byte").to_string_lossy().to_string(),
                "-pp".to_string(),
                pp,
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                parent_build.to_string_lossy().to_string(),
                "-I".to_string(),
                "+unix".to_string(),
                "-c".to_string(),
                format!("{name}.ml"),
                "-w".to_string(),
                "-a".to_string(),
            ],
        ),
        (
            "link",
            vec![
                b.join("ocamlopt").to_string_lossy().to_string(),
                "-shared".to_string(),
                "-I".to_string(),
                h.to_string_lossy().to_string(),
                "-I".to_string(),
                lib.to_string_lossy().to_string(),
                "-I".to_string(),
                parent_build.to_string_lossy().to_string(),
                "-I".to_string(),
                "+unix".to_string(),
                format!("{name}.cmx"),
                "-o".to_string(),
                format!("{name}.cmxs"),
            ],
        ),
    ];
    for (label, argv) in steps {
        let mut cmd = Command::new(&cap_sh);
        cmd.arg("--timeout")
            .arg(timeout.to_string())
            .arg(cap)
            .arg("--")
            .args(&argv)
            .current_dir(build_dir)
            .env_clear()
            .envs(&env);
        let output = cmd
            .output()
            .map_err(|e| format!("compile {name} failed: {e}"))?;
        let rc = output.status.code().unwrap_or(1);
        let out = String::from_utf8_lossy(&output.stdout);
        let err = String::from_utf8_lossy(&output.stderr);
        logs.push(format!("# {label} rc={rc}\n{out}{err}"));
        if rc != 0 {
            return Err(format!("compile {name} failed: {}", tail_chars(&err, 2000)));
        }
    }
    fs::write(build_dir.join("build.log"), logs.join("")).map_err(|e| format!("{e}"))?;
    let plugin = build_dir.join(format!("{name}.cmxs"));
    let sha = sha256_file(&plugin)?;
    Ok((plugin, sha))
}

fn tail_lines(text: &str, count: usize) -> Vec<J> {
    let lines: Vec<&str> = text.trim().lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].iter().map(|l| J::str((*l).to_string())).collect()
}

fn tail_chars(text: &str, count: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= count {
        text.to_string()
    } else {
        chars[chars.len() - count..].iter().collect()
    }
}

fn j_str(value: &J, key: &str) -> String {
    value
        .get(key)
        .map(|v| match v {
            J::Null => String::new(),
            other => other.py_str(),
        })
        .unwrap_or_default()
}

fn j_get(value: &J, key: &str) -> J {
    value.get(key).cloned().unwrap_or(J::Null)
}

fn parse_iso_lines(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            out.insert(k.to_string(), v.to_string());
        }
    }
    out
}

fn remove_all(path: &Path) {
    if path.exists() {
        let _ = fs::remove_dir_all(path);
    }
}

fn native_cmd_tool(name: &str) -> Result<PathBuf, String> {
    scc::sibling_tool(name)
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = scc::repo_root();
    let mut image_dir = root.join(DEFAULT_IMAGE_DIR);
    let mut workdir = root.join(".bench/t1111163/selftest");
    let mut cap = "16G".to_string();
    let mut timeout: i64 = 180;
    let mut skip_startup = false;
    let mut i = 0usize;
    while i < argv.len() {
        let key = argv[i].as_str();
        let mut take = || -> Result<String, String> {
            if i + 1 >= argv.len() {
                return Err(format!("argument {key}: expected one argument"));
            }
            let v = argv[i + 1].clone();
            i += 2;
            Ok(v)
        };
        match key {
            "--image-dir" => image_dir = PathBuf::from(take().unwrap_or_default()),
            "--workdir" => workdir = PathBuf::from(take().unwrap_or_default()),
            "--cap" => cap = take().unwrap_or_default(),
            "--timeout" => timeout = take().ok().and_then(|v| v.parse().ok()).unwrap_or(180),
            "--skip-startup-refusals" => {
                skip_startup = true;
                i += 1;
            }
            "-h" | "--help" => {
                println!("usage: sealed_clean_fork_selftest [--image-dir DIR] [--workdir DIR] [--cap CAP] [--timeout SECS] [--skip-startup-refusals]");
                return 0;
            }
            other => {
                eprintln!("sealed_clean_fork_selftest: error: unrecognized arguments: {other}");
                return 2;
            }
        }
    }
    let image_dir = scc::resolve_path(&image_dir);
    let work = scc::resolve_path(&workdir);
    if work.exists() {
        let _ = fs::remove_dir_all(&work);
    }
    if let Err(error) = fs::create_dir_all(&work) {
        eprintln!("sealed_clean_fork_selftest: {error}");
        return 1;
    }
    let server_bin = image_dir
        .parent()
        .unwrap_or(Path::new("/"))
        .join("bin/sealed_clean_server.exe");
    if !server_bin.is_file() {
        eprintln!("selftest: missing server binary {}", server_bin.display());
        return 1;
    }
    let manifest = match fs::read_to_string(image_dir.join("manifest.json"))
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        Some(doc) => doc,
        None => {
            eprintln!("selftest: cannot read image manifest");
            return 1;
        }
    };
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
        "open Hol_lib;;\nopen Hol_loader;;\nopen X25_prelude_arm;;\nopen X25_defs;;\nlet () =\n  let t0 = Unix.gettimeofday () in\n  let mc = define_from_elf \"selftest_decode_mc\" {} in\n  let t1 = Unix.gettimeofday () in\n  let th0 = ARM_MK_EXEC_RULE mc in\n  let t2 = Unix.gettimeofday () in\n  ignore th0;\n  Printf.printf \"PLUGIN_DECODE_OK define=%.6f decode=%.6f\\n%!\" (t1 -. t0) (t2 -. t1)\n",
        scc::ocaml_string(&object_abs.to_string_lossy())
    );
    let mutate_src = "open Hol_lib;;\nlet () =\n  let th0 = new_definition `sealed_clean_child_probe = 42` in\n  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n  Sealed_clean_meta.sentinel := 12345;\n  Printf.printf \"PLUGIN_MUTATE present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n".to_string();
    let clean_src = "open Hol_lib;;\nlet () =\n  let present = List.mem_assoc \"sealed_clean_child_probe\" (constants ()) in\n  Printf.printf \"PLUGIN_CLEAN present=%b sentinel=%d\\n%!\" present !Sealed_clean_meta.sentinel\n".to_string();
    let trivial_src =
        "let () = Printf.printf \"PLUGIN_TRIVIAL pid=%d\\n%!\" (Unix.getpid ())\n".to_string();
    let bad_token_src =
        "let () = Printf.printf \"PLUGIN_BAD %s\\n%!\" \"Marshal.from_string\"\n".to_string();

    let mut plugins: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
    for (name, source) in [
        ("decode", decode_src),
        ("mutate", mutate_src),
        ("clean", clean_src),
        ("trivial", trivial_src),
        ("bad_token", bad_token_src),
    ] {
        match compile_plugin(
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

    let inherited_path = work.join("inherited_fd_probe");
    let inherited_fd = unsafe {
        libc::open(
            std::ffi::CString::new(inherited_path.to_string_lossy().as_bytes())
                .unwrap()
                .as_ptr(),
            libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
            0o600,
        )
    };
    if inherited_fd < 0 {
        eprintln!("selftest: cannot open inherited fd probe");
        return 1;
    }
    let socket_path = work.join("fork.sock");
    let server_log = work.join("server.log");
    let t0 = Instant::now();
    let started = scc::start_server(StartServerOptions {
        image_dir: &image_dir,
        server_bin: &server_bin,
        socket_path: &socket_path,
        log_path: &server_log,
        timeout_s: timeout,
        pass_fds: vec![inherited_fd],
        env: None,
        max_workers: None,
        memory_budget_mb: None,
        per_worker_memory_mb: None,
    });
    unsafe {
        libc::close(inherited_fd);
    }
    let mut proc = match started {
        Ok(p) => p,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let parent_init_wall = t0.elapsed().as_secs_f64();
    let log_text = fs::read_to_string(&server_log).unwrap_or_default();
    let ready_line = log_text
        .lines()
        .find(|l| l.contains("SERVER_READY"))
        .unwrap_or("")
        .to_string();
    let mut server_pid = String::new();
    for token in ready_line.split(' ') {
        if let Some(pid) = token.strip_prefix("pid=") {
            server_pid = pid.to_string();
        }
    }
    check(
        "server_ready_and_inherited_fd_closed",
        log_text.contains("SEALED_CLEAN_SERVER_READY")
            && log_text.contains("inherited_fds_closed=1"),
        J::obj([
            (
                "parent_init_wall_s",
                J::Float((parent_init_wall * 1e6).round() / 1e6),
            ),
            ("ready_line", J::str(ready_line.clone())),
            ("server_pid", J::str(server_pid.clone())),
        ]),
        &mut checks,
        &mut failures,
    );

    let run_child = |label: &str,
                     plugin_name: &str,
                     workdir_mode: u32,
                     wrong_sha: bool,
                     wrong_arch: bool,
                     make_nonfresh: bool,
                     out_inside_image: bool|
     -> J {
        let cdir = work.join(format!("child_{label}"));
        let _ = fresh_dir(&cdir, workdir_mode);
        if make_nonfresh {
            let _ = fs::write(cdir.join("stale"), "stale\n");
        }
        let transcript = work.join(format!("{label}.transcript"));
        let isolation = work.join(format!("{label}.isolation"));
        let (plugin, mut sha) = plugins.get(plugin_name).cloned().unwrap();
        if wrong_sha {
            sha = "0".repeat(64);
        }
        let out = if out_inside_image {
            image_dir.join("manifest.json")
        } else {
            transcript.clone()
        };
        let fields = vec![
            ("id".to_string(), format!("selftest-{label}")),
            (
                "arch".to_string(),
                if wrong_arch { "x86" } else { "arm" }.to_string(),
            ),
            ("plugin".to_string(), plugin.to_string_lossy().to_string()),
            ("plugin_sha256".to_string(), sha),
            ("out".to_string(), out.to_string_lossy().to_string()),
            (
                "isolation".to_string(),
                isolation.to_string_lossy().to_string(),
            ),
            ("workdir".to_string(), cdir.to_string_lossy().to_string()),
            ("cleanup".to_string(), "1".to_string()),
        ];
        let t_start = Instant::now();
        let response = match scc::send_request(&socket_path, &fields, timeout) {
            Ok(rec) => rec.to_j(),
            Err(error) => J::obj([("_kind", J::str("ERROR")), ("raw", J::str(error))]),
        };
        let elapsed = t_start.elapsed().as_secs_f64();
        let mut members: Vec<(String, J)> = match &response {
            J::Obj(m) => m.clone(),
            _ => Vec::new(),
        };
        members.push((
            "_elapsed_s".to_string(),
            J::Float((elapsed * 1e6).round() / 1e6),
        ));
        members.push((
            "_child_dir".to_string(),
            J::str(cdir.to_string_lossy().to_string()),
        ));
        members.push((
            "_transcript".to_string(),
            J::str(fs::read_to_string(&transcript).unwrap_or_default()),
        ));
        members.push((
            "_isolation".to_string(),
            J::str(fs::read_to_string(&isolation).unwrap_or_default()),
        ));
        let mut entries: Vec<String> = fs::read_dir(&cdir)
            .map(|read| {
                read.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        entries.sort();
        members.push((
            "_child_dir_entries_after".to_string(),
            J::Arr(entries.into_iter().map(J::str).collect()),
        ));
        J::obj(members)
    };
    let response_without_private = |resp: &J| -> J {
        if let J::Obj(members) = resp {
            J::obj(
                members
                    .iter()
                    .filter(|(k, _)| !k.starts_with('_'))
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        } else {
            J::obj(Vec::<(String, J)>::new())
        }
    };

    let r1 = run_child("decode1", "decode", 0o700, false, false, false, false);
    let entries_after = j_get(&r1, "_child_dir_entries_after");
    check(
        "child1_decode_ok",
        j_str(&r1, "_kind") == "RESULT"
            && j_str(&r1, "rc") == "0"
            && j_str(&r1, "_transcript").contains("PLUGIN_DECODE_OK")
            && j_str(&r1, "parent_unchanged") == "yes"
            && j_str(&r1, "scratch_purged") == "yes"
            && j_get(&r1, "_child_dir_entries_after") == J::Arr(Vec::new()),
        J::obj([
            ("response", response_without_private(&r1)),
            ("child_wall_s", j_get(&r1, "child_wall_s")),
            ("elapsed_s", j_get(&r1, "_elapsed_s")),
        ]),
        &mut checks,
        &mut failures,
    );
    let iso1 = parse_iso_lines(&j_str(&r1, "_isolation"));
    check(
        "child1_isolation_fds_and_group",
        iso1.get("isolation_open_fds_after_close")
            .map(|s| s.as_str())
            == Some("0,1,2")
            && iso1.get("isolation_open_fds_at_work").map(|s| s.as_str()) == Some("0,1,2")
            && iso1.get("isolation_ppid").map(|s| s.as_str()) == Some(server_pid.as_str())
            && iso1.get("isolation_pid").map(|s| s.as_str()) != Some(server_pid.as_str())
            && iso1.get("isolation_pgid") == iso1.get("isolation_sid"),
        J::obj([
            (
                "isolation",
                J::obj(
                    iso1.iter()
                        .map(|(k, v)| (k.clone(), J::str(v.clone())))
                        .collect::<Vec<_>>(),
                ),
            ),
            ("server_pid", J::str(server_pid.clone())),
        ]),
        &mut checks,
        &mut failures,
    );
    let _ = entries_after;

    let r2 = run_child("decode2", "decode", 0o700, false, false, false, false);
    check(
        "child2_second_obligation_ok",
        j_str(&r2, "_kind") == "RESULT"
            && j_str(&r2, "rc") == "0"
            && j_str(&r2, "parent_unchanged") == "yes"
            && j_str(&r2, "child_pid") != j_str(&r1, "child_pid"),
        J::obj([
            ("child1_pid", j_get(&r1, "child_pid")),
            ("child2_pid", j_get(&r2, "child_pid")),
            ("child2_wall_s", j_get(&r2, "child_wall_s")),
            (
                "parent_init_wall_s",
                J::Float((parent_init_wall * 1e6).round() / 1e6),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let r3 = run_child("mutate", "mutate", 0o700, false, false, false, false);
    check(
        "child3_mutation_in_child_only",
        j_str(&r3, "_kind") == "RESULT"
            && j_str(&r3, "rc") == "0"
            && j_str(&r3, "_transcript").contains("PLUGIN_MUTATE present=true sentinel=12345")
            && j_str(&r3, "parent_unchanged") == "yes",
        J::obj([
            ("response", response_without_private(&r3)),
            (
                "transcript_tail",
                J::str(tail_chars(&j_str(&r3, "_transcript"), 300)),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    let r4 = run_child("clean", "clean", 0o700, false, false, false, false);
    check(
        "child4_no_cross_task_state",
        j_str(&r4, "_kind") == "RESULT"
            && j_str(&r4, "rc") == "0"
            && j_str(&r4, "_transcript").contains("PLUGIN_CLEAN present=false sentinel=0")
            && j_str(&r4, "parent_unchanged") == "yes",
        J::obj([
            (
                "transcript",
                J::str(j_str(&r4, "_transcript").trim().to_string()),
            ),
            ("child3_pid", j_get(&r3, "child_pid")),
            ("child4_pid", j_get(&r4, "child_pid")),
        ]),
        &mut checks,
        &mut failures,
    );

    let mut trivial_walls: Vec<J> = Vec::new();
    for idx in [1, 2] {
        let rt = run_child(
            &format!("trivial{idx}"),
            "trivial",
            0o700,
            false,
            false,
            false,
            false,
        );
        let wall: f64 = j_str(&rt, "child_wall_s").parse().unwrap_or(f64::NAN);
        trivial_walls.push(J::Float(wall));
        check(
            &format!("trivial_child{idx}_ok"),
            j_str(&rt, "_kind") == "RESULT"
                && j_str(&rt, "rc") == "0"
                && j_str(&rt, "_transcript").contains("PLUGIN_TRIVIAL")
                && j_str(&rt, "parent_unchanged") == "yes",
            J::obj([("child_wall_s", j_get(&rt, "child_wall_s"))]),
            &mut checks,
            &mut failures,
        );
    }

    let bad = run_child("bad_sha", "trivial", 0o700, true, false, false, false);
    check(
        "refuse_plugin_sha_mismatch",
        j_str(&bad, "_kind") == "REFUSED" && j_str(&bad, "reason") == "plugin-sha256-mismatch",
        bad.clone(),
        &mut checks,
        &mut failures,
    );
    let bad = run_child("bad_token", "bad_token", 0o700, false, false, false, false);
    check(
        "refuse_prohibited_plugin_token",
        j_str(&bad, "_kind") == "REFUSED"
            && j_str(&bad, "reason").starts_with("prohibited-plugin-token:"),
        bad.clone(),
        &mut checks,
        &mut failures,
    );
    let bad = run_child("nonfresh", "trivial", 0o700, false, false, true, false);
    check(
        "refuse_nonfresh_workdir",
        j_str(&bad, "_kind") == "REFUSED" && j_str(&bad, "reason") == "workdir-not-fresh",
        bad.clone(),
        &mut checks,
        &mut failures,
    );
    let bad = run_child("perm", "trivial", 0o755, false, false, false, false);
    check(
        "refuse_non0700_workdir",
        j_str(&bad, "_kind") == "REFUSED" && j_str(&bad, "reason") == "workdir-not-0700",
        bad.clone(),
        &mut checks,
        &mut failures,
    );
    let bad = run_child("inside_image", "trivial", 0o700, false, false, false, true);
    check(
        "refuse_path_inside_frozen_image",
        j_str(&bad, "_kind") == "REFUSED" && j_str(&bad, "reason") == "path-inside-frozen-image",
        bad.clone(),
        &mut checks,
        &mut failures,
    );
    let bad = run_child("wrong_arch", "trivial", 0o700, false, true, false, false);
    check(
        "refuse_wrong_arch",
        j_str(&bad, "_kind") == "REFUSED" && j_str(&bad, "reason") == "arch-mismatch",
        bad.clone(),
        &mut checks,
        &mut failures,
    );

    proc.terminate();
    let server_log_text = fs::read_to_string(&server_log).unwrap_or_default();
    let parent_yes = server_log_text.matches("parent_unchanged=yes").count();
    check(
        "warm_server_no_parent_mutation_logged",
        parent_yes >= 6,
        J::obj([("parent_unchanged_count", J::int(parent_yes as i64))]),
        &mut checks,
        &mut failures,
    );

    let image_tool = native_cmd_tool("sealed_clean_image").unwrap_or_default();
    let mut audit_out = Vec::new();
    let audit_code = if image_tool.is_file() {
        match Command::new(&image_tool)
            .arg("audit")
            .arg("--image")
            .arg(&image_dir)
            .arg("--meta")
            .arg(
                image_dir
                    .parent()
                    .unwrap_or(Path::new("/"))
                    .join("build/sealed_clean_meta.ml"),
            )
            .output()
        {
            Ok(o) => {
                audit_out = o.stdout.clone();
                let _ = o.stderr;
                o.status.code().unwrap_or(1)
            }
            Err(_) => 1,
        }
    } else {
        let mut stdout = Vec::new();
        let mut wrapper = std::io::Cursor::new(&mut stdout);
        let code = sealed_clean_image::audit_image(
            &image_dir,
            Some(
                &image_dir
                    .parent()
                    .unwrap_or(Path::new("/"))
                    .join("build/sealed_clean_meta.ml"),
            ),
            &mut wrapper,
        );
        audit_out = stdout;
        code
    };
    check(
        "image_audit_clean",
        audit_code == 0
            && String::from_utf8_lossy(&audit_out).contains("SEALED_CLEAN_IMAGE_AUDIT_OK"),
        J::obj([(
            "stdout",
            J::str(String::from_utf8_lossy(&audit_out).trim().to_string()),
        )]),
        &mut checks,
        &mut failures,
    );
    let tampered = work.join("tampered_image");
    let _ = copy_dir_recursive(&image_dir, &tampered);
    if let Some(mut manifest_obj) = fs::read_to_string(tampered.join("manifest.json"))
        .ok()
        .and_then(|t| py_json::parse(&t, ParseOptions::relaxed()).ok())
    {
        manifest_obj.insert("arch", J::str("x86"));
        let _ = fs::write(
            tampered.join("manifest.json"),
            format!("{}\n", manifest_obj.dumps_pretty(2, true, true)),
        );
    }
    let audit_bad = if image_tool.is_file() {
        Command::new(&image_tool)
            .arg("audit")
            .arg("--image")
            .arg(&tampered)
            .output()
    } else {
        Err(std::io::Error::other("missing"))
    };
    let (bad_code, bad_err) = match audit_bad {
        Ok(o) => (
            o.status.code().unwrap_or(1),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(_) => (1, String::new()),
    };
    check(
        "image_audit_refuses_tampered_manifest",
        bad_code != 0 && bad_err.contains("SEALED_CLEAN_IMAGE_AUDIT_FAIL"),
        J::obj([("stderr", J::str(bad_err.trim().to_string()))]),
        &mut checks,
        &mut failures,
    );
    let extra = work.join("extra_image");
    let _ = copy_dir_recursive(&image_dir, &extra);
    let _ = fs::write(extra.join("lib/mont_help.ml"), "let x = 1;;\n");
    let audit_extra = if image_tool.is_file() {
        Command::new(&image_tool)
            .arg("audit")
            .arg("--image")
            .arg(&extra)
            .output()
    } else {
        Err(std::io::Error::other("missing"))
    };
    let (extra_code, extra_err) = match audit_extra {
        Ok(o) => (
            o.status.code().unwrap_or(1),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(_) => (1, String::new()),
    };
    check(
        "image_audit_refuses_extra_mont_help_file",
        extra_code != 0 && extra_err.contains("image-file-set-mismatch"),
        J::obj([("stderr", J::str(extra_err.trim().to_string()))]),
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
    let guard_common_args = vec![
        "--task".to_string(),
        "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT".to_string(),
        "--arch".to_string(),
        "arm".to_string(),
        "--object".to_string(),
        root.join("research/dev-corpus/mont/bignum_montmul_dev_n4.o")
            .to_string_lossy()
            .to_string(),
        "--statement".to_string(),
        root.join("research/dev-corpus/mont/query_montmul_n4.txt")
            .to_string_lossy()
            .to_string(),
        "--manifest".to_string(),
        root.join("research/dev-corpus/mont/sealed-manifest.json")
            .to_string_lossy()
            .to_string(),
        "--extra-module".to_string(),
        "mont_help".to_string(),
    ];
    let guard_bin = native_cmd_tool("library_trust_guard").unwrap_or_default();
    let run_guard = |library: &Path| -> (i32, String, String) {
        if guard_bin.is_file() {
            let output = Command::new(&guard_bin)
                .args(&guard_common_args)
                .arg("--library-dir")
                .arg(library)
                .output();
            match output {
                Ok(o) => (
                    o.status.code().unwrap_or(1),
                    String::from_utf8_lossy(&o.stdout).into_owned(),
                    String::from_utf8_lossy(&o.stderr).into_owned(),
                ),
                Err(e) => (1, String::new(), format!("{e}")),
            }
        } else {
            let mut args = guard_common_args.clone();
            args.push("--library-dir".to_string());
            args.push(library.to_string_lossy().to_string());
            let parsed = GuardArgs {
                task: "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT".to_string(),
                arch: "arm".to_string(),
                library_dir: library.to_path_buf(),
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
            library_trust_guard::evaluate_guard(&parsed)
        }
    };
    let (g_pre_rc, _g_pre_out, g_pre_err) = run_guard(&preloaded);
    check(
        "trust_guard_refuses_preloaded_mont_help_library",
        g_pre_rc == 3 && g_pre_err.contains("preloaded-image-forbidden"),
        J::obj([
            ("rc", J::int(g_pre_rc as i64)),
            (
                "stderr_tail",
                J::Arr(
                    g_pre_err
                        .trim()
                        .lines()
                        .rev()
                        .take(1)
                        .map(|l| J::str(l.to_string()))
                        .collect(),
                ),
            ),
        ]),
        &mut checks,
        &mut failures,
    );
    let (g_clean_rc, g_clean_out, _) = run_guard(&image_dir.join("lib"));
    check(
        "trust_guard_accepts_sealed_clean_library",
        g_clean_rc == 0 && g_clean_out.contains("reason=no-preloaded-image-marker"),
        J::obj([
            ("rc", J::int(g_clean_rc as i64)),
            ("stdout", J::str(g_clean_out.trim().to_string())),
        ]),
        &mut checks,
        &mut failures,
    );

    let capture_bin = native_cmd_tool("sealed_clean_capture").unwrap_or_default();
    let driver_cmd = vec![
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
    let run_driver = |extra: &[String]| -> (i32, String, String) {
        if capture_bin.is_file() {
            match Command::new(&capture_bin)
                .args(&driver_cmd)
                .args(extra)
                .output()
            {
                Ok(o) => (
                    o.status.code().unwrap_or(1),
                    String::from_utf8_lossy(&o.stdout).into_owned(),
                    String::from_utf8_lossy(&o.stderr).into_owned(),
                ),
                Err(e) => (1, String::new(), format!("{e}")),
            }
        } else {
            (1, String::new(), "missing capture binary".to_string())
        }
    };
    let (d_extra_rc, _, d_extra_err) =
        run_driver(&["--extra-module".to_string(), "mont_help".to_string()]);
    check(
        "capture_driver_refuses_mont_help_extra_module",
        d_extra_rc == 3 && d_extra_err.contains("not in the sealed-clean allowlist"),
        J::obj([
            ("rc", J::int(d_extra_rc as i64)),
            ("stderr", J::str(d_extra_err.trim().to_string())),
        ]),
        &mut checks,
        &mut failures,
    );
    let poisoned_lib = work.join("poisoned_lib");
    if let Err(error) = copy_dir_recursive(&image_dir.join("lib"), &poisoned_lib) {
        let _ = error;
    }
    let _ = fs::write(
        poisoned_lib.join("TEKMERION_PRELOADED_IMAGE_MARKER"),
        "format=tekmerion-preloaded-image-marker/v1\nmarker=TEKMERION_PRELOADED_IMAGE_MARKER_V1\n",
    );
    let _ = fs::write(
        poisoned_lib.join("mont_help.ml"),
        "let x = Marshal.from_string \"x\" 0;;\n",
    );
    let (d_lib_rc, _, d_lib_err) = run_driver(&[
        "--library-dir".to_string(),
        poisoned_lib.to_string_lossy().to_string(),
    ]);
    check(
        "capture_driver_refuses_preloaded_library",
        d_lib_rc == 3 && d_lib_err.contains("library trust guard rejected"),
        J::obj([
            ("rc", J::int(d_lib_rc as i64)),
            ("stderr", J::str(tail_chars(d_lib_err.trim(), 400))),
        ]),
        &mut checks,
        &mut failures,
    );

    let sc = Command::new("bash")
        .arg(scc::tools_dir().join("sealed_capture.sh"))
        .args([
            "--task",
            "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT",
            "--arch",
            "arm",
            "--statement",
            root.join("research/dev-corpus/mont/query_montmul_n4.txt")
                .to_string_lossy()
                .as_ref(),
            "--library-dir",
            preloaded.to_string_lossy().as_ref(),
            "--extra-module",
            "mont_help",
            "--answer",
            root.join("research/dev-corpus/mont/montmul_n4_base.tactic")
                .to_string_lossy()
                .as_ref(),
            "--object",
            root.join("research/dev-corpus/mont/bignum_montmul_dev_n4.o")
                .to_string_lossy()
                .as_ref(),
            "--sealed-manifest",
            root.join("research/dev-corpus/mont/sealed-manifest.json")
                .to_string_lossy()
                .as_ref(),
            "--plan-only",
        ])
        .output();
    let (sc_rc, sc_err) = match sc {
        Ok(o) => (
            o.status.code().unwrap_or(1),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        ),
        Err(e) => (1, format!("{e}")),
    };
    check(
        "sealed_capture_still_refuses_preloaded_image",
        sc_rc == 3 && sc_err.contains("preloaded-image"),
        J::obj([
            ("rc", J::int(sc_rc as i64)),
            (
                "stderr_tail",
                J::Arr(tail_lines(&sc_err, 1)),
            ),
        ]),
        &mut checks,
        &mut failures,
    );

    if !skip_startup {
        let envs: Vec<(String, String)> = std::env::vars().collect();
        let poison_sock = work.join("poison_env.sock");
        let mut pout = Vec::new();
        let mut perr = Vec::new();
        let p1 = Command::new(&server_bin)
            .args([
                "--image",
                image_dir.to_string_lossy().as_ref(),
                "--socket",
                poison_sock.to_string_lossy().as_ref(),
            ])
            .env_clear()
            .envs(envs.iter().cloned())
            .env("LD_PRELOAD", "/nonexistent/tekmerion-poison.so")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        let (rc1, err1) = match p1 {
            Ok(o) => {
                pout = o.stdout;
                perr = o.stderr;
                (
                    o.status.code().unwrap_or(1),
                    String::from_utf8_lossy(&perr).into_owned(),
                )
            }
            Err(e) => (1, format!("{e}")),
        };
        let _ = pout;
        check(
            "server_refuses_prohibited_environment",
            rc1 == 3 && err1.contains("prohibited-env:LD_PRELOAD"),
            J::obj([
                ("rc", J::int(rc1 as i64)),
                (
                    "stderr_tail",
                    J::Arr(tail_lines(&err1, 2)),
                ),
            ]),
            &mut checks,
            &mut failures,
        );
        let tamper_sock = work.join("tamper.sock");
        let p2 = Command::new(&server_bin)
            .args([
                "--image",
                tampered.to_string_lossy().as_ref(),
                "--socket",
                tamper_sock.to_string_lossy().as_ref(),
            ])
            .output();
        let (rc2, err2) = match p2 {
            Ok(o) => (
                o.status.code().unwrap_or(1),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            ),
            Err(e) => (1, format!("{e}")),
        };
        check(
            "server_refuses_tampered_manifest",
            rc2 == 3 && err2.contains("manifest-sha256-mismatch"),
            J::obj([
                ("rc", J::int(rc2 as i64)),
                (
                    "stderr_tail",
                    J::Arr(tail_lines(&err2, 2)),
                ),
            ]),
            &mut checks,
            &mut failures,
        );
    }

    let manifest_sha = manifest
        .get("manifest_sha256")
        .and_then(J::as_str)
        .map(|s| s.to_string())
        .unwrap_or_else(|| sha256_file(&image_dir.join("manifest.json")).unwrap_or_default());
    let report = J::obj([
        (
            "protocol",
            J::str("tekmerion-sealed-clean-fork-selftest/v1"),
        ),
        ("image_dir", J::str(image_dir.to_string_lossy().to_string())),
        (
            "freeze_digest",
            manifest.get("freeze_digest").cloned().unwrap_or(J::Null),
        ),
        ("manifest_sha256", J::str(manifest_sha)),
        (
            "parent_init_wall_s",
            J::Float((parent_init_wall * 1e6).round() / 1e6),
        ),
        ("trivial_child_wall_s", J::Arr(trivial_walls)),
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
        "sealed_clean_fork_selftest: checks={} failures={} report={}",
        checks.len(),
        failures.len(),
        report_path.display()
    );
    if !failures.is_empty() {
        eprintln!("sealed_clean_fork_selftest: FAIL {}", failures.join(","));
        return 1;
    }
    println!("SEALED_CLEAN_FORK_SELFTEST_OK");
    0
}

#[allow(dead_code)]
fn _unused_helpers() {
    let _ = gov_util::py_repr("");
}
