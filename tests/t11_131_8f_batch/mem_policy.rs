//! Ported `tests/test_mem_policy.py` (T11.131.8f).
//!
//! Exercises the native `mem_policy` binary through the documented test
//! seams (fake host files) and the shell wrappers `tools/cap.sh`,
//! `tools/cap_rss.sh` and `tools/mem_guard.sh`, which invoke the native binary.
//! No Python runtime is used.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::support::*;

const GIB: i64 = 1024 * 1024 * 1024;
const KIB: i64 = 1024;
const DECISION_0026_REL: &str =
    "research/decisions/0026-cgroup-only-memory-enforcement-and-continuation.md";

fn parse_fields(text: &str) -> BTreeMap<String, String> {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("mem_policy:") {
            let mut fields = BTreeMap::new();
            for token in rest.split_whitespace() {
                if let Some((key, value)) = token.split_once('=') {
                    fields.insert(key.to_string(), value.to_string());
                }
            }
            return fields;
        }
    }
    BTreeMap::new()
}

fn field<'a>(fields: &'a BTreeMap<String, String>, key: &str) -> &'a str {
    fields
        .get(key)
        .unwrap_or_else(|| panic!("missing mem_policy field {key}: {fields:?}"))
}

struct FakeHost {
    tmp: TempDir,
    meminfo: PathBuf,
    pressure: PathBuf,
    swaps: PathBuf,
    mounts: PathBuf,
    self_cgroup: PathBuf,
    cgroup_root: PathBuf,
    proc: PathBuf,
    lock_file: PathBuf,
    lock_dir: PathBuf,
    available_kb: i64,
    swap_active: bool,
}

impl FakeHost {
    fn new() -> FakeHost {
        let tmp = TempDir::new("mem-policy-host");
        let root = tmp.path();
        let meminfo = root.join("meminfo");
        let pressure = root.join("pressure");
        let swaps = root.join("swaps");
        let mounts = root.join("mounts");
        let self_cgroup = root.join("self_cgroup");
        let cgroup_root = root.join("cgroup");
        let proc = root.join("proc");
        let lock_file = root.join("heavy.lock");
        let lock_dir = root.join("heavy.lock.d");
        fs::create_dir_all(&proc).unwrap();
        fs::create_dir_all(cgroup_root.join("testcg")).unwrap();
        fs::write(
            cgroup_root.join("cgroup.controllers"),
            "cpuset cpu io memory pids\n",
        )
        .unwrap();
        fs::write(
            cgroup_root.join("testcg").join("memory.current"),
            format!("{}\n", 64 * 1024 * 1024),
        )
        .unwrap();
        fs::write(cgroup_root.join("testcg").join("memory.max"), "max\n").unwrap();
        fs::write(&self_cgroup, "0::/testcg\n").unwrap();
        fs::write(
            &mounts,
            "cgroup2 /sys/fs/cgroup cgroup2 rw,nosuid,nodev,noexec,relatime 0 0\n",
        )
        .unwrap();
        fs::write(&lock_file, "").unwrap();
        fs::create_dir_all(&lock_dir).unwrap();
        fs::write(lock_dir.join("pid"), format!("{}\n", std::process::id())).unwrap();
        let mut host = FakeHost {
            tmp,
            meminfo,
            pressure,
            swaps,
            mounts,
            self_cgroup,
            cgroup_root,
            proc,
            lock_file,
            lock_dir,
            available_kb: 100 * 1024 * 1024,
            swap_active: false,
        };
        host.set_available(100 * 1024 * 1024);
        host.set_pressure(0.0, 0.0);
        host.set_swap(false);
        host
    }

    fn set_available(&mut self, available_kb: i64) {
        self.available_kb = available_kb;
        self.write_meminfo();
    }

    fn write_meminfo(&self) {
        let swap_total = if self.swap_active { 131563516 } else { 0 };
        fs::write(
            &self.meminfo,
            format!(
                "MemTotal:       131564140 kB\nMemAvailable:   {} kB\nMemFree:        50000000 kB\nSwapTotal:      {} kB\nSwapFree:       0 kB\n",
                self.available_kb, swap_total
            ),
        )
        .unwrap();
    }

