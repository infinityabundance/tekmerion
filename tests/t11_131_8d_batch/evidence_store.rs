//! Ported `tests/test_evidence_store.py` (T11.131.8d).
//!
//! Exercises the native `evidence_store` library and CLI on bounded temporary
//! stores: pack/get roundtrip, dedup/stats, verification/corruption, path
//! policy, size/rollback limits, symlink refusal, manifest determinism,
//! SQLite index lookup/staleness, streaming JSON/JSONL summaries and analysis.
//! No Python runtime; no real protected path is created or opened.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tekmerion::tools::evidence_store as es;
use tekmerion::tools::measurement_util::PValue;
use tekmerion::tools::sha256;

use crate::support::*;

const CHUNK_DEFAULT: (i64, i64, i64) = (512, 9, 2048);

fn sha256_raw(data: &[u8]) -> [u8; 32] {
    let hex = sha256::hex(data);
    let mut out = [0u8; 32];
    for index in 0..32 {
        out[index] = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).unwrap();
    }
    out
}

fn noise(n: usize, seed: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(n + 32);
    let mut index = 0usize;
    while out.len() < n {
        let digest = sha256_raw(format!("{seed}:{index}").as_bytes());
        out.extend_from_slice(&digest);
        index += 1;
    }
    out.truncate(n);
    out
}

fn run_cli_strs(argv: &[String]) -> Run {
    run_bin_in("evidence_store", argv, &repo_root(), &[])
}

fn run_cli(argv: &[&str]) -> Run {
    let owned: Vec<String> = argv.iter().map(|s| (*s).to_string()).collect();
    run_cli_strs(&owned)
}

fn load(store: &Path) -> (es::Manifest, Vec<u8>) {
    es::load_manifest(store, true)
        .expect("load manifest")
        .expect("manifest present")
}

fn pack_paths_opt(
    store: &Path,
    paths: &[PathBuf],
    workload: Option<&str>,
    kind: Option<&str>,
    refs: &[String],
    chunk: (i64, i64, i64),
) -> es::EsResult<PValue> {
    let path_strings: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    es::pack_paths(
        store,
        &path_strings,
        None,
        workload,
        kind,
        refs,
        None,
        None,
        Some(chunk.0),
        Some(chunk.1),
        Some(chunk.2),
        es::DEFAULT_MAX_INPUT_BYTES,
        es::MAX_COMMITTED_BLOB_BYTES,
    )
}

fn pack_default(store: &Path, paths: &[PathBuf]) -> PValue {
    pack_paths_opt(store, paths, None, None, &[], CHUNK_DEFAULT).expect("pack")
}

fn entry_file_name(entry_id: &str) -> String {
    Path::new(entry_id)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .expect("entry id file name")
}

fn recursive_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.is_file() {
                out.push(path);
            }
        }
    }
    if root.exists() {
        walk(root, &mut out);
    }
    out
}

fn results_ids(value: &PValue) -> Vec<String> {
    pv_arr(value, &["results"])
        .iter()
        .map(|item| pv_str(item, &["id"]).to_string())
        .collect()
}

fn provider_from_blocks(blocks: Vec<Vec<u8>>) -> impl FnMut() -> es::EsResult<Option<Vec<u8>>> {
    let mut index = 0usize;
    move || {
        if index >= blocks.len() {
            Ok(None)
        } else {
            let block = blocks[index].clone();
            index += 1;
            Ok(Some(block))
        }
    }
}

fn parse_blocks(blocks: Vec<Vec<u8>>) -> es::EsResult<PValue> {
    let mut provider = provider_from_blocks(blocks);
    let mut parser = es::JsonStreamSummaryParser::new(es::SummaryAccumulator::new(4096));
    parser.run(&mut provider)
}

