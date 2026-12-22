//! Ported `tests/test_rss_sampler.py` (T11.131.8f).
//!
//! Exercises the native `rss_sampler` binary directly (sample/summarize) with
//! bounded temporary cgroup fixtures. No Python runtime.

use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::support::*;

fn write_cgroup(dir: &std::path::Path, current: &str, peak: Option<&str>) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("memory.current"), current).unwrap();
    if let Some(peak) = peak {
        fs::write(dir.join("memory.peak"), peak).unwrap();
    }
}

fn spawn_sampler(args: &[String]) -> std::process::Child {
    Command::new(bin_path("rss_sampler"))
        .args(args)
        .current_dir(repo_root())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rss_sampler")
}

fn wait_ready(child: &mut std::process::Child, ready: &std::path::Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready.exists() && Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(ready.exists(), "sampler did not become ready");
}

fn stop_and_collect(mut child: std::process::Child, stop: &std::path::Path) -> Run {
    fs::write(stop, "stop\n").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("sampler did not stop within 10s");
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!("wait sampler: {e}"),
        }
    }
    let output = child.wait_with_output().expect("collect sampler output");
    output_to_run(output)
}

fn parse_records(path: &std::path::Path) -> Vec<tekmerion::tools::py_json::J> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_j)
        .collect()
}