    fn set_swap(&mut self, active: bool) {
        self.swap_active = active;
        if active {
            fs::write(
                &self.swaps,
                "Filename\tType\tSize\tUsed\tPriority\n/dev/zram0\tpartition\t131563516\t2876\t100\n",
            )
            .unwrap();
        } else {
            fs::write(&self.swaps, "Filename\tType\tSize\tUsed\tPriority\n").unwrap();
        }
        self.write_meminfo();
    }

    fn set_pressure(&self, full: f64, some: f64) {
        fs::write(
            &self.pressure,
            format!(
                "some avg10={some:.2} avg60={some:.2} avg300={some:.2} total=0\nfull avg10={full:.2} avg60={full:.2} avg300={full:.2} total=0\n"
            ),
        )
        .unwrap();
    }

    fn add_process(&self, pid: i64, comm: &str, rss_kb: i64, pss_kb: Option<i64>) {
        let pdir = self.proc.join(pid.to_string());
        fs::create_dir_all(&pdir).unwrap();
        fs::write(
            pdir.join("status"),
            format!("Name:\t{comm}\nState:\tS (sleeping)\nVmRSS:\t{rss_kb} kB\n"),
        )
        .unwrap();
        if let Some(pss_kb) = pss_kb {
            fs::write(
                pdir.join("smaps_rollup"),
                format!("Rss: {rss_kb} kB\nPss: {pss_kb} kB\n"),
            )
            .unwrap();
        }
    }

    fn env_pairs(&self) -> Vec<(String, String)> {
        let mut env: BTreeMap<String, String> = std::env::vars().collect();
        let path = |p: &Path| p.to_string_lossy().into_owned();
        env.insert("MEM_POLICY_MEMINFO".into(), path(&self.meminfo));
        env.insert("MEM_POLICY_PRESSURE".into(), path(&self.pressure));
        env.insert("MEM_POLICY_SWAPS".into(), path(&self.swaps));
        env.insert("MEM_POLICY_SELF_CGROUP".into(), path(&self.self_cgroup));
        env.insert("MEM_POLICY_MOUNTS".into(), path(&self.mounts));
        env.insert("MEM_POLICY_CGROUP_ROOT".into(), path(&self.cgroup_root));
        env.insert("MEM_POLICY_PROC".into(), path(&self.proc));
        env.insert("MEM_POLICY_LOCK_FILE".into(), path(&self.lock_file));
        env.insert("MEM_POLICY_LOCK_DIR".into(), path(&self.lock_dir));
        env.into_iter().collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn run_helper(
        &self,
        cap_kb: i64,
        reserve_kb: Option<i64>,
        margin_kb: Option<i64>,
        exclusive: bool,
        intent: Option<&str>,
        cgroup_only: bool,
        baseline_pids: &[i64],
    ) -> Run {
        let mut args: Vec<String> = vec![
            "check".into(),
            "--policy".into(),
            "reserve".into(),
            "--cap-kb".into(),
            cap_kb.to_string(),
            "--meminfo".into(),
            self.meminfo.to_string_lossy().into_owned(),
            "--pressure".into(),
            self.pressure.to_string_lossy().into_owned(),
            "--swaps".into(),
            self.swaps.to_string_lossy().into_owned(),
            "--self-cgroup".into(),
            self.self_cgroup.to_string_lossy().into_owned(),
            "--mounts".into(),
            self.mounts.to_string_lossy().into_owned(),
            "--cgroup-root".into(),
            self.cgroup_root.to_string_lossy().into_owned(),
            "--proc".into(),
            self.proc.to_string_lossy().into_owned(),
            "--lock-file".into(),
            self.lock_file.to_string_lossy().into_owned(),
            "--lock-dir".into(),
            self.lock_dir.to_string_lossy().into_owned(),
        ];
        if let Some(reserve) = reserve_kb {
            args.push("--reserve-kb".into());
            args.push(reserve.to_string());
        }
        if let Some(margin) = margin_kb {
            args.push("--margin-kb".into());
            args.push(margin.to_string());
        }
        if cgroup_only {
            args.push("--cgroup-only".into());
        }
        if exclusive {
            args.push("--exclusive-host".into());
            if let Some(intent) = intent {
                args.push("--exclusive-intent".into());
                args.push(intent.to_string());
            }
        }
        for pid in baseline_pids {
            args.push("--baseline-pid".into());
            args.push(pid.to_string());
        }
        run_bin_env("mem_policy", &args, &repo_root(), &self.env_pairs())
    }

    fn run_shell(&self, script: &str, args: &[String], extra_env: &[(&str, &str)]) -> Run {
        let mut env = self.env_pairs();
        for (key, value) in extra_env {
            if let Some((_, existing)) = env.iter_mut().find(|(k, _)| k == key) {
                *existing = (*value).to_string();
            } else {
                env.push(((*key).to_string(), (*value).to_string()));
            }
        }
        let mut full = vec![repo_root().join(script).to_string_lossy().into_owned()];
        full.extend(args.iter().cloned());
        run_os_env(&full, &repo_root(), &env)
    }
}

fn parent_ulimit_v() -> String {
    let run = run_os(&["bash", "-c", "ulimit -v"], &repo_root(), &[]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    run.stdout.trim().to_string()
}

fn run_shell_args(script: &str, args: &[&str], env: &[(String, String)]) -> Run {
    let mut full = vec![repo_root().join(script).to_string_lossy().into_owned()];
    full.extend(args.iter().map(|s| s.to_string()));
    run_os_env(&full, &repo_root(), env)
}

#[test]
fn explicit_reserve_calculation_and_max_safe_cap() {
    let host = FakeHost::new();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "policy"), "reserve");
    assert_eq!(field(&fields, "verdict"), "allow");
    assert_eq!(field(&fields, "cap_bytes"), (16 * GIB).to_string());
    assert_eq!(field(&fields, "reserve_bytes"), (8 * GIB).to_string());
    assert_eq!(
        field(&fields, "required_available_bytes"),
        (24 * GIB).to_string()
    );
    assert_eq!(field(&fields, "available_gib"), "100.000");
    assert_eq!(field(&fields, "max_safe_cap_gb"), "92");
    assert_eq!(field(&fields, "containment"), "cgroup_only");
    assert_eq!(field(&fields, "cgroup_v2"), "yes");
    assert_eq!(field(&fields, "cgroup_memory_controller"), "yes");
}

