//! Native port of `tests/test_sealed_clean_tomont.py` (6 tests).
//! Exercises the native tomont-real corpus metadata, native plugin generation
//! and policy checks, cold-loader source fences, and native capture driver
//! refusals; no Python runtime is invoked.

use std::fs;
use std::path::PathBuf;

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::py_json::J;
use tekmerion::tools::sealed_clean_capture as scc;

use crate::support::*;

const MARKER_TOKEN: &str = "TEKMERION_PRELOADED_IMAGE_MARKER_V1";

fn corpus() -> PathBuf {
    repo_root().join("research/dev-corpus/tomont-real")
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

#[test]
fn tomont_corpus_uses_approved_x25_defs_constants() {
    let c = corpus();
    let manifest = parse_j_file(&c.join("manifest.json"));
    let public_doc =
        parse_j_file(&repo_root().join("research/axis-a/public-modulus-definitions.json"));
    let public = j_path(&public_doc, &["moduli"]);
    assert!(j_str(&manifest, &["modulus_source"]).contains("X25_defs"));
    assert!(manifest.get("dev_moduli_file").is_none());
    assert!(!c.join("dev_moduli_tomont_real.ml").exists());
    let widths = j_arr(&manifest, &["widths"]);
    assert_eq!(widths.len(), 3);
    let sealed = parse_j_file(&c.join("sealed-manifest.json"));
    let sealed_by_task: std::collections::BTreeMap<String, &J> = j_arr(&sealed, &["tasks"])
        .iter()
        .map(|row| {
            (
                row.get("task")
                    .and_then(J::as_str)
                    .unwrap_or("")
                    .to_string(),
                row,
            )
        })
        .collect();
    for width in widths {
        let name = width.get("modulus_name").and_then(J::as_str).unwrap_or("");
        assert!(name == "p_384" || name == "p_521", "{name}");
        let public_decimal = j_str(public, &[name, "decimal"]);
        assert_eq!(
            public_decimal,
            width
                .get("modulus_decimal")
                .and_then(J::as_str)
                .unwrap_or(""),
            "{name}"
        );
        let query_rel = width.get("query").and_then(J::as_str).unwrap_or("");
        let query_path = c.join(query_rel);
        let query = fs::read_to_string(&query_path).unwrap();
        assert_eq!(
            sha256_file(&query_path),
            width.get("query_sha256").and_then(J::as_str).unwrap_or("")
        );
        assert!(query.contains(&format!("MOD {name})")), "{name}");
        assert!(!query.contains("p_tomont_real"));
        assert!(!query.contains("dev_moduli"));
        assert!(!query.contains("Mont_help"));
        let task = format!(
            "{}.{}.{}",
            width.get("arch").and_then(J::as_str).unwrap_or(""),
            width.get("symbol").and_then(J::as_str).unwrap_or(""),
            width.get("theorem").and_then(J::as_str).unwrap_or("")
        );
        let row = sealed_by_task
            .get(&task)
            .unwrap_or_else(|| panic!("sealed row missing for {task}"));
        assert_eq!(
            row.get("statement_sha256").and_then(J::as_str),
            Some(width.get("query_sha256").and_then(J::as_str).unwrap_or(""))
        );
        assert_eq!(
            row.get("object_sha256").and_then(J::as_str),
            Some(width.get("object_sha256").and_then(J::as_str).unwrap_or(""))
        );
        let object_sha =
            sha256_file(&c.join(width.get("object").and_then(J::as_str).unwrap_or("")));
        assert_eq!(
            object_sha,
            row.get("object_sha256").and_then(J::as_str).unwrap_or("")
        );
    }
    // Native port template check (replaces reading tools/dev_corpus_tomont_real.py).
    let template = fs::read_to_string(repo_root().join("src/tools/dev_corpus_tomont_real.rs"))
        .expect("native tomont-real template source");
    assert!(!template.contains("render_dev_moduli"));
    assert!(!template.contains("dev_moduli_tomont_real.ml"));
}

#[test]
fn tomont_plugin_generation_is_clean_and_successful() {
    let c = corpus();
    let query = fs::read_to_string(c.join("query_bignum_tomont_real_p384.txt")).unwrap();
    let source = scc::generate_plugin_source(
        "arm",
        "P_TOMONT_REAL_P384_CORRECT",
        &query,
        "REFL_TAC\n",
        "bignum_tomont_real_p384_mc",
        "",
        "P_TOMONT_REAL_P384_EXEC",
        "ARM_MK_EXEC_RULE",
        c.join("bignum_tomont_real_p384.o").to_str().unwrap(),
        "/tmp/setup.stub",
        &[],
        true,
    )
    .expect("generate tomont plugin");
    assert!(source.contains("open X25_prelude_arm;;"));
    assert!(source.contains("open X25_defs;;"));
    assert!(source.contains("define_from_elf \"bignum_tomont_real_p384_mc\""));
    assert!(source.contains("MOD p_384"));
    for bad in [
        "Mont_help",
        "mont_help",
        "Dev_moduli",
        "dev_moduli",
        "p_tomont_real",
    ] {
        assert!(!source.contains(bad), "plugin contains {bad}");
    }
}

#[test]
fn plugin_policy_refuses_missing_and_poisoned_plugins() {
    let tmp = TempDir::new("sct-plugin");
    let t = tmp.path();
    let missing = t.join("missing.cmxs");
    assert_eq!(
        scc::plugin_policy_check(&missing, &"0".repeat(64), &[MARKER_TOKEN.to_string()]),
        Some("plugin-missing".to_string())
    );
    let good = t.join("good.cmxs");
    fs::write(&good, b"clean-plugin-bytes").unwrap();
    let good_sha = sha256_file(&good);
    assert_eq!(
        scc::plugin_policy_check(&good, &good_sha, &[MARKER_TOKEN.to_string()]),
        None
    );
    assert_eq!(
        scc::plugin_policy_check(&good, &"0".repeat(64), &[MARKER_TOKEN.to_string()]),
        Some("plugin-sha256-mismatch".to_string())
    );
    let poisoned = t.join("poisoned.cmxs");
    fs::write(&poisoned, b"payload Marshal.from_string payload").unwrap();
    assert_eq!(
        scc::plugin_policy_check(
            &poisoned,
            &sha256_file(&poisoned),
            &["Marshal.from_string".to_string()]
        ),
        Some("prohibited-plugin-token:Marshal.from_string".to_string())
    );
}

#[test]
fn cold_loader_and_allowlist_fences() {
    let cold = fs::read_to_string(repo_root().join("tools/sealed_clean_cold_main.ml")).unwrap();
    for needle in [
        "Sealed_clean_meta.expected_manifest_sha256",
        "Sealed_clean_meta.freeze_digest",
        "Sealed_clean_meta.prohibited_module_names",
        "Sealed_clean_meta.prohibited_file_names",
        "Sealed_clean_meta.prohibited_plugin_tokens",
        "prohibited-plugin-token:",
        "plugin-missing",
        "plugin-sha256-mismatch",
        "plugin-not-cmxs",
        "Dynlink.loadfile",
        "isolation_kernel_state_constants",
    ] {
        assert!(cold.contains(needle), "cold main missing {needle}");
    }
    for forbidden in ["Unix.fork", "Unix.setsid", "Marshal.from_string"] {
        assert!(!cold.contains(forbidden), "cold main contains {forbidden}");
    }
    let allow = parse_j_file(&repo_root().join("research/sealed/sealed-clean/allowlist.json"));
    assert_eq!(
        scc::ALLOWED_EXTRA_MODULES.to_vec(),
        vec!["x25_bignum_defs".to_string()]
    );
    let prohibited = j_str_array(&allow, &["prohibited_module_names"]);
    assert!(prohibited.iter().any(|p| p == "Mont_help"));
    assert!(prohibited.iter().any(|p| p == "Dev_moduli"));
    assert!(!j_str_array(&allow, &["extras_allowed_in_plugin_open"])
        .iter()
        .any(|p| p == "dev_moduli_tomont_real"));
    let driver = fs::read_to_string(repo_root().join("src/tools/sealed_clean_capture.rs")).unwrap();
    assert!(driver.contains("--mode"));
    assert!(driver.contains("build_cold_leader"));
    assert!(driver.contains("meta_pin_check"));
    assert!(!driver.contains("--allow-preloaded-image-dev-corpus"));
}

#[test]
fn capture_driver_refuses_mont_help_private_moduli_and_preloaded_library() {
    let c = corpus();
    let tmp = TempDir::new("sct-capture");
    let t = tmp.path();
    let image = t.join("image");
    fs::create_dir_all(&image).unwrap();
    let manifest = format!(
        "{{\"arch\": \"arm\", \"freeze_digest\": \"{}\", \"image_files\": []}}",
        "0".repeat(64)
    );
    fs::write(image.join("manifest.json"), manifest).unwrap();
    let base: Vec<String> = vec![
        "--task".into(),
        "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT".into(),
        "--arch".into(),
        "arm".into(),
        "--statement".into(),
        c.join("query_bignum_tomont_real_p384.txt")
            .to_string_lossy()
            .into_owned(),
        "--object".into(),
        c.join("bignum_tomont_real_p384.o")
            .to_string_lossy()
            .into_owned(),
        "--answer".into(),
        c.join("query_bignum_tomont_real_p384.txt")
            .to_string_lossy()
            .into_owned(),
        "--image-dir".into(),
        image.to_string_lossy().into_owned(),
        "--sealed-manifest".into(),
        c.join("sealed-manifest.json")
            .to_string_lossy()
            .into_owned(),
        "--mode".into(),
        "cold".into(),
    ];
    for module in ["mont_help", "dev_moduli", "dev_moduli_tomont_real"] {
        let mut args = base.clone();
        args.extend(strings(&[
            "--extra-module",
            module,
            "--workdir",
            t.join(format!("wd_{module}")).to_str().unwrap(),
        ]));
        let res = run_bin_in("sealed_clean_capture", &args, &repo_root(), &[]);
        assert_eq!(res.code, 3, "{module}: {}{}", res.stdout, res.stderr);
        assert!(
            res.stderr.contains("not in the sealed-clean allowlist"),
            "{module}: {}",
            res.stderr
        );
    }
    let lib = t.join("lib");
    fs::create_dir_all(&lib).unwrap();
    let files = [
        "x25_prelude_arm.ml",
        "x25_prelude_arm.cmi",
        "x25_prelude_arm.cmx",
        "x25_prelude_arm.o",
        "x25_defs.ml",
        "x25_defs.cmi",
        "x25_defs.cmx",
        "x25_defs.o",
    ];
    for name in files {
        write_text(&lib, name, "clean\n");
    }
    write_text(
        &lib,
        "TEKMERION_PRELOADED_IMAGE_MARKER",
        &format!("format=tekmerion-preloaded-image-marker/v1\nmarker={MARKER_TOKEN}\n"),
    );
    let content_sha = sha256_text("clean\n");
    let image_files: Vec<PValue> = files
        .iter()
        .map(|name| {
            PValue::obj(vec![
                ("path", PValue::str(format!("lib/{name}"))),
                ("bytes", PValue::int(6)),
                ("sha256", PValue::str(content_sha.clone())),
            ])
        })
        .collect();
    let manifest2 = PValue::obj(vec![
        ("arch", PValue::str("arm")),
        ("freeze_digest", PValue::str("0".repeat(64))),
        ("image_files", PValue::Arr(image_files)),
    ]);
    fs::write(
        image.join("manifest.json"),
        format!("{}\n", manifest2.dumps_pretty(2, true, true)),
    )
    .unwrap();
    let mut args = base.clone();
    args.extend(strings(&[
        "--library-dir",
        lib.to_str().unwrap(),
        "--workdir",
        t.join("wd_preloaded").to_str().unwrap(),
    ]));
    let res = run_bin_in("sealed_clean_capture", &args, &repo_root(), &[]);
    assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
    assert!(
        res.stderr.contains("preloaded-image-forbidden"),
        "{}",
        res.stderr
    );
}

#[test]
fn cold_tomont_build_only_plan_and_poisoned_plugin_refusal() {
    if !has_hol_inputs() {
        panic!("HOL Light / approved prelude inputs are not present; cannot verify cold plan");
    }
    let _guard = acquire_heavy_session();
    let c = corpus();
    let tmp = TempDir::new("sct-cold");
    let t = tmp.path();
    let image_root = t.join("sealed-clean");
    let image = image_root.join("arm/image");
    let meta = image_root.join("arm/build/sealed_clean_meta.ml");
    let res = run_bin_strings(
        "sealed_clean_image",
        &[
            "build",
            "--arch",
            "arm",
            "--out",
            image_root.join("arm").to_str().unwrap(),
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
    let plan_dir = t.join("plan");
    let answer = t.join("answer.txt");
    fs::write(&answer, "REFL_TAC\n").unwrap();
    let plan = run_bin_strings(
        "sealed_clean_capture",
        &[
            "--mode",
            "cold",
            "--build-only",
            "--task",
            "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
            "--arch",
            "arm",
            "--statement",
            c.join("query_bignum_tomont_real_p384.txt")
                .to_str()
                .unwrap(),
            "--object",
            c.join("bignum_tomont_real_p384.o").to_str().unwrap(),
            "--answer",
            answer.to_str().unwrap(),
            "--image-dir",
            image.to_str().unwrap(),
            "--sealed-manifest",
            c.join("sealed-manifest.json").to_str().unwrap(),
            "--workdir",
            plan_dir.to_str().unwrap(),
            "--mc-name",
            "bignum_tomont_real_p384_mc",
            "--exec-name",
            "P_TOMONT_REAL_P384_EXEC",
            "--cap",
            "4G",
            "--timeout",
            "120",
        ],
        &repo_root(),
        &[],
    );
    assert!(
        plan.code == 0,
        "plan failed rc={}\nstdout:\n{}\nstderr:\n{}",
        plan.code,
        plan.stdout,
        plan.stderr
    );
    let start = plan
        .stdout
        .find('{')
        .unwrap_or_else(|| panic!("plan stdout has no JSON: {}", plan.stdout));
    let doc = parse_j(&plan.stdout[start..]);
    assert_eq!(doc.get("capture_mode").and_then(J::as_str), Some("cold"));
    let needed = j_str_array(&doc, &["needed"]).join(" ");
    assert!(!needed.contains("dev_moduli"));
    let manifest = parse_j_file(&image.join("manifest.json"));
    assert_eq!(
        doc.get("image_freeze_digest").and_then(J::as_str),
        manifest.get("freeze_digest").and_then(J::as_str)
    );
    let poison_dir = t.join("poison");
    fs::create_dir_all(&poison_dir).unwrap();
    let poisoned = t.join("poisoned.answer");
    fs::write(&poisoned, "(failwith \"Marshal.from_string\")\n").unwrap();
    let res = run_bin_strings(
        "sealed_clean_capture",
        &[
            "--mode",
            "cold",
            "--task",
            "arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT",
            "--arch",
            "arm",
            "--statement",
            c.join("query_bignum_tomont_real_p384.txt")
                .to_str()
                .unwrap(),
            "--object",
            c.join("bignum_tomont_real_p384.o").to_str().unwrap(),
            "--answer",
            poisoned.to_str().unwrap(),
            "--image-dir",
            image.to_str().unwrap(),
            "--sealed-manifest",
            c.join("sealed-manifest.json").to_str().unwrap(),
            "--workdir",
            poison_dir.to_str().unwrap(),
            "--mc-name",
            "bignum_tomont_real_p384_mc",
            "--exec-name",
            "P_TOMONT_REAL_P384_EXEC",
            "--cap",
            "4G",
            "--timeout",
            "120",
        ],
        &repo_root(),
        &[],
    );
    assert_eq!(res.code, 3, "{}{}", res.stdout, res.stderr);
    assert!(
        res.stderr
            .contains("prohibited-plugin-token:Marshal.from_string"),
        "{}",
        res.stderr
    );
}
