//! Process resource sampling, signal handling and terminal helpers for the
//! native Rust CLI (T11.130.4/T11.130.6). **Not on the verdict path.**
//!
//! Resource numbers are real: `/proc/self/status` for `VmRSS`/`VmHWM`/`VmSize`
//! and `/proc/meminfo` for `MemAvailable`. When a proc file is unreadable the
//! fields are `None` and callers render them as unavailable, never as zero.

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
static TERMINATE_REQUESTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, Default)]
pub struct MemSample {
    pub rss_bytes: Option<u64>,
    pub peak_rss_bytes: Option<u64>,
    pub vm_size_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemMemory {
    pub total_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
}

/// Read `/proc/self/status` fields `VmRSS`, `VmHWM`, `VmSize` (values are kB).
pub fn sample_self_memory() -> MemSample {
    let mut buffer = Vec::with_capacity(2048);
    sample_self_memory_into(&mut buffer)
}

/// Same readings as [`sample_self_memory`], reading into a caller-owned buffer
/// so repeated samples reuse one allocation.
fn sample_self_memory_into(buffer: &mut Vec<u8>) -> MemSample {
    use std::io::Read;
    buffer.clear();
    let Ok(mut file) = std::fs::File::open("/proc/self/status") else {
        return MemSample::default();
    };
    if file.read_to_end(buffer).is_err() {
        return MemSample::default();
    }
    let mut sample = MemSample::default();
    for line in buffer.split(|byte| *byte == b'\n') {
        let Some(colon) = line.iter().position(|byte| *byte == b':') else {
            continue;
        };
        let key = &line[..colon];
        if !matches!(key, b"VmRSS" | b"VmHWM" | b"VmSize") {
            continue;
        }
        let rest = &line[colon + 1..];
        let mut start = 0;
        while start < rest.len() && rest[start].is_ascii_whitespace() {
            start += 1;
        }
        let mut end = start;
        while end < rest.len() && !rest[end].is_ascii_whitespace() {
            end += 1;
        }
        let value = if end > start {
            std::str::from_utf8(&rest[start..end])
                .ok()
                .and_then(|word| word.parse::<u64>().ok())
                .map(|kb| kb.saturating_mul(1024))
        } else {
            None
        };
        match key {
            b"VmRSS" => sample.rss_bytes = value,
            b"VmHWM" => sample.peak_rss_bytes = value,
            b"VmSize" => sample.vm_size_bytes = value,
            _ => {}
        }
    }
    sample
}

/// Samples `/proc/self/status` at most once per 100 ms (10 Hz) and returns
/// the sample together with its age in milliseconds. The age is reported so a
/// cached live reading is never mistaken for a fresh one.
pub struct ResourceSampler {
    last: Option<(std::time::Instant, MemSample)>,
    buffer: Vec<u8>,
}

impl Default for ResourceSampler {
    fn default() -> Self {
        ResourceSampler {
            last: None,
            buffer: Vec::with_capacity(2048),
        }
    }
}

impl ResourceSampler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sample(&mut self) -> (MemSample, u64) {
        let now = std::time::Instant::now();
        if let Some((at, sample)) = self.last {
            let elapsed = now.duration_since(at);
            if elapsed < std::time::Duration::from_millis(100) {
                return (sample, elapsed.as_millis() as u64);
            }
        }
        let sample = sample_self_memory_into(&mut self.buffer);
        self.last = Some((now, sample));
        (sample, 0)
    }
}

/// Process CPU time (user + system) in milliseconds from `/proc/self/stat`.
/// Returns `None` when `/proc/self/stat` is unreadable or malformed (for
/// example on a non-Linux/non-Unix host without procfs).
pub fn process_cpu_time_ms() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The comm field may contain spaces and parentheses; fields after the last
    // ')' are the fixed /proc layout starting at field 3 (state).
    let close = text.rfind(')')?;
    let rest = text.get(close + 2..)?;
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // field 3 state = index 0; utime field 14 = index 11; stime field 15 = index 12
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    let total_ticks = utime.saturating_add(stime);
    Some(total_ticks.saturating_mul(1000) / clock_ticks_per_second())
}

