//! Small native helpers replacing inline Python in active shell wrappers
//! (T11.131.8a). **Not on the verdict path.**
//!
//! Subcommands:
//! * `problem-query --problems PATH --task TASK --out PATH` — extract the
//!   verbatim `query` field for a task from `.bench/problems.json`.
//! * `csv-field --csv PATH --task TASK --field FIELD [--fallback FIELD]
//!   [--trim-lower]` — print the first matching row's field.
//! * `barrier-log init --log PATH --cwd DIR --command TEXT` — create the
//!   sealed-readbarrier JSON log from the `RB_*` environment variables.
//! * `barrier-log validate --log PATH` — parse-check a barrier log.
//! * `barrier-log set-exit --log PATH --rc N` — record the command exit status.
//! * `json-set --input PATH --output PATH --key DOTTED --value TEXT
//!   [--indent N]` — mutate one JSON string field (self-test fixtures).

use std::env;
use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::tools::csv;
use crate::tools::gov_util;
use crate::tools::kernel_library_support;
use crate::tools::measurement_util::PValue;
use crate::tools::provenance_script;
use crate::tools::py_json::{self, ParseOptions, J};
use crate::tools::sha256;

const USAGE: &str = "usage: script_support <problem-query|csv-field|barrier-log|json-set|net-probe|kernel-compare|kernel-generation-check|provenance-figures|provenance-profiles|residual-prefix|remove-linenum-dirs|sealed-jail-manifest-info|sealed-jail-guard-info|sealed-jail-attest|synthetic-compiler> ...";

fn option(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == key)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn flag(args: &[String], key: &str) -> bool {
    args.iter().any(|arg| arg == key)
}

fn problem_query(args: &[String]) -> i32 {
    let Some(problems) = option(args, "--problems") else {
        eprintln!("script_support: problem-query needs --problems");
        return 2;
    };
    let Some(task) = option(args, "--task") else {
        eprintln!("script_support: problem-query needs --task");
        return 2;
    };
    let Some(out) = option(args, "--out") else {
        eprintln!("script_support: problem-query needs --out");
        return 2;
    };
    let bytes = match fs::read(&problems) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("script_support: cannot read {problems}: {error}");
            return 1;
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let document = match py_json::parse(&text, ParseOptions::relaxed()) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("script_support: cannot parse {problems}: {error:?}");
            return 1;
        }
    };
    let Some(entry) = document.get(&task) else {
        eprintln!("script_support: no query field for {task} in {problems}");
        return 1;
    };
    let Some(query) = entry.get("query").and_then(J::as_str) else {
        eprintln!("script_support: no query field for {task} in {problems}");
        return 1;
    };
    if let Err(error) = fs::write(&out, query) {
        eprintln!("script_support: cannot write {out}: {error}");
        return 1;
    }
    0
}

fn csv_field(args: &[String]) -> i32 {
    let Some(path) = option(args, "--csv") else {
        eprintln!("script_support: csv-field needs --csv");
        return 2;
    };
    let Some(task) = option(args, "--task") else {
        eprintln!("script_support: csv-field needs --task");
        return 2;
    };
    let Some(field) = option(args, "--field") else {
        eprintln!("script_support: csv-field needs --field");
        return 2;
    };
    let fallback = option(args, "--fallback");
    let trim_lower = flag(args, "--trim-lower");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("script_support: cannot read {path}: {error}");
            return 1;
        }
    };
    let rows = match csv::parse(&text) {
        Ok(rows) => rows,
        Err(error) => {
            eprintln!("script_support: cannot parse {path}: {error}");
            return 1;
        }
    };
    let Some((header, body)) = rows.split_first() else {
        return 0;
    };
    let column = |name: &str| header.iter().position(|col| col == name);
    let Some(task_index) = column("task") else {
        eprintln!("script_support: {path} has no task column");
        return 1;
    };
    for row in body {
        if row.get(task_index).map(String::as_str) != Some(task.as_str()) {
            continue;
        }
        let mut value = column(&field)
            .and_then(|index| row.get(index))
            .cloned()
            .unwrap_or_default();
        if value.is_empty() {
            if let Some(fallback) = &fallback {
                if let Some(index) = column(fallback) {
                    value = row.get(index).cloned().unwrap_or_default();
                }
            }
        }
        if trim_lower {
            value = value.trim().to_ascii_lowercase();
        }
        println!("{value}");
        return 0;
    }
    0
}

