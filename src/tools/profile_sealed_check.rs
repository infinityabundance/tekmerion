//! Native Rust port of `tools/profile_sealed_check.py` (T11.131.6f).
//! **Not on the verdict path; no Python runtime dependency.**
//!
//! Profiling-only harness for one sealed dev-corpus check: instrumentation
//! preview, xtrace/transcript parsing, measured-bucket report derivation and
//! the captured-run driver. Missing measurements stay unmeasured (`null`).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::dev_corpus_tactics;
use crate::tools::gov_util;
use crate::tools::json::{self, Json};
use crate::tools::measurement_util::{py_float_repr, PValue};
use crate::tools::sealed_common::{root_abs, sha256_bytes, sha256_file, write_text};

pub const DEFAULT_TASK: &str = "arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT";

pub const LIB_FILES: [&str; 16] = [
    "x25_prelude_arm.cmi",
    "x25_prelude_arm.cmx",
    "x25_prelude_arm.ml",
    "x25_prelude_arm.o",
    "x25_defs.cmi",
    "x25_defs.cmx",
    "x25_defs.ml",
    "x25_defs.o",
    "dev_moduli.cmi",
    "dev_moduli.cmx",
    "dev_moduli.ml",
    "dev_moduli.o",
    "mont_help.cmi",
    "mont_help.cmx",
    "mont_help.ml",
    "mont_help.o",
];

pub const PROBE_SOURCE: &str = r#"(* Profiling-only probe extra module (T11.116.2).
   No theorem, proof text, or preloaded-image data.  It timestamps the end of
   module initialization (after the real kernel-replay helper library) and
   wraps define_from_elf / ARM_MK_EXEC_RULE with wall-clock timers. *)

let () =
  Printf.eprintf "TIMED_HOL module_init_end %.6f\n%!" (Unix.gettimeofday ())

let define_from_elf name file =
  let t0 = Unix.gettimeofday () in
  let r = X25_prelude_arm.define_from_elf name file in
  let t1 = Unix.gettimeofday () in
  Printf.eprintf "TIMED_HOL define_from_elf %.6f %.6f\n%!" t1 (t1 -. t0);
  r

let ARM_MK_EXEC_RULE th0 =
  let t0 = Unix.gettimeofday () in
  let r = X25_prelude_arm.ARM_MK_EXEC_RULE th0 in
  let t1 = Unix.gettimeofday () in
  Printf.eprintf "TIMED_HOL arm_mk_exec_rule %.6f %.6f\n%!" t1 (t1 -. t0);
  r
"#;

fn replace_once(text: &str, old: &str, new: &str, what: &str) -> Result<String, String> {
    let count = text.matches(old).count();
    if count != 1 {
        return Err(format!(
            "instrumentation: expected 1 occurrence for {what}, got {count}"
        ));
    }
    Ok(text.replacen(old, new, 1))
}

pub fn load_profile_tactic() -> Result<String, String> {
    dev_corpus_tactics::generate_tactic(4, "profile")
}

pub fn instrument_answer() -> Result<String, String> {
    let mut text = load_profile_tactic()?;
    text = replace_once(
        &text,
        "  let prof tag =\n",
        "  let prof tag =\n    Printf.eprintf \"TIMED_TACTIC %s %.6f\\n%!\" tag (Unix.gettimeofday ());\n",
        "prof timestamp",
    )?;
    text = replace_once(
        &text,
        "  let attempt name tac =\n    fun g ->\n      try\n        let r = tac g in\n        print_string (\"===TACTIC_OK \" ^ name ^ \"===\\n\"); r\n",
        "  let attempt name tac =\n    fun g ->\n      Printf.eprintf \"TIMED_TACTIC attempt_begin_%s %.6f\\n%!\" name (Unix.gettimeofday ());\n      try\n        let r = tac g in\n        Printf.eprintf \"TIMED_TACTIC attempt_end_%s %.6f\\n%!\" name (Unix.gettimeofday ());\n        print_string (\"===TACTIC_OK \" ^ name ^ \"===\\n\"); r\n",
        "attempt markers",
    )?;
    text = replace_once(
        &text,
        "  print_string \"GENERIC_PROD_OK\\n\";\n",
        "  Printf.eprintf \"TIMED_TACTIC lemmas_setup_done %.6f\\n%!\" (Unix.gettimeofday ());\n  print_string \"GENERIC_PROD_OK\\n\";\n  Printf.eprintf \"TIMED_TACTIC main_tactic_begin %.6f\\n%!\" (Unix.gettimeofday ());\n",
        "main tactic markers",
    )?;
    let old_chain = r#"   BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0` THEN
   ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256) THEN
   ENSURES_FINAL_STATE_TAC"#;
    let new_chain = r#"   BIGNUM_DIGITIZE_TAC "y_" `bignum_from_memory (y,4) s0` THEN
   (fun tek_g -> Printf.eprintf "TIMED_TACTIC before_accsteps %.6f\n%!" (Unix.gettimeofday ()); ALL_TAC tek_g) THEN
   ARM_ACCSTEPS_TAC BIGNUM_MONTMUL_DEV_N4_EXEC (1--256) (1--256) THEN
   (fun tek_g -> Printf.eprintf "TIMED_TACTIC after_accsteps %.6f\n%!" (Unix.gettimeofday ()); ALL_TAC tek_g) THEN
   ENSURES_FINAL_STATE_TAC"#;
    text = replace_once(&text, old_chain, new_chain, "accsteps markers")?;
    let body = text.trim_end();
    if !(body.starts_with('(') && body.ends_with(')')) {
        return Err("instrumentation: profile tactic is not parenthesized as expected".to_string());
    }
    let wrapped = format!(
        "(fun tek_g ->\n  Printf.eprintf \"TIMED_TACTIC answer_start %.6f\\n%!\" (Unix.gettimeofday ());\n  let tek_r = (\n{body}\n  ) tek_g in\n  Printf.eprintf \"TIMED_TACTIC answer_end %.6f\\n%!\" (Unix.gettimeofday ());\n  tek_r)\n"
    );
    Ok(wrapped)
}

fn pv_f64(value: Option<&PValue>) -> Option<f64> {
    value.and_then(PValue::as_f64)
}

