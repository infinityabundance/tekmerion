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
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::csv;
use crate::tools::py_json::{self, ParseOptions, J};

const USAGE: &str = "usage: script_support <problem-query|csv-field|barrier-log|json-set> ...";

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