fn env_lines(name: &str) -> Vec<String> {
    env::var(name)
        .unwrap_or_default()
        .split('\n')
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn env_maybe(name: &str) -> J {
    match env::var(name) {
        Ok(value) if !value.is_empty() => J::Str(value),
        _ => J::Null,
    }
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

fn utc_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn barrier_log(args: &[String]) -> i32 {
    let Some(action) = args.first().map(String::as_str) else {
        eprintln!("script_support: barrier-log needs init|validate|set-exit");
        return 2;
    };
    match action {
        "init" => {
            let Some(log) = option(args, "--log") else {
                eprintln!("script_support: barrier-log init needs --log");
                return 2;
            };
            let Some(cwd) = option(args, "--cwd") else {
                eprintln!("script_support: barrier-log init needs --cwd");
                return 2;
            };
            let Some(command) = option(args, "--command") else {
                eprintln!("script_support: barrier-log init needs --command");
                return 2;
            };
            let now = utc_now();
            let lines =
                |name: &str| -> J { J::Arr(env_lines(name).into_iter().map(J::Str).collect()) };
            let document = J::obj(vec![
                ("barrier", J::str("bubblewrap")),
                ("bwrap", J::str(env::var("RB_BWRAP").unwrap_or_default())),
                (
                    "bwrap_sha256",
                    J::str(env::var("RB_BWRAP_SHA").unwrap_or_default()),
                ),
                ("cwd", J::str(cwd)),
                ("command", J::str(command)),
                ("allow", lines("RB_ALLOW")),
                ("allow_rw", lines("RB_ALLOW_RW")),
                ("deny", lines("RB_DENY")),
                ("system_binds", lines("RB_SYSTEM_BINDS")),
                ("manifest", env_maybe("RB_MANIFEST")),
                ("manifest_sha256", env_maybe("RB_MANIFEST_SHA")),
                ("launched_utc", J::str(now.clone())),
                ("utc", J::str(now)),
            ]);
            let mut text = document.dumps_pretty(1, true, true);
            text.push('\n');
            if let Err(error) = fs::write(&log, text) {
                eprintln!("script_support: cannot write {log}: {error}");
                return 1;
            }
            0
        }
        "validate" => {
            let Some(log) = option(args, "--log") else {
                eprintln!("script_support: barrier-log validate needs --log");
                return 2;
            };
            match fs::read_to_string(&log)
                .map_err(|error| error.to_string())
                .and_then(|text| {
                    py_json::parse(&text, ParseOptions::relaxed())
                        .map_err(|error| format!("{error:?}"))
                }) {
                Ok(_) => 0,
                Err(error) => {
                    eprintln!("script_support: invalid JSON log {log}: {error}");
                    1
                }
            }
        }
        "set-exit" => {
            let Some(log) = option(args, "--log") else {
                eprintln!("script_support: barrier-log set-exit needs --log");
                return 2;
            };
            let Some(rc) = option(args, "--rc").and_then(|value| value.parse::<i64>().ok()) else {
                eprintln!("script_support: barrier-log set-exit needs an integer --rc");
                return 2;
            };
            let text = match fs::read_to_string(&log) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("script_support: cannot read {log}: {error}");
                    return 1;
                }
            };
            let mut document = match py_json::parse(&text, ParseOptions::relaxed()) {
                Ok(document) => document,
                Err(error) => {
                    eprintln!("script_support: invalid JSON log {log}: {error:?}");
                    return 1;
                }
            };
            if !matches!(document, J::Obj(_)) {
                eprintln!("script_support: barrier log is not a JSON object: {log}");
                return 1;
            }
            document.insert("exit_status", J::int(rc));
            let mut out = document.dumps_pretty(1, true, true);
            out.push('\n');
            if let Err(error) = fs::write(&log, out) {
                eprintln!("script_support: cannot write {log}: {error}");
                return 1;
            }
            0
        }
        "inspect" => {
            let Some(log) = option(args, "--log") else {
                eprintln!("script_support: barrier-log inspect needs --log");
                return 2;
            };
            let show_keys = flag(args, "--keys");
            let text = match fs::read_to_string(&log) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("script_support: cannot read {log}: {error}");
                    return 1;
                }
            };
            let document = match py_json::parse(&text, ParseOptions::relaxed()) {
                Ok(document) => document,
                Err(error) => {
                    eprintln!("script_support: invalid JSON log {log}: {error:?}");
                    return 1;
                }
            };
            let J::Obj(members) = &document else {
                eprintln!("script_support: barrier log is not a JSON object: {log}");
                return 1;
            };
            let Some((_, exit_status)) = members.iter().find(|(key, _)| key == "exit_status")
            else {
                eprintln!("script_support: barrier log has no exit_status: {log}");
                return 1;
            };
            println!("exit_status = {}", exit_status.py_str());
            if show_keys {
                let mut keys: Vec<String> = members.iter().map(|(key, _)| key.clone()).collect();
                keys.sort();
                println!("keys = {}", gov_util::py_list_repr(&keys));
            }
            0
        }
        other => {
            eprintln!("script_support: unknown barrier-log action {other}");
            2
        }
    }
}