#[test]
fn explicit_reserve_changes_threshold() {
    let mut host = FakeHost::new();
    host.set_available(27 * 1024 * 1024);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(12 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "verdict"), "refuse");
    assert_eq!(field(&fields, "reason"), "available_lt_cap_plus_reserve");
    assert_eq!(
        field(&fields, "required_available_bytes"),
        (28 * GIB).to_string()
    );

    host.set_available(28 * 1024 * 1024);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(12 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(field(&parse_fields(&result.stdout), "verdict"), "allow");
}

#[test]
fn refuses_when_available_below_cap_plus_reserve() {
    let mut host = FakeHost::new();
    host.set_available(24 * 1024 * 1024);
    let boundary = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(boundary.code, 0, "{}", boundary.stderr);
    assert_eq!(field(&parse_fields(&boundary.stdout), "verdict"), "allow");

    host.set_available(23 * 1024 * 1024);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "verdict"), "refuse");
    assert_eq!(field(&fields, "reason"), "available_lt_cap_plus_reserve");
    assert!(result.stderr.contains("REFUSE"), "{}", result.stderr);
}

#[test]
fn fail_closed_on_pressure_and_containment() {
    let host = FakeHost::new();
    host.set_pressure(20.0, 20.0);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "psi_full_high"
    );

    host.set_pressure(0.0, 0.0);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        false,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "containment_unverified"
    );

    fs::remove_file(&host.pressure).unwrap();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "psi_unavailable"
    );
}