fn pv_get_f64(value: &PValue, key: &str) -> Option<f64> {
    value.get(key).and_then(PValue::as_f64)
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub fn prepare_library(
    root: &Path,
    library_dir: &Path,
    prof_lib: &Path,
    compile_probe: bool,
    cap: &str,
    timeout: i64,
) -> Result<PValue, String> {
    let h = root.join(".bench/hol-light-stamp3");
    let b = h.join("_opam/bin");
    if prof_lib.exists() {
        fs::remove_dir_all(prof_lib).map_err(|error| error.to_string())?;
    }
    fs::create_dir_all(prof_lib).map_err(|error| error.to_string())?;
    if library_dir
        .join("TEKMERION_PRELOADED_IMAGE_MARKER")
        .exists()
    {
        return Err("refusing preloaded-image helper library (marker file present)".to_string());
    }
    let mut copied: Vec<(String, PValue)> = Vec::new();
    for name in LIB_FILES {
        let src = library_dir.join(name);
        if !src.is_file() {
            return Err(format!("missing helper library file: {}", src.display()));
        }
        let data = fs::read(&src).map_err(|error| error.to_string())?;
        if name.ends_with(".ml")
            && (data
                .windows(b"TEKMERION_PRELOADED_IMAGE_MARKER_V1".len())
                .any(|window| window == b"TEKMERION_PRELOADED_IMAGE_MARKER_V1")
                || data
                    .windows(b"Marshal.from_string".len())
                    .any(|window| window == b"Marshal.from_string"))
        {
            return Err(format!(
                "refusing helper source with preloaded/marshal token: {}",
                src.display()
            ));
        }
        let dst = prof_lib.join(name);
        fs::write(&dst, &data).map_err(|error| error.to_string())?;
        copied.push((name.to_string(), PValue::Str(sha256_bytes(&data))));
    }
    let probe_ml = prof_lib.join("tek_probe.ml");
    fs::write(&probe_ml, PROBE_SOURCE.as_bytes()).map_err(|error| error.to_string())?;
    copied.push((
        "tek_probe.ml".to_string(),
        PValue::Str(sha256_file(&probe_ml)?),
    ));
    let mut compile_record = PValue::Null;
    if compile_probe {
        let mut command: Vec<String> = vec![
            path_string(&root.join("tools/cap.sh")),
            "--timeout".into(),
            timeout.to_string(),
            cap.to_string(),
            "--".into(),
            path_string(&b.join("ocamlopt.byte")),
            "-pp".into(),
            format!(
                "camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"{}\" pa_j.cmo",
                path_string(&h)
            ),
            "-I".into(),
            path_string(&h),
            "-I".into(),
            path_string(prof_lib),
            "-I".into(),
            "+unix".into(),
            "-c".into(),
            "tek_probe.ml".into(),
            "-w".into(),
            "-a".into(),
        ];
        let _ = &mut command;
        let path_env = format!("{}:/usr/bin:/bin", path_string(&b));
        let caml_ld = path_string(&h.join("_opam/lib/stublibs"));
        let ld_library = format!("{caml_ld}:/usr/lib/x86_64-linux-gnu");
        let ocamlpath = path_string(&h.join("_opam/lib"));
        let hol_dir = path_string(&h);
        let output = Command::new(&command[0])
            .args(&command[1..])
            .current_dir(prof_lib)
            .env("PATH", path_env)
            .env("CAML_LD_LIBRARY_PATH", caml_ld)
            .env("LD_LIBRARY_PATH", ld_library)
            .env("OCAMLPATH", ocamlpath)
            .env("HOLLIGHT_DIR", hol_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|error| error.to_string())?;
        let rc = output.status.code().unwrap_or(-1);
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        compile_record = PValue::obj(vec![
            (
                "command",
                PValue::Arr(command.iter().map(|s| PValue::Str(s.clone())).collect()),
            ),
            ("rc", PValue::Int(rc as i64)),
            ("stdout", PValue::Str(stdout)),
            ("stderr", PValue::Str(stderr.clone())),
        ]);
        if rc != 0 {
            return Err(format!("probe compile failed rc={rc}: {stderr}"));
        }
        for ext in [".cmi", ".cmx", ".o"] {
            copied.push((
                format!("tek_probe{ext}"),
                PValue::Str(sha256_file(&prof_lib.join(format!("tek_probe{ext}")))?),
            ));
        }
    }
    Ok(PValue::obj(vec![
        ("files", PValue::Obj(copied)),
        ("compile", compile_record),
    ]))
}

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn run_capture(
    root: &Path,
    workdir: &Path,
    prof_lib: &Path,
    profile_answer: &Path,
    manifest: &Path,
    cap: &str,
    timeout: i64,
) -> Result<PValue, String> {
    let capture_dir = workdir.join("capture");
    if capture_dir.exists() {
        fs::remove_dir_all(&capture_dir).map_err(|error| error.to_string())?;
    }
    let xtrace_path = workdir.join("xtrace.log");
    let capture_log = workdir.join("capture.log");
    let command: Vec<String> = vec![
        "bash".into(),
        "-x".into(),
        path_string(&root.join("tools/sealed_capture.sh")),
        "--task".into(),
        DEFAULT_TASK.into(),
        "--arch".into(),
        "arm".into(),
        "--statement".into(),
        path_string(&root.join("research/dev-corpus/mont/query_montmul_n4.txt")),
        "--library-dir".into(),
        path_string(prof_lib),
        "--extra-module".into(),
        "dev_moduli".into(),
        "--extra-module".into(),
        "mont_help".into(),
        "--extra-module".into(),
        "tek_probe".into(),
        "--answer".into(),
        path_string(profile_answer),
        "--object".into(),
        path_string(&root.join("research/dev-corpus/mont/bignum_montmul_dev_n4.o")),
        "--sealed-manifest".into(),
        path_string(manifest),
        "--exec-ctor".into(),
        "ARM_MK_EXEC_RULE".into(),
        "--cap".into(),
        cap.into(),
        "--timeout".into(),
        timeout.to_string(),
        "--workdir".into(),
        path_string(&capture_dir),
    ];
    let log_file = fs::File::create(&capture_log).map_err(|error| error.to_string())?;
    let log_err = log_file.try_clone().map_err(|error| error.to_string())?;
    #[cfg(unix)]
    let xtrace_fd = {
        use std::os::unix::ffi::OsStrExt;
        let c_path = std::ffi::CString::new(xtrace_path.as_os_str().as_bytes())
            .map_err(|_| "xtrace path contains NUL".to_string())?;
        let fd = unsafe {
            libc::open(
                c_path.as_ptr(),
                libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC,
                0o666,
            )
        };
        if fd < 0 {
            return Err(format!("cannot open {}", xtrace_path.display()));
        }
        unsafe {
            libc::fcntl(fd, libc::F_SETFD, 0);
        }
        fd
    };
    let started = now_epoch();
    let mut child = Command::new(&command[0])
        .args(&command[1..])
        .current_dir(root)
        .env("PS4", "+@${EPOCHREALTIME} ")
        .env("BASH_XTRACEFD", xtrace_fd.to_string())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_err))
        .spawn()
        .map_err(|error| {
            #[cfg(unix)]
            unsafe {
                libc::close(xtrace_fd);
            }
            error.to_string()
        })?;
    let status = child.wait().map_err(|error| error.to_string())?;
    let finished = now_epoch();
    #[cfg(unix)]
    unsafe {
        libc::close(xtrace_fd);
    }
    let rc = {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(signal) = status.signal() {
                -signal
            } else {
                status.code().unwrap_or(-1)
            }
        }
        #[cfg(not(unix))]
        {
            status.code().unwrap_or(-1)
        }
    };
    Ok(PValue::obj(vec![
        (
            "command",
            PValue::Arr(command.into_iter().map(PValue::Str).collect()),
        ),
        ("rc", PValue::Int(rc as i64)),
        ("started_epoch", PValue::Float(started)),
        ("finished_epoch", PValue::Float(finished)),
        ("wall_s", PValue::Float(finished - started)),
        ("xtrace", PValue::Str(path_string(&xtrace_path))),
        ("capture_log", PValue::Str(path_string(&capture_log))),
        ("capture_dir", PValue::Str(path_string(&capture_dir))),
    ]))
}