fn set_nested(value: &mut J, path: &[&str], replacement: J) -> Result<(), String> {
    if path.is_empty() {
        *value = replacement;
        return Ok(());
    }
    let key = path[0];
    let J::Obj(members) = value else {
        return Err(format!("not a JSON object at {key}"));
    };
    let Some((_, child)) = members.iter_mut().find(|(name, _)| name == key) else {
        return Err(format!("missing JSON key {key}"));
    };
    if path.len() == 1 {
        *child = replacement;
        Ok(())
    } else {
        set_nested(child, &path[1..], replacement)
    }
}

fn json_set(args: &[String]) -> i32 {
    let Some(input) = option(args, "--input") else {
        eprintln!("script_support: json-set needs --input");
        return 2;
    };
    let Some(output) = option(args, "--output") else {
        eprintln!("script_support: json-set needs --output");
        return 2;
    };
    let Some(key) = option(args, "--key") else {
        eprintln!("script_support: json-set needs --key");
        return 2;
    };
    let Some(value) = option(args, "--value") else {
        eprintln!("script_support: json-set needs --value");
        return 2;
    };
    let indent = option(args, "--indent")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(2);
    let text = match fs::read_to_string(&input) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("script_support: cannot read {input}: {error}");
            return 1;
        }
    };
    let mut document = match py_json::parse(&text, ParseOptions::relaxed()) {
        Ok(document) => document,
        Err(error) => {
            eprintln!("script_support: cannot parse {input}: {error:?}");
            return 1;
        }
    };
    let path: Vec<&str> = key.split('.').collect();
    if let Err(error) = set_nested(&mut document, &path, J::str(value)) {
        eprintln!("script_support: {error}");
        return 1;
    }
    let output_text = if indent == 0 {
        document.dumps_default(false)
    } else {
        document.dumps_pretty(indent, false, true)
    };
    match fs::write(&output, output_text) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("script_support: cannot write {output}: {error}");
            1
        }
    }
}

fn net_probe(args: &[String]) -> i32 {
    let Some(action) = args.first().map(String::as_str) else {
        eprintln!("script_support: net-probe needs connect|dns");
        return 2;
    };
    let rest = &args[1..];
    match action {
        "connect" => {
            let Some(host) = option(rest, "--host") else {
                eprintln!("script_support: net-probe connect needs --host");
                return 2;
            };
            let Some(port) = option(rest, "--port").and_then(|value| value.parse::<u16>().ok())
            else {
                eprintln!("script_support: net-probe connect needs an integer --port");
                return 2;
            };
            let timeout = option(rest, "--timeout")
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(3);
            let host_port = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]:{port}")
            } else {
                format!("{host}:{port}")
            };
            let address: SocketAddr = match host_port.parse() {
                Ok(address) => address,
                Err(error) => {
                    eprintln!("net-probe: invalid address {host_port}: {error}");
                    return 1;
                }
            };
            match TcpStream::connect_timeout(&address, Duration::from_secs(timeout)) {
                Ok(_) => 0,
                Err(error) => {
                    eprintln!("net-probe: connect {address} failed: {error}");
                    1
                }
            }
        }
        "dns" => {
            let Some(host) = option(rest, "--host") else {
                eprintln!("script_support: net-probe dns needs --host");
                return 2;
            };
            match (host.as_str(), 0u16).to_socket_addrs() {
                Ok(addresses) => {
                    let mut resolved = None;
                    for address in addresses {
                        if address.is_ipv4() {
                            resolved = Some(address.ip().to_string());
                            break;
                        }
                        if resolved.is_none() {
                            resolved = Some(address.ip().to_string());
                        }
                    }
                    match resolved {
                        Some(ip) => {
                            println!("{ip}");
                            0
                        }
                        None => {
                            eprintln!("net-probe: dns {host} returned no addresses");
                            1
                        }
                    }
                }
                Err(error) => {
                    eprintln!("net-probe: dns {host} failed: {error}");
                    1
                }
            }
        }
        other => {
            eprintln!("script_support: unknown net-probe action {other}");
            2
        }
    }
}

