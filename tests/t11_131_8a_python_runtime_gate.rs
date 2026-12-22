//! T11.131.8a gate tests: no-new-Python (`port_inventory --check`) and no
//! Python runtime invocation in active hooks/scripts/CI/README
//! (`python_runtime_gate`), plus the native `script_support` helpers that
//! replace inline Python in migrated wrappers.

use std::fs;
use std::path::Path;

use tekmerion::tools::python_runtime_gate::{check_with_exceptions, LegacyException};

#[path = "t11_131_8a_support/mod.rs"]
mod support;

use crate::support::*;

fn write_script(root: &Path, rel: &str, body: &str) {
    write_text(root, rel, body);
}

#[test]
fn test_python_runtime_gate_real_repository_is_clean() {
    let run = run_bin(
        "python_runtime_gate",
        &[
            "--root".to_string(),
            repo_root().to_string_lossy().into_owned(),
            "--list-exceptions".to_string(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(
        run.stdout.contains("PYTHON_RUNTIME_GATE_OK"),
        "{}",
        run.combined()
    );
    assert!(run.stdout.contains("exceptions=0"), "{}", run.stdout);

    let inv = run_bin(
        "port_inventory",
        &[
            "--root".to_string(),
            repo_root().to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(inv.code, 0, "{}", inv.combined());
    assert!(inv.stdout.contains("PORT_INVENTORY_CHECK_OK"));
}

#[test]
fn test_python_runtime_gate_refuses_native_available_invocation() {
    let tmp = TempDir::new("gate-native");
    let root = tmp.path();
    write_script(root, "tools/foo.py", "print('x')\n");
    write_script(root, "src/bin/foo.rs", "fn main() {}\n");
    write_script(root, "tools/run.sh", "#!/bin/sh\npython3 tools/foo.py\n");
    let run = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("python-invocation-native-available"));
    assert!(run.stderr.contains("tools/run.sh:2"));
    assert!(run.stderr.contains("python-file-unexpected"));
}

#[test]
fn test_python_runtime_gate_refuses_unlisted_python_file_but_allows_frozen_oracle() {
    let tmp = TempDir::new("gate-py-file");
    let root = tmp.path();
    write_script(root, "tools/new_tool.py", "print('new')\n");
    let run = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(
        run.stderr
            .contains("python-file-unexpected tools/new_tool.py:1"),
        "{}",
        run.stderr
    );

    write_script(
        root,
        "research/rust-oracle-manifest.json",
        "{\"oracles\":[{\"path\":\"tools/new_tool.py\"}]}\n",
    );
    let frozen = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(frozen.code, 0, "{}", frozen.combined());
    assert!(frozen.stdout.contains("exceptions=0"), "{}", frozen.stdout);

    fs::remove_file(root.join("research/rust-oracle-manifest.json")).unwrap();
    write_script(
        root,
        "research/rust-port-inventory.json",
        "{\"files\":[{\"path\":\"tools/new_tool.py\",\"status\":\"ported\"}]}\n",
    );
    let inventoried = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(inventoried.code, 0, "{}", inventoried.combined());

    // A retired/deleted inventoried Python path must be refused if re-added.
    write_script(
        root,
        "research/rust-port-inventory.json",
        "{\"files\":[{\"path\":\"tools/new_tool.py\",\"status\":\"retired\"}]}\n",
    );
    let retired = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(retired.code, 1, "{}", retired.combined());
    assert!(
        retired
            .stderr
            .contains("python-file-unexpected tools/new_tool.py:1"),
        "{}",
        retired.stderr
    );
}

#[test]
fn test_python_runtime_gate_refuses_python_test_and_inline_python() {
    let tmp = TempDir::new("gate-test");
    let root = tmp.path();
    write_script(
        root,
        "tests/run.sh",
        "#!/bin/sh\npython3 -m unittest tests.test_x\n",
    );
    let run = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("python-test-invocation"));

    let tmp = TempDir::new("gate-inline");
    let root = tmp.path();
    write_script(
        root,
        "tools/inline.sh",
        "#!/bin/sh\npython3 - <<'PY'\nprint('hi')\nPY\n",
    );
    let run = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(run.code, 1, "{}", run.combined());
    assert!(run.stderr.contains("python-runtime-invocation"));
}

#[test]
fn test_python_runtime_gate_allowlist_is_exact_and_documented() {
    let tmp = TempDir::new("gate-allow");
    let root = tmp.path();
    write_script(
        root,
        "tools/legacy.sh",
        "#!/bin/sh\npython3 inline-helper\n",
    );
    let run = run_bin(
        "python_runtime_gate",
        &["--root".to_string(), root.to_string_lossy().into_owned()],
    );
    assert_eq!(run.code, 1, "{}", run.combined());
    let exceptions = [LegacyException {
        path: "tools/legacy.sh",
        fragment: "python3 inline-helper",
        reason: "test exception",
    }];
    let result = check_with_exceptions(root, &exceptions);
    assert!(result.ok(), "{:?}", result.problems);
    assert_eq!(result.exceptions.len(), 1);
    assert!(result.summary().contains("exceptions=1"));
}

#[test]
fn test_port_inventory_refuses_new_unclassified_python_fixture() {
    let tmp = TempDir::new("gate-new-py");
    let root = tmp.path();
    write_text(root, "tools/tekmerion_api.py", "print('classified')\n");
    let write = run_bin(
        "port_inventory",
        &[
            "--root".to_string(),
            root.to_string_lossy().into_owned(),
            "--write".to_string(),
        ],
    );
    assert_eq!(write.code, 0, "{}", write.combined());
    write_text(root, "new_script.py", "print('new')\n");
    let check = run_bin(
        "port_inventory",
        &[
            "--root".to_string(),
            root.to_string_lossy().into_owned(),
            "--check".to_string(),
        ],
    );
    assert_eq!(check.code, 1, "{}", check.combined());
    assert!(check.stderr.contains("unclassified-python"));
    assert!(check.stderr.contains("new_script.py"));
}

#[test]
fn test_script_support_problem_query_and_csv_field() {
    let tmp = TempDir::new("script-support");
    let root = tmp.path();
    let problems = root.join("problems.json");
    fs::write(&problems, "{\"arm.x.T_CORRECT\":{\"query\":\"`t = x`\"}}\n").unwrap();
    let out = root.join("query.txt");
    let run = run_bin(
        "script_support",
        &[
            "problem-query".into(),
            "--problems".into(),
            problems.to_string_lossy().into_owned(),
            "--task".into(),
            "arm.x.T_CORRECT".into(),
            "--out".into(),
            out.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert_eq!(fs::read_to_string(&out).unwrap(), "`t = x`");

    let csv = root.join("bindings.csv");
    fs::write(
        &csv,
        "task,object_path,object,object_sha256\n\
         arm.x.T_CORRECT,obj/a.o,obj/fallback.o,ABCDEF\n\
         arm.y.U_CORRECT,obj/b.o,,1234\n",
    )
    .unwrap();
    let run = run_bin(
        "script_support",
        &[
            "csv-field".into(),
            "--csv".into(),
            csv.to_string_lossy().into_owned(),
            "--task".into(),
            "arm.x.T_CORRECT".into(),
            "--field".into(),
            "object_path".into(),
            "--fallback".into(),
            "object".into(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert_eq!(run.stdout.trim(), "obj/a.o");
    let run = run_bin(
        "script_support",
        &[
            "csv-field".into(),
            "--csv".into(),
            csv.to_string_lossy().into_owned(),
            "--task".into(),
            "arm.x.T_CORRECT".into(),
            "--field".into(),
            "object_sha256".into(),
            "--trim-lower".into(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert_eq!(run.stdout.trim(), "abcdef");
}

#[test]
fn test_script_support_barrier_log_round_trip() {
    let tmp = TempDir::new("script-support-barrier");
    let log = tmp.path().join("barrier.log");
    let run = run_bin_in(
        "script_support",
        &[
            "barrier-log".into(),
            "init".into(),
            "--log".into(),
            log.to_string_lossy().into_owned(),
            "--cwd".into(),
            "/tmp".into(),
            "--command".into(),
            "cat /etc/hostname".into(),
        ],
        tmp.path(),
        &[
            ("RB_ALLOW", "/etc/hostname"),
            ("RB_DENY", "/tmp/secret"),
            ("RB_BWRAP", "/usr/bin/bwrap"),
            ("RB_BWRAP_SHA", "abc"),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    let text = fs::read_to_string(&log).unwrap();
    let doc = parse_j(&text);
    assert_eq!(
        doc.get("barrier").and_then(|v| v.as_str()),
        Some("bubblewrap")
    );
    assert_eq!(
        doc.get("command").and_then(|v| v.as_str()),
        Some("cat /etc/hostname")
    );
    let validate = run_bin(
        "script_support",
        &[
            "barrier-log".into(),
            "validate".into(),
            "--log".into(),
            log.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(validate.code, 0, "{}", validate.combined());
    let set_exit = run_bin(
        "script_support",
        &[
            "barrier-log".into(),
            "set-exit".into(),
            "--log".into(),
            log.to_string_lossy().into_owned(),
            "--rc".into(),
            "7".into(),
        ],
    );
    assert_eq!(set_exit.code, 0, "{}", set_exit.combined());
    let updated = parse_j_file(&log);
    assert_eq!(updated.get("exit_status").and_then(|v| v.as_i64()), Some(7));
    let inspect = run_bin(
        "script_support",
        &[
            "barrier-log".into(),
            "inspect".into(),
            "--log".into(),
            log.to_string_lossy().into_owned(),
            "--keys".into(),
        ],
    );
    assert_eq!(inspect.code, 0, "{}", inspect.combined());
    assert!(
        inspect.stdout.contains("exit_status = 7"),
        "{}",
        inspect.stdout
    );
    assert!(inspect.stdout.contains("keys = ["), "{}", inspect.stdout);
    fs::write(&log, "{broken").unwrap();
    let bad = run_bin(
        "script_support",
        &[
            "barrier-log".into(),
            "validate".into(),
            "--log".into(),
            log.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(bad.code, 1, "{}", bad.combined());
}

#[test]
fn test_script_support_json_set_nested_value() {
    let tmp = TempDir::new("script-support-json");
    let input = tmp.path().join("in.json");
    let output = tmp.path().join("out.json");
    fs::write(
        &input,
        "{\"manifest_sha256\":\"aa\",\"emitters\":{\"arm\":{\"sha256\":\"bb\"}}}\n",
    )
    .unwrap();
    let run = run_bin(
        "script_support",
        &[
            "json-set".into(),
            "--input".into(),
            input.to_string_lossy().into_owned(),
            "--output".into(),
            output.to_string_lossy().into_owned(),
            "--key".into(),
            "emitters.arm.sha256".into(),
            "--value".into(),
            "0".repeat(64),
            "--indent".into(),
            "2".into(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    let doc = parse_j_file(&output);
    assert_eq!(
        doc.get("emitters")
            .and_then(|e| e.get("arm"))
            .and_then(|a| a.get("sha256"))
            .and_then(|v| v.as_str()),
        Some("0".repeat(64).as_str())
    );
    assert_eq!(
        doc.get("manifest_sha256").and_then(|v| v.as_str()),
        Some("aa")
    );
}

#[test]
fn test_active_hooks_and_migrated_scripts_use_native_binaries() {
    for rel in [
        ".githooks/commit-msg",
        ".githooks/pre-commit",
        ".github/workflows/ci.yml",
    ] {
        let text = fs::read_to_string(repo_root().join(rel)).unwrap();
        assert!(!text.contains("python3 tools/"), "{rel}");
        assert!(!text.contains("python3 -m unittest"), "{rel}");
    }
    let capture = fs::read_to_string(repo_root().join("tools/sealed_capture.sh")).unwrap();
    assert!(!capture.contains("python3"));
    assert!(capture.contains("run_native.sh"));
    let binding = fs::read_to_string(repo_root().join("tools/sealed_capture_binding.sh")).unwrap();
    assert!(!binding.contains("python3"));
    assert!(binding.contains("run_native.sh"));
    let readbarrier = fs::read_to_string(repo_root().join("tools/sealed_readbarrier.sh")).unwrap();
    assert!(!readbarrier.contains("python3"));
    let cap_sh = fs::read_to_string(repo_root().join("tools/cap.sh")).unwrap();
    assert!(!cap_sh.contains("python3"));
    assert!(cap_sh.contains("mem_policy"));
    let cap_rss = fs::read_to_string(repo_root().join("tools/cap_rss.sh")).unwrap();
    assert!(!cap_rss.contains("python3"));
    assert!(cap_rss.contains("rss_sampler"));
    let mem_guard = fs::read_to_string(repo_root().join("tools/mem_guard.sh")).unwrap();
    assert!(!mem_guard.contains("python3"));
}

#[test]
fn test_script_support_residual_prefix_and_remove_linenum_dirs() {
    let tmp = TempDir::new("script-support-residual");
    let root = tmp.path();
    let proof = root.join("proof.ml");
    fs::write(
        &proof,
        "needs \"arm/proofs/base.ml\" ;;\nlet p_25519 = new_definition `x`;;\nlet first = 1;;\nlet TARGET = time prove (`x = x`, REWRITE_TAC[]);;\n",
    )
    .unwrap();
    let out = root.join("prefix.ml");
    let run = run_bin(
        "script_support",
        &[
            "residual-prefix".into(),
            "--proof".into(),
            proof.to_string_lossy().into_owned(),
            "--theorem".into(),
            "TARGET".into(),
            "--out".into(),
            out.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert_eq!(fs::read_to_string(&out).unwrap(), "let first = 1;;\n");

    let input = root.join("inlined.ml");
    fs::write(
        &input,
        "#1 a.ml\nlet x = 1;;\n#2 b.ml\nlet y = 2;;\n# nope\n",
    )
    .unwrap();
    let output = root.join("out.ml");
    let run = run_bin(
        "script_support",
        &[
            "remove-linenum-dirs".into(),
            "--input".into(),
            input.to_string_lossy().into_owned(),
            "--output".into(),
            output.to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        "\nlet x = 1;;\n\nlet y = 2;;\n# nope\n"
    );
}

#[test]
fn test_script_support_kernel_compare_and_generation_check() {
    let tmp = TempDir::new("script-support-kernel");
    let root = tmp.path();
    let json = root.join("lemmas.json");
    fs::write(
        &json,
        "{\"lemmas\":[{\"id\":\"FOO\",\"hyps\":0,\"axiom_mask\":[1,2,3],\"statement_sha256\":\"abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789\"}]}\n",
    )
    .unwrap();
    let log = root.join("telescope.log");
    fs::write(
        &log,
        "# FOO hyps=0 mask=[1,2,3] sha256=abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789\n===TELESCOPE_OK===\n",
    )
    .unwrap();
    let run = run_bin(
        "script_support",
        &[
            "kernel-compare".into(),
            "--json".into(),
            json.to_string_lossy().into_owned(),
            "--log".into(),
            log.to_string_lossy().into_owned(),
            "--section".into(),
            String::new(),
            "--ok-marker".into(),
            "===TELESCOPE_OK===".into(),
        ],
    );
    assert_eq!(run.code, 0, "{}", run.combined());
    assert!(
        run.stdout.contains("OK    FOO: hyps=0 mask=[1, 2, 3]"),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("1 expected, 1 printed"),
        "{}",
        run.stdout
    );

    let generation = run_bin(
        "script_support",
        &[
            "kernel-generation-check".into(),
            "--root".into(),
            repo_root().to_string_lossy().into_owned(),
        ],
    );
    assert_eq!(generation.code, 0, "{}", generation.combined());
    assert!(
        generation
            .stdout
            .contains("roots=26 selected=44 core=30 prelude=14 bytes=34999"),
        "{}",
        generation.stdout
    );
}
