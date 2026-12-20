//! Integration tests for T11.131.0/1: Python port inventory CLI and shared
//! Rust tooling foundation. Uses temp fixtures only; no real `.py` is added.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tekmerion::tools::json;

fn fixture(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tekmerion-t11-131-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn run_cli(root: &Path, mode: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_port_inventory"))
        .args(["--root", root.to_str().unwrap(), mode])
        .output()
        .expect("run port_inventory")
}

#[test]
fn t11_131_0_inventory_cli_write_check_and_fail_closed() {
    let root = fixture("cli");
    write_file(
        &root,
        "tools/tekmerion_api.py",
        "#!/usr/bin/env python3\nimport argparse\n",
    );
    write_file(&root, "tools/todo_lint.py", "def lint():\n    return 1\n");
    write_file(&root, "tests/test_todo_lint.py", "import todo_lint\n");
    write_file(&root, ".bench/ignored.py", "print('ignored')\n");
    write_file(&root, "tools/call.sh", "python3 tools/todo_lint.py\n");

    let write = run_cli(&root, "--write");
    assert!(
        write.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&write.stderr)
    );
    let stdout = String::from_utf8_lossy(&write.stdout);
    assert!(
        stdout.contains("PORT_INVENTORY_WRITE_OK files=3"),
        "{stdout}"
    );
    let json_text = fs::read_to_string(root.join("research/rust-port-inventory.json")).unwrap();
    let document = json::parse(json_text.as_bytes()).unwrap();
    assert_eq!(
        document.get_str("schema"),
        Some("tekmerion.rust-port-inventory/1")
    );
    assert_eq!(document.get_u64("total_files"), Some(3));
    assert_eq!(document.get_bool("no_new_python"), Some(true));
    let files = document.get_array("files").unwrap();
    assert_eq!(files.len(), 3);
    assert!(files.iter().any(
        |file| file.get_str("path") == Some("tools/tekmerion_api.py")
            && file.get_str("status") == Some("blocking")
    ));
    assert!(files
        .iter()
        .any(|file| file.get_str("path") == Some("tools/todo_lint.py")
            && file.get_u64("callers_total").is_some()));
    let md = fs::read_to_string(root.join("research/rust-port-inventory.md")).unwrap();
    assert!(md.contains("## Migration order"));
    assert!(md.contains("No-new-Python rule"));

    let check = run_cli(&root, "--check");
    assert!(
        check.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&check.stderr)
    );
    assert!(String::from_utf8_lossy(&check.stdout).contains("PORT_INVENTORY_CHECK_OK files=3"));

    // New unclassified Python file: fail closed, refuse --write.
    write_file(&root, "novel.py", "print('new')\n");
    let check_new = run_cli(&root, "--check");
    assert!(!check_new.status.success());
    let stderr = String::from_utf8_lossy(&check_new.stderr);
    assert!(stderr.contains("unclassified-python"), "{stderr}");
    assert!(stderr.contains("novel.py"), "{stderr}");
    let write_refused = run_cli(&root, "--write");
    assert!(!write_refused.status.success());
    assert!(String::from_utf8_lossy(&write_refused.stderr).contains("unclassified-python"));
    fs::remove_file(root.join("novel.py")).unwrap();

    // Stale ledger after editing an existing file.
    write_file(&root, "tools/todo_lint.py", "def lint():\n    return 2\n");
    let stale = run_cli(&root, "--check");
    assert!(!stale.status.success());
    let stderr = String::from_utf8_lossy(&stale.stderr);
    assert!(stderr.contains("inventory-json-stale"), "{stderr}");
    assert!(stderr.contains("tools/todo_lint.py"), "{stderr}");
    let _ = fs::remove_dir_all(&root);
}
