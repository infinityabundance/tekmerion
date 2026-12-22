//! Native port of `tests/test_sealed_clean_image.py` (7 tests).
//! Exercises the native sealed-clean image/source policy, native binaries and
//! the native capture-driver refusal; no Python runtime is invoked.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::J;

use crate::support::*;

const MARKER_TOKEN: &str = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";

fn allowlist_path() -> PathBuf {
    repo_root().join("research/sealed/sealed-clean/allowlist.json")
}
fn image_committed_dir() -> PathBuf {
    repo_root().join("research/sealed/sealed-clean")
}
fn server_source() -> PathBuf {
    repo_root().join("tools/sealed_clean_fork_server.ml")
}
fn capture_source() -> PathBuf {
    repo_root().join("src/tools/sealed_clean_capture.rs")
}
fn build_script() -> PathBuf {
    repo_root().join("tools/build_sealed_clean_image.sh")
}
fn h_dir() -> PathBuf {
    repo_root().join(".bench/hol-light-stamp3")
}
fn g_dir() -> PathBuf {
    repo_root().join(".bench/xcii34/gen")
}

fn has_hol_inputs() -> bool {
    h_dir().join("hol_lib.cmxa").is_file()
        && g_dir().join("x25_prelude_arm.ml").is_file()
        && g_dir().join("x25_defs.ml").is_file()
        && g_dir().join("x25_bignum_defs.ml").is_file()
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else if path.is_file() {
            out.push(
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

fn list_files(base: &Path) -> Vec<String> {
    let mut out = Vec::new();
    collect_files(base, base, &mut out);
    out.sort();
    out
}

fn read_text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn allowlist_is_explicit_and_excludes_target_help() {
    let data = parse_j_file(&allowlist_path());
    assert_eq!(
        data.get("protocol").and_then(J::as_str),
        Some("tekmerion-sealed-clean-image")
    );
    assert_eq!(data.get("version").and_then(J::as_i64), Some(1));
    assert_eq!(
        j_bool(&data, &["construction", "development_session_deletion"]),
        false
    );
    assert_eq!(
        data.get("construction")
            .and_then(|c| c.get("mont_help_loaded"))
            .and_then(J::as_bool),
        Some(false)
    );
    assert_eq!(
        data.get("construction")
            .and_then(|c| c.get("mont_help_image_loaded"))
            .and_then(J::as_bool),
        Some(false)
    );
    assert_eq!(
        data.get("construction")
            .and_then(|c| c.get("target_specific_proofs"))
            .and_then(J::as_bool),
        Some(false)
    );
    let kernel_modules: BTreeSet<String> = j_str_array(&data, &["kernel", "modules"])
        .into_iter()
        .collect();
    for module in ["Hol_lib", "Hol_loader", "Bignum"] {
        assert!(kernel_modules.contains(module), "kernel module {module}");
    }
    for arch in ["arm", "x86"] {
        let cfg = j_path(&data, &["architectures", arch]);
        let mods: BTreeSet<String> = j_str_array(cfg, &["modules"]).into_iter().collect();
        for module in [
            format!("X25_prelude_{arch}"),
            "X25_defs".to_string(),
            "X25_bignum_defs".to_string(),
        ] {
            assert!(mods.contains(&module), "{arch} module {module}");
        }
        assert!(!mods.iter().any(|m| {
            let low = m.to_lowercase();
            low.contains("mont_help") || low.contains("dev_moduli")
        }));
        for rel in j_str_array(cfg, &["library_files"]) {
            let low = rel.to_lowercase();
            assert!(!low.contains("mont_help"), "{rel}");
            assert!(!low.contains("dev_moduli"), "{rel}");
            assert!(!low.contains("dev-corpus"), "{rel}");
        }
    }
    assert_eq!(
        j_str_array(&data, &["extras_allowed_in_plugin_open"]),
        vec!["X25_bignum_defs".to_string()]
    );
    let prohibited: Vec<String> = j_str_array(&data, &["prohibited_module_names"]);
    for name in ["Mont_help", "mont_help", "Dev_moduli"] {
        assert!(prohibited.iter().any(|p| p == name), "missing {name}");
    }
    assert!(j_str_array(&data, &["prohibited_file_names"])
        .iter()
        .any(|p| p == "TEKMERION_PRELOADED_IMAGE_MARKER"));
    assert!(j_str_array(&data, &["prohibited_environment_tokens"])
        .iter()
        .any(|p| p == "Marshal.from_string"));
    assert!(j_str_array(&data, &["prohibited_plugin_tokens"])
        .iter()
        .any(|p| p == "Marshal.from_string"));
    let max_blob = data
        .get("max_evidence_blob_bytes")
        .and_then(J::as_i64)
        .expect("max_evidence_blob_bytes");
    assert!(max_blob <= 8_388_608);
}

#[test]
fn tool_sources_have_no_forbidden_shortcuts() {
    let server = read_text(&server_source());
    assert!(server.contains("Unix.fork ()"));
    assert!(!server.contains("Unix.setsid"));
    assert!(!server.contains("Marshal.from_string"));
    let capture_text = read_text(&capture_source());
    // Native port: the prohibited token appears only in the policy constant.
    assert_eq!(capture_text.matches("Marshal.from_string").count(), 1);
    assert!(capture_text.contains("pub const PROHIBITED_ENV_TOKENS: [&str; 4] ="));
    assert!(!capture_text.contains("Marshal.from_string("));
    assert!(server.contains("close_fds_above_two"));
    assert!(server.contains("purge_contents"));
    assert!(server.contains("parent_unchanged"));
    assert!(server.contains("scratch_purged"));
    assert!(server.contains("Dynlink.loadfile"));
    assert!(server.contains("Sealed_clean_meta.expected_manifest_sha256"));
    assert!(server.contains("check_environment"));
    assert!(!capture_text.contains("--allow-preloaded-image-dev-corpus"));
    assert!(
        capture_text.contains("pub const ALLOWED_EXTRA_MODULES: [&str; 1] = [\"x25_bignum_defs\"]")
    );
    assert!(capture_text.contains("library_trust_guard"));
    let build = read_text(&build_script());
    assert!(build.contains("sealed_clean_fork_server"));
    assert!(build.contains("tools/cap.sh"));
}

fn generated_plugin(extra_modules: &[String]) -> String {
    tekmerion::tools::sealed_clean_capture::generate_plugin_source(
        "arm",
        "BIGNUM_ADD_CORRECT",
        "`!x. x = x`",
        "REFL_TAC\n",
        "bignum_add_mc",
        "",
        "BIGNUM_ADD_EXEC",
        "ARM_MK_EXEC_RULE",
        "/tmp/object.o",
        "/tmp/setup.stub",
        extra_modules,
        false,
    )
    .expect("generate plugin")
}

#[test]
fn generated_plugin_is_deterministic_and_scoped() {
    let a = generated_plugin(&[]);
    let b = generated_plugin(&[]);
    assert_eq!(a, b);
    assert!(a.contains("open X25_prelude_arm;;"));
    assert!(a.contains("open X25_defs;;"));
    assert!(a.contains("Unix.putenv \"TEKMERION_CAPTURE_SETUP\""));
    assert!(a.contains("define_from_elf \"bignum_add_mc\""));
    assert!(a.contains("ARM_MK_EXEC_RULE"));
    assert!(a.contains("report_structured \"BIGNUM_ADD_CORRECT\""));
    assert!(!a.contains("Mont_help"));
    assert!(!a.contains("mont_help"));
    assert!(!a.contains("Dev_moduli"));
    assert!(!a.contains("dev_moduli"));
    let extra = generated_plugin(&["x25_bignum_defs".to_string()]);
    assert!(extra.contains("open X25_bignum_defs;;"), "{extra}");
}

#[test]
fn build_script_syntax() {
    let build = build_script();
    let res = run_os(&["bash", "-n", build.to_str().unwrap()], &repo_root(), &[]);
    assert_eq!(res.code, 0, "{}", res.stderr);
    assert!(server_source().is_file());
}

#[test]
fn deterministic_image_build_audit_and_closure() {
    if !has_hol_inputs() {
        panic!("HOL Light / approved prelude inputs are not present; cannot verify image build");
    }
    let _guard = acquire_heavy_session();
    let tmp = TempDir::new("sci-image");
    let mut outs: Vec<(PathBuf, PathBuf)> = Vec::new();
    for idx in [1, 2] {
        let out = tmp.path().join(format!("build{idx}"));
        let meta = out.join("build/sealed_clean_meta.ml");
        let res = run_bin_strings(
            "sealed_clean_image",
            &[
                "build",
                "--arch",
                "arm",
                "--out",
                out.to_str().unwrap(),
                "--meta-out",
                meta.to_str().unwrap(),
                "--hol-light-dir",
                h_dir().to_str().unwrap(),
                "--approved-lib-dir",
                g_dir().to_str().unwrap(),
            ],
            &repo_root(),
            &[],
        );
        assert_eq!(res.code, 0, "{}", res.stderr);
        assert!(
            res.stdout.contains("SEALED_CLEAN_IMAGE_BUILT"),
            "{}",
            res.stdout
        );
        outs.push((out.join("image"), meta));
    }
    let (img1, meta1) = &outs[0];
    let (img2, meta2) = &outs[1];
    assert_eq!(
        fs::read(img1.join("manifest.json")).unwrap(),
        fs::read(img2.join("manifest.json")).unwrap()
    );
    assert_eq!(fs::read(meta1).unwrap(), fs::read(meta2).unwrap());
    let committed = image_committed_dir();
    assert_eq!(
        fs::read(img1.join("manifest.json")).unwrap(),
        fs::read(committed.join("manifest.arm.json")).unwrap()
    );
    assert_eq!(
        fs::read(meta1).unwrap(),
        fs::read(committed.join("meta.arm.ml")).unwrap()
    );
    assert_eq!(list_files(img1), list_files(img2));
    let diff = run_os(
        &[
            "diff",
            "-rq",
            img1.to_str().unwrap(),
            img2.to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(diff.code, 0, "{}{}", diff.stdout, diff.stderr);
    let manifest = parse_j_file(&img1.join("manifest.json"));
    assert_eq!(
        manifest.get("protocol").and_then(J::as_str),
        Some("tekmerion-sealed-clean-image-manifest")
    );
    assert_eq!(
        j_bool(&manifest, &["construction", "mont_help_loaded"]),
        false
    );
    assert_eq!(
        j_bool(&manifest, &["construction", "development_session_deletion"]),
        false
    );
    let modules: BTreeSet<String> = j_str_array(&manifest, &["modules"]).into_iter().collect();
    assert!(!modules.contains("Mont_help"));
    assert!(!modules.contains("mont_help"));
    assert!(!manifest
        .get("freeze_digest")
        .and_then(J::as_str)
        .unwrap_or("")
        .is_empty());
    let closure = manifest
        .get("dependency_closure")
        .and_then(J::as_obj)
        .expect("dependency_closure object");
    assert!(closure
        .iter()
        .any(|(key, _)| key == ".bench/hol-light-stamp3/hol_lib.cmxa"));
    assert!(closure
        .iter()
        .any(|(key, _)| key == ".bench/xcii34/gen/x25_prelude_arm.cmx"));
    let audit = run_bin_strings(
        "sealed_clean_image",
        &[
            "audit",
            "--image",
            img1.to_str().unwrap(),
            "--meta",
            meta1.to_str().unwrap(),
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(audit.code, 0, "{}", audit.stderr);
    assert!(audit.stdout.contains("SEALED_CLEAN_IMAGE_AUDIT_OK"));
    assert!(audit.stdout.contains("preloaded_guard=allow"));
    let bad = tmp.path().join("bad_image");
    copy_dir(img1, &bad);
    let mut data = parse_pv_file(&bad.join("manifest.json"));
    data.set("arch", PValue::str("x86"));
    fs::write(
        bad.join("manifest.json"),
        format!("{}\n", data.dumps_pretty(2, true, true)),
    )
    .unwrap();
    let res = run_bin_strings(
        "sealed_clean_image",
        &["audit", "--image", bad.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_ne!(res.code, 0);
    assert!(res.stderr.contains("SEALED_CLEAN_IMAGE_AUDIT_FAIL"));
    let extra = tmp.path().join("extra_image");
    copy_dir(img1, &extra);
    write_text(&extra, "lib/mont_help.ml", "let x = 1;;\n");
    let res = run_bin_strings(
        "sealed_clean_image",
        &["audit", "--image", extra.to_str().unwrap()],
        &repo_root(),
        &[],
    );
    assert_ne!(res.code, 0);
    assert!(res.stderr.contains("image-file-set-mismatch"));
}

#[test]
fn preloaded_trust_guard_still_refuses_dev_image_and_accepts_clean_lib() {
    let tmp = TempDir::new("sci-guard");
    let clean = tmp.path().join("clean");
    fs::create_dir_all(&clean).unwrap();
    write_text(&clean, "x25_prelude_arm.ml", "let x = 1;;\n");
    write_text(&clean, "x25_defs.ml", "let y = 2;;\n");
    let preloaded = tmp.path().join("preloaded");
    fs::create_dir_all(&preloaded).unwrap();
    write_text(&preloaded, "x25_prelude_arm.ml", "let x = 1;;\n");
    write_text(
        &preloaded,
        "TEKMERION_PRELOADED_IMAGE_MARKER",
        &format!(
            "format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\nkernel_replay=no\n"
        ),
    );
    write_text(
        &preloaded,
        "mont_help.ml",
        &format!("let m = \"{MARKER_TOKEN}\";;\nlet x = Marshal.from_string \"x\" 0;;\n"),
    );
    let common = vec![
        "--task".to_string(),
        "arm.bignum_add.BIGNUM_ADD_CORRECT".to_string(),
        "--arch".to_string(),
        "arm".to_string(),
        "--object".to_string(),
        repo_root()
            .join(".bench/s2n-bignum/arm/generic/bignum_add.o")
            .to_string_lossy()
            .into_owned(),
        "--statement".to_string(),
        repo_root()
            .join("research/sealed/queries/arm.bignum_add.BIGNUM_ADD_CORRECT.txt")
            .to_string_lossy()
            .into_owned(),
        "--manifest".to_string(),
        repo_root()
            .join("research/sealed/harness-manifest.json")
            .to_string_lossy()
            .into_owned(),
        "--extra-module".to_string(),
        "mont_help".to_string(),
    ];
    let mut args = common.clone();
    args.push("--library-dir".to_string());
    args.push(preloaded.to_string_lossy().into_owned());
    let res = run_bin_in("library_trust_guard", &args, &repo_root(), &[]);
    assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
    assert!(res.stderr.contains("preloaded-image-forbidden"));
    let mut args = common;
    args.push("--library-dir".to_string());
    args.push(clean.to_string_lossy().into_owned());
    let res = run_bin_in("library_trust_guard", &args, &repo_root(), &[]);
    assert_eq!(res.code, 0, "{}{}", res.stdout, res.stderr);
    assert!(res.stdout.contains("reason=no-preloaded-image-marker"));
}

#[test]
fn capture_driver_refuses_mont_help_extra_module() {
    if !h_dir().join("hol_lib.cmxa").is_file() {
        panic!("HOL Light inputs are not present; cannot verify capture driver refusal");
    }
    let tmp = TempDir::new("sci-capture");
    let image = tmp.path().join("image");
    fs::create_dir_all(&image).unwrap();
    let manifest = format!(
        "{{\"arch\": \"arm\", \"freeze_digest\": \"{}\", \"image_files\": []}}",
        "0".repeat(64)
    );
    fs::write(image.join("manifest.json"), manifest).unwrap();
    let statement = repo_root()
        .join("research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt");
    let answer = repo_root()
        .join("research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/emitted.answer");
    let object = repo_root().join(".bench/s2n-bignum/arm/generic/bignum_add.o");
    for (idx, module) in ["mont_help", "dev_moduli"].into_iter().enumerate() {
        let workdir = tmp.path().join(format!("wd{idx}"));
        let res = run_bin_strings(
            "sealed_clean_capture",
            &[
                "--task",
                "arm.bignum_add.BIGNUM_ADD_CORRECT",
                "--arch",
                "arm",
                "--statement",
                statement.to_str().unwrap(),
                "--object",
                object.to_str().unwrap(),
                "--answer",
                answer.to_str().unwrap(),
                "--image-dir",
                image.to_str().unwrap(),
                "--extra-module",
                module,
                "--workdir",
                workdir.to_str().unwrap(),
            ],
            &repo_root(),
            &[],
        );
        assert_eq!(res.code, 3, "{module}: {}{}", res.stdout, res.stderr);
        assert!(
            res.stderr.contains("not in the sealed-clean allowlist"),
            "{module}: {}",
            res.stderr
        );
    }
}