#[test]
fn cgroup_v2_controller_and_current_fail_closed() {
    let host = FakeHost::new();
    fs::write(host.cgroup_root.join("cgroup.controllers"), "cpu io pids\n").unwrap();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "cgroup_memory_controller_unavailable"
    );

    fs::write(host.cgroup_root.join("cgroup.controllers"), "memory\n").unwrap();
    fs::remove_file(host.cgroup_root.join("testcg").join("memory.current")).unwrap();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "cgroup_current_unreadable"
    );

    fs::write(
        host.cgroup_root.join("testcg").join("memory.current"),
        "1024\n",
    )
    .unwrap();
    fs::write(
        host.cgroup_root.join("testcg").join("memory.max"),
        format!("{}\n", 8 * GIB),
    )
    .unwrap();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        false,
        None,
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "ancestor_cgroup_max_lt_cap"
    );
}

#[test]
fn exclusive_host_all_gates_satisfied_allows() {
    let host = FakeHost::new();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "exclusive_host"), "1");
    assert_eq!(field(&fields, "lock_state"), "held");
    assert_eq!(field(&fields, "swap_active"), "no");
    assert_eq!(field(&fields, "heavy_competitors"), "0");
    assert_eq!(field(&fields, "exclusive_intent"), "test-exclusive-intent");
    assert_eq!(field(&fields, "verdict"), "allow");
}

#[test]
fn exclusive_requires_explicit_intent() {
    let host = FakeHost::new();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some(""),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "exclusive_intent_missing"
    );
}

#[test]
fn exclusive_requires_lock_held() {
    let host = FakeHost::new();
    fs::remove_dir_all(&host.lock_dir).unwrap();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "lock_not_held"
    );

    fs::remove_file(&host.lock_file).unwrap();
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "lock_state_unknown"
    );
}

#[test]
fn exclusive_requires_swap_off() {
    let mut host = FakeHost::new();
    host.set_swap(true);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "reason"), "swap_on");
    assert_eq!(field(&fields, "swap_active"), "yes");
    assert!(field(&fields, "swap_devices").contains("/dev/zram0"));
}

#[test]
fn exclusive_rejects_heavy_competitor_unless_baseline_declared() {
    let host = FakeHost::new();
    host.add_process(4242, "heavy-worker", 2 * 1024 * 1024, Some(2 * 1024 * 1024));
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "reason"), "heavy_competitors");
    assert_eq!(field(&fields, "heavy_competitors"), "1");
    assert!(field(&fields, "heavy_pids").contains("4242:heavy-worker"));

    let allowed = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[4242],
    );
    assert_eq!(allowed.code, 0, "{}", allowed.stderr);
    let fields = parse_fields(&allowed.stdout);
    assert_eq!(field(&fields, "verdict"), "allow");
    assert_eq!(field(&fields, "heavy_competitors"), "0");
    assert!(field(&fields, "baseline_pids").contains("4242:heavy-worker"));
}

#[test]
fn exclusive_requires_available_at_least_cap_plus_margin() {
    let mut host = FakeHost::new();
    host.set_available(23 * 1024 * 1024);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        None,
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "reason"), "available_lt_cap_plus_margin");
    assert_eq!(field(&fields, "margin_bytes"), (8 * GIB).to_string());

    host.set_available(31 * 1024 * 1024);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        Some(16 * 1024 * 1024),
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "available_lt_cap_plus_margin"
    );

    host.set_available(32 * 1024 * 1024);
    let result = host.run_helper(
        16 * 1024 * 1024,
        Some(8 * 1024 * 1024),
        Some(16 * 1024 * 1024),
        true,
        Some("test-exclusive-intent"),
        true,
        &[],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    assert_eq!(field(&parse_fields(&result.stdout), "verdict"), "allow");
}

#[test]
fn cap_reserve_cgroup_only_runs_without_rlimit_as() {
    let _guard = acquire_heavy_session();
    let host = FakeHost::new();
    let parent_limit = parent_ulimit_v();
    let result = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--no-rlimit",
            "--policy",
            "reserve",
            "--reserve",
            "8G",
            "1G",
            "--",
            "bash",
            "-c",
            "ulimit -v",
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(result.code, 0, "{}", result.stderr);
    // `--no-rlimit` must not apply the requested 1G RLIMIT_AS. When the test
    // harness itself runs under tools/cap.sh the inherited limit is preserved.
    assert_eq!(
        result.stdout.trim(),
        parent_limit,
        "stdout={}",
        result.stdout
    );
    if parent_limit != "unlimited" {
        assert_ne!(result.stdout.trim(), (1024 * 1024).to_string());
    }
    assert!(
        result.stderr.contains("mem_policy: policy=reserve"),
        "{}",
        result.stderr
    );
    assert!(result.stderr.contains("verdict=allow"), "{}", result.stderr);
    assert!(
        result
            .stderr
            .contains("cgroup-only mode: RLIMIT_AS is NOT applied"),
        "{}",
        result.stderr
    );
    assert!(
        result.stderr.contains("rlimit_as=disabled"),
        "{}",
        result.stderr
    );
}

