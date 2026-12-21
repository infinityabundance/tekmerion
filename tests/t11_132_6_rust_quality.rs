//! T11.132.6 regression tests for the targeted Rust quality fixes.
//! Native Rust only; temp directories only; no Python runtime, network, kernel
//! build or protected path access.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use tekmerion::tools::postcond::{ArithmeticExpr, SemanticRole, Ty};
use tekmerion::tools::py_json::J;
use tekmerion::tools::redteam_common::{CliOptions, Suite};
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        let path = std::env::temp_dir().join(format!(
            "tekmerion-t11-132-6-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[cfg(unix)]
fn write_executable(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).unwrap();
}

#[test]
fn redteam_empty_argv_is_recorded_without_panicking() {
    let temp = TempDir::new("redteam-empty-argv");
    let mut suite = Suite::new(temp.path(), Box::new(|text: &str| text.to_string()));
    suite.cli(
        "attack-empty",
        "category",
        "target",
        "attack",
        "expected-refusal",
        &[],
        "TOKEN",
        CliOptions::default(),
    );
    assert_eq!(suite.results.len(), 1);
    let record = &suite.results[0];
    assert_eq!(record.get("actual_rc"), Some(&J::Null));
    assert_eq!(
        record.get("actual_outcome").and_then(J::as_str),
        Some("empty argv")
    );
    assert_eq!(record.get("refused"), Some(&J::Bool(false)));
    assert_eq!(record.get("command").and_then(J::as_str), Some(""));
    assert_eq!(
        record.get("evidence_sha256").and_then(J::as_str),
        Some(sha256::hex(b"empty argv").as_str())
    );
}

#[test]
fn postcond_duplicate_and_empty_roles_are_reported_in_name_order() {
    let expr = ArithmeticExpr::Var("a".to_string());
    let role = |name: &str| SemanticRole {
        ty: Ty::Nat,
        role: name.to_string(),
    };

    let mut duplicate = HashMap::new();
    duplicate.insert("b".to_string(), role("same"));
    duplicate.insert("a".to_string(), role("same"));
    let error = expr.semantic_key(&duplicate).unwrap_err();
    assert_eq!(
        error.message,
        "duplicate semantic role `same` shared by `a` and `b`"
    );

    let mut empty = HashMap::new();
    empty.insert("b".to_string(), role("right"));
    empty.insert("a".to_string(), role(""));
    let error = expr.semantic_key(&empty).unwrap_err();
    assert_eq!(error.message, "empty semantic role for `a`");
}

#[cfg(unix)]
#[test]
fn sealed_clean_image_ocamlobjinfo_captures_stdout() {
    let temp = TempDir::new("ocamlobjinfo-ok");
    let h_dir = temp.path().join("hol");
    let tool = h_dir.join("_opam/bin/ocamlobjinfo");
    write_executable(
        &tool,
        "#!/bin/sh\nprintf 'Name: demo.cmx\\nCRC of implementation: 0123456789abcdef\\n'\n",
    );
    let obj = temp.path().join("obj.cmx");
    fs::write(&obj, b"fixture").unwrap();
    let parsed =
        tekmerion::tools::sealed_clean_image::ocamlobjinfo_with_timeout(&h_dir, &obj, 5_000)
            .expect("fake ocamlobjinfo should succeed");
    assert_eq!(parsed.get("file").and_then(J::as_str), Some("obj.cmx"));
    let units = parsed.get("units").and_then(J::as_arr).expect("units");
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].get("name").and_then(J::as_str), Some("demo.cmx"));
    assert_eq!(
        units[0].get("crc").and_then(J::as_str),
        Some("0123456789abcdef")
    );
}

#[cfg(unix)]
#[test]
fn sealed_clean_image_ocamlobjinfo_timeout_kills_the_process_group() {
    let temp = TempDir::new("ocamlobjinfo-timeout");
    let h_dir = temp.path().join("hol");
    let tool = h_dir.join("_opam/bin/ocamlobjinfo");
    let pid_file = temp.path().join("sleep.pid");
    let script = format!(
        "#!/bin/sh\ntrap '' TERM\nsleep 30 &\necho $! > {}\nwait\n",
        pid_file.display()
    );
    write_executable(&tool, &script);
    let obj = temp.path().join("obj.cmx");
    fs::write(&obj, b"fixture").unwrap();

    let started = Instant::now();
    let error = tekmerion::tools::sealed_clean_image::ocamlobjinfo_with_timeout(&h_dir, &obj, 300)
        .expect_err("hanging ocamlobjinfo must time out");
    assert!(error.contains("timed out after 300ms"), "error: {error}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "timeout took {:?}",
        started.elapsed()
    );

    let pid_text = fs::read_to_string(&pid_file).expect("fake script must record sleep pid");
    let sleep_pid: i32 = pid_text.trim().parse().expect("numeric pid");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        // SAFETY: kill(pid, 0) only probes whether the process still exists.
        let alive = unsafe { libc::kill(sleep_pid, 0) } == 0;
        if !alive {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "sleep child {sleep_pid} survived the process-group timeout"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn tekmerion_detach_log_fallback_has_no_panic_unwrap() {
    let source = fs::read_to_string(repo_root().join("src/bin/tekmerion.rs")).unwrap();
    assert!(
        !source.contains("fs::File::create(&log_path).unwrap()"),
        "detach log fallback must return a structured error, not panic"
    );
    assert!(source.contains("cannot duplicate detach log"));
}
