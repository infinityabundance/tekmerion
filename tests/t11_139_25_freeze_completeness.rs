//! T11.139.25 — freeze completeness negative and positive tests.
//!
//! All mutation tests run on temporary copies of the compact
//! `tests/fixtures/t11_131_6b/freeze_sealed_engine/root` fixture; no committed
//! source is modified.  Expected values in the positive test are hard-coded or
//! recomputed independently from disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::sealed_common::{json_indent2_sorted, read_json_pv};
use tekmerion::tools::sealed_engine_freeze as freeze;
use tekmerion::tools::sha256;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture_root() -> PathBuf {
    repo().join("tests/fixtures/t11_131_6b/freeze_sealed_engine/root")
}

fn temp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tekmerion-t11-139-25-{tag}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap_or_else(|e| panic!("read {}: {e}", source.display())) {
        let entry = entry.unwrap();
        let target = destination.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = fs::metadata(&target).unwrap().permissions().mode();
                if mode & 0o111 != 0 {
                    let mut permissions = fs::metadata(&target).unwrap().permissions();
                    permissions.set_mode(mode | 0o755);
                    fs::set_permissions(&target, permissions).unwrap();
                }
            }
        }
    }
}

fn fixture_copy(tag: &str) -> PathBuf {
    let root = temp_dir(tag);
    copy_dir(&fixture_root(), &root);
    root
}

fn write_doc(path: &Path, doc: &PValue) {
    fs::write(path, json_indent2_sorted(doc)).unwrap();
}

fn freeze_fresh(root: &Path) -> PValue {
    let doc = freeze::build_document_for_root(root).unwrap();
    write_doc(&root.join("research/sealed/frozen.json"), &doc);
    doc
}

fn verify_errors(root: &Path, doc: &PValue) -> Vec<String> {
    match freeze::verify_document(root, doc) {
        Ok(()) => panic!("verification unexpectedly succeeded"),
        Err(errors) => errors,
    }
}

fn has_error(errors: &[String], needle: &str) -> bool {
    errors.iter().any(|error| error.contains(needle))
}

fn assert_error(errors: &[String], needle: &str) {
    assert!(
        has_error(errors, needle),
        "expected an error containing {needle:?}; got:\n{}",
        errors.join("\n")
    );
}

fn append_byte(path: &Path, byte: &[u8]) {
    use std::io::Write;
    let mut file = fs::OpenOptions::new().append(true).open(path).unwrap();
    file.write_all(byte).unwrap();
}

fn replace_once(path: &Path, old: &str, new: &str) {
    let text = fs::read_to_string(path).unwrap();
    assert!(
        text.contains(old),
        "fixture {} lacks {old:?}",
        path.display()
    );
    fs::write(path, text.replacen(old, new, 1)).unwrap();
}

fn set_nested(doc: &mut PValue, path: &[&str], value: PValue) {
    assert!(!path.is_empty());
    let mut current = doc;
    for key in &path[..path.len() - 1] {
        current = current
            .get_mut(key)
            .unwrap_or_else(|| panic!("missing path component {key:?}"));
    }
    current.set(path[path.len() - 1], value);
}

fn remove_construction_entry(doc: &mut PValue, path_wanted: &str) {
    let entries = match doc.get_mut("construction_sources") {
        Some(PValue::Arr(items)) => items,
        _ => panic!("construction_sources is not an array"),
    };
    let before = entries.len();
    entries.retain(|entry| entry.get_str("path") != Some(path_wanted));
    assert_eq!(entries.len() + 1, before, "entry {path_wanted} not found");
}