#[test]
fn cap_reserve_refuses_without_cgroup_containment() {
    let _guard = acquire_heavy_session();
    let host = FakeHost::new();
    let marker = host.tmp.path().join("marker");
    let result = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--reserve",
            "8G",
            "1G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(result.code, 2, "{}", result.stderr);

    let result = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--policy",
            "reserve",
            "--reserve",
            "8G",
            "1G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert!(
        result.stderr.contains("requires cgroup-only containment"),
        "{}",
        result.stderr
    );
    assert!(!marker.exists());
}

#[test]
fn cap_reserve_refuses_below_cap_plus_reserve() {
    let _guard = acquire_heavy_session();
    let mut host = FakeHost::new();
    host.set_available(8 * 1024 * 1024);
    let marker = host.tmp.path().join("marker");
    let result = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--no-rlimit",
            "--policy",
            "reserve",
            "--reserve",
            "8G",
            "1G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stderr);
    assert_eq!(field(&fields, "reason"), "available_lt_cap_plus_reserve");
    assert!(!marker.exists());
}

#[test]
fn cap_exclusive_host_requires_intent_and_no_competitor() {
    let _guard = acquire_heavy_session();
    let host = FakeHost::new();
    let marker = host.tmp.path().join("marker");
    let allowed = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--no-rlimit",
            "--policy",
            "reserve",
            "--exclusive-host",
            "--exclusive-intent",
            "T11.122.4-test",
            "1G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(allowed.code, 0, "{}", allowed.stderr);
    assert!(
        allowed.stderr.contains("exclusive_host=1"),
        "{}",
        allowed.stderr
    );
    assert!(
        allowed.stderr.contains("lock_state=held"),
        "{}",
        allowed.stderr
    );
    assert!(
        allowed.stderr.contains("verdict=allow"),
        "{}",
        allowed.stderr
    );
    assert!(marker.exists());

    let marker2 = host.tmp.path().join("marker2");
    let missing_intent = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--no-rlimit",
            "--policy",
            "reserve",
            "--exclusive-host",
            "1G",
            "--",
            "touch",
            marker2.to_str().unwrap(),
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(missing_intent.code, 3, "{}", missing_intent.stderr);
    assert_eq!(
        field(&parse_fields(&missing_intent.stderr), "reason"),
        "exclusive_intent_missing"
    );
    assert!(!marker2.exists());

    host.add_process(4343, "competitor", 2 * 1024 * 1024, Some(2 * 1024 * 1024));
    let marker3 = host.tmp.path().join("marker3");
    let competitor = host.run_shell(
        "tools/cap.sh",
        &strings(&[
            "--no-rlimit",
            "--policy",
            "reserve",
            "--exclusive-host",
            "--exclusive-intent",
            "T11.122.4-test",
            "1G",
            "--",
            "touch",
            marker3.to_str().unwrap(),
        ]),
        &[("TEKMERION_CAP_RSS_PENDING", "1")],
    );
    assert_eq!(competitor.code, 3, "{}", competitor.stderr);
    assert_eq!(
        field(&parse_fields(&competitor.stderr), "reason"),
        "heavy_competitors"
    );
    assert!(!marker3.exists());
}