#[test]
fn pack_get_roundtrip_byte_identical_all_shapes() {
    let tmp = TempDir::new("es-roundtrip");
    let base = tmp.path();
    let store = base.join("store");
    let json_doc = PValue::obj(vec![
        (
            "a",
            PValue::Arr(
                (0..50)
                    .map(|i| {
                        PValue::obj(vec![
                            ("x", PValue::Int(i)),
                            ("y", PValue::Float(i as f64 / 3.0)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("ok", PValue::Bool(true)),
    ]);
    let text_json = format!("{}\n", json_doc.dumps_pretty(2, true, false));
    let mut multi = noise(12000, "multi");
    multi.extend(std::iter::repeat(b"tail").take(500).flatten());
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("empty.bin", Vec::new()),
        ("small.txt", b"hello world\n".to_vec()),
        ("multi.bin", multi),
        ("text.json", text_json.into_bytes()),
    ];
    for (name, data) in &files {
        fs::write(base.join(name), data).unwrap();
    }
    let mut argv: Vec<String> = vec!["pack".to_string(), store.to_string_lossy().into_owned()];
    for (name, _) in &files {
        argv.push(base.join(name).to_string_lossy().into_owned());
    }
    argv.extend(
        [
            "--workload",
            "unit",
            "--kind",
            "fixture",
            "--ref",
            "receipt:test",
            "--chunk-min",
            "512",
            "--chunk-avg-bits",
            "9",
            "--chunk-max",
            "2048",
        ]
        .iter()
        .map(|s| (*s).to_string()),
    );
    let packed = run_cli_strs(&argv);
    assert_eq!(packed.code, 0, "{}", packed.stderr);
    let (manifest, raw) = load(&store);
    assert_eq!(manifest.entries.len(), files.len());
    for entry in &manifest.entries {
        let rid = entry.id.clone();
        let out_path = base.join(format!("restored-{}", entry_file_name(&rid)));
        let got = run_cli(&[
            "get",
            store.to_string_lossy().as_ref(),
            "--id",
            &rid,
            "--out",
            out_path.to_string_lossy().as_ref(),
        ]);
        assert_eq!(got.code, 0, "{}", got.stderr);
        let original = fs::read(base.join(entry_file_name(&rid))).unwrap();
        let restored = fs::read(&out_path).unwrap();
        assert_eq!(restored, original);
        assert_eq!(sha256::hex(&restored), entry.sha256);
    }
    let multi_entry = manifest
        .entries
        .iter()
        .find(|entry| entry.id.ends_with("multi.bin"))
        .expect("multi entry");
    assert!(multi_entry.chunks.len() > 1);
    assert_eq!(
        multi_entry.chunk_sizes.iter().sum::<i64>(),
        multi_entry.size
    );
    let report = es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    assert_eq!(
        pv_bool(&report, &["ok"]),
        true,
        "{:?}",
        pv_arr(&report, &["errors"])
    );
    assert_eq!(pv_i64(&report, &["entries_checked"]), files.len() as i64);
    let repack = run_cli(&[
        "pack",
        store.to_string_lossy().as_ref(),
        base.join("small.txt").to_string_lossy().as_ref(),
        "--workload",
        "unit",
        "--kind",
        "fixture",
        "--ref",
        "receipt:test",
        "--chunk-min",
        "512",
        "--chunk-avg-bits",
        "9",
        "--chunk-max",
        "2048",
    ]);
    assert_eq!(repack.code, 0, "{}", repack.stderr);
    assert!(repack.stdout.contains("present"), "{}", repack.stdout);
    let (_manifest2, raw2) = load(&store);
    assert_eq!(sha256::hex(&raw2), sha256::hex(&raw));
}

#[test]
fn dedup_and_stats() {
    let tmp = TempDir::new("es-dedup");
    let base = tmp.path();
    let store = base.join("store");
    let mut data: Vec<u8> = Vec::new();
    for i in 0..600 {
        data.extend_from_slice(format!("record {i:06} payload text payload text\n").as_bytes());
    }
    let a = base.join("a.bin");
    let b = base.join("b.bin");
    fs::write(&a, &data).unwrap();
    fs::write(&b, &data).unwrap();
    pack_paths_opt(
        &store,
        &[a.clone()],
        Some("w"),
        Some("k"),
        &["r1".to_string()],
        CHUNK_DEFAULT,
    )
    .unwrap();
    pack_paths_opt(
        &store,
        &[b.clone()],
        Some("w"),
        Some("k"),
        &["r1".to_string(), "r2".to_string()],
        CHUNK_DEFAULT,
    )
    .unwrap();
    let stats = es::stats_store(&store, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    assert_eq!(pv_i64(&stats, &["input_bytes"]), 2 * data.len() as i64);
    assert_eq!(
        pv_i64(&stats, &["unique_raw_chunk_bytes"]),
        data.len() as i64
    );
    assert_eq!(
        pv_i64(&stats, &["dedup_saved_raw_bytes"]),
        data.len() as i64
    );
    assert!(pv_i64(&stats, &["shared_chunks"]) > 0);
    assert!(pv_i64(&stats, &["stored_object_bytes"]) < data.len() as i64);
    assert_eq!(pv_bool(&stats, &["within_commit_limit"]), true);
    let report = es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    assert_eq!(pv_bool(&report, &["ok"]), true);
}

#[test]
fn verify_detects_object_corruption_and_get_fails_cleanly() {
    let tmp = TempDir::new("es-corrupt");
    let base = tmp.path();
    let store = base.join("store");
    let src = base.join("data.bin");
    fs::write(&src, noise(6000, "corrupt")).unwrap();
    pack_default(&store, &[src]);
    let (manifest, _raw) = load(&store);
    let entry = manifest.entries[0].clone();
    let digest = entry.chunks[0].clone();
    let obj = es::object_path(&store, &digest, &manifest.settings.codec);
    let mut blob = fs::read(&obj).unwrap();
    let middle = blob.len() / 2;
    blob[middle] ^= 0x55;
    fs::write(&obj, &blob).unwrap();
    let report = es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    assert_eq!(pv_bool(&report, &["ok"]), false);
    let errors = pv_arr(&report, &["errors"]);
    assert!(
        errors.iter().any(|e| matches!(
            e.get_str("code"),
            Some("object-corrupt") | Some("entry-integrity")
        )),
        "{errors:?}"
    );
    let verify = run_cli(&["verify", store.to_string_lossy().as_ref()]);
    assert_eq!(verify.code, 1);
    let out_path = base.join("should_not_exist");
    let got = run_cli(&[
        "get",
        store.to_string_lossy().as_ref(),
        "--id",
        &entry.id,
        "--out",
        out_path.to_string_lossy().as_ref(),
    ]);
    assert_eq!(got.code, 1);
    assert!(got.stderr.contains("object-corrupt"), "{}", got.stderr);
    assert!(!out_path.exists());
    let leftovers: Vec<String> = fs::read_dir(base)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(".should_not_exist"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

#[test]
fn verify_detects_truncated_missing_and_manifest_tamper() {
    for mode in ["truncate", "missing", "manifest"] {
        let tmp = TempDir::new(&format!("es-verify-{mode}"));
        let base = tmp.path();
        let store = base.join("store");
        let src = base.join("data.bin");
        fs::write(&src, noise(4000, mode)).unwrap();
        pack_default(&store, &[src]);
        let (manifest, _raw) = load(&store);
        let entry = manifest.entries[0].clone();
        let digest = entry.chunks[0].clone();
        let obj = es::object_path(&store, &digest, &manifest.settings.codec);
        if mode == "truncate" {
            fs::write(&obj, b"").unwrap();
            let report =
                es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
            assert_eq!(pv_bool(&report, &["ok"]), false);
        } else if mode == "missing" {
            fs::remove_file(&obj).unwrap();
            let report =
                es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
            assert_eq!(pv_bool(&report, &["ok"]), false);
            assert!(pv_arr(&report, &["errors"])
                .iter()
                .any(|e| e.get_str("code") == Some("missing-object")));
        } else {
            let mut manifest = manifest;
            let mut entries = manifest
                .raw_value
                .get("entries")
                .and_then(PValue::as_arr)
                .expect("entries")
                .to_vec();
            entries[0].set("sha256", PValue::Str("0".repeat(64)));
            manifest.raw_value.set("entries", PValue::Arr(entries));
            fs::write(
                store.join("manifest.json"),
                es::manifest_to_bytes(&manifest.raw_value),
            )
            .unwrap();
            let err = es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES)
                .expect_err("tampered manifest refused");
            assert_eq!(err.code, "bad-manifest");
            let verify = run_cli(&["verify", store.to_string_lossy().as_ref()]);
            assert_eq!(verify.code, 1);
            assert!(verify.stderr.contains("bad-manifest"), "{}", verify.stderr);
        }
    }
}

#[test]
fn get_refuses_overwrite_and_oversized_output() {
    let tmp = TempDir::new("es-get");
    let base = tmp.path();
    let store = base.join("store");
    let src = base.join("data.bin");
    let data = noise(3000, "get");
    fs::write(&src, &data).unwrap();
    pack_default(&store, &[src]);
    let (manifest, _raw) = load(&store);
    let entry = manifest.entries[0].clone();
    let out_path = base.join("out.bin");
    fs::write(&out_path, b"keep me").unwrap();
    let store_s = store.to_string_lossy().into_owned();
    let out_s = out_path.to_string_lossy().into_owned();
    let refused = run_cli(&["get", &store_s, "--id", &entry.id, "--out", &out_s]);
    assert_eq!(refused.code, 2);
    assert!(
        refused.stderr.contains("output-exists"),
        "{}",
        refused.stderr
    );
    assert_eq!(fs::read(&out_path).unwrap(), b"keep me");
    let forced = run_cli(&[
        "get", &store_s, "--id", &entry.id, "--out", &out_s, "--force",
    ]);
    assert_eq!(forced.code, 0, "{}", forced.stderr);
    assert_eq!(fs::read(&out_path).unwrap(), data);
    let too_big = base.join("too_big.bin");
    let oversized = run_cli(&[
        "get",
        &store_s,
        "--id",
        &entry.id,
        "--out",
        too_big.to_string_lossy().as_ref(),
        "--max-output-bytes",
        "100",
    ]);
    assert_eq!(oversized.code, 2);
    assert!(
        oversized.stderr.contains("oversized-output"),
        "{}",
        oversized.stderr
    );
    assert!(!too_big.exists());
    let allowed = base.join("allowed.bin");
    let large = run_cli(&[
        "get",
        &store_s,
        "--id",
        &entry.id,
        "--out",
        allowed.to_string_lossy().as_ref(),
        "--max-output-bytes",
        "100",
        "--allow-large-output",
    ]);
    assert_eq!(large.code, 0, "{}", large.stderr);
    assert_eq!(fs::read(&allowed).unwrap(), data);
}

#[test]
fn refusal_of_forbidden_paths_and_protected_writes() {
    let repo = Path::new("/repo");
    assert!(es::is_forbidden_path(
        Path::new("/repo/.bench/ml_files/a"),
        Some(repo)
    ));
    assert!(es::is_forbidden_path(
        Path::new("/repo/.bench/s2n-bignum/job/proofs/p.correct"),
        Some(repo)
    ));
    assert!(es::is_forbidden_path(
        Path::new(".bench/toplevel-thms/foo.ml"),
        Some(repo)
    ));
    assert!(es::is_forbidden_path(
        Path::new("/repo/research/axis-a/proof-consultations.jsonl"),
        Some(repo)
    ));
    assert!(!es::is_forbidden_path(
        Path::new("/repo/research/receipts/a.json"),
        Some(repo)
    ));
    assert!(es::is_protected_write_path(
        Path::new("/repo/research/axis-a/ledger.csv"),
        Some(repo)
    ));
    assert!(es::is_protected_write_path(
        Path::new("/repo/research/receipts/a.ots"),
        Some(repo)
    ));
    assert!(es::is_protected_write_path(
        Path::new("/repo/research/sealed/frozen.json"),
        Some(repo)
    ));

    let tmp = TempDir::new("es-policy");
    let root = tmp.path();
    let store = root.join("store");
    let protected_inputs = vec![
        root.join(".bench/ml_files/x.bin"),
        root.join(".bench/s2n-bignum/job/proofs/p.bin"),
        root.join(".bench/toplevel-thms/x.ml"),
        root.join("research/axis-a/proof-consultations.jsonl"),
    ];
    for path in &protected_inputs {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"x").unwrap();
        let run = run_cli(&[
            "pack",
            store.to_string_lossy().as_ref(),
            path.to_string_lossy().as_ref(),
        ]);
        assert_eq!(run.code, 2, "{}: {}", path.display(), run.stderr);
        assert!(run.stderr.contains("forbidden-path"), "{}", run.stderr);
        assert!(!store.join("manifest.json").exists());
    }
    let normal = root.join("data.bin");
    fs::write(&normal, noise(1000, "p")).unwrap();
    pack_paths_opt(&store, &[normal], None, None, &[], (256, 8, 1024)).unwrap();
    let (manifest, _raw) = load(&store);
    let entry = manifest.entries[0].clone();
    let target = root.join("research/axis-a/out.bin");
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let run = run_cli(&[
        "get",
        store.to_string_lossy().as_ref(),
        "--id",
        &entry.id,
        "--out",
        target.to_string_lossy().as_ref(),
    ]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("protected-path"), "{}", run.stderr);
    assert!(!target.exists());
}

#[test]
fn refusal_of_oversized_input_and_store_limits_with_rollback() {
    let tmp = TempDir::new("es-limits");
    let base = tmp.path();
    let store = base.join("store");
    let src = base.join("big.bin");
    fs::write(&src, noise(2000, "big")).unwrap();
    let store_s = store.to_string_lossy().into_owned();
    let src_s = src.to_string_lossy().into_owned();
    let oversized = run_cli(&["pack", &store_s, &src_s, "--max-input-bytes", "100"]);
    assert_eq!(oversized.code, 2);
    assert!(
        oversized.stderr.contains("oversized-input"),
        "{}",
        oversized.stderr
    );
    assert!(!store.join("manifest.json").exists());

    let object_too_large = run_cli(&[
        "pack",
        &store_s,
        &src_s,
        "--chunk-min",
        "128",
        "--chunk-avg-bits",
        "7",
        "--chunk-max",
        "512",
        "--max-store-file-bytes",
        "64",
    ]);
    assert_eq!(object_too_large.code, 2);
    assert!(
        object_too_large.stderr.contains("object-too-large"),
        "{}",
        object_too_large.stderr
    );
    assert!(!store.join("manifest.json").exists());
    assert!(recursive_files(&store).is_empty());

    let text_file = base.join("text.txt");
    fs::write(&text_file, vec![b'a'; 1000]).unwrap();
    let manifest_too_large = run_cli(&[
        "pack",
        &store_s,
        text_file.to_string_lossy().as_ref(),
        "--max-store-file-bytes",
        "300",
    ]);
    assert_eq!(manifest_too_large.code, 2);
    assert!(
        manifest_too_large.stderr.contains("manifest-too-large"),
        "{}",
        manifest_too_large.stderr
    );
    assert!(!store.join("manifest.json").exists());
    assert!(recursive_files(&store).is_empty());
}

#[test]
fn symlink_refused() {
    let tmp = TempDir::new("es-symlink");
    let base = tmp.path();
    let store = base.join("store");
    let real = base.join("real.txt");
    fs::write(&real, b"hello").unwrap();
    let link = base.join("link.txt");
    symlink(&real, &link).unwrap();
    let run = run_cli(&[
        "pack",
        store.to_string_lossy().as_ref(),
        link.to_string_lossy().as_ref(),
    ]);
    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("symlink-refused"), "{}", run.stderr);
    assert!(!store.join("manifest.json").exists());
}

#[test]
fn manifest_determinism_id_conflict_and_settings_mismatch() {
    let tmp = TempDir::new("es-manifest");
    let base = tmp.path();
    let src = base.join("a.txt");
    fs::write(&src, "content one\n".repeat(100)).unwrap();
    let store1 = base.join("store1");
    let store2 = base.join("store2");
    pack_default(&store1, &[src.clone()]);
    pack_default(&store2, &[src.clone()]);
    let (m1, raw1) = load(&store1);
    let (_m2, raw2) = load(&store2);
    assert_eq!(raw1, raw2);
    let other = base.join("other.txt");
    fs::write(&other, b"content two\n").unwrap();
    let conflict = run_cli(&[
        "pack",
        store1.to_string_lossy().as_ref(),
        other.to_string_lossy().as_ref(),
        "--id",
        &m1.entries[0].id,
    ]);
    assert_eq!(conflict.code, 2);
    assert!(
        conflict.stderr.contains("id-conflict"),
        "{}",
        conflict.stderr
    );
    let mismatch = run_cli(&[
        "pack",
        store1.to_string_lossy().as_ref(),
        src.to_string_lossy().as_ref(),
        "--codec",
        "xz",
    ]);
    assert_eq!(mismatch.code, 2);
    assert!(
        mismatch.stderr.contains("settings-mismatch"),
        "{}",
        mismatch.stderr
    );
}

#[test]
fn index_lookup_all_keys_and_stale_index_refusal() {
    let tmp = TempDir::new("es-index");
    let base = tmp.path();
    let store = base.join("store");
    let a = base.join("a.bin");
    let b = base.join("b.bin");
    fs::write(&a, noise(5000, "lookup")).unwrap();
    fs::write(&b, noise(6000, "lookup2")).unwrap();
    pack_paths_opt(
        &store,
        &[a.clone()],
        Some("tomont"),
        Some("dev"),
        &["receipt:alpha".to_string(), "receipt:beta".to_string()],
        CHUNK_DEFAULT,
    )
    .unwrap();
    pack_paths_opt(
        &store,
        &[b.clone()],
        Some("tomont"),
        Some("dev"),
        &["receipt:alpha".to_string()],
        CHUNK_DEFAULT,
    )
    .unwrap();
    let built = es::build_index(&store, None, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    assert!(pv_i64(&built, &["index_bytes"]) <= es::MAX_COMMITTED_BLOB_BYTES as i64);
    let (manifest, _raw) = load(&store);
    let ea = manifest
        .entries
        .iter()
        .find(|entry| entry.id.ends_with("a.bin"))
        .expect("a entry")
        .clone();
    let digest = ea.sha256.clone();
    let chunk_digest = ea.chunks[0].clone();
    let by_id = es::lookup_index(&store, Some(&ea.id), None, None, None, None, None, None).unwrap();
    assert_eq!(results_ids(&by_id), vec![ea.id.clone()]);
    let by_sha =
        es::lookup_index(&store, None, Some(&digest), None, None, None, None, None).unwrap();
    assert_eq!(results_ids(&by_sha), vec![ea.id.clone()]);
    let a_path = a.to_string_lossy().into_owned();
    let by_path =
        es::lookup_index(&store, None, None, Some(&a_path), None, None, None, None).unwrap();
    assert_eq!(results_ids(&by_path), vec![ea.id.clone()]);
    let by_wl =
        es::lookup_index(&store, None, None, None, Some("tomont"), None, None, None).unwrap();
    assert_eq!(pv_arr(&by_wl, &["results"]).len(), 2);
    let by_ref = es::lookup_index(
        &store,
        None,
        None,
        None,
        None,
        Some("receipt:beta"),
        None,
        None,
    )
    .unwrap();
    assert_eq!(results_ids(&by_ref), vec![ea.id.clone()]);
    let by_chunk = es::lookup_index(
        &store,
        None,
        None,
        None,
        None,
        None,
        Some(&chunk_digest),
        None,
    )
    .unwrap();
    assert_eq!(results_ids(&by_chunk), vec![ea.id.clone()]);
    let by_digest = es::lookup_index(
        &store,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(&chunk_digest),
    )
    .unwrap();
    assert_eq!(results_ids(&by_digest), vec![ea.id.clone()]);
    let missing =
        es::lookup_index(&store, Some("missing"), None, None, None, None, None, None).unwrap();
    assert!(pv_arr(&missing, &["results"]).is_empty());

    let c = base.join("c.bin");
    fs::write(&c, noise(1000, "lookup3")).unwrap();
    pack_default(&store, &[c]);
    let stale = es::lookup_index(&store, Some(&ea.id), None, None, None, None, None, None)
        .expect_err("stale index refused");
    assert_eq!(stale.code, "stale-index");
    let cli_lookup = run_cli(&["lookup", store.to_string_lossy().as_ref(), "--id", &ea.id]);
    assert_eq!(cli_lookup.code, 1);
    assert!(
        cli_lookup.stderr.contains("stale-index"),
        "{}",
        cli_lookup.stderr
    );
    es::build_index(&store, None, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    let rebuilt = run_cli(&[
        "lookup",
        store.to_string_lossy().as_ref(),
        "--workload",
        "tomont",
    ]);
    assert_eq!(rebuilt.code, 0, "{}", rebuilt.stderr);
    let doc = parse_j(&rebuilt.stdout);
    assert_eq!(j_arr(&doc, &["results"]).len(), 2);
}

#[test]
fn streaming_summary_json_matches_naive_and_chunking_invariant() {
    let rows: Vec<PValue> = (0..40)
        .map(|i| {
            PValue::obj(vec![
                ("a", PValue::Int(i)),
                ("b", PValue::Float(i as f64 / 2.0)),
                ("flag", PValue::Bool(i % 2 == 0)),
                ("none", PValue::Null),
                ("s", PValue::Str("v".to_string())),
            ])
        })
        .collect();
    let doc = PValue::obj(vec![
        ("schema", PValue::Str("x".to_string())),
        ("rows", PValue::Arr(rows)),
        (
            "nested",
            PValue::obj(vec![
                (
                    "arr",
                    PValue::Arr(vec![
                        PValue::Int(1),
                        PValue::Int(2),
                        PValue::Int(3),
                        PValue::Int(4),
                    ]),
                ),
                ("deep", PValue::obj(vec![("k", PValue::Int(-7))])),
            ]),
        ),
        ("empty_list", PValue::Arr(Vec::new())),
        ("empty_obj", PValue::obj(Vec::new())),
    ]);
    let data = format!("{}\n", doc.dumps_pretty(2, true, false)).into_bytes();

    fn naive_counts(value: &PValue, counts: &mut BTreeMap<&'static str, i64>) {
        match value {
            PValue::Obj(members) => {
                *counts.entry("objects").or_insert(0) += 1;
                for (_, item) in members {
                    naive_counts(item, counts);
                }
            }
            PValue::Arr(items) => {
                *counts.entry("arrays").or_insert(0) += 1;
                for item in items {
                    naive_counts(item, counts);
                }
            }
            PValue::Bool(_) => *counts.entry("booleans").or_insert(0) += 1,
            PValue::Null => *counts.entry("nulls").or_insert(0) += 1,
            PValue::Int(_) | PValue::UInt(_) | PValue::Float(_) => {
                *counts.entry("numbers").or_insert(0) += 1
            }
            PValue::Str(_) => *counts.entry("strings").or_insert(0) += 1,
        }
    }
    let mut expected = BTreeMap::new();
    naive_counts(&doc, &mut expected);
    let mut outputs: Vec<PValue> = Vec::new();
    for block_size in [1usize, 3, 17, 4096, data.len()] {
        let blocks: Vec<Vec<u8>> = data
            .chunks(block_size)
            .map(|chunk| chunk.to_vec())
            .collect();
        let summary = parse_blocks(blocks).unwrap();
        let counts = summary.get("counts").expect("counts");
        for (key, value) in &expected {
            assert_eq!(counts.get_i64(key), Some(*value), "{key} at {block_size}");
        }
        outputs.push(summary);
    }
    for summary in &outputs[1..] {
        assert_eq!(summary, &outputs[0]);
    }
    let s = &outputs[0];
    let top_keys: Vec<String> = pv_arr(s, &["top_level_keys"])
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        top_keys,
        vec!["empty_list", "empty_obj", "nested", "rows", "schema"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    );
    assert_eq!(pv_i64(s, &["array_stats", "rows", "arrays"]), 1);
    assert_eq!(pv_i64(s, &["array_stats", "rows", "total_elements"]), 40);
    assert_eq!(pv_i64(s, &["array_stats", "rows", "max_length"]), 40);
    assert_eq!(pv_i64(s, &["array_stats", "nested.arr", "max_length"]), 4);
    assert_eq!(pv_i64(s, &["numeric_fields", "rows[].a", "max"]), 39);
    assert_eq!(pv_f64(s, &["numeric_fields", "rows[].b", "min"]), 0.0);
    assert_eq!(pv_f64(s, &["numeric_fields", "rows[].b", "max"]), 19.5);
    assert_eq!(pv_i64(s, &["numeric_fields", "nested.deep.k", "min"]), -7);
    let schemas = pv_path(s, &["schemas", "rows[]"])
        .as_obj()
        .expect("schemas.rows[] object");
    assert_eq!(schemas.len(), 1);
    assert_eq!(schemas[0].1.as_i64(), Some(40));
}

#[test]
fn streaming_summary_handles_non_finite_and_rejects_bad_json() {
    let data = b"{\"a\":1,\"inf\":Infinity,\"ninf\":-Infinity,\"nan\":NaN,\"arr\":[1,2]}";
    let blocks: Vec<Vec<u8>> = data.chunks(2).map(|c| c.to_vec()).collect();
    let s = parse_blocks(blocks).unwrap();
    assert_eq!(pv_i64(&s, &["counts", "non_finite_numbers"]), 3);
    assert!(matches!(
        pv_path(&s, &["numeric_fields", "inf", "max"]),
        PValue::Null
    ));
    assert_eq!(pv_i64(&s, &["numeric_fields", "inf", "non_finite"]), 1);
    assert_eq!(pv_i64(&s, &["numeric_fields", "a", "max"]), 1);
    assert_eq!(pv_i64(&s, &["array_stats", "arr", "total_elements"]), 2);
    for bad in [
        b"{\"a\":}".as_slice(),
        b"{\"a\":1,}".as_slice(),
        b"[1,]".as_slice(),
        b"{\"a\":1".as_slice(),
        b"garbage".as_slice(),
    ] {
        let err = parse_blocks(vec![bad.to_vec()]).expect_err("bad json refused");
        assert_eq!(err.code, "json-stream-error");
    }
}

#[test]
fn streaming_summary_jsonl() {
    let lines = b"{\"elapsed_s\": 0.0, \"memory_current_bytes\": 10, \"memory_peak_bytes\": 10}\n\
{\"elapsed_s\": 1.0, \"memory_current_bytes\": 30, \"memory_peak_bytes\": 50}\n\
\n\
{\"elapsed_s\": 2.0, \"memory_current_bytes\": 20, \"memory_peak_bytes\": 60}\n";
    let blocks: Vec<Vec<u8>> = lines.chunks(7).map(|c| c.to_vec()).collect();
    let mut provider = provider_from_blocks(blocks);
    let s = es::summarize_jsonl_blocks(&mut provider, 4096, 64 * 1024 * 1024).unwrap();
    assert_eq!(pv_str(&s, &["format"]), "jsonl");
    assert_eq!(pv_i64(&s, &["records"]), 3);
    assert_eq!(pv_i64(&s, &["counts", "objects"]), 3);
    assert_eq!(
        pv_i64(&s, &["numeric_fields", "memory_peak_bytes", "max"]),
        60
    );
    assert_eq!(
        pv_i64(&s, &["numeric_fields", "memory_peak_bytes", "min"]),
        10
    );
    assert_eq!(
        pv_i64(&s, &["numeric_fields", "memory_peak_bytes", "count"]),
        3
    );
    assert_eq!(pv_f64(&s, &["numeric_fields", "elapsed_s", "last"]), 2.0);
    let peaks = pv_arr(&s, &["peak_metrics"]);
    assert_eq!(pv_i64(&peaks[0], &["max"]), 60);
}

#[test]
fn analyze_from_store_and_corruption_failure() {
    let tmp = TempDir::new("es-analyze");
    let base = tmp.path();
    let store = base.join("store");
    let markers: Vec<PValue> = (0..30)
        .map(|i| {
            PValue::obj(vec![
                ("seq", PValue::Int(i)),
                ("cg_peak_bytes", PValue::Int(100 + i * 10)),
                ("rss_kb", PValue::Int(5)),
            ])
        })
        .collect();
    let objects: Vec<PValue> = (0..10)
        .map(|_| {
            PValue::obj(vec![
                ("seq", PValue::Int(1)),
                ("hash", PValue::Str("abc".to_string())),
            ])
        })
        .collect();
    let doc = PValue::obj(vec![
        (
            "meta",
            PValue::obj(vec![("task", PValue::Str("synthetic".to_string()))]),
        ),
        (
            "parsed",
            PValue::obj(vec![
                ("markers", PValue::Arr(markers)),
                ("objects", PValue::Arr(objects)),
            ]),
        ),
    ]);
    let src = base.join("trace.json");
    fs::write(&src, format!("{}\n", doc.dumps_pretty(2, true, false))).unwrap();
    pack_default(&store, &[src.clone()]);
    let (manifest, _raw) = load(&store);
    let entry = manifest.entries[0].clone();
    let src_s = src.to_string_lossy().into_owned();
    let from_path = es::analyze_source(
        Some(&src_s),
        None,
        None,
        "auto",
        es::DEFAULT_MAX_INPUT_BYTES,
        4096,
    )
    .unwrap();
    let from_store = es::analyze_source(
        None,
        Some(&store),
        Some(&entry.id),
        "auto",
        es::DEFAULT_MAX_INPUT_BYTES,
        4096,
    )
    .unwrap();
    for key in [
        "top_level_keys",
        "counts",
        "array_stats",
        "numeric_fields",
        "peak_metrics",
        "schema_defs",
        "distinct_keys",
    ] {
        assert_eq!(from_store.get(key), from_path.get(key), "{key} differs");
    }
    assert_eq!(pv_str(&from_store, &["source_sha256"]), entry.sha256);
    assert_eq!(pv_i64(&from_store, &["bytes_read"]), entry.size);
    assert_eq!(
        pv_i64(
            &from_store,
            &["numeric_fields", "parsed.markers[].cg_peak_bytes", "max"]
        ),
        390
    );
    let obj = es::object_path(&store, &entry.chunks[0], &manifest.settings.codec);
    let mut blob = fs::read(&obj).unwrap();
    blob[0] ^= 0xFF;
    fs::write(&obj, &blob).unwrap();
    let err = es::analyze_source(
        None,
        Some(&store),
        Some(&entry.id),
        "auto",
        es::DEFAULT_MAX_INPUT_BYTES,
        4096,
    )
    .expect_err("corrupt object refused");
    assert!(
        err.code == "object-corrupt" || err.code == "integrity-failure",
        "unexpected code {}",
        err.code
    );
}

#[test]
fn analyze_oversized_input_and_cli_aliases() {
    let tmp = TempDir::new("es-analyze-cli");
    let p = tmp.path().join("data.json");
    fs::write(&p, b"{\"a\": [1, 2, 3]}").unwrap();
    let p_s = p.to_string_lossy().into_owned();
    let oversized = run_cli(&["analyze", &p_s, "--max-input-bytes", "3"]);
    assert_eq!(oversized.code, 2);
    assert!(
        oversized.stderr.contains("oversized-input"),
        "{}",
        oversized.stderr
    );
    let stream = run_cli(&["stream-summary", &p_s]);
    assert_eq!(stream.code, 0, "{}", stream.stderr);
    let summary = parse_j(&stream.stdout);
    assert_eq!(j_i64(&summary, &["array_stats", "a", "total_elements"]), 3);
    assert_eq!(j_str(&summary, &["source", "path"]), p_s);
}

#[test]
fn stats_and_verify_fail_on_missing_object() {
    let tmp = TempDir::new("es-stats");
    let base = tmp.path();
    let store = base.join("store");
    let p = base.join("x.bin");
    fs::write(&p, noise(2000, "stats")).unwrap();
    pack_paths_opt(&store, &[p], None, None, &[], (256, 8, 1024)).unwrap();
    let (manifest, _raw) = load(&store);
    let entry = manifest.entries[0].clone();
    let digest = entry.chunks[0].clone();
    let obj = es::object_path(&store, &digest, &manifest.settings.codec);
    fs::remove_file(&obj).unwrap();
    let stats = run_cli(&["stats", store.to_string_lossy().as_ref()]);
    assert_eq!(stats.code, 1);
    assert!(stats.stderr.contains("missing-object"), "{}", stats.stderr);
    let report = es::verify_store(&store, None, false, es::MAX_COMMITTED_BLOB_BYTES).unwrap();
    assert_eq!(pv_bool(&report, &["ok"]), false);
}