pub fn parse_xtrace(path: &Path) -> Vec<(f64, String)> {
    let mut events = Vec::new();
    if !path.is_file() {
        return events;
    }
    let bytes = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    for line in text.lines() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;
        while i < chars.len() && chars[i] == '+' {
            i += 1;
        }
        if i == 0 || i >= chars.len() || chars[i] != '@' {
            continue;
        }
        i += 1;
        let num_start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        if i == num_start {
            continue;
        }
        if i < chars.len() && chars[i] == '.' {
            let dot = i;
            i += 1;
            let frac_start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i == frac_start {
                i = dot;
            }
        }
        if i >= chars.len() || chars[i] != ' ' {
            continue;
        }
        let number: String = chars[num_start..i].iter().collect();
        let ts: f64 = match number.parse() {
            Ok(value) => value,
            Err(_) => continue,
        };
        let command: String = chars[i + 1..].iter().collect();
        events.push((ts, command));
    }
    events
}

fn find_event(
    events: &[(f64, String)],
    predicate: impl Fn(&str) -> bool,
    label: &str,
) -> Option<PValue> {
    for (index, (ts, command)) in events.iter().enumerate() {
        if predicate(command) {
            let end = events
                .get(index + 1)
                .map(|(end_ts, _)| PValue::Float(*end_ts));
            return Some(PValue::obj(vec![
                ("label", PValue::Str(label.to_string())),
                ("index", PValue::Int(index as i64)),
                ("start", PValue::Float(*ts)),
                ("end", end.unwrap_or(PValue::Null)),
                ("command", PValue::Str(command.clone())),
            ]));
        }
    }
    None
}

fn span(evt: Option<&PValue>) -> Option<f64> {
    let evt = evt?;
    let end = pv_f64(evt.get("end"))?;
    let start = pv_f64(evt.get("start"))?;
    Some(end - start)
}

pub struct TimedParsed {
    pub timed_hol: Vec<(String, PValue)>,
    pub timed_tactic: Vec<(String, f64)>,
    pub prof: Vec<PValue>,
    pub cpu_times: Vec<f64>,
    pub sim_cpu_times: Vec<f64>,
}

fn take_digits(token: &str) -> Option<(i64, &str)> {
    let end = token
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(token.len());
    if end == 0 {
        return None;
    }
    let value = token[..end].parse::<i64>().ok()?;
    Some((value, &token[end..]))
}

fn parse_prof_line(line: &str) -> Option<PValue> {
    let rest = line.strip_prefix("PROF ")?;
    let marker = " vmhwm_kb=";
    let idx = rest.find(marker)?;
    let tag = &rest[..idx];
    if tag.is_empty() {
        return None;
    }
    let cursor = &rest[idx + marker.len()..];
    let (vmhwm, cursor) = take_digits(cursor)?;
    let cursor = cursor.strip_prefix(" kB heap=")?;
    let (heap, cursor) = take_digits(cursor)?;
    let cursor = cursor.strip_prefix(" live=")?;
    let (live, cursor) = take_digits(cursor)?;
    let cursor = cursor.strip_prefix(" top=")?;
    let (top, cursor) = take_digits(cursor)?;
    let cursor = cursor.strip_prefix(" minor=")?;
    let (minor, cursor) = take_digits(cursor)?;
    let cursor = cursor.strip_prefix(" major=")?;
    let (major, cursor) = take_digits(cursor)?;
    if !cursor.is_empty() {
        return None;
    }
    Some(PValue::obj(vec![
        ("tag", PValue::Str(tag.to_string())),
        ("vmhwm_kb", PValue::Int(vmhwm)),
        ("heap_words", PValue::Int(heap)),
        ("live_words", PValue::Int(live)),
        ("top_heap_words", PValue::Int(top)),
        ("minor_words", PValue::Int(minor)),
        ("major_words", PValue::Int(major)),
    ]))
}

fn parse_cpu_line(line: &str) -> Option<f64> {
    let rest = line.strip_prefix("CPU time (user): ")?;
    if rest.is_empty()
        || !rest
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
    {
        return None;
    }
    rest.parse::<f64>().ok()
}