fn clock_ticks_per_second() -> u64 {
    #[cfg(unix)]
    {
        // SAFETY: sysconf(_SC_CLK_TCK) reads a process-independent constant.
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if ticks > 0 {
            return ticks as u64;
        }
    }
    100
}

/// Read `/proc/meminfo` `MemTotal` and `MemAvailable` (values are kB).
pub fn system_memory() -> SystemMemory {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return SystemMemory::default();
    };
    let mut memory = SystemMemory::default();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let value = parts
            .next()
            .and_then(|word| word.parse::<u64>().ok())
            .map(|kb| kb.saturating_mul(1024));
        match key {
            "MemTotal:" => memory.total_bytes = value,
            "MemAvailable:" => memory.available_bytes = value,
            _ => {}
        }
    }
    memory
}

#[cfg(unix)]
extern "C" fn handle_sigint(_signal: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

#[cfg(unix)]
extern "C" fn handle_sigterm(_signal: libc::c_int) {
    TERMINATE_REQUESTED.store(true, Ordering::SeqCst);
}

/// Install SIGINT/SIGTERM handlers that set a flag checked at phase/event
/// boundaries. The handler does no allocation and only stores an atomic.
///
/// On non-Unix platforms POSIX signals are not available: this returns `false`
/// and installs nothing. Interactive interruption is then unavailable; budgets
/// still fail closed where enforced by the caller, and no signal is silently
/// pretended to be handled.
pub fn install_signal_handlers() -> bool {
    #[cfg(unix)]
    {
        // SAFETY: `signal` with a handler that only writes a static atomic is
        // async-signal-safe. We install plain function pointers with the
        // `sighandler_t` signature expected by libc.
        unsafe {
            let previous_int = libc::signal(
                libc::SIGINT,
                handle_sigint as *const () as libc::sighandler_t,
            );
            let previous_term = libc::signal(
                libc::SIGTERM,
                handle_sigterm as *const () as libc::sighandler_t,
            );
            previous_int != libc::SIG_ERR && previous_term != libc::SIG_ERR
        }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Whether POSIX process-group signalling and liveness probing are available.
/// Unix provides both; non-Unix callers must fail closed/structured instead of
/// assuming a process group can be signalled or probed.
pub fn process_control_supported() -> bool {
    cfg!(unix)
}

/// Whether process liveness can be probed on this platform.
pub fn process_liveness_supported() -> bool {
    cfg!(unix)
}

pub fn interrupt_requested() -> bool {
    INTERRUPTED.load(Ordering::SeqCst) || TERMINATE_REQUESTED.load(Ordering::SeqCst)
}

pub fn interrupt_or_terminate_distinguished() -> (bool, bool) {
    (
        INTERRUPTED.load(Ordering::SeqCst),
        TERMINATE_REQUESTED.load(Ordering::SeqCst),
    )
}

pub fn clear_interrupt() {
    INTERRUPTED.store(false, Ordering::SeqCst);
    TERMINATE_REQUESTED.store(false, Ordering::SeqCst);
}

/// Test hook: request graceful interruption without sending a signal.
pub fn request_interrupt_for_test() {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Send a signal to a process group (used for detached children).
///
/// Non-Unix has no POSIX process groups: returns `false` and does nothing.
/// Callers that require process-group control check
/// [`process_control_supported`] first and fail closed with a structured
/// unsupported error.
pub fn signal_process_group(pgid: i32, signal: i32) -> bool {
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

/// Whether a process with `pid` is alive.
///
/// On non-Unix POSIX `kill(pid, 0)` is unavailable. The fallback is
/// conservative for a non-zero pid (reports `true`/unknown-as-alive) so a
/// recorded running/paused run is never falsely declared stale; callers that
/// surface liveness as data check [`process_liveness_supported`] and report it
/// unavailable instead.
pub fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(unix)]
    {
        // SAFETY: kill(pid, 0) probes existence without sending a signal.
        unsafe { libc::kill(pid as i32, 0) == 0 }
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Terminal width in columns: `COLUMNS` first, then the kernel ioctl on
/// stdout, then 80. Clamped to 20..=240 for stable layouts.
pub fn terminal_width() -> usize {
    if let Ok(value) = std::env::var("COLUMNS") {
        if let Ok(width) = value.trim().parse::<usize>() {
            if width > 0 {
                return width.clamp(20, 240);
            }
        }
    }
    #[cfg(unix)]
    {
        // SAFETY: TIOCGWINSZ fills a `winsize` struct; a zeroed struct is valid.
        unsafe {
            let mut size: libc::winsize = std::mem::zeroed();
            if libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) == 0 && size.ws_col > 0
            {
                return (size.ws_col as usize).clamp(20, 240);
            }
        }
    }
    80
}

pub fn stderr_is_terminal() -> bool {
    std::io::stderr().is_terminal()
}

pub fn stdout_is_terminal() -> bool {
    std::io::stdout().is_terminal()
}

/// True when running under common CI environments. CI output avoids spinner
/// frames, ANSI clears and OSC sequences.
pub fn ci_detected() -> bool {
    if std::env::var_os("CI").is_some_and(|value| {
        let text = value.to_string_lossy().trim().to_ascii_lowercase();
        !text.is_empty() && text != "0" && text != "false"
    }) {
        return true;
    }
    [
        "GITHUB_ACTIONS",
        "GITLAB_CI",
        "BUILDKITE",
        "TEAMCITY_VERSION",
    ]
    .iter()
    .any(|name| std::env::var_os(name).is_some())
}

pub fn reduced_motion_env() -> bool {
    std::env::var("TEKMERION_REDUCED_MOTION")
        .map(|value| {
            let text = value.trim().to_ascii_lowercase();
            !text.is_empty() && text != "0" && text != "false"
        })
        .unwrap_or(false)
}

pub fn no_color_env() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_cpu_time_is_available_on_linux() {
        if std::path::Path::new("/proc/self/stat").exists() {
            assert!(process_cpu_time_ms().is_some());
        }
    }

    #[test]
    fn self_memory_is_readable_on_linux() {
        let sample = sample_self_memory();
        assert!(sample.rss_bytes.is_some() || !PathHasProc::present());
        if let Some(rss) = sample.rss_bytes {
            assert!(rss > 0);
        }
    }

    struct PathHasProc;
    impl PathHasProc {
        fn present() -> bool {
            std::path::Path::new("/proc/self/status").exists()
        }
    }

    #[test]
    fn terminal_width_is_clamped() {
        let width = terminal_width();
        assert!((20..=240).contains(&width));
    }

    #[test]
    fn signal_flag_can_be_set_and_cleared() {
        clear_interrupt();
        assert!(!interrupt_requested());
        request_interrupt_for_test();
        assert!(interrupt_requested());
        clear_interrupt();
        assert!(!interrupt_requested());
    }

    #[test]
    fn platform_process_control_and_liveness_capabilities_match_cfg() {
        assert_eq!(process_control_supported(), cfg!(unix));
        assert_eq!(process_liveness_supported(), cfg!(unix));
        // Non-positive process groups are always rejected without signalling.
        assert!(!signal_process_group(0, 15));
        assert!(!signal_process_group(-7, 15));
        // PID zero is never alive on any platform.
        assert!(!process_alive(0));
    }

    #[cfg(unix)]
    #[test]
    fn unix_signal_handlers_install_and_probe_self() {
        assert!(install_signal_handlers());
        // Our own pid is alive on Unix.
        assert!(process_alive(std::process::id()));
    }

    #[cfg(not(unix))]
    #[test]
    fn non_unix_fallbacks_fail_closed_and_never_panic() {
        assert!(!install_signal_handlers());
        assert!(!signal_process_group(1, 15));
        // Unknown liveness is conservative for a non-zero pid.
        assert!(process_alive(1));
    }
}