#[test]
fn samples_cgroup_and_summarizes_curve() {
    let tmp = TempDir::new("rss-curve");
    let t = tmp.path();
    let cg = t.join("cg");
    write_cgroup(&cg, "100000\n", Some("150000\n"));
    let log = t.join("rss.jsonl");
    let ready = t.join("ready");
    let stop = t.join("stop");
    let done = t.join("done");
    let args = vec![
        "sample".to_string(),
        "--cgroup-dir".to_string(),
        cg.to_string_lossy().into_owned(),
        "--output".to_string(),
        log.to_string_lossy().into_owned(),
        "--interval".to_string(),
        "0.15".to_string(),
        "--ready-file".to_string(),
        ready.to_string_lossy().into_owned(),
        "--stop-file".to_string(),
        stop.to_string_lossy().into_owned(),
        "--done-file".to_string(),
        done.to_string_lossy().into_owned(),
    ];
    let mut child = spawn_sampler(&args);
    wait_ready(&mut child, &ready);
    for (value, peak) in [(200000, 200000), (300000, 300000), (400000, 400000)] {
        write_cgroup(&cg, &format!("{value}\n"), Some(&format!("{peak}\n")));
        thread::sleep(Duration::from_millis(170));
    }
    let result = stop_and_collect(child, &stop);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout, "");
    assert!(done.is_file(), "done handshake file was not written");
    assert_eq!(
        fs::read_to_string(&done).unwrap().trim(),
        "done rc=0"
    );
    let records = parse_records(&log);
    assert!(records.len() >= 3, "{records:?}");
    assert_eq!(records[0].get("elapsed_s").and_then(|v| v.as_f64()), Some(0.0));
    assert_eq!(
        records[0].get("memory_current_bytes").and_then(|v| v.as_i64()),
        Some(100000)
    );
    let elapsed: Vec<f64> = records
        .iter()
        .map(|r| r.get("elapsed_s").and_then(|v| v.as_f64()).unwrap())
        .collect();
    let mut sorted = elapsed.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(elapsed, sorted);
    let last = records.last().unwrap();
    assert_eq!(
        last.get("memory_current_bytes").and_then(|v| v.as_i64()),
        Some(400000)
    );
    assert_eq!(
        last.get("memory_peak_bytes").and_then(|v| v.as_i64()),
        Some(400000)
    );
    let values: std::collections::BTreeSet<i64> = records
        .iter()
        .map(|r| r.get("memory_current_bytes").and_then(|v| v.as_i64()).unwrap())
        .collect();
    assert!(values.contains(&100000) && values.contains(&400000), "{values:?}");

    let summary_run = run_bin_strings(
        "rss_sampler",
        &["summarize", "--input", log.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(summary_run.code, 0, "{}", summary_run.stderr);
    let summary = parse_j(&summary_run.stdout);
    assert_eq!(
        summary.get("n_samples").and_then(|v| v.as_i64()),
        Some(records.len() as i64)
    );
    assert_eq!(summary.get("first_bytes").and_then(|v| v.as_i64()), Some(100000));
    assert_eq!(summary.get("last_bytes").and_then(|v| v.as_i64()), Some(400000));
    assert_eq!(summary.get("max_bytes").and_then(|v| v.as_i64()), Some(400000));
    assert!(
        summary
            .get("overall_slope_bytes_per_s")
            .and_then(|v| v.as_f64())
            .unwrap()
            > 0.0
    );
    assert!(summary.get("tail_slope_bytes_per_s").is_some());
}

#[test]
fn large_rss_and_long_span_preserved() {
    let tmp = TempDir::new("rss-large");
    let t = tmp.path();
    let cg = t.join("cg_large");
    let big: i64 = 24_696_061_952; // 23 GiB, above 2^34
    write_cgroup(&cg, &format!("{big}\n"), Some(&format!("{big}\n")));
    let log = t.join("large.jsonl");
    let ready = t.join("large.ready");
    let stop = t.join("large.stop");
    let done = t.join("large.done");
    let args = vec![
        "sample".to_string(),
        "--cgroup-dir".to_string(),
        cg.to_string_lossy().into_owned(),
        "--output".to_string(),
        log.to_string_lossy().into_owned(),
        "--interval".to_string(),
        "0.05".to_string(),
        "--ready-file".to_string(),
        ready.to_string_lossy().into_owned(),
        "--stop-file".to_string(),
        stop.to_string_lossy().into_owned(),
        "--done-file".to_string(),
        done.to_string_lossy().into_owned(),
    ];
    let mut child = spawn_sampler(&args);
    wait_ready(&mut child, &ready);
    thread::sleep(Duration::from_millis(120));
    let result = stop_and_collect(child, &stop);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let records = parse_records(&log);
    assert!(records.len() >= 2, "{records:?}");
    for r in &records {
        assert_eq!(
            r.get("memory_current_bytes").and_then(|v| v.as_i64()),
            Some(big)
        );
        assert_eq!(
            r.get("memory_peak_bytes").and_then(|v| v.as_i64()),
            Some(big)
        );
    }
    let long_log = t.join("long.jsonl");
    let mut lines = Vec::new();
    for i in 0..5i64 {
        let value = big + i * 1024 * 1024;
        lines.push(format!(
            "{{\"elapsed_s\": {},\"epoch_s\": {},\"memory_current_bytes\": {},\"memory_peak_bytes\": {},\"sample_index\": {}}}",
            (i * 7200) as f64,
            1_800_000_000.0 + (i * 7200) as f64,
            value,
            value,
            i
        ));
    }
    fs::write(&long_log, lines.join("\n") + "\n").unwrap();
    let summary_run = run_bin_strings(
        "rss_sampler",
        &["summarize", "--input", long_log.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(summary_run.code, 0, "{}", summary_run.stderr);
    let summary = parse_j(&summary_run.stdout);
    assert_eq!(summary.get("span_s").and_then(|v| v.as_f64()), Some(28800.0));
    assert_eq!(summary.get("min_bytes").and_then(|v| v.as_i64()), Some(big));
    assert_eq!(
        summary.get("max_bytes").and_then(|v| v.as_i64()),
        Some(big + 4 * 1024 * 1024)
    );
    assert_eq!(
        summary.get("max_peak_bytes").and_then(|v| v.as_i64()),
        Some(big + 4 * 1024 * 1024)
    );
    assert!(
        summary
            .get("overall_slope_bytes_per_s")
            .and_then(|v| v.as_f64())
            .unwrap()
            > 0.0
    );
    assert!(summary.get("n_samples").and_then(|v| v.as_i64()).unwrap() >= 5);
}

#[test]
fn malformed_cgroup_and_unwritable_output_refuse() {
    let tmp = TempDir::new("rss-refuse");
    let t = tmp.path();
    let stop = t.join("stop");
    for (name, contents) in [("nonnumeric", "oops\n"), ("negative", "-1\n"), ("empty", "")] {
        let cg = t.join(format!("cg_{name}"));
        fs::create_dir_all(&cg).unwrap();
        fs::write(cg.join("memory.current"), contents).unwrap();
        let log = t.join(format!("{name}.jsonl"));
        let ready = t.join(format!("{name}.ready"));
        let run = run_bin_strings(
            "rss_sampler",
            &[
                "sample",
                "--cgroup-dir",
                cg.to_str().unwrap(),
                "--output",
                log.to_str().unwrap(),
                "--interval",
                "0.1",
                "--ready-file",
                ready.to_str().unwrap(),
                "--stop-file",
                stop.to_str().unwrap(),
            ],
            &repo_root(),
            &[],
        );
        assert_eq!(run.code, 3, "{name}: {}", run.stderr);
        assert!(run.stderr.contains("REFUSE"), "{name}: {}", run.stderr);
        assert!(!log.exists(), "{name}");
        assert!(!ready.exists(), "{name}");
    }
    let cg = t.join("cg_ok");
    fs::create_dir_all(&cg).unwrap();
    fs::write(cg.join("memory.current"), "123\n").unwrap();
    let ready = t.join("unwritable.ready");
    let run = run_bin_strings(
        "rss_sampler",
        &[
            "sample",
            "--cgroup-dir",
            cg.to_str().unwrap(),
            "--output",
            t.join("no-such-dir").join("rss.jsonl").to_str().unwrap(),
            "--interval",
            "0.1",
            "--ready-file",
            ready.to_str().unwrap(),
            "--stop-file",
            stop.to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert!(run.stderr.contains("REFUSE"), "{}", run.stderr);
    assert!(!ready.exists());
}

#[test]
fn missing_cgroup_refused_without_output() {
    let tmp = TempDir::new("rss-missing");
    let t = tmp.path();
    let log = t.join("rss.jsonl");
    let ready = t.join("ready");
    let run = run_bin_strings(
        "rss_sampler",
        &[
            "sample",
            "--cgroup-dir",
            t.join("missing").to_str().unwrap(),
            "--output",
            log.to_str().unwrap(),
            "--interval",
            "0.1",
            "--ready-file",
            ready.to_str().unwrap(),
            "--stop-file",
            t.join("stop").to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 3, "{}", run.stderr);
    assert!(run.stderr.contains("REFUSE"), "{}", run.stderr);
    assert!(!log.exists());
    assert!(!ready.exists());
}

#[test]
fn summarize_rejects_empty_or_malformed() {
    let tmp = TempDir::new("rss-bad");
    let t = tmp.path();
    let empty = t.join("empty.jsonl");
    fs::write(&empty, "").unwrap();
    let run = run_bin_strings(
        "rss_sampler",
        &["summarize", "--input", empty.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(run.code, 2);
    let bad = t.join("bad.jsonl");
    fs::write(&bad, "{\"elapsed_s\": 0}\n").unwrap();
    let run2 = run_bin_strings(
        "rss_sampler",
        &["summarize", "--input", bad.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_eq!(run2.code, 2);
    assert!(run2.stderr.contains("missing"), "{}", run2.stderr);
    for (name, bad_line) in [
        ("negative", "{\"elapsed_s\":0,\"epoch_s\":1,\"memory_current_bytes\":-5}\n"),
        ("nonnumeric", "{\"elapsed_s\":0,\"epoch_s\":1,\"memory_current_bytes\":\"big\"}\n"),
        ("nan", "{\"elapsed_s\":NaN,\"epoch_s\":1,\"memory_current_bytes\":5}\n"),
        (
            "bad_peak",
            "{\"elapsed_s\":0,\"epoch_s\":1,\"memory_current_bytes\":5,\"memory_peak_bytes\":-1}\n",
        ),
    ] {
        let path = t.join(format!("bad_{name}.jsonl"));
        fs::write(&path, bad_line).unwrap();
        let p = run_bin_strings(
            "rss_sampler",
            &["summarize", "--input", path.to_str().unwrap()],
            &repo_root(),
            &[],
        );
        assert_eq!(p.code, 2, "{name}: {}", p.stderr);
        assert!(
            p.stderr.contains("rss_sampler: cannot summarize"),
            "{name}: {}",
            p.stderr
        );
    }
}