#[test]
fn nested_cap_sh_under_cgroup_only_contract_has_no_rlimit_as() {
    let _guard = acquire_heavy_session();
    let host = FakeHost::new();
    let parent_limit = parent_ulimit_v();
    let repo = repo_root();
    let env = host.env_pairs();
    let mut exports = String::from("set -u\n");
    exports.push_str("export TEKMERION_CAP_CGROUP_ONLY=1\n");
    exports.push_str(&format!(
        "export TEKMERION_CAP_CGROUP_REPO={}\n",
        shell_quote(&repo.to_string_lossy())
    ));
    exports.push_str("export TEKMERION_CAP_CGROUP_OWNER_PID=\"$BASHPID\"\n");
    let path = |p: &Path| shell_quote(&p.to_string_lossy());
    exports.push_str(&format!(
        "export MEM_POLICY_MEMINFO={}\n",
        path(&host.meminfo)
    ));
    exports.push_str(&format!(
        "export MEM_POLICY_PRESSURE={}\n",
        path(&host.pressure)
    ));
    exports.push_str(&format!("export MEM_POLICY_SWAPS={}\n", path(&host.swaps)));
    exports.push_str(&format!(
        "export MEM_POLICY_SELF_CGROUP={}\n",
        path(&host.self_cgroup)
    ));
    exports.push_str(&format!(
        "export MEM_POLICY_MOUNTS={}\n",
        path(&host.mounts)
    ));
    exports.push_str(&format!(
        "export MEM_POLICY_CGROUP_ROOT={}\n",
        path(&host.cgroup_root)
    ));
    exports.push_str(&format!("export MEM_POLICY_PROC={}\n", path(&host.proc)));
    exports.push_str(&format!(
        "export MEM_POLICY_LOCK_FILE={}\n",
        path(&host.lock_file)
    ));
    exports.push_str(&format!(
        "export MEM_POLICY_LOCK_DIR={}\n",
        path(&host.lock_dir)
    ));
    let cap = shell_quote(&repo.join("tools/cap.sh").to_string_lossy());
    exports.push_str(&format!(
        "{cap} --policy reserve --reserve 8G 1G -- {cap} --policy reserve --reserve 8G 1G -- bash -c 'ulimit -v'\n"
    ));
    exports.push_str("rc=$?\nexit \"$rc\"\n");

    // The script uses the test-host environment only through the exported
    // MEM_POLICY_* paths; pass the ambient env so the nested cap.sh reuses the
    // outer heavy-session lock when the test harness itself is capped.
    let run = run_os_env(&strings(&["bash", "-c", exports.as_str()]), &repo, &env);
    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(run.stdout.trim(), parent_limit, "stdout={}", run.stdout);
    assert!(
        run.stderr.matches("rlimit_as=disabled").count() >= 2,
        "{}",
        run.stderr
    );
    assert!(
        !run.stderr.contains("cannot set RLIMIT_AS"),
        "{}",
        run.stderr
    );
}