pub fn parse_timed(transcript: &Path) -> TimedParsed {
    let mut timed_hol: Vec<(String, PValue)> = Vec::new();
    let mut timed_tactic: Vec<(String, f64)> = Vec::new();
    let mut prof: Vec<PValue> = Vec::new();
    let mut cpu_times: Vec<f64> = Vec::new();
    let mut sim_cpu_times: Vec<f64> = Vec::new();
    let mut pending_step = false;
    if transcript.is_file() {
        let bytes = fs::read(transcript).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        for line in text.lines() {
            if let Some(body) = line.strip_prefix("TIMED_HOL ") {
                let parts: Vec<&str> = body.split_whitespace().collect();
                let mut full: Vec<&str> = vec!["TIMED_HOL"];
                full.extend(parts);
                if full.len() < 2 {
                    continue;
                }
                let tag = full[1].to_string();
                let entry = if full.len() == 3 {
                    let epoch: f64 = match full[2].parse() {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    PValue::obj(vec![("epoch", PValue::Float(epoch))])
                } else if full.len() == 4 {
                    let epoch: f64 = match full[2].parse() {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let duration: f64 = match full[3].parse() {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    PValue::obj(vec![
                        ("epoch", PValue::Float(epoch)),
                        ("duration_s", PValue::Float(duration)),
                    ])
                } else {
                    continue;
                };
                if let Some(existing) = timed_hol.iter_mut().find(|(k, _)| *k == tag) {
                    existing.1 = entry;
                } else {
                    timed_hol.push((tag, entry));
                }
            } else if let Some(body) = line.strip_prefix("TIMED_TACTIC ") {
                if let Some(index) = body.rfind(' ') {
                    let tag = &body[..index];
                    let stamp = &body[index + 1..];
                    if !tag.is_empty() {
                        if let Ok(value) = stamp.parse::<f64>() {
                            if let Some(existing) = timed_tactic.iter_mut().find(|(k, _)| k == tag)
                            {
                                existing.1 = value;
                            } else {
                                timed_tactic.push((tag.to_string(), value));
                            }
                        }
                    }
                }
            } else {
                let stripped = line.trim();
                if let Some(entry) = parse_prof_line(stripped) {
                    prof.push(entry);
                    continue;
                }
                if line.starts_with("Stepping to state s") {
                    pending_step = true;
                    continue;
                }
                if let Some(value) = parse_cpu_line(stripped) {
                    cpu_times.push(value);
                    if pending_step {
                        sim_cpu_times.push(value);
                    }
                    pending_step = false;
                }
            }
        }
    }
    TimedParsed {
        timed_hol,
        timed_tactic,
        prof,
        cpu_times,
        sim_cpu_times,
    }
}

pub fn parse_cap_lines(path: &Path) -> Vec<PValue> {
    let mut out = Vec::new();
    if !path.is_file() {
        return out;
    }
    let bytes = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let prefix = "cap.sh: group=";
    for line in text.lines() {
        let stripped = line.trim();
        let Some(rest) = stripped.strip_prefix(prefix) else {
            continue;
        };
        let Some((group, cursor)) = take_digits(rest) else {
            continue;
        };
        let Some(cursor) = cursor.strip_prefix(" rc=") else {
            continue;
        };
        let (negative, cursor) = match cursor.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, cursor),
        };
        let Some((rc_abs, cursor)) = take_digits(cursor) else {
            continue;
        };
        let rc = if negative { -rc_abs } else { rc_abs };
        let Some(cursor) = cursor.strip_prefix(" sampled_group_peak_rss_kb=") else {
            continue;
        };
        let Some((sampled, cursor)) = take_digits(cursor) else {
            continue;
        };
        let Some(cursor) = cursor.strip_prefix(" max_process_vmhwm_kb=") else {
            continue;
        };
        let Some((hwm, cursor)) = take_digits(cursor) else {
            continue;
        };
        let Some(cursor) = cursor.strip_prefix(" elapsed_s=") else {
            continue;
        };
        let end = cursor
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(cursor.len());
        let elapsed_text = &cursor[..end];
        if elapsed_text.is_empty() || elapsed_text.parse::<f64>().is_err() {
            continue;
        }
        let elapsed: f64 = elapsed_text.parse().unwrap();
        if !cursor[end..].is_empty() {
            continue;
        }
        out.push(PValue::obj(vec![
            ("group", PValue::Int(group)),
            ("rc", PValue::Int(rc)),
            ("sampled_group_peak_rss_kb", PValue::Int(sampled)),
            ("max_process_vmhwm_kb", PValue::Int(hwm)),
            ("elapsed_s", PValue::Float(elapsed)),
        ]));
    }
    out
}

pub fn parse_verdict(capture_log: &Path, transcript: &Path) -> PValue {
    let mut verdict_line: Option<String> = None;
    let mut checked_verdict: Option<String> = None;
    let mut checked = false;
    let text = if capture_log.is_file() {
        String::from_utf8_lossy(&fs::read(capture_log).unwrap_or_default()).into_owned()
    } else {
        String::new()
    };
    for line in text.lines() {
        if line.starts_with("===VERDICT=== ") {
            verdict_line = Some(line.trim().to_string());
        }
        if line.starts_with("CheckedVerdict ") {
            checked_verdict = Some(line.trim().to_string());
        }
        if line.starts_with("sealed: CHECKED:") {
            checked = true;
        }
    }
    if verdict_line.is_none() && transcript.is_file() {
        let ttext = String::from_utf8_lossy(&fs::read(transcript).unwrap_or_default()).into_owned();
        for line in ttext.lines() {
            if line.starts_with("===VERDICT=== ") {
                verdict_line = Some(line.trim().to_string());
            }
        }
    }
    PValue::obj(vec![
        (
            "verdict_line",
            match verdict_line {
                Some(line) => PValue::Str(line),
                None => PValue::Null,
            },
        ),
        (
            "checked_verdict",
            match checked_verdict {
                Some(line) => PValue::Str(line),
                None => PValue::Null,
            },
        ),
        ("checked", PValue::Bool(checked)),
        ("error", PValue::Null),
    ])
}

fn sum_f64(times: &[f64]) -> PValue {
    if times.is_empty() {
        PValue::Int(0)
    } else {
        PValue::Float(times.iter().sum())
    }
}

fn max_f64(times: &[f64]) -> PValue {
    match times.iter().copied().reduce(f64::max) {
        Some(value) => PValue::Float(value),
        None => PValue::Null,
    }
}

pub fn build_report(workdir: &Path, run_record: Option<&PValue>, meta: &PValue) -> PValue {
    let capture_dir = workdir.join("capture");
    let mut transcript = capture_dir.join("verdict.transcript");
    if !transcript.is_file() {
        let alt = capture_dir.join("verdict.attempt1.transcript");
        if alt.is_file() {
            transcript = alt;
        }
    }
    let events = parse_xtrace(&workdir.join("xtrace.log"));
    let timed = parse_timed(&transcript);
    let kernel_caps = parse_cap_lines(&transcript);
    let compile_caps = parse_cap_lines(&capture_dir.join("sealed.compile.log"));
    let verdict = parse_verdict(&workdir.join("capture.log"), &transcript);
    let first_ts = events.first().map(|(ts, _)| *ts);
    let last_ts = events.last().map(|(ts, _)| *ts);

    let mut ev_build = find_event(&events, |c| c.starts_with("build_unit "), "build_unit");
    let ev_guard = find_event(
        &events,
        |c| c.starts_with("python3 ") && c.contains("library_trust_guard.py"),
        "library_trust_guard",
    );
    let ev_mli = find_event(
        &events,
        |c| c.contains("ocamlc") && c.contains("sealed.mli"),
        "compile_mli",
    );
    let ev_ml = find_event(
        &events,
        |c| c.contains("ocamlopt.byte") && c.contains("sealed.ml"),
        "compile_ml",
    );
    let ev_link = find_event(
        &events,
        |c| c.contains("ocamlfind") && c.contains("sealed.cmx"),
        "link",
    );
    if let (Some(build), Some(link)) = (&mut ev_build, &ev_link) {
        if let Some(end) = link.get("end") {
            if !end.is_null() {
                build.set("end", end.clone());
            }
        }
    }
    let ev_kernel = find_event(
        &events,
        |c| c.contains("sealed.exe") && !c.contains("ocamlfind") && !c.contains("-o sealed.exe"),
        "kernel",
    );
    let ev_adj = find_event(
        &events,
        |c| c.contains("adjudicate") && c.contains("--conclusion-sha256"),
        "adjudicator",
    );
    let ev_cat = find_event(
        &events,
        |c| c.starts_with("cat ") && c.contains("verdict."),
        "cat_transcript",
    );
    let kernel_last = kernel_caps.last().cloned().unwrap_or(PValue::Null);
    let compile_last = compile_caps.last().cloned().unwrap_or(PValue::Null);
    let timed_hol_obj = PValue::Obj(
        timed
            .timed_hol
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    );
    let timed_tactic_obj = PValue::Obj(
        timed
            .timed_tactic
            .iter()
            .map(|(k, v)| (k.clone(), PValue::Float(*v)))
            .collect(),
    );
    let cpu_time_lines = PValue::obj(vec![
        ("count", PValue::Int(timed.cpu_times.len() as i64)),
        ("sum_user_s", sum_f64(&timed.cpu_times)),
        ("max_user_s", max_f64(&timed.cpu_times)),
        (
            "simulation_count",
            PValue::Int(timed.sim_cpu_times.len() as i64),
        ),
        ("simulation_sum_user_s", sum_f64(&timed.sim_cpu_times)),
        ("simulation_max_user_s", max_f64(&timed.sim_cpu_times)),
    ]);
    let opt_f64 = |value: Option<f64>| match value {
        Some(v) => PValue::Float(v),
        None => PValue::Null,
    };
    let xtrace = PValue::obj(vec![
        ("events", PValue::Int(events.len() as i64)),
        ("first_ts", opt_f64(first_ts)),
        ("last_ts", opt_f64(last_ts)),
        (
            "shell_total_s",
            match (first_ts, last_ts) {
                (Some(first), Some(last)) => PValue::Float(last - first),
                _ => PValue::Null,
            },
        ),
        ("guard", ev_guard.unwrap_or(PValue::Null)),
        ("build_unit", ev_build.unwrap_or(PValue::Null)),
        ("compile_mli", ev_mli.unwrap_or(PValue::Null)),
        ("compile_ml", ev_ml.unwrap_or(PValue::Null)),
        ("link", ev_link.unwrap_or(PValue::Null)),
        ("kernel", ev_kernel.unwrap_or(PValue::Null)),
        ("adjudicator", ev_adj.unwrap_or(PValue::Null)),
        ("cat_transcript", ev_cat.unwrap_or(PValue::Null)),
    ]);
    PValue::obj(vec![
        ("meta", meta.clone()),
        ("run", run_record.cloned().unwrap_or(PValue::Null)),
        ("verdict", verdict),
        (
            "cap_summaries",
            PValue::obj(vec![("kernel", kernel_last), ("compile_ml", compile_last)]),
        ),
        ("timed_hol", timed_hol_obj),
        ("timed_tactic", timed_tactic_obj),
        ("prof", PValue::Arr(timed.prof.into_iter().collect())),
        ("cpu_time_lines", cpu_time_lines),
        ("xtrace", xtrace),
    ])
}

fn event_f64(event: Option<&PValue>, field: &str) -> Option<f64> {
    event.and_then(|evt| pv_get_f64(evt, field))
}

pub fn summarize(report: &mut PValue) -> &mut PValue {
    let xt = report.get("xtrace").cloned().unwrap_or(PValue::Null);
    let hol = report.get("timed_hol").cloned().unwrap_or(PValue::Null);
    let tt = report
        .get("timed_tactic")
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let mut buckets: Vec<(String, PValue)> = Vec::new();
    let mut push_bucket = |name: &str, value: Option<f64>| {
        buckets.push((
            name.to_string(),
            match value {
                Some(v) => PValue::Float(v),
                None => PValue::Null,
            },
        ));
    };
    let opt_event = |key: &str| -> Option<PValue> { xt.get(key).filter(|v| !v.is_null()).cloned() };
    let first = pv_get_f64(&xt, "first_ts");
    let build = opt_event("build_unit");
    let guard = opt_event("guard");
    let compile_mli = opt_event("compile_mli");
    let compile_ml = opt_event("compile_ml");
    let link = opt_event("link");
    let kernel_ev = opt_event("kernel");
    let adjudicator = opt_event("adjudicator");
    let cat_transcript = opt_event("cat_transcript");
    let kernel_end = event_f64(kernel_ev.as_ref(), "end");
    let kernel_start = event_f64(kernel_ev.as_ref(), "start");
    let build_start = event_f64(build.as_ref(), "start");
    let build_end = event_f64(build.as_ref(), "end");

    if let (Some(first), Some(build_start)) = (first, build_start) {
        push_bucket("shell_validation_before_build", Some(build_start - first));
    }
    if let Some(guard_evt) = guard.as_ref() {
        if pv_f64(guard_evt.get("end")).is_some() {
            let guard_span = span(Some(guard_evt));
            push_bucket("guard_invocation", guard_span);
            if let Some(build_start) = build_start {
                if let (Some(first), Some(guard_span)) = (first, guard_span) {
                    push_bucket(
                        "shell_validation_other",
                        Some(build_start - first - guard_span),
                    );
                }
            }
        }
    }
    if compile_mli.is_some() {
        push_bucket("compile_sealed_mli", span(compile_mli.as_ref()));
    }
    if compile_ml.is_some() {
        push_bucket("compile_sealed_ml", span(compile_ml.as_ref()));
    }
    if link.is_some() {
        push_bucket("link_sealed_exe", span(link.as_ref()));
    }
    if build.is_some() && build_end.is_some() && kernel_start.is_some() {
        push_bucket(
            "manifest_pre_kernel",
            Some(kernel_start.unwrap() - build_end.unwrap()),
        );
    }
    if kernel_ev.is_some() {
        push_bucket("kernel_xtrace_wall", span(kernel_ev.as_ref()));
    }
    let module_init_end = hol
        .get("module_init_end")
        .and_then(|v| v.get("epoch"))
        .and_then(PValue::as_f64);
    let define = hol
        .get("define_from_elf")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let decode = hol
        .get("arm_mk_exec_rule")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| PValue::obj(vec![]));
    let answer_start = pv_get_f64(&tt, "answer_start");
    let answer_end = pv_get_f64(&tt, "answer_end");
    let define_duration = pv_get_f64(&define, "duration_s");
    let decode_duration = pv_get_f64(&decode, "duration_s");

    if let (Some(kernel_start), Some(module_init_end)) = (kernel_start, module_init_end) {
        push_bucket(
            "environment_startup_and_helper_loading",
            Some(module_init_end - kernel_start),
        );
    }
    if define_duration.is_some() {
        push_bucket("hol_define_from_elf", define_duration);
    }
    if decode_duration.is_some() {
        push_bucket("hol_arm_mk_exec_rule_instruction_decode", decode_duration);
    }
    if let (Some(module_init_end), Some(answer_start)) = (module_init_end, answer_start) {
        let validation_total = answer_start - module_init_end;
        push_bucket("hol_validation_goal_setup_total", Some(validation_total));
        let sub = define_duration.unwrap_or(0.0) + decode_duration.unwrap_or(0.0);
        push_bucket(
            "hol_validation_statement_goal_residual",
            Some(validation_total - sub),
        );
    }
    if let (Some(answer_start), Some(tactic_entry)) =
        (answer_start, pv_get_f64(&tt, "tactic_entry"))
    {
        push_bucket(
            "hol_tactic_helper_lemma_setup",
            Some(tactic_entry - answer_start),
        );
    }
    if let (Some(main_begin), Some(before_acc)) = (
        pv_get_f64(&tt, "main_tactic_begin"),
        pv_get_f64(&tt, "before_accsteps"),
    ) {
        push_bucket("hol_goal_intro_digitize", Some(before_acc - main_begin));
    }
    if let (Some(before_acc), Some(after_acc)) = (
        pv_get_f64(&tt, "before_accsteps"),
        pv_get_f64(&tt, "after_accsteps"),
    ) {
        push_bucket(
            "hol_symbolic_simulation_instruction_effects",
            Some(after_acc - before_acc),
        );
    }
    if let (Some(after_acc), Some(attempt_begin_rec)) = (
        pv_get_f64(&tt, "after_accsteps"),
        pv_get_f64(&tt, "attempt_begin_recurrence"),
    ) {
        push_bucket(
            "hol_final_state_rewrite",
            Some(attempt_begin_rec - after_acc),
        );
    }
    if let (Some(begin), Some(end)) = (
        pv_get_f64(&tt, "attempt_begin_recurrence"),
        pv_get_f64(&tt, "attempt_end_recurrence"),
    ) {
        push_bucket(
            "hol_recurrence_arithmetic_proof_construction",
            Some(end - begin),
        );
    }
    if let (Some(end_rec), Some(begin_corr)) = (
        pv_get_f64(&tt, "attempt_end_recurrence"),
        pv_get_f64(&tt, "attempt_begin_correction"),
    ) {
        push_bucket("hol_branch_switch", Some(begin_corr - end_rec));
    }
    if let (Some(begin), Some(end)) = (
        pv_get_f64(&tt, "attempt_begin_correction"),
        pv_get_f64(&tt, "attempt_end_correction"),
    ) {
        push_bucket(
            "hol_correction_arithmetic_proof_construction",
            Some(end - begin),
        );
    }
    if let (Some(end_corr), Some(answer_end)) =
        (pv_get_f64(&tt, "attempt_end_correction"), answer_end)
    {
        push_bucket(
            "hol_final_kernel_justification_reconstruction",
            Some(answer_end - end_corr),
        );
    }
    if let (Some(start), Some(end)) = (answer_start, answer_end) {
        push_bucket("hol_tactic_total", Some(end - start));
    }
    if let (Some(end), Some(kernel_end)) = (answer_end, kernel_end) {
        push_bucket(
            "kernel_final_residual_verdict_serialization",
            Some(kernel_end - end),
        );
    }
    if let (Some(kernel_end), Some(adj_start)) =
        (kernel_end, event_f64(adjudicator.as_ref(), "start"))
    {
        push_bucket(
            "post_kernel_shell_before_adjudicator",
            Some(adj_start - kernel_end),
        );
        if let Some(cat_evt) = cat_transcript.as_ref() {
            let cat_span = span(Some(cat_evt));
            push_bucket("evidence_transcript_echo_cat", cat_span);
            if let Some(cat_span) = cat_span {
                push_bucket(
                    "post_kernel_evidence_manifest_binding",
                    Some(adj_start - kernel_end - cat_span),
                );
            }
        }
    }
    if adjudicator.is_some() {
        push_bucket("adjudicator_replay", span(adjudicator.as_ref()));
    }

    if let PValue::Obj(members) = &tt {
        let mut timeline: Vec<(String, f64)> = members
            .iter()
            .filter(|(name, _)| !name.starts_with("linear_") && name != "lemmas_setup_done")
            .filter_map(|(name, value)| value.as_f64().map(|ts| (name.clone(), ts)))
            .collect();
        timeline.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let mut subphases: Vec<(String, PValue)> = Vec::new();
        for pair in timeline.windows(2) {
            let key = format!("{}->{}", pair[0].0, pair[1].0);
            let value = PValue::Float(pair[1].1 - pair[0].1);
            if let Some(existing) = subphases.iter_mut().find(|(k, _)| *k == key) {
                existing.1 = value;
            } else {
                subphases.push((key, value));
            }
        }
        report.set("tactic_marker_spans", PValue::Obj(subphases));
    }
    report.set("buckets", PValue::Obj(buckets));
    let prof = report
        .get("prof")
        .and_then(PValue::as_arr)
        .map(|items| items.to_vec())
        .unwrap_or_default();
    if !prof.is_empty() {
        let mut by_tag: BTreeMap<String, PValue> = BTreeMap::new();
        for entry in &prof {
            if let Some(tag) = entry.get_str("tag") {
                by_tag.insert(tag.to_string(), entry.clone());
            }
        }
        let first_entry = by_tag
            .get("tactic_entry")
            .cloned()
            .unwrap_or_else(|| prof[0].clone());
        let last_entry = by_tag
            .get("correction_done")
            .cloned()
            .unwrap_or_else(|| prof[prof.len() - 1].clone());
        let max_i = |key: &str| -> i64 {
            prof.iter()
                .filter_map(|p| p.get(key).and_then(PValue::as_i64))
                .max()
                .unwrap_or(0)
        };
        let gc_stats = PValue::obj(vec![
            ("probes", PValue::Int(prof.len() as i64)),
            ("peak_vmhwm_kb", PValue::Int(max_i("vmhwm_kb"))),
            (
                "first_tag",
                PValue::Str(first_entry.get_str("tag").unwrap_or("").to_string()),
            ),
            (
                "last_tag",
                PValue::Str(last_entry.get_str("tag").unwrap_or("").to_string()),
            ),
            (
                "first_minor_words",
                PValue::Int(first_entry.get_i64("minor_words").unwrap_or(0)),
            ),
            (
                "last_minor_words",
                PValue::Int(last_entry.get_i64("minor_words").unwrap_or(0)),
            ),
            (
                "first_major_words",
                PValue::Int(first_entry.get_i64("major_words").unwrap_or(0)),
            ),
            (
                "last_major_words",
                PValue::Int(last_entry.get_i64("major_words").unwrap_or(0)),
            ),
            (
                "first_heap_words",
                PValue::Int(first_entry.get_i64("heap_words").unwrap_or(0)),
            ),
            (
                "last_heap_words",
                PValue::Int(last_entry.get_i64("heap_words").unwrap_or(0)),
            ),
            ("peak_heap_words", PValue::Int(max_i("heap_words"))),
            ("peak_top_heap_words", PValue::Int(max_i("top_heap_words"))),
        ]);
        report.set("gc_stats", gc_stats);
    }
    report
}