fn strip_ws(text: &str) -> &str {
    text.trim_start_matches(char::is_whitespace)
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn line_is_target(line: &str, theorem: &str) -> bool {
    let Some(rest) = line.strip_prefix("let") else {
        return false;
    };
    let rest = strip_ws(rest);
    if rest.is_empty() || !rest.starts_with(theorem) {
        return false;
    }
    let rest = strip_ws(&rest[theorem.len()..]);
    let Some(rest) = rest.strip_prefix('=') else {
        return false;
    };
    let rest = strip_ws(rest);
    let rest = if rest.starts_with("time") {
        let after_time = &rest[4..];
        let after_ws = strip_ws(after_time);
        if after_ws.len() < after_time.len() {
            after_ws
        } else {
            rest
        }
    } else {
        rest
    };
    let Some(after_prove) = rest.strip_prefix("prove") else {
        return false;
    };
    match after_prove.chars().next() {
        Some(ch) => !is_word_char(ch),
        None => true,
    }
}

/// Return the quoted path for a `needs "path" ;;` line, if the line matches
/// the anchored grammar used by the old inline prefix extractor.
fn parse_needs_line(line: &str) -> Option<&str> {
    let rest = strip_ws(line);
    let rest = rest.strip_prefix("needs")?;
    let after_ws = strip_ws(rest);
    if after_ws.len() == rest.len() {
        return None;
    }
    let rest = after_ws.strip_prefix('"')?;
    let quote = rest.find('"')?;
    let path = &rest[..quote];
    if path.is_empty() {
        return None;
    }
    let after = strip_ws(&rest[quote + 1..]);
    let after = after.strip_prefix(";;")?;
    if !strip_ws(after).is_empty() {
        return None;
    }
    Some(path)
}

const RESIDUAL_MODULI: [&str; 6] = ["p_25519", "p_256", "p_256k1", "p_384", "p_521", "p_sm2"];
const RESIDUAL_STRIP_NEEDS: [&str; 6] = [
    "arm/proofs/base.ml",
    "arm/proofs/consttime.ml",
    "arm/proofs/subroutine_signatures.ml",
    "x86/proofs/base.ml",
    "x86/proofs/consttime.ml",
    "x86/proofs/subroutine_signatures.ml",
];

fn line_is_modulus_definition(line: &str) -> bool {
    let rest = strip_ws(line);
    let Some(rest) = rest.strip_prefix("let") else {
        return false;
    };
    let after_ws = strip_ws(rest);
    if after_ws.len() == rest.len() {
        return false;
    }
    for modulus in RESIDUAL_MODULI {
        let Some(rest) = after_ws.strip_prefix(modulus) else {
            continue;
        };
        let rest = strip_ws(rest);
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = strip_ws(rest);
        let Some(after) = rest.strip_prefix("new_definition") else {
            continue;
        };
        match after.chars().next() {
            Some(ch) if is_word_char(ch) => continue,
            _ => return true,
        }
    }
    false
}

fn residual_prefix(args: &[String]) -> i32 {
    let Some(proof) = option(args, "--proof") else {
        eprintln!("script_support: residual-prefix needs --proof");
        return 2;
    };
    let Some(theorem) = option(args, "--theorem") else {
        eprintln!("script_support: residual-prefix needs --theorem");
        return 2;
    };
    let Some(out) = option(args, "--out") else {
        eprintln!("script_support: residual-prefix needs --out");
        return 2;
    };
    let bytes = match fs::read(&proof) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("prefix: cannot read {proof}: {error}");
            return 1;
        }
    };
    let normalized = String::from_utf8_lossy(&bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let lines: Vec<&str> = normalized.split_inclusive('\n').collect();
    let hits: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line_is_target(line, &theorem))
        .map(|(index, _)| index)
        .collect();
    if hits.len() != 1 {
        eprintln!("prefix: {theorem}: {} target lines", hits.len());
        return 3;
    }
    let mut kept: Vec<&str> = Vec::new();
    for line in &lines[..hits[0]] {
        if let Some(path) = parse_needs_line(line) {
            if !RESIDUAL_STRIP_NEEDS.contains(&path) {
                eprintln!("prefix: unexpected needs {}", gov_util::py_repr(path));
                return 4;
            }
            continue;
        }
        if line_is_modulus_definition(line) {
            if !line.trim_end_matches(char::is_whitespace).ends_with(";;") {
                eprintln!("prefix: multi-line modulus definition");
                return 5;
            }
            continue;
        }
        kept.push(line);
    }
    if let Err(error) = fs::write(&out, kept.concat()) {
        eprintln!("prefix: cannot write {out}: {error}");
        return 1;
    }
    0
}