#[test]
fn fresh_freeze_verifies_and_binds_the_authoritative_closure_and_config() {
    // Positive path: the committed freeze verifies through the CLI.
    let output = Command::new(env!("CARGO_BIN_EXE_freeze_sealed_engine"))
        .arg("--verify")
        .current_dir(repo())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "verify failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("verify=ok"));

    // Independent checks on the committed document.
    let doc = read_json_pv(&repo().join("research/sealed/frozen.json")).unwrap();
    assert_eq!(doc.get_str("schema"), Some("sealed-engine-freeze/v2"));

    let sources = doc
        .get("construction_sources")
        .and_then(PValue::as_arr)
        .expect("construction_sources");
    let expected_paths = [
        ".bench/hol-light/Cadical/cnf.ml",
        ".bench/hol-light/Cadical/dimacs.ml",
        ".bench/hol-light/Cadical/ldrup.ml",
        "tools/bridge.ml",
        "tools/bridge_cmul.ml",
        "tools/bridge_fwd_mont.ml",
        "tools/bridge_half.ml",
        "tools/bridge_half_compat.ml",
        "tools/bridge_half_ref.ml",
        "tools/bridge_seeded.ml",
        "tools/bridge_signed.ml",
        "tools/bridge_triple_ref.ml",
        "tools/cmadd_library_check.ml",
        "tools/cmadd_tactic_template.ml",
        "tools/csat_lib.ml",
        "tools/madd_bridge_x86_check.ml",
        "tools/madd_prelude_check.ml",
        "tools/madd_prelude_x86_check.ml",
        "tools/mul_forms_check.ml",
    ];
    assert_eq!(sources.len(), expected_paths.len());
    let recorded_paths: Vec<&str> = sources
        .iter()
        .map(|entry| entry.get_str("path").unwrap())
        .collect();
    assert_eq!(
        recorded_paths, expected_paths,
        "closure is sorted and exact"
    );
    assert_eq!(doc.get_i64("construction_source_count"), Some(19));
    for entry in sources {
        let path = entry.get_str("path").unwrap();
        let bytes = fs::read(repo().join(path)).unwrap();
        assert_eq!(entry.get_bool("present"), Some(true), "{path}");
        assert_eq!(entry.get_i64("bytes"), Some(bytes.len() as i64), "{path}");
        assert_eq!(
            entry.get_str("sha256"),
            Some(sha256::hex(&bytes).as_str()),
            "independent digest of {path}"
        );
    }

    let inference = doc.get("inference_config").unwrap();
    let constants = inference.get("bridge_numeric_constants").unwrap();
    assert_eq!(constants.get_i64("fwd_split_limit"), Some(4));
    assert_eq!(constants.get_i64("fwd_wc_sim_samples"), Some(64));
    assert_eq!(constants.get_i64("fwd_wc_max_atoms"), Some(512));
    assert_eq!(constants.get_i64("fwd_wc_max_rows"), Some(512));
    assert_eq!(constants.get_i64("fwd_wc_sim_min_valid"), Some(16));
    let switches = inference.get("bridge_switches").unwrap();
    assert_eq!(
        switches.get_bool("fwd_disable_mask_pairs_default"),
        Some(true)
    );
    assert_eq!(
        switches.get_bool("mask_pairs_enabled_when_unset"),
        Some(false)
    );
    assert_eq!(switches.get_str("bridge_slice_control_default"), Some(""));
    let defaults = inference.get("emitter_defaults").unwrap();
    assert_eq!(defaults.get_str("sim_backend"), Some("tekmerion"));
    assert_eq!(defaults.get_bool("strict_p3"), Some(false));
    assert_eq!(defaults.get_bool("dependency_assembly"), Some(false));

    let resource = doc.get("resource_conditions").unwrap();
    assert_eq!(resource.get_str("proof_memory_cap_default"), Some("16G"));
    assert_eq!(
        resource.get_i64("proof_capture_timeout_default_s"),
        Some(1800)
    );
    assert_eq!(resource.get_i64("cargo_build_jobs"), Some(1));
    assert_eq!(resource.get_i64("rust_test_threads"), Some(1));
    assert_eq!(resource.get_bool("single_heavy_session_lock"), Some(true));

    let target = doc.get("target_identity").unwrap();
    for (key, rel) in [
        (
            "expected_statements",
            "research/axis-a/expected-statements.csv",
        ),
        ("artifact_bindings", "research/axis-a/artifact-bindings.csv"),
        ("sealed_queries", "research/sealed/queries.json"),
        ("problems_corpus", ".bench/problems.json"),
    ] {
        let rec = target.get(key).unwrap();
        let bytes = fs::read(repo().join(rel)).unwrap();
        assert_eq!(rec.get_bool("present"), Some(true), "{key}");
        assert_eq!(
            rec.get_str("sha256"),
            Some(sha256::hex(&bytes).as_str()),
            "target identity {key} independent digest"
        );
    }
}