pub fn write_report(workdir: &Path, report: &PValue) -> Result<(), String> {
    let path = workdir.join("profile-report.json");
    let text = format!("{}\n", report.dumps_pretty(2, true, true));
    write_text(&path, &text)?;
    println!("profile_sealed_check: wrote {}", path.display());
    println!("profile_sealed_check: measured buckets (s):");
    if let Some(PValue::Obj(buckets)) = report.get("buckets") {
        for (key, value) in buckets {
            if value.is_null() {
                println!("  {key}: UNMEASURED");
            } else if let Some(number) = value.as_f64() {
                println!("  {key}: {number:.3}");
            } else {
                println!("  {key}: {value_text}", value_text = pv_str_display(value));
            }
        }
    }
    let verdict = report.get("verdict").cloned().unwrap_or(PValue::Null);
    let checked = verdict.get_bool("checked").unwrap_or(false);
    let run_rc = report
        .get("run")
        .filter(|v| matches!(v, PValue::Obj(members) if !members.is_empty()))
        .and_then(|run| run.get("rc"))
        .map(|v| pv_str_display(v))
        .unwrap_or_else(|| "None".to_string());
    println!(
        "profile_sealed_check: verdict_checked={} rc={run_rc}",
        if checked { "True" } else { "False" }
    );
    if let Some(line) = verdict.get_str("verdict_line") {
        if !line.is_empty() {
            println!("profile_sealed_check: {line}");
        }
    }
    if let Some(line) = verdict.get_str("checked_verdict") {
        if !line.is_empty() {
            println!("profile_sealed_check: {line}");
        }
    }
    Ok(())
}

