//! `rss_sampler` — cgroup v2 memory.current sampler and summariser.
//!
//! Native Rust port of `tools/rss_sampler.py`. **Not on the verdict path.**

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::tools::measurement_util::{py_float_repr, py_round, read_json_str_py, PValue};

static STOPPING: AtomicBool = AtomicBool::new(false);

pub const SUMMARY_SCHEMA: &str = "tekmerion.rss-sample-summary/v1";

#[cfg(unix)]
extern "C" fn on_signal(_signum: i32) {
    STOPPING.store(true, Ordering::SeqCst);
}

/// Install SIGTERM/SIGINT stop handlers on Unix. Non-Unix has no POSIX signal
/// API; the sampler still stops on its stop file and on the loop deadline.
fn install_signal_handlers() {
    STOPPING.store(false, Ordering::SeqCst);
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGTERM, on_signal as *const () as usize);
        libc::signal(libc::SIGINT, on_signal as *const () as usize);
    }
}

fn os_error_text(error: &std::io::Error, path: &Path) -> String {
    let code = error.raw_os_error().unwrap_or(0);
    format!(
        "[Errno {code}] {}: '{}'",
        error_message(error),
        path.display()
    )
}

fn error_message(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        std::io::ErrorKind::AlreadyExists => "File exists".to_string(),
        _ => error.to_string(),
    }
}

/// Python `read_int`: strip whitespace and require all ASCII digits.
fn read_int(path: &Path) -> Result<u64, String> {
    let text = fs::read_to_string(path).map_err(|error| os_error_text(&error, path))?;
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(format!("not an unsigned integer: '{trimmed}'"));
    }
    trimmed
        .parse::<u64>()
        .map_err(|_| format!("not an unsigned integer: '{trimmed}'"))
}

fn read_cgroup(cgroup_dir: &Path) -> Result<(u64, Option<u64>), String> {
    let current = read_int(&cgroup_dir.join("memory.current"))?;
    let peak_path = cgroup_dir.join("memory.peak");
    let peak = if peak_path.exists() {
        read_int(&peak_path).ok()
    } else {
        None
    };
    Ok((current, peak))
}

fn write_sample(
    handle: &mut File,
    index: u64,
    start: Instant,
    cgroup_dir: &Path,
) -> Result<(), String> {
    let now_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let elapsed = start.elapsed().as_secs_f64().max(0.0);
    let (current, peak) = read_cgroup(cgroup_dir)?;
    let record = PValue::obj(vec![
        ("elapsed_s", PValue::Float(py_round(elapsed, 3))),
        ("epoch_s", PValue::Float(py_round(now_epoch, 3))),
        ("memory_current_bytes", PValue::uint(current)),
        (
            "memory_peak_bytes",
            match peak {
                Some(value) => PValue::uint(value),
                None => PValue::Null,
            },
        ),
        ("sample_index", PValue::uint(index)),
    ]);
    let line = format!("{}\n", record.dumps_compact(true, true));
    handle
        .write_all(line.as_bytes())
        .map_err(|error| error.to_string())?;
    handle.flush().map_err(|error| error.to_string())
}

struct SampleArgs {
    cgroup_dir: PathBuf,
    output: PathBuf,
    interval: String,
    ready_file: PathBuf,
    stop_file: PathBuf,
    done_file: Option<PathBuf>,
}

