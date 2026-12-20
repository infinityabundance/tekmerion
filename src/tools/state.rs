//! Deterministic time and state-directory helpers (T11.131.1).
//!
//! Tests can inject an epoch-millisecond clock through `TEKMERION_NOW_MS` (or
//! `TEKMERION_TEST_NOW_MS`) and override the state directory through
//! `TEKMERION_STATE_DIR` or an explicit argument. **Not on the verdict path.**

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const NOW_ENV: &str = "TEKMERION_NOW_MS";
pub const TEST_NOW_ENV: &str = "TEKMERION_TEST_NOW_MS";
pub const STATE_DIR_ENV: &str = "TEKMERION_STATE_DIR";
pub const DEFAULT_STATE_DIR: &str = ".bench/tekmerion-runs";

/// Wall clock in epoch milliseconds with an environment override for tests.
/// Unparseable override values are ignored rather than panicking; use
/// [`now_ms_with`] or [`now_ms_checked`] for explicit control.
pub fn now_ms() -> u64 {
    now_ms_checked().unwrap_or_else(|_| system_now_ms())
}

/// Return an error when an override is set but is not a non-negative integer.
pub fn now_ms_checked() -> Result<u64, String> {
    parse_now_override(|key| std::env::var(key).ok())
}

/// Pure injected lookup used by tests and deterministic tools. The lookup
/// order is `TEKMERION_NOW_MS`, then `TEKMERION_TEST_NOW_MS`, then system time.
pub fn parse_now_override<F>(lookup: F) -> Result<u64, String>
where
    F: Fn(&str) -> Option<String>,
{
    for key in [NOW_ENV, TEST_NOW_ENV] {
        if let Some(raw) = lookup(key) {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            return trimmed
                .parse::<u64>()
                .map_err(|_| format!("{key} must be a non-negative integer (got {raw:?})"));
        }
    }
    Ok(system_now_ms())
}

/// Deterministic clock wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    fixed_ms: Option<u64>,
}

impl Clock {
    pub const SYSTEM: Clock = Clock { fixed_ms: None };

    pub fn from_env() -> Result<Self, String> {
        let value = parse_now_override(|key| std::env::var(key).ok())?;
        Ok(Clock {
            fixed_ms: Some(value),
        })
    }

    pub fn fixed(ms: u64) -> Self {
        Clock { fixed_ms: Some(ms) }
    }

    pub fn now_ms(&self) -> u64 {
        self.fixed_ms.unwrap_or_else(system_now_ms)
    }

    pub fn is_fixed(&self) -> bool {
        self.fixed_ms.is_some()
    }
}

fn system_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Resolve the state directory. Precedence:
/// 1. explicit non-empty argument (absolute or repo-relative),
/// 2. `TEKMERION_STATE_DIR` (absolute or repo-relative),
/// 3. `<repo_root>/.bench/tekmerion-runs`.
pub fn resolve_state_dir(repo_root: &Path, explicit: Option<&str>) -> PathBuf {
    resolve_state_dir_with(repo_root, explicit, |key| std::env::var(key).ok())
}

pub fn resolve_state_dir_with<F>(repo_root: &Path, explicit: Option<&str>, lookup: F) -> PathBuf
where
    F: Fn(&str) -> Option<String>,
{
    let chosen = explicit
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            lookup(STATE_DIR_ENV)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        });
    match chosen {
        Some(raw) => {
            let path = PathBuf::from(raw);
            if path.is_absolute() {
                path
            } else {
                repo_root.join(path)
            }
        }
        None => repo_root.join(DEFAULT_STATE_DIR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injected_clock_is_used_before_system_time() {
        let fixed = parse_now_override(|key| match key {
            NOW_ENV => None,
            TEST_NOW_ENV => Some(" 1700000000123 ".to_string()),
            _ => None,
        })
        .unwrap();
        assert_eq!(fixed, 1_700_000_000_123);
        let primary = parse_now_override(|key| match key {
            NOW_ENV => Some("42".to_string()),
            TEST_NOW_ENV => Some("99".to_string()),
            _ => None,
        })
        .unwrap();
        assert_eq!(primary, 42);
        assert!(parse_now_override(|key| match key {
            NOW_ENV => Some("not-a-number".to_string()),
            _ => None,
        })
        .is_err());
        let clock = Clock::fixed(7);
        assert!(clock.is_fixed());
        assert_eq!(clock.now_ms(), 7);
        assert!(!Clock::SYSTEM.is_fixed());
        assert!(Clock::SYSTEM.now_ms() > 0);
    }

    #[test]
    fn state_dir_precedence_and_relative_resolution() {
        let root = Path::new("/repo");
        assert_eq!(
            resolve_state_dir_with(root, None, |_| None),
            PathBuf::from("/repo/.bench/tekmerion-runs")
        );
        assert_eq!(
            resolve_state_dir_with(root, None, |key| {
                (key == STATE_DIR_ENV).then(|| "custom/state".to_string())
            }),
            PathBuf::from("/repo/custom/state")
        );
        assert_eq!(
            resolve_state_dir_with(root, Some("explicit"), |key| {
                (key == STATE_DIR_ENV).then(|| "ignored".to_string())
            }),
            PathBuf::from("/repo/explicit")
        );
        assert_eq!(
            resolve_state_dir_with(root, Some("/abs/state"), |_| None),
            PathBuf::from("/abs/state")
        );
        assert_eq!(
            resolve_state_dir_with(root, Some("  "), |key| {
                (key == STATE_DIR_ENV).then(|| "/env/state".to_string())
            }),
            PathBuf::from("/env/state")
        );
    }
}