fn pv_str_display(value: &PValue) -> String {
    match value {
        PValue::Null => "None".to_string(),
        PValue::Bool(true) => "True".to_string(),
        PValue::Bool(false) => "False".to_string(),
        PValue::Int(n) => n.to_string(),
        PValue::UInt(n) => n.to_string(),
        PValue::Float(n) => py_float_repr(*n),
        PValue::Str(text) => text.clone(),
        other => format!("{other:?}"),
    }
}

fn child_rusage() -> (f64, f64, i64) {
    #[cfg(unix)]
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_CHILDREN, &mut usage) == 0 {
            let user = usage.ru_utime.tv_sec as f64 + usage.ru_utime.tv_usec as f64 / 1e6;
            let system = usage.ru_stime.tv_sec as f64 + usage.ru_stime.tv_usec as f64 / 1e6;
            (user, system, usage.ru_maxrss as i64)
        } else {
            (0.0, 0.0, 0)
        }
    }
    #[cfg(not(unix))]
    {
        (0.0, 0.0, 0)
    }
}

#[derive(Default)]
struct Args {
    workdir: Option<String>,
    library_dir: Option<String>,
    cap: Option<String>,
    timeout: Option<i64>,
    check_instrumentation: bool,
    parse_only: bool,
}

fn parse_args(argv: &[String]) -> Result<Option<Args>, String> {
    let mut args = Args::default();
    let mut i = 0usize;
    while i < argv.len() {
        let arg = argv[i].as_str();
        if arg == "-h" || arg == "--help" {
            println!(
                "usage: profile_sealed_check.py [-h] [--workdir WORKDIR]\n\
                                   [--library-dir LIBRARY_DIR] [--cap CAP]\n\
                                   [--timeout TIMEOUT] [--check-instrumentation]\n\
                                   [--parse-only]"
            );
            return Ok(None);
        }
        if arg == "--check-instrumentation" {
            args.check_instrumentation = true;
            i += 1;
            continue;
        }
        if arg == "--parse-only" {
            args.parse_only = true;
            i += 1;
            continue;
        }
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg, None),
        };
        let mut take = |i: &mut usize| -> Result<String, String> {
            match &inline {
                Some(value) => Ok(value.clone()),
                None => {
                    let value = argv
                        .get(*i + 1)
                        .cloned()
                        .ok_or_else(|| format!("argument {flag}: expected one argument"))?;
                    *i += 1;
                    Ok(value)
                }
            }
        };
        match flag {
            "--workdir" => args.workdir = Some(take(&mut i)?),
            "--library-dir" => args.library_dir = Some(take(&mut i)?),
            "--cap" => args.cap = Some(take(&mut i)?),
            "--timeout" => {
                let value = take(&mut i)?;
                args.timeout =
                    Some(value.trim().parse::<i64>().map_err(|_| {
                        format!("argument --timeout: invalid int value: '{value}'")
                    })?);
            }
            other => return Err(format!("unrecognized arguments: {other}")),
        }
        i += 1;
    }
    Ok(Some(args))
}