fn cmd_sample(args: &SampleArgs) -> i32 {
    let cgroup_dir = &args.cgroup_dir;
    let output = &args.output;
    let ready_file = &args.ready_file;
    let stop_file = &args.stop_file;
    let done_file = args.done_file.as_ref();
    let interval = match args.interval.parse::<f64>() {
        Ok(value) => value,
        Err(_) => {
            eprintln!("rss_sampler: interval must be a positive number");
            return 2;
        }
    };
    if !interval.is_finite() || interval <= 0.0 {
        eprintln!("rss_sampler: interval must be a positive number");
        return 2;
    }
    if let Err(error) = read_cgroup(cgroup_dir) {
        eprintln!("rss_sampler: REFUSE: cgroup memory.current unreadable: {error}");
        return 3;
    }
    let mut handle = match OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(output)
    {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!(
                "rss_sampler: REFUSE: cannot open rss log {}: {}",
                output.display(),
                os_error_text(&error, output)
            );
            return 3;
        }
    };
    install_signal_handlers();
    let start = Instant::now();
    let mut index: u64 = 0;
    let mut rc: i32 = 0;
    let result: Result<(), String> = (|| {
        write_sample(&mut handle, index, start, cgroup_dir)?;
        index += 1;
        fs::write(ready_file, "ready\n").map_err(|error| {
            // The caller prints a distinct REFUSE message for the ready file.
            format!("READY:{error}")
        })?;
        let mut next_sample = start.elapsed().as_secs_f64() + interval;
        while !STOPPING.load(Ordering::SeqCst) && !stop_file.exists() {
            let now = start.elapsed().as_secs_f64();
            if now >= next_sample {
                write_sample(&mut handle, index, start, cgroup_dir)?;
                index += 1;
                while next_sample <= now {
                    next_sample += interval;
                }
            } else {
                let delay = (next_sample - now).clamp(0.001, 0.05);
                std::thread::sleep(Duration::from_secs_f64(delay));
            }
        }
        write_sample(&mut handle, index, start, cgroup_dir)?;
        Ok(())
    })();
    if let Err(error) = result {
        if let Some(inner) = error.strip_prefix("READY:") {
            eprintln!("rss_sampler: REFUSE: cannot write ready file: {inner}");
            rc = 3;
        } else {
            eprintln!("rss_sampler: ERROR: sampling failed: {error}");
            rc = 4;
        }
    }
    drop(handle);
    if let Some(path) = done_file {
        let _ = fs::write(path, format!("done rc={rc}\n"));
    }
    rc
}

pub fn linear_slope(points: &[(f64, i64)]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let n = points.len() as f64;
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut sum_xx = 0.0f64;
    let mut sum_xy = 0.0f64;
    for (x, y) in points {
        let y = *y as f64;
        sum_x += *x;
        sum_y += y;
        sum_xx += *x * *x;
        sum_xy += *x * y;
    }
    let denom = n * sum_xx - sum_x * sum_x;
    if denom == 0.0 {
        return 0.0;
    }
    (n * sum_xy - sum_x * sum_y) / denom
}

fn parse_sample_line(line: &str) -> Result<(f64, f64, i64, Option<i64>), String> {
    let record = read_json_str_py(line).map_err(|error| format!("invalid JSON: {error}"))?;
    if record.as_obj().is_none() {
        return Err("sample is not an object".to_string());
    }
    for key in ["elapsed_s", "epoch_s", "memory_current_bytes"] {
        if record.get(key).is_none() {
            return Err(format!("sample missing {key}"));
        }
    }
    let mut numeric = [0.0f64; 2];
    for (slot, key) in ["elapsed_s", "epoch_s"].iter().enumerate() {
        let value = record.get(key).unwrap();
        let number = match value {
            PValue::Bool(_) => None,
            PValue::Int(v) => Some(*v as f64),
            PValue::UInt(v) => Some(*v as f64),
            PValue::Float(v) => Some(*v),
            _ => None,
        }
        .ok_or_else(|| format!("sample {key} is not numeric"))?;
        if !number.is_finite() || number < 0.0 {
            return Err(format!("sample {key} is not a finite non-negative number"));
        }
        numeric[slot] = number;
    }
    let current = match record.get("memory_current_bytes").unwrap() {
        PValue::Int(v) if *v >= 0 => *v,
        PValue::UInt(v) if *v <= i64::MAX as u64 => *v as i64,
        _ => return Err("sample memory_current_bytes is not a non-negative integer".to_string()),
    };
    let peak = match record.get("memory_peak_bytes") {
        None | Some(PValue::Null) => None,
        Some(PValue::Int(v)) if *v >= 0 => Some(*v),
        Some(PValue::UInt(v)) if *v <= i64::MAX as u64 => Some(*v as i64),
        Some(_) => return Err("sample memory_peak_bytes is not a non-negative integer".to_string()),
    };
    Ok((numeric[0], numeric[1], current, peak))
}

struct SummaryArgs {
    input: PathBuf,
    json_out: Option<PathBuf>,
}

