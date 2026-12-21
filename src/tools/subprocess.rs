//! Bounded subprocess helper for Rust tooling (T11.131.1).
//!
//! Runs an argv vector without a shell, captures bounded stdout/stderr on
//! reader threads (draining the pipes to avoid deadlock while truncating the
//! stored prefix), optionally places the child in its own process group and
//! enforces a wall-clock timeout by killing the whole process group.
//! **Not on the verdict path.**

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct SubprocessOptions {
    pub cwd: Option<PathBuf>,
    pub timeout_ms: Option<u64>,
    pub max_output_bytes: usize,
    pub new_process_group: bool,
    pub stdin_null: bool,
    pub env_clear: bool,
    pub envs: Vec<(String, String)>,
    pub kill_grace_ms: u64,
}

impl Default for SubprocessOptions {
    fn default() -> Self {
        SubprocessOptions {
            cwd: None,
            timeout_ms: None,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
            new_process_group: true,
            stdin_null: true,
            env_clear: false,
            envs: Vec::new(),
            kill_grace_ms: 500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubprocessOutput {
    pub argv: Vec<String>,
    pub exit_code: Option<i32>,
    pub success: bool,
    pub timed_out: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub duration_ms: u64,
}

impl SubprocessOutput {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn stderr_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubprocessError {
    pub message: String,
}

impl std::fmt::Display for SubprocessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SubprocessError {}

/// Run `argv` with bounded output and optional timeout/process-group cleanup.
pub fn run(
    argv: &[String],
    options: &SubprocessOptions,
) -> Result<SubprocessOutput, SubprocessError> {
    if argv.is_empty() {
        return Err(SubprocessError {
            message: "empty argv".to_string(),
        });
    }
    let started = Instant::now();
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    if let Some(cwd) = &options.cwd {
        command.current_dir(cwd);
    }
    if options.stdin_null {
        command.stdin(Stdio::null());
    } else {
        command.stdin(Stdio::inherit());
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if options.env_clear {
        command.env_clear();
    }
    for (key, value) in &options.envs {
        command.env(key, value);
    }

    #[cfg(unix)]
    if options.new_process_group {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid` is async-signal-safe and only changes the child's
        // session/process group before exec.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() == -1 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
    }

    let mut child = command.spawn().map_err(|error| SubprocessError {
        message: format!("cannot start {}: {error}", argv[0]),
    })?;
    let child_pid = child.id();
    let max_bytes = options.max_output_bytes;
    let stdout_handle = child
        .stdout
        .take()
        .map(|pipe| std::thread::spawn(move || read_bounded(pipe, max_bytes)));
    let stderr_handle = child
        .stderr
        .take()
        .map(|pipe| std::thread::spawn(move || read_bounded(pipe, max_bytes)));

    let deadline = options
        .timeout_ms
        .map(|ms| started + Duration::from_millis(ms));
    let mut timed_out = false;
    let mut status = None;
    loop {
        match child.try_wait() {
            Ok(Some(exited)) => {
                status = Some(exited);
                break;
            }
            Ok(None) => {
                if let Some(deadline) = deadline {
                    if Instant::now() >= deadline {
                        timed_out = true;
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => {
                return Err(SubprocessError {
                    message: format!("cannot wait for {}: {error}", argv[0]),
                });
            }
        }
    }

    if timed_out {
        #[cfg(unix)]
        if options.new_process_group {
            kill_process_group(child_pid as i32, libc::SIGTERM);
        }
        let grace_deadline = Instant::now() + Duration::from_millis(options.kill_grace_ms);
        loop {
            match child.try_wait() {
                Ok(Some(exited)) => {
                    status = Some(exited);
                    break;
                }
                Ok(None) => {
                    if Instant::now() >= grace_deadline {
                        #[cfg(unix)]
                        if options.new_process_group {
                            kill_process_group(child_pid as i32, libc::SIGKILL);
                        }
                        let _ = child.kill();
                        match child.wait() {
                            Ok(exited) => status = Some(exited),
                            Err(error) => {
                                return Err(SubprocessError {
                                    message: format!("cannot reap timed-out {}: {error}", argv[0]),
                                });
                            }
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(error) => {
                    return Err(SubprocessError {
                        message: format!("cannot wait for timed-out {}: {error}", argv[0]),
                    });
                }
            }
        }
        // Ensure stragglers in the group are gone even if the leader exited on TERM.
        #[cfg(unix)]
        if options.new_process_group {
            kill_process_group(child_pid as i32, libc::SIGKILL);
        }
    }

    let (stdout, stdout_truncated) = join_reader(stdout_handle);
    let (stderr, stderr_truncated) = join_reader(stderr_handle);
    let exit_code = status.and_then(|status| status.code());
    let success = status.is_some_and(|status| status.success()) && !timed_out;
    Ok(SubprocessOutput {
        argv: argv.to_vec(),
        exit_code,
        success,
        timed_out,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

fn join_reader(handle: Option<std::thread::JoinHandle<(Vec<u8>, bool)>>) -> (Vec<u8>, bool) {
    match handle {
        Some(handle) => handle.join().unwrap_or_else(|_| (Vec::new(), true)),
        None => (Vec::new(), false),
    }
}

fn read_bounded<R: Read>(mut reader: R, max_bytes: usize) -> (Vec<u8>, bool) {
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() < max_bytes {
                    let take = (max_bytes - out.len()).min(n);
                    out.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => {
                truncated = true;
                break;
            }
        }
    }
    (out, truncated)
}

/// Send `signal` to a process group (`pgid` must be positive).
///
/// Non-Unix has no POSIX process groups: returns `false`; timeout cleanup
/// still falls back to `Child::kill` for the direct child.
pub fn kill_process_group(pgid: i32, signal: i32) -> bool {
    if pgid <= 0 {
        return false;
    }
    #[cfg(unix)]
    {
        // SAFETY: kill(2) with a negative pid addresses the process group.
        unsafe { libc::kill(-pgid, signal) == 0 }
    }
    #[cfg(not(unix))]
    {
        let _ = signal;
        false
    }
}

pub fn argv(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn captures_stdout_stderr_and_exit_status() {
        let output = run(
            &argv(&["/bin/sh", "-c", "printf out; printf err >&2; exit 3"]),
            &SubprocessOptions {
                new_process_group: false,
                ..SubprocessOptions::default()
            },
        )
        .unwrap();
        assert_eq!(output.stdout_lossy(), "out");
        assert_eq!(output.stderr_lossy(), "err");
        assert_eq!(output.exit_code, Some(3));
        assert!(!output.success);
        assert!(!output.timed_out);
        assert!(!output.stdout_truncated);
    }

    #[cfg(unix)]
    #[test]
    fn bounds_captured_output_and_reports_truncation() {
        let output = run(
            &argv(&["/bin/sh", "-c", "printf 0123456789; printf abcdef >&2"]),
            &SubprocessOptions {
                max_output_bytes: 4,
                new_process_group: false,
                ..SubprocessOptions::default()
            },
        )
        .unwrap();
        assert_eq!(output.stdout_lossy(), "0123");
        assert!(output.stdout_truncated);
        assert_eq!(output.stderr_lossy(), "abcd");
        assert!(output.stderr_truncated);
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_the_process_group_and_returns_quickly() {
        let started = Instant::now();
        let output = run(
            &argv(&["/bin/sh", "-c", "sleep 30 & wait"]),
            &SubprocessOptions {
                timeout_ms: Some(150),
                kill_grace_ms: 100,
                ..SubprocessOptions::default()
            },
        )
        .unwrap();
        assert!(output.timed_out);
        assert!(!output.success);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "timeout took {:?}",
            started.elapsed()
        );
    }

    #[cfg(unix)]
    #[test]
    fn cwd_and_environment_are_applied_and_spawn_errors_are_clean() {
        let dir = std::env::temp_dir();
        let output = run(
            &argv(&[
                "/bin/sh",
                "-c",
                "printf %s \"$TEKMERION_SUBPROC_TEST\"; pwd",
            ]),
            &SubprocessOptions {
                cwd: Some(dir.clone()),
                new_process_group: false,
                envs: vec![("TEKMERION_SUBPROC_TEST".into(), "value".into())],
                ..SubprocessOptions::default()
            },
        )
        .unwrap();
        let text = output.stdout_lossy();
        assert!(text.starts_with("value"));
        assert!(text.contains(dir.to_string_lossy().as_ref()));
        let error = run(
            &argv(&["/nonexistent/tekmerion-subprocess-binary"]),
            &SubprocessOptions::default(),
        )
        .unwrap_err();
        assert!(error.message.contains("cannot start"));
        let error = run(&[], &SubprocessOptions::default()).unwrap_err();
        assert!(error.message.contains("empty argv"));
    }
}