fn remove_linenum_dirs(args: &[String]) -> i32 {
    let Some(input) = option(args, "--input") else {
        eprintln!("script_support: remove-linenum-dirs needs --input");
        return 2;
    };
    let Some(output) = option(args, "--output") else {
        eprintln!("script_support: remove-linenum-dirs needs --output");
        return 2;
    };
    let bytes = match fs::read(&input) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("remove-linenum-dirs: cannot read {input}: {error}");
            return 1;
        }
    };
    let normalized = String::from_utf8_lossy(&bytes)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut out = String::new();
    for line in normalized.split_inclusive('\n') {
        let mut replaced = false;
        if line.starts_with('#') {
            if let Some(space) = line.find(' ') {
                let number = &line[1..space];
                if !number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit()) {
                    out.push('\n');
                    replaced = true;
                }
            }
        }
        if !replaced {
            out.push_str(line);
        }
    }
    if let Err(error) = fs::write(&output, out) {
        eprintln!("remove-linenum-dirs: cannot write {output}: {error}");
        return 1;
    }
    0
}

fn read_j(path: &str) -> Result<J, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    py_json::parse(&text, ParseOptions::relaxed())
        .map_err(|error| format!("cannot parse {path}: {error:?}"))
}

fn json_str<'a>(value: &'a J, key: &str, context: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(J::as_str)
        .ok_or_else(|| format!("{context}: missing string key {key}"))
}

fn first_task_with_arch<'a>(document: &'a J, arch: &str) -> Result<&'a J, String> {
    let tasks = document
        .get("tasks")
        .and_then(J::as_arr)
        .ok_or_else(|| "manifest has no tasks array".to_string())?;
    tasks
        .iter()
        .find(|task| task.get("arch").and_then(J::as_str) == Some(arch))
        .ok_or_else(|| format!("manifest has no {arch} task"))
}

fn manifest_base(path: &str) -> std::path::PathBuf {
    let absolute = gov_util::abspath(Path::new(path));
    absolute
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("/"))
}

fn real_join(base: &Path, value: &str) -> String {
    gov_util::realpath_string(&base.join(value))
}

fn sealed_jail_manifest_info(args: &[String]) -> i32 {
    let Some(manifest) = option(args, "--manifest") else {
        eprintln!("script_support: sealed-jail-manifest-info needs --manifest");
        return 2;
    };
    let result = (|| -> Result<(), String> {
        let document = read_j(&manifest)?;
        let base = manifest_base(&manifest);
        let arm = first_task_with_arch(&document, "arm")?;
        let x86 = first_task_with_arch(&document, "x86")?;
        println!("{}", json_str(arm, "task", "arm")?);
        println!("{}", json_str(arm, "arch", "arm")?);
        println!("{}", real_join(&base, json_str(arm, "object_path", "arm")?));
        println!(
            "{}",
            real_join(&base, json_str(arm, "statement_path", "arm")?)
        );
        println!(
            "{}",
            real_join(&base, json_str(arm, "validation_proof_path", "arm")?)
        );
        println!(
            "{}",
            real_join(&base, json_str(x86, "validation_proof_path", "x86")?)
        );
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("sealed-jail-manifest-info: {error}");
            1
        }
    }
}