/// Summarise a sample JSONL log; error text matches the Python stderr line.
pub fn summarize_value(path: &Path) -> Result<PValue, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            return Err(format!(
                "rss_sampler: cannot summarize {}: {}",
                path.display(),
                os_error_text(&error, path)
            ));
        }
    };
    let mut samples: Vec<(f64, f64, i64, Option<i64>)> = Vec::new();
    for raw_line in crate::tools::gov_util::splitlines_py(&text) {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        match parse_sample_line(line) {
            Ok(sample) => samples.push(sample),
            Err(error) => {
                return Err(format!(
                    "rss_sampler: cannot summarize {}: {error}",
                    path.display()
                ));
            }
        }
    }
    if samples.is_empty() {
        return Err(format!(
            "rss_sampler: cannot summarize empty log {}",
            path.display()
        ));
    }
    let path = path;
    samples.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let elapsed: Vec<f64> = samples.iter().map(|s| s.0).collect();
    let current: Vec<i64> = samples.iter().map(|s| s.2).collect();
    let peaks: Vec<i64> = samples.iter().filter_map(|s| s.3).collect();
    let points: Vec<(f64, i64)> = elapsed
        .iter()
        .cloned()
        .zip(current.iter().cloned())
        .collect();
    let span = elapsed[elapsed.len() - 1] - elapsed[0];
    let overall_slope = linear_slope(&points);
    let tail_span = 1.0f64.max(0.25 * span);
    let tail_cutoff = elapsed[elapsed.len() - 1] - tail_span;
    let mut tail_points: Vec<(f64, i64)> = points
        .iter()
        .cloned()
        .filter(|(x, _)| *x >= tail_cutoff)
        .collect();
    if tail_points.len() < 2 {
        tail_points = points[points.len().saturating_sub(2)..].to_vec();
    }
    let tail_slope = linear_slope(&tail_points);
    let min_bytes = current.iter().cloned().min().unwrap_or(0);
    let max_bytes = current.iter().cloned().max().unwrap_or(0);
    let max_peak = peaks.iter().cloned().max();
    let mib = 1024.0 * 1024.0;
    let summary = PValue::obj(vec![
        ("schema", PValue::str(SUMMARY_SCHEMA)),
        ("input", PValue::str(path.to_string_lossy().into_owned())),
        ("n_samples", PValue::Int(samples.len() as i64)),
        ("first_epoch_s", PValue::Float(samples[0].1)),
        ("last_epoch_s", PValue::Float(samples[samples.len() - 1].1)),
        ("first_elapsed_s", PValue::Float(elapsed[0])),
        ("last_elapsed_s", PValue::Float(elapsed[elapsed.len() - 1])),
        ("span_s", PValue::Float(py_round(span, 3))),
        ("first_bytes", PValue::Int(current[0])),
        ("last_bytes", PValue::Int(current[current.len() - 1])),
        (
            "delta_first_last_bytes",
            PValue::Int(current[current.len() - 1] - current[0]),
        ),
        ("min_bytes", PValue::Int(min_bytes)),
        ("max_bytes", PValue::Int(max_bytes)),
        (
            "max_peak_bytes",
            match max_peak {
                Some(value) => PValue::Int(value),
                None => PValue::Null,
            },
        ),
        (
            "overall_slope_bytes_per_s",
            PValue::Float(py_round(overall_slope, 3)),
        ),
        (
            "overall_slope_mib_per_s",
            PValue::Float(py_round(overall_slope / mib, 6)),
        ),
        (
            "tail_slope_bytes_per_s",
            PValue::Float(py_round(tail_slope, 3)),
        ),
        (
            "tail_slope_mib_per_s",
            PValue::Float(py_round(tail_slope / mib, 6)),
        ),
        ("tail_window_s", PValue::Float(py_round(tail_span, 3))),
        ("tail_samples", PValue::Int(tail_points.len() as i64)),
    ]);
    Ok(summary)
}

fn cmd_summarize(args: &SummaryArgs) -> i32 {
    let summary = match summarize_value(&args.input) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    let text_out = format!("{}\n", summary.dumps_pretty(2, true, true));
    if let Some(out) = &args.json_out {
        if let Err(error) = fs::write(out, text_out.as_bytes()) {
            eprintln!(
                "rss_sampler: cannot write {}: {}",
                out.display(),
                os_error_text(&error, out)
            );
            return 2;
        }
    }
    print!("{text_out}");
    0
}

fn arg_error(program: &str, message: &str) -> i32 {
    eprintln!("{program}: error: {message}");
    2
}

fn parse_options(
    argv: &[String],
    takes_value: &[&str],
    flags: &[&str],
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        if arg == "-h" || arg == "--help" {
            return Err("__HELP__".to_string());
        }
        if !arg.starts_with("--") {
            return Err(format!("unrecognized arguments: {arg}"));
        }
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        if flags.contains(&name) {
            if inline.is_some() {
                return Err(format!("{name}: ignored explicit argument"));
            }
            out.push((name.to_string(), "1".to_string()));
            i += 1;
            continue;
        }
        if !takes_value.contains(&name) {
            return Err(format!("unrecognized arguments: {arg}"));
        }
        let value = match inline {
            Some(value) => {
                i += 1;
                value
            }
            None => {
                if i + 1 >= argv.len() {
                    return Err(format!("argument {name}: expected one argument"));
                }
                let value = argv[i + 1].clone();
                i += 2;
                value
            }
        };
        out.push((name.to_string(), value));
    }
    Ok(out)
}