fn read_pv_file(path: &Path) -> Result<PValue, String> {
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let doc = json::parse_exact(&bytes)?;
    Ok(PValue::from_json(&doc))
}

pub fn run_cli(argv: &[String]) -> i32 {
    let root = root_abs();
    let args = match parse_args(argv) {
        Ok(Some(args)) => args,
        Ok(None) => return 0,
        Err(error) => {
            eprintln!("profile_sealed_check: error: {error}");
            return 2;
        }
    };
    let workdir = gov_util::realpath_py(
        &args
            .workdir
            .clone()
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join(".bench/t111116/profile_run")),
    );
    if let Err(error) = fs::create_dir_all(&workdir) {
        eprintln!("profile_sealed_check: {error}");
        return 1;
    }
    if args.check_instrumentation {
        let answer = match instrument_answer() {
            Ok(answer) => answer,
            Err(error) => {
                eprintln!("profile_sealed_check: {error}");
                return 1;
            }
        };
        let _ = write_text(&workdir.join("profile_answer.preview.tactic"), &answer);
        let _ = write_text(&workdir.join("tek_probe.preview.ml"), PROBE_SOURCE);
        let meta = PValue::obj(vec![
            (
                "profile_answer_sha256",
                PValue::Str(sha256_bytes(answer.as_bytes())),
            ),
            (
                "profile_answer_bytes",
                PValue::Int(answer.as_bytes().len() as i64),
            ),
            (
                "commitment",
                PValue::Str("instrumentation-only preview; no capture run".into()),
            ),
        ]);
        let text = format!("{}\n", meta.dumps_pretty(2, true, true));
        let _ = write_text(&workdir.join("instrumentation-check.json"), &text);
        println!("{}", meta.dumps_pretty(2, true, true));
        return 0;
    }
    if args.parse_only {
        let meta_path = workdir.join("meta.json");
        let meta = if meta_path.is_file() {
            match read_pv_file(&meta_path) {
                Ok(doc) => doc,
                Err(error) => {
                    eprintln!("profile_sealed_check: {error}");
                    return 1;
                }
            }
        } else {
            PValue::obj(vec![])
        };
        let run_path = workdir.join("run.json");
        let run_record = if run_path.is_file() {
            match read_pv_file(&run_path) {
                Ok(doc) => Some(doc),
                Err(error) => {
                    eprintln!("profile_sealed_check: {error}");
                    return 1;
                }
            }
        } else {
            None
        };
        let mut report = build_report(&workdir, run_record.as_ref(), &meta);
        summarize(&mut report);
        if let Err(error) = write_report(&workdir, &report) {
            eprintln!("profile_sealed_check: {error}");
            return 1;
        }
        return 0;
    }
    let profile_answer_text = match instrument_answer() {
        Ok(answer) => answer,
        Err(error) => {
            eprintln!("profile_sealed_check: {error}");
            return 1;
        }
    };
    let profile_answer = workdir.join("profile_answer.tactic");
    if let Err(error) = write_text(&profile_answer, &profile_answer_text) {
        eprintln!("profile_sealed_check: {error}");
        return 1;
    }
    let prof_lib = workdir.join("prof_lib");
    let library_dir = args
        .library_dir
        .clone()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".bench/xcii657/gen_lib"));
    let cap = args.cap.clone().unwrap_or_else(|| "16G".into());
    let timeout = args.timeout.unwrap_or(1200);
    let (before_user, before_system, _before_rss) = child_rusage();
    let lib_record = match prepare_library(&root, &library_dir, &prof_lib, true, &cap, timeout) {
        Ok(record) => record,
        Err(error) => {
            eprintln!("profile_sealed_check: {error}");
            return 1;
        }
    };
    let default_answer = root.join("research/dev-corpus/mont/montmul_n4_base.tactic");
    let default_statement = root.join("research/dev-corpus/mont/query_montmul_n4.txt");
    let default_object = root.join("research/dev-corpus/mont/bignum_montmul_dev_n4.o");
    let default_manifest = root.join("research/dev-corpus/mont/sealed-manifest.json");
    let meta = PValue::obj(vec![
        ("task", PValue::Str(DEFAULT_TASK.into())),
        ("library_source", PValue::Str(path_string(&library_dir))),
        (
            "library_files",
            lib_record.get("files").cloned().unwrap_or(PValue::Null),
        ),
        (
            "probe_compile",
            lib_record.get("compile").cloned().unwrap_or(PValue::Null),
        ),
        ("profile_answer", PValue::Str(path_string(&profile_answer))),
        (
            "profile_answer_sha256",
            PValue::Str(sha256_bytes(profile_answer_text.as_bytes())),
        ),
        (
            "profile_answer_bytes",
            PValue::Int(profile_answer_text.as_bytes().len() as i64),
        ),
        ("base_answer", PValue::Str(path_string(&default_answer))),
        (
            "base_answer_sha256",
            PValue::Str(sha256_file(&default_answer).unwrap_or_default()),
        ),
        ("statement", PValue::Str(path_string(&default_statement))),
        (
            "statement_sha256",
            PValue::Str(sha256_file(&default_statement).unwrap_or_default()),
        ),
        ("object", PValue::Str(path_string(&default_object))),
        (
            "object_sha256",
            PValue::Str(sha256_file(&default_object).unwrap_or_default()),
        ),
        ("manifest", PValue::Str(path_string(&default_manifest))),
        (
            "manifest_sha256",
            PValue::Str(sha256_file(&default_manifest).unwrap_or_default()),
        ),
        ("cap", PValue::Str(cap.clone())),
        ("inner_timeout_s", PValue::Int(timeout)),
    ]);
    let mut run_record = match run_capture(
        &root,
        &workdir,
        &prof_lib,
        &profile_answer,
        &default_manifest,
        &cap,
        timeout,
    ) {
        Ok(record) => record,
        Err(error) => {
            eprintln!("profile_sealed_check: {error}");
            return 1;
        }
    };
    let (after_user, after_system, after_rss) = child_rusage();
    run_record.set(
        "children_rusage",
        PValue::obj(vec![
            ("user_s", PValue::Float(after_user - before_user)),
            ("system_s", PValue::Float(after_system - before_system)),
            ("maxrss_kb", PValue::Int(after_rss)),
        ]),
    );
    let _ = write_text(
        &workdir.join("meta.json"),
        &format!("{}\n", meta.dumps_pretty(2, true, true)),
    );
    let _ = write_text(
        &workdir.join("run.json"),
        &format!("{}\n", run_record.dumps_pretty(2, true, true)),
    );
    let mut report = build_report(&workdir, Some(&run_record), &meta);
    summarize(&mut report);
    if let Err(error) = write_report(&workdir, &report) {
        eprintln!("profile_sealed_check: {error}");
        return 1;
    }
    let rc_ok = run_record.get_i64("rc") == Some(0);
    let checked = report
        .get("verdict")
        .and_then(|v| v.get_bool("checked"))
        .unwrap_or(false);
    if rc_ok && checked {
        0
    } else {
        1
    }
}

pub fn _unused_write(mut handle: impl Write) {
    let _ = handle.write_all(b"");
}