#[test]
fn positive_fresh_freeze_on_fixture_copy_verifies() {
    let root = fixture_copy("positive");
    let doc = freeze_fresh(&root);
    freeze::verify_document(&root, &doc).expect("fresh freeze must verify");
    // Determinism: two independent builds over the same tree are identical.
    let first = freeze::build_document_for_root(&root).unwrap();
    let second = freeze::build_document_for_root(&root).unwrap();
    assert_eq!(
        json_indent2_sorted(&first),
        json_indent2_sorted(&second),
        "two fresh freezes of the same tree must be byte-identical"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn one_byte_bridge_source_mutation_fails_verification() {
    let root = fixture_copy("bad-source-byte");
    let doc = freeze_fresh(&root);
    append_byte(&root.join("tools/bridge_cmul.ml"), b"!");
    let errors = verify_errors(&root, &doc);
    assert_error(&errors, "construction_sources[tools/bridge_cmul.ml].sha256");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn removed_bound_source_file_fails_verification() {
    let root = fixture_copy("removed-source");
    let doc = freeze_fresh(&root);
    fs::remove_file(root.join("tools/bridge_signed.ml")).unwrap();
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "bound source removed or missing: tools/bridge_signed.ml",
    );
    assert_error(
        &errors,
        "construction_sources[tools/bridge_signed.ml].present",
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unbound_source_absent_from_freeze_fails_verification() {
    let root = fixture_copy("unbound-recorded");
    let mut doc = freeze_fresh(&root);
    remove_construction_entry(&mut doc, "tools/bridge_cmul.ml");
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "unbound loaded source not recorded in freeze: tools/bridge_cmul.ml",
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn newly_introduced_loaded_dependency_fails_verification() {
    let root = fixture_copy("new-dependency");
    let doc = freeze_fresh(&root);
    // The loaded bridge now adds a `loadt` include that the loader closure
    // discovers transitively; the old freeze has no entry for it.
    append_byte(
        &root.join("tools/bridge_cmul.ml"),
        b"\nloadt \"tools/bridge_extra.ml\";;\n",
    );
    fs::write(
        root.join("tools/bridge_extra.ml"),
        b"(* newly introduced dependency *)\n",
    )
    .unwrap();
    let paths = freeze::construction_source_paths(&root).unwrap();
    assert!(
        paths.iter().any(|p| p == "tools/bridge_extra.ml"),
        "transitive directive must enter the authoritative closure: {paths:?}"
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "unbound loaded source not recorded in freeze: tools/bridge_extra.ml",
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn effective_inference_config_and_default_changes_fail_verification() {
    // (1) recorded value differs from the effective default.
    let root = fixture_copy("config-recorded");
    let mut doc = freeze_fresh(&root);
    set_nested(
        &mut doc,
        &[
            "inference_config",
            "bridge_numeric_constants",
            "fwd_split_limit",
        ],
        PValue::int(5),
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "inference_config.bridge_numeric_constants.fwd_split_limit: recorded=5 current=4",
    );
    let _ = fs::remove_dir_all(&root);

    // (2) source fwd_split_limit changed without refreezing.
    let root = fixture_copy("config-split");
    let doc = freeze_fresh(&root);
    replace_once(
        &root.join("tools/bridge_fwd_mont.ml"),
        "let fwd_split_limit = 4;;",
        "let fwd_split_limit = 5;;",
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "inference_config.bridge_numeric_constants.fwd_split_limit: recorded=4 current=5",
    );
    let _ = fs::remove_dir_all(&root);

    // (3) mask-pair default changed.
    let root = fixture_copy("config-mask-pairs");
    let doc = freeze_fresh(&root);
    replace_once(
        &root.join("tools/bridge_fwd_mont.ml"),
        "with Not_found -> true;;",
        "with Not_found -> false;;",
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "inference_config.bridge_switches.fwd_disable_mask_pairs_default: recorded=true current=false",
    );
    let _ = fs::remove_dir_all(&root);

    // (4) bridge slice-control default changed.
    let root = fixture_copy("config-slice");
    let doc = freeze_fresh(&root);
    replace_once(
        &root.join("tools/bridge.ml"),
        "with Not_found -> \"\";;",
        "with Not_found -> \"drop-one\";;",
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "inference_config.bridge_switches.bridge_slice_control_default: recorded=\"\" current=\"drop-one\"",
    );
    let _ = fs::remove_dir_all(&root);

    // (5) recorded emitter effective default differs from the compiled default.
    let root = fixture_copy("config-emitter-default");
    let mut doc = freeze_fresh(&root);
    set_nested(
        &mut doc,
        &["inference_config", "emitter_defaults", "strict_p3"],
        PValue::Bool(true),
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "inference_config.emitter_defaults.strict_p3: recorded=true current=false",
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn kernel_execution_target_and_resource_identity_changes_fail_verification() {
    // kernel library change
    let root = fixture_copy("kernel-change");
    let doc = freeze_fresh(&root);
    append_byte(&root.join("tools/telescope_check.ml"), b"!");
    let errors = verify_errors(&root, &doc);
    assert_error(&errors, "kernel_library[5].sha256");
    let _ = fs::remove_dir_all(&root);

    // execution environment change
    let root = fixture_copy("execution-change");
    let doc = freeze_fresh(&root);
    append_byte(&root.join(".bench/s2n-bignum/common/for_hollight.ml"), b"!");
    let errors = verify_errors(&root, &doc);
    assert_error(&errors, "execution_environment.common_for_hollight.sha256");
    let _ = fs::remove_dir_all(&root);

    // target / expected-statement identity change
    let root = fixture_copy("target-change");
    let doc = freeze_fresh(&root);
    append_byte(
        &root.join("research/axis-a/expected-statements.csv"),
        b"extra,row\n",
    );
    let errors = verify_errors(&root, &doc);
    assert_error(&errors, "target_identity.expected_statements.sha256");
    let _ = fs::remove_dir_all(&root);

    // resource condition change
    let root = fixture_copy("resource-change");
    let doc = freeze_fresh(&root);
    replace_once(
        &root.join("tools/sealed_capture.sh"),
        "TEKMERION_CAPTURE_CAP:-16G",
        "TEKMERION_CAPTURE_CAP:-12G",
    );
    let errors = verify_errors(&root, &doc);
    assert_error(
        &errors,
        "resource_conditions.proof_memory_cap_default: recorded=\"16G\" current=\"12G\"",
    );
    assert_error(&errors, "resource_conditions.sources.sealed_capture.sha256");
    let _ = fs::remove_dir_all(&root);

    // engine binary change
    let root = fixture_copy("engine-change");
    let doc = freeze_fresh(&root);
    append_byte(&root.join("target/release/emit"), b"!");
    let errors = verify_errors(&root, &doc);
    assert_error(&errors, "engine_binaries[0].sha256");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn legacy_schema_and_missing_fields_are_refused_fail_closed() {
    let root = fixture_copy("legacy-schema");
    let mut doc = freeze_fresh(&root);
    set_nested(&mut doc, &["schema"], PValue::str(freeze::LEGACY_SCHEMA));
    let errors = verify_errors(&root, &doc);
    assert_error(&errors, "schema: recorded=\"sealed-engine-freeze/v1\"");
    let _ = fs::remove_dir_all(&root);

    let root = fixture_copy("missing-fields");
    let mut doc = freeze_fresh(&root);
    if let Some(members) = doc.as_obj_mut() {
        members.retain(|(key, _)| {
            key != "construction_sources"
                && key != "inference_config"
                && key != "target_identity"
                && key != "execution_environment"
                && key != "resource_conditions"
        });
    }
    let errors = verify_errors(&root, &doc);
    for key in [
        "construction_sources",
        "inference_config",
        "target_identity",
        "execution_environment",
        "resource_conditions",
    ] {
        assert_error(&errors, &format!("{key}: missing from the recorded freeze"));
    }
    let _ = fs::remove_dir_all(&root);
}
