//! Ported `tests/test_cap_rss.py` (T11.131.8d).
//!
//! Exercises the committed `tools/cap_rss.sh` and `tools/cap.sh` wrappers in a
//! bounded synthetic repository (so the outer test-run heavy-session lock is
//! never touched) with a native Rust allocation/sleep probe compiled by
//! `rustc`. Cgroup-dependent cases skip with the probe output when the host
//! lacks cgroup v2 user-scope enforcement. No Python runtime.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use tekmerion::tools::subprocess::{self, SubprocessOptions};

use crate::support::*;

const PROBE_SRC: &str = r#"
use std::env;
use std::time::Duration;
fn touch(b: &mut [u8]) {
    let mut i = 0;
    while i < b.len() {
        b[i] = 1;
        i += 4096;
    }
}
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.get(0).map(String::as_str) {
        Some("echo") => {
            println!("{}", args.get(1).map(String::as_str).unwrap_or(""));
        }
        Some("alloc") => {
            let n: usize = args[1].parse().unwrap();
            let token = args.get(2).map(String::as_str).unwrap_or("alloc-ok");
            let mut b = vec![0u8; n];
            touch(&mut b);
            println!("{} {}", token, n);
            std::hint::black_box(&b);
        }
        Some("sleep-alloc") => {
            let secs: f64 = args[1].parse().unwrap();
            let n: usize = args[2].parse().unwrap();
            let token = args.get(3).map(String::as_str).unwrap_or("ok");
            std::thread::sleep(Duration::from_secs_f64(secs));
            let mut b = vec![0u8; n];
            touch(&mut b);
            println!("{} {}", token, n);
            std::hint::black_box(&b);
        }
        Some("alloc-sleep") => {
            let secs: f64 = args[1].parse().unwrap();
            let n: usize = args[2].parse().unwrap();
            let token = args.get(3).map(String::as_str).unwrap_or("ok");
            let mut b = vec![0u8; n];
            touch(&mut b);
            println!("{} {}", token, n);
            {
                use std::io::Write as _;
                let _ = std::io::stdout().flush();
            }
            std::thread::sleep(Duration::from_secs_f64(secs));
            std::hint::black_box(&b);
        }
        Some("args") => {
            println!("{}", args[1..].join("|"));
        }
        Some("exit") => {
            std::process::exit(args[1].parse().unwrap());
        }
        Some("start-sleep") => {
            std::fs::write(&args[1], b"started").unwrap();
            std::thread::sleep(Duration::from_secs_f64(args[2].parse().unwrap()));
        }
        _ => std::process::exit(2),
    }
}
"#;

struct Probe {
    _tmp: TempDir,
    binary: PathBuf,
}

fn probe() -> &'static Probe {
    static PROBE: OnceLock<Probe> = OnceLock::new();
    PROBE.get_or_init(|| {
        let tmp = TempDir::new("cap-probe");
        let source = write_text(tmp.path(), "probe.rs", PROBE_SRC);
        let binary = tmp.path().join("probe");
        compile_rust(&source, &binary, false);
        Probe { _tmp: tmp, binary }
    })
}

fn fake_free(path: &Path) -> PathBuf {
    write_executable(
        path,
        "#!/bin/sh\n\
printf '              total        used        free      shared  buff/cache   available\\n'\n\
printf 'Mem:             125          17          92           0          16         %s\\n' \"${CAP_FAKE_AVAIL:-108}\"\n\
printf 'Swap:            125          23         102\\n'\n",
    )
}

struct CmdOutput {
    code: i32,
    stdout: String,
    stderr: String,
}

impl CmdOutput {
    fn combined(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

struct TestRepo {
    tmp: TempDir,
    root: PathBuf,
    cap: PathBuf,
    cap_rss: PathBuf,
    free: PathBuf,
    cgroup_available: bool,
    probe_detail: String,
}

fn base_env(extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut envs: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| {
            !k.starts_with("TEKMERION_CAP_")
                && !k.starts_with("CAP_GUARD_")
                && k != "CAP_FAKE_AVAIL"
        })
        .collect();
    for (k, v) in extra {
        envs.push(((*k).to_string(), (*v).to_string()));
    }
    envs
}

fn parse_int(stderr: &str, key: &str) -> Option<i64> {
    let prefix = format!("{key}=");
    for token in stderr.split_whitespace() {
        if let Some(rest) = token.strip_prefix(&prefix) {
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                return digits.parse::<i64>().ok();
            }
        }
    }
    None
}