fn sealed_jail_guard_info(args: &[String]) -> i32 {
    let Some(guard_manifest) = option(args, "--guard-manifest") else {
        eprintln!("script_support: sealed-jail-guard-info needs --guard-manifest");
        return 2;
    };
    let Some(pop_manifest) = option(args, "--population-manifest") else {
        eprintln!("script_support: sealed-jail-guard-info needs --population-manifest");
        return 2;
    };
    let result = (|| -> Result<(), String> {
        let guard = read_j(&guard_manifest)?;
        let population = read_j(&pop_manifest)?;
        let base = manifest_base(&pop_manifest);
        let arm = first_task_with_arch(&population, "arm")?;
        println!("{}", json_str(&guard, "freeze_tag", "guard")?);
        println!("{}", json_str(arm, "task", "arm")?);
        println!("{}", json_str(arm, "arch", "arm")?);
        println!("{}", real_join(&base, json_str(arm, "object_path", "arm")?));
        println!(
            "{}",
            real_join(&base, json_str(arm, "statement_path", "arm")?)
        );
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("sealed-jail-guard-info: {error}");
            1
        }
    }
}

fn git_no_locks(repo: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn sealed_jail_attest(args: &[String]) -> i32 {
    let Some(repo) = option(args, "--repo") else {
        eprintln!("script_support: sealed-jail-attest needs --repo");
        return 2;
    };
    let Some(guard_manifest) = option(args, "--guard-manifest") else {
        eprintln!("script_support: sealed-jail-attest needs --guard-manifest");
        return 2;
    };
    let Some(pop_manifest) = option(args, "--population-manifest") else {
        eprintln!("script_support: sealed-jail-attest needs --population-manifest");
        return 2;
    };
    let Some(freeze_tag) = option(args, "--freeze-tag") else {
        eprintln!("script_support: sealed-jail-attest needs --freeze-tag");
        return 2;
    };
    let Some(out) = option(args, "--out") else {
        eprintln!("script_support: sealed-jail-attest needs --out");
        return 2;
    };
    let result = (|| -> Result<(), String> {
        let guard = read_j(&guard_manifest)?;
        let freeze_commit = json_str(&guard, "freeze_commit", "guard")?.to_string();
        let spec = format!("{freeze_tag}^{{commit}}");
        let resolved = git_no_locks(&repo, &["rev-parse", "--verify", &spec])?
            .trim()
            .to_lowercase();
        if resolved != freeze_commit {
            return Err(format!(
                "tag {} resolves to {resolved}, not {freeze_commit}",
                gov_util::py_repr(&freeze_tag)
            ));
        }
        let tools_tree_digest =
            crate::tools::guard::tools_tree_digest_at(Path::new(&repo), &freeze_commit)
                .map_err(|error| error.to_string())?;
        let mut emitters: Vec<(String, PValue)> = Vec::new();
        for (arch, rel) in [
            ("arm", "target/release/emit"),
            ("x86", "target/release/emit_x86"),
        ] {
            let digest = sha256::hex_file(&Path::new(&repo).join(rel))
                .map_err(|error| format!("cannot hash {rel}: {error}"))?;
            emitters.push((
                arch.to_string(),
                PValue::obj(vec![
                    ("path", PValue::Str(rel.to_string())),
                    ("sha256", PValue::Str(digest)),
                ]),
            ));
        }
        let digest_of = |path: &str| -> Result<String, String> {
            sha256::hex_file(Path::new(path))
                .map_err(|error| format!("cannot hash {path}: {error}"))
        };
        let rel_to_repo = |path: &str| -> String {
            gov_util::relpath(Path::new(path), Path::new(&repo))
                .to_string_lossy()
                .into_owned()
        };
        let document = PValue::obj(vec![
            (
                "protocol",
                PValue::Str("tekmerion-freeze-attestation".to_string()),
            ),
            ("version", PValue::Int(2)),
            (
                "manifest_path",
                PValue::Str(rel_to_repo(&guard_manifest)),
            ),
            ("manifest_sha256", PValue::Str(digest_of(&guard_manifest)?)),
            ("freeze_tag", PValue::Str(freeze_tag.clone())),
            ("freeze_commit", PValue::Str(freeze_commit.clone())),
            ("source_commit", PValue::Str(freeze_commit.clone())),
            ("tools_tree_digest", PValue::Str(tools_tree_digest)),
            (
                "population_manifest_path",
                PValue::Str(rel_to_repo(&pop_manifest)),
            ),
            (
                "population_manifest_sha256",
                PValue::Str(digest_of(&pop_manifest)?),
            ),
            ("emitters", PValue::Obj(emitters)),
            (
                "note",
                PValue::Str(
                    "selftest local fallback: tools/ is dirty and guard --attest needs a clean tree"
                        .to_string(),
                ),
            ),
        ]);
        let text = format!("{}\n", document.dumps_canonical(true));
        fs::write(&out, text).map_err(|error| format!("cannot write {out}: {error}"))?;
        Ok(())
    })();
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn synthetic_compiler(args: &[String]) -> i32 {
    let Some(arch) = option(args, "--arch") else {
        eprintln!("script_support: synthetic-compiler needs --arch");
        return 2;
    };
    let Some(object) = option(args, "--object") else {
        eprintln!("script_support: synthetic-compiler needs --object");
        return 2;
    };
    let Some(statement) = option(args, "--statement") else {
        eprintln!("script_support: synthetic-compiler needs --statement");
        return 2;
    };
    let Some(out) = option(args, "--out") else {
        eprintln!("script_support: synthetic-compiler needs --out");
        return 2;
    };
    if let Ok(runlog) = env::var("SYNTHETIC_RUNLOG") {
        if !runlog.is_empty() {
            let name = Path::new(&object)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let line = format!("RUN {arch} {name}\n");
            match fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&runlog)
                .and_then(|mut handle| handle.write_all(line.as_bytes()))
            {
                Ok(()) => {}
                Err(error) => {
                    eprintln!("synthetic-compiler: cannot append {runlog}: {error}");
                    return 1;
                }
            }
        }
    }
    let object_bytes = match fs::read(&object) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("synthetic-compiler: cannot read {object}: {error}");
            return 1;
        }
    };
    let statement_bytes = match fs::read(&statement) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("synthetic-compiler: cannot read {statement}: {error}");
            return 1;
        }
    };
    let contains = |haystack: &[u8], needle: &[u8]| -> bool {
        !needle.is_empty()
            && haystack
                .windows(needle.len())
                .any(|window| window == needle)
    };
    let digest = sha256::hex(&object_bytes);
    if env::var("SYNTHETIC_FORCE_PROVE")
        .ok()
        .as_deref()
        == Some("1")
    {
        let text = format!("synthetic-forced-answer arch={arch} sha256={digest}\n");
        if let Err(error) = fs::write(&out, text) {
            eprintln!("synthetic-compiler: cannot write {out}: {error}");
            return 1;
        }
        return 0;
    }
    if !object_bytes.starts_with(b"SEALED-SYNTHETIC-OBJECT v1\n") {
        eprintln!("refused: synthetic object header missing");
        return 1;
    }
    if !contains(&object_bytes, b"op=add") || !contains(&object_bytes, b"limbs=4") {
        eprintln!("refused: synthetic object is not a 4-limb add");
        return 1;
    }
    if !contains(&statement_bytes, b"statement=synthetic-add-4limb") {
        eprintln!("refused: specification does not state a 4-limb add");
        return 1;
    }
    if !contains(&statement_bytes, b"conclusion=correct") {
        eprintln!("refused: specification conclusion is not the canonical residue");
        return 1;
    }
    let text = format!("synthetic-answer arch={arch} sha256={digest}\n");
    if let Err(error) = fs::write(&out, text) {
        eprintln!("synthetic-compiler: cannot write {out}: {error}");
        return 1;
    }
    0
}

pub fn run(args: &[String]) -> i32 {
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let rest = &args[1..];
    match command {
        "problem-query" => problem_query(rest),
        "csv-field" => csv_field(rest),
        "barrier-log" => barrier_log(rest),
        "json-set" => json_set(rest),
        "net-probe" => net_probe(rest),
        "kernel-compare" => kernel_library_support::compare_section(rest),
        "kernel-generation-check" => kernel_library_support::check_generation(rest),
        "provenance-figures" => provenance_script::figures(rest),
        "provenance-profiles" => provenance_script::profiles(rest),
        "residual-prefix" => residual_prefix(rest),
        "remove-linenum-dirs" => remove_linenum_dirs(rest),
        "sealed-jail-manifest-info" => sealed_jail_manifest_info(rest),
        "sealed-jail-guard-info" => sealed_jail_guard_info(rest),
        "sealed-jail-attest" => sealed_jail_attest(rest),
        "synthetic-compiler" => synthetic_compiler(rest),
        "-h" | "--help" => {
            println!("{USAGE}");
            0
        }
        other => {
            eprintln!("script_support: unknown command {other}");
            eprintln!("{USAGE}");
            2
        }
    }
}