#[test]
fn decision_0026_200g_limit_and_refusals_unchanged() {
    let _guard = acquire_heavy_session();
    let host = FakeHost::new();
    let marker = host.tmp.path().join("rss-marker");
    let decision = repo_root().join(DECISION_0026_REL);
    let env = host.env_pairs();
    let above = run_shell_args(
        "tools/cap_rss.sh",
        &[
            "--policy",
            "reserve",
            "--decision",
            decision.to_str().unwrap(),
            "201G",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &env,
    );
    assert_eq!(above.code, 2, "{}", above.stderr);
    assert!(
        above.stderr.contains("exceeds the hard 200G maximum"),
        "{}",
        above.stderr
    );
    assert!(!marker.exists());

    let no_decision_200 = run_shell_args(
        "tools/cap_rss.sh",
        &["200G", "--", "touch", marker.to_str().unwrap()],
        &env,
    );
    assert_eq!(no_decision_200.code, 2, "{}", no_decision_200.stderr);
    assert!(
        no_decision_200
            .stderr
            .contains("exceeds the hard 28G maximum"),
        "{}",
        no_decision_200.stderr
    );
    assert!(!marker.exists());

    let no_decision_17 = run_shell_args(
        "tools/cap_rss.sh",
        &["17G", "--", "touch", marker.to_str().unwrap()],
        &env,
    );
    assert_eq!(no_decision_17.code, 2, "{}", no_decision_17.stderr);
    assert!(
        no_decision_17
            .stderr
            .contains("exceeds the 16G maximum without an authorization decision"),
        "{}",
        no_decision_17.stderr
    );
    assert!(!marker.exists());

    let text = fs::read_to_string(&decision).unwrap();
    assert!(text.contains("authorized-max-gb: 200"));
    assert!(text.contains("authorized-hard-max-gb: 200"));
}

#[test]
fn cap_rss_forwards_reserve_exclusive_flags_fail_closed() {
    let _guard = acquire_heavy_session();
    let host = FakeHost::new();
    let marker = host.tmp.path().join("rss-forward-marker");
    let env = host.env_pairs();
    let result = run_shell_args(
        "tools/cap_rss.sh",
        &[
            "--policy",
            "reserve",
            "--reserve",
            "8G",
            "--exclusive-host",
            "128M",
            "--",
            "touch",
            marker.to_str().unwrap(),
        ],
        &env,
    );
    assert_eq!(result.code, 3, "{}", result.stderr);
    let fields = parse_fields(&result.stderr);
    assert_eq!(field(&fields, "reason"), "exclusive_intent_missing");
    assert!(result.stderr.contains("mem_policy:"), "{}", result.stderr);
    assert!(!marker.exists());
}

#[test]
fn mem_guard_exclusive_mode_uses_same_gates() {
    let _guard = acquire_heavy_session();
    let mut host = FakeHost::new();
    let mut env = host.env_pairs();
    env.push((
        "MEMGUARD_MEMINFO".into(),
        host.meminfo.to_string_lossy().into_owned(),
    ));
    env.push((
        "MEMGUARD_PRESSURE".into(),
        host.pressure.to_string_lossy().into_owned(),
    ));
    let args = [
        "--policy",
        "reserve",
        "--cgroup-only",
        "--reserve",
        "8G",
        "--exclusive-host",
        "--exclusive-intent",
        "memguard-exclusive-test",
        "--cap",
        "16G",
    ];
    let result = run_shell_args("tools/mem_guard.sh", &args, &env);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(field(&fields, "exclusive_host"), "1");
    assert_eq!(field(&fields, "verdict"), "allow");

    host.set_swap(true);
    let mut env = host.env_pairs();
    env.push((
        "MEMGUARD_MEMINFO".into(),
        host.meminfo.to_string_lossy().into_owned(),
    ));
    env.push((
        "MEMGUARD_PRESSURE".into(),
        host.pressure.to_string_lossy().into_owned(),
    ));
    let result = run_shell_args("tools/mem_guard.sh", &args, &env);
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(field(&parse_fields(&result.stdout), "reason"), "swap_on");
}

#[test]
fn mem_guard_reserve_mode_uses_explicit_reserve() {
    let _guard = acquire_heavy_session();
    let mut host = FakeHost::new();
    let mut env = host.env_pairs();
    env.push((
        "MEMGUARD_MEMINFO".into(),
        host.meminfo.to_string_lossy().into_owned(),
    ));
    env.push((
        "MEMGUARD_PRESSURE".into(),
        host.pressure.to_string_lossy().into_owned(),
    ));
    let args = [
        "--policy",
        "reserve",
        "--cgroup-only",
        "--reserve",
        "8G",
        "--cap",
        "16G",
    ];
    let result = run_shell_args("tools/mem_guard.sh", &args, &env);
    assert_eq!(result.code, 0, "{}", result.stderr);
    let fields = parse_fields(&result.stdout);
    assert_eq!(
        field(&fields, "required_available_bytes"),
        (24 * GIB).to_string()
    );
    assert_eq!(field(&fields, "verdict"), "allow");

    host.set_available(23 * 1024 * 1024);
    let mut env = host.env_pairs();
    env.push((
        "MEMGUARD_MEMINFO".into(),
        host.meminfo.to_string_lossy().into_owned(),
    ));
    env.push((
        "MEMGUARD_PRESSURE".into(),
        host.pressure.to_string_lossy().into_owned(),
    ));
    let result = run_shell_args("tools/mem_guard.sh", &args, &env);
    assert_eq!(result.code, 3, "{}", result.stderr);
    assert_eq!(
        field(&parse_fields(&result.stdout), "reason"),
        "available_lt_cap_plus_reserve"
    );
}