impl TestRepo {
    fn new(tag: &str) -> TestRepo {
        let tmp = TempDir::new(tag);
        let root = tmp.path().join("repo");
        let tools = root.join("tools");
        fs::create_dir_all(&tools).unwrap();
        let cap = tools.join("cap.sh");
        let cap_rss = tools.join("cap_rss.sh");
        fs::copy(repo_root().join("tools/cap.sh"), &cap).unwrap();
        fs::copy(repo_root().join("tools/cap_rss.sh"), &cap_rss).unwrap();
        fs::set_permissions(&cap, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&cap_rss, fs::Permissions::from_mode(0o755)).unwrap();
        let debug = root.join("target/debug");
        fs::create_dir_all(&debug).unwrap();
        for bin in ["rss_sampler", "mem_policy"] {
            let source = repo_root().join("target/debug").join(bin);
            if source.is_file() {
                let _ = std::os::unix::fs::symlink(&source, debug.join(bin));
            }
        }
        let free = fake_free(&tmp.path().join("free"));
        let mut repo = TestRepo {
            tmp,
            root,
            cap,
            cap_rss,
            free,
            cgroup_available: false,
            probe_detail: String::new(),
        };
        let probe_run = repo.run_rss(
            &[
                "--as-cap",
                "1G",
                "128M",
                "--",
                "/bin/sh",
                "-c",
                "echo probe-ok",
            ],
            &[],
            120,
        );
        repo.cgroup_available = probe_run.code == 0
            && probe_run.stdout.contains("probe-ok")
            && probe_run.stderr.contains("rss_cap_bytes=134217728")
            && probe_run.stderr.contains("memory.max=134217728")
            && probe_run.stderr.contains("memory.events.oom_kill=0");
        repo.probe_detail = format!("rc={} stderr={}", probe_run.code, probe_run.stderr.trim());
        repo
    }

    fn root(&self) -> &Path {
        &self.root
    }

    fn envs(&self, env_extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut envs = base_env(&[]);
        envs.push((
            "CAP_GUARD_FREE".into(),
            self.free.to_string_lossy().into_owned(),
        ));
        envs.push(("CAP_FAKE_AVAIL".into(), "108".into()));
        for (k, v) in env_extra {
            envs.push(((*k).to_string(), (*v).to_string()));
        }
        envs
    }