fn take_last(options: &[(String, String)], name: &str) -> Option<String> {
    options
        .iter()
        .rev()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.clone())
}

pub fn run(argv: &[String]) -> i32 {
    if argv.is_empty() {
        eprintln!("usage: rss_sampler [-h] {{sample,summarize}} ...");
        return 2;
    }
    if argv[0] == "-h" || argv[0] == "--help" {
        println!("usage: rss_sampler [-h] {{sample,summarize}} ...");
        return 0;
    }
    let cmd = argv[0].as_str();
    let rest = &argv[1..];
    match cmd {
        "sample" => {
            let options = match parse_options(
                rest,
                &[
                    "--cgroup-dir",
                    "--output",
                    "--interval",
                    "--ready-file",
                    "--stop-file",
                    "--done-file",
                ],
                &[],
            ) {
                Ok(options) => options,
                Err(error) => {
                    if error == "__HELP__" {
                        println!("usage: rss_sampler sample --cgroup-dir DIR --output FILE --interval FLOAT --ready-file FILE --stop-file FILE [--done-file FILE]");
                        return 0;
                    }
                    return arg_error("rss_sampler sample", &error);
                }
            };
            let required = ["--cgroup-dir", "--output", "--ready-file", "--stop-file"];
            for name in required {
                if take_last(&options, name).is_none() {
                    return arg_error(
                        "rss_sampler sample",
                        &format!("the following arguments are required: {name}"),
                    );
                }
            }
            let args = SampleArgs {
                cgroup_dir: PathBuf::from(take_last(&options, "--cgroup-dir").unwrap()),
                output: PathBuf::from(take_last(&options, "--output").unwrap()),
                interval: take_last(&options, "--interval").unwrap_or_else(|| "1.0".to_string()),
                ready_file: PathBuf::from(take_last(&options, "--ready-file").unwrap()),
                stop_file: PathBuf::from(take_last(&options, "--stop-file").unwrap()),
                done_file: take_last(&options, "--done-file")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from),
            };
            cmd_sample(&args)
        }
        "summarize" => {
            let options = match parse_options(rest, &["--input", "--json-out"], &[]) {
                Ok(options) => options,
                Err(error) => {
                    if error == "__HELP__" {
                        println!("usage: rss_sampler summarize --input FILE [--json-out FILE]");
                        return 0;
                    }
                    return arg_error("rss_sampler summarize", &error);
                }
            };
            let input = match take_last(&options, "--input") {
                Some(value) => value,
                None => {
                    return arg_error(
                        "rss_sampler summarize",
                        "the following arguments are required: --input",
                    )
                }
            };
            let args = SummaryArgs {
                input: PathBuf::from(input),
                json_out: take_last(&options, "--json-out")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from),
            };
            cmd_summarize(&args)
        }
        other => {
            eprintln!(
                "rss_sampler: error: invalid choice: '{other}' (choose from 'sample', 'summarize')"
            );
            2
        }
    }
}

/// Keep the Python float repr helper referenced for parity documentation.
pub fn _float_repr_for_docs(value: f64) -> String {
    py_float_repr(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_matches_linear_series() {
        let points = vec![(0.0, 0), (1.0, 10), (2.0, 20)];
        assert!((linear_slope(&points) - 10.0).abs() < 1e-9);
        assert_eq!(linear_slope(&[(0.0, 5)]), 0.0);
    }

    #[test]
    fn parses_and_validates_samples() {
        let parsed =
            parse_sample_line(r#"{"elapsed_s": 0.0, "epoch_s": 1.0, "memory_current_bytes": 5}"#)
                .unwrap();
        assert_eq!(parsed, (0.0, 1.0, 5, None));
        assert!(parse_sample_line(r#"{"elapsed_s": 0}"#).is_err());
        assert!(
            parse_sample_line(r#"{"elapsed_s": 0, "epoch_s": 1, "memory_current_bytes": -1}"#)
                .is_err()
        );
        assert!(parse_sample_line(
            r#"{"elapsed_s": 0, "epoch_s": 1, "memory_current_bytes": 5, "memory_peak_bytes": -1}"#
        )
        .is_err());
    }
}