    fn run_rss(&self, args: &[&str], env_extra: &[(&str, &str)], timeout_secs: u64) -> CmdOutput {
        let mut argv = vec![self.cap_rss.to_string_lossy().into_owned()];
        argv.extend(args.iter().map(|s| (*s).to_string()));
        let output = subprocess::run(
            &argv,
            &SubprocessOptions {
                cwd: Some(self.root.clone()),
                timeout_ms: Some(timeout_secs * 1000),
                env_clear: true,
                envs: self.envs(env_extra),
                ..SubprocessOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("cap_rss run failed: {e}"));
        CmdOutput {
            code: output.exit_code.unwrap_or(-9),
            stdout: output.stdout_lossy(),
            stderr: output.stderr_lossy(),
        }
    }

    fn run_cap(&self, args: &[&str], env_extra: &[(&str, &str)], timeout_secs: u64) -> CmdOutput {
        let mut argv = vec![self.cap.to_string_lossy().into_owned()];
        argv.extend(args.iter().map(|s| (*s).to_string()));
        let output = subprocess::run(
            &argv,
            &SubprocessOptions {
                cwd: Some(self.root.clone()),
                timeout_ms: Some(timeout_secs * 1000),
                env_clear: true,
                envs: self.envs(env_extra),
                ..SubprocessOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("cap run failed: {e}"));
        CmdOutput {
            code: output.exit_code.unwrap_or(-9),
            stdout: output.stdout_lossy(),
            stderr: output.stderr_lossy(),
        }
    }

    fn require_cgroup(&self, test: &str) -> bool {
        if !self.cgroup_available {
            eprintln!(
                "SKIP {test}: cgroup v2 user-scope enforcement unavailable; probe {}",
                self.probe_detail
            );
            return false;
        }
        true
    }

    fn probe_bin(&self) -> String {
        probe().binary.to_string_lossy().into_owned()
    }

    fn sh_ulimit_v(&self, env_extra: &[(&str, &str)], timeout_secs: u64) -> CmdOutput {
        let output = subprocess::run(
            &["/bin/sh".into(), "-c".into(), "ulimit -v".into()],
            &SubprocessOptions {
                cwd: Some(self.root.clone()),
                timeout_ms: Some(timeout_secs * 1000),
                env_clear: true,
                envs: self.envs(env_extra),
                ..SubprocessOptions::default()
            },
        )
        .unwrap();
        CmdOutput {
            code: output.exit_code.unwrap_or(-9),
            stdout: output.stdout_lossy(),
            stderr: output.stderr_lossy(),
        }
    }
}

fn decision_0025() -> String {
    fs::canonicalize(repo_root().join("research/decisions/0025-attempt2-final-memory-cap.md"))
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn decision_0026() -> String {
    fs::canonicalize(
        repo_root()
            .join("research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md"),
    )
    .unwrap()
    .to_string_lossy()
    .into_owned()
}

const CAP_128M: i64 = 128 * 1024 * 1024;
const CAP_6G: i64 = 6 * 1024 * 1024 * 1024;
const CAP_17G: i64 = 17 * 1024 * 1024 * 1024;
const CAP_200G: i64 = 200 * 1024 * 1024 * 1024;

#[test]
fn refuses_limit_above_16g() {
    let repo = TestRepo::new("cap-above16");
    let marker = repo.root().join("above-16g-ran");
    let result = repo.run_rss(&["17G", "--", "touch", marker.to_str().unwrap()], &[], 120);
    assert_eq!(result.code, 2, "{}", result.stderr);
    assert!(result.stderr.contains("exceeds the 16G maximum"));
    assert!(!marker.exists());
    let result2 = repo.run_rss(
        &[
            "--as-cap",
            "20G",
            "128M",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(result2.code, 2, "{}", result2.stderr);
    assert!(result2.stderr.contains("exceeds the 16G maximum"));
    assert!(!marker.exists());
}

#[test]
fn invalid_limit_or_missing_command_refused() {
    let repo = TestRepo::new("cap-invalid");
    assert_eq!(repo.run_rss(&["0G", "--", "true"], &[], 120).code, 2);
    assert_eq!(repo.run_rss(&["12X", "--", "true"], &[], 120).code, 2);
    let missing = repo.run_rss(&["128M", "--"], &[], 120);
    assert_eq!(missing.code, 2);
    assert!(missing.stderr.contains("usage:"));
}

#[test]
fn refuses_above_16g_without_decision_and_above_28g_always() {
    let repo = TestRepo::new("cap-decisions");
    let marker = repo.root().join("decision-refused-ran");
    let no_decision = repo.run_rss(&["17G", "--", "touch", marker.to_str().unwrap()], &[], 120);
    assert_eq!(no_decision.code, 2);
    assert!(no_decision
        .stderr
        .contains("exceeds the 16G maximum without an authorization decision"));
    assert!(!marker.exists());
    let as_cap = repo.run_rss(
        &[
            "--as-cap",
            "17G",
            "128M",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(as_cap.code, 2);
    assert!(as_cap
        .stderr
        .contains("exceeds the 16G maximum without an authorization decision"));
    assert!(!marker.exists());
    let dec = decision_0025();
    let above_hard = repo.run_rss(
        &[
            "--decision",
            &dec,
            "29G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(above_hard.code, 2);
    assert!(above_hard.stderr.contains("exceeds the hard 28G maximum"));
    assert!(!marker.exists());
}

#[test]
fn decision_validation_fail_closed() {
    let repo = TestRepo::new("cap-bad-decision");
    let marker = repo.root().join("bad-decision-ran");
    let missing_path = repo.root().join("missing.md");
    let missing = repo.run_rss(
        &[
            "--decision",
            missing_path.to_str().unwrap(),
            "17G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(missing.code, 2);
    assert!(missing.stderr.contains("missing or unreadable"));
    assert!(!marker.exists());

    let malformed_path = write_text(
        repo.root(),
        "malformed-decision.md",
        "no authorization line here\n",
    );
    let malformed = repo.run_rss(
        &[
            "--decision",
            malformed_path.to_str().unwrap(),
            "17G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(malformed.code, 2);
    assert!(malformed.stderr.contains("has no valid 'authorized-max-gb"));
    assert!(!marker.exists());

    let too_high_path = write_text(
        repo.root(),
        "too-high-decision.md",
        "authorized-max-gb: 29\n",
    );
    let too_high = repo.run_rss(
        &[
            "--decision",
            too_high_path.to_str().unwrap(),
            "17G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(too_high.code, 2);
    assert!(too_high.stderr.contains("above the hard 28G maximum"));
    assert!(!marker.exists());

    let low_path = write_text(repo.root(), "low-decision.md", "authorized-max-gb: 14\n");
    let low = repo.run_rss(
        &[
            "--decision",
            low_path.to_str().unwrap(),
            "17G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(low.code, 2);
    assert!(low
        .stderr
        .contains("exceeds the 14G maximum authorized by decision"));
    assert!(!marker.exists());
}

#[test]
fn decision_0026_authorizes_200g_cgroup_only() {
    let repo = TestRepo::new("cap-0026");
    if !repo.require_cgroup("decision_0026_authorizes_200g_cgroup_only") {
        return;
    }
    let dec = decision_0026();
    let base = repo.sh_ulimit_v(&[], 60).stdout.trim().to_string();
    let result = repo.run_rss(
        &[
            "--decision",
            &dec,
            "200G",
            "--",
            "/bin/sh",
            "-c",
            "ulimit -v",
        ],
        &[("CAP_FAKE_AVAIL", "700")],
        90,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout.trim(), base);
    assert!(result.stderr.contains(&format!("rss_cap_bytes={CAP_200G}")));
    assert!(result.stderr.contains(&format!("memory.max={CAP_200G}")));
    assert!(result.stderr.contains("memory.swap.max=0"));
    assert!(result.stderr.contains("rlimit_as=disabled"));

    let above = repo.run_rss(
        &["--decision", &dec, "201G", "--", "true"],
        &[("CAP_FAKE_AVAIL", "700")],
        120,
    );
    assert_eq!(above.code, 2);
    assert!(above.stderr.contains("exceeds the hard 200G maximum"));

    let bad_path = write_text(
        repo.root(),
        "bad-hard-decision.md",
        "authorized-max-gb: 200\nauthorized-hard-max-gb: abc\n",
    );
    let malformed = repo.run_rss(
        &[
            "--decision",
            bad_path.to_str().unwrap(),
            "200G",
            "--",
            "true",
        ],
        &[("CAP_FAKE_AVAIL", "700")],
        120,
    );
    assert_eq!(malformed.code, 2);
    assert!(malformed
        .stderr
        .contains("malformed 'authorized-hard-max-gb' line"));

    let too_high_path = write_text(
        repo.root(),
        "too-high-hard-decision.md",
        "authorized-max-gb: 600\nauthorized-hard-max-gb: 600\n",
    );
    let above_absolute = repo.run_rss(
        &[
            "--decision",
            too_high_path.to_str().unwrap(),
            "600G",
            "--",
            "true",
        ],
        &[("CAP_FAKE_AVAIL", "2000")],
        120,
    );
    assert_eq!(above_absolute.code, 2);
    assert!(above_absolute
        .stderr
        .contains("above the absolute 512G maximum"));
}

#[test]
fn decision_authorizes_17g_up_to_28g() {
    let repo = TestRepo::new("cap-17g");
    if !repo.require_cgroup("decision_authorizes_17g_up_to_28g") {
        return;
    }
    let dec = decision_0025();
    let result = repo.run_rss(
        &[
            "--as-cap",
            "17G",
            "--decision",
            &dec,
            "17G",
            "--",
            "/bin/sh",
            "-c",
            "echo authorized-ok",
        ],
        &[],
        120,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stdout.contains("authorized-ok"));
    assert!(result.stderr.contains(&format!("rss_cap_bytes={CAP_17G}")));
    assert!(result.stderr.contains("rss_cap=17G"));
    assert!(result.stderr.contains(&format!("memory.max={CAP_17G}")));
    assert!(result.stderr.contains("memory.swap.max=0"));
    assert!(result.stderr.contains(&format!("decision={dec}")));
}

#[test]
fn rss_log_samples_once_per_second_and_reports_peak() {
    let repo = TestRepo::new("cap-rsslog");
    if !repo.require_cgroup("rss_log_samples_once_per_second_and_reports_peak") {
        return;
    }
    let log_path = repo.root().join("rss-samples.jsonl");
    let probe_bin = repo.probe_bin();
    let result = repo.run_rss(
        &[
            "--as-cap",
            "1G",
            "--rss-log",
            log_path.to_str().unwrap(),
            "128M",
            "--",
            &probe_bin,
            "sleep-alloc",
            "2.35",
            "8388608",
            "sampled-ok",
        ],
        &[],
        60,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stdout.contains("sampled-ok 8388608"));
    assert!(log_path.is_file());
    let lines: Vec<_> = fs::read_to_string(&log_path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| parse_j(l))
        .collect();
    assert!(lines.len() >= 3, "{}", lines.len());
    for record in &lines {
        assert!(record.get("epoch_s").is_some());
        assert!(record.get("elapsed_s").is_some());
        assert!(record
            .get("memory_current_bytes")
            .and_then(|v| v.as_i64())
            .is_some());
    }
    let elapsed: Vec<f64> = lines
        .iter()
        .map(|r| r.get("elapsed_s").and_then(|v| v.as_f64()).unwrap())
        .collect();
    let mut sorted = elapsed.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(elapsed, sorted);
    assert!(elapsed[0] <= 0.5);
    assert!(*elapsed.last().unwrap() >= 2.0);
    let gaps: Vec<f64> = elapsed.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().any(|g| (0.7..=1.5).contains(g)), "{gaps:?}");
    assert!(result.stderr.contains("rss_samples="));
    assert!(result.stderr.contains("rss_sampler_rc=0"));
    assert!(result
        .stderr
        .contains(&format!("rss_log={}", log_path.to_string_lossy())));
    assert!(result.stderr.contains("memory.events.oom_kill=0"));
    let peak = parse_int(&result.stderr, "memory.peak_bytes").expect("peak");
    assert!(peak >= 8 * 1024 * 1024);
}

#[test]
fn rss_log_survives_workload_oom_and_records_final_sample() {
    let repo = TestRepo::new("cap-rsslog-oom");
    if !repo.require_cgroup("rss_log_survives_workload_oom_and_records_final_sample") {
        return;
    }
    let log_path = repo.root().join("rss-oom.jsonl");
    let probe_bin = repo.probe_bin();
    let result = repo.run_rss(
        &[
            "--timeout",
            "60",
            "--rss-log",
            log_path.to_str().unwrap(),
            "128M",
            "--",
            &probe_bin,
            "alloc",
            "314572800",
            "should-not-print",
        ],
        &[],
        90,
    );
    assert_ne!(result.code, 0, "{}", result.stderr);
    assert!(!result.stdout.contains("should-not-print"));
    assert!(result.stderr.contains("rss_sampler_rc=0"));
    assert!(log_path.is_file());
    let lines: Vec<_> = fs::read_to_string(&log_path)
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| parse_j(l))
        .collect();
    assert!(lines.len() >= 2, "{}", lines.len());
    let samples = parse_int(&result.stderr, "rss_samples").expect("samples");
    assert_eq!(samples as usize, lines.len());
    let peak_seen = lines
        .iter()
        .filter_map(|r| {
            r.get("memory_peak_bytes")
                .and_then(|v| v.as_i64())
                .or_else(|| r.get("memory_current_bytes").and_then(|v| v.as_i64()))
        })
        .max()
        .unwrap_or(0);
    assert!(peak_seen >= CAP_128M / 2);
    let peak = parse_int(&result.stderr, "memory.peak_bytes").expect("peak");
    assert!((CAP_128M / 2..=CAP_128M).contains(&peak));
}

#[test]
fn outer_group_sampler_sees_nested_cap_session() {
    let repo = TestRepo::new("cap-nested");
    if !repo.require_cgroup("outer_group_sampler_sees_nested_cap_session") {
        return;
    }
    let probe_bin = repo.probe_bin();
    let cap = repo.cap.to_string_lossy().into_owned();
    let result = repo.run_rss(
        &[
            "256M",
            "--",
            &cap,
            "256M",
            "--",
            &probe_bin,
            "alloc-sleep",
            "1.2",
            "67108864",
            "nested-ok",
        ],
        &[],
        60,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stdout.contains("nested-ok 67108864"));
    let cap_lines: Vec<&str> = result
        .stderr
        .lines()
        .filter(|line| line.starts_with("cap.sh: group="))
        .collect();
    assert!(cap_lines.len() >= 2, "{cap_lines:?}");
    let outer = cap_lines.last().unwrap();
    assert!(outer.contains("rlimit_as=disabled"));
    let outer_peak = parse_int(outer, "sampled_group_peak_rss_kb").expect("outer peak");
    assert!(outer_peak >= 50 * 1024, "{outer}");
}

#[test]
fn rss_log_unwritable_refuses_before_command() {
    let repo = TestRepo::new("cap-rsslog-unwritable");
    if !repo.require_cgroup("rss_log_unwritable_refuses_before_command") {
        return;
    }
    let marker = repo.root().join("unwritable-log-ran");
    let log = repo.root().join("no-such-dir").join("rss.jsonl");
    let result = repo.run_rss(
        &[
            "--as-cap",
            "1G",
            "--rss-log",
            log.to_str().unwrap(),
            "128M",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert!(result.stderr.contains("REFUSE: cannot open RSS log"));
    assert!(!marker.exists());
}

#[test]
fn small_allocation_succeeds_under_128m() {
    let repo = TestRepo::new("cap-small-alloc");
    if !repo.require_cgroup("small_allocation_succeeds_under_128m") {
        return;
    }
    let probe_bin = repo.probe_bin();
    let result = repo.run_rss(
        &["128M", "--", &probe_bin, "alloc", "16777216", "alloc-ok"],
        &[],
        120,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stdout.contains("alloc-ok 16777216"));
    assert!(result.stderr.contains("rss_cap_bytes=134217728"));
    assert!(result.stderr.contains("rss_cap=128M"));
    assert!(result.stderr.contains("memory.max=134217728"));
    assert!(result.stderr.contains("memory.swap.max=0"));
    assert_eq!(parse_int(&result.stderr, "memory.events.oom_kill"), Some(0));
    assert!(result.stderr.contains("cap.sh: group="));
    let peak = parse_int(&result.stderr, "memory.peak_bytes").expect("peak");
    assert!((16 * 1024 * 1024..=CAP_128M).contains(&peak));
}

#[test]
fn allocation_over_cap_is_oom_killed() {
    let repo = TestRepo::new("cap-oom");
    if !repo.require_cgroup("allocation_over_cap_is_oom_killed") {
        return;
    }
    let probe_bin = repo.probe_bin();
    let result = repo.run_rss(
        &[
            "--timeout",
            "60",
            "128M",
            "--",
            &probe_bin,
            "alloc",
            "314572800",
            "should-not-print",
        ],
        &[],
        90,
    );
    assert!(result.code == 137 || result.code == -9, "{}", result.stderr);
    assert!(!result.stdout.contains("should-not-print"));
    let oom_kill = parse_int(&result.stderr, "memory.events.oom_kill").expect("oom_kill");
    assert!(oom_kill >= 1);
    let peak = parse_int(&result.stderr, "memory.peak_bytes").expect("peak");
    assert!((CAP_128M / 2..=CAP_128M).contains(&peak));
}

#[test]
fn default_cap_is_6g() {
    let repo = TestRepo::new("cap-default");
    if !repo.require_cgroup("default_cap_is_6g") {
        return;
    }
    let result = repo.run_rss(
        &["--as-cap", "1G", "--", "/bin/sh", "-c", "echo ok"],
        &[],
        120,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert!(result.stderr.contains("rss_cap_bytes=6442450944"));
    assert!(result.stderr.contains("rss_cap=6G"));
    assert!(result.stderr.contains(&format!("memory.max={CAP_6G}")));
    assert!(result.stderr.contains("memory.swap.max=0"));
}

#[test]
fn arguments_and_exit_status_passthrough() {
    let repo = TestRepo::new("cap-args");
    if !repo.require_cgroup("arguments_and_exit_status_passthrough") {
        return;
    }
    let probe_bin = repo.probe_bin();
    let ok = repo.run_rss(
        &["128M", "--", &probe_bin, "args", "--flag", "a b"],
        &[],
        120,
    );
    assert_eq!(ok.code, 0, "{}", ok.stderr);
    assert_eq!(ok.stdout.trim(), "--flag|a b");
    let exit42 = repo.run_rss(&["128M", "--", &probe_bin, "exit", "42"], &[], 120);
    assert_eq!(exit42.code, 42, "{}", exit42.stderr);
    assert_eq!(parse_int(&exit42.stderr, "rc"), Some(42));
}

#[test]
fn unavailable_enforcement_refuses_without_running() {
    let repo = TestRepo::new("cap-unavailable");
    let marker = repo.root().join("unavailable-ran");
    let result = repo.run_rss(
        &[
            "--as-cap",
            "1G",
            "128M",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &[("CAP_RSS_SYSTEMD_RUN", "/bin/false")],
        120,
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert!(result.stderr.contains("REFUSE"));
    assert!(!marker.exists());
}

#[test]
fn nested_cap_sh_under_cap_rss_has_no_rlimit_as() {
    let repo = TestRepo::new("cap-nested-rlimit");
    if !repo.require_cgroup("nested_cap_sh_under_cap_rss_has_no_rlimit_as") {
        return;
    }
    let base = repo.sh_ulimit_v(&[], 60).stdout.trim().to_string();
    let cap = repo.cap.to_string_lossy().into_owned();
    let result = repo.run_rss(
        &[
            "128M",
            "--",
            &cap,
            "64M",
            "--",
            "/bin/sh",
            "-c",
            "ulimit -v",
        ],
        &[],
        120,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout.trim(), base);
    assert!(result
        .stderr
        .contains("cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied"));
    assert!(result.stderr.contains("rlimit_as=disabled"));
    assert!(result.stderr.contains(&format!("memory.max={CAP_128M}")));
    assert!(result.stderr.contains("memory.swap.max=0"));
}

#[test]
fn legacy_as_cap_is_not_applied_as_rlimit_as() {
    let repo = TestRepo::new("cap-legacy");
    if !repo.require_cgroup("legacy_as_cap_is_not_applied_as_rlimit_as") {
        return;
    }
    let base = repo.sh_ulimit_v(&[], 60).stdout.trim().to_string();
    let result = repo.run_rss(
        &[
            "--as-cap",
            "64M",
            "128M",
            "--",
            "/bin/sh",
            "-c",
            "ulimit -v",
        ],
        &[],
        120,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout.trim(), base);
    assert!(result.stderr.contains("rlimit_as="));
    assert_ne!(result.stdout.trim(), "65536");
}

#[test]
fn nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom() {
    let repo = TestRepo::new("cap-nested-oom");
    if !repo.require_cgroup("nested_cap_sh_under_cap_rss_still_enforces_cgroup_oom") {
        return;
    }
    let probe_bin = repo.probe_bin();
    let cap = repo.cap.to_string_lossy().into_owned();
    let result = repo.run_rss(
        &[
            "--timeout",
            "60",
            "128M",
            "--",
            &cap,
            "64M",
            "--",
            &probe_bin,
            "alloc",
            "314572800",
            "should-not-print",
        ],
        &[],
        90,
    );
    assert!(result.code == 137 || result.code == -9, "{}", result.stderr);
    assert!(!result.stdout.contains("should-not-print"));
    assert!(result.stderr.contains("rlimit_as=disabled"));
    let oom_kill = parse_int(&result.stderr, "memory.events.oom_kill").expect("oom_kill");
    assert!(oom_kill >= 1);
}

#[test]
fn normal_cap_sh_still_applies_rlimit_as() {
    let repo = TestRepo::new("cap-normal-rlimit");
    let result = repo.run_cap(&["256M", "--", "/bin/sh", "-c", "ulimit -v"], &[], 60);
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout.trim(), "262144");
    assert!(!result.stderr.contains("rlimit_as=disabled"));
    assert!(!result.stderr.contains("cgroup-only mode"));
    assert!(result.stderr.contains("cap.sh: group="));
}

#[test]
fn normal_cap_sh_ignores_invalid_inherited_contract() {
    let repo = TestRepo::new("cap-invalid-contract");
    let pid = std::process::id().to_string();
    let result = repo.run_cap(
        &["256M", "--", "/bin/sh", "-c", "ulimit -v"],
        &[
            ("TEKMERION_CAP_CGROUP_ONLY", "1"),
            ("TEKMERION_CAP_CGROUP_REPO", "/nonexistent/repo"),
            ("TEKMERION_CAP_CGROUP_OWNER_PID", &pid),
        ],
        60,
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(result.stdout.trim(), "262144");
    assert!(!result.stderr.contains("rlimit_as=disabled"));
}

#[test]
fn standalone_cap_rss_keeps_3x_preflight_fail_closed() {
    let repo = TestRepo::new("cap-preflight");
    let marker = repo.root().join("preflight-refused-ran");
    let result = repo.run_rss(
        &["16G", "--", "touch", marker.to_str().unwrap()],
        &[("CAP_FAKE_AVAIL", "47")],
        120,
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert!(result.stderr.contains("REFUSE: available=47G"));
    assert!(result.stderr.contains("preflight memory"));
    assert!(result.stderr.contains("verdict=refuse"));
    assert!(!marker.exists());
}

#[test]
fn at_most_one_heavy_session() {
    let repo = TestRepo::new("cap-lock");
    if !repo.require_cgroup("at_most_one_heavy_session") {
        return;
    }
    let started = repo.root().join("first-started");
    let second_marker = repo.root().join("second-ran");
    let probe_bin = repo.probe_bin();
    let args = [
        repo.cap_rss.to_string_lossy().into_owned(),
        "--as-cap".into(),
        "1G".into(),
        "--timeout".into(),
        "20".into(),
        "128M".into(),
        "--".into(),
        probe_bin,
        "start-sleep".into(),
        started.to_string_lossy().into_owned(),
        "2".into(),
    ];
    let mut command = Command::new(&args[0]);
    command
        .args(&args[1..])
        .current_dir(repo.root())
        .env_clear()
        .envs(repo.envs(&[]))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut first = command.spawn().expect("spawn first cap_rss");
    let deadline = Instant::now() + Duration::from_secs(15);
    while !started.exists() && Instant::now() < deadline {
        if let Ok(Some(_)) = first.try_wait() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if !started.exists() {
        let output = first.wait_with_output().unwrap();
        panic!(
            "first capped session did not start: rc={:?} stderr={}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let second = repo.run_rss(
        &[
            "--as-cap",
            "1G",
            "128M",
            "--",
            "touch",
            second_marker.to_str().unwrap(),
        ],
        &[],
        120,
    );
    assert_eq!(second.code, 75, "{}", second.stderr);
    assert!(second.stderr.contains("heavy-session lock busy"));
    assert!(!second_marker.exists());
    let output = first.wait_with_output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
